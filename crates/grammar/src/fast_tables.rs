//! Cache-resident comb-compressed action/goto tables and 16-bit DFA tables
//! for the assembly runtime (`FastTablesAbi`), passed via `ResumeControl`.

use std::collections::HashMap;
use std::rc::Rc;

use ironoak_abi::{ACCEPT, AMBIGUITY_ABI_VERSION, Grammar, NONE, PREFIX_ABI_VERSION};

use crate::owned::OwnedGrammar;

/// C-ABI sidecar passed to the assembly runtime via `ResumeControl.reserved1`.
/// All pointers remain valid and immutable for the lifetime of `OwnedFastTables`.
#[repr(C)]
pub struct FastTablesAbi {
    /// `[u64; state_count]`: low 32 bits = comb base offset, high 32 bits = check_id (u16).
    pub act_meta: *const u64,
    /// `[u32; act_comb_len]`: low 16 bits = encoded action, high 16 bits = check_id (0xFFFF = empty).
    pub act_comb: *const u32,
    /// `[u64; state_count]`: low 32 bits = comb base offset, high 32 bits = check_id (u16).
    pub goto_meta: *const u64,
    /// `[u32; goto_comb_len]`: low 16 bits = goto state, high 16 bits = check_id (0xFFFF = empty).
    pub goto_comb: *const u32,
    /// `[u16; lexer_state_count * 256]`: 0xFFFF = NONE, else next DFA state.
    pub lex_trans16: *const u16,
    /// `[u32; lexer_state_count]`: low 14 bits = accept terminal, bit 14 = is_skip, bit 15 = non-accepting (0xFFFF = NONE), high 16 bits = self_loop_idx (0xFFFF = none).
    pub lex_accept_loop: *const u32,
    /// `[[u8; 32]; mask_count]`: 256-bit byte-membership masks for 16-byte SIMD self-loop scanning.
    pub self_loop_masks: *const [u8; 32],
    /// Feature flags: bit 0 = use comb action/goto tables (set when dense parse tables exceed 2 MB).
    pub flags: u64,
    /// `[u32; production_count]`: packed production metadata:
    /// bits 0..13 = nonterm_idx (`lhs - terminal_count`),
    /// bit 14 = `is_named` (`symbol_flags[lhs] & 1`),
    /// bit 15 = `has_reduce_action` (`reduction_actions[p].operation != 0`),
    /// bits 16..31 = `rhs_len`.
    pub fast_prods: *const u32,
}

unsafe impl Send for FastTablesAbi {}
unsafe impl Sync for FastTablesAbi {}

const _: () = {
    assert!(core::mem::size_of::<FastTablesAbi>() == 72);
    assert!(core::mem::offset_of!(FastTablesAbi, act_meta) == 0);
    assert!(core::mem::offset_of!(FastTablesAbi, act_comb) == 8);
    assert!(core::mem::offset_of!(FastTablesAbi, goto_meta) == 16);
    assert!(core::mem::offset_of!(FastTablesAbi, goto_comb) == 24);
    assert!(core::mem::offset_of!(FastTablesAbi, lex_trans16) == 32);
    assert!(core::mem::offset_of!(FastTablesAbi, lex_accept_loop) == 40);
    assert!(core::mem::offset_of!(FastTablesAbi, self_loop_masks) == 48);
    assert!(core::mem::offset_of!(FastTablesAbi, flags) == 56);
    assert!(core::mem::offset_of!(FastTablesAbi, fast_prods) == 64);
};

const EMPTY_CHECK_ID: u16 = 0xfffe;
const UNUSED_COMB_CELL: u32 = 0xffff_0000;
const FT_MAGIC: &[u8; 8] = b"IRONFT01";

/// Owns all backing allocations for [`FastTablesAbi`]. Moving this struct does
/// not move its tables or ABI header.
pub struct OwnedFastTables {
    abi: Box<FastTablesAbi>,
    _act_meta: Box<[u64]>,
    _act_comb: Box<[u32]>,
    _goto_meta: Box<[u64]>,
    _goto_comb: Box<[u32]>,
    _lex_trans16: Box<[u16]>,
    _lex_accept_loop: Box<[u32]>,
    _self_loop_masks: Box<[[u8; 32]]>,
    _fast_prods: Box<[u32]>,
}

unsafe impl Send for OwnedFastTables {}
unsafe impl Sync for OwnedFastTables {}

impl OwnedFastTables {
    pub fn as_abi(&self) -> &FastTablesAbi {
        &self.abi
    }

    /// Build a compressed `IRONFT01` comb blob (`act_meta`, `act_comb`, `goto_meta`, `goto_comb`)
    /// at build time so runtime cold boot skips comb packing completely.
    pub fn build_comb_blob(owned: &OwnedGrammar) -> Option<Vec<u8>> {
        let (act_meta, act_comb, goto_meta, goto_comb) = build_comb_tables(owned)?;
        Some(encode_comb_blob(
            &act_meta, &act_comb, &goto_meta, &goto_comb,
        ))
    }

    /// Fast cold-boot loader: decodes a precompiled `IRONFT01` comb blob and
    /// builds the 16-bit lexer/self-loop tables in a single linear pass (< 1 ms).
    pub fn from_owned_and_blob(owned: &OwnedGrammar, blob: &[u8]) -> Option<Self> {
        let (act_meta, act_comb, goto_meta, goto_comb) = decode_comb_blob(blob)?;
        if !validate_comb_tables(owned, &act_meta, &act_comb, &goto_meta, &goto_comb) {
            return None;
        }
        let (lex_trans16, lex_accept_loop, self_loop_masks) = build_lexer_tables(owned)?;
        let fast_prods = build_fast_prods(owned)?;
        let flags = compute_fast_flags(owned.as_abi());
        Some(Self::from_parts(
            act_meta,
            act_comb,
            goto_meta,
            goto_comb,
            lex_trans16,
            lex_accept_loop,
            self_loop_masks,
            fast_prods,
            flags,
        ))
    }

    /// Dynamically builds `OwnedFastTables` from an [`OwnedGrammar`].
    /// Returns `None` if dimensions exceed the 16-bit fast encoding limits.
    pub fn from_owned(owned: &OwnedGrammar) -> Option<Self> {
        let (act_meta, act_comb, goto_meta, goto_comb) = build_comb_tables(owned)?;
        let (lex_trans16, lex_accept_loop, self_loop_masks) = build_lexer_tables(owned)?;
        let fast_prods = build_fast_prods(owned)?;
        let flags = compute_fast_flags(owned.as_abi());
        Some(Self::from_parts(
            act_meta,
            act_comb,
            goto_meta,
            goto_comb,
            lex_trans16,
            lex_accept_loop,
            self_loop_masks,
            fast_prods,
            flags,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn from_parts(
        act_meta: Vec<u64>,
        act_comb: Vec<u32>,
        goto_meta: Vec<u64>,
        goto_comb: Vec<u32>,
        lex_trans16: Vec<u16>,
        lex_accept_loop: Vec<u32>,
        self_loop_masks: Vec<[u8; 32]>,
        fast_prods: Vec<u32>,
        flags: u64,
    ) -> Self {
        let act_meta = act_meta.into_boxed_slice();
        let act_comb = act_comb.into_boxed_slice();
        let goto_meta = goto_meta.into_boxed_slice();
        let goto_comb = goto_comb.into_boxed_slice();
        let lex_trans16 = lex_trans16.into_boxed_slice();
        let lex_accept_loop = lex_accept_loop.into_boxed_slice();
        let self_loop_masks = self_loop_masks.into_boxed_slice();
        let fast_prods = fast_prods.into_boxed_slice();
        let abi = Box::new(FastTablesAbi {
            act_meta: act_meta.as_ptr(),
            act_comb: act_comb.as_ptr(),
            goto_meta: goto_meta.as_ptr(),
            goto_comb: goto_comb.as_ptr(),
            lex_trans16: lex_trans16.as_ptr(),
            lex_accept_loop: lex_accept_loop.as_ptr(),
            self_loop_masks: self_loop_masks.as_ptr(),
            flags,
            fast_prods: fast_prods.as_ptr(),
        });
        Self {
            abi,
            _act_meta: act_meta,
            _act_comb: act_comb,
            _goto_meta: goto_meta,
            _goto_comb: goto_comb,
            _lex_trans16: lex_trans16,
            _lex_accept_loop: lex_accept_loop,
            _self_loop_masks: self_loop_masks,
            _fast_prods: fast_prods,
        }
    }
}

fn build_fast_prods(owned: &OwnedGrammar) -> Option<Vec<u32>> {
    let g = owned.as_abi();
    if g.nonterminal_count == 0
        || g.nonterminal_count > 0x3fff
        || g.terminal_count < 2
        || g.terminal_count.checked_add(g.nonterminal_count) != Some(g.symbol_count)
    {
        return None;
    }
    let prods = owned.productions();
    let sym_flags = owned.symbol_flags();
    let red_actions = owned.reduction_actions();
    if sym_flags.len() != g.symbol_count as usize
        || prods.len() != g.production_count as usize
        || red_actions.is_some_and(|ra| ra.len() != prods.len())
    {
        return None;
    }
    let mut out = Vec::with_capacity(prods.len());
    for (i, p) in prods.iter().enumerate() {
        if p.rhs_len > 0xffff || p.lhs < g.terminal_count || p.lhs >= g.symbol_count {
            return None;
        }
        let nt_idx = p.lhs - g.terminal_count;
        if nt_idx >= g.nonterminal_count {
            return None;
        }
        let is_named = (sym_flags[p.lhs as usize] & 1) << 14;
        let has_act = if red_actions.is_some_and(|ra| ra[i].operation != 0) {
            1u32 << 15
        } else {
            0
        };
        out.push(nt_idx | is_named | has_act | (p.rhs_len << 16));
    }
    Some(out)
}

fn compute_fast_flags(g: &Grammar) -> u64 {
    let act_bytes = (g.state_count as usize)
        .saturating_mul(g.terminal_count as usize)
        .saturating_mul(4);
    let goto_bytes = (g.state_count as usize)
        .saturating_mul(g.nonterminal_count as usize)
        .saturating_mul(4);
    let confl_bytes = if matches!(g.abi_version, AMBIGUITY_ABI_VERSION | PREFIX_ABI_VERSION) {
        act_bytes
    } else {
        0
    };
    let dense_bytes = act_bytes
        .saturating_add(goto_bytes)
        .saturating_add(confl_bytes);
    // Enable comb action/goto tables when dense parse tables exceed 2 MB (L2 pressure threshold);
    // smaller grammars stay on direct 1-load dense tables while still using 16B SIMD fast lexer.
    u64::from(dense_bytes >= 2 * 1024 * 1024)
}

type LexerTables = (Vec<u16>, Vec<u32>, Vec<[u8; 32]>);
type CombTables = (Vec<u64>, Vec<u32>, Vec<u64>, Vec<u32>);

fn build_lexer_tables(owned: &OwnedGrammar) -> Option<LexerTables> {
    let g = owned.as_abi();
    if g.lexer_state_count == 0
        || g.terminal_count < 2
        || g.lexer_state_count >= 0x7fff
        || g.terminal_count >= 0x3fff
    {
        return None;
    }
    let lex_states = g.lexer_state_count as usize;
    let trans_len = lex_states.checked_mul(256)?;
    let trans32 = owned.lex_transitions();
    let accepts32 = owned.lex_accepts();
    let sym_flags = owned.symbol_flags();
    if trans32.len() != trans_len
        || accepts32.len() != lex_states
        || sym_flags.len() < g.terminal_count as usize
    {
        return None;
    }

    let mut lex_trans16 = Vec::with_capacity(trans32.len());
    for &t in trans32 {
        if t == NONE {
            lex_trans16.push(0xffffu16);
        } else if t < g.lexer_state_count {
            lex_trans16.push(t as u16);
        } else {
            return None;
        }
    }
    let mut lex_accept_loop = Vec::with_capacity(lex_states);
    let mut mask_map: HashMap<[u8; 32], u16> = HashMap::new();
    let mut self_loop_masks: Vec<[u8; 32]> = Vec::new();
    for s in 0..lex_states {
        let a = accepts32[s];
        let acc16 = if a == NONE {
            0xffffu16
        } else if (2..g.terminal_count).contains(&a) {
            let skip_bit = if (sym_flags[a as usize] & ironoak_abi::SYMBOL_SKIP) != 0 {
                0x4000u16
            } else {
                0u16
            };
            (a as u16) | skip_bit
        } else {
            return None;
        };
        let mut loop_id = 0xffffu16;
        if acc16 != 0xffff {
            let row = &lex_trans16[s * 256..(s + 1) * 256];
            let s16 = s as u16;
            let mut mask = [0u8; 32];
            let mut count = 0u32;
            for (b, &next) in row.iter().enumerate() {
                if next == s16 {
                    mask[b >> 3] |= 1u8 << (b & 7);
                    count += 1;
                }
            }
            if count > 0 {
                loop_id = if let Some(&existing) = mask_map.get(&mask) {
                    existing
                } else {
                    if self_loop_masks.len() >= 0x7fff {
                        return None;
                    }
                    let next_id = self_loop_masks.len() as u16;
                    self_loop_masks.push(mask);
                    mask_map.insert(mask, next_id);
                    next_id
                };
            }
        }
        lex_accept_loop.push(u32::from(acc16) | (u32::from(loop_id) << 16));
    }
    if self_loop_masks.is_empty() {
        self_loop_masks.push([0u8; 32]);
    }
    Some((lex_trans16, lex_accept_loop, self_loop_masks))
}

fn build_comb_tables(owned: &OwnedGrammar) -> Option<CombTables> {
    let g = owned.as_abi();
    let states = g.state_count as usize;
    let terms = g.terminal_count as usize;
    let nonterms = g.nonterminal_count as usize;

    if states == 0
        || terms < 2
        || nonterms == 0
        || nonterms > 0x3fff
        || g.production_count >= 0x8000
        || g.lexer_state_count == 0
        || g.lexer_state_count >= 0x7fff
        || g.terminal_count >= 0x7fff
    {
        return None;
    }

    let act_len = states.checked_mul(terms)?;
    let goto_len = states.checked_mul(nonterms)?;
    let actions = owned.parse_actions();
    let gotos = owned.parse_gotos();
    if actions.len() != act_len || gotos.len() != goto_len {
        return None;
    }
    let scopes = match owned.scope_actions() {
        Some(slice) => {
            if slice.len() != act_len {
                return None;
            }
            slice.iter().any(|&s| s != 0).then_some(slice)
        }
        None => None,
    };
    let max_states = if scopes.is_some() { 0x3000 } else { 0x4000 };
    if states > max_states {
        return None;
    }
    let conflicts = if matches!(g.abi_version, AMBIGUITY_ABI_VERSION | PREFIX_ABI_VERSION) {
        let conflict_count = owned.conflict_count();
        if conflict_count >= 0x0fff {
            return None;
        }
        if conflict_count > 0 {
            let lookup = owned.conflict_lookup()?;
            if lookup.len() != act_len {
                return None;
            }
            Some((conflict_count, lookup))
        } else {
            None
        }
    } else {
        None
    };

    // Build deduplicated action rows.
    let mut act_unique: HashMap<CombRow, u16> = HashMap::new();
    let mut act_rows: Vec<(u16, CombRow)> = Vec::new();
    let mut state_act_row = vec![EMPTY_CHECK_ID; states];
    let mut entries: Vec<(usize, u16)> = Vec::new();
    for (s, slot) in state_act_row.iter_mut().enumerate() {
        entries.clear();
        let row_base = s * terms;
        for t in 0..terms {
            let idx = row_base + t;
            let c = conflicts.map_or(0, |(_, cl)| cl[idx]);
            let a = actions[idx];
            if c != 0 {
                let conflict_idx = c - 1;
                if conflicts.is_none_or(|(limit, _)| conflict_idx >= limit) {
                    return None;
                }
                entries.push((t, 0x7000u16 + conflict_idx as u16));
            } else if a != 0 {
                let enc = if a < 0 {
                    if a == i32::MIN {
                        return None;
                    }
                    let prod = a.unsigned_abs() - 1;
                    if prod >= g.production_count {
                        return None;
                    }
                    0x8000u16 | (prod as u16)
                } else if a == ACCEPT {
                    0x7fffu16
                } else {
                    let target = (a as u32) - 1;
                    if target >= g.state_count {
                        return None;
                    }
                    let target16 = target as u16;
                    if scopes.is_some_and(|sc| sc[idx] != 0) {
                        0x4000u16 + target16
                    } else {
                        target16
                    }
                };
                entries.push((t, enc));
            }
        }
        if entries.is_empty() {
            continue;
        }
        let id = if let Some(&existing) = act_unique.get(entries.as_slice()) {
            existing
        } else {
            if act_rows.len() >= EMPTY_CHECK_ID as usize {
                return None;
            }
            let new_id = act_rows.len() as u16;
            let row: CombRow = Rc::from(entries.as_slice());
            act_unique.insert(Rc::clone(&row), new_id);
            act_rows.push((new_id, row));
            new_id
        };
        *slot = id;
    }

    let (act_row_bases, act_comb) = pack_comb(act_rows, terms)?;
    let mut act_meta = Vec::with_capacity(states);
    for &rid in &state_act_row {
        if rid == EMPTY_CHECK_ID {
            act_meta.push((u64::from(EMPTY_CHECK_ID)) << 32);
        } else {
            act_meta.push(((u64::from(rid)) << 32) | u64::from(act_row_bases[rid as usize]));
        }
    }

    // Build deduplicated goto rows.
    let mut goto_unique: HashMap<CombRow, u16> = HashMap::new();
    let mut goto_rows: Vec<(u16, CombRow)> = Vec::new();
    let mut state_goto_row = vec![EMPTY_CHECK_ID; states];
    for (s, slot) in state_goto_row.iter_mut().enumerate() {
        entries.clear();
        let row_base = s * nonterms;
        for nt in 0..nonterms {
            let target = gotos[row_base + nt];
            if target != NONE {
                if target >= g.state_count {
                    return None;
                }
                entries.push((nt, target as u16));
            }
        }
        if entries.is_empty() {
            continue;
        }
        let id = if let Some(&existing) = goto_unique.get(entries.as_slice()) {
            existing
        } else {
            if goto_rows.len() >= EMPTY_CHECK_ID as usize {
                return None;
            }
            let new_id = goto_rows.len() as u16;
            let row: CombRow = Rc::from(entries.as_slice());
            goto_unique.insert(Rc::clone(&row), new_id);
            goto_rows.push((new_id, row));
            new_id
        };
        *slot = id;
    }

    let (goto_row_bases, goto_comb) = pack_comb(goto_rows, nonterms)?;
    let mut goto_meta = Vec::with_capacity(states);
    for &rid in &state_goto_row {
        if rid == EMPTY_CHECK_ID {
            goto_meta.push((u64::from(EMPTY_CHECK_ID)) << 32);
        } else {
            goto_meta.push(((u64::from(rid)) << 32) | u64::from(goto_row_bases[rid as usize]));
        }
    }

    Some((act_meta, act_comb, goto_meta, goto_comb))
}

type CombRow = Rc<[(usize, u16)]>;

/// Fast `u64`-bitset greedy comb packer with `trailing_zeros` free-slot skipping.
fn pack_comb(mut rows: Vec<(u16, CombRow)>, col_count: usize) -> Option<(Vec<u32>, Vec<u32>)> {
    let row_count = rows.len();
    let mut row_bases = vec![0u32; row_count];
    rows.sort_by(|a, b| {
        b.1.len()
            .cmp(&a.1.len())
            .then_with(|| a.1[0].0.cmp(&b.1[0].0))
    });

    const MAX_COMB_LEN: usize = 64 * 1024 * 1024;
    let mut used: Vec<u64> = vec![0u64; 128];
    let mut comb: Vec<u32> = Vec::new();
    let mut first_free_word = 0usize;
    let mut max_base = 0usize;
    // Start-search cursor per row-width bucket prevents O(N^2) rescanning of tiny holes
    // on huge grammars (e.g. C with 9,028 unique action rows) while keeping near-optimal packing.
    let mut bucket_cursor = [0usize; 64];

    let mut rel_masks: Vec<u64> = Vec::new();
    for (row_id, entries) in &rows {
        let min_c = entries[0].0;
        let max_c = entries.last().unwrap().0;
        let span = max_c - min_c + 1;

        let bucket = entries.len().min(63);
        let mut search_p = bucket_cursor[bucket].max(first_free_word * 64).max(min_c);
        let use_word_mask = entries.len() > 6;
        let mask_words = if use_word_mask {
            let n = span.div_ceil(64);
            rel_masks.clear();
            rel_masks.resize(n, 0);
            for &(c, _) in entries.iter() {
                let r = c - min_c;
                rel_masks[r >> 6] |= 1u64 << (r & 63);
            }
            n
        } else {
            0
        };

        let placed_base = loop {
            if search_p > MAX_COMB_LEN {
                return None;
            }
            let mut w = search_p >> 6;
            let bit_start = search_p & 63;
            let needed_words = w.checked_add(span.div_ceil(64))?.checked_add(2)?;
            if needed_words > MAX_COMB_LEN / 64 + 4 {
                return None;
            }
            if needed_words > used.len() {
                used.resize(needed_words.checked_next_power_of_two()?, 0);
            }
            let mut avail = (!used[w]) & (u64::MAX << bit_start);
            while avail == 0 {
                w = w.checked_add(1)?;
                let need = w.checked_add(span.div_ceil(64))?.checked_add(2)?;
                if need > MAX_COMB_LEN / 64 + 4 {
                    return None;
                }
                if need > used.len() {
                    used.resize(need.checked_next_power_of_two()?, 0);
                }
                avail = !used[w];
            }
            let bit = avail.trailing_zeros() as usize;
            let cand_p = (w << 6) | bit;
            if cand_p > MAX_COMB_LEN {
                return None;
            }
            let base = cand_p - min_c;

            let fits = if use_word_mask {
                let sh = cand_p & 63;
                if sh == 0 {
                    (0..mask_words).all(|i| (used[w + i] & rel_masks[i]) == 0)
                } else {
                    let rsh = 64 - sh;
                    let mut ok = true;
                    let mut prev = 0u64;
                    for (i, &m) in rel_masks.iter().enumerate() {
                        let shifted = (m << sh) | prev;
                        if (used[w + i] & shifted) != 0 {
                            ok = false;
                            break;
                        }
                        prev = m >> rsh;
                    }
                    if ok && prev != 0 && (used[w + mask_words] & prev) != 0 {
                        ok = false;
                    }
                    ok
                }
            } else {
                entries[1..].iter().all(|&(c, _)| {
                    let pos = base + c;
                    (used[pos >> 6] & (1u64 << (pos & 63))) == 0
                })
            };

            if fits {
                if use_word_mask {
                    let sh = cand_p & 63;
                    if sh == 0 {
                        for (i, &m) in rel_masks.iter().enumerate() {
                            used[w + i] |= m;
                        }
                    } else {
                        let rsh = 64 - sh;
                        let mut prev = 0u64;
                        for (i, &m) in rel_masks.iter().enumerate() {
                            used[w + i] |= (m << sh) | prev;
                            prev = m >> rsh;
                        }
                        if prev != 0 {
                            used[w + mask_words] |= prev;
                        }
                    }
                } else {
                    for &(c, _) in entries.iter() {
                        let pos = base + c;
                        used[pos >> 6] |= 1u64 << (pos & 63);
                    }
                }
                while first_free_word < used.len() && used[first_free_word] == u64::MAX {
                    first_free_word += 1;
                }
                bucket_cursor[bucket] = cand_p + 1;
                break base;
            }
            search_p = cand_p + 1;
        };

        row_bases[*row_id as usize] = u32::try_from(placed_base).ok()?;
        if placed_base > max_base {
            max_base = placed_base;
        }
        let end_needed = placed_base.checked_add(max_c)?.checked_add(1)?;
        if end_needed > comb.len() {
            comb.resize(end_needed, UNUSED_COMB_CELL);
        }
        let hi = (u32::from(*row_id)) << 16;
        for &(c, enc) in entries.iter() {
            comb[placed_base + c] = hi | u32::from(enc);
        }
    }

    let final_len = max_base.checked_add(col_count)?.max(col_count.max(1));
    u32::try_from(final_len).ok()?;
    if comb.len() < final_len {
        comb.resize(final_len, UNUSED_COMB_CELL);
    }
    Some((row_bases, comb))
}

fn encode_comb_blob(
    act_meta: &[u64],
    act_comb: &[u32],
    goto_meta: &[u64],
    goto_comb: &[u32],
) -> Vec<u8> {
    let mut raw = Vec::with_capacity(
        16 + (act_meta.len() + goto_meta.len()) * 8 + (act_comb.len() + goto_comb.len()) * 4,
    );
    for len in [
        act_meta.len() as u32,
        act_comb.len() as u32,
        goto_meta.len() as u32,
        goto_comb.len() as u32,
    ] {
        raw.extend_from_slice(&len.to_le_bytes());
    }
    for &v in act_meta {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    for &v in act_comb {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    for &v in goto_meta {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    for &v in goto_comb {
        raw.extend_from_slice(&v.to_le_bytes());
    }

    let word_count = raw.len() / 4;
    let mut out = Vec::with_capacity(raw.len() / 2 + 16);
    out.extend_from_slice(FT_MAGIC);
    out.extend_from_slice(&(word_count as u32).to_le_bytes());
    let word_at = |i: usize| u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
    let mut i = 0usize;
    while i < word_count {
        let val = word_at(i);
        let mut run = 1usize;
        while i + run < word_count && run < 0x7fff_ffff && word_at(i + run) == val {
            run += 1;
        }
        if run >= 3 {
            out.extend_from_slice(&(0x8000_0000u32 | run as u32).to_le_bytes());
            out.extend_from_slice(&val.to_le_bytes());
            i += run;
        } else {
            let start = i;
            i += run;
            while i < word_count && (i - start) < 0x7fff_ffff {
                let v = word_at(i);
                if i + 2 < word_count && word_at(i + 1) == v && word_at(i + 2) == v {
                    break;
                }
                i += 1;
            }
            out.extend_from_slice(&((i - start) as u32).to_le_bytes());
            out.extend_from_slice(&raw[start * 4..i * 4]);
        }
    }
    out
}

fn validate_comb_tables(
    owned: &OwnedGrammar,
    act_meta: &[u64],
    act_comb: &[u32],
    goto_meta: &[u64],
    goto_comb: &[u32],
) -> bool {
    let g = owned.as_abi();
    let states = g.state_count as usize;
    let terms = g.terminal_count as usize;
    let nonterms = g.nonterminal_count as usize;
    if states == 0
        || terms < 2
        || nonterms == 0
        || act_meta.len() != states
        || goto_meta.len() != states
    {
        return false;
    }
    for &meta in act_meta {
        let base = (meta & 0xffff_ffff) as usize;
        let check = meta >> 32;
        // 0xffff is strictly reserved for UNUSED_COMB_CELL; only 0..=0xfffe are valid checks.
        if check >= 0xffff
            || base
                .checked_add(terms)
                .is_none_or(|end| end > act_comb.len() || end > u32::MAX as usize)
        {
            return false;
        }
    }
    for &meta in goto_meta {
        let base = (meta & 0xffff_ffff) as usize;
        let check = meta >> 32;
        if check >= 0xffff
            || base
                .checked_add(nonterms)
                .is_none_or(|end| end > goto_comb.len() || end > u32::MAX as usize)
        {
            return false;
        }
    }
    let has_scope_table = g.abi_version >= ironoak_abi::CONTEXT_ABI_VERSION
        && owned
            .scope_actions()
            .is_some_and(|s| s.len() == states.saturating_mul(terms));
    let conflict_count = if matches!(g.abi_version, AMBIGUITY_ABI_VERSION | PREFIX_ABI_VERSION) {
        if owned.as_ambiguity_abi().is_none() {
            return false;
        }
        owned.conflict_count()
    } else {
        0
    };
    for &cell in act_comb {
        if (cell >> 16) == 0xffff {
            continue;
        }
        let enc = cell & 0xffff;
        if (enc & 0x8000) != 0 {
            if (enc & 0x7fff) >= g.production_count {
                return false;
            }
        } else if enc < 0x4000 {
            if enc >= g.state_count {
                return false;
            }
        } else if enc < 0x7000 {
            if !has_scope_table || (enc - 0x4000) >= g.state_count {
                return false;
            }
        } else if enc != 0x7fff && (enc - 0x7000) >= conflict_count {
            return false;
        }
    }
    for &cell in goto_comb {
        if (cell >> 16) == 0xffff {
            continue;
        }
        if (cell & 0xffff) >= g.state_count {
            return false;
        }
    }
    true
}

#[cfg(test)]
pub(crate) fn test_decode_comb_blob_is_none(bytes: &[u8]) -> bool {
    decode_comb_blob(bytes).is_none()
}

fn decode_comb_blob(bytes: &[u8]) -> Option<CombTables> {
    const MAX_FT_WORDS: usize = 32 * 1024 * 1024; // 128 MiB max decompressed blob
    const MAX_FT_EXPANSION_WORDS_PER_BYTE: usize = 256; // 1024x byte expansion (built-in max is 4.2x)
    const FT_EXPANSION_FLOOR_WORDS: usize = 16 * 1024; // 64 KiB floor for tiny blobs
    if bytes.len() < 12 || &bytes[..8] != FT_MAGIC {
        return None;
    }
    let total_words = u32::from_le_bytes(bytes[8..12].try_into().ok()?) as usize;
    let max_allowed = bytes
        .len()
        .saturating_mul(MAX_FT_EXPANSION_WORDS_PER_BYTE)
        .max(FT_EXPANSION_FLOOR_WORDS);
    if total_words > MAX_FT_WORDS || total_words > max_allowed {
        return None;
    }
    // Cap initial pre-allocation so a tiny crafted header cannot force a 128 MiB OOM.
    let initial_cap = total_words.min(bytes.len().saturating_mul(4).max(1024));
    let mut words = Vec::with_capacity(initial_cap);
    let mut pos = 12usize;
    while words.len() < total_words {
        let tag_end = pos.checked_add(4)?;
        let tag = u32::from_le_bytes(bytes.get(pos..tag_end)?.try_into().ok()?);
        pos = tag_end;
        let count = (tag & 0x7fff_ffff) as usize;
        let next_len = words.len().checked_add(count)?;
        if count == 0 || next_len > total_words {
            return None;
        }
        if tag & 0x8000_0000 != 0 {
            let val_end = pos.checked_add(4)?;
            let val = u32::from_le_bytes(bytes.get(pos..val_end)?.try_into().ok()?);
            pos = val_end;
            words.resize(next_len, val);
        } else {
            let byte_len = count.checked_mul(4)?;
            let lit_end = pos.checked_add(byte_len)?;
            let slice = bytes.get(pos..lit_end)?;
            pos = lit_end;
            let (chunks, rem) = slice.as_chunks::<4>();
            if !rem.is_empty() {
                return None;
            }
            words.extend(chunks.iter().map(|&chunk| u32::from_le_bytes(chunk)));
        }
    }
    if pos != bytes.len() || words.len() < 4 {
        return None;
    }
    let am_len = words[0] as usize;
    let ac_len = words[1] as usize;
    let gm_len = words[2] as usize;
    let gc_len = words[3] as usize;
    let expected = 4usize
        .checked_add(am_len.checked_mul(2)?)?
        .checked_add(ac_len)?
        .checked_add(gm_len.checked_mul(2)?)?
        .checked_add(gc_len)?;
    if words.len() != expected {
        return None;
    }
    let mut cur = 4usize;
    let mut act_meta = Vec::with_capacity(am_len);
    for _ in 0..am_len {
        let lo = u64::from(words[cur]);
        let hi = u64::from(words[cur + 1]);
        act_meta.push(lo | (hi << 32));
        cur += 2;
    }
    let act_comb = words[cur..cur + ac_len].to_vec();
    cur += ac_len;
    let mut goto_meta = Vec::with_capacity(gm_len);
    for _ in 0..gm_len {
        let lo = u64::from(words[cur]);
        let hi = u64::from(words[cur + 1]);
        goto_meta.push(lo | (hi << 32));
        cur += 2;
    }
    let goto_comb = words[cur..cur + gc_len].to_vec();
    Some((act_meta, act_comb, goto_meta, goto_comb))
}
