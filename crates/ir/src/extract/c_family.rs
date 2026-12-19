//! C and C++ CST -> Unified Semantic IR extractor.

use ironoak::NodeRef;

use super::{
    ExtractCtx, capped_string, collect_args_from_list, collect_identifiers, extract_literal,
    find_first, flatten_spine, is_list_spine, is_string_kind, unquote_string,
};
use crate::model::{
    BindingKind, ImportKind, ImportedName, ScopeKind, SymbolKind, SymbolModifiers, Visibility,
};

pub(crate) fn extract<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    walk(ctx, node, 0);
}

fn walk<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    if depth > 256 {
        // Fallback iterative scan for pathologically deep CST spines (e.g. huge initializer chains).
        let mut stack = vec![node];
        while let Some(cur) = stack.pop() {
            if is_string_kind(cur.kind()) {
                ctx.emit_string(cur);
                continue;
            }
            let mut kids: Vec<_> = cur.children().collect();
            kids.reverse();
            stack.extend(kids);
        }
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
        "preproc_include" | "preprocessor_include" => {
            extract_include(ctx, node);
            return;
        }
        "function_definition" => {
            extract_function(ctx, node, depth + 1);
            return;
        }
        "namespace_definition" => {
            extract_namespace(ctx, node, depth + 1);
            return;
        }
        "struct_specifier" | "class_specifier" | "enum_specifier" => {
            if extract_type_spec(ctx, node, depth + 1) {
                return;
            }
        }
        "init_declarator" => {
            extract_init_declarator(ctx, node, depth + 1);
            return;
        }
        "assignment_expression" => {
            if extract_assignment(ctx, node, depth + 1) {
                return;
            }
        }
        "call_expression" => {
            extract_call_node(ctx, node, depth + 1);
            return;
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

fn extract_include<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    let raw = ctx.text(node);
    let target = raw
        .trim()
        .trim_start_matches('#')
        .trim()
        .trim_start_matches("include")
        .trim();
    let module = unquote_string(target.trim_start_matches('<').trim_end_matches('>'));
    if !module.is_empty() {
        ctx.emit_import(
            ImportKind::Include,
            module.clone(),
            vec![ImportedName {
                name: module,
                alias: None,
                is_wildcard: false,
            }],
            ctx.span(node),
        );
    }
}

fn extract_function<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let decl = find_first(node, |n| n.kind() == "function_declarator").unwrap_or(node);
    let Some(name_node) = find_first(decl, |n| n.kind() == "identifier") else {
        for child in node.children() {
            walk(ctx, child, depth);
        }
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let raw = ctx.text(node);
    let mut mods = SymbolModifiers::NONE;
    let vis = if raw.trim_start().starts_with("static ") {
        mods.insert(SymbolModifiers::STATIC);
        Visibility::Private
    } else {
        mods.insert(SymbolModifiers::EXPORTED);
        Visibility::Public
    };
    let is_method = ctx
        .current_symbol()
        .and_then(|id| ctx.ir.symbol(id))
        .is_some_and(|s| matches!(s.kind, SymbolKind::Class | SymbolKind::Struct));

    let mut params = Vec::new();
    let mut param_nodes = Vec::new();
    if let Some(plist) = find_first(decl, |n| n.kind() == "parameter_list") {
        let mut stack = vec![plist];
        while let Some(cur) = stack.pop() {
            if cur.kind() == "parameter_declaration" || cur.kind() == "formal_parameter" {
                let ids = collect_identifiers(ctx, cur);
                if let Some(pname) = ids.last().cloned()
                    && pname != "void"
                {
                    params.push(pname.clone());
                    param_nodes.push((pname, ctx.span(cur)));
                }
                continue;
            }
            let mut kids: Vec<_> = cur.children().collect();
            kids.reverse();
            stack.extend(kids);
        }
    }

    let sym_id = ctx.emit_symbol(
        if is_method {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        },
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
    if let Some(body) = find_first(node, |n| n.kind() == "compound_statement") {
        walk(ctx, body, depth);
        ctx.build_function_cfg(sym_id, body);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_namespace<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let name_node = find_first(node, |n| n.kind() == "identifier");
    let (name, nspan) = match name_node {
        Some(n) => (ctx.text(n).trim().to_string(), ctx.span(n)),
        None => ("<anonymous>".to_string(), ctx.span(node)),
    };
    let sym_id = ctx.emit_symbol(
        SymbolKind::Module,
        name.clone(),
        Visibility::Public,
        SymbolModifiers::NONE,
        ctx.span(node),
        nspan,
        Vec::new(),
        None,
        Vec::new(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Module, Some(sym_id), ctx.span(node));
    for child in node.children() {
        walk(ctx, child, depth);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_type_spec<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    depth: u32,
) -> bool {
    // Only emit a type symbol when there is a body (`{ ... }`), not bare forward/type references.
    if !ctx.text(node).contains('{') {
        return false;
    }
    let Some(name_node) = find_first(node, |n| n.kind() == "identifier") else {
        return false;
    };
    let name = ctx.text(name_node).trim().to_string();
    let sym_kind = match node.kind() {
        "class_specifier" => SymbolKind::Class,
        "enum_specifier" => SymbolKind::Enum,
        _ => SymbolKind::Struct,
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
        walk(ctx, child, depth);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
    true
}

fn extract_init_declarator<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    depth: u32,
) {
    let kids: Vec<_> = node.children().collect();
    if kids.len() >= 3 && ctx.text(kids[1]).trim() == "=" {
        let lhs = kids[0];
        let rhs = kids[2];
        let call_mark = ctx.call_mark();
        walk(ctx, rhs, depth);
        if let Some(id) = find_first(lhs, |n| {
            matches!(n.kind(), "identifier" | "ordinary_identifier")
        }) {
            ctx.emit_binding(
                ctx.text(id).trim().to_string(),
                BindingKind::Local,
                capped_string(ctx.text(rhs).trim()),
                collect_identifiers(ctx, rhs),
                extract_literal(ctx, rhs),
                ctx.last_call_in_since(call_mark, rhs),
                ctx.span(node),
            );
        }
        return;
    }
    // Ironoak C grammar: (init_declarator (ordinary_declarator ...) (optional_initializer "=" (initializer_value ...)))
    if let Some(opt_init) = kids
        .iter()
        .copied()
        .find(|n| n.kind() == "optional_initializer")
    {
        let init_kids: Vec<_> = opt_init.children().collect();
        if let Some(rhs) = init_kids
            .iter()
            .copied()
            .find(|n| n.kind() == "initializer_value")
            .or_else(|| (init_kids.len() >= 2).then(|| init_kids[1]))
        {
            let call_mark = ctx.call_mark();
            walk(ctx, rhs, depth);
            if let Some(id) = find_first(kids[0], |n| {
                matches!(n.kind(), "identifier" | "ordinary_identifier")
            }) {
                ctx.emit_binding(
                    ctx.text(id).trim().to_string(),
                    BindingKind::Local,
                    capped_string(ctx.text(rhs).trim()),
                    collect_identifiers(ctx, rhs),
                    extract_literal(ctx, rhs),
                    ctx.last_call_in_since(call_mark, rhs),
                    ctx.span(node),
                );
            }
            return;
        }
    }
    for child in kids {
        walk(ctx, child, depth);
    }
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
    let op = ctx.text(kids[1]).trim();
    if !op.ends_with('=') || op == "==" || op == "!=" || op == "<=" || op == ">=" {
        return false;
    }
    let lhs = kids[0];
    let rhs = kids[2];
    walk(ctx, lhs, depth);
    let call_mark = ctx.call_mark();
    walk(ctx, rhs, depth);
    let var = ctx.text(lhs).trim().to_string();
    if !var.is_empty() {
        let kind = if var.contains('.') || var.contains("->") {
            BindingKind::FieldAssign
        } else {
            BindingKind::Assign
        };
        ctx.emit_binding(
            var,
            kind,
            capped_string(ctx.text(rhs).trim()),
            collect_identifiers(ctx, rhs),
            extract_literal(ctx, rhs),
            ctx.last_call_in_since(call_mark, rhs),
            ctx.span(node),
        );
    }
    true
}

fn extract_call_node<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let kids: Vec<_> = node.children().collect();
    let Some(&callee_node) = kids.first() else {
        return;
    };
    walk(ctx, callee_node, depth);
    let mut args = Vec::new();
    for &k in &kids[1..] {
        walk(ctx, k, depth);
        args.extend(collect_args_from_list(
            ctx,
            k,
            &["assignment_expression", "expression"],
        ));
    }
    let callee = ctx.text(callee_node).trim().to_string();
    if !callee.is_empty() {
        let is_method = callee.contains('.') || callee.contains("->");
        ctx.emit_call(callee, args, ctx.span(node), is_method);
    }
}

fn extract_call_if_present<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    depth: u32,
) -> bool {
    let kids: Vec<_> = node.children().collect();
    if kids.len() >= 3 && ctx.text(kids[1]) == "(" && ctx.text(*kids.last().unwrap()) == ")" {
        let callee_node = kids[0];
        walk(ctx, callee_node, depth);
        let mut args = Vec::new();
        for &k in &kids[2..kids.len() - 1] {
            walk(ctx, k, depth);
            args.extend(collect_args_from_list(
                ctx,
                k,
                &["assignment_expression", "expression"],
            ));
        }
        let callee = ctx.text(callee_node).trim().to_string();
        let is_method = callee.contains('.') || callee.contains("->");
        ctx.emit_call(callee, args, ctx.span(node), is_method);
        return true;
    }
    false
}
