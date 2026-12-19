use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::types::{CompileError, Limits, MAX_LR_ITEMS, MAX_LR_STATES, check_limit, check_table};

pub(crate) struct Rule {
    pub lhs: u32,
    pub rhs: Vec<u32>,
}

pub(crate) struct Tables {
    pub actions: Vec<i32>,
    pub gotos: Vec<u32>,
    pub scope_actions: Vec<u32>,
    pub conflict_lookup: Vec<u32>,
    pub conflicts: Vec<ironoak_abi::ConflictCell>,
    pub choices: Vec<i32>,
    pub state_count: u32,
    pub had_conflicts: bool,
}

pub(crate) struct NameMetadata<'a> {
    pub scope_events: &'a [(u32, u32, u16, u16)],
    pub name_terminals: &'a [u32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Item {
    rule: usize,
    dot: usize,
    lookahead: u32,
}

struct DotMeta {
    target_nt: usize,
    tail_first: Vec<u64>,
    nullable_tail: bool,
}

struct Context<'a> {
    rules: &'a [Rule],
    by_lhs: Vec<Vec<usize>>,
    nt_rule_bits: Vec<Vec<u64>>,
    dot_meta: Vec<Vec<Option<DotMeta>>>,
    initial_nt_adds: Vec<Vec<(usize, Vec<u64>)>>,
    nullable_nt_edges: Vec<Vec<usize>>,
    terminal_count: usize,
    words: usize,
    limits: &'a Limits,
}

struct ClosureScratch {
    nt_lookaheads: Vec<u64>,
    nt_active: Vec<bool>,
    nt_initialized: Vec<bool>,
    active_nts: Vec<usize>,
    active_rules: Vec<u64>,
    queue: VecDeque<usize>,
}

impl ClosureScratch {
    fn new(nt_count: usize, words: usize, rule_words: usize) -> Self {
        Self {
            nt_lookaheads: vec![0u64; nt_count * words],
            nt_active: vec![false; nt_count],
            nt_initialized: vec![false; nt_count],
            active_nts: Vec::with_capacity(nt_count),
            active_rules: vec![0u64; rule_words],
            queue: VecDeque::with_capacity(nt_count),
        }
    }
}

impl Context<'_> {
    fn closure(
        &self,
        seeds: &[Item],
        scratch: &mut ClosureScratch,
    ) -> Result<Vec<Item>, CompileError> {
        let has_nt_seed = seeds.iter().any(|item| {
            self.dot_meta
                .get(item.rule)
                .and_then(|row| row.get(item.dot))
                .is_some_and(Option::is_some)
        });
        let max_lr_items = self.limits.max_lr_items.min(MAX_LR_ITEMS);
        if !has_nt_seed {
            check_limit(seeds.len(), max_lr_items, "LR items")?;
            return Ok(seeds.to_vec());
        }

        scratch.active_nts.clear();
        scratch.queue.clear();

        for &item in seeds {
            if let Some(Some(meta)) = self
                .dot_meta
                .get(item.rule)
                .and_then(|row| row.get(item.dot))
            {
                let dst = &mut scratch.nt_lookaheads
                    [meta.target_nt * self.words..(meta.target_nt + 1) * self.words];
                let mut added = false;
                for (d, &s) in dst.iter_mut().zip(&meta.tail_first) {
                    let prev = *d;
                    *d |= s;
                    added |= *d != prev;
                }
                if meta.nullable_tail {
                    let la = item.lookahead as usize;
                    let mask = 1u64 << (la % 64);
                    let prev = dst[la / 64];
                    dst[la / 64] |= mask;
                    added |= dst[la / 64] != prev;
                }
                if added && !scratch.nt_active[meta.target_nt] {
                    scratch.nt_active[meta.target_nt] = true;
                    scratch.queue.push_back(meta.target_nt);
                }
            }
        }

        while let Some(nt) = scratch.queue.pop_front() {
            scratch.nt_active[nt] = false;
            if !scratch.nt_initialized[nt] {
                scratch.nt_initialized[nt] = true;
                scratch.active_nts.push(nt);
                for (target_nt, tail_first) in &self.initial_nt_adds[nt] {
                    let dst = &mut scratch.nt_lookaheads
                        [*target_nt * self.words..(*target_nt + 1) * self.words];
                    let mut changed = false;
                    for (d, &s) in dst.iter_mut().zip(tail_first) {
                        let prev = *d;
                        *d |= s;
                        changed |= *d != prev;
                    }
                    if changed && !scratch.nt_active[*target_nt] {
                        scratch.nt_active[*target_nt] = true;
                        scratch.queue.push_back(*target_nt);
                    }
                }
            }
            for &target_nt in &self.nullable_nt_edges[nt] {
                if target_nt == nt {
                    continue;
                }
                let mut changed = false;
                for w in 0..self.words {
                    let src_word = scratch.nt_lookaheads[nt * self.words + w];
                    let dst_word = &mut scratch.nt_lookaheads[target_nt * self.words + w];
                    let prev = *dst_word;
                    *dst_word |= src_word;
                    changed |= *dst_word != prev;
                }
                if changed && !scratch.nt_active[target_nt] {
                    scratch.nt_active[target_nt] = true;
                    scratch.queue.push_back(target_nt);
                }
            }
        }

        let mut total_items = seeds.len();
        scratch.active_rules.fill(0);
        let mut limit_err = None;
        for &nt in &scratch.active_nts {
            let pop: usize = scratch.nt_lookaheads[nt * self.words..(nt + 1) * self.words]
                .iter()
                .map(|w| w.count_ones() as usize)
                .sum();
            if pop > 0 {
                for (dst, &src) in scratch.active_rules.iter_mut().zip(&self.nt_rule_bits[nt]) {
                    *dst |= src;
                }
                match pop
                    .checked_mul(self.by_lhs[self.terminal_count + nt].len())
                    .and_then(|c| total_items.checked_add(c))
                {
                    Some(next_total) => total_items = next_total,
                    None => {
                        limit_err = Some(CompileError::LimitExceeded {
                            resource: "LR items",
                            limit: max_lr_items,
                        });
                        break;
                    }
                }
            }
        }
        if limit_err.is_none()
            && let Err(e) = check_limit(total_items, max_lr_items, "LR items")
        {
            limit_err = Some(e);
        }
        if let Some(err) = limit_err {
            for &nt in &scratch.active_nts {
                scratch.nt_lookaheads[nt * self.words..(nt + 1) * self.words].fill(0);
                scratch.nt_initialized[nt] = false;
            }
            return Err(err);
        }

        let mut result = Vec::with_capacity(total_items);
        let mut seed_idx = 0;
        for (rw_idx, &rword) in scratch.active_rules.iter().enumerate() {
            let mut rbits = rword;
            while rbits != 0 {
                let rbit = rbits.trailing_zeros() as usize;
                let rule_idx = rw_idx * 64 + rbit;
                while seed_idx < seeds.len() && seeds[seed_idx].rule < rule_idx {
                    result.push(seeds[seed_idx]);
                    seed_idx += 1;
                }
                let lhs = self.rules[rule_idx].lhs as usize;
                let nt = lhs - self.terminal_count;
                let slice = &scratch.nt_lookaheads[nt * self.words..(nt + 1) * self.words];
                for (w_idx, &word) in slice.iter().enumerate() {
                    let mut bits = word;
                    while bits != 0 {
                        let bit = bits.trailing_zeros() as usize;
                        let la = (w_idx * 64 + bit) as u32;
                        let gen_item = Item {
                            rule: rule_idx,
                            dot: 0,
                            lookahead: la,
                        };
                        while seed_idx < seeds.len() && seeds[seed_idx] < gen_item {
                            result.push(seeds[seed_idx]);
                            seed_idx += 1;
                        }
                        if seed_idx < seeds.len() && seeds[seed_idx] == gen_item {
                            seed_idx += 1;
                        }
                        result.push(gen_item);
                        bits &= bits - 1;
                    }
                }
                while seed_idx < seeds.len() && seeds[seed_idx].rule == rule_idx {
                    result.push(seeds[seed_idx]);
                    seed_idx += 1;
                }
                rbits &= rbits - 1;
            }
        }
        while seed_idx < seeds.len() {
            result.push(seeds[seed_idx]);
            seed_idx += 1;
        }
        // Reset only the touched nonterminals in O(|active_nts| * words).
        for &nt in &scratch.active_nts {
            scratch.nt_lookaheads[nt * self.words..(nt + 1) * self.words].fill(0);
            scratch.nt_initialized[nt] = false;
        }
        Ok(result)
    }
}

fn compatible_union(left: &[Item], right: &[Item], differences: &mut [u8]) -> Option<Vec<Item>> {
    differences.fill(0);
    let mut merged = Vec::with_capacity(left.len().max(right.len()));
    let (mut l, mut r) = (0, 0);
    loop {
        let (item, difference) = match (left.get(l), right.get(r)) {
            (Some(a), Some(b)) if a == b => {
                l += 1;
                r += 1;
                (*a, 0)
            }
            (Some(a), Some(b)) if a < b => {
                l += 1;
                (*a, 1)
            }
            (Some(_), Some(b)) | (None, Some(b)) => {
                r += 1;
                (*b, 2)
            }
            (Some(a), None) => {
                l += 1;
                (*a, 1)
            }
            (None, None) => break,
        };
        // Do not combine incomparable core-item sets for any lookahead.
        let mask = &mut differences[item.lookahead as usize];
        *mask |= difference;
        if *mask == 3 {
            return None;
        }
        merged.push(item);
    }
    Some(merged)
}

/// Builds LR(1) tables with optional compatible-core merging and explicit conflicts.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compile(
    source_rules: &[Rule],
    start: u32,
    terminal_count: usize,
    names: &[&str],
    metadata: NameMetadata<'_>,
    ambiguities: &[(usize, usize, u32)],
    shift_commitments: &[(usize, usize, u32)],
    merge_compatible_states: bool,
    limits: &Limits,
) -> Result<Tables, CompileError> {
    let NameMetadata {
        scope_events,
        name_terminals,
    } = metadata;
    for rule in source_rules {
        check_limit(rule.rhs.len(), u32::MAX as usize, "production RHS length")?;
    }
    let symbol_count = names.len();
    let nonterminal_count = symbol_count - terminal_count;
    let nt_count = nonterminal_count + 1;
    let words = terminal_count.div_ceil(64).max(1);
    let augmented = source_rules.len();
    let mut rules: Vec<_> = source_rules
        .iter()
        .map(|r| Rule {
            lhs: r.lhs,
            rhs: r.rhs.clone(),
        })
        .collect();
    rules.push(Rule {
        lhs: symbol_count as u32,
        rhs: vec![start],
    });
    let mut by_lhs = vec![Vec::new(); symbol_count + 1];
    for (index, rule) in rules.iter().enumerate() {
        by_lhs[rule.lhs as usize].push(index);
    }
    let rule_words = rules.len().div_ceil(64).max(1);
    let mut nt_rule_bits = vec![vec![0u64; rule_words]; nt_count];
    for nt in 0..nt_count {
        for &rule_idx in &by_lhs[terminal_count + nt] {
            nt_rule_bits[nt][rule_idx / 64] |= 1u64 << (rule_idx % 64);
        }
    }
    let mut nullable = vec![false; symbol_count + 1];
    let mut first = vec![vec![0u64; words]; symbol_count + 1];
    for (terminal, set) in first[..terminal_count].iter_mut().enumerate() {
        set[terminal / 64] |= 1u64 << (terminal % 64);
    }
    let max_first_iters = nt_count
        .saturating_mul(terminal_count.saturating_add(1))
        .max(1);
    let mut first_iters = 0usize;
    loop {
        if first_iters >= max_first_iters {
            return Err(CompileError::InvalidGrammar(
                "FIRST/nullable fixed-point iteration limit exceeded".into(),
            ));
        }
        first_iters += 1;
        let mut changed = false;
        for rule in &rules {
            let lhs = rule.lhs as usize;
            let mut all_nullable = true;
            for &symbol in &rule.rhs {
                let sym = symbol as usize;
                if sym != lhs {
                    let (src_row, dst_row) = if sym < lhs {
                        let (lo, hi) = first.split_at_mut(lhs);
                        (&lo[sym], &mut hi[0])
                    } else {
                        let (lo, hi) = first.split_at_mut(sym);
                        (&hi[0], &mut lo[lhs])
                    };
                    for (dst, &s) in dst_row.iter_mut().zip(src_row.iter()) {
                        let prev = *dst;
                        *dst |= s;
                        changed |= *dst != prev;
                    }
                }
                if !nullable[sym] {
                    all_nullable = false;
                    break;
                }
            }
            if all_nullable && !nullable[lhs] {
                nullable[lhs] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut dot_meta = Vec::with_capacity(rules.len());
    let mut running_first = vec![0u64; words];
    for rule in &rules {
        let rhs_len = rule.rhs.len();
        let mut row: Vec<Option<DotMeta>> = (0..rhs_len).map(|_| None).collect();
        running_first.fill(0);
        let mut running_nullable = true;
        for (dot, &symbol) in rule.rhs.iter().enumerate().rev() {
            let sym = symbol as usize;
            if sym >= terminal_count {
                row[dot] = Some(DotMeta {
                    target_nt: sym - terminal_count,
                    tail_first: running_first.clone(),
                    nullable_tail: running_nullable,
                });
            }
            if nullable[sym] {
                for (d, &s) in running_first.iter_mut().zip(&first[sym]) {
                    *d |= s;
                }
            } else {
                running_first.copy_from_slice(&first[sym]);
                running_nullable = false;
            }
        }
        dot_meta.push(row);
    }

    let mut initial_nt_adds = vec![Vec::<(usize, Vec<u64>)>::new(); nt_count];
    let mut nullable_nt_edges = vec![Vec::<usize>::new(); nt_count];
    let mut seen_nullable = vec![0u32; nt_count];
    let mut nullable_epoch = 0u32;
    for nt in 0..nt_count {
        nullable_epoch = nullable_epoch.wrapping_add(1);
        if nullable_epoch == 0 {
            seen_nullable.fill(0);
            nullable_epoch = 1;
        }
        let mut init_map: BTreeMap<usize, Vec<u64>> = BTreeMap::new();
        for &rule_idx in &by_lhs[terminal_count + nt] {
            if let Some(Some(meta)) = dot_meta[rule_idx].first() {
                if meta.tail_first.iter().any(|&w| w != 0) {
                    let entry = init_map
                        .entry(meta.target_nt)
                        .or_insert_with(|| vec![0u64; words]);
                    for (d, &s) in entry.iter_mut().zip(&meta.tail_first) {
                        *d |= s;
                    }
                }
                if meta.nullable_tail && seen_nullable[meta.target_nt] != nullable_epoch {
                    seen_nullable[meta.target_nt] = nullable_epoch;
                    nullable_nt_edges[nt].push(meta.target_nt);
                }
            }
        }
        initial_nt_adds[nt] = init_map.into_iter().collect();
    }

    let context = Context {
        rules: &rules,
        by_lhs,
        nt_rule_bits,
        dot_meta,
        initial_nt_adds,
        nullable_nt_edges,
        terminal_count,
        words,
        limits,
    };
    let mut closure_scratch = ClosureScratch::new(nt_count, words, rule_words);
    let mut union_scratch = vec![0u8; terminal_count];
    let initial = context.closure(
        &[Item {
            rule: augmented,
            dot: 0,
            lookahead: ironoak_abi::EOF,
        }],
        &mut closure_scratch,
    )?;
    let max_lr_states = limits
        .max_lr_states
        .min(MAX_LR_STATES)
        .min(i32::MAX as usize - 1);
    let max_lr_items = limits.max_lr_items.min(MAX_LR_ITEMS);
    check_limit(1, max_lr_states, "LR states")?;
    check_table(1, symbol_count, limits)?;
    let mut item_count = initial.len();
    let core = |items: &[Item]| {
        let mut result = items
            .iter()
            .map(|item| (item.rule, item.dot))
            .collect::<Vec<_>>();
        result.dedup();
        result
    };
    let mut ids = HashMap::new();
    let mut core_ids = HashMap::new();
    if merge_compatible_states {
        core_ids.insert(core(&initial), vec![0u32]);
    } else {
        ids.insert(initial.clone(), 0u32);
    }
    let mut states = vec![initial];
    let mut transitions = vec![Vec::new()];
    let mut queue = VecDeque::from([0usize]);
    let mut queued = vec![true];
    while let Some(index) = queue.pop_front() {
        queued[index] = false;
        let mut seeds: BTreeMap<u32, Vec<Item>> = BTreeMap::new();
        for &item in &states[index] {
            if let Some(&symbol) = rules[item.rule].rhs.get(item.dot) {
                seeds.entry(symbol).or_default().push(Item {
                    dot: item.dot + 1,
                    ..item
                });
            }
        }
        let mut row = Vec::with_capacity(seeds.len());
        for (symbol, seeds) in seeds {
            let next = context.closure(&seeds, &mut closure_scratch)?;
            let key = merge_compatible_states.then(|| core(&next));
            let merged = key.as_ref().and_then(|key| {
                core_ids.get(key).and_then(|candidates| {
                    candidates.iter().find_map(|&id| {
                        compatible_union(&states[id as usize], &next, &mut union_scratch)
                            .map(|items| (id, items))
                    })
                })
            });
            let target = if let Some((id, items)) = merged {
                let previous = states[id as usize].len();
                if items.len() > previous {
                    item_count = item_count.checked_add(items.len() - previous).ok_or(
                        CompileError::LimitExceeded {
                            resource: "LR items",
                            limit: max_lr_items,
                        },
                    )?;
                    check_limit(item_count, max_lr_items, "LR items")?;
                    states[id as usize] = items;
                    if !queued[id as usize] {
                        queue.push_back(id as usize);
                        queued[id as usize] = true;
                    }
                }
                id
            } else if let Some(&id) = ids.get(&next) {
                id
            } else {
                check_limit(states.len() + 1, max_lr_states, "LR states")?;
                check_table(states.len() + 1, symbol_count, limits)?;
                item_count =
                    item_count
                        .checked_add(next.len())
                        .ok_or(CompileError::LimitExceeded {
                            resource: "LR items",
                            limit: max_lr_items,
                        })?;
                check_limit(item_count, max_lr_items, "LR items")?;
                let id = states.len() as u32;
                if let Some(key) = key {
                    core_ids.entry(key).or_default().push(id);
                } else {
                    ids.insert(next.clone(), id);
                }
                states.push(next);
                transitions.push(Vec::new());
                queue.push_back(id as usize);
                queued.push(true);
                id
            };
            row.push((symbol, target));
        }
        transitions[index] = row;
    }
    let mut actions = vec![0; check_table(states.len(), terminal_count, limits)?];
    let mut gotos = vec![ironoak_abi::NONE; check_table(states.len(), nonterminal_count, limits)?];
    let mut scope_actions = if scope_events.is_empty() {
        Vec::new()
    } else {
        vec![0; check_table(states.len(), terminal_count, limits)?]
    };
    let commitment_set: HashSet<(usize, usize, u32)> = shift_commitments.iter().copied().collect();
    let ambiguity_index = AmbiguityIndex::new(ambiguities);
    let mut conflict_choices = BTreeMap::<(usize, u32), Vec<i32>>::new();
    let scope_events: BTreeMap<_, _> = scope_events
        .iter()
        .map(|&(lhs, terminal, pop, push)| ((lhs, terminal), (pop as u32) | ((push as u32) << 16)))
        .collect();
    let mut state_scope_events: HashMap<u32, Option<u32>> = HashMap::new();
    for (state, items) in states.iter().enumerate() {
        if !scope_events.is_empty() {
            state_scope_events.clear();
            for item in items {
                if let Some(&symbol) = rules[item.rule].rhs.get(item.dot)
                    && (symbol as usize) < terminal_count
                {
                    let next = scope_events
                        .get(&(rules[item.rule].lhs, symbol))
                        .copied()
                        .unwrap_or(0);
                    state_scope_events
                        .entry(symbol)
                        .and_modify(|slot| {
                            if *slot != Some(next) {
                                *slot = None;
                            }
                        })
                        .or_insert(Some(next));
                }
            }
        }
        for &(symbol, target) in &transitions[state] {
            if (symbol as usize) < terminal_count {
                if !scope_events.is_empty() {
                    let event = match state_scope_events.get(&symbol).copied() {
                        Some(None) => {
                            return Err(CompileError::InvalidGrammar(format!(
                                "conflicting scope events for shift in state {state} on {:?}",
                                names[symbol as usize]
                            )));
                        }
                        Some(Some(event)) => event,
                        None => 0,
                    };
                    scope_actions[state * terminal_count + symbol as usize] = event;
                }
                set_action(
                    &mut actions,
                    state,
                    symbol,
                    target as i32 + 1,
                    terminal_count,
                    names,
                    items,
                    &rules,
                    &ambiguity_index,
                    &commitment_set,
                    &mut conflict_choices,
                )?;
            } else {
                gotos[state * nonterminal_count + symbol as usize - terminal_count] = target;
            }
        }
        for item in items {
            if item.dot == rules[item.rule].rhs.len() {
                let action = if item.rule == augmented {
                    ironoak_abi::ACCEPT
                } else {
                    -(item.rule as i32 + 1)
                };
                set_action(
                    &mut actions,
                    state,
                    item.lookahead,
                    action,
                    terminal_count,
                    names,
                    items,
                    &rules,
                    &ambiguity_index,
                    &commitment_set,
                    &mut conflict_choices,
                )?;
            }
        }
    }
    let had_conflicts = !conflict_choices.is_empty();
    if !commitment_set.is_empty() {
        // Validate every conflict pair before removing committed reductions.
        for (&(state, terminal), alternatives) in &mut conflict_choices {
            let Some(shift) = alternatives
                .iter()
                .copied()
                .find(|&action| action > 0 && action != ironoak_abi::ACCEPT)
            else {
                continue;
            };
            let owners = action_origins(shift, terminal, &states[state], &rules);
            if owners.is_empty() {
                continue;
            }
            alternatives.retain(|&action| {
                action >= 0
                    || !owners.iter().all(|&owner| {
                        commitment_set.contains(&(
                            (-i64::from(action) - 1) as usize,
                            owner,
                            terminal,
                        ))
                    })
            });
            actions[state * terminal_count + terminal as usize] = alternatives[0];
        }
        conflict_choices.retain(|_, alternatives| alternatives.len() > 1);
    }
    if !name_terminals.is_empty() {
        // Complete pure reductions before checking a name whose class can change.
        for state in 0..states.len() {
            let row = &mut actions[state * terminal_count..(state + 1) * terminal_count];
            let mut reduction = None;
            let mut eligible = true;
            for &action in row.iter().filter(|&&action| action != 0) {
                if action >= 0 || reduction.is_some_and(|previous| previous != action) {
                    eligible = false;
                    break;
                }
                reduction = Some(action);
            }
            let Some(action) = reduction else { continue };
            if !eligible {
                continue;
            }
            let mut cached_alternatives: Option<Option<Vec<i32>>> = None;
            for &terminal in name_terminals {
                let slot = &mut row[terminal as usize];
                if *slot == 0 {
                    *slot = action;
                    let alternatives = cached_alternatives.get_or_insert_with(|| {
                        conflict_choices
                            .range((state, 0)..=(state, u32::MAX))
                            .find(|(_, choices)| choices.first() == Some(&action))
                            .map(|(_, choices)| choices.clone())
                    });
                    if let Some(alternatives) = alternatives.clone() {
                        conflict_choices.insert((state, terminal), alternatives);
                    }
                }
            }
        }
    }
    let mut conflicts = Vec::with_capacity(conflict_choices.len());
    let mut choices = Vec::new();
    let mut conflict_lookup = vec![0; actions.len()];
    for ((state, terminal), actions) in conflict_choices {
        let conflict_index =
            u32::try_from(conflicts.len()).map_err(|_| CompileError::LimitExceeded {
                resource: "ambiguity conflict cells",
                limit: u32::MAX as usize,
            })?;
        let first_choice =
            u32::try_from(choices.len()).map_err(|_| CompileError::LimitExceeded {
                resource: "ambiguity choices",
                limit: u32::MAX as usize,
            })?;
        let choice_count =
            u32::try_from(actions.len()).map_err(|_| CompileError::LimitExceeded {
                resource: "ambiguity choices",
                limit: u32::MAX as usize,
            })?;
        choices.extend(actions);
        conflicts.push(ironoak_abi::ConflictCell {
            state: state as u32,
            terminal,
            first_choice,
            choice_count,
        });
        conflict_lookup[state * terminal_count + terminal as usize] = conflict_index + 1;
    }
    Ok(Tables {
        actions,
        gotos,
        scope_actions,
        conflict_lookup,
        conflicts,
        choices,
        state_count: states.len() as u32,
        had_conflicts,
    })
}

struct AmbiguityEntry {
    list: Vec<(usize, usize)>,
    pairs: HashSet<(usize, usize)>,
}

struct AmbiguityIndex {
    by_lookahead: HashMap<u32, AmbiguityEntry>,
}

impl AmbiguityIndex {
    fn new(ambiguities: &[(usize, usize, u32)]) -> Self {
        let mut by_lookahead: HashMap<u32, AmbiguityEntry> = HashMap::new();
        for &(first, second, lookahead) in ambiguities {
            let entry = by_lookahead
                .entry(lookahead)
                .or_insert_with(|| AmbiguityEntry {
                    list: Vec::new(),
                    pairs: HashSet::new(),
                });
            entry.list.push((first, second));
            entry.pairs.insert((first, second));
            entry.pairs.insert((second, first));
        }
        Self { by_lookahead }
    }

    fn allows(&self, lookahead: u32, incoming: &[usize], existing: &[usize]) -> bool {
        let Some(entry) = self.by_lookahead.get(&lookahead) else {
            return false;
        };
        let product = incoming.len().saturating_mul(existing.len());
        if product <= entry.list.len() {
            incoming
                .iter()
                .any(|&a| existing.iter().any(|&b| entry.pairs.contains(&(a, b))))
        } else {
            entry.list.iter().any(|&(first, second)| {
                (incoming.binary_search(&first).is_ok() && existing.binary_search(&second).is_ok())
                    || (incoming.binary_search(&second).is_ok()
                        && existing.binary_search(&first).is_ok())
            })
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn set_action(
    actions: &mut [i32],
    state: usize,
    symbol: u32,
    action: i32,
    terminal_count: usize,
    names: &[&str],
    items: &[Item],
    rules: &[Rule],
    ambiguities: &AmbiguityIndex,
    commitment_set: &HashSet<(usize, usize, u32)>,
    conflict_choices: &mut BTreeMap<(usize, u32), Vec<i32>>,
) -> Result<(), CompileError> {
    let slot = &mut actions[state * terminal_count + symbol as usize];
    if *slot != 0 && *slot != action {
        let incoming_origins = action_origins(action, symbol, items, rules);
        let choices = conflict_choices
            .entry((state, symbol))
            .or_insert_with(|| vec![*slot]);
        let every_pair_allowed = choices.iter().all(|&existing| {
            let existing_origins = action_origins(existing, symbol, items, rules);
            let pair = if action < 0 && existing > 0 && existing != ironoak_abi::ACCEPT {
                Some((&incoming_origins, &existing_origins))
            } else if existing < 0 && action > 0 && action != ironoak_abi::ACCEPT {
                Some((&existing_origins, &incoming_origins))
            } else {
                None
            };
            if let Some((reductions, shifts)) = pair {
                let committed = shifts
                    .iter()
                    .filter(|&&shift| {
                        reductions
                            .iter()
                            .any(|&reduction| commitment_set.contains(&(reduction, shift, symbol)))
                    })
                    .count();
                if committed != 0 {
                    return committed == shifts.len();
                }
            }
            ambiguities.allows(symbol, &incoming_origins, &existing_origins)
        });
        if every_pair_allowed {
            if !choices.contains(&action) {
                choices.push(action);
            }
            return Ok(());
        }
        return Err(CompileError::Conflict {
            state: state as u32,
            lookahead: names[symbol as usize].into(),
            existing: *slot,
            incoming: action,
        });
    }
    *slot = action;
    Ok(())
}

fn action_origins(action: i32, symbol: u32, items: &[Item], rules: &[Rule]) -> Vec<usize> {
    if action < 0 {
        return vec![(-i64::from(action) - 1) as usize];
    }
    if action == ironoak_abi::ACCEPT || action == 0 {
        return Vec::new();
    }
    let mut origins: Vec<_> = items
        .iter()
        .filter(|item| rules[item.rule].rhs.get(item.dot).copied() == Some(symbol))
        .map(|item| item.rule)
        .collect();
    origins.sort_unstable();
    origins.dedup();
    origins
}
