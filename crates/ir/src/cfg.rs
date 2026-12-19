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
        // Track tainted variable -> originating TaintStep trace (first provenance per var).
        let n = cfg.blocks.len();
        if n == 0 {
            continue;
        }
        let mut in_state: Vec<HashMap<String, Vec<TaintStep>>> = vec![HashMap::new(); n];
        let mut out_state: Vec<HashMap<String, Vec<TaintStep>>> = vec![HashMap::new(); n];

        // Seed entry block with parameter/source bindings scoped to this function.
        let mut entry_seed: HashMap<String, Vec<TaintStep>> = HashMap::new();
        if let Some(params) = params_by_sym.get(&cfg.symbol) {
            for &b in params {
                if is_source_binding(b) {
                    entry_seed.insert(
                        b.name.clone(),
                        vec![TaintStep {
                            variable: b.name.clone(),
                            span: b.span,
                            description: format!("parameter `{}`", b.name),
                        }],
                    );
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

        let mut steps = 0usize;
        while let Some(idx) = worklist.pop_front() {
            if steps >= max_steps {
                break;
            }
            steps += 1;
            in_queue[idx] = false;

            let block = &cfg.blocks[idx];
            let next_out = if block.bindings.is_empty() {
                if in_state[idx] == out_state[idx] {
                    continue;
                }
                in_state[idx].clone()
            } else {
                let mut state = in_state[idx].clone();
                // Execute bindings in source order within the basic block.
                for &bid in &block.bindings {
                    let Some(binding) = file.binding(bid) else {
                        continue;
                    };
                    apply_binding_taint(
                        file,
                        binding,
                        &mut state,
                        is_source_binding,
                        is_source_call,
                        is_sanitizer_call,
                    );
                }
                if state == out_state[idx] {
                    continue;
                }
                state
            };

            for edge in &block.successors {
                let succ = edge.to.0 as usize;
                if succ < n {
                    let mut succ_changed = false;
                    for (var, trace) in &next_out {
                        if !in_state[succ].contains_key(var) {
                            in_state[succ].insert(var.clone(), trace.clone());
                            succ_changed = true;
                        }
                    }
                    if succ_changed && !in_queue[succ] {
                        in_queue[succ] = true;
                        worklist.push_back(succ);
                    }
                }
            }
            out_state[idx] = next_out;
        }

        // Check every call site in each reachable block against the converged state.
        for (block, entry_in) in cfg.blocks.iter().zip(&in_state) {
            if block.calls.is_empty() {
                continue;
            }
            // Re-simulate within the block so calls observe bindings preceding them accurately.
            let mut state = entry_in.clone();
            let mut events: Vec<(u32, bool, u32)> =
                Vec::with_capacity(block.bindings.len() + block.calls.len());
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

            for (_, is_call, raw_id) in events {
                if !is_call {
                    if let Some(binding) = file.binding(BindingId(raw_id)) {
                        apply_binding_taint(
                            file,
                            binding,
                            &mut state,
                            is_source_binding,
                            is_source_call,
                            is_sanitizer_call,
                        );
                    }
                } else if let Some(call) = file.call(CallId(raw_id))
                    && is_sink_call(call)
                {
                    for arg in &call.args {
                        for ident in &arg.identifiers {
                            if let Some(trace) = state.get(ident) {
                                let source_var = trace
                                    .first()
                                    .map(|t| t.variable.clone())
                                    .unwrap_or_else(|| ident.clone());
                                let source_span =
                                    trace.first().map(|t| t.span).unwrap_or(call.span);
                                if seen_findings.insert((cfg.symbol, call.id, source_var.clone())) {
                                    let mut full_trace = trace.clone();
                                    full_trace.push(TaintStep {
                                        variable: ident.clone(),
                                        span: call.span,
                                        description: format!("sink call `{}`", call.callee),
                                    });
                                    flows.push(TaintFlow {
                                        symbol: cfg.symbol,
                                        source_var,
                                        source_span,
                                        sink_call: call.id,
                                        sink_span: call.span,
                                        trace: full_trace,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    flows
}

fn apply_binding_taint(
    file: &FileIr,
    binding: &Binding,
    state: &mut HashMap<String, Vec<TaintStep>>,
    is_source_binding: &dyn Fn(&Binding) -> bool,
    is_source_call: &dyn Fn(&CallSite) -> bool,
    is_sanitizer_call: &dyn Fn(&CallSite) -> bool,
) {
    let rhs_call = binding.rhs_call.and_then(|cid| file.call(cid));
    if let Some(call) = rhs_call
        && is_sanitizer_call(call)
    {
        state.remove(&binding.name);
        return;
    }
    if is_source_binding(binding) || rhs_call.is_some_and(is_source_call) {
        state.insert(
            binding.name.clone(),
            vec![TaintStep {
                variable: binding.name.clone(),
                span: binding.span,
                description: format!("source binding `{} = {}`", binding.name, binding.rhs_text),
            }],
        );
        return;
    }
    // Propagate taint if any identifier used on RHS is tainted (unless wrapped in sanitizer).
    let tainted_dep = binding
        .rhs_identifiers
        .iter()
        .find_map(|id| state.get(id).cloned());
    if let Some(mut trace) = tainted_dep {
        if trace.len() < 16 {
            trace.push(TaintStep {
                variable: binding.name.clone(),
                span: binding.span,
                description: format!(
                    "propagated to `{}` via `{}`",
                    binding.name, binding.rhs_text
                ),
            });
        }
        state.insert(binding.name.clone(), trace);
    } else if binding.rhs_literal.is_some() {
        // Reassigning a constant literal clears taint on this variable.
        state.remove(&binding.name);
    }
}
