//! Deep Python CST -> Unified Semantic IR extractor.

use std::collections::HashSet;

use ironoak::NodeRef;

use super::{
    ExtractCtx, MAX_WALK_DEPTH, capped_string, child_of_kind, collect_args_from_list,
    collect_identifiers, extract_literal, find_first, flatten_spine, is_list_spine, is_string_kind,
};
use crate::model::{
    BindingKind, ImportKind, ImportedName, ScopeKind, SymbolKind, SymbolModifiers, Visibility,
};

pub(crate) fn extract<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    walk(ctx, node, &[], 0);
}

fn walk<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    pending_decorators: &[String],
    depth: u32,
) {
    if depth > MAX_WALK_DEPTH {
        return;
    }
    let kind = node.kind();
    if is_string_kind(kind) {
        ctx.emit_string(node);
        return;
    }
    if is_list_spine(kind) {
        for child in flatten_spine(node) {
            walk(ctx, child, &[], depth + 1);
        }
        return;
    }

    match kind {
        "decorated_definition" => {
            let mut decs = Vec::new();
            for child in node.children() {
                if child.kind().contains("decorator") {
                    for line in ctx.text(child).lines() {
                        let t = line.trim();
                        if t.starts_with('@') {
                            decs.push(t.to_string());
                        }
                    }
                } else {
                    walk(ctx, child, &decs, depth + 1);
                }
            }
            return;
        }
        "function_definition" | "async_function_definition" => {
            extract_function(ctx, node, pending_decorators, depth + 1);
            return;
        }
        "class_definition" => {
            extract_class(ctx, node, pending_decorators, depth + 1);
            return;
        }
        "simple_statement" => {
            let text = ctx.text(node).trim();
            if text.starts_with("import ") || text.starts_with("from ") {
                extract_import(ctx, node);
                return;
            }
        }
        "assignment" | "annotated_assignment" | "augmented_assignment" => {
            if extract_assignment(ctx, node, depth + 1) {
                return;
            }
        }
        "postfix" | "stmt_postfix" | "call_postfix"
            if extract_call_if_present(ctx, node, depth + 1) =>
        {
            return;
        }
        _ => {}
    }

    for child in node.children() {
        walk(ctx, child, &[], depth + 1);
    }
}

fn extract_import<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    let raw = ctx.text(node).trim();
    if let Some(rest) = raw.strip_prefix("from ") {
        if let Some((module_part, names_part)) = rest.split_once(" import ") {
            let module = module_part.trim().to_string();
            let names = parse_py_import_names(names_part);
            ctx.emit_import(ImportKind::Import, module, names, ctx.span(node));
        }
    } else if let Some(rest) = raw.strip_prefix("import ") {
        for part in rest.split(',') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            let (module, alias) = match p.split_once(" as ") {
                Some((m, a)) => (m.trim().to_string(), Some(a.trim().to_string())),
                None => (p.to_string(), None),
            };
            ctx.emit_import(
                ImportKind::Import,
                module.clone(),
                vec![ImportedName {
                    name: module,
                    alias,
                    is_wildcard: false,
                }],
                ctx.span(node),
            );
        }
    }
}

fn parse_py_import_names(s: &str) -> Vec<ImportedName> {
    let inner = s.trim().trim_start_matches('(').trim_end_matches(')');
    inner
        .split(',')
        .filter_map(|part| {
            let p = part.trim();
            if p.is_empty() {
                return None;
            }
            if p == "*" {
                return Some(ImportedName {
                    name: "*".to_string(),
                    alias: None,
                    is_wildcard: true,
                });
            }
            let (name, alias) = match p.split_once(" as ") {
                Some((n, a)) => (n.trim().to_string(), Some(a.trim().to_string())),
                None => (p.to_string(), None),
            };
            Some(ImportedName {
                name,
                alias,
                is_wildcard: false,
            })
        })
        .collect()
}

fn extract_function<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    decorators: &[String],
    depth: u32,
) {
    let Some(name_node) = child_of_kind(node, "name")
        .and_then(|n| find_first(n, |c| c.kind() == "identifier"))
        .or_else(|| find_first(node, |c| c.kind() == "identifier"))
    else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let vis = if name.starts_with('_') && !name.starts_with("__") {
        Visibility::Private
    } else {
        Visibility::Public
    };
    let mut mods = SymbolModifiers::NONE;
    if node.kind() == "async_function_definition"
        || ctx.text(node).trim_start().starts_with("async ")
    {
        mods.insert(SymbolModifiers::ASYNC);
    }
    if name.starts_with("test_") {
        mods.insert(SymbolModifiers::TEST);
    }
    if vis == Visibility::Public {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    let is_method = ctx
        .current_symbol()
        .and_then(|id| ctx.ir.symbol(id))
        .is_some_and(|s| s.kind == SymbolKind::Class);
    let kind = if is_method {
        SymbolKind::Method
    } else {
        SymbolKind::Function
    };

    let mut params = Vec::new();
    let mut param_nodes = Vec::new();
    if let Some(pnode) = find_first(node, |n| n.kind() == "parameters") {
        collect_py_params(ctx, pnode, &mut params, &mut param_nodes);
    }

    let sym_id = ctx.emit_symbol(
        kind,
        name.clone(),
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
        params,
        None,
        decorators.to_vec(),
    );

    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Function, Some(sym_id), ctx.span(node));

    for (pname, pspan, pty) in param_nodes {
        let bid = ctx.emit_binding(
            pname,
            BindingKind::Param,
            String::new(),
            Vec::new(),
            None,
            None,
            pspan,
        );
        ctx.set_binding_type(bid, pty);
    }

    if let Some(suite) = find_first(node, |n| n.kind() == "suite") {
        walk(ctx, suite, &[], depth);
        ctx.build_function_cfg(sym_id, suite);
    }

    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn collect_py_params<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    pnode: NodeRef<'t, 'g>,
    names: &mut Vec<String>,
    spans: &mut Vec<(String, crate::model::Span, Option<String>)>,
) {
    // Parse parameter names from parameter children without recursing into type annotations/defaults.
    let mut seen: HashSet<String> = names.iter().cloned().collect();
    let mut stack = vec![pnode];
    while let Some(cur) = stack.pop() {
        let k = cur.kind();
        if k.ends_with("parameter") || k == "typed_parameter" || k == "default_parameter" {
            if let Some(id_node) = find_first(cur, |n| n.kind() == "identifier") {
                let pname = ctx.text(id_node).trim().to_string();
                let pty = ctx
                    .text(cur)
                    .split('=')
                    .next()
                    .and_then(|h| h.split_once(':'))
                    .and_then(|(_, ty)| super::extract_leaf_type_name(ty));
                if seen.insert(pname.clone()) {
                    names.push(pname.clone());
                    spans.push((pname, ctx.span(id_node), pty));
                }
            }
            continue;
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

fn extract_class<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    decorators: &[String],
    depth: u32,
) {
    let Some(name_node) = child_of_kind(node, "name")
        .and_then(|n| find_first(n, |c| c.kind() == "identifier"))
        .or_else(|| find_first(node, |c| c.kind() == "identifier"))
    else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let vis = if name.starts_with('_') {
        Visibility::Private
    } else {
        Visibility::Public
    };
    let mut mods = SymbolModifiers::NONE;
    if vis == Visibility::Public {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    let sym_id = ctx.emit_symbol(
        SymbolKind::Class,
        name.clone(),
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
        Vec::new(),
        None,
        decorators.to_vec(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Type, Some(sym_id), ctx.span(node));
    if let Some(suite) = find_first(node, |n| n.kind() == "suite") {
        walk(ctx, suite, &[], depth);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_assignment<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    depth: u32,
) -> bool {
    let kids: Vec<_> = node.children().collect();
    let Some(&rhs) = kids.last() else {
        return false;
    };
    if kids.len() < 2 {
        return false;
    }
    let lhs = kids[0];
    walk(ctx, lhs, &[], depth);
    let call_mark = ctx.call_mark();
    walk(ctx, rhs, &[], depth);
    let lhs_text = ctx.text(lhs).trim();
    let kind = if lhs_text.contains('.') {
        BindingKind::FieldAssign
    } else {
        BindingKind::Assign
    };
    let var_name = lhs_text
        .split(':')
        .next()
        .unwrap_or(lhs_text)
        .trim()
        .to_string();
    if !var_name.is_empty() {
        let rhs_text = capped_string(ctx.text(rhs).trim().trim_start_matches('=').trim());
        ctx.emit_binding(
            var_name,
            kind,
            rhs_text,
            collect_identifiers(ctx, rhs),
            extract_literal(ctx, rhs),
            ctx.last_call_in_since(call_mark, rhs),
            ctx.span(node),
        );
    }
    true
}

fn extract_call_if_present<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    depth: u32,
) -> bool {
    let kids: Vec<_> = node.children().collect();
    // Python call: `[callee, "(", arguments?, ")"]` or `[callee, "(", ")"]`
    if kids.len() >= 3
        && let Some(&last) = kids.last()
        && ctx.text(kids[1]) == "("
        && ctx.text(last) == ")"
    {
        let callee_node = kids[0];
        walk(ctx, callee_node, &[], depth);
        let mut args = Vec::new();
        for &arg_child in &kids[2..kids.len() - 1] {
            walk(ctx, arg_child, &[], depth);
            args.extend(collect_args_from_list(ctx, arg_child, &["argument"]));
        }
        let callee = ctx.text(callee_node).trim().to_string();
        let is_method = callee.contains('.');
        ctx.emit_call(callee, args, ctx.span(node), is_method);
        return true;
    }
    false
}
