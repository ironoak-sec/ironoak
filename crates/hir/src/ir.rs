//! Unified polyglot High-Level Intermediate Representation (HIR).
//!
//! Pure syntax-level representation lowered from Ironoak CSTs.

use crate::types::{HirType, LanguageSemantics, language_semantics, parse_type};

/// Half-open UTF-8 byte span `[start, end)` in the source file.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    #[inline]
    pub const fn new(start: u32, end: u32) -> Self {
        Self { start, end }
    }

    #[inline]
    pub const fn merge(self, other: Self) -> Self {
        let start = if self.start <= other.start {
            self.start
        } else {
            other.start
        };
        let end = if self.end >= other.end {
            self.end
        } else {
            other.end
        };
        Self { start, end }
    }

    #[inline]
    pub const fn len(self) -> u32 {
        self.end.saturating_sub(self.start)
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }
}

/// Syntactic visibility/access level of a declaration.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum HirVisibility {
    /// Language default (no explicit visibility modifier written).
    #[default]
    Default,
    /// Public / exported across module or package boundaries (`public`, `pub`, `open`, Go uppercase).
    Public,
    /// Accessible to subclasses / derived types (`protected`).
    Protected,
    /// Module / crate / package / assembly internal (`internal`, `pub(crate)`, `fileprivate`).
    Internal,
    /// Strictly file- or type-private (`private`, C/C++ file-scope `static`).
    Private,
}

/// Parameter passing / aliasing mode declared in the host language.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum HirParamMode {
    /// Passed by value (or language default object-reference passing).
    #[default]
    ByValue,
    /// Immutable borrow/reference (`const T&`, `&T`, C# `in`).
    ByRef,
    /// Mutable borrow/reference (`T&`, `&mut T`, C# `ref`, PHP `&$x`, Swift `inout`).
    ByMutRef,
    /// Write-only output parameter (C# `out`).
    Out,
}

/// Kind of deterministic scope-exit resource or lock construct.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ResourceScopeKind {
    /// Python `with` / `async with` context manager.
    With,
    /// C# `using (...) { ... }` or declaration `using var x = ...;`.
    Using,
    /// Mutual exclusion scope (`lock` in C#, `synchronized` in Java).
    Lock,
    /// Pinned memory scope (`fixed` in C#).
    Fixed,
}

/// Operand of a `sizeof` or `alignof` expression.
#[derive(Clone, Debug, PartialEq)]
pub enum SizeOfOperand {
    /// Explicit type operand (`sizeof(int)`, `sizeof(struct Foo *)`).
    Type(String),
    /// Expression operand (`sizeof(buf)`, `sizeof *p`).
    Expr(Box<HirExpr>),
}

/// Top-level lowered representation of a single source file.
#[derive(Clone, Debug, PartialEq)]
pub struct HirFile {
    pub language: &'static str,
    pub imports: Vec<HirImport>,
    pub classes: Vec<HirClass>,
    pub functions: Vec<HirFn>,
    pub top_stmts: Vec<HirStmt>,
    pub consts: Vec<(String, HirLiteral)>,
}

impl HirFile {
    pub fn new(language: &'static str) -> Self {
        Self {
            language,
            imports: Vec::new(),
            classes: Vec::new(),
            functions: Vec::new(),
            top_stmts: Vec::new(),
            consts: Vec::new(),
        }
    }

    /// Returns the host-language execution semantics for this file.
    pub const fn semantics(&self) -> LanguageSemantics {
        language_semantics(self.language)
    }
}

/// Import / include / use / require directive.
#[derive(Clone, Debug, PartialEq)]
pub struct HirImport {
    pub module: String,
    pub names: Vec<(String, Option<String>)>,
    pub span: Span,
}

/// Class, struct, interface, trait, record, or module type declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct HirClass {
    pub name: String,
    pub bases: Vec<String>,
    pub annotations: Vec<String>,
    pub visibility: HirVisibility,
    pub is_exported: bool,
    pub fields: Vec<HirField>,
    pub methods: Vec<HirFn>,
    pub span: Span,
}

/// Field or property member on a class/struct.
#[derive(Clone, Debug, PartialEq)]
pub struct HirField {
    pub name: String,
    pub ty: Option<String>,
    pub init: Option<HirExpr>,
    pub is_const: bool,
    pub visibility: HirVisibility,
    pub is_static: bool,
    pub span: Span,
}

impl HirField {
    /// Parses `self.ty` into a structured [`HirType`] for `language`.
    pub fn parsed_type(&self, language: &str) -> Option<HirType> {
        self.ty.as_deref().map(|t| parse_type(language, t))
    }
}

/// Function, method, or closure parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct HirParam {
    pub name: String,
    pub ty: Option<String>,
    pub mode: HirParamMode,
    pub annotations: Vec<String>,
    pub default: Option<HirExpr>,
    pub span: Span,
}

impl HirParam {
    /// Parses `self.ty` into a structured [`HirType`] for `language`.
    pub fn parsed_type(&self, language: &str) -> Option<HirType> {
        self.ty.as_deref().map(|t| parse_type(language, t))
    }
}

/// Function, method, constructor, or local function definition.
#[derive(Clone, Debug, PartialEq)]
pub struct HirFn {
    pub name: String,
    pub class_name: Option<String>,
    pub params: Vec<HirParam>,
    pub return_ty: Option<String>,
    pub annotations: Vec<String>,
    pub visibility: HirVisibility,
    pub is_static: bool,
    pub is_extern: bool,
    pub is_exported: bool,
    pub is_method: bool,
    pub is_constructor: bool,
    pub is_async: bool,
    pub is_test: bool,
    pub body: Vec<HirStmt>,
    pub span: Span,
}

impl HirFn {
    /// Parses `self.return_ty` into a structured [`HirType`] for `language`.
    pub fn parsed_return_type(&self, language: &str) -> Option<HirType> {
        self.return_ty.as_deref().map(|t| parse_type(language, t))
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
    ConcatAssign,
    BitOrAssign,
    BitAndAssign,
    NullCoalesceAssign,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    BitNot,
    Plus,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    In,
    NotIn,
    Is,
    IsNot,
    RegexMatch,
    RegexNotMatch,
    NullCoalesce,
    Pipeline,
}

/// L-value / binding target in declarations and assignments.
#[derive(Clone, Debug, PartialEq)]
pub enum HirTarget {
    Ident(String),
    Field {
        base: Box<HirExpr>,
        field: String,
    },
    Index {
        base: Box<HirExpr>,
        index: Box<HirExpr>,
    },
    Destructure(Vec<HirTarget>),
    Wildcard,
}

/// Single arm of a `switch` / `match` / `case` / `when` statement.
#[derive(Clone, Debug, PartialEq)]
pub struct HirSwitchArm {
    pub patterns: Vec<HirExpr>,
    pub body: Vec<HirStmt>,
    pub falls_through: bool,
    pub span: Span,
}

/// Exception handler clause inside a `try` statement.
#[derive(Clone, Debug, PartialEq)]
pub struct HirCatch {
    pub var_name: Option<String>,
    pub ty: Option<String>,
    pub body: Vec<HirStmt>,
    pub span: Span,
}

/// Statement node in the unified HIR.
#[derive(Clone, Debug, PartialEq)]
pub enum HirStmt {
    VarDecl {
        target: HirTarget,
        ty: Option<String>,
        init: Option<HirExpr>,
        is_const: bool,
        span: Span,
    },
    Assign {
        target: HirTarget,
        op: AssignOp,
        value: HirExpr,
        span: Span,
    },
    Expr {
        expr: HirExpr,
        span: Span,
    },
    If {
        cond: HirExpr,
        then_body: Vec<HirStmt>,
        else_body: Vec<HirStmt>,
        span: Span,
    },
    Switch {
        scrutinee: HirExpr,
        arms: Vec<HirSwitchArm>,
        default: Vec<HirStmt>,
        span: Span,
    },
    Loop {
        init: Option<Box<HirStmt>>,
        cond: Option<HirExpr>,
        update: Option<Box<HirStmt>>,
        iter_var: Option<HirTarget>,
        iter_expr: Option<HirExpr>,
        body: Vec<HirStmt>,
        is_do_while: bool,
        span: Span,
    },
    Try {
        /// Resources automatically closed on exit (e.g., Java `try (Resource r = ...)`).
        resources: Vec<HirStmt>,
        body: Vec<HirStmt>,
        catches: Vec<HirCatch>,
        finally: Vec<HirStmt>,
        span: Span,
    },
    /// Deterministic scope-exit resource or lock construct (`with`, `using`, `lock`, `synchronized`, `fixed`).
    ScopedResource {
        kind: ResourceScopeKind,
        /// Resource acquisition declarations/expressions (e.g., `fh = open("f")`, lock monitor expr).
        resources: Vec<HirStmt>,
        /// Scoped body; empty for declaration-scoped C# `using var x = ...;` (disposed on enclosing block exit).
        body: Vec<HirStmt>,
        is_async: bool,
        span: Span,
    },
    /// Deferred LIFO cleanup executed on enclosing function/scope exit (Go `defer`, Swift `defer`).
    Defer {
        body: Vec<HirStmt>,
        span: Span,
    },
    /// Concurrent task/goroutine spawn (Go `go expr`).
    Spawn {
        expr: HirExpr,
        span: Span,
    },
    /// Labeled statement target (`cleanup: free(p);`).
    Label {
        name: String,
        stmt: Option<Box<HirStmt>>,
        span: Span,
    },
    /// Unconditional jump to a label (`goto cleanup;`).
    Goto {
        label: String,
        span: Span,
    },
    Return {
        value: Option<HirExpr>,
        span: Span,
    },
    Throw {
        value: Option<HirExpr>,
        span: Span,
    },
    Break {
        label: Option<String>,
        span: Span,
    },
    Continue {
        label: Option<String>,
        span: Span,
    },
    Block {
        stmts: Vec<HirStmt>,
        span: Span,
    },
    LocalFn(HirFn),
}

impl HirStmt {
    pub fn span(&self) -> Span {
        match self {
            Self::VarDecl { span, .. }
            | Self::Assign { span, .. }
            | Self::Expr { span, .. }
            | Self::If { span, .. }
            | Self::Switch { span, .. }
            | Self::Loop { span, .. }
            | Self::Try { span, .. }
            | Self::ScopedResource { span, .. }
            | Self::Defer { span, .. }
            | Self::Spawn { span, .. }
            | Self::Label { span, .. }
            | Self::Goto { span, .. }
            | Self::Return { span, .. }
            | Self::Throw { span, .. }
            | Self::Break { span, .. }
            | Self::Continue { span, .. }
            | Self::Block { span, .. } => *span,
            Self::LocalFn(f) => f.span,
        }
    }
}

/// Single argument in a call expression.
#[derive(Clone, Debug, PartialEq)]
pub struct HirArg {
    pub name: Option<String>,
    pub value: HirExpr,
    pub is_spread: bool,
}

/// Piece of an interpolated string / template literal.
#[derive(Clone, Debug, PartialEq)]
pub enum HirTemplatePart {
    Literal(String),
    Expr(HirExpr),
}

/// Constant literal value.
#[derive(Clone, Debug, PartialEq)]
pub enum HirLiteral {
    Int(i64),
    Float(f64),
    Bool(bool),
    Null,
    Str(String),
    Regex { pattern: String, flags: String },
}

/// Expression node in the unified HIR.
#[derive(Clone, Debug, PartialEq)]
pub enum HirExpr {
    Lit {
        value: HirLiteral,
        span: Span,
    },
    Ident {
        name: String,
        span: Span,
    },
    Field {
        base: Box<HirExpr>,
        field: String,
        optional: bool,
        span: Span,
    },
    Index {
        base: Box<HirExpr>,
        index: Box<HirExpr>,
        optional: bool,
        span: Span,
    },
    /// Sub-sequence slice (`a[lo:hi:step]` in Python, `s[lo:hi]` in Go).
    Slice {
        base: Box<HirExpr>,
        start: Option<Box<HirExpr>>,
        end: Option<Box<HirExpr>>,
        step: Option<Box<HirExpr>>,
        span: Span,
    },
    /// Numeric or iterator range (`0..n`, `0..=n`, `0..<n`, `0...n`).
    Range {
        start: Option<Box<HirExpr>>,
        end: Option<Box<HirExpr>>,
        inclusive: bool,
        span: Span,
    },
    Unary {
        op: UnaryOp,
        operand: Box<HirExpr>,
        span: Span,
    },
    Binary {
        op: BinOp,
        left: Box<HirExpr>,
        right: Box<HirExpr>,
        span: Span,
    },
    Ternary {
        cond: Box<HirExpr>,
        then_expr: Box<HirExpr>,
        else_expr: Box<HirExpr>,
        span: Span,
    },
    Call {
        callee: Box<HirExpr>,
        args: Vec<HirArg>,
        is_new: bool,
        optional: bool,
        span: Span,
    },
    Template {
        parts: Vec<HirTemplatePart>,
        span: Span,
    },
    List {
        elements: Vec<HirExpr>,
        span: Span,
    },
    Map {
        entries: Vec<(Option<HirExpr>, HirExpr)>,
        span: Span,
    },
    Closure {
        params: Vec<HirParam>,
        body: Vec<HirStmt>,
        is_async: bool,
        span: Span,
    },
    Cast {
        expr: Box<HirExpr>,
        ty: String,
        span: Span,
    },
    AddressOf {
        expr: Box<HirExpr>,
        span: Span,
    },
    Deref {
        expr: Box<HirExpr>,
        span: Span,
    },
    /// Compile-time `sizeof(...)` / `alignof(...)` operator.
    SizeOf {
        operand: SizeOfOperand,
        is_alignof: bool,
        span: Span,
    },
    /// Language-level manual heap deallocation (`delete p`, `delete[] arr` in C++).
    Delete {
        expr: Box<HirExpr>,
        is_array: bool,
        span: Span,
    },
    /// Suspension point (`await expr`, `co_await expr`, `fut.await`).
    Await {
        expr: Box<HirExpr>,
        span: Span,
    },
    /// Sequenced comma expression (`i++, j--` in C/C++/JS).
    Comma {
        exprs: Vec<HirExpr>,
        span: Span,
    },
    AssignExpr {
        target: HirTarget,
        op: AssignOp,
        value: Box<HirExpr>,
        span: Span,
    },
    Raw {
        text: String,
        span: Span,
    },
}

impl HirExpr {
    pub fn span(&self) -> Span {
        match self {
            Self::Lit { span, .. }
            | Self::Ident { span, .. }
            | Self::Field { span, .. }
            | Self::Index { span, .. }
            | Self::Slice { span, .. }
            | Self::Range { span, .. }
            | Self::Unary { span, .. }
            | Self::Binary { span, .. }
            | Self::Ternary { span, .. }
            | Self::Call { span, .. }
            | Self::Template { span, .. }
            | Self::List { span, .. }
            | Self::Map { span, .. }
            | Self::Closure { span, .. }
            | Self::Cast { span, .. }
            | Self::AddressOf { span, .. }
            | Self::Deref { span, .. }
            | Self::SizeOf { span, .. }
            | Self::Delete { span, .. }
            | Self::Await { span, .. }
            | Self::Comma { span, .. }
            | Self::AssignExpr { span, .. }
            | Self::Raw { span, .. } => *span,
        }
    }
}
