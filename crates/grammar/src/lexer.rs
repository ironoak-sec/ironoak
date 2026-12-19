use std::collections::HashMap;

use crate::regex::Regex;
use crate::types::{
    CompileError, Limits, MAX_DFA_STATES, MAX_NFA_STATES, MAX_REGEX_DEPTH, MAX_REGEX_REPEAT,
    check_limit, check_table,
};

pub(crate) struct Tables {
    pub transitions: Vec<u32>,
    pub accepts: Vec<u32>,
}

#[derive(Default)]
struct State {
    epsilon: Vec<usize>,
    edges: Vec<([u64; 4], usize)>,
    accept: Option<u32>,
}

struct Nfa<'a> {
    states: Vec<State>,
    limits: &'a Limits,
}

impl Nfa<'_> {
    fn state(&mut self) -> Result<usize, CompileError> {
        let max_nfa_states = self.limits.max_nfa_states.min(MAX_NFA_STATES);
        let next_len = self
            .states
            .len()
            .checked_add(1)
            .ok_or(CompileError::LimitExceeded {
                resource: "NFA states",
                limit: max_nfa_states,
            })?;
        check_limit(next_len, max_nfa_states, "NFA states")?;
        let index = self.states.len();
        self.states.push(State::default());
        Ok(index)
    }

    fn pattern(
        &mut self,
        pattern: &Regex,
        token: &str,
        depth: usize,
    ) -> Result<(usize, usize), CompileError> {
        check_limit(
            depth,
            self.limits.max_regex_depth.min(MAX_REGEX_DEPTH),
            "pattern depth",
        )?;
        let start = self.state()?;
        let end = self.state()?;
        let invalid = |reason: &str| CompileError::InvalidRegex {
            token: token.into(),
            reason: reason.into(),
        };
        match pattern {
            Regex::Empty => self.states[start].epsilon.push(end),
            Regex::Literal(bytes) => {
                let mut previous = start;
                for &byte in bytes {
                    let next = self.state()?;
                    let mut set = [0; 4];
                    set[byte as usize / 64] |= 1 << (byte % 64);
                    self.states[previous].edges.push((set, next));
                    previous = next;
                }
                self.states[previous].epsilon.push(end);
            }
            Regex::Bytes(ranges) => {
                let mut set = [0; 4];
                for &(first, last) in ranges {
                    if first > last {
                        return Err(invalid("a byte range has reversed endpoints"));
                    }
                    for byte in first..=last {
                        set[byte as usize / 64] |= 1 << (byte % 64);
                    }
                }
                if set != [0; 4] {
                    self.states[start].edges.push((set, end));
                }
            }
            Regex::Sequence(patterns) => {
                let mut previous = start;
                for pattern in patterns {
                    let (a, b) = self.pattern(pattern, token, depth + 1)?;
                    self.states[previous].epsilon.push(a);
                    previous = b;
                }
                self.states[previous].epsilon.push(end);
            }
            Regex::Choice(patterns) => {
                for pattern in patterns {
                    let (a, b) = self.pattern(pattern, token, depth + 1)?;
                    self.states[start].epsilon.push(a);
                    self.states[b].epsilon.push(end);
                }
            }
            Regex::Repeat { pattern, min, max } => {
                if max.is_some_and(|max| max < *min) {
                    return Err(invalid("the repeat maximum is smaller than its minimum"));
                }
                check_limit(*min, MAX_REGEX_REPEAT, "regex repetition")?;
                if let Some(max) = max {
                    check_limit(*max, MAX_REGEX_REPEAT, "regex repetition")?;
                }
                let mut previous = start;
                for _ in 0..*min {
                    let (a, b) = self.pattern(pattern, token, depth + 1)?;
                    self.states[previous].epsilon.push(a);
                    previous = b;
                }
                match max {
                    Some(max) => {
                        for _ in *min..*max {
                            self.states[previous].epsilon.push(end);
                            let (a, b) = self.pattern(pattern, token, depth + 1)?;
                            self.states[previous].epsilon.push(a);
                            previous = b;
                        }
                        self.states[previous].epsilon.push(end);
                    }
                    None => {
                        let (a, b) = self.pattern(pattern, token, depth + 1)?;
                        self.states[previous].epsilon.extend([end, a]);
                        self.states[b].epsilon.push(previous);
                    }
                }
            }
        }
        Ok((start, end))
    }

    /// Computes epsilon-closure from `seed` using reusable generation-stamped scratch buffers
    /// (zero per-call heap allocations and O(reachable) time).
    fn closure_with_scratch(
        &self,
        seed: usize,
        mark: &mut [u32],
        epoch: u32,
        pending: &mut Vec<usize>,
        out: &mut Vec<usize>,
    ) {
        pending.clear();
        out.clear();
        mark[seed] = epoch;
        pending.push(seed);
        out.push(seed);
        while let Some(state) = pending.pop() {
            for &next in &self.states[state].epsilon {
                if mark[next] != epoch {
                    mark[next] = epoch;
                    pending.push(next);
                    out.push(next);
                }
            }
        }
    }
}

/// Thompson NFA construction, then deterministic subset construction.
pub(crate) fn compile(
    tokens: &[(u32, &str, &Regex)],
    limits: &Limits,
) -> Result<Tables, CompileError> {
    let mut nfa = Nfa {
        states: Vec::new(),
        limits,
    };
    let root = nfa.state()?;
    let mut mark: Vec<u32> = Vec::new();
    let mut epoch = 0u32;
    let mut pending = Vec::new();
    let mut reached = Vec::new();

    for &(symbol, name, pattern) in tokens {
        let (start, end) = nfa.pattern(pattern, name, 1)?;
        if mark.len() < nfa.states.len() {
            mark.resize(nfa.states.len(), 0);
        }
        epoch = epoch.wrapping_add(1);
        if epoch == 0 {
            mark.fill(0);
            epoch = 1;
        }
        nfa.closure_with_scratch(start, &mut mark, epoch, &mut pending, &mut reached);
        if mark[end] == epoch {
            return Err(CompileError::NullableToken { token: name.into() });
        }
        nfa.states[root].epsilon.push(start);
        nfa.states[end].accept = Some(symbol);
    }

    let max_dfa_states = limits
        .max_dfa_states
        .min(MAX_DFA_STATES)
        .min(u32::MAX as usize - 1);
    check_limit(1, max_dfa_states, "DFA states")?;
    check_table(1, 256, limits)?;
    let nfa_count = nfa.states.len();
    let words = nfa_count.div_ceil(64).max(1);
    let _ = nfa_count
        .checked_mul(words)
        .ok_or(CompileError::LimitExceeded {
            resource: "NFA states",
            limit: limits.max_nfa_states.min(MAX_NFA_STATES),
        })?;
    if mark.len() < nfa_count {
        mark.resize(nfa_count, 0);
    }
    let mut eps_closures = vec![vec![0u64; words]; nfa_count];
    for (s, closure) in eps_closures.iter_mut().enumerate() {
        epoch = epoch.wrapping_add(1);
        if epoch == 0 {
            mark.fill(0);
            epoch = 1;
        }
        nfa.closure_with_scratch(s, &mut mark, epoch, &mut pending, &mut reached);
        for &i in &reached {
            closure[i / 64] |= 1u64 << (i % 64);
        }
    }

    let initial = eps_closures[root].clone();
    let mut ids = HashMap::from([(initial.clone(), 0u32)]);
    let mut subsets = vec![initial];
    let mut transitions = Vec::new();
    let mut accepts = Vec::new();

    // Reusable per-DFA-state scratch: only bytes touched by active edges are cleared & hashed.
    let target_words = 256usize
        .checked_mul(words)
        .ok_or(CompileError::LimitExceeded {
            resource: "NFA states",
            limit: limits.max_nfa_states.min(MAX_NFA_STATES),
        })?;
    let mut targets = vec![0u64; target_words];
    let mut byte_touched = [false; 256];
    let mut touched_bytes: Vec<usize> = Vec::with_capacity(256);

    let mut index = 0;
    while index < subsets.len() {
        // The smallest terminal ID is the earliest declaration.
        let mut best_accept = None::<u32>;
        touched_bytes.clear();
        for (w_idx, &word) in subsets[index].iter().enumerate() {
            let mut state_bits = word;
            while state_bits != 0 {
                let s_bit = state_bits.trailing_zeros() as usize;
                let state = w_idx * 64 + s_bit;
                if let Some(acc) = nfa.states[state].accept {
                    best_accept = Some(best_accept.map_or(acc, |prev| prev.min(acc)));
                }
                for &(set, target) in &nfa.states[state].edges {
                    let target_closure = &eps_closures[target];
                    for (word_index, &edge_word) in set.iter().enumerate() {
                        let mut bits = edge_word;
                        while bits != 0 {
                            let bit = bits.trailing_zeros() as usize;
                            let byte = word_index * 64 + bit;
                            if !byte_touched[byte] {
                                byte_touched[byte] = true;
                                touched_bytes.push(byte);
                            }
                            let dst = &mut targets[byte * words..(byte + 1) * words];
                            for (d, &c) in dst.iter_mut().zip(target_closure) {
                                *d |= c;
                            }
                            bits &= bits - 1;
                        }
                    }
                }
                state_bits &= state_bits - 1;
            }
        }
        accepts.push(best_accept.unwrap_or(ironoak_abi::NONE));
        let row_start = transitions.len();
        transitions.resize(row_start + 256, ironoak_abi::NONE);
        for &byte in &touched_bytes {
            let slice = &targets[byte * words..(byte + 1) * words];
            let target = if let Some(&id) = ids.get(slice) {
                id
            } else {
                check_limit(subsets.len() + 1, max_dfa_states, "DFA states")?;
                check_table(subsets.len() + 1, 256, limits)?;
                let id = subsets.len() as u32;
                let subset = slice.to_vec();
                ids.insert(subset.clone(), id);
                subsets.push(subset);
                id
            };
            transitions[row_start + byte] = target;
            targets[byte * words..(byte + 1) * words].fill(0);
            byte_touched[byte] = false;
        }
        index += 1;
    }
    Ok(Tables {
        transitions,
        accepts,
    })
}
