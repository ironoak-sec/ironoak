//! Immutable owned storage backing compiled ABI v1–v5 grammar descriptors.

use std::collections::BTreeSet;

use ironoak_abi::{
    AmbiguityGrammar, ConflictCell, ContextGrammar, Grammar, ModeAction, ModeGrammar,
    PrefixAlternative, PrefixGrammar, Production, ReductionAction, SymbolName,
};

use crate::types::{CompileError, Symbol};

/// Owns all ABI storage. Moving this value does not move its tables or ABI header.
/// No mutable table access is available. Keep this owner alive during runtime use.
pub struct OwnedGrammar {
    pub(crate) abi: Box<Grammar>,
    pub(crate) mode_abi: Option<Box<ModeGrammar>>,
    pub(crate) context_abi: Option<Box<ContextGrammar>>,
    pub(crate) ambiguity_abi: Option<Box<AmbiguityGrammar>>,
    pub(crate) prefix_abi: Option<Box<PrefixGrammar>>,
    pub(crate) _prefix_alternatives: Option<Box<[PrefixAlternative]>>,
    pub(crate) _classifiers: Box<[u32]>,
    pub(crate) _reduction_actions: Box<[ReductionAction]>,
    pub(crate) _scope_actions: Box<[u32]>,
    pub(crate) _conflict_lookup: Box<[u32]>,
    pub(crate) _conflicts: Box<[ConflictCell]>,
    pub(crate) _choices: Box<[i32]>,
    pub(crate) _mode_starts: Option<Box<[u32]>>,
    pub(crate) _mode_actions: Option<Box<[ModeAction]>>,
    pub(crate) symbol_ids: Box<[u32]>,
    pub(crate) _lex_transitions: Box<[u32]>,
    pub(crate) _lex_accepts: Box<[u32]>,
    pub(crate) _parse_actions: Box<[i32]>,
    pub(crate) _parse_gotos: Box<[u32]>,
    pub(crate) _productions: Box<[Production]>,
    pub(crate) _symbol_flags: Box<[u32]>,
    pub(crate) _symbol_names: Box<[SymbolName]>,
    pub(crate) _name_storage: Box<[Box<str>]>,
    pub(crate) has_context_actions: bool,
}

// SAFETY: All raw pointers target immutable, owned heap allocations. Moving or
// sharing the owner cannot change these allocations. References cannot outlive it.
unsafe impl Send for OwnedGrammar {}
unsafe impl Sync for OwnedGrammar {}

pub(crate) struct GrammarParts {
    pub abi_version: u32,
    pub symbol_count: u32,
    pub terminal_count: u32,
    pub nonterminal_count: u32,
    pub state_count: u32,
    pub start_symbol: u32,
    pub mode_count: u32,
    pub context_enabled: bool,
    pub ambiguity_enabled: bool,
    pub symbol_ids: Box<[u32]>,
    pub lex_transitions: Box<[u32]>,
    pub lex_accepts: Box<[u32]>,
    pub parse_actions: Box<[i32]>,
    pub parse_gotos: Box<[u32]>,
    pub productions: Box<[Production]>,
    pub symbol_flags: Box<[u32]>,
    pub name_storage: Box<[Box<str>]>,
    pub mode_starts: Option<Box<[u32]>>,
    pub mode_actions: Option<Box<[ModeAction]>>,
    pub classifiers: Box<[u32]>,
    pub reduction_actions: Box<[ReductionAction]>,
    pub scope_actions: Box<[u32]>,
    pub conflict_lookup: Box<[u32]>,
    pub conflicts: Box<[ConflictCell]>,
    pub choices: Box<[i32]>,
    pub prefix_alternatives: Option<Box<[PrefixAlternative]>>,
    pub has_context_actions: bool,
}

impl OwnedGrammar {
    /// Unified safe constructor wiring immutable owned slices into C-ABI descriptors.
    /// Shared by both `GrammarBuilder::compile` and `OwnedGrammar::from_bytes` so
    /// descriptor layout invariants can never drift.
    pub(crate) fn assemble(parts: GrammarParts) -> Self {
        let symbol_names: Box<[_]> = parts
            .name_storage
            .iter()
            .map(|name| SymbolName {
                data: name.as_ptr(),
                len: name.len(),
            })
            .collect();
        let abi = Box::new(Grammar {
            abi_version: parts.abi_version,
            symbol_count: parts.symbol_count,
            terminal_count: parts.terminal_count,
            nonterminal_count: parts.nonterminal_count,
            state_count: parts.state_count,
            production_count: parts.productions.len() as u32,
            lexer_state_count: parts.lex_accepts.len() as u32,
            start_symbol: parts.start_symbol,
            lex_transitions: parts.lex_transitions.as_ptr(),
            lex_accepts: parts.lex_accepts.as_ptr(),
            parse_actions: parts.parse_actions.as_ptr(),
            parse_gotos: parts.parse_gotos.as_ptr(),
            productions: parts.productions.as_ptr(),
            symbol_flags: parts.symbol_flags.as_ptr(),
            symbol_names: symbol_names.as_ptr(),
        });
        let mode_abi = parts
            .mode_starts
            .as_ref()
            .zip(parts.mode_actions.as_ref())
            .map(|(starts, actions)| {
                Box::new(ModeGrammar {
                    common: copy_grammar(&abi),
                    mode_count: parts.mode_count,
                    reserved: 0,
                    mode_start_states: starts.as_ptr(),
                    mode_actions: actions.as_ptr(),
                })
            });
        let context_abi = parts.context_enabled.then(|| {
            let modes = ModeGrammar {
                common: copy_grammar(&abi),
                mode_count: mode_abi.as_ref().map_or(0, |mode| mode.mode_count),
                reserved: 0,
                mode_start_states: mode_abi
                    .as_ref()
                    .map_or(std::ptr::null(), |mode| mode.mode_start_states),
                mode_actions: mode_abi
                    .as_ref()
                    .map_or(std::ptr::null(), |mode| mode.mode_actions),
            };
            Box::new(ContextGrammar {
                modes,
                classifier_count: parts.classifiers.len() as u32,
                reserved: 0,
                classifiers: parts.classifiers.as_ptr(),
                reduction_actions: parts.reduction_actions.as_ptr(),
                scope_actions: parts.scope_actions.as_ptr(),
            })
        });
        let ambiguity_abi = parts.ambiguity_enabled.then(|| {
            let context = context_abi
                .as_ref()
                .expect("ambiguity metadata enables context ABI");
            Box::new(AmbiguityGrammar {
                context: copy_context(context),
                conflict_count: parts.conflicts.len() as u32,
                choice_count: parts.choices.len() as u32,
                conflict_lookup: parts.conflict_lookup.as_ptr(),
                conflicts: parts.conflicts.as_ptr(),
                choices: parts.choices.as_ptr(),
            })
        });
        let prefix_abi = parts.prefix_alternatives.as_ref().map(|alternatives| {
            Box::new(PrefixGrammar {
                ambiguity: copy_ambiguity(ambiguity_abi.as_ref().expect("ABI5 ambiguity metadata")),
                prefix_alternatives: alternatives.as_ptr(),
            })
        });
        Self {
            abi,
            mode_abi,
            context_abi,
            ambiguity_abi,
            prefix_abi,
            _prefix_alternatives: parts.prefix_alternatives,
            _classifiers: parts.classifiers,
            _reduction_actions: parts.reduction_actions,
            _scope_actions: parts.scope_actions,
            _conflict_lookup: parts.conflict_lookup,
            _conflicts: parts.conflicts,
            _choices: parts.choices,
            _mode_starts: parts.mode_starts,
            _mode_actions: parts.mode_actions,
            symbol_ids: parts.symbol_ids,
            _lex_transitions: parts.lex_transitions,
            _lex_accepts: parts.lex_accepts,
            _parse_actions: parts.parse_actions,
            _parse_gotos: parts.parse_gotos,
            _productions: parts.productions,
            _symbol_flags: parts.symbol_flags,
            _symbol_names: symbol_names,
            _name_storage: parts.name_storage,
            has_context_actions: parts.has_context_actions,
        }
    }

    pub fn as_abi(&self) -> &Grammar {
        if let Some(prefix) = &self.prefix_abi {
            &prefix.ambiguity.context.modes.common
        } else if let Some(ambiguity) = &self.ambiguity_abi {
            &ambiguity.context.modes.common
        } else if let Some(context) = &self.context_abi {
            &context.modes.common
        } else if let Some(mode) = &self.mode_abi {
            &mode.common
        } else {
            &self.abi
        }
    }

    pub fn as_context_abi(&self) -> Option<&ContextGrammar> {
        if let Some(prefix) = &self.prefix_abi {
            Some(&prefix.ambiguity.context)
        } else if let Some(ambiguity) = &self.ambiguity_abi {
            Some(&ambiguity.context)
        } else {
            self.context_abi.as_deref()
        }
    }

    pub fn as_ambiguity_abi(&self) -> Option<&AmbiguityGrammar> {
        if let Some(prefix) = &self.prefix_abi {
            Some(&prefix.ambiguity)
        } else {
            self.ambiguity_abi.as_deref()
        }
    }

    pub fn as_prefix_abi(&self) -> Option<&PrefixGrammar> {
        self.prefix_abi.as_deref()
    }

    pub fn as_mode_abi(&self) -> Option<&ModeGrammar> {
        if let Some(prefix) = &self.prefix_abi {
            (prefix.ambiguity.context.modes.mode_count != 0)
                .then_some(&prefix.ambiguity.context.modes)
        } else if let Some(ambiguity) = &self.ambiguity_abi {
            (ambiguity.context.modes.mode_count != 0).then_some(&ambiguity.context.modes)
        } else if let Some(context) = &self.context_abi {
            (context.modes.mode_count != 0).then_some(&context.modes)
        } else {
            self.mode_abi.as_deref()
        }
    }

    /// Maps a declaration handle from the builder that created this grammar to its ABI symbol ID.
    pub fn symbol_id(&self, symbol: Symbol) -> Option<u32> {
        self.symbol_ids.get(symbol.0).copied()
    }

    pub fn symbol_name(&self, id: u32) -> Option<&str> {
        self._name_storage.get(id as usize).map(Box::as_ref)
    }

    pub fn symbol_names(&self) -> &[Box<str>] {
        &self._name_storage
    }

    pub fn symbol_flags(&self) -> &[u32] {
        &self._symbol_flags
    }

    pub fn lex_transitions(&self) -> &[u32] {
        &self._lex_transitions
    }

    pub fn lex_accepts(&self) -> &[u32] {
        &self._lex_accepts
    }

    pub fn parse_actions(&self) -> &[i32] {
        &self._parse_actions
    }

    pub fn parse_gotos(&self) -> &[u32] {
        &self._parse_gotos
    }

    pub fn productions(&self) -> &[Production] {
        &self._productions
    }

    pub fn reduction_actions(&self) -> Option<&[ReductionAction]> {
        self.context_abi
            .is_some()
            .then_some(self._reduction_actions.as_ref())
    }

    pub fn scope_actions(&self) -> Option<&[u32]> {
        self.context_abi
            .is_some()
            .then_some(self._scope_actions.as_ref())
    }

    pub fn conflict_lookup(&self) -> Option<&[u32]> {
        self.ambiguity_abi
            .is_some()
            .then_some(self._conflict_lookup.as_ref())
    }

    pub fn conflict_count(&self) -> u32 {
        self.ambiguity_abi
            .as_ref()
            .map_or(0, |abi| abi.conflict_count)
    }

    pub fn has_context_actions(&self) -> bool {
        self.has_context_actions
    }
}

pub(crate) fn validate_prefix_alternatives(
    alternatives: &[PrefixAlternative],
    symbol_flags: &[u32],
    classifiers: &[u32],
    reductions: &[ReductionAction],
    mode_actions: Option<&[ModeAction]>,
) -> Result<(), CompileError> {
    let invalid = |message: &str| CompileError::InvalidGrammar(message.into());
    let terminal_count = alternatives.len();
    if terminal_count < 2
        || symbol_flags.len() < terminal_count
        || symbol_flags.iter().any(|&flags| {
            flags
                & (ironoak_abi::SYMBOL_NEWLINE
                    | ironoak_abi::SYMBOL_INDENT
                    | ironoak_abi::SYMBOL_DEDENT)
                != 0
        })
    {
        return Err(invalid(
            "prefix alternatives do not support layout grammars",
        ));
    }
    let mut name_terminals: BTreeSet<_> = classifiers.iter().copied().collect();
    name_terminals.extend(reductions.iter().filter_map(|action| {
        (action.operation == ironoak_abi::REDUCE_BIND).then_some(action.symbol)
    }));
    let supported = |id: usize| {
        id >= 2
            && id < terminal_count
            && symbol_flags[id] & !ironoak_abi::SYMBOL_NAMED == 0
            && !name_terminals.contains(&(id as u32))
    };
    let mut checked_mode_action = vec![0u8; mode_actions.map_or(0, |_| terminal_count)];
    let mut has_mode_action = |sym: usize| -> bool {
        let Some(actions) = mode_actions else {
            return false;
        };
        match checked_mode_action[sym] {
            1 => false,
            2 => true,
            _ => {
                let present = actions
                    .chunks_exact(terminal_count)
                    .any(|row| row[sym] != ModeAction::default());
                checked_mode_action[sym] = if present { 2 } else { 1 };
                present
            }
        }
    };
    let mut enabled = false;
    for (raw, alternative) in alternatives.iter().enumerate() {
        if *alternative == PrefixAlternative::default() {
            continue;
        }
        enabled = true;
        let replacement = alternative.symbol as usize;
        if !supported(raw)
            || !supported(replacement)
            || raw == replacement
            || alternative.prefix_bytes == 0
            || alternative.prefix_bytes == u32::MAX
            || alternatives[replacement] != PrefixAlternative::default()
            || has_mode_action(raw)
            || has_mode_action(replacement)
        {
            return Err(invalid("invalid or unsupported prefix alternative"));
        }
    }
    if !enabled {
        return Err(invalid("prefix map has no enabled alternatives"));
    }
    Ok(())
}

fn copy_grammar(grammar: &Grammar) -> Grammar {
    Grammar {
        abi_version: grammar.abi_version,
        symbol_count: grammar.symbol_count,
        terminal_count: grammar.terminal_count,
        nonterminal_count: grammar.nonterminal_count,
        state_count: grammar.state_count,
        production_count: grammar.production_count,
        lexer_state_count: grammar.lexer_state_count,
        start_symbol: grammar.start_symbol,
        lex_transitions: grammar.lex_transitions,
        lex_accepts: grammar.lex_accepts,
        parse_actions: grammar.parse_actions,
        parse_gotos: grammar.parse_gotos,
        productions: grammar.productions,
        symbol_flags: grammar.symbol_flags,
        symbol_names: grammar.symbol_names,
    }
}

fn copy_context(grammar: &ContextGrammar) -> ContextGrammar {
    ContextGrammar {
        modes: ModeGrammar {
            common: copy_grammar(&grammar.modes.common),
            mode_count: grammar.modes.mode_count,
            reserved: grammar.modes.reserved,
            mode_start_states: grammar.modes.mode_start_states,
            mode_actions: grammar.modes.mode_actions,
        },
        classifier_count: grammar.classifier_count,
        reserved: grammar.reserved,
        classifiers: grammar.classifiers,
        reduction_actions: grammar.reduction_actions,
        scope_actions: grammar.scope_actions,
    }
}

fn copy_ambiguity(grammar: &AmbiguityGrammar) -> AmbiguityGrammar {
    AmbiguityGrammar {
        context: copy_context(&grammar.context),
        conflict_count: grammar.conflict_count,
        choice_count: grammar.choice_count,
        conflict_lookup: grammar.conflict_lookup,
        conflicts: grammar.conflicts,
        choices: grammar.choices,
    }
}
