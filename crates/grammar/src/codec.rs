//! `IRONOAK1` and word-RLE `IRONOAK2` binary grammar image serialization & fast safe decoding.
//!
//! Zero `unsafe` blocks: bulk slice conversions (`as_chunks::<4>()`) auto-vectorize to
//! `memcpy` on little-endian hosts while preserving full bounds and ABI invariant validation.

use std::collections::{BTreeSet, HashSet};

use ironoak_abi::{ConflictCell, ModeAction, PrefixAlternative, Production, ReductionAction};

use crate::owned::{GrammarParts, OwnedGrammar, validate_prefix_alternatives};
use crate::types::CompileError;

fn read_u32(buf: &[u8], pos: &mut usize) -> Result<u32, CompileError> {
    let end = pos.checked_add(4).ok_or_else(|| {
        CompileError::InvalidGrammar("unexpected EOF in precompiled grammar".into())
    })?;
    let slice = buf.get(*pos..end).ok_or_else(|| {
        CompileError::InvalidGrammar("unexpected EOF in precompiled grammar".into())
    })?;
    *pos = end;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u32_vec(buf: &[u8], pos: &mut usize, count: usize) -> Result<Vec<u32>, CompileError> {
    let byte_len = count
        .checked_mul(4)
        .ok_or_else(|| CompileError::InvalidGrammar("table size overflow".into()))?;
    let end = pos.checked_add(byte_len).ok_or_else(|| {
        CompileError::InvalidGrammar("unexpected EOF in precompiled grammar".into())
    })?;
    let slice = buf.get(*pos..end).ok_or_else(|| {
        CompileError::InvalidGrammar("unexpected EOF in precompiled grammar".into())
    })?;
    *pos = end;
    Ok(slice
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_le_bytes)
        .collect())
}

fn read_i32_vec(buf: &[u8], pos: &mut usize, count: usize) -> Result<Vec<i32>, CompileError> {
    let byte_len = count
        .checked_mul(4)
        .ok_or_else(|| CompileError::InvalidGrammar("table size overflow".into()))?;
    let end = pos.checked_add(byte_len).ok_or_else(|| {
        CompileError::InvalidGrammar("unexpected EOF in precompiled grammar".into())
    })?;
    let slice = buf.get(*pos..end).ok_or_else(|| {
        CompileError::InvalidGrammar("unexpected EOF in precompiled grammar".into())
    })?;
    *pos = end;
    Ok(slice
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(i32::from_le_bytes)
        .collect())
}

impl OwnedGrammar {
    /// Serializes compiled lexer, parser, symbol, and optional mode tables into a
    /// compact little-endian binary image (`IRONOAK1`) for zero-compilation loading.
    pub fn to_bytes(&self) -> Vec<u8> {
        let abi = self.as_abi();
        let mode_count = self.context_abi.as_ref().map_or_else(
            || self.mode_abi.as_ref().map_or(0, |m| m.mode_count),
            |context| context.modes.mode_count,
        );

        // Pre-compute exact serialized byte length to eliminate intermediate reallocations.
        let mut exact_bytes = 8 + 10 * 4;
        exact_bytes += self.symbol_ids.len() * 4;
        exact_bytes += self._lex_transitions.len() * 4;
        exact_bytes += self._lex_accepts.len() * 4;
        exact_bytes += self._parse_actions.len() * 4;
        exact_bytes += self._parse_gotos.len() * 4;
        exact_bytes += self._productions.len() * 8;
        exact_bytes += self._symbol_flags.len() * 4;
        for name in &self._name_storage {
            exact_bytes += 4 + name.len();
        }
        if let (Some(starts), Some(actions)) = (&self._mode_starts, &self._mode_actions) {
            exact_bytes += starts.len() * 4 + actions.len() * 8;
        }
        if self.context_abi.is_some() {
            exact_bytes += 4
                + self._classifiers.len() * 4
                + self._reduction_actions.len() * 16
                + self._scope_actions.len() * 4;
        }
        if self.ambiguity_abi.is_some() {
            exact_bytes += 8
                + self._conflict_lookup.len() * 4
                + self._conflicts.len() * 16
                + self._choices.len() * 4;
        }
        if let Some(alternatives) = &self._prefix_alternatives {
            exact_bytes += alternatives.len() * 8;
        }

        let mut out = Vec::with_capacity(exact_bytes);
        out.extend_from_slice(b"IRONOAK1");
        for field in [
            abi.abi_version,
            abi.symbol_count,
            abi.terminal_count,
            abi.nonterminal_count,
            abi.state_count,
            abi.production_count,
            abi.lexer_state_count,
            abi.start_symbol,
            mode_count,
            self.symbol_ids.len() as u32,
        ] {
            out.extend_from_slice(&field.to_le_bytes());
        }
        for &id in &self.symbol_ids {
            out.extend_from_slice(&id.to_le_bytes());
        }
        for &t in &self._lex_transitions {
            out.extend_from_slice(&t.to_le_bytes());
        }
        for &a in &self._lex_accepts {
            out.extend_from_slice(&a.to_le_bytes());
        }
        for &a in &self._parse_actions {
            out.extend_from_slice(&a.to_le_bytes());
        }
        for &g in &self._parse_gotos {
            out.extend_from_slice(&g.to_le_bytes());
        }
        for p in &self._productions {
            out.extend_from_slice(&p.lhs.to_le_bytes());
            out.extend_from_slice(&p.rhs_len.to_le_bytes());
        }
        for &f in &self._symbol_flags {
            out.extend_from_slice(&f.to_le_bytes());
        }
        for name in &self._name_storage {
            out.extend_from_slice(&(name.len() as u32).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
        }
        if let (Some(starts), Some(actions)) = (&self._mode_starts, &self._mode_actions) {
            for &s in starts {
                out.extend_from_slice(&s.to_le_bytes());
            }
            for a in actions {
                out.extend_from_slice(&a.operation.to_le_bytes());
                out.extend_from_slice(&a.target.to_le_bytes());
            }
        }
        if let Some(context) = &self.context_abi {
            out.extend_from_slice(&context.classifier_count.to_le_bytes());
            for &id in &self._classifiers {
                out.extend_from_slice(&id.to_le_bytes());
            }
            for action in &self._reduction_actions {
                for value in [
                    action.operation,
                    action.child_index,
                    action.symbol,
                    action.count,
                ] {
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
            for &action in &self._scope_actions {
                out.extend_from_slice(&action.to_le_bytes());
            }
        }
        if let Some(ambiguity) = &self.ambiguity_abi {
            out.extend_from_slice(&ambiguity.conflict_count.to_le_bytes());
            out.extend_from_slice(&ambiguity.choice_count.to_le_bytes());
            for &entry in &self._conflict_lookup {
                out.extend_from_slice(&entry.to_le_bytes());
            }
            for cell in &self._conflicts {
                for value in [
                    cell.state,
                    cell.terminal,
                    cell.first_choice,
                    cell.choice_count,
                ] {
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
            for &choice in &self._choices {
                out.extend_from_slice(&choice.to_le_bytes());
            }
        }
        if let Some(alternatives) = &self._prefix_alternatives {
            for alternative in alternatives {
                out.extend_from_slice(&alternative.symbol.to_le_bytes());
                out.extend_from_slice(&alternative.prefix_bytes.to_le_bytes());
            }
        }
        out
    }

    /// Serializes compiled tables into a compact word-RLE compressed binary image
    /// (`IRONOAK2`) that [`OwnedGrammar::from_bytes`] decodes transparently.
    pub fn to_compressed_bytes(&self) -> Vec<u8> {
        let raw = self.to_bytes();
        let raw_len_u32 = u32::try_from(raw.len())
            .expect("serialized grammar image exceeds 4 GiB IRONOAK2 limit");
        let word_count = raw.len() / 4;
        let tail = &raw[word_count * 4..];
        let mut out = Vec::with_capacity(raw.len() / 8 + 32);
        out.extend_from_slice(b"IRONOAK2");
        out.extend_from_slice(&raw_len_u32.to_le_bytes());
        let word_at = |idx: usize| -> u32 {
            let b = &raw[idx * 4..idx * 4 + 4];
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        };
        let mut i = 0usize;
        while i < word_count {
            let val = word_at(i);
            let mut run = 1usize;
            while i + run < word_count && run < 0x7fff_ffff && word_at(i + run) == val {
                run += 1;
            }
            if run >= 3 {
                out.extend_from_slice(&(0x8000_0000u32 | (run as u32)).to_le_bytes());
                out.extend_from_slice(&val.to_le_bytes());
                i += run;
            } else {
                let lit_start = i;
                i += run;
                while i < word_count && (i - lit_start) < 0x7fff_ffff {
                    let v = word_at(i);
                    if i + 2 < word_count && word_at(i + 1) == v && word_at(i + 2) == v {
                        break;
                    }
                    i += 1;
                }
                let lit_len = (i - lit_start) as u32;
                out.extend_from_slice(&lit_len.to_le_bytes());
                out.extend_from_slice(&raw[lit_start * 4..i * 4]);
            }
        }
        out.extend_from_slice(tail);
        out
    }

    /// Deserializes a compiled grammar image produced by [`OwnedGrammar::to_bytes`]
    /// or [`OwnedGrammar::to_compressed_bytes`] without running NFA/DFA subset
    /// construction or canonical LR(1) closure.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CompileError> {
        if bytes.len() >= 12 && &bytes[..8] == b"IRONOAK2" {
            return Self::from_ir2_bytes(bytes);
        }
        Self::from_ir1_bytes(bytes)
    }

    /// Streaming zero-copy-intermediate decoder for word-RLE `IRONOAK2` images.
    ///
    /// Allocates sparse zero-dominated tables (`parse_actions`, `scope_actions`,
    /// `conflict_lookup`) via `vec![0; len]` (`calloc` copy-on-write zero pages) and
    /// skips `0x0000_0000` RLE runs in O(1) without touching or validating zero pages,
    /// while preserving exact bit-for-bit validation parity with [`Self::from_ir1_bytes`].
    fn from_ir2_bytes(bytes: &[u8]) -> Result<Self, CompileError> {
        let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
        let mut s = Ir2Stream::new(bytes)?;
        if s.remaining() < 48 {
            return Err(invalid("invalid or truncated precompiled grammar header"));
        }
        let mut magic = [0u8; 8];
        s.read_exact(&mut magic)?;
        // Disallow nested IRONOAK2 decompression to prevent recursive stack/memory bombs.
        if &magic != b"IRONOAK1" && &magic != b"ASASTG01" {
            return Err(invalid("invalid or truncated precompiled grammar header"));
        }
        let abi_version = s.read_u32()?;
        let symbol_count = s.read_u32()?;
        let terminal_count = s.read_u32()?;
        let nonterminal_count = s.read_u32()?;
        let state_count = s.read_u32()?;
        let production_count = s.read_u32()?;
        let lexer_state_count = s.read_u32()?;
        let start_symbol = s.read_u32()?;
        let mode_count = s.read_u32()?;
        let symbol_ids_len = s.read_u32()?;

        let expected_abi = match abi_version {
            ironoak_abi::ABI_VERSION if mode_count == 0 => ironoak_abi::ABI_VERSION,
            ironoak_abi::MODE_ABI_VERSION if mode_count != 0 => ironoak_abi::MODE_ABI_VERSION,
            ironoak_abi::CONTEXT_ABI_VERSION => ironoak_abi::CONTEXT_ABI_VERSION,
            ironoak_abi::AMBIGUITY_ABI_VERSION => ironoak_abi::AMBIGUITY_ABI_VERSION,
            ironoak_abi::PREFIX_ABI_VERSION => ironoak_abi::PREFIX_ABI_VERSION,
            _ => 0,
        };
        if abi_version != expected_abi
            || terminal_count < 2
            || nonterminal_count == 0
            || state_count == 0
            || lexer_state_count == 0
            || terminal_count.checked_add(nonterminal_count) != Some(symbol_count)
            || symbol_ids_len != symbol_count
            || start_symbol < terminal_count
            || start_symbol >= symbol_count
            || mode_count > ironoak_abi::MAX_LEXER_MODES
        {
            return Err(invalid(
                "precompiled grammar header metadata is inconsistent",
            ));
        }

        let mode_words = (terminal_count as usize)
            .checked_mul(2)
            .and_then(|n| n.checked_add(1))
            .and_then(|n| (mode_count as usize).checked_mul(n))
            .ok_or_else(|| invalid("table size overflow"))?;
        let table_bytes = (symbol_ids_len as usize)
            .checked_add(
                (lexer_state_count as usize)
                    .checked_mul(257)
                    .ok_or_else(|| invalid("table size overflow"))?,
            )
            .and_then(|n| {
                n.checked_add((state_count as usize).checked_mul(terminal_count as usize)?)
            })
            .and_then(|n| {
                n.checked_add((state_count as usize).checked_mul(nonterminal_count as usize)?)
            })
            .and_then(|n| n.checked_add((production_count as usize).checked_mul(2)?))
            .and_then(|n| n.checked_add((symbol_count as usize).checked_mul(2)?))
            .and_then(|n| n.checked_add(mode_words))
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| invalid("table size overflow"))?;
        if table_bytes > s.remaining() {
            return Err(invalid("truncated precompiled grammar tables"));
        }

        let symbol_ids = s.read_u32_vec(symbol_ids_len as usize)?;
        let lex_trans_len = (lexer_state_count as usize)
            .checked_mul(256)
            .ok_or_else(|| invalid("lexer transition count overflow"))?;
        let lex_transitions = s.read_filled_u32_vec(lex_trans_len, |val| {
            if val != ironoak_abi::NONE && val >= lexer_state_count {
                return Err(invalid("invalid lexer transition or accept table entry"));
            }
            Ok(())
        })?;
        let lex_accepts = s.read_u32_vec(lexer_state_count as usize)?;
        if lex_accepts[0] != ironoak_abi::NONE
            || lex_accepts
                .iter()
                .any(|&sym| sym != ironoak_abi::NONE && (sym < 2 || sym >= terminal_count))
        {
            return Err(invalid("invalid lexer transition or accept table entry"));
        }

        let terms_usize = terminal_count as usize;
        let actions_len = (state_count as usize)
            .checked_mul(terms_usize)
            .ok_or_else(|| invalid("parse action count overflow"))?;
        let parse_actions = s.read_sparse_i32_vec(actions_len, |start_idx, len, action| {
            if action == ironoak_abi::ACCEPT {
                if len != 1 || start_idx % terms_usize != 0 {
                    return Err(invalid("accept action on non-EOF terminal"));
                }
            } else if action > 0 {
                let col = start_idx % terms_usize;
                if col == 0 || len > terms_usize - col || (action as u32) > state_count {
                    return Err(invalid("invalid shift action in parse table"));
                }
            } else if action == i32::MIN || action.unsigned_abs() > production_count {
                return Err(invalid("invalid reduce action in parse table"));
            }
            Ok(())
        })?;

        let gotos_len = (state_count as usize)
            .checked_mul(nonterminal_count as usize)
            .ok_or_else(|| invalid("parse goto count overflow"))?;
        let parse_gotos = s.read_filled_u32_vec(gotos_len, |target| {
            if target != ironoak_abi::NONE && target >= state_count {
                return Err(invalid("invalid goto or production table entry"));
            }
            Ok(())
        })?;

        let prod_count = production_count as usize;
        let mut productions = Vec::with_capacity(prod_count);
        for _ in 0..prod_count {
            let lhs = s.read_u32()?;
            let rhs_len = s.read_u32()?;
            if lhs < terminal_count || lhs >= symbol_count {
                return Err(invalid("invalid goto or production table entry"));
            }
            productions.push(Production { lhs, rhs_len });
        }

        let symbol_flags = s.read_u32_vec(symbol_count as usize)?;
        validate_symbol_flags(&symbol_flags, terms_usize)?;

        let mut name_storage = Vec::with_capacity(symbol_count as usize);
        let mut name_buf = Vec::new();
        for _ in 0..symbol_count {
            let len = s.read_u32()? as usize;
            if len > s.remaining() {
                return Err(invalid("unexpected EOF in symbol names"));
            }
            name_buf.resize(len, 0);
            s.read_exact(&mut name_buf)?;
            let name = std::str::from_utf8(&name_buf)
                .map_err(|_| invalid("symbol name is not valid UTF-8"))?;
            name_storage.push(Box::<str>::from(name));
        }

        let (mode_starts, mode_actions) = if mode_count == 0 {
            (None, None)
        } else {
            let starts = s.read_u32_vec(mode_count as usize)?;
            let mode_actions_len = (mode_count as usize)
                .checked_mul(terms_usize)
                .ok_or_else(|| invalid("mode action count overflow"))?;
            let mut actions = Vec::with_capacity(mode_actions_len);
            for _ in 0..mode_actions_len {
                let operation = s.read_u32()?;
                let target = s.read_u32()?;
                actions.push(ModeAction { operation, target });
            }
            validate_mode_tables(
                &starts,
                &actions,
                &lex_accepts,
                &symbol_flags,
                lexer_state_count,
                mode_count,
                terminal_count,
            )?;
            (
                Some(starts.into_boxed_slice()),
                Some(actions.into_boxed_slice()),
            )
        };

        let context_enabled = matches!(
            abi_version,
            ironoak_abi::CONTEXT_ABI_VERSION
                | ironoak_abi::AMBIGUITY_ABI_VERSION
                | ironoak_abi::PREFIX_ABI_VERSION
        );
        let mut has_context_actions = false;
        let (classifiers, reductions, scope_actions) = if context_enabled {
            let classifier_count = s.read_u32()? as usize;
            let scope_count = actions_len;
            let needed = classifier_count
                .checked_add(
                    prod_count
                        .checked_mul(4)
                        .ok_or_else(|| invalid("context metadata size overflow"))?,
                )
                .and_then(|n| n.checked_add(scope_count))
                .and_then(|n| n.checked_mul(4))
                .ok_or_else(|| invalid("context metadata size overflow"))?;
            if needed > s.remaining() {
                return Err(invalid("truncated context metadata"));
            }
            let classifiers = s.read_u32_vec(classifier_count)?;
            let mut reductions = Vec::with_capacity(prod_count);
            for _ in 0..prod_count {
                let operation = s.read_u32()?;
                let child_index = s.read_u32()?;
                let symbol = s.read_u32()?;
                let count = s.read_u32()?;
                if operation != ironoak_abi::REDUCE_NONE {
                    has_context_actions = true;
                }
                reductions.push(ReductionAction {
                    operation,
                    child_index,
                    symbol,
                    count,
                });
            }
            validate_classifiers_and_reductions(
                &classifiers,
                &reductions,
                &productions,
                &symbol_flags,
                terminal_count,
            )?;
            let scope_actions = s.read_sparse_u32_vec(scope_count, |start_idx, len, _event| {
                has_context_actions = true;
                for &action in &parse_actions[start_idx..start_idx + len] {
                    if action <= 0 || action == ironoak_abi::ACCEPT {
                        return Err(invalid("scope action is not attached to a shift"));
                    }
                }
                Ok(())
            })?;
            (
                Some(classifiers.into_boxed_slice()),
                Some(reductions.into_boxed_slice()),
                Some(scope_actions.into_boxed_slice()),
            )
        } else {
            (None, None, None)
        };

        let ambiguity_enabled = matches!(
            abi_version,
            ironoak_abi::AMBIGUITY_ABI_VERSION | ironoak_abi::PREFIX_ABI_VERSION
        );
        let (conflict_lookup, conflicts, choices) = if ambiguity_enabled {
            let conflict_count = s.read_u32()? as usize;
            let choice_count = s.read_u32()? as usize;
            let lookup_len = actions_len;
            let needed = lookup_len
                .checked_add(
                    conflict_count
                        .checked_mul(4)
                        .ok_or_else(|| invalid("ambiguity conflict table size overflow"))?,
                )
                .and_then(|n| n.checked_add(choice_count))
                .and_then(|n| n.checked_mul(4))
                .ok_or_else(|| invalid("ambiguity table size overflow"))?;
            if needed > s.remaining() {
                return Err(invalid("truncated ambiguity metadata"));
            }
            let mut non_zero_lookup = 0usize;
            let lookup = s.read_sparse_u32_vec(lookup_len, |_start_idx, len, _val| {
                non_zero_lookup += len;
                Ok(())
            })?;
            let mut conflicts = Vec::with_capacity(conflict_count);
            for _ in 0..conflict_count {
                let state = s.read_u32()?;
                let terminal = s.read_u32()?;
                let first_choice = s.read_u32()?;
                let choice_count = s.read_u32()?;
                conflicts.push(ConflictCell {
                    state,
                    terminal,
                    first_choice,
                    choice_count,
                });
            }
            let choices = s.read_i32_vec(choice_count)?;
            if classifiers.is_none() || reductions.is_none() || scope_actions.is_none() {
                return Err(invalid("missing ABI4 metadata"));
            }
            validate_ambiguity_cells(
                abi_version,
                state_count,
                terminal_count,
                production_count,
                &parse_actions,
                &lookup,
                non_zero_lookup,
                &conflicts,
                &choices,
            )?;
            (
                Some(lookup.into_boxed_slice()),
                Some(conflicts.into_boxed_slice()),
                Some(choices.into_boxed_slice()),
            )
        } else {
            (None, None, None)
        };

        let prefix_alternatives = if abi_version == ironoak_abi::PREFIX_ABI_VERSION {
            let needed = terms_usize
                .checked_mul(8)
                .ok_or_else(|| invalid("prefix map size overflow"))?;
            if needed > s.remaining() {
                return Err(invalid("truncated prefix map"));
            }
            let mut alternatives = Vec::with_capacity(terms_usize);
            for _ in 0..terms_usize {
                let symbol = s.read_u32()?;
                let prefix_bytes = s.read_u32()?;
                alternatives.push(PrefixAlternative {
                    symbol,
                    prefix_bytes,
                });
            }
            validate_prefix_alternatives(
                &alternatives,
                &symbol_flags,
                classifiers
                    .as_deref()
                    .ok_or_else(|| invalid("missing ABI5 classifiers"))?,
                reductions
                    .as_deref()
                    .ok_or_else(|| invalid("missing ABI5 reduction actions"))?,
                mode_actions.as_deref(),
            )?;
            Some(alternatives.into_boxed_slice())
        } else {
            None
        };

        s.finish()?;

        Ok(Self::assemble(GrammarParts {
            abi_version,
            symbol_count,
            terminal_count,
            nonterminal_count,
            state_count,
            start_symbol,
            mode_count,
            context_enabled,
            ambiguity_enabled,
            symbol_ids: symbol_ids.into_boxed_slice(),
            lex_transitions: lex_transitions.into_boxed_slice(),
            lex_accepts: lex_accepts.into_boxed_slice(),
            parse_actions: parse_actions.into_boxed_slice(),
            parse_gotos: parse_gotos.into_boxed_slice(),
            productions: productions.into_boxed_slice(),
            symbol_flags: symbol_flags.into_boxed_slice(),
            name_storage: name_storage.into_boxed_slice(),
            mode_starts,
            mode_actions,
            classifiers: classifiers.unwrap_or_default(),
            reduction_actions: reductions.unwrap_or_default(),
            scope_actions: scope_actions.unwrap_or_default(),
            conflict_lookup: conflict_lookup.unwrap_or_default(),
            conflicts: conflicts.unwrap_or_default(),
            choices: choices.unwrap_or_default(),
            prefix_alternatives,
            has_context_actions,
        }))
    }

    fn from_ir1_bytes(bytes: &[u8]) -> Result<Self, CompileError> {
        let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
        if bytes.len() < 48 || (&bytes[..8] != b"IRONOAK1" && &bytes[..8] != b"ASASTG01") {
            return Err(invalid("invalid or truncated precompiled grammar header"));
        }
        let mut cursor = 8usize;
        let abi_version = read_u32(bytes, &mut cursor)?;
        let symbol_count = read_u32(bytes, &mut cursor)?;
        let terminal_count = read_u32(bytes, &mut cursor)?;
        let nonterminal_count = read_u32(bytes, &mut cursor)?;
        let state_count = read_u32(bytes, &mut cursor)?;
        let production_count = read_u32(bytes, &mut cursor)?;
        let lexer_state_count = read_u32(bytes, &mut cursor)?;
        let start_symbol = read_u32(bytes, &mut cursor)?;
        let mode_count = read_u32(bytes, &mut cursor)?;
        let symbol_ids_len = read_u32(bytes, &mut cursor)?;

        let expected_abi = match abi_version {
            ironoak_abi::ABI_VERSION if mode_count == 0 => ironoak_abi::ABI_VERSION,
            ironoak_abi::MODE_ABI_VERSION if mode_count != 0 => ironoak_abi::MODE_ABI_VERSION,
            ironoak_abi::CONTEXT_ABI_VERSION => ironoak_abi::CONTEXT_ABI_VERSION,
            ironoak_abi::AMBIGUITY_ABI_VERSION => ironoak_abi::AMBIGUITY_ABI_VERSION,
            ironoak_abi::PREFIX_ABI_VERSION => ironoak_abi::PREFIX_ABI_VERSION,
            _ => 0,
        };
        if abi_version != expected_abi
            || terminal_count < 2
            || nonterminal_count == 0
            || state_count == 0
            || lexer_state_count == 0
            || terminal_count.checked_add(nonterminal_count) != Some(symbol_count)
            || symbol_ids_len != symbol_count
            || start_symbol < terminal_count
            || start_symbol >= symbol_count
            || mode_count > ironoak_abi::MAX_LEXER_MODES
        {
            return Err(invalid(
                "precompiled grammar header metadata is inconsistent",
            ));
        }

        let mode_words = (terminal_count as usize)
            .checked_mul(2)
            .and_then(|n| n.checked_add(1))
            .and_then(|n| (mode_count as usize).checked_mul(n))
            .ok_or_else(|| invalid("table size overflow"))?;
        let table_words = (symbol_ids_len as usize)
            .checked_add(
                (lexer_state_count as usize)
                    .checked_mul(257)
                    .ok_or_else(|| invalid("table size overflow"))?,
            )
            .and_then(|n| {
                n.checked_add((state_count as usize).checked_mul(terminal_count as usize)?)
            })
            .and_then(|n| {
                n.checked_add((state_count as usize).checked_mul(nonterminal_count as usize)?)
            })
            .and_then(|n| n.checked_add((production_count as usize).checked_mul(2)?))
            .and_then(|n| n.checked_add((symbol_count as usize).checked_mul(2)?))
            .and_then(|n| n.checked_add(mode_words))
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| invalid("table size overflow"))?;
        if table_words > bytes.len().saturating_sub(cursor) {
            return Err(invalid("truncated precompiled grammar tables"));
        }

        let symbol_ids = read_u32_vec(bytes, &mut cursor, symbol_ids_len as usize)?;
        let lex_trans_len = (lexer_state_count as usize)
            .checked_mul(256)
            .ok_or_else(|| invalid("lexer transition count overflow"))?;
        let lex_transitions = read_u32_vec(bytes, &mut cursor, lex_trans_len)?;
        let lex_accepts = read_u32_vec(bytes, &mut cursor, lexer_state_count as usize)?;
        let actions_len = (state_count as usize)
            .checked_mul(terminal_count as usize)
            .ok_or_else(|| invalid("parse action count overflow"))?;
        let parse_actions = read_i32_vec(bytes, &mut cursor, actions_len)?;
        let gotos_len = (state_count as usize)
            .checked_mul(nonterminal_count as usize)
            .ok_or_else(|| invalid("parse goto count overflow"))?;
        let parse_gotos = read_u32_vec(bytes, &mut cursor, gotos_len)?;

        let prod_byte_len = (production_count as usize)
            .checked_mul(8)
            .ok_or_else(|| invalid("production count overflow"))?;
        let prod_end = cursor
            .checked_add(prod_byte_len)
            .ok_or_else(|| invalid("unexpected EOF in productions"))?;
        let prod_slice = bytes
            .get(cursor..prod_end)
            .ok_or_else(|| invalid("unexpected EOF in productions"))?;
        cursor = prod_end;
        let productions: Vec<Production> = prod_slice
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| Production {
                lhs: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                rhs_len: u32::from_le_bytes([c[4], c[5], c[6], c[7]]),
            })
            .collect();

        let symbol_flags = read_u32_vec(bytes, &mut cursor, symbol_count as usize)?;
        let mut name_storage = Vec::with_capacity(symbol_count as usize);
        for _ in 0..symbol_count {
            let len = read_u32(bytes, &mut cursor)? as usize;
            let end = cursor
                .checked_add(len)
                .ok_or_else(|| invalid("symbol name length overflow"))?;
            let raw = bytes
                .get(cursor..end)
                .ok_or_else(|| invalid("unexpected EOF in symbol names"))?;
            cursor = end;
            let s =
                std::str::from_utf8(raw).map_err(|_| invalid("symbol name is not valid UTF-8"))?;
            name_storage.push(Box::<str>::from(s));
        }

        let (mode_starts, mode_actions) = if mode_count == 0 {
            (None, None)
        } else {
            let starts = read_u32_vec(bytes, &mut cursor, mode_count as usize)?;
            let mode_actions_len = (mode_count as usize)
                .checked_mul(terminal_count as usize)
                .ok_or_else(|| invalid("mode action count overflow"))?;
            let ma_byte_len = mode_actions_len
                .checked_mul(8)
                .ok_or_else(|| invalid("mode action byte length overflow"))?;
            let ma_end = cursor
                .checked_add(ma_byte_len)
                .ok_or_else(|| invalid("unexpected EOF in mode actions"))?;
            let ma_slice = bytes
                .get(cursor..ma_end)
                .ok_or_else(|| invalid("unexpected EOF in mode actions"))?;
            cursor = ma_end;
            let actions: Vec<ModeAction> = ma_slice
                .as_chunks::<8>()
                .0
                .iter()
                .map(|c| ModeAction {
                    operation: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                    target: u32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                })
                .collect();
            (
                Some(starts.into_boxed_slice()),
                Some(actions.into_boxed_slice()),
            )
        };

        // Validate core lexer, parser, symbol, production, and mode tables unconditionally.
        if lex_transitions
            .iter()
            .any(|&target| target != ironoak_abi::NONE && target >= lexer_state_count)
            || lex_accepts[0] != ironoak_abi::NONE
            || lex_accepts
                .iter()
                .any(|&sym| sym != ironoak_abi::NONE && (sym < 2 || sym >= terminal_count))
        {
            return Err(invalid("invalid lexer transition or accept table entry"));
        }

        // Row-by-row chunks_exact validation avoids millions of `% terms_usize` integer divisions.
        let terms_usize = terminal_count as usize;
        for row in parse_actions.chunks_exact(terms_usize) {
            let eof_action = row[0];
            if eof_action != 0 && eof_action != ironoak_abi::ACCEPT {
                if eof_action > 0 {
                    return Err(invalid("invalid shift action in parse table"));
                }
                if eof_action == i32::MIN || eof_action.unsigned_abs() > production_count {
                    return Err(invalid("invalid reduce action in parse table"));
                }
            }
            for &action in &row[1..] {
                if action == 0 {
                    continue;
                }
                if action == ironoak_abi::ACCEPT {
                    return Err(invalid("accept action on non-EOF terminal"));
                }
                if action > 0 {
                    if (action as u32) > state_count {
                        return Err(invalid("invalid shift action in parse table"));
                    }
                } else if action == i32::MIN || action.unsigned_abs() > production_count {
                    return Err(invalid("invalid reduce action in parse table"));
                }
            }
        }
        if parse_gotos
            .iter()
            .any(|&target| target != ironoak_abi::NONE && target >= state_count)
            || productions
                .iter()
                .any(|p| p.lhs < terminal_count || p.lhs >= symbol_count)
        {
            return Err(invalid("invalid goto or production table entry"));
        }

        let mut layout_counts = [0u32; 3];
        for (idx, &flags) in symbol_flags.iter().enumerate() {
            let special = flags & !(ironoak_abi::SYMBOL_NAMED | ironoak_abi::SYMBOL_SKIP);
            let reserved_or_nt = idx < 2 || idx >= terms_usize;
            if flags & !ironoak_abi::SYMBOL_FLAGS != 0
                || ((special != 0 || flags & ironoak_abi::SYMBOL_SKIP != 0) && reserved_or_nt)
                || (special != 0 && flags & ironoak_abi::SYMBOL_SKIP != 0)
                || special.count_ones() > 1
            {
                return Err(invalid("invalid symbol flags in precompiled grammar"));
            }
            if flags & ironoak_abi::SYMBOL_NEWLINE != 0 {
                layout_counts[0] += 1;
            }
            if flags & ironoak_abi::SYMBOL_INDENT != 0 {
                layout_counts[1] += 1;
            }
            if flags & ironoak_abi::SYMBOL_DEDENT != 0 {
                layout_counts[2] += 1;
            }
        }
        if !(layout_counts == [0, 0, 0] || layout_counts == [1, 1, 1]) {
            return Err(invalid("incomplete layout symbol flags"));
        }

        if let (Some(starts), Some(actions)) = (&mode_starts, &mode_actions) {
            if starts
                .iter()
                .any(|&s| s >= lexer_state_count || lex_accepts[s as usize] != ironoak_abi::NONE)
            {
                return Err(invalid("invalid lexer mode start state"));
            }
            for row in actions.chunks_exact(terms_usize) {
                for (col, action) in row.iter().enumerate() {
                    let op = action.operation & ironoak_abi::MODE_OPERATION_MASK;
                    let prefix = action.operation >> ironoak_abi::MODE_PREFIX_SHIFT;
                    if col < 2 && (action.operation != 0 || action.target != 0) {
                        return Err(invalid("EOF/ERROR terminal cannot have a mode action"));
                    }
                    if op > ironoak_abi::MODE_BEGIN
                        || (col < 2 && prefix != 0)
                        || (matches!(op, ironoak_abi::MODE_PUSH | ironoak_abi::MODE_SWITCH)
                            && action.target >= mode_count)
                        || (op == ironoak_abi::MODE_ENTER
                            && ((action.target & 0xffff) >= mode_count
                                || (action.target >> 16) >= mode_count))
                        || (op == ironoak_abi::MODE_BEGIN && action.target > mode_count)
                        || (op == ironoak_abi::MODE_CAPTURE
                            && ((action.target & 0xe000_0000) != 0
                                || (action.target & 0xff) >= mode_count
                                || ((action.target >> 8) & 0xffff) < 2
                                || ((action.target >> 8) & 0xffff) >= terminal_count
                                || symbol_flags[((action.target >> 8) & 0xffff) as usize]
                                    & ironoak_abi::SYMBOL_SKIP
                                    != 0))
                        || (!matches!(
                            op,
                            ironoak_abi::MODE_PUSH
                                | ironoak_abi::MODE_SWITCH
                                | ironoak_abi::MODE_ENTER
                                | ironoak_abi::MODE_CAPTURE
                                | ironoak_abi::MODE_BEGIN
                        ) && action.target != 0)
                    {
                        return Err(invalid("invalid lexer mode action in precompiled grammar"));
                    }
                }
            }
        }

        let context_enabled = matches!(
            abi_version,
            ironoak_abi::CONTEXT_ABI_VERSION
                | ironoak_abi::AMBIGUITY_ABI_VERSION
                | ironoak_abi::PREFIX_ABI_VERSION
        );
        let (classifiers, reductions, scope_actions) = if context_enabled {
            let classifier_count = read_u32(bytes, &mut cursor)? as usize;
            let scope_count = actions_len;
            let needed = classifier_count
                .checked_add(
                    (production_count as usize)
                        .checked_mul(4)
                        .ok_or_else(|| invalid("context metadata size overflow"))?,
                )
                .and_then(|n| n.checked_add(scope_count))
                .and_then(|n| n.checked_mul(4))
                .ok_or_else(|| invalid("context metadata size overflow"))?;
            if needed > bytes.len().saturating_sub(cursor) {
                return Err(invalid("truncated context metadata"));
            }
            let classifiers = read_u32_vec(bytes, &mut cursor, classifier_count)?;
            let red_bytes = (production_count as usize)
                .checked_mul(16)
                .ok_or_else(|| invalid("reduction action size overflow"))?;
            let red_end = cursor
                .checked_add(red_bytes)
                .ok_or_else(|| invalid("truncated context metadata"))?;
            let red_slice = bytes
                .get(cursor..red_end)
                .ok_or_else(|| invalid("truncated context metadata"))?;
            cursor = red_end;
            let reductions: Vec<ReductionAction> = red_slice
                .as_chunks::<16>()
                .0
                .iter()
                .map(|c| ReductionAction {
                    operation: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                    child_index: u32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                    symbol: u32::from_le_bytes([c[8], c[9], c[10], c[11]]),
                    count: u32::from_le_bytes([c[12], c[13], c[14], c[15]]),
                })
                .collect();
            let scope_actions = read_u32_vec(bytes, &mut cursor, scope_count)?;
            (
                Some(classifiers.into_boxed_slice()),
                Some(reductions.into_boxed_slice()),
                Some(scope_actions.into_boxed_slice()),
            )
        } else {
            (None, None, None)
        };

        let ambiguity_enabled = matches!(
            abi_version,
            ironoak_abi::AMBIGUITY_ABI_VERSION | ironoak_abi::PREFIX_ABI_VERSION
        );
        let (conflict_lookup, conflicts, choices) = if ambiguity_enabled {
            let conflict_count = read_u32(bytes, &mut cursor)? as usize;
            let choice_count = read_u32(bytes, &mut cursor)? as usize;
            let lookup_len = actions_len;
            let needed = lookup_len
                .checked_add(
                    conflict_count
                        .checked_mul(4)
                        .ok_or_else(|| invalid("ambiguity conflict table size overflow"))?,
                )
                .and_then(|n| n.checked_add(choice_count))
                .and_then(|n| n.checked_mul(4))
                .ok_or_else(|| invalid("ambiguity table size overflow"))?;
            if needed > bytes.len().saturating_sub(cursor) {
                return Err(invalid("truncated ambiguity metadata"));
            }
            let lookup = read_u32_vec(bytes, &mut cursor, lookup_len)?;
            let cell_bytes = conflict_count
                .checked_mul(16)
                .ok_or_else(|| invalid("ambiguity conflict table size overflow"))?;
            let cell_end = cursor
                .checked_add(cell_bytes)
                .ok_or_else(|| invalid("truncated ambiguity metadata"))?;
            let cell_slice = bytes
                .get(cursor..cell_end)
                .ok_or_else(|| invalid("truncated ambiguity metadata"))?;
            cursor = cell_end;
            let conflicts: Vec<ConflictCell> = cell_slice
                .as_chunks::<16>()
                .0
                .iter()
                .map(|c| ConflictCell {
                    state: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                    terminal: u32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                    first_choice: u32::from_le_bytes([c[8], c[9], c[10], c[11]]),
                    choice_count: u32::from_le_bytes([c[12], c[13], c[14], c[15]]),
                })
                .collect();
            let choices = read_i32_vec(bytes, &mut cursor, choice_count)?;
            (
                Some(lookup.into_boxed_slice()),
                Some(conflicts.into_boxed_slice()),
                Some(choices.into_boxed_slice()),
            )
        } else {
            (None, None, None)
        };

        let prefix_alternatives = if abi_version == ironoak_abi::PREFIX_ABI_VERSION {
            let needed = (terminal_count as usize)
                .checked_mul(8)
                .ok_or_else(|| invalid("prefix map size overflow"))?;
            if needed > bytes.len().saturating_sub(cursor) {
                return Err(invalid("truncated prefix map"));
            }
            let end = cursor + needed;
            let slice = &bytes[cursor..end];
            cursor = end;
            let alternatives: Vec<PrefixAlternative> = slice
                .as_chunks::<8>()
                .0
                .iter()
                .map(|c| PrefixAlternative {
                    symbol: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                    prefix_bytes: u32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                })
                .collect();
            Some(alternatives.into_boxed_slice())
        } else {
            None
        };

        if let (Some(classifiers), Some(reductions)) = (&classifiers, &reductions) {
            let unique_classifiers: BTreeSet<_> = classifiers.iter().copied().collect();
            if unique_classifiers.len() != classifiers.len()
                || classifiers.iter().any(|&id| {
                    id < 2
                        || id >= terminal_count
                        || symbol_flags[id as usize] & ironoak_abi::SYMBOL_SKIP != 0
                })
                || reductions.iter().zip(productions.iter()).any(
                    |(action, production)| match action.operation {
                        ironoak_abi::REDUCE_NONE => {
                            action.child_index != 0 || action.symbol != 0 || action.count != 0
                        }
                        ironoak_abi::REDUCE_BIND => {
                            action.child_index >= production.rhs_len
                                || action.symbol < 2
                                || action.symbol >= terminal_count
                                || symbol_flags[action.symbol as usize] & ironoak_abi::SYMBOL_SKIP
                                    != 0
                                || action.count != 0
                        }
                        ironoak_abi::REDUCE_POP => {
                            action.count == 0
                                || action.count > u16::MAX as u32
                                || action.child_index != 0
                                || action.symbol != 0
                        }
                        _ => true,
                    },
                )
            {
                return Err(invalid("invalid context metadata entry"));
            }
            let scope_actions = scope_actions
                .as_ref()
                .ok_or_else(|| invalid("missing ABI3 scope table"))?;
            if scope_actions
                .iter()
                .zip(parse_actions.iter())
                .any(|(&event, &action)| {
                    event != 0 && (action <= 0 || action == ironoak_abi::ACCEPT)
                })
            {
                return Err(invalid("scope action is not attached to a shift"));
            }
        }

        // O(1)-extra-memory validation of ABI4/ABI5 conflict_lookup via shared validator.
        if ambiguity_enabled {
            let (Some(_), Some(_), Some(_), Some(lookup), Some(conflicts), Some(choices)) = (
                &classifiers,
                &reductions,
                &scope_actions,
                &conflict_lookup,
                &conflicts,
                &choices,
            ) else {
                return Err(invalid("missing ABI4 metadata"));
            };
            let non_zero_lookup = lookup.iter().filter(|&&v| v != 0).count();
            validate_ambiguity_cells(
                abi_version,
                state_count,
                terminal_count,
                production_count,
                &parse_actions,
                lookup,
                non_zero_lookup,
                conflicts,
                choices,
            )?;
        }

        if let Some(alternatives) = &prefix_alternatives {
            validate_prefix_alternatives(
                alternatives,
                &symbol_flags,
                classifiers
                    .as_deref()
                    .ok_or_else(|| invalid("missing ABI5 classifiers"))?,
                reductions
                    .as_deref()
                    .ok_or_else(|| invalid("missing ABI5 reduction actions"))?,
                mode_actions.as_deref(),
            )?;
        }
        if cursor != bytes.len() {
            return Err(invalid("trailing bytes in precompiled grammar"));
        }

        let has_context_actions = context_enabled
            && (reductions
                .as_ref()
                .is_some_and(|r| r.iter().any(|a| a.operation != ironoak_abi::REDUCE_NONE))
                || scope_actions
                    .as_ref()
                    .is_some_and(|s| s.iter().any(|&a| a != 0)));

        Ok(Self::assemble(GrammarParts {
            abi_version,
            symbol_count,
            terminal_count,
            nonterminal_count,
            state_count,
            start_symbol,
            mode_count,
            context_enabled,
            ambiguity_enabled,
            symbol_ids: symbol_ids.into_boxed_slice(),
            lex_transitions: lex_transitions.into_boxed_slice(),
            lex_accepts: lex_accepts.into_boxed_slice(),
            parse_actions: parse_actions.into_boxed_slice(),
            parse_gotos: parse_gotos.into_boxed_slice(),
            productions: productions.into_boxed_slice(),
            symbol_flags: symbol_flags.into_boxed_slice(),
            name_storage: name_storage.into_boxed_slice(),
            mode_starts,
            mode_actions,
            classifiers: classifiers.unwrap_or_default(),
            reduction_actions: reductions.unwrap_or_default(),
            scope_actions: scope_actions.unwrap_or_default(),
            conflict_lookup: conflict_lookup.unwrap_or_default(),
            conflicts: conflicts.unwrap_or_default(),
            choices: choices.unwrap_or_default(),
            prefix_alternatives,
            has_context_actions,
        }))
    }
}

struct Ir2Stream<'a> {
    bytes: &'a [u8],
    pos: usize,
    raw_len: usize,
    raw_pos: usize,
    word_target: usize,
    words_decoded: usize,
    seg_is_repeat: bool,
    seg_val: u32,
    seg_words_rem: usize,
    seg_lit_pos: usize,
    carry: [u8; 4],
    carry_pos: usize,
    carry_len: usize,
}

impl<'a> Ir2Stream<'a> {
    fn new(bytes: &'a [u8]) -> Result<Self, CompileError> {
        const MAX_IR2_RAW_BYTES: usize = 128 * 1024 * 1024;
        const MAX_IR2_EXPANSION: usize = 1024;
        const IR2_EXPANSION_FLOOR: usize = 1024 * 1024;
        let raw_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let max_allowed = bytes
            .len()
            .saturating_mul(MAX_IR2_EXPANSION)
            .max(IR2_EXPANSION_FLOOR);
        if raw_len > MAX_IR2_RAW_BYTES || raw_len > max_allowed {
            return Err(CompileError::InvalidGrammar(
                "compressed grammar image exceeds size limit".into(),
            ));
        }
        Ok(Self {
            bytes,
            pos: 12,
            raw_len,
            raw_pos: 0,
            word_target: raw_len / 4,
            words_decoded: 0,
            seg_is_repeat: false,
            seg_val: 0,
            seg_words_rem: 0,
            seg_lit_pos: 0,
            carry: [0; 4],
            carry_pos: 0,
            carry_len: 0,
        })
    }

    #[inline]
    fn remaining(&self) -> usize {
        self.raw_len - self.raw_pos
    }

    #[inline]
    fn is_aligned(&self) -> bool {
        self.carry_pos == self.carry_len
    }

    fn refill_segment(&mut self) -> Result<(), CompileError> {
        let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
        if self.words_decoded >= self.word_target {
            return Err(invalid("unexpected EOF in compressed grammar"));
        }
        let tag_end = self
            .pos
            .checked_add(4)
            .ok_or_else(|| invalid("compressed grammar tag overflow"))?;
        let tag_bytes = self
            .bytes
            .get(self.pos..tag_end)
            .ok_or_else(|| invalid("truncated compressed grammar tag"))?;
        self.pos = tag_end;
        let tag = u32::from_le_bytes([tag_bytes[0], tag_bytes[1], tag_bytes[2], tag_bytes[3]]);
        let count = (tag & 0x7fff_ffff) as usize;
        let next_words = self
            .words_decoded
            .checked_add(count)
            .ok_or_else(|| invalid("compressed grammar run overflow"))?;
        if count == 0 || next_words > self.word_target {
            return Err(invalid("invalid compressed grammar run length"));
        }
        if tag & 0x8000_0000 != 0 {
            let val_end = self
                .pos
                .checked_add(4)
                .ok_or_else(|| invalid("compressed repeat value overflow"))?;
            let val_bytes = self
                .bytes
                .get(self.pos..val_end)
                .ok_or_else(|| invalid("truncated compressed grammar repeat value"))?;
            self.pos = val_end;
            self.seg_is_repeat = true;
            self.seg_val =
                u32::from_le_bytes([val_bytes[0], val_bytes[1], val_bytes[2], val_bytes[3]]);
            self.seg_words_rem = count;
        } else {
            let byte_len = count
                .checked_mul(4)
                .ok_or_else(|| invalid("compressed literal overflow"))?;
            let lit_end = self
                .pos
                .checked_add(byte_len)
                .ok_or_else(|| invalid("compressed literal end overflow"))?;
            if lit_end > self.bytes.len() {
                return Err(invalid("truncated compressed grammar literal"));
            }
            self.seg_is_repeat = false;
            self.seg_lit_pos = self.pos;
            self.pos = lit_end;
            self.seg_words_rem = count;
        }
        self.words_decoded = next_words;
        Ok(())
    }

    #[inline]
    fn next_rle_word(&mut self) -> Result<u32, CompileError> {
        if self.seg_words_rem == 0 {
            self.refill_segment()?;
        }
        self.seg_words_rem -= 1;
        if self.seg_is_repeat {
            Ok(self.seg_val)
        } else {
            let p = self.seg_lit_pos;
            self.seg_lit_pos = p + 4;
            let b = &self.bytes[p..p + 4];
            Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        }
    }

    fn read_exact(&mut self, mut dst: &mut [u8]) -> Result<(), CompileError> {
        let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
        if dst.len() > self.remaining() {
            return Err(invalid("unexpected EOF in precompiled grammar"));
        }
        let total = dst.len();
        while !dst.is_empty() {
            let c_rem = self.carry_len - self.carry_pos;
            if c_rem > 0 {
                let take = c_rem.min(dst.len());
                dst[..take].copy_from_slice(&self.carry[self.carry_pos..self.carry_pos + take]);
                self.carry_pos += take;
                dst = &mut dst[take..];
                continue;
            }
            if self.seg_words_rem == 0 && self.words_decoded == self.word_target {
                let tail_len = self.raw_len % 4;
                if tail_len == 0 || dst.len() > tail_len {
                    return Err(invalid("unexpected EOF in precompiled grammar"));
                }
                let tail_end = self
                    .pos
                    .checked_add(tail_len)
                    .ok_or_else(|| invalid("compressed tail overflow"))?;
                let tail = self
                    .bytes
                    .get(self.pos..tail_end)
                    .ok_or_else(|| invalid("truncated compressed grammar tail"))?;
                self.pos = tail_end;
                self.carry[..tail_len].copy_from_slice(tail);
                self.carry_pos = 0;
                self.carry_len = tail_len;
                continue;
            }
            if dst.len() >= 4 {
                if self.seg_words_rem == 0 {
                    self.refill_segment()?;
                }
                let take_words = (dst.len() / 4).min(self.seg_words_rem);
                let take_bytes = take_words * 4;
                if self.seg_is_repeat {
                    let vb = self.seg_val.to_le_bytes();
                    dst[..take_bytes].as_chunks_mut::<4>().0.fill(vb);
                } else {
                    let p = self.seg_lit_pos;
                    dst[..take_bytes].copy_from_slice(&self.bytes[p..p + take_bytes]);
                    self.seg_lit_pos = p + take_bytes;
                }
                self.seg_words_rem -= take_words;
                dst = &mut dst[take_bytes..];
            } else {
                let word = self.next_rle_word()?;
                self.carry = word.to_le_bytes();
                self.carry_pos = 0;
                self.carry_len = 4;
            }
        }
        self.raw_pos += total;
        Ok(())
    }

    #[inline]
    fn read_u32(&mut self) -> Result<u32, CompileError> {
        if self.is_aligned() && self.remaining() >= 4 {
            let word = self.next_rle_word()?;
            self.raw_pos += 4;
            return Ok(word);
        }
        let mut buf = [0u8; 4];
        self.read_exact(&mut buf)?;
        Ok(u32::from_le_bytes(buf))
    }

    fn read_u32_vec(&mut self, count: usize) -> Result<Vec<u32>, CompileError> {
        self.read_filled_u32_vec(count, |_| Ok(()))
    }

    fn read_i32_vec(&mut self, count: usize) -> Result<Vec<i32>, CompileError> {
        let need_bytes = count
            .checked_mul(4)
            .ok_or_else(|| CompileError::InvalidGrammar("table size overflow".into()))?;
        if need_bytes > self.remaining() {
            return Err(CompileError::InvalidGrammar(
                "unexpected EOF in precompiled grammar".into(),
            ));
        }
        let mut out = Vec::with_capacity(count);
        if self.is_aligned() {
            let mut rem = count;
            while rem > 0 {
                if self.seg_words_rem == 0 {
                    self.refill_segment()?;
                }
                let take = rem.min(self.seg_words_rem);
                if self.seg_is_repeat {
                    out.resize(out.len() + take, self.seg_val as i32);
                } else {
                    let p = self.seg_lit_pos;
                    let slice = &self.bytes[p..p + take * 4];
                    out.extend(
                        slice
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .copied()
                            .map(i32::from_le_bytes),
                    );
                    self.seg_lit_pos = p + take * 4;
                }
                self.seg_words_rem -= take;
                self.raw_pos += take * 4;
                rem -= take;
            }
        } else {
            for _ in 0..count {
                out.push(self.read_u32()? as i32);
            }
        }
        Ok(out)
    }

    fn read_filled_u32_vec<F>(
        &mut self,
        count: usize,
        mut validate: F,
    ) -> Result<Vec<u32>, CompileError>
    where
        F: FnMut(u32) -> Result<(), CompileError>,
    {
        let need_bytes = count
            .checked_mul(4)
            .ok_or_else(|| CompileError::InvalidGrammar("table size overflow".into()))?;
        if need_bytes > self.remaining() {
            return Err(CompileError::InvalidGrammar(
                "unexpected EOF in precompiled grammar".into(),
            ));
        }
        let mut out = Vec::with_capacity(count);
        if self.is_aligned() {
            let mut rem = count;
            while rem > 0 {
                if self.seg_words_rem == 0 {
                    self.refill_segment()?;
                }
                let take = rem.min(self.seg_words_rem);
                if self.seg_is_repeat {
                    validate(self.seg_val)?;
                    out.resize(out.len() + take, self.seg_val);
                } else {
                    let p = self.seg_lit_pos;
                    let slice = &self.bytes[p..p + take * 4];
                    for &chunk in slice.as_chunks::<4>().0 {
                        let v = u32::from_le_bytes(chunk);
                        validate(v)?;
                        out.push(v);
                    }
                    self.seg_lit_pos = p + take * 4;
                }
                self.seg_words_rem -= take;
                self.raw_pos += take * 4;
                rem -= take;
            }
        } else {
            for _ in 0..count {
                let v = self.read_u32()?;
                validate(v)?;
                out.push(v);
            }
        }
        Ok(out)
    }

    fn read_sparse_u32_vec<F>(
        &mut self,
        count: usize,
        mut on_nonzero: F,
    ) -> Result<Vec<u32>, CompileError>
    where
        F: FnMut(usize, usize, u32) -> Result<(), CompileError>,
    {
        let need_bytes = count
            .checked_mul(4)
            .ok_or_else(|| CompileError::InvalidGrammar("table size overflow".into()))?;
        if need_bytes > self.remaining() {
            return Err(CompileError::InvalidGrammar(
                "unexpected EOF in precompiled grammar".into(),
            ));
        }
        // `vec![0u32; count]` uses OS calloc zero pages; zero RLE runs never fault them in!
        let mut out = vec![0u32; count];
        let mut idx = 0usize;
        while idx < count {
            if self.is_aligned() {
                if self.seg_words_rem == 0 {
                    self.refill_segment()?;
                }
                let take = (count - idx).min(self.seg_words_rem);
                if self.seg_is_repeat {
                    if self.seg_val != 0 {
                        on_nonzero(idx, take, self.seg_val)?;
                        out[idx..idx + take].fill(self.seg_val);
                    }
                } else {
                    let p = self.seg_lit_pos;
                    let slice = &self.bytes[p..p + take * 4];
                    for (k, &chunk) in slice.as_chunks::<4>().0.iter().enumerate() {
                        let v = u32::from_le_bytes(chunk);
                        if v != 0 {
                            on_nonzero(idx + k, 1, v)?;
                            out[idx + k] = v;
                        }
                    }
                    self.seg_lit_pos = p + take * 4;
                }
                self.seg_words_rem -= take;
                self.raw_pos += take * 4;
                idx += take;
            } else {
                // Unaligned zero-run fast path: if carry bytes are all zero and the next RLE
                // segment is a repeat of 0x0000_0000, emitting `take` zero words leaves the
                // exact same carry bytes intact while touching zero pages!
                if self.carry[self.carry_pos..self.carry_len]
                    .iter()
                    .all(|&b| b == 0)
                {
                    if self.seg_words_rem == 0 && self.words_decoded < self.word_target {
                        self.refill_segment()?;
                    }
                    if self.seg_is_repeat && self.seg_val == 0 && self.seg_words_rem > 0 {
                        let take = (count - idx).min(self.seg_words_rem);
                        self.seg_words_rem -= take;
                        self.raw_pos += take * 4;
                        idx += take;
                        continue;
                    }
                }
                let v = self.read_u32()?;
                if v != 0 {
                    on_nonzero(idx, 1, v)?;
                    out[idx] = v;
                }
                idx += 1;
            }
        }
        Ok(out)
    }

    fn read_sparse_i32_vec<F>(
        &mut self,
        count: usize,
        mut on_nonzero: F,
    ) -> Result<Vec<i32>, CompileError>
    where
        F: FnMut(usize, usize, i32) -> Result<(), CompileError>,
    {
        let need_bytes = count
            .checked_mul(4)
            .ok_or_else(|| CompileError::InvalidGrammar("table size overflow".into()))?;
        if need_bytes > self.remaining() {
            return Err(CompileError::InvalidGrammar(
                "unexpected EOF in precompiled grammar".into(),
            ));
        }
        let mut out = vec![0i32; count];
        let mut idx = 0usize;
        while idx < count {
            if self.is_aligned() {
                if self.seg_words_rem == 0 {
                    self.refill_segment()?;
                }
                let take = (count - idx).min(self.seg_words_rem);
                if self.seg_is_repeat {
                    if self.seg_val != 0 {
                        let v = self.seg_val as i32;
                        on_nonzero(idx, take, v)?;
                        out[idx..idx + take].fill(v);
                    }
                } else {
                    let p = self.seg_lit_pos;
                    let slice = &self.bytes[p..p + take * 4];
                    for (k, &chunk) in slice.as_chunks::<4>().0.iter().enumerate() {
                        let v = i32::from_le_bytes(chunk);
                        if v != 0 {
                            on_nonzero(idx + k, 1, v)?;
                            out[idx + k] = v;
                        }
                    }
                    self.seg_lit_pos = p + take * 4;
                }
                self.seg_words_rem -= take;
                self.raw_pos += take * 4;
                idx += take;
            } else {
                if self.carry[self.carry_pos..self.carry_len]
                    .iter()
                    .all(|&b| b == 0)
                {
                    if self.seg_words_rem == 0 && self.words_decoded < self.word_target {
                        self.refill_segment()?;
                    }
                    if self.seg_is_repeat && self.seg_val == 0 && self.seg_words_rem > 0 {
                        let take = (count - idx).min(self.seg_words_rem);
                        self.seg_words_rem -= take;
                        self.raw_pos += take * 4;
                        idx += take;
                        continue;
                    }
                }
                let v = self.read_u32()? as i32;
                if v != 0 {
                    on_nonzero(idx, 1, v)?;
                    out[idx] = v;
                }
                idx += 1;
            }
        }
        Ok(out)
    }

    fn finish(self) -> Result<(), CompileError> {
        let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
        if self.raw_pos != self.raw_len
            || self.carry_pos != self.carry_len
            || self.seg_words_rem != 0
        {
            return Err(invalid("trailing bytes in precompiled grammar"));
        }
        if self.words_decoded != self.word_target {
            return Err(invalid("trailing bytes in compressed grammar image"));
        }
        if self.pos != self.bytes.len() {
            return Err(invalid("trailing bytes in compressed grammar image"));
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn test_ir2_stream_bounds_and_eof() -> Result<(), CompileError> {
    let mut bomb = Vec::new();
    bomb.extend_from_slice(b"IRONOAK2");
    bomb.extend_from_slice(&48u32.to_le_bytes());
    let mut s = Ir2Stream::new(&bomb)?;
    // Huge counts must fail bounds checks BEFORE pre-allocating.
    assert!(matches!(
        s.read_i32_vec(usize::MAX / 2),
        Err(CompileError::InvalidGrammar(_))
    ));
    assert!(matches!(
        s.read_i32_vec(1_000_000),
        Err(CompileError::InvalidGrammar(_))
    ));
    assert!(matches!(
        s.read_sparse_u32_vec(1_000_000, |_, _, _| Ok(())),
        Err(CompileError::InvalidGrammar(_))
    ));
    assert!(matches!(
        s.read_sparse_i32_vec(1_000_000, |_, _, _| Ok(())),
        Err(CompileError::InvalidGrammar(_))
    ));
    // Simulate exhausted stream with `tail_len == 0` (raw_len % 4 == 0): must error, never spin.
    s.words_decoded = s.word_target;
    s.seg_words_rem = 0;
    s.carry_pos = 0;
    s.carry_len = 0;
    let mut dst = [0u8; 4];
    assert!(matches!(
        s.read_exact(&mut dst),
        Err(CompileError::InvalidGrammar(_))
    ));
    Ok(())
}

fn validate_symbol_flags(symbol_flags: &[u32], terms_usize: usize) -> Result<(), CompileError> {
    let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
    let mut layout_counts = [0u32; 3];
    for (idx, &flags) in symbol_flags.iter().enumerate() {
        let special = flags & !(ironoak_abi::SYMBOL_NAMED | ironoak_abi::SYMBOL_SKIP);
        let reserved_or_nt = idx < 2 || idx >= terms_usize;
        if flags & !ironoak_abi::SYMBOL_FLAGS != 0
            || ((special != 0 || flags & ironoak_abi::SYMBOL_SKIP != 0) && reserved_or_nt)
            || (special != 0 && flags & ironoak_abi::SYMBOL_SKIP != 0)
            || special.count_ones() > 1
        {
            return Err(invalid("invalid symbol flags in precompiled grammar"));
        }
        if flags & ironoak_abi::SYMBOL_NEWLINE != 0 {
            layout_counts[0] += 1;
        }
        if flags & ironoak_abi::SYMBOL_INDENT != 0 {
            layout_counts[1] += 1;
        }
        if flags & ironoak_abi::SYMBOL_DEDENT != 0 {
            layout_counts[2] += 1;
        }
    }
    if !(layout_counts == [0, 0, 0] || layout_counts == [1, 1, 1]) {
        return Err(invalid("incomplete layout symbol flags"));
    }
    Ok(())
}

fn validate_mode_tables(
    starts: &[u32],
    actions: &[ModeAction],
    lex_accepts: &[u32],
    symbol_flags: &[u32],
    lexer_state_count: u32,
    mode_count: u32,
    terminal_count: u32,
) -> Result<(), CompileError> {
    let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
    if starts
        .iter()
        .any(|&s| s >= lexer_state_count || lex_accepts[s as usize] != ironoak_abi::NONE)
    {
        return Err(invalid("invalid lexer mode start state"));
    }
    for row in actions.chunks_exact(terminal_count as usize) {
        for (col, action) in row.iter().enumerate() {
            let op = action.operation & ironoak_abi::MODE_OPERATION_MASK;
            let prefix = action.operation >> ironoak_abi::MODE_PREFIX_SHIFT;
            if col < 2 && (action.operation != 0 || action.target != 0) {
                return Err(invalid("EOF/ERROR terminal cannot have a mode action"));
            }
            if op > ironoak_abi::MODE_BEGIN
                || (col < 2 && prefix != 0)
                || (matches!(op, ironoak_abi::MODE_PUSH | ironoak_abi::MODE_SWITCH)
                    && action.target >= mode_count)
                || (op == ironoak_abi::MODE_ENTER
                    && ((action.target & 0xffff) >= mode_count
                        || (action.target >> 16) >= mode_count))
                || (op == ironoak_abi::MODE_BEGIN && action.target > mode_count)
                || (op == ironoak_abi::MODE_CAPTURE
                    && ((action.target & 0xe000_0000) != 0
                        || (action.target & 0xff) >= mode_count
                        || ((action.target >> 8) & 0xffff) < 2
                        || ((action.target >> 8) & 0xffff) >= terminal_count
                        || symbol_flags[((action.target >> 8) & 0xffff) as usize]
                            & ironoak_abi::SYMBOL_SKIP
                            != 0))
                || (!matches!(
                    op,
                    ironoak_abi::MODE_PUSH
                        | ironoak_abi::MODE_SWITCH
                        | ironoak_abi::MODE_ENTER
                        | ironoak_abi::MODE_CAPTURE
                        | ironoak_abi::MODE_BEGIN
                ) && action.target != 0)
            {
                return Err(invalid("invalid lexer mode action in precompiled grammar"));
            }
        }
    }
    Ok(())
}

fn validate_classifiers_and_reductions(
    classifiers: &[u32],
    reductions: &[ReductionAction],
    productions: &[Production],
    symbol_flags: &[u32],
    terminal_count: u32,
) -> Result<(), CompileError> {
    let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
    let unique_classifiers: BTreeSet<_> = classifiers.iter().copied().collect();
    if unique_classifiers.len() != classifiers.len()
        || classifiers.iter().any(|&id| {
            id < 2
                || id >= terminal_count
                || symbol_flags[id as usize] & ironoak_abi::SYMBOL_SKIP != 0
        })
        || reductions
            .iter()
            .zip(productions.iter())
            .any(|(action, production)| match action.operation {
                ironoak_abi::REDUCE_NONE => {
                    action.child_index != 0 || action.symbol != 0 || action.count != 0
                }
                ironoak_abi::REDUCE_BIND => {
                    action.child_index >= production.rhs_len
                        || action.symbol < 2
                        || action.symbol >= terminal_count
                        || symbol_flags[action.symbol as usize] & ironoak_abi::SYMBOL_SKIP != 0
                        || action.count != 0
                }
                ironoak_abi::REDUCE_POP => {
                    action.count == 0
                        || action.count > u16::MAX as u32
                        || action.child_index != 0
                        || action.symbol != 0
                }
                _ => true,
            })
    {
        return Err(invalid("invalid context metadata entry"));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_ambiguity_cells(
    abi_version: u32,
    state_count: u32,
    terminal_count: u32,
    production_count: u32,
    parse_actions: &[i32],
    lookup: &[u32],
    non_zero_lookup: usize,
    conflicts: &[ConflictCell],
    choices: &[i32],
) -> Result<(), CompileError> {
    let invalid = |msg: &str| CompileError::InvalidGrammar(msg.into());
    let terms_usize = terminal_count as usize;
    let mut valid = !conflicts.is_empty()
        || (abi_version == ironoak_abi::PREFIX_ABI_VERSION && choices.is_empty());
    let mut seen_actions = HashSet::new();
    for (index, cell) in conflicts.iter().enumerate() {
        let slot = (cell.state as usize)
            .checked_mul(terms_usize)
            .and_then(|row| row.checked_add(cell.terminal as usize));
        let Some(slot) =
            slot.filter(|_| cell.state < state_count && cell.terminal < terminal_count)
        else {
            valid = false;
            break;
        };
        let Some(end) = (cell.first_choice as usize).checked_add(cell.choice_count as usize) else {
            valid = false;
            break;
        };
        let Some(expected_val) = u32::try_from(index).ok().and_then(|i| i.checked_add(1)) else {
            valid = false;
            break;
        };
        if cell.choice_count < 2 || end > choices.len() || lookup[slot] != expected_val {
            valid = false;
            break;
        }
        let alternatives = &choices[cell.first_choice as usize..end];
        let use_set = alternatives.len() > 32;
        if use_set {
            seen_actions.clear();
        }
        if alternatives[0] != parse_actions[slot]
            || alternatives
                .iter()
                .enumerate()
                .any(|(choice_index, &action)| {
                    let duplicate = if use_set {
                        !seen_actions.insert(action)
                    } else {
                        alternatives[..choice_index].contains(&action)
                    };
                    duplicate
                        || action == 0
                        || action == ironoak_abi::ACCEPT
                        || (action > 0
                            && (action as u32 > state_count || cell.terminal == ironoak_abi::EOF))
                        || (action < 0 && (-i64::from(action) - 1) >= production_count as i64)
                })
        {
            valid = false;
            break;
        }
    }
    if !valid || non_zero_lookup != conflicts.len() {
        return Err(invalid("invalid or unsupported ABI4 ambiguity metadata"));
    }
    Ok(())
}
