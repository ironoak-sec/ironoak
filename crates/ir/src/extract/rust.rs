//! Deep Rust CST -> Unified Semantic IR extractor.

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
    pending_attrs: &[String],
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
        "item" => {
            let attrs = extract_attributes(ctx, node);
            for child in node.children() {
                if child.kind() != "outer_attributes" {
                    walk(ctx, child, &attrs, depth + 1);
                }
            }
            return;
        }
        "use_item" => {
            extract_use(ctx, node);
            return;
        }
        "function_item" | "block_function_item" | "trait_method" | "const_function" => {
            extract_function(ctx, node, pending_attrs, depth + 1);
            return;
        }
        "struct_item" | "tuple_struct_item" | "unit_struct_item" => {
            extract_type_decl(ctx, node, SymbolKind::Struct, pending_attrs, depth + 1);
            return;
        }
        "enum_item" => {
            extract_type_decl(ctx, node, SymbolKind::Enum, pending_attrs, depth + 1);
            return;
        }
        "trait_item" => {
            extract_type_decl(ctx, node, SymbolKind::Trait, pending_attrs, depth + 1);
            return;
        }
        "impl_item" => {
            extract_impl(ctx, node, pending_attrs, depth + 1);
            return;
        }
        "mod_item" | "module_item" => {
            extract_mod(ctx, node, pending_attrs, depth + 1);
            return;
        }
        "type_alias" => {
            extract_simple_item(ctx, node, SymbolKind::TypeAlias, pending_attrs, depth + 1);
            return;
        }
        "const_item" | "static_item" => {
            extract_simple_item(ctx, node, SymbolKind::Constant, pending_attrs, depth + 1);
            return;
        }
        "macro_definition" => {
            extract_simple_item(ctx, node, SymbolKind::Macro, pending_attrs, depth + 1);
            return;
        }
        "unsafe_block_expression" => {
            ctx.unsafe_depth += 1;
            for child in node.children() {
                walk(ctx, child, &[], depth + 1);
            }
            ctx.unsafe_depth -= 1;
            return;
        }
        "let_statement" => {
            extract_let(ctx, node, depth + 1);
            return;
        }
        "assignment_expression" | "statement_assignment_expression" => {
            if extract_assignment(ctx, node, depth + 1) {
                return;
            }
        }
        "postfix_expression" | "statement_postfix_expression" | "condition_postfix_expression" => {
            if extract_call_if_present(ctx, node, depth + 1) {
                return;
            }
        }
        "macro_invocation" | "macro_invocation_item" => {
            extract_macro_call(ctx, node, depth + 1);
            return;
        }
        "primary_expression"
        | "statement_primary_expression"
        | "condition_primary_expression"
        | "bare_match_primary_expression"
            if is_macro_call_node(ctx, node) =>
        {
            extract_macro_call(ctx, node, depth + 1);
            return;
        }
        _ => {}
    }

    for child in node.children() {
        walk(ctx, child, &[], depth + 1);
    }
}

fn extract_attributes<'t, 'g>(ctx: &ExtractCtx<'t, 'g>, item: NodeRef<'t, 'g>) -> Vec<String> {
    let mut attrs = Vec::new();
    let Some(outer) = child_of_kind(item, "outer_attributes") else {
        return attrs;
    };
    let text = ctx.text(outer).trim();
    if text.is_empty() {
        return attrs;
    }
    // Split contiguous `#[...]` attribute blocks.
    let mut depth = 0usize;
    let mut start = None;
    for (i, ch) in text.char_indices() {
        match ch {
            '#' if depth == 0 && text[i..].starts_with("#[") => {
                start = Some(i);
            }
            '[' if start.is_some() => depth += 1,
            ']' if depth > 0 => {
                depth -= 1;
                if depth == 0
                    && let Some(s) = start.take()
                {
                    attrs.push(text[s..=i].to_string());
                }
            }
            _ => {}
        }
    }
    attrs
}

fn rust_visibility<'t, 'g>(ctx: &ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) -> Visibility {
    let Some(vis) =
        child_of_kind(node, "visibility").or_else(|| child_of_kind(node, "pub_visibility"))
    else {
        return Visibility::Private;
    };
    let text = ctx.text(vis).trim();
    if text.is_empty() {
        Visibility::Private
    } else if text == "pub" {
        Visibility::Public
    } else {
        Visibility::Internal
    }
}

fn rust_modifiers<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    attrs: &[String],
) -> SymbolModifiers {
    let mut mods = SymbolModifiers::NONE;
    for child in node.children() {
        match child.kind() {
            "keyword_async" => mods.insert(SymbolModifiers::ASYNC),
            "keyword_unsafe" => mods.insert(SymbolModifiers::UNSAFE),
            "keyword_const" => mods.insert(SymbolModifiers::CONST),
            "keyword_static" => mods.insert(SymbolModifiers::STATIC),
            "keyword_extern" => mods.insert(SymbolModifiers::EXTERN),
            _ => {
                let t = ctx.text(child);
                if child.kind() == "function_qualifiers" {
                    if t.contains("async") {
                        mods.insert(SymbolModifiers::ASYNC);
                    }
                    if t.contains("unsafe") {
                        mods.insert(SymbolModifiers::UNSAFE);
                    }
                    if t.contains("const") {
                        mods.insert(SymbolModifiers::CONST);
                    }
                    if t.contains("extern") {
                        mods.insert(SymbolModifiers::EXTERN);
                    }
                }
            }
        }
    }
    if attrs.iter().any(|a| a.contains("test")) {
        mods.insert(SymbolModifiers::TEST);
    }
    if attrs
        .iter()
        .any(|a| a.contains("no_mangle") || a.contains("export_name"))
    {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    if rust_visibility(ctx, node) == Visibility::Public {
        mods.insert(SymbolModifiers::EXPORTED);
    }
    mods
}

fn extract_use<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    let raw = ctx.text(node);
    let cleaned = raw
        .trim()
        .trim_start_matches("pub(crate)")
        .trim_start_matches("pub(super)")
        .trim_start_matches("pub")
        .trim()
        .trim_start_matches("use")
        .trim()
        .trim_end_matches(';')
        .trim();
    if cleaned.is_empty() {
        return;
    }
    if let Some(brace_pos) = cleaned.find("::{")
        && let Some(inner) = cleaned[brace_pos + 3..].strip_suffix('}')
    {
        let prefix = cleaned[..brace_pos].trim();
        let prefix_leaf = prefix.rsplit("::").next().unwrap_or(prefix).trim();
        let mut names = Vec::new();
        for part in inner.split(',') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            if p == "*" {
                names.push(ImportedName {
                    name: "*".to_string(),
                    alias: None,
                    is_wildcard: true,
                });
                continue;
            }
            let (item, alias) = match p.split_once(" as ") {
                Some((n, a)) => (n.trim(), Some(a.trim().to_string())),
                None => (p, None),
            };
            if item == "self" {
                names.push(ImportedName {
                    name: prefix_leaf.to_string(),
                    alias,
                    is_wildcard: false,
                });
            } else {
                let leaf = item.rsplit("::").next().unwrap_or(item).trim();
                names.push(ImportedName {
                    name: leaf.to_string(),
                    alias,
                    is_wildcard: false,
                });
            }
        }
        ctx.emit_import(ImportKind::Use, prefix.to_string(), names, ctx.span(node));
        return;
    }
    if let Some((path, alias)) = cleaned.split_once(" as ") {
        let path = path.trim();
        let alias = alias.trim();
        let leaf = path.rsplit("::").next().unwrap_or(path).trim();
        ctx.emit_import(
            ImportKind::Use,
            path.to_string(),
            vec![ImportedName {
                name: leaf.to_string(),
                alias: (!alias.is_empty()).then(|| alias.to_string()),
                is_wildcard: false,
            }],
            ctx.span(node),
        );
        return;
    }
    let is_wildcard = cleaned.ends_with("::*") || cleaned == "*";
    let leaf = cleaned
        .rsplit("::")
        .next()
        .unwrap_or(cleaned)
        .trim()
        .to_string();
    ctx.emit_import(
        ImportKind::Use,
        cleaned.to_string(),
        vec![ImportedName {
            name: leaf,
            alias: None,
            is_wildcard,
        }],
        ctx.span(node),
    );
}

fn extract_function<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    attrs: &[String],
    depth: u32,
) {
    let Some(name_node) = find_ident_child(node) else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let vis = rust_visibility(ctx, node);
    let mods = rust_modifiers(ctx, node, attrs);
    let is_method = ctx
        .current_symbol()
        .and_then(|id| ctx.ir.symbol(id))
        .is_some_and(|s| matches!(s.kind, SymbolKind::Impl | SymbolKind::Trait));
    let kind = if is_method {
        SymbolKind::Method
    } else {
        SymbolKind::Function
    };

    let mut params = Vec::new();
    let mut param_nodes = Vec::new();
    if let Some(params_node) = find_first(node, |n| n.kind() == "parameters") {
        collect_rust_params(ctx, params_node, &mut params, &mut param_nodes);
    }
    let return_type = find_first(node, |n| n.kind() == "optional_return_type").and_then(|r| {
        let t = ctx.text(r).trim().trim_start_matches("->").trim();
        (!t.is_empty()).then(|| t.to_string())
    });

    let sym_id = ctx.emit_symbol(
        kind,
        name.clone(),
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
        params,
        return_type,
        attrs.to_vec(),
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

    if let Some(body) = find_first(node, |n| n.kind() == "block") {
        let was_unsafe = mods.contains(SymbolModifiers::UNSAFE);
        if was_unsafe {
            ctx.unsafe_depth += 1;
        }
        walk(ctx, body, &[], depth);
        if was_unsafe {
            ctx.unsafe_depth -= 1;
        }
        ctx.build_function_cfg(sym_id, body);
    }

    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn collect_rust_params<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    params_node: NodeRef<'t, 'g>,
    names: &mut Vec<String>,
    spans: &mut Vec<(String, crate::model::Span, Option<String>)>,
) {
    let mut stack = vec![params_node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "parameter" => {
                let text = ctx.text(cur).trim();
                if text.contains("self") && !text.contains(':') {
                    names.push(text.to_string());
                    spans.push(("self".to_string(), ctx.span(cur), None));
                } else if let Some(id_node) = find_first(cur, |n| n.kind() == "identifier") {
                    let pname = ctx.text(id_node).trim().to_string();
                    let pty = text
                        .split_once(':')
                        .and_then(|(_, rhs)| super::extract_leaf_type_name(rhs));
                    names.push(pname.clone());
                    spans.push((pname, ctx.span(id_node), pty));
                }
                continue;
            }
            "self_parameter" => {
                let text = ctx.text(cur).trim().to_string();
                names.push(text);
                spans.push(("self".to_string(), ctx.span(cur), None));
                continue;
            }
            _ => {}
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

fn extract_type_decl<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    kind: SymbolKind,
    attrs: &[String],
    depth: u32,
) {
    let Some(name_node) = find_ident_child(node) else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let vis = rust_visibility(ctx, node);
    let mods = rust_modifiers(ctx, node, attrs);
    let sym_id = ctx.emit_symbol(
        kind,
        name.clone(),
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
        Vec::new(),
        None,
        attrs.to_vec(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Type, Some(sym_id), ctx.span(node));
    for child in node.children() {
        if matches!(child.kind(), "fields" | "field") {
            let fields = if child.kind() == "fields" {
                flatten_spine(child)
            } else {
                vec![child]
            };
            for f in fields {
                if f.kind() == "field"
                    && let Some(fid) = find_ident_child(f)
                {
                    let field_ty = child_of_kind(f, "type").map(|t| ctx.text(t).trim().to_string());
                    ctx.emit_symbol(
                        SymbolKind::Field,
                        ctx.text(fid).trim().to_string(),
                        rust_visibility(ctx, f),
                        SymbolModifiers::NONE,
                        ctx.span(f),
                        ctx.span(fid),
                        Vec::new(),
                        field_ty,
                        Vec::new(),
                    );
                }
            }
        } else {
            walk(ctx, child, &[], depth);
        }
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_impl<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    attrs: &[String],
    depth: u32,
) {
    // Pick the target type name (last type_path before `{` or `where`).
    let mut target_node = None;
    for child in node.children() {
        if matches!(
            child.kind(),
            "type" | "unqualified_type" | "type_no_bounds" | "type_path"
        ) {
            target_node = Some(child);
        }
    }
    let Some(t_node) = target_node else {
        for child in node.children() {
            walk(ctx, child, &[], depth);
        }
        return;
    };
    let raw_name = ctx.text(t_node).trim();
    let clean_name = raw_name
        .split('<')
        .next()
        .unwrap_or(raw_name)
        .trim()
        .to_string();
    let mods = rust_modifiers(ctx, node, attrs);
    let sym_id = ctx.emit_symbol(
        SymbolKind::Impl,
        clean_name.clone(),
        Visibility::Unknown,
        mods,
        ctx.span(node),
        ctx.span(t_node),
        Vec::new(),
        None,
        attrs.to_vec(),
    );
    ctx.push_symbol_context(sym_id, clean_name);
    ctx.push_scope(ScopeKind::Type, Some(sym_id), ctx.span(node));
    for child in node.children() {
        walk(ctx, child, &[], depth);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_mod<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    attrs: &[String],
    depth: u32,
) {
    let Some(name_node) = find_ident_child(node) else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let vis = rust_visibility(ctx, node);
    let mods = rust_modifiers(ctx, node, attrs);
    let sym_id = ctx.emit_symbol(
        SymbolKind::Module,
        name.clone(),
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
        Vec::new(),
        None,
        attrs.to_vec(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Module, Some(sym_id), ctx.span(node));
    for child in node.children() {
        walk(ctx, child, &[], depth);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_simple_item<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    kind: SymbolKind,
    attrs: &[String],
    depth: u32,
) {
    let Some(name_node) = find_ident_child(node) else {
        return;
    };
    let name = ctx.text(name_node).trim().to_string();
    let vis = rust_visibility(ctx, node);
    let mods = rust_modifiers(ctx, node, attrs);
    ctx.emit_symbol(
        kind,
        name,
        vis,
        mods,
        ctx.span(node),
        ctx.span(name_node),
        Vec::new(),
        None,
        attrs.to_vec(),
    );
    for child in node.children() {
        walk(ctx, child, &[], depth);
    }
}

fn extract_let<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let pat_node = child_of_kind(node, "let_pattern").or_else(|| child_of_kind(node, "pattern"));
    let init_node = child_of_kind(node, "local_initializer");
    // Lower initializer first so any RHS calls are already recorded.
    let call_mark = ctx.call_mark();
    if let Some(init) = init_node {
        walk(ctx, init, &[], depth);
    }
    let Some(pat) = pat_node else {
        return;
    };
    let ids = collect_identifiers(ctx, pat);
    let Some(var_name) = ids.into_iter().find(|s| s != "mut" && s != "ref") else {
        return;
    };
    let (rhs_text, rhs_ids, rhs_lit, rhs_call) = if let Some(init) = init_node {
        let expr_node = find_first(init, |n| n.kind() == "expression").unwrap_or(init);
        (
            capped_string(ctx.text(expr_node).trim()),
            collect_identifiers(ctx, expr_node),
            extract_literal(ctx, expr_node),
            ctx.last_call_in_since(call_mark, expr_node),
        )
    } else {
        (String::new(), Vec::new(), None, None)
    };
    let bid = ctx.emit_binding(
        var_name,
        BindingKind::Local,
        rhs_text,
        rhs_ids,
        rhs_lit,
        rhs_call,
        ctx.span(node),
    );
    // Explicit syntactic type annotation on `let x: Ty = ...;` takes precedence over RHS inference.
    let explicit_ty = child_of_kind(node, "type")
        .or_else(|| child_of_kind(node, "optional_type"))
        .and_then(|t| super::extract_leaf_type_name(ctx.text(t).trim_start_matches(':')))
        .or_else(|| {
            let full = ctx.text(node).trim();
            let head = full.split('=').next().unwrap_or(full);
            head.split_once(':')
                .filter(|(_, ty)| !ty.starts_with(':'))
                .and_then(|(_, ty)| super::extract_leaf_type_name(ty))
        });
    if explicit_ty.is_some() {
        ctx.set_binding_type(bid, explicit_ty);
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
    if !matches!(
        op,
        "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>="
    ) {
        return false;
    }
    let lhs = kids[0];
    let rhs = kids[2];
    walk(ctx, lhs, &[], depth);
    let call_mark = ctx.call_mark();
    walk(ctx, rhs, &[], depth);
    let lhs_text = ctx.text(lhs).trim();
    let kind = if lhs_text.contains('.') {
        BindingKind::FieldAssign
    } else {
        BindingKind::Assign
    };
    let var_name = lhs_text.trim_start_matches('*').trim().to_string();
    if !var_name.is_empty() {
        ctx.emit_binding(
            var_name,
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
    // Pattern 1: `callee(args)` -> [base, arguments]
    if kids.len() == 2 && kids[1].kind() == "arguments" {
        let base = kids[0];
        let args_node = kids[1];
        walk(ctx, base, &[], depth);
        walk(ctx, args_node, &[], depth);
        let callee_raw = ctx.text(base).trim();
        let callee = strip_turbofish(callee_raw);
        let args = collect_args_from_list(ctx, args_node, &["expression"]);
        let is_method = callee.contains('.');
        ctx.emit_call(callee, args, ctx.span(node), is_method);
        return true;
    }
    // Pattern 2: `recv.method(args)` or `recv.method::<T>(args)` -> [recv, ".", method, (turbofish)?, arguments]
    if kids.len() >= 4
        && let Some(&args_node) = kids.last()
        && args_node.kind() == "arguments"
        && ctx.text(kids[1]) == "."
    {
        let recv = kids[0];
        let method = kids[2];
        walk(ctx, recv, &[], depth);
        walk(ctx, args_node, &[], depth);
        let callee = format!("{}.{}", ctx.text(recv).trim(), ctx.text(method).trim());
        let args = collect_args_from_list(ctx, args_node, &["expression"]);
        ctx.emit_call(callee, args, ctx.span(node), true);
        return true;
    }
    false
}

fn is_macro_group_kind(kind: &str) -> bool {
    matches!(
        kind,
        "macro_token_group" | "nonbrace_macro_token_group" | "brace_macro_token_group"
    )
}

fn is_macro_call_node<'t, 'g>(ctx: &ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) -> bool {
    let mut kids = node.children();
    let (Some(_path), Some(bang), Some(group), None) =
        (kids.next(), kids.next(), kids.next(), kids.next())
    else {
        return false;
    };
    ctx.text(bang).trim() == "!" && is_macro_group_kind(group.kind())
}

fn is_rust_call_keyword(seg: &str) -> bool {
    matches!(
        seg,
        "if" | "else"
            | "while"
            | "for"
            | "loop"
            | "match"
            | "return"
            | "break"
            | "continue"
            | "let"
            | "mut"
            | "ref"
            | "in"
            | "as"
            | "where"
            | "fn"
            | "pub"
            | "struct"
            | "enum"
            | "trait"
            | "impl"
            | "type"
            | "const"
            | "static"
            | "mod"
            | "use"
            | "unsafe"
            | "async"
            | "move"
            | "extern"
            | "dyn"
            | "true"
            | "false"
    )
}

fn extract_macro_call<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let kids: Vec<_> = node.children().collect();
    let group_opt = kids.iter().copied().find(|k| is_macro_group_kind(k.kind()));
    let text = ctx.text(node).trim();
    if let Some(bang_pos) = text.find('!') {
        let callee = capped_string(&format!("{}!", text[..bang_pos].trim()));
        let args = vec![crate::model::ArgExpr {
            text: capped_string(text[bang_pos + 1..].trim()),
            span: ctx.span(node),
            is_literal: false,
            literal_value: None,
            identifiers: collect_identifiers(ctx, node),
        }];
        ctx.emit_call(callee, args, ctx.span(node), false);
    }
    if let Some(group) = group_opt {
        scan_macro_group(ctx, group, depth + 1);
    } else {
        for child in kids {
            walk(ctx, child, &[], depth);
        }
    }
}

fn collect_macro_token_trees<'t, 'g>(group: NodeRef<'t, 'g>) -> Vec<NodeRef<'t, 'g>> {
    let Some(contents) = group
        .children()
        .find(|c| c.kind() == "macro_token_contents")
    else {
        return Vec::new();
    };
    let mut rev = Vec::new();
    let mut cur = Some(contents);
    while let Some(node) = cur {
        let mut next_contents = None;
        let kids: Vec<_> = node.children().collect();
        for child in kids.into_iter().rev() {
            match child.kind() {
                "macro_token_tree" => {
                    if let Some(inner) = child.children().next() {
                        rev.push(inner);
                    }
                }
                "macro_token_contents" => {
                    next_contents = Some(child);
                }
                _ => {}
            }
        }
        cur = next_contents;
    }
    rev.reverse();
    rev
}

fn macro_group_open_delim<'t, 'g>(ctx: &ExtractCtx<'t, 'g>, group: NodeRef<'t, 'g>) -> &'t str {
    group
        .children()
        .next()
        .map(|c| ctx.text(c).trim())
        .unwrap_or("")
}

fn span_between<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    first: NodeRef<'t, 'g>,
    last: NodeRef<'t, 'g>,
) -> crate::model::Span {
    let start_byte = first.byte_range().start;
    let end_byte = last.byte_range().end;
    let start_pt = ctx.tree.point_for_byte(start_byte);
    let end_pt = ctx.tree.point_for_byte(end_byte);
    crate::model::Span {
        file: ctx.file,
        start_byte: start_byte as u32,
        end_byte: end_byte as u32,
        start_line: (start_pt.row + 1) as u32,
        start_col: (start_pt.column + 1) as u32,
        end_line: (end_pt.row + 1) as u32,
        end_col: (end_pt.column + 1) as u32,
    }
}

fn collect_macro_group_args<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    group: NodeRef<'t, 'g>,
) -> Vec<crate::model::ArgExpr> {
    let tokens = collect_macro_token_trees(group);
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut args = Vec::new();
    let mut start_idx = 0usize;
    let mut angle_depth = 0usize;
    let flush = |start: usize, end: usize, args: &mut Vec<crate::model::ArgExpr>| {
        if start >= end {
            return;
        }
        let span = span_between(ctx, tokens[start], tokens[end - 1]);
        let raw_text = ctx
            .tree
            .source()
            .get(span.start_byte as usize..span.end_byte as usize)
            .unwrap_or("")
            .trim();
        let mut idents = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for &tok in &tokens[start..end] {
            for id in collect_identifiers(ctx, tok) {
                if idents.len() >= super::MAX_IDENTIFIERS_PER_EXPR {
                    break;
                }
                if seen.insert(id.clone()) {
                    idents.push(id);
                }
            }
        }
        args.push(crate::model::ArgExpr {
            text: capped_string(raw_text),
            span,
            is_literal: false,
            literal_value: None,
            identifiers: idents,
        });
    };
    for (idx, &tok) in tokens.iter().enumerate() {
        let t = ctx.text(tok).trim();
        match t {
            "<" => angle_depth += 1,
            ">" if angle_depth > 0 => angle_depth -= 1,
            "," if angle_depth == 0 => {
                flush(start_idx, idx, &mut args);
                start_idx = idx + 1;
            }
            _ => {}
        }
    }
    flush(start_idx, tokens.len(), &mut args);
    args
}

fn is_macro_path_start(kind: &str, text: &str) -> bool {
    kind == "identifier" || matches!(text, "self" | "Self" | "super" | "crate")
}

fn scan_macro_group<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, group: NodeRef<'t, 'g>, depth: u32) {
    if depth > MAX_WALK_DEPTH {
        return;
    }
    let tokens = collect_macro_token_trees(group);
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = tokens[i];
        let kind = tok.kind();
        if is_string_kind(kind) {
            ctx.emit_string(tok);
            i += 1;
            continue;
        }
        if is_macro_group_kind(kind) {
            scan_macro_group(ctx, tok, depth + 1);
            i += 1;
            continue;
        }
        let text = ctx.text(tok).trim();
        if !is_macro_path_start(kind, text) {
            i += 1;
            continue;
        }

        // Parse a chained path / receiver expression: `ident ((:: | .) ident)*`
        // with optional balanced `::<...>` turbofish segments.
        let mut callee = String::from(text);
        let mut last_seg = text;
        let mut is_method = false;
        let mut end = i + 1;
        let start_node = tok;
        while end < tokens.len() {
            let sep = ctx.text(tokens[end]).trim();
            if sep == "." && end + 1 < tokens.len() && tokens[end + 1].kind() == "identifier" {
                let next_seg = ctx.text(tokens[end + 1]).trim();
                if callee.len() + 1 + next_seg.len() <= super::MAX_EXTRACTED_TEXT_BYTES {
                    callee.push('.');
                    callee.push_str(next_seg);
                }
                last_seg = next_seg;
                is_method = true;
                end += 2;
            } else if sep == "::" && end + 1 < tokens.len() {
                let next_tok = tokens[end + 1];
                let next_text = ctx.text(next_tok).trim();
                if next_tok.kind() == "identifier"
                    || matches!(next_text, "self" | "Self" | "super" | "crate")
                {
                    if callee.len() + 2 + next_text.len() <= super::MAX_EXTRACTED_TEXT_BYTES {
                        callee.push_str("::");
                        callee.push_str(next_text);
                    }
                    last_seg = next_text;
                    end += 2;
                } else if next_text == "<" {
                    // Skip balanced `< ... >` turbofish, bounded so pathological input stays linear.
                    let mut angle = 1usize;
                    let mut j = end + 2;
                    let mut scanned = 0usize;
                    while j < tokens.len() && angle > 0 && scanned < 128 {
                        let t = ctx.text(tokens[j]).trim();
                        if t == "<" {
                            angle += 1;
                        } else if t == ">" {
                            angle -= 1;
                        } else if t == ">>" {
                            angle = angle.saturating_sub(2);
                        }
                        j += 1;
                        scanned += 1;
                    }
                    if angle == 0 {
                        end = j;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        // Case A: Nested macro call `path!(...)` / `path![...]` / `path!{...}`.
        if end + 1 < tokens.len()
            && ctx.text(tokens[end]).trim() == "!"
            && is_macro_group_kind(tokens[end + 1].kind())
        {
            let macro_group = tokens[end + 1];
            let span = span_between(ctx, start_node, macro_group);
            let macro_name = capped_string(&format!("{callee}!"));
            let args = vec![crate::model::ArgExpr {
                text: capped_string(ctx.text(macro_group).trim()),
                span: ctx.span(macro_group),
                is_literal: false,
                literal_value: None,
                identifiers: collect_identifiers(ctx, macro_group),
            }];
            ctx.emit_call(macro_name, args, span, false);
            scan_macro_group(ctx, macro_group, depth + 1);
            i = end + 2;
            continue;
        }

        // Case B: Nested function or method call `callee(...)` (skipping Rust keywords).
        if end < tokens.len()
            && is_macro_group_kind(tokens[end].kind())
            && macro_group_open_delim(ctx, tokens[end]) == "("
            && !is_rust_call_keyword(last_seg)
        {
            let arg_group = tokens[end];
            let span = span_between(ctx, start_node, arg_group);
            let args = collect_macro_group_args(ctx, arg_group);
            ctx.emit_call(capped_string(&callee), args, span, is_method);
            scan_macro_group(ctx, arg_group, depth + 1);
            i = end + 1;
            continue;
        }

        i = end;
    }
}

fn strip_turbofish(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"::<") {
            let mut depth = 1usize;
            i += 3;
            while i < bytes.len() && depth > 0 {
                if bytes[i..].starts_with(b"->") {
                    i += 2;
                    continue;
                }
                match bytes[i] {
                    b'<' => depth += 1,
                    b'>' => depth -= 1,
                    _ => {}
                }
                i += 1;
            }
            if depth > 0 {
                break;
            }
        } else if let Some(ch) = s[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out.trim().to_string()
}

fn find_ident_child<'t, 'g>(node: NodeRef<'t, 'g>) -> Option<NodeRef<'t, 'g>> {
    find_ident_child_bounded(node, 0)
}

fn find_ident_child_bounded<'t, 'g>(node: NodeRef<'t, 'g>, depth: u32) -> Option<NodeRef<'t, 'g>> {
    if depth > MAX_WALK_DEPTH {
        return None;
    }
    for child in node.children() {
        if matches!(child.kind(), "ident_name" | "member_ident") {
            return find_first(child, |n| n.kind() == "identifier").or(Some(child));
        }
        if child.kind() == "identifier" {
            return Some(child);
        }
        if child.kind() == "fn_sig_tail"
            && let Some(found) = find_ident_child_bounded(child, depth + 1)
        {
            return Some(found);
        }
    }
    None
}
