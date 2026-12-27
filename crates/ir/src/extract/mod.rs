//! Polyglot CST -> Unified Semantic IR lowering for all 23 Ironoak languages.

mod c_family;
mod data_markup;
mod go;
mod jvm_clr;
mod kotlin_swift;
mod php;
mod python;
mod ruby;
mod rust;
mod shell_asm;
mod typescript;

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};

use ironoak::{NodeRef, Tree};

use crate::cfg::{BlockId, BlockKind, EdgeKind, FunctionCfg};
use crate::model::{
    ArgExpr, Binding, BindingId, BindingKind, CallId, CallSite, FileId, FileIr, Import, ImportId,
    ImportKind, ImportedName, Scope, ScopeId, ScopeKind, Span, StringLiteral, Symbol, SymbolId,
    SymbolKind, SymbolModifiers, Visibility,
};

/// Lower an already-parsed Ironoak [`Tree`] into a [`FileIr`].
pub fn lower_tree(
    file: FileId,
    path: impl Into<String>,
    language: &'static str,
    tree: &Tree<'_>,
) -> FileIr {
    let path = path.into();
    let mut ctx = ExtractCtx::new(file, path, language, tree);
    let root = tree.root();
    match language {
        "rust" => rust::extract(&mut ctx, root),
        "python" => python::extract(&mut ctx, root),
        "typescript" | "javascript" => typescript::extract(&mut ctx, root),
        "go" => go::extract(&mut ctx, root),
        "c" | "cpp" => c_family::extract(&mut ctx, root),
        "java" | "csharp" => jvm_clr::extract(&mut ctx, root),
        "php" | "php_only" => php::extract(&mut ctx, root),
        "bash" => shell_asm::extract_bash(&mut ctx, root),
        "asm" => shell_asm::extract_asm(&mut ctx, root),
        "sql" => data_markup::extract_sql(&mut ctx, root),
        "hcl" => data_markup::extract_hcl(&mut ctx, root),
        "toml" => data_markup::extract_toml(&mut ctx, root),
        "json" => data_markup::extract_json(&mut ctx, root),
        "html" => data_markup::extract_html(&mut ctx, root),
        "yaml" => data_markup::extract_yaml(&mut ctx, root),
        "dockerfile" => data_markup::extract_dockerfile(&mut ctx, root),
        "ruby" => ruby::extract(&mut ctx, root),
        "kotlin" => kotlin_swift::extract_kotlin(&mut ctx, root),
        "swift" => kotlin_swift::extract_swift(&mut ctx, root),
        _ => {}
    }
    ctx.finish()
}

/// Shared maximum CST walk / CFG lowering recursion depth to prevent stack overflows.
pub(crate) const MAX_WALK_DEPTH: u32 = 256;

/// Maximum byte length retained for `rhs_text`, `ArgExpr.text`, `StringLiteral.raw`/value,
/// and callee strings to prevent `O(depth × len)` string memory explosions.
pub(crate) const MAX_EXTRACTED_TEXT_BYTES: usize = 4096;

/// Maximum distinct identifiers collected from a single expression subtree.
pub(crate) const MAX_IDENTIFIERS_PER_EXPR: usize = 4096;

/// Truncate `s` to at most `max_bytes` on a valid UTF-8 char boundary.
pub(crate) fn cap_text(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Convert `s` to an owned `String` capped to [`MAX_EXTRACTED_TEXT_BYTES`] on a UTF-8 char boundary.
pub(crate) fn capped_string(s: &str) -> String {
    cap_text(s, MAX_EXTRACTED_TEXT_BYTES).to_string()
}

/// Cap an already-allocated `String` in place on a UTF-8 char boundary.
pub(crate) fn cap_string_in_place(s: &mut String, max_bytes: usize) {
    if s.len() > max_bytes {
        let mut end = max_bytes;
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
}

/// Shared mutable lowering context passed through every language extractor.
pub(crate) struct ExtractCtx<'t, 'g> {
    pub(crate) file: FileId,
    pub(crate) tree: &'t Tree<'g>,
    pub(crate) ir: FileIr,
    scope_stack: Vec<ScopeId>,
    symbol_stack: Vec<SymbolId>,
    qualifier_stack: Vec<String>,
    bindings_by_symbol: HashMap<SymbolId, Vec<(u32, u32, BindingId)>>,
    calls_by_symbol: HashMap<SymbolId, Vec<(u32, u32, CallId)>>,
    pub(crate) unsafe_depth: u32,
    sep: &'static str,
}

impl<'t, 'g> ExtractCtx<'t, 'g> {
    fn new(file: FileId, path: String, language: &'static str, tree: &'t Tree<'g>) -> Self {
        let root_span = span_of(file, tree, tree.root());
        let file_scope = Scope {
            id: ScopeId(0),
            kind: ScopeKind::File,
            parent: None,
            owner: None,
            span: root_span,
        };
        let sep = match language {
            "rust" | "cpp" | "php" | "php_only" => "::",
            _ => ".",
        };
        let ir = FileIr {
            file,
            path,
            language,
            byte_len: tree.source().len(),
            parse_errors: tree.statistics().errors,
            scopes: vec![file_scope],
            symbols: Vec::new(),
            imports: Vec::new(),
            calls: Vec::new(),
            bindings: Vec::new(),
            strings: Vec::new(),
            cfgs: Vec::new(),
        };
        Self {
            file,
            tree,
            ir,
            scope_stack: vec![ScopeId(0)],
            symbol_stack: Vec::new(),
            qualifier_stack: Vec::new(),
            bindings_by_symbol: HashMap::new(),
            calls_by_symbol: HashMap::new(),
            unsafe_depth: 0,
            sep,
        }
    }

    fn finish(mut self) -> FileIr {
        // Attach enclosing calls to string literals that fall directly inside a call's byte span.
        // Sweep line in O((S + C) log C) picking the innermost enclosing call (breaking ties by
        // earliest CallId to match the original linear scan).
        if !self.ir.strings.is_empty() && !self.ir.calls.is_empty() {
            let mut calls_sorted: Vec<(u32, u32, u32, u32)> = self
                .ir
                .calls
                .iter()
                .map(|c| {
                    (
                        c.span.start_byte,
                        c.span.end_byte,
                        c.span.byte_len(),
                        c.id.0,
                    )
                })
                .collect();
            calls_sorted.sort_unstable_by_key(|&(s, e, _, id)| (s, Reverse(e), id));

            let mut string_indices: Vec<usize> = self
                .ir
                .strings
                .iter()
                .enumerate()
                .filter(|(_, s)| s.enclosing_call.is_none())
                .map(|(i, _)| i)
                .collect();
            string_indices.sort_unstable_by_key(|&i| (self.ir.strings[i].span.start_byte, i));

            // Active calls keyed by (byte_len, call_id, end_byte) for innermost-first lookup.
            let mut active: BTreeSet<(u32, u32, u32)> = BTreeSet::new();
            // Min-heap of (Reverse(end_byte), byte_len, call_id) to retire calls ending before s.start_byte.
            let mut expiring: BinaryHeap<(Reverse<u32>, u32, u32)> = BinaryHeap::new();
            let mut ci = 0usize;

            for si in string_indices {
                let s_start = self.ir.strings[si].span.start_byte;
                let s_end = self.ir.strings[si].span.end_byte;

                while ci < calls_sorted.len() && calls_sorted[ci].0 <= s_start {
                    let (_, c_end, c_len, c_id) = calls_sorted[ci];
                    ci += 1;
                    if c_end >= s_start {
                        active.insert((c_len, c_id, c_end));
                        expiring.push((Reverse(c_end), c_len, c_id));
                    }
                }
                while let Some(&(Reverse(c_end), c_len, c_id)) = expiring.peek() {
                    if c_end < s_start {
                        expiring.pop();
                        active.remove(&(c_len, c_id, c_end));
                    } else {
                        break;
                    }
                }
                if let Some(&(_, cid, _)) = active.iter().find(|&&(_, _, c_end)| c_end >= s_end) {
                    self.ir.strings[si].enclosing_call = Some(CallId(cid));
                }
            }
        }
        self.ir
    }

    pub(crate) fn span(&self, node: NodeRef<'t, 'g>) -> Span {
        span_of(self.file, self.tree, node)
    }

    pub(crate) fn text(&self, node: NodeRef<'t, 'g>) -> &'t str {
        std::str::from_utf8(node.text()).unwrap_or("")
    }

    pub(crate) fn current_scope(&self) -> ScopeId {
        *self.scope_stack.last().unwrap_or(&ScopeId(0))
    }

    pub(crate) fn current_symbol(&self) -> Option<SymbolId> {
        self.symbol_stack.last().copied()
    }

    pub(crate) fn push_scope(
        &mut self,
        kind: ScopeKind,
        owner: Option<SymbolId>,
        span: Span,
    ) -> ScopeId {
        let id = ScopeId(self.ir.scopes.len() as u32);
        let parent = Some(self.current_scope());
        self.ir.scopes.push(Scope {
            id,
            kind,
            parent,
            owner,
            span,
        });
        self.scope_stack.push(id);
        id
    }

    pub(crate) fn pop_scope(&mut self) {
        if self.scope_stack.len() > 1 {
            self.scope_stack.pop();
        }
    }

    pub(crate) fn push_symbol_context(&mut self, id: SymbolId, qualifier: String) {
        self.symbol_stack.push(id);
        if !qualifier.is_empty() {
            self.qualifier_stack.push(qualifier);
        } else {
            self.qualifier_stack.push(String::new());
        }
    }

    pub(crate) fn pop_symbol_context(&mut self) {
        self.symbol_stack.pop();
        self.qualifier_stack.pop();
    }

    pub(crate) fn qualified_name(&self, name: &str) -> String {
        let mut parts: Vec<&str> = self
            .qualifier_stack
            .iter()
            .filter(|q| !q.is_empty())
            .map(String::as_str)
            .collect();
        parts.push(name);
        parts.join(self.sep)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_symbol(
        &mut self,
        kind: SymbolKind,
        name: String,
        visibility: Visibility,
        modifiers: SymbolModifiers,
        span: Span,
        name_span: Span,
        params: Vec<String>,
        return_type: Option<String>,
        attributes: Vec<String>,
    ) -> SymbolId {
        let id = SymbolId(self.ir.symbols.len() as u32);
        let qualified_name = self.qualified_name(&name);
        let scope = self.current_scope();
        let parent = self.current_symbol();
        self.ir.symbols.push(Symbol {
            id,
            kind,
            name,
            qualified_name,
            visibility,
            modifiers,
            scope,
            parent,
            span,
            name_span,
            params,
            return_type,
            attributes,
        });
        id
    }

    pub(crate) fn emit_import(
        &mut self,
        kind: ImportKind,
        module: String,
        names: Vec<ImportedName>,
        span: Span,
    ) -> ImportId {
        let id = ImportId(self.ir.imports.len() as u32);
        self.ir.imports.push(Import {
            id,
            kind,
            module,
            names,
            scope: self.current_scope(),
            span,
        });
        id
    }

    pub(crate) fn emit_call(
        &mut self,
        mut callee: String,
        mut args: Vec<ArgExpr>,
        span: Span,
        is_method: bool,
    ) -> CallId {
        let (mut receiver, mut callee_name) = split_callee(&callee);
        cap_string_in_place(&mut callee, MAX_EXTRACTED_TEXT_BYTES);
        cap_string_in_place(&mut callee_name, MAX_EXTRACTED_TEXT_BYTES);
        if let Some(ref mut r) = receiver {
            cap_string_in_place(r, MAX_EXTRACTED_TEXT_BYTES);
        }
        for arg in &mut args {
            cap_string_in_place(&mut arg.text, MAX_EXTRACTED_TEXT_BYTES);
            if let Some(ref mut lit) = arg.literal_value {
                cap_string_in_place(lit, MAX_EXTRACTED_TEXT_BYTES);
            }
        }
        let id = CallId(self.ir.calls.len() as u32);
        let enclosing_symbol = self.current_symbol();
        if let Some(sym) = enclosing_symbol {
            self.calls_by_symbol
                .entry(sym)
                .or_default()
                .push((span.start_byte, span.end_byte, id));
        }
        self.ir.calls.push(CallSite {
            id,
            callee,
            callee_name,
            receiver,
            args,
            enclosing_symbol,
            scope: self.current_scope(),
            span,
            in_unsafe: self.unsafe_depth > 0,
            is_method,
        });
        id
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_binding(
        &mut self,
        name: String,
        kind: BindingKind,
        mut rhs_text: String,
        rhs_identifiers: Vec<String>,
        mut rhs_literal: Option<String>,
        rhs_call: Option<CallId>,
        span: Span,
    ) -> BindingId {
        cap_string_in_place(&mut rhs_text, MAX_EXTRACTED_TEXT_BYTES);
        if let Some(ref mut lit) = rhs_literal {
            cap_string_in_place(lit, MAX_EXTRACTED_TEXT_BYTES);
        }
        let id = BindingId(self.ir.bindings.len() as u32);
        let enclosing_symbol = self.current_symbol();
        if kind != BindingKind::Param
            && let Some(sym) = enclosing_symbol
        {
            self.bindings_by_symbol.entry(sym).or_default().push((
                span.start_byte,
                span.end_byte,
                id,
            ));
        }
        let declared_type = infer_syntactic_type_from_rhs(self.ir.language, &rhs_text);
        self.ir.bindings.push(Binding {
            id,
            name,
            kind,
            declared_type,
            rhs_text,
            rhs_identifiers,
            rhs_literal,
            rhs_call,
            enclosing_symbol,
            scope: self.current_scope(),
            span,
        });
        id
    }

    pub(crate) fn set_binding_type(&mut self, id: BindingId, ty: Option<String>) {
        if let Some(ty) = ty
            && let Some(b) = self.ir.bindings.get_mut(id.0 as usize)
        {
            b.declared_type = Some(ty);
        }
    }

    pub(crate) fn emit_string(&mut self, node: NodeRef<'t, 'g>) {
        let raw = self.text(node);
        let value = capped_string(unquote_string_slice(raw));
        let raw = capped_string(raw);
        self.ir.strings.push(StringLiteral {
            value,
            raw,
            span: self.span(node),
            enclosing_symbol: self.current_symbol(),
            enclosing_call: None,
        });
    }

    /// Build a structured intra-procedural CFG for a function/method symbol over its body CST node.
    /// Must be called *after* lowering the body so bindings and calls are already populated in `self.ir`.
    pub(crate) fn build_function_cfg(&mut self, symbol: SymbolId, body: NodeRef<'t, 'g>) {
        let body_span = self.span(body);
        let mut cfg = FunctionCfg::new(symbol, body_span);
        let start_block = cfg.add_block(BlockKind::Basic, body_span);
        cfg.connect(cfg.entry, start_block, EdgeKind::Fallthrough);

        // Look up pre-grouped bindings & calls for this symbol and sort by byte offset.
        let mut sym_bindings: Vec<(u32, u32, BindingId)> = self
            .bindings_by_symbol
            .get(&symbol)
            .cloned()
            .unwrap_or_default();
        sym_bindings.sort_unstable_by_key(|&(s, e, id)| (s, e, id.0));
        let mut sym_calls: Vec<(u32, u32, CallId)> = self
            .calls_by_symbol
            .get(&symbol)
            .cloned()
            .unwrap_or_default();
        sym_calls.sort_unstable_by_key(|&(s, e, id)| (s, e, id.0));

        let mut lowerer = CfgLowerer {
            ctx: self,
            cfg: &mut cfg,
            bindings: &sym_bindings,
            calls: &sym_calls,
            attached_bindings: HashSet::new(),
            attached_calls: HashSet::new(),
        };
        let last_block = lowerer.lower(start_block, body, 0);
        if let Some(last) = last_block {
            cfg.connect(last, cfg.exit, EdgeKind::Fallthrough);
        }

        // Populate per-block defs/uses summary from attached bindings/calls in O(total).
        for block in &mut cfg.blocks {
            let mut seen_defs: HashSet<&str> = HashSet::new();
            let mut seen_uses: HashSet<&str> = HashSet::new();
            for &bid in &block.bindings {
                if let Some(b) = self.ir.bindings.get(bid.0 as usize) {
                    if seen_defs.insert(b.name.as_str()) {
                        block.defs.push(b.name.clone());
                    }
                    for id in &b.rhs_identifiers {
                        if seen_uses.insert(id.as_str()) {
                            block.uses.push(id.clone());
                        }
                    }
                }
            }
            for &cid in &block.calls {
                if let Some(c) = self.ir.calls.get(cid.0 as usize) {
                    for arg in &c.args {
                        for id in &arg.identifiers {
                            if seen_uses.insert(id.as_str()) {
                                block.uses.push(id.clone());
                            }
                        }
                    }
                }
            }
        }

        self.ir.cfgs.push(cfg);
    }

    /// Capture the current call count before walking an RHS expression so [`Self::last_call_in_since`]
    /// only inspects calls emitted within that RHS subtree.
    #[inline]
    pub(crate) fn call_mark(&self) -> usize {
        self.ir.calls.len()
    }

    /// Find the most recent CallId emitted at or after `mark` inside a CST node's byte range.
    pub(crate) fn last_call_in_since(&self, mark: usize, node: NodeRef<'t, 'g>) -> Option<CallId> {
        let range = node.byte_range();
        let start = range.start as u32;
        let end = range.end as u32;
        let slice = self.ir.calls.get(mark..)?;
        slice
            .iter()
            .rev()
            .find(|c| c.span.start_byte >= start && c.span.end_byte <= end)
            .map(|c| c.id)
    }
}

struct CfgLowerer<'a, 't, 'g> {
    ctx: &'a ExtractCtx<'t, 'g>,
    cfg: &'a mut FunctionCfg,
    bindings: &'a [(u32, u32, BindingId)],
    calls: &'a [(u32, u32, CallId)],
    attached_bindings: HashSet<(BlockId, BindingId)>,
    attached_calls: HashSet<(BlockId, CallId)>,
}

impl<'t, 'g> CfgLowerer<'_, 't, 'g> {
    fn attach(&mut self, block_id: BlockId, span: Span) {
        attach_events_in_span(
            self.cfg.block_mut(block_id),
            span,
            self.bindings,
            self.calls,
            &mut self.attached_bindings,
            &mut self.attached_calls,
        );
    }

    fn lower(&mut self, cur: BlockId, node: NodeRef<'t, 'g>, depth: u32) -> Option<BlockId> {
        let kind = node.kind();
        let span = self.ctx.span(node);

        if depth > MAX_WALK_DEPTH {
            self.attach(cur, span);
            return Some(cur);
        }

        if is_branch_kind(kind) {
            let cond_blk = self.cfg.add_block(BlockKind::Branch, span);
            self.cfg.connect(cur, cond_blk, EdgeKind::Fallthrough);
            let merge_blk = self.cfg.add_block(BlockKind::Basic, span);

            let (branch_bodies, has_else) = collect_branch_bodies(node);
            if branch_bodies.is_empty() {
                self.attach(cond_blk, span);
                self.cfg.connect(cond_blk, merge_blk, EdgeKind::TrueBranch);
                self.cfg.connect(cond_blk, merge_blk, EdgeKind::FalseBranch);
                return Some(merge_blk);
            }
            // Attach condition events (before first branch body).
            let first_body_start = branch_bodies[0].byte_range().start as u32;
            let cond_span = Span {
                end_byte: first_body_start,
                ..span
            };
            self.attach(cond_blk, cond_span);

            for (i, body) in branch_bodies.into_iter().enumerate() {
                let b_span = self.ctx.span(body);
                let b_blk = self.cfg.add_block(BlockKind::Basic, b_span);
                let edge = if i == 0 {
                    EdgeKind::TrueBranch
                } else {
                    EdgeKind::FalseBranch
                };
                self.cfg.connect(cond_blk, b_blk, edge);
                if let Some(end_blk) = self.lower(b_blk, body, depth + 1) {
                    self.cfg.connect(end_blk, merge_blk, EdgeKind::Fallthrough);
                }
            }
            if !has_else {
                self.cfg.connect(cond_blk, merge_blk, EdgeKind::FalseBranch);
            }
            return Some(merge_blk);
        }

        if is_loop_kind(kind) {
            let hdr = self.cfg.add_block(BlockKind::LoopHeader, span);
            self.cfg.connect(cur, hdr, EdgeKind::Fallthrough);
            let exit_blk = self.cfg.add_block(BlockKind::Basic, span);
            if let Some(body) = find_loop_body(node) {
                let body_span = self.ctx.span(body);
                if body_span.start_byte > span.start_byte {
                    self.attach(
                        hdr,
                        Span {
                            end_byte: body_span.start_byte,
                            ..span
                        },
                    );
                }
                if body_span.end_byte < span.end_byte {
                    self.attach(
                        hdr,
                        Span {
                            start_byte: body_span.end_byte,
                            ..span
                        },
                    );
                }
                let body_blk = self.cfg.add_block(BlockKind::Basic, body_span);
                self.cfg.connect(hdr, body_blk, EdgeKind::TrueBranch);
                self.cfg.connect(hdr, exit_blk, EdgeKind::FalseBranch);
                if let Some(end_blk) = self.lower(body_blk, body, depth + 1) {
                    self.cfg.connect(end_blk, hdr, EdgeKind::LoopBack);
                }
            } else {
                let body_blk = self.cfg.add_block(BlockKind::Basic, span);
                self.cfg.connect(hdr, body_blk, EdgeKind::TrueBranch);
                self.cfg.connect(hdr, exit_blk, EdgeKind::FalseBranch);
                self.attach(body_blk, span);
                self.cfg.connect(body_blk, hdr, EdgeKind::LoopBack);
            }
            return Some(exit_blk);
        }

        if is_return_node(node) {
            let ret_blk = self.cfg.add_block(BlockKind::Return, span);
            self.cfg.connect(cur, ret_blk, EdgeKind::Fallthrough);
            self.attach(ret_blk, span);
            self.cfg.connect(ret_blk, self.cfg.exit, EdgeKind::Return);
            return None;
        }

        // Flatten left/right-recursive statement spines iteratively so 10,000-statement functions
        // use O(nesting_depth) call stack instead of O(statement_count).
        if is_stmt_wrapper_kind(kind) {
            let mut active = cur;
            for child in flatten_stmt_wrappers(node) {
                active = self.lower(active, child, depth + 1)?;
            }
            return Some(active);
        }

        // Peel single-child expression/precedence wrappers (e.g. Rust `bare_match_*` or
        // `expression` chains) when they wrap a control-flow node directly.
        if let Some(inner) = peel_single_child_to_cfg(node) {
            return self.lower(cur, inner, depth + 1);
        }

        // Leaf statement/expression: attach any bindings and calls contained in this node.
        self.attach(cur, span);
        Some(cur)
    }
}

fn attach_events_in_span(
    block: &mut crate::cfg::BasicBlock,
    span: Span,
    bindings: &[(u32, u32, BindingId)],
    calls: &[(u32, u32, CallId)],
    attached_bindings: &mut HashSet<(BlockId, BindingId)>,
    attached_calls: &mut HashSet<(BlockId, CallId)>,
) {
    if span.end_byte < span.start_byte {
        return;
    }
    let b_start = bindings.partition_point(|x| x.0 < span.start_byte);
    let b_end = bindings.partition_point(|x| x.0 <= span.end_byte);
    for &(_, e, bid) in &bindings[b_start..b_end] {
        if e <= span.end_byte && attached_bindings.insert((block.id, bid)) {
            block.bindings.push(bid);
        }
    }
    let c_start = calls.partition_point(|x| x.0 < span.start_byte);
    let c_end = calls.partition_point(|x| x.0 <= span.end_byte);
    for &(_, e, cid) in &calls[c_start..c_end] {
        if e <= span.end_byte && attached_calls.insert((block.id, cid)) {
            block.calls.push(cid);
        }
    }
}

const MAX_CFG_BRANCH_ARMS: usize = 256;

fn is_switch_or_match_kind(kind: &str) -> bool {
    matches!(
        kind,
        "match_expression" | "match_statement" | "switch_statement" | "switch_expression"
    )
}

fn is_branch_arm_kind(kind: &str) -> bool {
    matches!(
        kind,
        "match_arm"
            | "block_match_arm"
            | "case_clause"
            | "case_statement"
            | "switch_clause"
            | "switch_group"
            | "default_clause"
            | "switch_section"
    )
}

fn is_branch_container_kind(kind: &str) -> bool {
    matches!(
        kind,
        "match_arms"
            | "match_arm_list"
            | "match_cases"
            | "switch_body"
            | "switch_block"
            | "switch_groups"
            | "switch_clauses"
            | "switch_cases"
            | "case_clauses"
            | "compound_statement"
            | "block_items"
            | "non_if_statement"
            | "statement"
            | "matched_statement"
            | "unconditional_matched_statement"
    )
}

fn arm_is_default_or_else(node: NodeRef<'_, '_>) -> bool {
    let kind = node.kind();
    if kind.contains("else") || kind.contains("default") {
        return true;
    }
    for child in node.children() {
        let ck = child.kind();
        if ck.contains("default") || ck == "else" {
            return true;
        }
        if ck == "switch_label" && child.children().any(|gc| gc.kind().contains("default")) {
            return true;
        }
    }
    false
}

fn collect_branch_bodies<'t, 'g>(node: NodeRef<'t, 'g>) -> (Vec<NodeRef<'t, 'g>>, bool) {
    let kind = node.kind();
    let mut branch_bodies = Vec::new();
    let mut has_else = kind == "match_expression";

    if is_switch_or_match_kind(kind) {
        let mut stack: Vec<_> = node.children().collect();
        stack.reverse();
        while let Some(cur) = stack.pop() {
            if branch_bodies.len() >= MAX_CFG_BRANCH_ARMS {
                break;
            }
            let ck = cur.kind();
            if is_branch_arm_kind(ck) {
                if arm_is_default_or_else(cur) {
                    has_else = true;
                }
                branch_bodies.push(cur);
            } else if is_branch_container_kind(ck) {
                let mut kids: Vec<_> = cur.children().collect();
                kids.reverse();
                stack.extend(kids);
            }
        }
        return (branch_bodies, has_else);
    }

    for child in node.children() {
        if branch_bodies.len() >= MAX_CFG_BRANCH_ARMS {
            break;
        }
        let ck = child.kind();
        if ck.contains("else") {
            has_else = true;
        }
        if is_block_container(ck)
            || ck.contains("else")
            || ck.contains("arm")
            || ck.contains("case")
        {
            branch_bodies.push(child);
        }
    }
    (branch_bodies, has_else)
}

fn find_loop_body<'t, 'g>(node: NodeRef<'t, 'g>) -> Option<NodeRef<'t, 'g>> {
    let children: Vec<_> = node.children().collect();
    if let Some(&b) = children.iter().rev().find(|c| is_block_container(c.kind())) {
        return Some(b);
    }
    children.into_iter().rev().find(|c| {
        matches!(
            c.kind(),
            "statements"
                | "statement_list"
                | "statement"
                | "matched_statement"
                | "unmatched_statement"
                | "nonempty_statement"
                | "simple_statement"
        )
    })
}

fn peel_single_child_to_cfg<'t, 'g>(node: NodeRef<'t, 'g>) -> Option<NodeRef<'t, 'g>> {
    let mut cur = node;
    for _ in 0..64 {
        let mut meaningful = None;
        let mut count = 0usize;
        for child in cur.children() {
            if matches!(child.kind(), ";" | ",") {
                continue;
            }
            meaningful = Some(child);
            count += 1;
            if count > 1 {
                return None;
            }
        }
        let next = meaningful?;
        let nk = next.kind();
        if is_branch_kind(nk) || is_loop_kind(nk) || is_return_node(next) {
            return Some(next);
        }
        cur = next;
    }
    None
}

fn is_branch_kind(kind: &str) -> bool {
    matches!(
        kind,
        "if_statement"
            | "if_expression"
            | "unmatched_if_statement"
            | "matched_if_statement"
            | "match_expression"
            | "match_statement"
            | "switch_statement"
            | "switch_expression"
            | "selection_statement"
            | "try_statement"
    )
}

fn is_loop_kind(kind: &str) -> bool {
    matches!(
        kind,
        "while_statement"
            | "while_expression"
            | "for_statement"
            | "for_expression"
            | "unmatched_for_statement"
            | "loop_expression"
            | "iteration_statement"
            | "do_statement"
            | "foreach_statement"
    )
}

fn is_return_node(node: NodeRef<'_, '_>) -> bool {
    let kind = node.kind();
    if matches!(
        kind,
        "return_statement" | "return_stmt" | "throw_statement" | "raise_statement"
    ) {
        return true;
    }
    // Python/Java wrap `return` / `raise` inside `(simple_statement (return) ...)`,
    // and Rust wraps `return` inside `(statement (keyword_return) ...)`.
    if matches!(kind, "simple_statement" | "statement") {
        return node
            .children()
            .next()
            .is_some_and(|c| matches!(c.kind(), "return" | "keyword_return" | "raise" | "throw"));
    }
    false
}

fn is_block_container(kind: &str) -> bool {
    matches!(
        kind,
        "block"
            | "statement_block"
            | "compound_statement"
            | "suite"
            | "strict_suite"
            | "brace_group"
    )
}

fn is_stmt_wrapper_kind(kind: &str) -> bool {
    is_block_container(kind)
        || is_branch_arm_kind(kind)
        || matches!(
            kind,
            "statements"
                | "statement_list"
                | "statement_sequence"
                | "statements_body"
                | "statements_open"
                | "statements_sep"
                | "statement"
                | "nonempty_statement"
                | "matched_statement"
                | "unconditional_matched_statement"
                | "unmatched_statement"
                | "control_statement"
                | "non_control_statement"
                | "non_if_statement"
                | "block_items"
                | "simple_statement"
                | "small_statements"
                | "closed_statement"
                | "open_statement"
                | "statement_node"
                | "block_tail"
                | "block_continuation"
                | "bare_match_continuation"
                | "else_clause"
                | "elif_clauses"
                | "elif_clause"
                | "match_arm_value"
                | "expression_statement"
        )
}

fn flatten_stmt_wrappers<'t, 'g>(root: NodeRef<'t, 'g>) -> Vec<NodeRef<'t, 'g>> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(cur) = stack.pop() {
        if is_stmt_wrapper_kind(cur.kind()) && !is_return_node(cur) {
            let mut kids: Vec<_> = cur.children().collect();
            kids.reverse();
            stack.extend(kids);
        } else {
            out.push(cur);
        }
    }
    out
}

pub(crate) fn is_list_spine(kind: &str) -> bool {
    matches!(
        kind,
        "items"
            | "statements"
            | "stmt_list"
            | "statement_list"
            | "statement_sequence"
            | "statements_body"
            | "statements_open"
            | "statements_sep"
            | "top_items"
            | "top_level_items"
            | "type_declarations"
            | "class_members"
            | "class_members_body"
            | "class_body"
            | "field_declaration_list"
            | "field_declarations"
            | "fields"
            | "declaration_list"
            | "namespace_members"
            | "members"
            | "body_items"
            | "block_items"
            | "body_tail"
            | "list"
            | "contents"
            | "pairs"
            | "elements"
            | "entries"
            | "small_statements"
            | "and_or"
            | "pipeline"
            | "pipeline_stages"
            | "block_continuation"
            | "expression_sequence"
            | "tuple_elements"
            | "array_elements"
            | "object_members"
            | "argument_list"
            | "argument_expression_list"
            | "parameter_list"
            | "parameter_type_list"
            | "block_item_list"
            | "initializer_list"
            | "enumerator_list"
            | "struct_declaration_list"
            | "init_declarator_list"
            | "nodes"
            | "children"
            | "attributes"
            | "sep_list"
            | "additive_expression"
            | "statement_additive_expression"
            | "logical_or_expression"
            | "statement_logical_or_expression"
            | "logical_and_expression"
            | "statement_logical_and_expression"
    )
}

/// Flattens a left- or right-recursive CST spine iteratively in source order (`O(1)` stack depth).
pub(crate) fn flatten_spine<'t, 'g>(root: NodeRef<'t, 'g>) -> Vec<NodeRef<'t, 'g>> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(cur) = stack.pop() {
        if is_list_spine(cur.kind()) {
            let mut kids: Vec<_> = cur.children().collect();
            kids.reverse();
            stack.extend(kids);
        } else {
            out.push(cur);
        }
    }
    out
}

pub(crate) fn span_of(file: FileId, tree: &Tree<'_>, node: NodeRef<'_, '_>) -> Span {
    let range = node.byte_range();
    let start_pt = tree.point_for_byte(range.start);
    let end_pt = tree.point_for_byte(range.end);
    Span {
        file,
        start_byte: range.start as u32,
        end_byte: range.end as u32,
        start_line: (start_pt.row + 1) as u32,
        start_col: (start_pt.column + 1) as u32,
        end_line: (end_pt.row + 1) as u32,
        end_col: (end_pt.column + 1) as u32,
    }
}

fn skip_quoted_literal(bytes: &[u8], start: usize, quote: u8) -> Option<usize> {
    let mut j = start + 1;
    while j < bytes.len() {
        if bytes[j] == b'\\' {
            j += 2;
            continue;
        }
        if bytes[j] == quote {
            return Some(j + 1);
        }
        j += 1;
    }
    None
}

fn skip_raw_rust_string(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes[start] != b'r' {
        return None;
    }
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let valid_prefix = start == 0
        || !is_ident(bytes[start - 1])
        || (bytes[start - 1] == b'b' && (start == 1 || !is_ident(bytes[start - 2])));
    if !valid_prefix {
        return None;
    }
    let mut hashes = 0usize;
    while bytes.get(start + 1 + hashes) == Some(&b'#') {
        hashes += 1;
    }
    if bytes.get(start + 1 + hashes) != Some(&b'"') {
        return None;
    }
    let mut j = start + 2 + hashes;
    while j < bytes.len() {
        if bytes[j] == b'"'
            && j + 1 + hashes <= bytes.len()
            && bytes[j + 1..j + 1 + hashes].iter().all(|&b| b == b'#')
        {
            return Some(j + 1 + hashes);
        }
        j += 1;
    }
    None
}

fn strip_outer_parens(mut s: &str) -> &str {
    for _ in 0..16 {
        let t = s.trim();
        let bytes = t.as_bytes();
        if bytes.len() < 2 || bytes[0] != b'(' || bytes[bytes.len() - 1] != b')' {
            return t;
        }
        let mut depth = 0usize;
        let mut i = 0usize;
        let mut wraps_all = false;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'r'
                && let Some(end) = skip_raw_rust_string(bytes, i)
            {
                i = end;
                continue;
            }
            if matches!(b, b'"' | b'\'' | b'`')
                && let Some(end) = skip_quoted_literal(bytes, i, b)
            {
                i = end;
                continue;
            }
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    wraps_all = i == bytes.len() - 1;
                    break;
                }
            }
            i += 1;
        }
        if wraps_all {
            s = &t[1..bytes.len() - 1];
        } else {
            return t;
        }
    }
    s.trim()
}

pub(crate) fn split_callee(callee: &str) -> (Option<String>, String) {
    let trimmed = strip_outer_parens(callee.trim()).trim();
    let bytes = trimmed.as_bytes();
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut angle_depth = 0usize;
    let mut last_sep: Option<(usize, usize)> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'r'
            && let Some(end) = skip_raw_rust_string(bytes, i)
        {
            i = end;
            continue;
        }
        if matches!(b, b'"' | b'`')
            && let Some(end) = skip_quoted_literal(bytes, i, b)
        {
            i = end;
            continue;
        }
        if b == b'\''
            && angle_depth == 0
            && let Some(end) = skip_quoted_literal(bytes, i, b)
        {
            i = end;
            continue;
        }
        match b {
            b'(' => {
                paren_depth += 1;
                i += 1;
            }
            b')' => {
                paren_depth = paren_depth.saturating_sub(1);
                i += 1;
            }
            b'[' => {
                bracket_depth += 1;
                i += 1;
            }
            b']' => {
                bracket_depth = bracket_depth.saturating_sub(1);
                i += 1;
            }
            b'{' => {
                brace_depth += 1;
                i += 1;
            }
            b'}' => {
                brace_depth = brace_depth.saturating_sub(1);
                i += 1;
            }
            _ if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                if bytes[i..].starts_with(b"::<") {
                    angle_depth += 1;
                    i += 3;
                } else if bytes[i..].starts_with(b"->") {
                    if angle_depth == 0 {
                        last_sep = Some((i, 2));
                    }
                    i += 2;
                } else if b == b'<'
                    && (angle_depth > 0
                        || (i > 0
                            && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_')))
                {
                    angle_depth += 1;
                    i += 1;
                } else if b == b'>' && angle_depth > 0 {
                    angle_depth -= 1;
                    i += 1;
                } else if angle_depth == 0
                    && (bytes[i..].starts_with(b"::") || bytes[i..].starts_with(b"?."))
                {
                    last_sep = Some((i, 2));
                    i += 2;
                } else if angle_depth == 0 && b == b'.' {
                    last_sep = Some((i, 1));
                    i += 1;
                } else {
                    i += 1;
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    if let Some((pos, len)) = last_sep {
        let recv = trimmed[..pos].trim();
        let leaf = trimmed[pos + len..].trim();
        if !leaf.is_empty() {
            return (
                (!recv.is_empty()).then(|| recv.to_string()),
                leaf.to_string(),
            );
        }
    }
    (None, trimmed.to_string())
}

pub(crate) fn unquote_string_slice(raw: &str) -> &str {
    let s = raw.trim();
    // Strip common string prefixes (b"", r"", f"", u"", r#""#).
    let s = s.trim_start_matches(['b', 'B', 'r', 'R', 'f', 'F', 'u', 'U']);
    if let Some(inner) = s
        .strip_prefix("\"\"\"")
        .and_then(|t| t.strip_suffix("\"\"\""))
    {
        return inner;
    }
    if let Some(inner) = s.strip_prefix("'''").and_then(|t| t.strip_suffix("'''")) {
        return inner;
    }
    if s.starts_with('#') {
        let hashes = s.bytes().take_while(|&b| b == b'#').count();
        let body = &s[hashes..];
        if let Some(inner) = body.strip_prefix('"')
            && inner.len() > hashes
            && inner[inner.len() - hashes..].bytes().all(|b| b == b'#')
            && inner.as_bytes()[inner.len() - hashes - 1] == b'"'
        {
            return &inner[..inner.len() - hashes - 1];
        }
    }
    for q in ['"', '\'', '`'] {
        if let Some(inner) = s.strip_prefix(q).and_then(|t| t.strip_suffix(q)) {
            return inner;
        }
    }
    s
}

pub(crate) fn unquote_string(raw: &str) -> String {
    capped_string(unquote_string_slice(raw))
}

pub(crate) fn is_string_kind(kind: &str) -> bool {
    matches!(
        kind,
        "string"
            | "raw_string"
            | "byte_string"
            | "bytes_string"
            | "string_literal"
            | "double_quoted_string"
            | "single_quoted_string"
            | "template_string"
            | "quoted_template"
            | "encoded_string"
            | "double_quoted_scalar"
            | "single_quoted_scalar"
            | "expr_string"
            | "raw_string_literal"
            | "multiline_string_literal"
            | "single_string"
            | "percent_string"
            | "json_string"
            | "char"
            | "char_literal"
    )
}

pub(crate) fn is_literal_kind(kind: &str) -> bool {
    is_string_kind(kind)
        || matches!(
            kind,
            "integer"
                | "int"
                | "float"
                | "number"
                | "number_literal"
                | "numeric_lit"
                | "expr_number"
                | "boolean"
                | "bool_lit"
                | "expr_boolean"
                | "null"
                | "null_lit"
                | "expr_null"
                | "true"
                | "false"
                | "keyword_true"
                | "keyword_false"
                | "nil"
                | "none"
                | "None"
                | "True"
                | "False"
        )
}

pub(crate) fn is_ident_kind(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "ordinary_identifier"
            | "identifier_token"
            | "expr_identifier"
            | "variable_name"
            | "preprocessor_identifier"
            | "bare_key"
            | "dot_identifier"
            | "word_text"
    )
}

/// Collect distinct identifier leaf texts inside `node` (used for RHS def-use / argument taint).
pub(crate) fn collect_identifiers<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: HashSet<&'t str> = HashSet::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        let kind = cur.kind();
        if is_string_kind(kind) {
            continue;
        }
        if is_ident_kind(kind) {
            let text = ctx.text(cur).trim();
            if !text.is_empty() && seen.insert(text) {
                out.push(text.to_string());
                if out.len() >= MAX_IDENTIFIERS_PER_EXPR {
                    break;
                }
            }
            continue;
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
    out
}

/// Checks if a CST expression node reduces down to a single literal value.
pub(crate) fn extract_literal<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    mut node: NodeRef<'t, 'g>,
) -> Option<String> {
    for _ in 0..32 {
        let kind = node.kind();
        if is_literal_kind(kind) {
            return Some(if is_string_kind(kind) {
                unquote_string(ctx.text(node))
            } else {
                capped_string(ctx.text(node).trim())
            });
        }
        let mut kids = node.children();
        let first = kids.next()?;
        if kids.next().is_some() {
            return None;
        }
        node = first;
    }
    None
}

/// Build an [`ArgExpr`] from a CST argument expression node.
pub(crate) fn make_arg<'t, 'g>(ctx: &ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) -> ArgExpr {
    let literal_value = extract_literal(ctx, node);
    let is_literal = literal_value.is_some();
    let identifiers = if is_literal {
        Vec::new()
    } else {
        collect_identifiers(ctx, node)
    };
    ArgExpr {
        text: capped_string(ctx.text(node).trim()),
        span: ctx.span(node),
        is_literal,
        literal_value,
        identifiers,
    }
}

/// Finds the first descendant matching `predicate` in depth-first pre-order.
pub(crate) fn find_first<'t, 'g>(
    node: NodeRef<'t, 'g>,
    predicate: impl Fn(NodeRef<'t, 'g>) -> bool,
) -> Option<NodeRef<'t, 'g>> {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if predicate(cur) {
            return Some(cur);
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
    None
}

/// Finds the first direct child matching a kind.
pub(crate) fn child_of_kind<'t, 'g>(node: NodeRef<'t, 'g>, kind: &str) -> Option<NodeRef<'t, 'g>> {
    node.children().find(|c| c.kind() == kind)
}

/// Collects all direct or nested argument expressions inside an argument-list CST node.
pub(crate) fn collect_args_from_list<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    arg_container: NodeRef<'t, 'g>,
    arg_item_kinds: &[&str],
) -> Vec<ArgExpr> {
    let mut args = Vec::new();
    let mut stack = vec![arg_container];
    while let Some(cur) = stack.pop() {
        let kind = cur.kind();
        if arg_item_kinds.contains(&kind) {
            let text = ctx.text(cur).trim();
            if !text.is_empty() && text != "," && text != "(" && text != ")" {
                args.push(make_arg(ctx, cur));
            }
            continue;
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
    args
}

/// Extracts the bare leaf type identifier from a syntactic type annotation string
/// (e.g. `"&'a mut std::collections::HashMap<K, V>"` -> `"HashMap"`, `"const Foo *"` -> `"Foo"`).
/// Purely syntactic — zero hardcoded stdlib or framework names.
pub(crate) fn extract_leaf_type_name(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    // Strip leading reference/pointer/qualifier prefixes iteratively.
    loop {
        let prev = s;
        s = s.trim_start();
        if let Some(rest) = s.strip_prefix('&') {
            s = rest.trim_start();
            // Strip optional Rust lifetime `'a `.
            if s.starts_with('\'') {
                let ws = s.find(|c: char| c.is_whitespace())?;
                s = s[ws..].trim_start();
            }
            continue;
        }
        if let Some(rest) = s.strip_prefix('*') {
            s = rest.trim_start();
            continue;
        }
        for kw in [
            "mut ",
            "ref ",
            "const ",
            "volatile ",
            "struct ",
            "class ",
            "enum ",
            "union ",
            "dyn ",
            "impl ",
            "box ",
        ] {
            if let Some(rest) = s.strip_prefix(kw) {
                s = rest;
                break;
            }
        }
        if s == prev {
            break;
        }
    }
    // Strip generic arguments `<...>` / `[...]`, trailing array/pointer/nullability/default.
    let cut = s
        .find(['<', '[', '(', '=', ',', ';', '{', '}'])
        .unwrap_or(s.len());
    s = s[..cut]
        .trim()
        .trim_end_matches(['?', '*', '&', '!', ' '])
        .trim();
    if s.is_empty() {
        return None;
    }
    // Take final path segment across `::`, `.`, or `\`.
    let seg = s
        .rsplit([':', '.', '\\'])
        .find(|p| !p.is_empty())
        .unwrap_or(s)
        .trim();
    if seg.is_empty() || seg.len() > 128 {
        return None;
    }
    if !is_valid_type_ident(seg) {
        return None;
    }
    Some(seg.to_string())
}

fn is_valid_type_ident(seg: &str) -> bool {
    let mut chars = seg.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    !matches!(
        seg,
        "mut"
            | "ref"
            | "const"
            | "static"
            | "fn"
            | "self"
            | "Self"
            | "super"
            | "crate"
            | "void"
            | "bool"
            | "char"
            | "str"
            | "int"
            | "float"
            | "double"
            | "long"
            | "short"
            | "byte"
            | "signed"
            | "unsigned"
            | "auto"
            | "var"
            | "let"
            | "any"
            | "unknown"
            | "never"
            | "null"
            | "nil"
            | "None"
            | "true"
            | "false"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "f32"
            | "f64"
            | "string"
            | "number"
            | "boolean"
            | "object"
            | "Some"
            | "Ok"
            | "Err"
    )
}

fn is_title_case_type(seg: &str) -> bool {
    let mut chars = seg.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_uppercase() {
        return false;
    }
    // Exclude ALL_CAPS constants like `MAX_SIZE`.
    let has_lower = seg.chars().any(|c| c.is_ascii_lowercase());
    has_lower && is_valid_type_ident(seg)
}

/// Purely syntactic inference of a binding's receiver type name from its RHS expression text.
/// Never matches or hardcodes any stdlib/framework names.
pub(crate) fn infer_syntactic_type_from_rhs(language: &str, rhs_text: &str) -> Option<String> {
    let s = rhs_text.trim();
    if s.is_empty() {
        return None;
    }
    // `new TypePath<...>(...)` across JS/TS/Java/C#/PHP/C++.
    if let Some(after_new) = s.strip_prefix("new ") {
        return extract_leaf_type_name(after_new);
    }
    match language {
        "rust" => {
            // `Path::Type::assoc_fn(...)` or `Path::Type { ... }`
            let head = s.trim_start_matches('&').trim_start();
            let head = head.strip_prefix("mut ").unwrap_or(head).trim_start();
            if let Some(brace) = head.find('{') {
                let prefix = head[..brace].trim();
                if !prefix.is_empty()
                    && !prefix
                        .contains(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ';')
                    && let Some(leaf) = extract_leaf_type_name(prefix)
                    && is_title_case_type(&leaf)
                {
                    return Some(leaf);
                }
            }
            if let Some(paren) = head.find('(') {
                let callee = head[..paren].trim();
                if let Some((type_part, _fn_part)) = callee.rsplit_once("::") {
                    let type_clean = type_part.trim_end_matches("::").trim();
                    if let Some(leaf) = extract_leaf_type_name(type_clean)
                        && is_title_case_type(&leaf)
                    {
                        return Some(leaf);
                    }
                }
            }
            None
        }
        "go" => {
            // `&pkg.Type{...}` or `Type{...}`
            let head = s.trim_start_matches('&').trim_start();
            let brace = head.find('{')?;
            let prefix = head[..brace].trim();
            if prefix.contains(|c: char| c.is_whitespace() || c == '(' || c == ')') {
                return None;
            }
            let leaf = extract_leaf_type_name(prefix)?;
            is_title_case_type(&leaf).then_some(leaf)
        }
        "python" | "kotlin" | "swift" => {
            // `pkg.TypeName(...)` or `TypeName(...)`
            let paren = s.find('(')?;
            let prefix = s[..paren].trim();
            if prefix.contains(|c: char| c.is_whitespace()) {
                return None;
            }
            let leaf = extract_leaf_type_name(prefix)?;
            is_title_case_type(&leaf).then_some(leaf)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::split_callee;

    #[test]
    fn split_callee_handles_chained_calls_and_generics() {
        assert_eq!(
            split_callee("ironoak_grammar::OwnedGrammar::from_bytes(bytes).map_err"),
            (
                Some("ironoak_grammar::OwnedGrammar::from_bytes(bytes)".into()),
                "map_err".into()
            )
        );
        assert_eq!(
            split_callee("foo::bar::<Vec<u8>>::baz"),
            (Some("foo::bar::<Vec<u8>>".into()), "baz".into())
        );
        assert_eq!(
            split_callee("std::vector<int>::push_back"),
            (Some("std::vector<int>".into()), "push_back".into())
        );
        assert_eq!(
            split_callee("Foo<Fn(A) -> B>::bar"),
            (Some("Foo<Fn(A) -> B>".into()), "bar".into())
        );
        assert_eq!(
            split_callee("a?.b[c::d].e"),
            (Some("a?.b[c::d]".into()), "e".into())
        );
        assert_eq!(split_callee("plain_call"), (None, "plain_call".into()));
        assert_eq!(
            split_callee(r#"ks.iter().rposition(|x| cx.trim(*x) == "(").and_then"#),
            (
                Some(r#"ks.iter().rposition(|x| cx.trim(*x) == "(")"#.into()),
                "and_then".into()
            )
        );
        assert_eq!(
            split_callee(r#""(".repeat"#),
            (Some(r#""(""#.into()), "repeat".into())
        );
        assert_eq!(
            split_callee("s.find(['<', '[', '(']).unwrap_or"),
            (Some("s.find(['<', '[', '('])".into()), "unwrap_or".into())
        );
        assert_eq!(
            split_callee("(self.is_sanitizer_call)"),
            (Some("self".into()), "is_sanitizer_call".into())
        );
        assert_eq!(
            split_callee("Foo::<'a, 'b>::bar"),
            (Some("Foo::<'a, 'b>".into()), "bar".into())
        );
        assert_eq!(
            split_callee(r##"r#"a(b["#.trim"##),
            (Some(r##"r#"a(b["#"##.into()), "trim".into())
        );
        assert_eq!(
            split_callee("match v { _ => R { f: v } }.method"),
            (Some("match v { _ => R { f: v } }".into()), "method".into())
        );
        assert_eq!(
            split_callee(r#"(")").foo"#),
            (Some(r#"(")")"#.into()), "foo".into())
        );
    }
}
