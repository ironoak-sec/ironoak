//! The versioned, allocation-free interface between grammars and the assembly runtime.

#![no_std]

pub const ABI_VERSION: u32 = 1;
pub const MODE_ABI_VERSION: u32 = 2;
pub const CONTEXT_ABI_VERSION: u32 = 3;
pub const AMBIGUITY_ABI_VERSION: u32 = 4;
pub const PREFIX_ABI_VERSION: u32 = 5;
pub const MAX_LEXER_MODES: u32 = 256;
pub const MAX_MODE_DEPTH: u32 = 64;
pub const REDUCE_NONE: u32 = 0;
pub const REDUCE_BIND: u32 = 1;
pub const REDUCE_POP: u32 = 2;
pub const MODE_STAY: u32 = 0;
pub const MODE_PUSH: u32 = 1;
pub const MODE_POP: u32 = 2;
pub const MODE_OPEN: u32 = 3;
pub const MODE_CLOSE: u32 = 4;
pub const MODE_SWITCH: u32 = 5;
pub const MODE_ENTER: u32 = 6;
pub const MODE_CAPTURE: u32 = 7;
pub const MODE_BEGIN: u32 = 8;
pub const MODE_OPERATION_MASK: u32 = 0xffff;
pub const MODE_PREFIX_SHIFT: u32 = 16;
pub const CAPTURE_TRIM_PAIR: u32 = 1 << 24;
pub const CAPTURE_STRIP_TABS: u32 = 1 << 25;
pub const CAPTURE_IDENTIFIER_BOUNDARY: u32 = 1 << 26;
/// Allow uniform closing indentation and check the same prefix on body lines.
pub const CAPTURE_VALIDATE_INDENT: u32 = 1 << 27;
/// Permit arbitrary leading ASCII spaces or tabs on the closing delimiter line (e.g. Ruby `<<-` / `<<~`).
pub const CAPTURE_STRIP_WHITESPACE: u32 = 1 << 28;
pub const NONE: u32 = u32::MAX;
pub const EOF: u32 = 0;
pub const ERROR: u32 = 1;
pub const ACCEPT: i32 = i32::MAX;
pub const SYMBOL_NAMED: u32 = 1;
pub const SYMBOL_SKIP: u32 = 2;
pub const SYMBOL_NEWLINE: u32 = 4;
pub const SYMBOL_INDENT: u32 = 8;
pub const SYMBOL_DEDENT: u32 = 16;
pub const SYMBOL_OPEN: u32 = 32;
pub const SYMBOL_CLOSE: u32 = 64;
pub const SYMBOL_FLAGS: u32 = 127;
pub const NODE_NAMED: u32 = 1;
pub const NODE_ERROR: u32 = 2;
pub const NODE_HAS_ERROR: u32 = 4;

pub const OK: u32 = 0;
pub const INVALID_ABI: u32 = 1;
pub const INVALID_ARGUMENT: u32 = 2;
pub const NODE_CAPACITY: u32 = 3;
pub const STACK_CAPACITY: u32 = 4;
pub const TOKEN_CAPACITY: u32 = 5;
pub const INVALID_TABLE: u32 = 6;
pub const MODE_CAPACITY: u32 = 7;
/// Parser status returned when the name binding buffer is full.
pub const NAME_BINDING_CAPACITY: u32 = 8;
/// Parser status returned when the name scope buffer is full.
pub const NAME_SCOPE_CAPACITY: u32 = 9;
/// Parser status returned when bounded ambiguity storage is exhausted.
pub const AMBIGUITY_CAPACITY: u32 = 10;

pub const PY_CLASS: u32 = 1;
pub const PY_FUNCTION: u32 = 2;
pub const PY_ASYNC_FUNCTION: u32 = 3;

/// A structural declaration record, not a full Python AST node.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PythonDeclaration {
    pub kind: u32,
    pub name_start: u32,
    pub name_end: u32,
    pub start_byte: u32,
    pub end_byte: u32,
    pub start_line: u32,
    pub end_line: u32,
    pub parent: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PythonScope {
    pub indent: u32,
    pub declaration: u32,
}

#[repr(C)]
pub struct PythonIndexContext {
    pub source: *const u8,
    pub source_len: u64,
    pub declarations: *mut PythonDeclaration,
    pub capacity: u32,
    pub count: u32,
    pub scopes: *mut PythonScope,
    pub scope_capacity: u32,
    pub status: u32,
    pub error_byte: u32,
    pub reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SymbolName {
    pub data: *const u8,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Production {
    pub lhs: u32,
    pub rhs_len: u32,
}

/// All pointers refer to immutable arrays owned by the grammar extension.
/// Actions use 0 for error, state + 1 for shift, -(production + 1) for reduce,
/// and ACCEPT for accept. Gotos and DFA transitions use NONE for no transition.
#[repr(C)]
pub struct Grammar {
    pub abi_version: u32,
    pub symbol_count: u32,
    pub terminal_count: u32,
    pub nonterminal_count: u32,
    pub state_count: u32,
    pub production_count: u32,
    pub lexer_state_count: u32,
    pub start_symbol: u32,
    pub lex_transitions: *const u32,
    pub lex_accepts: *const u32,
    pub parse_actions: *const i32,
    pub parse_gotos: *const u32,
    pub productions: *const Production,
    pub symbol_flags: *const u32,
    pub symbol_names: *const SymbolName,
}

// Grammar tables are immutable after publication. Their owner keeps them alive.
unsafe impl Send for Grammar {}
unsafe impl Sync for Grammar {}

/// A token action runs after lexing or cache replay, including skipped tokens.
/// CAPTURE stores the token span and packed target in its parent frame, then
/// pops the current frame. BEGIN activates a parent's pending delimiter in a
/// new body frame. A nonzero BEGIN target first restores mode `target - 1`.
/// OPEN and CLOSE update ordinary delimiter depth.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModeAction {
    /// Low 16 bits select the operation. High 16 bits set the emitted prefix length; zero emits the complete match.
    pub operation: u32,
    /// The target mode for PUSH, or operation-specific packed data.
    pub target: u32,
}

impl ModeAction {
    /// Keep the complete match as lookahead, but emit only this many source bytes.
    pub const fn with_prefix(self, bytes: u16) -> Self {
        Self {
            operation: (self.operation & MODE_OPERATION_MASK)
                | ((bytes as u32) << MODE_PREFIX_SHIFT),
            target: self.target,
        }
    }
}

/// ABI2 extends the common table prefix. ABI1 descriptors remain 88 bytes.
/// Actions are indexed by mode * terminal_count + token symbol.
#[repr(C)]
pub struct ModeGrammar {
    pub common: Grammar,
    pub mode_count: u32,
    pub reserved: u32,
    pub mode_start_states: *const u32,
    pub mode_actions: *const ModeAction,
}

// Mode tables are immutable and remain owned by their grammar extension.
unsafe impl Send for ModeGrammar {}
unsafe impl Sync for ModeGrammar {}

/// A production reduction action for ABI3 name-state updates.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReductionAction {
    pub operation: u32,
    pub child_index: u32,
    pub symbol: u32,
    pub count: u32,
}

/// ABI3 adds immutable name-classification and parser-action tables to ABI2.
/// The common grammar version must be 3. A zero mode count means that this
/// grammar has no lexer modes; in that case both mode-table pointers may be null.
/// `classifiers` contains raw terminal IDs eligible for name lookup.
/// `reduction_actions` has one entry per production. `scope_actions` has one
/// packed entry per state and terminal, indexed by state * terminal_count + symbol.
/// Each scope entry stores the pop count in its low 16 bits and push count in its
/// high 16 bits. All table pointers refer to immutable arrays owned by the grammar.
#[repr(C)]
pub struct ContextGrammar {
    pub modes: ModeGrammar,
    pub classifier_count: u32,
    pub reserved: u32,
    pub classifiers: *const u32,
    pub reduction_actions: *const ReductionAction,
    pub scope_actions: *const u32,
}

// Context grammar tables are immutable and remain owned by their extension.
unsafe impl Send for ContextGrammar {}
unsafe impl Sync for ContextGrammar {}

/// A parser action cell with explicitly permitted alternatives.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConflictCell {
    pub state: u32,
    pub terminal: u32,
    pub first_choice: u32,
    pub choice_count: u32,
}

/// ABI4 prefixes ABI3 and adds immutable conflict alternatives.
/// Each cell identifies a parser action slot. Its `choices` range contains
/// signed action encodings in grammar declaration order, including the
/// primary action in the common parse table.
#[repr(C)]
pub struct AmbiguityGrammar {
    pub context: ContextGrammar,
    pub conflict_count: u32,
    pub choice_count: u32,
    /// Dense state * terminal lookup. Zero means no conflict; other values
    /// are one plus an index into `conflicts`.
    pub conflict_lookup: *const u32,
    pub conflicts: *const ConflictCell,
    pub choices: *const i32,
}

unsafe impl Send for AmbiguityGrammar {}
unsafe impl Sync for AmbiguityGrammar {}

/// One optional prefix token for a raw terminal. NONE and zero disable selection.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrefixAlternative {
    pub symbol: u32,
    pub prefix_bytes: u32,
}

impl Default for PrefixAlternative {
    fn default() -> Self {
        Self {
            symbol: NONE,
            prefix_bytes: 0,
        }
    }
}

/// ABI5 adds a dense prefix map indexed by raw terminal ID.
/// A zero raw action can select a prefix with a nonzero replacement action.
/// Selection persists through reductions. Each parse attempt starts with a fresh cache.
/// Prefix terminals cannot have lexer side effects, layout roles, or name-classifier roles.
#[repr(C)]
pub struct PrefixGrammar {
    pub ambiguity: AmbiguityGrammar,
    pub prefix_alternatives: *const PrefixAlternative,
}

unsafe impl Send for PrefixGrammar {}
unsafe impl Sync for PrefixGrammar {}

/// One selected branch in the caller-owned retry plan.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AmbiguityDecision {
    pub conflict_index: u32,
    pub choice_index: u32,
}

/// Caller-owned bounds and search state for native ambiguity replay.
/// `reserved` encodes the runtime mode flag: `0` for bounded ambiguity search
/// and `1` for deterministic primary-choice error-recovery fallback.
#[repr(C)]
pub struct AmbiguityState {
    pub decisions: *mut AmbiguityDecision,
    pub decision_capacity: u32,
    pub decision_count: u32,
    pub active_depth: u32,
    pub attempt_capacity: u32,
    pub attempts: u32,
    pub reserved: u32,
}

unsafe impl Send for AmbiguityState {}
unsafe impl Sync for AmbiguityState {}

/// A name binding refers to an identifier span in the current source buffer.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NameBinding {
    pub start_byte: u32,
    pub end_byte: u32,
    pub symbol: u32,
    pub reserved: u32,
}

/// Caller-owned, bounded storage for names and scope binding-count markers.
/// The parser resets `binding_count` and sets the root marker at `scopes[0]` to
/// zero for each parse. Later matching bindings take precedence. Capacity
/// exhaustion is reported by the parser instead of silently dropping a binding.
#[repr(C)]
pub struct NameState {
    pub bindings: *mut NameBinding,
    pub binding_capacity: u32,
    pub binding_count: u32,
    pub scopes: *mut u32,
    pub scope_capacity: u32,
    pub scope_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub symbol: u32,
    pub flags: u32,
    pub start_byte: u32,
    pub end_byte: u32,
    pub first_child: u32,
    pub last_child: u32,
    pub next_sibling: u32,
    pub parent: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct StackEntry {
    pub state: u32,
    pub node: u32,
}

/// Includes skipped tokens. lookahead_end records the furthest inspected byte.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Token {
    pub symbol: u32,
    pub start_byte: u32,
    pub end_byte: u32,
    pub lookahead_end: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Edit {
    pub start_byte: u32,
    pub old_end_byte: u32,
    pub new_end_byte: u32,
}

/// Buffers must not overlap. The caller owns storage and keeps pointers valid.
/// A successful parse replaces the node arena. Error nodes are also diagnostics.
#[repr(C)]
pub struct Context {
    pub grammar: *const Grammar,
    pub source: *const u8,
    pub source_len: u64,
    pub nodes: *mut Node,
    pub node_capacity: u32,
    pub node_count: u32,
    pub stack: *mut StackEntry,
    pub stack_capacity: u32,
    pub stack_len: u32,
    pub tokens: *mut Token,
    pub token_capacity: u32,
    pub token_count: u32,
    pub root: u32,
    pub error_count: u32,
    pub status: u32,
    pub lexed_bytes: u32,
    pub reused_tokens: u32,
    pub last_error_byte: u32,
}

unsafe extern "C" {
    pub fn ironoak_python_index(context: *mut PythonIndexContext) -> u32;
    pub fn ironoak_parse(context: *mut Context) -> u32;
    pub fn ironoak_parse_modes(context: *mut Context) -> u32;
    /// Parse with ABI3 grammar metadata and caller-owned name/scope storage.
    /// The context grammar must be valid and its immutable tables must remain
    /// alive for the call. The name buffers must not overlap other parse buffers.
    pub fn ironoak_parse_context(context: *mut Context, names: *mut NameState) -> u32;
    /// Parse an ABI4 or ABI5 grammar with bounded native ambiguity replay.
    pub fn ironoak_parse_ambiguous(
        context: *mut Context,
        names: *mut NameState,
        state: *mut AmbiguityState,
    ) -> u32;
    pub fn ironoak_invalidate(context: *mut Context, edit: *const Edit) -> u32;
    pub fn ironoak_node_child(nodes: *const Node, node_count: u32, node: u32, index: u32) -> u32;
}

const _: () = {
    assert!(core::mem::size_of::<PythonDeclaration>() == 32);
    assert!(core::mem::size_of::<PythonIndexContext>() == 56);
    assert!(core::mem::size_of::<Grammar>() == 88);
    assert!(core::mem::size_of::<ModeAction>() == 8);
    assert!(core::mem::size_of::<ModeGrammar>() == 112);
    assert!(core::mem::offset_of!(ModeGrammar, mode_count) == 88);
    assert!(core::mem::offset_of!(ModeGrammar, mode_start_states) == 96);
    assert!(core::mem::offset_of!(ModeGrammar, mode_actions) == 104);
    assert!(core::mem::size_of::<ReductionAction>() == 16);
    assert!(core::mem::offset_of!(ReductionAction, operation) == 0);
    assert!(core::mem::offset_of!(ReductionAction, child_index) == 4);
    assert!(core::mem::offset_of!(ReductionAction, symbol) == 8);
    assert!(core::mem::offset_of!(ReductionAction, count) == 12);
    assert!(core::mem::size_of::<ContextGrammar>() == 144);
    assert!(core::mem::offset_of!(ContextGrammar, modes) == 0);
    assert!(core::mem::offset_of!(ContextGrammar, classifier_count) == 112);
    assert!(core::mem::offset_of!(ContextGrammar, reserved) == 116);
    assert!(core::mem::offset_of!(ContextGrammar, classifiers) == 120);
    assert!(core::mem::offset_of!(ContextGrammar, reduction_actions) == 128);
    assert!(core::mem::offset_of!(ContextGrammar, scope_actions) == 136);
    assert!(core::mem::size_of::<ConflictCell>() == 16);
    assert!(core::mem::size_of::<AmbiguityGrammar>() == 176);
    assert!(core::mem::offset_of!(AmbiguityGrammar, context) == 0);
    assert!(core::mem::offset_of!(AmbiguityGrammar, conflict_count) == 144);
    assert!(core::mem::offset_of!(AmbiguityGrammar, conflict_lookup) == 152);
    assert!(core::mem::offset_of!(AmbiguityGrammar, choices) == 168);
    assert!(core::mem::size_of::<PrefixAlternative>() == 8);
    assert!(core::mem::size_of::<PrefixGrammar>() == 184);
    assert!(core::mem::offset_of!(PrefixGrammar, ambiguity) == 0);
    assert!(core::mem::offset_of!(PrefixGrammar, prefix_alternatives) == 176);
    assert!(core::mem::size_of::<AmbiguityDecision>() == 8);
    assert!(core::mem::size_of::<AmbiguityState>() == 32);
    assert!(core::mem::offset_of!(AmbiguityState, decisions) == 0);
    assert!(core::mem::offset_of!(AmbiguityState, decision_capacity) == 8);
    assert!(core::mem::offset_of!(AmbiguityState, attempts) == 24);
    assert!(core::mem::size_of::<NameBinding>() == 16);
    assert!(core::mem::offset_of!(NameBinding, start_byte) == 0);
    assert!(core::mem::offset_of!(NameBinding, end_byte) == 4);
    assert!(core::mem::offset_of!(NameBinding, symbol) == 8);
    assert!(core::mem::offset_of!(NameBinding, reserved) == 12);
    assert!(core::mem::size_of::<NameState>() == 32);
    assert!(core::mem::offset_of!(NameState, bindings) == 0);
    assert!(core::mem::offset_of!(NameState, binding_capacity) == 8);
    assert!(core::mem::offset_of!(NameState, binding_count) == 12);
    assert!(core::mem::offset_of!(NameState, scopes) == 16);
    assert!(core::mem::offset_of!(NameState, scope_capacity) == 24);
    assert!(core::mem::offset_of!(NameState, scope_count) == 28);
    assert!(core::mem::size_of::<Node>() == 32);
    assert!(core::mem::size_of::<Token>() == 16);
    assert!(core::mem::size_of::<StackEntry>() == 8);
    assert!(core::mem::size_of::<Context>() == 96);
    assert!(core::mem::offset_of!(Context, root) == 72);
    assert!(core::mem::offset_of!(Context, last_error_byte) == 92);
};
