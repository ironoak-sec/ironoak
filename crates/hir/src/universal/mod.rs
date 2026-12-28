//! Single Universal Cross-Language Ironoak CST -> HIR Lowering Engine.
//!
//! Pure compiler frontend covering all 11 CST-parsed languages (12 modes:
//! Python, JS, TS, Java, C#, PHP, PHP-only, Go, Rust, C, C++, Bash) through
//! one structural engine driven by [`crate::roles::SyntaxRole`]. Zero security,
//! taint, sink, sanitizer, or library logic lives in this crate.

use ironoak::{NodeRef, Tree};

use crate::ir::{
    AssignOp, HirClass, HirExpr, HirField, HirFile, HirFn, HirImport, HirLiteral, HirStmt,
    HirTarget, Span,
};
use crate::roles::{SyntaxRole, classify_role, in_words};
mod expr;
mod helpers;
mod stmt;

pub(crate) use helpers::*;

use expr::*;
use stmt::*;

pub(crate) const MAX_DEPTH: usize = 128;
pub(super) type N<'t, 'g> = NodeRef<'t, 'g>;

pub(super) const PHP_SG: &str =
    "$_GET $_POST $_REQUEST $_COOKIE $_SERVER $_FILES $_ENV $_SESSION $GLOBALS";
pub(super) const MODS: &str = "async export public private protected internal fileprivate open static const final readonly abstract override virtual sealed extern unsafe pub inline default partial volatile synchronized";
pub(super) const TRIVIA: &str = "NEWLINE INDENT DEDENT newline_semicolon optional_asi statement_end member_end preprocessor_newline preprocessor_lines conditional_directive preproc_conditional php_tag_whitespace php_open_tag php_close_tag optional_close_tag empty_statement";
pub(super) const BASH_TRIVIA: &str =
    "linebreak spacing optional_spacing horizontal_space newline separator";
pub(super) const SKIP_SCOPE_K: &str =
    "package_clause package_declaration module_declaration preproc_pragma access_specifier";
pub(super) const STMT_WRAP: &str = "statement matched_statement closed_statement open_statement simple_statement statement_node non_if_statement non_control_statement jump_statement loop_control_statement control_statement control_matched_statement unmatched_statement matched_if_statement short_echo_statement";
pub(super) const EXPR_STMT: &str = "expression_statement statement_expression top_level_expression_statement coroutine_expression_statement stmt_star_exprs starred_expressions expression top_expression bare_match_expression";
pub(super) const STMT_KW: &str = "if for foreach while do try switch match return throw raise break continue goto import from echo assert del pass defer go using with yield lock synchronized fixed global nonlocal print exec <?=";
pub(super) const FN_SIG_FLAT: &str = "function_tail fn_sig_tail fn_method_tail scoped_function_definition function_header function_declarator parenthesized_function_declarator parenthesized_definition_header parenthesized_function_header old_style_function_header get_accessor set_accessor";
pub(super) const FN_SKIP_KW: &str = "def fn func function void async static public private protected internal final override virtual inline const extern pub";
pub(super) const PARAM_LIST_FLAT: &str = "parameters parameter_list parameter_items param_seq param_entries param_comma pp_param_entries runtime_parameter_list setter_parameter parameter_declaration_list positional_parameter_suffix variadic_parameter_suffix keyword_only_parameter_suffix post_slash_parameter_suffix trailing_parameter_list trailing_runtime_parameter_list opt_params opt_primary_params closure_parameters lambda_parameters typed_arrow_parameters";
pub(super) const PARAM_FLAT: &str = "parameter parameter_declaration parameter_core parameter_ref_variable parameter_variable param_mods_ne param_mod named_parameter_declarator declarator pattern binding_pattern parameter_ending optional_initializer optional_type";
pub(super) const PARAM_TY_K: &str =
    "non_bracket_type non_tuple_type non_tuple_base_type unqualified_parameter_type type_atom";
pub(super) const ID_K: &str = "name ident stmt_ident ident_name declarator_name variable_name identifier_name contextual_identifier identifier identifier_token member_name path";
pub(super) const CLS_BODY_K: &str = "class_body class_members class_members_body type_body field_declaration_list field_declarations fields trait_members suite strict_suite block struct_type interface_type enum_body";
pub(super) const CLS_BASE_K: &str = "class_extends class_expression_extends opt_extends_ty opt_extends_list opt_implements implements_list base_list optional_base_class_clause base_class_clause";
pub(super) const CLS_SKIP_KW: &str = "class struct interface record enum trait union type public private protected internal abstract final sealed partial static export default pub";
pub(super) const VAR_FLAT: &str = "variable_declarators var_decls init_declarator_list field_declarator_list constant_specs variable_specs const_declaration_list property_declarations static_variables using_declarators";
pub(super) const DECL_FLAT: &str =
    "optional_initializer var_init initializer_value local_initializer optional_type";
pub(super) const BIND_K: &str =
    "binding_pattern object_binding_pattern array_binding_pattern let_pattern pattern";
pub(super) const DESTR_K: &str = "object_binding_pattern array_binding_pattern tuple_pattern noncandidate_object_binding_pattern noncandidate_array_binding_pattern";
pub(super) const FOR_FLAT: &str = "for_header for_intro for_after_space opt_for_init opt_for_update for_update foreach_head for_expression_list condition_top";
pub(super) const TRY_FLAT: &str = "catches catch_clauses except_clauses catch_handler_list with_items paren_with_items try_resources resources";
pub(super) const ARG_FLAT: &str = "arguments argument_list argument_items arguments_inner trailing_argument_list new_args new_arg_items macro_argument_list";
pub(super) const LIST_FLAT: &str = "array_elements array_element_tail array_entries array_entry array_init_vals coll_items coll_item tuple_expression_elements tuple_expression_tail tuple_element tuple_items tuple_suffix items list_item set_items initializer_items initializer_item initializer_value_list literal_elements literal_element candidate_array_elements candidate_array_tail noncandidate_array_elements";
pub(super) const COMP_K: &str =
    "comprehension_clause list_comprehension_clause comprehension_tail list_comprehension_tail";
pub(super) const MAP_FLAT: &str = "object_properties object_property_tail candidate_object_properties candidate_object_property_tail noncandidate_object_properties dict_items array_entries struct_expression_fields struct_expression_field_list literal_elements literal_value";
pub(super) const MAP_ENTRY_K: &str = "object_property nonshorthand_property dict_entry array_entry struct_expression_field literal_element pair initializer_pair";
pub(super) const TPL_TEXT_K: &str = "fstring_double_text fstring_single_text fstring_triple_double_text fstring_triple_single_text template_text";
pub(super) const PHP_TPL_SKIP: &str = "double_quote_open double_quote_close nowdoc_open heredoc_delimiter heredoc_close double_string_interp_start punct_}";
pub(super) const SHELL_CMD_FLAT: &str = "simple_command command_prefixes command_prefix command_suffixes command_after_space command_suffix";
pub(super) const SHELL_WORD_FLAT: &str =
    "word word_first word_parts word_part test_word test_word_parts test_operand";
pub(super) const UNWRAP_EXCL: &str =
    "tuple_expression parameter_list parameters arguments argument_list";
pub(super) const CTOR_K: &str =
    "constructor_declaration constructor_definition qualified_constructor_definition";
pub(super) const ANN_K: &str = "decorator annotation attribute outer_attribute inner_attribute";
pub(super) const IF_PFX_K: &str =
    "condition_simple_statement optional_condition_simple_statement if_prefix";
pub(super) const NEW_INIT_K: &str =
    "struct_expression_fields literal_value array_initializer new_array_init initializer_list";

/// Lightweight lowering context shared by `universal` and `flat` frontends.
#[derive(Copy, Clone)]
pub(crate) struct Ctx<'a> {
    pub lang: &'static str,
    pub src: &'a str,
    pub(super) d: usize,
}

impl<'a> Ctx<'a> {
    pub fn new(lang: &'static str, src: &'a str) -> Self {
        Self { lang, src, d: 0 }
    }
    pub(super) fn dn(self) -> Self {
        Self {
            d: self.d + 1,
            ..self
        }
    }
    pub fn text(self, n: N<'_, '_>) -> &'a str {
        let r = n.byte_range();
        self.src.get(r.start..r.end).unwrap_or("")
    }
    pub fn trim(self, n: N<'_, '_>) -> &'a str {
        self.text(n).trim()
    }
    pub fn span(self, n: N<'_, '_>) -> Span {
        let r = n.byte_range();
        Span::new(r.start as u32, r.end as u32)
    }
    pub fn role(self, n: N<'_, '_>) -> SyntaxRole {
        classify_role(self.lang, n.kind())
    }
    pub fn kids<'t, 'g>(self, n: N<'t, 'g>) -> Vec<N<'t, 'g>> {
        n.children().collect()
    }
    pub fn ne<'t, 'g>(self, n: N<'t, 'g>) -> Vec<N<'t, 'g>> {
        let mut out = Vec::new();
        for c in n.children() {
            if !is_trivia(self.lang, c.kind()) && !self.trim(c).is_empty() {
                out.push(c);
            }
        }
        out
    }
    pub fn child<'t, 'g>(self, n: N<'t, 'g>, k: &str) -> Option<N<'t, 'g>> {
        n.children().find(|c| c.kind() == k)
    }
    pub fn lit_or_id(self, n: N<'_, '_>) -> HirExpr {
        lit_or_id(self.lang, self.trim(n), self.span(n))
    }
    pub(super) fn is_php(self) -> bool {
        matches!(self.lang, "php" | "php_only")
    }
    pub(super) fn first_not<'t, 'g>(self, n: N<'t, 'g>, skip: &str) -> Option<N<'t, 'g>> {
        self.ne(n)
            .into_iter()
            .find(|c| !in_words(skip, self.trim(*c)))
    }
    pub(super) fn pos(self, ks: &[N<'_, '_>], tok: &str) -> Option<usize> {
        ks.iter().position(|x| self.trim(*x) == tok)
    }
    pub(super) fn pos_w(self, ks: &[N<'_, '_>], toks: &str) -> Option<usize> {
        ks.iter().position(|x| in_words(toks, self.trim(*x)))
    }
    pub(super) fn unwrap<'t, 'g>(self, mut n: N<'t, 'g>) -> N<'t, 'g> {
        use SyntaxRole::*;
        for _ in 0..96 {
            let r = self.role(n);
            if !matches!(
                r,
                Transparent | Assign | Binary | Unary | Ternary | Postfix | Cast
            ) {
                break;
            }
            let k = self.ne(n);
            let single = k.len() == 1 && !matches!(n.kind(), "variable_name" | "identifier");
            let semi = k.len() == 2 && self.trim(k[1]) == ";" && r == Transparent;
            let paren = k.len() == 3
                && self.trim(k[0]) == "("
                && self.trim(k[2]) == ")"
                && !in_words(UNWRAP_EXCL, n.kind());
            if single || semi {
                n = k[0];
            } else if paren {
                n = k[1];
            } else {
                break;
            }
        }
        n
    }
    pub(super) fn flat<'t, 'g>(self, nodes: Vec<N<'t, 'g>>, w: &str) -> Vec<N<'t, 'g>> {
        let (mut out, mut st) = (Vec::new(), rev(nodes));
        while let Some(c) = st.pop() {
            if in_words(w, c.kind()) {
                st.extend(rev(self.ne(c)));
            } else {
                out.push(c);
            }
        }
        out
    }
    pub(super) fn child_stmts(self, n: N<'_, '_>, skip: &str) -> Vec<HirStmt> {
        let mut out = Vec::new();
        for s in self.ne(n) {
            if !in_words(skip, self.trim(s)) {
                out.extend(stmt(self, s));
            }
        }
        out
    }
}

fn is_trivia(lang: &str, k: &str) -> bool {
    in_words(TRIVIA, k) || (lang == "bash" && in_words(BASH_TRIVIA, k))
}

/// Lowers any of the 11 Ironoak CST languages into [`HirFile`].
pub fn lower(language: &'static str, tree: &Tree<'_>, source: &str) -> HirFile {
    let mut file = HirFile::new(language);
    walk_scope(
        Ctx::new(language, source),
        tree.root(),
        &mut Scope::Top(&mut file),
    );
    file
}

/// Minimal fallback lowering for non-code grammars (e.g., JSON).
pub fn fallback_lower(language: &'static str, tree: &Tree<'_>, source: &str) -> HirFile {
    let (mut file, cx) = (HirFile::new(language), Ctx::new(language, source));
    let t = cx.trim(tree.root());
    if !t.is_empty() {
        file.top_stmts
            .push(expr_stmt(raw_e(t, cx.span(tree.root()))));
    }
    file
}

// =============================================================================
// 1. Unified Scope Walker & Statement Dispatcher
// =============================================================================

enum Scope<'a> {
    Top(&'a mut HirFile),
    Class(
        &'a str,
        &'a mut Vec<HirField>,
        &'a mut Vec<HirFn>,
        &'a mut Vec<HirClass>,
    ),
    Block(&'a mut Vec<HirStmt>),
}

fn walk_scope(cx: Ctx<'_>, root: N<'_, '_>, sc: &mut Scope<'_>) {
    if cx.d >= MAX_DEPTH {
        return;
    }
    let c = cx.dn();
    let (mut work, mut anns, mut mods) = (rev(cx.ne(root)), Vec::new(), Vec::new());
    while let Some(n) = work.pop() {
        let (k, t, r) = (n.kind(), cx.trim(n), cx.role(n));
        if t.is_empty()
            || is_trivia(cx.lang, k)
            || in_words("; { } : do done then fi struct", t)
            || in_words(SKIP_SCOPE_K, k)
        {
            continue;
        }
        if in_words(MODS, t) && n.children().next().is_none() {
            mods.push(t.into());
            continue;
        }
        if r == SyntaxRole::Decorator {
            anns_mods(cx, n, &mut anns, &mut mods);
            continue;
        }
        if k == "linkage_specification" {
            let fn_start = match sc {
                Scope::Top(f) => f.functions.len(),
                _ => 0,
            };
            let cls_start = match sc {
                Scope::Top(f) => f.classes.len(),
                _ => 0,
            };
            let blk_start = match sc {
                Scope::Block(b) => b.len(),
                _ => 0,
            };
            let meth_start = match sc {
                Scope::Class(_, _, ms, _) => ms.len(),
                _ => 0,
            };
            let body_kids: Vec<_> = cx
                .ne(n)
                .into_iter()
                .filter(|ch| {
                    ch.kind() != "keyword_extern"
                        && ch.kind() != "string_literal"
                        && !matches!(cx.trim(*ch), "extern" | "{" | "}")
                })
                .collect();
            for ch in body_kids {
                if cx.role(ch) == SyntaxRole::FnDecl {
                    let mut hm = std::mem::take(&mut mods);
                    hm.push("extern".into());
                    let a = std::mem::take(&mut anns);
                    match sc {
                        Scope::Top(f) => f.functions.push(fn_decl(c, ch, None, a, hm)),
                        Scope::Class(cl, _, ms, _) => ms.push(fn_decl(c, ch, Some(cl), a, hm)),
                        Scope::Block(b) => b.push(HirStmt::LocalFn(fn_decl(c, ch, None, a, hm))),
                    }
                } else {
                    walk_scope(c, ch, sc);
                }
            }
            match sc {
                Scope::Top(f) => {
                    for fn_item in &mut f.functions[fn_start..] {
                        fn_item.is_extern = true;
                    }
                    for cls_item in &mut f.classes[cls_start..] {
                        cls_item.is_extern = true;
                    }
                }
                Scope::Block(b) => {
                    for s in &mut b[blk_start..] {
                        if let HirStmt::LocalFn(fn_item) = s {
                            fn_item.is_extern = true;
                        }
                    }
                }
                Scope::Class(_, _, ms, _) => {
                    for fn_item in &mut ms[meth_start..] {
                        fn_item.is_extern = true;
                    }
                }
            }
            anns.clear();
            mods.clear();
            continue;
        }
        if matches!(cx.lang, "javascript" | "typescript")
            && k == "expression"
            && mods.iter().any(|m| m == "export")
        {
            let u = cx.unwrap(n);
            if cx.role(u) == SyntaxRole::ClassDecl
                && (u.kind() != k || u.byte_range() != n.byte_range())
            {
                work.push(u);
                continue;
            }
            if u.kind() == "function_expression"
                && let Scope::Top(f) = sc
            {
                let (a, m) = (std::mem::take(&mut anns), std::mem::take(&mut mods));
                f.functions.push(fn_decl(c, u, None, a, m));
                continue;
            }
        }
        if in_words("namespace_declaration namespace_definition module_item", k) {
            work.extend(rev(cx.ne(n)));
            anns.clear();
            mods.clear();
            continue;
        }
        if let Scope::Class(cls, flds, meths, _) = sc
            && cls_mem(c, n, cls, flds, meths, &mut anns, &mut mods)
        {
            continue;
        }
        let no_direct_pipe = r == SyntaxRole::ShellPipeline && !has_direct_pipe(cx, n);
        let descend = no_direct_pipe
            || (r == SyntaxRole::Binary && cx.ne(n).len() == 1)
            || (r == SyntaxRole::Block && matches!(sc, Scope::Class(..)))
            || (r == SyntaxRole::Transparent
                && k != "short_echo_statement"
                && !in_words(EXPR_STMT, k)
                && !(in_words(STMT_WRAP, k)
                    && (leading_kw(cx, n).is_some() || is_labeled_stmt_wrap(cx, n)))
                && !(k == "and_or" && cx.lang == "bash" && cx.ne(n).len() > 1));
        if descend {
            if no_direct_pipe {
                work.extend(rev(cx.flat(cx.ne(n), "pipeline pipeline_stages")));
            } else {
                work.extend(rev(cx.ne(n)));
            }
            continue;
        }
        let (a, m) = (std::mem::take(&mut anns), std::mem::take(&mut mods));
        match r {
            SyntaxRole::Import => {
                if let Scope::Top(f) = sc {
                    import(cx, n, &mut f.imports);
                }
            }
            SyntaxRole::FnDecl => match sc {
                Scope::Top(f) => f.functions.push(fn_decl(c, n, None, a, m)),
                Scope::Class(cl, _, ms, _) => ms.push(fn_decl(c, n, Some(cl), a, m)),
                Scope::Block(b) => b.push(HirStmt::LocalFn(fn_decl(c, n, None, a, m))),
            },
            SyntaxRole::ClassDecl => match sc {
                Scope::Top(f) if k == "impl_item" => rust_impl(c, n, f),
                Scope::Top(f) => {
                    let mut nested = Vec::new();
                    let cls = class_decl(c, n, a, m, &mut nested);
                    f.classes.push(cls);
                    f.classes.extend(nested);
                }
                Scope::Block(b) => {
                    let mut nested = Vec::new();
                    let cls = class_decl(c, n, a, m, &mut nested);
                    for meth in cls.methods {
                        b.push(HirStmt::LocalFn(meth));
                    }
                    for nc in nested {
                        for meth in nc.methods {
                            b.push(HirStmt::LocalFn(meth));
                        }
                    }
                }
                Scope::Class(_, _, _, nested) => {
                    let cls = class_decl(c, n, a, m, nested);
                    nested.push(cls);
                }
            },
            SyntaxRole::VarDecl => match sc {
                Scope::Top(f) => f.top_stmts.extend(var_decl(c, n, &m, Some(&mut f.consts))),
                Scope::Class(_, flds, _, _) => {
                    add_fields(var_decl(c, n, &m, None), &m, cx.lang, flds)
                }
                Scope::Block(b) => b.extend(var_decl(c, n, &m, None)),
            },
            _ => {
                if let Scope::Top(f) = sc {
                    if in_words(STMT_WRAP, k)
                        && matches!(leading_kw(cx, n), Some("import" | "from"))
                    {
                        import(cx, n, &mut f.imports);
                        continue;
                    }
                    if r == SyntaxRole::ShellCommand && shell_source(cx, n, &mut f.imports) {
                        continue;
                    }
                }
                let stmts = stmt(c, n);
                match sc {
                    Scope::Top(f) => {
                        for s in &stmts {
                            if let HirStmt::Assign {
                                target: HirTarget::Ident(nm),
                                op: AssignOp::Assign,
                                value: HirExpr::Lit { value, .. },
                                ..
                            } = s
                                && nm.chars().all(|ch| !ch.is_ascii_lowercase())
                                && nm.chars().any(|ch| ch.is_ascii_uppercase())
                            {
                                f.consts.push((nm.clone(), value.clone()));
                            }
                            if cx.is_php()
                                && let HirStmt::Expr {
                                    expr:
                                        HirExpr::Call {
                                            callee,
                                            args,
                                            is_new: false,
                                            span: call_sp,
                                            ..
                                        },
                                    ..
                                } = s
                                && matches!(
                                    callee.as_ref(),
                                    HirExpr::Ident { name, .. }
                                        if matches!(
                                            name.as_str(),
                                            "include"
                                                | "include_once"
                                                | "require"
                                                | "require_once"
                                        )
                                )
                                && args.len() == 1
                                && let HirExpr::Lit {
                                    value: HirLiteral::Str(module),
                                    ..
                                } = &args[0].value
                            {
                                f.imports.push(HirImport {
                                    module: module.clone(),
                                    names: Vec::new(),
                                    span: *call_sp,
                                });
                            }
                        }
                        f.top_stmts.extend(stmts);
                    }
                    Scope::Block(b) => b.extend(stmts),
                    Scope::Class(..) => {}
                }
            }
        }
    }
}

fn cls_mem(
    cx: Ctx<'_>,
    n: N<'_, '_>,
    cls: &str,
    flds: &mut Vec<HirField>,
    meths: &mut Vec<HirFn>,
    anns: &mut Vec<String>,
    mods: &mut Vec<String>,
) -> bool {
    match n.kind() {
        "class_member" if matches!(cx.lang, "javascript" | "typescript") => {
            let (a, m) = (std::mem::take(anns), std::mem::take(mods));
            if find_first(n, |x| {
                matches!(cx.role(x), SyntaxRole::Block | SyntaxRole::ParamList)
            })
            .is_some()
            {
                meths.push(fn_decl(cx, n, Some(cls), a, m));
            } else {
                add_fields(var_decl(cx, n, &m, None), &m, cx.lang, flds);
            }
            true
        }
        "field_declaration" => {
            let Some(fn_n) = cx
                .ne(n)
                .into_iter()
                .find(|c| cx.role(*c) == SyntaxRole::FnDecl)
            else {
                return false;
            };
            meths.push(fn_decl(
                cx,
                fn_n,
                Some(cls),
                std::mem::take(anns),
                std::mem::take(mods),
            ));
            true
        }
        "field" => {
            let ks = cx.ne(n);
            if let Some(nm) = ks
                .iter()
                .find(|c| matches!(c.kind(), "ident_name" | "identifier"))
            {
                let ty = ks
                    .iter()
                    .find(|c| cx.role(**c) == SyntaxRole::TypeNode)
                    .map(|c| cx.trim(*c).into());
                let name = cx.trim(*nm).to_string();
                let mut f = field_new(name.clone(), ty, None, false, cx.span(n));
                let (vis, is_static, _, _) = extract_decl_flags(cx.lang, &name, true, mods);
                f.visibility = vis;
                f.is_static = is_static;
                flds.push(f);
            }
            anns.clear();
            mods.clear();
            true
        }
        _ => false,
    }
}

fn rust_impl(cx: Ctx<'_>, n: N<'_, '_>, f: &mut HirFile) {
    let mut cls = String::new();
    for c in cx.ne(n) {
        if matches!(cx.trim(c), "{" | "where") {
            break;
        }
        if cx.role(c) == SyntaxRole::TypeNode
            || matches!(c.kind(), "unqualified_type" | "type_path")
        {
            let leaf = cx
                .trim(c)
                .split('<')
                .next()
                .unwrap_or("")
                .rsplit("::")
                .next()
                .unwrap_or("")
                .trim();
            if is_ident_text(leaf) {
                cls = leaf.into();
            }
        }
    }
    let (mut flds, mut meths) = (Vec::new(), Vec::new());
    let mut nested = Vec::new();
    walk_scope(
        cx.dn(),
        n,
        &mut Scope::Class(&cls, &mut flds, &mut meths, &mut nested),
    );
    f.classes.extend(nested);
    for mut m in meths {
        m.is_method = true;
        f.functions.push(m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::BinOp;
    use ironoak::{Language, Parser};

    fn parse_lower(lang: &'static str, src: &str) -> HirFile {
        let language = Language::by_name(lang).expect("language");
        let mut parser = Parser::new(language);
        let tree = parser.parse(src).expect("parse");
        lower(lang, &tree, src)
    }

    fn collect_calls<'a>(stmts: &'a [HirStmt], out: &mut Vec<(&'a str, bool)>) {
        fn walk_expr<'a>(e: &'a HirExpr, out: &mut Vec<(&'a str, bool)>) {
            match e {
                HirExpr::Call {
                    callee,
                    args,
                    is_new,
                    ..
                } => {
                    match callee.as_ref() {
                        HirExpr::Ident { name, .. } => out.push((name.as_str(), *is_new)),
                        HirExpr::Field { field, base, .. } => {
                            out.push((field.as_str(), *is_new));
                            walk_expr(base, out);
                        }
                        other => walk_expr(other, out),
                    }
                    for a in args {
                        walk_expr(&a.value, out);
                    }
                }
                HirExpr::Binary { left, right, .. } => {
                    walk_expr(left, out);
                    walk_expr(right, out);
                }
                HirExpr::Unary { operand, .. }
                | HirExpr::Cast { expr: operand, .. }
                | HirExpr::AddressOf { expr: operand, .. }
                | HirExpr::Deref { expr: operand, .. } => walk_expr(operand, out),
                HirExpr::Field { base, .. } => walk_expr(base, out),
                HirExpr::Index { base, index, .. } => {
                    walk_expr(base, out);
                    walk_expr(index, out);
                }
                HirExpr::AssignExpr { value, .. } => walk_expr(value, out),
                _ => {}
            }
        }
        for s in stmts {
            match s {
                HirStmt::VarDecl { init: Some(e), .. }
                | HirStmt::Assign { value: e, .. }
                | HirStmt::Expr { expr: e, .. } => walk_expr(e, out),
                HirStmt::Try {
                    resources,
                    body,
                    catches,
                    finally,
                    ..
                } => {
                    collect_calls(resources, out);
                    collect_calls(body, out);
                    for c in catches {
                        collect_calls(&c.body, out);
                    }
                    collect_calls(finally, out);
                }
                HirStmt::ScopedResource {
                    resources, body, ..
                } => {
                    collect_calls(resources, out);
                    collect_calls(body, out);
                }
                HirStmt::Defer { body, .. } => collect_calls(body, out),
                HirStmt::Spawn { expr, .. } => walk_expr(expr, out),
                HirStmt::Label { stmt: Some(st), .. } => {
                    collect_calls(std::slice::from_ref(st), out)
                }
                HirStmt::If {
                    cond,
                    then_body,
                    else_body,
                    ..
                } => {
                    walk_expr(cond, out);
                    collect_calls(then_body, out);
                    collect_calls(else_body, out);
                }
                HirStmt::Block { stmts, .. } => collect_calls(stmts, out),
                HirStmt::Return { value: Some(e), .. } => walk_expr(e, out),
                _ => {}
            }
        }
    }

    fn collect_vardecls<'a>(stmts: &'a [HirStmt], out: &mut Vec<(&'a str, Option<&'a str>)>) {
        for s in stmts {
            match s {
                HirStmt::VarDecl {
                    target: HirTarget::Ident(name),
                    ty,
                    ..
                } => out.push((name.as_str(), ty.as_deref())),
                HirStmt::Try {
                    resources, body, ..
                }
                | HirStmt::ScopedResource {
                    resources, body, ..
                } => {
                    collect_vardecls(resources, out);
                    collect_vardecls(body, out);
                }
                HirStmt::Block { stmts: body, .. } => collect_vardecls(body, out),
                HirStmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    collect_vardecls(then_body, out);
                    collect_vardecls(else_body, out);
                }
                _ => {}
            }
        }
    }

    #[test]
    fn csharp_nested_using_and_using_var_preserve_decls_and_bodies() {
        let src = r#"
class Net {
    async Task Run(Stream s, SqlConnection existingConn) {
        string data = "";
        using (TcpClient tcpConn = new TcpClient("host", 39544)) {
            using (StreamReader sr = new StreamReader(tcpConn.GetStream())) {
                data = sr.ReadLine();
            }
        }
        using (SqlConnection dbConnection = IO.GetDBConnection())
        using (SqlCommand cmd = new SqlCommand(data, dbConnection)) {
            cmd.ExecuteNonQuery();
        }
        using var sr2 = new StreamReader(s);
        await using (var s3 = GetAsync()) {
            s3.Read();
        }
        using (existingConn) {
            existingConn.Open();
        }
    }
}
"#;
        let hir = parse_lower("csharp", src);
        let run = &hir.classes[0].methods[0];

        let mut decls = Vec::new();
        collect_vardecls(&run.body, &mut decls);
        assert!(
            decls.contains(&("tcpConn", Some("TcpClient"))),
            "missing tcpConn decl: {decls:?}"
        );
        assert!(
            decls.contains(&("sr", Some("StreamReader"))),
            "missing sr decl: {decls:?}"
        );
        assert!(
            decls.contains(&("dbConnection", Some("SqlConnection"))),
            "missing dbConnection decl: {decls:?}"
        );
        assert!(
            decls.contains(&("cmd", Some("SqlCommand"))),
            "missing cmd decl: {decls:?}"
        );
        assert!(
            decls.contains(&("sr2", Some("var"))),
            "missing using var sr2 decl: {decls:?}"
        );
        assert!(
            decls.contains(&("s3", Some("var"))),
            "missing await using s3 decl: {decls:?}"
        );

        let mut calls = Vec::new();
        collect_calls(&run.body, &mut calls);
        for expected in [
            ("TcpClient", true),
            ("StreamReader", true),
            ("GetStream", false),
            ("ReadLine", false),
            ("GetDBConnection", false),
            ("SqlCommand", true),
            ("ExecuteNonQuery", false),
            ("GetAsync", false),
            ("Read", false),
            ("Open", false),
        ] {
            assert!(
                calls.contains(&expected),
                "missing call {expected:?} in {calls:?}"
            );
        }
    }

    #[test]
    fn php_dynamic_include_lowers_to_call_and_literal_top_level_emits_import() {
        let src = r#"<?php
include "static.php";
require_once('db.php');
include $path;
include($path);
$var = include("'" . $tainted . ".php'");
function f($p) {
    include $p;
    $r = require_once($p . ".php");
    if ($p) {
        @include($p);
    }
}
"#;
        let hir = parse_lower("php", src);
        // Only string-literal top-level includes emit static HirImport entries.
        let import_mods: Vec<&str> = hir.imports.iter().map(|i| i.module.as_str()).collect();
        assert_eq!(import_mods, vec!["static.php", "db.php"]);

        let mut top_calls = Vec::new();
        collect_calls(&hir.top_stmts, &mut top_calls);
        assert_eq!(
            top_calls.iter().filter(|(n, _)| *n == "include").count(),
            4,
            "expected 4 top-level include calls: {top_calls:?}"
        );
        assert!(
            top_calls.contains(&("require_once", false)),
            "expected top-level require_once call: {top_calls:?}"
        );

        // `$var = include("'" . $tainted . ".php'");` must be Assign with Call("include", [Binary(Concat, ...)])
        let assign_inc = hir.top_stmts.iter().find_map(|s| match s {
            HirStmt::Assign {
                target: HirTarget::Ident(nm),
                value: HirExpr::Call { callee, args, .. },
                ..
            } if nm == "var" => Some((callee.as_ref(), args.as_slice())),
            _ => None,
        });
        let (callee, args) = assign_inc.expect("expected $var = include(...) assignment");
        assert!(matches!(callee, HirExpr::Ident { name, .. } if name == "include"));
        assert_eq!(args.len(), 1);
        assert!(matches!(
            args[0].value,
            HirExpr::Binary {
                op: BinOp::Concat,
                ..
            }
        ));

        // Inside function `f`, dynamic includes and `@include` must lower to Call expressions.
        let f = hir.functions.iter().find(|f| f.name == "f").expect("fn f");
        let mut fn_calls = Vec::new();
        collect_calls(&f.body, &mut fn_calls);
        assert_eq!(
            fn_calls,
            vec![
                ("include", false),
                ("require_once", false),
                ("include", false),
            ]
        );
    }
}
