//! Core public handle types, compiler resource limits, and error diagnostics.
//!
//! Leaf module with zero internal dependencies so `lexer`, `parser`, `owned`,
//! `codec`, and `builder` form a strict acyclic DAG.

use std::fmt;

/// A declaration handle, not a compiled ABI symbol ID.
/// Use handles only with the builder that created them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Symbol(pub(crate) usize);

/// A production handle used only to annotate an explicit parser ambiguity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProductionId(pub(crate) usize);

/// A lexer mode declaration handle. Mode zero is always [`LexerMode::DEFAULT`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LexerMode(pub(crate) usize);

impl LexerMode {
    pub const DEFAULT: Self = Self(0);

    pub const fn id(self) -> u32 {
        self.0 as u32
    }
}

impl Symbol {
    /// EOF is implicit. Do not include it in a production.
    pub const EOF: Self = Self(0);
    /// ERROR represents an unrecognized input byte and can appear in productions.
    /// The runtime does not insert synthetic ERROR tokens for syntax errors.
    pub const ERROR: Self = Self(1);
}

/// Hard compile-time ceiling on regex AST recursion depth.
pub(crate) const MAX_REGEX_DEPTH: usize = 1_024;
/// Hard compile-time ceiling on bounded regex repetition counts (`min` or `max`).
pub(crate) const MAX_REGEX_REPEAT: usize = 65_536;
/// Hard compile-time ceiling on Thompson NFA states (2x largest built-in grammar limit).
pub(crate) const MAX_NFA_STATES: usize = 262_144;
/// Hard compile-time ceiling on lexer DFA states (2x largest built-in grammar limit).
pub(crate) const MAX_DFA_STATES: usize = 65_536;
/// Hard compile-time ceiling on LR(1) parser states (2x largest built-in grammar limit).
pub(crate) const MAX_LR_STATES: usize = 131_072;
/// Hard compile-time ceiling on total LR(1) items across all states (2x largest built-in grammar limit).
pub(crate) const MAX_LR_ITEMS: usize = 64_000_000;

/// Bounds compiler memory and table growth. Limits also apply to intermediate states.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_symbols: usize,
    pub max_productions: usize,
    pub max_nfa_states: usize,
    pub max_dfa_states: usize,
    pub max_lr_states: usize,
    /// Maximum total LR items across all stored states.
    pub max_lr_items: usize,
    /// Maximum entries in the lexer table or the combined parser tables.
    pub max_table_entries: usize,
    pub max_regex_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_symbols: 4_096,
            max_productions: 16_384,
            max_nfa_states: 16_384,
            max_dfa_states: 4_096,
            max_lr_states: 8_192,
            max_lr_items: 1_000_000,
            max_table_entries: 16_777_216,
            max_regex_depth: 128,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompileError {
    InvalidGrammar(String),
    InvalidRegex {
        token: String,
        reason: String,
    },
    NullableToken {
        token: String,
    },
    Conflict {
        state: u32,
        lookahead: String,
        existing: i32,
        incoming: i32,
    },
    LimitExceeded {
        resource: &'static str,
        limit: usize,
    },
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGrammar(reason) => write!(f, "invalid grammar: {reason}"),
            Self::InvalidRegex { token, reason } => {
                write!(f, "invalid pattern for token {token:?}: {reason}")
            }
            Self::NullableToken { token } => write!(f, "token {token:?} can match an empty input"),
            Self::Conflict {
                state,
                lookahead,
                existing,
                incoming,
            } => write!(
                f,
                "LR(1) conflict in state {state} on {lookahead:?}: {} versus {}",
                action_name(*existing),
                action_name(*incoming)
            ),
            Self::LimitExceeded { resource, limit } => {
                write!(f, "compiler limit exceeded: {resource} (limit {limit})")
            }
        }
    }
}

impl std::error::Error for CompileError {}

fn action_name(action: i32) -> String {
    match action {
        ironoak_abi::ACCEPT => "accept".into(),
        1.. => format!("shift to state {}", action - 1),
        0 => "error".into(),
        _ => format!("reduce production {}", -(i64::from(action)) - 1),
    }
}

pub(crate) fn check_limit(
    count: usize,
    limit: usize,
    resource: &'static str,
) -> Result<(), CompileError> {
    if count > limit {
        Err(CompileError::LimitExceeded { resource, limit })
    } else {
        Ok(())
    }
}

pub(crate) fn check_table(
    rows: usize,
    columns: usize,
    limits: &Limits,
) -> Result<usize, CompileError> {
    let entries = rows
        .checked_mul(columns)
        .ok_or(CompileError::LimitExceeded {
            resource: "table entries",
            limit: limits.max_table_entries,
        })?;
    check_limit(entries, limits.max_table_entries, "table entries")?;
    Ok(entries)
}
