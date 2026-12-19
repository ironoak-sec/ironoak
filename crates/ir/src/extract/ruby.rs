//! Ruby CST -> Unified Semantic IR extractor (iterative, stack-safe).

use std::collections::HashSet;

use ironoak::NodeRef;

use super::{
    ExtractCtx, MAX_WALK_DEPTH, capped_string, collect_identifiers, find_first, unquote_string,
};
use crate::model::{
    ArgExpr, BindingKind, ImportKind, ScopeKind, SymbolKind, SymbolModifiers, Visibility,
};

fn flatten_body_items<'t, 'g>(node: NodeRef<'t, 'g>) -> Vec<NodeRef<'t, 'g>> {
    let mut items = Vec::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "_body_opt" | "_body_items" | "_body_item" | "program" | "method_parameters" => {
                let mut kids: Vec<_> = cur.children().collect();
                kids.reverse();
                stack.extend(kids);
            }
            _ => items.push(cur),
        }
    }
    items
}

pub(crate) fn extract<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let items = flatten_body_items(root);
    extract_items(ctx, &items, 0);
}

fn extract_items<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, items: &[NodeRef<'t, 'g>], depth: u32) {
    if depth > MAX_WALK_DEPTH {
        return;
    }
    let mut i = 0;
    while i < items.len() {
        let node = items[i];
        match node.kind() {
            "module_definition" => {
                let inner = collect_block_inner(node);
                let name_info = extract_const_path(ctx, &inner);
                let (name, name_span, body_start) =
                    name_info.unwrap_or_else(|| ("<module>".into(), ctx.span(node), 0));
                let sym_id = ctx.emit_symbol(
                    SymbolKind::Module,
                    name.clone(),
                    Visibility::Public,
                    SymbolModifiers::NONE,
                    ctx.span(node),
                    name_span,
                    Vec::new(),
                    None,
                    Vec::new(),
                );
                ctx.push_symbol_context(sym_id, name);
                ctx.push_scope(ScopeKind::Module, Some(sym_id), ctx.span(node));
                extract_items(ctx, &inner[body_start..], depth + 1);
                ctx.pop_scope();
                ctx.pop_symbol_context();
            }
            "class_definition" => {
                let inner = collect_block_inner(node);
                let (name, name_span, body_start) = extract_const_path(ctx, &inner)
                    .unwrap_or_else(|| ("<singleton>".into(), ctx.span(node), 0));
                let sym_id = ctx.emit_symbol(
                    SymbolKind::Class,
                    name.clone(),
                    Visibility::Public,
                    SymbolModifiers::NONE,
                    ctx.span(node),
                    name_span,
                    Vec::new(),
                    None,
                    Vec::new(),
                );
                ctx.push_symbol_context(sym_id, name);
                ctx.push_scope(ScopeKind::Type, Some(sym_id), ctx.span(node));
                extract_items(ctx, &inner[body_start..], depth + 1);
                ctx.pop_scope();
                ctx.pop_symbol_context();
            }
            "method_definition" => {
                let mut name = String::new();
                let mut name_span = ctx.span(node);
                let mut modifiers = SymbolModifiers::NONE;
                let mut params = Vec::new();
                let mut seen_params: HashSet<String> = HashSet::new();
                if let Some(target) = find_first(node, |n| n.kind() == "_def_target") {
                    let target_text = ctx.text(target).trim();
                    if target_text.starts_with("self.") || target_text.contains('.') {
                        modifiers.insert(SymbolModifiers::STATIC);
                    }
                    name = target_text
                        .rsplit_once('.')
                        .map(|(_, m)| m)
                        .unwrap_or(target_text)
                        .to_string();
                    name_span = ctx.span(target);
                }
                let mut param_nodes = Vec::new();
                if let Some(pnode) = find_first(node, |n| n.kind() == "method_parameters") {
                    let pitems = flatten_body_items(pnode);
                    for p in pitems {
                        if p.kind() == "identifier" {
                            let t = ctx.text(p).trim().to_string();
                            if seen_params.insert(t.clone()) {
                                params.push(t.clone());
                                param_nodes.push((t, ctx.span(p)));
                            }
                        }
                    }
                }
                let sym_kind = if ctx.current_symbol().is_some() {
                    SymbolKind::Method
                } else {
                    SymbolKind::Function
                };
                let sym_id = ctx.emit_symbol(
                    sym_kind,
                    name.clone(),
                    Visibility::Public,
                    modifiers,
                    ctx.span(node),
                    name_span,
                    params,
                    None,
                    Vec::new(),
                );
                ctx.push_symbol_context(sym_id, name);
                ctx.push_scope(ScopeKind::Function, Some(sym_id), ctx.span(node));
                for (pname, pspan) in param_nodes {
                    ctx.emit_binding(
                        pname,
                        BindingKind::Param,
                        String::new(),
                        Vec::new(),
                        None,
                        None,
                        pspan,
                    );
                }
                if let Some(body) = node.children().find(|c| c.kind() == "_body_opt") {
                    let inner = flatten_body_items(body);
                    extract_items(ctx, &inner, depth + 1);
                    ctx.build_function_cfg(sym_id, body);
                }
                ctx.pop_scope();
                ctx.pop_symbol_context();
            }
            "string" | "heredoc_body" | "subshell" | "percent_string" | "regex" => {
                ctx.emit_string(node);
                // Descend into `interpolation` children inside strings/heredocs.
                let mut walk = vec![node];
                while let Some(cur) = walk.pop() {
                    if cur.kind() == "interpolation" {
                        let inner = collect_block_inner(cur);
                        extract_items(ctx, &inner, depth + 1);
                        continue;
                    }
                    let mut kids: Vec<_> = cur.children().collect();
                    kids.reverse();
                    walk.extend(kids);
                }
            }
            "if_expression" | "unless_expression" | "case_expression" | "while_expression"
            | "until_expression" | "for_expression" | "begin_expression" | "do_block" | "block"
            | "parenthesized" | "array" => {
                let inner = collect_block_inner(node);
                extract_items(ctx, &inner, depth + 1);
            }
            "identifier" => {
                let text = ctx.text(node).trim();
                // Ruby imports: `require`, `require_relative`, `include`, `extend`, `prepend`
                if matches!(
                    text,
                    "require" | "require_relative" | "include" | "extend" | "prepend"
                ) && i + 1 < items.len()
                {
                    let next = items[i + 1];
                    let target = if next.kind() == "parenthesized" {
                        let arg_text = ctx.text(next).trim();
                        unquote_string(arg_text.trim_start_matches('(').trim_end_matches(')'))
                    } else if next.kind() == "string" {
                        unquote_string(ctx.text(next))
                    } else if next.kind() == "constant" {
                        extract_const_path(ctx, &items[i + 1..])
                            .map(|(p, _, _)| p)
                            .unwrap_or_else(|| ctx.text(next).trim().to_string())
                    } else {
                        String::new()
                    };
                    if !target.is_empty() {
                        let kind = if text.starts_with("require") {
                            ImportKind::Import
                        } else {
                            ImportKind::Include
                        };
                        ctx.emit_import(kind, target, Vec::new(), ctx.span(node));
                    }
                }
                // Local variable assignment: `q = expr`
                if i + 2 < items.len() && ctx.text(items[i + 1]).trim() == "=" {
                    let mut rhs_ids = Vec::new();
                    let mut rhs_end = i + 2;
                    let assign_line = ctx.span(node).start_line;
                    while rhs_end < items.len()
                        && ctx.span(items[rhs_end]).start_line == assign_line
                        && ctx.text(items[rhs_end]).trim() != ";"
                    {
                        rhs_ids.extend(collect_identifiers(ctx, items[rhs_end]));
                        rhs_end += 1;
                    }
                    let rhs_start_byte = items[i + 2].byte_range().start;
                    let rhs_end_byte = items[rhs_end.saturating_sub(1)].byte_range().end;
                    let rhs_text = capped_string(
                        ctx.tree
                            .source()
                            .get(rhs_start_byte..rhs_end_byte)
                            .unwrap_or("")
                            .trim(),
                    );
                    ctx.emit_binding(
                        text.to_string(),
                        BindingKind::Assign,
                        rhs_text,
                        rhs_ids,
                        None,
                        None,
                        ctx.span(node),
                    );
                }
                // Parenthesized call `foo(...)`
                if i + 1 < items.len() && items[i + 1].kind() == "parenthesized" {
                    let arg_node = items[i + 1];
                    let callee = if i >= 2 && matches!(items[i - 1].kind(), "." | "&.") {
                        format!("{}.{}", ctx.text(items[i - 2]).trim(), text)
                    } else {
                        text.to_string()
                    };
                    let arg_text = ctx.text(arg_node).trim();
                    let inner_text = arg_text
                        .strip_prefix('(')
                        .and_then(|s| s.strip_suffix(')'))
                        .unwrap_or(arg_text)
                        .trim();
                    let args = if inner_text.is_empty() {
                        Vec::new()
                    } else {
                        vec![ArgExpr {
                            text: capped_string(inner_text),
                            span: ctx.span(arg_node),
                            is_literal: false,
                            literal_value: None,
                            identifiers: collect_identifiers(ctx, arg_node),
                        }]
                    };
                    ctx.emit_call(
                        callee,
                        args,
                        ctx.span(node),
                        i >= 2 && items[i - 1].kind() == ".",
                    );
                }
                // Assignment `x = expr`
                if i + 2 < items.len()
                    && items[i + 1].kind() == "assign_op"
                    && ctx.text(items[i + 1]).trim() == "="
                {
                    let rhs = items[i + 2];
                    ctx.emit_binding(
                        text.to_string(),
                        BindingKind::Assign,
                        capped_string(ctx.text(rhs).trim()),
                        collect_identifiers(ctx, rhs),
                        (rhs.kind() == "string").then(|| unquote_string(ctx.text(rhs))),
                        None,
                        ctx.span(node),
                    );
                }
            }
            "dot_identifier" => {
                let text = ctx.text(node).trim();
                if i + 1 < items.len() && items[i + 1].kind() == "parenthesized" {
                    let arg_node = items[i + 1];
                    let callee = if i >= 2 {
                        format!("{}.{}", ctx.text(items[i - 2]).trim(), text)
                    } else {
                        text.to_string()
                    };
                    let args = vec![ArgExpr {
                        text: capped_string(ctx.text(arg_node).trim()),
                        span: ctx.span(arg_node),
                        is_literal: false,
                        literal_value: None,
                        identifiers: collect_identifiers(ctx, arg_node),
                    }];
                    ctx.emit_call(callee, args, ctx.span(node), true);
                }
            }
            _ => {}
        }
        i += 1;
    }
}

fn collect_block_inner<'t, 'g>(node: NodeRef<'t, 'g>) -> Vec<NodeRef<'t, 'g>> {
    if let Some(body) = node.children().find(|c| c.kind() == "_body_opt") {
        flatten_body_items(body)
    } else {
        Vec::new()
    }
}

fn extract_const_path<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    items: &[NodeRef<'t, 'g>],
) -> Option<(String, crate::model::Span, usize)> {
    let mut idx = 0;
    if idx < items.len() && items[idx].kind() == "::" {
        idx += 1;
    }
    if idx >= items.len() || !matches!(items[idx].kind(), "constant" | "dot_constant") {
        return None;
    }
    let start_span = ctx.span(items[idx]);
    let mut path = ctx.text(items[idx]).trim().to_string();
    idx += 1;
    while idx + 1 < items.len()
        && items[idx].kind() == "::"
        && matches!(items[idx + 1].kind(), "constant" | "dot_constant")
    {
        path.push_str("::");
        path.push_str(ctx.text(items[idx + 1]).trim());
        idx += 2;
    }
    Some((path, start_span, idx))
}
