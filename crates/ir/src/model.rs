//! Core Unified Semantic IR data structures shared by code-graph indexers and SAST engines.

use std::collections::{HashMap, HashSet};
use std::fmt;

/// Compact typed arena indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct FileId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ScopeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SymbolId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ImportId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CallId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BindingId(pub u32);

/// Exact source span with 1-based line and column coordinates for diagnostics and code slicing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub file: FileId,
    pub start_byte: u32,
    pub end_byte: u32,
    /// 1-based start line.
    pub start_line: u32,
    /// 1-based start column (byte offset within line).
    pub start_col: u32,
    /// 1-based end line.
    pub end_line: u32,
    /// 1-based end column (byte offset within line).
    pub end_col: u32,
}

impl Span {
    pub fn byte_len(self) -> u32 {
        self.end_byte.saturating_sub(self.start_byte)
    }

    pub fn contains_byte(self, byte: u32) -> bool {
        byte >= self.start_byte && byte <= self.end_byte
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScopeKind {
    File,
    Module,
    Type,
    Function,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub id: ScopeId,
    pub kind: ScopeKind,
    pub parent: Option<ScopeId>,
    pub owner: Option<SymbolId>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    Function,
    Method,
    Class,
    Struct,
    Enum,
    Trait,
    Interface,
    Impl,
    Module,
    TypeAlias,
    Constant,
    Variable,
    Field,
    Parameter,
    Label,
    Macro,
    Block,
}

impl SymbolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Method => "method",
            Self::Class => "class",
            Self::Struct => "struct",
            Self::Enum => "enum",
            Self::Trait => "trait",
            Self::Interface => "interface",
            Self::Impl => "impl",
            Self::Module => "module",
            Self::TypeAlias => "type_alias",
            Self::Constant => "constant",
            Self::Variable => "variable",
            Self::Field => "field",
            Self::Parameter => "parameter",
            Self::Label => "label",
            Self::Macro => "macro",
            Self::Block => "block",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "function" | "fn" => Some(Self::Function),
            "method" => Some(Self::Method),
            "class" => Some(Self::Class),
            "struct" => Some(Self::Struct),
            "enum" => Some(Self::Enum),
            "trait" => Some(Self::Trait),
            "interface" => Some(Self::Interface),
            "impl" => Some(Self::Impl),
            "module" | "mod" | "namespace" => Some(Self::Module),
            "type_alias" | "type" => Some(Self::TypeAlias),
            "constant" | "const" => Some(Self::Constant),
            "variable" | "var" => Some(Self::Variable),
            "field" => Some(Self::Field),
            "parameter" | "param" => Some(Self::Parameter),
            "label" => Some(Self::Label),
            "macro" => Some(Self::Macro),
            "block" => Some(Self::Block),
            _ => None,
        }
    }
}

impl fmt::Display for SymbolKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Visibility {
    Public,
    Private,
    Protected,
    Internal,
    #[default]
    Unknown,
}

impl Visibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
            Self::Protected => "protected",
            Self::Internal => "internal",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "public" | "pub" => Some(Self::Public),
            "private" => Some(Self::Private),
            "protected" => Some(Self::Protected),
            "internal" => Some(Self::Internal),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

impl fmt::Display for Visibility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Compact bitflags for symbol modifiers across languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct SymbolModifiers(pub u32);

impl SymbolModifiers {
    pub const NONE: Self = Self(0);
    pub const ASYNC: Self = Self(1 << 0);
    pub const UNSAFE: Self = Self(1 << 1);
    pub const STATIC: Self = Self(1 << 2);
    pub const CONST: Self = Self(1 << 3);
    pub const EXPORTED: Self = Self(1 << 4);
    pub const EXTERN: Self = Self(1 << 5);
    pub const ABSTRACT: Self = Self(1 << 6);
    pub const MUTABLE: Self = Self(1 << 7);
    pub const TEST: Self = Self(1 << 8);
    pub const DEFAULT: Self = Self(1 << 9);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn has_name(self, name: &str) -> bool {
        match name {
            "async" => self.contains(Self::ASYNC),
            "unsafe" => self.contains(Self::UNSAFE),
            "static" => self.contains(Self::STATIC),
            "const" => self.contains(Self::CONST),
            "exported" | "export" => self.contains(Self::EXPORTED),
            "extern" => self.contains(Self::EXTERN),
            "abstract" => self.contains(Self::ABSTRACT),
            "mutable" | "mut" => self.contains(Self::MUTABLE),
            "test" => self.contains(Self::TEST),
            "default" => self.contains(Self::DEFAULT),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub id: SymbolId,
    pub kind: SymbolKind,
    pub name: String,
    pub qualified_name: String,
    pub visibility: Visibility,
    pub modifiers: SymbolModifiers,
    pub scope: ScopeId,
    pub parent: Option<SymbolId>,
    pub span: Span,
    pub name_span: Span,
    pub params: Vec<String>,
    pub return_type: Option<String>,
    pub attributes: Vec<String>,
}

impl Symbol {
    pub fn signature(&self) -> String {
        match self.kind {
            SymbolKind::Function | SymbolKind::Method => {
                let ret = self
                    .return_type
                    .as_deref()
                    .map(|r| format!(" -> {r}"))
                    .unwrap_or_default();
                format!("{}({}){ret}", self.qualified_name, self.params.join(", "))
            }
            _ => format!("{} {}", self.kind, self.qualified_name),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImportKind {
    Use,
    Import,
    Include,
    Require,
    Source,
    Using,
    Extern,
}

impl ImportKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Use => "use",
            Self::Import => "import",
            Self::Include => "include",
            Self::Require => "require",
            Self::Source => "source",
            Self::Using => "using",
            Self::Extern => "extern",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedName {
    pub name: String,
    pub alias: Option<String>,
    pub is_wildcard: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub id: ImportId,
    pub kind: ImportKind,
    pub module: String,
    pub names: Vec<ImportedName>,
    pub scope: ScopeId,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArgExpr {
    pub text: String,
    pub span: Span,
    pub is_literal: bool,
    pub literal_value: Option<String>,
    pub identifiers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallSite {
    pub id: CallId,
    /// Full textual callee expression (e.g. `os.system`, `self.parse`, `std::fs::read`).
    pub callee: String,
    /// Final identifier segment of the callee (e.g. `system`, `parse`, `read`).
    pub callee_name: String,
    /// Optional receiver / qualifier prefix (e.g. `os`, `self`, `std::fs`).
    pub receiver: Option<String>,
    pub args: Vec<ArgExpr>,
    pub enclosing_symbol: Option<SymbolId>,
    pub scope: ScopeId,
    pub span: Span,
    pub in_unsafe: bool,
    pub is_method: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BindingKind {
    Param,
    Local,
    Assign,
    FieldAssign,
    Const,
}

impl BindingKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Param => "param",
            Self::Local => "local",
            Self::Assign => "assign",
            Self::FieldAssign => "field_assign",
            Self::Const => "const",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub id: BindingId,
    pub name: String,
    pub kind: BindingKind,
    pub rhs_text: String,
    pub rhs_identifiers: Vec<String>,
    pub rhs_literal: Option<String>,
    pub rhs_call: Option<CallId>,
    pub enclosing_symbol: Option<SymbolId>,
    pub scope: ScopeId,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringLiteral {
    pub value: String,
    pub raw: String,
    pub span: Span,
    pub enclosing_symbol: Option<SymbolId>,
    pub enclosing_call: Option<CallId>,
}

/// Complete lowered semantic IR for one parsed source file.
#[derive(Clone, Debug)]
pub struct FileIr {
    pub file: FileId,
    pub path: String,
    pub language: &'static str,
    pub byte_len: usize,
    pub parse_errors: u32,
    pub scopes: Vec<Scope>,
    pub symbols: Vec<Symbol>,
    pub imports: Vec<Import>,
    pub calls: Vec<CallSite>,
    pub bindings: Vec<Binding>,
    pub strings: Vec<StringLiteral>,
    pub cfgs: Vec<crate::cfg::FunctionCfg>,
}

impl FileIr {
    pub fn symbol(&self, id: SymbolId) -> Option<&Symbol> {
        self.symbols.get(id.0 as usize)
    }

    pub fn call(&self, id: CallId) -> Option<&CallSite> {
        self.calls.get(id.0 as usize)
    }

    pub fn binding(&self, id: BindingId) -> Option<&Binding> {
        self.bindings.get(id.0 as usize)
    }

    pub fn cfg_for_symbol(&self, id: SymbolId) -> Option<&crate::cfg::FunctionCfg> {
        self.cfgs.iter().find(|c| c.symbol == id)
    }
}

/// Resolved target of an [`Import`] directive relative to a [`WorkspaceIr`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportTarget {
    /// Import resolves to one or more workspace files (e.g. relative/module path, `#include "local.h"`, `use crate::...`, Go/Java/PHP/Python/JS/TS/Ruby/C# package paths).
    Internal(Vec<FileId>),
    /// Import does not match any file in the workspace (stdlib or external package).
    External,
}

/// Resolved target of a [`CallSite`] relative to a [`WorkspaceIr`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallTarget {
    /// Resolved unambiguously to a single workspace definition.
    Internal(FileId, SymbolId),
    /// Multiple candidate internal definitions match (e.g. interface/dynamic dispatch).
    Ambiguous(Vec<(FileId, SymbolId)>),
    /// Crosses out of the repository boundary (via an external import, or an unresolved runtime/builtin call).
    External {
        import: Option<ImportId>,
        module: Option<String>,
    },
}

static DEFAULT_EXTERNAL_CALL: CallTarget = CallTarget::External {
    import: None,
    module: None,
};

const MAX_AMBIGUOUS_CANDIDATES: usize = 32;

/// Multi-file semantic index over a workspace or repository.
#[derive(Clone, Debug, Default)]
pub struct WorkspaceIr {
    pub files: Vec<FileIr>,
    symbols_by_name: HashMap<String, Vec<(FileId, SymbolId)>>,
    calls_by_callee: HashMap<String, Vec<(FileId, CallId)>>,
    import_targets: HashMap<(FileId, ImportId), ImportTarget>,
    call_targets: HashMap<(FileId, CallId), CallTarget>,
    resolved_callers_by_sym: HashMap<(FileId, SymbolId), Vec<(FileId, CallId)>>,
}

impl WorkspaceIr {
    pub fn new(files: Vec<FileIr>) -> Self {
        let mut ws = Self {
            files,
            symbols_by_name: HashMap::new(),
            calls_by_callee: HashMap::new(),
            import_targets: HashMap::new(),
            call_targets: HashMap::new(),
            resolved_callers_by_sym: HashMap::new(),
        };
        ws.rebuild_indices();
        ws
    }

    pub fn rebuild_indices(&mut self) {
        self.symbols_by_name.clear();
        self.calls_by_callee.clear();
        self.import_targets.clear();
        self.call_targets.clear();
        self.resolved_callers_by_sym.clear();

        for file in &self.files {
            for sym in &file.symbols {
                self.symbols_by_name
                    .entry(sym.name.clone())
                    .or_default()
                    .push((file.file, sym.id));
            }
            for call in &file.calls {
                self.calls_by_callee
                    .entry(call.callee_name.clone())
                    .or_default()
                    .push((file.file, call.id));
            }
        }

        let path_index = PathIndex::build(&self.files);
        let file_pos_by_id: HashMap<FileId, usize> = self
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.file, i))
            .collect();

        // Phase 1: Resolve every (FileId, ImportId) -> ImportTarget.
        for file in &self.files {
            let meta = path_index.meta_for(file.file);
            for imp in &file.imports {
                let target = resolve_import(&path_index, file, meta, imp);
                self.import_targets.insert((file.file, imp.id), target);
            }
        }

        // Phase 2: Resolve every (FileId, CallId) -> CallTarget and populate reverse caller map.
        // Pre-index (parent_name, sym_name) -> callables for O(1) receiver narrowing on huge workspaces.
        let mut symbols_by_parent: HashMap<(&str, &str), Vec<(FileId, SymbolId)>> = HashMap::new();
        for file in &self.files {
            for sym in &file.symbols {
                if !is_primary_callable(sym.kind) && !is_secondary_callable(sym.kind) {
                    continue;
                }
                if let Some(pid) = sym.parent
                    && let Some(parent) = file.symbol(pid)
                {
                    let entry = symbols_by_parent
                        .entry((parent.name.as_str(), sym.name.as_str()))
                        .or_default();
                    if entry.len() <= MAX_AMBIGUOUS_CANDIDATES {
                        entry.push((file.file, sym.id));
                    }
                } else {
                    for sep in ["::", "."] {
                        if let Some((prefix, _)) = sym.qualified_name.rsplit_once(sep) {
                            let leaf_parent = prefix.rsplit(sep).next().unwrap_or(prefix);
                            if !leaf_parent.is_empty() {
                                let entry = symbols_by_parent
                                    .entry((leaf_parent, sym.name.as_str()))
                                    .or_default();
                                if entry.len() <= MAX_AMBIGUOUS_CANDIDATES {
                                    entry.push((file.file, sym.id));
                                }
                            }
                            break;
                        }
                    }
                }
            }
        }

        let resolver = Resolver {
            files: &self.files,
            file_pos_by_id: &file_pos_by_id,
            symbols_by_name: &self.symbols_by_name,
            symbols_by_parent: &symbols_by_parent,
            import_targets: &self.import_targets,
            path_index: &path_index,
        };
        for file in &self.files {
            let meta = path_index.meta_for(file.file);
            let mut scope_file_set: HashSet<FileId> = HashSet::new();
            let mut scope_files: Vec<FileId> = Vec::new();
            let mut imports_by_local: HashMap<&str, (usize, &Import, &ImportedName)> =
                HashMap::new();
            let mut imp_order = 0usize;
            for imp in &file.imports {
                let qualifies = imp.kind == ImportKind::Include
                    || imp.kind == ImportKind::Using
                    || imp.names.iter().any(|n| n.is_wildcard && n.alias.is_none());
                if qualifies
                    && let Some(ImportTarget::Internal(targets)) =
                        self.import_targets.get(&(file.file, imp.id))
                {
                    for &fid in targets {
                        if scope_file_set.insert(fid) {
                            scope_files.push(fid);
                        }
                    }
                }
                if imp.kind != ImportKind::Include {
                    for n in &imp.names {
                        if !(n.is_wildcard && n.alias.is_none()) {
                            let local = n.alias.as_deref().unwrap_or(&n.name);
                            imports_by_local.entry(local).or_insert((imp_order, imp, n));
                            imp_order += 1;
                        }
                    }
                }
            }
            let mut file_types: HashSet<&str> = HashSet::new();
            let mut file_symbols_by_name: HashMap<&str, Vec<&Symbol>> = HashMap::new();
            for sym in &file.symbols {
                if is_type_kind(sym.kind) {
                    file_types.insert(sym.name.as_str());
                }
                file_symbols_by_name
                    .entry(sym.name.as_str())
                    .or_default()
                    .push(sym);
            }
            let file_idx = FileCallIndex {
                scope_files: &scope_files,
                scope_file_set: &scope_file_set,
                imports_by_local: &imports_by_local,
                types: &file_types,
                symbols_by_name: &file_symbols_by_name,
            };
            for call in &file.calls {
                let target = resolver.resolve_call(file, meta, &file_idx, call);
                match &target {
                    CallTarget::Internal(tf, ts) => {
                        self.resolved_callers_by_sym
                            .entry((*tf, *ts))
                            .or_default()
                            .push((file.file, call.id));
                    }
                    CallTarget::Ambiguous(cands) => {
                        for &(tf, ts) in cands {
                            self.resolved_callers_by_sym
                                .entry((tf, ts))
                                .or_default()
                                .push((file.file, call.id));
                        }
                    }
                    CallTarget::External { .. } => {}
                }
                self.call_targets.insert((file.file, call.id), target);
            }
        }
    }

    pub fn file(&self, id: FileId) -> Option<&FileIr> {
        self.files
            .get(id.0 as usize)
            .filter(|f| f.file == id)
            .or_else(|| self.files.iter().find(|f| f.file == id))
    }

    /// Resolved target of an import directive (`Internal` workspace files or `External`).
    pub fn import_target(&self, file_id: FileId, import_id: ImportId) -> ImportTarget {
        self.import_targets
            .get(&(file_id, import_id))
            .cloned()
            .unwrap_or(ImportTarget::External)
    }

    /// All imports in `file_id` that resolved to one or more workspace files.
    pub fn internal_imports(&self, file_id: FileId) -> Vec<(ImportId, Vec<FileId>)> {
        let Some(file) = self.file(file_id) else {
            return Vec::new();
        };
        file.imports
            .iter()
            .filter_map(|imp| match self.import_targets.get(&(file_id, imp.id)) {
                Some(ImportTarget::Internal(targets)) => Some((imp.id, targets.clone())),
                _ => None,
            })
            .collect()
    }

    /// All imports in `file_id` that crossed outside the workspace boundary.
    pub fn external_imports(&self, file_id: FileId) -> Vec<ImportId> {
        let Some(file) = self.file(file_id) else {
            return Vec::new();
        };
        file.imports
            .iter()
            .filter_map(|imp| match self.import_targets.get(&(file_id, imp.id)) {
                Some(ImportTarget::External) | None => Some(imp.id),
                Some(ImportTarget::Internal(_)) => None,
            })
            .collect()
    }

    /// Resolved target of a call site (`Internal`, `Ambiguous`, or `External`).
    pub fn call_target(&self, file_id: FileId, call_id: CallId) -> &CallTarget {
        self.call_targets
            .get(&(file_id, call_id))
            .unwrap_or(&DEFAULT_EXTERNAL_CALL)
    }

    /// All call sites that resolved (unambiguously or ambiguously) to `(file_id, sym_id)`.
    pub fn resolved_callers(&self, file_id: FileId, sym_id: SymbolId) -> Vec<(FileId, CallId)> {
        self.resolved_callers_by_sym
            .get(&(file_id, sym_id))
            .cloned()
            .unwrap_or_default()
    }

    /// All call sites in `file_id` that resolved as external.
    pub fn external_calls(&self, file_id: FileId) -> Vec<(CallId, &CallTarget)> {
        let Some(file) = self.file(file_id) else {
            return Vec::new();
        };
        file.calls
            .iter()
            .filter_map(|c| {
                let t = self.call_targets.get(&(file_id, c.id))?;
                matches!(t, CallTarget::External { .. }).then_some((c.id, t))
            })
            .collect()
    }

    /// All symbol definitions matching an exact identifier name.
    pub fn definitions(&self, name: &str) -> Vec<(&FileIr, &Symbol)> {
        self.symbols_by_name
            .get(name)
            .map(|locs| {
                locs.iter()
                    .filter_map(|&(fid, sid)| {
                        let f = self.file(fid)?;
                        Some((f, f.symbol(sid)?))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// All call sites whose leaf callee name matches `name`.
    pub fn callers(&self, name: &str) -> Vec<(&FileIr, &CallSite)> {
        self.calls_by_callee
            .get(name)
            .map(|locs| {
                locs.iter()
                    .filter_map(|&(fid, cid)| {
                        let f = self.file(fid)?;
                        Some((f, f.call(cid)?))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn callers_raw(&self, name: &str) -> &[(FileId, CallId)] {
        self.calls_by_callee
            .get(name)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// All call sites inside a given symbol.
    pub fn callees_of(&self, file_id: FileId, sym_id: SymbolId) -> Vec<&CallSite> {
        self.file(file_id)
            .map(|f| {
                f.calls
                    .iter()
                    .filter(|c| c.enclosing_symbol == Some(sym_id))
                    .collect()
            })
            .unwrap_or_default()
    }
}

// =============================================================================
// Workspace-relative ImportTarget & CallTarget Resolution
// =============================================================================

struct FileMeta {
    norm_path: String,
    dir_path: String,
    language: &'static str,
}

#[derive(Default)]
struct RustCrateEntry {
    crate_dirs: Vec<String>,
    lib_rs: Option<FileId>,
}

struct PathIndex {
    metas: HashMap<FileId, FileMeta>,
    lang_by_id: HashMap<FileId, &'static str>,
    by_exact: HashMap<String, Vec<FileId>>,
    by_exact_suffix: HashMap<String, Vec<FileId>>,
    by_stem: HashMap<String, Vec<FileId>>,
    by_stem_suffix: HashMap<String, Vec<FileId>>,
    by_stem_ci: HashMap<String, Vec<FileId>>,
    by_stem_suffix_ci: HashMap<String, Vec<FileId>>,
    by_dir: HashMap<String, Vec<FileId>>,
    by_dir_suffix: HashMap<String, Vec<FileId>>,
    by_module_symbol: HashMap<String, Vec<FileId>>,
    rust_crates: HashMap<String, RustCrateEntry>,
}

impl PathIndex {
    fn build(files: &[FileIr]) -> Self {
        let mut idx = Self {
            metas: HashMap::with_capacity(files.len()),
            lang_by_id: HashMap::with_capacity(files.len()),
            by_exact: HashMap::new(),
            by_exact_suffix: HashMap::new(),
            by_stem: HashMap::new(),
            by_stem_suffix: HashMap::new(),
            by_stem_ci: HashMap::new(),
            by_stem_suffix_ci: HashMap::new(),
            by_dir: HashMap::new(),
            by_dir_suffix: HashMap::new(),
            by_module_symbol: HashMap::new(),
            rust_crates: HashMap::new(),
        };

        for file in files {
            let norm = normalize_rel_path(&file.path);
            let dir = parent_dir(&norm);
            let stem = strip_file_ext(&norm);
            let file_name = norm.rsplit('/').next().unwrap_or(&norm);

            idx.lang_by_id.insert(file.file, file.language);
            idx.metas.insert(
                file.file,
                FileMeta {
                    norm_path: norm.clone(),
                    dir_path: dir.clone(),
                    language: file.language,
                },
            );

            if file.language == "rust" {
                let segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
                if let Some(src_pos) = segs.iter().rposition(|&s| s == "src")
                    && src_pos > 0
                {
                    let crate_name = segs[src_pos - 1].replace('-', "_");
                    let crate_dir = segs[..=src_pos].join("/");
                    let entry = idx.rust_crates.entry(crate_name).or_default();
                    entry.crate_dirs.push(crate_dir);
                    if segs.ends_with(&["src", "lib.rs"]) {
                        match entry.lib_rs {
                            Some(existing) if existing <= file.file => {}
                            _ => entry.lib_rs = Some(file.file),
                        }
                    }
                }
            }

            if !norm.is_empty() {
                push_raw(&mut idx.by_exact, norm.clone(), file.file);
                for suffix in segment_suffixes(&norm) {
                    push_raw(&mut idx.by_exact_suffix, suffix, file.file);
                }
            }

            if !stem.is_empty() {
                push_raw(&mut idx.by_stem, stem.clone(), file.file);
                push_raw(&mut idx.by_stem_ci, stem.to_ascii_lowercase(), file.file);
                for suffix in segment_suffixes(&stem) {
                    push_raw(
                        &mut idx.by_stem_suffix_ci,
                        suffix.to_ascii_lowercase(),
                        file.file,
                    );
                    push_raw(&mut idx.by_stem_suffix, suffix, file.file);
                }
            }

            // Directory-index aliases: `index.*`, `__init__.py`, `mod.rs`.
            let is_dir_index = (matches!(file.language, "javascript" | "typescript")
                && matches!(
                    file_name,
                    "index.ts"
                        | "index.tsx"
                        | "index.mts"
                        | "index.cts"
                        | "index.js"
                        | "index.jsx"
                        | "index.mjs"
                        | "index.cjs"
                        | "index.d.ts"
                ))
                || (file.language == "python" && file_name == "__init__.py")
                || (file.language == "rust" && file_name == "mod.rs");

            if is_dir_index && !dir.is_empty() {
                push_raw(&mut idx.by_stem, dir.clone(), file.file);
                push_raw(&mut idx.by_stem_ci, dir.to_ascii_lowercase(), file.file);
                for suffix in segment_suffixes(&dir) {
                    push_raw(
                        &mut idx.by_stem_suffix_ci,
                        suffix.to_ascii_lowercase(),
                        file.file,
                    );
                    push_raw(&mut idx.by_stem_suffix, suffix, file.file);
                }
            }

            if !dir.is_empty() {
                push_raw(&mut idx.by_dir, dir.clone(), file.file);
                for suffix in segment_suffixes(&dir) {
                    push_raw(&mut idx.by_dir_suffix, suffix, file.file);
                }
            }

            for sym in &file.symbols {
                if sym.kind == SymbolKind::Module {
                    let mod_key = normalize_module_key(&sym.qualified_name);
                    if !mod_key.is_empty() {
                        push_raw(&mut idx.by_module_symbol, mod_key, file.file);
                    }
                    let leaf_key = normalize_module_key(&sym.name);
                    if !leaf_key.is_empty() {
                        push_raw(&mut idx.by_module_symbol, leaf_key, file.file);
                    }
                }
            }
        }

        // Sort & deduplicate each bucket once in O(K log K) instead of O(K^2) Vec::contains.
        dedup_map(&mut idx.by_exact);
        dedup_map(&mut idx.by_exact_suffix);
        dedup_map(&mut idx.by_stem);
        dedup_map(&mut idx.by_stem_suffix);
        dedup_map(&mut idx.by_stem_ci);
        dedup_map(&mut idx.by_stem_suffix_ci);
        dedup_map(&mut idx.by_dir);
        dedup_map(&mut idx.by_dir_suffix);
        dedup_map(&mut idx.by_module_symbol);
        for entry in idx.rust_crates.values_mut() {
            entry.crate_dirs.sort();
            entry.crate_dirs.dedup();
        }

        idx
    }

    fn meta_for(&self, id: FileId) -> &FileMeta {
        &self.metas[&id]
    }

    fn filter_compat(&self, candidates: &[FileId], lang: &'static str) -> Vec<FileId> {
        let mut compat: Vec<FileId> = candidates
            .iter()
            .copied()
            .filter(|id| {
                self.lang_by_id
                    .get(id)
                    .is_some_and(|&l| languages_compatible(lang, l))
            })
            .collect();
        compat.sort();
        compat.dedup();
        compat
    }

    fn exact_any(&self, path: &str) -> Vec<FileId> {
        let mut out = self.by_exact.get(path).cloned().unwrap_or_default();
        out.sort();
        out.dedup();
        out
    }

    fn exact_suffix_any(&self, path: &str) -> Vec<FileId> {
        let mut out = self.by_exact_suffix.get(path).cloned().unwrap_or_default();
        out.sort();
        out.dedup();
        out
    }

    fn stem_compat(&self, path: &str, lang: &'static str) -> Vec<FileId> {
        self.by_stem
            .get(path)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }

    fn stem_suffix_compat(&self, path: &str, lang: &'static str) -> Vec<FileId> {
        self.by_stem_suffix
            .get(path)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }

    fn stem_ci_compat(&self, path: &str, lang: &'static str) -> Vec<FileId> {
        let low = path.to_ascii_lowercase();
        self.by_stem_ci
            .get(&low)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }

    fn stem_suffix_ci_compat(&self, path: &str, lang: &'static str) -> Vec<FileId> {
        let low = path.to_ascii_lowercase();
        self.by_stem_suffix_ci
            .get(&low)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }

    fn dir_compat(&self, dir: &str, lang: &'static str, exclude: FileId) -> Vec<FileId> {
        let Some(c) = self.by_dir.get(dir) else {
            return Vec::new();
        };
        let filtered = self.filter_compat(c, lang);
        exclude_self_if_others(filtered, exclude)
    }

    fn dir_suffix_compat(&self, dir: &str, lang: &'static str, exclude: FileId) -> Vec<FileId> {
        let Some(c) = self.by_dir_suffix.get(dir) else {
            return Vec::new();
        };
        let filtered = self.filter_compat(c, lang);
        exclude_self_if_others(filtered, exclude)
    }

    fn module_symbol_compat(&self, mod_key: &str, lang: &'static str) -> Vec<FileId> {
        self.by_module_symbol
            .get(mod_key)
            .map(|c| self.filter_compat(c, lang))
            .unwrap_or_default()
    }
}

fn push_raw(map: &mut HashMap<String, Vec<FileId>>, key: String, id: FileId) {
    map.entry(key).or_default().push(id);
}

fn dedup_map(map: &mut HashMap<String, Vec<FileId>>) {
    for ids in map.values_mut() {
        ids.sort_unstable();
        ids.dedup();
    }
}

fn exclude_self_if_others(files: Vec<FileId>, self_id: FileId) -> Vec<FileId> {
    let others: Vec<FileId> = files.iter().copied().filter(|&id| id != self_id).collect();
    if others.is_empty() { files } else { others }
}

fn languages_compatible(a: &'static str, b: &'static str) -> bool {
    if a == b {
        return true;
    }
    matches!(
        (a, b),
        ("javascript", "typescript")
            | ("typescript", "javascript")
            | ("c", "cpp")
            | ("cpp", "c")
            | ("php", "php_only")
            | ("php_only", "php")
            | ("java", "kotlin")
            | ("kotlin", "java")
    )
}

fn normalize_rel_path(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for seg in replaced.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if !parts.is_empty() && *parts.last().unwrap() != ".." {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn join_and_normalize(base_dir: &str, rel: &str) -> String {
    if base_dir.is_empty() {
        normalize_rel_path(rel)
    } else {
        normalize_rel_path(&format!("{base_dir}/{rel}"))
    }
}

fn parent_dir(norm: &str) -> String {
    match norm.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => String::new(),
    }
}

fn strip_file_ext(norm: &str) -> String {
    if let Some(base) = norm.strip_suffix(".d.ts") {
        return base.to_string();
    }
    match norm.rsplit_once('/') {
        Some((dir, file)) => match file.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => format!("{dir}/{stem}"),
            _ => norm.to_string(),
        },
        None => match norm.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem.to_string(),
            _ => norm.to_string(),
        },
    }
}

const MAX_SEGMENT_SUFFIXES: usize = 16;

fn segment_suffixes(norm: &str) -> Vec<String> {
    let mut out = Vec::new();
    let segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    let first = segs.len().saturating_sub(MAX_SEGMENT_SUFFIXES).max(1);
    for start in first..segs.len() {
        out.push(segs[start..].join("/"));
    }
    out
}

fn normalize_module_key(raw: &str) -> String {
    let s = raw.trim().trim_matches('\\').trim_matches('.');
    s.replace('\\', "/").replace("::", "/").replace('.', "/")
}

fn resolve_import(idx: &PathIndex, file: &FileIr, meta: &FileMeta, imp: &Import) -> ImportTarget {
    let module = imp.module.trim();
    if module.is_empty() {
        return ImportTarget::External;
    }

    let resolved = match file.language {
        "python" => resolve_python_import(idx, file.file, meta, imp),
        "javascript" | "typescript" => resolve_js_ts_import(idx, file.file, meta, module),
        "rust" => resolve_rust_import(idx, meta, module),
        "go" => resolve_go_import(idx, file.file, meta, module),
        "c" | "cpp" => resolve_c_include(idx, meta, module),
        "java" | "kotlin" => resolve_jvm_import(idx, file.file, meta, module),
        "csharp" => resolve_csharp_import(idx, file.file, meta, module),
        "php" | "php_only" => resolve_php_import(idx, meta, module),
        _ => resolve_generic_import(idx, file.file, meta, module),
    };

    if resolved.is_empty() {
        ImportTarget::External
    } else {
        ImportTarget::Internal(resolved)
    }
}

fn resolve_python_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    imp: &Import,
) -> Vec<FileId> {
    let module = imp.module.trim();
    let dots = module.bytes().take_while(|&b| b == b'.').count();
    let rest = &module[dots..];

    if dots > 0 {
        let mut base = meta.dir_path.clone();
        for _ in 1..dots {
            base = parent_dir(&base);
        }
        let target = if rest.is_empty() {
            base
        } else {
            let rel = rest.replace('.', "/");
            join_and_normalize(&base, &rel)
        };
        let mut found = if target.is_empty() {
            Vec::new()
        } else {
            let mut m = idx.stem_compat(&target, "python");
            if m.is_empty() {
                m = idx.dir_compat(&target, "python", self_id);
            }
            m
        };
        // For `from . import sub` or `from .pkg import sub`, also check submodule files.
        for name in &imp.names {
            if !name.is_wildcard && name.name != "*" && !name.name.is_empty() {
                let sub = join_and_normalize(&target, &name.name);
                let mut sm = idx.stem_compat(&sub, "python");
                if sm.is_empty() {
                    sm = idx.dir_compat(&sub, "python", self_id);
                }
                found.extend(sm);
            }
        }
        found.sort_unstable();
        found.dedup();
        return found;
    }

    let path = module.replace('.', "/");
    let mut found = idx.stem_compat(&path, "python");
    if found.is_empty() {
        found = idx.stem_suffix_compat(&path, "python");
    }
    if found.is_empty() {
        found = idx.dir_compat(&path, "python", self_id);
    }
    if found.is_empty() {
        found = idx.dir_suffix_compat(&path, "python", self_id);
    }
    if found.is_empty() {
        for name in &imp.names {
            if !name.is_wildcard && !name.name.contains('.') && !name.name.is_empty() {
                let sub = format!("{path}/{}", name.name);
                let mut sm = idx.stem_compat(&sub, "python");
                if sm.is_empty() {
                    sm = idx.stem_suffix_compat(&sub, "python");
                }
                found.extend(sm);
            }
        }
        found.sort_unstable();
        found.dedup();
    }
    found
}

fn resolve_js_ts_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    let mod_clean = module.replace('\\', "/");
    let is_relative = mod_clean.starts_with("./")
        || mod_clean.starts_with("../")
        || mod_clean == "."
        || mod_clean == "..";

    let candidates: Vec<String> = if is_relative {
        vec![join_and_normalize(&meta.dir_path, &mod_clean)]
    } else if let Some(stripped) = mod_clean
        .strip_prefix("@/")
        .or_else(|| mod_clean.strip_prefix("~/"))
    {
        let norm = normalize_rel_path(stripped);
        vec![norm.clone(), format!("src/{norm}")]
    } else {
        vec![normalize_rel_path(&mod_clean)]
    };

    for cand in candidates {
        if cand.is_empty() {
            continue;
        }
        let exact = idx.exact_any(&cand);
        if !exact.is_empty() {
            return exact;
        }
        let stem = strip_file_ext(&cand);
        if stem != cand {
            // Handles TypeScript ESM imports written with `.js` / `.jsx` / `.mjs` / `.cjs`.
            let m = idx.stem_compat(&stem, meta.language);
            if !m.is_empty() {
                return m;
            }
        }
        let m = idx.stem_compat(&cand, meta.language);
        if !m.is_empty() {
            return m;
        }
        if is_relative {
            let dm = idx.dir_compat(&cand, meta.language, self_id);
            if !dm.is_empty() {
                return dm;
            }
        }
    }
    Vec::new()
}

fn rust_crate_context(norm_path: &str) -> (String, Vec<String>) {
    let segs: Vec<&str> = norm_path.split('/').filter(|s| !s.is_empty()).collect();
    let src_pos = segs.iter().rposition(|&s| s == "src");
    let (crate_root, rel_segs) = match src_pos {
        Some(pos) => (segs[..=pos].join("/"), &segs[pos + 1..]),
        None => (String::new(), segs.as_slice()),
    };
    let mut mod_segs: Vec<String> = rel_segs.iter().map(|s| (*s).to_string()).collect();
    if let Some(last) = mod_segs.pop() {
        let stem = last.strip_suffix(".rs").unwrap_or(&last);
        if stem != "lib" && stem != "main" && stem != "mod" {
            mod_segs.push(stem.to_string());
        }
    }
    (crate_root, mod_segs)
}

fn resolve_rust_import(idx: &PathIndex, meta: &FileMeta, module: &str) -> Vec<FileId> {
    let cleaned = module
        .trim()
        .trim_end_matches("::*")
        .trim_end_matches("::")
        .trim();
    if cleaned.is_empty() {
        return Vec::new();
    }
    let raw_segs: Vec<&str> = cleaned
        .split("::")
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "*")
        .collect();
    if raw_segs.is_empty() {
        return Vec::new();
    }

    let (crate_root, cur_mod) = rust_crate_context(&meta.norm_path);
    let anchored = matches!(raw_segs[0], "crate" | "super" | "self");

    if anchored {
        let mut target_segs: Vec<&str> = Vec::new();
        let mut i = 0usize;
        match raw_segs[0] {
            "crate" => {
                i = 1;
            }
            "self" => {
                target_segs.extend(cur_mod.iter().map(String::as_str));
                i = 1;
            }
            "super" => {
                let mut depth = cur_mod.len();
                while i < raw_segs.len() && raw_segs[i] == "super" {
                    depth = depth.saturating_sub(1);
                    i += 1;
                }
                target_segs.extend(cur_mod[..depth].iter().map(String::as_str));
            }
            _ => {}
        }
        target_segs.extend(raw_segs[i..].iter().copied());

        // Try longest matching module file, peeling trailing item/symbol segments.
        for len in (1..=target_segs.len()).rev() {
            let rel = target_segs[..len].join("/");
            let full = join_and_normalize(&crate_root, &rel);
            let m = idx.stem_compat(&full, "rust");
            if !m.is_empty() {
                return m;
            }
        }
        // Fallback to crate root `lib.rs` or `main.rs`.
        for root_file in ["lib.rs", "main.rs"] {
            let root_path = join_and_normalize(&crate_root, root_file);
            let m = idx.exact_any(&root_path);
            if !m.is_empty() {
                return m;
            }
        }
        return Vec::new();
    }

    // Non-anchored path (`mod::Item` or workspace crate `other_crate::Item`).
    let joined = raw_segs.join("/");
    let m = idx.stem_compat(&joined, "rust");
    if !m.is_empty() {
        return m;
    }
    if raw_segs.len() >= 2 {
        let parent = raw_segs[..raw_segs.len() - 1].join("/");
        let m = idx.stem_compat(&parent, "rust");
        if !m.is_empty() {
            return m;
        }
    }
    // Check workspace crate root `<crate>/src/lib.rs` (normalizing `-` and `_`) via pre-built index.
    let first_norm = raw_segs[0].replace('-', "_");
    if let Some(entry) = idx.rust_crates.get(&first_norm) {
        if raw_segs.len() >= 2 {
            for crate_dir in &entry.crate_dirs {
                for len in (2..=raw_segs.len()).rev() {
                    let candidate = format!("{}/{}", crate_dir, raw_segs[1..len].join("/"));
                    let m = idx.stem_compat(&candidate, "rust");
                    if !m.is_empty() {
                        return m;
                    }
                }
            }
        }
        if let Some(lib_fid) = entry.lib_rs {
            return vec![lib_fid];
        }
    }
    Vec::new()
}

fn resolve_go_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    let mod_clean = module.replace('\\', "/");
    if mod_clean.starts_with("./") || mod_clean.starts_with("../") {
        let dir = join_and_normalize(&meta.dir_path, &mod_clean);
        return idx.dir_compat(&dir, "go", self_id);
    }
    let norm = normalize_rel_path(&mod_clean);
    let m = idx.dir_compat(&norm, "go", self_id);
    if !m.is_empty() {
        return m;
    }
    let ms = idx.dir_suffix_compat(&norm, "go", self_id);
    if !ms.is_empty() {
        return ms;
    }

    let segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    if segs.first().is_some_and(|s| s.contains('.')) {
        // Domain-prefixed Go module path (e.g. `github.com/org/repo/pkg/auth` -> `pkg/auth`).
        if segs.len() > 3 {
            let sub = segs[3..].join("/");
            let m = idx.dir_compat(&sub, "go", self_id);
            if !m.is_empty() {
                return m;
            }
        }
        if segs.len() > 2 {
            let sub = segs[2..].join("/");
            let m = idx.dir_compat(&sub, "go", self_id);
            if !m.is_empty() {
                return m;
            }
        }
    } else if segs.len() >= 3 {
        let sub = segs[1..].join("/");
        let m = idx.dir_compat(&sub, "go", self_id);
        if !m.is_empty() {
            return m;
        }
    }
    Vec::new()
}

fn resolve_c_include(idx: &PathIndex, meta: &FileMeta, module: &str) -> Vec<FileId> {
    let rel = join_and_normalize(&meta.dir_path, module);
    if !rel.is_empty() {
        let m = idx.exact_any(&rel);
        if !m.is_empty() {
            return m;
        }
    }
    let norm = normalize_rel_path(module);
    let m = idx.exact_any(&norm);
    if !m.is_empty() {
        return m;
    }
    idx.exact_suffix_any(&norm)
}

fn resolve_jvm_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    if let Some(pkg) = module.strip_suffix(".*") {
        let dir = pkg.trim().replace('.', "/");
        let m = idx.dir_compat(&dir, meta.language, self_id);
        if !m.is_empty() {
            return m;
        }
        return idx.dir_suffix_compat(&dir, meta.language, self_id);
    }
    let path = module.trim().replace('.', "/");
    let m = idx.stem_compat(&path, meta.language);
    if !m.is_empty() {
        return m;
    }
    let ms = idx.stem_suffix_compat(&path, meta.language);
    if !ms.is_empty() {
        return ms;
    }
    if let Some((parent, _)) = path.rsplit_once('/') {
        let m = idx.stem_compat(parent, meta.language);
        if !m.is_empty() {
            return m;
        }
        let ms = idx.stem_suffix_compat(parent, meta.language);
        if !ms.is_empty() {
            return ms;
        }
        if meta.language == "kotlin" {
            let dm = idx.dir_suffix_compat(parent, meta.language, self_id);
            if !dm.is_empty() {
                return dm;
            }
        }
    }
    Vec::new()
}

fn resolve_csharp_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    let key = normalize_module_key(module);
    let m = idx.module_symbol_compat(&key, meta.language);
    if !m.is_empty() {
        return m;
    }
    let dm = idx.dir_compat(&key, meta.language, self_id);
    if !dm.is_empty() {
        return dm;
    }
    let dms = idx.dir_suffix_compat(&key, meta.language, self_id);
    if !dms.is_empty() {
        return dms;
    }
    let sm = idx.stem_compat(&key, meta.language);
    if !sm.is_empty() {
        return sm;
    }
    idx.stem_suffix_compat(&key, meta.language)
}

fn resolve_php_import(idx: &PathIndex, meta: &FileMeta, module: &str) -> Vec<FileId> {
    let trimmed = module.trim().trim_start_matches('\\');
    if trimmed.contains('/') || trimmed.ends_with(".php") {
        let rel = join_and_normalize(&meta.dir_path, trimmed);
        let m = idx.exact_any(&rel);
        if !m.is_empty() {
            return m;
        }
        let norm = normalize_rel_path(trimmed);
        let m = idx.exact_any(&norm);
        if !m.is_empty() {
            return m;
        }
    }
    let path = trimmed.replace('\\', "/");
    let m = idx.stem_compat(&path, meta.language);
    if !m.is_empty() {
        return m;
    }
    let ms = idx.stem_suffix_compat(&path, meta.language);
    if !ms.is_empty() {
        return ms;
    }
    let ci = idx.stem_ci_compat(&path, meta.language);
    if !ci.is_empty() {
        return ci;
    }
    let cis = idx.stem_suffix_ci_compat(&path, meta.language);
    if !cis.is_empty() {
        return cis;
    }
    let mod_sym = idx.module_symbol_compat(&path, meta.language);
    if !mod_sym.is_empty() {
        return mod_sym;
    }
    if let Some((parent, _)) = path.rsplit_once('/') {
        let m = idx.stem_compat(parent, meta.language);
        if !m.is_empty() {
            return m;
        }
        let ci = idx.stem_ci_compat(parent, meta.language);
        if !ci.is_empty() {
            return ci;
        }
    }
    Vec::new()
}

fn resolve_generic_import(
    idx: &PathIndex,
    self_id: FileId,
    meta: &FileMeta,
    module: &str,
) -> Vec<FileId> {
    let mod_clean = module.replace('\\', "/");
    if mod_clean.starts_with("./") || mod_clean.starts_with("../") {
        let rel = join_and_normalize(&meta.dir_path, &mod_clean);
        let m = idx.exact_any(&rel);
        if !m.is_empty() {
            return m;
        }
        let sm = idx.stem_compat(&rel, meta.language);
        if !sm.is_empty() {
            return sm;
        }
        return idx.dir_compat(&rel, meta.language, self_id);
    }
    let norm = normalize_rel_path(&mod_clean);
    let m = idx.exact_any(&norm);
    if !m.is_empty() {
        return m;
    }
    let sm = idx.stem_compat(&norm, meta.language);
    if !sm.is_empty() {
        return sm;
    }
    let sms = idx.stem_suffix_compat(&norm, meta.language);
    if !sms.is_empty() {
        return sms;
    }
    let key = normalize_module_key(module);
    idx.module_symbol_compat(&key, meta.language)
}

// =============================================================================
// CallTarget Resolution (Strict 3-Tier Priority)
// =============================================================================

#[inline]
fn is_primary_callable(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Function | SymbolKind::Method | SymbolKind::Macro | SymbolKind::Label
    )
}

#[inline]
fn is_secondary_callable(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Class | SymbolKind::Struct | SymbolKind::Variable | SymbolKind::Constant
    )
}

fn is_type_kind(kind: SymbolKind) -> bool {
    matches!(
        kind,
        SymbolKind::Class
            | SymbolKind::Struct
            | SymbolKind::Impl
            | SymbolKind::Trait
            | SymbolKind::Interface
            | SymbolKind::Enum
    )
}

fn receiver_root(recv: &str) -> &str {
    let mut end = recv.len();
    for sep in ["::", "->", "?.", "."] {
        if let Some(pos) = recv.find(sep)
            && pos < end
        {
            end = pos;
        }
    }
    recv[..end].trim()
}

fn symbol_matches_parent_name(file: &FileIr, sym: &Symbol, parent_name: &str) -> bool {
    if let Some(pid) = sym.parent
        && let Some(parent) = file.symbol(pid)
        && (parent.name == parent_name || parent.qualified_name == parent_name)
    {
        return true;
    }
    // Go methods carry `Receiver.Method` in `qualified_name` with `parent == None`.
    for sep in ["::", "."] {
        if let Some((prefix, _)) = sym.qualified_name.rsplit_once(sep)
            && (prefix == parent_name || prefix.rsplit(sep).next() == Some(parent_name))
        {
            return true;
        }
    }
    false
}

fn enclosing_type_name(file: &FileIr, enclosing_sym: Option<SymbolId>) -> Option<&str> {
    let mut cur = enclosing_sym;
    let mut hops = 0usize;
    while let Some(sid) = cur {
        if hops > 16 {
            break;
        }
        hops += 1;
        let sym = file.symbol(sid)?;
        if is_type_kind(sym.kind) {
            return Some(sym.name.as_str());
        }
        if sym.parent.is_none()
            && let Some((prefix, _)) = sym.qualified_name.rsplit_once('.')
            && !prefix.is_empty()
        {
            return Some(prefix);
        }
        cur = sym.parent;
    }
    None
}

fn callables_in_list(
    file: &FileIr,
    syms: &[&Symbol],
    parent_filter: Option<&str>,
) -> Vec<(FileId, SymbolId)> {
    let mut primary = Vec::new();
    let mut secondary = Vec::new();
    for &sym in syms {
        if let Some(pf) = parent_filter
            && !symbol_matches_parent_name(file, sym, pf)
        {
            continue;
        }
        if is_primary_callable(sym.kind) {
            primary.push((file.file, sym.id));
        } else if is_secondary_callable(sym.kind) {
            secondary.push((file.file, sym.id));
        }
    }
    if !primary.is_empty() {
        primary
    } else {
        secondary
    }
}

fn finalize_candidates(mut cands: Vec<(FileId, SymbolId)>) -> CallTarget {
    cands.sort();
    cands.dedup();
    if cands.len() > MAX_AMBIGUOUS_CANDIDATES {
        cands.truncate(MAX_AMBIGUOUS_CANDIDATES);
    }
    match cands.len() {
        0 => CallTarget::External {
            import: None,
            module: None,
        },
        1 => CallTarget::Internal(cands[0].0, cands[0].1),
        _ => CallTarget::Ambiguous(cands),
    }
}

fn collect_in_files(
    files: &[FileIr],
    file_pos_by_id: &HashMap<FileId, usize>,
    target_files: &[FileId],
    sym_name: &str,
    parent_filter: Option<&str>,
) -> Vec<(FileId, SymbolId)> {
    let mut primary = Vec::new();
    let mut secondary = Vec::new();
    for &fid in target_files {
        let Some(&pos) = file_pos_by_id.get(&fid) else {
            continue;
        };
        let f = &files[pos];
        for sym in &f.symbols {
            if sym.name != sym_name {
                continue;
            }
            if let Some(pf) = parent_filter
                && !symbol_matches_parent_name(f, sym, pf)
            {
                continue;
            }
            if is_primary_callable(sym.kind) {
                primary.push((f.file, sym.id));
                if primary.len() > MAX_AMBIGUOUS_CANDIDATES {
                    return primary;
                }
            } else if is_secondary_callable(sym.kind) && secondary.len() <= MAX_AMBIGUOUS_CANDIDATES
            {
                secondary.push((f.file, sym.id));
            }
        }
    }
    if !primary.is_empty() {
        primary
    } else {
        secondary
    }
}

struct FileCallIndex<'a> {
    scope_files: &'a [FileId],
    scope_file_set: &'a HashSet<FileId>,
    imports_by_local: &'a HashMap<&'a str, (usize, &'a Import, &'a ImportedName)>,
    types: &'a HashSet<&'a str>,
    symbols_by_name: &'a HashMap<&'a str, Vec<&'a Symbol>>,
}

impl<'a> FileCallIndex<'a> {
    fn first_import_matching(
        &self,
        recv: &str,
        root: &str,
    ) -> Option<(&'a Import, &'a ImportedName)> {
        let a = self.imports_by_local.get(recv);
        let b = if root != recv {
            self.imports_by_local.get(root)
        } else {
            None
        };
        match (a, b) {
            (Some(&(ia, imp_a, na)), Some(&(ib, imp_b, nb))) => {
                if ia <= ib {
                    Some((imp_a, na))
                } else {
                    Some((imp_b, nb))
                }
            }
            (Some(&(_, imp, n)), None) | (None, Some(&(_, imp, n))) => Some((imp, n)),
            (None, None) => None,
        }
    }
}

struct Resolver<'a> {
    files: &'a [FileIr],
    file_pos_by_id: &'a HashMap<FileId, usize>,
    symbols_by_name: &'a HashMap<String, Vec<(FileId, SymbolId)>>,
    symbols_by_parent: &'a HashMap<(&'a str, &'a str), Vec<(FileId, SymbolId)>>,
    import_targets: &'a HashMap<(FileId, ImportId), ImportTarget>,
    path_index: &'a PathIndex,
}

impl<'a> Resolver<'a> {
    fn resolve_call(
        &self,
        file: &FileIr,
        meta: &FileMeta,
        file_idx: &FileCallIndex<'_>,
        call: &CallSite,
    ) -> CallTarget {
        let files = self.files;
        let file_pos_by_id = self.file_pos_by_id;
        let symbols_by_name = self.symbols_by_name;
        let import_targets = self.import_targets;
        let path_index = self.path_index;
        let scope_files = file_idx.scope_files;
        let scope_file_set = file_idx.scope_file_set;
        let same_name_syms = file_idx
            .symbols_by_name
            .get(call.callee_name.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        // Tier 1: Same-file lexical definition.
        if let Some(ref recv) = call.receiver {
            let root = receiver_root(recv);
            if matches!(recv.as_str(), "self" | "this" | "$this" | "Self" | "cls") {
                if let Some(type_name) = enclosing_type_name(file, call.enclosing_symbol) {
                    let cands = callables_in_list(file, same_name_syms, Some(type_name));
                    if !cands.is_empty() {
                        return finalize_candidates(cands);
                    }
                }
            } else if file_idx
                .first_import_matching(recv.as_str(), root)
                .is_none()
            {
                let same_type =
                    file_idx.types.contains(recv.as_str()) || file_idx.types.contains(root);
                if same_type {
                    let cands = callables_in_list(file, same_name_syms, Some(root));
                    if !cands.is_empty() {
                        return finalize_candidates(cands);
                    }
                }
            }
        } else {
            let enclosing_type = enclosing_type_name(file, call.enclosing_symbol);
            let mut primary = Vec::new();
            let mut secondary = Vec::new();
            for &sym in same_name_syms {
                let same_lexical = sym.parent.is_none()
                    || sym.parent == call.enclosing_symbol
                    || (enclosing_type.is_some()
                        && sym
                            .parent
                            .and_then(|pid| file.symbol(pid))
                            .is_some_and(|p| Some(p.name.as_str()) == enclosing_type));
                if !same_lexical {
                    continue;
                }
                if is_primary_callable(sym.kind) {
                    primary.push((file.file, sym.id));
                } else if is_secondary_callable(sym.kind) {
                    secondary.push((file.file, sym.id));
                }
            }
            let found = if !primary.is_empty() {
                primary
            } else {
                secondary
            };
            if !found.is_empty() {
                return finalize_candidates(found);
            }
        }

        // Tier 2: Explicitly imported symbol or alias.
        if let Some(ref recv) = call.receiver {
            let root = receiver_root(recv);
            if let Some((imp, n)) = file_idx.first_import_matching(recv.as_str(), root) {
                match import_targets.get(&(file.file, imp.id)) {
                    Some(ImportTarget::Internal(target_files)) => {
                        let parent_hint = (!n.is_wildcard && n.name != "default" && n.name != "*")
                            .then_some(n.name.as_str());
                        let mut cands = parent_hint
                            .map(|pf| {
                                collect_in_files(
                                    files,
                                    file_pos_by_id,
                                    target_files,
                                    &call.callee_name,
                                    Some(pf),
                                )
                            })
                            .unwrap_or_default();
                        if cands.is_empty() {
                            cands = collect_in_files(
                                files,
                                file_pos_by_id,
                                target_files,
                                &call.callee_name,
                                None,
                            );
                        }
                        if cands.is_empty() {
                            return CallTarget::External {
                                import: Some(imp.id),
                                module: Some(imp.module.clone()),
                            };
                        }
                        return finalize_candidates(cands);
                    }
                    Some(ImportTarget::External) | None => {
                        return CallTarget::External {
                            import: Some(imp.id),
                            module: Some(imp.module.clone()),
                        };
                    }
                }
            }
            // Direct Rust path calls (`crate::mod::fn()`, `super::mod::fn()`, `self::mod::fn()`).
            if file.language == "rust"
                && (recv.starts_with("crate::")
                    || recv.starts_with("super::")
                    || recv.starts_with("self::")
                    || matches!(recv.as_str(), "crate" | "super" | "self"))
            {
                let target_files = resolve_rust_import(path_index, meta, recv);
                if !target_files.is_empty() {
                    let cands = collect_in_files(
                        files,
                        file_pos_by_id,
                        &target_files,
                        &call.callee_name,
                        None,
                    );
                    if !cands.is_empty() {
                        return finalize_candidates(cands);
                    }
                }
                return CallTarget::External {
                    import: None,
                    module: Some(recv.clone()),
                };
            }
        } else if let Some(&(_, imp, n)) = file_idx.imports_by_local.get(call.callee_name.as_str())
        {
            match import_targets.get(&(file.file, imp.id)) {
                Some(ImportTarget::Internal(target_files)) => {
                    let lookup = if n.name == "default" {
                        call.callee_name.as_str()
                    } else {
                        n.name.as_str()
                    };
                    let cands = collect_in_files(files, file_pos_by_id, target_files, lookup, None);
                    if cands.is_empty() {
                        return CallTarget::External {
                            import: Some(imp.id),
                            module: Some(imp.module.clone()),
                        };
                    }
                    return finalize_candidates(cands);
                }
                Some(ImportTarget::External) | None => {
                    return CallTarget::External {
                        import: Some(imp.id),
                        module: Some(imp.module.clone()),
                    };
                }
            }
        }

        // Tier 3a: Internal wildcard imports, C# namespace imports, and C `#include`d local headers.
        if !scope_files.is_empty()
            && let Some(locs) = symbols_by_name.get(&call.callee_name)
        {
            let mut primary = Vec::new();
            let mut secondary = Vec::new();
            if locs.len() <= scope_files.len() * 4 {
                for &(fid, sid) in locs {
                    if !scope_file_set.contains(&fid) {
                        continue;
                    }
                    let Some(&pos) = file_pos_by_id.get(&fid) else {
                        continue;
                    };
                    let f = &files[pos];
                    let Some(sym) = f.symbol(sid) else {
                        continue;
                    };
                    if is_primary_callable(sym.kind) {
                        primary.push((fid, sid));
                        if primary.len() > MAX_AMBIGUOUS_CANDIDATES {
                            break;
                        }
                    } else if is_secondary_callable(sym.kind)
                        && secondary.len() <= MAX_AMBIGUOUS_CANDIDATES
                    {
                        secondary.push((fid, sid));
                    }
                }
            } else {
                let cands =
                    collect_in_files(files, file_pos_by_id, scope_files, &call.callee_name, None);
                if !cands.is_empty() {
                    return finalize_candidates(cands);
                }
            }
            let cands = if !primary.is_empty() {
                primary
            } else {
                secondary
            };
            if !cands.is_empty() {
                return finalize_candidates(cands);
            }
        }

        // Tier 3b: Workspace-wide fallback (preferring same language family and matching receiver).
        let Some(locs) = symbols_by_name.get(&call.callee_name) else {
            return CallTarget::External {
                import: None,
                module: None,
            };
        };

        // Fast O(1) receiver-parent lookup when a receiver is present.
        if let Some(ref recv) = call.receiver {
            let root = receiver_root(recv);
            if let Some(parent_locs) = self
                .symbols_by_parent
                .get(&(root, call.callee_name.as_str()))
                && !parent_locs.is_empty()
            {
                let mut same_lang_primary = Vec::new();
                let mut any_primary = Vec::new();
                for &(fid, sid) in parent_locs {
                    let Some(&pos) = file_pos_by_id.get(&fid) else {
                        continue;
                    };
                    let f = &files[pos];
                    if languages_compatible(file.language, f.language) {
                        same_lang_primary.push((fid, sid));
                    }
                    any_primary.push((fid, sid));
                }
                let narrowed = if !same_lang_primary.is_empty() {
                    same_lang_primary
                } else {
                    any_primary
                };
                if !narrowed.is_empty() {
                    return finalize_candidates(narrowed);
                }
            }
        }

        let mut primary_same = Vec::new();
        let mut secondary_same = Vec::new();
        let mut primary_any = Vec::new();
        let mut secondary_any = Vec::new();
        for &(fid, sid) in locs {
            let Some(&pos) = file_pos_by_id.get(&fid) else {
                continue;
            };
            let f = &files[pos];
            let Some(sym) = f.symbol(sid) else {
                continue;
            };
            let same_lang = languages_compatible(file.language, f.language);
            if is_primary_callable(sym.kind) {
                if same_lang {
                    primary_same.push((fid, sid));
                    if primary_same.len() > MAX_AMBIGUOUS_CANDIDATES {
                        break;
                    }
                }
                if primary_any.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    primary_any.push((fid, sid));
                }
            } else if is_secondary_callable(sym.kind) {
                if same_lang && secondary_same.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    secondary_same.push((fid, sid));
                }
                if secondary_any.len() <= MAX_AMBIGUOUS_CANDIDATES {
                    secondary_any.push((fid, sid));
                }
            }
        }

        let cands = if !primary_same.is_empty() {
            primary_same
        } else if !secondary_same.is_empty() {
            secondary_same
        } else if !primary_any.is_empty() {
            primary_any
        } else {
            secondary_any
        };

        finalize_candidates(cands)
    }
}
