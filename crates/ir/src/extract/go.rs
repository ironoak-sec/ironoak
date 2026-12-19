//! Deep Go CST -> Unified Semantic IR extractor.

use ironoak::NodeRef;

use super::{
    ExtractCtx, MAX_WALK_DEPTH, capped_string, child_of_kind, collect_args_from_list,
    collect_identifiers, extract_literal, find_first, flatten_spine, is_list_spine, is_string_kind,
    unquote_string,
};
use crate::model::{
    BindingKind, ImportKind, ImportedName, ScopeKind, SymbolKind, SymbolModifiers, Visibility,
};

pub(crate) fn extract<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    walk(ctx, node, 0);
}

fn walk<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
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
            walk(ctx, child, depth + 1);
        }
        return;
    }

    match kind {
        "import_spec" => {
            extract_import_spec(ctx, node);
            return;
        }
        "function_declaration" => {
            extract_function(ctx, node, false, depth + 1);
            return;
        }
        "method_declaration" => {
            extract_function(ctx, node, true, depth + 1);
            return;
        }
        "type_spec" => {
            extract_type_spec(ctx, node, depth + 1);
            return;
        }
        "short_var_declaration" | "assignment_statement" => {
            if extract_assignment(ctx, node, depth + 1) {
                return;
            }
        }
        "call_expression" => {
            extract_call(ctx, node, depth + 1);
            return;
        }
        _ => {}
    }

    for child in node.children() {
        walk(ctx, child, depth + 1);
    }
}

fn go_visibility(name: &str) -> (Visibility, SymbolModifiers) {
    let mut mods = SymbolModifiers::NONE;
    if name.starts_with("Test") || name.starts_with("Benchmark") {
        mods.insert(SymbolModifiers::TEST);
    }
    if name.chars().next().is_some_and(|c| c.is_uppercase()) {
        mods.insert(SymbolModifiers::EXPORTED);
        (Visibility::Public, mods)
    } else {
        (Visibility::Private, mods)
    }
}

fn extract_import_spec<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    let Some(str_node) = find_first(node, |n| n.kind() == "string") else {
        return;
    };
    let module = unquote_string(ctx.text(str_node));
    let alias = child_of_kind(node, "identifier").map(|n| ctx.text(n).trim().to_string());
    let is_wildcard = ctx.text(node).trim_start().starts_with('.');
    let leaf = module.rsplit('/').next().unwrap_or(&module).to_string();
    ctx.emit_import(
        ImportKind::Import,
        module,
        vec![ImportedName {
            name: leaf,
            alias,
            is_wildcard,
        }],
        ctx.span(node),
    );
}

fn extract_function<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    is_method: bool,
    depth: u32,
) {
    let Some(name_node) = child_of_kind(node, "identifier") else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let (vis, mods) = go_visibility(&name);

    // Optional receiver type for methods (`func (s *Server) Run(...)`).
    let recv_type = if is_method {
        child_of_kind(node, "receiver").and_then(|r| {
            find_first(r, |n| {
                n.kind() == "qualified_type" || n.kind() == "identifier"
            })
            .map(|t| ctx.text(t).trim().trim_start_matches('*').to_string())
        })
    } else {
        None
    };

    let mut params = Vec::new();
    let mut param_nodes = Vec::new();
    if let Some(plist) = child_of_kind(node, "parameter_list") {
        collect_go_params(ctx, plist, &mut params, &mut param_nodes);
    }
    let return_type = child_of_kind(node, "optional_return_type").and_then(|r| {
        let t = ctx.text(r).trim();
        (!t.is_empty()).then(|| t.to_string())
    });

    let full_name = if let Some(ref recv) = recv_type {
        format!("{recv}.{name}")
    } else {
        name.clone()
    };
    let sym_id = ctx.emit_symbol(
        if is_method {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        },
        name,
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
        params,
        return_type,
        Vec::new(),
    );
    if recv_type.is_some()
        && let Some(sym) = ctx.ir.symbols.get_mut(sym_id.0 as usize)
    {
        sym.qualified_name = full_name.clone();
    }

    ctx.push_symbol_context(sym_id, full_name);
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
    if let Some(body) = child_of_kind(node, "block") {
        walk(ctx, body, depth);
        ctx.build_function_cfg(sym_id, body);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn collect_go_params<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    plist: NodeRef<'t, 'g>,
    names: &mut Vec<String>,
    spans: &mut Vec<(String, crate::model::Span)>,
) {
    let mut stack = vec![plist];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "parameter_declaration" {
            for child in cur.children() {
                if child.kind() == "identifier" {
                    let pname = ctx.text(child).trim().to_string();
                    names.push(pname.clone());
                    spans.push((pname, ctx.span(child)));
                }
            }
            continue;
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

fn extract_type_spec<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let Some(name_node) = child_of_kind(node, "identifier") else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let (vis, mods) = go_visibility(&name);
    let kind = if find_first(node, |n| n.kind() == "struct_type").is_some() {
        SymbolKind::Struct
    } else if find_first(node, |n| n.kind() == "interface_type").is_some() {
        SymbolKind::Interface
    } else {
        SymbolKind::TypeAlias
    };
    let sym_id = ctx.emit_symbol(
        kind,
        name.clone(),
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
        Vec::new(),
        None,
        Vec::new(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Type, Some(sym_id), ctx.span(node));
    for child in node.children() {
        if child.kind() != "identifier" {
            walk(ctx, child, depth);
        }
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
    if kids.len() < 3 {
        return false;
    }
    let lhs = kids[0];
    let rhs = kids[2];
    walk(ctx, lhs, depth);
    let call_mark = ctx.call_mark();
    walk(ctx, rhs, depth);
    let kind = if node.kind() == "short_var_declaration" {
        BindingKind::Local
    } else {
        BindingKind::Assign
    };
    let lhs_ids = collect_identifiers(ctx, lhs);
    let rhs_text = capped_string(ctx.text(rhs).trim());
    let rhs_ids = collect_identifiers(ctx, rhs);
    let rhs_lit = extract_literal(ctx, rhs);
    let rhs_call = ctx.last_call_in_since(call_mark, rhs);
    for name in lhs_ids {
        if name == "_" {
            continue;
        }
        ctx.emit_binding(
            name,
            kind,
            rhs_text.clone(),
            rhs_ids.clone(),
            rhs_lit.clone(),
            rhs_call,
            ctx.span(node),
        );
    }
    true
}

fn extract_call<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let kids: Vec<_> = node.children().collect();
    if kids.len() < 2 {
        return;
    }
    let callee_node = kids[0];
    let args_node = kids[1];
    walk(ctx, callee_node, depth);
    walk(ctx, args_node, depth);
    let callee = ctx.text(callee_node).trim().to_string();
    let args = collect_args_from_list(ctx, args_node, &["expression"]);
    let is_method = callee.contains('.');
    ctx.emit_call(callee, args, ctx.span(node), is_method);
}
