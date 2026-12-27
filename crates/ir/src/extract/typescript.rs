//! Deep TypeScript & JavaScript CST -> Unified Semantic IR extractor.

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
    walk(ctx, node, false, 0);
}

fn walk<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, exported: bool, depth: u32) {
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
            walk(ctx, child, false, depth + 1);
        }
        return;
    }

    match kind {
        "export_declaration" => {
            for child in node.children() {
                walk(ctx, child, true, depth + 1);
            }
            return;
        }
        "import_declaration" => {
            extract_import(ctx, node);
            return;
        }
        "function_declaration" | "function_expression" => {
            extract_function(ctx, node, exported, false, depth + 1);
            return;
        }
        "class_declaration" | "class_expression" => {
            extract_class(ctx, node, exported, depth + 1);
            return;
        }
        "interface_declaration" => {
            extract_named_decl(ctx, node, SymbolKind::Interface, exported, depth + 1);
            return;
        }
        "type_alias_declaration" => {
            extract_named_decl(ctx, node, SymbolKind::TypeAlias, exported, depth + 1);
            return;
        }
        "enum_declaration" => {
            extract_named_decl(ctx, node, SymbolKind::Enum, exported, depth + 1);
            return;
        }
        "namespace_declaration" => {
            extract_namespace(ctx, node, exported, depth + 1);
            return;
        }
        "class_member" | "method_signature" | "final_method_signature" => {
            extract_class_member(ctx, node, depth + 1);
            return;
        }
        "variable_declarator" => {
            extract_var_declarator(ctx, node, exported, depth + 1);
            return;
        }
        "assignment_expression" | "statement_assignment" => {
            if extract_assignment(ctx, node, depth + 1) {
                return;
            }
        }
        "call_expression" | "statement_call_expression" => {
            extract_call(ctx, node, depth + 1);
            return;
        }
        _ => {}
    }

    for child in node.children() {
        walk(ctx, child, exported && kind == "declaration", depth + 1);
    }
}

fn extract_import<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    let module = find_first(node, |n| n.kind() == "string")
        .map(|s| unquote_string(ctx.text(s)))
        .unwrap_or_else(|| ctx.text(node).trim().to_string());
    let is_require = ctx.text(node).contains("require(");
    let mut names = Vec::new();
    if let Some(clause) = find_first(node, |n| n.kind() == "import_clause") {
        let kids: Vec<_> = clause.children().collect();
        let mut i = 0;
        while i < kids.len() {
            let k = kids[i];
            let kt = ctx.text(k).trim();
            if kt == "*" && i + 2 < kids.len() && ctx.text(kids[i + 1]).trim() == "as" {
                let alias = ctx.text(kids[i + 2]).trim().to_string();
                if !alias.is_empty() {
                    names.push(ImportedName {
                        name: "*".to_string(),
                        alias: Some(alias),
                        is_wildcard: true,
                    });
                }
                i += 3;
                continue;
            }
            if k.kind() == "identifier"
                && !kt.is_empty()
                && !(i > 0 && ctx.text(kids[i - 1]).trim() == "as")
            {
                names.push(ImportedName {
                    name: "default".to_string(),
                    alias: Some(kt.to_string()),
                    is_wildcard: false,
                });
            }
            i += 1;
        }
    }
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "import_name" {
            let text = ctx.text(cur).trim();
            let (name, alias) = match text.split_once(" as ") {
                Some((n, a)) => (n.trim().to_string(), Some(a.trim().to_string())),
                None => (text.to_string(), None),
            };
            names.push(ImportedName {
                name,
                alias,
                is_wildcard: false,
            });
            continue;
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
    let kind = if is_require {
        ImportKind::Require
    } else {
        ImportKind::Import
    };
    ctx.emit_import(kind, module, names, ctx.span(node));
}

fn extract_function<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    exported: bool,
    is_method: bool,
    depth: u32,
) {
    let Some(name_node) = find_first(node, |n| n.kind() == "identifier_token") else {
        for child in node.children() {
            walk(ctx, child, false, depth);
        }
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let mut mods = SymbolModifiers::NONE;
    if exported {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    if ctx.text(node).trim_start().starts_with("async ") {
        mods.insert(SymbolModifiers::ASYNC);
    }
    let vis = if exported {
        Visibility::Public
    } else {
        Visibility::Private
    };
    let mut params = Vec::new();
    let mut param_nodes = Vec::new();
    if let Some(pnode) = find_first(node, |n| n.kind() == "runtime_parameters") {
        collect_ts_params(ctx, pnode, &mut params, &mut param_nodes);
    }
    let return_type = find_first(node, |n| n.kind() == "optional_return_type").and_then(|r| {
        let t = ctx.text(r).trim().trim_start_matches(':').trim();
        (!t.is_empty()).then(|| t.to_string())
    });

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
        return_type,
        Vec::new(),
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
    if let Some(body) = find_first(node, |n| n.kind() == "statement_block") {
        walk(ctx, body, false, depth);
        ctx.build_function_cfg(sym_id, body);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn collect_ts_params<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    pnode: NodeRef<'t, 'g>,
    names: &mut Vec<String>,
    spans: &mut Vec<(String, crate::model::Span, Option<String>)>,
) {
    let mut stack = vec![pnode];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "parameter" {
            if let Some(id) = find_first(cur, |n| n.kind() == "identifier_token") {
                let pname = ctx.text(id).trim().to_string();
                let pty = ctx
                    .text(cur)
                    .split('=')
                    .next()
                    .and_then(|h| h.split_once(':'))
                    .and_then(|(_, ty)| super::extract_leaf_type_name(ty));
                names.push(pname.clone());
                spans.push((pname, ctx.span(id), pty));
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
    exported: bool,
    depth: u32,
) {
    let Some(name_node) = child_of_kind(node, "identifier")
        .and_then(|n| find_first(n, |c| c.kind() == "identifier_token"))
        .or_else(|| find_first(node, |c| c.kind() == "identifier_token"))
    else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let mut mods = SymbolModifiers::NONE;
    if exported {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    let vis = if exported {
        Visibility::Public
    } else {
        Visibility::Private
    };
    let sym_id = ctx.emit_symbol(
        SymbolKind::Class,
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
            walk(ctx, child, false, depth);
        }
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_class_member<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let has_params = find_first(node, |n| n.kind() == "runtime_parameters").is_some();
    if has_params {
        extract_function(ctx, node, false, true, depth);
        return;
    }
    if let Some(name_node) = find_first(node, |n| n.kind() == "identifier_token") {
        let name = ctx.text(name_node).trim().to_string();
        ctx.emit_symbol(
            SymbolKind::Field,
            name,
            Visibility::Unknown,
            SymbolModifiers::NONE,
            ctx.span(node),
            ctx.span(name_node),
            Vec::new(),
            None,
            Vec::new(),
        );
    }
    for child in node.children() {
        walk(ctx, child, false, depth);
    }
}

fn extract_named_decl<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    kind: SymbolKind,
    exported: bool,
    depth: u32,
) {
    let Some(name_node) = find_first(node, |n| n.kind() == "identifier_token") else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let mut mods = SymbolModifiers::NONE;
    if exported {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    let sym_id = ctx.emit_symbol(
        kind,
        name.clone(),
        if exported {
            Visibility::Public
        } else {
            Visibility::Private
        },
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
        walk(ctx, child, false, depth);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_namespace<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    exported: bool,
    depth: u32,
) {
    let name_node = find_first(node, |n| {
        matches!(n.kind(), "namespace_name" | "string" | "identifier_token")
    });
    let (name, nspan) = match name_node {
        Some(n) => (unquote_string(ctx.text(n)), ctx.span(n)),
        None => ("global".to_string(), ctx.span(node)),
    };
    let mut mods = SymbolModifiers::NONE;
    if exported {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    let sym_id = ctx.emit_symbol(
        SymbolKind::Module,
        name.clone(),
        if exported {
            Visibility::Public
        } else {
            Visibility::Private
        },
        mods,
        ctx.span(node),
        nspan,
        Vec::new(),
        None,
        Vec::new(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Module, Some(sym_id), ctx.span(node));
    if let Some(body) = find_first(node, |n| n.kind() == "statement_block") {
        walk(ctx, body, false, depth);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_var_declarator<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    exported: bool,
    depth: u32,
) {
    let init = child_of_kind(node, "optional_initializer");
    let call_mark = ctx.call_mark();
    if let Some(init_node) = init {
        walk(ctx, init_node, false, depth);
    }
    let Some(id_node) = find_first(node, |n| n.kind() == "identifier_token") else {
        return;
    };
    let name = ctx.text(id_node).trim().to_string();
    if ctx.current_symbol().is_none() && exported {
        let mut mods = SymbolModifiers::NONE;
        mods.insert(SymbolModifiers::EXPORTED);
        ctx.emit_symbol(
            SymbolKind::Variable,
            name.clone(),
            Visibility::Public,
            mods,
            ctx.span(node),
            ctx.span(id_node),
            Vec::new(),
            None,
            Vec::new(),
        );
    }
    let (rhs_text, rhs_ids, rhs_lit, rhs_call) = if let Some(init_node) = init {
        let expr = find_first(init_node, |n| n.kind() == "expression").unwrap_or(init_node);
        (
            capped_string(ctx.text(expr).trim().trim_start_matches('=').trim()),
            collect_identifiers(ctx, expr),
            extract_literal(ctx, expr),
            ctx.last_call_in_since(call_mark, expr),
        )
    } else {
        (String::new(), Vec::new(), None, None)
    };
    if let Some(cid) = rhs_call
        && let Some(req_mod) = ctx.ir.call(cid).and_then(|c| {
            if c.callee == "require" && c.args.len() == 1 {
                c.args[0].literal_value.clone()
            } else {
                None
            }
        })
    {
        ctx.emit_import(
            ImportKind::Require,
            req_mod,
            vec![ImportedName {
                name: "default".to_string(),
                alias: Some(name.clone()),
                is_wildcard: false,
            }],
            ctx.span(node),
        );
    }
    ctx.emit_binding(
        name,
        BindingKind::Local,
        rhs_text,
        rhs_ids,
        rhs_lit,
        rhs_call,
        ctx.span(node),
    );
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
    if !op.ends_with('=')
        || op == "=="
        || op == "==="
        || op == "!="
        || op == "!=="
        || op == "<="
        || op == ">="
    {
        return false;
    }
    let lhs = kids[0];
    let rhs = kids[2];
    walk(ctx, lhs, false, depth);
    let call_mark = ctx.call_mark();
    walk(ctx, rhs, false, depth);
    let lhs_text = ctx.text(lhs).trim();
    let kind = if lhs_text.contains('.') {
        BindingKind::FieldAssign
    } else {
        BindingKind::Assign
    };
    if !lhs_text.is_empty() {
        ctx.emit_binding(
            lhs_text.to_string(),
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

fn extract_call<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let kids: Vec<_> = node.children().collect();
    let Some(&args_node) = kids.last() else {
        return;
    };
    if kids.len() < 2 {
        return;
    }
    let callee_node = kids[0];
    walk(ctx, callee_node, false, depth);
    walk(ctx, args_node, false, depth);
    let callee = ctx.text(callee_node).trim().to_string();
    let args = collect_args_from_list(ctx, args_node, &["argument"]);
    let is_method = callee.contains('.');
    ctx.emit_call(callee, args, ctx.span(node), is_method);
}
