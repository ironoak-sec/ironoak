//! Build-time grammar DSL (`GrammarBuilder`) orchestrating lexer DFA and LR(1) compilation.

use std::collections::{BTreeSet, HashMap, HashSet};

use ironoak_abi::{ModeAction, PrefixAlternative, Production, ReductionAction};

use crate::lexer;
use crate::owned::{GrammarParts, OwnedGrammar, validate_prefix_alternatives};
use crate::parser;
use crate::regex::Regex;
use crate::types::{
    CompileError, LexerMode, Limits, MAX_DFA_STATES, ProductionId, Symbol, check_limit, check_table,
};

struct Declaration {
    name: String,
    flags: u32,
    kind: Kind,
}

enum Kind {
    Reserved,
    Terminal(Regex),
    Nonterminal,
}

struct Rule {
    lhs: Symbol,
    rhs: Vec<Symbol>,
}

struct ModeDeclaration {
    name: String,
    active: BTreeSet<usize>,
}

/// Declares symbols and productions. Compilation consumes the builder.
pub struct GrammarBuilder {
    declarations: Vec<Declaration>,
    rules: Vec<Rule>,
    ambiguity_annotations: Vec<(ProductionId, ProductionId, Symbol)>,
    shift_commitments: Vec<(ProductionId, ProductionId, Symbol)>,
    pub(crate) prefix_alternatives: Vec<(Symbol, Symbol, u32)>,
    start: Option<Symbol>,
    limits: Limits,
    merge_compatible_states: bool,
    modes: Vec<ModeDeclaration>,
    mode_actions: Vec<(LexerMode, Symbol, ModeAction)>,
    delimiter_captures: Vec<(LexerMode, Symbol, LexerMode, Symbol, u32)>,
    invalid_mode_config: bool,
    mode_configured: bool,
    name_classifiers: Vec<Symbol>,
    name_bindings: Vec<(Symbol, usize, Symbol)>,
    scope_pops: Vec<(Symbol, u16)>,
    scope_shifts: Vec<(Symbol, Symbol, u16, u16)>,
}

impl Default for GrammarBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl GrammarBuilder {
    pub fn new() -> Self {
        Self {
            declarations: vec![
                Declaration {
                    name: "EOF".into(),
                    flags: 0,
                    kind: Kind::Reserved,
                },
                Declaration {
                    name: "ERROR".into(),
                    flags: ironoak_abi::SYMBOL_NAMED,
                    kind: Kind::Reserved,
                },
            ],
            rules: Vec::new(),
            ambiguity_annotations: Vec::new(),
            shift_commitments: Vec::new(),
            prefix_alternatives: Vec::new(),
            start: None,
            limits: Limits::default(),
            merge_compatible_states: false,
            modes: vec![ModeDeclaration {
                name: "DEFAULT".into(),
                active: BTreeSet::new(),
            }],
            mode_actions: Vec::new(),
            delimiter_captures: Vec::new(),
            invalid_mode_config: false,
            mode_configured: false,
            name_classifiers: Vec::new(),
            name_bindings: Vec::new(),
            scope_pops: Vec::new(),
            scope_shifts: Vec::new(),
        }
    }

    pub fn limits(&mut self, limits: Limits) -> &mut Self {
        self.limits = limits;
        self
    }

    /// Merges compatible LR(0) cores. Canonical LR(1) is the default.
    pub fn merge_compatible_states(&mut self, enabled: bool) -> &mut Self {
        self.merge_compatible_states = enabled;
        self
    }

    /// Earlier terminals win equal-length lexer matches.
    pub fn terminal(&mut self, name: impl Into<String>, pattern: Regex, named: bool) -> Symbol {
        self.declare(
            name.into(),
            if named { ironoak_abi::SYMBOL_NAMED } else { 0 },
            Kind::Terminal(pattern),
        )
    }

    /// Skip terminals have IDs but cannot appear in productions.
    pub fn skip(&mut self, name: impl Into<String>, pattern: Regex) -> Symbol {
        self.declare(
            name.into(),
            ironoak_abi::SYMBOL_SKIP,
            Kind::Terminal(pattern),
        )
    }

    pub fn nonterminal(&mut self, name: impl Into<String>, named: bool) -> Symbol {
        self.declare(
            name.into(),
            if named { ironoak_abi::SYMBOL_NAMED } else { 0 },
            Kind::Nonterminal,
        )
    }

    fn declare(&mut self, name: String, flags: u32, kind: Kind) -> Symbol {
        let symbol = Symbol(self.declarations.len());
        if matches!(&kind, Kind::Terminal(_)) {
            self.modes[0].active.insert(symbol.0);
        }
        self.declarations.push(Declaration { name, flags, kind });
        symbol
    }

    /// Declares a mode. The default mode has handle zero and is always present.
    pub fn lexer_mode(&mut self, name: impl Into<String>) -> LexerMode {
        let mode = LexerMode(self.modes.len());
        self.modes.push(ModeDeclaration {
            name: name.into(),
            active: BTreeSet::new(),
        });
        mode
    }

    /// Sets the modes in which this terminal is active.
    pub fn set_token_modes(&mut self, symbol: Symbol, modes: &[LexerMode]) -> &mut Self {
        self.mode_configured = true;
        if symbol.0 >= self.declarations.len()
            || modes.iter().any(|mode| mode.0 >= self.modes.len())
        {
            self.invalid_mode_config = true;
        }
        for mode in &mut self.modes {
            mode.active.remove(&symbol.0);
        }
        for &mode in modes {
            if let Some(declaration) = self.modes.get_mut(mode.0) {
                declaration.active.insert(symbol.0);
            }
        }
        self
    }

    /// Copies the current active terminal set from one mode to another.
    pub fn copy_lexer_mode(&mut self, from: LexerMode, to: LexerMode) -> &mut Self {
        self.mode_configured = true;
        if from.0 < self.modes.len() && to.0 < self.modes.len() {
            let active = self.modes[from.0].active.clone();
            self.modes[to.0].active = active;
        } else {
            self.invalid_mode_config = true;
        }
        self
    }

    /// Sets the action applied after this token is accepted in the given mode.
    pub fn mode_action(
        &mut self,
        mode: LexerMode,
        symbol: Symbol,
        action: ModeAction,
    ) -> &mut Self {
        self.mode_configured = true;
        self.mode_actions.push((mode, symbol, action));
        self
    }

    /// Captures this token's source span for use as a dynamic closing delimiter.
    /// Flags use the ABI `CAPTURE_*` constants.
    pub fn capture_delimiter(
        &mut self,
        mode: LexerMode,
        token: Symbol,
        body_mode: LexerMode,
        end_token: Symbol,
        flags: u32,
    ) -> &mut Self {
        self.mode_configured = true;
        self.delimiter_captures
            .push((mode, token, body_mode, end_token, flags));
        self
    }

    /// An empty RHS declares an epsilon production.
    pub fn production(&mut self, lhs: Symbol, rhs: impl IntoIterator<Item = Symbol>) -> &mut Self {
        self.rules.push(Rule {
            lhs,
            rhs: rhs.into_iter().collect(),
        });
        self
    }

    /// Adds a production and returns its stable handle for ambiguity annotations.
    pub fn production_id(
        &mut self,
        lhs: Symbol,
        rhs: impl IntoIterator<Item = Symbol>,
    ) -> ProductionId {
        let id = ProductionId(self.rules.len());
        self.rules.push(Rule {
            lhs,
            rhs: rhs.into_iter().collect(),
        });
        id
    }

    /// Allows a conflict between two productions on one lookahead terminal.
    /// All other conflicts remain compile errors.
    pub fn allow_conflict(
        &mut self,
        first: ProductionId,
        second: ProductionId,
        lookahead: Symbol,
    ) -> &mut Self {
        self.ambiguity_annotations.push((first, second, lookahead));
        self
    }

    /// Commits a shift instead of retrying the specified reduction.
    /// Every production that directly owns the shift must opt in.
    pub fn commit_shift(
        &mut self,
        reduction: ProductionId,
        shift: ProductionId,
        lookahead: Symbol,
    ) -> &mut Self {
        self.shift_commitments.push((reduction, shift, lookahead));
        self
    }

    /// Allows a shorter terminal when the parser has no action for the raw terminal.
    /// Both terminals must have no lexer, layout, or name-classification effects.
    pub fn prefix_alternative(
        &mut self,
        raw: Symbol,
        replacement: Symbol,
        prefix_bytes: u32,
    ) -> &mut Self {
        self.prefix_alternatives
            .push((raw, replacement, prefix_bytes));
        self
    }

    /// Marks a raw identifier token for runtime name classification.
    pub fn classify_names(&mut self, raw: Symbol) -> &mut Self {
        self.name_classifiers.push(raw);
        self
    }

    /// Binds a child node of every production with `lhs` to `target`.
    pub fn bind_name(&mut self, lhs: Symbol, child_index: usize, target: Symbol) -> &mut Self {
        self.name_bindings.push((lhs, child_index, target));
        self
    }

    /// Pops `count` scopes after each reduction of `lhs`.
    pub fn pop_scope_on_reduce(&mut self, lhs: Symbol, count: u16) -> &mut Self {
        self.scope_pops.push((lhs, count));
        self
    }

    /// Applies a packed scope event to direct shifts in productions of `lhs`.
    pub fn scope_on_shift(
        &mut self,
        lhs: Symbol,
        terminal: Symbol,
        pop: u16,
        push: u16,
    ) -> &mut Self {
        self.scope_shifts.push((lhs, terminal, pop, push));
        self
    }

    pub fn start(&mut self, start: Symbol) -> &mut Self {
        self.start = Some(start);
        self
    }

    /// Set ABI flags for a declared symbol. Compilation validates their use.
    pub fn set_symbol_flags(&mut self, symbol: Symbol, flags: u32) -> &mut Self {
        if let Some(decl) = self.declarations.get_mut(symbol.0) {
            decl.flags = flags;
        } else {
            self.invalid_mode_config = true;
        }
        self
    }

    pub fn compile(self) -> Result<OwnedGrammar, CompileError> {
        let invalid = |message: String| CompileError::InvalidGrammar(message);
        if self.invalid_mode_config {
            return Err(invalid("mode configuration uses an invalid handle".into()));
        }
        if self.modes.len() == 1 && self.mode_configured {
            return Err(invalid(
                "lexer mode configuration requires a declared non-default mode".into(),
            ));
        }
        check_limit(
            self.declarations.len(),
            self.limits.max_symbols.min(u32::MAX as usize - 1),
            "symbols",
        )?;
        check_limit(
            self.rules.len(),
            self.limits.max_productions.min(i32::MAX as usize - 1),
            "productions",
        )?;
        if self.modes.len() > ironoak_abi::MAX_LEXER_MODES as usize {
            return Err(invalid("too many lexer modes".into()));
        }
        let mode_names: BTreeSet<_> = self.modes.iter().map(|mode| &mode.name).collect();
        if mode_names.len() != self.modes.len()
            || self.modes.iter().any(|mode| mode.name.is_empty())
        {
            return Err(invalid("empty or duplicate lexer mode name".into()));
        }
        if self.modes.iter().any(|mode| {
            mode.active.iter().any(|&index| {
                !self
                    .declarations
                    .get(index)
                    .is_some_and(|d| matches!(&d.kind, Kind::Terminal(_)))
            })
        }) {
            return Err(invalid(
                "lexer mode contains an undeclared or nonterminal symbol".into(),
            ));
        }
        let mut names_seen = BTreeSet::new();
        for declaration in &self.declarations {
            if declaration.name.is_empty() || !names_seen.insert(&declaration.name) {
                return Err(invalid(format!(
                    "empty or duplicate symbol name {:?}",
                    declaration.name
                )));
            }
        }
        let mut layout = [0; 3];
        for (index, declaration) in self.declarations.iter().enumerate() {
            let flags = declaration.flags;
            let special = flags & !(ironoak_abi::SYMBOL_NAMED | ironoak_abi::SYMBOL_SKIP);
            let is_non_terminal_or_reserved =
                index < 2 || !matches!(declaration.kind, Kind::Terminal(_));
            if flags & !ironoak_abi::SYMBOL_FLAGS != 0
                || ((special != 0 || flags & ironoak_abi::SYMBOL_SKIP != 0)
                    && is_non_terminal_or_reserved)
                || (special != 0 && flags & ironoak_abi::SYMBOL_SKIP != 0)
                || special.count_ones() > 1
            {
                return Err(invalid(format!(
                    "invalid flags for symbol {:?}",
                    declaration.name
                )));
            }
            for (slot, flag) in layout.iter_mut().zip([
                ironoak_abi::SYMBOL_NEWLINE,
                ironoak_abi::SYMBOL_INDENT,
                ironoak_abi::SYMBOL_DEDENT,
            ]) {
                *slot += usize::from(flags & flag != 0);
            }
        }
        if layout != [0, 0, 0] && layout != [1, 1, 1] {
            return Err(invalid(
                "layout requires exactly one NEWLINE, INDENT, and DEDENT token".into(),
            ));
        }
        let is_nonterminal = |symbol: Symbol| {
            self.declarations
                .get(symbol.0)
                .is_some_and(|d| matches!(&d.kind, Kind::Nonterminal))
        };
        let start = self
            .start
            .ok_or_else(|| invalid("no start symbol was registered".into()))?;
        if !is_nonterminal(start) {
            return Err(invalid(
                "the start symbol must be a declared nonterminal".into(),
            ));
        }
        let mut has_rule = vec![false; self.declarations.len()];
        for (index, rule) in self.rules.iter().enumerate() {
            if !is_nonterminal(rule.lhs) {
                return Err(invalid(format!(
                    "production {index} has an undeclared or terminal LHS"
                )));
            }
            has_rule[rule.lhs.0] = true;
            for &symbol in &rule.rhs {
                let declaration = self.declarations.get(symbol.0).ok_or_else(|| {
                    invalid(format!("production {index} uses an undeclared symbol"))
                })?;
                if symbol == Symbol::EOF || declaration.flags & ironoak_abi::SYMBOL_SKIP != 0 {
                    return Err(invalid(format!(
                        "production {index} uses EOF or skip token {:?}",
                        declaration.name
                    )));
                }
            }
        }
        for (index, declaration) in self.declarations.iter().enumerate() {
            if matches!(&declaration.kind, Kind::Nonterminal) && !has_rule[index] {
                return Err(invalid(format!(
                    "nonterminal {:?} has no productions",
                    declaration.name
                )));
            }
        }

        let mut order: Vec<usize> = (0..self.declarations.len())
            .filter(|&i| !matches!(&self.declarations[i].kind, Kind::Nonterminal))
            .collect();
        let terminal_count = order.len();
        order.extend(
            (0..self.declarations.len())
                .filter(|&i| matches!(&self.declarations[i].kind, Kind::Nonterminal)),
        );
        let mut symbol_ids = vec![0u32; order.len()];
        for (id, &index) in order.iter().enumerate() {
            symbol_ids[index] = id as u32;
        }
        let tokens: Vec<_> = order[..terminal_count]
            .iter()
            .filter_map(|&index| {
                let declaration = &self.declarations[index];
                match &declaration.kind {
                    Kind::Terminal(pattern) => {
                        Some((symbol_ids[index], declaration.name.as_str(), pattern))
                    }
                    _ => None,
                }
            })
            .collect();
        let mut mode_actions = self.mode_actions.clone();
        for &(mode, token, body_mode, end_token, flags) in &self.delimiter_captures {
            let Some(token_decl) = self.declarations.get(token.0) else {
                return Err(invalid("delimiter capture uses an undeclared token".into()));
            };
            let Some(end_decl) = self.declarations.get(end_token.0) else {
                return Err(invalid("delimiter close uses an undeclared token".into()));
            };
            if mode.0 >= self.modes.len()
                || body_mode.0 >= self.modes.len()
                || token.0 < 2
                || !matches!(&token_decl.kind, Kind::Terminal(_))
                || end_token.0 < 2
                || !matches!(&end_decl.kind, Kind::Terminal(_))
                || end_decl.flags & ironoak_abi::SYMBOL_SKIP != 0
                || symbol_ids[end_token.0] > u16::MAX as u32
                || flags
                    & !(ironoak_abi::CAPTURE_TRIM_PAIR
                        | ironoak_abi::CAPTURE_STRIP_TABS
                        | ironoak_abi::CAPTURE_IDENTIFIER_BOUNDARY
                        | ironoak_abi::CAPTURE_VALIDATE_INDENT
                        | ironoak_abi::CAPTURE_STRIP_WHITESPACE)
                    != 0
            {
                return Err(invalid("invalid delimiter capture configuration".into()));
            }
            mode_actions.push((
                mode,
                token,
                ModeAction {
                    operation: ironoak_abi::MODE_CAPTURE,
                    target: body_mode.0 as u32 | (symbol_ids[end_token.0] << 8) | flags,
                },
            ));
        }
        for &(mode, symbol, action) in &mode_actions {
            let Some(declaration) = self.declarations.get(symbol.0) else {
                return Err(invalid("mode action uses an undeclared token".into()));
            };
            let Kind::Terminal(pattern) = &declaration.kind else {
                return Err(invalid("mode action requires a terminal".into()));
            };
            let operation = action.operation & ironoak_abi::MODE_OPERATION_MASK;
            let prefix = (action.operation >> ironoak_abi::MODE_PREFIX_SHIFT) as usize;
            let min_len = pattern.minimum_len(self.limits.max_regex_depth)?;
            if mode.0 >= self.modes.len()
                || symbol.0 < 2
                || prefix > min_len.unwrap_or(usize::MAX)
                || operation > ironoak_abi::MODE_BEGIN
                || (matches!(operation, ironoak_abi::MODE_PUSH | ironoak_abi::MODE_SWITCH)
                    && action.target >= self.modes.len() as u32)
                || (operation == ironoak_abi::MODE_ENTER
                    && ((action.target & 0xffff) >= self.modes.len() as u32
                        || (action.target >> 16) >= self.modes.len() as u32))
                || (operation == ironoak_abi::MODE_BEGIN && action.target > self.modes.len() as u32)
                || (operation == ironoak_abi::MODE_CAPTURE
                    && ((action.target & 0xe000_0000) != 0
                        || (action.target & 0xff) >= self.modes.len() as u32
                        || ((action.target >> 8) & 0xffff) < 2
                        || ((action.target >> 8) & 0xffff) as usize >= terminal_count
                        || self.declarations[order[((action.target >> 8) & 0xffff) as usize]]
                            .flags
                            & ironoak_abi::SYMBOL_SKIP
                            != 0))
                || (!matches!(
                    operation,
                    ironoak_abi::MODE_PUSH
                        | ironoak_abi::MODE_SWITCH
                        | ironoak_abi::MODE_ENTER
                        | ironoak_abi::MODE_CAPTURE
                        | ironoak_abi::MODE_BEGIN
                ) && action.target != 0)
            {
                return Err(invalid("invalid lexer mode action".into()));
            }
        }
        let (lexer, mode_starts) = if self.modes.len() == 1 {
            (lexer::compile(&tokens, &self.limits)?, Vec::new())
        } else {
            compile_mode_lexers(&self.modes, &self.declarations, &symbol_ids, &self.limits)?
        };
        let mode_actions = if self.modes.len() == 1 {
            None
        } else {
            let entries = check_table(self.modes.len(), terminal_count, &self.limits)?;
            let mut actions = vec![ModeAction::default(); entries];
            for &(mode, symbol, action) in &mode_actions {
                actions[mode.0 * terminal_count + symbol_ids[symbol.0] as usize] = action;
            }
            Some(actions.into_boxed_slice())
        };
        let rules: Vec<_> = self
            .rules
            .iter()
            .map(|rule| parser::Rule {
                lhs: symbol_ids[rule.lhs.0],
                rhs: rule.rhs.iter().map(|s| symbol_ids[s.0]).collect(),
            })
            .collect();
        let prefix_enabled = !self.prefix_alternatives.is_empty();
        let context_enabled = prefix_enabled
            || !self.name_classifiers.is_empty()
            || !self.name_bindings.is_empty()
            || !self.scope_pops.is_empty()
            || !self.scope_shifts.is_empty()
            || !self.ambiguity_annotations.is_empty();
        let mut classifiers = Vec::new();
        for raw in &self.name_classifiers {
            let Some(decl) = self.declarations.get(raw.0) else {
                return Err(invalid("name classifier uses an undeclared token".into()));
            };
            if raw.0 < 2
                || !matches!(&decl.kind, Kind::Terminal(_))
                || decl.flags & ironoak_abi::SYMBOL_SKIP != 0
            {
                return Err(invalid(
                    "name classifier must be a non-skip terminal".into(),
                ));
            }
            classifiers.push(symbol_ids[raw.0]);
        }
        classifiers.sort_unstable();
        classifiers.dedup();
        let mut ambiguity_annotations = Vec::with_capacity(self.ambiguity_annotations.len());
        let mut ambiguity_seen = BTreeSet::new();
        for &(first, second, lookahead) in &self.ambiguity_annotations {
            let Some(first_rule) = self.rules.get(first.0) else {
                return Err(invalid(
                    "ambiguity annotation uses an unknown production".into(),
                ));
            };
            let Some(second_rule) = self.rules.get(second.0) else {
                return Err(invalid(
                    "ambiguity annotation uses an unknown production".into(),
                ));
            };
            let Some(token) = self.declarations.get(lookahead.0) else {
                return Err(invalid("ambiguity lookahead is undeclared".into()));
            };
            if first == second
                || (lookahead != Symbol::EOF
                    && (!matches!(&token.kind, Kind::Terminal(_))
                        || token.flags & ironoak_abi::SYMBOL_SKIP != 0))
                || !ambiguity_seen.insert((first.0, second.0, lookahead.0))
            {
                return Err(invalid("invalid or duplicate ambiguity annotation".into()));
            }
            let _ = (first_rule, second_rule);
            ambiguity_annotations.push((first.0, second.0, symbol_ids[lookahead.0]));
        }
        let mut shift_commitments = Vec::with_capacity(self.shift_commitments.len());
        let mut commitment_seen = BTreeSet::new();
        let mut shift_rhs_sets: HashMap<usize, HashSet<Symbol>> = HashMap::new();
        for &(reduction, shift, lookahead) in &self.shift_commitments {
            let Some(shift_rule) = self.rules.get(shift.0) else {
                return Err(invalid(
                    "shift commitment uses an unknown production".into(),
                ));
            };
            let Some(token) = self.declarations.get(lookahead.0) else {
                return Err(invalid("shift commitment lookahead is undeclared".into()));
            };
            let rhs_has_lookahead = shift_rhs_sets
                .entry(shift.0)
                .or_insert_with(|| shift_rule.rhs.iter().copied().collect())
                .contains(&lookahead);
            if self.rules.get(reduction.0).is_none()
                || !matches!(&token.kind, Kind::Terminal(_))
                || token.flags & ironoak_abi::SYMBOL_SKIP != 0
                || !rhs_has_lookahead
                || !commitment_seen.insert((reduction.0, shift.0, lookahead.0))
            {
                return Err(invalid("invalid or duplicate shift commitment".into()));
            }
            shift_commitments.push((reduction.0, shift.0, symbol_ids[lookahead.0]));
        }
        let rules_by_lhs = if !self.name_bindings.is_empty()
            || !self.scope_pops.is_empty()
            || !self.scope_shifts.is_empty()
        {
            let mut index = vec![Vec::new(); self.declarations.len()];
            for (rule_idx, rule) in self.rules.iter().enumerate() {
                index[rule.lhs.0].push(rule_idx);
            }
            index
        } else {
            Vec::new()
        };
        let mut reductions = vec![ReductionAction::default(); rules.len()];
        let mut bound_lhs = BTreeSet::new();
        for &(lhs, child_index, target) in &self.name_bindings {
            if !is_nonterminal(lhs) || !bound_lhs.insert(lhs.0) {
                return Err(invalid("invalid or duplicate name binding LHS".into()));
            }
            let Some(decl) = self.declarations.get(target.0) else {
                return Err(invalid("name binding target is undeclared".into()));
            };
            if target.0 < 2
                || !matches!(&decl.kind, Kind::Terminal(_))
                || decl.flags & ironoak_abi::SYMBOL_SKIP != 0
            {
                return Err(invalid(
                    "name binding target must be a non-skip terminal".into(),
                ));
            }
            let indices = &rules_by_lhs[lhs.0];
            if indices.is_empty() {
                return Err(invalid("name binding LHS has no production".into()));
            }
            for &index in indices {
                if child_index >= self.rules[index].rhs.len() {
                    return Err(invalid(format!(
                        "name binding child index is out of range for production {index}"
                    )));
                }
                reductions[index] = ReductionAction {
                    operation: ironoak_abi::REDUCE_BIND,
                    child_index: child_index as u32,
                    symbol: symbol_ids[target.0],
                    count: 0,
                };
            }
        }
        let mut popped_lhs = BTreeSet::new();
        for &(lhs, count) in &self.scope_pops {
            if !is_nonterminal(lhs) || count == 0 || !popped_lhs.insert(lhs.0) {
                return Err(invalid("invalid or duplicate scope pop annotation".into()));
            }
            let indices = &rules_by_lhs[lhs.0];
            if indices.is_empty() {
                return Err(invalid("scope pop LHS has no production".into()));
            }
            for &index in indices {
                if reductions[index].operation != ironoak_abi::REDUCE_NONE {
                    return Err(invalid(
                        "production has incompatible reduction annotations".into(),
                    ));
                }
                reductions[index] = ReductionAction {
                    operation: ironoak_abi::REDUCE_POP,
                    child_index: 0,
                    symbol: 0,
                    count: count as u32,
                };
            }
        }
        check_limit(classifiers.len(), u32::MAX as usize, "name classifiers")?;
        let mut scope_events = Vec::new();
        let mut seen_scope = BTreeSet::new();
        let mut lhs_rhs_terminals: HashMap<usize, HashSet<Symbol>> = HashMap::new();
        for &(lhs, terminal, pop, push) in &self.scope_shifts {
            let Some(decl) = self.declarations.get(terminal.0) else {
                return Err(invalid("scope shift terminal is undeclared".into()));
            };
            let lhs_has_terminal = if is_nonterminal(lhs) {
                lhs_rhs_terminals
                    .entry(lhs.0)
                    .or_insert_with(|| {
                        let mut set = HashSet::new();
                        for &rule_idx in &rules_by_lhs[lhs.0] {
                            set.extend(self.rules[rule_idx].rhs.iter().copied());
                        }
                        set
                    })
                    .contains(&terminal)
            } else {
                false
            };
            if !is_nonterminal(lhs)
                || !matches!(&decl.kind, Kind::Terminal(_))
                || decl.flags & ironoak_abi::SYMBOL_SKIP != 0
                || !seen_scope.insert((lhs.0, terminal.0))
                || !lhs_has_terminal
            {
                return Err(invalid(
                    "invalid or duplicate scope shift annotation".into(),
                ));
            }
            scope_events.push((symbol_ids[lhs.0], symbol_ids[terminal.0], pop, push));
        }
        let names: Vec<_> = order
            .iter()
            .map(|&i| self.declarations[i].name.as_str())
            .collect();
        let mut name_terminals = classifiers.clone();
        name_terminals.extend(reductions.iter().filter_map(|action| {
            (action.operation == ironoak_abi::REDUCE_BIND).then_some(action.symbol)
        }));
        name_terminals.sort_unstable();
        name_terminals.dedup();
        let symbol_flags: Box<[_]> = order.iter().map(|&i| self.declarations[i].flags).collect();
        let prefix_alternatives = if prefix_enabled {
            let mut alternatives = vec![PrefixAlternative::default(); terminal_count];
            let mut seen = BTreeSet::new();
            for &(raw, replacement, prefix_bytes) in &self.prefix_alternatives {
                let Some(Declaration {
                    kind: Kind::Terminal(pattern),
                    ..
                }) = self.declarations.get(raw.0)
                else {
                    return Err(invalid("prefix raw symbol must be a terminal".into()));
                };
                let min_len = pattern.minimum_len(self.limits.max_regex_depth)?;
                if !self
                    .declarations
                    .get(replacement.0)
                    .is_some_and(|decl| matches!(&decl.kind, Kind::Terminal(_)))
                    || !seen.insert(raw)
                    || prefix_bytes == 0
                    || min_len.is_none_or(|minimum| prefix_bytes as usize >= minimum)
                {
                    return Err(invalid("invalid or duplicate prefix alternative".into()));
                }
                alternatives[symbol_ids[raw.0] as usize] = PrefixAlternative {
                    symbol: symbol_ids[replacement.0],
                    prefix_bytes,
                };
            }
            validate_prefix_alternatives(
                &alternatives,
                &symbol_flags,
                &classifiers,
                &reductions,
                mode_actions.as_deref(),
            )?;
            Some(alternatives.into_boxed_slice())
        } else {
            None
        };
        let parser = parser::compile(
            &rules,
            symbol_ids[start.0],
            terminal_count,
            &names,
            parser::NameMetadata {
                scope_events: &scope_events,
                name_terminals: &name_terminals,
            },
            &ambiguity_annotations,
            &shift_commitments,
            self.merge_compatible_states,
            &self.limits,
        )?;
        if !ambiguity_annotations.is_empty() && !parser.had_conflicts {
            return Err(invalid(
                "ambiguity annotations did not authorize a conflict".into(),
            ));
        }

        let mut scope_actions = parser.scope_actions;
        if context_enabled && scope_actions.is_empty() {
            scope_actions.resize(
                check_table(parser.state_count as usize, terminal_count, &self.limits)?,
                0,
            );
        }
        let productions: Box<[_]> = rules
            .iter()
            .map(|r| Production {
                lhs: r.lhs,
                rhs_len: r.rhs.len() as u32,
            })
            .collect();
        let name_storage: Box<[Box<str>]> =
            names.iter().map(|name| Box::<str>::from(*name)).collect();
        let ambiguity_enabled = prefix_enabled || !parser.conflicts.is_empty();
        let abi_version = if prefix_enabled {
            ironoak_abi::PREFIX_ABI_VERSION
        } else if !parser.conflicts.is_empty() {
            ironoak_abi::AMBIGUITY_ABI_VERSION
        } else if context_enabled {
            ironoak_abi::CONTEXT_ABI_VERSION
        } else if self.modes.len() == 1 {
            ironoak_abi::ABI_VERSION
        } else {
            ironoak_abi::MODE_ABI_VERSION
        };
        let mode_starts = (!mode_starts.is_empty()).then(|| mode_starts.into_boxed_slice());

        let has_context_actions = context_enabled
            && (reductions
                .iter()
                .any(|action| action.operation != ironoak_abi::REDUCE_NONE)
                || scope_actions.iter().any(|&action| action != 0));

        Ok(OwnedGrammar::assemble(GrammarParts {
            abi_version,
            symbol_count: order.len() as u32,
            terminal_count: terminal_count as u32,
            nonterminal_count: (order.len() - terminal_count) as u32,
            state_count: parser.state_count,
            start_symbol: symbol_ids[start.0],
            mode_count: self.modes.len() as u32,
            context_enabled,
            ambiguity_enabled,
            symbol_ids: symbol_ids.into_boxed_slice(),
            lex_transitions: lexer.transitions.into_boxed_slice(),
            lex_accepts: lexer.accepts.into_boxed_slice(),
            parse_actions: parser.actions.into_boxed_slice(),
            parse_gotos: parser.gotos.into_boxed_slice(),
            productions,
            symbol_flags,
            name_storage,
            mode_starts,
            mode_actions,
            classifiers: classifiers.into_boxed_slice(),
            reduction_actions: reductions.into_boxed_slice(),
            scope_actions: scope_actions.into_boxed_slice(),
            conflict_lookup: parser.conflict_lookup.into_boxed_slice(),
            conflicts: parser.conflicts.into_boxed_slice(),
            choices: parser.choices.into_boxed_slice(),
            prefix_alternatives,
            has_context_actions,
        }))
    }
}

fn compile_mode_lexers(
    modes: &[ModeDeclaration],
    declarations: &[Declaration],
    symbol_ids: &[u32],
    limits: &Limits,
) -> Result<(lexer::Tables, Vec<u32>), CompileError> {
    let mut transitions = Vec::new();
    let mut accepts = Vec::new();
    let mut starts = Vec::with_capacity(modes.len());
    for mode in modes {
        // `mode.active` is a BTreeSet of declaration indices, and `order[..terminal_count]`
        // is strictly ascending by declaration index, so direct iteration preserves order.
        let tokens: Vec<_> = mode
            .active
            .iter()
            .filter_map(|&index| match &declarations[index].kind {
                Kind::Terminal(pattern) => Some((
                    symbol_ids[index],
                    declarations[index].name.as_str(),
                    pattern,
                )),
                _ => None,
            })
            .collect();
        let tables = lexer::compile(&tokens, limits)?;
        let max_dfa_states = limits.max_dfa_states.min(MAX_DFA_STATES);
        let offset = u32::try_from(accepts.len()).map_err(|_| CompileError::LimitExceeded {
            resource: "DFA states",
            limit: max_dfa_states,
        })?;
        let next_states =
            accepts
                .len()
                .checked_add(tables.accepts.len())
                .ok_or(CompileError::LimitExceeded {
                    resource: "DFA states",
                    limit: max_dfa_states,
                })?;
        check_limit(
            next_states,
            max_dfa_states.min(u32::MAX as usize),
            "DFA states",
        )?;
        check_table(next_states, 256, limits)?;
        starts.push(offset);
        transitions.reserve(tables.transitions.len());
        for transition in tables.transitions {
            transitions.push(if transition == ironoak_abi::NONE {
                transition
            } else {
                transition
                    .checked_add(offset)
                    .ok_or(CompileError::LimitExceeded {
                        resource: "DFA states",
                        limit: max_dfa_states,
                    })?
            });
        }
        accepts.extend(tables.accepts);
    }
    Ok((
        lexer::Tables {
            transitions,
            accepts,
        },
        starts,
    ))
}
