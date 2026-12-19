//! Bash and unified GAS/LLVM Assembly CST -> Unified Semantic IR extractors.

use std::collections::HashSet;

use ironoak::NodeRef;

use super::{
    ExtractCtx, MAX_WALK_DEPTH, capped_string, collect_identifiers, find_first, flatten_spine,
    is_list_spine, is_string_kind, make_arg, unquote_string,
};
use crate::model::{
    ArgExpr, BindingKind, ImportKind, ImportedName, ScopeKind, SymbolKind, SymbolModifiers,
    Visibility,
};

// ============================================================================
// Bash extractor
// ============================================================================

pub(crate) fn extract_bash<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    walk_bash(ctx, node, 0);
}

fn walk_bash<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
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
            walk_bash(ctx, child, depth + 1);
        }
        return;
    }

    match kind {
        "function_definition" => {
            extract_bash_function(ctx, node, depth + 1);
            return;
        }
        "simple_command" => {
            // Only process top-level `simple_command` (the grammar nests `simple_command` left-recursively).
            if node.parent().is_none_or(|p| p.kind() != "simple_command") {
                extract_bash_command(ctx, node, depth + 1);
                return;
            }
        }
        "assignment" | "variable_assignment" => {
            extract_bash_assignment(ctx, node);
            return;
        }
        _ => {}
    }

    for child in node.children() {
        walk_bash(ctx, child, depth + 1);
    }
}

fn extract_bash_function<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    let raw = ctx.text(node);
    let head = raw.split('(').next().unwrap_or(raw).trim();
    let name = head
        .strip_prefix("function")
        .unwrap_or(head)
        .trim()
        .to_string();
    if name.is_empty() {
        return;
    }
    let sym_id = ctx.emit_symbol(
        SymbolKind::Function,
        name.clone(),
        Visibility::Public,
        SymbolModifiers::EXPORTED,
        ctx.span(node),
        ctx.span(node),
        Vec::new(),
        None,
        Vec::new(),
    );
    ctx.push_symbol_context(sym_id, name);
    ctx.push_scope(ScopeKind::Function, Some(sym_id), ctx.span(node));
    if let Some(body) = find_first(node, |n| n.kind() == "brace_group" || n.kind() == "block") {
        walk_bash(ctx, body, depth);
        ctx.build_function_cfg(sym_id, body);
    }
    ctx.pop_scope();
    ctx.pop_symbol_context();
}

fn extract_bash_assignment<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>) {
    let raw = ctx.text(node).trim();
    if let Some((lhs, rhs)) = raw.split_once('=') {
        let name = lhs.trim().to_string();
        let rhs_clean = rhs.trim();
        let lit = (rhs_clean.starts_with('"') || rhs_clean.starts_with('\''))
            .then(|| unquote_string(rhs_clean));
        ctx.emit_binding(
            name,
            BindingKind::Assign,
            capped_string(rhs_clean),
            collect_identifiers(ctx, node),
            lit,
            None,
            ctx.span(node),
        );
    }
}

fn extract_bash_command<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, node: NodeRef<'t, 'g>, depth: u32) {
    // Collect top-level words of the simple command.
    let mut words = Vec::new();
    collect_bash_words(node, &mut words);
    if words.is_empty() {
        return;
    }
    let cmd_name = ctx.text(words[0]).trim().to_string();
    if cmd_name.is_empty() {
        return;
    }
    if (cmd_name == "source" || cmd_name == ".") && words.len() >= 2 {
        let target = unquote_string(ctx.text(words[1]));
        ctx.emit_import(
            ImportKind::Source,
            target.clone(),
            vec![ImportedName {
                name: target,
                alias: None,
                is_wildcard: false,
            }],
            ctx.span(node),
        );
        return;
    }
    if matches!(
        cmd_name.as_str(),
        "local" | "export" | "readonly" | "declare"
    ) && words.len() >= 2
    {
        for &w in &words[1..] {
            let text = ctx.text(w).trim();
            if let Some((lhs, rhs)) = text.split_once('=') {
                ctx.emit_binding(
                    lhs.trim().to_string(),
                    BindingKind::Local,
                    capped_string(rhs.trim()),
                    collect_identifiers(ctx, w),
                    None,
                    None,
                    ctx.span(w),
                );
            }
        }
        return;
    }
    let args: Vec<ArgExpr> = words[1..].iter().map(|&w| make_arg(ctx, w)).collect();
    ctx.emit_call(cmd_name, args, ctx.span(node), false);
    for child in node.children() {
        if child.kind() != "word" {
            walk_bash(ctx, child, depth);
        }
    }
}

fn collect_bash_words<'t, 'g>(node: NodeRef<'t, 'g>, out: &mut Vec<NodeRef<'t, 'g>>) {
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "word" {
            out.push(cur);
            continue;
        }
        // Don't descend into nested subshells / command substitutions when collecting outer args.
        if matches!(
            cur.kind(),
            "command_substitution" | "subshell" | "brace_group"
        ) {
            continue;
        }
        let mut kids: Vec<_> = cur.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
}

// ============================================================================
// Assembly (GAS / Clang / LLVM) extractor
// ============================================================================

pub(crate) fn extract_asm<'t, 'g>(ctx: &mut ExtractCtx<'t, 'g>, root: NodeRef<'t, 'g>) {
    // First pass: collect `.globl` / `.global` exported symbols so labels get EXPORTED modifier.
    let mut globals: HashSet<String> = HashSet::new();
    let mut stack = vec![root];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "directive" {
            let text = ctx.text(cur).trim();
            if let Some(rest) = text
                .strip_prefix(".globl")
                .or_else(|| text.strip_prefix(".global"))
            {
                let sym = rest.trim();
                if !sym.is_empty() {
                    globals.insert(sym.to_string());
                }
            }
        } else {
            let mut kids: Vec<_> = cur.children().collect();
            kids.reverse();
            stack.extend(kids);
        }
    }

    walk_asm(ctx, root, &globals, 0);
}

fn walk_asm<'t, 'g>(
    ctx: &mut ExtractCtx<'t, 'g>,
    node: NodeRef<'t, 'g>,
    globals: &HashSet<String>,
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
            walk_asm(ctx, child, globals, depth + 1);
        }
        return;
    }

    match kind {
        "preprocessor_directive" => {
            let raw = ctx.text(node).trim();
            let rest = raw.trim_start_matches('#').trim();
            if let Some(inc) = rest.strip_prefix("include") {
                let target =
                    unquote_string(inc.trim().trim_start_matches('<').trim_end_matches('>'));
                ctx.emit_import(
                    ImportKind::Include,
                    target.clone(),
                    vec![ImportedName {
                        name: target,
                        alias: None,
                        is_wildcard: false,
                    }],
                    ctx.span(node),
                );
            } else if let Some(def) = rest.strip_prefix("define") {
                let def = def.trim();
                let name = def
                    .split(|c: char| c.is_whitespace() || c == '(')
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !name.is_empty() {
                    ctx.emit_symbol(
                        SymbolKind::Macro,
                        name,
                        Visibility::Private,
                        SymbolModifiers::CONST,
                        ctx.span(node),
                        ctx.span(node),
                        Vec::new(),
                        None,
                        vec!["#define".to_string()],
                    );
                }
            }
            return;
        }
        "label" => {
            let raw = ctx.text(node).trim().trim_end_matches(':').trim();
            if !raw.is_empty() {
                let is_exported = globals.contains(raw);
                let is_local = raw.starts_with(".L") || raw.chars().all(|c| c.is_ascii_digit());
                let vis = if is_exported {
                    Visibility::Public
                } else {
                    Visibility::Private
                };
                let mut mods = SymbolModifiers::NONE;
                if is_exported {
                    mods.insert(SymbolModifiers::EXPORTED);
                }
                let attrs = if is_exported {
                    vec![".globl".to_string()]
                } else {
                    Vec::new()
                };
                // Pop the previous top-level label before emitting the next top-level label
                // so sibling functions/entry points don't nest under each other.
                if !is_local && ctx.current_symbol().is_some() {
                    ctx.pop_symbol_context();
                }
                let sym_id = ctx.emit_symbol(
                    SymbolKind::Label,
                    raw.to_string(),
                    vis,
                    mods,
                    ctx.span(node),
                    ctx.span(node),
                    Vec::new(),
                    None,
                    attrs,
                );
                // Track top-level non-local labels as the active enclosing function symbol.
                if !is_local {
                    ctx.push_symbol_context(sym_id, raw.to_string());
                }
            }
            return;
        }
        "assignment" => {
            let raw = ctx.text(node).trim();
            if let Some((lhs, rhs)) = raw.split_once('=') {
                ctx.emit_binding(
                    lhs.trim().to_string(),
                    BindingKind::Const,
                    capped_string(rhs.trim()),
                    collect_identifiers(ctx, node),
                    None,
                    None,
                    ctx.span(node),
                );
            }
            return;
        }
        "instruction" => {
            if let Some(mnem_node) = find_first(node, |n| n.kind() == "mnemonic") {
                let mnem = ctx.text(mnem_node).trim().to_ascii_lowercase();
                // Treat call & branch instructions as CallSites so the call graph spans Rust <-> ASM!
                if matches!(
                    mnem.as_str(),
                    "bl" | "blr" | "b" | "br" | "call" | "callq" | "jmp" | "jmpq" | "jal" | "jalr"
                ) || mnem.starts_with("b.")
                {
                    let mut ops = Vec::new();
                    let mut stack = vec![node];
                    while let Some(cur) = stack.pop() {
                        if cur.kind() == "operand" {
                            ops.push(cur);
                            continue;
                        }
                        let mut kids: Vec<_> = cur.children().collect();
                        kids.reverse();
                        stack.extend(kids);
                    }
                    if let Some(&target_op) = ops.first() {
                        let target = ctx
                            .text(target_op)
                            .trim()
                            .trim_start_matches('*')
                            .to_string();
                        let args = vec![make_arg(ctx, target_op)];
                        ctx.emit_call(target, args, ctx.span(node), false);
                    }
                }
            }
            return;
        }
        _ => {}
    }

    for child in node.children() {
        walk_asm(ctx, child, globals, depth + 1);
    }
}
