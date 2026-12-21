//! Statement, declaration, and control-flow lowering for the universal HIR frontend.

use std::collections::HashSet;

use crate::ir::{
    BinOp, HirCatch, HirClass, HirExpr, HirFn, HirImport, HirParam, HirParamMode, HirStmt,
    HirSwitchArm, HirTarget, ResourceScopeKind, Span,
};
use crate::roles::{SyntaxRole, in_words};
use crate::unescape::unescape_string;

use super::expr::*;
use super::helpers::*;
use super::*;

pub(super) fn block(cx: Ctx<'_>, n: N<'_, '_>) -> Vec<HirStmt> {
    let mut out = Vec::new();
    walk_scope(cx, n, &mut Scope::Block(&mut out));
    out
}

pub(super) fn is_labeled_stmt_wrap(cx: Ctx<'_>, n: N<'_, '_>) -> bool {
    let ks = cx.ne(n);
    ks.len() >= 2
        && cx.trim(ks[1]) == ":"
        && is_ident_text(cx.trim(ks[0]))
        && !in_words("default case", cx.trim(ks[0]))
}

pub(super) fn leading_kw<'a>(cx: Ctx<'a>, n: N<'_, '_>) -> Option<&'a str> {
    let ks = cx.ne(n);
    let first = cx.trim(*ks.first()?);
    if first == "await"
        && let Some(&second) = ks.get(1)
        && cx.trim(second) == "using"
    {
        return Some("using");
    }
    if first == "async"
        && let Some(&second) = ks.get(1)
        && cx.trim(second) == "with"
    {
        return Some("with");
    }
    in_words(STMT_KW, first).then_some(first)
}

pub(super) fn stmt(cx: Ctx<'_>, n: N<'_, '_>) -> Vec<HirStmt> {
    let (sp, k, t, c) = (cx.span(n), n.kind(), cx.trim(n), cx.dn());
    if cx.d >= MAX_DEPTH || t.is_empty() || matches!(t, ";" | "pass") || is_trivia(cx.lang, k) {
        return Vec::new();
    }
    if k == "and_or" && cx.lang == "bash" {
        let ks = cx.ne(n);
        if ks.len() == 3 && matches!(cx.trim(ks[1]), "&&" | "||") {
            let op = if cx.trim(ks[1]) == "&&" {
                BinOp::And
            } else {
                BinOp::Or
            };
            return vec![expr_stmt(bin_e(op, expr(c, ks[0]), expr(c, ks[2]), sp))];
        }
        return ks.into_iter().flat_map(|x| stmt(c, x)).collect();
    }
    let kw = in_words(STMT_WRAP, k).then(|| leading_kw(cx, n)).flatten();
    if let Some(w) = kw {
        match w {
            "echo" | "<?=" | "assert" | "print" | "exec" => {
                return vec![kw_call(c, n, if w == "<?=" { "echo" } else { w })];
            }
            "defer" => {
                let body = cx
                    .first_not(n, "defer ;")
                    .map(|x| stmt(c, x))
                    .unwrap_or_default();
                return vec![HirStmt::Defer { body, span: sp }];
            }
            "go" => {
                return cx
                    .first_not(n, "go ;")
                    .map(|x| {
                        vec![HirStmt::Spawn {
                            expr: expr(c, x),
                            span: sp,
                        }]
                    })
                    .unwrap_or_default();
            }
            "yield" => {
                return cx
                    .first_not(n, "yield ;")
                    .map(|x| vec![expr_stmt(expr(c, x))])
                    .unwrap_or_default();
            }
            "goto" => {
                let label = cx
                    .first_not(n, "goto ;")
                    .map(|x| cx.trim(x).trim_end_matches(';').trim().into())
                    .unwrap_or_default();
                return vec![HirStmt::Goto { label, span: sp }];
            }
            "pass" | "del" | "global" | "nonlocal" | "import" | "from" => return Vec::new(),
            _ => {}
        }
    }
    let role = match kw {
        Some("if") => SyntaxRole::If,
        Some("for" | "foreach" | "while" | "do") => SyntaxRole::Loop,
        Some("try") => SyntaxRole::Try,
        Some("with" | "using" | "lock" | "synchronized" | "fixed") => SyntaxRole::ScopedResource,
        Some("switch" | "match") => SyntaxRole::Switch,
        Some("return") => SyntaxRole::Return,
        Some("throw" | "raise") => SyntaxRole::Throw,
        Some("break") => SyntaxRole::Break,
        Some("continue") => SyntaxRole::Continue,
        Some("goto") => SyntaxRole::Goto,
        _ if in_words(STMT_WRAP, k) && is_labeled_stmt_wrap(cx, n) => SyntaxRole::Label,
        _ => cx.role(n),
    };
    match role {
        SyntaxRole::Block => block(c, n),
        SyntaxRole::If => vec![if_stmt(c, n)],
        SyntaxRole::Switch => vec![switch_stmt(c, n)],
        SyntaxRole::Loop => vec![loop_stmt(c, n)],
        SyntaxRole::Try => vec![try_stmt(c, n)],
        SyntaxRole::ScopedResource => vec![scoped_resource_stmt(c, n)],
        SyntaxRole::Defer => {
            let body = cx
                .first_not(n, "defer ;")
                .map(|x| stmt(c, x))
                .unwrap_or_default();
            vec![HirStmt::Defer { body, span: sp }]
        }
        SyntaxRole::Spawn => cx
            .first_not(n, "go ;")
            .map(|x| {
                vec![HirStmt::Spawn {
                    expr: expr(c, x),
                    span: sp,
                }]
            })
            .unwrap_or_default(),
        SyntaxRole::Goto => {
            let label = cx
                .first_not(n, "goto ;")
                .map(|x| cx.trim(x).trim_end_matches(';').trim().into())
                .unwrap_or_default();
            vec![HirStmt::Goto { label, span: sp }]
        }
        SyntaxRole::Label => {
            let ks = cx.ne(n);
            if let Some(col) = cx.pos(&ks, ":") {
                let name = ks
                    .get(col.saturating_sub(1))
                    .map(|x| cx.trim(*x).into())
                    .unwrap_or_default();
                let attached = ks.get(col + 1).and_then(|&inn| {
                    let mut ss = stmt(c, inn);
                    match ss.len() {
                        0 => None,
                        1 => Some(Box::new(ss.remove(0))),
                        _ => Some(Box::new(HirStmt::Block {
                            stmts: ss,
                            span: cx.span(inn),
                        })),
                    }
                });
                return vec![HirStmt::Label {
                    name,
                    stmt: attached,
                    span: sp,
                }];
            }
            vec![]
        }
        SyntaxRole::Return | SyntaxRole::Throw => {
            let value = cx
                .first_not(n, "return co_return throw raise ;")
                .map(|x| expr(c, x));
            vec![if role == SyntaxRole::Return {
                HirStmt::Return { value, span: sp }
            } else {
                HirStmt::Throw { value, span: sp }
            }]
        }
        SyntaxRole::Break | SyntaxRole::Continue => {
            let label = cx
                .first_not(n, "break continue ;")
                .map(|x| cx.trim(x).into());
            vec![if role == SyntaxRole::Break {
                HirStmt::Break { label, span: sp }
            } else {
                HirStmt::Continue { label, span: sp }
            }]
        }
        SyntaxRole::VarDecl => var_decl(c, n, &[], None),
        SyntaxRole::FnDecl => vec![HirStmt::LocalFn(fn_decl(
            c,
            n,
            None,
            Vec::new(),
            Vec::new(),
        ))],
        SyntaxRole::ShellCommand => shell_cmd(c, n),
        SyntaxRole::ShellPipeline => vec![expr_stmt(shell_pipe(c, n))],
        SyntaxRole::ShellTest => vec![expr_stmt(shell_test(c, n))],
        SyntaxRole::Transparent => {
            if k == "short_echo_statement" {
                return vec![kw_call(c, n, "echo")];
            }
            let u = cx.unwrap(n);
            if in_words(EXPR_STMT, k) {
                if matches!(
                    cx.role(u),
                    SyntaxRole::Switch | SyntaxRole::If | SyntaxRole::Loop
                ) {
                    return stmt(c, u);
                }
                return vec![assign_or_expr(expr(c, n))];
            }
            if u.byte_range() != n.byte_range() || u.kind() != k {
                stmt(c, u)
            } else {
                vec![assign_or_expr(expr(c, n))]
            }
        }
        _ => vec![assign_or_expr(expr(c, n))],
    }
}

pub(super) fn kw_call(cx: Ctx<'_>, n: N<'_, '_>, name: &str) -> HirStmt {
    let (sp, c, mut args) = (cx.span(n), cx.dn(), Vec::new());
    for x in cx.flat(cx.ne(n), "expression_list") {
        if !in_words("echo <?= assert print exec ; , ?> ( )", cx.trim(x)) {
            args.push(pos_arg(expr(c, x)));
        }
    }
    expr_stmt(call_e(id_e(name, sp), args, false, false, sp))
}

// =============================================================================
// 2. Declarations (Fn, Param, Class, Var, Import)
// =============================================================================

pub(super) fn anns_mods(cx: Ctx<'_>, n: N<'_, '_>, anns: &mut Vec<String>, mods: &mut Vec<String>) {
    let mut st = vec![n];
    while let Some(c) = st.pop() {
        let (k, t) = (c.kind(), cx.trim(c));
        if t.is_empty() {
            continue;
        }
        if matches!(k, "visibility" | "pub_visibility") {
            if t == "pub" {
                mods.push("pub".into());
            } else if t.starts_with("pub(") {
                mods.push("internal".into());
            }
            continue;
        }
        if in_words(ANN_K, k) {
            let s = if t.starts_with(['@', '#', '[']) {
                t.into()
            } else if k == "attribute" {
                format!("[{t}]")
            } else {
                format!("@{t}")
            };
            anns.push(s);
        } else if k == "attribute_section" && t.starts_with('[') {
            for p in t.trim_matches(|ch| ch == '[' || ch == ']').split(',') {
                if !p.trim().is_empty() {
                    anns.push(format!("[{}]", p.trim()));
                }
            }
        } else if in_words(MODS, t) && c.children().next().is_none() {
            mods.push(t.into());
        } else {
            st.extend(rev(cx.ne(c)));
        }
    }
}

pub(super) fn fn_decl(
    cx: Ctx<'_>,
    n: N<'_, '_>,
    cls: Option<&str>,
    mut anns: Vec<String>,
    mut mods: Vec<String>,
) -> HirFn {
    let (sp, c) = (cx.span(n), cx.dn());
    if cx.lang == "bash" {
        let (mut nm, mut body) = (String::new(), Vec::new());
        for x in cx.ne(n) {
            match x.kind() {
                "function_definition_open" => {
                    nm = cx.trim(x).trim_end_matches(['(', ')']).trim().into()
                }
                "function_definition_name" | "identifier" if nm.is_empty() => {
                    nm = cx.trim(x).into()
                }
                "function_end" => body = block(c, x),
                _ if cx.role(x) == SyntaxRole::Block => body = block(c, x),
                _ => {}
            }
        }
        let mut f = fn_new(nm, None, sp);
        f.body = body;
        return f;
    }
    // C++ nests modifier keywords around an inner `function_definition` node.
    let mut fn_root = n;
    for _ in 0..8 {
        let kids = cx.ne(fn_root);
        let Some(inner) = kids
            .iter()
            .copied()
            .find(|x| x.kind() == "function_definition")
        else {
            break;
        };
        for x in kids {
            if x.byte_range() == inner.byte_range() && x.kind() == inner.kind() {
                continue;
            }
            let t = cx.trim(x);
            if cx.role(x) == SyntaxRole::Decorator {
                anns_mods(cx, x, &mut anns, &mut mods);
            } else if in_words(MODS, t) && x.children().next().is_none() {
                mods.push(t.into());
            }
        }
        fn_root = inner;
    }
    let mut is_async = mods.iter().any(|m| m == "async");
    let mut is_ctor = in_words(CTOR_K, fn_root.kind());
    let (mut recv, mut name, mut params) = (cls.map(str::to_string), String::new(), Vec::new());
    let (mut ret_ty, mut prev_ty, mut body, mut saw_p, mut exp_ret) =
        (None, None, Vec::new(), false, false);
    for x in cx.flat(cx.ne(fn_root), FN_SIG_FLAT) {
        let (k, t, r) = (x.kind(), cx.trim(x), cx.role(x));
        match (k, t, r) {
            ("receiver", _, _) => {
                if let Some(rc) = collect_matching(x, |y| y.kind() == "identifier").last() {
                    recv = Some(cx.trim(*rc).into());
                }
            }
            (_, _, SyntaxRole::Decorator) => {
                anns_mods(cx, x, &mut anns, &mut mods);
                is_async |= mods.iter().any(|m| m == "async");
            }
            (_, "async", _) => {
                is_async = true;
                mods.push("async".into());
            }
            _ if !saw_p && in_words(MODS, t) && x.children().next().is_none() => {
                mods.push(t.into());
            }
            (_, "->" | ":", _) if saw_p && body.is_empty() => exp_ret = true,
            (_, _, SyntaxRole::ParamList) if !saw_p => {
                params = params_list(c, x);
                saw_p = true;
            }
            (_, _, SyntaxRole::Block) => body = block(c, x),
            ("optional_return_type" | "return_type" | "trailing_return_type", _, _) => {
                let rt = t.trim_start_matches("->").trim_start_matches(':').trim();
                if !rt.is_empty() {
                    ret_ty = Some(rt.into());
                }
                exp_ret = false;
            }
            _ if exp_ret => {
                ret_ty = Some(t.into());
                exp_ret = false;
            }
            (_, _, SyntaxRole::TypeNode) if !saw_p => {
                if k == "declaration_specifiers" {
                    for sc_node in collect_matching(x, |y| y.kind() == "storage_class_specifier") {
                        let st = cx.trim(sc_node);
                        if in_words(MODS, st) {
                            mods.push(st.into());
                        }
                    }
                }
                let mut parts = Vec::new();
                for w in t.split_whitespace() {
                    if matches!(w, "static" | "extern" | "inline" | "virtual" | "constexpr") {
                        mods.push(w.into());
                    } else {
                        parts.push(w);
                    }
                }
                let cleaned = parts.join(" ");
                if !cleaned.is_empty() {
                    prev_ty = Some(cleaned);
                }
            }
            _ if !saw_p && !in_words(FN_SKIP_KW, t) => {
                let clean = t.rsplit("::").next().unwrap_or(t).trim();
                if is_ident_text(clean) {
                    name = clean.into();
                }
            }
            ("expression" | "arrow_body", _, _) if saw_p && body.is_empty() => {
                body.push(HirStmt::Return {
                    value: Some(expr(c, x)),
                    span: cx.span(x),
                });
            }
            _ => {}
        }
    }
    is_ctor |= matches!(name.as_str(), "constructor" | "__init__" | "__construct")
        || recv.as_deref() == Some(name.as_str());
    let (vis, is_static, is_extern, is_exported) =
        extract_decl_flags(cx.lang, &name, recv.is_some(), &mods);
    let mut f = fn_new(name, recv.as_deref(), sp);
    f.params = params;
    f.return_ty = ret_ty.or_else(|| (!is_ctor).then_some(prev_ty).flatten());
    f.visibility = vis;
    f.is_static = is_static;
    f.is_exported = is_exported;
    f.is_extern = is_extern;
    f.is_constructor = is_ctor;
    f.is_async = is_async;
    f.is_test = is_test_fn(cx.lang, &anns, &f.params);
    f.annotations = anns;
    f.body = body;
    f
}

pub(super) fn params_list(cx: Ctx<'_>, n: N<'_, '_>) -> Vec<HirParam> {
    let (mut out, c) = (Vec::new(), cx.dn());
    for x in cx.flat(cx.ne(n), PARAM_LIST_FLAT) {
        let t = cx.trim(x);
        if cx.role(x) == SyntaxRole::Param {
            out.extend(param(c, x));
        } else if !in_words("( ) , / * |", t) && (is_ident_text(t) || t.starts_with('$')) {
            out.push(param_new(norm_id(cx.lang, t), None, None, cx.span(x)));
        }
    }
    out
}

pub(super) fn param(cx: Ctx<'_>, n: N<'_, '_>) -> Option<HirParam> {
    let (sp, t, c) = (cx.span(n), cx.trim(n), cx.dn());
    if t.is_empty() || matches!(t, "..." | "void") {
        return None;
    }
    if matches!(t, "self" | "&self" | "&mut self" | "mut self") {
        let mut p = param_new("self".into(), None, None, sp);
        p.mode = match t {
            "&self" => HirParamMode::ByRef,
            "&mut self" => HirParamMode::ByMutRef,
            _ => HirParamMode::ByValue,
        };
        return Some(p);
    }
    let (mut name, mut ty, mut def, mut anns, mut eq, mut col) = (
        String::new(),
        None::<String>,
        None,
        Vec::new(),
        false,
        false,
    );
    let (mut ptrs, mut arr, mut refs, mut is_const_p) = (0usize, String::new(), 0usize, false);
    let (mut has_mut, mut has_ref_kw, mut has_out_kw, mut has_in_kw, mut nullable_pfx) =
        (false, false, false, false, false);
    for x in cx.flat(cx.ne(n), PARAM_FLAT) {
        let (ck, ct, cr) = (x.kind(), cx.trim(x), cx.role(x));
        if ct.is_empty() || in_words(", ... params final $", ct) || ck == "dollar" {
            continue;
        }
        match ct {
            "&" | "&&" => {
                refs += 1;
                continue;
            }
            "*" if cx.lang != "python" => {
                ptrs += 1;
                continue;
            }
            "**" if cx.lang != "python" => {
                ptrs += 2;
                continue;
            }
            "*" | "**" => continue,
            "mut" => {
                has_mut = true;
                continue;
            }
            "ref" => {
                has_ref_kw = true;
                continue;
            }
            "out" => {
                has_out_kw = true;
                continue;
            }
            "in" => {
                has_in_kw = true;
                continue;
            }
            "const" => {
                is_const_p = true;
                continue;
            }
            "?" if ty.is_none() => {
                nullable_pfx = true;
                continue;
            }
            _ => {}
        }
        if matches!(ck, "pointer_indirection" | "pointer_qualifier_list") {
            ptrs += ct.bytes().filter(|&b| b == b'*').count();
            if ct.contains('&') {
                refs += 1;
            }
            continue;
        }
        if matches!(
            ck,
            "optional_array_declarator"
                | "unresolved_array_declarator"
                | "parameter_array_declarator"
                | "nonempty_parameter_array_declarator"
                | "array_declarator"
        ) && ct.starts_with('[')
        {
            arr.push_str(&ct.replace(' ', ""));
            continue;
        }
        if matches!(
            ck,
            "ordinary_declarator"
                | "ordinary_function_pointer_declarator"
                | "function_pointer_declarator"
        ) {
            let mut st = vec![x];
            while let Some(y) = st.pop() {
                let (xk, xt) = (y.kind(), cx.trim(y));
                if matches!(xk, "prototype_parameters" | "parameter_list") {
                    continue;
                }
                if matches!(xk, "pointer_indirection" | "pointer_qualifier_list") || xt == "*" {
                    ptrs += xt.bytes().filter(|&b| b == b'*').count();
                } else if matches!(xt, "&" | "&&") {
                    refs += 1;
                } else if matches!(
                    xk,
                    "optional_array_declarator" | "unresolved_array_declarator"
                ) && xt.starts_with('[')
                {
                    arr.push_str(&xt.replace(' ', ""));
                } else if name.is_empty() && in_words(ID_K, xk) {
                    name = norm_id(cx.lang, xt);
                } else {
                    st.extend(rev(cx.ne(y)));
                }
            }
            continue;
        }
        match (ct, cr) {
            (_, SyntaxRole::Decorator) => anns_mods(cx, x, &mut anns, &mut Vec::new()),
            ("=", _) => {
                eq = true;
                col = false;
            }
            (":", _) => col = true,
            _ if eq => {
                def = Some(expr(c, x));
                eq = false;
            }
            _ if col => {
                ty = Some(ct.into());
                col = false;
            }
            (_, SyntaxRole::TypeNode) => ty = Some(ct.into()),
            _ if in_words(PARAM_TY_K, ck) => ty = Some(ct.into()),
            _ if in_words(ID_K, ck) => {
                if name.is_empty() {
                    name = norm_id(cx.lang, ct);
                } else if ty.is_none() {
                    ty = Some(ct.into());
                }
            }
            _ => {}
        }
    }
    if name.is_empty() {
        let raw = t.split('=').next().unwrap_or(t).trim();
        name = norm_id(
            cx.lang,
            raw.split_whitespace()
                .last()
                .unwrap_or(raw)
                .trim_start_matches(['*', '&']),
        );
    }
    if nullable_pfx
        && let Some(ref mut ts) = ty
        && !ts.starts_with('?')
    {
        ts.insert(0, '?');
    }
    if matches!(cx.lang, "c" | "cpp")
        && let Some(ref mut ts) = ty
    {
        if is_const_p && !ts.starts_with("const ") {
            *ts = format!("const {ts}");
        }
        if ptrs > 0 && !ts.contains('*') {
            ts.push_str(&"*".repeat(ptrs));
        }
        if !arr.is_empty() && !ts.contains('[') {
            ts.push_str(&arr);
        }
        if refs > 0 && !ts.contains('&') {
            ts.push('&');
        }
    }
    let ty_ref = ty.as_deref().unwrap_or("");
    let mode = if has_out_kw {
        HirParamMode::Out
    } else if has_ref_kw {
        HirParamMode::ByMutRef
    } else if has_in_kw {
        HirParamMode::ByRef
    } else if cx.lang == "rust" {
        let t_trim = ty_ref.trim_start();
        if t_trim.starts_with("&mut ") || (t_trim.starts_with('&') && t_trim.contains(" mut ")) {
            HirParamMode::ByMutRef
        } else if t_trim.starts_with('&') {
            HirParamMode::ByRef
        } else if refs > 0 && has_mut {
            HirParamMode::ByMutRef
        } else if refs > 0 {
            HirParamMode::ByRef
        } else {
            HirParamMode::ByValue
        }
    } else if cx.is_php() && refs > 0 {
        HirParamMode::ByMutRef
    } else if matches!(cx.lang, "c" | "cpp") && (refs > 0 || ty_ref.ends_with('&')) {
        if is_const_p || ty_ref.starts_with("const ") {
            HirParamMode::ByRef
        } else {
            HirParamMode::ByMutRef
        }
    } else {
        HirParamMode::ByValue
    };
    (!name.is_empty()).then(|| {
        let mut p = param_new(name, ty, def, sp);
        p.mode = mode;
        p.annotations = anns;
        p
    })
}

pub(super) fn class_decl(
    cx: Ctx<'_>,
    n: N<'_, '_>,
    mut anns: Vec<String>,
    mut mods: Vec<String>,
    nested_out: &mut Vec<HirClass>,
) -> HirClass {
    let (sp, c, root) = (
        cx.span(n),
        cx.dn(),
        cx.child(n, "inline_struct_specifier").unwrap_or(n),
    );
    let (mut name, mut bases, mut flds, mut meths, mut body, mut after_base) = (
        String::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        None,
        false,
    );
    let mut seen_bases = HashSet::new();
    for x in cx.ne(root) {
        let (k, t, r) = (x.kind(), cx.trim(x), cx.role(x));
        match r {
            SyntaxRole::Decorator => anns_mods(cx, x, &mut anns, &mut mods),
            SyntaxRole::ParamList => {
                for p in params_list(c, x) {
                    flds.push(field_new(p.name, p.ty, p.default, true, p.span));
                }
            }
            SyntaxRole::ArgList if !name.is_empty() => {
                for a in args_list(c, x) {
                    if let HirExpr::Ident { name: b, .. } | HirExpr::Field { field: b, .. } =
                        a.value
                    {
                        seen_bases.insert(b.clone());
                        bases.push(b);
                    }
                }
            }
            _ if name.is_empty() && in_words(MODS, t) && x.children().next().is_none() => {
                mods.push(t.into());
            }
            _ if in_words(CLS_BODY_K, k)
                || (k == "type" && cx.child(x, "struct_type").is_some()) =>
            {
                body = Some(x)
            }
            _ if in_words(CLS_BASE_K, k) || after_base => {
                for id in collect_matching(x, |y| {
                    matches!(
                        y.kind(),
                        "identifier" | "identifier_token" | "type_identifier"
                    )
                }) {
                    let b = cx.trim(id);
                    if is_ident_text(b)
                        && !in_words("extends implements public private protected", b)
                        && seen_bases.insert(b.into())
                    {
                        bases.push(b.into());
                    }
                }
            }
            _ if matches!(t, "extends" | "implements" | ":") => after_base = true,
            _ if in_words(MODS, t) && x.children().next().is_none() => mods.push(t.into()),
            _ if name.is_empty() && !in_words(CLS_SKIP_KW, t) && is_ident_text(t) => {
                name = t.into()
            }
            _ => {}
        }
    }
    if let Some(b) = body {
        walk_scope(
            c,
            b,
            &mut Scope::Class(&name, &mut flds, &mut meths, nested_out),
        );
    }
    let (vis, is_static, is_extern, is_exported) = extract_decl_flags(cx.lang, &name, false, &mods);
    let mut cls = class_new(name, bases, anns, flds, meths, sp);
    cls.visibility = vis;
    cls.is_static = is_static;
    cls.is_exported = is_exported;
    cls.is_extern = is_extern;
    cls
}

pub(super) fn var_decl(
    cx: Ctx<'_>,
    n: N<'_, '_>,
    outer_mods: &[String],
    consts: Option<&mut Vec<(String, HirLiteral)>>,
) -> Vec<HirStmt> {
    let (sp, k, kids, c) = (cx.span(n), n.kind(), cx.ne(n), cx.dn());
    if matches!(k, "preproc_def" | "preprocessor_definition") {
        if let Some(out) = consts
            && let Some(id) = kids
                .iter()
                .find(|x| matches!(x.kind(), "preprocessor_identifier" | "identifier"))
            && let Some(v) = kids
                .iter()
                .find(|x| x.kind() == "preprocessor_replacement")
                .and_then(|x| parse_const_macro(cx.lang, cx.trim(*x)))
        {
            out.push((cx.trim(*id).into(), v));
        }
        return Vec::new();
    }
    if matches!(
        k,
        "short_var_declaration" | "condition_short_var_declaration"
    ) {
        let Some(eq) = cx.pos(&kids, ":=") else {
            return Vec::new();
        };
        let lhs: Vec<_> = cx
            .flat(kids[..eq].to_vec(), "unary_list condition_unary_list")
            .into_iter()
            .filter(|x| cx.trim(*x) != ",")
            .map(|x| expr_to_target(expr(c, x)))
            .collect();
        let rhs: Vec<_> = cx
            .flat(
                kids[eq + 1..].to_vec(),
                "expression_list condition_expression_list",
            )
            .into_iter()
            .filter(|x| cx.trim(*x) != ",")
            .map(|x| expr(c, x))
            .collect();
        let (target, init) = if lhs.len() > 1 {
            let i = if rhs.len() > 1 {
                Some(HirExpr::List {
                    elements: rhs,
                    span: sp,
                })
            } else {
                rhs.into_iter().next()
            };
            (HirTarget::Destructure(lhs), i)
        } else {
            (
                lhs.into_iter().next().unwrap_or(HirTarget::Wildcard),
                rhs.into_iter().next(),
            )
        };
        return vec![var_stmt(target, None, init, false, sp)];
    }
    let has_using_decl = cx.lang == "csharp" && kids.iter().take(2).any(|x| cx.trim(*x) == "using");
    let is_async_using = has_using_decl && kids.first().is_some_and(|x| cx.trim(*x) == "await");
    let mut is_c = matches!(k, "const_declaration" | "const_item" | "static_item")
        || outer_mods
            .iter()
            .any(|m| in_words("const final readonly", m));
    let (mut base_ty, mut decls) = (None, Vec::new());
    for x in cx.flat(kids, VAR_FLAT) {
        if in_words("const final readonly", cx.trim(x)) {
            is_c = true;
        } else if cx.role(x) == SyntaxRole::VarDeclarator {
            decls.push(x);
        } else if base_ty.is_none()
            && (cx.role(x) == SyntaxRole::TypeNode
                || in_words("non_tuple_type non_tuple_base_type member_type", x.kind()))
        {
            base_ty = Some(cx.trim(x).to_string());
        }
    }
    let stmts: Vec<_> = if decls.is_empty() {
        decl_item(c, n, base_ty.as_deref(), is_c)
    } else {
        decls
            .into_iter()
            .flat_map(|dn| decl_item(c, dn, base_ty.as_deref(), is_c))
            .collect()
    };
    if let Some(out) = consts {
        for s in &stmts {
            if let HirStmt::VarDecl {
                target: HirTarget::Ident(nm),
                init: Some(HirExpr::Lit { value, .. }),
                is_const: true,
                ..
            } = s
            {
                out.push((nm.clone(), value.clone()));
            }
        }
    }
    if has_using_decl && !stmts.is_empty() {
        return vec![HirStmt::ScopedResource {
            kind: ResourceScopeKind::Using,
            resources: stmts,
            body: Vec::new(),
            is_async: is_async_using,
            span: sp,
        }];
    }
    stmts
}

pub(super) fn decl_item(
    cx: Ctx<'_>,
    n: N<'_, '_>,
    base_ty: Option<&str>,
    is_c: bool,
) -> Vec<HirStmt> {
    let (sp, kids, c) = (cx.span(n), cx.ne(n), cx.dn());
    if matches!(n.kind(), "constant_spec" | "variable_spec") {
        let ty = kids
            .iter()
            .find(|x| cx.role(**x) == SyntaxRole::TypeNode)
            .map(|x| cx.trim(*x).into())
            .or_else(|| base_ty.map(str::to_string));
        let mut exs = Vec::new();
        if let Some(&el) = kids.iter().find(|x| x.kind() == "expression_list") {
            for y in cx.flat(vec![el], "expression_list") {
                if cx.trim(y) != "," {
                    exs.push(expr(c, y));
                }
            }
        }
        let Some(&il) = kids.iter().find(|x| x.kind() == "identifier_list") else {
            return Vec::new();
        };
        return collect_matching(il, |y| y.kind() == "identifier")
            .into_iter()
            .enumerate()
            .map(|(i, y)| {
                var_stmt(
                    HirTarget::Ident(cx.trim(y).into()),
                    ty.clone(),
                    exs.get(i).cloned(),
                    is_c,
                    sp,
                )
            })
            .collect();
    }
    let (mut tgt, mut ty, mut init, mut eq, mut col, mut outer_ptrs, mut outer_refs) = (
        None,
        base_ty.map(str::to_string),
        None,
        false,
        false,
        0usize,
        0usize,
    );
    for x in cx.flat(kids, DECL_FLAT) {
        let (ck, ct, cr) = (x.kind(), cx.trim(x), cx.role(x));
        if in_words("let const static pub mut ;", ct) {
            continue;
        }
        match (ck, ct, cr) {
            (_, "=", _) => {
                eq = true;
                col = false;
            }
            (_, ":", _) => col = true,
            _ if eq => {
                init = Some(expr(c, x));
                eq = false;
            }
            _ if col => {
                ty = Some(ct.into());
                col = false;
            }
            ("pointer_indirection" | "pointer_qualifier_list", _, _) | (_, "*", _) => {
                outer_ptrs += ct.bytes().filter(|&b| b == b'*').count();
                outer_refs += ct.bytes().filter(|&b| b == b'&').count();
            }
            (_, "&" | "&&", _) => {
                outer_refs += ct.len();
            }
            (
                "ordinary_declarator"
                | "declarator"
                | "ordinary_function_pointer_declarator"
                | "function_pointer_declarator",
                _,
                _,
            ) => {
                enum Work<'t, 'g> {
                    Node(N<'t, 'g>),
                    Arr(String),
                }
                let (mut nm, mut ptrs, mut refs, mut arr, mut st) = (
                    String::new(),
                    outer_ptrs,
                    outer_refs,
                    String::new(),
                    vec![Work::Node(x)],
                );
                outer_ptrs = 0;
                outer_refs = 0;
                while let Some(item) = st.pop() {
                    let y = match item {
                        Work::Arr(s) => {
                            arr.push_str(&s);
                            continue;
                        }
                        Work::Node(y) => y,
                    };
                    let (xk, xt) = (y.kind(), cx.trim(y));
                    if matches!(xk, "prototype_parameters" | "parameter_list") {
                        continue;
                    }
                    if matches!(xk, "pointer_indirection" | "pointer_qualifier_list") || xt == "*" {
                        ptrs += xt.bytes().filter(|&b| b == b'*').count();
                        refs += xt.bytes().filter(|&b| b == b'&').count();
                    } else if matches!(xt, "&" | "&&") {
                        refs += xt.len();
                    } else if matches!(
                        xk,
                        "optional_array_declarator" | "unresolved_array_declarator"
                    ) && xt.starts_with('[')
                    {
                        arr.push_str(&xt.replace(' ', ""));
                    } else if nm.is_empty() && in_words(ID_K, xk) {
                        nm = xt.into();
                    } else {
                        let yk = cx.ne(y);
                        if xk == "declarator"
                            && let Some(lb) = yk.iter().position(|z| cx.trim(*z) == "[")
                            && let Some(rb) = yk.iter().rposition(|z| cx.trim(*z) == "]")
                            && rb > lb
                        {
                            let mut seg = String::from("[");
                            for z in &yk[lb + 1..rb] {
                                seg.push_str(&cx.trim(*z).replace(' ', ""));
                            }
                            seg.push(']');
                            st.push(Work::Arr(seg));
                            for z in yk[..lb].iter().rev() {
                                st.push(Work::Node(*z));
                            }
                        } else {
                            st.extend(rev(yk).into_iter().map(Work::Node));
                        }
                    }
                }
                if !nm.is_empty() {
                    tgt = Some(HirTarget::Ident(nm));
                }
                if let Some(bt) = base_ty {
                    let ref_s = match refs {
                        0 => "",
                        1 => "&",
                        _ => "&&",
                    };
                    ty = Some(format!("{bt}{}{ref_s}{arr}", "*".repeat(ptrs)));
                }
            }
            _ if in_words(BIND_K, ck) => tgt = Some(binding_target(cx, x)),
            (_, _, SyntaxRole::TypeNode) if ty.is_none() => ty = Some(ct.into()),
            _ if tgt.is_none() && in_words(ID_K, ck) => {
                tgt = Some(HirTarget::Ident(norm_id(cx.lang, ct)))
            }
            _ => {}
        }
    }
    if (outer_ptrs > 0 || outer_refs > 0)
        && let Some(ref mut t) = ty
    {
        t.push_str(&"*".repeat(outer_ptrs));
        match outer_refs {
            0 => {}
            1 => t.push('&'),
            _ => t.push_str("&&"),
        }
    }
    tgt.map(|t| vec![var_stmt(t, ty, init, is_c, sp)])
        .unwrap_or_default()
}

pub(super) fn binding_target(cx: Ctx<'_>, n: N<'_, '_>) -> HirTarget {
    let u = cx.unwrap(n);
    if u.kind() == "range_declaration" {
        if let Some(sb) = cx.child(u, "structured_binding_declarator") {
            let items = collect_matching(sb, |x| {
                matches!(x.kind(), "identifier" | "identifier_token")
            });
            if !items.is_empty() {
                return HirTarget::Destructure(
                    items
                        .into_iter()
                        .map(|x| id_or_wild(norm_id(cx.lang, cx.trim(x))))
                        .collect(),
                );
            }
        }
        if let Some(decl) = cx.child(u, "declarator")
            && let Some(id) = collect_matching(decl, |x| {
                matches!(x.kind(), "identifier" | "identifier_token")
            })
            .into_iter()
            .next()
        {
            return id_or_wild(norm_id(cx.lang, cx.trim(id)));
        }
        if let Some(last_id) =
            collect_matching(u, |x| matches!(x.kind(), "identifier" | "identifier_token"))
                .into_iter()
                .last()
        {
            return id_or_wild(norm_id(cx.lang, cx.trim(last_id)));
        }
    }
    if in_words(DESTR_K, u.kind()) {
        let items = collect_matching(u, |x| matches!(x.kind(), "identifier" | "identifier_token"));
        return HirTarget::Destructure(
            items
                .into_iter()
                .map(|x| id_or_wild(norm_id(cx.lang, cx.trim(x))))
                .collect(),
        );
    }
    id_or_wild(norm_id(cx.lang, cx.trim(u)))
}

pub(super) fn import(cx: Ctx<'_>, n: N<'_, '_>, out: &mut Vec<HirImport>) {
    let sp = cx.span(n);
    let split_as = |s: &str| {
        let mut it = s.split(" as ");
        (
            it.next().unwrap_or("").trim().to_string(),
            it.next().map(|a| a.trim().to_string()),
        )
    };
    let mut add = |module: String, names, span| {
        if !module.is_empty() {
            out.push(HirImport {
                module,
                names,
                span,
            });
        }
    };
    if cx.lang == "go" {
        for spec in collect_matching(n, |x| x.kind() == "import_spec") {
            let ks = cx.ne(spec);
            let m = ks
                .iter()
                .find_map(|c| unescape_string("go", cx.trim(*c)))
                .unwrap_or_default();
            let al = ks
                .iter()
                .find(|c| is_ident_text(cx.trim(**c)))
                .map(|c| vec![(m.clone(), Some(cx.trim(*c).into()))])
                .unwrap_or_default();
            add(m, al, cx.span(spec));
        }
    } else if matches!(n.kind(), "preproc_include" | "preprocessor_include") {
        let m = cx
            .trim(n)
            .trim_start_matches("#include")
            .trim()
            .trim_matches(|c| matches!(c, '<' | '>' | '"'));
        add(m.into(), Vec::new(), sp);
    } else if cx.lang == "python" {
        let als = collect_matching(n, |x| x.kind() == "import_alias");
        if let Some(m) = cx.child(n, "import_module").map(|c| cx.trim(c).to_string()) {
            add(
                m,
                als.into_iter().map(|a| split_as(cx.trim(a))).collect(),
                sp,
            );
        } else {
            for a in als {
                let (m, al) = split_as(cx.trim(a));
                add(
                    m.clone(),
                    al.map(|x| vec![(m, Some(x))]).unwrap_or_default(),
                    cx.span(a),
                );
            }
        }
    } else if matches!(cx.lang, "javascript" | "typescript") {
        let m = collect_matching(n, |x| cx.role(x) == SyntaxRole::StrLit)
            .into_iter()
            .find_map(|s| unescape_string(cx.lang, cx.trim(s)))
            .unwrap_or_default();
        let ns = collect_matching(n, |x| x.kind() == "import_name")
            .into_iter()
            .map(|x| split_as(cx.trim(x)))
            .collect();
        add(m, ns, sp);
    } else {
        let mut raw = cx.trim(n).trim_end_matches(';');
        for pfx in ["pub", "import", "using", "use", "extern crate", "static"] {
            raw = raw.trim().trim_start_matches(pfx);
        }
        let (m, al) = split_as(raw.trim());
        add(
            m.clone(),
            al.map(|a| vec![(m, Some(a))]).unwrap_or_default(),
            sp,
        );
    }
}

// =============================================================================
// 3. Control Flow (If, Switch, Loop, Try)
// =============================================================================

pub(super) fn if_stmt(cx: Ctx<'_>, n: N<'_, '_>) -> HirStmt {
    let (sp, c) = (cx.span(n), cx.dn());
    if cx.d >= MAX_DEPTH {
        return HirStmt::If {
            cond: lit_e(HirLiteral::Bool(true), sp),
            then_body: Vec::new(),
            else_body: Vec::new(),
            span: sp,
        };
    }
    if cx.lang == "bash" {
        let mut chain: Vec<(HirExpr, Vec<HirStmt>, Span)> = Vec::new();
        let mut eb = Vec::new();
        let mut cur_node = Some(n);
        while let Some(node) = cur_node.take() {
            let nsp = cx.span(node);
            let (mut cs, mut tb, mut ph) = (Vec::new(), Vec::new(), 0usize);
            for x in cx.ne(node) {
                match cx.trim(x) {
                    "if" | "elif" | "fi" | ";" => {}
                    "then" => ph = 1,
                    "else" => ph = 2,
                    _ if x.kind() == "if_tail" => {
                        let tk = cx.ne(x);
                        if tk.first().is_some_and(|y| cx.trim(*y) == "elif") {
                            cur_node = Some(x);
                        } else {
                            for s in tk {
                                if !matches!(cx.trim(s), "else" | "fi") {
                                    eb.extend(block(c, s));
                                }
                            }
                        }
                    }
                    _ => [(&mut cs), (&mut tb), (&mut eb)][ph.min(2)].extend(block(c, x)),
                }
            }
            let cond = cs
                .into_iter()
                .find_map(|s| match s {
                    HirStmt::Expr { expr, .. } => Some(expr),
                    _ => None,
                })
                .unwrap_or_else(|| lit_e(HirLiteral::Bool(true), nsp));
            chain.push((cond, tb, nsp));
        }
        let mut acc = eb;
        for (cond, then_body, nsp) in chain.into_iter().rev() {
            acc = vec![HirStmt::If {
                cond,
                then_body,
                else_body: acc,
                span: nsp,
            }];
        }
        return acc.pop().unwrap_or(HirStmt::If {
            cond: lit_e(HirLiteral::Bool(true), sp),
            then_body: Vec::new(),
            else_body: Vec::new(),
            span: sp,
        });
    }
    let kids = cx.ne(n);
    let (mut cond, mut tb, mut eb, mut elifs) = (None, Vec::new(), Vec::new(), Vec::new());
    let (mut in_else, mut in_p, mut had_p) = (false, false, false);
    for x in kids {
        let (k, t, r) = (x.kind(), cx.trim(x), cx.role(x));
        match (t, r) {
            ("if" | "elif" | "elseif" | ":" | ";", _) => {}
            ("(", _) if cond.is_none() && !had_p => in_p = true,
            (")", _) if in_p => {
                in_p = false;
                had_p = true;
            }
            ("else", _) => in_else = true,
            (_, SyntaxRole::Else) => match k {
                "elif_clauses" | "elseif_clauses" | "alt_elseif_clauses" => {
                    elifs.extend(collect_matching(x, |y| {
                        in_words("elif_clauses elseif_clause alt_elseif_clause", y.kind())
                            && y.children()
                                .any(|z| matches!(cx.trim(z), "elif" | "elseif"))
                    }));
                }
                "else_if_statement" => elifs.push(x),
                _ => eb.extend(c.child_stmts(x, "else :")),
            },
            _ if in_else => eb.extend(stmt(c, x)),
            _ if cond.is_none() && (in_p || r != SyntaxRole::Block) => {
                if !in_words(IF_PFX_K, k) {
                    cond = Some(expr(c, x));
                }
            }
            _ if tb.is_empty() => tb = stmt(c, x),
            _ => {}
        }
    }
    for el in elifs.into_iter().rev() {
        let mut nested = if_stmt(c, el);
        if let HirStmt::If {
            else_body: ref mut neb,
            ..
        } = nested
            && neb.is_empty()
        {
            *neb = std::mem::take(&mut eb);
        }
        eb = vec![nested];
    }
    HirStmt::If {
        cond: cond.unwrap_or_else(|| lit_e(HirLiteral::Bool(true), sp)),
        then_body: tb,
        else_body: eb,
        span: sp,
    }
}

pub(super) const SWITCH_BLOCK_FLAT: &str = "block_items terminal_labels terminal_label conditional_compound conditional_if_compound conditional_plain_compound statements statement_sequence";

pub(super) enum ActiveSwitchArm {
    None,
    Arm(usize),
    Default,
}

pub(super) fn unwrap_switch_item<'t, 'g>(cx: Ctx<'_>, mut n: N<'t, 'g>) -> N<'t, 'g> {
    for _ in 0..96 {
        let k = n.kind();
        if matches!(k, "attributed_statement" | "unmatched_attributed_statement") {
            if let Some(inner) = cx
                .ne(n)
                .into_iter()
                .find(|x| cx.role(*x) != SyntaxRole::Decorator && x.kind() != "c23_attribute")
            {
                n = inner;
                continue;
            }
            break;
        }
        if cx.role(n) != SyntaxRole::Transparent {
            break;
        }
        let kids = cx.ne(n);
        if kids.len() == 1 {
            n = kids[0];
        } else {
            break;
        }
    }
    n
}

pub(super) fn collect_direct_switch_arms<'t, 'g>(
    cx: Ctx<'_>,
    roots: &[N<'t, 'g>],
) -> Vec<N<'t, 'g>> {
    let mut out = Vec::new();
    let mut st: Vec<N<'t, 'g>> = roots.iter().copied().rev().collect();
    while let Some(node) = st.pop() {
        match cx.role(node) {
            SyntaxRole::SwitchArm => out.push(node),
            SyntaxRole::Switch => {}
            _ => st.extend(rev(node.children().collect())),
        }
    }
    out
}

pub(super) fn lower_switch_arm(
    cx: Ctx<'_>,
    c: Ctx<'_>,
    initial_arm: N<'_, '_>,
    ft: bool,
    arms: &mut Vec<HirSwitchArm>,
    default: &mut Vec<HirStmt>,
    active: &mut ActiveSwitchArm,
) {
    let mut cur = Some(initial_arm);
    while let Some(arm) = cur.take() {
        let at = cx.trim(arm);
        let arm_kids = cx.ne(arm);
        let is_def = at.starts_with("default")
            || at.starts_with("case _")
            || at.starts_with("_ =>")
            || at.starts_with("*)")
            || (cx.lang == "cpp"
                && arm_kids
                    .iter()
                    .take_while(|x| cx.trim(**x) != ":")
                    .any(|x| cx.trim(*x) == "default"));
        let mut skip_cpp_attr =
            cx.lang == "cpp" && arm_kids.first().is_some_and(|x| cx.trim(*x) == "[");
        let (mut pats, mut body, mut sep, mut saw_ellipsis) =
            (Vec::new(), Vec::new(), false, false);
        let mut next_arm = None;
        for x in arm_kids {
            let (ck, ct) = (x.kind(), cx.trim(x));
            if skip_cpp_attr {
                if matches!(ct, "case" | "default") {
                    skip_cpp_attr = false;
                }
                continue;
            }
            match (ck, ct) {
                (_, "case" | "default" | ";;" | ",") => {}
                (_, ";") if !sep && cx.is_php() => sep = true,
                (_, ";") => {}
                (_, ":" | "=>" | "->" | ")") if !sep => sep = true,
                (_, "...") if !sep => saw_ellipsis = true,
                ("switch_labels", _) => {
                    for lbl in collect_matching(x, |y| y.kind() == "switch_label") {
                        let pt = cx
                            .trim(lbl)
                            .trim_start_matches("case")
                            .trim_end_matches(':')
                            .trim();
                        if !pt.is_empty() && !matches!(pt, "default" | "_" | "*") {
                            pats.push(lit_or_id(cx.lang, pt, cx.span(lbl)));
                        }
                    }
                    sep = true;
                }
                ("switch_label" | "match_arm_head" | "case_pattern", _) => {
                    let pt = ct.trim_start_matches("case").trim_end_matches(':').trim();
                    if !pt.is_empty() && !matches!(pt, "default" | "_" | "*") {
                        pats.push(lit_or_id(cx.lang, pt, cx.span(x)));
                    }
                    sep |= ct.ends_with(':');
                }
                _ if !sep => {
                    if matches!(ck, "expression_list" | "condition_expression_list") {
                        for p in cx.flat(vec![x], "expression_list condition_expression_list") {
                            let pt = cx.trim(p);
                            if !matches!(pt, "," | "_" | "*") {
                                pats.push(expr(c, p));
                            }
                        }
                    } else if !matches!(ct, "_" | "*") {
                        let e = expr(c, x);
                        if saw_ellipsis && let Some(start) = pats.pop() {
                            let range_sp = Span::new(start.span().start, e.span().end);
                            pats.push(HirExpr::Range {
                                start: Some(Box::new(start)),
                                end: Some(Box::new(e)),
                                inclusive: true,
                                span: range_sp,
                            });
                            saw_ellipsis = false;
                        } else {
                            pats.push(e);
                        }
                    }
                }
                _ => {
                    if matches!(ck, "case_pragma_block" | "pragma_line" | "conditional_line") {
                        continue;
                    }
                    let ux = unwrap_switch_item(cx, x);
                    if cx.role(ux) == SyntaxRole::SwitchArm {
                        next_arm = Some(ux);
                        break;
                    }
                    if matches!(
                        ck,
                        "statements"
                            | "statement_list"
                            | "statements_nonempty"
                            | "block_items"
                            | "statements_open"
                            | "statements_body"
                            | "switch_block_statements"
                            | "switch_statement_list"
                            | "switch_statement_sequence"
                            | "contents"
                    ) {
                        body.extend(block(c, x));
                    } else {
                        body.extend(stmt(c, x));
                    }
                }
            }
        }
        if is_def {
            default.extend(body);
            *active = ActiveSwitchArm::Default;
        } else {
            arms.push(HirSwitchArm {
                patterns: pats,
                body,
                falls_through: ft,
                span: cx.span(arm),
            });
            *active = ActiveSwitchArm::Arm(arms.len() - 1);
        }
        cur = next_arm;
    }
}

pub(super) fn switch_stmt(cx: Ctx<'_>, n: N<'_, '_>) -> HirStmt {
    let (sp, c, mut scrut) = (cx.span(n), cx.dn(), None);
    if cx.d >= MAX_DEPTH {
        return HirStmt::Switch {
            scrutinee: lit_e(HirLiteral::Null, sp),
            arms: Vec::new(),
            default: Vec::new(),
            span: sp,
        };
    }
    let kids = cx.ne(n);
    let mut body_start = None;
    for (i, &x) in kids.iter().enumerate() {
        let t = cx.trim(x);
        if in_words(") { : in", t) {
            body_start = Some(i + 1);
            break;
        }
        if matches!(cx.role(x), SyntaxRole::Block | SyntaxRole::SwitchArm)
            || matches!(x.kind(), "switch_body" | "switch_expr_body")
        {
            body_start = Some(i);
            break;
        }
        if !in_words("switch match case select (", t) && scrut.is_none() {
            // C# wraps `switch (expr)` scrutinee in `(arguments (argument (expression ...)))`
            // which is excluded from generic single-child unwrapping (`UNWRAP_EXCL`).
            let unwrapped = if x.kind() == "arguments" {
                let args = cx.flat(vec![x], ARG_FLAT);
                args.into_iter()
                    .find(|a| !in_words("( ) ,", cx.trim(*a)))
                    .unwrap_or(x)
            } else {
                x
            };
            scrut = Some(expr(c, unwrapped));
        }
    }
    let body_nodes = body_start.map(|i| &kids[i..]).unwrap_or(&[]);
    let ft = in_words("c cpp java javascript typescript php php_only", cx.lang);
    let (mut arms, mut default) = (Vec::new(), Vec::new());
    let mut active = ActiveSwitchArm::None;

    let flat_body = if body_nodes.len() == 1 {
        let u = unwrap_switch_item(cx, body_nodes[0]);
        if cx.role(u) == SyntaxRole::Block {
            Some(cx.flat(cx.ne(u), SWITCH_BLOCK_FLAT))
        } else if cx.role(u) == SyntaxRole::SwitchArm {
            Some(vec![u])
        } else {
            None
        }
    } else {
        None
    };

    if let Some(items) = flat_body {
        for item in items {
            let (ik, it) = (item.kind(), cx.trim(item));
            if it.is_empty()
                || is_trivia(cx.lang, ik)
                || in_words("; { } :", it)
                || in_words(SKIP_SCOPE_K, ik)
                || matches!(
                    ik,
                    "preprocessor_line" | "case_pragma_block" | "pragma_line" | "conditional_line"
                )
            {
                continue;
            }
            let u = unwrap_switch_item(cx, item);
            if cx.role(u) == SyntaxRole::SwitchArm {
                lower_switch_arm(cx, c, u, ft, &mut arms, &mut default, &mut active);
            } else if cx.role(u) != SyntaxRole::ClassDecl && cx.role(u) != SyntaxRole::Decorator {
                let ss = stmt(c, item);
                match active {
                    ActiveSwitchArm::Arm(idx) => {
                        arms[idx].body.extend(ss);
                        arms[idx].span.end = arms[idx].span.end.max(cx.span(item).end);
                    }
                    ActiveSwitchArm::Default => default.extend(ss),
                    ActiveSwitchArm::None => {}
                }
            }
        }
    } else {
        for arm in collect_direct_switch_arms(cx, body_nodes) {
            lower_switch_arm(cx, c, arm, ft, &mut arms, &mut default, &mut active);
        }
    }
    HirStmt::Switch {
        scrutinee: scrut.unwrap_or_else(|| lit_e(HirLiteral::Null, sp)),
        arms,
        default,
        span: sp,
    }
}

const FOR_EXPR_LIST_FLAT: &str =
    "expression_list argument_list arguments argument optional_for_expression expression_sequence";

fn lower_c_for_init(cx: Ctx<'_>, c: Ctx<'_>, n: N<'_, '_>) -> Vec<HirStmt> {
    let kids = cx.ne(n);
    let base_ty = kids
        .iter()
        .find(|x| cx.role(**x) == SyntaxRole::TypeNode)
        .map(|x| cx.trim(*x));
    let Some(&list) = kids.iter().find(|x| x.kind() == "for_declarator_list") else {
        return Vec::new();
    };
    let items = cx.flat(vec![list], "for_declarator_list");
    let mut out = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let x = items[i];
        if cx.trim(x) == "," {
            i += 1;
            continue;
        }
        if x.kind() == "for_declarator" {
            let mut sp = cx.span(x);
            let (mut nm, mut ptrs, mut arr) = (String::new(), 0usize, String::new());
            for dk in cx.ne(x) {
                let (dkk, dkt) = (dk.kind(), cx.trim(dk));
                if matches!(
                    dkk,
                    "declaration_pointer_indirection"
                        | "pointer_indirection"
                        | "pointer_qualifier_list"
                ) || dkt == "*"
                {
                    ptrs += dkt.bytes().filter(|&b| b == b'*').count();
                } else if matches!(
                    dkk,
                    "optional_array_declarator" | "unresolved_array_declarator"
                ) && dkt.starts_with('[')
                {
                    arr.push_str(&dkt.replace(' ', ""));
                } else if nm.is_empty() && in_words(ID_K, dkk) {
                    nm = dkt.into();
                }
            }
            let mut init = None;
            if let Some(&next) = items.get(i + 1)
                && next.kind() == "optional_initializer"
            {
                sp = sp.merge(cx.span(next));
                for ik in cx.flat(vec![next], DECL_FLAT) {
                    if cx.trim(ik) != "=" {
                        init = Some(expr(c, ik));
                        break;
                    }
                }
                i += 1;
            }
            if !nm.is_empty() {
                let ty = base_ty.map(|bt| format!("{bt}{}{arr}", "*".repeat(ptrs)));
                let is_c = ptrs == 0
                    && base_ty.is_some_and(|bt| bt.split_ascii_whitespace().any(|w| w == "const"));
                out.push(var_stmt(HirTarget::Ident(nm), ty, init, is_c, sp));
            }
        }
        i += 1;
    }
    out
}

fn lower_for_init(cx: Ctx<'_>, c: Ctx<'_>, nodes: &[N<'_, '_>]) -> Vec<HirStmt> {
    if nodes
        .iter()
        .any(|x| cx.role(*x) == SyntaxRole::VarDeclarator || in_words(VAR_FLAT, x.kind()))
    {
        let is_c = nodes.iter().any(|x| cx.trim(*x) == "const");
        let decls: Vec<_> = cx
            .flat(nodes.to_vec(), VAR_FLAT)
            .into_iter()
            .filter(|x| cx.role(*x) == SyntaxRole::VarDeclarator)
            .collect();
        if !decls.is_empty() {
            return decls
                .into_iter()
                .flat_map(|dn| decl_item(c, dn, None, is_c))
                .collect();
        }
    }
    let mut out = Vec::new();
    for &p in nodes {
        if in_words(", const let var", cx.trim(p)) {
            continue;
        }
        match p.kind() {
            "for_initializer" | "for_init" => {
                let pk = cx.ne(p);
                if pk.iter().any(|x| x.kind() == "for_declarator_list") {
                    out.extend(lower_c_for_init(cx, c, p));
                } else if pk.iter().any(|x| {
                    cx.role(*x) == SyntaxRole::VarDeclarator || in_words(VAR_FLAT, x.kind())
                }) {
                    out.extend(var_decl(c, p, &[], None));
                } else if pk.len() == 1 && matches!(pk[0].kind(), "argument_list" | "arguments") {
                    for item in cx.flat(vec![pk[0]], FOR_EXPR_LIST_FLAT) {
                        if cx.trim(item) != "," {
                            out.extend(stmt(c, item));
                        }
                    }
                } else {
                    out.extend(stmt(c, p));
                }
            }
            "expression_list" | "argument_list" | "arguments" => {
                for item in cx.flat(vec![p], FOR_EXPR_LIST_FLAT) {
                    if cx.trim(item) != "," {
                        out.extend(stmt(c, item));
                    }
                }
            }
            _ => out.extend(stmt(c, p)),
        }
    }
    out
}

pub(super) fn loop_stmt(cx: Ctx<'_>, n: N<'_, '_>) -> HirStmt {
    let (sp, kids, c) = (cx.span(n), cx.ne(n), cx.dn());
    let first = kids.first().map(|x| cx.trim(*x)).unwrap_or("");
    let is_do = n.kind() == "do_statement" || first == "do";
    let bi = kids
        .iter()
        .rposition(|x| cx.role(*x) == SyntaxRole::Block)
        .or_else(|| {
            if is_do {
                kids.iter().position(|x| cx.trim(*x) != "do")
            } else {
                kids.len().checked_sub(1)
            }
        });
    let body = bi.map(|i| stmt(c, kids[i])).unwrap_or_default();
    let mut hdr = Vec::new();
    for (i, &x) in kids.iter().enumerate() {
        if Some(i) != bi && !in_words("for foreach while do loop until async ( ) done", cx.trim(x))
        {
            hdr.push(x);
        }
    }
    while hdr.last().is_some_and(|x| cx.trim(*x) == ":") {
        hdr.pop();
    }
    let (mut init, mut cond, mut upd, mut iv, mut ie) = (None, None, None, None, None);
    if matches!(first, "while" | "until") || is_do {
        cond = hdr
            .into_iter()
            .find(|x| cx.trim(*x) != ";")
            .map(|x| expr(c, x));
    } else if matches!(first, "for" | "foreach") || n.kind().contains("for") {
        let flat: Vec<_> = cx
            .flat(hdr, FOR_FLAT)
            .into_iter()
            .filter(|x| !in_words("for foreach ( )", cx.trim(*x)))
            .collect();
        if let Some(s) = cx.pos_w(&flat, "in of as :") {
            if s > 0 {
                iv = Some(binding_target(cx, flat[s - 1]));
            }
            ie = flat.get(s + 1).map(|&it| expr(c, it));
        } else {
            let semi_count = flat.iter().filter(|x| cx.trim(**x) == ";").count();
            let mut ps: Vec<Vec<N<'_, '_>>> = vec![Vec::new()];
            for x in flat {
                if cx.trim(x) == ";" {
                    ps.push(Vec::new());
                } else {
                    let init_swallowed_semi =
                        semi_count == 1 && ps.len() == 1 && cx.trim(x).ends_with(';');
                    ps.last_mut().unwrap().push(x);
                    if init_swallowed_semi {
                        ps.push(Vec::new());
                    }
                }
            }
            init = ps.first().and_then(|v| {
                let mut ss = lower_for_init(cx, c, v);
                match ss.len() {
                    0 => None,
                    1 => Some(Box::new(ss.remove(0))),
                    _ => {
                        let bsp = ss.first().unwrap().span().merge(ss.last().unwrap().span());
                        Some(Box::new(HirStmt::Block {
                            stmts: ss,
                            span: bsp,
                        }))
                    }
                }
            });
            cond = ps.get(1).and_then(|v| v.first()).map(|&p| expr(c, p));
            upd = ps.get(2).and_then(|v| {
                let mut exs: Vec<HirExpr> = cx
                    .flat(v.clone(), FOR_EXPR_LIST_FLAT)
                    .into_iter()
                    .filter(|x| cx.trim(*x) != ",")
                    .map(|p| expr(c, p))
                    .collect();
                match exs.len() {
                    0 => None,
                    1 => Some(Box::new(assign_or_expr(exs.remove(0)))),
                    _ => {
                        let usp = exs
                            .first()
                            .unwrap()
                            .span()
                            .merge(exs.last().unwrap().span());
                        Some(Box::new(expr_stmt(HirExpr::Comma {
                            exprs: exs,
                            span: usp,
                        })))
                    }
                }
            });
        }
    }
    HirStmt::Loop {
        init,
        cond,
        update: upd,
        iter_var: iv,
        iter_expr: ie,
        body,
        is_do_while: is_do,
        span: sp,
    }
}

pub(super) fn try_stmt(cx: Ctx<'_>, n: N<'_, '_>) -> HirStmt {
    let (sp, c, mut resources, mut body, mut catches, mut fin, mut in_fin) = (
        cx.span(n),
        cx.dn(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        false,
    );
    for x in cx.flat(cx.ne(n), TRY_FLAT) {
        let (k, t, r) = (x.kind(), cx.trim(x), cx.role(x));
        match (k, t, r) {
            (_, s, _) if in_words("try : ( )", s) => {}
            (_, "finally", _) => in_fin = true,
            ("resource", _, _) => {
                let wk = cx.ne(x);
                if wk.iter().any(|y| {
                    cx.role(*y) == SyntaxRole::VarDeclarator || in_words(VAR_FLAT, y.kind())
                }) {
                    resources.extend(var_decl(c, x, &[], None));
                } else {
                    resources.extend(stmt(c, x));
                }
            }
            (_, _, SyntaxRole::Catch) => {
                let (mut vn, mut ty, mut cb, mut after_as) = (None, None, Vec::new(), false);
                for y in cx.ne(x) {
                    let (xk, xt, xr) = (y.kind(), cx.trim(y), cx.role(y));
                    match (xt, xr) {
                        (s, _) if in_words("catch except ( ) : ...", s) => {}
                        ("as", _) => after_as = true,
                        (_, SyntaxRole::Block) => cb = block(c, y),
                        _ if after_as => {
                            vn = Some(norm_id(cx.lang, xt));
                            after_as = false;
                        }
                        (_, SyntaxRole::Param) => {
                            if let Some(p) = param(c, y) {
                                (vn, ty) = (Some(p.name), p.ty);
                            }
                        }
                        (_, SyntaxRole::TypeNode) => ty = Some(xt.into()),
                        _ if matches!(xk, "catch_types" | "type")
                            || (cx.lang == "python" && ty.is_none()) =>
                        {
                            ty = Some(xt.into())
                        }
                        _ if in_words(ID_K, xk) || xt.starts_with('$') => {
                            vn = Some(norm_id(cx.lang, xt))
                        }
                        _ => {}
                    }
                }
                catches.push(HirCatch {
                    var_name: vn,
                    ty,
                    body: cb,
                    span: cx.span(x),
                });
            }
            (_, _, SyntaxRole::Finally) => fin.extend(c.child_stmts(x, "finally :")),
            _ if in_fin => {
                fin.extend(stmt(c, x));
                in_fin = false;
            }
            (_, _, SyntaxRole::Block) => body.extend(block(c, x)),
            ("else_clause", _, _) => body.extend(c.child_stmts(x, "else :")),
            _ if in_words(STMT_WRAP, k) || in_words(EXPR_STMT, k) => body.extend(stmt(c, x)),
            _ => {}
        }
    }
    HirStmt::Try {
        resources,
        body,
        catches,
        finally: fin,
        span: sp,
    }
}

pub(super) fn scoped_resource_stmt(cx: Ctx<'_>, n: N<'_, '_>) -> HirStmt {
    let (sp, c, mut resources, mut body) = (cx.span(n), cx.dn(), Vec::new(), Vec::new());
    let mut is_async = false;
    let mut kind = match n.kind() {
        "with_statement" => ResourceScopeKind::With,
        "using_statement" => ResourceScopeKind::Using,
        "lock_statement" | "synchronized_statement" => ResourceScopeKind::Lock,
        "fixed_statement" => ResourceScopeKind::Fixed,
        _ => ResourceScopeKind::Using,
    };
    if cx.d >= MAX_DEPTH {
        return HirStmt::ScopedResource {
            kind,
            resources,
            body,
            is_async,
            span: sp,
        };
    }
    let flat_kids = cx.flat(cx.ne(n), TRY_FLAT);
    let mut saw_resource_expr = false;
    for x in flat_kids {
        let (k, t, r) = (x.kind(), cx.trim(x), cx.role(x));
        match (k, t, r) {
            (_, "async" | "await", _) => is_async = true,
            (_, "with", _) => kind = ResourceScopeKind::With,
            (_, "using", _) => kind = ResourceScopeKind::Using,
            (_, "lock" | "synchronized", _) => kind = ResourceScopeKind::Lock,
            (_, "fixed", _) => kind = ResourceScopeKind::Fixed,
            (_, s, _) if in_words(": ( ) ; ,", s) => {}
            ("with_item" | "resource" | "using_resource" | "fixed_resource", _, _) => {
                saw_resource_expr = true;
                let wk = cx.ne(x);
                if let Some(i) = cx.pos(&wk, "as")
                    && i > 0
                    && let Some(&tg) = wk.get(i + 1)
                {
                    resources.push(var_stmt(
                        binding_target(cx, tg),
                        None,
                        Some(expr(c, wk[0])),
                        false,
                        cx.span(x),
                    ));
                } else if matches!(k, "using_resource" | "fixed_resource")
                    && wk.iter().any(|y| {
                        cx.role(*y) == SyntaxRole::VarDeclarator || in_words(VAR_FLAT, y.kind())
                    })
                {
                    resources.extend(var_decl(c, x, &[], None));
                } else {
                    resources.extend(stmt(c, x));
                }
            }
            (_, _, SyntaxRole::Block) => body.extend(block(c, x)),
            (_, _, SyntaxRole::ScopedResource) => body.push(scoped_resource_stmt(c, x)),
            _ if in_words(STMT_WRAP, k) => body.extend(stmt(c, x)),
            _ if !saw_resource_expr && body.is_empty() => {
                saw_resource_expr = true;
                resources.push(expr_stmt(expr(c, x)));
            }
            _ if in_words(EXPR_STMT, k) => body.extend(stmt(c, x)),
            _ => {}
        }
    }
    HirStmt::ScopedResource {
        kind,
        resources,
        body,
        is_async,
        span: sp,
    }
}
