//! SQL, HCL, TOML, JSON, HTML, and YAML (GitHub Actions / GitLab CI) CST -> Unified Semantic IR extractors (iterative, stack-safe).

use ironoak::NodeRef;

use super::{
    ExtractCtx, MAX_WALK_DEPTH, capped_string, child_of_kind, collect_args_from_list,
    collect_identifiers, extract_literal, find_first, flatten_spine, is_list_spine, is_string_kind,
    make_arg, unquote_string,
};
use crate::model::{
    ArgExpr, BindingKind, ImportKind, ScopeKind, SymbolKind, SymbolModifiers, Visibility,
};

// ============================================================================
// SQL (iterative)
// ============================================================================

pub(crate) fn extract_sql<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if is_string_kind(kind) {
            ctx.emit_string(node);
            continue;
        }
        match kind {
            "create_table_statement" | "create_view_statement" | "create_index_statement" => {
                if let Some(id) = find_first(node, |n| n.kind() == "identifier") {
                    let sym_kind = if kind == "create_table_statement" {
                        SymbolKind::Struct
                    } else {
                        SymbolKind::Block
                    };
                    ctx.emit_symbol(
                        sym_kind,
                        ctx.text(id).trim().to_string(),
                        Visibility::Public,
                        SymbolModifiers::EXPORTED,
                        ctx.span(node),
                        ctx.span(id),
                        Vec::new(),
                        None,
                        vec![kind.to_string()],
                    );
                }
            }
            "function_call" => {
                if let Some(id) = find_first(node, |n| n.kind() == "identifier") {
                    let callee = ctx.text(id).trim().to_string();
                    let args = collect_args_from_list(ctx, node, &["expression"]);
                    ctx.emit_call(callee, args, ctx.span(node), false);
                }
                continue;
            }
            _ => {}
        }
        let mut kids: Vec<_> = node.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

// ============================================================================
// HCL (Terraform / Packer / Nomad / Vault)
// ============================================================================

pub(crate) fn extract_hcl<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    extract_hcl_bounded(ctx, root, 0);
}

fn extract_hcl_bounded<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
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
            extract_hcl_bounded(ctx, child, depth + 1);
        }
        return;
    }
    match kind {
        "block" => {
            let mut labels = Vec::new();
            let mut first_span = ctx.span(node);
            for child in node.children() {
                if child.kind() == "identifier" && labels.is_empty() {
                    labels.push(ctx.text(child).trim().to_string());
                    first_span = ctx.span(child);
                } else if child.kind() == "block_label" {
                    labels.push(unquote_string(ctx.text(child)));
                }
            }
            let block_type = labels.first().cloned().unwrap_or_else(|| "block".into());
            let name = if labels.len() > 1 {
                labels[1..].join(".")
            } else {
                block_type.clone()
            };
            let sym_id = ctx.emit_symbol(
                SymbolKind::Block,
                name.clone(),
                Visibility::Public,
                SymbolModifiers::NONE,
                ctx.span(node),
                first_span,
                Vec::new(),
                None,
                vec![block_type],
            );
            ctx.push_symbol_context(sym_id, name);
            ctx.push_scope(ScopeKind::Block, Some(sym_id), ctx.span(node));
            for child in node.children() {
                if child.kind() == "body" {
                    extract_hcl_bounded(ctx, child, depth + 1);
                }
            }
            ctx.pop_scope();
            ctx.pop_symbol_context();
            return;
        }
        "attribute" => {
            let kids: Vec<_> = node.children().collect();
            if kids.len() >= 3 {
                let lhs = kids[0];
                let rhs = kids[2];
                let call_mark = ctx.call_mark();
                extract_hcl_bounded(ctx, rhs, depth + 1);
                ctx.emit_binding(
                    ctx.text(lhs).trim().to_string(),
                    BindingKind::Assign,
                    capped_string(ctx.text(rhs).trim()),
                    collect_identifiers(ctx, rhs),
                    extract_literal(ctx, rhs),
                    ctx.last_call_in_since(call_mark, rhs),
                    ctx.span(node),
                );
                return;
            }
        }
        "function_call" => {
            let kids: Vec<_> = node.children().collect();
            if let Some(&first) = kids.first() {
                let callee = ctx.text(first).trim().to_string();
                let args = collect_args_from_list(ctx, node, &["expression"]);
                ctx.emit_call(callee, args, ctx.span(node), false);
            }
            return;
        }
        _ => {}
    }
    for child in node.children() {
        extract_hcl_bounded(ctx, child, depth + 1);
    }
}

// ============================================================================
// TOML (iterative)
// ============================================================================

pub(crate) fn extract_toml<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if is_string_kind(kind) {
            ctx.emit_string(node);
            continue;
        }
        match kind {
            "table" | "array_of_tables" => {
                if let Some(k) = find_first(node, |n| n.kind() == "key") {
                    let name = ctx.text(k).trim().to_string();
                    ctx.emit_symbol(
                        SymbolKind::Block,
                        name,
                        Visibility::Public,
                        SymbolModifiers::NONE,
                        ctx.span(node),
                        ctx.span(k),
                        Vec::new(),
                        None,
                        vec![kind.to_string()],
                    );
                }
            }
            "pair" => {
                let kids: Vec<_> = node.children().collect();
                if kids.len() >= 3 {
                    let k = kids[0];
                    let v = kids[2];
                    ctx.emit_binding(
                        ctx.text(k).trim().to_string(),
                        BindingKind::Const,
                        capped_string(ctx.text(v).trim()),
                        Vec::new(),
                        extract_literal(ctx, v),
                        None,
                        ctx.span(node),
                    );
                    stack.push(v);
                    continue;
                }
            }
            _ => {}
        }
        let mut kids: Vec<_> = node.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

// ============================================================================
// JSON (iterative)
// ============================================================================

pub(crate) fn extract_json<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if is_string_kind(kind) {
            ctx.emit_string(node);
            continue;
        }
        if kind == "pair" {
            let kids: Vec<_> = node.children().collect();
            if kids.len() >= 3 {
                let k = unquote_string(ctx.text(kids[0]));
                let v = kids[2];
                ctx.emit_binding(
                    k,
                    BindingKind::Const,
                    capped_string(ctx.text(v).trim()),
                    Vec::new(),
                    extract_literal(ctx, v),
                    None,
                    ctx.span(node),
                );
                stack.push(v);
                continue;
            }
        }
        let mut kids: Vec<_> = node.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

// ============================================================================
// HTML (iterative)
// ============================================================================

pub(crate) fn extract_html<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if matches!(kind, "quoted_attribute_value" | "attribute_value") {
            ctx.emit_string(node);
            continue;
        }
        if kind == "attribute" {
            let kids: Vec<_> = node.children().collect();
            if kids.len() >= 3 {
                let k = ctx.text(kids[0]).trim().to_string();
                let v = kids[2];
                ctx.emit_binding(
                    k,
                    BindingKind::Assign,
                    capped_string(ctx.text(v).trim()),
                    Vec::new(),
                    Some(unquote_string(ctx.text(v))),
                    None,
                    ctx.span(node),
                );
                stack.push(v);
                continue;
            }
        }
        let mut kids: Vec<_> = node.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

// ============================================================================
// YAML / GitHub Actions / GitLab CI (column-aware, iterative)
// ============================================================================

struct YamlSectionFrame {
    indent: usize,
    key: String,
    pushed_context: bool,
}

fn unquote_yaml_scalar(raw: &str) -> String {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        return inner.to_string();
    }
    if let Some(inner) = s.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    s.to_string()
}

fn unwrap_yaml_line_inner<'t, 'g>(node: NodeRef<'t, 'g>) -> Option<NodeRef<'t, 'g>> {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        let mut kids: Vec<_> = cur.children().collect();
        for &child in &kids {
            if matches!(
                child.kind(),
                "block_mapping_pair" | "block_sequence_item" | "block_line" | "explicit_key_item"
            ) {
                return Some(child);
            }
        }
        kids.reverse();
        for child in kids {
            if child.kind() == "_line_content" {
                stack.push(child);
            }
        }
    }
    None
}

fn pop_yaml_sections(
    ctx: &mut ExtractCtx<'_, '_>,
    sections: &mut Vec<YamlSectionFrame>,
    indent: usize,
) {
    while let Some(top) = sections.last() {
        if top.indent >= indent {
            let popped = sections.pop().unwrap();
            if popped.pushed_context {
                ctx.pop_scope();
                ctx.pop_symbol_context();
            }
        } else {
            break;
        }
    }
}

fn extract_yaml_expr_and_strings<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "double_quoted_scalar" | "single_quoted_scalar" => {
                ctx.emit_string(node);
                // Continue descending so embedded `${{ ... }}` expressions inside quotes are extracted.
            }
            "expr_string" => {
                ctx.emit_string(node);
                continue;
            }
            "call_expression" => {
                let kids: Vec<_> = node.children().collect();
                if let Some(&callee_node) = kids.first() {
                    let callee = ctx.text(callee_node).trim().to_string();
                    let args = if let Some(arg_list) = child_of_kind(node, "argument_list") {
                        collect_args_from_list(ctx, arg_list, &["_expr"])
                    } else {
                        Vec::new()
                    };
                    ctx.emit_call(callee, args, ctx.span(node), false);
                }
            }
            _ => {}
        }
        let mut kids: Vec<_> = node.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

fn emit_gitlab_reference_if_present<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    container: NodeRef<'t, 'g>,
) {
    let mut saw_ref_tag = false;
    let mut stack = vec![container];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "tag" if ctx.text(node).trim() == "!reference" => {
                saw_ref_tag = true;
                continue;
            }
            "flow_sequence" if saw_ref_tag => {
                saw_ref_tag = false;
                let mut args = Vec::new();
                let mut seq_stack = vec![node];
                while let Some(cur) = seq_stack.pop() {
                    if cur.kind() == "flow_value" {
                        args.push(make_arg(ctx, cur));
                        continue;
                    }
                    let mut kids: Vec<_> = cur.children().collect();
                    kids.reverse();
                    seq_stack.extend(kids);
                }
                if let Some(first) = args.first() {
                    ctx.emit_import(
                        ImportKind::Include,
                        unquote_yaml_scalar(&first.text),
                        Vec::new(),
                        ctx.span(node),
                    );
                }
                ctx.emit_call("!reference".into(), args, ctx.span(node), false);
                continue;
            }
            _ => {}
        }
        let mut kids: Vec<_> = node.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

fn collect_yaml_lines<'t, 'g>(root: NodeRef<'t, 'g>) -> Vec<NodeRef<'t, 'g>> {
    let mut lines = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "block_mapping_pair"
            | "block_sequence_item"
            | "block_line"
            | "explicit_key_item"
            | "document_start" => {
                lines.push(node);
                continue;
            }
            _ => {}
        }
        let mut kids: Vec<_> = node.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
    lines
}

pub(crate) fn extract_yaml<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let mut sections: Vec<YamlSectionFrame> = Vec::new();
    let lines = collect_yaml_lines(root);

    for line in lines {
        let mut cur = line;
        let line_indent = cur.start_position().column;

        let mut from_sequence = false;
        let mut unwrap_hops = 0u32;
        while unwrap_hops < MAX_WALK_DEPTH {
            unwrap_hops += 1;
            match cur.kind() {
                "document_start" => {
                    pop_yaml_sections(ctx, &mut sections, 0);
                    if let Some(inner) = unwrap_yaml_line_inner(cur) {
                        cur = inner;
                    } else {
                        break;
                    }
                }
                "block_sequence_item" | "explicit_key_item" => {
                    from_sequence = cur.kind() == "block_sequence_item";
                    if let Some(inner) = unwrap_yaml_line_inner(cur) {
                        cur = inner;
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }

        match cur.kind() {
            "block_mapping_pair" => {
                let pair_indent = if from_sequence {
                    line_indent
                } else {
                    cur.start_position().column
                };
                pop_yaml_sections(ctx, &mut sections, pair_indent);

                let Some(key_node) = child_of_kind(cur, "mapping_key") else {
                    if let Some(val_node) = child_of_kind(cur, "mapping_value") {
                        extract_yaml_expr_and_strings(ctx, val_node);
                    }
                    continue;
                };
                let key = unquote_yaml_scalar(ctx.text(key_node));
                let val_opt = child_of_kind(cur, "mapping_value");
                let parent_key = sections.last().map(|s| s.key.as_str()).unwrap_or("");
                let is_anchor_only = val_opt.is_some_and(|v| {
                    let t = ctx.text(v).trim();
                    t.starts_with('&') && !t.contains(char::is_whitespace)
                });

                match val_opt {
                    None => {
                        let role = if parent_key == "jobs" {
                            "job"
                        } else if key.starts_with('.') {
                            "template"
                        } else {
                            "section"
                        };
                        let sym_id = ctx.emit_symbol(
                            SymbolKind::Block,
                            key.clone(),
                            Visibility::Public,
                            SymbolModifiers::NONE,
                            ctx.span(cur),
                            ctx.span(key_node),
                            Vec::new(),
                            None,
                            vec![role.into()],
                        );
                        ctx.push_symbol_context(sym_id, key.clone());
                        ctx.push_scope(ScopeKind::Block, Some(sym_id), ctx.span(cur));
                        sections.push(YamlSectionFrame {
                            indent: pair_indent,
                            key,
                            pushed_context: true,
                        });
                    }
                    Some(val_node) if is_anchor_only => {
                        let role = if parent_key == "jobs" {
                            "job"
                        } else if key.starts_with('.') {
                            "template"
                        } else {
                            "anchor"
                        };
                        let sym_id = ctx.emit_symbol(
                            SymbolKind::Block,
                            key.clone(),
                            Visibility::Public,
                            SymbolModifiers::NONE,
                            ctx.span(cur),
                            ctx.span(key_node),
                            Vec::new(),
                            None,
                            vec![role.into(), ctx.text(val_node).trim().to_string()],
                        );
                        ctx.push_symbol_context(sym_id, key.clone());
                        ctx.push_scope(ScopeKind::Block, Some(sym_id), ctx.span(cur));
                        sections.push(YamlSectionFrame {
                            indent: pair_indent,
                            key,
                            pushed_context: true,
                        });
                    }
                    Some(val_node) => {
                        let val_text = ctx.text(val_node).trim();
                        let is_block_scalar =
                            find_first(val_node, |n| n.kind() == "block_scalar_header").is_some();

                        let call_mark = ctx.call_mark();
                        emit_gitlab_reference_if_present(ctx, val_node);
                        extract_yaml_expr_and_strings(ctx, val_node);

                        // GitHub Actions `uses:` and GitLab CI `include:` / `extends:` / `local:` / `template:` / `file:`
                        if matches!(
                            key.as_str(),
                            "uses" | "extends" | "include" | "local" | "template" | "file"
                        ) && !is_block_scalar
                            && !val_text.is_empty()
                            && !val_text.starts_with('!')
                        {
                            let target = unquote_yaml_scalar(val_text);
                            if !target.is_empty() {
                                ctx.emit_import(
                                    ImportKind::Include,
                                    target,
                                    Vec::new(),
                                    ctx.span(cur),
                                );
                            }
                        }

                        // Shell execution sinks (`run:`, `script:`, `before_script:`, `after_script:`)
                        if matches!(
                            key.as_str(),
                            "run" | "script" | "before_script" | "after_script"
                        ) {
                            let arg = ArgExpr {
                                text: capped_string(val_text),
                                span: ctx.span(val_node),
                                is_literal: !val_text.contains("${{"),
                                literal_value: (!is_block_scalar && !val_text.contains("${{"))
                                    .then(|| unquote_yaml_scalar(val_text)),
                                identifiers: collect_identifiers(ctx, val_node),
                            };
                            ctx.emit_call(key.clone(), vec![arg], ctx.span(cur), false);
                        }

                        let rhs_ids = collect_identifiers(ctx, val_node);
                        let rhs_lit = if is_block_scalar || val_text.contains("${{") {
                            None
                        } else {
                            extract_literal(ctx, val_node)
                                .or_else(|| Some(unquote_yaml_scalar(val_text)))
                        };
                        let rhs_call = ctx.last_call_in_since(call_mark, val_node);
                        ctx.emit_binding(
                            key.clone(),
                            BindingKind::Const,
                            capped_string(val_text),
                            rhs_ids,
                            rhs_lit,
                            rhs_call,
                            ctx.span(cur),
                        );

                        if is_block_scalar {
                            sections.push(YamlSectionFrame {
                                indent: pair_indent,
                                key,
                                pushed_context: false,
                            });
                        }
                    }
                }
            }
            "block_line" => {
                emit_gitlab_reference_if_present(ctx, cur);
                extract_yaml_expr_and_strings(ctx, cur);
                if from_sequence {
                    let parent_key = sections.last().map(|s| s.key.as_str()).unwrap_or("");
                    let text = ctx.text(cur).trim();
                    if matches!(parent_key, "include" | "extends")
                        && !text.is_empty()
                        && !text.starts_with('!')
                    {
                        ctx.emit_import(
                            ImportKind::Include,
                            unquote_yaml_scalar(text),
                            Vec::new(),
                            ctx.span(cur),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    pop_yaml_sections(ctx, &mut sections, 0);
}

// ============================================================================
// Dockerfile / BuildKit (iterative)
// ============================================================================

pub(crate) fn extract_dockerfile<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "double_quoted_string"
            | "single_quoted_string"
            | "json_string"
            | "kv_val_dquote"
            | "kv_val_squote" => {
                ctx.emit_string(node);
                continue;
            }
            "from_instruction" => {
                let mut image_parts = Vec::new();
                let mut stage: Option<(String, NodeRef<'t, 'g>)> = None;
                let mut walk = vec![node];
                while let Some(cur) = walk.pop() {
                    match cur.kind() {
                        "stage_name" => {
                            stage = Some((ctx.text(cur).trim().to_string(), cur));
                            continue;
                        }
                        "_from_image" => {
                            image_parts.push(ctx.text(cur).trim().to_string());
                            continue;
                        }
                        _ => {}
                    }
                    let mut kids: Vec<_> = cur.children().collect();
                    kids.reverse();
                    walk.extend(kids);
                }
                if let Some(image) = image_parts.first() {
                    ctx.emit_import(
                        ImportKind::Include,
                        image.clone(),
                        Vec::new(),
                        ctx.span(node),
                    );
                }
                if let Some((stage_name, stage_node)) = stage {
                    ctx.emit_symbol(
                        SymbolKind::Block,
                        stage_name,
                        Visibility::Public,
                        SymbolModifiers::NONE,
                        ctx.span(node),
                        ctx.span(stage_node),
                        Vec::new(),
                        None,
                        vec!["stage".into()],
                    );
                }
                continue;
            }
            "run_instruction"
            | "cmd_instruction"
            | "entrypoint_instruction"
            | "copy_instruction"
            | "add_instruction"
            | "healthcheck_instruction" => {
                let callee = match node.kind() {
                    "run_instruction" => "RUN",
                    "cmd_instruction" => "CMD",
                    "entrypoint_instruction" => "ENTRYPOINT",
                    "copy_instruction" => "COPY",
                    "add_instruction" => "ADD",
                    _ => "HEALTHCHECK",
                };
                let full_text = ctx.text(node).trim();
                let arg_text = full_text
                    .split_once(char::is_whitespace)
                    .map(|(_, rest)| rest.trim())
                    .unwrap_or("");
                let arg = ArgExpr {
                    text: capped_string(arg_text),
                    span: ctx.span(node),
                    is_literal: !arg_text.contains('$'),
                    literal_value: (!arg_text.contains('$')).then(|| capped_string(arg_text)),
                    identifiers: collect_identifiers(ctx, node),
                };
                ctx.emit_call(callee.into(), vec![arg], ctx.span(node), false);
            }
            "pair" => {
                let kids: Vec<_> = node.children().collect();
                if let Some(&key_node) = kids.first() {
                    let k = unquote_yaml_scalar(ctx.text(key_node));
                    let v_text = kids
                        .get(2)
                        .map(|n| capped_string(ctx.text(*n).trim()))
                        .unwrap_or_default();
                    ctx.emit_binding(
                        k,
                        BindingKind::Const,
                        v_text.clone(),
                        Vec::new(),
                        (!v_text.is_empty()).then(|| unquote_yaml_scalar(&v_text)),
                        None,
                        ctx.span(node),
                    );
                }
            }
            "user_instruction" | "workdir_instruction" | "expose_instruction" => {
                let name = match node.kind() {
                    "user_instruction" => "USER",
                    "workdir_instruction" => "WORKDIR",
                    _ => "EXPOSE",
                };
                let full_text = ctx.text(node).trim();
                let val = full_text
                    .split_once(char::is_whitespace)
                    .map(|(_, rest)| rest.trim())
                    .unwrap_or("");
                ctx.emit_binding(
                    name.into(),
                    BindingKind::Const,
                    capped_string(val),
                    Vec::new(),
                    Some(capped_string(val)),
                    None,
                    ctx.span(node),
                );
            }
            _ => {}
        }
        let mut kids: Vec<_> = node.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}
