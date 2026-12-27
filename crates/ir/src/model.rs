//! Core Unified Semantic IR data structures shared by code-graph indexers and SAST engines.

use std::collections::HashMap;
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
    pub declared_type: Option<String>,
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

static DEFAULT_EXTERNAL_IMPORT: ImportTarget = ImportTarget::External;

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
        let idx = crate::resolve::build_workspace_indices(&self.files);
        self.symbols_by_name = idx.symbols_by_name;
        self.calls_by_callee = idx.calls_by_callee;
        self.import_targets = idx.import_targets;
        self.call_targets = idx.call_targets;
        self.resolved_callers_by_sym = idx.resolved_callers_by_sym;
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

    /// Borrowed resolved target of an import directive (zero-allocation).
    pub fn import_target_ref(&self, file_id: FileId, import_id: ImportId) -> &ImportTarget {
        self.import_targets
            .get(&(file_id, import_id))
            .unwrap_or(&DEFAULT_EXTERNAL_IMPORT)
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

    /// Borrowed slice of call sites that resolved to `(file_id, sym_id)` (zero-allocation).
    pub fn resolved_callers_slice(&self, file_id: FileId, sym_id: SymbolId) -> &[(FileId, CallId)] {
        self.resolved_callers_by_sym
            .get(&(file_id, sym_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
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
