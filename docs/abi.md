# Assembly ABI

`crates/abi/src/lib.rs` defines the ABI. Every record uses C layout and 64-bit
pointers. Integers use the host byte order. Both AArch64 (macOS/Linux) and
x86_64 (macOS/Linux SysV AMD64 and Windows COFF/Win64) are supported.

## Entry Points

```c
uint32_t ironoak_parse(Context *context);
uint32_t ironoak_parse_modes(Context *context);
uint32_t ironoak_parse_context(Context *context, NameState *names);
uint32_t ironoak_parse_ambiguous(Context *context, NameState *names, AmbiguityState *state);
uint32_t ironoak_parse_with_resume(Context *context, NameState *names,
                                   AmbiguityState *state, uint32_t mode_kind,
                                   ResumeControl *resume);
uint32_t ironoak_invalidate(Context *context, const Edit *edit);
uint32_t ironoak_node_child(const Node *nodes, uint32_t node_count,
                          uint32_t node, uint32_t index);
uint32_t ironoak_python_index(PythonIndexContext *context);
```

Symbols use the platform C naming convention. Assembly preserves platform
callee-saved registers (AAPCS64, SysV AMD64, and Win64 including XMM6–XMM15)
and 16-byte stack alignment, and makes no external calls.
On Apple targets, the object symbols have the usual leading underscore.

Extension libraries export the highest supported ABI version (`ironoak_grammar_v5`
down to `ironoak_grammar_v1`):

```c
const Grammar *ironoak_grammar_v1(void);
const ModeGrammar *ironoak_grammar_v2(void);
const ContextGrammar *ironoak_grammar_v3(void);
const AmbiguityGrammar *ironoak_grammar_v4(void);
const PrefixGrammar *ironoak_grammar_v5(void);
```

The descriptor, tables, and symbol names must remain immutable and valid while
any parser or tree uses them. Loading a library executes trusted native code.
Pointer checks cannot prove allocation lengths or protect against hostile code.

## Grammar

`Grammar` occupies 88 bytes. Its first eight fields are `u32` values:
`abi_version`, `symbol_count`, `terminal_count`, `nonterminal_count`, `state_count`,
`production_count`, `lexer_state_count`, and `start_symbol`.

Seven 64-bit pointers follow, in this order:

| Offset | Pointer | Entry count |
| --- | --- | --- |
| 32 | `lex_transitions` | `lexer_state_count * 256` |
| 40 | `lex_accepts` | `lexer_state_count` |
| 48 | `parse_actions` | `state_count * terminal_count` |
| 56 | `parse_gotos` | `state_count * nonterminal_count` |
| 64 | `productions` | `production_count` |
| 72 | `symbol_flags` | `symbol_count` |
| 80 | `symbol_names` | `symbol_count` |

Tables are row-major. Lexer and parser start states are zero. Symbols zero and
one are `EOF` and `ERROR`. All terminals precede all nonterminals.
`NONE` is `UINT32_MAX`.

Lexer transitions use `NONE` for failure. Accept entries use a terminal ID or
`NONE`. State zero must not accept. The lexer accepts the longest match.
Unmatched bytes produce one-byte `ERROR` tokens. The compiler resolves equal
matches by declaration order before publishing tables.

Parser actions are signed 32-bit integers:

| Value | Operation |
| --- | --- |
| `0` | Unexpected token |
| `state + 1` | Shift a token |
| `-(production + 1)` | Reduce a production |
| `INT32_MAX` | Accept at EOF |

Goto columns use `lhs - terminal_count`. Production records contain two `u32`
fields: `lhs` and `rhs_len`. Symbol flags are listed below.

| Flag | Value | Meaning |
| --- | --- | --- |
| `NAMED` | 1 | Named syntax node |
| `SKIP` | 2 | Omit the token from parser input |
| `NEWLINE` | 4 | Logical newline for an indentation-aware grammar |
| `INDENT` | 8 | Virtual indentation increase |
| `DEDENT` | 16 | Virtual indentation decrease |
| `OPEN` | 32 | Suppress newlines inside a bracket pair |
| `CLOSE` | 64 | Leave a bracket pair |

Skip and layout flags apply only to user terminals. Layout grammars require
exactly one `NEWLINE`, `INDENT`, and `DEDENT` symbol. A terminal can have at most
one layout role. `INDENT` and `DEDENT` use nonmatching lexer patterns.
`OPEN` and `CLOSE` can mark multiple bracket symbols.

The assembly runtime accepts spaces and tabs for indentation, expanding tabs to
8-column stops (`(col | 7) + 1`, matching Python Lexical Analysis §2.1.8). Other
bytes in indentation produce error tokens. Blank lines and comment-only lines do
not change indentation.
Physical newlines inside brackets are omitted. The runtime supplies a final
newline when needed, followed by zero-width dedents at EOF.
Indentation has at most 63 nonzero levels. Deeper input returns stack exhaustion.
Layout grammars rebuild their token cache on each parse and reparse.
Other grammars retain the existing prefix-token reuse behavior.

Name records contain a byte pointer and
`usize` length. Names use UTF-8 and do not need a terminating NUL.

## Lexer Modes

ABI1 remains unchanged. `ironoak_parse` requires an 88-byte ABI1 `Grammar`.
ABI2 uses `ironoak_parse_modes` and a 112-byte `ModeGrammar`.
The first 88 bytes contain a `Grammar` with `abi_version = 2`.

| Offset | Field | Type or count |
| --- | --- | --- |
| 88 | `mode_count` | `u32`, from 1 to 256 |
| 92 | `reserved` | `u32`, must be zero |
| 96 | `mode_start_states` | pointer to `mode_count` DFA state IDs |
| 104 | `mode_actions` | pointer to `mode_count * terminal_count` actions |

Each `ModeAction` contains two `u32` fields: `operation` and `target`.
The low 16 bits of `operation` (`MODE_OPERATION_MASK = 0xffff`) select the opcode,
and the high 16 bits (`MODE_PREFIX_SHIFT = 16`, `ModeAction::with_prefix`) optionally
specify an emitted prefix byte length while preserving the full match as lookahead.
Actions use the current mode and accepted token symbol as their row and column.
PUSH and SWITCH use a mode ID in `target`.
ENTER packs the saved return mode into bits 16..31 and the nested mode into bits 0..15.
Both mode IDs must be less than `mode_count`. CAPTURE uses the packed target below.
BEGIN uses zero to preserve the parent mode, or `mode + 1` to restore a mode before body entry.
All other targets must be zero.

| Operation | Value | Effect |
| --- | --- | --- |
| STAY | 0 | Keep the current frame |
| PUSH | 1 | Push `target` mode with delimiter depth zero |
| POP | 2 | Remove the current frame; reject initial-frame underflow |
| OPEN | 3 | Increase the current frame's delimiter depth |
| CLOSE | 4 | Decrease depth, or pop a nested frame when depth is zero |
| SWITCH | 5 | Replace the current mode and preserve its delimiter depth |
| ENTER | 6 | Save the return mode in the current frame, then push the nested mode at depth zero |
| CAPTURE | 7 | Save this token's delimiter span in the parent frame, then pop |
| BEGIN | 8 | Push a body frame for the current frame's pending delimiter, if present |

CLOSE at depth zero in the initial frame leaves that frame unchanged.
ENTER preserves the saved frame's delimiter depth. It checks both mode IDs and capacity before changing frames.
The runtime starts in mode zero. Each mode start state must not accept a token.
EOF and ERROR cannot have mode actions. Mode grammars can use indentation layout tokens.
The mode stack has 64 frames, including the initial frame. Delimiter depth uses `u32`.
The runtime returns status 7 for mode-stack or delimiter-depth exhaustion.

For layout grammars, the layout filter runs after mode actions and before LR parsing.
Virtual INDENT and DEDENT tokens do not run lexer mode actions.
Layout grammars rebuild all cached tokens from the start, including ABI2 grammars.
Assign `SYMBOL_OPEN` and `SYMBOL_CLOSE` to balanced string and interpolation delimiters
when physical newlines inside them must not affect indentation.

CAPTURE packs a body mode in bits 0..7 and a closing terminal ID in bits 8..23.
Bit 24 removes one byte from each end of the captured token. Bit 25 permits leading tabs on the closing line.
Bit 26 accepts a following nonidentifier byte instead of requiring a newline.
Identifier bytes are ASCII letters, digits, underscore, and bytes 128..255.
Bit 27 checks uniform closing indentation and each body line's prefix.
Bit 28 permits arbitrary leading ASCII spaces or tabs on the closing line without checking body indentation.
Bits 29..31 must be zero. The closing terminal must be a non-skip user terminal.
CAPTURE requires a nested frame and a nonempty captured span.
The parent can hold one pending delimiter. A second capture returns status 7 without replacing it.
BEGIN copies that pending delimiter into a new active body frame, then clears the parent's pending state.
The active frame compares source bytes at physical line starts before normal DFA scanning.
A match must end at a newline or EOF. The closing token excludes the final newline.
With bit 26, a nonidentifier suffix also ends the match. The closing token never consumes that suffix.
Ordinary body tokens must stop at newlines so the runtime can check each line start.
The grammar assigns POP to its closing terminal. Matching does not imply any parser reduction or callback.
Internal frames occupy 24 bytes. They store mode, depth, captured start and end, packed target, and delimiter state.
The native stack frame occupies 2,336 bytes. Existing public ABI record sizes are unchanged.
Token lookahead includes bytes inspected during failed and successful delimiter comparisons.

Actions run once for every token, including skipped and reused tokens.
Each parse replays the retained token prefix from mode zero.
This restores lexical state without changing the token or context record.
Prefix replay takes time proportional to the retained token count.

Mode extensions export `const ModeGrammar *ironoak_grammar_v2(void)`.
The loader checks ABI5, ABI4, ABI3, ABI2, then ABI1 exports. An invalid present export fails loading.
`Language::from_mode_raw` validates ABI2 mode tables under the caller's allocation and lifetime guarantees.

## Scoped Names

ABI3 uses `ironoak_parse_context` with a 144-byte `ContextGrammar` and separate caller-owned `NameState`.
Its first 112 bytes contain a `ModeGrammar` with `common.abi_version = 3`.
A zero `mode_count` selects ordinary lexing. Otherwise, the ABI2 mode rules apply.
ABI1 and ABI2 descriptors and entry points remain unchanged.

| Offset | Field | Type Or Count |
| --- | --- | --- |
| 112 | `classifier_count` | `u32` |
| 116 | `reserved` | `u32`, must be zero |
| 120 | `classifiers` | pointer to `classifier_count` raw terminal IDs |
| 128 | `reduction_actions` | pointer to `production_count` reduction actions |
| 136 | `scope_actions` | pointer to `state_count * terminal_count` packed `u32` events |

Classifiers cannot contain EOF, ERROR, or skip tokens. Duplicate classifier IDs are invalid.
An empty classifier list can have a null pointer.
Each reduction action contains four `u32` fields: `operation`, `child_index`, `symbol`, and `count`.

| Operation | Value | Fields And Effect |
| --- | --- | --- |
| NONE | 0 | All other fields are zero |
| BIND | 1 | Bind the selected RHS child's source span to terminal `symbol`; `count` is zero |
| POP | 2 | Pop `count` scopes; `child_index` and `symbol` are zero |

BIND requires a valid child index and a nonempty source span.
Its target must be a non-skip terminal other than EOF or ERROR.
The grammar must bind a complete declarator before parsing its initializer.
POP requires a count from 1 to 65,535. It cannot remove the root scope.

Scope events use the parser state and effective terminal as their row and column.
The low 16 bits contain a pop count. The high 16 bits contain a push count.
Pops occur before pushes. Nonzero events must belong to real shift actions.
The compiler rejects different events from items that contribute to the same shift.
An annotated event and an unannotated event also conflict.
This prevents block scope rules from changing initializer or aggregate braces.

`NameBinding` contains four `u32` fields: `start_byte`, `end_byte`, `symbol`, and zero `reserved`.
It occupies 16 bytes and references the current source buffer.
`NameState` occupies 32 bytes:

| Offset | Field | Type |
| --- | --- | --- |
| 0 | `bindings` | mutable `NameBinding` pointer |
| 8 | `binding_capacity` | `u32` |
| 12 | `binding_count` | `u32` |
| 16 | `scopes` | mutable `u32` marker pointer |
| 24 | `scope_capacity` | `u32` |
| 28 | `scope_count` | `u32` |

Each scope marker stores the binding count at scope entry.
Popping restores that binding prefix. Later matching bindings take precedence.
Matching compares source bytes, so names remain case-sensitive.
All name buffers must be initialized, correctly sized, and disjoint from the other buffers.
At least one scope entry is required for the implicit root scope.

Every parse resets bindings and rebuilds scopes, including parses that replay cached tokens.
Cached token IDs stay raw. Classification runs before every LR action lookup, including after reductions.
Shifted nodes use the effective terminal. Lexer mode actions still use the raw terminal.
The compiler fills empty name-token cells when all defined actions select one reduction, with no shift or accept action.
These pure reductions can cross unannotated productions before binding or scope restoration reclassifies the held token.

Context extensions export `const ContextGrammar *ironoak_grammar_v3(void)`.
`Language::from_context_raw` validates the immutable descriptor under the same allocation and lifetime guarantees as older constructors.
ABI3 `IRONOAK1` images append classifier count and IDs, reduction actions, and scope events after optional mode tables.
Legacy ABI1 and ABI2 image bytes remain unchanged.

## Runtime Storage

`Node` occupies 32 bytes. Eight `u32` fields store `symbol`, `flags`, `start_byte`,
`end_byte`, `first_child`, `last_child`, `next_sibling`, and `parent`.
Ranges are half-open. Links use arena indices or `NONE`.
Flags are `NAMED = 1`, `ERROR = 2`, and `HAS_ERROR = 4`.

`Token` occupies 16 bytes. Its `u32` fields are `symbol`, `start_byte`, `end_byte`,
and `lookahead_end`. Tokens include skipped input but exclude EOF.
`lookahead_end` is the exclusive end of inspected bytes, not just matched bytes.

`StackEntry` contains a state and node index. It occupies eight bytes.
The initial entry uses state zero and node `NONE`.
`Edit` contains `start_byte`, `old_end_byte`, and `new_end_byte`, all `u32`.

`Context` occupies 96 bytes:

| Offset | Field | Type |
| --- | --- | --- |
| 0 | `grammar` | pointer |
| 8 | `source` | pointer |
| 16 | `source_len` | `u64` |
| 24 | `nodes` | pointer |
| 32 | `node_capacity`, `node_count` | two `u32` |
| 40 | `stack` | pointer |
| 48 | `stack_capacity`, `stack_len` | two `u32` |
| 56 | `tokens` | pointer |
| 64 | `token_capacity`, `token_count` | two `u32` |
| 72 | `root`, `error_count` | two `u32` |
| 80 | `status`, `lexed_bytes` | two `u32` |
| 88 | `reused_tokens`, `last_error_byte` | two `u32` |

The caller supplies aligned, non-overlapping storage with the stated capacities.
Source and tables must not overlap mutable arenas. Keep every pointer valid for
the call. Set `token_count` to zero for a fresh parse. The source can be null
only when its length is zero. Arena pointers must be nonnull, even at capacity zero.

`ironoak_parse` resets the node arena, stack, root, status, and statistics. It can
reuse the supplied token prefix. A successful call returns one connected tree.
Syntax errors are successful parses with diagnostics. A resource or table error
returns no usable tree. Discard partial arenas and clear the cache after failure.

`ironoak_invalidate` reads the old source length and truncates `token_count`.
It does not read source bytes or change `source_len`. After invalidation, set
the new source pointer and length before parsing. The caller must verify that
the edit describes the actual source change. Unchanged prefix tokens must come
from the same grammar and source prefix.

## Bounded Ambiguity (ABI4) and Prefix Selection (ABI5)

ABI4 uses `ironoak_parse_ambiguous` with a 176-byte `AmbiguityGrammar` (prefixing
`ContextGrammar` with `common.abi_version = 4`) and a caller-owned 32-byte
`AmbiguityState` (`decisions`, `decision_capacity`, `decision_count`,
`active_depth`, `attempt_capacity`, `attempts`, `reserved`). `reserved` is `0`
during bounded ambiguity search and `1` during deterministic primary-choice
error-recovery fallback.

| Offset | Field | Type Or Count |
| --- | --- | --- |
| 144 | `conflict_count` | `u32` |
| 148 | `choice_count` | `u32` |
| 152 | `conflict_lookup` | pointer to `state_count * terminal_count` `u32` (`0` = none, `index + 1` = cell) |
| 160 | `conflicts` | pointer to `conflict_count` 16-byte `ConflictCell` records |
| 168 | `choices` | pointer to `choice_count` signed `i32` action encodings |

ABI5 uses a 184-byte `PrefixGrammar` (prefixing `AmbiguityGrammar` with
`common.abi_version = 5`) and adds `prefix_alternatives` at offset 176: a
`terminal_count`-entry array of 8-byte `PrefixAlternative { symbol, prefix_bytes }`
records allowing one-step prefix fallback when the raw terminal has action `0`.

Incremental prefix-snapshot resume uses `ironoak_parse_with_resume` with a
caller-owned 64-byte `ResumeControl` pointing to an array of 640-byte
`PrefixSnapshot` checkpoints (capturing parser stack depth, node/token counts,
indentation layout state, and mode frame 0) so reparses restore the nearest safe
checkpoint before the edit and only re-lex/re-parse the modified suffix.

`ironoak_parse_with_resume` accepts `mode_kind` in `0..=4`:

| `mode_kind` | Mode |
| --- | --- |
| `0` | ABI1 base grammar |
| `1` | ABI2 lexer modes |
| `2` | ABI3 context names |
| `3` | ABI4/ABI5 bounded ambiguity search (`AmbiguityState.reserved = 0`, supports `resume_active = 1`) |
| `4` | ABI4/ABI5 deterministic primary-choice error-recovery fallback (`AmbiguityState.reserved = 1`; rejects `resume != NULL && resume.resume_active != 0` with `INVALID_ARGUMENT (2)`) |

Values `mode_kind > 4` are rejected with `INVALID_ARGUMENT (2)` (setting
`context->status = 2` when `context != NULL`). In `ResumeControl.reserved0`,
bit 0 disables context-action dispatch for context-free ABI3+ grammars and
bits 32..63 optionally bound the maximum number of full-file ambiguity restarts
(`0` = unbounded beyond `attempt_capacity`).

## Python Structural Indexer

`ironoak_python_index` accepts a 56-byte `PythonIndexContext` (`source`,
`source_len`, `declarations`, `capacity`, `count`, `scopes`, `scope_capacity`,
`status`, `error_byte`, `reserved`) and writes 32-byte `PythonDeclaration`
records (`kind`: `PY_CLASS = 1`, `PY_FUNCTION = 2`, `PY_ASYNC_FUNCTION = 3`)
without constructing a full expression AST.

## Status Codes

| Code | Meaning |
| --- | --- |
| 0 | Success, possibly with syntax diagnostics |
| 1 | ABI version mismatch |
| 2 | Invalid argument |
| 3 | Node capacity exhausted |
| 4 | Stack capacity exhausted |
| 5 | Token capacity exhausted |
| 6 | Invalid table entry or token cache |
| 7 | Lexer mode stack or delimiter depth exhausted |
| 8 | Name binding capacity exhausted |
| 9 | Name scope capacity exhausted |
| 10 | Ambiguity decision or attempt capacity exhausted |

The raw ABI is unsafe. Rust `Language::from_raw` validates table values under
the caller's allocation and lifetime guarantees. Safe `Parser` methods own
disjoint buffers, verify edits, and reset the cache after runtime failure.
