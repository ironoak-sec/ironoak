//! Java and C# CST -> Unified Semantic IR extractor.

use ironoak::NodeRef;

use super::{
    ExtractCtx, MAX_WALK_DEPTH, capped_string, collect_args_from_list, collect_identifiers,
    extract_literal, find_first, flatten_spine, is_list_spine, is_string_kind,
};
use crate::model::{
    BindingKind, ImportKind, ImportedName, ScopeKind, SymbolKind, SymbolModifiers, Visibility,
};

pub(crate) fn extract<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    walk(ctx, node, Visibility::Unknown, SymbolModifiers::NONE, 0);
}

fn walk<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    inherited_vis: Visibility,
    inherited_mods: SymbolModifiers,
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
            walk(ctx, child, inherited_vis, inherited_mods, depth + 1);
        }
        return;
    }

    match kind {
        "import_declaration" | "using_directive" => {
            extract_import(ctx, node);
            return;
        }
        "namespace_declaration" => {
            extract_namespace(ctx, node, depth + 1);
            return;
        }
        "type_declaration" | "class_member" | "member_declaration" => {
            let (vis, mods) = extract_modifiers(ctx, node);
            for child in node.children() {
                if !child.kind().contains("modifier") {
                    walk(ctx, child, vis, mods, depth + 1);
                }
            }
            return;
        }
        "class_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "struct_declaration"
        | "record_declaration"
        | "type_declaration_bare" => {
            extract_type(ctx, node, inherited_vis, inherited_mods, depth + 1);
            return;
        }
        "method_declaration" | "constructor_declaration" => {
            extract_method(ctx, node, inherited_vis, inherited_mods, depth + 1);
            return;
        }
        "var_decl" | "variable_declarator" => {
            extract_var_decl(ctx, node, depth + 1);
            return;
        }
        "assignment_expression" => {
            if extract_assignment(ctx, node, depth + 1) {
                return;
            }
        }
        "postfix_expression" | "expr_postfix" | "non_qual_postfix" | "s_postfix"
        | "s_nq_postfix"
            if extract_call_if_present(ctx, node, depth + 1) =>
        {
            return;
        }
        _ => {}
    }

    for child in node.children() {
        walk(ctx, child, inherited_vis, inherited_mods, depth + 1);
    }
}

fn extract_modifiers<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
) -> (Visibility, SymbolModifiers) {
    let mut vis = Visibility::Unknown;
    let mut mods = SymbolModifiers::NONE;
    for child in node.children() {
        if child.kind().contains("modifier") {
            let t = ctx.text(child);
            if t.contains("public") {
                vis = Visibility::Public;
                mods.insert(SymbolModifiers::EXPORTED);
            } else if t.contains("private") {
                vis = Visibility::Private;
            } else if t.contains("protected") {
                vis = Visibility::Protected;
            } else if t.contains("internal") {
                vis = Visibility::Internal;
            }
            if t.contains("static") {
                mods.insert(SymbolModifiers::STATIC);
            }
            if t.contains("async") {
                mods.insert(SymbolModifiers::ASYNC);
            }
            if t.contains("abstract") {
                mods.insert(SymbolModifiers::ABSTRACT);
            }
            if t.contains("unsafe") {
                mods.insert(SymbolModifiers::UNSAFE);
            }
            if t.contains("const") || t.contains("final") || t.contains("readonly") {
                mods.insert(SymbolModifiers::CONST);
            }
        }
    }
    (vis, mods)
}

fn extract_import<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    let raw = ctx.text(node).trim().trim_end_matches(';').trim();
    let (kind, rest) = if let Some(r) = raw.strip_prefix("using ") {
        (
            ImportKind::Using,
            r.trim().trim_start_matches("static ").trim(),
        )
    } else if let Some(r) = raw.strip_prefix("import ") {
        (
            ImportKind::Import,
            r.trim().trim_start_matches("static ").trim(),
        )
    } else {
        (ImportKind::Import, raw)
    };
    let (module, alias) = if kind == ImportKind::Using
        && let Some((a, m)) = rest.split_once('=')
    {
        (m.trim(), Some(a.trim().to_string()))
    } else {
        (rest, None)
    };
    let is_wildcard = module.ends_with(".*");
    let leaf = module.rsplit('.').next().unwrap_or(module).to_string();
    ctx.emit_import(
        kind,
        module.to_string(),
        vec![ImportedName {
            name: leaf,
            alias,
            is_wildcard,
        }],
        ctx.span(node),
    );
}

fn extract_namespace<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let name_node = find_first(node, |n| {
        matches!(n.kind(), "qualified_name" | "identifier")
    });
    let Some(n) = name_node else {
        return;
    };
    let name = ctx.text(n).trim().to_string();
    let sym_id = ctx.emit_symbol(
        SymbolKind::Module,
        name.clone(),
        Visibility::Public,
        SymbolModifiers::EXPORTED,
        ctx.span(node),
        ctx.span(n),
        Vec::new(),
        None,
        Vec::new(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Module, Some(sym_id), ctx.span(node));
    for child in node.children() {
        walk(
            ctx,
            child,
            Visibility::Unknown,
            SymbolModifiers::NONE,
            depth,
        );
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_type<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    vis: Visibility,
    mods: SymbolModifiers,
    depth: u32,
) {
    let Some(name_node) = find_first(node, |n| n.kind() == "identifier") else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let text = ctx.text(node);
    let sym_kind = if node.kind() == "interface_declaration" || text.contains("interface ") {
        SymbolKind::Interface
    } else if node.kind() == "enum_declaration" || text.contains("enum ") {
        SymbolKind::Enum
    } else if node.kind() == "struct_declaration" || text.contains("struct ") {
        SymbolKind::Struct
    } else {
        SymbolKind::Class
    };
    let sym_id = ctx.emit_symbol(
        sym_kind,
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
        walk(
            ctx,
            child,
            Visibility::Unknown,
            SymbolModifiers::NONE,
            depth,
        );
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_method<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    vis: Visibility,
    mods: SymbolModifiers,
    depth: u32,
) {
    // Method name is the identifier directly inside `member_name` or the last identifier before `parameters`.
    let params_node = find_first(node, |n| n.kind() == "parameters");
    let params_start = params_node.map_or(usize::MAX, |p| p.byte_range().start);
    let mut name_node = None;
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if cur.byte_range().start >= params_start {
            continue;
        }
        if cur.kind() == "identifier" {
            name_node = Some(cur);
        } else {
            let mut kids: Vec<_> = cur.children().collect();
            kids.reverse();
            stack.extend(kids);
        }
    }
    let Some(n) = name_node else {
        return;
    };
    let name = ctx.text(n).trim().to_string();

    let mut params = Vec::new();
    let mut param_nodes = Vec::new();
    if let Some(pnode) = params_node {
        let mut pstack = vec![pnode];
        while let Some(cur) = pstack.pop() {
            if cur.kind() == "parameter" {
                let ids = collect_identifiers(ctx, cur);
                if let Some(pname) = ids.last().cloned() {
                    params.push(pname.clone());
                    param_nodes.push((pname, ctx.span(cur)));
                }
                continue;
            }
            let mut kids: Vec<_> = cur.children().collect();
            kids.reverse();
            pstack.extend(kids);
        }
    }

    let sym_id = ctx.emit_symbol(
        SymbolKind::Method,
        name.clone(),
        vis,
        mods,
        ctx.span(node),
        ctx.span(n),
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
    if let Some(body) = find_first(node, |n| {
        matches!(n.kind(), "block" | "method_body" | "member_body")
    }) {
        walk(ctx, body, Visibility::Unknown, SymbolModifiers::NONE, depth);
        ctx.build_function_cfg(sym_id, body);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_var_decl<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let kids: Vec<_> = node.children().collect();
    let Some(name_node) = find_first(node, |n| n.kind() == "identifier") else {
        return;
    };
    let eq_pos = kids.iter().position(|k| ctx.text(*k).trim() == "=");
    if let Some(idx) = eq_pos
        && let Some(&rhs) = kids.get(idx + 1)
    {
        let call_mark = ctx.call_mark();
        walk(ctx, rhs, Visibility::Unknown, SymbolModifiers::NONE, depth);
        ctx.emit_binding(
            ctx.text(name_node).trim().to_string(),
            BindingKind::Local,
            capped_string(ctx.text(rhs).trim()),
            collect_identifiers(ctx, rhs),
            extract_literal(ctx, rhs),
            ctx.last_call_in_since(call_mark, rhs),
            ctx.span(node),
        );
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
    walk(ctx, lhs, Visibility::Unknown, SymbolModifiers::NONE, depth);
    let call_mark = ctx.call_mark();
    walk(ctx, rhs, Visibility::Unknown, SymbolModifiers::NONE, depth);
    let var = ctx.text(lhs).trim().to_string();
    if !var.is_empty() {
        let kind = if var.contains('.') {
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

fn extract_call_if_present<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    depth: u32,
) -> bool {
    let kids: Vec<_> = node.children().collect();
    if kids.len() < 2 {
        return false;
    }
    // C#: `(postfix_expression <callee> (argument_list "(" (arguments ...) ")"))`
    // Java: `(s_nq_postfix <callee> "(" (arguments ...) ")")` or `(postfix_expression <callee> (arguments ...))`
    let (args_idx, open_paren_pos) = if let Some(last) = kids.last()
        && matches!(last.kind(), "arguments" | "argument_list")
    {
        (kids.len() - 1, last.byte_range().start)
    } else if kids.len() >= 3
        && let Some(&last) = kids.last()
        && ctx.text(last).trim() == ")"
        && let Some(pos) = kids.iter().rposition(|k| ctx.text(*k).trim() == "(")
        && pos > 0
    {
        let args_i = (pos + 1..kids.len() - 1)
            .find(|&i| matches!(kids[i].kind(), "arguments" | "argument_list"))
            .unwrap_or(pos);
        (args_i, kids[pos].byte_range().start)
    } else {
        return false;
    };

    let callee_start = node.byte_range().start;
    if open_paren_pos <= callee_start {
        return false;
    }
    for &k in &kids {
        if k.byte_range().end <= open_paren_pos {
            walk(ctx, k, Visibility::Unknown, SymbolModifiers::NONE, depth);
        }
    }
    let args_node = kids[args_idx];
    if matches!(args_node.kind(), "arguments" | "argument_list") {
        walk(
            ctx,
            args_node,
            Visibility::Unknown,
            SymbolModifiers::NONE,
            depth,
        );
    }
    let callee = ctx.tree.source()[callee_start..open_paren_pos]
        .trim()
        .to_string();
    if callee.is_empty() {
        return false;
    }
    let args = if matches!(args_node.kind(), "arguments" | "argument_list") {
        collect_args_from_list(ctx, args_node, &["argument", "expression"])
    } else {
        Vec::new()
    };
    let is_method = callee.contains('.');
    ctx.emit_call(callee, args, ctx.span(node), is_method);
    true
}
