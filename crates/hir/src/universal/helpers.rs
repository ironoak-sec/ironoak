//! Shared pure-syntax helpers, literal/operator parsers, and AST constructors
//! used by both `universal` and `flat` HIR frontends.

use std::borrow::Cow;

use crate::ir::{
    AssignOp, BinOp, HirArg, HirClass, HirExpr, HirField, HirFn, HirLiteral, HirParam,
    HirParamMode, HirStmt, HirTarget, HirTemplatePart, HirVisibility, Span, UnaryOp,
};
use crate::roles::in_words;
use crate::unescape::{parse_regex_literal, unescape_string};

use super::{MAX_DEPTH, N, PHP_SG};

// =============================================================================
// 6. Shared Pure-Syntax Helpers & Constructors (used by `universal` & `flat`)
// =============================================================================

pub(super) fn rev<T>(mut v: Vec<T>) -> Vec<T> {
    v.reverse();
    v
}

pub(super) fn id_or_wild(s: String) -> HirTarget {
    if s == "_" {
        HirTarget::Wildcard
    } else {
        HirTarget::Ident(s)
    }
}

pub(super) fn add_fields(
    stmts: Vec<HirStmt>,
    mods: &[String],
    lang: &str,
    out: &mut Vec<HirField>,
) {
    for s in stmts {
        if let HirStmt::VarDecl {
            target: HirTarget::Ident(n),
            ty,
            init,
            is_const,
            span,
        } = s
        {
            let (vis, is_static, _, _) = extract_decl_flags(lang, &n, true, mods);
            let mut f = field_new(n, ty, init, is_const, span);
            f.visibility = vis;
            f.is_static = is_static;
            out.push(f);
        }
    }
}

pub(crate) fn extract_decl_flags(
    lang: &str,
    name: &str,
    is_member: bool,
    mods: &[String],
) -> (HirVisibility, bool, bool, bool) {
    let mut vis = HirVisibility::Unknown;
    let mut is_static = false;
    let mut is_extern = false;
    let mut is_exported = false;
    for m in mods {
        match m.as_str() {
            "public" | "open" | "pub" => {
                vis = HirVisibility::Public;
                is_exported = true;
            }
            s if s.starts_with("pub(") => {
                vis = HirVisibility::Internal;
            }
            "protected" => vis = HirVisibility::Protected,
            "internal" | "fileprivate" => vis = HirVisibility::Internal,
            "private" => vis = HirVisibility::Private,
            "static" => is_static = true,
            "extern" => is_extern = true,
            "export" => {
                is_exported = true;
                if vis == HirVisibility::Unknown {
                    vis = HirVisibility::Public;
                }
            }
            _ => {}
        }
    }
    if lang == "go" && !is_member && !name.is_empty() && vis == HirVisibility::Unknown {
        if name.chars().next().is_some_and(char::is_uppercase) {
            vis = HirVisibility::Public;
            is_exported = true;
        } else {
            vis = HirVisibility::Internal;
        }
    }
    (vis, is_static, is_extern, is_exported)
}

pub(super) fn strip_outer_parens(s: &str) -> &str {
    let s = s.trim();
    let leading_count = s
        .chars()
        .take_while(|ch| *ch == '(' || ch.is_whitespace())
        .filter(|ch| *ch == '(')
        .count();
    let trailing_count = s
        .chars()
        .rev()
        .take_while(|ch| *ch == ')' || ch.is_whitespace())
        .filter(|ch| *ch == ')')
        .count();
    let max_pairs = leading_count.min(trailing_count);
    if max_pairs == 0 {
        return s;
    }
    let nth_open = |n: usize| {
        s.char_indices()
            .filter(|&(_, ch)| ch == '(')
            .nth(n - 1)
            .map(|(idx, _)| idx)
    };
    let nth_close = |n: usize| {
        s.char_indices()
            .rev()
            .filter(|&(_, ch)| ch == ')')
            .nth(n - 1)
            .map(|(idx, _)| idx)
    };
    let (Some(last_open), Some(last_close)) = (nth_open(max_pairs), nth_close(max_pairs)) else {
        return s;
    };
    let mid_start = last_open + 1;
    let mid_end = last_close;
    if mid_start > mid_end {
        return s;
    }
    let (mut depth, mut min_depth) = (0isize, 0isize);
    for ch in s[mid_start..mid_end].chars() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < min_depth {
                    min_depth = depth;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return s;
    }
    let strip = max_pairs.saturating_sub((-min_depth).max(0) as usize);
    if strip == 0 {
        s
    } else if let (Some(open_idx), Some(close_idx)) = (nth_open(strip), nth_close(strip)) {
        s[open_idx + 1..close_idx].trim()
    } else {
        s
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum ConstOp {
    LParen,
    Neg,
    Pos,
    Shl,
    Shr,
    Add,
    Sub,
    Mul,
}

impl ConstOp {
    fn prec(self) -> u8 {
        match self {
            Self::LParen => 0,
            Self::Shl | Self::Shr => 1,
            Self::Add | Self::Sub => 2,
            Self::Mul => 3,
            Self::Neg | Self::Pos => 4,
        }
    }
    fn is_unary(self) -> bool {
        matches!(self, Self::Neg | Self::Pos)
    }
}

pub(super) fn apply_const_op(vals: &mut Vec<i64>, op: ConstOp) -> Option<()> {
    if op.is_unary() {
        let v = vals.pop()?;
        let r = match op {
            ConstOp::Neg => v.checked_neg()?,
            ConstOp::Pos => v,
            _ => return None,
        };
        vals.push(r);
    } else {
        let b = vals.pop()?;
        let a = vals.pop()?;
        let r = match op {
            ConstOp::Shl => (0..64).contains(&b).then(|| a.checked_shl(b as u32))??,
            ConstOp::Shr => (0..64).contains(&b).then(|| a.checked_shr(b as u32))??,
            ConstOp::Mul => a.checked_mul(b)?,
            ConstOp::Add => a.checked_add(b)?,
            ConstOp::Sub => a.checked_sub(b)?,
            _ => return None,
        };
        vals.push(r);
    }
    Some(())
}

pub(super) fn parse_const_int_expr(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    let mut vals: Vec<i64> = Vec::new();
    let mut ops: Vec<ConstOp> = Vec::new();
    let mut prev_val = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'(' {
            ops.push(ConstOp::LParen);
            prev_val = false;
            i += 1;
            continue;
        }
        if b == b')' {
            loop {
                match ops.pop()? {
                    ConstOp::LParen => break,
                    op => apply_const_op(&mut vals, op)?,
                }
            }
            prev_val = true;
            i += 1;
            continue;
        }
        let op_opt = if bytes[i..].starts_with(b"<<") {
            Some((ConstOp::Shl, 2))
        } else if bytes[i..].starts_with(b">>") {
            Some((ConstOp::Shr, 2))
        } else if b == b'*' {
            Some((ConstOp::Mul, 1))
        } else if b == b'+' {
            Some((if prev_val { ConstOp::Add } else { ConstOp::Pos }, 1))
        } else if b == b'-' {
            Some((if prev_val { ConstOp::Sub } else { ConstOp::Neg }, 1))
        } else {
            None
        };
        if let Some((op, step)) = op_opt {
            if op.is_unary() {
                ops.push(op);
            } else {
                if !prev_val {
                    return None;
                }
                while let Some(&top) = ops.last() {
                    if top != ConstOp::LParen && top.prec() >= op.prec() {
                        ops.pop();
                        apply_const_op(&mut vals, top)?;
                    } else {
                        break;
                    }
                }
                ops.push(op);
            }
            prev_val = false;
            i += step;
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            vals.push(parse_int_lit(&s[start..i])?);
            prev_val = true;
            continue;
        }
        return None;
    }
    while let Some(op) = ops.pop() {
        if op == ConstOp::LParen {
            return None;
        }
        apply_const_op(&mut vals, op)?;
    }
    (vals.len() == 1).then(|| vals[0])
}

pub(super) fn parse_const_macro(lang: &str, raw: &str) -> Option<HirLiteral> {
    let s = strip_outer_parens(raw);
    if let Some(lit) = parse_literal(lang, s) {
        return Some(lit);
    }
    // Constant integer expression (`-1`, `1 << 10`, `4 * 1024`, `1024 + 64`, `1024 - 1`)
    parse_const_int_expr(s).map(HirLiteral::Int)
}

pub(super) fn push_lit(parts: &mut Vec<HirTemplatePart>, s: String) {
    if let Some(HirTemplatePart::Literal(p)) = parts.last_mut() {
        p.push_str(&s);
    } else {
        parts.push(HirTemplatePart::Literal(s));
    }
}

pub(super) fn append_tpl(e: HirExpr, parts: &mut Vec<HirTemplatePart>, has_e: &mut bool) {
    match e {
        HirExpr::Lit {
            value: HirLiteral::Str(s),
            ..
        } => push_lit(parts, s),
        HirExpr::Template { parts: tp, .. } => {
            for p in tp {
                match p {
                    HirTemplatePart::Literal(s) => push_lit(parts, s),
                    HirTemplatePart::Expr(x) => {
                        *has_e = true;
                        parts.push(HirTemplatePart::Expr(x));
                    }
                }
            }
        }
        other => {
            *has_e = true;
            parts.push(HirTemplatePart::Expr(other));
        }
    }
}

pub(super) fn finish_tpl(parts: Vec<HirTemplatePart>, has_e: bool, sp: Span) -> HirExpr {
    if has_e {
        HirExpr::Template { parts, span: sp }
    } else {
        let s: String = parts
            .into_iter()
            .filter_map(|p| match p {
                HirTemplatePart::Literal(s) => Some(s),
                _ => None,
            })
            .collect();
        lit_e(HirLiteral::Str(s), sp)
    }
}

pub(super) fn norm_id(lang: &str, raw: &str) -> String {
    let t = raw.trim();
    if matches!(lang, "php" | "php_only") {
        let t = t.strip_prefix('\\').unwrap_or(t);
        return if t.starts_with('$') && !in_words(PHP_SG, t) {
            t.trim_start_matches('$').into()
        } else {
            t.into()
        };
    }
    t.into()
}

pub(super) fn lit_or_id(lang: &str, t: &str, sp: Span) -> HirExpr {
    parse_literal(lang, t)
        .map(|v| lit_e(v, sp))
        .unwrap_or_else(|| id_e(norm_id(lang, t), sp))
}

pub(super) fn parse_mini_expr(lang: &str, t: &str, sp: Span) -> HirExpr {
    let mut cur = t.trim();
    if let Some(v) = parse_literal(lang, cur) {
        return lit_e(v, sp);
    }
    let mut dot_count = cur.bytes().filter(|&b| b == b'.').count();
    let mut lit_budget = cur.len().saturating_mul(2).max(64);
    let mut fields = Vec::new();
    let mut base = None;
    while let Some((b, f)) = cur.rsplit_once('.') {
        fields.push(f.trim());
        dot_count = dot_count.saturating_sub(1);
        cur = b.trim();
        let bytes = cur.as_bytes();
        let first = bytes.first().copied();
        let last = bytes.last().copied();
        let could_be_quoted = matches!(last, Some(b'"' | b'\'' | b'`' | b'#'))
            && matches!(
                first,
                Some(
                    b'"' | b'\''
                        | b'`'
                        | b'@'
                        | b'$'
                        | b'r'
                        | b'R'
                        | b'b'
                        | b'B'
                        | b'c'
                        | b'u'
                        | b'L'
                )
            );
        let could_be_num =
            dot_count <= 1 && matches!(first, Some(b'0'..=b'9' | b'+' | b'-' | b'.'));
        let could_be_kw = dot_count == 0 && cur.len() <= 16;
        let could_be_regex =
            first == Some(b'/') && matches!(last, Some(b'/' | b'a'..=b'z' | b'A'..=b'Z'));
        let maybe_lit = could_be_quoted || could_be_num || could_be_kw || could_be_regex;
        if maybe_lit
            && (dot_count <= 1 || lit_budget >= cur.len())
            && {
                lit_budget = lit_budget.saturating_sub(cur.len());
                true
            }
            && let Some(v) = parse_literal(lang, cur)
        {
            base = Some(lit_e(v, sp));
            break;
        }
    }
    let mut acc = base.unwrap_or_else(|| id_e(norm_id(lang, cur), sp));
    for f in fields.into_iter().rev() {
        acc = fld_e(acc, f.into(), false, sp);
    }
    acc
}

pub(crate) fn is_test_annotation(ann: &str) -> bool {
    let l = ann.trim().to_ascii_lowercase();
    "@test @pytest.mark. @parameterizedtest @repeatedtest @theory #[test #[tokio::test #[async_std::test #[actix_rt::test #[actix_web::test #[wasm_bindgen_test #[bench [fact [theory [test] [test( [testmethod [testcase [datarow"
        .split_ascii_whitespace().any(|p| l.starts_with(p))
}

pub(super) fn is_test_fn(lang: &str, anns: &[String], params: &[HirParam]) -> bool {
    anns.iter().any(|a| is_test_annotation(a))
        || (lang == "go"
            && params.iter().any(|p| {
                p.ty.as_deref().is_some_and(|t| {
                    t.contains("testing.T") || t.contains("testing.B") || t.contains("testing.F")
                })
            }))
}

pub(crate) fn find_first<'t, 'g>(
    n: N<'t, 'g>,
    pred: impl Fn(N<'t, 'g>) -> bool,
) -> Option<N<'t, 'g>> {
    let mut st = vec![n];
    while let Some(c) = st.pop() {
        if pred(c) {
            return Some(c);
        }
        st.extend(rev(c.children().collect()));
    }
    None
}

pub(crate) fn collect_matching<'t, 'g>(
    root: N<'t, 'g>,
    pred: impl Fn(N<'t, 'g>) -> bool,
) -> Vec<N<'t, 'g>> {
    let (mut out, mut st) = (Vec::new(), vec![root]);
    while let Some(c) = st.pop() {
        if pred(c) {
            out.push(c);
        } else {
            st.extend(rev(c.children().collect()));
        }
    }
    out
}

pub(crate) fn flatten_kinds<'t, 'g>(root: N<'t, 'g>, kinds: &[&str]) -> Vec<N<'t, 'g>> {
    collect_matching(root, |c| !kinds.contains(&c.kind()))
}

pub(crate) fn parse_int_lit(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    let first = raw.as_bytes().first().copied()?;
    if !matches!(first, b'0'..=b'9' | b'-' | b'+') {
        return None;
    }
    let s: Cow<'_, str> = if raw.contains('_') {
        Cow::Owned(raw.replace('_', ""))
    } else {
        Cow::Borrowed(raw)
    };
    let mut t = s.as_ref();
    for sfx in "i128 u128 isize usize i64 u64 i32 u32 i16 u16 i8 u8 ull ULL llu LLU ll LL ul UL lu LU u U l L n".split_ascii_whitespace() {
        if let Some(h) = t.strip_suffix(sfx) && !h.is_empty() { t = h; break; }
    }
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return i64::from_str_radix(h, 16).ok();
    }
    if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        return i64::from_str_radix(b, 2).ok();
    }
    if let Some(o) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        return i64::from_str_radix(o, 8).ok();
    }
    t.parse::<i64>().ok()
}

pub(crate) fn parse_literal(lang: &str, raw: &str) -> Option<HirLiteral> {
    let t = raw.trim();
    match t {
        "" => return None,
        "true" | "True" | "TRUE" => return Some(HirLiteral::Bool(true)),
        "false" | "False" | "FALSE" => return Some(HirLiteral::Bool(false)),
        "null" | "None" | "nil" | "NULL" | "nullptr" | "undefined" => {
            return Some(HirLiteral::Null);
        }
        _ => {}
    }
    if let Some(s) = unescape_string(lang, t) {
        return Some(HirLiteral::Str(s));
    }
    if let Some((pattern, flags)) = parse_regex_literal(lang, t) {
        return Some(HirLiteral::Regex { pattern, flags });
    }
    if let Some(i) = parse_int_lit(t) {
        return Some(HirLiteral::Int(i));
    }
    let first = t.as_bytes().first().copied()?;
    if !matches!(first, b'0'..=b'9' | b'.' | b'-' | b'+') || !t.contains(['.', 'e', 'E']) {
        return None;
    }
    let f: Cow<'_, str> = if t.contains('_') {
        Cow::Owned(t.replace('_', ""))
    } else {
        Cow::Borrowed(t)
    };
    let f = f
        .strip_suffix("f64")
        .or_else(|| f.strip_suffix("f32"))
        .or_else(|| f.strip_suffix(['f', 'F', 'd', 'D', 'm', 'M']))
        .unwrap_or(&f);
    f.parse::<f64>().ok().map(HirLiteral::Float)
}

pub(crate) fn parse_assign_op(op: &str) -> Option<AssignOp> {
    Some(match op.trim() {
        "=" | ":=" => AssignOp::Assign,
        "+=" => AssignOp::AddAssign,
        "-=" => AssignOp::SubAssign,
        "*=" => AssignOp::MulAssign,
        "/=" | "//=" => AssignOp::DivAssign,
        "%=" => AssignOp::ModAssign,
        ".=" => AssignOp::ConcatAssign,
        "|=" | "||=" => AssignOp::BitOrAssign,
        "&=" | "&&=" => AssignOp::BitAndAssign,
        "??=" => AssignOp::NullCoalesceAssign,
        _ => return None,
    })
}

pub(crate) fn parse_bin_op(op: &str) -> Option<BinOp> {
    Some(match op.trim() {
        "+" => BinOp::Add,
        "-" => BinOp::Sub,
        "*" | "**" => BinOp::Mul,
        "/" | "//" => BinOp::Div,
        "%" => BinOp::Mod,
        "==" | "===" => BinOp::Eq,
        "!=" | "!==" | "<>" => BinOp::Ne,
        "<" => BinOp::Lt,
        "<=" => BinOp::Le,
        ">" => BinOp::Gt,
        ">=" => BinOp::Ge,
        "&&" | "and" => BinOp::And,
        "||" | "or" => BinOp::Or,
        "&" => BinOp::BitAnd,
        "|" => BinOp::BitOr,
        "^" => BinOp::BitXor,
        "<<" => BinOp::Shl,
        ">>" | ">>>" => BinOp::Shr,
        "in" => BinOp::In,
        "not in" => BinOp::NotIn,
        "is" | "instanceof" => BinOp::Is,
        "is not" => BinOp::IsNot,
        "=~" => BinOp::RegexMatch,
        "!~" => BinOp::RegexNotMatch,
        "??" | "?:" => BinOp::NullCoalesce,
        "|>" => BinOp::Pipeline,
        _ => return None,
    })
}

pub(crate) fn parse_unary_op(op: &str) -> Option<UnaryOp> {
    Some(match op.trim() {
        "-" => UnaryOp::Neg,
        "!" | "not" => UnaryOp::Not,
        "~" => UnaryOp::BitNot,
        "+" => UnaryOp::Plus,
        _ => return None,
    })
}

pub(crate) fn expr_to_target(expr: HirExpr) -> HirTarget {
    expr_to_target_d(expr, 0)
}

pub(super) fn expr_to_target_d(mut expr: HirExpr, depth: usize) -> HirTarget {
    while let HirExpr::Deref { expr: inner, .. } = expr {
        expr = *inner;
    }
    if depth >= MAX_DEPTH {
        return HirTarget::Wildcard;
    }
    match expr {
        HirExpr::Ident { name, .. } => id_or_wild(name),
        HirExpr::Field { base, field, .. } => HirTarget::Field { base, field },
        HirExpr::Index { base, index, .. } => HirTarget::Index { base, index },
        HirExpr::List { elements, .. } => HirTarget::Destructure(
            elements
                .into_iter()
                .map(|e| expr_to_target_d(e, depth + 1))
                .collect(),
        ),
        HirExpr::Raw { text, .. } => id_or_wild(text.trim().into()),
        _ => HirTarget::Wildcard,
    }
}

pub(crate) fn is_ident_text(s: &str) -> bool {
    let mut c = s.chars();
    c.next()
        .is_some_and(|x| x.is_alphabetic() || x == '_' || x == '$')
        && c.all(|x| x.is_alphanumeric() || x == '_' || x == '$')
}

pub(super) fn assign_e(target: HirTarget, op: AssignOp, v: HirExpr, span: Span) -> HirExpr {
    HirExpr::AssignExpr {
        target,
        op,
        value: Box::new(v),
        span,
    }
}
pub(super) fn var_stmt(
    target: HirTarget,
    ty: Option<String>,
    init: Option<HirExpr>,
    is_const: bool,
    span: Span,
) -> HirStmt {
    HirStmt::VarDecl {
        target,
        ty,
        init,
        is_const,
        span,
    }
}
pub(super) fn cast_e(e: HirExpr, ty: String, span: Span) -> HirExpr {
    HirExpr::Cast {
        expr: Box::new(e),
        ty,
        span,
    }
}
pub(super) fn tern_e(c: HirExpr, t: HirExpr, e: HirExpr, span: Span) -> HirExpr {
    HirExpr::Ternary {
        cond: Box::new(c),
        then_expr: Box::new(t),
        else_expr: Box::new(e),
        span,
    }
}
pub(crate) fn lit_e(value: HirLiteral, span: Span) -> HirExpr {
    HirExpr::Lit { value, span }
}
pub(crate) fn id_e(name: impl Into<String>, span: Span) -> HirExpr {
    HirExpr::Ident {
        name: name.into(),
        span,
    }
}
pub(crate) fn raw_e(text: impl Into<String>, span: Span) -> HirExpr {
    HirExpr::Raw {
        text: text.into(),
        span,
    }
}
pub(crate) fn fld_e(b: HirExpr, field: String, optional: bool, span: Span) -> HirExpr {
    HirExpr::Field {
        base: Box::new(b),
        field,
        optional,
        span,
    }
}
pub(crate) fn idx_e(b: HirExpr, i: HirExpr, optional: bool, span: Span) -> HirExpr {
    HirExpr::Index {
        base: Box::new(b),
        index: Box::new(i),
        optional,
        span,
    }
}
pub(crate) fn call_e(
    c: HirExpr,
    args: Vec<HirArg>,
    is_new: bool,
    optional: bool,
    span: Span,
) -> HirExpr {
    HirExpr::Call {
        callee: Box::new(c),
        args,
        is_new,
        optional,
        span,
    }
}
pub(crate) fn bin_e(op: BinOp, l: HirExpr, r: HirExpr, span: Span) -> HirExpr {
    HirExpr::Binary {
        op,
        left: Box::new(l),
        right: Box::new(r),
        span,
    }
}
pub(crate) fn un_e(op: UnaryOp, o: HirExpr, span: Span) -> HirExpr {
    HirExpr::Unary {
        op,
        operand: Box::new(o),
        span,
    }
}
pub(crate) fn pos_arg(value: HirExpr) -> HirArg {
    HirArg {
        name: None,
        value,
        is_spread: false,
    }
}
pub(crate) fn expr_stmt(expr: HirExpr) -> HirStmt {
    let span = expr.span();
    HirStmt::Expr { expr, span }
}
pub(crate) fn assign_or_expr(expr: HirExpr) -> HirStmt {
    match expr {
        HirExpr::AssignExpr {
            target,
            op,
            value,
            span,
        } => HirStmt::Assign {
            target,
            op,
            value: *value,
            span,
        },
        o => expr_stmt(o),
    }
}
pub(crate) fn param_new(
    name: String,
    ty: Option<String>,
    default: Option<HirExpr>,
    span: Span,
) -> HirParam {
    HirParam {
        name,
        ty,
        mode: HirParamMode::ByValue,
        annotations: Vec::new(),
        default,
        span,
    }
}
pub(crate) fn field_new(
    name: String,
    ty: Option<String>,
    init: Option<HirExpr>,
    is_const: bool,
    span: Span,
) -> HirField {
    HirField {
        name,
        ty,
        init,
        is_const,
        visibility: HirVisibility::Unknown,
        is_static: false,
        span,
    }
}

pub(crate) fn class_new(
    name: String,
    bases: Vec<String>,
    annotations: Vec<String>,
    fields: Vec<HirField>,
    methods: Vec<HirFn>,
    span: Span,
) -> HirClass {
    HirClass {
        name,
        bases,
        annotations,
        visibility: HirVisibility::Unknown,
        is_static: false,
        is_exported: false,
        is_extern: false,
        fields,
        methods,
        span,
    }
}
pub(crate) fn fn_new(name: String, cls: Option<&str>, span: Span) -> HirFn {
    HirFn {
        name,
        class_name: cls.map(str::to_string),
        params: Vec::new(),
        return_ty: None,
        annotations: Vec::new(),
        visibility: HirVisibility::Unknown,
        is_static: false,
        is_exported: false,
        is_extern: false,
        is_method: cls.is_some(),
        is_constructor: false,
        is_async: false,
        is_test: false,
        body: Vec::new(),
        span,
    }
}
pub(crate) fn loop_new(
    cond: Option<HirExpr>,
    iter_var: Option<HirTarget>,
    iter_expr: Option<HirExpr>,
    body: Vec<HirStmt>,
    is_do_while: bool,
    span: Span,
) -> HirStmt {
    HirStmt::Loop {
        init: None,
        cond,
        update: None,
        iter_var,
        iter_expr,
        body,
        is_do_while,
        span,
    }
}
