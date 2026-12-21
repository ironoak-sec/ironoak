//! Expression, template literal, postfix, and shell lowering for the universal HIR frontend.

use crate::ir::{
    AssignOp, BinOp, HirArg, HirExpr, HirLiteral, HirStmt, HirTarget, HirTemplatePart,
    SizeOfOperand, Span,
};
use crate::roles::{SyntaxRole, in_words};
use crate::unescape::{parse_regex_literal, unescape_string};

use super::helpers::*;
use super::stmt::*;
use super::*;

// =============================================================================
// 4. Universal Expression Lowerer
// =============================================================================

pub(super) fn expr(cx: Ctx<'_>, raw: N<'_, '_>) -> HirExpr {
    if cx.d >= MAX_DEPTH {
        return raw_e(cx.trim(raw), cx.span(raw));
    }
    let n = cx.unwrap(raw);
    let (sp, k, t, c) = (cx.span(n), n.kind(), cx.trim(n), cx.dn());
    if t.is_empty() {
        return lit_e(HirLiteral::Null, sp);
    }
    if cx.lang == "bash" && in_words("word test_word word_parts word_part", k) {
        return shell_word(c, n);
    }
    match cx.role(n) {
        SyntaxRole::StrLit => {
            if cx.lang == "csharp"
                && (t.starts_with("$\"") || t.starts_with("$@\"") || t.starts_with("@$\""))
            {
                return csharp_interp(cx.lang, t, sp);
            }
            let s = unescape_string(cx.lang, t).unwrap_or_else(|| {
                if cx.lang == "bash" && k == "single_quoted_string" {
                    t.trim_matches('\'').into()
                } else {
                    t.into()
                }
            });
            lit_e(HirLiteral::Str(s), sp)
        }
        SyntaxRole::IntLit | SyntaxRole::FloatLit | SyntaxRole::BoolLit | SyntaxRole::NullLit => {
            parse_literal(cx.lang, t)
                .map(|v| lit_e(v, sp))
                .unwrap_or_else(|| raw_e(t, sp))
        }
        SyntaxRole::RegexLit => {
            let (pattern, flags) =
                parse_regex_literal(cx.lang, t).unwrap_or_else(|| (t.into(), String::new()));
            lit_e(HirLiteral::Regex { pattern, flags }, sp)
        }
        SyntaxRole::Ident => {
            if cx.lang == "bash"
                && in_words(
                    "variable_expansion parameter_expansion heredoc_parameter_expansion",
                    k,
                )
            {
                bash_var(cx, n)
            } else {
                id_e(norm_id(cx.lang, t), sp)
            }
        }
        SyntaxRole::Template => template(c, n),
        SyntaxRole::Postfix => postfix(c, n),
        SyntaxRole::NewExpr => new_expr(c, n),
        SyntaxRole::Closure => closure(c, n),
        SyntaxRole::List => list_expr(c, n),
        SyntaxRole::Map => map_expr(c, n),
        SyntaxRole::ShellCommand => {
            let ws = collect_matching(n, |x| x.kind() == "word");
            let Some(&w0) = ws.first() else {
                return lit_e(HirLiteral::Null, sp);
            };
            let args = ws[1..].iter().map(|x| pos_arg(shell_word(c, *x))).collect();
            call_e(id_e(cx.trim(w0), cx.span(w0)), args, false, false, sp)
        }
        SyntaxRole::ShellPipeline => shell_pipe(c, n),
        SyntaxRole::ShellTest => shell_test(c, n),
        SyntaxRole::Block => {
            let stmts = block(c, n);
            if stmts.len() == 1
                && let HirStmt::Expr { expr: e, .. } = &stmts[0]
            {
                return e.clone();
            }
            HirExpr::Closure {
                params: Vec::new(),
                body: stmts,
                is_async: k == "async_block_expression",
                span: sp,
            }
        }
        _ => compound_expr(c, n),
    }
}

pub(super) fn parse_dollar_interp(lang: &str, inner: &str, sp: Span) -> HirExpr {
    if !inner.contains('$') {
        return lit_e(HirLiteral::Str(inner.into()), sp);
    }
    let bytes = inner.as_bytes();
    let (mut parts, mut has_e, mut i, mut lit_start) = (Vec::new(), false, 0usize, 0usize);
    while i < bytes.len() {
        if bytes[i] == b'$' {
            let mut j = i + 1;
            let braced = j < bytes.len() && bytes[j] == b'{';
            if braced {
                j += 1;
            }
            let name_start = j;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            if j > name_start && (!braced || (j < bytes.len() && bytes[j] == b'}')) {
                if i > lit_start {
                    push_lit(&mut parts, inner[lit_start..i].into());
                }
                let raw_name = &inner[name_start..j];
                parts.push(HirTemplatePart::Expr(id_e(
                    norm_id(lang, &format!("${raw_name}")),
                    sp,
                )));
                has_e = true;
                i = if braced { j + 1 } else { j };
                lit_start = i;
                continue;
            }
        }
        i += 1;
    }
    if lit_start < inner.len() {
        push_lit(&mut parts, inner[lit_start..].into());
    }
    finish_tpl(parts, has_e, sp)
}

pub(super) fn inc_dec(target: HirExpr, op: &str, sp: Span) -> HirExpr {
    let a = if op == "++" {
        AssignOp::AddAssign
    } else {
        AssignOp::SubAssign
    };
    assign_e(expr_to_target(target), a, lit_e(HirLiteral::Int(1), sp), sp)
}

pub(super) fn compound_expr(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, text, ks, c) = (cx.span(n), cx.trim(n), cx.ne(n), cx.dn());
    if cx.lang == "bash" && n.kind() == "assignment" {
        let open = ks.first().map(|x| cx.trim(*x)).unwrap_or("");
        let (op, var) = open
            .strip_suffix("+=")
            .map_or((AssignOp::Assign, open.trim_end_matches('=')), |v| {
                (AssignOp::AddAssign, v)
            });
        let val = ks
            .get(1)
            .map(|x| shell_word(c, *x))
            .unwrap_or_else(|| lit_e(HirLiteral::Str(String::new()), sp));
        return assign_e(HirTarget::Ident(var.trim().into()), op, val, sp);
    }
    if n.kind() == "include_expression" && ks.len() >= 2 {
        let kw = cx.trim(ks[0]).to_ascii_lowercase();
        return call_e(
            id_e(kw, cx.span(ks[0])),
            vec![pos_arg(expr(c, ks[1]))],
            false,
            false,
            sp,
        );
    }
    if n.kind() == "shell_command_expression" {
        let inner = text
            .strip_prefix('`')
            .and_then(|s| s.strip_suffix('`'))
            .unwrap_or(text);
        let arg = parse_dollar_interp(cx.lang, inner, sp);
        return call_e(id_e("shell_exec", sp), vec![pos_arg(arg)], false, false, sp);
    }
    if ks.is_empty() {
        return lit_or_id(cx.lang, text, sp);
    }
    let (k0, kl) = (cx.trim(ks[0]), cx.trim(*ks.last().unwrap()));
    if ks.len() == 2 && k0 == "$" {
        return id_e(norm_id(cx.lang, &format!("${}", cx.trim(ks[1]))), sp);
    }
    if matches!(
        n.kind(),
        "comma_expression" | "expression_sequence" | "statement_expression_sequence"
    ) {
        let exprs: Vec<HirExpr> = cx
            .flat(
                ks,
                "comma_expression expression_sequence statement_expression_sequence",
            )
            .into_iter()
            .filter(|x| cx.trim(*x) != ",")
            .map(|x| expr(c, x))
            .collect();
        return match exprs.len() {
            0 => lit_e(HirLiteral::Null, sp),
            1 => exprs.into_iter().next().unwrap(),
            _ => HirExpr::Comma { exprs, span: sp },
        };
    }
    if n.kind() == "full_range_expression" || text == ".." {
        return HirExpr::Range {
            start: None,
            end: None,
            inclusive: false,
            span: sp,
        };
    }
    if let Some(rp) = ks.iter().position(|x| matches!(cx.trim(*x), ".." | "..=")) {
        let inclusive = cx.trim(ks[rp]) == "..=";
        let start = (rp > 0).then(|| Box::new(expr(c, ks[rp - 1])));
        let end = ks.get(rp + 1).map(|x| Box::new(expr(c, *x)));
        return HirExpr::Range {
            start,
            end,
            inclusive,
            span: sp,
        };
    }
    if n.kind() == "sizeof_expression"
        || matches!(
            k0,
            "sizeof" | "alignof" | "_Alignof" | "__alignof" | "__alignof__"
        )
    {
        let is_alignof = matches!(k0, "alignof" | "_Alignof" | "__alignof" | "__alignof__");
        let inner: Vec<_> = ks[1..]
            .iter()
            .copied()
            .filter(|x| !in_words("( )", cx.trim(*x)))
            .collect();
        let has_type_node = inner.iter().any(|x| {
            cx.role(*x) == SyntaxRole::TypeNode
                || matches!(
                    x.kind(),
                    "type_name"
                        | "pointer_indirection"
                        | "pointer_qualifier_list"
                        | "struct_specifier"
                        | "union_specifier"
                        | "enum_specifier"
                )
        });
        let joined = inner
            .iter()
            .map(|x| cx.trim(*x))
            .collect::<Vec<_>>()
            .join(" ");
        let operand = if has_type_node
            || inner.len() > 1
            || crate::types::classify_type(cx.lang, &joined) != crate::types::HirTypeKind::Named
        {
            SizeOfOperand::Type(joined)
        } else if let Some(&only) = inner.first() {
            SizeOfOperand::Expr(Box::new(expr(c, only)))
        } else {
            SizeOfOperand::Type(String::new())
        };
        return HirExpr::SizeOf {
            operand,
            is_alignof,
            span: sp,
        };
    }
    if n.kind() == "delete_expression" || k0 == "delete" {
        let is_array = ks.iter().any(|x| cx.trim(*x) == "[");
        let target = ks[1..]
            .iter()
            .copied()
            .find(|x| !in_words("delete :: [ ] ( )", cx.trim(*x)))
            .map(|x| expr(c, x))
            .unwrap_or_else(|| lit_e(HirLiteral::Null, sp));
        return HirExpr::Delete {
            expr: Box::new(target),
            is_array,
            span: sp,
        };
    }
    if cx.lang == "rust" && ks.len() >= 3 && cx.trim(ks[1]) == "!" {
        let mut callee = expr(c, ks[0]);
        match &mut callee {
            HirExpr::Ident { name, .. } => name.push('!'),
            HirExpr::Field { field, .. } => field.push('!'),
            _ => {}
        }
        return call_e(callee, rust_macro_args(c, ks[2]), false, false, sp);
    }
    if in_words("static_cast dynamic_cast reinterpret_cast const_cast", k0) && ks.len() >= 5 {
        let ty = ks
            .iter()
            .find(|x| cx.role(**x) == SyntaxRole::TypeNode)
            .map(|x| cx.trim(*x).into())
            .unwrap_or_default();
        let inn = ks
            .iter()
            .rposition(|x| cx.trim(*x) == "(")
            .and_then(|i| ks.get(i + 1))
            .map(|x| expr(c, *x))
            .unwrap_or_else(|| raw_e(text, sp));
        return cast_e(inn, ty, sp);
    }
    if ks.len() == 4 {
        match (cx.trim(ks[1]), cx.trim(ks[2])) {
            ("not", "in") => return bin_e(BinOp::NotIn, expr(c, ks[0]), expr(c, ks[3]), sp),
            ("is", "not") => return bin_e(BinOp::IsNot, expr(c, ks[0]), expr(c, ks[3]), sp),
            _ => {}
        }
    }
    if ks.len() >= 5
        && let (Some(q), Some(col)) = (cx.pos(&ks, "?"), cx.pos(&ks, ":"))
        && q > 0
        && col > q + 1
        && col + 1 < ks.len()
    {
        return tern_e(expr(c, ks[0]), expr(c, ks[q + 1]), expr(c, ks[col + 1]), sp);
    }
    if let (Some(ip), Some(ep)) = (cx.pos(&ks, "if"), cx.pos(&ks, "else"))
        && ip > 0
        && ep > ip + 1
        && ep + 1 < ks.len()
    {
        return tern_e(expr(c, ks[ip + 1]), expr(c, ks[0]), expr(c, ks[ep + 1]), sp);
    }
    if let Some(i) = cx.pos_w(&ks, "as satisfies")
        && i > 0
        && i + 1 < ks.len()
    {
        return cast_e(expr(c, ks[0]), cx.trim(ks[i + 1]).into(), sp);
    }
    match (k0, kl) {
        ("[", "]") => return list_expr(c, n),
        ("{", "}") => {
            return if has_direct_map_entry(cx, n) {
                map_expr(c, n)
            } else {
                list_expr(c, n)
            };
        }
        ("(", ")") => {
            return match ks.len() {
                2 => HirExpr::List {
                    elements: Vec::new(),
                    span: sp,
                },
                3 => expr(c, ks[1]),
                _ => list_expr(c, n),
            };
        }
        ("list", _) if ks.len() >= 3 => {
            let elements =
                collect_matching(n, |x| matches!(x.kind(), "variable_name" | "identifier"))
                    .into_iter()
                    .filter(|x| cx.trim(*x) != "list")
                    .map(|x| id_e(norm_id(cx.lang, cx.trim(x)), cx.span(x)))
                    .collect();
            return HirExpr::List { elements, span: sp };
        }
        ("await", _) if ks.len() >= 2 => {
            return HirExpr::Await {
                expr: Box::new(expr(c, ks[1])),
                span: sp,
            };
        }
        ("new", _) => return new_expr(c, n),
        _ => {}
    }
    if ks.len() >= 4
        && k0 == "("
        && let Some(rp) = cx.pos(&ks, ")")
        && rp > 1
        && rp + 1 < ks.len()
    {
        let ty = ks[1..rp]
            .iter()
            .map(|x| cx.trim(*x))
            .collect::<Vec<_>>()
            .join(" ");
        return cast_e(expr(c, ks[rp + 1]), ty, sp);
    }
    if ks.len() >= 2 {
        let last = *ks.last().unwrap();
        if ks.len() == 2 && matches!(kl, "++" | "--") {
            return inc_dec(expr(c, ks[0]), kl, sp);
        }
        if ks.len() == 2 || cx.role(n) == SyntaxRole::Unary {
            if let Some(u) = parse_unary_op(k0) {
                return un_e(u, expr(c, last), sp);
            }
            match k0 {
                "&" => {
                    return HirExpr::AddressOf {
                        expr: Box::new(expr(c, last)),
                        span: sp,
                    };
                }
                "*" => {
                    return HirExpr::Deref {
                        expr: Box::new(expr(c, last)),
                        span: sp,
                    };
                }
                "await" | "co_await" => {
                    return HirExpr::Await {
                        expr: Box::new(expr(c, last)),
                        span: sp,
                    };
                }
                "yield" | "clone" => return expr(c, last),
                "@" if cx.is_php() => return expr(c, last),
                "typeof" => {
                    return call_e(
                        id_e("typeof", sp),
                        vec![pos_arg(expr(c, last))],
                        false,
                        false,
                        sp,
                    );
                }
                "++" | "--" => return inc_dec(expr(c, last), k0, sp),
                _ => {}
            }
        }
    }
    if let Some(i) = ks
        .iter()
        .position(|x| parse_assign_op(cx.trim(*x)).is_some())
        && i > 0
        && i + 1 < ks.len()
    {
        return assign_e(
            expr_to_target(expr(c, ks[i - 1])),
            parse_assign_op(cx.trim(ks[i])).unwrap(),
            expr(c, ks[i + 1]),
            sp,
        );
    }
    if ks.len() >= 3 {
        let bop = |s: &str| {
            if cx.is_php() && s.trim() == "." {
                Some(BinOp::Concat)
            } else {
                parse_bin_op(s)
            }
        };
        if let Some(mut op) = bop(cx.trim(ks[1])) {
            let (mut acc, mut i) = (expr(c, ks[0]), 1);
            while i + 1 < ks.len() {
                acc = bin_e(op, acc, expr(c, ks[i + 1]), sp);
                i += 2;
                if i + 1 < ks.len() {
                    let Some(next_op) = bop(cx.trim(ks[i])) else {
                        break;
                    };
                    op = next_op;
                }
            }
            return acc;
        }
    }
    let live: Vec<_> = ks
        .into_iter()
        .filter(|x| !in_words("( ) ; ,", cx.trim(*x)))
        .collect();
    if live.len() == 1 {
        expr(c, live[0])
    } else {
        lit_or_id(cx.lang, text, sp)
    }
}

pub(super) fn csharp_interp(lang: &str, text: &str, sp: Span) -> HirExpr {
    let inn = text
        .trim_start_matches("$@")
        .trim_start_matches("@$")
        .trim_start_matches('$')
        .trim_matches('"');
    let (mut parts, mut buf, mut chars, mut has_e) =
        (Vec::new(), String::new(), inn.chars().peekable(), false);
    while let Some(ch) = chars.next() {
        if ch == '{' && chars.peek() != Some(&'{') {
            if !buf.is_empty() {
                parts.push(HirTemplatePart::Literal(std::mem::take(&mut buf)));
            }
            let (mut ex, mut dp) = (String::new(), 1usize);
            for ec in chars.by_ref() {
                if ec == '{' {
                    dp = dp.saturating_add(1);
                } else if ec == '}' {
                    dp -= 1;
                    if dp == 0 {
                        break;
                    }
                }
                ex.push(ec);
            }
            let es = ex.split(':').next().unwrap_or(&ex).trim();
            if !es.is_empty() {
                has_e = true;
                parts.push(HirTemplatePart::Expr(parse_mini_expr(lang, es, sp)));
            }
        } else if matches!((ch, chars.peek()), ('{', Some('{')) | ('}', Some('}'))) {
            chars.next();
            buf.push(ch);
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        parts.push(HirTemplatePart::Literal(buf));
    }
    finish_tpl(parts, has_e, sp)
}

pub(super) fn template(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, k, c) = (cx.span(n), n.kind(), cx.dn());
    if cx.d >= MAX_DEPTH {
        return raw_e(cx.trim(n), sp);
    }
    if matches!(
        k,
        "adjacent_text_strings" | "adjacent_bytes_strings" | "concatenated_string"
    ) {
        let (mut parts, mut has_e) = (Vec::new(), false);
        for x in cx.ne(n) {
            append_tpl(expr(c, x), &mut parts, &mut has_e);
        }
        return finish_tpl(parts, has_e, sp);
    }
    if matches!(k, "command_substitution" | "heredoc_command_substitution") {
        return block(c, n)
            .into_iter()
            .find_map(|s| match s {
                HirStmt::Expr { expr: e, .. } => Some(e),
                _ => None,
            })
            .unwrap_or_else(|| lit_e(HirLiteral::Str(String::new()), sp));
    }
    if cx.is_php() {
        return php_tpl(c, n);
    }
    if cx.lang == "bash" && k == "double_quoted_string" {
        return bash_dq(c, n);
    }
    let (mut parts, mut has_e, mut st) = (Vec::new(), false, rev(cx.kids(n)));
    while let Some(x) = st.pop() {
        match x.kind() {
            "formatted_string_parts" | "formatted_string_part" | "template_parts" => {
                st.extend(rev(cx.kids(x)))
            }
            "formatted_field" | "template_substitution" => {
                if let Some(inn) = cx.first_not(x, "{ } ${ ! :") {
                    let inn = if inn.kind() == "formatted_field_expression" {
                        cx.ne(inn).into_iter().next().unwrap_or(inn)
                    } else {
                        inn
                    };
                    has_e = true;
                    parts.push(HirTemplatePart::Expr(expr(c, inn)));
                }
            }
            tk if in_words(TPL_TEXT_K, tk) && !cx.text(x).is_empty() => {
                push_lit(&mut parts, cx.text(x).into())
            }
            _ => {}
        }
    }
    finish_tpl(parts, has_e, sp)
}

pub(super) fn php_tpl(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, c) = (cx.span(n), cx.dn());
    if n.kind() == "nowdoc" {
        return lit_e(
            HirLiteral::Str(
                cx.child(n, "nowdoc_body")
                    .map(|b| cx.text(b).into())
                    .unwrap_or_default(),
            ),
            sp,
        );
    }
    let (mut leaves, mut st) = (Vec::new(), rev(cx.kids(n)));
    while let Some(x) = st.pop() {
        if in_words(
            "double_string_body double_string_part heredoc_body heredoc_part",
            x.kind(),
        ) {
            st.extend(rev(cx.kids(x)));
        } else if !in_words(PHP_TPL_SKIP, x.kind()) {
            leaves.push(x);
        }
    }
    let (mut parts, mut has_e, mut i) = (Vec::new(), false, 0);
    while i < leaves.len() {
        let cur = leaves[i];
        match cur.kind() {
            "double_string_dollar" => {
                if let Some(&nxt) = leaves.get(i + 1)
                    && nxt.kind() == "double_string_text"
                {
                    let nt = cx.text(nxt);
                    let len = nt
                        .bytes()
                        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                        .count();
                    if len > 0
                        && (nt.as_bytes()[0].is_ascii_alphabetic() || nt.as_bytes()[0] == b'_')
                    {
                        has_e = true;
                        let id = norm_id(cx.lang, &format!("${}", &nt[..len]));
                        parts.push(HirTemplatePart::Expr(id_e(
                            id,
                            cx.span(cur).merge(cx.span(nxt)),
                        )));
                        if len < nt.len() {
                            push_lit(&mut parts, nt[len..].into());
                        }
                        i += 2;
                        continue;
                    }
                }
                push_lit(&mut parts, "$".into());
            }
            "heredoc_simple_variable" => {
                has_e = true;
                parts.push(HirTemplatePart::Expr(id_e(
                    norm_id(cx.lang, cx.trim(cur)),
                    cx.span(cur),
                )));
            }
            "heredoc_postfix_expression" | "heredoc_interpolation" => {
                has_e = true;
                parts.push(HirTemplatePart::Expr(expr(c, cur)));
            }
            "double_string_text" | "heredoc_text" | "nowdoc_newline"
                if !cx.text(cur).is_empty() =>
            {
                push_lit(&mut parts, cx.text(cur).into())
            }
            _ => {}
        }
        i += 1;
    }
    if !has_e && let Some(u) = unescape_string(cx.lang, cx.trim(n)) {
        return lit_e(HirLiteral::Str(u), sp);
    }
    finish_tpl(parts, has_e, sp)
}

pub(super) fn postfix(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, ks, c) = (cx.span(n), cx.ne(n), cx.dn());
    if ks.is_empty() {
        return lit_e(HirLiteral::Null, sp);
    }
    if cx.is_php() && cx.trim(ks[0]) == "\\" && ks.len() >= 2 {
        let mut acc = id_e(norm_id(cx.lang, cx.trim(ks[1])), cx.span(ks[1]));
        for &x in &ks[2..] {
            if !matches!(cx.trim(x), "\\" | "") {
                acc = fld_e(acc, cx.trim(x).into(), false, sp);
            }
        }
        return acc;
    }
    let (mut acc, mut i, mut opt) = (expr(c, ks[0]), 1, false);
    while i < ks.len() {
        let (cur, ck, ct, cr) = (ks[i], ks[i].kind(), cx.trim(ks[i]), cx.role(ks[i]));
        match (ck, ct, cr) {
            (_, "?", _) if i + 1 < ks.len() => {
                opt = true;
                i += 1;
            }
            (_, "?." | "?->", _) => {
                opt = true;
                if let Some(&r) = ks.get(i + 1)
                    && !matches!(cx.trim(r), "[" | "(")
                    && cx.role(r) != SyntaxRole::ArgList
                {
                    acc = fld_e(acc, cx.trim(r).into(), true, sp);
                    opt = false;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            (_, "." | "->" | "::" | "\\", _) => {
                if let Some(&r) = ks.get(i + 1) {
                    if r.kind() == "type_arguments" {
                        let ta = cx.trim(r);
                        if !ta.is_empty() {
                            match &mut acc {
                                HirExpr::Field { field, .. } => {
                                    field.push_str("::");
                                    field.push_str(ta);
                                }
                                HirExpr::Ident { name, .. } => {
                                    name.push_str("::");
                                    name.push_str(ta);
                                }
                                _ => {}
                            }
                        }
                        i += 2;
                    } else if cx.trim(r) == "(" && i + 3 < ks.len() && cx.trim(ks[i + 3]) == ")" {
                        acc = cast_e(acc, cx.trim(ks[i + 2]).into(), sp);
                        opt = false;
                        i += 4;
                    } else if cx.lang == "rust" && ct == "." && cx.trim(r) == "await" {
                        acc = HirExpr::Await {
                            expr: Box::new(acc),
                            span: sp,
                        };
                        opt = false;
                        i += 2;
                    } else {
                        acc = fld_e(acc, cx.trim(r).trim_start_matches('$').into(), opt, sp);
                        opt = false;
                        i += 2;
                    }
                } else {
                    i += 1;
                }
            }
            ("nullsafe_member_access", _, _) => {
                let f = cx
                    .first_not(cur, "?->")
                    .map(|x| cx.trim(x).into())
                    .unwrap_or_default();
                acc = fld_e(acc, f, true, sp);
                i += 1;
            }
            (_, _, SyntaxRole::ArgList) => {
                acc = call_e(acc, args_list(c, cur), false, opt, sp);
                opt = false;
                i += 1;
            }
            (_, "(", _) => {
                let (a, nxt) = paren_args(c, &ks, i);
                acc = call_e(acc, a, false, opt, sp);
                opt = false;
                i = nxt;
            }
            (_, "[", _) => {
                let cl = match_delim(cx, &ks, i, "[", "]");
                let inner = if cl > i + 1 { &ks[i + 1..cl] } else { &[] };
                let slice_tokens: Option<Vec<N<'_, '_>>> =
                    if inner.iter().any(|x| cx.trim(*x) == ":") {
                        Some(inner.to_vec())
                    } else if inner.len() == 1 {
                        let u = cx.unwrap(inner[0]);
                        (u.kind() == "slice_expression").then(|| cx.ne(u))
                    } else {
                        None
                    };
                if let Some(stoks) = slice_tokens {
                    let mut segs: Vec<Vec<N<'_, '_>>> = vec![Vec::new()];
                    for tok in stoks {
                        if cx.trim(tok) == ":" {
                            segs.push(Vec::new());
                        } else {
                            segs.last_mut().unwrap().push(tok);
                        }
                    }
                    let lower_seg = |seg: Option<&Vec<N<'_, '_>>>| -> Option<Box<HirExpr>> {
                        seg.and_then(|v| v.first()).map(|&n| Box::new(expr(c, n)))
                    };
                    acc = HirExpr::Slice {
                        base: Box::new(acc),
                        start: lower_seg(segs.first()),
                        end: lower_seg(segs.get(1)),
                        step: lower_seg(segs.get(2)),
                        span: sp,
                    };
                } else {
                    let ix = if let Some(&first) = inner.first() {
                        expr(c, first)
                    } else {
                        lit_e(HirLiteral::Null, sp)
                    };
                    acc = idx_e(acc, ix, opt, sp);
                }
                opt = false;
                i = cl + 1;
            }
            (_, _, SyntaxRole::Template) => {
                acc = call_e(acc, vec![pos_arg(template(c, cur))], false, opt, sp);
                opt = false;
                i += 1;
            }
            (_, "++" | "--", _) => {
                acc = inc_dec(acc, ct, sp);
                i += 1;
            }
            ("qualified_tail", _, _) => {
                if let Some(id) = cx.first_not(cur, ".") {
                    acc = fld_e(acc, cx.trim(id).into(), opt, sp);
                    opt = false;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    acc
}

pub(super) fn match_delim(cx: Ctx<'_>, ks: &[N<'_, '_>], st: usize, op: &str, cl: &str) -> usize {
    let mut dp = 0usize;
    for (j, &c) in ks.iter().enumerate().skip(st) {
        if cx.trim(c) == op {
            dp += 1;
        } else if cx.trim(c) == cl {
            dp = dp.saturating_sub(1);
            if dp == 0 {
                return j;
            }
        }
    }
    ks.len().saturating_sub(1)
}

pub(super) fn paren_args(cx: Ctx<'_>, ks: &[N<'_, '_>], i: usize) -> (Vec<HirArg>, usize) {
    let cl = match_delim(cx, ks, i, "(", ")");
    let mut out = Vec::new();
    for &x in &ks[i + 1..cl] {
        if cx.role(x) == SyntaxRole::ArgList {
            out.extend(args_list(cx, x));
        } else if cx.trim(x) != "," {
            out.push(arg(cx, x));
        }
    }
    (out, cl + 1)
}

pub(super) fn args_list(cx: Ctx<'_>, n: N<'_, '_>) -> Vec<HirArg> {
    let (mut out, c) = (Vec::new(), cx.dn());
    for x in cx.flat(cx.ne(n), ARG_FLAT) {
        if !in_words("( ) ,", cx.trim(x)) {
            out.push(arg(c, x));
        }
    }
    out
}

pub(super) fn arg(cx: Ctx<'_>, n: N<'_, '_>) -> HirArg {
    let (ks, c) = (cx.ne(n), cx.dn());
    if (ks.len() >= 2 && matches!(cx.trim(ks[0]), "*" | "**" | "..."))
        || matches!(n.kind(), "spread_element" | "starred_expression")
    {
        let inn = cx.first_not(n, "* ** ...").unwrap_or(n);
        return HirArg {
            name: None,
            value: expr(c, inn),
            is_spread: true,
        };
    }
    if ks.len() == 3 && matches!(cx.trim(ks[1]), "=" | ":") && is_ident_text(cx.trim(ks[0])) {
        return HirArg {
            name: Some(cx.trim(ks[0]).into()),
            value: expr(c, ks[2]),
            is_spread: false,
        };
    }
    pos_arg(expr(c, n))
}

pub(super) fn rust_macro_args(cx: Ctx<'_>, grp: N<'_, '_>) -> Vec<HirArg> {
    let (mut args, mut ch, c) = (Vec::new(), Vec::new(), cx.dn());
    let flush = |ch: &mut Vec<N<'_, '_>>, args: &mut Vec<HirArg>| {
        if ch.len() == 1 {
            args.push(pos_arg(expr(c, ch[0])));
        } else if !ch.is_empty() {
            let sp = cx.span(ch[0]).merge(cx.span(*ch.last().unwrap()));
            let raw = cx
                .src
                .get(sp.start as usize..sp.end as usize)
                .unwrap_or("")
                .trim();
            args.push(pos_arg(parse_mini_expr(cx.lang, raw, sp)));
        }
        ch.clear();
    };
    for t in collect_matching(grp, |x| x.kind() == "macro_token_tree") {
        if cx.trim(t) == "," {
            flush(&mut ch, &mut args);
        } else {
            ch.push(t);
        }
    }
    flush(&mut ch, &mut args);
    args
}

pub(super) fn new_expr(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, ks, c, mut callee, mut args, mut i) =
        (cx.span(n), cx.ne(n), cx.dn(), None, Vec::new(), 0);
    while i < ks.len() {
        let (x, ct, cr) = (ks[i], cx.trim(ks[i]), cx.role(ks[i]));
        match (ct, cr) {
            ("new" | "new_expression_prefix", _) => i += 1,
            (_, SyntaxRole::ArgList) => {
                args.extend(args_list(c, x));
                i += 1;
            }
            ("(", _) => {
                let (a, nxt) = paren_args(c, &ks, i);
                args.extend(a);
                i = nxt;
            }
            _ if callee.is_none()
                && !in_words("{ } [ ]", ct)
                && !in_words(
                    "opt_anon_body struct_expression_fields literal_value",
                    x.kind(),
                ) =>
            {
                callee = Some(if cr == SyntaxRole::TypeNode || x.kind() == "new_type_id" {
                    parse_mini_expr(
                        cx.lang,
                        ct.split('<').next().unwrap_or(ct).trim(),
                        cx.span(x),
                    )
                } else {
                    expr(c, x)
                });
                i += 1;
            }
            _ => {
                if in_words(NEW_INIT_K, x.kind()) {
                    args.push(pos_arg(if has_direct_map_entry(cx, x) {
                        map_expr(c, x)
                    } else {
                        list_expr(c, x)
                    }));
                }
                i += 1;
            }
        }
    }
    call_e(
        callee.unwrap_or_else(|| id_e("Object", sp)),
        args,
        true,
        false,
        sp,
    )
}

pub(super) fn closure(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, c, mut params, mut body) = (cx.span(n), cx.dn(), Vec::new(), Vec::new());
    let (mut is_async, mut after, mut pipes) = (false, false, false);
    for x in cx.ne(n) {
        let (ck, ct, cr) = (x.kind(), cx.trim(x), cx.role(x));
        match (ct, cr) {
            ("async", _) => is_async = true,
            (s, _) if in_words("lambda fn function func move", s) => {}
            ("|", _) if cx.lang == "rust" => {
                pipes = !pipes;
                after |= !pipes;
            }
            ("||", _) if cx.lang == "rust" => after = true,
            ("=>" | "->", _) => after = true,
            (":", _) if cx.lang == "python" => after = true,
            (_, SyntaxRole::ParamList) if !after => params.extend(params_list(c, x)),
            _ if !after && ck == "closure_parameters" => params.extend(params_list(c, x)),
            _ if !after
                && (cr == SyntaxRole::Param || in_words(ID_K, ck) || in_words(BIND_K, ck)) =>
            {
                params.extend(param(c, x))
            }
            (_, SyntaxRole::Block) if !after => body = block(c, x),
            _ if after => {
                let inn = if matches!(ck, "arrow_body" | "lambda_body") {
                    cx.ne(x).into_iter().next().unwrap_or(x)
                } else {
                    x
                };
                if cx.role(inn) == SyntaxRole::Block {
                    body = block(c, inn);
                } else {
                    body.push(HirStmt::Return {
                        value: Some(expr(c, inn)),
                        span: cx.span(inn),
                    });
                }
                break;
            }
            _ => {}
        }
    }
    HirExpr::Closure {
        params,
        body,
        is_async,
        span: sp,
    }
}

pub(super) fn has_direct_map_entry(cx: Ctx<'_>, n: N<'_, '_>) -> bool {
    cx.flat(cx.ne(n), MAP_FLAT)
        .into_iter()
        .any(|x| in_words(MAP_ENTRY_K, x.kind()) || matches!(cx.trim(x), ":" | "=>"))
}

pub(super) fn list_expr(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let c = cx.dn();
    let flat = cx.flat(cx.ne(n), LIST_FLAT);
    if n.kind() == "array_literal" && flat.iter().any(|x| cx.trim(*x) == "=>") {
        return map_expr(c, n);
    }
    let mut elements = Vec::new();
    for x in flat {
        if in_words("[ ] ( ) { } , array", cx.trim(x)) {
            continue;
        }
        if in_words(COMP_K, x.kind()) {
            if let Some(it) = find_first(x, |y| y.kind() == "comprehension_iterable") {
                elements.push(expr(c, it));
            }
        } else {
            elements.push(expr(c, x));
        }
    }
    HirExpr::List {
        elements,
        span: cx.span(n),
    }
}

pub(super) fn map_expr(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (mut entries, c) = (Vec::new(), cx.dn());
    for x in cx.flat(cx.ne(n), MAP_FLAT) {
        let (ck, ct) = (x.kind(), cx.trim(x));
        if in_words("{ } [ ] , array ( )", ct) {
            continue;
        }
        if in_words(MAP_ENTRY_K, ck) {
            let pk = cx.ne(x);
            if let Some(s) = cx.pos_w(&pk, ": =>")
                && s > 0
                && s + 1 < pk.len()
            {
                entries.push((Some(expr(c, pk[0])), expr(c, pk[s + 1])));
            } else if let Some(&o) = pk.first() {
                entries.push((
                    Some(lit_e(HirLiteral::Str(cx.trim(o).into()), cx.span(o))),
                    expr(c, o),
                ));
            }
        } else if ck == "shorthand_property" {
            let k = norm_id(cx.lang, ct);
            entries.push((
                Some(lit_e(HirLiteral::Str(k.clone()), cx.span(x))),
                id_e(k, cx.span(x)),
            ));
        } else if ck == "spread_property" || ct.starts_with("...") {
            entries.push((None, expr(c, cx.first_not(x, "...").unwrap_or(x))));
        } else {
            entries.push((None, expr(c, x)));
        }
    }
    HirExpr::Map {
        entries,
        span: cx.span(n),
    }
}

// =============================================================================
// 5. Compact Bash Shell Lowerer
// =============================================================================

pub(super) fn shell_source(cx: Ctx<'_>, n: N<'_, '_>, out: &mut Vec<HirImport>) -> bool {
    let ws = collect_matching(n, |x| x.kind() == "word");
    if ws.len() >= 2 && matches!(cx.trim(ws[0]), "source" | ".") {
        let module = cx
            .trim(ws[1])
            .trim_matches(|c| matches!(c, '"' | '\''))
            .into();
        out.push(HirImport {
            module,
            names: Vec::new(),
            span: cx.span(n),
        });
        return true;
    }
    false
}

pub(super) fn shell_cmd(cx: Ctx<'_>, n: N<'_, '_>) -> Vec<HirStmt> {
    let (mut assigns, mut ws, c) = (Vec::new(), Vec::new(), cx.dn());
    for x in cx.flat(cx.ne(n), SHELL_CMD_FLAT) {
        if x.kind() == "assignment" {
            assigns.push(x);
        } else if x.kind() == "word" {
            ws.push(x);
        }
    }
    let is_decl = ws
        .first()
        .is_some_and(|w| in_words("local export declare typeset readonly", cx.trim(*w)));
    let is_ro = ws.first().is_some_and(|w| cx.trim(*w) == "readonly");
    let mut out = Vec::new();
    for a in assigns {
        let ae = compound_expr(c, a);
        if is_decl
            && let HirExpr::AssignExpr {
                target,
                value,
                span,
                ..
            } = ae
        {
            out.push(var_stmt(target, None, Some(*value), is_ro, span));
        } else {
            out.push(assign_or_expr(ae));
        }
    }
    if is_decl || ws.is_empty() {
        return out;
    }
    if cx.trim(ws[0]) == "return" {
        out.push(HirStmt::Return {
            value: ws.get(1).map(|w| shell_word(c, *w)),
            span: cx.span(n),
        });
    } else {
        let args = ws[1..].iter().map(|w| pos_arg(shell_word(c, *w))).collect();
        out.push(expr_stmt(call_e(
            id_e(cx.trim(ws[0]), cx.span(ws[0])),
            args,
            false,
            false,
            cx.span(n),
        )));
    }
    out
}

pub(super) fn has_direct_pipe(cx: Ctx<'_>, n: N<'_, '_>) -> bool {
    let mut st = vec![n];
    while let Some(c) = st.pop() {
        if matches!(c.kind(), "pipeline" | "pipeline_stages") {
            for s in c.children() {
                if cx.trim(s) == "|" && s.children().next().is_none() {
                    return true;
                }
                if s.kind() == "pipeline_stages" {
                    st.push(s);
                }
            }
        }
    }
    false
}

pub(super) fn shell_pipe(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, c) = (cx.span(n), cx.dn());
    let mut it = collect_matching(n, |x| {
        matches!(
            x.kind(),
            "simple_command" | "extended_test" | "compound_command"
        )
    })
    .into_iter()
    .map(|s| expr(c, s));
    let Some(mut acc) = it.next() else {
        return lit_e(HirLiteral::Null, sp);
    };
    for s in it {
        acc = bin_e(BinOp::Pipeline, acc, s, sp);
    }
    acc
}

pub(super) fn shell_test(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, c) = (cx.span(n), cx.dn());
    if n.kind() == "extended_test"
        && let Some(e) = cx.child(n, "test_expression")
    {
        return expr(c, e);
    }
    let ks = cx.ne(n);
    if ks.len() == 3 {
        let op = match cx.trim(ks[1]) {
            "=" | "-eq" => Some(BinOp::Eq),
            "-ne" => Some(BinOp::Ne),
            "-lt" => Some(BinOp::Lt),
            "-le" => Some(BinOp::Le),
            "-gt" => Some(BinOp::Gt),
            "-ge" => Some(BinOp::Ge),
            s => parse_bin_op(s),
        };
        if let Some(op) = op {
            return bin_e(op, expr(c, ks[0]), expr(c, ks[2]), sp);
        }
    }
    if ks.len() == 2 {
        return call_e(
            id_e(cx.trim(ks[0]), cx.span(ks[0])),
            vec![pos_arg(expr(c, ks[1]))],
            false,
            false,
            sp,
        );
    }
    ks.first()
        .map(|&f| expr(c, f))
        .unwrap_or_else(|| lit_e(HirLiteral::Bool(true), sp))
}

pub(super) fn shell_word(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, c) = (cx.span(n), cx.dn());
    if cx.d >= MAX_DEPTH {
        return lit_e(HirLiteral::Str(cx.trim(n).into()), sp);
    }
    let pcs = cx.flat(vec![n], SHELL_WORD_FLAT);
    if pcs.len() == 1 {
        let p = pcs[0];
        return match p.kind() {
            "double_quoted_string" => bash_dq(c, p),
            "single_quoted_string" => {
                lit_e(HirLiteral::Str(cx.trim(p).trim_matches('\'').into()), sp)
            }
            "variable_expansion" | "parameter_expansion" => bash_var(cx, p),
            "command_substitution" => template(c, p),
            _ => lit_e(HirLiteral::Str(cx.trim(p).into()), sp),
        };
    }
    if pcs.is_empty() {
        return lit_e(HirLiteral::Str(cx.trim(n).into()), sp);
    }
    let (mut parts, mut has_e) = (Vec::new(), false);
    for p in pcs {
        append_tpl(shell_word(c, p), &mut parts, &mut has_e);
    }
    finish_tpl(parts, has_e, sp)
}

pub(super) fn bash_dq(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let (sp, c, mut parts, mut ec, mut lc, mut st) = (
        cx.span(n),
        cx.dn(),
        Vec::new(),
        0usize,
        0usize,
        rev(cx.kids(n)),
    );
    if cx.d >= MAX_DEPTH {
        return lit_e(HirLiteral::Str(cx.trim(n).into()), sp);
    }
    while let Some(x) = st.pop() {
        match x.kind() {
            "double_quote_parts" => st.extend(rev(cx.kids(x))),
            "double_quote_text" if !cx.text(x).is_empty() => {
                lc += 1;
                push_lit(&mut parts, cx.text(x).into());
            }
            "variable_expansion" | "parameter_expansion" => {
                ec += 1;
                parts.push(HirTemplatePart::Expr(bash_var(cx, x)));
            }
            "command_substitution" => {
                ec += 1;
                parts.push(HirTemplatePart::Expr(template(c, x)));
            }
            _ => {}
        }
    }
    if ec == 1
        && lc == 0
        && let Some(HirTemplatePart::Expr(e)) = parts.pop()
    {
        return e;
    }
    finish_tpl(parts, ec > 0, sp)
}

pub(super) fn bash_var(cx: Ctx<'_>, n: N<'_, '_>) -> HirExpr {
    let t = cx.trim(n);
    let inn = t
        .strip_prefix("${")
        .and_then(|s| s.strip_suffix('}'))
        .map(|s| {
            s.split([':', '-', '+', '=', '?', '/', '#', '%'])
                .next()
                .unwrap_or(s)
        })
        .unwrap_or_else(|| t.trim_start_matches('$'));
    let nm = if inn.chars().all(|c| c.is_ascii_digit()) || matches!(inn, "@" | "*") {
        format!("${inn}")
    } else {
        inn.into()
    };
    id_e(nm, cx.span(n))
}
