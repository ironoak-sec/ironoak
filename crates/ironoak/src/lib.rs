//! An AArch64 and x86_64 assembly parser with Rust grammar extensions.
//!
//! Rust owns buffers, validates tables, and loads extensions. The assembly
//! runtime performs lexing, LR parsing, recovery, and token-cache invalidation.
//! A separate assembly structural index extracts Python declarations without an AST.

mod extension;
mod ffi;
mod parallel;
mod parser;
#[cfg(test)]
mod prefix_tests;
mod python_index;
mod query;
mod tree;

pub use extension::Extension;
pub use ffi::*;
pub use ironoak_abi::{Edit, NODE_ERROR, NODE_HAS_ERROR, NODE_NAMED, Node};
pub use parallel::{
    ParallelConfig, ParallelParser, choose_workers, choose_workers_for_lengths, host_parallelism,
    parse_polyglot_map,
};
pub use parser::{Limits, Parser, Statistics};
pub use python_index::{
    PY_ASYNC_FUNCTION, PY_CLASS, PY_FUNCTION, PythonDeclaration, PythonIndexer,
};
pub use query::{Query, QueryCapture, QueryMatch};
pub use tree::{Children, NodeRef, Point, Tree, TreeCursor};

use ironoak_abi as abi;
use std::{
    cell::RefCell,
    fmt, slice, str,
    sync::{OnceLock, atomic::AtomicU64},
};

pub(crate) const MAX_PREFIX_SNAPS: usize = 128;
pub(crate) const MAX_SNAP_STACK: usize = 64;
pub(crate) const STATUS_RESUME_FALLBACK: u32 = 12;

pub(crate) static NEXT_PARSER_ID: AtomicU64 = AtomicU64::new(1);

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct PrefixSnapshot {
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
pub(crate) struct ResumeControl {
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
    pub(crate) fn ironoak_parse_with_resume(
        context: *mut abi::Context,
        names: *mut abi::NameState,
        ambiguity: *mut abi::AmbiguityState,
        mode_kind: u32,
        resume: *mut ResumeControl,
    ) -> u32;
}

pub(crate) const MAX_RECYCLED_NODES: usize = MAX_AUTO_NODES; // virtual capacity cap; physical pages only touch written node_count
pub(crate) const MAX_RECYCLED_SOURCE_BYTES: usize = 16 * 1024 * 1024; // 16 MiB cap per thread
pub(crate) const MAX_AUTO_NODES: usize = 16_777_216;
pub(crate) const MAX_AUTO_STACK: usize = 1_048_576;
pub(crate) const MAX_AUTO_TOKENS: usize = 8_388_608;
pub(crate) const MAX_AUTO_DECISIONS: usize = 1_048_576;
pub(crate) const MAX_AUTO_ATTEMPTS: u32 = 131_072;
pub(crate) const MAX_AUTO_FULL_RESTART_BYTES: usize = 8 * 1024 * 1024;
pub(crate) const MIN_AUTO_FULL_RESTARTS: u32 = 4;
pub(crate) const MAX_AUTO_FULL_RESTARTS: u32 = 128;
pub(crate) const MAX_PARSE_RETRIES: usize = 64;
pub(crate) const MAX_QUERY_DEPTH: usize = 128;
pub(crate) const MAX_QUERY_NODES: usize = 1024;
pub(crate) const MAX_QUERY_BYTES: usize = 1024 * 1024;
pub(crate) const MAX_QUERY_LITERAL_BYTES: usize = 64 * 1024;
pub(crate) const MAX_QUERY_MATCHES: usize = 1_048_576;
pub(crate) const MAX_SEXP_PREALLOC_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MAX_PRECOMPILED_FILE_BYTES: u64 = 256 * 1024 * 1024;

pub(crate) struct RecycledArena {
    pub(crate) nodes: Vec<Node>,
    pub(crate) owner_id: u64,
    pub(crate) generation: u64,
    pub(crate) source: String,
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
    pub(crate) static RECYCLED_ARENA: RefCell<RecycledArena> = const { RefCell::new(RecycledArena::new()) };
}

pub(crate) fn recycle_arena(nodes: Vec<Node>, owner: (u64, u64), recycled_source: Option<String>) {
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

    pub(crate) fn builtin_by_raw_ptr(ptr: *const abi::Grammar) -> Option<Self> {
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

    pub(crate) fn schema_fingerprint(self) -> u64 {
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

    pub(crate) fn has_ambiguity(self) -> bool {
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

    pub(crate) fn symbol_flags(self) -> &'g [u32] {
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

#[cfg(test)]
mod dos_unit_tests {
    use super::*;
    use std::sync::Arc;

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
        assert!(!parser::try_grow_vec(&mut v, usize::MAX, 0));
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
