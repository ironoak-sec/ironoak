//! C# raw-source grammar tables for the shared assembly parser.

use std::sync::OnceLock;

use ironoak_abi::Grammar;
use ironoak_grammar::{GrammarBuilder, OwnedGrammar, Regex};

/// Returns the common ABI inspection prefix of the process-lifetime tables.
pub fn grammar() -> &'static Grammar {
    owned_grammar().as_abi()
}

/// Returns the process-lifetime grammar owner, including any ambiguity tables.
pub fn owned_grammar() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(build)
}

#[allow(unused_variables)]
fn build() -> OwnedGrammar {
    let mut b = GrammarBuilder::new();
    b.merge_compatible_states(true);
    b.limits(ironoak_grammar::Limits {
        max_nfa_states: 131_072,
        max_dfa_states: 32_768,
        max_lr_states: 32_768,
        max_lr_items: 32_000_000,
        max_table_entries: 67_108_864,
        ..ironoak_grammar::Limits::default()
    });

    let ws = Regex::choice([
        Regex::bytes(b" \t\r\n\x0c"),
        Regex::literal("\u{feff}"),
        Regex::literal("\u{00a0}"),
    ])
    .one_or_more();
    b.skip("whitespace", ws);
    let not_nl = Regex::Bytes(vec![(0x00, b'\n' - 1), (b'\n' + 1, 0xff)]);
    let pp_ws = Regex::bytes(b" \t").zero_or_more();
    let pp_word_end = Regex::Bytes(vec![
        (0x00, b'\n' - 1),
        (b'\n' + 1, b'0' - 1),
        (b'9' + 1, b'A' - 1),
        (b'Z' + 1, b'_' - 1),
        (b'_' + 1, b'a' - 1),
        (b'z' + 1, 0xff),
    ]);
    let pp_dir = |word: &str| {
        Regex::sequence([
            Regex::byte(b'#'),
            pp_ws.clone(),
            Regex::literal(word),
            Regex::sequence([pp_word_end.clone(), not_nl.clone().zero_or_more()]).optional(),
        ])
    };
    let pp_if = b.terminal("pp_if", pp_dir("if"), false);
    let pp_elif = b.terminal("pp_elif", pp_dir("elif"), false);
    let pp_else = b.terminal("pp_else", pp_dir("else"), false);
    let pp_endif = b.terminal("pp_endif", pp_dir("endif"), false);
    b.skip(
        "line_comment",
        Regex::sequence([Regex::literal("//"), not_nl.clone().zero_or_more()]),
    );
    b.skip(
        "preprocessor_directive",
        Regex::sequence([Regex::byte(b'#'), not_nl.zero_or_more()]),
    );
    let not_star = Regex::Bytes(vec![(0x00, b'*' - 1), (b'*' + 1, 0xff)]);
    let not_star_or_slash = Regex::Bytes(vec![
        (0x00, b'*' - 1),
        (b'*' + 1, b'/' - 1),
        (b'/' + 1, 0xff),
    ]);
    b.skip(
        "block_comment",
        Regex::sequence([
            Regex::literal("/*"),
            Regex::choice([
                not_star,
                Regex::sequence([Regex::byte(b'*').one_or_more(), not_star_or_slash]),
            ])
            .zero_or_more(),
            Regex::byte(b'*').one_or_more(),
            Regex::byte(b'/'),
        ]),
    );

    let kw = |b: &mut GrammarBuilder, s: &'static str| b.terminal(s, Regex::literal(s), false);
    let punct = |b: &mut GrammarBuilder, s: &'static str| b.terminal(s, Regex::literal(s), false);

    // Reserved keywords.
    let (
        k_abstract,
        k_as,
        k_base,
        k_bool,
        k_break,
        k_byte,
        k_case,
        k_catch,
        k_char,
        k_checked,
        k_class,
        k_const,
        k_continue,
        k_decimal,
        k_default,
        k_delegate,
        k_do,
        k_double,
        k_else,
        k_enum,
        k_event,
        k_explicit,
        k_extern,
        k_false,
        k_finally,
        k_fixed,
        k_float,
        k_for,
        k_foreach,
        k_goto,
        k_if,
        k_implicit,
        k_in,
        k_int,
        k_interface,
        k_internal,
        k_is,
        k_lock,
        k_long,
        k_namespace,
        k_new,
        k_null,
        k_object,
        k_operator,
        k_out,
        k_override,
        k_params,
        k_private,
        k_protected,
        k_public,
        k_readonly,
        k_ref,
        k_return,
        k_sbyte,
        k_sealed,
        k_short,
        k_sizeof,
        k_stackalloc,
        k_static,
        k_string,
        k_struct,
        k_switch,
        k_this,
        k_throw,
        k_true,
        k_try,
        k_typeof,
        k_uint,
        k_ulong,
        k_unchecked,
        k_unsafe,
        k_ushort,
        k_using,
        k_virtual,
        k_void,
        k_volatile,
        k_while,
        k_makeref,
        k_reftype,
        k_refvalue,
        k_arglist,
    ) = (
        kw(&mut b, "abstract"),
        kw(&mut b, "as"),
        kw(&mut b, "base"),
        kw(&mut b, "bool"),
        kw(&mut b, "break"),
        kw(&mut b, "byte"),
        kw(&mut b, "case"),
        kw(&mut b, "catch"),
        kw(&mut b, "char"),
        kw(&mut b, "checked"),
        kw(&mut b, "class"),
        kw(&mut b, "const"),
        kw(&mut b, "continue"),
        kw(&mut b, "decimal"),
        kw(&mut b, "default"),
        kw(&mut b, "delegate"),
        kw(&mut b, "do"),
        kw(&mut b, "double"),
        kw(&mut b, "else"),
        kw(&mut b, "enum"),
        kw(&mut b, "event"),
        kw(&mut b, "explicit"),
        kw(&mut b, "extern"),
        kw(&mut b, "false"),
        kw(&mut b, "finally"),
        kw(&mut b, "fixed"),
        kw(&mut b, "float"),
        kw(&mut b, "for"),
        kw(&mut b, "foreach"),
        kw(&mut b, "goto"),
        kw(&mut b, "if"),
        kw(&mut b, "implicit"),
        kw(&mut b, "in"),
        kw(&mut b, "int"),
        kw(&mut b, "interface"),
        kw(&mut b, "internal"),
        kw(&mut b, "is"),
        kw(&mut b, "lock"),
        kw(&mut b, "long"),
        kw(&mut b, "namespace"),
        kw(&mut b, "new"),
        kw(&mut b, "null"),
        kw(&mut b, "object"),
        kw(&mut b, "operator"),
        kw(&mut b, "out"),
        kw(&mut b, "override"),
        kw(&mut b, "params"),
        kw(&mut b, "private"),
        kw(&mut b, "protected"),
        kw(&mut b, "public"),
        kw(&mut b, "readonly"),
        kw(&mut b, "ref"),
        kw(&mut b, "return"),
        kw(&mut b, "sbyte"),
        kw(&mut b, "sealed"),
        kw(&mut b, "short"),
        kw(&mut b, "sizeof"),
        kw(&mut b, "stackalloc"),
        kw(&mut b, "static"),
        kw(&mut b, "string"),
        kw(&mut b, "struct"),
        kw(&mut b, "switch"),
        kw(&mut b, "this"),
        kw(&mut b, "throw"),
        kw(&mut b, "true"),
        kw(&mut b, "try"),
        kw(&mut b, "typeof"),
        kw(&mut b, "uint"),
        kw(&mut b, "ulong"),
        kw(&mut b, "unchecked"),
        kw(&mut b, "unsafe"),
        kw(&mut b, "ushort"),
        kw(&mut b, "using"),
        kw(&mut b, "virtual"),
        kw(&mut b, "void"),
        kw(&mut b, "volatile"),
        kw(&mut b, "while"),
        kw(&mut b, "__makeref"),
        kw(&mut b, "__reftype"),
        kw(&mut b, "__refvalue"),
        kw(&mut b, "__arglist"),
    );

    // Contextual keywords.
    let (
        k_async,
        k_await,
        k_record,
        k_partial,
        k_yield,
        k_where,
        k_when,
        k_get,
        k_set,
        k_init,
        k_add,
        k_remove,
        k_global,
        k_with,
        k_and,
        k_or,
        k_not,
        k_file,
        k_scoped,
        k_required,
        k_from,
        k_select,
        k_group,
        k_into,
        k_orderby,
        k_join,
        k_let,
        k_on,
        k_equals,
        k_by,
        k_ascending,
        k_descending,
        k_extension,
    ) = (
        kw(&mut b, "async"),
        kw(&mut b, "await"),
        kw(&mut b, "record"),
        kw(&mut b, "partial"),
        kw(&mut b, "yield"),
        kw(&mut b, "where"),
        kw(&mut b, "when"),
        kw(&mut b, "get"),
        kw(&mut b, "set"),
        kw(&mut b, "init"),
        kw(&mut b, "add"),
        kw(&mut b, "remove"),
        kw(&mut b, "global"),
        kw(&mut b, "with"),
        kw(&mut b, "and"),
        kw(&mut b, "or"),
        kw(&mut b, "not"),
        kw(&mut b, "file"),
        kw(&mut b, "scoped"),
        kw(&mut b, "required"),
        kw(&mut b, "from"),
        kw(&mut b, "select"),
        kw(&mut b, "group"),
        kw(&mut b, "into"),
        kw(&mut b, "orderby"),
        kw(&mut b, "join"),
        kw(&mut b, "let"),
        kw(&mut b, "on"),
        kw(&mut b, "equals"),
        kw(&mut b, "by"),
        kw(&mut b, "ascending"),
        kw(&mut b, "descending"),
        kw(&mut b, "extension"),
    );

    // Punctuation & operators (keep `>` single-token so nested generics never collide with shifts).
    let (
        semi,
        dot,
        comma,
        colon,
        scope,
        lp,
        rp,
        lb,
        rb,
        ls,
        rs,
        assign,
        plus_eq,
        minus_eq,
        star_eq,
        slash_eq,
        percent_eq,
        amp_eq,
        pipe_eq,
        caret_eq,
        shl_eq,
        shr_eq,
        ushr_eq,
        q_q_eq,
        plus,
        minus,
        star,
        slash,
        percent,
        eq,
        neq,
        lt,
        gt,
        le,
        ge,
        shl,
        log_and,
        log_or,
        bit_and,
        bit_or,
        bit_xor,
        bang,
        tilde,
        question,
        question_dot,
        question_ls,
        question_question,
        arrow,
        ptr_arrow,
        plusplus,
        minusminus,
        dotdot,
    ) = (
        punct(&mut b, ";"),
        punct(&mut b, "."),
        punct(&mut b, ","),
        punct(&mut b, ":"),
        punct(&mut b, "::"),
        punct(&mut b, "("),
        punct(&mut b, ")"),
        punct(&mut b, "{"),
        punct(&mut b, "}"),
        punct(&mut b, "["),
        punct(&mut b, "]"),
        punct(&mut b, "="),
        punct(&mut b, "+="),
        punct(&mut b, "-="),
        punct(&mut b, "*="),
        punct(&mut b, "/="),
        punct(&mut b, "%="),
        punct(&mut b, "&="),
        punct(&mut b, "|="),
        punct(&mut b, "^="),
        punct(&mut b, "<<="),
        punct(&mut b, ">>="),
        punct(&mut b, ">>>="),
        punct(&mut b, "??="),
        punct(&mut b, "+"),
        punct(&mut b, "-"),
        punct(&mut b, "*"),
        punct(&mut b, "/"),
        punct(&mut b, "%"),
        punct(&mut b, "=="),
        punct(&mut b, "!="),
        punct(&mut b, "<"),
        punct(&mut b, ">"),
        punct(&mut b, "<="),
        punct(&mut b, ">="),
        punct(&mut b, "<<"),
        punct(&mut b, "&&"),
        punct(&mut b, "||"),
        punct(&mut b, "&"),
        punct(&mut b, "|"),
        punct(&mut b, "^"),
        punct(&mut b, "!"),
        punct(&mut b, "~"),
        punct(&mut b, "?"),
        b.terminal(
            "?.",
            Regex::choice([
                Regex::literal("?."),
                Regex::sequence([
                    Regex::byte(b'?'),
                    Regex::bytes(b" \t").zero_or_more(),
                    Regex::bytes(b"\r\n").one_or_more(),
                    Regex::bytes(b" \t\r\n").zero_or_more(),
                    Regex::byte(b'.'),
                ]),
            ]),
            false,
        ),
        punct(&mut b, "?["),
        punct(&mut b, "??"),
        punct(&mut b, "=>"),
        punct(&mut b, "->"),
        punct(&mut b, "++"),
        punct(&mut b, "--"),
        punct(&mut b, ".."),
    );

    let q_empty_brackets = b.terminal("?[]", Regex::literal("?[]"), false);
    let q_multi_rank = b.terminal(
        "?[,]",
        Regex::sequence([
            Regex::literal("?["),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::sequence([Regex::byte(b','), Regex::bytes(b" \t\r\n").zero_or_more()])
                .one_or_more(),
            Regex::byte(b']'),
        ]),
        false,
    );
    let empty_brackets = b.terminal(
        "[]",
        Regex::sequence([
            Regex::byte(b'['),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::byte(b']'),
        ]),
        false,
    );
    let multi_rank = b.terminal(
        "[,]",
        Regex::sequence([
            Regex::byte(b'['),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::sequence([Regex::byte(b','), Regex::bytes(b" \t\r\n").zero_or_more()])
                .one_or_more(),
            Regex::byte(b']'),
        ]),
        false,
    );
    let number = b.terminal("integer_literal", number(), true);
    let string = b.terminal("string_literal", string_literal(), true);
    let char_lit = b.terminal("character_literal", char_literal(), true);
    let raw_id = b.terminal("identifier", ident(), true);

    let nt = |b: &mut GrammarBuilder, s: &'static str| b.nonterminal(s, true);
    let nt_u = |b: &mut GrammarBuilder, s: &'static str| b.nonterminal(s, false);

    // Nonterminals (preserving all tested named node kinds).
    let file = nt(&mut b, "compilation_unit");
    let top_items = nt_u(&mut b, "top_items");
    let top_item = nt_u(&mut b, "top_item");
    let using_decl = nt(&mut b, "using_directive");
    let extern_alias = nt_u(&mut b, "extern_alias_directive");
    let id = nt_u(&mut b, "ident");
    let pat_id = nt_u(&mut b, "pat_ident");
    let stmt_id = nt_u(&mut b, "stmt_ident");
    let name = nt(&mut b, "qualified_name");
    let stmt_name = nt_u(&mut b, "stmt_qualified_name");
    let attributes = nt_u(&mut b, "attribute_sections");
    let attributes_ne = nt_u(&mut b, "attribute_sections_nonempty");
    let attribute_section = nt(&mut b, "attribute_section");
    let attribute_items = nt_u(&mut b, "attributes");
    let attribute = nt(&mut b, "attribute");
    let ns = nt(&mut b, "namespace_declaration");
    let ns_items = nt_u(&mut b, "namespace_members");
    let ty_decl = nt(&mut b, "type_declaration");
    let delegate_decl = nt(&mut b, "delegate_declaration");
    let mods = nt_u(&mut b, "modifiers");
    let mods_ne = nt_u(&mut b, "modifiers_nonempty");
    let modifier = nt_u(&mut b, "modifier");
    let type_params = nt(&mut b, "type_parameters");
    let type_param_list = nt_u(&mut b, "type_parameter_list");
    let type_param = nt_u(&mut b, "type_parameter");
    let opt_type_params = nt_u(&mut b, "opt_type_params");
    let where_clauses = nt_u(&mut b, "where_clauses");
    let where_clause = nt_u(&mut b, "where_clause");
    let constraints = nt_u(&mut b, "constraints");
    let constraint = nt_u(&mut b, "constraint");
    let bases = nt(&mut b, "base_list");
    let base_items = nt_u(&mut b, "base_types");
    let base_ty = nt(&mut b, "base_type");
    let base_args = nt(&mut b, "base_type_arguments");
    let class_body = nt(&mut b, "class_body");
    let members = nt_u(&mut b, "members");
    let member = nt_u(&mut b, "member_declaration");
    let member_core = nt_u(&mut b, "member_core");
    let constructor = nt(&mut b, "constructor_declaration");
    let destructor = nt(&mut b, "destructor_declaration");
    let method = nt(&mut b, "method_declaration");
    let top_method = nt(&mut b, "local_function_declaration");
    let operator_decl = nt(&mut b, "operator_declaration");
    let property = nt(&mut b, "property_declaration");
    let indexer = nt(&mut b, "indexer_declaration");
    let accessors = nt(&mut b, "accessor_list");
    let accessor_items = nt_u(&mut b, "accessors");
    let accessor = nt(&mut b, "accessor_declaration");
    let field = nt(&mut b, "field_declaration");
    let event = nt(&mut b, "event_declaration");
    let vars = nt_u(&mut b, "variable_declarators");
    let var_decl = nt(&mut b, "variable_declarator");
    let enum_members = nt_u(&mut b, "enum_members");
    let enum_member = nt_u(&mut b, "enum_member");
    let params = nt(&mut b, "parameter_list");
    let param_items = nt_u(&mut b, "parameters");
    let param = nt(&mut b, "parameter");
    let bracket_params = nt_u(&mut b, "bracket_parameter_list");
    let predefined_ty = nt_u(&mut b, "predefined_type");
    let ty = nt(&mut b, "type");
    let base_non_null_ty = nt_u(&mut b, "base_non_null_type");
    let nullable_ty = nt(&mut b, "nullable_type");
    let member_ty = nt(&mut b, "member_type");
    let member_non_null_ty = nt_u(&mut b, "member_non_null_type");
    let nullable_member_ty = nt(&mut b, "nullable_member_type");
    let type_args = nt_u(&mut b, "type_arguments");
    let type_arg_list = nt_u(&mut b, "type_argument_list");
    let rank_spec = nt_u(&mut b, "rank_specifier");
    let rank_specs = nt_u(&mut b, "rank_specifiers");
    let tuple_ty = nt_u(&mut b, "tuple_type");
    let tuple_elems = nt_u(&mut b, "tuple_elements");
    let tuple_elem = nt_u(&mut b, "tuple_element");
    let tuple_lit_items = nt_u(&mut b, "tuple_lit_items");

    let stmt_block = nt(&mut b, "block");
    let stmts = nt_u(&mut b, "statements");
    let stmt = nt_u(&mut b, "statement");
    let simple_stmt = nt_u(&mut b, "simple_statement");
    let closed_stmt = nt_u(&mut b, "closed_statement");
    let open_stmt = nt_u(&mut b, "open_statement");
    let closed_if = nt(&mut b, "if_statement");
    let open_if = nt(&mut b, "open_if_statement");
    let expr_stmt = nt(&mut b, "expression_statement");
    let local = nt(&mut b, "local_declaration");
    let ret = nt(&mut b, "return_statement");
    let throw_stmt = nt(&mut b, "throw_statement");
    let jump_stmt = nt(&mut b, "jump_statement");
    let condition = nt(&mut b, "condition");

    let expr = nt(&mut b, "expression");
    let assign_expr = nt(&mut b, "assignment_expression");
    let lambda = nt(&mut b, "lambda_expression");
    let conditional = nt(&mut b, "conditional_expression");
    let null_coalesce = nt_u(&mut b, "null_coalescing_expression");
    let logical_or = nt(&mut b, "logical_or_expression");
    let logical_and = nt(&mut b, "logical_and_expression");
    let bitwise_or = nt(&mut b, "bitwise_or_expression");
    let bitwise_xor = nt_u(&mut b, "bitwise_xor_expression");
    let bitwise_and = nt_u(&mut b, "bitwise_and_expression");
    let equality = nt(&mut b, "equality_expression");
    let relational_io = nt_u(&mut b, "relational_io_expression");
    let relational = nt(&mut b, "relational_expression");
    let shift_expr = nt_u(&mut b, "shift_expression");
    let additive = nt(&mut b, "additive_expression");
    let multiplicative = nt(&mut b, "multiplicative_expression");
    let switch_with = nt_u(&mut b, "switch_with_expression");
    let range_expr = nt_u(&mut b, "range_expression");
    let unary = nt(&mut b, "unary_expression");
    let unary_not_pm = nt_u(&mut b, "unary_not_pm");
    let postfix = nt(&mut b, "postfix_expression");
    let expr_postfix = nt_u(&mut b, "expr_postfix");
    let conditional_access = nt(&mut b, "conditional_access_expression");
    let primary = nt_u(&mut b, "primary_expression");
    let args = nt(&mut b, "argument_list");
    let arg_items = nt_u(&mut b, "arguments");
    let arg = nt_u(&mut b, "argument");
    let initializer = nt_u(&mut b, "initializer");
    let init_items = nt_u(&mut b, "initializer_items");
    let init_item = nt_u(&mut b, "initializer_item");
    let pattern = nt_u(&mut b, "pattern");
    let pat_or = nt_u(&mut b, "or_pattern");
    let pat_and = nt_u(&mut b, "and_pattern");
    let pat_not = nt_u(&mut b, "not_pattern");
    let pat_atom = nt_u(&mut b, "pattern_atom");
    let query_expr = nt_u(&mut b, "query_expression");

    // Identifier classes:
    // - `non_linq_id`: excludes declaration-leading modifiers, pattern combinators, and LINQ clause keywords.
    // - `stmt_id`: adds LINQ clause keywords + `and`/`or`/`when` + `yield` for normal expressions/statements.
    // - `pat_id`: excludes `and`/`or`/`when` and LINQ clause keywords so `x is int or string` and `from a in s where a is int select a` never conflict.
    // - `id`: includes every contextual keyword (safe after `.`, types, `:`, etc.).
    let non_linq_id = nt_u(&mut b, "non_linq_ident");
    for tok in [raw_id, k_get, k_set, k_init, k_add, k_remove, k_yield] {
        b.production(non_linq_id, [tok]);
    }
    let p_non_linq_file = b.production_id(non_linq_id, [k_file]);
    let linq_id = nt_u(&mut b, "linq_ident");
    let linq_id_rules: Vec<_> = [
        k_where,
        k_select,
        k_group,
        k_into,
        k_orderby,
        k_join,
        k_let,
        k_on,
        k_equals,
        k_by,
        k_ascending,
        k_descending,
    ]
    .into_iter()
    .map(|tok| (tok, b.production_id(linq_id, [tok])))
    .collect();
    b.production(stmt_id, [non_linq_id]);
    b.production(stmt_id, [linq_id]);
    for tok in [k_and, k_or, k_when, k_required, k_extension] {
        b.production(stmt_id, [tok]);
    }
    b.production(pat_id, [non_linq_id]);
    b.production(pat_id, [linq_id]);
    for tok in [
        k_async,
        k_await,
        k_record,
        k_partial,
        k_global,
        k_required,
        k_scoped,
        k_extension,
    ] {
        b.production(pat_id, [tok]);
    }
    let pat_desig_id = nt_u(&mut b, "pat_desig_ident");
    b.production(pat_desig_id, [pat_id]);
    b.production(pat_desig_id, [k_not]);
    b.production(id, [pat_id]);
    for tok in [k_and, k_or, k_when, k_from, k_not] {
        b.production(id, [tok]);
    }
    let p_id_with = b.production_id(id, [k_with]);

    // Predefined types.
    for p in [
        k_bool, k_byte, k_sbyte, k_char, k_decimal, k_double, k_float, k_int, k_uint, k_long,
        k_ulong, k_object, k_short, k_ushort, k_string,
    ] {
        b.production(predefined_ty, [p]);
    }

    // Qualified names:
    // - `name` accepts any `id` (safe in class bodies, namespaces, usings, base lists, casts, etc.).
    // - `stmt_name` starts with `stmt_id` (or `global::id`), preventing conflicts at statement/expr start.
    b.production(name, [id]);
    b.production(name, [id, scope, id]);
    b.production(name, [name, dot, id]);

    b.production(stmt_name, [stmt_id]);
    b.production(stmt_name, [k_global, scope, id]);
    b.production(stmt_name, [stmt_id, scope, id]);
    b.production(stmt_name, [stmt_name, dot, id]);

    let gen_name = nt_u(&mut b, "generic_name");
    b.production(gen_name, [name, type_args]);
    b.production(gen_name, [gen_name, dot, id]);
    b.production(gen_name, [gen_name, dot, id, type_args]);

    let stmt_gen_name = nt_u(&mut b, "stmt_generic_name");
    b.production(stmt_gen_name, [stmt_name, type_args]);
    let p_stmt_gen_dot = b.production_id(stmt_gen_name, [stmt_gen_name, dot, id]);
    b.production(stmt_gen_name, [stmt_gen_name, dot, id, type_args]);

    let type_name = nt_u(&mut b, "type_name");
    b.production(type_name, [name]);
    b.production(type_name, [gen_name]);

    let stmt_type_name = nt_u(&mut b, "stmt_type_name");
    let p_stmt_type_name = b.production_id(stmt_type_name, [stmt_name]);
    let p_stmt_type_name_gen = b.production_id(stmt_type_name, [stmt_gen_name]);

    // Rank specifiers (`q_rank_spec` handles nullable-element array suffixes `?[]` and `?[,]`).
    let q_rank_spec = nt_u(&mut b, "q_rank_specifier");
    b.production(q_rank_spec, [q_empty_brackets]);
    b.production(q_rank_spec, [q_multi_rank]);
    b.production(rank_spec, [empty_brackets]);
    b.production(rank_spec, [multi_rank]);
    b.production(rank_specs, [rank_spec]);
    b.production(rank_specs, [rank_specs, rank_spec]);

    // Type arguments (`<T, U>`, empty `<>`, and open unbound `<,>`).
    let p_type_args_empty = b.production_id(type_args, [lt, gt]);
    let p_type_args_list = b.production_id(type_args, [lt, type_arg_list, gt]);
    let commas = nt_u(&mut b, "unbound_commas");
    b.production(commas, [comma]);
    b.production(commas, [commas, comma]);
    let p_type_args_unbound = b.production_id(type_args, [lt, commas, gt]);
    b.production(type_arg_list, [ty]);
    b.production(type_arg_list, [attributes_ne, id]);
    b.production(type_arg_list, [type_arg_list, comma, ty]);
    b.production(type_arg_list, [type_arg_list, comma, attributes_ne, id]);

    // Tuple types `(int a, string b)` / `(int, string)`.
    b.production(tuple_ty, [lp, tuple_elems, rp]);
    b.production(tuple_elems, [tuple_elem, comma, tuple_elem]);
    b.production(tuple_elems, [tuple_elems, comma, tuple_elem]);
    b.production(tuple_elem, [ty]);
    b.production(tuple_elem, [ty, id]);

    // Function pointer types `delegate*<in string, ref readonly int, void>`.
    let fn_ptr_arg = nt_u(&mut b, "fn_ptr_arg");
    let fn_ptr_args = nt_u(&mut b, "fn_ptr_args");
    b.production(fn_ptr_arg, [ty]);
    b.production(fn_ptr_arg, [k_in, ty]);
    b.production(fn_ptr_arg, [k_out, ty]);
    b.production(fn_ptr_arg, [k_ref, ty]);
    b.production(fn_ptr_arg, [k_ref, k_readonly, ty]);
    b.production(fn_ptr_args, [fn_ptr_arg]);
    b.production(fn_ptr_args, [fn_ptr_args, comma, fn_ptr_arg]);
    let fn_ptr_ty = nt_u(&mut b, "fn_ptr_type");
    b.production(fn_ptr_ty, [k_delegate, star, lt, fn_ptr_args, gt]);
    b.production(fn_ptr_ty, [k_delegate, star, id, lt, fn_ptr_args, gt]);
    b.production(
        fn_ptr_ty,
        [k_delegate, star, id, ls, arg_items, rs, lt, fn_ptr_args, gt],
    );

    // General types:
    // - `non_tuple_ty` (with `nullable_type`) omits leading `(T, U)` so it never collides with `(a, b)` tuple literals on `,`.
    // - `ty` adds `tuple_ty` for type-only contexts (params, type args, typeof, sizeof, default, foreach, catch, fixed, aliases).
    let non_tuple_base_ty = nt_u(&mut b, "non_tuple_base_type");
    let non_tuple_ty = nt_u(&mut b, "non_tuple_type");
    let type_ident_rule = b.production_id(non_tuple_base_ty, [stmt_type_name]);
    b.production(non_tuple_base_ty, [predefined_ty]);
    b.production(non_tuple_base_ty, [k_void]);
    b.production(non_tuple_base_ty, [fn_ptr_ty]);
    b.production(non_tuple_base_ty, [non_tuple_base_ty, rank_spec]);
    b.production(non_tuple_base_ty, [non_tuple_base_ty, q_rank_spec]);
    b.production(non_tuple_base_ty, [non_tuple_base_ty, star]);
    b.production(non_tuple_base_ty, [nullable_ty, rank_spec]);
    b.production(non_tuple_base_ty, [nullable_ty, q_rank_spec]);
    b.production(non_tuple_base_ty, [nullable_ty, star]);
    let p_nullable_ty = b.production_id(nullable_ty, [non_tuple_base_ty, question]);
    let p_non_tuple_ty_base = b.production_id(non_tuple_ty, [non_tuple_base_ty]);
    b.allow_conflict(p_nullable_ty, p_non_tuple_ty_base, question);
    b.production(non_tuple_ty, [nullable_ty]);

    let tuple_base_ty = nt_u(&mut b, "tuple_base_type");
    let nullable_tuple_ty = nt_u(&mut b, "nullable_tuple_type");
    b.production(tuple_base_ty, [tuple_ty]);
    b.production(tuple_base_ty, [tuple_base_ty, rank_spec]);
    b.production(tuple_base_ty, [tuple_base_ty, q_rank_spec]);
    b.production(tuple_base_ty, [tuple_base_ty, star]);
    b.production(tuple_base_ty, [nullable_tuple_ty, rank_spec]);
    b.production(tuple_base_ty, [nullable_tuple_ty, q_rank_spec]);
    b.production(tuple_base_ty, [nullable_tuple_ty, star]);
    let p_nullable_tuple_ty = b.production_id(nullable_tuple_ty, [tuple_base_ty, question]);
    let p_ty_tuple = b.production_id(ty, [tuple_base_ty]);
    b.allow_conflict(p_nullable_tuple_ty, p_ty_tuple, question);

    b.production(base_non_null_ty, [non_tuple_base_ty]);
    b.production(base_non_null_ty, [tuple_base_ty]);
    b.production(ty, [non_tuple_ty]);
    b.production(ty, [nullable_tuple_ty]);

    // Member-start names exclude contextual member modifiers (`async`, `partial`, `file`, `scoped`, `required`, `record`)
    // so `public async Task M()` never conflicts with a type/constructor literally named `async`.
    let member_start_id = nt_u(&mut b, "member_start_ident");
    b.production(member_start_id, [non_linq_id]);
    b.production(member_start_id, [linq_id]);
    for tok in [k_and, k_or, k_when, k_from, k_not, k_await, k_global] {
        b.production(member_start_id, [tok]);
    }
    let member_start_name = nt_u(&mut b, "member_start_name");
    b.production(member_start_name, [member_start_id]);
    b.production(member_start_name, [member_start_id, scope, id]);
    b.production(member_start_name, [member_start_name, dot, id]);
    let member_start_gen = nt_u(&mut b, "member_start_gen");
    b.production(member_start_gen, [member_start_name, type_args]);
    b.production(member_start_gen, [member_start_gen, dot, id]);
    b.production(member_start_gen, [member_start_gen, dot, id, type_args]);
    let member_start_type_name = nt_u(&mut b, "member_start_type_name");
    b.production(member_start_type_name, [member_start_name]);
    b.production(member_start_type_name, [member_start_gen]);

    // Member types (`member_ty` with `nullable_member_type` for class body members).
    b.production(member_non_null_ty, [member_start_type_name]);
    b.production(member_non_null_ty, [predefined_ty]);
    b.production(member_non_null_ty, [k_void]);
    b.production(member_non_null_ty, [tuple_ty]);
    b.production(member_non_null_ty, [fn_ptr_ty]);
    b.production(member_non_null_ty, [member_non_null_ty, rank_spec]);
    b.production(member_non_null_ty, [member_non_null_ty, q_rank_spec]);
    b.production(member_non_null_ty, [member_non_null_ty, star]);
    b.production(member_non_null_ty, [nullable_member_ty, rank_spec]);
    b.production(member_non_null_ty, [nullable_member_ty, q_rank_spec]);
    b.production(member_non_null_ty, [nullable_member_ty, star]);
    b.production(nullable_member_ty, [member_non_null_ty, question]);
    b.production(member_ty, [member_non_null_ty]);
    b.production(member_ty, [nullable_member_ty]);

    let pp_hdr_group =
        |b: &mut GrammarBuilder, label: &'static str, item: ironoak_grammar::Symbol| {
            let head = b.nonterminal(format!("{label}_head"), false);
            let group = b.nonterminal(label, false);
            b.production(head, [pp_if, item]);
            b.production(head, [head, pp_elif, item]);
            b.production(head, [pp_if, group]);
            b.production(head, [head, pp_elif, group]);
            b.production(group, [head, pp_endif]);
            b.production(group, [head, pp_else, item, pp_endif]);
            b.production(group, [head, pp_else, group, pp_endif]);
            group
        };
    let pp_group = |b: &mut GrammarBuilder, label: &'static str, item: ironoak_grammar::Symbol| {
        let head = b.nonterminal(format!("{label}_head"), false);
        b.production(head, [pp_if, item]);
        b.production(head, [head, pp_elif, item]);
        let group = b.nonterminal(label, false);
        b.production(group, [head, pp_endif]);
        b.production(group, [head, pp_else, item, pp_endif]);
        group
    };
    let pp_opt_group =
        |b: &mut GrammarBuilder, label: &'static str, item_ne: ironoak_grammar::Symbol| {
            let head = b.nonterminal(format!("{label}_head"), false);
            b.production(head, [pp_if]);
            b.production(head, [pp_if, item_ne]);
            b.production(head, [head, pp_elif]);
            b.production(head, [head, pp_elif, item_ne]);
            let group = b.nonterminal(label, false);
            b.production(group, [head, pp_endif]);
            b.production(group, [head, pp_else, pp_endif]);
            b.production(group, [head, pp_else, item_ne, pp_endif]);
            group
        };

    // Attributes: `[Attr]`, `[assembly: A, B()]`, `[return: NotNull]`, `[Theory,]`.
    let attr_target = nt_u(&mut b, "attr_target");
    b.production(attr_target, [id, colon]);
    b.production(attr_target, [k_return, colon]);
    b.production(attr_target, [k_event, colon]);
    let pp_attr_sections = pp_group(&mut b, "pp_attribute_sections", attributes_ne);
    b.production(attributes, []);
    b.production(attributes, [attributes_ne]);
    b.production(attributes_ne, [attribute_section]);
    b.production(attributes_ne, [pp_attr_sections]);
    b.production(attributes_ne, [attributes_ne, attribute_section]);
    b.production(attributes_ne, [attributes_ne, pp_attr_sections]);
    b.production(attribute_section, [ls, attribute_items, rs]);
    b.production(attribute_section, [ls, attribute_items, comma, rs]);
    b.production(attribute_section, [ls, attr_target, attribute_items, rs]);
    b.production(
        attribute_section,
        [ls, attr_target, attribute_items, comma, rs],
    );
    b.production(attribute_items, [attribute]);
    b.production(attribute_items, [attribute_items, comma, attribute]);
    b.production(attribute, [type_name]);
    b.production(attribute, [type_name, args]);

    // Modifiers:
    // - `mods` / `mods_ne`: full class/member modifiers (including `new`, `extern`, `override`, etc.).
    // - `top_mods_ne`: top-level & local modifiers (excluding `new`, `extern`, `override`, `virtual`, `abstract`, `sealed`, `volatile`, `required` so `new (...)` and `extern alias` never collide!).
    let top_mod = nt_u(&mut b, "top_modifier");
    let top_mods_ne = nt_u(&mut b, "top_modifiers_nonempty");
    for m in [
        k_public,
        k_private,
        k_protected,
        k_internal,
        k_static,
        k_partial,
        k_readonly,
        k_const,
        k_async,
        k_unsafe,
        k_ref,
    ] {
        b.production(top_mod, [m]);
    }
    let top_type_only_mod = nt_u(&mut b, "top_type_only_modifier");
    for m in [k_abstract, k_sealed] {
        b.production(top_type_only_mod, [m]);
    }
    b.production(top_mods_ne, [top_mod]);
    b.production(top_mods_ne, [top_mods_ne, top_mod]);
    b.production(top_mods_ne, [top_type_only_mod]);
    b.production(top_mods_ne, [top_mods_ne, top_type_only_mod]);

    for m in [
        k_public,
        k_private,
        k_protected,
        k_internal,
        k_static,
        k_partial,
        k_abstract,
        k_sealed,
        k_readonly,
        k_const,
        k_override,
        k_virtual,
        k_async,
        k_extern,
        k_unsafe,
        k_volatile,
        k_new,
        k_ref,
        k_required,
        k_fixed,
    ] {
        b.production(modifier, [m]);
    }
    let pp_mods_opt = pp_opt_group(&mut b, "pp_mods_opt", mods_ne);
    b.production(mods, []);
    b.production(mods, [mods_ne]);
    b.production(mods_ne, [modifier]);
    b.production(mods_ne, [mods_ne, modifier]);
    b.production(mods_ne, [mods_ne, pp_mods_opt]);

    // Top-level compilation unit.
    let ty_decl_bare = nt_u(&mut b, "type_declaration_bare");
    let delegate_bare = nt_u(&mut b, "delegate_declaration_bare");
    let member_ty_decl = nt_u(&mut b, "member_type_declaration");
    let member_delegate_decl = nt_u(&mut b, "member_delegate_declaration");
    let top_items_ne = nt_u(&mut b, "top_items_ne");
    b.production(top_items_ne, [top_item]);
    b.production(top_items_ne, [top_items_ne, top_item]);
    let pp_top_items = pp_opt_group(&mut b, "pp_top_items", top_items_ne);
    b.production(top_items_ne, [pp_top_items]);
    b.production(top_items_ne, [top_items_ne, pp_top_items]);
    b.production(file, [top_items]);
    b.production(top_items, []);
    b.production(top_items, [top_items_ne]);
    b.production(top_item, [using_decl]);
    b.production(top_item, [extern_alias]);
    b.production(top_item, [ns]);
    b.production(top_item, [attribute_section]);
    b.production(top_item, [ty_decl]);
    b.production(top_item, [delegate_decl]);
    b.production(top_item, [stmt]);

    // Using directives & extern aliases.
    b.production(extern_alias, [k_extern, id, id, semi]);
    b.production(using_decl, [k_using, stmt_type_name, semi]);
    b.production(using_decl, [k_using, k_static, type_name, semi]);
    b.production(using_decl, [k_using, id, assign, ty, semi]);
    b.production(using_decl, [k_global, k_using, type_name, semi]);
    b.production(using_decl, [k_global, k_using, k_static, type_name, semi]);
    b.production(using_decl, [k_global, k_using, id, assign, ty, semi]);

    // Namespace declarations (block-scoped and file-scoped `namespace A.B;`).
    let ns_header = nt_u(&mut b, "namespace_header");
    b.production(ns_header, [k_namespace, name]);
    let pp_ns_header = pp_hdr_group(&mut b, "pp_namespace_header", ns_header);
    let ns_items_ne = nt_u(&mut b, "namespace_members_ne");
    let pp_ns_items = pp_opt_group(&mut b, "pp_namespace_members", ns_items_ne);
    b.production(ns, [k_namespace, name, lb, ns_items, rb]);
    b.production(ns, [k_namespace, name, semi]);
    b.production(ns, [pp_ns_header, lb, ns_items, rb]);
    b.production(ns, [pp_ns_header, semi]);
    b.production(ns_items, []);
    b.production(ns_items, [ns_items_ne]);
    b.production(ns_items_ne, [pp_ns_items]);
    b.production(ns_items_ne, [ns_items_ne, pp_ns_items]);
    b.production(ns_items_ne, [semi]);
    b.production(ns_items_ne, [ns_items_ne, semi]);
    b.production(ns_items_ne, [using_decl]);
    b.production(ns_items_ne, [ns_items_ne, using_decl]);
    b.production(ns_items_ne, [extern_alias]);
    b.production(ns_items_ne, [ns_items_ne, extern_alias]);
    b.production(ns_items_ne, [ns]);
    b.production(ns_items_ne, [ns_items_ne, ns]);
    b.production(ns_items_ne, [ty_decl]);
    b.production(ns_items_ne, [ns_items_ne, ty_decl]);
    b.production(ns_items_ne, [attributes_ne, ty_decl]);
    b.production(ns_items_ne, [ns_items_ne, attributes_ne, ty_decl]);
    b.production(ns_items_ne, [delegate_decl]);
    b.production(ns_items_ne, [ns_items_ne, delegate_decl]);
    b.production(ns_items_ne, [attributes_ne, delegate_decl]);
    b.production(ns_items_ne, [ns_items_ne, attributes_ne, delegate_decl]);

    // Type parameters & `where` constraints.
    b.production(opt_type_params, []);
    b.production(opt_type_params, [type_params]);
    b.production(type_params, [lt, type_param_list, gt]);
    b.production(type_param_list, [type_param]);
    b.production(type_param_list, [type_param_list, comma, type_param]);
    let variance_kw = nt_u(&mut b, "variance_keyword");
    b.production(variance_kw, [k_in]);
    b.production(variance_kw, [k_out]);
    let pp_variance = pp_opt_group(&mut b, "pp_variance", variance_kw);
    b.production(type_param, [attributes, id]);
    b.production(type_param, [attributes, k_in, id]);
    b.production(type_param, [attributes, k_out, id]);
    b.production(type_param, [pp_variance, id]);
    b.production(type_param, [attributes_ne, pp_variance, id]);

    b.production(where_clauses, []);
    b.production(where_clauses, [where_clauses, where_clause]);
    b.production(where_clause, [k_where, id, colon, constraints]);
    b.production(constraints, [constraint]);
    b.production(constraints, [constraints, comma, constraint]);
    b.production(constraint, [ty]);
    b.production(constraint, [k_class]);
    b.production(constraint, [k_class, question]);
    b.production(constraint, [k_struct]);
    b.production(constraint, [k_default]);
    b.production(constraint, [k_new, lp, rp]);
    b.production(constraint, [id, k_ref, k_struct]);

    // Base lists (`: Base<T>, IWorker`, plus primary constructor base call `: Base(a, b)`).
    let base_gen_tail = nt_u(&mut b, "base_gen_tail");
    b.production(base_gen_tail, [dot, id]);
    b.production(base_gen_tail, [dot, id, lt, base_args, gt]);
    b.production(base_gen_tail, [base_gen_tail, dot, id]);
    b.production(base_gen_tail, [base_gen_tail, dot, id, lt, base_args, gt]);
    let base_comma_items = nt_u(&mut b, "base_comma_items");
    b.production(base_comma_items, [comma, base_ty]);
    b.production(base_comma_items, [base_comma_items, comma, base_ty]);
    let pp_base_comma_items = pp_opt_group(&mut b, "pp_base_comma_items", base_comma_items);
    let base_ty_comma = nt_u(&mut b, "base_ty_comma");
    b.production(base_ty_comma, [base_ty, comma]);
    b.production(base_ty_comma, [base_ty_comma, base_ty, comma]);
    let pp_base_prefix_items = pp_group(&mut b, "pp_base_prefix_items", base_ty_comma);
    let base_colon_items = nt_u(&mut b, "base_colon_items");
    b.production(base_colon_items, [colon, base_items]);
    let pp_base_colon_items = pp_opt_group(&mut b, "pp_base_colon_items", base_colon_items);
    b.production(bases, []);
    b.production(bases, [colon, base_items]);
    b.production(bases, [pp_base_colon_items]);
    b.production(base_items, [base_ty]);
    b.production(base_items, [pp_base_prefix_items, base_ty]);
    b.production(base_items, [base_items, comma, base_ty]);
    b.production(
        base_items,
        [base_items, comma, pp_base_prefix_items, base_ty],
    );
    b.production(base_items, [base_items, pp_base_comma_items]);
    b.production(base_ty, [name]);
    b.production(base_ty, [name, lt, base_args, gt]);
    b.production(base_ty, [name, lt, base_args, gt, base_gen_tail]);
    b.production(base_ty, [predefined_ty]);
    b.production(base_ty, [base_ty, question]);
    b.production(base_ty, [base_ty, rank_spec]);
    b.production(base_ty, [base_ty, q_rank_spec]);
    b.production(base_ty, [name, args]);
    b.production(base_ty, [name, lt, base_args, gt, args]);
    b.production(base_ty, [name, lt, base_args, gt, base_gen_tail, args]);
    b.production(base_args, [base_ty]);
    b.production(base_args, [tuple_ty]);
    b.production(base_args, [base_args, comma, base_ty]);
    b.production(base_args, [base_args, comma, tuple_ty]);

    // Type declarations (`ty_decl` = `[mods, ty_decl_bare]` inside namespaces/classes).
    let opt_primary_params = nt_u(&mut b, "opt_primary_params");
    b.production(opt_primary_params, []);
    b.production(opt_primary_params, [params]);
    let type_body = nt_u(&mut b, "type_body");
    b.production(type_body, [class_body]);
    b.production(type_body, [semi]);

    let ty_decl_bare_hdr = nt_u(&mut b, "type_declaration_bare_header");
    for tk in [k_class, k_interface, k_struct] {
        b.production(
            ty_decl_bare_hdr,
            [
                tk,
                id,
                opt_type_params,
                opt_primary_params,
                bases,
                where_clauses,
            ],
        );
        b.production(
            ty_decl_bare,
            [
                tk,
                id,
                opt_type_params,
                opt_primary_params,
                bases,
                where_clauses,
                type_body,
            ],
        );
    }
    b.production(
        ty_decl_bare_hdr,
        [
            k_record,
            id,
            opt_type_params,
            opt_primary_params,
            bases,
            where_clauses,
        ],
    );
    b.production(
        ty_decl_bare,
        [
            k_record,
            id,
            opt_type_params,
            opt_primary_params,
            bases,
            where_clauses,
            type_body,
        ],
    );
    for rk in [k_class, k_struct] {
        b.production(
            ty_decl_bare_hdr,
            [
                k_record,
                rk,
                id,
                opt_type_params,
                opt_primary_params,
                bases,
                where_clauses,
            ],
        );
        b.production(
            ty_decl_bare,
            [
                k_record,
                rk,
                id,
                opt_type_params,
                opt_primary_params,
                bases,
                where_clauses,
                type_body,
            ],
        );
    }

    // Enum declarations.
    let opt_enum_base = nt_u(&mut b, "opt_enum_base");
    b.production(opt_enum_base, []);
    b.production(opt_enum_base, [colon, ty]);
    b.production(ty_decl_bare, [k_enum, id, opt_enum_base, lb, rb]);
    b.production(
        ty_decl_bare,
        [k_enum, id, opt_enum_base, lb, enum_members, rb],
    );
    b.production(ty_decl_bare, [k_enum, id, opt_enum_base, semi]);
    let enum_members_nocomma = nt_u(&mut b, "enum_members_nocomma");
    let enum_pp_branch = nt_u(&mut b, "enum_pp_branch");
    b.production(enum_members_nocomma, [enum_member]);
    b.production(
        enum_members_nocomma,
        [enum_members_nocomma, comma, enum_member],
    );
    b.production(enum_pp_branch, [enum_members_nocomma]);
    b.production(enum_pp_branch, [enum_members_nocomma, comma]);
    let pp_enum_entries = pp_opt_group(&mut b, "pp_enum_entries", enum_pp_branch);
    let enum_member_comma = nt_u(&mut b, "enum_member_comma");
    b.production(enum_member_comma, [enum_member, comma]);
    let enum_member_seq = nt_u(&mut b, "enum_member_seq");
    b.production(enum_member_seq, [enum_member_comma]);
    b.production(enum_member_seq, [pp_enum_entries]);
    b.production(enum_member_seq, [enum_member_seq, enum_member_comma]);
    b.production(enum_member_seq, [enum_member_seq, pp_enum_entries]);
    b.production(enum_members, [enum_member]);
    b.production(enum_members, [enum_member_seq]);
    b.production(enum_members, [enum_member_seq, enum_member]);
    b.production(enum_member, [attributes, id]);
    b.production(enum_member, [attributes, id, assign, expr]);

    let file_mod = nt_u(&mut b, "file_modifier");
    let file_mods_ne = nt_u(&mut b, "file_modifiers_nonempty");
    for m in [k_static, k_abstract, k_sealed, k_readonly, k_unsafe, k_ref] {
        b.production(file_mod, [m]);
    }
    b.production(file_mods_ne, [file_mod]);
    b.production(file_mods_ne, [file_mods_ne, file_mod]);

    let file_ty_decl_bare = nt_u(&mut b, "file_type_declaration_bare");
    for tk in [k_class, k_interface, k_struct] {
        b.production(
            file_ty_decl_bare,
            [
                tk,
                id,
                opt_type_params,
                opt_primary_params,
                bases,
                where_clauses,
                type_body,
            ],
        );
    }
    let p_file_record = b.production_id(
        file_ty_decl_bare,
        [
            k_record,
            id,
            opt_type_params,
            opt_primary_params,
            bases,
            where_clauses,
            type_body,
        ],
    );
    for rk in [k_class, k_struct] {
        let p_frk = b.production_id(
            file_ty_decl_bare,
            [
                k_record,
                rk,
                id,
                opt_type_params,
                opt_primary_params,
                bases,
                where_clauses,
                type_body,
            ],
        );
        b.allow_conflict(p_non_linq_file, p_frk, k_record);
    }
    b.allow_conflict(p_non_linq_file, p_file_record, k_record);
    b.production(file_ty_decl_bare, [k_enum, id, opt_enum_base, lb, rb]);
    b.production(
        file_ty_decl_bare,
        [k_enum, id, opt_enum_base, lb, enum_members, rb],
    );
    b.production(file_ty_decl_bare, [k_enum, id, opt_enum_base, semi]);

    let ty_decl_hdr = nt_u(&mut b, "type_declaration_header");
    b.production(ty_decl_hdr, [ty_decl_bare_hdr]);
    b.production(ty_decl_hdr, [top_mods_ne, ty_decl_bare_hdr]);
    let pp_ty_decl_hdr = pp_hdr_group(&mut b, "pp_type_declaration_header", ty_decl_hdr);
    let member_ty_decl_hdr = nt_u(&mut b, "member_type_declaration_header");
    b.production(member_ty_decl_hdr, [mods, ty_decl_bare_hdr]);
    let pp_member_ty_decl_hdr = pp_hdr_group(
        &mut b,
        "pp_member_type_declaration_header",
        member_ty_decl_hdr,
    );
    b.production(ty_decl, [ty_decl_bare]);
    b.production(ty_decl, [top_mods_ne, ty_decl_bare]);
    b.production(ty_decl, [pp_ty_decl_hdr, type_body]);
    b.production(ty_decl, [k_file, file_ty_decl_bare]);
    b.production(ty_decl, [k_file, file_mods_ne, ty_decl_bare]);
    b.production(ty_decl, [top_mods_ne, k_file, file_ty_decl_bare]);
    b.production(ty_decl, [top_mods_ne, k_file, file_mods_ne, ty_decl_bare]);
    b.production(member_ty_decl, [mods, ty_decl_bare]);
    b.production(member_ty_decl, [pp_member_ty_decl_hdr, type_body]);

    // Delegate declarations.
    b.production(
        delegate_bare,
        [
            k_delegate,
            member_ty,
            id,
            opt_type_params,
            params,
            where_clauses,
            semi,
        ],
    );
    b.production(
        delegate_bare,
        [
            k_delegate,
            k_ref,
            member_ty,
            id,
            opt_type_params,
            params,
            where_clauses,
            semi,
        ],
    );
    b.production(
        delegate_bare,
        [
            k_delegate,
            k_ref,
            k_readonly,
            member_ty,
            id,
            opt_type_params,
            params,
            where_clauses,
            semi,
        ],
    );
    b.production(delegate_decl, [delegate_bare]);
    b.production(delegate_decl, [top_mods_ne, delegate_bare]);
    b.production(delegate_decl, [k_file, delegate_bare]);
    b.production(delegate_decl, [k_file, file_mods_ne, delegate_bare]);
    b.production(member_delegate_decl, [mods, delegate_bare]);

    // Class body & members (all members share `attributes` + `mods` cleanly).
    let pp_members_opt = pp_opt_group(&mut b, "pp_members_opt", members);
    b.production(class_body, [lb, rb]);
    b.production(class_body, [lb, members, rb]);
    b.production(members, [member]);
    b.production(members, [pp_members_opt]);
    b.production(members, [members, member]);
    b.production(members, [members, pp_members_opt]);
    b.production(member, [member_core]);
    b.production(member, [attributes_ne, member_core]);
    b.production(member, [semi]);
    let extension_decl = nt(&mut b, "extension_declaration");
    for mc in [
        method,
        constructor,
        destructor,
        operator_decl,
        property,
        indexer,
        field,
        event,
        member_ty_decl,
        member_delegate_decl,
        extension_decl,
    ] {
        b.production(member_core, [mc]);
    }

    // Method / constructor / destructor / operator bodies.
    let member_body = nt_u(&mut b, "member_body");
    let pp_member_body = pp_group(&mut b, "pp_member_body", member_body);
    let expr_semi = nt_u(&mut b, "expr_semi");
    b.production(expr_semi, [expr, semi]);
    b.production(expr_semi, [k_ref, expr, semi]);
    let pp_expr_semi = pp_group(&mut b, "pp_expr_semi", expr_semi);
    let opt_arrow_expr_no_semi = nt_u(&mut b, "opt_arrow_expr_no_semi");
    b.production(opt_arrow_expr_no_semi, [arrow, expr]);
    b.production(opt_arrow_expr_no_semi, [arrow, k_ref, expr]);
    let pp_opt_arrow_body = pp_opt_group(&mut b, "pp_opt_arrow_body", opt_arrow_expr_no_semi);
    b.production(member_body, [stmt_block]);
    b.production(member_body, [arrow, expr, semi]);
    b.production(member_body, [arrow, k_ref, expr, semi]);
    b.production(member_body, [arrow, pp_expr_semi]);
    b.production(member_body, [pp_opt_arrow_body, semi]);
    b.production(member_body, [semi]);
    b.production(member_body, [pp_member_body]);

    let ctor_init = nt_u(&mut b, "ctor_initializer");
    b.production(ctor_init, []);
    b.production(ctor_init, [colon, k_base, args]);
    b.production(ctor_init, [colon, k_this, args]);
    let ctor_header = nt_u(&mut b, "constructor_header");
    b.production(ctor_header, [mods, member_start_id, params, ctor_init]);
    let pp_ctor_header = pp_hdr_group(&mut b, "pp_constructor_header", ctor_header);
    b.production(
        constructor,
        [mods, member_start_id, params, ctor_init, member_body],
    );
    b.production(constructor, [pp_ctor_header, member_body]);
    b.production(destructor, [mods, tilde, id, lp, rp, member_body]);

    let member_name = nt_u(&mut b, "member_name");
    b.production(member_name, [name]);
    b.production(member_name, [gen_name]);
    let method_header = nt_u(&mut b, "method_header");
    b.production(
        method_header,
        [mods, member_ty, member_name, params, where_clauses],
    );
    let pp_method_header = pp_hdr_group(&mut b, "pp_method_header", method_header);
    b.production(
        method,
        [
            mods,
            member_ty,
            member_name,
            params,
            where_clauses,
            member_body,
        ],
    );
    b.production(method, [pp_method_header, member_body]);
    let method_arrow_hdr = nt_u(&mut b, "method_arrow_header");
    b.production(
        method_arrow_hdr,
        [mods, member_ty, member_name, params, where_clauses, arrow],
    );
    let pp_method_arrow_hdr = pp_hdr_group(&mut b, "pp_method_arrow_header", method_arrow_hdr);
    b.production(method, [pp_method_arrow_hdr, expr, semi]);
    b.production(method, [pp_method_arrow_hdr, k_ref, expr, semi]);

    // Top-level / local functions (using `non_tuple_ty` + `tuple_lit_items` so `(a, b)` never conflicts with `tuple_ty`).
    b.production(
        top_method,
        [
            non_tuple_ty,
            id,
            opt_type_params,
            params,
            where_clauses,
            member_body,
        ],
    );
    b.production(
        top_method,
        [
            top_mods_ne,
            ty,
            id,
            opt_type_params,
            params,
            where_clauses,
            member_body,
        ],
    );

    // Operators & implicit/explicit conversion operators.
    let op_token = nt_u(&mut b, "overloadable_operator");
    for ot in [
        plus, minus, bang, tilde, plusplus, minusminus, k_true, k_false, star, slash, percent,
        bit_and, bit_or, bit_xor, shl, eq, neq, lt, gt, le, ge,
    ] {
        b.production(op_token, [ot]);
    }
    b.production(op_token, [gt, gt]);
    b.production(op_token, [gt, gt, gt]);
    let opt_checked = nt_u(&mut b, "opt_checked");
    b.production(opt_checked, []);
    b.production(opt_checked, [k_checked]);
    b.production(
        operator_decl,
        [
            mods,
            member_ty,
            k_operator,
            opt_checked,
            op_token,
            params,
            member_body,
        ],
    );
    for iface in [name, gen_name] {
        b.production(
            operator_decl,
            [
                mods,
                member_ty,
                iface,
                dot,
                k_operator,
                opt_checked,
                op_token,
                params,
                member_body,
            ],
        );
    }
    for ck in [k_implicit, k_explicit] {
        b.production(
            operator_decl,
            [
                mods,
                ck,
                k_operator,
                opt_checked,
                member_ty,
                params,
                member_body,
            ],
        );
        for iface in [name, gen_name] {
            b.production(
                operator_decl,
                [
                    mods,
                    ck,
                    iface,
                    dot,
                    k_operator,
                    opt_checked,
                    member_ty,
                    params,
                    member_body,
                ],
            );
        }
    }

    // Properties & indexers.
    let opt_prop_init = nt_u(&mut b, "opt_prop_init");
    b.production(opt_prop_init, []);
    b.production(opt_prop_init, [assign, expr, semi]);
    let prop_header = nt_u(&mut b, "property_header");
    b.production(prop_header, [mods, member_ty, member_name]);
    let pp_prop_header = pp_hdr_group(&mut b, "pp_property_header", prop_header);
    b.production(
        property,
        [mods, member_ty, member_name, accessors, opt_prop_init],
    );
    b.production(property, [mods, member_ty, member_name, arrow, expr, semi]);
    b.production(
        property,
        [mods, member_ty, member_name, arrow, k_ref, expr, semi],
    );
    b.production(property, [pp_prop_header, accessors, opt_prop_init]);
    b.production(property, [pp_prop_header, arrow, expr, semi]);
    b.production(property, [pp_prop_header, arrow, k_ref, expr, semi]);
    b.production(
        indexer,
        [mods, member_ty, k_this, bracket_params, accessors],
    );
    b.production(
        indexer,
        [mods, member_ty, k_this, bracket_params, arrow, expr, semi],
    );
    b.production(
        indexer,
        [
            mods,
            member_ty,
            k_this,
            bracket_params,
            arrow,
            k_ref,
            expr,
            semi,
        ],
    );
    for iface in [name, gen_name] {
        b.production(
            indexer,
            [
                mods,
                member_ty,
                iface,
                dot,
                k_this,
                bracket_params,
                accessors,
            ],
        );
        b.production(
            indexer,
            [
                mods,
                member_ty,
                iface,
                dot,
                k_this,
                bracket_params,
                arrow,
                expr,
                semi,
            ],
        );
    }
    b.production(accessors, [lb, accessor_items, rb]);
    b.production(accessor_items, [accessor]);
    b.production(accessor_items, [accessor_items, accessor]);
    for ak in [k_get, k_set, k_init, k_add, k_remove] {
        b.production(accessor, [attributes, mods, ak, member_body]);
    }

    // Fields & events.
    b.production(field, [mods, member_ty, vars, semi]);
    b.production(field, [mods, member_ty, id, assign, pp_expr_semi]);
    b.production(vars, [var_decl]);
    b.production(vars, [vars, comma, var_decl]);
    let pp_expr = pp_group(&mut b, "pp_expr", expr);
    b.production(var_decl, [id]);
    b.production(var_decl, [id, assign, expr]);
    b.production(var_decl, [id, assign, pp_expr]);
    b.production(var_decl, [k_double, assign, expr]);
    b.production(var_decl, [id, assign, k_ref, expr]);
    b.production(var_decl, [id, assign, initializer]);
    b.production(var_decl, [id, ls, expr, rs]);
    b.production(event, [mods, k_event, member_ty, vars, semi]);
    b.production(event, [mods, k_event, member_ty, member_name, accessors]);

    // Parameters (supporting `ref`/`out`/`in`/`params`/`this`/`readonly`/`scoped` and optional leading `[Attr]`).
    let param_mods_ne = nt_u(&mut b, "param_mods_ne");
    let param_mod = nt_u(&mut b, "param_mod");
    for pm in [k_ref, k_out, k_in, k_params, k_this, k_readonly, k_scoped] {
        b.production(param_mod, [pm]);
    }
    b.production(param_mods_ne, [param_mod]);
    b.production(param_mods_ne, [param_mods_ne, param_mod]);
    b.production(params, [lp, rp]);
    b.production(params, [lp, param_items, rp]);
    b.production(bracket_params, [ls, param_items, rs]);
    let param_comma = nt_u(&mut b, "param_comma");
    b.production(param_comma, [param, comma]);
    let param_entries = nt_u(&mut b, "param_entries");
    b.production(param_entries, [param_comma]);
    b.production(param_entries, [param_entries, param_comma]);
    let pp_param_entries = pp_opt_group(&mut b, "pp_param_entries", param_entries);
    let param_seq = nt_u(&mut b, "param_seq");
    b.production(param_seq, [param_comma]);
    b.production(param_seq, [pp_param_entries]);
    b.production(param_seq, [param_seq, param_comma]);
    b.production(param_seq, [param_seq, pp_param_entries]);
    b.production(param_items, [param]);
    b.production(param_items, [param_seq]);
    b.production(param_items, [param_seq, param]);
    for pp in [
        vec![],
        vec![param_mods_ne],
        vec![attributes_ne],
        vec![attributes_ne, param_mods_ne],
    ] {
        let mut r1 = pp.clone();
        r1.extend([ty, id]);
        b.production(param, r1);
        let mut r2 = pp;
        r2.extend([ty, id, assign, expr]);
        b.production(param, r2);
    }
    b.production(param, [k_arglist]);

    // C# 14 `extension(...)` blocks inside static classes.
    let ext_receiver = nt_u(&mut b, "extension_receiver");
    for rx in [
        vec![attributes, ty],
        vec![attributes, ty, id],
        vec![attributes, param_mods_ne, ty],
        vec![attributes, param_mods_ne, ty, id],
    ] {
        b.production(ext_receiver, rx);
    }
    b.production(
        extension_decl,
        [
            k_extension,
            opt_type_params,
            lp,
            ext_receiver,
            rp,
            where_clauses,
            class_body,
        ],
    );

    // Statements.
    let stmts_ne = nt_u(&mut b, "statements_nonempty");
    let pp_stmts_head = nt_u(&mut b, "pp_statements_head");
    let p_pp_stmts_empty = b.production_id(pp_stmts_head, [pp_if]);
    let p_pp_stmts_items = b.production_id(pp_stmts_head, [pp_if, stmts_ne]);
    b.production(pp_stmts_head, [pp_stmts_head, pp_elif]);
    b.production(pp_stmts_head, [pp_stmts_head, pp_elif, stmts_ne]);
    let pp_stmts = nt_u(&mut b, "pp_statements");
    b.production(pp_stmts, [pp_stmts_head, pp_endif]);
    b.production(pp_stmts, [pp_stmts_head, pp_else, pp_endif]);
    b.production(pp_stmts, [pp_stmts_head, pp_else, stmts_ne, pp_endif]);
    b.production(stmt_block, [lb, stmts, rb]);
    b.production(stmts, []);
    b.production(stmts, [stmts_ne]);
    b.production(stmts_ne, [pp_stmts]);
    b.production(stmts_ne, [stmts_ne, pp_stmts]);
    let p_stmt_closed = b.production_id(stmt, [closed_stmt]);
    b.production(stmt, [open_stmt]);
    b.production(closed_stmt, [simple_stmt]);
    b.production(simple_stmt, [stmt_block]);
    b.production(simple_stmt, [semi]);
    b.production(simple_stmt, [expr_stmt]);
    b.production(simple_stmt, [local]);
    b.production(simple_stmt, [ret]);
    b.production(simple_stmt, [throw_stmt]);
    b.production(simple_stmt, [jump_stmt]);
    b.production(simple_stmt, [top_method]);

    let stmt_expr = nt_u(&mut b, "statement_expression");
    b.production(expr_stmt, [stmt_expr, semi]);
    // Local variable declarations (sharing `top_mods_ne` with `top_method`; tuple locals reuse `tuple_lit_items`).
    let scoped_qual_ty = nt_u(&mut b, "scoped_qual_ty");
    b.production(scoped_qual_ty, [stmt_id, dot, id]);
    b.production(scoped_qual_ty, [scoped_qual_ty, dot, id]);
    b.production(scoped_qual_ty, [scoped_qual_ty, type_args]);
    b.production(scoped_qual_ty, [scoped_qual_ty, rank_spec]);
    b.production(scoped_qual_ty, [scoped_qual_ty, q_rank_spec]);
    b.production(scoped_qual_ty, [scoped_qual_ty, question]);
    let pp_postfix_dot_tail_semi = nt_u(&mut b, "pp_postfix_dot_tail_semi");
    b.production(local, [non_tuple_ty, vars, semi]);
    b.production(local, [non_tuple_ty, id, assign, pp_expr_semi]);
    b.production(
        local,
        [
            non_tuple_ty,
            id,
            assign,
            expr_postfix,
            pp_postfix_dot_tail_semi,
        ],
    );
    b.production(local, [non_tuple_ty, scoped_qual_ty, vars, semi]);
    b.production(local, [top_mods_ne, ty, vars, semi]);
    b.production(local, [k_scoped, ty, vars, semi]);
    b.production(local, [k_scoped, k_ref, ty, vars, semi]);
    b.production(local, [k_scoped, k_ref, k_readonly, ty, vars, semi]);
    b.production(local, [k_using, non_tuple_ty, vars, semi]);
    b.production(local, [k_await, k_using, non_tuple_ty, vars, semi]);

    b.production(ret, [k_return, semi]);
    b.production(ret, [k_return, expr, semi]);
    b.production(ret, [k_return, pp_expr_semi]);
    b.production(
        ret,
        [k_return, null_coalesce, question, expr, colon, pp_expr_semi],
    );
    b.production(ret, [k_return, k_ref, expr, semi]);
    b.production(throw_stmt, [k_throw, semi]);
    b.production(throw_stmt, [k_throw, expr, semi]);
    b.production(jump_stmt, [k_break, semi]);
    b.production(jump_stmt, [k_continue, semi]);
    b.production(jump_stmt, [k_yield, k_return, expr, semi]);
    b.production(jump_stmt, [k_yield, k_break, semi]);
    b.production(jump_stmt, [k_goto, id, semi]);
    b.production(jump_stmt, [k_goto, k_case, expr, semi]);
    b.production(jump_stmt, [k_goto, k_default, semi]);

    b.production(simple_stmt, [k_do, stmt, k_while, lp, condition, rp, semi]);
    b.production(simple_stmt, [k_checked, stmt_block]);
    b.production(simple_stmt, [k_unchecked, stmt_block]);
    b.production(simple_stmt, [k_unsafe, stmt_block]);

    let catches = nt_u(&mut b, "catches");
    let catch_clause = nt_u(&mut b, "catch_clause");
    let opt_when = nt_u(&mut b, "opt_when");
    b.production(opt_when, []);
    b.production(opt_when, [k_when, lp, expr, rp]);
    b.production(catch_clause, [k_catch, opt_when, stmt_block]);
    b.production(catch_clause, [k_catch, lp, ty, rp, opt_when, stmt_block]);
    b.production(
        catch_clause,
        [k_catch, lp, ty, id, rp, opt_when, stmt_block],
    );
    b.production(catches, [catch_clause]);
    b.production(catches, [catches, catch_clause]);
    b.production(simple_stmt, [k_try, stmt_block, catches]);
    b.production(simple_stmt, [k_try, stmt_block, k_finally, stmt_block]);
    b.production(
        simple_stmt,
        [k_try, stmt_block, catches, k_finally, stmt_block],
    );

    // Switch statement (unified on `pattern` which covers constant expressions too).
    let switch_sections = nt_u(&mut b, "switch_sections");
    let switch_section = nt_u(&mut b, "switch_section");
    let switch_label = nt_u(&mut b, "switch_label");
    b.production(stmts_ne, [stmt]);
    b.production(stmts_ne, [attributes_ne, top_method]);
    b.production(stmts_ne, [stmts_ne, stmt]);
    b.production(stmts_ne, [stmts_ne, attributes_ne, top_method]);
    let guard_cond = nt_u(&mut b, "guard_cond");
    let opt_case_when = nt_u(&mut b, "opt_case_when");
    b.production(opt_case_when, []);
    b.production(opt_case_when, [k_when, guard_cond]);
    let case_pattern = nt_u(&mut b, "case_pattern");
    b.production(switch_label, [k_case, case_pattern, opt_case_when, colon]);
    b.production(switch_label, [k_default, colon]);
    let p_switch_empty = b.production_id(switch_section, [switch_label]);
    let p_switch_stmts = b.production_id(switch_section, [switch_label, stmts_ne]);
    let switch_sections_ne = nt_u(&mut b, "switch_sections_ne");
    b.production(switch_sections_ne, [switch_section]);
    b.production(switch_sections_ne, [switch_sections_ne, switch_section]);
    let pp_ss_head = nt_u(&mut b, "pp_switch_sections_head");
    let p_pp_ss_empty = b.production_id(pp_ss_head, [pp_if]);
    let p_pp_ss_items = b.production_id(pp_ss_head, [pp_if, switch_sections_ne]);
    b.production(pp_ss_head, [pp_ss_head, pp_elif]);
    b.production(pp_ss_head, [pp_ss_head, pp_elif, switch_sections_ne]);
    let pp_switch_sections = nt_u(&mut b, "pp_switch_sections");
    b.production(pp_switch_sections, [pp_ss_head, pp_endif]);
    b.production(pp_switch_sections, [pp_ss_head, pp_else, pp_endif]);
    b.production(
        pp_switch_sections,
        [pp_ss_head, pp_else, switch_sections_ne, pp_endif],
    );
    b.production(switch_sections_ne, [pp_switch_sections]);
    b.production(switch_sections_ne, [switch_sections_ne, pp_switch_sections]);
    b.production(switch_sections, []);
    b.production(switch_sections, [switch_sections, switch_section]);
    let p_switch_sections_pp =
        b.production_id(switch_sections, [switch_sections, pp_switch_sections]);
    let p_switch_sections_pp_stmt = b.production_id(
        switch_sections,
        [switch_sections, pp_switch_sections, simple_stmt],
    );
    let p_switch_sections_pp_stmts = b.production_id(
        switch_sections,
        [switch_sections, pp_switch_sections, simple_stmt, stmts_ne],
    );
    for p_ss in [
        p_pp_ss_empty,
        p_pp_ss_items,
        p_pp_stmts_empty,
        p_pp_stmts_items,
    ] {
        b.allow_conflict(p_switch_empty, p_ss, pp_if);
        b.allow_conflict(p_switch_stmts, p_ss, pp_if);
        b.allow_conflict(p_switch_sections_pp_stmt, p_ss, pp_if);
        b.allow_conflict(p_switch_sections_pp_stmts, p_ss, pp_if);
    }
    b.production(
        simple_stmt,
        [k_switch, lp, arg_items, rp, lb, switch_sections, rb],
    );

    // Dangling-else + compound header statements.
    let pp_log_and_prefixes = nt_u(&mut b, "pp_logical_and_prefixes");
    let if_header = nt_u(&mut b, "if_header");
    b.production(if_header, [k_if, lp, condition, rp]);
    b.production(if_header, [k_if, lp, pp_log_and_prefixes, condition, rp]);
    let pp_if_header = pp_hdr_group(&mut b, "pp_if_header", if_header);
    let pp_else_if_item = nt_u(&mut b, "pp_else_if_item");
    b.production(pp_else_if_item, [k_else, if_header, closed_stmt]);
    let pp_else_if_items = nt_u(&mut b, "pp_else_if_items");
    b.production(pp_else_if_items, [pp_else_if_item]);
    b.production(pp_else_if_items, [pp_else_if_items, pp_else_if_item]);
    let pp_else_if_head = nt_u(&mut b, "pp_else_if_group_head");
    let p_pp_ei_empty = b.production_id(pp_else_if_head, [pp_if]);
    let p_pp_ei_items = b.production_id(pp_else_if_head, [pp_if, pp_else_if_items]);
    b.production(pp_else_if_head, [pp_else_if_head, pp_elif]);
    b.production(
        pp_else_if_head,
        [pp_else_if_head, pp_elif, pp_else_if_items],
    );
    let pp_else_if_group = nt_u(&mut b, "pp_else_if_group");
    b.production(pp_else_if_group, [pp_else_if_head, pp_endif]);
    b.production(pp_else_if_group, [pp_else_if_head, pp_else, pp_endif]);
    b.production(
        pp_else_if_group,
        [pp_else_if_head, pp_else, pp_else_if_items, pp_endif],
    );
    let pp_else_if_chain = nt_u(&mut b, "pp_else_if_chain");
    let p_pp_ei_chain_one = b.production_id(pp_else_if_chain, [pp_else_if_group]);
    let p_pp_ei_chain_more =
        b.production_id(pp_else_if_chain, [pp_else_if_chain, pp_else_if_group]);
    let pp_else_closed_item = nt_u(&mut b, "pp_else_closed_item");
    b.production(pp_else_closed_item, [k_else, simple_stmt]);
    let pp_else_grp_head = nt_u(&mut b, "pp_else_group_head");
    let p_pp_eg_items = b.production_id(pp_else_grp_head, [pp_if, pp_else_closed_item]);
    b.production(
        pp_else_grp_head,
        [pp_else_grp_head, pp_elif, pp_else_closed_item],
    );
    let pp_else_group = nt_u(&mut b, "pp_else_group");
    b.production(pp_else_group, [pp_else_grp_head, pp_endif]);
    b.production(
        pp_else_group,
        [pp_else_grp_head, pp_else, pp_else_closed_item, pp_endif],
    );

    b.production(
        closed_if,
        [k_if, lp, condition, rp, closed_stmt, k_else, closed_stmt],
    );
    b.production(
        closed_if,
        [k_if, lp, condition, rp, pp_stmts, k_else, closed_stmt],
    );
    b.production(
        closed_if,
        [k_if, lp, condition, rp, closed_stmt, k_else, pp_stmts],
    );
    b.production(
        closed_if,
        [k_if, lp, condition, rp, pp_stmts, k_else, pp_stmts],
    );
    b.production(
        closed_if,
        [
            k_if,
            lp,
            condition,
            rp,
            closed_stmt,
            pp_else_if_chain,
            k_else,
            closed_stmt,
        ],
    );
    b.production(closed_if, [pp_if_header, closed_stmt, k_else, closed_stmt]);
    let p_open_if_pp_land = b.production_id(
        open_if,
        [k_if, lp, pp_log_and_prefixes, condition, rp, stmt],
    );
    b.production(
        closed_if,
        [
            k_if,
            lp,
            pp_log_and_prefixes,
            condition,
            rp,
            closed_stmt,
            k_else,
            closed_stmt,
        ],
    );
    b.production(
        open_if,
        [
            k_if,
            lp,
            pp_log_and_prefixes,
            condition,
            rp,
            closed_stmt,
            k_else,
            open_stmt,
        ],
    );
    let _ = p_open_if_pp_land;
    b.production(open_if, [k_if, lp, condition, rp, stmt]);
    b.production(open_if, [k_if, lp, condition, rp, pp_stmts]);
    b.production(open_if, [pp_if_header, stmt]);
    let p_open_if_ei = b.production_id(
        open_if,
        [k_if, lp, condition, rp, closed_stmt, pp_else_if_chain],
    );
    b.production(
        open_if,
        [k_if, lp, condition, rp, closed_stmt, pp_else_group],
    );
    b.production(
        open_if,
        [
            k_if,
            lp,
            condition,
            rp,
            closed_stmt,
            pp_else_if_chain,
            pp_else_group,
        ],
    );
    b.production(
        open_if,
        [k_if, lp, condition, rp, closed_stmt, k_else, open_stmt],
    );
    b.production(
        open_if,
        [k_if, lp, condition, rp, pp_stmts, k_else, open_stmt],
    );
    b.production(
        open_if,
        [
            k_if,
            lp,
            condition,
            rp,
            closed_stmt,
            pp_else_if_chain,
            k_else,
            open_stmt,
        ],
    );
    b.production(open_if, [pp_if_header, closed_stmt, k_else, open_stmt]);
    for p_ei in [p_pp_ei_empty, p_pp_ei_items, p_pp_eg_items] {
        b.allow_conflict(p_stmt_closed, p_ei, pp_if);
        b.allow_conflict(p_open_if_ei, p_ei, pp_if);
    }
    let _ = (p_pp_ei_chain_one, p_pp_ei_chain_more);
    b.production(closed_stmt, [closed_if]);
    b.production(open_stmt, [open_if]);

    let for_init = nt_u(&mut b, "for_init");
    let opt_for_init = nt_u(&mut b, "opt_for_init");
    let opt_expr = nt_u(&mut b, "opt_expr");
    let opt_for_update = nt_u(&mut b, "opt_for_update");
    b.production(opt_for_init, []);
    b.production(opt_for_init, [for_init]);
    b.production(for_init, [non_tuple_ty, vars]);
    b.production(for_init, [arg_items]);
    b.production(opt_expr, []);
    b.production(opt_expr, [expr]);
    b.production(opt_for_update, []);
    b.production(opt_for_update, [arg_items]);

    let using_res = nt_u(&mut b, "using_resource");
    b.production(using_res, [non_tuple_ty, vars]);
    b.production(using_res, [expr]);

    let fixed_res = nt_u(&mut b, "fixed_resource");
    b.production(fixed_res, [ty, vars]);

    for (target, body) in [(closed_stmt, closed_stmt), (open_stmt, open_stmt)] {
        b.production(target, [k_while, lp, condition, rp, body]);
        b.production(
            target,
            [
                k_for,
                lp,
                opt_for_init,
                semi,
                opt_expr,
                semi,
                opt_for_update,
                rp,
                body,
            ],
        );
        b.production(target, [k_foreach, lp, ty, id, k_in, expr, rp, body]);
        b.production(target, [k_foreach, lp, id, k_in, expr, rp, body]);
        b.production(
            target,
            [k_await, k_foreach, lp, ty, id, k_in, expr, rp, body],
        );
        b.production(target, [k_foreach, lp, k_ref, ty, id, k_in, expr, rp, body]);
        b.production(
            target,
            [
                k_foreach, lp, k_ref, k_readonly, ty, id, k_in, expr, rp, body,
            ],
        );
        b.production(target, [k_foreach, lp, tuple_ty, k_in, expr, rp, body]);
        b.production(
            target,
            [
                k_foreach,
                lp,
                ty,
                lp,
                tuple_lit_items,
                rp,
                k_in,
                expr,
                rp,
                body,
            ],
        );
        b.production(target, [k_using, lp, using_res, rp, body]);
        b.production(target, [k_await, k_using, lp, using_res, rp, body]);
        b.production(target, [k_lock, lp, expr, rp, body]);
        b.production(target, [k_fixed, lp, fixed_res, rp, body]);
        b.production(target, [stmt_id, colon, body]);
    }

    // Conditions & Expressions.
    b.production(condition, [expr]);
    b.production(expr, [assign_expr]);
    b.production(expr, [query_expr]);

    // Statement expressions omit bare `lambda`, `throw`, `query`, and `[coll]` at statement start
    // so `static`/`async`/`throw`/`[Attr]` at statement/top level stay 100% unambiguous.
    b.production(stmt_expr, [conditional]);
    for aop in [
        assign, plus_eq, minus_eq, star_eq, slash_eq, percent_eq, amp_eq, pipe_eq, caret_eq,
        shl_eq, shr_eq, ushr_eq, q_q_eq,
    ] {
        b.production(stmt_expr, [unary, aop, assign_expr]);
    }
    b.production(stmt_expr, [unary, assign, k_ref, assign_expr]);
    b.production(stmt_expr, [unary, assign, query_expr]);

    b.production(assign_expr, [conditional]);
    b.production(assign_expr, [lambda]);
    b.production(assign_expr, [k_throw, expr]);
    b.production(assign_expr, [k_delegate, stmt_block]);
    b.production(assign_expr, [k_delegate, params, stmt_block]);
    b.production(assign_expr, [unary, dotdot]);
    b.production(assign_expr, [dotdot, expr]);
    b.production(assign_expr, [dotdot]);
    for aop in [
        assign, plus_eq, minus_eq, star_eq, slash_eq, percent_eq, amp_eq, pipe_eq, caret_eq,
        shl_eq, shr_eq, ushr_eq, q_q_eq,
    ] {
        b.production(assign_expr, [unary, aop, assign_expr]);
    }
    b.production(assign_expr, [unary, assign, k_ref, assign_expr]);
    b.production(assign_expr, [unary, assign, query_expr]);

    // Lambdas & anonymous methods (unified with `tuple_lit_items` so `(var a, var b) = c`,
    // `(int a, int b) => ...`, `(a, b) => ...`, and `(c, d: "e")` share ONE clean `(` spine!).
    let lambda_body = nt_u(&mut b, "lambda_body");
    b.production(lambda_body, [expr]);
    b.production(lambda_body, [stmt_block]);
    let lambda_mods = nt_u(&mut b, "lambda_mods");
    b.production(lambda_mods, [k_static]);
    let p_lambda_mod_async = b.production_id(lambda_mods, [k_async]);
    b.production(lambda_mods, [k_static, k_async]);
    b.production(lambda_mods, [k_async, k_static]);

    b.production(assign_expr, [lambda_mods, k_delegate, stmt_block]);
    b.production(assign_expr, [lambda_mods, k_delegate, params, stmt_block]);

    let lambda_param_mod = nt_u(&mut b, "lambda_param_mod");
    let lambda_param_mods_ne = nt_u(&mut b, "lambda_param_mods_ne");
    for pm in [k_ref, k_out, k_in, k_params, k_readonly, k_scoped] {
        b.production(lambda_param_mod, [pm]);
    }
    b.production(lambda_param_mods_ne, [lambda_param_mod]);
    b.production(
        lambda_param_mods_ne,
        [lambda_param_mods_ne, lambda_param_mod],
    );
    let coll_items = nt_u(&mut b, "coll_items");
    let lambda_attr = nt_u(&mut b, "lambda_attr");
    let lambda_attrs_ne = nt_u(&mut b, "lambda_attrs_ne");
    b.production(lambda_attr, [ls, coll_items, rs]);
    b.production(lambda_attr, [ls, coll_items, comma, rs]);
    b.production(lambda_attr, [ls, attr_target, attribute_items, rs]);
    b.production(lambda_attr, [ls, attr_target, attribute_items, comma, rs]);
    b.production(lambda_attrs_ne, [lambda_attr]);
    b.production(lambda_attrs_ne, [lambda_attrs_ne, lambda_attr]);

    let typed_param = nt_u(&mut b, "typed_lambda_param");
    b.production(typed_param, [non_tuple_ty, id]);
    b.production(typed_param, [non_tuple_ty, id, assign, expr]);
    b.production(typed_param, [lambda_param_mods_ne, ty, id]);
    b.production(typed_param, [lambda_param_mods_ne, ty, id, assign, expr]);
    b.production(typed_param, [lp, tuple_lit_items, rp, id]);
    b.production(typed_param, [lp, tuple_lit_items, rp, id, assign, expr]);
    b.production(typed_param, [lambda_attrs_ne, non_tuple_ty, id]);
    b.production(
        typed_param,
        [lambda_attrs_ne, non_tuple_ty, id, assign, expr],
    );
    b.production(typed_param, [lambda_attrs_ne, lambda_param_mods_ne, ty, id]);
    b.production(
        typed_param,
        [lambda_attrs_ne, lambda_param_mods_ne, ty, id, assign, expr],
    );
    b.production(typed_param, [lambda_attrs_ne, lp, tuple_lit_items, rp, id]);
    b.production(
        typed_param,
        [lambda_attrs_ne, lp, tuple_lit_items, rp, id, assign, expr],
    );

    let simple_typed_param = nt_u(&mut b, "simple_typed_lambda_param");
    b.production(simple_typed_param, [non_tuple_ty, id]);
    b.production(simple_typed_param, [non_tuple_ty, id, assign, expr]);
    b.production(simple_typed_param, [lp, tuple_lit_items, rp, id]);
    b.production(
        simple_typed_param,
        [lp, tuple_lit_items, rp, id, assign, expr],
    );
    b.production(simple_typed_param, [lambda_attrs_ne, non_tuple_ty, id]);
    b.production(
        simple_typed_param,
        [lambda_attrs_ne, non_tuple_ty, id, assign, expr],
    );
    b.production(
        simple_typed_param,
        [lambda_attrs_ne, lp, tuple_lit_items, rp, id],
    );
    b.production(
        simple_typed_param,
        [lambda_attrs_ne, lp, tuple_lit_items, rp, id, assign, expr],
    );
    let typed_param_only_list = nt_u(&mut b, "typed_lambda_param_list");
    b.production(typed_param_only_list, [simple_typed_param]);
    b.production(
        typed_param_only_list,
        [typed_param_only_list, comma, simple_typed_param],
    );

    let non_expr_cast_ty = nt_u(&mut b, "non_expr_cast_ty");
    let tuple_lit_item = nt_u(&mut b, "tuple_lit_item");
    b.production(tuple_lit_item, [expr]);
    b.production(tuple_lit_item, [predefined_ty]);
    b.production(tuple_lit_item, [non_expr_cast_ty]);
    b.production(tuple_lit_item, [id, colon, expr]);
    b.production(tuple_lit_item, [typed_param]);
    b.production(tuple_lit_items, [tuple_lit_item, comma, tuple_lit_item]);
    b.production(tuple_lit_items, [tuple_lit_items, comma, tuple_lit_item]);
    b.production(local, [lp, tuple_lit_items, rp, vars, semi]);
    b.production(local, [lp, tuple_lit_items, rp, rank_specs, vars, semi]);
    b.production(
        local,
        [lp, tuple_lit_items, rp, rank_specs, question, vars, semi],
    );
    let p_local_tuple_q = b.production_id(local, [lp, tuple_lit_items, rp, question, vars, semi]);
    let p_local_tuple_q_rank = b.production_id(
        local,
        [lp, tuple_lit_items, rp, question, rank_specs, vars, semi],
    );
    b.production(local, [lp, tuple_lit_items, rp, q_rank_spec, vars, semi]);
    b.production(
        local,
        [lp, tuple_lit_items, rp, q_rank_spec, question, vars, semi],
    );
    b.production(
        top_method,
        [
            lp,
            tuple_lit_items,
            rp,
            id,
            opt_type_params,
            params,
            where_clauses,
            member_body,
        ],
    );
    b.production(
        top_method,
        [
            lp,
            tuple_lit_items,
            rp,
            question,
            id,
            opt_type_params,
            params,
            where_clauses,
            member_body,
        ],
    );

    let coll_item = nt_u(&mut b, "coll_item");
    b.production(coll_item, [expr]);
    b.production(coll_items, [coll_item]);
    b.production(coll_items, [coll_items, comma, coll_item]);

    let coll_expr = nt_u(&mut b, "collection_expression");
    b.production(coll_expr, [empty_brackets]);
    let p_coll_items = b.production_id(coll_expr, [ls, coll_items, rs]);
    let p_coll_items_trail = b.production_id(coll_expr, [ls, coll_items, comma, rs]);
    let p_coll_with = b.production_id(coll_expr, [ls, k_with, args, rs]);
    let p_coll_with_trail = b.production_id(coll_expr, [ls, k_with, args, comma, rs]);
    let p_coll_with_items = b.production_id(coll_expr, [ls, k_with, args, comma, coll_items, rs]);
    let p_coll_with_items_trail =
        b.production_id(coll_expr, [ls, k_with, args, comma, coll_items, comma, rs]);
    b.production(assign_expr, [coll_expr]);

    // C# 14 simple lambda parameters with modifiers (kept separate from `tuple_lit_item`
    // so `(ref _) => ...` never interferes with tuple literals or `with` expressions).
    let mod_only_lambda_param = nt_u(&mut b, "mod_only_lambda_param");
    b.production(mod_only_lambda_param, [lambda_param_mods_ne, pat_id]);
    b.production(
        mod_only_lambda_param,
        [lambda_param_mods_ne, pat_id, assign, expr],
    );
    b.production(
        mod_only_lambda_param,
        [lambda_attrs_ne, lambda_param_mods_ne, pat_id],
    );
    b.production(
        mod_only_lambda_param,
        [lambda_attrs_ne, lambda_param_mods_ne, pat_id, assign, expr],
    );
    let mod_lambda_param_list = nt_u(&mut b, "mod_lambda_param_list");
    b.production(mod_lambda_param_list, [mod_only_lambda_param]);
    b.production(
        mod_lambda_param_list,
        [mod_lambda_param_list, comma, mod_only_lambda_param],
    );
    b.production(
        mod_lambda_param_list,
        [mod_lambda_param_list, comma, typed_param],
    );

    for lpfx in [
        vec![],
        vec![lambda_mods],
        vec![lambda_attrs_ne],
        vec![lambda_attrs_ne, lambda_mods],
    ] {
        let mut r1 = lpfx.clone();
        r1.extend([stmt_id, arrow, lambda_body]);
        b.production(lambda, r1);
        for extra_lp in [k_record, k_global, k_partial, k_scoped, k_from] {
            let mut r1x = lpfx.clone();
            r1x.extend([extra_lp, arrow, lambda_body]);
            b.production(lambda, r1x);
        }
        if lpfx.is_empty() || lpfx == [lambda_mods] {
            let mut r1w = lpfx.clone();
            r1w.extend([k_with, arrow, lambda_body]);
            b.production(lambda, r1w);
        }
        let mut r2 = lpfx.clone();
        r2.extend([lp, rp, arrow, lambda_body]);
        b.production(lambda, r2);
        let mut r3 = lpfx.clone();
        r3.extend([lp, expr, rp, arrow, lambda_body]);
        b.production(lambda, r3);
        let mut r4 = lpfx.clone();
        r4.extend([lp, typed_param, rp, arrow, lambda_body]);
        b.production(lambda, r4);
        let mut r4_mod = lpfx.clone();
        r4_mod.extend([lp, mod_lambda_param_list, rp, arrow, lambda_body]);
        b.production(lambda, r4_mod);
        let mut r5 = lpfx.clone();
        r5.extend([lp, tuple_lit_items, rp, arrow, lambda_body]);
        b.production(lambda, r5);
        // Explicit return type on lambda: `RetType () => ...`, `RetType (A a, B b) => ...`, `long? (_) => ...`, `void (T x) => ...`.
        let mut r_ep_empty = lpfx.clone();
        r_ep_empty.extend([expr_postfix, lp, rp, arrow, lambda_body]);
        b.production(lambda, r_ep_empty);
        let mut r_ep_typed = lpfx.clone();
        r_ep_typed.extend([
            expr_postfix,
            lp,
            typed_param_only_list,
            rp,
            arrow,
            lambda_body,
        ]);
        b.production(lambda, r_ep_typed);
        for ret_ty in [predefined_ty, non_expr_cast_ty, k_void] {
            let mut r_empty = lpfx.clone();
            r_empty.extend([ret_ty, lp, rp, arrow, lambda_body]);
            b.production(lambda, r_empty);
            let mut r_expr = lpfx.clone();
            r_expr.extend([ret_ty, lp, expr, rp, arrow, lambda_body]);
            b.production(lambda, r_expr);
            let mut r_typed = lpfx.clone();
            r_typed.extend([ret_ty, lp, typed_param, rp, arrow, lambda_body]);
            b.production(lambda, r_typed);
            let mut r_multi = lpfx.clone();
            r_multi.extend([ret_ty, lp, tuple_lit_items, rp, arrow, lambda_body]);
            b.production(lambda, r_multi);
        }
    }

    // Guard condition (without trailing bare lambda so `when c ? a : b => ...` never conflicts on `=>`).
    b.production(guard_cond, [null_coalesce]);
    b.production(
        guard_cond,
        [null_coalesce, question, expr, colon, guard_cond],
    );
    b.production(
        guard_cond,
        [null_coalesce, question, expr, colon, coll_expr],
    );

    // Conditional (ternary) & null coalescing.
    b.production(conditional, [null_coalesce]);
    b.production(conditional, [null_coalesce, question, expr, colon, expr]);
    b.production(conditional, [null_coalesce, question, expr, colon, pp_expr]);
    b.production(conditional, [null_coalesce, question, pp_expr, colon, expr]);
    b.production(
        conditional,
        [null_coalesce, question, pp_expr, colon, pp_expr],
    );
    b.production(
        conditional,
        [
            null_coalesce,
            question,
            k_ref,
            expr,
            colon,
            k_ref,
            conditional,
        ],
    );
    b.production(null_coalesce, [logical_or]);
    b.production(
        null_coalesce,
        [logical_or, question_question, null_coalesce],
    );
    b.production(
        null_coalesce,
        [logical_or, question_question, k_throw, null_coalesce],
    );
    b.production(null_coalesce, [logical_or, question_question, coll_expr]);

    let log_or_tail = nt_u(&mut b, "logical_or_tail");
    b.production(log_or_tail, [log_or, logical_and]);
    b.production(log_or_tail, [log_or_tail, log_or, logical_and]);
    let pp_lor_tail_head = nt_u(&mut b, "pp_logical_or_tail_head");
    let p_pp_lor_tail = b.production_id(pp_lor_tail_head, [pp_if, log_or_tail]);
    b.production(pp_lor_tail_head, [pp_lor_tail_head, pp_elif, log_or_tail]);
    let pp_log_or_tail = nt_u(&mut b, "pp_logical_or_tail");
    b.production(pp_log_or_tail, [pp_lor_tail_head, pp_endif]);
    b.production(
        pp_log_or_tail,
        [pp_lor_tail_head, pp_else, log_or_tail, pp_endif],
    );
    let log_or_prefix = nt_u(&mut b, "logical_or_prefix");
    b.production(log_or_prefix, [equality, log_or]);
    b.production(log_or_prefix, [log_or_prefix, equality, log_or]);
    let pp_lor_pfx_head = nt_u(&mut b, "pp_logical_or_prefix_head");
    let p_pp_lor_pfx = b.production_id(pp_lor_pfx_head, [pp_if, log_or_prefix]);
    b.production(pp_lor_pfx_head, [pp_lor_pfx_head, pp_elif, log_or_prefix]);
    let pp_log_or_prefix = nt_u(&mut b, "pp_logical_or_prefix");
    b.production(pp_log_or_prefix, [pp_lor_pfx_head, pp_endif]);
    b.production(
        pp_log_or_prefix,
        [pp_lor_pfx_head, pp_else, log_or_prefix, pp_endif],
    );
    let pp_log_or_prefixes = nt_u(&mut b, "pp_logical_or_prefixes");
    b.production(pp_log_or_prefixes, [pp_log_or_prefix]);
    b.production(pp_log_or_prefixes, [pp_log_or_prefixes, pp_log_or_prefix]);
    let p_lor_and = b.production_id(logical_or, [logical_and]);
    let p_lor_step = b.production_id(logical_or, [logical_or, log_or, logical_and]);
    let p_lor_pp_tail = b.production_id(logical_or, [logical_or, pp_log_or_tail]);
    let p_lor_pp_pfx = b.production_id(
        logical_or,
        [logical_or, log_or, pp_log_or_prefixes, logical_and],
    );

    let log_and_tail = nt_u(&mut b, "logical_and_tail");
    b.production(log_and_tail, [log_and, bitwise_or]);
    b.production(log_and_tail, [log_and_tail, log_and, bitwise_or]);
    let pp_land_tail_head = nt_u(&mut b, "pp_logical_and_tail_head");
    let p_pp_land_tail = b.production_id(pp_land_tail_head, [pp_if, log_and_tail]);
    b.production(
        pp_land_tail_head,
        [pp_land_tail_head, pp_elif, log_and_tail],
    );
    let pp_log_and_tail = nt_u(&mut b, "pp_logical_and_tail");
    b.production(pp_log_and_tail, [pp_land_tail_head, pp_endif]);
    b.production(
        pp_log_and_tail,
        [pp_land_tail_head, pp_else, log_and_tail, pp_endif],
    );
    let log_and_prefix = nt_u(&mut b, "logical_and_prefix");
    b.production(log_and_prefix, [bitwise_or, log_and]);
    b.production(log_and_prefix, [log_and_prefix, bitwise_or, log_and]);
    let pp_land_pfx_head = nt_u(&mut b, "pp_logical_and_prefix_head");
    let p_pp_land_pfx = b.production_id(pp_land_pfx_head, [pp_if, log_and_prefix]);
    b.production(
        pp_land_pfx_head,
        [pp_land_pfx_head, pp_elif, log_and_prefix],
    );
    let pp_log_and_prefix = nt_u(&mut b, "pp_logical_and_prefix");
    b.production(pp_log_and_prefix, [pp_land_pfx_head, pp_endif]);
    b.production(
        pp_log_and_prefix,
        [pp_land_pfx_head, pp_else, log_and_prefix, pp_endif],
    );
    b.production(pp_log_and_prefixes, [pp_log_and_prefix]);
    b.production(
        pp_log_and_prefixes,
        [pp_log_and_prefixes, pp_log_and_prefix],
    );
    let p_land_base = b.production_id(logical_and, [bitwise_or]);
    let p_land_step = b.production_id(logical_and, [logical_and, log_and, bitwise_or]);
    let p_land_pp_tail = b.production_id(logical_and, [logical_and, pp_log_and_tail]);
    let _ = (p_pp_lor_pfx, p_pp_land_pfx, p_pp_lor_tail, p_pp_land_tail);
    let p_bit_or_base = b.production_id(bitwise_or, [bitwise_xor]);
    let p_bit_or_step = b.production_id(bitwise_or, [bitwise_or, bit_or, bitwise_xor]);
    for r_lor in [p_lor_and, p_lor_step, p_lor_pp_tail, p_lor_pp_pfx] {
        b.allow_conflict(r_lor, p_pp_land_tail, pp_if);
        b.allow_conflict(r_lor, p_pp_lor_tail, pp_if);
    }
    for r_land in [p_land_base, p_land_step, p_land_pp_tail] {
        b.allow_conflict(r_land, p_pp_lor_tail, pp_if);
        b.allow_conflict(r_land, p_pp_land_tail, pp_if);
    }
    for r_bor in [p_bit_or_base, p_bit_or_step] {
        b.allow_conflict(r_bor, p_pp_land_tail, pp_if);
    }
    b.production(bitwise_xor, [bitwise_and]);
    b.production(bitwise_xor, [bitwise_xor, bit_xor, bitwise_and]);
    b.production(bitwise_and, [equality]);
    b.production(bitwise_and, [bitwise_and, bit_and, equality]);
    b.production(equality, [relational_io]);
    b.production(equality, [equality, eq, relational_io]);
    b.production(equality, [equality, neq, relational_io]);

    b.production(relational_io, [relational]);
    b.production(relational_io, [relational_io, k_is, pattern]);
    b.production(relational_io, [relational_io, k_as, ty]);

    b.production(relational, [shift_expr]);
    for rop in [lt, gt, le, ge] {
        b.production(relational, [relational, rop, shift_expr]);
    }
    b.production(relational, [relational, gt, gt, shift_expr]);
    b.production(relational, [relational, gt, gt, gt, shift_expr]);

    let p_shift_add = b.production_id(shift_expr, [additive]);
    let p_shift_shl = b.production_id(shift_expr, [shift_expr, shl, additive]);

    let additive_tail = nt_u(&mut b, "additive_tail");
    b.production(additive_tail, [plus, multiplicative]);
    b.production(additive_tail, [minus, multiplicative]);
    b.production(additive_tail, [additive_tail, plus, multiplicative]);
    b.production(additive_tail, [additive_tail, minus, multiplicative]);
    let pp_add_head = nt_u(&mut b, "pp_additive_tail_head");
    let p_pp_add_empty = b.production_id(pp_add_head, [pp_if]);
    let p_pp_add_items = b.production_id(pp_add_head, [pp_if, additive_tail]);
    b.production(pp_add_head, [pp_add_head, pp_elif]);
    b.production(pp_add_head, [pp_add_head, pp_elif, additive_tail]);
    let pp_additive_tail = nt_u(&mut b, "pp_additive_tail");
    b.production(pp_additive_tail, [pp_add_head, pp_endif]);
    b.production(pp_additive_tail, [pp_add_head, pp_else, pp_endif]);
    b.production(
        pp_additive_tail,
        [pp_add_head, pp_else, additive_tail, pp_endif],
    );
    b.production(additive, [multiplicative]);
    b.production(additive, [additive, plus, multiplicative]);
    b.production(additive, [additive, minus, multiplicative]);
    b.production(additive, [additive, pp_additive_tail]);

    b.production(multiplicative, [switch_with]);
    b.production(multiplicative, [multiplicative, star, switch_with]);
    b.production(multiplicative, [multiplicative, slash, switch_with]);
    b.production(multiplicative, [multiplicative, percent, switch_with]);

    // `switch` expression & `with` expression.
    let switch_arms = nt_u(&mut b, "switch_arms");
    let switch_arm = nt_u(&mut b, "switch_arm");
    b.production(switch_arm, [case_pattern, opt_case_when, arrow, expr]);
    let switch_arm_comma = nt_u(&mut b, "switch_arm_comma");
    b.production(switch_arm_comma, [switch_arm, comma]);
    let switch_arm_entries = nt_u(&mut b, "switch_arm_entries");
    b.production(switch_arm_entries, [switch_arm_comma]);
    b.production(switch_arm_entries, [switch_arm_entries, switch_arm_comma]);
    let pp_switch_arm_entries = pp_opt_group(&mut b, "pp_switch_arm_entries", switch_arm_entries);
    let switch_arm_seq = nt_u(&mut b, "switch_arm_seq");
    b.production(switch_arm_seq, [switch_arm_comma]);
    b.production(switch_arm_seq, [pp_switch_arm_entries]);
    b.production(switch_arm_seq, [switch_arm_seq, switch_arm_comma]);
    b.production(switch_arm_seq, [switch_arm_seq, pp_switch_arm_entries]);
    b.production(switch_arms, [switch_arm]);
    b.production(switch_arms, [switch_arm_seq]);
    b.production(switch_arms, [switch_arm_seq, switch_arm]);
    let switch_expr_body = nt_u(&mut b, "switch_expr_body");
    b.production(switch_expr_body, [lb, rb]);
    b.production(switch_expr_body, [lb, switch_arms, rb]);

    b.production(switch_with, [range_expr]);
    b.production(switch_with, [switch_with, k_switch, switch_expr_body]);
    b.production(switch_with, [switch_with, k_with, initializer]);

    // Range expressions (bounded `a..b` everywhere; open-ended `..b`, `a..`, `..` in indexers/collections).
    b.production(range_expr, [unary]);
    b.production(range_expr, [unary, dotdot, unary]);

    // Unary & cast expressions (sharing `(expr)` to eliminate `(A)x` vs `(a)` conflicts!).
    b.production(non_expr_cast_ty, [non_tuple_base_ty, rank_spec]);
    b.production(non_expr_cast_ty, [non_tuple_base_ty, q_rank_spec]);
    b.production(non_expr_cast_ty, [non_tuple_base_ty, star]);
    b.production(non_expr_cast_ty, [nullable_ty]);
    b.production(non_expr_cast_ty, [nullable_ty, rank_spec]);
    b.production(non_expr_cast_ty, [nullable_ty, q_rank_spec]);
    b.production(non_expr_cast_ty, [nullable_ty, star]);
    b.production(non_expr_cast_ty, [fn_ptr_ty]);

    b.production(unary, [unary_not_pm]);
    b.production(unary, [minus, unary]);
    b.production(unary, [plus, unary]);
    b.production(unary, [plusplus, unary]);
    b.production(unary, [minusminus, unary]);
    b.production(unary, [star, unary]);
    b.production(unary, [bit_and, unary]);
    b.production(unary, [bit_xor, unary]);

    // Cast operand after `(expr)` excludes LINQ clause keywords at leftmost position
    // so `(source) where ...` inside a query expression never conflicts with a cast.
    let cast_name = nt_u(&mut b, "cast_name");
    b.production(cast_name, [non_linq_id]);
    b.production(cast_name, [k_extension]);
    b.production(cast_name, [linq_id]);
    b.production(cast_name, [k_global, scope, id]);
    b.production(cast_name, [non_linq_id, scope, id]);
    b.production(cast_name, [cast_name, dot, id]);
    let cast_postfix = nt_u(&mut b, "cast_postfix");
    let cast_nq_postfix = nt_u(&mut b, "cast_nq_postfix");
    let cast_unary = nt_u(&mut b, "cast_unary");
    b.production(cast_unary, [cast_postfix]);
    b.production(cast_unary, [coll_expr]);
    b.production(cast_unary, [k_default]);
    let p_cast_bang = b.production_id(cast_unary, [bang, unary]);
    b.production(cast_unary, [tilde, unary]);
    b.production(cast_unary, [k_await, unary]);
    let p_cast_predef = b.production_id(cast_unary, [lp, predefined_ty, rp, unary]);
    let p_cast_non_expr = b.production_id(cast_unary, [lp, non_expr_cast_ty, rp, unary]);
    let p_cast_expr = b.production_id(cast_unary, [lp, expr, rp, cast_unary]);
    let p_cast_postfix_name = b.production_id(cast_postfix, [cast_name]);
    b.production(cast_postfix, [cast_nq_postfix]);
    b.production(cast_nq_postfix, [primary]);
    for ctx_id in [k_record, k_global, k_partial, k_scoped, k_required, k_async] {
        b.production(cast_nq_postfix, [ctx_id]);
    }
    let p_cast_args_empty = b.production_id(cast_nq_postfix, [lp, rp]);
    let p_cast_paren = b.production_id(cast_nq_postfix, [lp, expr, rp]);
    let p_cast_multi_args = b.production_id(cast_nq_postfix, [lp, arg_items, comma, arg, rp]);
    let p_cast_arg_named = b.production_id(cast_nq_postfix, [lp, id, colon, expr, rp]);
    let p_cast_arg_ref = b.production_id(cast_nq_postfix, [lp, k_ref, expr, rp]);
    let p_cast_arg_out = b.production_id(cast_nq_postfix, [lp, k_out, expr, rp]);
    let p_cast_arg_in = b.production_id(cast_nq_postfix, [lp, k_in, expr, rp]);
    let p_cast_arg_out_decl = b.production_id(cast_nq_postfix, [lp, k_out, non_tuple_ty, id, rp]);
    let p_cast_arg_out_tuple = b.production_id(
        cast_nq_postfix,
        [lp, k_out, lp, tuple_lit_items, rp, id, rp],
    );
    b.production(cast_nq_postfix, [cast_name, type_args]);
    let p_cast_dot = b.production_id(cast_nq_postfix, [cast_nq_postfix, dot, id]);
    b.production(cast_nq_postfix, [cast_nq_postfix, dot, id, type_args]);
    b.production(cast_nq_postfix, [cast_postfix, ptr_arrow, id]);
    let p_cast_qdot = b.production_id(cast_nq_postfix, [cast_postfix, question_dot, id]);
    b.production(cast_nq_postfix, [cast_postfix, question_dot, id, type_args]);
    b.production(cast_nq_postfix, [cast_postfix, question_ls, arg_items, rs]);
    b.production(cast_nq_postfix, [cast_postfix, args]);
    b.production(cast_nq_postfix, [cast_postfix, ls, arg_items, rs]);
    b.production(cast_nq_postfix, [cast_postfix, plusplus]);
    b.production(cast_nq_postfix, [cast_postfix, minusminus]);
    b.production(cast_nq_postfix, [cast_postfix, bang]);

    let p_unary_ep = b.production_id(unary_not_pm, [expr_postfix]);
    let p_unary_default = b.production_id(unary_not_pm, [k_default]);
    let p_unary_default_bang = b.production_id(unary_not_pm, [k_default, bang]);
    let p_unary_async = b.production_id(unary_not_pm, [k_async]);
    for ctx_u in [k_partial, k_scoped] {
        b.production(unary_not_pm, [ctx_u]);
    }
    b.allow_conflict(p_lambda_mod_async, p_unary_async, k_with);
    b.production(unary_not_pm, [bang, unary]);
    b.production(unary_not_pm, [tilde, unary]);
    b.production(unary_not_pm, [k_await, unary]);
    b.production(unary_not_pm, [lp, predefined_ty, rp, unary]);
    b.production(unary_not_pm, [lp, predefined_ty, rp, coll_expr]);
    b.production(unary_not_pm, [lp, non_expr_cast_ty, rp, unary]);
    b.production(unary_not_pm, [lp, non_expr_cast_ty, rp, coll_expr]);
    b.production(unary_not_pm, [lp, expr, rp, cast_unary]);

    // Postfix expressions (keep `stmt_name.id` and `stmt_gen_name.id` inside `stmt_name`/`stmt_gen_name` to prevent `.` conflicts;
    // keep `postfix` named `"postfix_expression"` on the inner non-name rule so `connection?.GetType().Name` has kind `"postfix_expression"`).
    let primary_ident_rule = b.production_id(expr_postfix, [stmt_name]);
    let p_postfix_gen = b.production_id(expr_postfix, [stmt_gen_name]);
    let p_ep_postfix = b.production_id(expr_postfix, [postfix]);
    b.production(postfix, [primary]);
    let p_postfix_from = b.production_id(postfix, [k_from]);
    let p_postfix_record = b.production_id(postfix, [k_record]);
    let p_postfix_global = b.production_id(postfix, [k_global]);
    b.allow_conflict(p_postfix_from, p_id_with, k_with);
    b.allow_conflict(p_postfix_record, p_id_with, k_with);
    b.allow_conflict(p_postfix_global, p_id_with, k_with);
    let p_postfix_with = b.production_id(postfix, [k_with]);
    let p_postfix_not = b.production_id(postfix, [k_not]);
    b.allow_conflict(p_postfix_not, p_id_with, k_with);
    let mut ctx_dot_rules = Vec::new();
    for ctx_dot in [k_scoped, k_partial] {
        ctx_dot_rules.push(b.production_id(postfix, [ctx_dot, dot, id]));
        b.production(postfix, [ctx_dot, dot, id, type_args]);
        ctx_dot_rules.push(b.production_id(postfix, [ctx_dot, question_dot, id]));
        b.production(postfix, [ctx_dot, question_dot, id, type_args]);
    }
    let p_primary_paren = b.production_id(postfix, [lp, expr, rp]);
    let p_primary_tuple = b.production_id(postfix, [lp, tuple_lit_items, rp]);
    for paren_r in [p_primary_paren, p_cast_paren] {
        for r in [
            p_cast_predef,
            p_cast_non_expr,
            p_cast_expr,
            p_cast_args_empty,
            p_cast_paren,
            p_cast_multi_args,
            p_cast_arg_named,
            p_cast_arg_ref,
            p_cast_arg_out,
            p_cast_arg_in,
            p_cast_arg_out_decl,
            p_cast_arg_out_tuple,
        ] {
            b.commit_shift(paren_r, r, lp);
        }
        b.allow_conflict(paren_r, p_cast_bang, bang);
        for cr in [
            p_coll_items,
            p_coll_items_trail,
            p_coll_with,
            p_coll_with_trail,
            p_coll_with_items,
            p_coll_with_items_trail,
        ] {
            b.allow_conflict(paren_r, cr, ls);
        }
    }
    let p_nq_dot = b.production_id(postfix, [postfix, dot, id]);
    b.production(postfix, [postfix, dot, id, type_args]);
    b.production(postfix, [expr_postfix, ptr_arrow, id]);
    b.production(postfix, [conditional_access]);
    let p_cond_qdot = b.production_id(conditional_access, [expr_postfix, question_dot, id]);
    b.production(
        conditional_access,
        [expr_postfix, question_dot, id, type_args],
    );
    b.production(
        conditional_access,
        [expr_postfix, question_ls, arg_items, rs],
    );
    b.production(postfix, [expr_postfix, args]);
    b.production(postfix, [expr_postfix, ls, arg_items, rs]);
    b.production(postfix, [expr_postfix, plusplus]);
    b.production(postfix, [expr_postfix, minusminus]);
    let postfix_dot_step = nt_u(&mut b, "postfix_dot_step");
    b.production(postfix_dot_step, [dot, id]);
    b.production(postfix_dot_step, [dot, id, type_args]);
    b.production(postfix_dot_step, [postfix_dot_step, args]);
    let postfix_dot_tail = nt_u(&mut b, "postfix_dot_tail");
    b.production(postfix_dot_tail, [postfix_dot_step]);
    b.production(postfix_dot_tail, [postfix_dot_tail, postfix_dot_step]);
    let pp_pdt_head = nt_u(&mut b, "pp_postfix_dot_tail_head");
    let p_pp_pdt = b.production_id(pp_pdt_head, [pp_if, postfix_dot_tail]);
    b.production(pp_pdt_head, [pp_pdt_head, pp_elif, postfix_dot_tail]);
    let pp_postfix_dot_tail = nt_u(&mut b, "pp_postfix_dot_tail");
    b.production(pp_postfix_dot_tail, [pp_pdt_head, pp_endif]);
    b.production(
        pp_postfix_dot_tail,
        [pp_pdt_head, pp_else, postfix_dot_tail, pp_endif],
    );
    let postfix_dot_tail_semi = nt_u(&mut b, "postfix_dot_tail_semi");
    b.production(postfix_dot_tail_semi, [postfix_dot_tail, semi]);
    let pp_pdt_semi_head = nt_u(&mut b, "pp_postfix_dot_tail_semi_head");
    let p_pp_pdt_semi = b.production_id(pp_pdt_semi_head, [pp_if, postfix_dot_tail_semi]);
    b.production(
        pp_pdt_semi_head,
        [pp_pdt_semi_head, pp_elif, postfix_dot_tail_semi],
    );
    b.production(pp_postfix_dot_tail_semi, [pp_pdt_semi_head, pp_endif]);
    b.production(
        pp_postfix_dot_tail_semi,
        [pp_pdt_semi_head, pp_else, postfix_dot_tail_semi, pp_endif],
    );
    let p_postfix_pdt = b.production_id(postfix, [expr_postfix, pp_postfix_dot_tail]);
    b.allow_conflict(p_unary_ep, p_pp_pdt, pp_if);
    b.allow_conflict(p_unary_ep, p_pp_pdt_semi, pp_if);
    let _ = (p_ep_postfix, p_postfix_pdt);
    b.production(postfix, [expr_postfix, bang]);

    // Primary expressions (`stmt_name` lives directly on `postfix`; predefined types only appear as `int.MaxValue` / `string.Empty`).
    let p_predef_dot = b.production_id(primary, [predefined_ty, dot, id]);
    b.production(primary, [predefined_ty, dot, id, type_args]);
    for x in [
        number, string, char_lit, k_true, k_false, k_null, k_this, k_base,
    ] {
        b.production(primary, [x]);
    }

    // `new` expressions (using `new_base_ty` without rank_spec or `tuple_ty`).
    let new_base_ty = nt_u(&mut b, "new_base_ty");
    b.production(new_base_ty, [type_name]);
    b.production(new_base_ty, [predefined_ty]);
    b.production(new_base_ty, [k_void]);
    b.production(new_base_ty, [new_base_ty, question]);
    b.production(new_base_ty, [new_base_ty, star]);

    let new_arg_item = nt_u(&mut b, "new_arg_item");
    let new_arg_items = nt_u(&mut b, "new_arg_items");
    let new_args = nt_u(&mut b, "new_args");
    b.production(new_arg_item, [arg]);
    b.production(new_arg_item, [predefined_ty]);
    b.production(new_arg_item, [non_expr_cast_ty]);
    b.production(new_arg_item, [simple_typed_param]);
    let new_arg_comma = nt_u(&mut b, "new_arg_comma");
    b.production(new_arg_comma, [new_arg_item, comma]);
    let new_arg_entries = nt_u(&mut b, "new_arg_entries");
    b.production(new_arg_entries, [new_arg_comma]);
    b.production(new_arg_entries, [new_arg_entries, new_arg_comma]);
    let pp_new_arg_entries = pp_opt_group(&mut b, "pp_new_arg_entries", new_arg_entries);
    let new_arg_seq = nt_u(&mut b, "new_arg_seq");
    b.production(new_arg_seq, [new_arg_comma]);
    b.production(new_arg_seq, [pp_new_arg_entries]);
    b.production(new_arg_seq, [new_arg_seq, new_arg_comma]);
    b.production(new_arg_seq, [new_arg_seq, pp_new_arg_entries]);
    b.production(new_arg_items, [new_arg_item]);
    b.production(new_arg_items, [new_arg_seq, new_arg_item]);
    b.production(new_args, [lp, rp]);
    b.production(new_args, [lp, new_arg_items, rp]);

    let new_rank_specs = nt_u(&mut b, "new_rank_specs");
    b.production(new_rank_specs, [rank_spec]);
    b.production(new_rank_specs, [q_rank_spec]);
    b.production(new_rank_specs, [new_rank_specs, rank_spec]);
    b.production(new_rank_specs, [new_rank_specs, q_rank_spec]);

    b.production(primary, [k_new, new_base_ty, args]);
    b.production(primary, [k_new, new_base_ty, args, initializer]);
    b.production(primary, [k_new, new_base_ty, initializer]);
    b.production(primary, [k_new, new_base_ty, new_rank_specs, initializer]);
    b.production(primary, [k_new, new_base_ty, ls, arg_items, rs]);
    b.production(
        primary,
        [k_new, new_base_ty, ls, arg_items, rs, new_rank_specs],
    );
    b.production(
        primary,
        [k_new, new_base_ty, ls, arg_items, rs, initializer],
    );
    b.production(
        primary,
        [
            k_new,
            new_base_ty,
            ls,
            arg_items,
            rs,
            new_rank_specs,
            initializer,
        ],
    );
    b.production(primary, [k_new, new_base_ty, question_ls, arg_items, rs]);
    b.production(
        primary,
        [
            k_new,
            new_base_ty,
            question_ls,
            arg_items,
            rs,
            new_rank_specs,
        ],
    );
    b.production(
        primary,
        [k_new, new_base_ty, question_ls, arg_items, rs, initializer],
    );
    b.production(
        primary,
        [
            k_new,
            new_base_ty,
            question_ls,
            arg_items,
            rs,
            new_rank_specs,
            initializer,
        ],
    );
    b.production(primary, [k_new, new_args]);
    b.production(primary, [k_new, new_args, initializer]);
    b.production(primary, [k_new, new_args, new_rank_specs, initializer]);
    b.production(primary, [k_new, initializer]);
    b.production(primary, [k_new, rank_specs, initializer]);

    // `stackalloc` expressions.
    b.production(primary, [k_stackalloc, new_base_ty, ls, arg_items, rs]);
    b.production(
        primary,
        [k_stackalloc, new_base_ty, ls, arg_items, rs, initializer],
    );
    b.production(
        primary,
        [k_stackalloc, new_base_ty, question_ls, arg_items, rs],
    );
    b.production(
        primary,
        [
            k_stackalloc,
            new_base_ty,
            question_ls,
            arg_items,
            rs,
            initializer,
        ],
    );
    b.production(
        primary,
        [k_stackalloc, new_base_ty, new_rank_specs, initializer],
    );
    b.production(primary, [k_stackalloc, rank_specs, initializer]);

    // Built-in expression operators.
    b.production(primary, [k_typeof, lp, ty, rp]);
    b.production(primary, [k_sizeof, lp, ty, rp]);
    let p_primary_default = b.production_id(primary, [k_default, lp, ty, rp]);
    for d in [p_unary_default, p_unary_default_bang, p_primary_default] {
        b.allow_conflict(p_switch_empty, d, k_default);
        b.allow_conflict(p_switch_stmts, d, k_default);
        b.allow_conflict(p_switch_sections_pp, d, k_default);
        b.allow_conflict(p_switch_sections_pp_stmt, d, k_default);
        b.allow_conflict(p_switch_sections_pp_stmts, d, k_default);
    }
    b.production(primary, [k_checked, lp, expr, rp]);
    b.production(primary, [k_unchecked, lp, expr, rp]);
    b.production(primary, [k_makeref, lp, expr, rp]);
    b.production(primary, [k_reftype, lp, expr, rp]);
    b.production(primary, [k_refvalue, lp, expr, comma, ty, rp]);

    // Object / collection / anonymous initializers `{ ... }`.
    let init_items_nocomma = nt_u(&mut b, "initializer_items_nocomma");
    let init_branch = nt_u(&mut b, "initializer_pp_branch");
    b.production(init_items_nocomma, [init_item]);
    b.production(init_items_nocomma, [init_items_nocomma, comma, init_item]);
    b.production(init_branch, [init_items_nocomma]);
    b.production(init_branch, [init_items_nocomma, comma]);
    let pp_init_entries = pp_opt_group(&mut b, "pp_init_entries", init_branch);
    b.production(init_items, [init_item, comma]);
    b.production(init_items, [pp_init_entries]);
    b.production(init_items, [init_items, init_item, comma]);
    b.production(init_items, [init_items, pp_init_entries]);
    b.production(initializer, [lb, rb]);
    b.production(initializer, [lb, init_item, rb]);
    b.production(initializer, [lb, init_items, rb]);
    b.production(initializer, [lb, init_items, init_item, rb]);
    b.production(init_item, [expr]);
    b.production(init_item, [initializer]);
    b.production(init_item, [unary, assign, initializer]);
    b.production(init_item, [ls, coll_items, rs, assign, expr]);
    b.production(init_item, [ls, coll_items, rs, assign, initializer]);

    // Arguments.
    let p_args_empty = b.production_id(args, [lp, rp]);
    let p_args_items = b.production_id(args, [lp, arg_items, rp]);
    b.allow_conflict(p_postfix_with, p_args_empty, lp);
    b.allow_conflict(p_postfix_with, p_args_items, lp);
    let arg_comma = nt_u(&mut b, "arg_comma");
    b.production(arg_comma, [arg, comma]);
    let arg_entries = nt_u(&mut b, "arg_entries");
    b.production(arg_entries, [arg_comma]);
    b.production(arg_entries, [arg_entries, arg_comma]);
    let pp_arg_entries = pp_opt_group(&mut b, "pp_arg_entries", arg_entries);
    let pp_arg = pp_group(&mut b, "pp_arg", arg);
    b.production(arg_items, [arg]);
    b.production(arg_items, [pp_arg]);
    b.production(arg_items, [arg_items, comma, arg]);
    b.production(arg_items, [arg_items, comma, pp_arg]);
    b.production(arg_items, [arg_items, comma, pp_arg_entries, arg]);
    b.production(arg_items, [pp_arg_entries, arg]);
    b.production(arg, [expr]);
    b.production(arg, [id, colon, expr]);
    b.production(arg, [k_ref, expr]);
    b.production(arg, [k_out, expr]);
    b.production(arg, [k_in, expr]);
    b.production(arg, [k_out, non_tuple_ty, id]);
    b.production(arg, [k_out, lp, tuple_lit_items, rp, id]);
    b.production(arg, [id, colon, k_ref, expr]);
    b.production(arg, [id, colon, k_out, expr]);
    b.production(arg, [id, colon, k_in, expr]);
    b.production(arg, [id, colon, k_out, non_tuple_ty, id]);
    b.production(arg, [id, colon, k_out, lp, tuple_lit_items, rp, id]);

    // Patterns (`case_pattern` adds constant bitwise `|`/`&`/`^` for `case` labels and `switch` arms
    // without conflicting with `x is A | y is B` in expressions).
    let pat_const_atom = nt_u(&mut b, "pattern_constant_atom");
    let pat_const_expr = nt_u(&mut b, "pattern_constant_expr");
    let case_pat_or = nt_u(&mut b, "case_or_pattern");
    let case_pat_and = nt_u(&mut b, "case_and_pattern");
    let case_pat_not = nt_u(&mut b, "case_not_pattern");
    let case_pat_atom = nt_u(&mut b, "case_pattern_atom");
    let pat_const_bin = nt_u(&mut b, "pattern_constant_bin");
    let case_pat_bin = nt_u(&mut b, "case_pattern_bin");
    b.production(case_pattern, [case_pat_or]);
    b.production(case_pat_or, [case_pat_and]);
    b.production(case_pat_or, [case_pat_or, k_or, case_pat_and]);
    b.production(case_pat_and, [case_pat_not]);
    b.production(case_pat_and, [case_pat_and, k_and, case_pat_not]);
    b.production(case_pat_not, [case_pat_atom]);
    b.production(case_pat_not, [k_not, case_pat_not]);
    b.production(case_pat_atom, [pat_atom]);
    b.production(case_pat_atom, [case_pat_bin]);

    let pat_or_tail = nt_u(&mut b, "pattern_or_tail");
    b.production(pat_or_tail, [k_or, pat_and]);
    b.production(pat_or_tail, [pat_or_tail, k_or, pat_and]);
    let pp_pat_or_head = nt_u(&mut b, "pp_pattern_or_tail_head");
    let p_pp_pat_or = b.production_id(pp_pat_or_head, [pp_if, pat_or_tail]);
    b.production(pp_pat_or_head, [pp_pat_or_head, pp_elif, pat_or_tail]);
    let pp_pat_or_tail = nt_u(&mut b, "pp_pattern_or_tail");
    b.production(pp_pat_or_tail, [pp_pat_or_head, pp_endif]);
    b.production(
        pp_pat_or_tail,
        [pp_pat_or_head, pp_else, pat_or_tail, pp_endif],
    );
    let p_pattern_or = b.production_id(pattern, [pat_or]);
    let p_pat_or_and = b.production_id(pat_or, [pat_and]);
    let p_pat_or_step = b.production_id(pat_or, [pat_or, k_or, pat_and]);
    b.production(pat_or, [pat_or, pp_pat_or_tail]);
    let _ = (p_pp_add_empty, p_pp_add_items, p_shift_add, p_pp_pat_or);
    let pat_and_tail = nt_u(&mut b, "pattern_and_tail");
    b.production(pat_and_tail, [k_and, pat_not]);
    b.production(pat_and_tail, [pat_and_tail, k_and, pat_not]);
    let pp_pat_and_head = nt_u(&mut b, "pp_pattern_and_tail_head");
    let p_pp_pat_and = b.production_id(pp_pat_and_head, [pp_if, pat_and_tail]);
    b.production(pp_pat_and_head, [pp_pat_and_head, pp_elif, pat_and_tail]);
    let pp_pat_and_tail = nt_u(&mut b, "pp_pattern_and_tail");
    b.production(pp_pat_and_tail, [pp_pat_and_head, pp_endif]);
    b.production(
        pp_pat_and_tail,
        [pp_pat_and_head, pp_else, pat_and_tail, pp_endif],
    );
    let p_pat_and_base = b.production_id(pat_and, [pat_not]);
    let p_pat_and_step = b.production_id(pat_and, [pat_and, k_and, pat_not]);
    let p_pat_and_pp = b.production_id(pat_and, [pat_and, pp_pat_and_tail]);
    for r_pand in [
        p_pattern_or,
        p_pat_and_base,
        p_pat_and_step,
        p_pat_and_pp,
        p_pat_or_and,
        p_pat_or_step,
    ] {
        b.allow_conflict(r_pand, p_pp_pat_or, pp_if);
        b.allow_conflict(r_pand, p_pp_pat_and, pp_if);
    }
    b.production(pat_not, [pat_atom]);
    b.production(pat_not, [k_not, pat_not]);

    let pat_const = nt_u(&mut b, "pattern_constant");
    b.production(pat_const, [number]);
    b.production(pat_const, [string]);
    b.production(pat_const, [char_lit]);
    b.production(pat_const, [k_true]);
    b.production(pat_const, [k_false]);
    b.production(pat_const, [k_null]);
    b.production(pat_const, [k_default]);
    b.production(pat_const, [minus, number]);
    b.production(pat_const, [plus, number]);
    b.production(pat_const, [tilde, number]);
    b.production(pat_const, [minus, stmt_name]);
    b.production(pat_const, [plus, stmt_name]);
    b.production(pat_const, [tilde, stmt_name]);
    b.production(pat_const, [predefined_ty, dot, id]);
    b.production(pat_const_atom, [pat_const]);
    b.production(pat_const_atom, [stmt_name]);
    b.production(pat_const_atom, [lp, pat_const_expr, rp]);
    b.production(pat_const_expr, [pat_const_atom]);
    for cop in [
        star, slash, percent, plus, minus, shl, bit_or, bit_xor, bit_and,
    ] {
        b.production(pat_const_expr, [pat_const_expr, cop, pat_const_atom]);
    }

    let sub_pats = nt_u(&mut b, "subpatterns");
    let sub_pat = nt_u(&mut b, "subpattern");
    b.production(sub_pat, [pattern]);
    b.production(sub_pat, [stmt_name, colon, pattern]);
    b.production(sub_pats, [sub_pat]);
    b.production(sub_pats, [sub_pats, comma, sub_pat]);

    let prop_pat = nt_u(&mut b, "property_pattern");
    b.production(prop_pat, [lb, rb]);
    b.production(prop_pat, [lb, sub_pats, rb]);
    b.production(prop_pat, [lb, sub_pats, comma, rb]);

    let pos_pat = nt_u(&mut b, "positional_pattern");
    b.production(pos_pat, [lp, rp]);
    b.production(pos_pat, [lp, sub_pats, rp]);

    let list_pat_items = nt_u(&mut b, "list_pattern_items");
    let list_pat_item = nt_u(&mut b, "list_pattern_item");
    b.production(list_pat_item, [pattern]);
    b.production(list_pat_item, [dotdot]);
    b.production(list_pat_item, [dotdot, pattern]);
    b.production(list_pat_items, [list_pat_item]);
    b.production(list_pat_items, [list_pat_items, comma, list_pat_item]);

    let opt_pat_id = nt_u(&mut b, "opt_pat_id");
    let p_opt_pat_id_empty = b.production_id(opt_pat_id, []);
    let p_opt_pat_id_some = b.production_id(opt_pat_id, [pat_desig_id]);

    let pat_ty = nt_u(&mut b, "pat_type");
    b.production(pat_ty, [stmt_type_name]);
    b.production(pat_ty, [predefined_ty]);
    b.production(pat_ty, [pat_ty, rank_spec]);
    b.production(pat_ty, [pat_ty, q_rank_spec]);
    b.production(pat_ty, [pat_ty, star]);
    b.production(pat_ty, [pos_pat, rank_spec]);
    b.production(pat_ty, [pos_pat, q_rank_spec]);
    let p_pat_ty_q = b.production_id(pat_ty, [pat_ty, question]);

    let p_pat_atom_ty = b.production_id(pat_atom, [pat_ty]);
    b.allow_conflict(p_pat_ty_q, p_pat_atom_ty, question);
    let p_pat_atom_ty_id = b.production_id(pat_atom, [pat_ty, pat_desig_id]);
    b.production(pat_atom, [pat_ty, pos_pat, opt_pat_id]);
    b.production(pat_atom, [pat_ty, prop_pat, opt_pat_id]);
    b.production(pat_atom, [pat_ty, pos_pat, prop_pat, opt_pat_id]);
    let pat_dot_chain = nt_u(&mut b, "pat_dot_chain");
    b.production(pat_dot_chain, [dot, id]);
    b.production(pat_dot_chain, [pat_dot_chain, dot, id]);
    b.production(pat_atom, [pos_pat, opt_pat_id]);
    b.production(pat_atom, [pos_pat, pat_id, pat_dot_chain]);
    b.production(pat_atom, [pos_pat, pat_const]);
    b.production(pat_atom, [pos_pat, prop_pat, opt_pat_id]);
    b.production(pat_atom, [prop_pat, opt_pat_id]);
    b.production(pat_atom, [pat_const]);
    b.production(pat_atom, [pat_const_bin]);
    b.production(pat_const_bin, [pat_const, star, pat_const_atom]);
    b.production(pat_const_bin, [pat_const_bin, star, pat_const_atom]);
    for cop in [slash, percent, plus, minus, shl] {
        b.production(pat_const_bin, [pat_ty, cop, pat_const_atom]);
        b.production(pat_const_bin, [pat_const, cop, pat_const_atom]);
        b.production(pat_const_bin, [pat_const_bin, cop, pat_const_atom]);
    }
    for bop in [bit_or, bit_xor, bit_and] {
        b.production(case_pat_bin, [pat_ty, bop, pat_const_atom]);
        b.production(case_pat_bin, [pat_const, bop, pat_const_atom]);
        b.production(case_pat_bin, [pat_const_bin, bop, pat_const_atom]);
        b.production(case_pat_bin, [case_pat_bin, bop, pat_const_atom]);
    }
    for rel_op in [lt, gt, le, ge] {
        b.production(pat_atom, [rel_op, shift_expr]);
    }
    for r_sh in [p_shift_add, p_shift_shl] {
        b.allow_conflict(r_sh, p_pp_add_empty, pp_if);
        b.allow_conflict(r_sh, p_pp_add_items, pp_if);
    }
    b.production(pat_atom, [empty_brackets, opt_pat_id]);
    b.production(pat_atom, [ls, list_pat_items, rs, opt_pat_id]);
    b.production(pat_atom, [ls, list_pat_items, comma, rs, opt_pat_id]);
    for &(ltok, lrule) in &linq_id_rules {
        b.allow_conflict(p_pat_atom_ty, lrule, ltok);
        b.allow_conflict(p_opt_pat_id_empty, lrule, ltok);
        b.allow_conflict(p_primary_paren, lrule, ltok);
        b.allow_conflict(p_cast_paren, lrule, ltok);
    }

    // LINQ query expressions (clause expressions use `query_val` so unparenthesized nested queries/lambdas never dangle `into`).
    let query_val = nt_u(&mut b, "query_val");
    b.production(query_val, [guard_cond]);
    b.production(query_val, [unary, assign, query_val]);
    b.production(query_val, [coll_expr]);

    let from_clause = nt_u(&mut b, "from_clause");
    b.production(from_clause, [k_from, id, k_in, query_val]);
    b.production(from_clause, [k_from, non_tuple_ty, id, k_in, query_val]);
    let query_body = nt_u(&mut b, "query_body");
    let query_clauses = nt_u(&mut b, "query_clauses");
    let query_clause = nt_u(&mut b, "query_clause");
    let orderings = nt_u(&mut b, "orderings");
    let ordering = nt_u(&mut b, "ordering");
    b.production(ordering, [query_val]);
    b.production(ordering, [query_val, k_ascending]);
    b.production(ordering, [query_val, k_descending]);
    b.production(orderings, [ordering]);
    b.production(orderings, [orderings, comma, ordering]);
    b.production(query_clause, [from_clause]);
    b.production(query_clause, [k_let, id, assign, query_val]);
    b.production(query_clause, [k_where, query_val]);
    b.production(
        query_clause,
        [
            k_join, id, k_in, query_val, k_on, query_val, k_equals, query_val,
        ],
    );
    b.production(
        query_clause,
        [
            k_join, id, k_in, query_val, k_on, query_val, k_equals, query_val, k_into, id,
        ],
    );
    b.production(
        query_clause,
        [
            k_join, ty, id, k_in, query_val, k_on, query_val, k_equals, query_val,
        ],
    );
    b.production(
        query_clause,
        [
            k_join, ty, id, k_in, query_val, k_on, query_val, k_equals, query_val, k_into, id,
        ],
    );
    b.production(query_clause, [k_orderby, orderings]);
    b.production(query_clauses, []);
    b.production(query_clauses, [query_clauses, query_clause]);
    let select_or_group = nt_u(&mut b, "select_or_group");
    b.production(select_or_group, [k_select, query_val]);
    b.production(select_or_group, [k_group, query_val, k_by, query_val]);
    b.production(query_body, [query_clauses, select_or_group]);
    b.production(
        query_body,
        [query_clauses, select_or_group, k_into, id, query_body],
    );
    b.production(query_expr, [from_clause, query_body]);

    b.allow_conflict(p_stmt_type_name, primary_ident_rule, question);
    b.allow_conflict(p_stmt_type_name, primary_ident_rule, star);
    b.allow_conflict(p_stmt_type_name, primary_ident_rule, k_with);
    b.allow_conflict(p_stmt_type_name_gen, p_postfix_gen, question);
    b.allow_conflict(p_stmt_type_name_gen, p_postfix_gen, star);
    b.allow_conflict(p_stmt_type_name_gen, p_postfix_gen, k_with);
    for r in [
        primary_ident_rule,
        p_cast_postfix_name,
        p_stmt_gen_dot,
        p_nq_dot,
        p_cond_qdot,
        p_predef_dot,
        p_cast_dot,
        p_cast_qdot,
    ]
    .into_iter()
    .chain(ctx_dot_rules)
    {
        b.allow_conflict(r, p_type_args_empty, lt);
        b.allow_conflict(r, p_type_args_list, lt);
        b.allow_conflict(r, p_type_args_unbound, lt);
    }

    b.allow_conflict(p_primary_tuple, p_local_tuple_q, question);
    b.allow_conflict(p_primary_tuple, p_local_tuple_q_rank, question);
    b.allow_conflict(p_primary_tuple, p_id_with, k_with);

    b.start(file);
    b.compile().expect("C# grammar tables compile")
}

fn ident() -> Regex {
    let cont = Regex::range(0x80, 0xbf);
    // Exclude UTF-8 BOM (0xEF 0xBB 0xBF) and NBSP (0xC2 0xA0) so skipped whitespace never merges with identifiers!
    let utf8_non_bom = Regex::choice([
        Regex::sequence([
            Regex::byte(0xc2),
            Regex::Bytes(vec![(0x80, 0x9f), (0xa1, 0xbf)]),
        ]),
        Regex::sequence([Regex::range(0xc3, 0xdf), cont.clone()]),
        Regex::sequence([Regex::range(0xe0, 0xee), cont.clone(), cont.clone()]),
        Regex::sequence([
            Regex::byte(0xef),
            Regex::Bytes(vec![(0x80, 0xba), (0xbc, 0xbf)]),
            cont.clone(),
        ]),
        Regex::sequence([
            Regex::byte(0xef),
            Regex::byte(0xbb),
            Regex::Bytes(vec![(0x80, 0xbe)]),
        ]),
        Regex::sequence([Regex::range(0xf0, 0xf4), cont.clone(), cont.clone(), cont]),
    ]);
    let first = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        utf8_non_bom,
    ]);
    let rest = Regex::choice([first.clone(), Regex::range(b'0', b'9')]);
    Regex::sequence([Regex::byte(b'@').optional(), first, rest.zero_or_more()])
}

fn number() -> Regex {
    let digit = Regex::range(b'0', b'9');
    let dsep = Regex::choice([digit.clone(), Regex::byte(b'_')]);
    let dec = Regex::sequence([digit.clone(), dsep.clone().zero_or_more()]);
    let hex_d = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let hex = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"xX"),
        Regex::byte(b'_').zero_or_more(),
        hex_d.clone(),
        Regex::choice([hex_d, Regex::byte(b'_')]).zero_or_more(),
    ]);
    let bin_d = Regex::bytes(b"01");
    let bin = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"bB"),
        Regex::byte(b'_').zero_or_more(),
        bin_d.clone(),
        Regex::choice([bin_d, Regex::byte(b'_')]).zero_or_more(),
    ]);
    let exp = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
        dec.clone(),
    ]);
    let real_suf = Regex::bytes(b"fFdDmM");
    let int_suf = Regex::choice([
        Regex::literal("ul"),
        Regex::literal("uL"),
        Regex::literal("Ul"),
        Regex::literal("UL"),
        Regex::literal("lu"),
        Regex::literal("lU"),
        Regex::literal("Lu"),
        Regex::literal("LU"),
        Regex::bytes(b"uUlL"),
    ]);
    let real = Regex::choice([
        Regex::sequence([
            dec.clone(),
            Regex::byte(b'.'),
            dec.clone(),
            exp.clone().optional(),
            real_suf.clone().optional(),
        ]),
        Regex::sequence([
            Regex::byte(b'.'),
            dec.clone(),
            exp.clone().optional(),
            real_suf.clone().optional(),
        ]),
        Regex::sequence([dec.clone(), exp, real_suf.clone().optional()]),
        Regex::sequence([dec.clone(), real_suf]),
    ]);
    let integer = Regex::sequence([Regex::choice([hex, bin, dec]), int_suf.optional()]);
    Regex::choice([real, integer])
}

fn string_literal() -> Regex {
    let u8_suf = Regex::choice([Regex::literal("u8"), Regex::literal("U8")]).optional();
    let esc = Regex::sequence([Regex::byte(b'\\'), Regex::range(0x00, 0xff)]);
    let regular_char = Regex::choice([
        esc.clone(),
        Regex::Bytes(vec![
            (0x00, b'\n' - 1),
            (b'\n' + 1, b'\r' - 1),
            (b'\r' + 1, b'"' - 1),
            (b'"' + 1, b'\\' - 1),
            (b'\\' + 1, 0xff),
        ]),
    ]);
    let regular = Regex::sequence([
        Regex::byte(b'"'),
        regular_char.clone().zero_or_more(),
        Regex::byte(b'"'),
        u8_suf.clone(),
    ]);

    let verbatim_char = Regex::choice([
        Regex::literal("\"\""),
        Regex::Bytes(vec![(0x00, b'"' - 1), (b'"' + 1, 0xff)]),
    ]);
    let verbatim = Regex::sequence([
        Regex::literal("@\""),
        verbatim_char.clone().zero_or_more(),
        Regex::byte(b'"'),
        u8_suf.clone(),
    ]);

    let interp_inner_char = Regex::choice([
        regular.clone(),
        verbatim.clone(),
        char_literal(),
        Regex::Bytes(vec![
            (0x00, b'"' - 1),
            (b'"' + 1, b'\'' - 1),
            (b'\'' + 1, b'{' - 1),
            (b'{' + 1, b'}' - 1),
            (b'}' + 1, 0xff),
        ]),
    ]);
    let interp_hole = Regex::sequence([
        Regex::byte(b'{'),
        Regex::choice([
            interp_inner_char.clone(),
            Regex::sequence([
                Regex::byte(b'{'),
                interp_inner_char.clone().zero_or_more(),
                Regex::byte(b'}'),
            ]),
        ])
        .zero_or_more(),
        Regex::byte(b'}'),
    ]);
    let interp_body = Regex::choice([
        Regex::literal("{{"),
        Regex::literal("}}"),
        interp_hole.clone(),
        esc,
        Regex::Bytes(vec![
            (0x00, b'\n' - 1),
            (b'\n' + 1, b'\r' - 1),
            (b'\r' + 1, b'"' - 1),
            (b'"' + 1, b'\\' - 1),
            (b'\\' + 1, b'{' - 1),
            (b'{' + 1, 0xff),
        ]),
    ]);
    let interp = Regex::sequence([
        Regex::literal("$\""),
        interp_body.zero_or_more(),
        Regex::byte(b'"'),
        u8_suf.clone(),
    ]);

    let interp_verbatim_body = Regex::choice([
        Regex::literal("\"\""),
        Regex::literal("{{"),
        Regex::literal("}}"),
        interp_hole,
        Regex::Bytes(vec![
            (0x00, b'"' - 1),
            (b'"' + 1, b'{' - 1),
            (b'{' + 1, 0xff),
        ]),
    ]);
    let interp_verbatim = Regex::sequence([
        Regex::choice([Regex::literal("$@\""), Regex::literal("@$\"")]),
        interp_verbatim_body.zero_or_more(),
        Regex::byte(b'"'),
        u8_suf.clone(),
    ]);

    let not_q = Regex::Bytes(vec![(0x00, b'"' - 1), (b'"' + 1, 0xff)]);
    let raw3_body = Regex::choice([
        not_q.clone(),
        Regex::sequence([Regex::byte(b'"'), not_q.clone()]),
        Regex::sequence([Regex::literal("\"\""), not_q.clone()]),
    ]);
    let raw3 = Regex::sequence([
        Regex::byte(b'$').zero_or_more(),
        Regex::literal("\"\"\""),
        raw3_body.zero_or_more(),
        Regex::literal("\"\"\""),
        u8_suf.clone(),
    ]);
    let raw4_body = Regex::choice([
        not_q.clone(),
        Regex::sequence([Regex::byte(b'"'), not_q.clone()]),
        Regex::sequence([Regex::literal("\"\""), not_q.clone()]),
        Regex::sequence([Regex::literal("\"\"\""), not_q]),
    ]);
    let raw4 = Regex::sequence([
        Regex::byte(b'$').zero_or_more(),
        Regex::literal("\"\"\"\""),
        raw4_body.zero_or_more(),
        Regex::literal("\"\"\"\""),
        u8_suf,
    ]);

    Regex::choice([raw4, raw3, interp_verbatim, interp, verbatim, regular])
}

fn char_literal() -> Regex {
    let escaped = Regex::sequence([
        Regex::byte(b'\\'),
        Regex::choice([
            Regex::byte(b'\''),
            Regex::byte(b'\\'),
            Regex::Bytes(vec![
                (0x09, b'\n' - 1),
                (b'\n' + 1, b'\r' - 1),
                (b'\r' + 1, b'\'' - 1),
                (b'\'' + 1, 0xff),
            ])
            .one_or_more(),
        ]),
    ]);
    let normal = Regex::Bytes(vec![
        (0x09, b'\n' - 1),
        (b'\n' + 1, b'\r' - 1),
        (b'\r' + 1, b'\'' - 1),
        (b'\'' + 1, b'\\' - 1),
        (b'\\' + 1, 0xff),
    ])
    .one_or_more();
    Regex::sequence([
        Regex::byte(b'\''),
        Regex::choice([escaped, normal]),
        Regex::byte(b'\''),
    ])
}

#[cfg(test)]
mod tests;
