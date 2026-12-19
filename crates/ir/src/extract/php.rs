//! PHP CST -> Unified Semantic IR extractor.

use ironoak::NodeRef;

use super::{
    ExtractCtx, capped_string, collect_args_from_list, collect_identifiers, extract_literal,
    find_first, flatten_spine, is_list_spine, is_string_kind,
};
use crate::model::{
    BindingKind, ImportKind, ImportedName, ScopeKind, SymbolKind, SymbolModifiers, Visibility,
};

pub(crate) fn extract<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    walk(ctx, node, 0);
}

fn walk<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    if depth > 256 {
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
        "import_declaration" => {
            extract_use(ctx, node);
            return;
        }
        "class_declaration"
        | "interface_declaration"
        | "trait_declaration"
        | "enum_declaration" => {
            extract_type(ctx, node, depth + 1);
            return;
        }
        "function_declaration" | "method_declaration" => {
            extract_function(ctx, node, depth + 1);
            return;
        }
        "assignment_expression" | "assigned_operand" => {
            if extract_assignment(ctx, node, depth + 1) {
                return;
            }
        }
        "postfix_expression" if extract_call_if_present(ctx, node, depth + 1) => {
            return;
        }
        _ => {}
    }

    for child in node.children() {
        walk(ctx, child, depth + 1);
    }
}

fn extract_use<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    let raw = ctx
        .text(node)
        .trim()
        .trim_start_matches("use")
        .trim()
        .trim_end_matches(';')
        .trim();
    let raw = raw
        .strip_prefix("function ")
        .or_else(|| raw.strip_prefix("const "))
        .unwrap_or(raw)
        .trim();
    if raw.is_empty() {
        return;
    }
    let (module, alias) = match raw.split_once(" as ") {
        Some((m, a)) => (m.trim(), Some(a.trim().to_string())),
        None => (raw, None),
    };
    let leaf = module
        .rsplit('\\')
        .next()
        .unwrap_or(module)
        .trim()
        .to_string();
    ctx.emit_import(
        ImportKind::Use,
        module.to_string(),
        vec![ImportedName {
            name: leaf,
            alias,
            is_wildcard: false,
        }],
        ctx.span(node),
    );
}

fn extract_type<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let Some(name_node) = find_first(node, |n| n.kind() == "identifier") else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let sym_kind = match node.kind() {
        "interface_declaration" => SymbolKind::Interface,
        "trait_declaration" => SymbolKind::Trait,
        "enum_declaration" => SymbolKind::Enum,
        _ => SymbolKind::Class,
    };
    let sym_id = ctx.emit_symbol(
        sym_kind,
        name.clone(),
        Visibility::Public,
        SymbolModifiers::EXPORTED,
        ctx.span(node),
        ctx.span(name_node),
        Vec::new(),
        None,
        Vec::new(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Type, Some(sym_id), ctx.span(node));
    for child in node.children() {
        walk(ctx, child, depth + 1);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_function<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let Some(name_node) = find_first(node, |n| n.kind() == "identifier") else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let raw = ctx.text(node);
    let vis = if raw.contains("private ") {
        Visibility::Private
    } else if raw.contains("protected ") {
        Visibility::Protected
    } else {
        Visibility::Public
    };
    let mut mods = SymbolModifiers::NONE;
    if vis == Visibility::Public {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    if raw.contains("static ") {
        mods.insert(SymbolModifiers::STATIC);
    }
    let sym_kind = if node.kind() == "method_declaration" {
        SymbolKind::Method
    } else {
        SymbolKind::Function
    };

    let mut params = Vec::new();
    let mut param_nodes = Vec::new();
    if let Some(pnode) = find_first(node, |n| n.kind() == "parameters") {
        let mut stack = vec![pnode];
        while let Some(cur) = stack.pop() {
            if cur.kind() == "parameter_variable" || cur.kind() == "variable_name" {
                let raw_name = ctx.text(cur).trim();
                let pname = raw_name.trim_start_matches('$').to_string();
                params.push(raw_name.to_string());
                param_nodes.push((pname, ctx.span(cur)));
                continue;
            }
            let mut kids: Vec<_> = cur.children().collect();
            kids.reverse();
            stack.extend(kids);
        }
    }

    let sym_id = ctx.emit_symbol(
        sym_kind,
        name.clone(),
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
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
    if let Some(body) = find_first(node, |n| n.kind() == "block") {
        walk(ctx, body, depth + 1);
        ctx.build_function_cfg(sym_id, body);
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
    walk(ctx, lhs, depth + 1);
    let call_mark = ctx.call_mark();
    walk(ctx, rhs, depth + 1);
    let var = ctx.text(lhs).trim().trim_start_matches('$').to_string();
    if !var.is_empty() {
        ctx.emit_binding(
            var,
            BindingKind::Assign,
            capped_string(ctx.text(rhs).trim()),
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
    if kids.len() >= 2 && kids.last().is_some_and(|k| k.kind() == "arguments") {
        let args_node = *kids.last().unwrap();
        let callee_end = args_node.byte_range().start;
        let callee_start = node.byte_range().start;
        for &k in &kids[..kids.len() - 1] {
            walk(ctx, k, depth + 1);
        }
        walk(ctx, args_node, depth + 1);
        let callee = ctx.tree.source()[callee_start..callee_end]
            .trim()
            .to_string();
        let args = collect_args_from_list(ctx, args_node, &["argument"]);
        let is_method = callee.contains("->") || callee.contains("::");
        ctx.emit_call(callee, args, ctx.span(node), is_method);
        return true;
    }
    false
}
