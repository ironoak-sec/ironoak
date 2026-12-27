//! Declarative Ironoak IR Query & Rule DSL (`.ioq`).
//!
//! Zero-dependency lexer, recursive-descent parser, and evaluator supporting:
//! - `query <name>: match <target> [where <expr>] [select <fields...>] [limit <n>]`
//! - `rule <name>: [severity <lvl>] [message "..."] match <target> [where <expr>]`
//! - `rule <name>: [severity <lvl>] [message "..."] flow from <src> [through not <san>] to <sink>`

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;

use crate::cfg::{BlockKind, FunctionCfg, TaintStep, analyze_intra_taint};
use crate::model::{
    Binding, CallSite, FileIr, Import, Span, StringLiteral, Symbol, SymbolId, WorkspaceIr,
};

const MAX_DSL_DEPTH: u32 = 128;
const MAX_DSL_TOKENS: usize = 65_536;
const MAX_DSL_STR_BYTES: usize = 65_536;
const MAX_DSL_AST_NODES: usize = 4096;
const MAX_QUERY_MATCHES: usize = 100_000;
const MAX_GLOB_STEPS: usize = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DslError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl fmt::Display for DslError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "DSL error at {}:{}: {}",
            self.line, self.col, self.message
        )
    }
}

impl std::error::Error for DslError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Symbol,
    Call,
    Import,
    Binding,
    StringLit,
    File,
}

impl Target {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "symbol" => Some(Self::Symbol),
            "call" => Some(Self::Call),
            "import" => Some(Self::Import),
            "binding" => Some(Self::Binding),
            "string" => Some(Self::StringLit),
            "file" => Some(Self::File),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "info" => Some(Self::Info),
            "low" => Some(Self::Low),
            "medium" | "warning" | "warn" => Some(Self::Medium),
            "high" | "error" => Some(Self::High),
            "critical" => Some(Self::Critical),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Program {
    pub items: Vec<Statement>,
}

#[derive(Clone, Debug)]
pub enum Statement {
    Query(QueryDecl),
    Rule(RuleDecl),
}

#[derive(Clone, Debug)]
pub struct QueryDecl {
    pub name: String,
    pub target: Target,
    pub filter: Option<Box<Expr>>,
    pub select: Vec<String>,
    pub limit: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum RuleBody {
    Match {
        target: Target,
        filter: Option<Box<Expr>>,
    },
    Flow {
        from_target: Target,
        from_filter: Option<Box<Expr>>,
        sanitizer_filter: Option<Box<Expr>>,
        to_filter: Option<Box<Expr>>,
    },
}

#[derive(Clone, Debug)]
pub struct RuleDecl {
    pub name: String,
    pub severity: Severity,
    pub message: String,
    pub body: RuleBody,
    pub limit: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum Expr {
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Compare {
        lhs: ValueExpr,
        op: CmpOp,
        rhs: ValueExpr,
    },
    InList {
        lhs: ValueExpr,
        items: Vec<ValueExpr>,
        negated: bool,
    },
    Predicate(ValueExpr),
}

impl Drop for Expr {
    fn drop(&mut self) {
        // Iteratively drop nested Expr trees so long `a or b or ...` chains cannot overflow the stack.
        let mut stack: Vec<Expr> = Vec::new();
        let take_children = |expr: &mut Expr, stack: &mut Vec<Expr>| match expr {
            Expr::And(a, b) | Expr::Or(a, b) => {
                let dummy_a = Expr::Predicate(ValueExpr::Bool(false));
                let dummy_b = Expr::Predicate(ValueExpr::Bool(false));
                stack.push(std::mem::replace(a.as_mut(), dummy_a));
                stack.push(std::mem::replace(b.as_mut(), dummy_b));
            }
            Expr::Not(inner) => {
                let dummy = Expr::Predicate(ValueExpr::Bool(false));
                stack.push(std::mem::replace(inner.as_mut(), dummy));
            }
            Expr::Compare { .. } | Expr::InList { .. } | Expr::Predicate(_) => {}
        };
        take_children(self, &mut stack);
        while let Some(mut node) = stack.pop() {
            take_children(&mut node, &mut stack);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Contains,
    StartsWith,
    EndsWith,
    GlobMatch,
    NotGlobMatch,
}

#[derive(Clone, Debug)]
pub enum ValueExpr {
    Field(String),
    Str(String),
    Int(i64),
    Bool(bool),
    Call { name: String, args: Vec<ValueExpr> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchRow {
    pub path: String,
    pub language: &'static str,
    pub span: Span,
    pub fields: Vec<(String, String)>,
    pub trace: Vec<TaintStep>,
}

#[derive(Clone, Debug)]
pub struct EvalReport {
    pub name: String,
    pub is_rule: bool,
    pub severity: Option<Severity>,
    pub message: Option<String>,
    pub matches: Vec<MatchRow>,
}

impl EvalReport {
    pub fn format_table(&self) -> String {
        let mut out = String::new();
        if self.is_rule {
            let sev = self.severity.unwrap_or(Severity::Medium).as_str();
            let msg = self.message.as_deref().unwrap_or("");
            out.push_str(&format!(
                "[rule:{} severity={} matches={}] {}\n",
                self.name,
                sev,
                self.matches.len(),
                msg
            ));
        } else {
            out.push_str(&format!(
                "[query:{} matches={}]\n",
                self.name,
                self.matches.len()
            ));
        }
        for row in &self.matches {
            out.push_str(&format!(
                "  {}:{}:{}",
                row.path, row.span.start_line, row.span.start_col
            ));
            for (k, v) in &row.fields {
                out.push_str(&format!("  {k}={v}"));
            }
            out.push('\n');
            for step in &row.trace {
                out.push_str(&format!(
                    "    -> L{}:{} {}\n",
                    step.span.start_line, step.span.start_col, step.description
                ));
            }
        }
        out
    }

    pub fn format_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\"name\":");
        push_json_str(&mut out, &self.name);
        out.push_str(",\"kind\":");
        push_json_str(&mut out, if self.is_rule { "rule" } else { "query" });
        if let Some(sev) = self.severity {
            out.push_str(",\"severity\":");
            push_json_str(&mut out, sev.as_str());
        }
        if let Some(ref msg) = self.message {
            out.push_str(",\"message\":");
            push_json_str(&mut out, msg);
        }
        out.push_str(",\"count\":");
        out.push_str(&self.matches.len().to_string());
        out.push_str(",\"matches\":[");
        for (i, row) in self.matches.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"path\":");
            push_json_str(&mut out, &row.path);
            out.push_str(",\"language\":");
            push_json_str(&mut out, row.language);
            out.push_str(&format!(
                ",\"line\":{},\"col\":{},\"start_byte\":{},\"end_byte\":{},\"fields\":{{",
                row.span.start_line, row.span.start_col, row.span.start_byte, row.span.end_byte
            ));
            for (j, (k, v)) in row.fields.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                push_json_str(&mut out, k);
                out.push(':');
                push_json_str(&mut out, v);
            }
            out.push('}');
            if !row.trace.is_empty() {
                out.push_str(",\"trace\":[");
                for (t_i, step) in row.trace.iter().enumerate() {
                    if t_i > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!(
                        "{{\"line\":{},\"col\":{},\"var\":",
                        step.span.start_line, step.span.start_col
                    ));
                    push_json_str(&mut out, &step.variable);
                    out.push_str(",\"description\":");
                    push_json_str(&mut out, &step.description);
                    out.push('}');
                }
                out.push(']');
            }
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

// ============================================================================
// Lexer
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
enum TokKind {
    Ident(String),
    Str(String),
    Int(i64),
    Colon,
    Comma,
    LParen,
    RParen,
    LBracket,
    RBracket,
    EqEq,
    BangEq,
    Lt,
    Le,
    Gt,
    Ge,
    TildeEq,
    BangTilde,
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokKind,
    line: usize,
    col: usize,
}

fn push_token(tokens: &mut Vec<Token>, tok: Token) -> Result<(), DslError> {
    if tokens.len() >= MAX_DSL_TOKENS {
        return Err(DslError {
            line: tok.line,
            col: tok.col,
            message: "maximum token count exceeded".into(),
        });
    }
    tokens.push(tok);
    Ok(())
}

fn lex(src: &str) -> Result<Vec<Token>, DslError> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut tokens = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        if b == b' ' || b == b'\t' || b == b'\r' {
            i += 1;
            col += 1;
            continue;
        }
        if b == b'\n' {
            i += 1;
            line += 1;
            col = 1;
            continue;
        }
        if b == b'#' || (b == b'/' && bytes.get(i + 1) == Some(&b'/')) {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start_line = line;
        let start_col = col;

        if b == b'"' || b == b'\'' {
            let quote = b;
            i += 1;
            col += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    col += 1;
                    match bytes[i] {
                        b'n' => s.push('\n'),
                        b'r' => s.push('\r'),
                        b't' => s.push('\t'),
                        b'\\' => s.push('\\'),
                        b'"' => s.push('"'),
                        b'\'' => s.push('\''),
                        other => s.push(other as char),
                    }
                    i += 1;
                    col += 1;
                } else if c == quote {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                } else {
                    if c == b'\n' {
                        line += 1;
                        col = 1;
                    } else {
                        col += 1;
                    }
                    let ch = src[i..].chars().next().unwrap();
                    s.push(ch);
                    i += ch.len_utf8();
                }
                if s.len() > MAX_DSL_STR_BYTES {
                    return Err(DslError {
                        line: start_line,
                        col: start_col,
                        message: "string literal exceeds maximum length".into(),
                    });
                }
            }
            if !closed {
                return Err(DslError {
                    line: start_line,
                    col: start_col,
                    message: "unterminated string literal".into(),
                });
            }
            push_token(
                &mut tokens,
                Token {
                    kind: TokKind::Str(s),
                    line: start_line,
                    col: start_col,
                },
            )?;
            continue;
        }

        if b.is_ascii_digit() || (b == b'-' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            let start = i;
            if b == b'-' {
                i += 1;
                col += 1;
            }
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
                col += 1;
            }
            let val: i64 = src[start..i].parse().map_err(|_| DslError {
                line: start_line,
                col: start_col,
                message: format!("invalid integer `{}`", &src[start..i]),
            })?;
            push_token(
                &mut tokens,
                Token {
                    kind: TokKind::Int(val),
                    line: start_line,
                    col: start_col,
                },
            )?;
            continue;
        }

        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-')
            {
                i += 1;
                col += 1;
            }
            push_token(
                &mut tokens,
                Token {
                    kind: TokKind::Ident(src[start..i].to_string()),
                    line: start_line,
                    col: start_col,
                },
            )?;
            continue;
        }

        let two = (b, bytes.get(i + 1).copied());
        let (kind, adv) = match two {
            (b'=', Some(b'=')) => (TokKind::EqEq, 2),
            (b'!', Some(b'=')) => (TokKind::BangEq, 2),
            (b'<', Some(b'=')) => (TokKind::Le, 2),
            (b'>', Some(b'=')) => (TokKind::Ge, 2),
            (b'~', Some(b'=')) => (TokKind::TildeEq, 2),
            (b'!', Some(b'~')) => (TokKind::BangTilde, 2),
            (b':', _) => (TokKind::Colon, 1),
            (b',', _) => (TokKind::Comma, 1),
            (b'(', _) => (TokKind::LParen, 1),
            (b')', _) => (TokKind::RParen, 1),
            (b'[', _) => (TokKind::LBracket, 1),
            (b']', _) => (TokKind::RBracket, 1),
            (b'<', _) => (TokKind::Lt, 1),
            (b'>', _) => (TokKind::Gt, 1),
            _ => {
                return Err(DslError {
                    line: start_line,
                    col: start_col,
                    message: format!("unexpected character `{}`", b as char),
                });
            }
        };
        i += adv;
        col += adv;
        push_token(
            &mut tokens,
            Token {
                kind,
                line: start_line,
                col: start_col,
            },
        )?;
    }

    tokens.push(Token {
        kind: TokKind::Eof,
        line,
        col,
    });
    Ok(tokens)
}

// ============================================================================
// Parser
// ============================================================================

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: u32,
    ast_nodes: usize,
}

impl Parser {
    fn bump_ast_node(&mut self) -> Result<(), DslError> {
        if self.ast_nodes >= MAX_DSL_AST_NODES {
            let tok = self.peek();
            return Err(DslError {
                line: tok.line,
                col: tok.col,
                message: "maximum AST node count exceeded".into(),
            });
        }
        self.ast_nodes += 1;
        Ok(())
    }
    fn enter_depth(&mut self) -> Result<(), DslError> {
        if self.depth >= MAX_DSL_DEPTH {
            let tok = self.peek();
            return Err(DslError {
                line: tok.line,
                col: tok.col,
                message: "maximum expression nesting depth exceeded".into(),
            });
        }
        self.depth += 1;
        Ok(())
    }

    fn exit_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn is_kw(&self, kw: &str) -> bool {
        matches!(&self.peek().kind, TokKind::Ident(s) if s == kw)
    }

    fn eat_kw(&mut self, kw: &str) -> bool {
        if self.is_kw(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<String, DslError> {
        let tok = self.advance();
        match tok.kind {
            TokKind::Ident(s) => Ok(s),
            _ => Err(DslError {
                line: tok.line,
                col: tok.col,
                message: format!("expected {what}"),
            }),
        }
    }

    fn expect_str(&mut self, what: &str) -> Result<String, DslError> {
        let tok = self.advance();
        match tok.kind {
            TokKind::Str(s) => Ok(s),
            _ => Err(DslError {
                line: tok.line,
                col: tok.col,
                message: format!("expected string for {what}"),
            }),
        }
    }

    fn expect_kind(&mut self, expected: &TokKind, label: &str) -> Result<(), DslError> {
        let tok = self.advance();
        if &tok.kind == expected {
            Ok(())
        } else {
            Err(DslError {
                line: tok.line,
                col: tok.col,
                message: format!("expected `{label}`"),
            })
        }
    }

    fn parse_program(&mut self) -> Result<Program, DslError> {
        let mut items = Vec::new();
        while self.peek().kind != TokKind::Eof {
            if self.eat_kw("query") {
                items.push(Statement::Query(self.parse_query()?));
            } else if self.eat_kw("rule") {
                items.push(Statement::Rule(self.parse_rule()?));
            } else if self.is_kw("match") || self.is_kw("flow") {
                // Shorthand anonymous query/rule (`match symbol where ...` directly on CLI!)
                if self.is_kw("match") {
                    items.push(Statement::Query(self.parse_query_body("query".into())?));
                } else {
                    items.push(Statement::Rule(self.parse_rule_body("rule".into())?));
                }
            } else {
                let tok = self.peek();
                return Err(DslError {
                    line: tok.line,
                    col: tok.col,
                    message: "expected `query`, `rule`, `match`, or `flow`".into(),
                });
            }
        }
        Ok(Program { items })
    }

    fn parse_query(&mut self) -> Result<QueryDecl, DslError> {
        let name = self.expect_ident("query name")?;
        self.expect_kind(&TokKind::Colon, ":")?;
        self.parse_query_body(name)
    }

    fn parse_query_body(&mut self, name: String) -> Result<QueryDecl, DslError> {
        if !self.eat_kw("match") {
            let tok = self.peek();
            return Err(DslError {
                line: tok.line,
                col: tok.col,
                message: "expected `match <target>`".into(),
            });
        }
        let target_tok = self.peek().clone();
        let target_str = self.expect_ident("target")?;
        let target = Target::parse(&target_str).ok_or_else(|| DslError {
            line: target_tok.line,
            col: target_tok.col,
            message: format!(
                "unknown target `{target_str}`; expected symbol, call, import, binding, string, or file"
            ),
        })?;

        let filter = if self.eat_kw("where") {
            Some(Box::new(self.parse_expr()?))
        } else {
            None
        };

        let mut select = Vec::new();
        if self.eat_kw("select") {
            loop {
                select.push(self.expect_ident("field name")?);
                if self.peek().kind == TokKind::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        let limit = if self.eat_kw("limit") {
            let tok = self.advance();
            match tok.kind {
                TokKind::Int(n) if n >= 0 => Some(n as usize),
                _ => {
                    return Err(DslError {
                        line: tok.line,
                        col: tok.col,
                        message: "expected non-negative integer after `limit`".into(),
                    });
                }
            }
        } else {
            None
        };

        Ok(QueryDecl {
            name,
            target,
            filter,
            select,
            limit,
        })
    }

    fn parse_rule(&mut self) -> Result<RuleDecl, DslError> {
        let name = self.expect_ident("rule name")?;
        self.expect_kind(&TokKind::Colon, ":")?;
        self.parse_rule_body(name)
    }

    fn parse_rule_body(&mut self, name: String) -> Result<RuleDecl, DslError> {
        let mut severity = Severity::Medium;
        let mut message = String::new();
        loop {
            if self.eat_kw("severity") {
                let (tok_line, tok_col) = (self.peek().line, self.peek().col);
                let s = self.expect_ident("severity")?;
                severity = Severity::parse(&s).ok_or_else(|| DslError {
                    line: tok_line,
                    col: tok_col,
                    message: format!("unknown severity `{s}`"),
                })?;
            } else if self.eat_kw("message") {
                message = self.expect_str("message")?;
            } else {
                break;
            }
        }

        let body = if self.eat_kw("match") {
            let target_tok = self.peek().clone();
            let target_str = self.expect_ident("target")?;
            let target = Target::parse(&target_str).ok_or_else(|| DslError {
                line: target_tok.line,
                col: target_tok.col,
                message: format!("unknown target `{target_str}`"),
            })?;
            let filter = if self.eat_kw("where") {
                Some(Box::new(self.parse_expr()?))
            } else {
                None
            };
            RuleBody::Match { target, filter }
        } else if self.eat_kw("flow") {
            if !self.eat_kw("from") {
                let tok = self.peek();
                return Err(DslError {
                    line: tok.line,
                    col: tok.col,
                    message: "expected `from` in flow rule".into(),
                });
            }
            let from_tok = self.peek().clone();
            let from_str = self.expect_ident("flow source target")?;
            let from_target = Target::parse(&from_str)
                .filter(|t| matches!(t, Target::Binding | Target::Call))
                .ok_or_else(|| DslError {
                    line: from_tok.line,
                    col: from_tok.col,
                    message: "flow `from` target must be `binding` or `call`".into(),
                })?;
            let from_filter = if self.eat_kw("where") {
                Some(Box::new(self.parse_expr()?))
            } else {
                None
            };
            let sanitizer_filter = if self.eat_kw("through") {
                let _ = self.eat_kw("not");
                let _ = self.eat_kw("call");
                if self.eat_kw("where") {
                    Some(Box::new(self.parse_expr()?))
                } else {
                    None
                }
            } else {
                None
            };
            if !self.eat_kw("to") {
                let tok = self.peek();
                return Err(DslError {
                    line: tok.line,
                    col: tok.col,
                    message: "expected `to` in flow rule".into(),
                });
            }
            let _ = self.eat_kw("call");
            let to_filter = if self.eat_kw("where") {
                Some(Box::new(self.parse_expr()?))
            } else {
                None
            };
            RuleBody::Flow {
                from_target,
                from_filter,
                sanitizer_filter,
                to_filter,
            }
        } else {
            let tok = self.peek();
            return Err(DslError {
                line: tok.line,
                col: tok.col,
                message: "expected `match` or `flow` in rule body".into(),
            });
        };

        let limit = if self.eat_kw("limit") {
            let tok = self.advance();
            match tok.kind {
                TokKind::Int(n) if n >= 0 => Some(n as usize),
                _ => {
                    return Err(DslError {
                        line: tok.line,
                        col: tok.col,
                        message: "expected non-negative integer after `limit`".into(),
                    });
                }
            }
        } else {
            None
        };

        Ok(RuleDecl {
            name,
            severity,
            message,
            body,
            limit,
        })
    }

    fn parse_expr(&mut self) -> Result<Expr, DslError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, DslError> {
        let mut lhs = self.parse_and()?;
        while self.eat_kw("or") {
            self.bump_ast_node()?;
            let rhs = self.parse_and()?;
            lhs = Expr::Or(Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, DslError> {
        let mut lhs = self.parse_not()?;
        while self.eat_kw("and") {
            self.bump_ast_node()?;
            let rhs = self.parse_not()?;
            lhs = Expr::And(Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_not(&mut self) -> Result<Expr, DslError> {
        if self.eat_kw("not") {
            self.bump_ast_node()?;
            self.enter_depth()?;
            let res = self.parse_not();
            self.exit_depth();
            Ok(Expr::Not(Box::new(res?)))
        } else {
            self.parse_atom_expr()
        }
    }

    fn parse_atom_expr(&mut self) -> Result<Expr, DslError> {
        if self.peek().kind == TokKind::LParen {
            self.advance();
            self.enter_depth()?;
            let inner = self.parse_expr();
            self.exit_depth();
            let inner = inner?;
            self.expect_kind(&TokKind::RParen, ")")?;
            return Ok(inner);
        }
        let lhs = self.parse_value()?;
        if self.eat_kw("in") {
            self.bump_ast_node()?;
            let items = self.parse_list()?;
            return Ok(Expr::InList {
                lhs,
                items,
                negated: false,
            });
        }
        if self.is_kw("not")
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|t| matches!(&t.kind, TokKind::Ident(s) if s == "in"))
        {
            self.advance();
            self.advance();
            self.bump_ast_node()?;
            let items = self.parse_list()?;
            return Ok(Expr::InList {
                lhs,
                items,
                negated: true,
            });
        }
        let op = match &self.peek().kind {
            TokKind::EqEq => Some(CmpOp::Eq),
            TokKind::BangEq => Some(CmpOp::Ne),
            TokKind::Lt => Some(CmpOp::Lt),
            TokKind::Le => Some(CmpOp::Le),
            TokKind::Gt => Some(CmpOp::Gt),
            TokKind::Ge => Some(CmpOp::Ge),
            TokKind::TildeEq => Some(CmpOp::GlobMatch),
            TokKind::BangTilde => Some(CmpOp::NotGlobMatch),
            TokKind::Ident(s) if s == "contains" => Some(CmpOp::Contains),
            TokKind::Ident(s) if s == "starts_with" => Some(CmpOp::StartsWith),
            TokKind::Ident(s) if s == "ends_with" => Some(CmpOp::EndsWith),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            self.bump_ast_node()?;
            let rhs = self.parse_value()?;
            return Ok(Expr::Compare { lhs, op, rhs });
        }
        self.bump_ast_node()?;
        Ok(Expr::Predicate(lhs))
    }

    fn parse_list(&mut self) -> Result<Vec<ValueExpr>, DslError> {
        self.expect_kind(&TokKind::LBracket, "[")?;
        let mut items = Vec::new();
        if self.peek().kind != TokKind::RBracket {
            loop {
                items.push(self.parse_value()?);
                if self.peek().kind == TokKind::Comma {
                    self.advance();
                    if self.peek().kind == TokKind::RBracket {
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        self.expect_kind(&TokKind::RBracket, "]")?;
        Ok(items)
    }

    fn parse_value(&mut self) -> Result<ValueExpr, DslError> {
        self.bump_ast_node()?;
        let tok = self.advance();
        match tok.kind {
            TokKind::Str(s) => Ok(ValueExpr::Str(s)),
            TokKind::Int(n) => Ok(ValueExpr::Int(n)),
            TokKind::Ident(s) if s == "true" => Ok(ValueExpr::Bool(true)),
            TokKind::Ident(s) if s == "false" => Ok(ValueExpr::Bool(false)),
            TokKind::Ident(name) => {
                if self.peek().kind == TokKind::LParen {
                    self.advance();
                    let mut args = Vec::new();
                    if self.peek().kind != TokKind::RParen {
                        self.enter_depth()?;
                        loop {
                            let arg = self.parse_value();
                            match arg {
                                Ok(v) => args.push(v),
                                Err(e) => {
                                    self.exit_depth();
                                    return Err(e);
                                }
                            }
                            if self.peek().kind == TokKind::Comma {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                        self.exit_depth();
                    }
                    self.expect_kind(&TokKind::RParen, ")")?;
                    Ok(ValueExpr::Call { name, args })
                } else {
                    Ok(ValueExpr::Field(name))
                }
            }
            _ => Err(DslError {
                line: tok.line,
                col: tok.col,
                message: "expected value, field, or function call".into(),
            }),
        }
    }
}

/// Parse an Ironoak IR Query/Rule DSL program.
pub fn parse_dsl(src: &str) -> Result<Program, DslError> {
    let tokens = lex(src)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        depth: 0,
        ast_nodes: 0,
    };
    parser.parse_program()
}

// ============================================================================
// Evaluator
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
enum RuntimeVal<'a> {
    Str(Cow<'a, str>),
    Int(i64),
    Bool(bool),
    Null,
}

impl<'a> RuntimeVal<'a> {
    fn as_cow(&self) -> Cow<'_, str> {
        match self {
            Self::Str(s) => Cow::Borrowed(s.as_ref()),
            Self::Int(n) => Cow::Owned(n.to_string()),
            Self::Bool(b) => Cow::Borrowed(if *b { "true" } else { "false" }),
            Self::Null => Cow::Borrowed(""),
        }
    }

    fn into_string(self) -> String {
        match self {
            Self::Str(s) => s.into_owned(),
            Self::Int(n) => n.to_string(),
            Self::Bool(b) => if b { "true" } else { "false" }.to_string(),
            Self::Null => String::new(),
        }
    }

    fn truthy(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Int(n) => *n != 0,
            Self::Str(s) => !s.is_empty(),
            Self::Null => false,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct EvalFileCtx<'a> {
    calls_by_sym: Option<&'a HashMap<SymbolId, Vec<&'a CallSite>>>,
    cfg_by_sym: Option<&'a HashMap<SymbolId, &'a FunctionCfg>>,
}

#[derive(Clone, Copy)]
enum Entity<'a> {
    Symbol(&'a Symbol),
    Call(&'a CallSite),
    Import(&'a Import),
    Binding(&'a Binding),
    StringLit(&'a StringLiteral),
    File,
}

/// Evaluate all queries and rules in `program` over `workspace`.
pub fn eval_program(workspace: &WorkspaceIr, program: &Program) -> Vec<EvalReport> {
    program
        .items
        .iter()
        .map(|stmt| match stmt {
            Statement::Query(q) => eval_query(workspace, q),
            Statement::Rule(r) => eval_rule(workspace, r),
        })
        .collect()
}

/// Parse and evaluate a DSL snippet in one step.
pub fn eval_dsl(workspace: &WorkspaceIr, src: &str) -> Result<Vec<EvalReport>, DslError> {
    let prog = parse_dsl(src)?;
    Ok(eval_program(workspace, &prog))
}

fn eval_query(ws: &WorkspaceIr, q: &QueryDecl) -> EvalReport {
    let default_fields: Vec<String> = if q.select.is_empty() {
        default_select(q.target)
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    } else {
        q.select.clone()
    };
    let matches =
        collect_target_matches(ws, q.target, q.filter.as_deref(), &default_fields, q.limit);
    EvalReport {
        name: q.name.clone(),
        is_rule: false,
        severity: None,
        message: None,
        matches,
    }
}

fn eval_rule(ws: &WorkspaceIr, r: &RuleDecl) -> EvalReport {
    let matches = match &r.body {
        RuleBody::Match { target, filter } => {
            let fields: Vec<String> = default_select(*target)
                .iter()
                .map(|s| (*s).to_string())
                .collect();
            collect_target_matches(ws, *target, filter.as_deref(), &fields, r.limit)
        }
        RuleBody::Flow {
            from_target,
            from_filter,
            sanitizer_filter,
            to_filter,
        } => eval_flow_rule(
            ws,
            *from_target,
            from_filter.as_deref(),
            sanitizer_filter.as_deref(),
            to_filter.as_deref(),
            r.limit,
        ),
    };
    EvalReport {
        name: r.name.clone(),
        is_rule: true,
        severity: Some(r.severity),
        message: Some(r.message.clone()),
        matches,
    }
}

fn default_select(target: Target) -> &'static [&'static str] {
    match target {
        Target::Symbol => &["kind", "visibility", "qualified_name"],
        Target::Call => &["callee", "enclosing"],
        Target::Import => &["kind", "module"],
        Target::Binding => &["kind", "name", "rhs"],
        Target::StringLit => &["value", "enclosing"],
        Target::File => &["lang", "symbol_count", "call_count", "parse_errors"],
    }
}

fn expr_uses_sym_fields(expr: Option<&Expr>, select: &[String]) -> (bool, bool) {
    let mut need_calls = select.iter().any(|s| s == "calls_count");
    let mut need_cfg = select.iter().any(|s| {
        matches!(
            s.as_str(),
            "cfg_blocks" | "cfg_edges" | "cyclomatic" | "has_loop"
        )
    });
    let Some(root) = expr else {
        return (need_calls, need_cfg);
    };
    let mut stack = vec![root];
    let mut vstack: Vec<&ValueExpr> = Vec::new();
    while let Some(e) = stack.pop() {
        match e {
            Expr::And(a, b) | Expr::Or(a, b) => {
                stack.push(a);
                stack.push(b);
            }
            Expr::Not(inner) => stack.push(inner),
            Expr::Predicate(v) => vstack.push(v),
            Expr::InList { lhs, items, .. } => {
                vstack.push(lhs);
                vstack.extend(items.iter());
            }
            Expr::Compare { lhs, rhs, .. } => {
                vstack.push(lhs);
                vstack.push(rhs);
            }
        }
    }
    while let Some(v) = vstack.pop() {
        match v {
            ValueExpr::Field(f) => {
                if f == "calls_count" {
                    need_calls = true;
                } else if matches!(
                    f.as_str(),
                    "cfg_blocks" | "cfg_edges" | "cyclomatic" | "has_loop"
                ) {
                    need_cfg = true;
                }
            }
            ValueExpr::Call { name, args } => {
                if name == "calls" {
                    need_calls = true;
                }
                vstack.extend(args.iter());
            }
            _ => {}
        }
        if need_calls && need_cfg {
            break;
        }
    }
    (need_calls, need_cfg)
}

fn collect_target_matches(
    ws: &WorkspaceIr,
    target: Target,
    filter: Option<&Expr>,
    select: &[String],
    limit: Option<usize>,
) -> Vec<MatchRow> {
    let mut rows = Vec::new();
    let cap = limit.unwrap_or(MAX_QUERY_MATCHES).min(MAX_QUERY_MATCHES);
    let (need_sym_calls, need_sym_cfg) = if target == Target::Symbol {
        expr_uses_sym_fields(filter, select)
    } else {
        (false, false)
    };

    for file in &ws.files {
        let calls_by_sym: Option<HashMap<SymbolId, Vec<&CallSite>>> = if need_sym_calls {
            let mut map: HashMap<SymbolId, Vec<&CallSite>> = HashMap::new();
            for call in &file.calls {
                if let Some(sid) = call.enclosing_symbol {
                    map.entry(sid).or_default().push(call);
                }
            }
            Some(map)
        } else {
            None
        };
        let cfg_by_sym: Option<HashMap<SymbolId, &FunctionCfg>> = if need_sym_cfg {
            Some(file.cfgs.iter().map(|c| (c.symbol, c)).collect())
        } else {
            None
        };
        let fctx = EvalFileCtx {
            calls_by_sym: calls_by_sym.as_ref(),
            cfg_by_sym: cfg_by_sym.as_ref(),
        };

        match target {
            Target::Symbol => {
                for sym in &file.symbols {
                    if rows.len() >= cap {
                        return rows;
                    }
                    let entity = Entity::Symbol(sym);
                    if filter.is_none_or(|e| eval_expr(ws, file, entity, e, fctx, 0)) {
                        rows.push(build_row(
                            ws,
                            file,
                            entity,
                            sym.span,
                            select,
                            Vec::new(),
                            fctx,
                        ));
                    }
                }
            }
            Target::Call => {
                for call in &file.calls {
                    if rows.len() >= cap {
                        return rows;
                    }
                    let entity = Entity::Call(call);
                    if filter.is_none_or(|e| eval_expr(ws, file, entity, e, fctx, 0)) {
                        rows.push(build_row(
                            ws,
                            file,
                            entity,
                            call.span,
                            select,
                            Vec::new(),
                            fctx,
                        ));
                    }
                }
            }
            Target::Import => {
                for imp in &file.imports {
                    if rows.len() >= cap {
                        return rows;
                    }
                    let entity = Entity::Import(imp);
                    if filter.is_none_or(|e| eval_expr(ws, file, entity, e, fctx, 0)) {
                        rows.push(build_row(
                            ws,
                            file,
                            entity,
                            imp.span,
                            select,
                            Vec::new(),
                            fctx,
                        ));
                    }
                }
            }
            Target::Binding => {
                for b in &file.bindings {
                    if rows.len() >= cap {
                        return rows;
                    }
                    let entity = Entity::Binding(b);
                    if filter.is_none_or(|e| eval_expr(ws, file, entity, e, fctx, 0)) {
                        rows.push(build_row(
                            ws,
                            file,
                            entity,
                            b.span,
                            select,
                            Vec::new(),
                            fctx,
                        ));
                    }
                }
            }
            Target::StringLit => {
                for s in &file.strings {
                    if rows.len() >= cap {
                        return rows;
                    }
                    let entity = Entity::StringLit(s);
                    if filter.is_none_or(|e| eval_expr(ws, file, entity, e, fctx, 0)) {
                        rows.push(build_row(
                            ws,
                            file,
                            entity,
                            s.span,
                            select,
                            Vec::new(),
                            fctx,
                        ));
                    }
                }
            }
            Target::File => {
                if rows.len() >= cap {
                    return rows;
                }
                let entity = Entity::File;
                let span = Span {
                    file: file.file,
                    start_byte: 0,
                    end_byte: file.byte_len as u32,
                    start_line: 1,
                    start_col: 1,
                    end_line: 1,
                    end_col: 1,
                };
                if filter.is_none_or(|e| eval_expr(ws, file, entity, e, fctx, 0)) {
                    rows.push(build_row(ws, file, entity, span, select, Vec::new(), fctx));
                }
            }
        }
    }
    rows
}

fn eval_flow_rule(
    ws: &WorkspaceIr,
    from_target: Target,
    from_filter: Option<&Expr>,
    sanitizer_filter: Option<&Expr>,
    to_filter: Option<&Expr>,
    limit: Option<usize>,
) -> Vec<MatchRow> {
    let mut rows = Vec::new();
    let cap = limit.unwrap_or(MAX_QUERY_MATCHES).min(MAX_QUERY_MATCHES);
    let empty_ctx = EvalFileCtx::default();

    for file in &ws.files {
        let flows = analyze_intra_taint(
            file,
            &|binding| {
                from_target == Target::Binding
                    && from_filter.is_none_or(|e| {
                        eval_expr(ws, file, Entity::Binding(binding), e, empty_ctx, 0)
                    })
            },
            &|call| {
                from_target == Target::Call
                    && from_filter
                        .is_none_or(|e| eval_expr(ws, file, Entity::Call(call), e, empty_ctx, 0))
            },
            &|call| {
                sanitizer_filter
                    .is_some_and(|e| eval_expr(ws, file, Entity::Call(call), e, empty_ctx, 0))
            },
            &|call| {
                to_filter.is_none_or(|e| eval_expr(ws, file, Entity::Call(call), e, empty_ctx, 0))
            },
        );

        for flow in flows {
            if rows.len() >= cap {
                return rows;
            }
            let fn_name = file
                .symbol(flow.symbol)
                .map(|s| s.qualified_name.clone())
                .unwrap_or_default();
            let sink_name = file
                .call(flow.sink_call)
                .map(|c| c.callee.clone())
                .unwrap_or_default();
            rows.push(MatchRow {
                path: file.path.clone(),
                language: file.language,
                span: flow.sink_span,
                fields: vec![
                    ("function".into(), fn_name),
                    ("source".into(), flow.source_var),
                    ("sink".into(), sink_name),
                ],
                trace: flow.trace,
            });
        }
    }
    rows
}

fn build_row(
    ws: &WorkspaceIr,
    file: &FileIr,
    entity: Entity<'_>,
    span: Span,
    select: &[String],
    trace: Vec<TaintStep>,
    fctx: EvalFileCtx<'_>,
) -> MatchRow {
    let fields = select
        .iter()
        .map(|f| {
            let val = eval_field(ws, file, entity, f, fctx).into_string();
            (f.clone(), val)
        })
        .collect();
    MatchRow {
        path: file.path.clone(),
        language: file.language,
        span,
        fields,
        trace,
    }
}

fn eval_expr(
    ws: &WorkspaceIr,
    file: &FileIr,
    entity: Entity<'_>,
    expr: &Expr,
    fctx: EvalFileCtx<'_>,
    depth: u32,
) -> bool {
    if depth >= MAX_DSL_DEPTH {
        return false;
    }
    let next = depth + 1;
    match expr {
        Expr::And(a, b) => {
            eval_expr(ws, file, entity, a, fctx, next) && eval_expr(ws, file, entity, b, fctx, next)
        }
        Expr::Or(a, b) => {
            eval_expr(ws, file, entity, a, fctx, next) || eval_expr(ws, file, entity, b, fctx, next)
        }
        Expr::Not(inner) => !eval_expr(ws, file, entity, inner, fctx, next),
        Expr::Predicate(v) => eval_value(ws, file, entity, v, false, fctx, next).truthy(),
        Expr::InList {
            lhs,
            items,
            negated,
        } => {
            let lv = eval_value(ws, file, entity, lhs, false, fctx, next);
            let found = items
                .iter()
                .any(|item| values_eq(&lv, &eval_value(ws, file, entity, item, true, fctx, next)));
            if *negated { !found } else { found }
        }
        Expr::Compare { lhs, op, rhs } => {
            let lv = eval_value(ws, file, entity, lhs, false, fctx, next);
            let rv = eval_value(ws, file, entity, rhs, true, fctx, next);
            match op {
                CmpOp::Eq => values_eq(&lv, &rv),
                CmpOp::Ne => !values_eq(&lv, &rv),
                CmpOp::Lt => cmp_ints(&lv, &rv).is_some_and(|o| o.is_lt()),
                CmpOp::Le => cmp_ints(&lv, &rv).is_some_and(|o| o.is_le()),
                CmpOp::Gt => cmp_ints(&lv, &rv).is_some_and(|o| o.is_gt()),
                CmpOp::Ge => cmp_ints(&lv, &rv).is_some_and(|o| o.is_ge()),
                CmpOp::Contains => lv.as_cow().contains(rv.as_cow().as_ref()),
                CmpOp::StartsWith => lv.as_cow().starts_with(rv.as_cow().as_ref()),
                CmpOp::EndsWith => lv.as_cow().ends_with(rv.as_cow().as_ref()),
                CmpOp::GlobMatch => glob_match_ci(rv.as_cow().as_ref(), lv.as_cow().as_ref()),
                CmpOp::NotGlobMatch => !glob_match_ci(rv.as_cow().as_ref(), lv.as_cow().as_ref()),
            }
        }
    }
}

fn values_eq(a: &RuntimeVal<'_>, b: &RuntimeVal<'_>) -> bool {
    match (a, b) {
        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => x == y,
        (RuntimeVal::Bool(x), RuntimeVal::Bool(y)) => x == y,
        (RuntimeVal::Str(x), RuntimeVal::Str(y)) => x.as_ref() == y.as_ref(),
        _ => a.as_cow().as_ref() == b.as_cow().as_ref(),
    }
}

fn cmp_ints(a: &RuntimeVal<'_>, b: &RuntimeVal<'_>) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => Some(x.cmp(y)),
        _ => None,
    }
}

fn eval_value<'a>(
    ws: &'a WorkspaceIr,
    file: &'a FileIr,
    entity: Entity<'a>,
    expr: &'a ValueExpr,
    bare_ident_as_literal: bool,
    fctx: EvalFileCtx<'_>,
    depth: u32,
) -> RuntimeVal<'a> {
    if depth >= MAX_DSL_DEPTH {
        return RuntimeVal::Null;
    }
    match expr {
        ValueExpr::Str(s) => RuntimeVal::Str(Cow::Borrowed(s.as_str())),
        ValueExpr::Int(n) => RuntimeVal::Int(*n),
        ValueExpr::Bool(b) => RuntimeVal::Bool(*b),
        ValueExpr::Field(name) => {
            let v = eval_field(ws, file, entity, name, fctx);
            if v == RuntimeVal::Null && bare_ident_as_literal {
                // Allow unquoted enum names on RHS like `kind == function` or `visibility == public`.
                RuntimeVal::Str(Cow::Borrowed(name.as_str()))
            } else {
                v
            }
        }
        ValueExpr::Call { name, args } => eval_fn(ws, file, entity, name, args, fctx, depth + 1),
    }
}

fn eval_field<'a>(
    ws: &'a WorkspaceIr,
    file: &'a FileIr,
    entity: Entity<'a>,
    field: &str,
    fctx: EvalFileCtx<'_>,
) -> RuntimeVal<'a> {
    // Common file/span fields
    match field {
        "lang" | "language" => return RuntimeVal::Str(Cow::Borrowed(file.language)),
        "path" | "file" => return RuntimeVal::Str(Cow::Borrowed(file.path.as_str())),
        _ => {}
    }

    match entity {
        Entity::Symbol(sym) => match field {
            "name" => RuntimeVal::Str(Cow::Borrowed(sym.name.as_str())),
            "qualified_name" => RuntimeVal::Str(Cow::Borrowed(sym.qualified_name.as_str())),
            "signature" => RuntimeVal::Str(Cow::Owned(sym.signature())),
            "kind" => RuntimeVal::Str(Cow::Borrowed(sym.kind.as_str())),
            "visibility" => RuntimeVal::Str(Cow::Borrowed(sym.visibility.as_str())),
            "line" => RuntimeVal::Int(sym.span.start_line as i64),
            "end_line" => RuntimeVal::Int(sym.span.end_line as i64),
            "line_count" => {
                RuntimeVal::Int(sym.span.end_line.saturating_sub(sym.span.start_line) as i64 + 1)
            }
            "span_bytes" => RuntimeVal::Int(sym.span.byte_len() as i64),
            "param_count" => RuntimeVal::Int(sym.params.len() as i64),
            "return_type" => {
                RuntimeVal::Str(Cow::Borrowed(sym.return_type.as_deref().unwrap_or("")))
            }
            "parent" => RuntimeVal::Str(Cow::Borrowed(
                sym.parent
                    .and_then(|pid| file.symbol(pid))
                    .map(|p| p.qualified_name.as_str())
                    .unwrap_or(""),
            )),
            "calls_count" => {
                let count = match fctx.calls_by_sym {
                    Some(map) => map.get(&sym.id).map_or(0, Vec::len),
                    None => file
                        .calls
                        .iter()
                        .filter(|c| c.enclosing_symbol == Some(sym.id))
                        .count(),
                };
                RuntimeVal::Int(count as i64)
            }
            "caller_count" => RuntimeVal::Int(ws.callers_raw(&sym.name).len() as i64),
            "cfg_blocks" => {
                let n = fctx
                    .cfg_by_sym
                    .and_then(|m| m.get(&sym.id))
                    .map_or(0, |c| c.blocks.len() as i64);
                RuntimeVal::Int(n)
            }
            "cfg_edges" => {
                let e = fctx.cfg_by_sym.and_then(|m| m.get(&sym.id)).map_or(0, |c| {
                    c.blocks
                        .iter()
                        .map(|b| b.successors.len() as i64)
                        .sum::<i64>()
                });
                RuntimeVal::Int(e)
            }
            "cyclomatic" => {
                let cc = fctx.cfg_by_sym.and_then(|m| m.get(&sym.id)).map_or(0, |c| {
                    let n = c.blocks.len() as i64;
                    let e: i64 = c.blocks.iter().map(|b| b.successors.len() as i64).sum();
                    (e - n + 2).max(1)
                });
                RuntimeVal::Int(cc)
            }
            "has_loop" => {
                let has = fctx
                    .cfg_by_sym
                    .and_then(|m| m.get(&sym.id))
                    .is_some_and(|c| c.blocks.iter().any(|b| b.kind == BlockKind::LoopHeader));
                RuntimeVal::Bool(has)
            }
            "is_unsafe" => RuntimeVal::Bool(sym.modifiers.has_name("unsafe")),
            "is_async" => RuntimeVal::Bool(sym.modifiers.has_name("async")),
            "is_test" => RuntimeVal::Bool(sym.modifiers.has_name("test")),
            "is_exported" => RuntimeVal::Bool(sym.modifiers.has_name("exported")),
            "resolved_callers" => {
                RuntimeVal::Int(ws.resolved_callers_slice(file.file, sym.id).len() as i64)
            }
            _ => RuntimeVal::Null,
        },
        Entity::Call(call) => match field {
            "callee" => RuntimeVal::Str(Cow::Borrowed(call.callee.as_str())),
            "callee_name" => RuntimeVal::Str(Cow::Borrowed(call.callee_name.as_str())),
            "receiver" => RuntimeVal::Str(Cow::Borrowed(call.receiver.as_deref().unwrap_or(""))),
            "target_kind" => {
                let kind = match ws.call_target(file.file, call.id) {
                    crate::model::CallTarget::Internal(_, _) => "internal",
                    crate::model::CallTarget::Ambiguous(_) => "ambiguous",
                    crate::model::CallTarget::External { .. } => "external",
                };
                RuntimeVal::Str(Cow::Borrowed(kind))
            }
            "target_symbol" => {
                let name = match ws.call_target(file.file, call.id) {
                    crate::model::CallTarget::Internal(tf, ts) => ws
                        .file(*tf)
                        .and_then(|f| f.symbol(*ts))
                        .map(|s| s.qualified_name.as_str())
                        .unwrap_or(""),
                    _ => "",
                };
                RuntimeVal::Str(Cow::Borrowed(name))
            }
            "target_file" => {
                let path = match ws.call_target(file.file, call.id) {
                    crate::model::CallTarget::Internal(tf, _) => {
                        ws.file(*tf).map(|f| f.path.as_str()).unwrap_or("")
                    }
                    _ => "",
                };
                RuntimeVal::Str(Cow::Borrowed(path))
            }
            "target_module" => {
                let module = match ws.call_target(file.file, call.id) {
                    crate::model::CallTarget::External { module, .. } => {
                        module.as_deref().unwrap_or("")
                    }
                    _ => "",
                };
                RuntimeVal::Str(Cow::Borrowed(module))
            }
            "target_count" => {
                let count = match ws.call_target(file.file, call.id) {
                    crate::model::CallTarget::Internal(_, _) => 1,
                    crate::model::CallTarget::Ambiguous(cands) => cands.len() as i64,
                    crate::model::CallTarget::External { .. } => 0,
                };
                RuntimeVal::Int(count)
            }
            "arg_count" => RuntimeVal::Int(call.args.len() as i64),
            "args" => RuntimeVal::Str(Cow::Owned(
                call.args
                    .iter()
                    .map(|a| a.text.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            )),
            "in_unsafe" => RuntimeVal::Bool(call.in_unsafe),
            "is_method" => RuntimeVal::Bool(call.is_method),
            "all_args_literal" => {
                RuntimeVal::Bool(!call.args.is_empty() && call.args.iter().all(|a| a.is_literal))
            }
            "enclosing" => RuntimeVal::Str(Cow::Borrowed(
                call.enclosing_symbol
                    .and_then(|sid| file.symbol(sid))
                    .map(|s| s.qualified_name.as_str())
                    .unwrap_or(""),
            )),
            "enclosing_kind" => RuntimeVal::Str(Cow::Borrowed(
                call.enclosing_symbol
                    .and_then(|sid| file.symbol(sid))
                    .map(|s| s.kind.as_str())
                    .unwrap_or(""),
            )),
            "line" => RuntimeVal::Int(call.span.start_line as i64),
            "end_line" => RuntimeVal::Int(call.span.end_line as i64),
            "span_bytes" => RuntimeVal::Int(call.span.byte_len() as i64),
            _ => RuntimeVal::Null,
        },
        Entity::Import(imp) => match field {
            "module" => RuntimeVal::Str(Cow::Borrowed(imp.module.as_str())),
            "kind" => RuntimeVal::Str(Cow::Borrowed(imp.kind.as_str())),
            "is_wildcard" => RuntimeVal::Bool(imp.names.iter().any(|n| n.is_wildcard)),
            "name" => RuntimeVal::Str(Cow::Owned(
                imp.names
                    .iter()
                    .map(|n| n.name.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
            )),
            "line" => RuntimeVal::Int(imp.span.start_line as i64),
            "target_kind" => {
                let kind = match ws.import_target_ref(file.file, imp.id) {
                    crate::model::ImportTarget::Internal(_) => "internal",
                    crate::model::ImportTarget::External => "external",
                };
                RuntimeVal::Str(Cow::Borrowed(kind))
            }
            "target_count" => {
                let count = match ws.import_target_ref(file.file, imp.id) {
                    crate::model::ImportTarget::Internal(files) => files.len() as i64,
                    crate::model::ImportTarget::External => 0,
                };
                RuntimeVal::Int(count)
            }
            _ => RuntimeVal::Null,
        },
        Entity::Binding(b) => match field {
            "name" => RuntimeVal::Str(Cow::Borrowed(b.name.as_str())),
            "kind" => RuntimeVal::Str(Cow::Borrowed(b.kind.as_str())),
            "declared_type" => {
                RuntimeVal::Str(Cow::Borrowed(b.declared_type.as_deref().unwrap_or("")))
            }
            "rhs" => RuntimeVal::Str(Cow::Borrowed(b.rhs_text.as_str())),
            "is_literal" => RuntimeVal::Bool(b.rhs_literal.is_some()),
            "enclosing" => RuntimeVal::Str(Cow::Borrowed(
                b.enclosing_symbol
                    .and_then(|sid| file.symbol(sid))
                    .map(|s| s.qualified_name.as_str())
                    .unwrap_or(""),
            )),
            "line" => RuntimeVal::Int(b.span.start_line as i64),
            _ => RuntimeVal::Null,
        },
        Entity::StringLit(s) => match field {
            "value" => RuntimeVal::Str(Cow::Borrowed(s.value.as_str())),
            "raw" => RuntimeVal::Str(Cow::Borrowed(s.raw.as_str())),
            "enclosing" => RuntimeVal::Str(Cow::Borrowed(
                s.enclosing_symbol
                    .and_then(|sid| file.symbol(sid))
                    .map(|sym| sym.qualified_name.as_str())
                    .unwrap_or(""),
            )),
            "enclosing_call" => RuntimeVal::Str(Cow::Borrowed(
                s.enclosing_call
                    .and_then(|cid| file.call(cid))
                    .map(|c| c.callee.as_str())
                    .unwrap_or(""),
            )),
            "line" => RuntimeVal::Int(s.span.start_line as i64),
            _ => RuntimeVal::Null,
        },
        Entity::File => match field {
            "parse_errors" => RuntimeVal::Int(file.parse_errors as i64),
            "symbol_count" => RuntimeVal::Int(file.symbols.len() as i64),
            "call_count" => RuntimeVal::Int(file.calls.len() as i64),
            "import_count" => RuntimeVal::Int(file.imports.len() as i64),
            "binding_count" => RuntimeVal::Int(file.bindings.len() as i64),
            "cfg_count" => RuntimeVal::Int(file.cfgs.len() as i64),
            "byte_len" => RuntimeVal::Int(file.byte_len as i64),
            _ => RuntimeVal::Null,
        },
    }
}

fn eval_fn<'a>(
    ws: &WorkspaceIr,
    file: &'a FileIr,
    entity: Entity<'a>,
    name: &str,
    args: &'a [ValueExpr],
    fctx: EvalFileCtx<'_>,
    depth: u32,
) -> RuntimeVal<'a> {
    if depth >= MAX_DSL_DEPTH {
        return RuntimeVal::Bool(false);
    }
    let arg0 = args
        .first()
        .map(|a| eval_value(ws, file, entity, a, true, fctx, depth + 1))
        .unwrap_or(RuntimeVal::Null);
    match (name, entity) {
        ("has_modifier", Entity::Symbol(sym)) => {
            RuntimeVal::Bool(sym.modifiers.has_name(arg0.as_cow().as_ref()))
        }
        ("has_attr", Entity::Symbol(sym)) => {
            let needle = arg0.as_cow();
            RuntimeVal::Bool(sym.attributes.iter().any(|a| a.contains(needle.as_ref())))
        }
        ("calls", Entity::Symbol(sym)) => {
            let needle = arg0.as_cow();
            let needle = needle.as_ref();
            let found = match fctx.calls_by_sym {
                Some(map) => map
                    .get(&sym.id)
                    .is_some_and(|list| list.iter().any(|c| c.callee_name == needle)),
                None => file
                    .calls
                    .iter()
                    .any(|c| c.enclosing_symbol == Some(sym.id) && c.callee_name == needle),
            };
            RuntimeVal::Bool(found)
        }
        ("called_by", Entity::Symbol(sym)) => {
            let needle = arg0.as_cow();
            let needle = needle.as_ref();
            RuntimeVal::Bool(ws.callers_raw(&sym.name).iter().any(|&(fid, cid)| {
                ws.file(fid).is_some_and(|cf| {
                    cf.call(cid)
                        .and_then(|c| c.enclosing_symbol)
                        .and_then(|sid| cf.symbol(sid))
                        .is_some_and(|s| s.name == needle || s.qualified_name == needle)
                })
            }))
        }
        ("enclosing_has_attr", Entity::Call(call)) => {
            let needle = arg0.as_cow();
            RuntimeVal::Bool(
                call.enclosing_symbol
                    .and_then(|sid| file.symbol(sid))
                    .is_some_and(|s| s.attributes.iter().any(|a| a.contains(needle.as_ref()))),
            )
        }
        ("any_arg_contains", Entity::Call(call)) => {
            let needle = arg0.as_cow().to_ascii_lowercase();
            RuntimeVal::Bool(
                call.args
                    .iter()
                    .any(|a| a.text.to_ascii_lowercase().contains(&needle)),
            )
        }
        ("any_arg_matches", Entity::Call(call)) => {
            let pat = arg0.as_cow();
            RuntimeVal::Bool(
                call.args
                    .iter()
                    .any(|a| glob_match_ci(pat.as_ref(), &a.text)),
            )
        }
        ("arg", Entity::Call(call)) => {
            if let RuntimeVal::Int(idx) = arg0
                && idx >= 0
            {
                call.args
                    .get(idx as usize)
                    .map(|a| RuntimeVal::Str(Cow::Borrowed(a.text.as_str())))
                    .unwrap_or(RuntimeVal::Null)
            } else {
                RuntimeVal::Null
            }
        }
        _ => RuntimeVal::Bool(false),
    }
}

/// Case-insensitive glob matching supporting `*` (any sequence) and `?` (any char).
/// If `pattern` contains no `*` or `?`, behaves as case-insensitive substring match.
pub(crate) fn glob_match_ci(pattern: &str, text: &str) -> bool {
    let p_lower = pattern.to_ascii_lowercase();
    let t_lower = text.to_ascii_lowercase();
    if !p_lower.contains('*') && !p_lower.contains('?') {
        return t_lower.contains(&p_lower);
    }
    let p: Vec<char> = p_lower.chars().collect();
    let t: Vec<char> = t_lower.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_idx, mut match_idx) = (None, 0usize);
    let mut steps = 0usize;

    while ti < t.len() {
        if steps >= MAX_GLOB_STEPS {
            return false;
        }
        steps += 1;
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}
