//! Per-function Control-Flow Graph (CFG) and intra-procedural taint/dataflow engine.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::model::{Binding, BindingId, BindingKind, CallId, CallSite, FileIr, Span, SymbolId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BlockId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Entry,
    Basic,
    Branch,
    LoopHeader,
    Return,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeKind {
    Fallthrough,
    TrueBranch,
    FalseBranch,
    LoopBack,
    Return,
    Exception,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CfgEdge {
    pub to: BlockId,
    pub kind: EdgeKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasicBlock {
    pub id: BlockId,
    pub kind: BlockKind,
    pub span: Span,
    pub bindings: Vec<BindingId>,
    pub calls: Vec<CallId>,
    pub defs: Vec<String>,
    pub uses: Vec<String>,
    pub successors: Vec<CfgEdge>,
}

/// Intra-procedural control-flow graph for a single function or method symbol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionCfg {
    pub symbol: SymbolId,
    pub entry: BlockId,
    pub exit: BlockId,
    pub blocks: Vec<BasicBlock>,
}

impl FunctionCfg {
    pub fn new(symbol: SymbolId, span: Span) -> Self {
        let entry = BasicBlock {
            id: BlockId(0),
            kind: BlockKind::Entry,
            span,
            bindings: Vec::new(),
            calls: Vec::new(),
            defs: Vec::new(),
            uses: Vec::new(),
            successors: Vec::new(),
        };
        let exit = BasicBlock {
            id: BlockId(1),
            kind: BlockKind::Exit,
            span,
            bindings: Vec::new(),
            calls: Vec::new(),
            defs: Vec::new(),
            uses: Vec::new(),
            successors: Vec::new(),
        };
        Self {
            symbol,
            entry: BlockId(0),
            exit: BlockId(1),
            blocks: vec![entry, exit],
        }
    }

    pub fn add_block(&mut self, kind: BlockKind, span: Span) -> BlockId {
        let id = BlockId(self.blocks.len() as u32);
        self.blocks.push(BasicBlock {
            id,
            kind,
            span,
            bindings: Vec::new(),
            calls: Vec::new(),
            defs: Vec::new(),
            uses: Vec::new(),
            successors: Vec::new(),
        });
        id
    }

    pub fn connect(&mut self, from: BlockId, to: BlockId, kind: EdgeKind) {
        let block = &mut self.blocks[from.0 as usize];
        if !block
            .successors
            .iter()
            .any(|e| e.to == to && e.kind == kind)
        {
            block.successors.push(CfgEdge { to, kind });
        }
    }

    pub fn block_mut(&mut self, id: BlockId) -> &mut BasicBlock {
        &mut self.blocks[id.0 as usize]
    }
}

/// One step along a taint propagation trace from source to sink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaintStep {
    pub variable: String,
    pub span: Span,
    pub description: String,
}

/// A detected intra-procedural taint path from source binding/call to sink call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaintFlow {
    pub symbol: SymbolId,
    pub source_var: String,
    pub source_span: Span,
    pub sink_call: CallId,
    pub sink_span: Span,
    pub trace: Vec<TaintStep>,
}

const MAX_TAINT_VARS_PER_BLOCK: usize = 4096;
const MAX_TAINT_TRACE_LEN: usize = 16;
const MAX_TAINT_DESC_RHS_BYTES: usize = 256;
const MAX_TAINT_TRACE_NODES: usize = 131_072;
const MAX_TAINT_FLOWS: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct VarId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TraceId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum TraceStepKind {
    Param = 0,
    SourceBinding = 1,
    Propagate = 2,
}

#[derive(Clone, Copy, Debug)]
struct TraceNode {
    parent: Option<TraceId>,
    root: TraceId,
    len: u8,
    binding: BindingId,
    kind: TraceStepKind,
}

#[derive(Default)]
struct VarInterner<'a> {
    by_name: HashMap<&'a str, VarId>,
    names: Vec<&'a str>,
}

impl<'a> VarInterner<'a> {
    fn get(&self, name: &str) -> Option<VarId> {
        self.by_name.get(name).copied()
    }

    fn get_or_insert(&mut self, name: &'a str) -> VarId {
        if let Some(&id) = self.by_name.get(name) {
            return id;
        }
        let id = VarId(self.names.len() as u32);
        self.names.push(name);
        self.by_name.insert(name, id);
        id
    }
}

#[derive(Default)]
struct TraceArena {
    nodes: Vec<TraceNode>,
    intern: HashMap<(Option<TraceId>, BindingId, u8), TraceId>,
}

impl TraceArena {
    fn len(&self, id: TraceId) -> u8 {
        self.nodes[id.0 as usize].len
    }

    fn root(&self, id: TraceId) -> TraceId {
        self.nodes[id.0 as usize].root
    }

    fn push(
        &mut self,
        parent: Option<TraceId>,
        binding: BindingId,
        kind: TraceStepKind,
    ) -> Option<TraceId> {
        let key = (parent, binding, kind as u8);
        if let Some(&existing) = self.intern.get(&key) {
            return Some(existing);
        }
        if self.nodes.len() >= MAX_TAINT_TRACE_NODES {
            return None;
        }
        let id = TraceId(self.nodes.len() as u32);
        let (root, len) = match parent {
            Some(p) => {
                let pnode = self.nodes[p.0 as usize];
                (pnode.root, pnode.len.saturating_add(1))
            }
            None => (id, 1),
        };
        self.nodes.push(TraceNode {
            parent,
            root,
            len,
            binding,
            kind,
        });
        self.intern.insert(key, id);
        Some(id)
    }

    fn materialize(&self, id: TraceId, file: &FileIr, sink_step: TaintStep) -> Vec<TaintStep> {
        let mut steps = Vec::with_capacity(self.len(id) as usize + 1);
        let mut cur = Some(id);
        let mut hops = 0usize;
        while let Some(tid) = cur {
            if hops >= MAX_TAINT_TRACE_LEN {
                break;
            }
            hops += 1;
            let node = self.nodes[tid.0 as usize];
            if let Some(b) = file.binding(node.binding) {
                let description = match node.kind {
                    TraceStepKind::Param => {
                        format!(
                            "parameter `{}`",
                            truncate_utf8(&b.name, MAX_TAINT_DESC_RHS_BYTES)
                        )
                    }
                    TraceStepKind::SourceBinding => format!(
                        "source binding `{} = {}`",
                        truncate_utf8(&b.name, MAX_TAINT_DESC_RHS_BYTES),
                        truncate_utf8(&b.rhs_text, MAX_TAINT_DESC_RHS_BYTES)
                    ),
                    TraceStepKind::Propagate => format!(
                        "propagated to `{}` via `{}`",
                        truncate_utf8(&b.name, MAX_TAINT_DESC_RHS_BYTES),
                        truncate_utf8(&b.rhs_text, MAX_TAINT_DESC_RHS_BYTES)
                    ),
                };
                steps.push(TaintStep {
                    variable: b.name.clone(),
                    span: b.span,
                    description,
                });
            }
            cur = node.parent;
        }
        steps.reverse();
        steps.push(sink_step);
        steps
    }
}

fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Runs a worklist fixed-point taint analysis across every function CFG in `file`.
///
/// - `is_source_binding`: marks initial tainted variables (e.g., parameters or locals initialized by source calls).
/// - `is_source_call`: marks calls whose return value introduces taint (e.g., `getenv`, `read_line`, `req.query`).
/// - `is_sanitizer_call`: marks calls whose return value clears taint (e.g., `escape`, `quote`, `sanitize`).
/// - `is_sink_call`: marks calls that report a finding if any argument uses a tainted variable (or directly wraps a source call).
pub fn analyze_intra_taint(
    file: &FileIr,
    is_source_binding: &dyn Fn(&Binding) -> bool,
    is_source_call: &dyn Fn(&CallSite) -> bool,
    is_sanitizer_call: &dyn Fn(&CallSite) -> bool,
    is_sink_call: &dyn Fn(&CallSite) -> bool,
) -> Vec<TaintFlow> {
    let mut flows = Vec::new();
    let mut seen_findings: HashSet<(SymbolId, CallId, String)> = HashSet::new();

    // Pre-group parameter bindings by enclosing symbol once in O(B) instead of scanning per CFG.
    let mut params_by_sym: HashMap<SymbolId, Vec<&Binding>> = HashMap::new();
    for b in &file.bindings {
        if b.kind == BindingKind::Param
            && let Some(sym) = b.enclosing_symbol
        {
            params_by_sym.entry(sym).or_default().push(b);
        }
    }

    for cfg in &file.cfgs {
        if flows.len() >= MAX_TAINT_FLOWS {
            break;
        }
        // Track interned variable ID -> compact shared TraceId (first provenance per var).
        let n = cfg.blocks.len();
        if n == 0 {
            continue;
        }
        let mut tctx = TaintCtx {
            file,
            interner: VarInterner::default(),
            arena: TraceArena::default(),
            is_source_binding,
            is_source_call,
            is_sanitizer_call,
        };
        let mut in_state: Vec<HashMap<VarId, TraceId>> = vec![HashMap::new(); n];

        // Seed entry block with parameter/source bindings scoped to this function.
        let mut entry_seed: HashMap<VarId, TraceId> = HashMap::new();
        if let Some(params) = params_by_sym.get(&cfg.symbol) {
            for &b in params {
                if entry_seed.len() >= MAX_TAINT_VARS_PER_BLOCK {
                    break;
                }
                if is_source_binding(b)
                    && let Some(tid) = tctx.arena.push(None, b.id, TraceStepKind::Param)
                {
                    let vid = tctx.interner.get_or_insert(b.name.as_str());
                    entry_seed.insert(vid, tid);
                }
            }
        }
        let entry_idx = cfg.entry.0 as usize;
        if entry_idx < n {
            in_state[entry_idx] = entry_seed;
        }

        // Worklist fixed-point over CFG blocks (bounded step budget for DoS safety on cyclic CFGs).
        let edge_count: usize = cfg.blocks.iter().map(|b| b.successors.len()).sum();
        let max_steps = n.saturating_add(edge_count).saturating_mul(16).max(64);
        let mut worklist: VecDeque<usize> = VecDeque::new();
        let mut in_queue = vec![false; n];
        if entry_idx < n {
            worklist.push_back(entry_idx);
            in_queue[entry_idx] = true;
        }
        for (i, blk) in cfg.blocks.iter().enumerate() {
            if !in_queue[i] && !blk.bindings.is_empty() {
                worklist.push_back(i);
                in_queue[i] = true;
            }
        }

        let mut scratch: HashMap<VarId, TraceId> = HashMap::new();
        let mut steps = 0usize;
        while let Some(idx) = worklist.pop_front() {
            if steps >= max_steps {
                break;
            }
            steps += 1;
            in_queue[idx] = false;

            let block = &cfg.blocks[idx];
            if block.successors.is_empty() {
                continue;
            }
            if block.bindings.is_empty() {
                if in_state[idx].is_empty() {
                    continue;
                }
                for edge in &block.successors {
                    let succ = edge.to.0 as usize;
                    if succ < n && succ != idx {
                        let (src, dst) = if idx < succ {
                            let (left, right) = in_state.split_at_mut(succ);
                            (&left[idx], &mut right[0])
                        } else {
                            let (left, right) = in_state.split_at_mut(idx);
                            (&right[0], &mut left[succ])
                        };
                        if merge_state(src, dst) && !in_queue[succ] {
                            in_queue[succ] = true;
                            worklist.push_back(succ);
                        }
                    }
                }
            } else {
                scratch.clear();
                scratch.extend(in_state[idx].iter().map(|(&k, &v)| (k, v)));
                // Execute bindings in source order within the basic block.
                for &bid in &block.bindings {
                    let Some(binding) = file.binding(bid) else {
                        continue;
                    };
                    tctx.apply_binding(binding, &mut scratch);
                }
                if scratch.is_empty() {
                    continue;
                }
                for edge in &block.successors {
                    let succ = edge.to.0 as usize;
                    if succ < n && merge_state(&scratch, &mut in_state[succ]) && !in_queue[succ] {
                        in_queue[succ] = true;
                        worklist.push_back(succ);
                    }
                }
            }
        }

        // Check every call site in each reachable block against the converged state.
        let mut events: Vec<(u32, bool, u32)> = Vec::new();
        for (block, entry_in) in cfg.blocks.iter().zip(&in_state) {
            if flows.len() >= MAX_TAINT_FLOWS {
                break;
            }
            if block.calls.is_empty() || (entry_in.is_empty() && block.bindings.is_empty()) {
                continue;
            }
            // Re-simulate within the block so calls observe bindings preceding them accurately.
            scratch.clear();
            scratch.extend(entry_in.iter().map(|(&k, &v)| (k, v)));
            events.clear();
            let needed = block.bindings.len().saturating_add(block.calls.len());
            if events.capacity() < needed {
                events.reserve(needed.saturating_sub(events.capacity()));
            }
            for &bid in &block.bindings {
                if let Some(b) = file.binding(bid) {
                    events.push((b.span.start_byte, false, bid.0));
                }
            }
            for &cid in &block.calls {
                if let Some(c) = file.call(cid) {
                    events.push((c.span.start_byte, true, cid.0));
                }
            }
            events.sort_unstable_by_key(|&(pos, is_call, id)| (pos, is_call, id));

            for &(_, is_call, raw_id) in &events {
                if flows.len() >= MAX_TAINT_FLOWS {
                    break;
                }
                if !is_call {
                    if let Some(binding) = file.binding(BindingId(raw_id)) {
                        tctx.apply_binding(binding, &mut scratch);
                    }
                } else if let Some(call) = file.call(CallId(raw_id))
                    && is_sink_call(call)
                {
                    for arg in &call.args {
                        for ident in &arg.identifiers {
                            let Some(vid) = tctx.interner.get(ident.as_str()) else {
                                continue;
                            };
                            if let Some(&trace_id) = scratch.get(&vid) {
                                let root_node =
                                    tctx.arena.nodes[tctx.arena.root(trace_id).0 as usize];
                                let root_binding = file.binding(root_node.binding);
                                let source_var = root_binding
                                    .map(|b| b.name.as_str())
                                    .unwrap_or(ident.as_str());
                                let source_span = root_binding.map(|b| b.span).unwrap_or(call.span);
                                let key = (cfg.symbol, call.id, source_var.to_string());
                                if seen_findings.insert(key) {
                                    let sink_step = TaintStep {
                                        variable: ident.clone(),
                                        span: call.span,
                                        description: format!(
                                            "sink call `{}`",
                                            truncate_utf8(&call.callee, MAX_TAINT_DESC_RHS_BYTES)
                                        ),
                                    };
                                    let full_trace =
                                        tctx.arena.materialize(trace_id, file, sink_step);
                                    flows.push(TaintFlow {
                                        symbol: cfg.symbol,
                                        source_var: source_var.to_string(),
                                        source_span,
                                        sink_call: call.id,
                                        sink_span: call.span,
                                        trace: full_trace,
                                    });
                                    if flows.len() >= MAX_TAINT_FLOWS {
                                        break;
                                    }
                                }
                            }
                        }
                        if flows.len() >= MAX_TAINT_FLOWS {
                            break;
                        }
                    }
                }
            }
        }
    }

    flows
}

fn merge_state(src: &HashMap<VarId, TraceId>, dst: &mut HashMap<VarId, TraceId>) -> bool {
    let mut changed = false;
    for (&var, &trace) in src {
        if dst.len() >= MAX_TAINT_VARS_PER_BLOCK {
            break;
        }
        if let std::collections::hash_map::Entry::Vacant(slot) = dst.entry(var) {
            slot.insert(trace);
            changed = true;
        }
    }
    changed
}

struct TaintCtx<'a> {
    file: &'a FileIr,
    interner: VarInterner<'a>,
    arena: TraceArena,
    is_source_binding: &'a dyn Fn(&Binding) -> bool,
    is_source_call: &'a dyn Fn(&CallSite) -> bool,
    is_sanitizer_call: &'a dyn Fn(&CallSite) -> bool,
}

impl<'a> TaintCtx<'a> {
    fn apply_binding(&mut self, binding: &'a Binding, state: &mut HashMap<VarId, TraceId>) {
        let rhs_call = binding.rhs_call.and_then(|cid| self.file.call(cid));
        if let Some(call) = rhs_call
            && (self.is_sanitizer_call)(call)
        {
            if let Some(vid) = self.interner.get(binding.name.as_str()) {
                state.remove(&vid);
            }
            return;
        }
        if (self.is_source_binding)(binding) || rhs_call.is_some_and(self.is_source_call) {
            let vid = self.interner.get_or_insert(binding.name.as_str());
            if (state.contains_key(&vid) || state.len() < MAX_TAINT_VARS_PER_BLOCK)
                && let Some(tid) = self
                    .arena
                    .push(None, binding.id, TraceStepKind::SourceBinding)
            {
                state.insert(vid, tid);
            }
            return;
        }
        // Propagate taint if any identifier used on RHS is tainted (unless wrapped in sanitizer).
        let tainted_dep = binding.rhs_identifiers.iter().find_map(|id| {
            let vid = self.interner.get(id.as_str())?;
            state.get(&vid).copied()
        });
        if let Some(src_tid) = tainted_dep {
            let vid = self.interner.get_or_insert(binding.name.as_str());
            if !state.contains_key(&vid) && state.len() >= MAX_TAINT_VARS_PER_BLOCK {
                return;
            }
            let next_tid = if (self.arena.len(src_tid) as usize) < MAX_TAINT_TRACE_LEN {
                self.arena
                    .push(Some(src_tid), binding.id, TraceStepKind::Propagate)
                    .unwrap_or(src_tid)
            } else {
                src_tid
            };
            state.insert(vid, next_tid);
        } else if binding.rhs_literal.is_some()
            && let Some(vid) = self.interner.get(binding.name.as_str())
        {
            // Reassigning a constant literal clears taint on this variable.
            state.remove(&vid);
        }
    }
}
