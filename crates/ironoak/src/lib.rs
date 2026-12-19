//! An AArch64 and x86_64 assembly parser with Rust grammar extensions.
//!
//! Rust owns buffers, validates tables, and loads extensions. The assembly
//! runtime performs lexing, LR parsing, recovery, and token-cache invalidation.
//! A separate assembly structural index extracts Python declarations without an AST.

mod extension;
mod parallel;
#[cfg(test)]
mod prefix_tests;
mod python_index;

pub use extension::Extension;
pub use ironoak_abi::{Edit, NODE_ERROR, NODE_HAS_ERROR, NODE_NAMED, Node};
pub use parallel::{
    ParallelConfig, ParallelParser, choose_workers, choose_workers_for_lengths, host_parallelism,
    parse_polyglot_map,
};
pub use python_index::{
    PY_ASYNC_FUNCTION, PY_CLASS, PY_FUNCTION, PythonDeclaration, PythonIndexer,
};

use ironoak_abi as abi;
use std::{
    cell::RefCell,
    fmt, slice, str,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

const MAX_PREFIX_SNAPS: usize = 128;
const MAX_SNAP_STACK: usize = 64;
const STATUS_RESUME_FALLBACK: u32 = 12;

static NEXT_PARSER_ID: AtomicU64 = AtomicU64::new(1);

#[repr(C)]
#[derive(Clone, Copy)]
struct PrefixSnapshot {
    src_pos: u32,
    tok_idx: u32,
    node_count: u32,
    stack_len: u32,
    binding_count: u32,
    decision_count: u32,
    layout_depth: u32,
    layout_brackets: u32,
    layout_line_start: u32,
    layout_at_line_start: u32,
    layout_indents: [u32; 8],
    mode_frame0: [u64; 3],
    mode_body_start0: u32,
    pad: [u32; 7],
    stack: [abi::StackEntry; MAX_SNAP_STACK],
}

const _: () = {
    assert!(std::mem::size_of::<PrefixSnapshot>() == 640);
    assert!(std::mem::offset_of!(PrefixSnapshot, src_pos) == 0);
    assert!(std::mem::offset_of!(PrefixSnapshot, tok_idx) == 4);
    assert!(std::mem::offset_of!(PrefixSnapshot, node_count) == 8);
    assert!(std::mem::offset_of!(PrefixSnapshot, stack_len) == 12);
    assert!(std::mem::offset_of!(PrefixSnapshot, binding_count) == 16);
    assert!(std::mem::offset_of!(PrefixSnapshot, decision_count) == 20);
    assert!(std::mem::offset_of!(PrefixSnapshot, layout_depth) == 24);
    assert!(std::mem::offset_of!(PrefixSnapshot, layout_brackets) == 28);
    assert!(std::mem::offset_of!(PrefixSnapshot, layout_line_start) == 32);
    assert!(std::mem::offset_of!(PrefixSnapshot, layout_at_line_start) == 36);
    assert!(std::mem::offset_of!(PrefixSnapshot, layout_indents) == 40);
    assert!(std::mem::offset_of!(PrefixSnapshot, mode_frame0) == 72);
    assert!(std::mem::offset_of!(PrefixSnapshot, mode_body_start0) == 96);
    assert!(std::mem::offset_of!(PrefixSnapshot, stack) == 128);
};

impl Default for PrefixSnapshot {
    fn default() -> Self {
        Self {
            src_pos: 0,
            tok_idx: 0,
            node_count: 0,
            stack_len: 0,
            binding_count: 0,
            decision_count: 0,
            layout_depth: 0,
            layout_brackets: 0,
            layout_line_start: 0,
            layout_at_line_start: 0,
            layout_indents: [0; 8],
            mode_frame0: [0; 3],
            mode_body_start0: 0,
            pad: [0; 7],
            stack: [abi::StackEntry::default(); MAX_SNAP_STACK],
        }
    }
}

#[repr(C)]
struct ResumeControl {
    snaps: *mut PrefixSnapshot,
    snap_cap: u32,
    snap_count: u32,
    capture_stride: u32,
    next_capture_tok: u32,
    last_snap_tok: u32,
    max_lookahead: u32,
    resume_active: u32,
    resume_snap_idx: u32,
    resume_reused_tokens: u32,
    resume_is_layout: u32,
    reserved0: u64,
    reserved1: u64,
}

const _: () = {
    assert!(std::mem::size_of::<ResumeControl>() == 64);
    assert!(std::mem::offset_of!(ResumeControl, snaps) == 0);
    assert!(std::mem::offset_of!(ResumeControl, snap_cap) == 8);
    assert!(std::mem::offset_of!(ResumeControl, snap_count) == 12);
    assert!(std::mem::offset_of!(ResumeControl, capture_stride) == 16);
    assert!(std::mem::offset_of!(ResumeControl, next_capture_tok) == 20);
    assert!(std::mem::offset_of!(ResumeControl, last_snap_tok) == 24);
    assert!(std::mem::offset_of!(ResumeControl, max_lookahead) == 28);
    assert!(std::mem::offset_of!(ResumeControl, resume_active) == 32);
    assert!(std::mem::offset_of!(ResumeControl, resume_snap_idx) == 36);
    assert!(std::mem::offset_of!(ResumeControl, resume_reused_tokens) == 40);
    assert!(std::mem::offset_of!(ResumeControl, resume_is_layout) == 44);
    assert!(std::mem::offset_of!(ResumeControl, reserved0) == 48);
    assert!(std::mem::offset_of!(ResumeControl, reserved1) == 56);
};

unsafe extern "C" {
    fn ironoak_parse_with_resume(
        context: *mut abi::Context,
        names: *mut abi::NameState,
        ambiguity: *mut abi::AmbiguityState,
        mode_kind: u32,
        resume: *mut ResumeControl,
    ) -> u32;
}

const MAX_RECYCLED_NODES: usize = MAX_AUTO_NODES; // virtual capacity cap; physical pages only touch written node_count
const MAX_RECYCLED_SOURCE_BYTES: usize = 16 * 1024 * 1024; // 16 MiB cap per thread
const MAX_AUTO_NODES: usize = 16_777_216;
const MAX_AUTO_STACK: usize = 1_048_576;
const MAX_AUTO_TOKENS: usize = 8_388_608;
const MAX_AUTO_DECISIONS: usize = 1_048_576;
const MAX_AUTO_ATTEMPTS: u32 = 131_072;
const MAX_AUTO_FULL_RESTART_BYTES: usize = 8 * 1024 * 1024;
const MIN_AUTO_FULL_RESTARTS: u32 = 4;
const MAX_AUTO_FULL_RESTARTS: u32 = 128;
const MAX_PARSE_RETRIES: usize = 64;
const MAX_QUERY_DEPTH: usize = 128;
const MAX_QUERY_NODES: usize = 1024;
const MAX_QUERY_BYTES: usize = 1024 * 1024;
const MAX_QUERY_LITERAL_BYTES: usize = 64 * 1024;
const MAX_QUERY_MATCHES: usize = 1_048_576;
const MAX_SEXP_PREALLOC_BYTES: usize = 16 * 1024 * 1024;
const MAX_PRECOMPILED_FILE_BYTES: u64 = 256 * 1024 * 1024;

struct RecycledArena {
    nodes: Vec<Node>,
    owner_id: u64,
    generation: u64,
    source: String,
}

impl RecycledArena {
    const fn new() -> Self {
        Self {
            nodes: Vec::new(),
            owner_id: 0,
            generation: 0,
            source: String::new(),
        }
    }
}

thread_local! {
    static RECYCLED_ARENA: RefCell<RecycledArena> = const { RefCell::new(RecycledArena::new()) };
}

fn recycle_arena(nodes: Vec<Node>, owner: (u64, u64), recycled_source: Option<String>) {
    let keep_nodes = nodes.capacity() > 0 && nodes.capacity() <= MAX_RECYCLED_NODES;
    let keep_source = recycled_source
        .as_ref()
        .is_some_and(|s| s.capacity() > 0 && s.capacity() <= MAX_RECYCLED_SOURCE_BYTES);
    if keep_nodes || keep_source {
        let _ = RECYCLED_ARENA.try_with(|slot| {
            if let Ok(mut recycled) = slot.try_borrow_mut() {
                if keep_nodes && nodes.capacity() >= recycled.nodes.capacity() {
                    recycled.nodes = nodes;
                    recycled.owner_id = owner.0;
                    recycled.generation = owner.1;
                }
                if keep_source
                    && let Some(src) = recycled_source
                    && src.capacity() >= recycled.source.capacity()
                {
                    recycled.source = src;
                }
            }
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Error {}

/// Typed ABI descriptor reference that preserves full outer-struct provenance
/// across ABI v1–v5 without narrowing through an 88-byte `&abi::Grammar`.
#[derive(Clone, Copy)]
pub(crate) enum GrammarRef<'g> {
    V1(&'g abi::Grammar),
    V2(&'g abi::ModeGrammar),
    V3(&'g abi::ContextGrammar),
    V4(&'g abi::AmbiguityGrammar),
    V5(&'g abi::PrefixGrammar),
}

impl<'g> GrammarRef<'g> {
    #[inline]
    pub(crate) fn as_raw_ptr(self) -> *const abi::Grammar {
        match self {
            Self::V1(g) => std::ptr::from_ref(g),
            Self::V2(g) => std::ptr::from_ref(g).cast::<abi::Grammar>(),
            Self::V3(g) => std::ptr::from_ref(g).cast::<abi::Grammar>(),
            Self::V4(g) => std::ptr::from_ref(g).cast::<abi::Grammar>(),
            Self::V5(g) => std::ptr::from_ref(g).cast::<abi::Grammar>(),
        }
    }

    #[inline]
    pub(crate) fn common(self) -> &'g abi::Grammar {
        match self {
            Self::V1(g) => g,
            Self::V2(g) => &g.common,
            Self::V3(g) => &g.modes.common,
            Self::V4(g) => &g.context.modes.common,
            Self::V5(g) => &g.ambiguity.context.modes.common,
        }
    }

    #[inline]
    pub(crate) fn modes(self) -> Option<&'g abi::ModeGrammar> {
        match self {
            Self::V1(_) => None,
            Self::V2(g) => Some(g),
            Self::V3(g) => Some(&g.modes),
            Self::V4(g) => Some(&g.context.modes),
            Self::V5(g) => Some(&g.ambiguity.context.modes),
        }
    }

    #[inline]
    pub(crate) fn context(self) -> Option<&'g abi::ContextGrammar> {
        match self {
            Self::V1(_) | Self::V2(_) => None,
            Self::V3(g) => Some(g),
            Self::V4(g) => Some(&g.context),
            Self::V5(g) => Some(&g.ambiguity.context),
        }
    }

    #[inline]
    pub(crate) fn ambiguity(self) -> Option<&'g abi::AmbiguityGrammar> {
        match self {
            Self::V1(_) | Self::V2(_) | Self::V3(_) => None,
            Self::V4(g) => Some(g),
            Self::V5(g) => Some(&g.ambiguity),
        }
    }

    #[inline]
    pub(crate) fn prefix(self) -> Option<&'g abi::PrefixGrammar> {
        match self {
            Self::V5(g) => Some(g),
            _ => None,
        }
    }
}

/// A borrowed, validated grammar. Its tables must outlive every parser and tree.
#[derive(Clone, Copy)]
pub struct Language<'g> {
    pub(crate) grammar: GrammarRef<'g>,
    pub(crate) has_context_actions: bool,
    pub(crate) fast_tables: Option<&'g ironoak_grammar::FastTablesAbi>,
}

macro_rules! builtin_precompiled {
    ($fn_name:ident, $file:literal, $ft_file:literal, $label:literal) => {
        pub fn $fn_name() -> Self {
            static OWNED: OnceLock<ironoak_grammar::OwnedGrammar> = OnceLock::new();
            static FAST: OnceLock<Option<ironoak_grammar::OwnedFastTables>> = OnceLock::new();
            static LANGUAGE: OnceLock<Language<'static>> = OnceLock::new();
            *LANGUAGE.get_or_init(|| {
                let owned = OWNED.get_or_init(|| {
                    ironoak_grammar::OwnedGrammar::from_bytes(include_bytes!(concat!(
                        env!("OUT_DIR"),
                        "/",
                        $file
                    )))
                    .expect(concat!("valid precompiled ", $label, " grammar"))
                });
                let mut lang = Self::from_grammar(owned).expect(concat!(
                    "valid built-in ",
                    $label,
                    " grammar"
                ));
                let fast = FAST.get_or_init(|| {
                    ironoak_grammar::OwnedFastTables::from_owned_and_blob(
                        owned,
                        include_bytes!(concat!(env!("OUT_DIR"), "/", $ft_file)),
                    )
                });
                lang.fast_tables = fast.as_ref().map(|f| f.as_abi());
                lang
            })
        }
    };
}

impl Language<'static> {
    /// All 23 built-in language names accepted by [`Language::by_name`].
    pub const ALL_NAMES: &'static [&'static str] = &[
        "json",
        "bash",
        "python",
        "rust",
        "php",
        "php_only",
        "typescript",
        "javascript",
        "java",
        "cpp",
        "csharp",
        "go",
        "c",
        "sql",
        "html",
        "toml",
        "hcl",
        "asm",
        "yaml",
        "dockerfile",
        "ruby",
        "kotlin",
        "swift",
    ];

    builtin_precompiled!(java, "precompiled_java.ir2", "precompiled_java.ft2", "Java");
    builtin_precompiled!(cpp, "precompiled_cpp.ir2", "precompiled_cpp.ft2", "C++");
    builtin_precompiled!(
        csharp,
        "precompiled_csharp.ir2",
        "precompiled_csharp.ft2",
        "C#"
    );
    builtin_precompiled!(php, "precompiled_php.ir2", "precompiled_php.ft2", "PHP");
    builtin_precompiled!(
        php_only,
        "precompiled_php_only.ir2",
        "precompiled_php_only.ft2",
        "PHP-only"
    );
    builtin_precompiled!(
        typescript,
        "precompiled_typescript.ir2",
        "precompiled_typescript.ft2",
        "TypeScript"
    );
    builtin_precompiled!(
        javascript,
        "precompiled_javascript.ir2",
        "precompiled_javascript.ft2",
        "JavaScript"
    );
    builtin_precompiled!(
        python,
        "precompiled_python.ir2",
        "precompiled_python.ft2",
        "Python"
    );
    builtin_precompiled!(rust, "precompiled_rust.ir2", "precompiled_rust.ft2", "Rust");
    builtin_precompiled!(bash, "precompiled_bash.ir2", "precompiled_bash.ft2", "Bash");
    builtin_precompiled!(json, "precompiled_json.ir2", "precompiled_json.ft2", "JSON");
    builtin_precompiled!(go, "precompiled_go.ir2", "precompiled_go.ft2", "Go");
    builtin_precompiled!(c, "precompiled_c.ir2", "precompiled_c.ft2", "C");
    builtin_precompiled!(sql, "precompiled_sql.ir2", "precompiled_sql.ft2", "SQL");
    builtin_precompiled!(html, "precompiled_html.ir2", "precompiled_html.ft2", "HTML");
    builtin_precompiled!(toml, "precompiled_toml.ir2", "precompiled_toml.ft2", "TOML");
    builtin_precompiled!(hcl, "precompiled_hcl.ir2", "precompiled_hcl.ft2", "HCL");
    builtin_precompiled!(
        asm,
        "precompiled_asm.ir2",
        "precompiled_asm.ft2",
        "Assembly"
    );
    builtin_precompiled!(yaml, "precompiled_yaml.ir2", "precompiled_yaml.ft2", "YAML");
    builtin_precompiled!(
        dockerfile,
        "precompiled_dockerfile.ir2",
        "precompiled_dockerfile.ft2",
        "Dockerfile"
    );
    builtin_precompiled!(ruby, "precompiled_ruby.ir2", "precompiled_ruby.ft2", "Ruby");
    builtin_precompiled!(
        kotlin,
        "precompiled_kotlin.ir2",
        "precompiled_kotlin.ft2",
        "Kotlin"
    );
    builtin_precompiled!(
        swift,
        "precompiled_swift.ir2",
        "precompiled_swift.ft2",
        "Swift"
    );

    pub fn by_name(name: &str) -> Option<Self> {
        match name {
            "json" => Some(Self::json()),
            "bash" => Some(Self::bash()),
            "python" => Some(Self::python()),
            "rust" => Some(Self::rust()),
            "php" => Some(Self::php()),
            "php_only" => Some(Self::php_only()),
            "typescript" => Some(Self::typescript()),
            "javascript" => Some(Self::javascript()),
            "java" => Some(Self::java()),
            "cpp" => Some(Self::cpp()),
            "csharp" => Some(Self::csharp()),
            "go" => Some(Self::go()),
            "c" => Some(Self::c()),
            "sql" => Some(Self::sql()),
            "html" => Some(Self::html()),
            "toml" => Some(Self::toml()),
            "hcl" => Some(Self::hcl()),
            "asm" => Some(Self::asm()),
            "yaml" => Some(Self::yaml()),
            "dockerfile" => Some(Self::dockerfile()),
            "ruby" => Some(Self::ruby()),
            "kotlin" => Some(Self::kotlin()),
            "swift" => Some(Self::swift()),
            _ => None,
        }
    }

    /// Maps a file extension (without leading dot, case-insensitive) to a built-in language key.
    pub fn name_for_extension(ext: &str) -> Option<&'static str> {
        let lower = ext.to_ascii_lowercase();
        match lower.as_str() {
            "rs" => Some("rust"),
            "py" | "pyi" => Some("python"),
            "ts" | "tsx" | "mts" | "cts" => Some("typescript"),
            "js" | "jsx" | "mjs" | "cjs" => Some("javascript"),
            "go" => Some("go"),
            "c" | "h" => Some("c"),
            "cc" | "cpp" | "cxx" | "hh" | "hpp" | "hxx" | "inl" => Some("cpp"),
            "cs" => Some("csharp"),
            "java" => Some("java"),
            "php" | "phtml" => Some("php"),
            "sh" | "bash" | "zsh" => Some("bash"),
            "s" | "asm" => Some("asm"),
            "sql" => Some("sql"),
            "html" | "htm" => Some("html"),
            "json" => Some("json"),
            "toml" => Some("toml"),
            "hcl" | "tf" | "tfvars" => Some("hcl"),
            "yml" | "yaml" => Some("yaml"),
            "dockerfile" => Some("dockerfile"),
            "rb" | "rake" | "gemspec" => Some("ruby"),
            "kt" | "kts" => Some("kotlin"),
            "swift" => Some("swift"),
            _ => None,
        }
    }

    /// Resolves a built-in language from a file extension (without leading dot).
    pub fn from_extension(ext: &str) -> Option<Self> {
        Self::name_for_extension(ext).and_then(Self::by_name)
    }

    /// Resolves a built-in language key from a file path's basename or extension.
    pub fn name_for_path(path: impl AsRef<std::path::Path>) -> Option<&'static str> {
        let path = path.as_ref();
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_ascii_lowercase();
            if lower == "dockerfile"
                || lower.starts_with("dockerfile.")
                || lower == "containerfile"
                || lower.starts_with("containerfile.")
            {
                return Some("dockerfile");
            }
            if matches!(lower.as_str(), "gemfile" | "rakefile" | "guardfile") {
                return Some("ruby");
            }
        }
        path.extension()
            .and_then(|e| e.to_str())
            .and_then(Self::name_for_extension)
    }

    /// Resolves a built-in language from a file path's extension.
    pub fn from_path(path: impl AsRef<std::path::Path>) -> Option<Self> {
        Self::name_for_path(path).and_then(Self::by_name)
    }

    fn builtin_by_raw_ptr(ptr: *const abi::Grammar) -> Option<Self> {
        Self::ALL_NAMES
            .iter()
            .filter_map(|&name| Self::by_name(name))
            .find(|lang| lang.grammar.as_raw_ptr() == ptr)
    }
}

/// Owns a precompiled binary grammar image (`IRONOAK1`) loaded without NFA/DFA or LR(1) compilation.
pub struct PrecompiledGrammar {
    owned: ironoak_grammar::OwnedGrammar,
    has_context_actions: bool,
    fast_tables: OnceLock<Option<ironoak_grammar::OwnedFastTables>>,
}

impl PrecompiledGrammar {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let owned =
            ironoak_grammar::OwnedGrammar::from_bytes(bytes).map_err(|e| Error(e.to_string()))?;
        let validated = Language::from_grammar(&owned)?;
        Ok(Self {
            has_context_actions: validated.has_context_actions,
            owned,
            fast_tables: OnceLock::new(),
        })
    }

    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self, Error> {
        let meta = std::fs::metadata(path.as_ref()).map_err(|e| Error(e.to_string()))?;
        if meta.len() > MAX_PRECOMPILED_FILE_BYTES {
            return Err(Error(
                "precompiled grammar file exceeds maximum size limit".into(),
            ));
        }
        let bytes = std::fs::read(path).map_err(|e| Error(e.to_string()))?;
        Self::from_bytes(&bytes)
    }

    pub fn save(&self, path: impl AsRef<std::path::Path>) -> Result<(), Error> {
        std::fs::write(path, self.owned.to_bytes()).map_err(|e| Error(e.to_string()))
    }

    pub fn language(&self) -> Language<'_> {
        // Tables were validated once during construction; avoid O(N) re-validation per call.
        let grammar = if let Some(prefix) = self.owned.as_prefix_abi() {
            GrammarRef::V5(prefix)
        } else if let Some(ambiguity) = self.owned.as_ambiguity_abi() {
            GrammarRef::V4(ambiguity)
        } else if let Some(context) = self.owned.as_context_abi() {
            GrammarRef::V3(context)
        } else if let Some(mode) = self.owned.as_mode_abi() {
            GrammarRef::V2(mode)
        } else {
            GrammarRef::V1(self.owned.as_abi())
        };
        let fast = self
            .fast_tables
            .get_or_init(|| ironoak_grammar::OwnedFastTables::from_owned(&self.owned));
        Language {
            grammar,
            has_context_actions: self.has_context_actions,
            fast_tables: fast.as_ref().map(|f| f.as_abi()),
        }
    }
}

impl<'g> Language<'g> {
    pub(crate) fn grammar_key(&self) -> usize {
        self.grammar.as_raw_ptr() as usize
    }

    fn schema_fingerprint(self) -> u64 {
        let g = self.grammar.common();
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for v in [g.symbol_count, g.terminal_count, g.nonterminal_count] {
            for b in v.to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        for sym in 0..g.symbol_count {
            if let Some(name) = self.symbol_name(sym) {
                for &b in name.as_bytes() {
                    h ^= u64::from(b);
                    h = h.wrapping_mul(0x0100_0000_01b3);
                }
                h ^= 0xff;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    pub fn from_grammar(grammar: &'g ironoak_grammar::OwnedGrammar) -> Result<Self, Error> {
        // OwnedGrammar is constructed exclusively by `GrammarBuilder::compile` and
        // `OwnedGrammar::from_bytes`, both of which validate all ABI invariants.
        let grammar_ref = if let Some(prefix) = grammar.as_prefix_abi() {
            GrammarRef::V5(prefix)
        } else if let Some(ambiguity) = grammar.as_ambiguity_abi() {
            GrammarRef::V4(ambiguity)
        } else if let Some(context) = grammar.as_context_abi() {
            GrammarRef::V3(context)
        } else if let Some(mode) = grammar.as_mode_abi() {
            GrammarRef::V2(mode)
        } else {
            GrammarRef::V1(grammar.as_abi())
        };
        Ok(Self {
            grammar: grammar_ref,
            has_context_actions: grammar.has_context_actions(),
            fast_tables: None,
        })
    }

    /// Validate a foreign grammar descriptor.
    ///
    /// # Safety
    /// Every table pointer must reference the stated number of initialized entries.
    /// Names must reference readable bytes. All storage must remain immutable and
    /// valid for `'g`. Extensions are trusted native code, not a security sandbox.
    pub unsafe fn from_raw(grammar: &'g abi::Grammar) -> Result<Self, Error> {
        unsafe { Self::validate_common(grammar, abi::ABI_VERSION) }
    }

    /// Validate a foreign ABI2 grammar with immutable mode tables.
    ///
    /// # Safety
    /// The common tables must meet `from_raw` requirements. Mode pointers must
    /// reference the stated number of initialized entries for the same lifetime.
    pub unsafe fn from_mode_raw(grammar: &'g abi::ModeGrammar) -> Result<Self, Error> {
        let _ = unsafe { Self::validate_common(&grammar.common, abi::MODE_ABI_VERSION)? };
        unsafe { Self::validate_mode_tables(grammar)? };
        Ok(Self {
            grammar: GrammarRef::V2(grammar),
            has_context_actions: false,
            fast_tables: None,
        })
    }

    /// Validate a foreign ABI3 grammar with scoped-name tables.
    ///
    /// # Safety
    /// All tables must reference initialized entries and remain valid for `'g`.
    pub unsafe fn from_context_raw(grammar: &'g abi::ContextGrammar) -> Result<Self, Error> {
        let has_context_actions =
            unsafe { Self::validate_context_tables(grammar, abi::CONTEXT_ABI_VERSION)? };
        Ok(Self {
            grammar: GrammarRef::V3(grammar),
            has_context_actions,
            fast_tables: None,
        })
    }

    /// Validate an ABI4 grammar with explicitly bounded ambiguities.
    ///
    /// # Safety
    /// All descriptor tables must reference initialized immutable entries for
    /// the borrow lifetime.
    pub unsafe fn from_ambiguity_raw(grammar: &'g abi::AmbiguityGrammar) -> Result<Self, Error> {
        let has_context_actions =
            unsafe { Self::validate_ambiguity_tables(grammar, abi::AMBIGUITY_ABI_VERSION)? };
        Ok(Self {
            grammar: GrammarRef::V4(grammar),
            has_context_actions,
            fast_tables: None,
        })
    }

    /// Validate an ABI5 grammar with parser-selected prefix tokens.
    ///
    /// # Safety
    /// All descriptor tables must reference initialized immutable entries for
    /// the borrow lifetime. The prefix map must contain one entry per terminal.
    pub unsafe fn from_prefix_raw(grammar: &'g abi::PrefixGrammar) -> Result<Self, Error> {
        let has_context_actions = unsafe {
            Self::validate_ambiguity_tables(&grammar.ambiguity, abi::PREFIX_ABI_VERSION)?
        };
        let context = &grammar.ambiguity.context;
        let modes = &context.modes;
        let common = &modes.common;
        let flags = unsafe { table(common.symbol_flags, common.symbol_count, 1)? };
        if flags.iter().any(|&flag| {
            flag & (abi::SYMBOL_NEWLINE | abi::SYMBOL_INDENT | abi::SYMBOL_DEDENT) != 0
        }) {
            return Err(Error("ABI5 does not support layout grammars".into()));
        }
        let alternatives = unsafe { table(grammar.prefix_alternatives, common.terminal_count, 1)? };
        let classifiers = unsafe { table(context.classifiers, context.classifier_count, 1)? };
        let reductions = unsafe { table(context.reduction_actions, common.production_count, 1)? };
        let mode_actions =
            unsafe { table(modes.mode_actions, modes.mode_count, common.terminal_count)? };
        let mut enabled = false;
        let mut disallowed: Option<Vec<bool>> = None;
        for (raw, alternative) in alternatives.iter().enumerate() {
            if (alternative.symbol == abi::NONE) != (alternative.prefix_bytes == 0)
                || alternative.prefix_bytes == u32::MAX
            {
                return Err(Error("invalid ABI5 prefix entry".into()));
            }
            if alternative.symbol == abi::NONE {
                continue;
            }
            if raw < 2
                || !(2..common.terminal_count).contains(&alternative.symbol)
                || alternative.symbol as usize == raw
            {
                return Err(Error("invalid ABI5 prefix terminals".into()));
            }
            if alternatives[alternative.symbol as usize] != abi::PrefixAlternative::default() {
                return Err(Error("ABI5 prefix entries must be one-step".into()));
            }
            let blocked = disallowed.get_or_insert_with(|| {
                let term_count = common.terminal_count as usize;
                let mut table = vec![false; term_count];
                for (sym, slot) in table.iter_mut().enumerate() {
                    if flags[sym] & !abi::SYMBOL_NAMED != 0 {
                        *slot = true;
                    }
                }
                for &sym in classifiers {
                    table[sym as usize] = true;
                }
                for action in reductions {
                    if action.operation == abi::REDUCE_BIND {
                        table[action.symbol as usize] = true;
                    }
                }
                let default_action = abi::ModeAction::default();
                for row in mode_actions.chunks_exact(term_count) {
                    for (sym, &action) in row.iter().enumerate() {
                        if action != default_action {
                            table[sym] = true;
                        }
                    }
                }
                table
            });
            for symbol in [raw as u32, alternative.symbol] {
                if blocked[symbol as usize] {
                    return Err(Error(
                        "ABI5 prefix terminals must have no lexer or name effects".into(),
                    ));
                }
            }
            enabled = true;
        }
        if !enabled {
            return Err(Error("ABI5 requires at least one prefix entry".into()));
        }
        Ok(Self {
            grammar: GrammarRef::V5(grammar),
            has_context_actions,
            fast_tables: None,
        })
    }

    unsafe fn validate_ambiguity_tables(
        grammar: &'g abi::AmbiguityGrammar,
        version: u32,
    ) -> Result<bool, Error> {
        let context = &grammar.context;
        let modes = &context.modes;
        let common = &modes.common;
        let has_context_actions = unsafe { Self::validate_context_tables(context, version)? };
        let actions = unsafe {
            table(
                common.parse_actions,
                common.state_count,
                common.terminal_count,
            )?
        };
        let lookup = unsafe {
            table(
                grammar.conflict_lookup,
                common.state_count,
                common.terminal_count,
            )?
        };
        let conflicts = unsafe { table(grammar.conflicts, grammar.conflict_count, 1)? };
        let choices = unsafe { table(grammar.choices, grammar.choice_count, 1)? };
        if version == abi::AMBIGUITY_ABI_VERSION
            && (conflicts.is_empty() || grammar.choice_count == 0)
        {
            return Err(Error("ABI4 requires at least one conflict cell".into()));
        }
        if conflicts.is_empty() && !choices.is_empty() {
            return Err(Error("invalid ABI5 empty conflict dimensions".into()));
        }
        let mut expected_lookup = vec![0; lookup.len()];
        let mut seen_choices = std::collections::HashSet::new();
        for (index, cell) in conflicts.iter().enumerate() {
            if cell.state >= common.state_count || cell.terminal >= common.terminal_count {
                return Err(Error("invalid ABI4 conflict cell coordinates".into()));
            }
            let slot =
                cell.state as usize * common.terminal_count as usize + cell.terminal as usize;
            let end = (cell.first_choice as usize)
                .checked_add(cell.choice_count as usize)
                .filter(|&end| end <= choices.len())
                .ok_or_else(|| Error("invalid ABI4 choice range".into()))?;
            if cell.choice_count < 2 || expected_lookup[slot] != 0 {
                return Err(Error("invalid ABI4 conflict cell dimensions".into()));
            }
            expected_lookup[slot] = index as u32 + 1;
            let alternatives = &choices[cell.first_choice as usize..end];
            if alternatives[0] != actions[slot] {
                return Err(Error("invalid ABI4 conflict alternatives".into()));
            }
            let use_set = alternatives.len() > 16;
            if use_set {
                seen_choices.clear();
                seen_choices.reserve(alternatives.len());
            }
            for (choice_index, &action) in alternatives.iter().enumerate() {
                let duplicate = if use_set {
                    !seen_choices.insert(action)
                } else {
                    alternatives[..choice_index].contains(&action)
                };
                if duplicate
                    || action == 0
                    || action == abi::ACCEPT
                    || (action > 0
                        && (action as u32 > common.state_count || cell.terminal == abi::EOF))
                    || (action < 0 && (-i64::from(action) - 1) >= common.production_count as i64)
                {
                    return Err(Error("invalid ABI4 conflict alternatives".into()));
                }
            }
        }
        if lookup != expected_lookup {
            return Err(Error("invalid ABI4 dense conflict lookup".into()));
        }
        Ok(has_context_actions)
    }

    unsafe fn validate_context_tables(
        grammar: &'g abi::ContextGrammar,
        version: u32,
    ) -> Result<bool, Error> {
        let modes = &grammar.modes;
        let g = &modes.common;
        let _ = unsafe { Self::validate_common(g, version)? };
        if grammar.reserved != 0 || modes.reserved != 0 || modes.mode_count > abi::MAX_LEXER_MODES {
            return Err(Error("invalid context grammar dimensions".into()));
        }
        if modes.mode_count > 0 {
            unsafe { Self::validate_mode_tables(modes)? };
        }
        let classifiers = if grammar.classifier_count == 0 {
            &[]
        } else {
            unsafe { table(grammar.classifiers, grammar.classifier_count, 1)? }
        };
        let productions = unsafe { table(g.productions, g.production_count, 1)? };
        let flags = unsafe { table(g.symbol_flags, g.symbol_count, 1)? };
        let mut seen_classifiers = std::collections::HashSet::with_capacity(classifiers.len());
        if classifiers.iter().any(|&symbol| {
            !(2..g.terminal_count).contains(&symbol)
                || flags[symbol as usize] & abi::SYMBOL_SKIP != 0
                || !seen_classifiers.insert(symbol)
        }) {
            return Err(Error("invalid name classifier table".into()));
        }
        let mut has_context_actions = false;
        if grammar.reduction_actions.is_null() || !grammar.reduction_actions.is_aligned() {
            return Err(Error("null or unaligned reduction_actions table".into()));
        }
        let reductions = unsafe { table(grammar.reduction_actions, g.production_count, 1)? };
        for (action, production) in reductions.iter().zip(productions) {
            if action.operation != abi::REDUCE_NONE {
                has_context_actions = true;
            }
            let valid = match action.operation {
                abi::REDUCE_NONE => {
                    action.child_index == 0 && action.symbol == 0 && action.count == 0
                }
                abi::REDUCE_BIND => {
                    action.child_index < production.rhs_len
                        && (2..g.terminal_count).contains(&action.symbol)
                        && flags[action.symbol as usize] & abi::SYMBOL_SKIP == 0
                        && action.count == 0
                }
                abi::REDUCE_POP => {
                    action.child_index == 0
                        && action.symbol == 0
                        && (1..=65535).contains(&action.count)
                }
                _ => false,
            };
            if !valid {
                return Err(Error("invalid name reduction action".into()));
            }
        }
        let scopes = unsafe { table(grammar.scope_actions, g.state_count, g.terminal_count)? };
        let actions = unsafe { table(g.parse_actions, g.state_count, g.terminal_count)? };
        for (&scope, &action) in scopes.iter().zip(actions) {
            if scope != 0 {
                if action <= 0 || action == abi::ACCEPT {
                    return Err(Error("scope action is not attached to a shift".into()));
                }
                has_context_actions = true;
            }
        }
        Ok(has_context_actions)
    }

    unsafe fn validate_mode_tables(grammar: &'g abi::ModeGrammar) -> Result<(), Error> {
        let g = &grammar.common;
        if grammar.mode_count == 0
            || grammar.mode_count > abi::MAX_LEXER_MODES
            || grammar.reserved != 0
        {
            return Err(Error("invalid lexer mode dimensions".into()));
        }
        let starts = unsafe { table(grammar.mode_start_states, grammar.mode_count, 1)? };
        let actions = unsafe { table(grammar.mode_actions, grammar.mode_count, g.terminal_count)? };
        let accepts = unsafe { table(g.lex_accepts, g.lexer_state_count, 1)? };
        let flags = unsafe { table(g.symbol_flags, g.symbol_count, 1)? };
        if starts
            .iter()
            .any(|&s| s >= g.lexer_state_count || accepts[s as usize] != abi::NONE)
            || actions.iter().enumerate().any(|(i, action)| {
                let operation = action.operation & abi::MODE_OPERATION_MASK;
                operation > abi::MODE_BEGIN
                    || (matches!(operation, abi::MODE_PUSH | abi::MODE_SWITCH)
                        && action.target >= grammar.mode_count)
                    || (operation == abi::MODE_ENTER
                        && ((action.target & 0xffff) >= grammar.mode_count
                            || (action.target >> 16) >= grammar.mode_count))
                    || (operation == abi::MODE_BEGIN && action.target > grammar.mode_count)
                    || (operation == abi::MODE_CAPTURE
                        && (action.target >> 29 != 0
                            || (action.target & 255) >= grammar.mode_count
                            || !(2..g.terminal_count).contains(&((action.target >> 8) & 0xffff))
                            || flags[((action.target >> 8) & 0xffff) as usize] & abi::SYMBOL_SKIP
                                != 0))
                    || (!matches!(
                        operation,
                        abi::MODE_PUSH
                            | abi::MODE_SWITCH
                            | abi::MODE_ENTER
                            | abi::MODE_CAPTURE
                            | abi::MODE_BEGIN
                    ) && action.target != 0)
                    || (i % (g.terminal_count as usize) < 2
                        && *action != abi::ModeAction::default())
            })
        {
            return Err(Error("invalid lexer mode tables or actions".into()));
        }
        let _ = flags;
        Ok(())
    }

    unsafe fn validate_common(grammar: &'g abi::Grammar, version: u32) -> Result<Self, Error> {
        if grammar.abi_version != version {
            return Err(Error("grammar ABI version mismatch".into()));
        }
        let g = grammar;
        if g.terminal_count < 2
            || g.nonterminal_count == 0
            || g.terminal_count.checked_add(g.nonterminal_count) != Some(g.symbol_count)
            || g.state_count == 0
            || g.lexer_state_count == 0
            || g.start_symbol < g.terminal_count
            || g.start_symbol >= g.symbol_count
        {
            return Err(Error("invalid grammar dimensions or start symbol".into()));
        }
        // The caller guarantees the allocation lengths. Check values before assembly uses them.
        let transitions = unsafe { table(g.lex_transitions, g.lexer_state_count, 256)? };
        let accepts = unsafe { table(g.lex_accepts, g.lexer_state_count, 1)? };
        let actions = unsafe { table(g.parse_actions, g.state_count, g.terminal_count)? };
        let gotos = unsafe { table(g.parse_gotos, g.state_count, g.nonterminal_count)? };
        if g.productions.is_null() || !g.productions.is_aligned() {
            return Err(Error("null or unaligned productions table".into()));
        }
        let productions = unsafe { table(g.productions, g.production_count, 1)? };
        let flags = unsafe { table(g.symbol_flags, g.symbol_count, 1)? };
        let names = unsafe { table(g.symbol_names, g.symbol_count, 1)? };
        if accepts[0] != abi::NONE
            || transitions
                .iter()
                .any(|&s| s != abi::NONE && s >= g.lexer_state_count)
            || accepts
                .iter()
                .any(|&s| s != abi::NONE && !(2..g.terminal_count).contains(&s))
            || gotos.iter().any(|&s| s != abi::NONE && s >= g.state_count)
            || productions
                .iter()
                .any(|p| !(g.terminal_count..g.symbol_count).contains(&p.lhs))
            || flags.iter().any(|&f| f & !abi::SYMBOL_FLAGS != 0)
            || flags[..2].iter().any(|&f| f & abi::SYMBOL_SKIP != 0)
            || flags[g.terminal_count as usize..]
                .iter()
                .any(|&f| f & abi::SYMBOL_SKIP != 0)
        {
            return Err(Error(
                "invalid lexer, production, goto, or symbol table".into(),
            ));
        }
        let mut layout = [0; 3];
        for (index, &flag) in flags.iter().enumerate() {
            let special = flag & !(abi::SYMBOL_NAMED | abi::SYMBOL_SKIP);
            if special.count_ones() > 1
                || (special != 0
                    && (index < 2
                        || index >= g.terminal_count as usize
                        || flag & abi::SYMBOL_SKIP != 0))
            {
                return Err(Error("invalid layout symbol flags".into()));
            }
            for (count, bit) in
                layout
                    .iter_mut()
                    .zip([abi::SYMBOL_NEWLINE, abi::SYMBOL_INDENT, abi::SYMBOL_DEDENT])
            {
                *count += usize::from(flag & bit != 0);
            }
        }
        if layout != [0, 0, 0] && layout != [1, 1, 1] {
            return Err(Error(
                "layout requires one NEWLINE, INDENT, and DEDENT token".into(),
            ));
        }
        for row in actions.chunks_exact(g.terminal_count as usize) {
            for (col, &action) in row.iter().enumerate() {
                if action == 0 {
                    continue;
                }
                if action == abi::ACCEPT {
                    if col != abi::EOF as usize {
                        return Err(Error("accept action must use EOF".into()));
                    }
                } else if action > 0 {
                    if action as u32 > g.state_count || col == 0 {
                        return Err(Error("invalid shift action".into()));
                    }
                } else if (-(action as i64) - 1) >= g.production_count as i64 {
                    return Err(Error("invalid reduce action".into()));
                }
            }
        }
        for name in names {
            if name.data.is_null() || name.len > u32::MAX as usize {
                return Err(Error("invalid symbol name".into()));
            }
            str::from_utf8(unsafe { slice::from_raw_parts(name.data, name.len) })
                .map_err(|_| Error("symbol names must use UTF-8".into()))?;
        }
        Ok(Self {
            grammar: GrammarRef::V1(grammar),
            has_context_actions: false,
            fast_tables: None,
        })
    }

    pub fn symbol_count(self) -> u32 {
        self.grammar.common().symbol_count
    }

    fn has_ambiguity(self) -> bool {
        self.grammar.ambiguity().is_some()
    }

    pub fn symbol_name(self, symbol: u32) -> Option<&'g str> {
        let g = self.grammar.common();
        if symbol >= g.symbol_count {
            return None;
        }
        // SAFETY: Validation checked all symbol names and UTF-8; `'g` keeps their owner alive.
        unsafe {
            let name = &*g.symbol_names.add(symbol as usize);
            Some(str::from_utf8_unchecked(slice::from_raw_parts(
                name.data, name.len,
            )))
        }
    }

    fn symbol_flags(self) -> &'g [u32] {
        let g = self.grammar.common();
        // SAFETY: Language constructors validate `symbol_flags` for `symbol_count` elements.
        unsafe { raw_slice(g.symbol_flags, g.symbol_count as usize) }
    }

    pub fn symbol_for_name(self, name: &str) -> Option<u32> {
        let count = self.grammar.common().symbol_count;
        (0..count).find(|&sym| self.symbol_name(sym) == Some(name))
    }

    /// Serializes this validated language into the `IRONOAK1` binary image format.
    pub fn to_bytes(self) -> Vec<u8> {
        let g = self.grammar.common();
        let mode_grammar = self.grammar.modes();
        let mode_count = mode_grammar.map_or(0, |m| m.mode_count);
        let mut out = Vec::new();
        out.extend_from_slice(b"IRONOAK1");
        for field in [
            g.abi_version,
            g.symbol_count,
            g.terminal_count,
            g.nonterminal_count,
            g.state_count,
            g.production_count,
            g.lexer_state_count,
            g.start_symbol,
            mode_count,
            g.symbol_count,
        ] {
            out.extend_from_slice(&field.to_le_bytes());
        }
        for id in 0..g.symbol_count {
            out.extend_from_slice(&id.to_le_bytes());
        }
        // SAFETY: Language constructors validated all ABI table pointers, alignments, and counts.
        let (transitions, accepts, actions, gotos, productions) = unsafe {
            (
                raw_slice(g.lex_transitions, g.lexer_state_count as usize * 256),
                raw_slice(g.lex_accepts, g.lexer_state_count as usize),
                raw_slice(
                    g.parse_actions,
                    g.state_count as usize * g.terminal_count as usize,
                ),
                raw_slice(
                    g.parse_gotos,
                    g.state_count as usize * g.nonterminal_count as usize,
                ),
                raw_slice(g.productions, g.production_count as usize),
            )
        };
        for &t in transitions {
            out.extend_from_slice(&t.to_le_bytes());
        }
        for &a in accepts {
            out.extend_from_slice(&a.to_le_bytes());
        }
        for &a in actions {
            out.extend_from_slice(&a.to_le_bytes());
        }
        for &goto in gotos {
            out.extend_from_slice(&goto.to_le_bytes());
        }
        for p in productions {
            out.extend_from_slice(&p.lhs.to_le_bytes());
            out.extend_from_slice(&p.rhs_len.to_le_bytes());
        }
        for &f in self.symbol_flags() {
            out.extend_from_slice(&f.to_le_bytes());
        }
        for sym in 0..g.symbol_count {
            let s = self.symbol_name(sym).unwrap_or("");
            out.extend_from_slice(&(s.len() as u32).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
        }
        if let Some(m) = mode_grammar.filter(|m| m.mode_count != 0) {
            // SAFETY: Validated mode tables match `mode_count` and `terminal_count`.
            let (starts, mode_actions) = unsafe {
                (
                    raw_slice(m.mode_start_states, m.mode_count as usize),
                    raw_slice(
                        m.mode_actions,
                        m.mode_count as usize * g.terminal_count as usize,
                    ),
                )
            };
            for &s in starts {
                out.extend_from_slice(&s.to_le_bytes());
            }
            for a in mode_actions {
                out.extend_from_slice(&a.operation.to_le_bytes());
                out.extend_from_slice(&a.target.to_le_bytes());
            }
        }
        if let Some(context) = self.grammar.context() {
            out.extend_from_slice(&context.classifier_count.to_le_bytes());
            // SAFETY: Validated context tables match classifier, production, and parse dimensions.
            let (classifiers, reductions, scope_actions) = unsafe {
                (
                    raw_slice(context.classifiers, context.classifier_count as usize),
                    raw_slice(context.reduction_actions, g.production_count as usize),
                    raw_slice(
                        context.scope_actions,
                        g.state_count as usize * g.terminal_count as usize,
                    ),
                )
            };
            for &symbol in classifiers {
                out.extend_from_slice(&symbol.to_le_bytes());
            }
            for action in reductions {
                for field in [
                    action.operation,
                    action.child_index,
                    action.symbol,
                    action.count,
                ] {
                    out.extend_from_slice(&field.to_le_bytes());
                }
            }
            for &action in scope_actions {
                out.extend_from_slice(&action.to_le_bytes());
            }
        }
        if let Some(ambiguity) = self.grammar.ambiguity() {
            out.extend_from_slice(&ambiguity.conflict_count.to_le_bytes());
            out.extend_from_slice(&ambiguity.choice_count.to_le_bytes());
            // SAFETY: Validated ambiguity tables match state/terminal, conflict, and choice counts.
            let (lookup, conflicts, choices) = unsafe {
                (
                    raw_slice(
                        ambiguity.conflict_lookup,
                        g.state_count as usize * g.terminal_count as usize,
                    ),
                    raw_slice(ambiguity.conflicts, ambiguity.conflict_count as usize),
                    raw_slice(ambiguity.choices, ambiguity.choice_count as usize),
                )
            };
            for &entry in lookup {
                out.extend_from_slice(&entry.to_le_bytes());
            }
            for cell in conflicts {
                for value in [
                    cell.state,
                    cell.terminal,
                    cell.first_choice,
                    cell.choice_count,
                ] {
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
            for &choice in choices {
                out.extend_from_slice(&choice.to_le_bytes());
            }
        }
        if let Some(prefix) = self.grammar.prefix() {
            // SAFETY: Validated prefix alternatives table has `terminal_count` entries.
            for alternative in
                unsafe { raw_slice(prefix.prefix_alternatives, g.terminal_count as usize) }
            {
                out.extend_from_slice(&alternative.symbol.to_le_bytes());
                out.extend_from_slice(&alternative.prefix_bytes.to_le_bytes());
            }
        }
        out
    }
}

/// # Safety
/// `len` must be 0, or `ptr` must be valid for reads of `len` properly aligned `T` values for `'a`.
#[inline]
unsafe fn raw_slice<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
    if len == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(ptr, len) }
    }
}

unsafe fn table<'a, T>(ptr: *const T, rows: u32, columns: u32) -> Result<&'a [T], Error> {
    let len = (rows as usize)
        .checked_mul(columns as usize)
        .filter(|&n| n <= isize::MAX as usize / size_of::<T>())
        .ok_or_else(|| Error("grammar table is too large".into()))?;
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() || !ptr.is_aligned() {
        return Err(Error("null or unaligned grammar table".into()));
    }
    Ok(unsafe { slice::from_raw_parts(ptr, len) })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub nodes: u32,
    pub stack: u32,
    pub tokens: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            nodes: 65_536,
            stack: 16_384,
            tokens: 65_536,
        }
    }
}

impl Limits {
    /// Computes proportional arena limits for a source buffer of `len` bytes.
    pub fn for_source_len(len: usize) -> Self {
        let default = Self::default();
        if len <= 16_384 {
            return default;
        }
        Self {
            nodes: len
                .saturating_mul(4)
                .clamp(default.nodes as usize, MAX_AUTO_NODES) as u32,
            stack: (len / 2).clamp(default.stack as usize, MAX_AUTO_STACK) as u32,
            tokens: len
                .saturating_mul(2)
                .clamp(default.tokens as usize, MAX_AUTO_TOKENS) as u32,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    /// Bytes inspected by the DFA, including lookahead and repeated inspection.
    pub lexed_bytes: u32,
    /// Cached tokens consumed, including skipped tokens.
    pub reused_tokens: u32,
    pub errors: u32,
}

pub struct Parser<'g> {
    id: u64,
    generation: u64,
    language: Language<'g>,
    has_layout: bool,
    auto_grow: bool,
    nodes: Vec<Node>,
    node_capacity: usize,
    stack: Vec<abi::StackEntry>,
    tokens: Vec<abi::Token>,
    name_bindings: Vec<abi::NameBinding>,
    name_scopes: Vec<u32>,
    ambiguity_decisions: Vec<abi::AmbiguityDecision>,
    ambiguity_attempt_capacity: u32,
    token_count: u32,
    previous_source: Option<Arc<String>>,
    prefix_snaps: Vec<PrefixSnapshot>,
    prefix_snap_count: u32,
}

fn try_grow_vec<T: Clone>(vec: &mut Vec<T>, target: usize, value: T) -> bool {
    let Some(additional) = target.checked_sub(vec.len()) else {
        return true;
    };
    if additional == 0 {
        return true;
    }
    if vec.try_reserve_exact(additional).is_err() {
        return false;
    }
    vec.resize(target, value);
    true
}

impl<'g> Parser<'g> {
    pub fn new(language: Language<'g>) -> Self {
        let mut parser = Self::with_limits(language, Limits::default());
        parser.auto_grow = true;
        parser
    }

    pub fn with_limits(language: Language<'g>, limits: Limits) -> Self {
        Self::with_ambiguity_bounds(language, limits, limits.stack, limits.tokens)
    }

    /// Set separate bounds for ABI4 and ABI5 branches and full parse attempts.
    pub fn with_ambiguity_bounds(
        language: Language<'g>,
        limits: Limits,
        decision_capacity: u32,
        attempt_capacity: u32,
    ) -> Self {
        let node_capacity = limits.nodes as usize;
        let has_context = language.grammar.context().is_some();
        let terminal_count = language.grammar.common().terminal_count as usize;
        let has_layout = language.symbol_flags()[..terminal_count]
            .iter()
            .skip(2)
            .any(|&f| (f & abi::SYMBOL_NEWLINE) != 0);
        Self {
            id: NEXT_PARSER_ID.fetch_add(1, Ordering::Relaxed),
            generation: 0,
            language,
            has_layout,
            auto_grow: false,
            nodes: Vec::with_capacity(node_capacity),
            node_capacity,
            stack: vec![abi::StackEntry::default(); limits.stack as usize],
            tokens: vec![abi::Token::default(); limits.tokens as usize],
            name_bindings: if has_context {
                vec![abi::NameBinding::default(); limits.tokens as usize]
            } else {
                Vec::new()
            },
            name_scopes: if has_context {
                vec![0; limits.stack as usize]
            } else {
                Vec::new()
            },
            ambiguity_decisions: if language.has_ambiguity() {
                vec![abi::AmbiguityDecision::default(); decision_capacity as usize]
            } else {
                Vec::new()
            },
            ambiguity_attempt_capacity: attempt_capacity,
            token_count: 0,
            previous_source: None,
            prefix_snaps: Vec::new(),
            prefix_snap_count: 0,
        }
    }

    /// Parse without reusing tokens from an earlier source.
    pub fn parse(&mut self, source: &str) -> Result<Tree<'g>, Error> {
        self.run(source, None)
    }

    /// Reuse the unaffected token prefix after one verified UTF-8 byte edit.
    /// ABI4 and ABI5 always use fresh lexing.
    /// LR parsing and node construction run again. Node IDs are not stable.
    pub fn reparse(&mut self, source: &str, edit: Edit) -> Result<Tree<'g>, Error> {
        let old = self
            .previous_source
            .as_deref()
            .map(String::as_str)
            .ok_or_else(|| Error("reparse requires a successful earlier parse".into()))?;
        let start = edit.start_byte as usize;
        let old_end = edit.old_end_byte as usize;
        let new_end = edit.new_end_byte as usize;
        if start > old_end
            || start > new_end
            || old.get(..start).is_none()
            || old.get(old_end..).is_none()
            || source.get(..start).is_none()
            || source.get(new_end..).is_none()
            || old[..start] != source[..start]
            || old[old_end..] != source[new_end..]
        {
            return Err(Error(
                "edit does not describe the source change or splits UTF-8".into(),
            ));
        }
        self.run(source, Some(edit))
    }

    /// Reclaim the worker thread's recycled node arena back into `self` and drop
    /// stale incremental state (`previous_source`, `prefix_snaps`) so persistent
    /// parallel workers don't churn arenas across batches or retain old files.
    pub(crate) fn reclaim_for_parallel_reuse(&mut self) {
        self.previous_source = None;
        self.token_count = 0;
        self.prefix_snap_count = 0;
        if self.nodes.capacity() < self.node_capacity {
            let _ = RECYCLED_ARENA.try_with(|slot| {
                if let Ok(mut recycled) = slot.try_borrow_mut()
                    && recycled.nodes.capacity() >= self.node_capacity
                {
                    self.nodes = std::mem::take(&mut recycled.nodes);
                    recycled.owner_id = 0;
                    recycled.generation = 0;
                }
            });
        }
    }

    fn ensure_auto_capacity_for_source(&mut self, source_len: usize) -> Result<(), Error> {
        let target = Limits::for_source_len(source_len);
        let has_context = self.language.grammar.context().is_some();
        let has_ambiguity = self.language.has_ambiguity();
        if self.node_capacity < target.nodes as usize {
            let target_nodes = target.nodes as usize;
            if target_nodes
                .checked_mul(size_of::<Node>())
                .is_none_or(|bytes| bytes > isize::MAX as usize)
            {
                return Err(Error("node arena capacity overflows address space".into()));
            }
            self.node_capacity = target_nodes;
        }
        if self.stack.len() < target.stack as usize
            && !try_grow_vec(
                &mut self.stack,
                target.stack as usize,
                abi::StackEntry::default(),
            )
        {
            return Err(Error("parse stack allocation failed".into()));
        }
        if self.tokens.len() < target.tokens as usize
            && !try_grow_vec(
                &mut self.tokens,
                target.tokens as usize,
                abi::Token::default(),
            )
        {
            return Err(Error("token arena allocation failed".into()));
        }
        if has_context {
            if self.name_bindings.len() < target.tokens as usize
                && !try_grow_vec(
                    &mut self.name_bindings,
                    target.tokens as usize,
                    abi::NameBinding::default(),
                )
            {
                return Err(Error("name binding arena allocation failed".into()));
            }
            if self.name_scopes.len() < target.stack as usize
                && !try_grow_vec(&mut self.name_scopes, target.stack as usize, 0)
            {
                return Err(Error("name scope arena allocation failed".into()));
            }
        }
        if has_ambiguity {
            let target_decisions = (target.stack as usize).min(MAX_AUTO_DECISIONS);
            if self.ambiguity_decisions.len() < target_decisions
                && !try_grow_vec(
                    &mut self.ambiguity_decisions,
                    target_decisions,
                    abi::AmbiguityDecision::default(),
                )
            {
                return Err(Error("ambiguity decision arena allocation failed".into()));
            }
            let target_attempts = target.tokens.min(MAX_AUTO_ATTEMPTS);
            if self.ambiguity_attempt_capacity < target_attempts {
                self.ambiguity_attempt_capacity = target_attempts;
            }
        }
        Ok(())
    }

    fn try_grow_for_status(&mut self, status: u32, ambiguity: &abi::AmbiguityState) -> bool {
        if !self.auto_grow {
            return false;
        }
        match status {
            abi::NODE_CAPACITY => {
                if self.node_capacity >= MAX_AUTO_NODES {
                    return false;
                }
                let next = self
                    .node_capacity
                    .saturating_mul(2)
                    .clamp(65_536, MAX_AUTO_NODES);
                if next <= self.node_capacity {
                    return false;
                }
                self.nodes.clear();
                if self.nodes.try_reserve_exact(next).is_err() {
                    return false;
                }
                self.node_capacity = next;
                true
            }
            abi::STACK_CAPACITY => {
                if self.stack.len() >= MAX_AUTO_STACK {
                    return false;
                }
                let next = self
                    .stack
                    .len()
                    .saturating_mul(2)
                    .clamp(16_384, MAX_AUTO_STACK);
                if next <= self.stack.len() {
                    return false;
                }
                try_grow_vec(&mut self.stack, next, abi::StackEntry::default())
            }
            abi::TOKEN_CAPACITY => {
                if self.tokens.len() >= MAX_AUTO_TOKENS {
                    return false;
                }
                let next = self
                    .tokens
                    .len()
                    .saturating_mul(2)
                    .clamp(65_536, MAX_AUTO_TOKENS);
                if next <= self.tokens.len() {
                    return false;
                }
                try_grow_vec(&mut self.tokens, next, abi::Token::default())
            }
            abi::NAME_BINDING_CAPACITY => {
                if self.name_bindings.len() >= MAX_AUTO_TOKENS {
                    return false;
                }
                let next = self
                    .name_bindings
                    .len()
                    .saturating_mul(2)
                    .clamp(65_536, MAX_AUTO_TOKENS);
                if next <= self.name_bindings.len() {
                    return false;
                }
                try_grow_vec(&mut self.name_bindings, next, abi::NameBinding::default())
            }
            abi::NAME_SCOPE_CAPACITY => {
                if self.name_scopes.len() >= MAX_AUTO_STACK {
                    return false;
                }
                let next = self
                    .name_scopes
                    .len()
                    .saturating_mul(2)
                    .clamp(16_384, MAX_AUTO_STACK);
                if next <= self.name_scopes.len() {
                    return false;
                }
                try_grow_vec(&mut self.name_scopes, next, 0)
            }
            abi::AMBIGUITY_CAPACITY => {
                // Check decision-slot exhaustion BEFORE attempt/restart caps so
                // running out of decision slots on the final attempt grows the
                // decision table instead of triggering fallback on a valid file.
                if ambiguity.active_depth >= ambiguity.decision_capacity {
                    if self.ambiguity_decisions.len() >= MAX_AUTO_DECISIONS {
                        return false;
                    }
                    let next = self
                        .ambiguity_decisions
                        .len()
                        .saturating_mul(2)
                        .clamp(16_384, MAX_AUTO_DECISIONS);
                    if next <= self.ambiguity_decisions.len() {
                        return false;
                    }
                    return try_grow_vec(
                        &mut self.ambiguity_decisions,
                        next,
                        abi::AmbiguityDecision::default(),
                    );
                }
                false
            }
            _ => false,
        }
    }

    fn run(&mut self, source: &str, mut edit: Option<Edit>) -> Result<Tree<'g>, Error> {
        if source.len() > u32::MAX as usize {
            return Err(Error("source exceeds the 32-bit byte-offset limit".into()));
        }
        if self.auto_grow {
            self.ensure_auto_capacity_for_source(source.len())?;
        }
        let has_ambiguity = self.language.has_ambiguity();
        let has_context = self.language.grammar.context().is_some();
        let mut nodes_intact = false;
        if self.nodes.capacity() < self.node_capacity {
            let _ = RECYCLED_ARENA.try_with(|slot| {
                if let Ok(mut recycled) = slot.try_borrow_mut()
                    && recycled.nodes.capacity() >= self.node_capacity
                {
                    nodes_intact =
                        recycled.owner_id == self.id && recycled.generation == self.generation;
                    self.nodes = std::mem::take(&mut recycled.nodes);
                    recycled.owner_id = 0;
                    recycled.generation = 0;
                }
            });
            if self.nodes.capacity() < self.node_capacity {
                let mut fresh = Vec::new();
                fresh
                    .try_reserve_exact(self.node_capacity)
                    .map_err(|_| Error("node arena allocation failed".into()))?;
                self.nodes = fresh;
            }
        }
        let capture_eligible = source.len() >= 4096;
        if capture_eligible
            && self.prefix_snaps.len() < MAX_PREFIX_SNAPS
            && !try_grow_vec(
                &mut self.prefix_snaps,
                MAX_PREFIX_SNAPS,
                PrefixSnapshot::default(),
            )
        {
            return Err(Error("prefix snapshot buffer allocation failed".into()));
        }
        let capture_stride = ((source.len() / 220) as u32).clamp(256, 4096);
        let mode_kind = if has_ambiguity {
            3
        } else if has_context {
            2
        } else if self.language.grammar.modes().is_some() {
            1
        } else {
            0
        };
        let max_full_restarts = if has_ambiguity {
            (MAX_AUTO_FULL_RESTART_BYTES / source.len().max(1)).clamp(
                MIN_AUTO_FULL_RESTARTS as usize,
                MAX_AUTO_FULL_RESTARTS as usize,
            ) as u32
        } else {
            0
        };
        let resume_reserved0 = u64::from(has_context && !self.language.has_context_actions)
            | (u64::from(max_full_restarts) << 32);
        let mut ambiguity_fallback = false;
        let mut retries = 0usize;
        let (context, resume) = loop {
            let active_mode_kind = if ambiguity_fallback { 4 } else { mode_kind };
            let mut context = abi::Context {
                grammar: self.language.grammar.as_raw_ptr(),
                source: source.as_ptr(),
                source_len: source.len() as u64,
                nodes: self.nodes.as_mut_ptr(),
                node_capacity: self.node_capacity as u32,
                node_count: 0,
                stack: self.stack.as_mut_ptr(),
                stack_capacity: self.stack.len() as u32,
                stack_len: 0,
                tokens: self.tokens.as_mut_ptr(),
                token_capacity: self.tokens.len() as u32,
                token_count: if edit.is_some() && !has_ambiguity && !self.has_layout {
                    self.token_count
                } else {
                    0
                },
                root: abi::NONE,
                error_count: 0,
                status: 0,
                lexed_bytes: 0,
                reused_tokens: 0,
                last_error_byte: abi::NONE,
            };
            if let Some(active_edit) = edit.filter(|_| !has_ambiguity && !self.has_layout) {
                context.source_len = self.previous_source.as_ref().unwrap().len() as u64;
                // Source bytes are not read during cache invalidation.
                let status = unsafe { abi::ironoak_invalidate(&mut context, &active_edit) };
                if status != abi::OK {
                    self.token_count = 0;
                    self.previous_source = None;
                    self.prefix_snap_count = 0;
                    return Err(runtime_error(status));
                }
                context.source_len = source.len() as u64;
            }
            let saved_valid_tokens = context.token_count;
            // Buffers are disjoint, initialized, and correctly sized. Tables were validated.
            let mut names = abi::NameState {
                bindings: self.name_bindings.as_mut_ptr(),
                binding_capacity: self.name_bindings.len() as u32,
                binding_count: 0,
                scopes: self.name_scopes.as_mut_ptr(),
                scope_capacity: self.name_scopes.len() as u32,
                scope_count: 0,
            };
            let mut ambiguity = abi::AmbiguityState {
                decisions: self.ambiguity_decisions.as_mut_ptr(),
                decision_capacity: self.ambiguity_decisions.len() as u32,
                decision_count: 0,
                active_depth: 0,
                attempt_capacity: self.ambiguity_attempt_capacity,
                attempts: 0,
                reserved: 0,
            };
            let mut resume = ResumeControl {
                snaps: if capture_eligible {
                    self.prefix_snaps.as_mut_ptr()
                } else {
                    std::ptr::null_mut()
                },
                snap_cap: if capture_eligible {
                    MAX_PREFIX_SNAPS as u32
                } else {
                    0
                },
                snap_count: 0,
                capture_stride,
                next_capture_tok: capture_stride,
                last_snap_tok: 0,
                max_lookahead: 0,
                resume_active: 0,
                resume_snap_idx: 0,
                resume_reused_tokens: 0,
                resume_is_layout: u32::from(self.has_layout),
                reserved0: resume_reserved0,
                reserved1: self
                    .language
                    .fast_tables
                    .map_or(0, |ft| ft as *const ironoak_grammar::FastTablesAbi as u64),
            };
            if let Some(active_edit) = edit
                && nodes_intact
                && capture_eligible
                && self.prefix_snap_count > 0
            {
                // Compute the exact safe token prefix with NEON ironoak_invalidate lazily on reparse.
                let safe_prefix_tokens = if !has_ambiguity && !self.has_layout {
                    saved_valid_tokens
                } else {
                    let mut probe = abi::Context {
                        source_len: self.previous_source.as_ref().unwrap().len() as u64,
                        token_count: self.token_count,
                        ..context
                    };
                    if unsafe { abi::ironoak_invalidate(&mut probe, &active_edit) } == abi::OK {
                        probe.token_count
                    } else {
                        0
                    }
                };
                let count = (self.prefix_snap_count as usize).min(self.prefix_snaps.len());
                let mut best_idx = None;
                for i in (0..count).rev() {
                    let s = &self.prefix_snaps[i];
                    if s.tok_idx <= safe_prefix_tokens
                        && s.src_pos < active_edit.start_byte
                        && s.tok_idx < self.tokens.len() as u32
                        && s.stack_len >= 1
                        && (s.stack_len as usize) <= MAX_SNAP_STACK
                        && (s.stack_len as usize) <= self.stack.len()
                        && s.node_count <= self.node_capacity as u32
                        && s.node_count <= self.nodes.len() as u32
                        && s.binding_count <= self.name_bindings.len() as u32
                        && s.decision_count <= self.ambiguity_decisions.len() as u32
                    {
                        best_idx = Some(i);
                        break;
                    }
                }
                if let Some(idx) = best_idx {
                    let snap = self.prefix_snaps[idx];
                    let slen = snap.stack_len as usize;
                    self.stack[..slen].copy_from_slice(&snap.stack[..slen]);
                    for entry in &snap.stack[1..slen] {
                        if let Some(node) = self.nodes.get_mut(entry.node as usize) {
                            node.next_sibling = abi::NONE;
                            node.parent = abi::NONE;
                        }
                    }
                    if has_ambiguity {
                        context.token_count = snap.tok_idx;
                        ambiguity.decision_count = snap.decision_count;
                        ambiguity.active_depth = snap.decision_count;
                    } else if self.has_layout {
                        context.token_count = snap.tok_idx;
                    }
                    resume.snap_count = (idx + 1) as u32;
                    resume.next_capture_tok = snap.tok_idx.saturating_add(capture_stride);
                    resume.resume_active = 1;
                    resume.resume_snap_idx = idx as u32;
                    resume.resume_reused_tokens = if has_ambiguity || self.has_layout {
                        0
                    } else {
                        snap.tok_idx
                    };
                }
            }
            let mut status = unsafe {
                ironoak_parse_with_resume(
                    &mut context,
                    if has_context {
                        &mut names as *mut abi::NameState
                    } else {
                        std::ptr::null_mut()
                    },
                    if has_ambiguity {
                        &mut ambiguity as *mut abi::AmbiguityState
                    } else {
                        std::ptr::null_mut()
                    },
                    active_mode_kind,
                    &mut resume as *mut ResumeControl,
                )
            };
            if status == STATUS_RESUME_FALLBACK {
                context.node_count = 0;
                context.stack_len = 0;
                context.token_count = saved_valid_tokens;
                context.root = abi::NONE;
                context.error_count = 0;
                context.status = 0;
                context.lexed_bytes = 0;
                context.reused_tokens = 0;
                context.last_error_byte = abi::NONE;
                ambiguity.decision_count = 0;
                ambiguity.active_depth = 0;
                ambiguity.attempts = 0;
                ambiguity.reserved = 0;
                resume.resume_active = 0;
                resume.snap_count = 0;
                resume.next_capture_tok = capture_stride;
                resume.last_snap_tok = 0;
                resume.max_lookahead = 0;
                status = unsafe {
                    ironoak_parse_with_resume(
                        &mut context,
                        if has_context {
                            &mut names as *mut abi::NameState
                        } else {
                            std::ptr::null_mut()
                        },
                        if has_ambiguity {
                            &mut ambiguity as *mut abi::AmbiguityState
                        } else {
                            std::ptr::null_mut()
                        },
                        active_mode_kind,
                        &mut resume as *mut ResumeControl,
                    )
                };
            }
            if status == abi::OK {
                break (context, resume);
            }
            if retries < MAX_PARSE_RETRIES && self.try_grow_for_status(status, &ambiguity) {
                retries += 1;
                edit = None;
                nodes_intact = false;
                self.nodes.clear();
                self.token_count = 0;
                self.prefix_snap_count = 0;
                continue;
            }
            if retries < MAX_PARSE_RETRIES
                && self.auto_grow
                && has_ambiguity
                && !ambiguity_fallback
                && status == abi::AMBIGUITY_CAPACITY
                && ambiguity.active_depth < ambiguity.decision_capacity
            {
                retries += 1;
                ambiguity_fallback = true;
                edit = None;
                nodes_intact = false;
                self.nodes.clear();
                self.token_count = 0;
                self.prefix_snap_count = 0;
                continue;
            }
            self.nodes.clear();
            self.token_count = 0;
            self.previous_source = None;
            self.prefix_snap_count = 0;
            return Err(runtime_error(status));
        };
        self.token_count = context.token_count;
        self.prefix_snap_count = if capture_eligible && context.error_count == 0 {
            resume.snap_count
        } else {
            0
        };
        self.generation = self.generation.wrapping_add(1);
        let shared_source = if let Some(mut prev) = self.previous_source.take()
            && let Some(prev_buf) = Arc::get_mut(&mut prev)
        {
            prev_buf.clear();
            prev_buf.push_str(source);
            prev
        } else {
            let mut tree_source = String::new();
            let _ = RECYCLED_ARENA.try_with(|slot| {
                if let Ok(mut recycled) = slot.try_borrow_mut() {
                    tree_source = std::mem::take(&mut recycled.source);
                }
            });
            tree_source.clear();
            tree_source.push_str(source);
            Arc::new(tree_source)
        };
        self.previous_source = Some(Arc::clone(&shared_source));
        let mut nodes = std::mem::take(&mut self.nodes);
        let node_count = context.node_count as usize;
        if node_count > self.node_capacity
            || node_count > nodes.capacity()
            || (context.root as usize) >= node_count
        {
            nodes.clear();
            self.nodes = nodes;
            self.token_count = 0;
            self.previous_source = None;
            self.prefix_snap_count = 0;
            return Err(Error("runtime produced invalid root or node count".into()));
        }
        // SAFETY: The assembly runtime initializes every `Node` in `0..node_count`
        // (and when resuming from a PrefixSnapshot, `0..snap.node_count` was already
        // initialized because `snap.node_count <= self.nodes.len()` was verified above).
        unsafe {
            nodes.set_len(node_count);
        }
        Ok(Tree {
            language: self.language,
            source: Some(shared_source),
            nodes,
            node_count,
            arena_owner: (self.id, self.generation),
            root: context.root,
            statistics: Statistics {
                lexed_bytes: context.lexed_bytes,
                reused_tokens: context.reused_tokens,
                errors: context.error_count,
            },
            line_starts: OnceLock::new(),
        })
    }
}

fn runtime_error(status: u32) -> Error {
    Error(
        match status {
            abi::INVALID_ABI => "grammar ABI version mismatch",
            abi::INVALID_ARGUMENT => "invalid runtime argument",
            abi::NODE_CAPACITY => "node arena exhausted; increase Limits.nodes",
            abi::STACK_CAPACITY => "parse stack exhausted; increase Limits.stack",
            abi::TOKEN_CAPACITY => "token arena exhausted; increase Limits.tokens",
            abi::INVALID_TABLE => "invalid grammar table or token cache",
            abi::MODE_CAPACITY => "lexer mode stack or delimiter depth exhausted",
            abi::NAME_BINDING_CAPACITY => "name binding capacity exhausted; increase Limits.tokens",
            abi::NAME_SCOPE_CAPACITY => "name scope capacity exhausted; increase Limits.stack",
            abi::AMBIGUITY_CAPACITY => "ambiguity decision or attempt capacity exhausted",
            _ => "unknown assembly runtime status",
        }
        .into(),
    )
}

/// Zero-based line (`row`) and byte-offset-in-line (`column`) coordinate.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    pub row: usize,
    pub column: usize,
}

pub struct Tree<'g> {
    language: Language<'g>,
    source: Option<Arc<String>>,
    nodes: Vec<Node>,
    node_count: usize,
    arena_owner: (u64, u64),
    root: u32,
    statistics: Statistics,
    line_starts: OnceLock<Vec<usize>>,
}

impl Drop for Tree<'_> {
    fn drop(&mut self) {
        let nodes = std::mem::take(&mut self.nodes);
        self.node_count = 0;
        let owner = self.arena_owner;
        let recycled_source = self.source.take().and_then(|s| Arc::try_unwrap(s).ok());
        recycle_arena(nodes, owner, recycled_source);
    }
}

impl<'g> Tree<'g> {
    /// Releases unused node-arena slack so long-lived [`Tree`] collections do not retain
    /// full `Limits::nodes` allocations per tree.
    pub fn shrink_to_fit(&mut self) {
        self.nodes.truncate(self.node_count);
        self.nodes.shrink_to_fit();
        self.arena_owner = (0, 0);
    }

    /// Copies the active nodes into an exact-sized vector and returns the oversized
    /// arena buffer immediately to this thread's recycle slot for the next parse.
    pub(crate) fn compact_and_recycle(&mut self) {
        if self.nodes.capacity() > self.node_count.saturating_mul(2).saturating_add(256) {
            let compact = self.nodes[..self.node_count].to_vec();
            let old = std::mem::replace(&mut self.nodes, compact);
            let owner = self.arena_owner;
            self.arena_owner = (0, 0);
            recycle_arena(old, owner, None);
        }
    }
    pub fn root(&self) -> NodeRef<'_, 'g> {
        NodeRef {
            tree: self,
            id: self.root,
        }
    }

    pub fn walk(&self) -> TreeCursor<'_, 'g> {
        self.root().walk()
    }

    fn line_starts(&self) -> &[usize] {
        self.line_starts.get_or_init(|| {
            let mut starts = vec![0usize];
            for (idx, b) in self.source().bytes().enumerate() {
                if b == b'\n' {
                    starts.push(idx + 1);
                }
            }
            starts
        })
    }

    pub fn line_count(&self) -> usize {
        self.line_starts().len()
    }

    /// Converts a byte offset into a zero-based `(row, column)` [`Point`] in `O(log lines)`.
    pub fn point_for_byte(&self, byte: usize) -> Point {
        let clamped = byte.min(self.source().len());
        let starts = self.line_starts();
        let row = starts
            .partition_point(|&start| start <= clamped)
            .saturating_sub(1);
        Point {
            row,
            column: clamped - starts[row],
        }
    }

    /// Converts a zero-based `(row, column)` [`Point`] into a byte offset.
    pub fn byte_for_point(&self, point: Point) -> Option<usize> {
        let starts = self.line_starts();
        let line_start = *starts.get(point.row)?;
        let line_end = starts
            .get(point.row + 1)
            .map_or(self.source().len(), |&next| next.saturating_sub(1));
        let offset = line_start.checked_add(point.column)?;
        (offset <= line_end).then_some(offset)
    }

    pub fn query_kind(&self, kind: &str) -> impl Iterator<Item = NodeRef<'_, 'g>> {
        let target_symbol = self.language.symbol_for_name(kind);
        self.nodes()
            .iter()
            .enumerate()
            .filter(move |(_, node)| Some(node.symbol) == target_symbol)
            .map(move |(id, _)| NodeRef {
                tree: self,
                id: id as u32,
            })
    }

    /// Executes a compiled S-expression [`Query`] over this syntax tree in preorder.
    pub fn query<'a>(&'a self, query: &'a Query) -> Vec<QueryMatch<'a, 'g>> {
        if query.grammar_key != self.language.grammar_key()
            && query.schema_fingerprint != self.language.schema_fingerprint()
        {
            return Vec::new();
        }
        let nodes = self.nodes();
        if nodes.is_empty() || (self.root as usize) >= nodes.len() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        let mut captures = Vec::new();
        let mut eff_stack = Vec::new();
        let mut cursor = self.walk();
        let mut remaining_nodes = nodes.len();
        let use_dispatch = query.patterns.len() > 4;
        'walk: loop {
            if remaining_nodes == 0 {
                break;
            }
            remaining_nodes -= 1;
            let node_id = cursor.current;
            let Some(node) = nodes.get(node_id as usize) else {
                break;
            };
            if use_dispatch {
                let by_sym = query
                    .patterns_by_symbol
                    .get(&node.symbol)
                    .map_or(&[][..], Vec::as_slice);
                let any_named = if node.flags & NODE_NAMED != 0 {
                    query.any_named_patterns.as_slice()
                } else {
                    &[]
                };
                let (mut si, mut ai) = (0usize, 0usize);
                while let Some(pattern_index) =
                    next_pattern_match(by_sym, any_named, &mut si, &mut ai)
                {
                    let pattern = &query.patterns[pattern_index];
                    if query.match_node(self, node_id, pattern, &mut captures, &mut eff_stack) {
                        if matches.len() >= MAX_QUERY_MATCHES {
                            break 'walk;
                        }
                        matches.push(QueryMatch {
                            pattern_index,
                            root: NodeRef {
                                tree: self,
                                id: node_id,
                            },
                            captures: std::mem::take(&mut captures),
                        });
                    }
                }
            } else {
                for (pattern_index, pattern) in query.patterns.iter().enumerate() {
                    if query.match_node(self, node_id, pattern, &mut captures, &mut eff_stack) {
                        if matches.len() >= MAX_QUERY_MATCHES {
                            break 'walk;
                        }
                        matches.push(QueryMatch {
                            pattern_index,
                            root: NodeRef {
                                tree: self,
                                id: node_id,
                            },
                            captures: std::mem::take(&mut captures),
                        });
                    }
                }
            }
            if !cursor.step_preorder() {
                break;
            }
        }
        matches
    }

    pub fn source(&self) -> &str {
        self.source.as_deref().map_or("", String::as_str)
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes[..self.node_count]
    }

    pub fn statistics(&self) -> Statistics {
        self.statistics
    }

    pub fn errors(&self) -> impl Iterator<Item = NodeRef<'_, 'g>> {
        self.nodes()
            .iter()
            .enumerate()
            .filter(|(_, node)| node.flags & NODE_ERROR != 0 && node.symbol == abi::ERROR)
            .map(|(id, _)| NodeRef {
                tree: self,
                id: id as u32,
            })
    }

    /// Format all nodes without recursion, including anonymous punctuation.
    pub fn sexp(&self) -> String {
        use std::fmt::Write;
        let nodes = self.nodes();
        if nodes.is_empty() || (self.root as usize) >= nodes.len() {
            return String::new();
        }
        let mut output =
            String::with_capacity(nodes.len().saturating_mul(4).min(MAX_SEXP_PREALLOC_BYTES));
        let mut pending = vec![(self.root, false)];
        let mut children = Vec::new();
        let mut remaining_opens = nodes.len();
        let mut remaining_children = nodes.len();
        while let Some((id, close)) = pending.pop() {
            if close {
                output.push(')');
                continue;
            }
            if remaining_opens == 0 {
                continue;
            }
            let Some(node) = nodes.get(id as usize) else {
                continue;
            };
            remaining_opens -= 1;
            if !output.is_empty() && !output.ends_with('(') {
                output.push(' ');
            }
            output.push('(');
            let name = self.language.symbol_name(node.symbol).unwrap_or("?");
            if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                output.push_str(name);
            } else {
                let _ = write!(output, "{name:?}");
            }
            pending.push((id, true));
            children.clear();
            let mut child = node.first_child;
            while child != abi::NONE && remaining_children > 0 {
                let Some(child_node) = nodes.get(child as usize) else {
                    break;
                };
                remaining_children -= 1;
                children.push(child);
                child = child_node.next_sibling;
            }
            pending.extend(children.iter().rev().map(|&id| (id, false)));
        }
        output
    }
}

#[derive(Clone, Copy)]
pub struct NodeRef<'t, 'g> {
    tree: &'t Tree<'g>,
    id: u32,
}

impl<'t, 'g> NodeRef<'t, 'g> {
    pub fn id(self) -> u32 {
        self.id
    }

    pub fn data(self) -> &'t Node {
        &self.tree.nodes[self.id as usize]
    }

    pub fn kind(self) -> &'g str {
        self.tree
            .language
            .symbol_name(self.data().symbol)
            .unwrap_or("?")
    }

    pub fn byte_range(self) -> std::ops::Range<usize> {
        self.data().start_byte as usize..self.data().end_byte as usize
    }

    pub fn start_position(self) -> Point {
        self.tree.point_for_byte(self.data().start_byte as usize)
    }

    pub fn end_position(self) -> Point {
        self.tree.point_for_byte(self.data().end_byte as usize)
    }

    /// Error tokens can cover part of a UTF-8 code point, so text is byte-oriented.
    pub fn text(self) -> &'t [u8] {
        &self.tree.source().as_bytes()[self.byte_range()]
    }

    pub fn is_named(self) -> bool {
        self.data().flags & NODE_NAMED != 0
    }

    pub fn has_error(self) -> bool {
        self.data().flags & (NODE_ERROR | NODE_HAS_ERROR) != 0
    }

    pub fn parent(self) -> Option<Self> {
        self.relative(self.data().parent)
    }

    pub fn next_sibling(self) -> Option<Self> {
        self.relative(self.data().next_sibling)
    }

    pub fn next_named_sibling(self) -> Option<Self> {
        let mut cur = self.next_sibling();
        let mut remaining = self.tree.node_count;
        while let Some(node) = cur {
            if remaining == 0 || (node.id as usize) >= self.tree.node_count {
                return None;
            }
            remaining -= 1;
            if node.is_named() {
                return Some(node);
            }
            cur = node.next_sibling();
        }
        None
    }

    pub fn walk(self) -> TreeCursor<'t, 'g> {
        TreeCursor {
            tree: self.tree,
            current: self.id,
            root: self.id,
            depth: 0,
        }
    }

    /// Returns the smallest descendant node that spans `start..end`.
    pub fn descendant_for_byte_range(self, start: usize, end: usize) -> Self {
        let end = end.max(start);
        if (self.id as usize) >= self.tree.node_count {
            return self;
        }
        let mut best = self;
        let mut best_span = self.byte_range().len();
        let mut cursor = self.walk();
        let mut remaining = self.tree.node_count;
        loop {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
            let current = cursor.node();
            if (current.id as usize) >= self.tree.node_count {
                break;
            }
            let range = current.byte_range();
            if range.start <= start && end <= range.end {
                let span = range.len();
                if span <= best_span {
                    best = current;
                    best_span = span;
                }
                if cursor.goto_first_child() {
                    continue;
                }
            } else if range.start > start && !cursor.goto_parent() {
                // Siblings are ordered by source byte offset; skip remaining siblings at this level.
                break;
            }
            if cursor.depth() == 0 {
                break;
            }
            if cursor.goto_next_sibling() {
                continue;
            }
            while cursor.goto_parent() {
                if cursor.goto_next_sibling() {
                    break;
                }
            }
            if cursor.depth() == 0 {
                break;
            }
        }
        best
    }

    /// Returns the smallest named descendant node that spans `start..end`.
    pub fn named_descendant_for_byte_range(self, start: usize, end: usize) -> Self {
        let mut node = self.descendant_for_byte_range(start, end);
        if (node.id as usize) >= self.tree.node_count {
            return node;
        }
        let mut remaining = self.tree.node_count;
        while !node.is_named() && node.id != self.id && remaining > 0 {
            remaining -= 1;
            let Some(parent) = node.parent() else {
                break;
            };
            if (parent.id as usize) >= self.tree.node_count {
                break;
            }
            node = parent;
        }
        node
    }

    pub fn children(self) -> Children<'t, 'g> {
        let node = if (self.id as usize) < self.tree.node_count {
            self.relative(self.data().first_child)
        } else {
            None
        };
        Children {
            node,
            remaining: self.tree.node_count,
        }
    }

    pub fn named_children(self) -> impl Iterator<Item = Self> {
        self.children().filter(|child| child.is_named())
    }

    pub fn child(self, index: u32) -> Option<Self> {
        // The tree owns the immutable arena for the duration of this call.
        let nodes = self.tree.nodes();
        self.relative(unsafe {
            abi::ironoak_node_child(nodes.as_ptr(), nodes.len() as u32, self.id, index)
        })
    }

    fn relative(self, id: u32) -> Option<Self> {
        (id != abi::NONE).then_some(Self {
            tree: self.tree,
            id,
        })
    }
}

pub struct Children<'t, 'g> {
    node: Option<NodeRef<'t, 'g>>,
    remaining: usize,
}

impl<'t, 'g> Iterator for Children<'t, 'g> {
    type Item = NodeRef<'t, 'g>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            self.node = None;
            return None;
        }
        let node = self.node?;
        if (node.id as usize) >= node.tree.node_count {
            self.node = None;
            return None;
        }
        self.remaining -= 1;
        self.node = node.relative(node.data().next_sibling);
        Some(node)
    }
}

/// Zero-allocation cursor over the flat arena of a [`Tree`].
#[derive(Clone, Copy)]
pub struct TreeCursor<'t, 'g> {
    tree: &'t Tree<'g>,
    current: u32,
    root: u32,
    depth: u32,
}

impl<'t, 'g> TreeCursor<'t, 'g> {
    pub fn node(&self) -> NodeRef<'t, 'g> {
        NodeRef {
            tree: self.tree,
            id: self.current,
        }
    }

    pub fn depth(&self) -> u32 {
        self.depth
    }

    pub fn reset(&mut self, node: NodeRef<'t, 'g>) {
        self.tree = node.tree;
        self.current = node.id;
        self.root = node.id;
        self.depth = 0;
    }

    pub fn goto_first_child(&mut self) -> bool {
        let nodes = self.tree.nodes();
        if self.depth as usize >= nodes.len() {
            return false;
        }
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let child = cur.first_child;
        if child == abi::NONE || (child as usize) >= nodes.len() {
            return false;
        }
        self.current = child;
        self.depth += 1;
        true
    }

    pub fn goto_first_named_child(&mut self) -> bool {
        let nodes = self.tree.nodes();
        if self.depth as usize >= nodes.len() {
            return false;
        }
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let mut child = cur.first_child;
        let mut remaining = nodes.len();
        while child != abi::NONE && remaining > 0 {
            remaining -= 1;
            let Some(data) = nodes.get(child as usize) else {
                return false;
            };
            if data.flags & NODE_NAMED != 0 {
                self.current = child;
                self.depth += 1;
                return true;
            }
            child = data.next_sibling;
        }
        false
    }

    pub fn goto_first_child_for_byte(&mut self, byte: usize) -> Option<u32> {
        let nodes = self.tree.nodes();
        if self.depth as usize >= nodes.len() {
            return None;
        }
        let cur = nodes.get(self.current as usize)?;
        let mut child = cur.first_child;
        let mut index = 0u32;
        let mut remaining = nodes.len();
        while child != abi::NONE && remaining > 0 {
            remaining -= 1;
            let data = nodes.get(child as usize)?;
            if data.end_byte as usize > byte {
                self.current = child;
                self.depth += 1;
                return Some(index);
            }
            child = data.next_sibling;
            index += 1;
        }
        None
    }

    pub fn goto_next_sibling(&mut self) -> bool {
        if self.depth == 0 {
            return false;
        }
        let nodes = self.tree.nodes();
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let sibling = cur.next_sibling;
        if sibling == abi::NONE || (sibling as usize) >= nodes.len() {
            return false;
        }
        self.current = sibling;
        true
    }

    pub fn goto_next_named_sibling(&mut self) -> bool {
        if self.depth == 0 {
            return false;
        }
        let nodes = self.tree.nodes();
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let mut sibling = cur.next_sibling;
        let mut remaining = nodes.len();
        while sibling != abi::NONE && remaining > 0 {
            remaining -= 1;
            let Some(data) = nodes.get(sibling as usize) else {
                return false;
            };
            if data.flags & NODE_NAMED != 0 {
                self.current = sibling;
                return true;
            }
            sibling = data.next_sibling;
        }
        false
    }

    pub fn goto_parent(&mut self) -> bool {
        if self.depth == 0 || self.current == self.root {
            return false;
        }
        let nodes = self.tree.nodes();
        let Some(cur) = nodes.get(self.current as usize) else {
            return false;
        };
        let parent = cur.parent;
        if parent == abi::NONE || (parent as usize) >= nodes.len() {
            return false;
        }
        self.current = parent;
        self.depth -= 1;
        true
    }

    /// Advances to the next node in preorder traversal within the cursor's root subtree.
    pub fn step_preorder(&mut self) -> bool {
        if self.goto_first_child() || self.goto_next_sibling() {
            return true;
        }
        while self.goto_parent() {
            if self.goto_next_sibling() {
                return true;
            }
        }
        false
    }
}

#[derive(Clone, Debug)]
enum PatternMatcher {
    Symbol(u32),
    AnyNamed,
}

#[derive(Clone, Debug)]
struct PatternNode {
    matcher: PatternMatcher,
    capture: Option<usize>,
    children: Vec<PatternNode>,
}

/// A compiled structural S-expression query for a [`Language`].
#[derive(Clone, Debug)]
pub struct Query {
    grammar_key: usize,
    schema_fingerprint: u64,
    patterns: Vec<PatternNode>,
    patterns_by_symbol: std::collections::HashMap<u32, Vec<usize>>,
    any_named_patterns: Vec<usize>,
    capture_names: Vec<String>,
}

fn next_pattern_match(
    by_sym: &[usize],
    any_named: &[usize],
    si: &mut usize,
    ai: &mut usize,
) -> Option<usize> {
    match (by_sym.get(*si), any_named.get(*ai)) {
        (Some(&s), Some(&a)) => {
            if s < a {
                *si += 1;
                Some(s)
            } else {
                *ai += 1;
                Some(a)
            }
        }
        (Some(&s), None) => {
            *si += 1;
            Some(s)
        }
        (None, Some(&a)) => {
            *ai += 1;
            Some(a)
        }
        (None, None) => None,
    }
}

fn next_effective_child(
    nodes: &[Node],
    stack: &mut Vec<u32>,
    base: usize,
    cur: &mut u32,
    remaining_steps: &mut usize,
) -> Option<u32> {
    loop {
        while *cur != abi::NONE {
            let Some(next_budget) = remaining_steps.checked_sub(1) else {
                *cur = abi::NONE;
                return None;
            };
            *remaining_steps = next_budget;
            let id = *cur;
            let Some(data) = nodes.get(id as usize) else {
                *cur = abi::NONE;
                return None;
            };
            if data.flags & NODE_NAMED == 0 && data.first_child != abi::NONE {
                if data.next_sibling != abi::NONE {
                    stack.push(data.next_sibling);
                }
                *cur = data.first_child;
            } else {
                *cur = data.next_sibling;
                return Some(id);
            }
        }
        if stack.len() > base {
            *cur = stack.pop().unwrap();
        } else {
            return None;
        }
    }
}

/// A single `@capture` binding produced by a [`QueryMatch`].
#[derive(Clone, Copy)]
pub struct QueryCapture<'t, 'g> {
    pub index: usize,
    pub name: &'t str,
    pub node: NodeRef<'t, 'g>,
}

/// A structural match of a top-level pattern in a [`Query`].
pub struct QueryMatch<'t, 'g> {
    pub pattern_index: usize,
    pub root: NodeRef<'t, 'g>,
    pub captures: Vec<QueryCapture<'t, 'g>>,
}

impl Query {
    pub fn new(language: Language<'_>, source: &str) -> Result<Self, Error> {
        if source.len() > MAX_QUERY_BYTES {
            return Err(Error("query exceeds maximum byte length".into()));
        }
        let mut parser = QueryParser {
            language,
            bytes: source.as_bytes(),
            pos: 0,
            node_count: 0,
            symbol_lookups: 0,
            symbol_map: None,
            capture_names: Vec::new(),
            capture_indices: std::collections::HashMap::new(),
        };
        let mut patterns = Vec::new();
        parser.skip_ws();
        while parser.pos < parser.bytes.len() {
            patterns.push(parser.parse_node(0)?);
            parser.skip_ws();
        }
        if patterns.is_empty() {
            return Err(Error("query must contain at least one pattern".into()));
        }
        let mut patterns_by_symbol: std::collections::HashMap<u32, Vec<usize>> =
            std::collections::HashMap::new();
        let mut any_named_patterns = Vec::new();
        if patterns.len() > 4 {
            for (idx, pattern) in patterns.iter().enumerate() {
                match pattern.matcher {
                    PatternMatcher::Symbol(sym) => {
                        patterns_by_symbol.entry(sym).or_default().push(idx);
                    }
                    PatternMatcher::AnyNamed => any_named_patterns.push(idx),
                }
            }
        }
        Ok(Self {
            grammar_key: language.grammar_key(),
            schema_fingerprint: language.schema_fingerprint(),
            patterns,
            patterns_by_symbol,
            any_named_patterns,
            capture_names: parser.capture_names,
        })
    }

    pub fn capture_names(&self) -> &[String] {
        &self.capture_names
    }

    pub fn pattern_count(&self) -> usize {
        self.patterns.len()
    }

    fn match_node<'a, 'g>(
        &'a self,
        tree: &'a Tree<'g>,
        node_id: u32,
        pattern: &PatternNode,
        captures: &mut Vec<QueryCapture<'a, 'g>>,
        eff_stack: &mut Vec<u32>,
    ) -> bool {
        let nodes = tree.nodes();
        let Some(node) = nodes.get(node_id as usize) else {
            return false;
        };
        match pattern.matcher {
            PatternMatcher::Symbol(sym) => {
                if node.symbol != sym {
                    return false;
                }
            }
            PatternMatcher::AnyNamed => {
                if node.flags & NODE_NAMED == 0 {
                    return false;
                }
            }
        }
        let checkpoint = captures.len();
        if let Some(cap_idx) = pattern.capture {
            captures.push(QueryCapture {
                index: cap_idx,
                name: &self.capture_names[cap_idx],
                node: NodeRef { tree, id: node_id },
            });
        }
        if !pattern.children.is_empty() {
            // Subsequence matching over pure structural child patterns is strictly greedy:
            // choosing the earliest matching child at each step dominates all later choices,
            // giving O(children + pattern_children) time and O(1) extra space with no backtracking.
            let base = eff_stack.len();
            let mut cur = node.first_child;
            let mut remaining_steps = nodes.len();
            let mut pat_idx = 0usize;
            while pat_idx < pattern.children.len() {
                let Some(child_id) =
                    next_effective_child(nodes, eff_stack, base, &mut cur, &mut remaining_steps)
                else {
                    eff_stack.truncate(base);
                    captures.truncate(checkpoint);
                    return false;
                };
                if self.match_node(
                    tree,
                    child_id,
                    &pattern.children[pat_idx],
                    captures,
                    eff_stack,
                ) {
                    pat_idx += 1;
                }
            }
            eff_stack.truncate(base);
        }
        true
    }
}

struct QueryParser<'g, 's> {
    language: Language<'g>,
    bytes: &'s [u8],
    pos: usize,
    node_count: usize,
    symbol_lookups: usize,
    symbol_map: Option<std::collections::HashMap<&'g str, u32>>,
    capture_names: Vec<String>,
    capture_indices: std::collections::HashMap<&'s str, usize>,
}

impl<'g, 's> QueryParser<'g, 's> {
    fn lookup_symbol(&mut self, name: &str) -> Option<u32> {
        if let Some(map) = &self.symbol_map {
            return map.get(name).copied();
        }
        self.symbol_lookups += 1;
        if self.symbol_lookups == 1 {
            return self.language.symbol_for_name(name);
        }
        let count = self.language.symbol_count();
        let mut map = std::collections::HashMap::with_capacity(count as usize);
        for sym in 0..count {
            if let Some(sym_name) = self.language.symbol_name(sym) {
                map.entry(sym_name).or_insert(sym);
            }
        }
        let found = map.get(name).copied();
        self.symbol_map = Some(map);
        found
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                b';' => {
                    while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                }
                _ => break,
            }
        }
    }

    fn parse_node(&mut self, depth: usize) -> Result<PatternNode, Error> {
        if depth >= MAX_QUERY_DEPTH {
            return Err(Error("query exceeds maximum nesting depth".into()));
        }
        self.node_count += 1;
        if self.node_count > MAX_QUERY_NODES {
            return Err(Error("query exceeds maximum pattern node limit".into()));
        }
        self.skip_ws();
        let Some(&b) = self.bytes.get(self.pos) else {
            return Err(Error("unexpected end of query".into()));
        };
        let mut node = if b == b'(' {
            self.pos += 1;
            self.skip_ws();
            let matcher = if self.bytes.get(self.pos) == Some(&b'"') {
                let lit = self.parse_quoted()?;
                let sym = self
                    .lookup_symbol(&lit)
                    .ok_or_else(|| Error(format!("unknown query token {lit:?}")))?;
                PatternMatcher::Symbol(sym)
            } else {
                let ident = self.parse_ident()?;
                if ident == "_" {
                    PatternMatcher::AnyNamed
                } else {
                    let sym = self
                        .lookup_symbol(ident)
                        .ok_or_else(|| Error(format!("unknown query node kind {ident:?}")))?;
                    PatternMatcher::Symbol(sym)
                }
            };
            let mut children = Vec::new();
            loop {
                self.skip_ws();
                match self.bytes.get(self.pos) {
                    Some(b')') => {
                        self.pos += 1;
                        break;
                    }
                    Some(_) => children.push(self.parse_node(depth + 1)?),
                    None => return Err(Error("unclosed '(' in query".into())),
                }
            }
            PatternNode {
                matcher,
                capture: None,
                children,
            }
        } else if b == b'"' {
            let lit = self.parse_quoted()?;
            let sym = self
                .lookup_symbol(&lit)
                .ok_or_else(|| Error(format!("unknown query token {lit:?}")))?;
            PatternNode {
                matcher: PatternMatcher::Symbol(sym),
                capture: None,
                children: Vec::new(),
            }
        } else if b == b'_' {
            self.pos += 1;
            PatternNode {
                matcher: PatternMatcher::AnyNamed,
                capture: None,
                children: Vec::new(),
            }
        } else {
            return Err(Error(format!(
                "unexpected character {:?} at query byte {}",
                b as char, self.pos
            )));
        };
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'@') {
            self.pos += 1;
            let cap_name = self.parse_ident()?;
            let idx = *self.capture_indices.entry(cap_name).or_insert_with(|| {
                let next = self.capture_names.len();
                self.capture_names.push(cap_name.to_owned());
                next
            });
            node.capture = Some(idx);
        }
        Ok(node)
    }

    fn parse_ident(&mut self) -> Result<&'s str, Error> {
        let start = self.pos;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(Error(format!(
                "expected identifier at query byte {}",
                self.pos
            )));
        }
        str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| Error("invalid UTF-8".into()))
    }

    fn parse_quoted(&mut self) -> Result<String, Error> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err(Error("expected '\"' in query".into()));
        }
        self.pos += 1; // skip opening '"'
        let mut out = Vec::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return String::from_utf8(out)
                    .map_err(|_| Error("invalid UTF-8 in query string literal".into()));
            }
            if out.len() >= MAX_QUERY_LITERAL_BYTES {
                return Err(Error("query string literal exceeds maximum length".into()));
            }
            if b == b'\\' {
                let Some(&esc) = self.bytes.get(self.pos) else {
                    return Err(Error("unterminated escape in query string".into()));
                };
                self.pos += 1;
                out.push(match esc {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'\\' => b'\\',
                    b'"' => b'"',
                    other => other,
                });
            } else {
                out.push(b);
            }
        }
        Err(Error("unterminated string literal in query".into()))
    }
}

/// Returns a pointer to a built-in language's immutable ABI grammar descriptor, or null if unknown.
///
/// # Safety
/// `name_ptr` must reference `name_len` readable bytes when `name_len > 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_language_builtin(
    name_ptr: *const u8,
    name_len: usize,
) -> *const abi::Grammar {
    if name_ptr.is_null() || name_len > isize::MAX as usize {
        return std::ptr::null();
    }
    let bytes = if name_len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(name_ptr, name_len) }
    };
    let Ok(name) = str::from_utf8(bytes) else {
        return std::ptr::null();
    };
    Language::by_name(name).map_or(std::ptr::null(), |lang| lang.grammar.as_raw_ptr())
}

/// Creates a new heap-allocated [`Parser`] for the given ABI 1–5 grammar descriptor.
/// Returns null if the grammar descriptor is null, misaligned, or fails table validation.
///
/// # Safety
/// `grammar` must point to a valid, immutable grammar descriptor matching its `abi_version`
/// (`Grammar` for v1, `ModeGrammar` for v2, `ContextGrammar` for v3, `AmbiguityGrammar` for v4,
/// `PrefixGrammar` for v5) that outlives the returned parser and all trees it produces.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_parser_new(grammar: *const abi::Grammar) -> *mut Parser<'static> {
    if grammar.is_null() || !grammar.is_aligned() {
        return std::ptr::null_mut();
    }
    if let Some(builtin) = Language::builtin_by_raw_ptr(grammar) {
        return Box::into_raw(Box::new(Parser::new(builtin)));
    }
    // Read abi_version via raw field projection without forming an 88-byte `&Grammar`
    // reference so upcasts to ABI 2–5 outer structs retain full pointer provenance.
    let abi_version = unsafe { std::ptr::addr_of!((*grammar).abi_version).read() };
    let language = unsafe {
        match abi_version {
            abi::ABI_VERSION => Language::from_raw(&*grammar),
            abi::MODE_ABI_VERSION => {
                let ptr = grammar.cast::<abi::ModeGrammar>();
                if !ptr.is_aligned() {
                    return std::ptr::null_mut();
                }
                Language::from_mode_raw(&*ptr)
            }
            abi::CONTEXT_ABI_VERSION => {
                let ptr = grammar.cast::<abi::ContextGrammar>();
                if !ptr.is_aligned() {
                    return std::ptr::null_mut();
                }
                Language::from_context_raw(&*ptr)
            }
            abi::AMBIGUITY_ABI_VERSION => {
                let ptr = grammar.cast::<abi::AmbiguityGrammar>();
                if !ptr.is_aligned() {
                    return std::ptr::null_mut();
                }
                Language::from_ambiguity_raw(&*ptr)
            }
            abi::PREFIX_ABI_VERSION => {
                let ptr = grammar.cast::<abi::PrefixGrammar>();
                if !ptr.is_aligned() {
                    return std::ptr::null_mut();
                }
                Language::from_prefix_raw(&*ptr)
            }
            _ => Err(Error("unsupported grammar ABI version".into())),
        }
    };
    match language {
        Ok(lang) => Box::into_raw(Box::new(Parser::new(lang))),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Frees a [`Parser`] created by [`ironoak_parser_new`].
///
/// # Safety
/// `parser` must be either null or a valid pointer returned by [`ironoak_parser_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_parser_free(parser: *mut Parser<'static>) {
    if !parser.is_null() {
        drop(unsafe { Box::from_raw(parser) });
    }
}

/// Parses UTF-8 `source_ptr[..source_len]` using `parser`, returning a heap-allocated [`Tree`] or null on error.
///
/// # Safety
/// `parser` must be a valid pointer from [`ironoak_parser_new`], and `source_ptr` must reference `source_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_parser_parse(
    parser: *mut Parser<'static>,
    source_ptr: *const u8,
    source_len: usize,
) -> *mut Tree<'static> {
    if parser.is_null()
        || (source_ptr.is_null() && source_len > 0)
        || source_len > u32::MAX as usize
    {
        return std::ptr::null_mut();
    }
    let bytes = if source_len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(source_ptr, source_len) }
    };
    let Ok(source) = str::from_utf8(bytes) else {
        return std::ptr::null_mut();
    };
    let parser_ref = unsafe { &mut *parser };
    match parser_ref.parse(source) {
        Ok(tree) => Box::into_raw(Box::new(tree)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Incrementally reparses UTF-8 `source_ptr[..source_len]` after `edit`, returning a new [`Tree`] or null on error.
///
/// # Safety
/// `parser` and `edit` must be valid non-null pointers, and `source_ptr` must reference `source_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_parser_reparse(
    parser: *mut Parser<'static>,
    source_ptr: *const u8,
    source_len: usize,
    edit: *const abi::Edit,
) -> *mut Tree<'static> {
    if parser.is_null()
        || edit.is_null()
        || !edit.is_aligned()
        || (source_ptr.is_null() && source_len > 0)
        || source_len > u32::MAX as usize
    {
        return std::ptr::null_mut();
    }
    let bytes = if source_len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(source_ptr, source_len) }
    };
    let Ok(source) = str::from_utf8(bytes) else {
        return std::ptr::null_mut();
    };
    let parser_ref = unsafe { &mut *parser };
    let edit_val = unsafe { *edit };
    match parser_ref.reparse(source, edit_val) {
        Ok(tree) => Box::into_raw(Box::new(tree)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Frees a [`Tree`] returned by [`ironoak_parser_parse`] or [`ironoak_parser_reparse`].
///
/// # Safety
/// `tree` must be null or a valid pointer returned by [`ironoak_parser_parse`] / [`ironoak_parser_reparse`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_free(tree: *mut Tree<'static>) {
    if !tree.is_null() {
        drop(unsafe { Box::from_raw(tree) });
    }
}

/// Returns the root node index of `tree`, or `ironoak_abi::NONE` if `tree` is null.
///
/// # Safety
/// `tree` must be null or a valid pointer to a [`Tree`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_root(tree: *const Tree<'static>) -> u32 {
    if tree.is_null() {
        return abi::NONE;
    }
    unsafe { (*tree).root }
}

/// Returns a pointer to the contiguous [`Node`] arena of `tree` and writes the node count to `count_out` (if non-null and aligned).
///
/// # Safety
/// `tree` must be null or a valid, properly aligned pointer to a [`Tree`]. `count_out`, if non-null and aligned, must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_nodes(
    tree: *const Tree<'static>,
    count_out: *mut u32,
) -> *const Node {
    if tree.is_null() || !tree.is_aligned() {
        if !count_out.is_null() && count_out.is_aligned() {
            unsafe { *count_out = 0 };
        }
        return std::ptr::null();
    }
    let t = unsafe { &*tree };
    let nodes = t.nodes();
    if !count_out.is_null() && count_out.is_aligned() {
        unsafe { *count_out = nodes.len() as u32 };
    }
    nodes.as_ptr()
}

/// Returns `true` if `tree` is null, unaligned, has an out-of-bounds root, or its root node contains syntax errors.
///
/// # Safety
/// `tree` must be null or a valid, properly aligned pointer to a [`Tree`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_has_error(tree: *const Tree<'static>) -> bool {
    if tree.is_null() || !tree.is_aligned() {
        return true;
    }
    let t = unsafe { &*tree };
    let root = t.root as usize;
    if root >= t.node_count || root >= t.nodes.len() {
        return true;
    }
    t.root().has_error()
}

/// Resolves `byte` into zero-based `(row, column)` coordinates and writes them to `row_out` and `col_out` (if non-null and aligned).
///
/// # Safety
/// `tree` must be null or a valid, properly aligned pointer to a [`Tree`], and `row_out` / `col_out` (if non-null and aligned) must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ironoak_tree_point_for_byte(
    tree: *const Tree<'static>,
    byte: usize,
    row_out: *mut usize,
    col_out: *mut usize,
) {
    if tree.is_null() || !tree.is_aligned() {
        if !row_out.is_null() && row_out.is_aligned() {
            unsafe { *row_out = 0 };
        }
        if !col_out.is_null() && col_out.is_aligned() {
            unsafe { *col_out = 0 };
        }
        return;
    }
    let point = unsafe { (*tree).point_for_byte(byte) };
    if !row_out.is_null() && row_out.is_aligned() {
        unsafe { *row_out = point.row };
    }
    if !col_out.is_null() && col_out.is_aligned() {
        unsafe { *col_out = point.column };
    }
}

#[cfg(test)]
mod dos_unit_tests {
    use super::*;

    fn synthetic_tree(nodes: Vec<Node>, root: u32) -> Tree<'static> {
        let node_count = nodes.len();
        Tree {
            language: Language::json(),
            source: Some(Arc::new("[]".to_string())),
            nodes,
            node_count,
            arena_owner: (0, 0),
            root,
            statistics: Statistics::default(),
            line_starts: OnceLock::new(),
        }
    }

    #[test]
    fn corrupted_sibling_and_child_cycles_terminate_across_tree_walks() {
        let root_sym = Language::json().symbol_for_name("document").unwrap();
        let val_sym = Language::json().symbol_for_name("value").unwrap();
        // Node 0 -> first_child=1; 1 -> next_sibling=2; 2 -> next_sibling=1 (sibling cycle).
        // Node 1 also has first_child=0 (parent/child cycle), and node 1 is unnamed to stress
        // next_effective_child.
        let nodes = vec![
            Node {
                symbol: root_sym,
                flags: NODE_NAMED,
                start_byte: 0,
                end_byte: 2,
                first_child: 1,
                last_child: 2,
                next_sibling: abi::NONE,
                parent: abi::NONE,
            },
            Node {
                symbol: val_sym,
                flags: 0,
                start_byte: 0,
                end_byte: 1,
                first_child: 0,
                last_child: 0,
                next_sibling: 2,
                parent: 2,
            },
            Node {
                symbol: val_sym,
                flags: 0,
                start_byte: 1,
                end_byte: 2,
                first_child: abi::NONE,
                last_child: abi::NONE,
                next_sibling: 1,
                parent: 1,
            },
        ];
        let tree = synthetic_tree(nodes, 0);

        let sexp = tree.sexp();
        assert!(!sexp.is_empty());

        let children_count = tree.root().children().count();
        assert!(children_count <= tree.nodes().len());

        let next_named = tree.root().children().next().unwrap().next_named_sibling();
        assert!(next_named.is_none());

        let desc = tree.root().descendant_for_byte_range(0, 1);
        assert!(desc.id() < tree.nodes().len() as u32);

        let named_desc = tree.root().named_descendant_for_byte_range(0, 1);
        assert!(named_desc.id() < tree.nodes().len() as u32);

        let mut cursor = tree.walk();
        assert!(cursor.goto_first_child());
        assert!(cursor.goto_first_child());
        assert!(cursor.goto_first_child());
        assert!(!cursor.goto_first_child());
        assert!(cursor.goto_first_named_child() || cursor.depth() <= tree.nodes().len() as u32);
        assert!(
            cursor.goto_first_child_for_byte(0).is_some()
                || cursor.depth() <= tree.nodes().len() as u32
        );
        let _ = cursor.goto_next_named_sibling();

        let query = Query::new(Language::json(), "(document (value))").unwrap();
        let _ = tree.query(&query);

        let any_query = Query::new(Language::json(), "(_)").unwrap();
        assert!(tree.query(&any_query).len() <= tree.nodes().len());
    }

    #[test]
    fn corrupted_oob_indices_do_not_panic() {
        let root_sym = Language::json().symbol_for_name("document").unwrap();
        let bad_root_tree = synthetic_tree(
            vec![Node {
                symbol: root_sym,
                flags: NODE_NAMED,
                start_byte: 0,
                end_byte: 2,
                first_child: 99,
                last_child: 99,
                next_sibling: 99,
                parent: 99,
            }],
            99,
        );
        assert_eq!(bad_root_tree.sexp(), "");
        let q = Query::new(Language::json(), "(_)").unwrap();
        assert!(bad_root_tree.query(&q).is_empty());
        assert_eq!(bad_root_tree.root().children().count(), 0);
        assert_eq!(
            bad_root_tree.root().descendant_for_byte_range(0, 1).id(),
            99
        );
        assert_eq!(
            bad_root_tree
                .root()
                .named_descendant_for_byte_range(0, 1)
                .id(),
            99
        );

        let bad_child_tree = synthetic_tree(
            vec![Node {
                symbol: root_sym,
                flags: NODE_NAMED,
                start_byte: 0,
                end_byte: 2,
                first_child: 42,
                last_child: 42,
                next_sibling: 42,
                parent: 42,
            }],
            0,
        );
        assert!(!bad_child_tree.sexp().is_empty());
        let mut c = bad_child_tree.walk();
        assert!(!c.goto_first_child());
        assert!(!c.goto_first_named_child());
        assert!(c.goto_first_child_for_byte(0).is_none());
        assert!(!c.goto_next_sibling());
        assert!(!c.goto_next_named_sibling());
        assert!(!c.goto_parent());
    }

    #[test]
    fn try_grow_vec_and_try_grow_for_status_reject_caps_and_overflow() {
        let mut v: Vec<u8> = Vec::new();
        assert!(!try_grow_vec(&mut v, usize::MAX, 0));
        assert!(v.is_empty());

        let mut parser = Parser::new(Language::json());
        parser.node_capacity = MAX_AUTO_NODES;
        let ambig = abi::AmbiguityState {
            decisions: std::ptr::null_mut(),
            decision_capacity: 0,
            decision_count: 0,
            active_depth: 0,
            attempt_capacity: 0,
            attempts: 0,
            reserved: 0,
        };
        assert!(!parser.try_grow_for_status(abi::NODE_CAPACITY, &ambig));
        assert!(!parser.try_grow_for_status(abi::INVALID_TABLE, &ambig));
        assert!(!parser.try_grow_for_status(STATUS_RESUME_FALLBACK, &ambig));
        assert_eq!(parser.node_capacity, MAX_AUTO_NODES);
    }

    #[test]
    fn tree_ffi_checks_alignment_and_root_bounds() {
        let root_sym = Language::json().symbol_for_name("document").unwrap();
        let bad_root_tree = synthetic_tree(
            vec![Node {
                symbol: root_sym,
                flags: NODE_NAMED,
                start_byte: 0,
                end_byte: 2,
                first_child: abi::NONE,
                last_child: abi::NONE,
                next_sibling: abi::NONE,
                parent: abi::NONE,
            }],
            99,
        );
        assert!(unsafe { ironoak_tree_has_error(&bad_root_tree) });

        let unaligned_tree = std::ptr::without_provenance::<Tree<'static>>(1);
        assert!(unsafe { ironoak_tree_has_error(unaligned_tree) });

        let mut buf_u32 = [0xAAu8; 16];
        let unaligned_count = unsafe { buf_u32.as_mut_ptr().add(1).cast::<u32>() };
        assert!(!unaligned_count.is_aligned());
        let ptr = unsafe { ironoak_tree_nodes(&bad_root_tree, unaligned_count) };
        assert!(!ptr.is_null());
        assert!(buf_u32.iter().all(|&b| b == 0xAA));

        let ptr_null = unsafe { ironoak_tree_nodes(unaligned_tree, unaligned_count) };
        assert!(ptr_null.is_null());
        assert!(buf_u32.iter().all(|&b| b == 0xAA));

        let mut buf_row = [0xBBu8; 32];
        let mut buf_col = [0xCCu8; 32];
        let unaligned_row = unsafe { buf_row.as_mut_ptr().add(1).cast::<usize>() };
        let unaligned_col = unsafe { buf_col.as_mut_ptr().add(1).cast::<usize>() };
        assert!(!unaligned_row.is_aligned());
        assert!(!unaligned_col.is_aligned());
        unsafe { ironoak_tree_point_for_byte(&bad_root_tree, 1, unaligned_row, unaligned_col) };
        assert!(buf_row.iter().all(|&b| b == 0xBB));
        assert!(buf_col.iter().all(|&b| b == 0xCC));
        unsafe { ironoak_tree_point_for_byte(unaligned_tree, 1, unaligned_row, unaligned_col) };
        assert!(buf_row.iter().all(|&b| b == 0xBB));
        assert!(buf_col.iter().all(|&b| b == 0xCC));

        let mut row = usize::MAX;
        let mut col = usize::MAX;
        unsafe { ironoak_tree_point_for_byte(unaligned_tree, 1, &mut row, &mut col) };
        assert_eq!((row, col), (0, 0));
    }
}
