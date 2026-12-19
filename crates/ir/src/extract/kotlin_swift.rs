//! Kotlin and Swift CST -> Unified Semantic IR extractors (iterative, stack-safe).

use std::collections::HashSet;

use ironoak::NodeRef;

use super::{
    ExtractCtx, MAX_EXTRACTED_TEXT_BYTES, MAX_WALK_DEPTH, capped_string, collect_identifiers,
    unquote_string,
};
use crate::model::{
    ArgExpr, BindingKind, ImportKind, ScopeKind, SymbolKind, SymbolModifiers, Visibility,
};

fn flatten_items<'t, 'g>(node: NodeRef<'t, 'g>) -> Vec<NodeRef<'t, 'g>> {
    let mut items = Vec::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "source_file" | "_items_opt" | "_items" | "_item" => {
                let mut kids: Vec<_> = cur.children().collect();
                kids.reverse();
                stack.extend(kids);
            }
            _ => items.push(cur),
        }
    }
    items
}

fn block_inner<'t, 'g>(node: NodeRef<'t, 'g>) -> Vec<NodeRef<'t, 'g>> {
    if let Some(opt) = node.children().find(|c| c.kind() == "_items_opt") {
        flatten_items(opt)
    } else {
        Vec::new()
    }
}

fn extract_interpolations<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    is_swift: bool,
    depth: u32,
) {
    if depth > MAX_WALK_DEPTH {
        return;
    }
    let mut walk = vec![node];
    while let Some(cur) = walk.pop() {
        if cur.kind() == "interpolation" {
            let inner = block_inner(cur);
            if is_swift {
                extract_swift_items(ctx, &inner, depth + 1);
            } else {
                extract_kotlin_items(ctx, &inner, depth + 1);
            }
            continue;
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        walk.extend(kids);
    }
}

// ============================================================================
// Kotlin
// ============================================================================

pub(crate) fn extract_kotlin<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let items = flatten_items(root);
    extract_kotlin_items(ctx, &items, 0);
}

fn extract_kotlin_items<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    items: &[NodeRef<'t, 'g>],
    depth: u32,
) {
    if depth > MAX_WALK_DEPTH {
        return;
    }
    let mut i = 0;
    while i < items.len() {
        let node = items[i];
        match node.kind() {
            "import" => {
                let mut j = i + 1;
                let mut path = String::new();
                if j < items.len() && items[j].kind() == "identifier" {
                    path.push_str(ctx.text(items[j]).trim());
                    j += 1;
                    while j + 1 < items.len() && items[j].kind() == "." {
                        if items[j + 1].kind() == "identifier" {
                            if path.len() < MAX_EXTRACTED_TEXT_BYTES {
                                path.push('.');
                                path.push_str(ctx.text(items[j + 1]).trim());
                            }
                            j += 2;
                        } else if items[j + 1].kind() == "operator"
                            && ctx.text(items[j + 1]).trim() == "*"
                        {
                            if path.len() < MAX_EXTRACTED_TEXT_BYTES {
                                path.push_str(".*");
                            }
                            j += 2;
                            break;
                        } else {
                            break;
                        }
                    }
                }
                if !path.is_empty() {
                    ctx.emit_import(ImportKind::Import, path, Vec::new(), ctx.span(node));
                }
                i = j;
                continue;
            }
            "class" | "interface" | "object" => {
                let sym_kind = match node.kind() {
                    "interface" => SymbolKind::Interface,
                    "object" => SymbolKind::Module,
                    _ => SymbolKind::Class,
                };
                // Find the identifier name (skip anonymous `object : Foo` where `:` comes immediately)
                if i + 1 < items.len() && items[i + 1].kind() == "identifier" {
                    let name_node = items[i + 1];
                    let name = ctx.text(name_node).trim().trim_matches('`').to_string();
                    let sym_id = ctx.emit_symbol(
                        sym_kind,
                        name.clone(),
                        Visibility::Public,
                        SymbolModifiers::NONE,
                        ctx.span(node),
                        ctx.span(name_node),
                        Vec::new(),
                        None,
                        Vec::new(),
                    );
                    // Look ahead for the class/interface/object body `{ ... }` before next top-level keyword.
                    if let Some(body_idx) = find_decl_body(items, i + 2) {
                        ctx.push_symbol_context(sym_id, name);
                        ctx.push_scope(ScopeKind::Type, Some(sym_id), ctx.span(items[body_idx]));
                        let inner = block_inner(items[body_idx]);
                        extract_kotlin_items(ctx, &inner, depth + 1);
                        ctx.pop_scope();
                        ctx.pop_symbol_context();
                        i = body_idx + 1;
                        continue;
                    }
                }
            }
            "fun" => {
                // Skip optional `<T>` type parameters and optional `Receiver.` prefix to find function name
                let mut j = i + 1;
                if j < items.len()
                    && items[j].kind() == "operator"
                    && ctx.text(items[j]).trim() == "<"
                {
                    j = skip_angle_generics(items, j);
                }
                let mut fn_name_node = None;
                let mut paren_idx = None;
                let mut k = j;
                while k < items.len() && k < j + 16 {
                    if items[k].kind() == "parenthesized" {
                        paren_idx = Some(k);
                        break;
                    }
                    if items[k].kind() == "identifier" {
                        fn_name_node = Some(items[k]);
                    }
                    if matches!(
                        items[k].kind(),
                        "block" | "class" | "interface" | "object" | "fun"
                    ) {
                        break;
                    }
                    k += 1;
                }
                if let Some(name_node) = fn_name_node {
                    let name = ctx.text(name_node).trim().trim_matches('`').to_string();
                    let mut modifiers = SymbolModifiers::NONE;
                    if i > 0 && ctx.text(items[i - 1]).trim() == "suspend" {
                        modifiers.insert(SymbolModifiers::ASYNC);
                    }
                    let param_nodes = paren_idx
                        .map(|pidx| extract_colon_params(ctx, items[pidx]))
                        .unwrap_or_default();
                    let params: Vec<String> = param_nodes.iter().map(|(p, _)| p.clone()).collect();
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
                        ctx.span(name_node),
                        params,
                        None,
                        Vec::new(),
                    );
                    if let Some(pidx) = paren_idx
                        && let Some(body_idx) = find_decl_body(items, pidx + 1)
                    {
                        ctx.push_symbol_context(sym_id, name);
                        ctx.push_scope(
                            ScopeKind::Function,
                            Some(sym_id),
                            ctx.span(items[body_idx]),
                        );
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
                        let inner = block_inner(items[body_idx]);
                        extract_kotlin_items(ctx, &inner, depth + 1);
                        ctx.build_function_cfg(sym_id, items[body_idx]);
                        ctx.pop_scope();
                        ctx.pop_symbol_context();
                        i = body_idx + 1;
                        continue;
                    }
                }
            }
            "typealias" => {
                if i + 1 < items.len() && items[i + 1].kind() == "identifier" {
                    let name_node = items[i + 1];
                    ctx.emit_symbol(
                        SymbolKind::TypeAlias,
                        ctx.text(name_node).trim().to_string(),
                        Visibility::Public,
                        SymbolModifiers::NONE,
                        ctx.span(node),
                        ctx.span(name_node),
                        Vec::new(),
                        None,
                        Vec::new(),
                    );
                }
            }
            "val" | "var" => {
                if i + 1 < items.len() && items[i + 1].kind() == "identifier" {
                    let name_node = items[i + 1];
                    let bkind = if node.kind() == "val" {
                        BindingKind::Const
                    } else {
                        BindingKind::Local
                    };
                    let (rhs_text, rhs_ids, rhs_lit) = collect_same_line_rhs(ctx, items, i + 2);
                    ctx.emit_binding(
                        ctx.text(name_node).trim().to_string(),
                        bkind,
                        rhs_text,
                        rhs_ids,
                        rhs_lit,
                        None,
                        ctx.span(node),
                    );
                }
            }
            "string_literal" | "raw_string_literal" => {
                ctx.emit_string(node);
                extract_interpolations(ctx, node, false, depth + 1);
            }
            "block" | "parenthesized" | "bracketed" => {
                let inner = block_inner(node);
                extract_kotlin_items(ctx, &inner, depth + 1);
            }
            "identifier" if i + 1 < items.len() && items[i + 1].kind() == "parenthesized" => {
                let text = ctx.text(node).trim();
                let arg_node = items[i + 1];
                let is_method = i >= 2 && items[i - 1].kind() == ".";
                let callee = if is_method {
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
                ctx.emit_call(callee, args, ctx.span(node), is_method);
            }
            _ => {}
        }
        i += 1;
    }
}

// ============================================================================
// Swift
// ============================================================================

pub(crate) fn extract_swift<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let items = flatten_items(root);
    extract_swift_items(ctx, &items, 0);
}

fn extract_swift_items<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    items: &[NodeRef<'t, 'g>],
    depth: u32,
) {
    if depth > MAX_WALK_DEPTH {
        return;
    }
    let mut i = 0;
    while i < items.len() {
        let node = items[i];
        match node.kind() {
            "import" => {
                let mut j = i + 1;
                // Skip optional import kind (`import struct Foo.Bar`, `import func ...`)
                if j < items.len()
                    && matches!(
                        items[j].kind(),
                        "class"
                            | "struct"
                            | "enum"
                            | "protocol"
                            | "func"
                            | "var"
                            | "let"
                            | "typealias"
                    )
                {
                    j += 1;
                }
                let mut path = String::new();
                if j < items.len() && items[j].kind() == "identifier" {
                    path.push_str(ctx.text(items[j]).trim());
                    j += 1;
                    while j + 1 < items.len()
                        && items[j].kind() == "."
                        && items[j + 1].kind() == "identifier"
                    {
                        if path.len() < MAX_EXTRACTED_TEXT_BYTES {
                            path.push('.');
                            path.push_str(ctx.text(items[j + 1]).trim());
                        }
                        j += 2;
                    }
                }
                if !path.is_empty() {
                    ctx.emit_import(ImportKind::Import, path, Vec::new(), ctx.span(node));
                }
                i = j;
                continue;
            }
            "class" | "struct" | "enum" | "actor" | "protocol" | "extension" => {
                let sym_kind = match node.kind() {
                    "struct" => SymbolKind::Struct,
                    "enum" => SymbolKind::Enum,
                    "protocol" => SymbolKind::Interface,
                    "extension" => SymbolKind::Module,
                    _ => SymbolKind::Class,
                };
                if i + 1 < items.len() && items[i + 1].kind() == "identifier" {
                    let name_node = items[i + 1];
                    let name = ctx.text(name_node).trim().trim_matches('`').to_string();
                    let attrs = if node.kind() == "actor" {
                        vec!["actor".into()]
                    } else {
                        Vec::new()
                    };
                    let sym_id = ctx.emit_symbol(
                        sym_kind,
                        name.clone(),
                        Visibility::Public,
                        SymbolModifiers::NONE,
                        ctx.span(node),
                        ctx.span(name_node),
                        Vec::new(),
                        None,
                        attrs,
                    );
                    if let Some(body_idx) = find_decl_body(items, i + 2) {
                        ctx.push_symbol_context(sym_id, name);
                        ctx.push_scope(ScopeKind::Type, Some(sym_id), ctx.span(items[body_idx]));
                        let inner = block_inner(items[body_idx]);
                        extract_swift_items(ctx, &inner, depth + 1);
                        ctx.pop_scope();
                        ctx.pop_symbol_context();
                        i = body_idx + 1;
                        continue;
                    }
                }
            }
            "func" | "init" => {
                let (name, name_span, search_start) = if node.kind() == "init" {
                    ("init".to_string(), ctx.span(node), i + 1)
                } else if i + 1 < items.len() && items[i + 1].kind() == "identifier" {
                    let name_node = items[i + 1];
                    (
                        ctx.text(name_node).trim().trim_matches('`').to_string(),
                        ctx.span(name_node),
                        i + 2,
                    )
                } else {
                    i += 1;
                    continue;
                };
                let mut modifiers = SymbolModifiers::NONE;
                // Check for `async` before `{`
                let body_idx = find_decl_body(items, search_start);
                let end_scan = body_idx.unwrap_or((search_start + 12).min(items.len()));
                if items[search_start..end_scan]
                    .iter()
                    .any(|n| n.kind() == "async")
                {
                    modifiers.insert(SymbolModifiers::ASYNC);
                }
                let paren_node = items[search_start..end_scan]
                    .iter()
                    .find(|n| n.kind() == "parenthesized")
                    .copied();
                let param_nodes = paren_node
                    .map(|p| extract_colon_params(ctx, p))
                    .unwrap_or_default();
                let params: Vec<String> = param_nodes.iter().map(|(p, _)| p.clone()).collect();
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
                if let Some(bidx) = body_idx {
                    ctx.push_symbol_context(sym_id, name);
                    ctx.push_scope(ScopeKind::Function, Some(sym_id), ctx.span(items[bidx]));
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
                    let inner = block_inner(items[bidx]);
                    extract_swift_items(ctx, &inner, depth + 1);
                    ctx.build_function_cfg(sym_id, items[bidx]);
                    ctx.pop_scope();
                    ctx.pop_symbol_context();
                    i = bidx + 1;
                    continue;
                }
            }
            "typealias" | "associatedtype" => {
                if i + 1 < items.len() && items[i + 1].kind() == "identifier" {
                    let name_node = items[i + 1];
                    ctx.emit_symbol(
                        SymbolKind::TypeAlias,
                        ctx.text(name_node).trim().to_string(),
                        Visibility::Public,
                        SymbolModifiers::NONE,
                        ctx.span(node),
                        ctx.span(name_node),
                        Vec::new(),
                        None,
                        Vec::new(),
                    );
                }
            }
            "let" | "var" => {
                if i + 1 < items.len() && items[i + 1].kind() == "identifier" {
                    let name_node = items[i + 1];
                    let bkind = if node.kind() == "let" {
                        BindingKind::Const
                    } else {
                        BindingKind::Local
                    };
                    let (rhs_text, rhs_ids, rhs_lit) = collect_same_line_rhs(ctx, items, i + 2);
                    ctx.emit_binding(
                        ctx.text(name_node).trim().trim_matches('`').to_string(),
                        bkind,
                        rhs_text,
                        rhs_ids,
                        rhs_lit,
                        None,
                        ctx.span(node),
                    );
                }
            }
            "string_literal" | "multiline_string_literal" => {
                ctx.emit_string(node);
                extract_interpolations(ctx, node, true, depth + 1);
            }
            "block" | "parenthesized" | "bracketed" => {
                let inner = block_inner(node);
                extract_swift_items(ctx, &inner, depth + 1);
            }
            "identifier" if i + 1 < items.len() && items[i + 1].kind() == "parenthesized" => {
                let text = ctx.text(node).trim();
                let arg_node = items[i + 1];
                let is_method = i >= 2 && items[i - 1].kind() == ".";
                let callee = if is_method {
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
                ctx.emit_call(callee, args, ctx.span(node), is_method);
            }
            _ => {}
        }
        i += 1;
    }
}

fn extract_colon_params<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    paren_node: NodeRef<'t, 'g>,
) -> Vec<(String, crate::model::Span)> {
    let inner = block_inner(paren_node);
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (idx, &item) in inner.iter().enumerate() {
        // Matches Kotlin `cmd: String` and Swift `label cmd: String` or `cmd: String`:
        // the identifier immediately preceding `:` is the internal parameter name.
        if item.kind() == "identifier"
            && idx + 1 < inner.len()
            && ctx.text(inner[idx + 1]).trim() == ":"
        {
            let name = ctx.text(item).trim().trim_matches('`').to_string();
            if !name.is_empty() && seen.insert(name.clone()) {
                out.push((name, ctx.span(item)));
            }
        }
    }
    out
}

fn collect_same_line_rhs<'t, 'g>(
    ctx: &ExtractCtx<'t, 'g>,
    items: &[NodeRef<'t, 'g>],
    start: usize,
) -> (String, Vec<String>, Option<String>) {
    if start >= items.len() {
        return (String::new(), Vec::new(), None);
    }
    let decl_line = ctx.span(items[start.saturating_sub(1)]).start_line;
    let mut eq_idx = None;
    let mut j = start;
    while j < items.len() && ctx.span(items[j]).start_line == decl_line {
        if ctx.text(items[j]).trim() == "=" {
            eq_idx = Some(j);
            break;
        }
        j += 1;
    }
    let Some(eq) = eq_idx else {
        return (String::new(), Vec::new(), None);
    };
    let rhs_start = eq + 1;
    if rhs_start >= items.len() {
        return (String::new(), Vec::new(), None);
    }
    let mut rhs_ids = Vec::new();
    let mut rhs_lit = None;
    let mut rhs_end = rhs_start;
    while rhs_end < items.len()
        && ctx.span(items[rhs_end]).start_line == decl_line
        && ctx.text(items[rhs_end]).trim() != ";"
    {
        let it = items[rhs_end];
        if rhs_end == rhs_start
            && matches!(
                it.kind(),
                "string_literal" | "raw_string_literal" | "multiline_string_literal"
            )
        {
            rhs_lit = Some(unquote_string(ctx.text(it)));
        }
        rhs_ids.extend(collect_identifiers(ctx, it));
        rhs_end += 1;
    }
    let start_b = items[rhs_start].byte_range().start;
    let end_b = items[rhs_end.saturating_sub(1)].byte_range().end;
    let text = capped_string(ctx.tree.source().get(start_b..end_b).unwrap_or("").trim());
    (text, rhs_ids, rhs_lit)
}

fn skip_angle_generics(items: &[NodeRef<'_, '_>], start: usize) -> usize {
    let mut depth = 0usize;
    let mut j = start;
    while j < items.len() {
        let t = items[j].kind();
        if t == "operator" || t == "operator_token" {
            // Stop quickly if angle brackets aren't balanced
            depth = depth.saturating_add(1);
            if depth > 64 {
                return start;
            }
        }
        // Heuristic: stop right after `>`
        if let Ok(s) = std::str::from_utf8(items[j].text()) {
            let trimmed = s.trim();
            if trimmed == ">" || trimmed == ">>" {
                return j + 1;
            }
        }
        if matches!(items[j].kind(), "block" | "parenthesized" | ";") {
            return j;
        }
        j += 1;
    }
    start
}

fn find_decl_body(items: &[NodeRef<'_, '_>], start: usize) -> Option<usize> {
    let limit = (start + 32).min(items.len());
    for (offset, item) in items[start..limit].iter().enumerate() {
        match item.kind() {
            "block" => return Some(start + offset),
            ";" | "class" | "interface" | "object" | "struct" | "enum" | "actor" | "protocol"
            | "extension" | "fun" | "func" | "val" | "var" | "let" | "typealias" | "import" => {
                return None;
            }
            "operator" | "operator_token"
                if std::str::from_utf8(item.text()).is_ok_and(|s| s.trim() == "=") =>
            {
                return None;
            }
            _ => {}
        }
    }
    None
}
