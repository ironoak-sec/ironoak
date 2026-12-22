//! Stateful parser, arena auto-growth, incremental prefix-snapshot resume, and limits.

use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

use ironoak_abi as abi;

use crate::{
    Edit, Error, Language, MAX_AUTO_ATTEMPTS, MAX_AUTO_DECISIONS, MAX_AUTO_FULL_RESTART_BYTES,
    MAX_AUTO_FULL_RESTARTS, MAX_AUTO_NODES, MAX_AUTO_STACK, MAX_AUTO_TOKENS, MAX_PARSE_RETRIES,
    MAX_PREFIX_SNAPS, MAX_SNAP_STACK, MIN_AUTO_FULL_RESTARTS, NEXT_PARSER_ID, Node, PrefixSnapshot,
    RECYCLED_ARENA, ResumeControl, STATUS_RESUME_FALLBACK, Tree, ironoak_parse_with_resume,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub nodes: u32,
    pub stack: u32,
    pub tokens: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            nodes: 65_536,
            stack: 16_384,
            tokens: 65_536,
        }
    }
}

impl Limits {
    /// Computes proportional arena limits for a source buffer of `len` bytes.
    pub fn for_source_len(len: usize) -> Self {
        let default = Self::default();
        if len <= 16_384 {
            return default;
        }
        Self {
            nodes: len
                .saturating_mul(4)
                .clamp(default.nodes as usize, MAX_AUTO_NODES) as u32,
            stack: (len / 2).clamp(default.stack as usize, MAX_AUTO_STACK) as u32,
            tokens: len
                .saturating_mul(2)
                .clamp(default.tokens as usize, MAX_AUTO_TOKENS) as u32,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    /// Bytes inspected by the DFA, including lookahead and repeated inspection.
    pub lexed_bytes: u32,
    /// Cached tokens consumed, including skipped tokens.
    pub reused_tokens: u32,
    pub errors: u32,
}

pub struct Parser<'g> {
    pub(crate) id: u64,
    pub(crate) generation: u64,
    pub(crate) language: Language<'g>,
    pub(crate) has_layout: bool,
    pub(crate) auto_grow: bool,
    pub(crate) nodes: Vec<Node>,
    pub(crate) node_capacity: usize,
    pub(crate) stack: Vec<abi::StackEntry>,
    pub(crate) tokens: Vec<abi::Token>,
    pub(crate) name_bindings: Vec<abi::NameBinding>,
    pub(crate) name_scopes: Vec<u32>,
    pub(crate) ambiguity_decisions: Vec<abi::AmbiguityDecision>,
    pub(crate) ambiguity_attempt_capacity: u32,
    pub(crate) token_count: u32,
    pub(crate) previous_source: Option<Arc<String>>,
    pub(crate) prefix_snaps: Vec<PrefixSnapshot>,
    pub(crate) prefix_snap_count: u32,
}

pub(crate) fn try_grow_vec<T: Clone>(vec: &mut Vec<T>, target: usize, value: T) -> bool {
    let Some(additional) = target.checked_sub(vec.len()) else {
        return true;
    };
    if additional == 0 {
        return true;
    }
    if vec.try_reserve_exact(additional).is_err() {
        return false;
    }
    vec.resize(target, value);
    true
}

impl<'g> Parser<'g> {
    pub fn new(language: Language<'g>) -> Self {
        let mut parser = Self::with_limits(language, Limits::default());
        parser.auto_grow = true;
        parser
    }

    pub fn with_limits(language: Language<'g>, limits: Limits) -> Self {
        Self::with_ambiguity_bounds(language, limits, limits.stack, limits.tokens)
    }

    /// Set separate bounds for ABI4 and ABI5 branches and full parse attempts.
    pub fn with_ambiguity_bounds(
        language: Language<'g>,
        limits: Limits,
        decision_capacity: u32,
        attempt_capacity: u32,
    ) -> Self {
        let node_capacity = limits.nodes as usize;
        let has_context = language.grammar.context().is_some();
        let terminal_count = language.grammar.common().terminal_count as usize;
        let has_layout = language.symbol_flags()[..terminal_count]
            .iter()
            .skip(2)
            .any(|&f| (f & abi::SYMBOL_NEWLINE) != 0);
        Self {
            id: NEXT_PARSER_ID.fetch_add(1, Ordering::Relaxed),
            generation: 0,
            language,
            has_layout,
            auto_grow: false,
            nodes: Vec::with_capacity(node_capacity),
            node_capacity,
            stack: vec![abi::StackEntry::default(); limits.stack as usize],
            tokens: vec![abi::Token::default(); limits.tokens as usize],
            name_bindings: if has_context {
                vec![abi::NameBinding::default(); limits.tokens as usize]
            } else {
                Vec::new()
            },
            name_scopes: if has_context {
                vec![0; limits.stack as usize]
            } else {
                Vec::new()
            },
            ambiguity_decisions: if language.has_ambiguity() {
                vec![abi::AmbiguityDecision::default(); decision_capacity as usize]
            } else {
                Vec::new()
            },
            ambiguity_attempt_capacity: attempt_capacity,
            token_count: 0,
            previous_source: None,
            prefix_snaps: Vec::new(),
            prefix_snap_count: 0,
        }
    }

    /// Parse without reusing tokens from an earlier source.
    pub fn parse(&mut self, source: &str) -> Result<Tree<'g>, Error> {
        self.run(source, None)
    }

    /// Reuse the unaffected token prefix after one verified UTF-8 byte edit.
    /// ABI4 and ABI5 always use fresh lexing.
    /// LR parsing and node construction run again. Node IDs are not stable.
    pub fn reparse(&mut self, source: &str, edit: Edit) -> Result<Tree<'g>, Error> {
        let old = self
            .previous_source
            .as_deref()
            .map(String::as_str)
            .ok_or_else(|| Error("reparse requires a successful earlier parse".into()))?;
        let start = edit.start_byte as usize;
        let old_end = edit.old_end_byte as usize;
        let new_end = edit.new_end_byte as usize;
        if start > old_end
            || start > new_end
            || old.get(..start).is_none()
            || old.get(old_end..).is_none()
            || source.get(..start).is_none()
            || source.get(new_end..).is_none()
            || old[..start] != source[..start]
            || old[old_end..] != source[new_end..]
        {
            return Err(Error(
                "edit does not describe the source change or splits UTF-8".into(),
            ));
        }
        self.run(source, Some(edit))
    }

    /// Reclaim the worker thread's recycled node arena back into `self` and drop
    /// stale incremental state (`previous_source`, `prefix_snaps`) so persistent
    /// parallel workers don't churn arenas across batches or retain old files.
    pub(crate) fn reclaim_for_parallel_reuse(&mut self) {
        self.previous_source = None;
        self.token_count = 0;
        self.prefix_snap_count = 0;
        if self.nodes.capacity() < self.node_capacity {
            let _ = RECYCLED_ARENA.try_with(|slot| {
                if let Ok(mut recycled) = slot.try_borrow_mut()
                    && recycled.nodes.capacity() >= self.node_capacity
                {
                    self.nodes = std::mem::take(&mut recycled.nodes);
                    recycled.owner_id = 0;
                    recycled.generation = 0;
                }
            });
        }
    }

    fn ensure_auto_capacity_for_source(&mut self, source_len: usize) -> Result<(), Error> {
        let target = Limits::for_source_len(source_len);
        let has_context = self.language.grammar.context().is_some();
        let has_ambiguity = self.language.has_ambiguity();
        if self.node_capacity < target.nodes as usize {
            let target_nodes = target.nodes as usize;
            if target_nodes
                .checked_mul(size_of::<Node>())
                .is_none_or(|bytes| bytes > isize::MAX as usize)
            {
                return Err(Error("node arena capacity overflows address space".into()));
            }
            self.node_capacity = target_nodes;
        }
        if self.stack.len() < target.stack as usize
            && !try_grow_vec(
                &mut self.stack,
                target.stack as usize,
                abi::StackEntry::default(),
            )
        {
            return Err(Error("parse stack allocation failed".into()));
        }
        if self.tokens.len() < target.tokens as usize
            && !try_grow_vec(
                &mut self.tokens,
                target.tokens as usize,
                abi::Token::default(),
            )
        {
            return Err(Error("token arena allocation failed".into()));
        }
        if has_context {
            if self.name_bindings.len() < target.tokens as usize
                && !try_grow_vec(
                    &mut self.name_bindings,
                    target.tokens as usize,
                    abi::NameBinding::default(),
                )
            {
                return Err(Error("name binding arena allocation failed".into()));
            }
            if self.name_scopes.len() < target.stack as usize
                && !try_grow_vec(&mut self.name_scopes, target.stack as usize, 0)
            {
                return Err(Error("name scope arena allocation failed".into()));
            }
        }
        if has_ambiguity {
            let target_decisions = (target.stack as usize).min(MAX_AUTO_DECISIONS);
            if self.ambiguity_decisions.len() < target_decisions
                && !try_grow_vec(
                    &mut self.ambiguity_decisions,
                    target_decisions,
                    abi::AmbiguityDecision::default(),
                )
            {
                return Err(Error("ambiguity decision arena allocation failed".into()));
            }
            let target_attempts = target.tokens.min(MAX_AUTO_ATTEMPTS);
            if self.ambiguity_attempt_capacity < target_attempts {
                self.ambiguity_attempt_capacity = target_attempts;
            }
        }
        Ok(())
    }

    pub(crate) fn try_grow_for_status(
        &mut self,
        status: u32,
        ambiguity: &abi::AmbiguityState,
    ) -> bool {
        if !self.auto_grow {
            return false;
        }
        match status {
            abi::NODE_CAPACITY => {
                if self.node_capacity >= MAX_AUTO_NODES {
                    return false;
                }
                let next = self
                    .node_capacity
                    .saturating_mul(2)
                    .clamp(65_536, MAX_AUTO_NODES);
                if next <= self.node_capacity {
                    return false;
                }
                self.nodes.clear();
                if self.nodes.try_reserve_exact(next).is_err() {
                    return false;
                }
                self.node_capacity = next;
                true
            }
            abi::STACK_CAPACITY => {
                if self.stack.len() >= MAX_AUTO_STACK {
                    return false;
                }
                let next = self
                    .stack
                    .len()
                    .saturating_mul(2)
                    .clamp(16_384, MAX_AUTO_STACK);
                if next <= self.stack.len() {
                    return false;
                }
                try_grow_vec(&mut self.stack, next, abi::StackEntry::default())
            }
            abi::TOKEN_CAPACITY => {
                if self.tokens.len() >= MAX_AUTO_TOKENS {
                    return false;
                }
                let next = self
                    .tokens
                    .len()
                    .saturating_mul(2)
                    .clamp(65_536, MAX_AUTO_TOKENS);
                if next <= self.tokens.len() {
                    return false;
                }
                try_grow_vec(&mut self.tokens, next, abi::Token::default())
            }
            abi::NAME_BINDING_CAPACITY => {
                if self.name_bindings.len() >= MAX_AUTO_TOKENS {
                    return false;
                }
                let next = self
                    .name_bindings
                    .len()
                    .saturating_mul(2)
                    .clamp(65_536, MAX_AUTO_TOKENS);
                if next <= self.name_bindings.len() {
                    return false;
                }
                try_grow_vec(&mut self.name_bindings, next, abi::NameBinding::default())
            }
            abi::NAME_SCOPE_CAPACITY => {
                if self.name_scopes.len() >= MAX_AUTO_STACK {
                    return false;
                }
                let next = self
                    .name_scopes
                    .len()
                    .saturating_mul(2)
                    .clamp(16_384, MAX_AUTO_STACK);
                if next <= self.name_scopes.len() {
                    return false;
                }
                try_grow_vec(&mut self.name_scopes, next, 0)
            }
            abi::AMBIGUITY_CAPACITY => {
                // Check decision-slot exhaustion BEFORE attempt/restart caps so
                // running out of decision slots on the final attempt grows the
                // decision table instead of triggering fallback on a valid file.
                if ambiguity.active_depth >= ambiguity.decision_capacity {
                    if self.ambiguity_decisions.len() >= MAX_AUTO_DECISIONS {
                        return false;
                    }
                    let next = self
                        .ambiguity_decisions
                        .len()
                        .saturating_mul(2)
                        .clamp(16_384, MAX_AUTO_DECISIONS);
                    if next <= self.ambiguity_decisions.len() {
                        return false;
                    }
                    return try_grow_vec(
                        &mut self.ambiguity_decisions,
                        next,
                        abi::AmbiguityDecision::default(),
                    );
                }
                false
            }
            _ => false,
        }
    }

    fn run(&mut self, source: &str, mut edit: Option<Edit>) -> Result<Tree<'g>, Error> {
        if source.len() > u32::MAX as usize {
            return Err(Error("source exceeds the 32-bit byte-offset limit".into()));
        }
        if self.auto_grow {
            self.ensure_auto_capacity_for_source(source.len())?;
        }
        let has_ambiguity = self.language.has_ambiguity();
        let has_context = self.language.grammar.context().is_some();
        let mut nodes_intact = false;
        if self.nodes.capacity() < self.node_capacity {
            let _ = RECYCLED_ARENA.try_with(|slot| {
                if let Ok(mut recycled) = slot.try_borrow_mut()
                    && recycled.nodes.capacity() >= self.node_capacity
                {
                    nodes_intact =
                        recycled.owner_id == self.id && recycled.generation == self.generation;
                    self.nodes = std::mem::take(&mut recycled.nodes);
                    recycled.owner_id = 0;
                    recycled.generation = 0;
                }
            });
            if self.nodes.capacity() < self.node_capacity {
                let mut fresh = Vec::new();
                fresh
                    .try_reserve_exact(self.node_capacity)
                    .map_err(|_| Error("node arena allocation failed".into()))?;
                self.nodes = fresh;
            }
        }
        let capture_eligible = source.len() >= 4096;
        if capture_eligible
            && self.prefix_snaps.len() < MAX_PREFIX_SNAPS
            && !try_grow_vec(
                &mut self.prefix_snaps,
                MAX_PREFIX_SNAPS,
                PrefixSnapshot::default(),
            )
        {
            return Err(Error("prefix snapshot buffer allocation failed".into()));
        }
        let capture_stride = ((source.len() / 220) as u32).clamp(256, 4096);
        let mode_kind = if has_ambiguity {
            3
        } else if has_context {
            2
        } else if self.language.grammar.modes().is_some() {
            1
        } else {
            0
        };
        let max_full_restarts = if has_ambiguity {
            (MAX_AUTO_FULL_RESTART_BYTES / source.len().max(1)).clamp(
                MIN_AUTO_FULL_RESTARTS as usize,
                MAX_AUTO_FULL_RESTARTS as usize,
            ) as u32
        } else {
            0
        };
        let resume_reserved0 = u64::from(has_context && !self.language.has_context_actions)
            | (u64::from(max_full_restarts) << 32);
        let mut ambiguity_fallback = false;
        let mut retries = 0usize;
        let (context, resume) = loop {
            let active_mode_kind = if ambiguity_fallback { 4 } else { mode_kind };
            let mut context = abi::Context {
                grammar: self.language.grammar.as_raw_ptr(),
                source: source.as_ptr(),
                source_len: source.len() as u64,
                nodes: self.nodes.as_mut_ptr(),
                node_capacity: self.node_capacity as u32,
                node_count: 0,
                stack: self.stack.as_mut_ptr(),
                stack_capacity: self.stack.len() as u32,
                stack_len: 0,
                tokens: self.tokens.as_mut_ptr(),
                token_capacity: self.tokens.len() as u32,
                token_count: if edit.is_some() && !has_ambiguity && !self.has_layout {
                    self.token_count
                } else {
                    0
                },
                root: abi::NONE,
                error_count: 0,
                status: 0,
                lexed_bytes: 0,
                reused_tokens: 0,
                last_error_byte: abi::NONE,
            };
            if let Some(active_edit) = edit.filter(|_| !has_ambiguity && !self.has_layout) {
                context.source_len = self.previous_source.as_deref().map_or(0, String::len) as u64;
                // Source bytes are not read during cache invalidation.
                let status = unsafe { abi::ironoak_invalidate(&mut context, &active_edit) };
                if status != abi::OK {
                    self.token_count = 0;
                    self.previous_source = None;
                    self.prefix_snap_count = 0;
                    return Err(runtime_error(status));
                }
                context.source_len = source.len() as u64;
            }
            let saved_valid_tokens = context.token_count;
            // Buffers are disjoint, initialized, and correctly sized. Tables were validated.
            let mut names = abi::NameState {
                bindings: self.name_bindings.as_mut_ptr(),
                binding_capacity: self.name_bindings.len() as u32,
                binding_count: 0,
                scopes: self.name_scopes.as_mut_ptr(),
                scope_capacity: self.name_scopes.len() as u32,
                scope_count: 0,
            };
            let mut ambiguity = abi::AmbiguityState {
                decisions: self.ambiguity_decisions.as_mut_ptr(),
                decision_capacity: self.ambiguity_decisions.len() as u32,
                decision_count: 0,
                active_depth: 0,
                attempt_capacity: self.ambiguity_attempt_capacity,
                attempts: 0,
                reserved: 0,
            };
            let mut resume = ResumeControl {
                snaps: if capture_eligible {
                    self.prefix_snaps.as_mut_ptr()
                } else {
                    std::ptr::null_mut()
                },
                snap_cap: if capture_eligible {
                    MAX_PREFIX_SNAPS as u32
                } else {
                    0
                },
                snap_count: 0,
                capture_stride,
                next_capture_tok: capture_stride,
                last_snap_tok: 0,
                max_lookahead: 0,
                resume_active: 0,
                resume_snap_idx: 0,
                resume_reused_tokens: 0,
                resume_is_layout: u32::from(self.has_layout),
                reserved0: resume_reserved0,
                reserved1: self
                    .language
                    .fast_tables
                    .map_or(0, |ft| ft as *const ironoak_grammar::FastTablesAbi as u64),
            };
            if let Some(active_edit) = edit
                && nodes_intact
                && capture_eligible
                && self.prefix_snap_count > 0
            {
                // Compute the exact safe token prefix with NEON ironoak_invalidate lazily on reparse.
                let safe_prefix_tokens = if !has_ambiguity && !self.has_layout {
                    saved_valid_tokens
                } else {
                    let mut probe = abi::Context {
                        source_len: self.previous_source.as_deref().map_or(0, String::len) as u64,
                        token_count: self.token_count,
                        ..context
                    };
                    if unsafe { abi::ironoak_invalidate(&mut probe, &active_edit) } == abi::OK {
                        probe.token_count
                    } else {
                        0
                    }
                };
                let count = (self.prefix_snap_count as usize).min(self.prefix_snaps.len());
                let mut best_idx = None;
                for i in (0..count).rev() {
                    let s = &self.prefix_snaps[i];
                    if s.tok_idx <= safe_prefix_tokens
                        && s.src_pos < active_edit.start_byte
                        && s.tok_idx < self.tokens.len() as u32
                        && s.stack_len >= 1
                        && (s.stack_len as usize) <= MAX_SNAP_STACK
                        && (s.stack_len as usize) <= self.stack.len()
                        && s.node_count <= self.node_capacity as u32
                        && s.node_count <= self.nodes.len() as u32
                        && s.binding_count <= self.name_bindings.len() as u32
                        && s.decision_count <= self.ambiguity_decisions.len() as u32
                    {
                        best_idx = Some(i);
                        break;
                    }
                }
                if let Some(idx) = best_idx {
                    let snap = self.prefix_snaps[idx];
                    let slen = snap.stack_len as usize;
                    self.stack[..slen].copy_from_slice(&snap.stack[..slen]);
                    for entry in &snap.stack[1..slen] {
                        if let Some(node) = self.nodes.get_mut(entry.node as usize) {
                            node.next_sibling = abi::NONE;
                            node.parent = abi::NONE;
                        }
                    }
                    if has_ambiguity {
                        context.token_count = snap.tok_idx;
                        ambiguity.decision_count = snap.decision_count;
                        ambiguity.active_depth = snap.decision_count;
                    } else if self.has_layout {
                        context.token_count = snap.tok_idx;
                    }
                    resume.snap_count = (idx + 1) as u32;
                    resume.next_capture_tok = snap.tok_idx.saturating_add(capture_stride);
                    resume.resume_active = 1;
                    resume.resume_snap_idx = idx as u32;
                    resume.resume_reused_tokens = if has_ambiguity || self.has_layout {
                        0
                    } else {
                        snap.tok_idx
                    };
                }
            }
            let mut status = unsafe {
                ironoak_parse_with_resume(
                    &mut context,
                    if has_context {
                        &mut names as *mut abi::NameState
                    } else {
                        std::ptr::null_mut()
                    },
                    if has_ambiguity {
                        &mut ambiguity as *mut abi::AmbiguityState
                    } else {
                        std::ptr::null_mut()
                    },
                    active_mode_kind,
                    &mut resume as *mut ResumeControl,
                )
            };
            if status == STATUS_RESUME_FALLBACK {
                context.node_count = 0;
                context.stack_len = 0;
                context.token_count = saved_valid_tokens;
                context.root = abi::NONE;
                context.error_count = 0;
                context.status = 0;
                context.lexed_bytes = 0;
                context.reused_tokens = 0;
                context.last_error_byte = abi::NONE;
                ambiguity.decision_count = 0;
                ambiguity.active_depth = 0;
                ambiguity.attempts = 0;
                ambiguity.reserved = 0;
                resume.resume_active = 0;
                resume.snap_count = 0;
                resume.next_capture_tok = capture_stride;
                resume.last_snap_tok = 0;
                resume.max_lookahead = 0;
                status = unsafe {
                    ironoak_parse_with_resume(
                        &mut context,
                        if has_context {
                            &mut names as *mut abi::NameState
                        } else {
                            std::ptr::null_mut()
                        },
                        if has_ambiguity {
                            &mut ambiguity as *mut abi::AmbiguityState
                        } else {
                            std::ptr::null_mut()
                        },
                        active_mode_kind,
                        &mut resume as *mut ResumeControl,
                    )
                };
            }
            if status == abi::OK {
                break (context, resume);
            }
            if retries < MAX_PARSE_RETRIES && self.try_grow_for_status(status, &ambiguity) {
                retries += 1;
                edit = None;
                nodes_intact = false;
                self.nodes.clear();
                self.token_count = 0;
                self.prefix_snap_count = 0;
                continue;
            }
            if retries < MAX_PARSE_RETRIES
                && self.auto_grow
                && has_ambiguity
                && !ambiguity_fallback
                && status == abi::AMBIGUITY_CAPACITY
                && ambiguity.active_depth < ambiguity.decision_capacity
            {
                retries += 1;
                ambiguity_fallback = true;
                edit = None;
                nodes_intact = false;
                self.nodes.clear();
                self.token_count = 0;
                self.prefix_snap_count = 0;
                continue;
            }
            self.nodes.clear();
            self.token_count = 0;
            self.previous_source = None;
            self.prefix_snap_count = 0;
            return Err(runtime_error(status));
        };
        self.token_count = context.token_count;
        self.prefix_snap_count = if capture_eligible && context.error_count == 0 {
            resume.snap_count
        } else {
            0
        };
        self.generation = self.generation.wrapping_add(1);
        let shared_source = if let Some(mut prev) = self.previous_source.take()
            && let Some(prev_buf) = Arc::get_mut(&mut prev)
        {
            prev_buf.clear();
            prev_buf.push_str(source);
            prev
        } else {
            let mut tree_source = String::new();
            let _ = RECYCLED_ARENA.try_with(|slot| {
                if let Ok(mut recycled) = slot.try_borrow_mut() {
                    tree_source = std::mem::take(&mut recycled.source);
                }
            });
            tree_source.clear();
            tree_source.push_str(source);
            Arc::new(tree_source)
        };
        self.previous_source = Some(Arc::clone(&shared_source));
        let mut nodes = std::mem::take(&mut self.nodes);
        let node_count = context.node_count as usize;
        if node_count > self.node_capacity
            || node_count > nodes.capacity()
            || (context.root as usize) >= node_count
        {
            nodes.clear();
            self.nodes = nodes;
            self.token_count = 0;
            self.previous_source = None;
            self.prefix_snap_count = 0;
            return Err(Error("runtime produced invalid root or node count".into()));
        }
        // SAFETY: The assembly runtime initializes every `Node` in `0..node_count`
        // (and when resuming from a PrefixSnapshot, `0..snap.node_count` was already
        // initialized because `snap.node_count <= self.nodes.len()` was verified above).
        unsafe {
            nodes.set_len(node_count);
        }
        Ok(Tree {
            language: self.language,
            source: Some(shared_source),
            nodes,
            node_count,
            arena_owner: (self.id, self.generation),
            root: context.root,
            statistics: Statistics {
                lexed_bytes: context.lexed_bytes,
                reused_tokens: context.reused_tokens,
                errors: context.error_count,
            },
            line_starts: OnceLock::new(),
        })
    }
}

fn runtime_error(status: u32) -> Error {
    Error(
        match status {
            abi::INVALID_ABI => "grammar ABI version mismatch",
            abi::INVALID_ARGUMENT => "invalid runtime argument",
            abi::NODE_CAPACITY => "node arena exhausted; increase Limits.nodes",
            abi::STACK_CAPACITY => "parse stack exhausted; increase Limits.stack",
            abi::TOKEN_CAPACITY => "token arena exhausted; increase Limits.tokens",
            abi::INVALID_TABLE => "invalid grammar table or token cache",
            abi::MODE_CAPACITY => "lexer mode stack or delimiter depth exhausted",
            abi::NAME_BINDING_CAPACITY => "name binding capacity exhausted; increase Limits.tokens",
            abi::NAME_SCOPE_CAPACITY => "name scope capacity exhausted; increase Limits.stack",
            abi::AMBIGUITY_CAPACITY => "ambiguity decision or attempt capacity exhausted",
            _ => "unknown assembly runtime status",
        }
        .into(),
    )
}
