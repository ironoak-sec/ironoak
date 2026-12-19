//! A structured C++ grammar for the table-driven Ironoak parser.

use std::sync::OnceLock;

use ironoak_abi::{ContextGrammar, Grammar, MODE_POP, MODE_PUSH, ModeAction};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};

/// Returns immutable grammar tables that remain valid for the life of the process.
pub fn grammar() -> &'static Grammar {
    &context_grammar().modes.common
}

/// Returns grammar tables with scoped class-name classification.
pub fn context_grammar() -> &'static ContextGrammar {
    tables()
        .as_context_abi()
        .expect("C++ class names use ABI3 context tables")
}

/// Returns the owned grammar tables used by the C++ parser.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(|| build().expect("valid C++ grammar tables"))
}

fn build() -> Result<OwnedGrammar, ironoak_grammar::CompileError> {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    g.limits(Limits {
        max_lr_states: 32_768,
        max_lr_items: 24_000_000,
        ..Limits::default()
    });
    g.skip("whitespace", Regex::bytes(b" \t\r\x0b\x0c").one_or_more());
    let newline_trivia = g.skip("newline_trivia", Regex::byte(b'\n'));
    let continuation = Regex::sequence([
        Regex::byte(b'\\'),
        Regex::byte(b'\r').optional(),
        Regex::byte(b'\n'),
    ]);
    g.skip("line_continuation", continuation.clone());
    let line_comment = Regex::sequence([
        Regex::literal("//"),
        Regex::choice([not_bytes(b"\r\n"), continuation.clone()]).zero_or_more(),
    ]);
    g.skip("line_comment", line_comment.clone());
    let comment_star = Regex::byte(b'*');
    let block_comment = Regex::sequence([
        Regex::literal("/*"),
        Regex::choice([
            not_bytes(b"*"),
            Regex::sequence([comment_star.clone().one_or_more(), not_bytes(b"*/")]),
        ])
        .zero_or_more(),
        comment_star.one_or_more(),
        Regex::byte(b'/'),
    ]);
    g.skip("block_comment", block_comment.clone());

    let mut keyword_tokens = Vec::new();
    let mut keyword = |word: &str| {
        let token = g.terminal(format!("keyword_{word}"), Regex::literal(word), false);
        keyword_tokens.push(token);
        token
    };
    let k_namespace = keyword("namespace");
    let k_module = keyword("module");
    let k_import = keyword("import");
    let k_export = keyword("export");
    let k_using = keyword("using");
    let k_class = keyword("class");
    let k_struct = keyword("struct");
    let k_union = keyword("union");
    let k_enum = keyword("enum");
    let k_public = keyword("public");
    let k_private = keyword("private");
    let k_protected = keyword("protected");
    let k_virtual = keyword("virtual");
    let k_final = keyword("final");
    let k_override = keyword("override");
    let k_explicit = keyword("explicit");
    let k_inline = keyword("inline");
    let k_static = keyword("static");
    let k_friend = keyword("friend");
    let k_new = keyword("new");
    let k_delete = keyword("delete");
    let k_this = keyword("this");
    let k_return = keyword("return");
    let k_co_return = keyword("co_return");
    let k_co_await = keyword("co_await");
    let k_co_yield = keyword("co_yield");
    let k_throw = keyword("throw");
    let k_try = keyword("try");
    let k_catch = keyword("catch");
    let k_sizeof = keyword("sizeof");
    let k_decltype = keyword("decltype");
    let k_if = keyword("if");
    let k_else = keyword("else");
    let k_while = keyword("while");
    let k_do = keyword("do");
    let k_for = keyword("for");
    let k_break = keyword("break");
    let k_continue = keyword("continue");
    let k_goto = keyword("goto");
    let k_switch = keyword("switch");
    let k_case = keyword("case");
    let k_default = keyword("default");
    let k_operator = keyword("operator");
    let k_template = keyword("template");
    let k_typename = keyword("typename");
    let k_typedef = keyword("typedef");
    let k_void = keyword("void");
    let k_bool = keyword("bool");
    let k_char = keyword("char");
    let k_wchar = keyword("wchar_t");
    let k_short = keyword("short");
    let k_int = keyword("int");
    let k_long = keyword("long");
    let k_float = keyword("float");
    let k_double = keyword("double");
    let k_signed = keyword("signed");
    let k_unsigned = keyword("unsigned");
    let k_bitint = keyword("_BitInt");
    let k_auto = keyword("auto");
    let k_const = keyword("const");
    let k_int128 = keyword("__int128");
    let k_constexpr = keyword("constexpr");
    let k_consteval = keyword("consteval");
    let k_constinit = keyword("constinit");
    let k_extern = keyword("extern");
    let k_noexcept = keyword("noexcept");
    let k_static_assert = keyword("static_assert");
    let k_attribute = keyword("__attribute__");
    let k_static_cast = keyword("static_cast");
    let k_dynamic_cast = keyword("dynamic_cast");
    let k_const_cast = keyword("const_cast");
    let k_reinterpret_cast = keyword("reinterpret_cast");
    let k_and = keyword("and");
    let k_or = keyword("or");
    let k_not = keyword("not");
    let k_not_eq = keyword("not_eq");
    let k_and_eq = keyword("and_eq");
    let k_or_eq = keyword("or_eq");
    let k_xor = keyword("xor");
    let k_xor_eq = keyword("xor_eq");
    let k_bitand = keyword("bitand");
    let k_bitor = keyword("bitor");
    let k_compl = keyword("compl");
    let k_mutable = keyword("mutable");
    let k_concept = keyword("concept");
    let k_requires = keyword("requires");
    let k_extension = keyword("__extension__");
    let k_atomic = keyword("_Atomic");
    let k_generic = keyword("_Generic");
    let k_offsetof = keyword("offsetof");
    let k_thread = g.terminal(
        "keyword_thread_local",
        Regex::choice([
            Regex::literal("thread_local"),
            Regex::literal("__thread"),
            Regex::literal("_Thread_local"),
        ]),
        false,
    );
    let k_restrict = g.terminal(
        "keyword_restrict",
        Regex::choice([
            Regex::literal("restrict"),
            Regex::literal("__restrict"),
            Regex::literal("__restrict__"),
        ]),
        false,
    );
    let k_ms_ptr = g.terminal(
        "keyword_ms_ptr_qualifier",
        Regex::choice([
            Regex::literal("__sptr"),
            Regex::literal("__uptr"),
            Regex::literal("__unaligned"),
        ]),
        false,
    );
    let k_alignas = g.terminal(
        "keyword_alignas",
        Regex::choice([Regex::literal("alignas"), Regex::literal("_Alignas")]),
        false,
    );
    let k_alignof = g.terminal(
        "keyword_alignof",
        Regex::choice([
            Regex::literal("alignof"),
            Regex::literal("__alignof__"),
            Regex::literal("__alignof"),
            Regex::literal("_Alignof"),
        ]),
        false,
    );
    let k_asm_ext = g.terminal(
        "keyword_gnu_asm",
        Regex::choice([Regex::literal("__asm__"), Regex::literal("__asm")]),
        false,
    );
    let k_true = g.terminal("true", Regex::literal("true"), false);
    let k_false = g.terminal("false", Regex::literal("false"), false);
    let null_pointer = g.terminal("null_pointer_literal", Regex::literal("nullptr"), true);
    let directive = |word: &str| {
        Regex::sequence([
            Regex::byte(b'#'),
            Regex::bytes(b" \t\x0b\x0c").zero_or_more(),
            Regex::literal(word),
        ])
    };
    let pp_include = g.terminal("include_directive_token", directive("include"), false);
    let pp_pragma = g.terminal("pragma_directive_token", directive("pragma"), false);
    let pp_define = g.terminal("define_directive_token", directive("define"), false);
    let pp_undef = g.terminal("undef_directive_token", directive("undef"), false);
    let pp_error = g.terminal(
        "error_directive_token",
        Regex::sequence([
            Regex::byte(b'#'),
            Regex::bytes(b" \t\x0b\x0c").zero_or_more(),
            Regex::choice([
                Regex::literal("error"),
                Regex::literal("warning"),
                Regex::literal("line"),
            ]),
        ]),
        false,
    );
    let pp_if = g.terminal("if_directive_token", directive("if"), false);
    let pp_ifdef = g.terminal("ifdef_directive_token", directive("ifdef"), false);
    let pp_ifndef = g.terminal("ifndef_directive_token", directive("ifndef"), false);
    let pp_elif = g.terminal("elif_directive_token", directive("elif"), false);
    let pp_elifdef = g.terminal("elifdef_directive_token", directive("elifdef"), false);
    let pp_elifndef = g.terminal("elifndef_directive_token", directive("elifndef"), false);
    let pp_else = g.terminal("else_directive_token", directive("else"), false);
    let pp_endif = g.terminal("endif_directive_token", directive("endif"), false);
    let pp_defined = g.terminal("defined", Regex::literal("defined"), false);
    let raw_id = g.terminal("identifier", identifier(), true);
    let pp_id = g.terminal("preprocessor_identifier", identifier(), true);
    let type_id = g.terminal("type_identifier", Regex::choice([]), true);
    let number = g.terminal("number_literal", number(), true);
    let pp_number = g.terminal("preprocessor_number", preprocessing_number(), true);
    let string = g.terminal("string_literal", quoted(b'"'), true);
    let char_lit = g.terminal("char_literal", quoted(b'\''), true);
    let literal_prefix = Regex::choice([Regex::literal("u8"), Regex::bytes(b"uUL")]);
    // Keep separated encoding prefixes out of unresolved macro fragments.
    let invalid_encoded_string = g.terminal(
        "invalid_encoded_string_literal",
        Regex::sequence([
            literal_prefix.clone(),
            Regex::choice([
                Regex::bytes(b" \t\r\n\x0b\x0c"),
                continuation,
                line_comment,
                block_comment,
            ])
            .one_or_more(),
            quoted(b'"'),
        ]),
        true,
    );
    let encoded_string = g.terminal(
        "encoded_string_literal",
        Regex::sequence([literal_prefix.clone(), quoted(b'"')]),
        true,
    );
    let user_defined_string = g.terminal(
        "user_defined_string_literal",
        Regex::sequence([
            literal_prefix.clone().optional(),
            quoted(b'"'),
            identifier(),
        ]),
        true,
    );
    let encoded_char = g.terminal(
        "encoded_char_literal",
        Regex::sequence([literal_prefix, quoted(b'\'')]),
        true,
    );
    let raw_string = g.terminal("raw_string_literal", raw_string_regex(), true);
    let punct = |g: &mut GrammarBuilder, s: &str| g.terminal(s, Regex::literal(s), false);
    let (
        lb,
        rb,
        lp,
        rp,
        semi,
        comma,
        colon,
        scope,
        star,
        amp,
        eq,
        plus,
        minus,
        slash,
        percent,
        bang,
        tilde,
        dot,
        arrow,
        lt,
        gt,
        lbracket,
        rbracket,
    ) = (
        punct(&mut g, "{"),
        punct(&mut g, "}"),
        punct(&mut g, "("),
        punct(&mut g, ")"),
        punct(&mut g, ";"),
        punct(&mut g, ","),
        punct(&mut g, ":"),
        punct(&mut g, "::"),
        punct(&mut g, "*"),
        punct(&mut g, "&"),
        punct(&mut g, "="),
        punct(&mut g, "+"),
        punct(&mut g, "-"),
        punct(&mut g, "/"),
        punct(&mut g, "%"),
        punct(&mut g, "!"),
        punct(&mut g, "~"),
        punct(&mut g, "."),
        punct(&mut g, "->"),
        punct(&mut g, "<"),
        punct(&mut g, ">"),
        punct(&mut g, "["),
        punct(&mut g, "]"),
    );
    let operators = [
        "==", "!=", "<=", ">=", "&&", "||", "++", "--", "+=", "-=", "*=", "/=", "<<", ">>",
    ];
    let mut op = Vec::new();
    for value in operators {
        op.push(punct(&mut g, value));
    }
    let (eqeq, neq, lte, gte, andand, oror, inc, dec, plus_eq, minus_eq, mul_eq, div_eq, shl, shr) = (
        op[0], op[1], op[2], op[3], op[4], op[5], op[6], op[7], op[8], op[9], op[10], op[11],
        op[12], op[13],
    );
    g.prefix_alternative(shr, gt, 1);
    let question = punct(&mut g, "?");
    let spaceship = punct(&mut g, "<=>");

    let pipe = punct(&mut g, "|");
    let caret = punct(&mut g, "^");
    let reflection_operator = punct(&mut g, "^^");
    let hash = punct(&mut g, "#");
    let hashhash = punct(&mut g, "##");
    let ellipsis = punct(&mut g, "...");
    let mut replacement_operators = Vec::new();
    for value in ["%=", "&=", "|=", "^=", "<<=", ">>=", ".*", "->*"] {
        replacement_operators.push(punct(&mut g, value));
    }
    let (dot_star, arrow_star) = (replacement_operators[6], replacement_operators[7]);
    let directive_mode = g.lexer_mode("preprocessor_directive");
    g.copy_lexer_mode(LexerMode::DEFAULT, directive_mode);
    for word in [
        k_namespace,
        k_module,
        k_import,
        k_export,
        k_using,
        k_class,
        k_struct,
        k_union,
        k_enum,
        k_public,
        k_private,
        k_protected,
        k_virtual,
        k_final,
        k_override,
        k_explicit,
        k_inline,
        k_static,
        k_friend,
        k_new,
        k_delete,
        k_this,
        k_return,
        k_co_return,
        k_co_await,
        k_co_yield,
        k_throw,
        k_try,
        k_catch,
        k_sizeof,
        k_decltype,
        k_if,
        k_else,
        k_while,
        k_do,
        k_for,
        k_break,
        k_continue,
        k_goto,
        k_switch,
        k_case,
        k_default,
        k_operator,
        k_template,
        k_typename,
        k_typedef,
        k_void,
        k_bool,
        k_char,
        k_wchar,
        k_short,
        k_int,
        k_long,
        k_float,
        k_double,
        k_signed,
        k_unsigned,
        k_auto,
        k_const,
        k_int128,
        k_constexpr,
        k_consteval,
        k_constinit,
        k_extern,
        k_noexcept,
        k_static_assert,
        k_attribute,
        k_static_cast,
        k_dynamic_cast,
        k_const_cast,
        k_reinterpret_cast,
        k_and,
        k_or,
        k_not,
        k_not_eq,
        k_and_eq,
        k_or_eq,
        k_xor,
        k_xor_eq,
        k_bitand,
        k_bitor,
        k_compl,
        k_mutable,
        k_concept,
        k_requires,
        k_extension,
        k_atomic,
        k_thread,
        k_generic,
        k_offsetof,
        k_restrict,
        k_ms_ptr,
        k_alignas,
        k_alignof,
        k_asm_ext,
        k_true,
        k_false,
        null_pointer,
        raw_id,
        number,
        invalid_encoded_string,
        user_defined_string,
        newline_trivia,
    ] {
        g.set_token_modes(word, &[LexerMode::DEFAULT]);
    }
    for word in [pp_defined, pp_id, pp_number, hash, hashhash] {
        g.set_token_modes(word, &[directive_mode]);
    }
    let directive_newline = g.terminal("preprocessor_newline", Regex::byte(b'\n'), false);
    g.set_token_modes(directive_newline, &[directive_mode]);
    for start in [
        pp_include,
        pp_pragma,
        pp_define,
        pp_undef,
        pp_error,
        pp_if,
        pp_ifdef,
        pp_ifndef,
        pp_elif,
        pp_elifdef,
        pp_elifndef,
        pp_else,
        pp_endif,
    ] {
        g.set_token_modes(start, &[LexerMode::DEFAULT]);
        g.mode_action(
            LexerMode::DEFAULT,
            start,
            ModeAction {
                operation: MODE_PUSH,
                target: directive_mode.id(),
            },
        );
    }
    g.mode_action(
        directive_mode,
        directive_newline,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );

    let source = g.nonterminal("translation_unit", true);
    let items = g.nonterminal("declaration_list", false);
    let item = g.nonterminal("declaration_or_definition", false);
    let template = g.nonterminal("template_declaration", true);
    let constructor_template = g.nonterminal("constructor_template_declaration", true);
    let conversion_template = g.nonterminal("conversion_function_template", true);
    let conversion_decl_template = g.nonterminal("conversion_function_template_declaration", false);
    let instantiation = g.nonterminal("template_instantiation", true);
    let instantiation_body = g.nonterminal("template_instantiation_body", false);
    let declaration_modifier = g.nonterminal("unresolved_declaration_modifier", true);
    let template_item = g.nonterminal("template_declaration_body", false);
    let template_parameters = g.nonterminal("template_parameter_list", true);
    let template_parameter = g.nonterminal("template_parameter", true);
    let template_parameter_pack = g.nonterminal("template_parameter_pack", true);
    let unnamed_template_parameter = g.nonterminal("unnamed_template_parameter", true);
    let template_template_header = g.nonterminal("template_template_parameter_header", true);
    let template_template_parameter = g.nonterminal("template_template_parameter", true);
    let template_template_parameter_pack = g.nonterminal("template_template_parameter_pack", true);
    let unnamed_template_template_parameter =
        g.nonterminal("unnamed_template_template_parameter", true);
    let class_name = g.nonterminal("class_name", true);
    let macro_template_parameter = g.nonterminal("unresolved_template_parameter", true);
    let non_type_template_parameter = g.nonterminal("non_type_template_parameter", true);
    let optional_value_default = g.nonterminal("optional_template_value_default", false);
    let template_value_default = g.nonterminal("template_value_default", true);
    let template_value_expr = g.nonterminal("template_value_expression", true);
    let include_directive = g.nonterminal("preprocessor_include", true);
    let pragma_directive = g.nonterminal("preprocessor_pragma", true);
    let preproc_line = g.nonterminal("preprocessor_line", false);
    let preproc_lines = g.nonterminal("preprocessor_lines", false);
    let preproc_def = g.nonterminal("preprocessor_definition", true);
    let preproc_undef = g.nonterminal("preprocessor_undef", true);
    let preproc_error = g.nonterminal("preprocessor_error", true);
    let preproc_conditional = g.nonterminal("preprocessor_conditional", true);
    let preproc_replacement = g.nonterminal("preprocessor_replacement", true);
    let preproc_token = g.nonterminal("preprocessor_token", true);
    let defined_expr = g.nonterminal("defined_expression", true);
    let header_name = g.nonterminal("header_name", true);
    let header_components = g.nonterminal("header_name_components", false);
    let namespace = g.nonterminal("namespace_definition", true);
    let using_decl = g.nonterminal("using_declaration", true);
    let alias = g.nonterminal("alias_declaration", true);
    let conditional_alias_type = g.nonterminal("conditional_type_descriptor", true);
    let class = g.nonterminal("class_specifier", true);
    let annotated_class_key = g.nonterminal("unresolved_class_key", false);
    let bases = g.nonterminal("base_class_clause", true);
    let optional_bases = g.nonterminal("optional_base_class_clause", false);
    let base = g.nonterminal("base_class", true);
    let template_base = g.nonterminal("template_base_class", true);
    let base_arguments = g.nonterminal("base_class_argument_list", false);
    let members = g.nonterminal("field_declaration_list", false);
    let member = g.nonterminal("field_declaration", false);
    let friend_type = g.nonterminal("friend_type_declaration", true);
    let access = g.nonterminal("access_specifier", true);
    let declaration = g.nonterminal("declaration", true);
    let unresolved_pointer_declaration = g.nonterminal("unresolved_pointer_declaration", true);
    let static_assert = g.nonterminal("static_assert_declaration", true);
    let attribute = g.nonterminal("attribute_specifier", true);
    let gnu_attribute = g.nonterminal("gnu_attribute_specifier", false);
    let annotation = g.nonterminal("annotation", true);
    let type_spec = g.nonterminal("type_specifier", true);
    let type_definition = g.nonterminal("type_definition", true);
    let anonymous_class = g.nonterminal("anonymous_class_specifier", true);
    let elaborated_type = g.nonterminal("elaborated_type_specifier", true);
    let union_specifier = g.nonterminal("union_specifier", true);
    let anonymous_union = g.nonterminal("anonymous_union_specifier", true);
    let enum_specifier = g.nonterminal("enum_specifier", true);
    let enum_name = g.nonterminal("enum_name", true);
    let scoped_enum_key = g.nonterminal("scoped_enum_key", false);
    let attributed_enum_key = g.nonterminal("attributed_enum_key", false);
    let enum_base = g.nonterminal("enum_base_clause", true);
    let anonymous_enum = g.nonterminal("anonymous_enum_specifier", true);
    let enum_body = g.nonterminal("enum_body", false);
    let enumerators = g.nonterminal("enumerator_list", false);
    let enumerator = g.nonterminal("enumerator", true);
    let type_descriptor = g.nonterminal("type_descriptor", true);
    let decltype_specifier = g.nonterminal("decltype_specifier", true);
    let template_type = g.nonterminal("template_type", true);
    let dependent_type = g.nonterminal("dependent_type", true);
    let qualified_type = g.nonterminal("qualified_type", true);
    let unresolved_type = g.nonterminal("unresolved_type_specifier", true);
    let unresolved_template_member_type =
        g.nonterminal("unresolved_template_member_type_specifier", true);
    let unresolved_qualified_member_type =
        g.nonterminal("unresolved_qualified_member_type_specifier", true);
    let bound_member_declaration = g.nonterminal("unresolved_qualified_member_declaration", true);
    let template_member_declarators =
        g.nonterminal("unresolved_template_member_declarator_list", false);
    let template_member_init_decl =
        g.nonterminal("unresolved_template_member_init_declarator", true);
    let template_member_declarator = g.nonterminal("unresolved_template_member_declarator", true);
    let primitive = g.nonterminal("primitive_type", true);
    let declarators = g.nonterminal("init_declarator_list", false);
    let init_decl = g.nonterminal("init_declarator", true);
    let shadowing_declarator = g.nonterminal("shadowing_declarator", true);
    let unresolved_declarators = g.nonterminal("unresolved_init_declarator_list", false);
    let unresolved_init_decl = g.nonterminal("unresolved_init_declarator", true);
    let unresolved_direct_declaration = g.nonterminal("unresolved_direct_list_declaration", true);
    let unresolved_direct_init_decl = g.nonterminal("unresolved_direct_init_declarator", true);
    let unresolved_array_declarator = g.nonterminal("unresolved_array_declarator", true);
    let initializer = g.nonterminal("initializer_list", true);
    let initializer_values = g.nonterminal("initializer_value_list", false);
    let initializer_clause = g.nonterminal("initializer_clause", true);
    let pack_expansion = g.nonterminal("pack_expansion", true);
    let initializer_pair = g.nonterminal("initializer_pair", true);
    let initializer_designator = g.nonterminal("initializer_designator", true);
    let parenthesized_initializer = g.nonterminal("parenthesized_initializer", true);
    let declarator = g.nonterminal("declarator", true);
    let structured_binding = g.nonterminal("structured_binding_declarator", true);
    let binding_identifiers = g.nonterminal("structured_binding_identifier_list", false);
    let parenthesized_declarator = g.nonterminal("parenthesized_declarator", true);
    let abstract_function_pointer = g.nonterminal("abstract_function_pointer_declarator", true);
    let unresolved_cast_type = g.nonterminal("unresolved_cast_type", false);
    let qualified_data_declarator = g.nonterminal("qualified_data_declarator", true);
    let pointers = g.nonterminal("pointer_qualifier_list", false);
    let pointer_qualifier = g.nonterminal("pointer_qualifier", false);
    let member_pointer = g.nonterminal("member_pointer_declarator", true);
    let parameters = g.nonterminal("parameter_list", true);
    let params = g.nonterminal("parameter_declaration_list", false);
    let formal_parameter = g.nonterminal("formal_parameter", false);
    let variadic_parameter = g.nonterminal("variadic_parameter", true);
    let variadic_declarator = g.nonterminal("variadic_declarator", true);
    let default_argument = g.nonterminal("default_argument", true);
    let parameter = g.nonterminal("parameter_declaration", true);
    let unresolved_parameter_type = g.nonterminal("unresolved_parameter_type", true);
    let unresolved_return_type = g.nonterminal("unresolved_return_type", true);
    let unresolved_member_type = g.nonterminal("unresolved_member_type", true);
    let unresolved_member_declaration = g.nonterminal("unresolved_member_declaration", true);
    let function = g.nonterminal("function_definition", true);
    let linkage = g.nonterminal("linkage_specification", true);
    let macro_call = g.nonterminal("unresolved_macro_call", true);
    let top_level_macro = g.nonterminal("unresolved_top_level_macro_declaration", true);
    let structured_macro_args = g.nonterminal("unresolved_macro_argument_list", false);
    let keyword_macro_arg = g.nonterminal("macro_keyword_argument", true);
    let type_macro_arg = g.nonterminal("macro_type_argument", true);
    let macro_string = g.nonterminal("unresolved_macro_string", true);
    let macro_definition = g.nonterminal("unresolved_macro_definition", true);
    let macro_statement = g.nonterminal("unresolved_macro_statement", true);
    let macro_declaration = g.nonterminal("unresolved_macro_declaration", true);
    let statement_macro_prefix = g.nonterminal("unresolved_statement_macro_prefix", true);
    let member_macro = g.nonterminal("unresolved_member_macro_declaration", true);
    let declaration_macro_args = g.nonterminal("declaration_macro_argument_list", false);
    let declaration_macro_arg = g.nonterminal("declaration_macro_argument", true);
    let declaration_macro_group = g.nonterminal("declaration_macro_argument_group", true);
    let constructor = g.nonterminal("constructor_definition", true);
    let constructor_declaration = g.nonterminal("constructor_declaration", true);
    let qualified_constructor = g.nonterminal("qualified_constructor_definition", true);
    let constructor_initializers = g.nonterminal("constructor_initializer_list", true);
    let constructor_initializer = g.nonterminal("constructor_initializer", false);
    let member_initializer = g.nonterminal("member_initializer", true);
    let destructor = g.nonterminal("destructor_definition", true);
    let destructor_declaration = g.nonterminal("destructor_declaration", true);
    let qualified_destructor = g.nonterminal("qualified_destructor_definition", true);
    let operator_function = g.nonterminal("operator_function_definition", true);
    let operator_prototype = g.nonterminal("operator_function_declarator", true);
    let operator_name = g.nonterminal("overloaded_operator", true);
    let literal_operator_id = g.nonterminal("literal_operator_id", true);
    let conversion = g.nonterminal("conversion_function_definition", true);
    let conversion_declaration = g.nonterminal("conversion_function_declaration", true);
    let conversion_prototype = g.nonterminal("conversion_function_declarator", true);
    let prototype = g.nonterminal("function_declarator", true);
    let template_declarator = g.nonterminal("template_declarator", true);
    let function_qualifiers = g.nonterminal("function_qualifier_list", false);
    let function_attribute_macro = g.nonterminal("unresolved_function_attribute", true);
    let virtual_specifiers = g.nonterminal("virtual_specifier_sequence", true);
    let noexcept_specifier = g.nonterminal("noexcept_specifier", true);
    let trailing_return = g.nonterminal("trailing_return_type", true);
    let special_function_body = g.nonterminal("function_special_body", true);
    let body = g.nonterminal("compound_statement", true);
    let statements = g.nonterminal("statement_list", false);
    let statement_sequence = g.nonterminal("statement_sequence", false);
    let statement = g.nonterminal("statement", false);
    let matched_statement = g.nonterminal("matched_statement", false);
    let unmatched_statement = g.nonterminal("unmatched_statement", false);
    let non_control_statement = g.nonterminal("non_control_statement", false);
    let expr_stmt = g.nonterminal("expression_statement", true);
    let return_stmt = g.nonterminal("return_statement", true);
    let goto_stmt = g.nonterminal("goto_statement", true);
    let labeled_statement = g.nonterminal("labeled_statement", true);
    let unmatched_labeled_statement = g.nonterminal("unmatched_labeled_statement", true);
    let co_return_stmt = g.nonterminal("co_return_statement", true);
    let coroutine_stmt = g.nonterminal("coroutine_expression_statement", true);
    let do_stmt = g.nonterminal("do_statement", true);
    let throw_stmt = g.nonterminal("throw_statement", true);
    let try_stmt = g.nonterminal("try_statement", true);
    let catch_handlers = g.nonterminal("catch_handler_list", false);
    let catch_clause = g.nonterminal("catch_clause", true);
    let condition = g.nonterminal("condition", false);
    let condition_declaration = g.nonterminal("condition_declaration", true);
    let if_stmt = g.nonterminal("if_statement", true);
    let preprocessor_else_directive = g.nonterminal("preprocessor_else_directive", true);
    let preprocessor_else = g.nonterminal("preprocessor_else", false);
    let unmatched_if = g.nonterminal("unmatched_if_statement", true);
    let if_prefix = g.nonterminal("if_prefix", false);
    let conditional_modifier = g.nonterminal("unresolved_conditional_modifier", true);
    let while_stmt = g.nonterminal("while_statement", true);
    let unmatched_while = g.nonterminal("unmatched_while_statement", true);
    let for_stmt = g.nonterminal("for_statement", true);
    let unmatched_for = g.nonterminal("unmatched_for_statement", true);
    let for_initializer = g.nonterminal("for_initializer", false);
    let range_declaration = g.nonterminal("range_declaration", true);
    let switch_stmt = g.nonterminal("switch_statement", true);
    let switch_sections = g.nonterminal("switch_section_list", false);
    let switch_section = g.nonterminal("switch_section", true);
    let opt_expr = g.nonterminal("optional_expression", false);
    let expr = g.nonterminal("expression", true);
    let comma_expr = g.nonterminal("comma_expression", true);
    let assign = g.nonterminal("assignment_expression", true);
    let conditional = g.nonterminal("conditional_expression", true);
    let logical_or = g.nonterminal("logical_or_expression", true);
    let logical_and = g.nonterminal("logical_and_expression", true);
    let bitwise_or = g.nonterminal("bitwise_or_expression", true);
    let bitwise_xor = g.nonterminal("bitwise_xor_expression", true);
    let bitwise_and = g.nonterminal("bitwise_and_expression", true);
    let equality = g.nonterminal("equality_expression", true);
    let relational = g.nonterminal("relational_expression", true);
    let comparison = g.nonterminal("three_way_comparison_expression", true);
    let shift = g.nonterminal("shift_expression", true);
    let additive = g.nonterminal("additive_expression", true);
    let multiplicative = g.nonterminal("multiplicative_expression", true);
    let pointer_to_member = g.nonterminal("pointer_to_member_expression", true);
    let unary = g.nonterminal("unary_expression", true);
    let co_await_expr = g.nonterminal("co_await_expression", true);
    let co_yield_expr = g.nonterminal("co_yield_expression", true);
    let throw_expr = g.nonterminal("throw_expression", true);
    let reflection_expr = g.nonterminal("reflection_expression", true);
    let sizeof_expr = g.nonterminal("sizeof_expression", true);
    let new_expr = g.nonterminal("new_expression", true);
    let new_prefix = g.nonterminal("new_expression_prefix", false);
    let new_type = g.nonterminal("new_type_id", true);
    let new_array = g.nonterminal("new_declarator", true);
    let new_initializer = g.nonterminal("new_initializer", true);
    let optional_new_initializer = g.nonterminal("optional_new_initializer", false);
    let delete_expr = g.nonterminal("delete_expression", true);
    let postfix = g.nonterminal("postfix_expression", true);
    let primary = g.nonterminal("primary_expression", true);
    let fold = g.nonterminal("fold_expression", true);
    let concatenated_string = g.nonterminal("concatenated_string", true);
    let construction = g.nonterminal("compound_literal_expression", true);
    let value_init = g.nonterminal("value_initialization_expression", true);
    let named_cast = g.nonterminal("cast_expression", true);
    let c_style_cast = g.nonterminal("c_style_cast_expression", true);
    let call = g.nonterminal("call_expression", true);
    let template_id = g.nonterminal("template_id_expression", true);
    let template_type_arguments = g.nonterminal("template_type_argument_list", false);
    let template_type_argument = g.nonterminal("template_type_argument", true);
    let value_template_argument = g.nonterminal("value_template_argument", true);
    let template_pack_expansion = g.nonterminal("template_argument_pack_expansion", true);
    let args = g.nonterminal("argument_list", false);
    let statement_argument = g.nonterminal("compound_statement_argument", true);
    let field = g.nonterminal("field_expression", true);
    let subscript = g.nonterminal("subscript_expression", true);
    let update = g.nonterminal("update_expression", true);
    let lambda = g.nonterminal("lambda_expression", true);
    let lambda_captures = g.nonterminal("lambda_capture_list", true);
    let lambda_capture_items = g.nonterminal("lambda_capture_sequence", false);
    let lambda_capture = g.nonterminal("lambda_capture", true);
    let optional_lambda_parameters = g.nonterminal("optional_lambda_parameter_list", false);
    let id = g.nonterminal("contextual_identifier", false);
    // Prefer virtual specifiers to macro identifiers before a function body.
    let override_specifier_rule = g.production_id(virtual_specifiers, [k_override]);
    let final_specifier_rule = g.production_id(virtual_specifiers, [k_final]);
    let identifier_tokens = [raw_id, k_module, k_import, k_final, k_override];
    let identifier_rules = identifier_tokens.map(|token| {
        g.classify_names(token);
        g.production_id(id, [token])
    });
    let module = g.nonterminal("module_declaration", true);
    let import = g.nonterminal("import_declaration", true);
    let export = g.nonterminal("export_declaration", true);
    let export_body = g.nonterminal("export_declaration_body", false);
    let module_name = g.nonterminal("module_name", true);
    let module_component = g.nonterminal("module_name_component", false);
    let module_target = g.nonterminal("module_target", false);

    let module_component_rules = identifier_tokens
        .into_iter()
        .chain([type_id])
        .map(|token| (token, g.production_id(module_component, [token])))
        .collect::<Vec<_>>();
    for &reduction in &identifier_rules[1..] {
        for &(token, shift) in &module_component_rules {
            g.allow_conflict(reduction, shift, token);
        }
    }
    g.production(module_name, [module_component]);
    g.production(module_name, [module_name, dot, module_component]);
    g.production(module_target, [module_name]);
    g.production(module_target, [module_name, colon, module_name]);
    g.production(module, [k_module, semi]);
    g.production(module, [k_module, module_target, semi]);
    g.production(module, [k_export, k_module, module_target, semi]);
    g.production(module, [k_module, colon, k_private, semi]);
    g.production(import, [k_import, module_target, semi]);
    g.production(import, [k_import, colon, module_name, semi]);
    g.production(import, [k_export, k_import, module_target, semi]);
    g.production(import, [k_export, k_import, colon, module_name, semi]);
    g.production(export, [k_export, export_body]);
    g.production(export, [k_export, lb, items, rb]);
    for node in [
        namespace,
        using_decl,
        alias,
        class,
        declaration,
        type_definition,
        unresolved_pointer_declaration,
        static_assert,
        function,
        operator_function,
        template,
        instantiation,
        linkage,
    ] {
        g.production(export_body, [node]);
    }

    g.production(source, [items]);
    g.production(items, []);
    g.production(items, [items, item]);
    // Keep existing class-member declarations on their original AST paths.
    g.production(item, [unresolved_direct_declaration]);
    g.production(item, [bound_member_declaration]);
    let concept_def = g.nonterminal("concept_definition", true);
    let requires_clause = g.nonterminal("requires_clause", true);
    let requires_expr = g.nonterminal("requires_expression", true);
    let complex_typedef = g.nonterminal("complex_type_definition", true);
    let asm_stmt = g.nonterminal("gnu_asm_statement", true);
    let top_level_expr_stmt = g.nonterminal("top_level_expression_statement", false);
    g.production(top_level_expr_stmt, [concatenated_string, semi]);
    g.production(top_level_expr_stmt, [number, semi]);
    g.production(top_level_expr_stmt, [id, eq, initializer_clause, semi]);
    g.production(
        top_level_expr_stmt,
        [id, k_and_eq, initializer_clause, semi],
    );
    g.production(
        top_level_expr_stmt,
        [qualified_type, eq, initializer_clause, semi],
    );
    let top_level_subscript_rules = [
        g.production_id(
            top_level_expr_stmt,
            [id, lbracket, expr, rbracket, eq, initializer_clause, semi],
        ),
        g.production_id(
            top_level_expr_stmt,
            [
                id,
                lbracket,
                initializer,
                rbracket,
                eq,
                initializer_clause,
                semi,
            ],
        ),
    ];
    g.production(
        top_level_expr_stmt,
        [
            id,
            dot,
            k_template,
            k_operator,
            operator_name,
            lt,
            template_type_arguments,
            gt,
            lp,
            rp,
            semi,
        ],
    );
    // ISO C++11 namespace-scope chained member-call expression statement (e.g. registrar macros).
    let top_level_call_chain = g.nonterminal("top_level_call_chain", false);
    let top_level_chain_rules = [
        g.production_id(top_level_call_chain, [id, lp, rp, arrow, id, lp, rp]),
        g.production_id(top_level_call_chain, [id, lp, rp, arrow, id, lp, args, rp]),
        g.production_id(top_level_call_chain, [id, lp, args, rp, arrow, id, lp, rp]),
        g.production_id(
            top_level_call_chain,
            [id, lp, args, rp, arrow, id, lp, args, rp],
        ),
        g.production_id(
            top_level_call_chain,
            [id, lp, structured_macro_args, rp, arrow, id, lp, rp],
        ),
        g.production_id(
            top_level_call_chain,
            [id, lp, structured_macro_args, rp, arrow, id, lp, args, rp],
        ),
    ];
    g.production(
        top_level_call_chain,
        [top_level_call_chain, arrow, id, lp, rp],
    );
    g.production(
        top_level_call_chain,
        [top_level_call_chain, arrow, id, lp, args, rp],
    );
    g.production(top_level_expr_stmt, [top_level_call_chain, semi]);
    for node in [
        module,
        import,
        export,
        namespace,
        using_decl,
        alias,
        concept_def,
        macro_call,
        macro_definition,
        top_level_macro,
        class,
        declaration,
        type_definition,
        complex_typedef,
        unresolved_pointer_declaration,
        static_assert,
        function,
        operator_function,
        conversion_declaration,
        qualified_constructor,
        qualified_destructor,
        co_return_stmt,
        coroutine_stmt,
        if_stmt,
        unmatched_if,
        while_stmt,
        unmatched_while,
        top_level_expr_stmt,
        asm_stmt,
        template,
        instantiation,
        preproc_line,
    ] {
        g.production(item, [node]);
    }
    g.production(item, [tilde, id, parameters, body]);
    g.production(item, [tilde, type_id, parameters, body]);
    g.production(item, [k_virtual, conversion_prototype, eq, number, semi]);
    g.production(
        conversion_decl_template,
        [
            k_template,
            lt,
            template_parameters,
            gt,
            conversion_declaration,
        ],
    );
    g.production(item, [conversion_decl_template]);
    for node in [
        class,
        declaration,
        friend_type,
        function,
        operator_function,
        alias,
        concept_def,
        qualified_constructor,
        qualified_destructor,
        template,
    ] {
        g.production(template_item, [node]);
    }
    // ISO C++14 §14.5.5 / §14.7.3 variable template partial & explicit specializations.
    let var_template_spec = g.nonterminal("variable_template_specialization", true);
    let var_template_name = g.nonterminal("variable_template_name", false);
    g.production(var_template_name, [template_declarator]);
    g.production(
        var_template_name,
        [qualified_type, lt, template_type_arguments, gt],
    );
    g.production(
        var_template_spec,
        [type_spec, var_template_name, eq, initializer_clause, semi],
    );
    g.production(
        var_template_spec,
        [type_spec, var_template_name, initializer, semi],
    );
    for qual in [k_static, k_inline, k_constexpr, k_constinit, k_extern] {
        g.production(var_template_spec, [qual, var_template_spec]);
    }
    g.production(var_template_spec, [attribute, var_template_spec]);
    g.production(template_item, [var_template_spec]);
    let constraint_or = g.nonterminal("constraint_logical_or", false);
    let constraint_and = g.nonterminal("constraint_logical_and", false);
    let constraint_atom = g.nonterminal("constraint_atom", false);
    let constraint_atom_rule = g.production_id(constraint_atom, [postfix]);
    g.production(constraint_and, [constraint_atom]);
    for oper in [andand, k_and] {
        g.production(constraint_and, [constraint_and, oper, constraint_atom]);
    }
    g.production(constraint_or, [constraint_and]);
    for oper in [oror, k_or] {
        g.production(constraint_or, [constraint_or, oper, constraint_and]);
    }
    g.production(concept_def, [k_concept, id, eq, assign, semi]);
    g.production(item, [attribute, semi]);
    g.production(item, [k_operator, operator_name, parameters, body]);
    g.production(requires_clause, [k_requires, constraint_or]);
    g.production(
        template,
        [k_template, lt, template_parameters, gt, template_item],
    );
    g.production(
        template,
        [
            k_template,
            lt,
            template_parameters,
            gt,
            preproc_lines,
            template_item,
        ],
    );
    g.production(
        template,
        [
            k_template,
            lt,
            template_parameters,
            gt,
            requires_clause,
            template_item,
        ],
    );
    g.production(template, [k_template, lt, gt, template_item]);
    g.production(template, [k_template, lt, gt, preproc_lines, template_item]);
    for node in [constructor, constructor_declaration] {
        g.production(
            constructor_template,
            [k_template, lt, template_parameters, gt, node],
        );
        g.production(
            constructor_template,
            [
                k_template,
                lt,
                template_parameters,
                gt,
                declaration_modifier,
                node,
            ],
        );
        g.production(
            constructor_template,
            [
                k_template,
                lt,
                template_parameters,
                gt,
                declaration_modifier,
                declaration_modifier,
                node,
            ],
        );
        g.production(member, [declaration_modifier, node]);
    }
    for node in [conversion, conversion_declaration] {
        g.production(
            conversion_template,
            [k_template, lt, template_parameters, gt, node],
        );
    }
    g.production(member, [declaration_modifier, declaration]);
    g.production(template_item, [declaration_modifier, declaration]);
    g.production(template_item, [declaration_modifier, qualified_constructor]);
    g.production(template_item, [declaration_modifier, qualified_destructor]);
    g.production(item, [declaration_modifier, qualified_constructor]);
    g.production(item, [declaration_modifier, qualified_destructor]);
    // ISO C++11 §7.1.2 inline out-of-line qualified constructors and destructors.
    g.production(template_item, [k_inline, qualified_constructor]);
    g.production(template_item, [k_inline, qualified_destructor]);
    g.production(item, [k_inline, qualified_constructor]);
    g.production(item, [k_inline, qualified_destructor]);
    g.production(declaration, [k_friend, declaration_modifier, declaration]);
    for node in [
        function,
        operator_function,
        conversion,
        conversion_declaration,
        destructor,
        destructor_declaration,
    ] {
        g.production(member, [declaration_modifier, node]);
    }
    g.production(
        member,
        [declaration_modifier, declaration_modifier, function],
    );
    g.production(
        member,
        [declaration_modifier, declaration_modifier, constructor],
    );
    g.production(member, [declaration_modifier, preproc_line, member]);
    for node in [function, operator_function] {
        g.production(template_item, [declaration_modifier, node]);
    }
    // Add modifiers in pairs to keep existing single-modifier AST paths unchanged.
    g.production(
        template_item,
        [declaration_modifier, declaration_modifier, template_item],
    );
    let string_attr_template_item_rule =
        g.production_id(template_item, [id, lp, string, rp, template_item]);
    let string_attr_member_rule = g.production_id(member, [id, lp, string, rp, member]);
    g.production(member, [k_static, declaration_modifier, function]);
    // Mirror class-member `static MACRO fn` at namespace and template scope.
    g.production(item, [k_static, declaration_modifier, function]);
    g.production(template_item, [k_static, declaration_modifier, function]);
    g.production(
        operator_function,
        [k_friend, declaration_modifier, operator_function],
    );
    g.production(instantiation, [k_template, instantiation_body]);
    // ISO C++11 §14.7.2 explicit instantiation declaration (`extern template ...;`).
    g.production(instantiation, [k_extern, k_template, instantiation_body]);
    g.production(instantiation_body, [declaration]);
    g.production(instantiation_body, [prototype, semi]);
    for tag in [k_class, k_struct] {
        g.production(instantiation_body, [tag, template_type, semi]);
    }
    g.production(
        instantiation_body,
        [declaration_modifier, instantiation_body],
    );
    // Prefer an existing class name over an annotation before contextual final.
    let class_name_rules = [
        g.production_id(class_name, [id]),
        g.production_id(class_name, [type_id]),
    ];
    let declaration_modifier_rule = g.production_id(declaration_modifier, [id]);
    g.allow_conflict(
        declaration_modifier_rule,
        string_attr_template_item_rule,
        lp,
    );
    g.allow_conflict(declaration_modifier_rule, string_attr_member_rule, lp);
    for parameter_kind in [
        template_parameter,
        template_parameter_pack,
        unnamed_template_parameter,
        non_type_template_parameter,
        macro_template_parameter,
        template_template_parameter,
        template_template_parameter_pack,
        unnamed_template_template_parameter,
    ] {
        g.production(template_parameters, [parameter_kind]);
        g.production(
            template_parameters,
            [template_parameters, comma, parameter_kind],
        );
        g.production(
            template_parameters,
            [template_parameters, preproc_lines, comma, parameter_kind],
        );
        g.production(
            template_parameters,
            [template_parameters, comma, preproc_lines, parameter_kind],
        );
    }
    g.production(
        template,
        [
            k_template,
            lt,
            template_parameters,
            preproc_lines,
            gt,
            template_item,
        ],
    );
    g.production(
        template,
        [
            k_template,
            lt,
            template_parameters,
            preproc_lines,
            gt,
            preproc_lines,
            template_item,
        ],
    );
    g.production(template_parameter, [k_class, id]);
    g.production(template_parameter, [k_class, type_id]);
    g.production(template_parameter, [k_typename, type_id]);
    for parameter_type in [type_spec, unresolved_parameter_type] {
        g.production(
            non_type_template_parameter,
            [parameter_type, declarator, optional_value_default],
        );
        g.production(non_type_template_parameter, [parameter_type, ellipsis]);
        g.production(
            non_type_template_parameter,
            [parameter_type, variadic_declarator],
        );
    }
    // ISO C++11 §14.1 named non-type template parameters of bound-qualified member type
    // (e.g. `template <Outer::Enum value>`).
    g.production(
        non_type_template_parameter,
        [
            unresolved_qualified_member_type,
            declarator,
            optional_value_default,
        ],
    );
    g.production(optional_value_default, []);
    let macro_template_parameter_rules = [
        g.production_id(
            macro_template_parameter,
            [id, lp, declaration_macro_args, rp],
        ),
        g.production_id(macro_template_parameter, [id, lp, rp]),
    ];
    g.production(optional_value_default, [template_value_default]);
    g.production(non_type_template_parameter, [primitive]);
    g.production(template_value_default, [eq, template_value_expr]);
    g.production(template_value_default, [eq, initializer]);
    g.production(
        non_type_template_parameter,
        [primitive, template_value_default],
    );
    g.production(
        non_type_template_parameter,
        [template_type, template_value_default],
    );
    g.production(
        non_type_template_parameter,
        [dependent_type, template_value_default],
    );
    // ISO C++11 §14.1 unnamed non-type template parameters of qualified/known type.
    g.production(non_type_template_parameter, [template_type]);
    for nttp_type in [qualified_type, type_id] {
        g.production(non_type_template_parameter, [nttp_type]);
        g.production(
            non_type_template_parameter,
            [nttp_type, template_value_default],
        );
    }
    g.production(template_parameter, [k_typename, id]);
    g.production(
        template_template_header,
        [k_template, lt, template_parameters, gt],
    );
    for kind in [k_class, k_typename] {
        g.production(template_parameter, [kind, id, eq, type_descriptor]);
        g.production(template_parameter_pack, [kind, ellipsis, id]);
        g.production(unnamed_template_parameter, [kind]);
        g.production(unnamed_template_parameter, [kind, ellipsis]);
        g.production(unnamed_template_parameter, [kind, eq, type_descriptor]);
        g.production(
            template_template_parameter,
            [template_template_header, kind, id],
        );
        // ISO C++11 §14.1 default arguments on template-template parameters (`... class C = std::map`).
        for default_name in [id, type_id, qualified_type] {
            g.production(
                template_template_parameter,
                [template_template_header, kind, id, eq, default_name],
            );
        }
        g.production(
            template_template_parameter_pack,
            [template_template_header, kind, ellipsis, id],
        );
        g.production(
            unnamed_template_template_parameter,
            [template_template_header, kind],
        );
        g.production(
            unnamed_template_template_parameter,
            [template_template_header, kind, ellipsis],
        );
    }
    g.production(item, [linkage]);
    g.production(linkage, [k_extern, string, function]);
    g.production(linkage, [k_extern, string, declaration]);
    g.production(linkage, [k_extern, string, unresolved_pointer_declaration]);
    g.production(linkage, [k_extern, string, type_definition]);
    g.production(
        linkage,
        [k_extern, string, function_attribute_macro, declaration],
    );
    g.production(
        linkage,
        [k_extern, string, function_attribute_macro, function],
    );
    g.production(linkage, [k_extern, string, lb, items, rb]);
    for directive in [
        include_directive,
        pragma_directive,
        preproc_def,
        preproc_undef,
        preproc_error,
        preproc_conditional,
    ] {
        g.production(preproc_line, [directive, directive_newline]);
        g.production(source, [items, directive]);
    }
    g.production(preproc_lines, [preproc_line]);
    g.production(preproc_lines, [preproc_lines, preproc_line]);
    let pp_cond_line = g.nonterminal("preprocessor_conditional_line", false);
    let pp_cond_lines = g.nonterminal("preprocessor_conditional_lines", false);
    g.production(pp_cond_line, [preproc_conditional, directive_newline]);
    g.production(pp_cond_lines, [pp_cond_line]);
    g.production(pp_cond_lines, [pp_cond_lines, pp_cond_line]);
    g.production(include_directive, [pp_include, string]);
    g.production(include_directive, [pp_include, header_name]);
    g.production(include_directive, [pp_include, pp_id]);
    g.production(include_directive, [pp_include, pp_id, lp, rp]);
    g.production(
        include_directive,
        [pp_include, pp_id, lp, preproc_replacement, rp],
    );
    g.production(header_name, [lt, header_components, gt]);
    g.production(header_components, [pp_id]);
    for token in [pp_id, pp_number, slash, dot, minus] {
        g.production(header_components, [header_components, token]);
    }
    g.production(pragma_directive, [pp_pragma, preproc_replacement]);
    g.production(preproc_def, [pp_define, pp_id]);
    g.production(preproc_def, [pp_define, pp_id, preproc_replacement]);
    g.production(preproc_undef, [pp_undef, pp_id]);
    g.production(preproc_error, [pp_error]);
    g.production(preproc_error, [pp_error, preproc_replacement]);
    g.production(preproc_conditional, [pp_elifdef, pp_id]);
    g.production(preproc_conditional, [pp_elifndef, pp_id]);
    let preproc_conditional_rules = [
        (pp_if, g.production_id(preproc_conditional, [pp_if, expr])),
        (
            pp_elif,
            g.production_id(preproc_conditional, [pp_elif, expr]),
        ),
        (
            pp_ifdef,
            g.production_id(preproc_conditional, [pp_ifdef, pp_id]),
        ),
        (
            pp_ifndef,
            g.production_id(preproc_conditional, [pp_ifndef, pp_id]),
        ),
        (pp_else, g.production_id(preproc_conditional, [pp_else])),
        (pp_endif, g.production_id(preproc_conditional, [pp_endif])),
    ];
    g.production(preproc_replacement, [preproc_token]);
    g.production(preproc_replacement, [preproc_replacement, preproc_token]);
    for token in [
        pp_id,
        pp_number,
        string,
        char_lit,
        encoded_string,
        encoded_char,
        raw_string,
        pp_defined,
        lb,
        rb,
        lp,
        rp,
        semi,
        comma,
        colon,
        scope,
        star,
        amp,
        eq,
        plus,
        minus,
        slash,
        percent,
        bang,
        tilde,
        dot,
        arrow,
        lt,
        gt,
        lbracket,
        rbracket,
        question,
        spaceship,
        pipe,
        caret,
        reflection_operator,
        hash,
        hashhash,
        ellipsis,
    ]
    .into_iter()
    .chain(op)
    .chain(replacement_operators.iter().copied())
    {
        g.production(preproc_token, [token]);
    }
    let namespace_name = g.nonterminal("namespace_name", false);
    g.production(namespace_name, [id, scope, id]);
    g.production(namespace_name, [id, scope, k_inline, id]);
    g.production(namespace_name, [namespace_name, scope, id]);
    g.production(namespace_name, [namespace_name, scope, k_inline, id]);
    let attr_seq = g.nonterminal("attribute_sequence", false);
    g.production(attr_seq, [attribute]);
    g.production(attr_seq, [attr_seq, attribute]);
    g.production(namespace, [k_namespace, id, lb, items, rb]);
    g.production(namespace, [k_namespace, attr_seq, id, lb, items, rb]);
    g.production(namespace, [k_namespace, namespace_name, lb, items, rb]);
    g.production(
        namespace,
        [k_namespace, attr_seq, namespace_name, lb, items, rb],
    );
    g.production(namespace, [k_namespace, lb, items, rb]);
    let conditional_ns_name = g.nonterminal("conditional_namespace_name", false);
    for (directive, cond) in [(pp_if, expr), (pp_ifdef, pp_id), (pp_ifndef, pp_id)] {
        g.production(
            conditional_ns_name,
            [
                directive,
                cond,
                directive_newline,
                id,
                pp_else,
                directive_newline,
                id,
                pp_endif,
                directive_newline,
            ],
        );
    }
    g.production(namespace, [k_namespace, conditional_ns_name, lb, items, rb]);
    g.production(namespace, [k_namespace, id, eq, id, semi]);
    g.production(namespace, [k_namespace, id, eq, namespace_name, semi]);
    g.production(namespace, [k_namespace, id, eq, scope, id, semi]);
    g.production(
        namespace,
        [k_namespace, id, eq, scope, namespace_name, semi],
    );
    g.production(namespace, [k_inline, namespace]);
    g.production(using_decl, [k_using, id, semi]);
    g.production(using_decl, [k_using, type_id, semi]);
    g.production(using_decl, [k_using, scope, qualified_type, semi]);
    // ISO C++11 §7.3.3 `using ::operator<<;` and `using ns::operator<<;`.
    g.production(
        using_decl,
        [k_using, scope, k_operator, operator_name, semi],
    );
    for prefix in [id, type_id, qualified_type] {
        g.production(
            using_decl,
            [k_using, prefix, scope, k_operator, operator_name, semi],
        );
    }
    for name in [id, type_id] {
        g.production(using_decl, [k_using, type_id, scope, name, semi]);
        g.production(
            using_decl,
            [k_using, k_typename, type_id, scope, name, semi],
        );
        g.production(using_decl, [k_using, k_enum, name, semi]);
    }
    g.production(using_decl, [k_using, k_typename, qualified_type, semi]);
    let using_tn_tmpl_rule = g.production_id(
        using_decl,
        [k_using, k_typename, template_type, scope, id, semi],
    );
    g.production(using_decl, [k_using, k_enum, qualified_type, semi]);
    g.production(using_decl, [k_using, qualified_type, semi]);
    g.production(using_decl, [k_using, qualified_type, lp, args, rp, semi]);
    g.production(using_decl, [k_using, template_type, scope, id, semi]);
    g.production(
        using_decl,
        [
            k_using,
            template_type,
            scope,
            k_template,
            template_type,
            semi,
        ],
    );
    g.production(using_decl, [k_using, k_namespace, id, semi]);
    g.production(using_decl, [k_using, k_namespace, qualified_type, semi]);
    let typedef_array_dims = g.nonterminal("typedef_array_dims", false);
    g.production(alias, [k_using, id, eq, type_descriptor, semi]);
    g.production(alias, [k_using, id, attr_seq, eq, type_descriptor, semi]);
    g.production(alias, [k_using, type_id, eq, type_descriptor, semi]);
    g.production(
        alias,
        [k_using, type_id, attr_seq, eq, type_descriptor, semi],
    );
    for name in [id, type_id] {
        g.production(alias, [k_using, name, eq, conditional_alias_type]);
        g.production(
            alias,
            [k_using, name, eq, type_spec, lp, star, rp, parameters, semi],
        );
        g.production(
            alias,
            [
                k_using,
                name,
                eq,
                type_spec,
                lp,
                star,
                rp,
                parameters,
                trailing_return,
                semi,
            ],
        );
        // ISO C++11 §7.1.3 array and function type aliases (`using A = int[4]; using F = void(Args...);`).
        g.production(
            alias,
            [k_using, name, eq, type_spec, typedef_array_dims, semi],
        );
        g.production(
            alias,
            [
                k_using,
                name,
                eq,
                type_spec,
                pointers,
                typedef_array_dims,
                semi,
            ],
        );
        g.production(alias, [k_using, name, eq, id, typedef_array_dims, semi]);
        g.production(
            alias,
            [k_using, name, eq, id, pointers, typedef_array_dims, semi],
        );
        g.production(alias, [k_using, name, eq, type_spec, parameters, semi]);
        g.production(
            alias,
            [k_using, name, eq, type_spec, pointers, parameters, semi],
        );
    }
    for (directive, condition) in [(pp_if, expr), (pp_ifdef, pp_id), (pp_ifndef, pp_id)] {
        g.production(
            conditional_alias_type,
            [
                directive,
                condition,
                directive_newline,
                type_descriptor,
                semi,
                pp_else,
                directive_newline,
                type_descriptor,
                semi,
                pp_endif,
                directive_newline,
            ],
        );
    }
    let type_descriptor_rules = [
        g.production_id(type_descriptor, [type_spec]),
        g.production_id(type_descriptor, [type_spec, pointers]),
        g.production_id(type_descriptor, [id]),
        g.production_id(type_descriptor, [id, pointers]),
        g.production_id(type_descriptor, [declaration_modifier, primitive, pointers]),
        g.production_id(
            type_descriptor,
            [k_const, declaration_modifier, primitive, pointers],
        ),
        g.production_id(type_descriptor, [id, k_const, primitive, pointers]),
        g.production_id(type_descriptor, [primitive, declaration_modifier, pointers]),
        g.production_id(
            type_descriptor,
            [primitive, declaration_modifier, k_const, pointers],
        ),
        g.production_id(type_descriptor, [id, k_const]),
        g.production_id(type_descriptor, [id, k_const, pointers]),
    ];
    // ISO C++11 §8.3.5 / §8.3.3 abstract function-pointer and pointer-to-member-function type-ids.
    // Added on `named_cast` and `template_type_argument` directly to keep `type_descriptor` conflict-free.
    g.production(type_descriptor, [type_spec, andand]);
    g.production(type_descriptor, [id, andand]);
    let td_id_const_rval_rule = g.production_id(type_descriptor, [id, k_const, andand]);
    let _ = td_id_const_rval_rule;
    g.production(type_descriptor, [unresolved_qualified_member_type]);
    g.production(type_descriptor, [unresolved_template_member_type]);
    let unresolved_return_rule = g.production_id(unresolved_return_type, [id]);
    let macro_identifier_rule = g.production_id(macro_call, [id]);
    let macro_arguments_rule = g.production_id(macro_call, [id, lp, args, rp]);
    let empty_macro_arguments_rule = g.production_id(macro_call, [id, lp, rp]);
    let variadic_macro_arguments_rule = g.production_id(macro_call, [id, lp, ellipsis, rp]);
    let structured_macro_call_rule =
        g.production_id(macro_call, [id, lp, structured_macro_args, rp]);
    let top_level_macro_arguments_rule = g.production_id(top_level_macro, [id, lp, args, rp, semi]);
    g.production(top_level_macro, [id, lp, args, comma, rp, semi]);
    // Generic operator-token argument in top-level macro (`DEFINE_TRAIT(lt, <)`).
    let macro_op_arg = g.nonterminal("unresolved_macro_operator_argument", false);
    for op in [lt, lte, gt, gte, eqeq, neq] {
        g.production(macro_op_arg, [op]);
    }
    let macro_op_arg_rules = [
        g.production_id(top_level_macro, [id, lp, id, comma, macro_op_arg, rp]),
        g.production_id(top_level_macro, [id, lp, id, comma, macro_op_arg, rp, semi]),
    ];
    g.production(top_level_macro, [id, lp, structured_macro_args, rp, semi]);
    g.production(top_level_macro, [id, lp, rp, semi]);
    // Keep two-word calls out of macro definitions with bodies.
    g.production(top_level_macro, [id, lp, id, id, rp]);
    let macro_ident_seq = g.nonterminal("unresolved_macro_ident_sequence", false);
    let macro_ident_seq_rules = [
        g.production_id(macro_ident_seq, [raw_id, raw_id, raw_id]),
        g.production_id(macro_ident_seq, [macro_ident_seq, raw_id]),
    ];
    let macro_num_seq = g.nonterminal("unresolved_macro_number_sequence", false);
    g.production(macro_num_seq, [number, number]);
    g.production(macro_num_seq, [macro_num_seq, number]);
    let pragma_macro_rules = [
        g.production_id(top_level_macro, [id, lp, macro_ident_seq, rp]),
        g.production_id(top_level_macro, [id, lp, macro_ident_seq, string, rp]),
    ];
    for rule in macro_ident_seq_rules.into_iter().chain(pragma_macro_rules) {
        g.allow_conflict(identifier_rules[0], rule, raw_id);
    }
    g.production(top_level_macro, [id, lp, macro_num_seq, rp]);
    g.production(top_level_macro, [k_static, top_level_macro]);
    g.allow_conflict(unresolved_return_rule, top_level_macro_arguments_rule, lp);
    g.allow_conflict(unresolved_return_rule, string_attr_member_rule, lp);
    for rule in top_level_chain_rules {
        g.allow_conflict(unresolved_return_rule, rule, lp);
        g.allow_conflict(declaration_modifier_rule, rule, lp);
    }
    g.allow_conflict(unresolved_return_rule, string_attr_template_item_rule, lp);
    let mut operator_macro_argument_rule = None;
    for token in keyword_tokens {
        if ![k_module, k_import, k_final, k_override, k_this].contains(&token) {
            let rule = g.production_id(keyword_macro_arg, [token]);
            if token == k_operator {
                operator_macro_argument_rule = Some(rule);
            }
        }
    }
    g.production(type_macro_arg, [type_id]);
    g.production(type_macro_arg, [type_id, pointers]);
    g.production(type_macro_arg, [primitive, pointers]);
    g.production(type_macro_arg, [k_const, type_id, pointers]);
    g.production(type_macro_arg, [k_const, primitive, pointers]);
    g.production(type_macro_arg, [k_const, id, pointers]);
    g.production(type_macro_arg, [k_const, qualified_type, pointers]);
    g.production(type_macro_arg, [type_id, k_const, pointers]);
    g.production(type_macro_arg, [id, k_const, pointers]);
    g.production(type_macro_arg, [qualified_type, k_const, pointers]);
    g.production(structured_macro_args, [keyword_macro_arg]);
    g.production(structured_macro_args, [args, comma, keyword_macro_arg]);
    g.production(structured_macro_args, [type_macro_arg]);
    let macro_type_tail_rule =
        g.production_id(structured_macro_args, [args, comma, type_macro_arg]);
    let word_macro_arguments_rule = g.production_id(structured_macro_args, [id, id, string]);
    g.production(structured_macro_args, [postfix, lp, id, colon, expr, rp]);
    for argument in [
        initializer_clause,
        pack_expansion,
        statement_argument,
        keyword_macro_arg,
        type_macro_arg,
    ] {
        g.production(
            structured_macro_args,
            [structured_macro_args, comma, argument],
        );
    }
    let macro_definition_rule = g.production_id(macro_definition, [macro_call, body]);
    let macro_stmt_body_rule = g.production_id(macro_statement, [macro_call, body]);
    // Generic body-less try/catch-style macro statement tails (`TRY_MACRO { ... } CATCH_MACRO(args)`).
    // Keep `{ ... }`-bodied `CATCH_MACRO(...) { ... }` as a separate `unresolved_macro_statement`.
    let catch_macro_tail_rules = [
        g.production_id(macro_statement, [macro_call, body, raw_id, lp, args, rp]),
        g.production_id(macro_statement, [macro_call, body, raw_id, lp, rp]),
    ];
    for rule in catch_macro_tail_rules {
        g.allow_conflict(macro_definition_rule, rule, raw_id);
        g.allow_conflict(macro_stmt_body_rule, rule, raw_id);
    }
    let mixed_type_macro_statement_rule = g.production_id(
        macro_statement,
        [id, lp, args, comma, type_macro_arg, rp, semi],
    );
    g.allow_conflict(macro_type_tail_rule, mixed_type_macro_statement_rule, rp);
    g.allow_conflict(class_name_rules[0], declaration_modifier_rule, k_final);
    g.production(
        class,
        [k_class, class_name, optional_bases, lb, members, rb, semi],
    );
    g.production(
        class,
        [k_struct, class_name, optional_bases, lb, members, rb, semi],
    );
    // Keep the class name at child 1 for both early and late binding.
    let mut class_declspec_rules = Vec::new();
    for tag in [k_class, k_struct] {
        g.production(annotated_class_key, [tag, declaration_modifier]);
        g.production(annotated_class_key, [tag, attribute]);
        class_declspec_rules.push(g.production_id(annotated_class_key, [tag, id, lp, id, rp]));
    }
    g.production(annotated_class_key, [annotated_class_key, attribute]);
    let annotated_class_key_mod_rule =
        g.production_id(annotated_class_key, [annotated_class_key, raw_id]);
    for lookahead in identifier_tokens.into_iter().chain([
        scope,
        lb,
        colon,
        semi,
        lt,
        lbracket,
        k_attribute,
        k_alignas,
    ]) {
        g.allow_conflict(identifier_rules[0], annotated_class_key_mod_rule, lookahead);
    }
    g.production(
        class,
        [
            annotated_class_key,
            class_name,
            optional_bases,
            lb,
            members,
            rb,
            semi,
        ],
    );
    for tag in [k_class, k_struct, annotated_class_key] {
        g.production(
            class,
            [
                tag,
                class_name,
                k_final,
                optional_bases,
                lb,
                members,
                rb,
                semi,
            ],
        );
        g.production(
            class,
            [
                tag,
                class_name,
                k_final,
                optional_bases,
                lb,
                members,
                rb,
                declarators,
                semi,
            ],
        );
        g.production(
            class,
            [
                tag,
                class_name,
                optional_bases,
                lb,
                members,
                rb,
                declarators,
                semi,
            ],
        );
        g.production(
            class,
            [
                tag,
                class_name,
                lt,
                template_type_arguments,
                gt,
                optional_bases,
                lb,
                members,
                rb,
                semi,
            ],
        );
        g.production(
            class,
            [
                tag,
                class_name,
                lt,
                template_type_arguments,
                gt,
                k_final,
                optional_bases,
                lb,
                members,
                rb,
                semi,
            ],
        );
        g.production(
            class,
            [tag, qualified_type, optional_bases, lb, members, rb, semi],
        );
        g.production(
            class,
            [
                tag,
                qualified_type,
                k_final,
                optional_bases,
                lb,
                members,
                rb,
                semi,
            ],
        );
        g.production(
            class,
            [
                tag,
                qualified_type,
                lt,
                template_type_arguments,
                gt,
                k_final,
                optional_bases,
                lb,
                members,
                rb,
                semi,
            ],
        );
        g.production(
            class,
            [
                tag,
                qualified_type,
                lt,
                template_type_arguments,
                gt,
                optional_bases,
                lb,
                members,
                rb,
                semi,
            ],
        );
        // ISO C++11 §9.7 / §14.5.2 out-of-line nested class inside class template specialization
        // (`struct Foo<long double>::PImpl { ... };`).
        g.production(
            class,
            [
                tag,
                template_type,
                scope,
                id,
                optional_bases,
                lb,
                members,
                rb,
                semi,
            ],
        );
        g.production(
            class,
            [
                tag,
                template_type,
                scope,
                type_id,
                optional_bases,
                lb,
                members,
                rb,
                semi,
            ],
        );
        g.production(
            class,
            [
                tag,
                class_name,
                optional_bases,
                lb,
                members,
                rb,
                gnu_attribute,
                semi,
            ],
        );
    }
    g.production(optional_bases, []);
    g.production(optional_bases, [bases]);
    for (directive, cond) in [(pp_if, expr), (pp_ifdef, pp_id), (pp_ifndef, pp_id)] {
        g.production(
            optional_bases,
            [
                directive,
                cond,
                directive_newline,
                bases,
                pp_else,
                directive_newline,
                bases,
                pp_endif,
                directive_newline,
            ],
        );
    }
    g.production(bases, [colon, base]);
    g.production(bases, [bases, comma, base]);
    let base_core = g.nonterminal("base_class_core", false);
    let base_qualified_member = g.nonterminal("base_class_qualified_member", false);
    g.production(base_qualified_member, [template_base, scope, id]);
    g.production(base_qualified_member, [template_base, scope, type_id]);
    g.production(base_qualified_member, [base_qualified_member, scope, id]);
    g.production(
        base_qualified_member,
        [base_qualified_member, scope, type_id],
    );
    g.production(base, [id]);
    g.production(base, [type_id]);
    g.production(base, [qualified_type]);
    g.production(base, [unresolved_qualified_member_type]);
    g.production(base, [decltype_specifier]);
    g.production(base, [template_base]);
    g.production(base, [base_qualified_member]);
    g.production(base_core, [id]);
    g.production(base_core, [type_id]);
    g.production(base_core, [qualified_type]);
    g.production(base_core, [unresolved_qualified_member_type]);
    g.production(base_core, [decltype_specifier]);
    g.production(base_core, [template_base]);
    g.production(base_core, [base_qualified_member]);
    for name in [id, type_id, qualified_type] {
        g.production(template_base, [name, lt, base_arguments, gt]);
        g.production(template_base, [name, lt, gt]);
    }
    g.production(base_arguments, [type_spec]);
    g.production(base_arguments, [base_arguments, comma, type_spec]);
    g.production(base_arguments, [type_spec, pointers]);
    g.production(base_arguments, [base_arguments, comma, type_spec, pointers]);
    let unresolved_base_argument_rules = [
        g.production_id(base_arguments, [id]),
        g.production_id(base_arguments, [base_arguments, comma, id]),
    ];
    for argument in [value_template_argument, template_pack_expansion] {
        g.production(base_arguments, [argument]);
        g.production(base_arguments, [base_arguments, comma, argument]);
    }
    for base_name in [
        id,
        type_id,
        qualified_type,
        unresolved_qualified_member_type,
        decltype_specifier,
        template_base,
        base_qualified_member,
    ] {
        for visibility in [k_public, k_private, k_protected, k_virtual] {
            g.production(base, [visibility, base_name]);
            g.production(base_core, [visibility, base_name]);
        }
        for visibility in [k_public, k_private, k_protected] {
            g.production(base, [visibility, k_virtual, base_name]);
            g.production(base, [k_virtual, visibility, base_name]);
            g.production(base_core, [visibility, k_virtual, base_name]);
            g.production(base_core, [k_virtual, visibility, base_name]);
        }
    }
    g.production(base, [base_core, ellipsis]);
    g.production(base, [attribute, base_core]);
    g.production(base, [attribute, base_core, ellipsis]);
    g.production(members, []);
    g.production(members, [members, member]);
    g.production(member, [access, colon]);
    // Generic access-specifier macro inside class body (labels cannot appear at class scope).
    g.production(member, [id, colon]);
    g.production(member, [semi]);
    g.production(member, [class]);
    g.production(member, [declaration]);
    g.production(member, [alias]);
    g.production(member, [type_definition]);
    g.production(member, [using_decl]);
    g.production(member, [static_assert]);
    g.production(member, [function]);
    g.production(member, [constructor]);
    g.production(member, [constructor_declaration]);
    g.production(member, [destructor]);
    g.production(member, [destructor_declaration]);
    g.production(member, [operator_function]);
    g.production(member, [friend_type]);
    // ISO C++11 §11.3 friend declaration without elaborated type specifier (`friend Foo;`).
    g.production(friend_type, [k_friend, id, semi]);
    for tag in [k_class, k_struct] {
        g.production(friend_type, [k_friend, tag, template_type, semi]);
        g.production(friend_type, [k_friend, tag, qualified_type, semi]);
    }
    g.production(member, [conversion]);
    g.production(member, [conversion_declaration]);
    let nonvirtual_conversion_rules = [
        g.production_id(conversion_prototype, [k_operator, type_descriptor, lp, rp]),
        g.production_id(
            conversion_prototype,
            [k_operator, type_descriptor, lp, rp, function_qualifiers],
        ),
    ];
    let unqualified_conversion = g.nonterminal("unqualified_conversion_definition", false);
    let unqualified_conversion_decl = g.nonterminal("unqualified_conversion_declaration", false);
    g.production(unqualified_conversion_decl, [conversion_prototype, semi]);
    g.production(conversion_declaration, [conversion_prototype, semi]);
    g.production(conversion_declaration, [k_explicit, conversion_declaration]);
    g.production(
        conversion_declaration,
        [k_explicit, lp, expr, rp, conversion_declaration],
    );
    g.production(conversion, [k_explicit, conversion]);
    g.production(conversion, [k_explicit, lp, expr, rp, conversion]);
    g.production(conversion_declaration, [k_inline, conversion_declaration]);
    g.production(conversion, [k_inline, conversion]);
    g.production(conversion_declaration, [k_virtual, conversion_declaration]);
    g.production(conversion, [k_virtual, conversion]);
    g.production(conversion_declaration, [attribute, conversion_declaration]);
    g.production(conversion, [attribute, conversion]);
    let qualified_conversion = g.nonterminal("qualified_conversion_definition", false);
    let qualified_conversion_rules = [
        id,
        type_id,
        qualified_type,
        template_type,
        unresolved_qualified_member_type,
    ]
    .map(|prefix| {
        [
            g.production_id(
                qualified_conversion,
                [prefix, scope, unqualified_conversion],
            ),
            g.production_id(
                conversion_declaration,
                [prefix, scope, unqualified_conversion_decl],
            ),
        ]
    });
    g.production(conversion, [qualified_conversion]);
    g.production(item, [qualified_conversion]);
    g.production(item, [k_inline, qualified_conversion]);
    g.production(item, [k_constexpr, qualified_conversion]);
    g.production(item, [k_consteval, qualified_conversion]);
    for node in [conversion, conversion_declaration] {
        g.production(node, [k_constexpr, node]);
    }
    g.production(
        conversion_prototype,
        [k_operator, type_descriptor, lp, rp, virtual_specifiers],
    );
    g.production(
        conversion_prototype,
        [
            k_operator,
            type_descriptor,
            lp,
            rp,
            function_qualifiers,
            virtual_specifiers,
        ],
    );
    for function_body in [body, try_stmt, special_function_body] {
        g.production(conversion, [conversion_prototype, function_body]);
        g.production(
            unqualified_conversion,
            [conversion_prototype, function_body],
        );
    }
    g.production(member, [unresolved_member_declaration]);
    g.production(member, [bound_member_declaration]);
    // ISO C++11 §7.1.1 `mutable` on unresolved member type (`mutable size_t x{0};`).
    g.production(member, [k_mutable, unresolved_member_declaration]);
    // ISO C++17 §10.6 forward class declaration with attributes (`class [[nodiscard]] Foo;`).
    g.production(declaration, [annotated_class_key, class_name, semi]);
    g.production(
        unresolved_member_declaration,
        [unresolved_member_type, declarators, semi],
    );
    // ISO C++11 §7.1.7.1 east-const unresolved member pointer declarations
    // (`Type const* ptr;`, `Type const* ptr = nullptr;`, `Type const* ptr{nullptr};`).
    // Reuse `unresolved_return_type` so `id k_const pointers` reduces once with zero conflict.
    let _ = ();
    // ISO C++11 §14.5.5 partial/explicit class template specialization forward declaration.
    for tag in [k_class, k_struct] {
        g.production(template_item, [tag, template_type, semi]);
    }
    let unresolved_member_type_rule = g.production_id(unresolved_member_type, [id]);
    g.production(member, [preproc_line]);
    g.production(member, [template]);
    g.production(member, [constructor_template]);
    g.production(member, [conversion_template]);
    g.production(member, [member_macro]);
    let member_macro_args_semi_rule =
        g.production_id(member_macro, [id, lp, declaration_macro_args, rp, semi]);
    let empty_member_macro_rule = g.production_id(member_macro, [id, lp, rp, semi]);
    let empty_member_macro_nosemi_rule = g.production_id(member_macro, [id, lp, rp]);
    let member_macro_args_nosemi_rule =
        g.production_id(member_macro, [id, lp, declaration_macro_args, rp]);
    g.allow_conflict(
        empty_member_macro_rule,
        empty_member_macro_nosemi_rule,
        semi,
    );
    g.allow_conflict(
        member_macro_args_semi_rule,
        member_macro_args_nosemi_rule,
        semi,
    );
    g.production(declaration_macro_args, [declaration_macro_arg]);
    g.production(
        declaration_macro_args,
        [declaration_macro_args, comma, declaration_macro_arg],
    );
    let expression_macro_arg_rule = g.production_id(declaration_macro_arg, [assign]);
    let macro_type_rule = g.production_id(declaration_macro_arg, [type_spec]);
    let pointer_macro_type_rule = g.production_id(declaration_macro_arg, [type_spec, pointers]);
    g.production(declaration_macro_arg, [declaration_macro_group]);
    g.production(declaration_macro_group, [lp, rp]);
    g.production(declaration_macro_group, [lp, declaration_macro_args, rp]);
    g.production(access, [k_public]);
    g.production(access, [k_private]);
    g.production(access, [k_protected]);

    let primitive_type_rule = g.production_id(type_spec, [primitive]);
    let elaborated_type_spec_rule = g.production_id(type_spec, [elaborated_type]);
    let mut class_tag_rules = Vec::new();
    let mut bound_class_tag_rules = Vec::new();
    for tag in [k_class, k_struct] {
        for (name, class_name_rule) in [id, type_id].into_iter().zip(class_name_rules) {
            let tag_rule = g.production_id(elaborated_type, [tag, name]);
            for lookahead in [k_final, lb] {
                g.allow_conflict(class_name_rule, tag_rule, lookahead);
            }
            if name == id {
                class_tag_rules.push(tag_rule);
                for lookahead in identifier_tokens.into_iter().chain([
                    type_id,
                    lbracket,
                    k_attribute,
                    k_alignas,
                    scope,
                ]) {
                    g.allow_conflict(declaration_modifier_rule, tag_rule, lookahead);
                }
            } else {
                bound_class_tag_rules.push(tag_rule);
            }
        }
    }
    let enum_tag_rule = g.production_id(elaborated_type, [k_enum, id]);
    let bound_enum_tag_rule = g.production_id(elaborated_type, [k_enum, type_id]);
    let union_tag_rule = g.production_id(elaborated_type, [k_union, id]);
    let bound_union_tag_rule = g.production_id(elaborated_type, [k_union, type_id]);
    for node in [
        union_specifier,
        anonymous_union,
        anonymous_class,
        enum_specifier,
        anonymous_enum,
    ] {
        g.production(type_spec, [node]);
    }
    let annotated_union_key = g.nonterminal("annotated_union_key", false);
    g.production(annotated_union_key, [k_union, attr_seq]);
    let union_declspec_rule = g.production_id(annotated_union_key, [k_union, id, lp, id, rp]);
    g.allow_conflict(union_tag_rule, union_declspec_rule, lp);
    for rule in class_declspec_rules {
        g.allow_conflict(declaration_modifier_rule, rule, lp);
        for &tag_rule in &class_tag_rules {
            g.allow_conflict(tag_rule, rule, lp);
        }
    }
    for (name, tag_rule) in [(id, union_tag_rule), (type_id, bound_union_tag_rule)] {
        let union_rule = g.production_id(union_specifier, [k_union, name, lb, members, rb]);
        g.allow_conflict(tag_rule, union_rule, lb);
        g.production(
            union_specifier,
            [annotated_union_key, name, lb, members, rb],
        );
    }
    let enum_name_rules = [
        g.production_id(enum_name, [id]),
        g.production_id(enum_name, [type_id]),
    ];
    let qualified_enum_type_rule = g.production_id(enum_name, [qualified_type]);
    let qualified_enum_name_rule = g.production_id(enum_name, [type_id, scope, id]);
    g.allow_conflict(bound_enum_tag_rule, qualified_enum_name_rule, scope);
    for kind in [k_class, k_struct] {
        g.production(scoped_enum_key, [k_enum, kind]);
    }
    for key in [k_enum, scoped_enum_key, attributed_enum_key] {
        g.production(attributed_enum_key, [key, attribute]);
    }
    let enum_base_rules = [
        g.production_id(enum_base, [colon, type_spec]),
        g.production_id(enum_base, [colon, id]),
    ];
    let mut enum_forward_rules = Vec::new();
    for key in [k_enum, scoped_enum_key, attributed_enum_key] {
        g.production(enum_specifier, [key, enum_name, enum_body]);
        g.production(enum_specifier, [key, enum_name, enum_base, enum_body]);
        enum_forward_rules.push(g.production_id(enum_specifier, [key, enum_name, enum_base]));
    }
    enum_forward_rules.push(g.production_id(enum_specifier, [scoped_enum_key, enum_name]));
    g.production(anonymous_union, [k_union, lb, members, rb]);
    for kind in [k_class, k_struct] {
        g.production(anonymous_class, [kind, lb, members, rb]);
    }
    g.production(anonymous_enum, [k_enum, enum_body]);
    g.production(anonymous_enum, [k_enum, enum_base, enum_body]);
    let enum_body_rules = [
        g.production_id(enum_body, [lb, rb]),
        g.production_id(enum_body, [lb, preproc_lines, rb]),
        g.production_id(enum_body, [lb, enumerators, rb]),
        g.production_id(enum_body, [lb, enumerators, preproc_lines, rb]),
        g.production_id(enum_body, [lb, enumerators, comma, rb]),
        g.production_id(enum_body, [lb, enumerators, comma, preproc_lines, rb]),
    ];
    for (tag_rule, name_rule) in [
        (enum_tag_rule, enum_name_rules[0]),
        (bound_enum_tag_rule, enum_name_rules[1]),
    ] {
        for lookahead in [lb, colon] {
            g.allow_conflict(tag_rule, name_rule, lookahead);
        }
    }
    for forward_rule in enum_forward_rules {
        for base_rule in enum_base_rules {
            g.allow_conflict(forward_rule, base_rule, colon);
        }
        for body_rule in enum_body_rules {
            g.allow_conflict(forward_rule, body_rule, lb);
        }
    }
    g.production(enumerators, [enumerator]);
    g.production(enumerators, [preproc_lines, enumerator]);
    g.production(enumerators, [enumerators, comma, enumerator]);
    g.production(enumerators, [enumerators, preproc_lines, comma, enumerator]);
    g.production(enumerators, [enumerators, comma, preproc_lines, enumerator]);
    g.production(
        enumerators,
        [enumerators, preproc_lines, comma, preproc_lines, enumerator],
    );
    g.production(enumerator, [id]);
    g.production(enumerator, [id, attr_seq]);
    g.production(enumerator, [id, eq, conditional]);
    g.production(enumerator, [id, attr_seq, eq, conditional]);
    g.production(enumerator, [type_id]);
    g.production(enumerator, [type_id, attr_seq]);
    g.production(enumerator, [type_id, eq, conditional]);
    g.production(enumerator, [type_id, attr_seq, eq, conditional]);
    let known_type_rule = g.production_id(type_spec, [type_id]);
    let dependent_type_spec_rule = g.production_id(type_spec, [dependent_type]);
    let decltype_type_spec_rule = g.production_id(type_spec, [decltype_specifier]);
    g.production(decltype_specifier, [k_decltype, lp, expr, rp]);
    g.production(decltype_specifier, [k_decltype, lp, k_auto, rp]);
    let template_type_spec_rule = g.production_id(type_spec, [template_type]);
    let unresolved_template_member_type_rule =
        g.production_id(unresolved_template_member_type, [template_type, scope, id]);
    g.production(
        unresolved_template_member_type,
        [k_const, unresolved_template_member_type],
    );
    let unresolved_qualified_member_type_rule =
        g.production_id(unresolved_qualified_member_type, [type_id, scope, id]);
    g.production(
        unresolved_qualified_member_type,
        [k_const, unresolved_qualified_member_type],
    );
    g.allow_conflict(
        known_type_rule,
        unresolved_qualified_member_type_rule,
        scope,
    );
    let bound_template_member_type_rule =
        g.production_id(type_spec, [template_type, scope, type_id]);
    g.allow_conflict(
        template_type_spec_rule,
        unresolved_template_member_type_rule,
        scope,
    );
    g.allow_conflict(
        template_type_spec_rule,
        bound_template_member_type_rule,
        scope,
    );
    let qualified_type_spec_rule = g.production_id(type_spec, [qualified_type]);
    let unresolved_type_spec_rule = g.production_id(type_spec, [unresolved_type]);
    let auto_type_rule = g.production_id(type_spec, [k_auto]);
    let constrained_auto_rules = [type_id, qualified_type, template_type]
        .map(|constraint| g.production_id(type_spec, [constraint, k_auto]));
    g.production(type_spec, [k_const, type_spec]);
    let post_const_auto_rule = g.production_id(type_spec, [k_auto, k_const]);
    g.commit_shift(auto_type_rule, post_const_auto_rule, k_const);
    let post_const_prim_rule = g.production_id(type_spec, [primitive, k_const]);
    let post_static_prim_rule = g.production_id(type_spec, [primitive, k_static]);
    let post_inline_prim_rule = g.production_id(type_spec, [primitive, k_inline]);
    let post_si_prim_rule = g.production_id(type_spec, [primitive, k_static, k_inline]);
    let post_is_prim_rule = g.production_id(type_spec, [primitive, k_inline, k_static]);
    g.commit_shift(primitive_type_rule, post_const_prim_rule, k_const);
    g.commit_shift(primitive_type_rule, post_static_prim_rule, k_static);
    g.commit_shift(primitive_type_rule, post_inline_prim_rule, k_inline);
    g.commit_shift(primitive_type_rule, post_si_prim_rule, k_static);
    g.commit_shift(primitive_type_rule, post_is_prim_rule, k_inline);
    g.commit_shift(post_inline_prim_rule, post_is_prim_rule, k_static);
    g.commit_shift(post_static_prim_rule, post_si_prim_rule, k_inline);
    let post_const_type_id_rule = g.production_id(type_spec, [type_id, k_const]);
    let post_const_template_rule = g.production_id(type_spec, [template_type, k_const]);
    let post_const_qualified_rule = g.production_id(type_spec, [qualified_type, k_const]);
    let post_const_decltype_rule = g.production_id(type_spec, [decltype_specifier, k_const]);
    g.commit_shift(known_type_rule, post_const_type_id_rule, k_const);
    g.commit_shift(template_type_spec_rule, post_const_template_rule, k_const);
    g.commit_shift(qualified_type_spec_rule, post_const_qualified_rule, k_const);
    g.commit_shift(decltype_type_spec_rule, post_const_decltype_rule, k_const);
    g.commit_shift(known_type_rule, constrained_auto_rules[0], k_auto);
    g.commit_shift(qualified_type_spec_rule, constrained_auto_rules[1], k_auto);
    g.commit_shift(template_type_spec_rule, constrained_auto_rules[2], k_auto);
    g.production(type_spec, [k_atomic, type_spec]);
    g.production(type_spec, [k_restrict, type_spec]);
    g.production(declaration, [type_spec, gnu_attribute, semi]);
    g.production(declaration, [k_mutable, declaration]);
    g.production(parameter, [k_const, declaration_modifier, k_auto, pointers]);
    g.production(
        parameter,
        [k_const, declaration_modifier, k_auto, declarator],
    );
    g.production(parameter, [declaration_modifier, primitive, pointers]);
    g.production(
        parameter,
        [k_const, declaration_modifier, primitive, pointers],
    );
    g.production(parameter, [declaration_modifier, primitive, declarator]);
    g.production(
        parameter,
        [k_const, declaration_modifier, primitive, declarator],
    );
    g.production(
        parameter,
        [
            declaration_modifier,
            primitive,
            declarator,
            declaration_modifier,
        ],
    );
    g.production(
        parameter,
        [
            k_const,
            declaration_modifier,
            primitive,
            declarator,
            declaration_modifier,
        ],
    );
    let template_type_rule = g.production_id(template_type, [id, lt, template_type_arguments, gt]);
    let empty_template_type_rule = g.production_id(template_type, [id, lt, gt]);
    let bound_template_type_rule =
        g.production_id(template_type, [type_id, lt, template_type_arguments, gt]);
    let empty_bound_template_type_rule = g.production_id(template_type, [type_id, lt, gt]);
    let qualified_template_type_rule = g.production_id(
        template_type,
        [qualified_type, lt, template_type_arguments, gt],
    );
    let empty_qualified_template_type_rule =
        g.production_id(template_type, [qualified_type, lt, gt]);
    let unresolved_const_type_rule = g.production_id(unresolved_type, [k_const, id]);
    g.production(dependent_type, [k_typename, type_id, scope, id]);
    g.production(dependent_type, [k_typename, type_id, scope, type_id]);
    let dep_id_id_rule = g.production_id(dependent_type, [k_typename, id, scope, id]);
    let dep_id_type_rule = g.production_id(dependent_type, [k_typename, id, scope, type_id]);
    let dep_template_scope_rule =
        g.production_id(dependent_type, [k_typename, template_type, scope, id]);
    // ISO C++20 §13.8 (P0634R3) `typename` on qualified template-id (checked next).
    let _ = dep_template_scope_rule;
    let dep_decltype_rule =
        g.production_id(dependent_type, [k_typename, decltype_specifier, scope, id]);
    let dep_decltype_type_id_rule = g.production_id(
        dependent_type,
        [k_typename, decltype_specifier, scope, type_id],
    );
    let dep_template_chain = g.nonterminal("dependent_template_chain", false);
    let dep_chain_id = g.production_id(dep_template_chain, [id, scope, k_template, template_type]);
    let dep_chain_type_id = g.production_id(
        dep_template_chain,
        [type_id, scope, k_template, template_type],
    );
    let dep_chain_qual = g.production_id(
        dep_template_chain,
        [qualified_type, scope, k_template, template_type],
    );
    let dep_chain_tmpl = g.production_id(
        dep_template_chain,
        [template_type, scope, k_template, template_type],
    );
    let dep_chain_rec_t = g.production_id(
        dep_template_chain,
        [dep_template_chain, scope, k_template, template_type],
    );
    let dep_type_tn_chain = g.production_id(dependent_type, [k_typename, dep_template_chain]);
    let nested_dependent_type_rule = g.production_id(dependent_type, [dependent_type, scope, id]);
    let nested_dependent_type_id_rule =
        g.production_id(dependent_type, [dependent_type, scope, type_id]);
    let _nested_dep_tmpl_rule = g.production_id(
        dependent_type,
        [dependent_type, scope, k_template, template_type],
    );
    g.allow_conflict(dep_type_tn_chain, dep_chain_rec_t, scope);
    g.allow_conflict(known_type_rule, dep_chain_type_id, scope);
    g.allow_conflict(qualified_type_spec_rule, dep_chain_qual, scope);
    g.allow_conflict(template_type_spec_rule, dep_chain_tmpl, scope);
    g.allow_conflict(decltype_type_spec_rule, dep_decltype_rule, scope);
    g.allow_conflict(decltype_type_spec_rule, dep_decltype_type_id_rule, scope);
    for t in [
        k_void, k_bool, k_char, k_wchar, k_short, k_int, k_long, k_float, k_double, k_signed,
        k_unsigned,
    ] {
        let primitive_rule = g.production_id(primitive, [t]);
        let value_init_rule = g.production_id(value_init, [t, lp, rp]);
        g.production(value_init, [t, lp, args, rp]);
        g.allow_conflict(primitive_rule, value_init_rule, lp);
    }
    g.production(value_init, [type_id, lp, rp]);
    let dependent_value_init_rule = g.production_id(value_init, [dependent_type, lp, rp]);
    g.production(value_init, [dependent_type, lp, args, rp]);
    g.allow_conflict(dependent_type_spec_rule, dependent_value_init_rule, lp);
    let bound_template_value_init_rule = g.production_id(
        value_init,
        [type_id, lt, template_type_arguments, gt, lp, rp],
    );
    let empty_bound_template_value_init_rule =
        g.production_id(value_init, [type_id, lt, gt, lp, rp]);
    g.production(primitive, [k_bitint, lp, conditional, rp]);
    g.production(primitive, [k_int128]);
    let multi_prim = g.nonterminal("multi_word_primitive", false);
    for sign in [k_signed, k_unsigned] {
        g.production(primitive, [sign, k_bitint, lp, conditional, rp]);
        g.production(primitive, [sign, k_int128]);
        g.production(multi_prim, [sign, k_int128]);
        for integer in [k_char, k_short, k_int, k_long] {
            g.production(primitive, [sign, integer]);
            g.production(multi_prim, [sign, integer]);
            g.production(keyword_macro_arg, [sign, integer]);
        }
        g.production(primitive, [sign, k_short, k_int]);
        g.production(multi_prim, [sign, k_short, k_int]);
        g.production(primitive, [sign, k_long, k_int]);
        g.production(multi_prim, [sign, k_long, k_int]);
        g.production(primitive, [sign, k_long, k_long]);
        g.production(multi_prim, [sign, k_long, k_long]);
        g.production(primitive, [sign, k_long, k_long, k_int]);
        g.production(multi_prim, [sign, k_long, k_long, k_int]);
        g.production(keyword_macro_arg, [sign, k_long, k_long]);
    }
    g.production(primitive, [k_short, k_int]);
    g.production(multi_prim, [k_short, k_int]);
    g.production(multi_prim, [k_short, k_short]);
    g.production(primitive, [k_long, k_int]);
    g.production(multi_prim, [k_long, k_int]);
    g.production(primitive, [k_long, k_long]);
    g.production(multi_prim, [k_long, k_long]);
    g.production(primitive, [k_long, k_long, k_int]);
    g.production(multi_prim, [k_long, k_long, k_int]);
    g.production(multi_prim, [k_unsigned, k_unsigned, k_short]);
    g.production(multi_prim, [k_signed, k_signed, k_short]);
    g.production(multi_prim, [k_signed, k_signed, k_unsigned]);
    g.production(keyword_macro_arg, [k_long, k_long]);
    g.production(primitive, [k_long, k_double]);
    g.production(keyword_macro_arg, [k_long, k_double]);
    for name in [id, type_id] {
        g.production(type_definition, [k_typedef, type_spec, name, semi]);
        g.production(type_definition, [k_typedef, id, name, semi]);
    }
    g.production(complex_typedef, [k_typedef, type_spec, pointers, id, semi]);
    g.production(complex_typedef, [k_typedef, id, pointers, id, semi]);
    g.production(
        complex_typedef,
        [k_typedef, k_const, id, pointers, id, semi],
    );
    let typedef_dim_expr = g.nonterminal("typedef_dim_expr", false);
    let typedef_dim_atom = g.nonterminal("typedef_dim_atom", false);
    g.production(typedef_dim_atom, [number]);
    g.production(typedef_dim_atom, [id]);
    g.production(typedef_dim_atom, [qualified_type]);
    g.production(typedef_dim_atom, [sizeof_expr]);
    g.production(typedef_dim_atom, [lp, expr, rp]);
    g.production(typedef_dim_expr, [typedef_dim_atom]);
    for op in [plus, minus, tilde, bang] {
        g.production(typedef_dim_expr, [op, typedef_dim_atom]);
    }
    for op in [
        plus, minus, star, slash, percent, shl, shr, pipe, amp, caret,
    ] {
        g.production(typedef_dim_expr, [typedef_dim_expr, op, typedef_dim_atom]);
    }
    g.production(typedef_array_dims, [lbracket, typedef_dim_expr, rbracket]);
    g.production(typedef_array_dims, [lbracket, rbracket]);
    g.production(
        typedef_array_dims,
        [typedef_array_dims, lbracket, typedef_dim_expr, rbracket],
    );
    g.production(typedef_array_dims, [typedef_array_dims, lbracket, rbracket]);
    for name in [id, type_id] {
        g.production(
            complex_typedef,
            [k_typedef, type_spec, name, typedef_array_dims, semi],
        );
        g.production(
            complex_typedef,
            [
                k_typedef,
                type_spec,
                pointers,
                name,
                typedef_array_dims,
                semi,
            ],
        );
        g.production(
            complex_typedef,
            [k_typedef, id, name, typedef_array_dims, semi],
        );
        g.production(
            complex_typedef,
            [k_typedef, id, pointers, name, typedef_array_dims, semi],
        );
    }
    g.production(
        complex_typedef,
        [k_typedef, type_spec, id, pointers, id, semi],
    );
    g.production(complex_typedef, [k_typedef, type_spec, prototype, semi]);
    // ISO C++11 §7.1.3 function pointer typedef returning pointer/reference.
    g.production(
        complex_typedef,
        [k_typedef, type_spec, pointers, prototype, semi],
    );
    g.production(
        complex_typedef,
        [k_typedef, type_spec, id, comma, declarators, semi],
    );
    g.production(
        complex_typedef,
        [k_typedef, type_spec, id, gnu_attribute, semi],
    );
    g.production(
        complex_typedef,
        [
            k_typedef, type_spec, id, lbracket, lbracket, args, rbracket, rbracket, semi,
        ],
    );
    g.production(
        complex_typedef,
        [k_typedef, k_struct, id, lb, members, rb, declarators, semi],
    );
    g.production(
        complex_typedef,
        [
            k_typedef,
            k_struct,
            type_id,
            lb,
            members,
            rb,
            declarators,
            semi,
        ],
    );
    g.production(complex_typedef, [k_typedef, multi_prim, semi]);
    g.production(complex_typedef, [k_extension, complex_typedef]);
    g.production(alias, [k_extension, alias]);
    g.production(item, [k_extension, type_definition]);
    g.production(non_control_statement, [k_extension, type_definition]);
    g.production(non_control_statement, [complex_typedef]);
    g.production(member, [complex_typedef]);
    g.production(declaration, [type_spec, declarators, semi]);
    g.production(
        declaration,
        [
            unresolved_template_member_type,
            template_member_declarators,
            semi,
        ],
    );
    g.production(
        bound_member_declaration,
        [
            unresolved_qualified_member_type,
            template_member_declarators,
            semi,
        ],
    );
    g.production(
        bound_member_declaration,
        [unresolved_qualified_member_type, prototype, semi],
    );
    g.production(
        bound_member_declaration,
        [unresolved_qualified_member_type, operator_prototype, semi],
    );
    // A leading name forces a declaration and retains the existing wrapper shape.
    g.production(template_member_declarators, [template_member_init_decl]);
    g.production(
        template_member_declarators,
        [template_member_declarators, comma, init_decl],
    );
    let template_member_declarator_rule = g.production_id(template_member_declarator, [id]);
    g.production(template_member_init_decl, [template_member_declarator]);
    g.production(
        template_member_init_decl,
        [template_member_declarator, eq, assign],
    );
    g.production(
        template_member_init_decl,
        [template_member_declarator, eq, initializer],
    );
    g.production(
        template_member_init_decl,
        [template_member_declarator, eq, macro_string],
    );
    g.production(
        template_member_init_decl,
        [template_member_declarator, parenthesized_initializer],
    );
    g.production(
        template_member_init_decl,
        [template_member_declarator, initializer],
    );
    g.production(declaration, [type_spec, pointers, prototype, semi]);
    g.production(
        declaration,
        [type_spec, pointers, declaration_modifier, prototype, semi],
    );
    g.production(declaration, [type_spec, andand, prototype, semi]);
    g.production(
        declaration,
        [type_spec, declaration_modifier, prototype, semi],
    );
    g.production(
        declaration,
        [type_spec, structured_binding, eq, initializer_clause, semi],
    );
    for binding_initializer in [initializer, parenthesized_initializer] {
        g.production(
            declaration,
            [type_spec, structured_binding, binding_initializer, semi],
        );
    }
    g.production(declaration, [type_spec, semi]);
    g.production(declaration, [type_spec, operator_prototype, semi]);
    g.production(declaration, [type_spec, pointers, operator_prototype, semi]);
    g.production(declaration, [type_spec, andand, operator_prototype, semi]);
    g.production(
        declaration,
        [unresolved_return_type, operator_prototype, semi],
    );
    g.production(declaration, [unresolved_return_type, prototype, semi]);
    let unresolved_pointer_return_rule = g.production_id(unresolved_return_type, [id, pointers]);
    // ISO C++11 §7.1.7.1 east-const on unqualified return types (`Tag const* find();`).
    let unresolved_const_ptr_return_rule =
        g.production_id(unresolved_return_type, [id, k_const, pointers]);
    let unresolved_const_rval_return_rule =
        g.production_id(unresolved_return_type, [id, k_const, andand]);
    g.allow_conflict(
        unresolved_const_ptr_return_rule,
        top_level_macro_arguments_rule,
        lp,
    );
    g.allow_conflict(
        unresolved_const_rval_return_rule,
        top_level_macro_arguments_rule,
        lp,
    );
    g.allow_conflict(
        declaration_modifier_rule,
        unresolved_const_ptr_return_rule,
        k_const,
    );
    g.allow_conflict(
        declaration_modifier_rule,
        unresolved_const_rval_return_rule,
        k_const,
    );
    g.allow_conflict(
        unresolved_return_rule,
        unresolved_const_ptr_return_rule,
        k_const,
    );
    g.allow_conflict(
        unresolved_return_rule,
        unresolved_const_rval_return_rule,
        k_const,
    );
    g.allow_conflict(
        macro_identifier_rule,
        unresolved_const_ptr_return_rule,
        k_const,
    );
    g.allow_conflict(
        macro_identifier_rule,
        unresolved_const_rval_return_rule,
        k_const,
    );
    g.allow_conflict(
        unresolved_member_type_rule,
        unresolved_const_ptr_return_rule,
        k_const,
    );
    g.allow_conflict(
        unresolved_member_type_rule,
        unresolved_const_rval_return_rule,
        k_const,
    );
    // ISO C++11 §7.1.5 reversed `auto constexpr` specifier order.
    g.production(declaration, [k_auto, k_constexpr, declarators, semi]);
    g.production(declaration, [id, id, parenthesized_initializer, semi]);
    g.production(
        declaration,
        [id, id, parenthesized_initializer, comma, declarators, semi],
    );
    // The second identifier forces a declaration without guessing a type binding.
    g.production(declaration, [id, unresolved_declarators, semi]);
    g.production(unresolved_declarators, [unresolved_init_decl]);
    g.production(
        unresolved_declarators,
        [unresolved_declarators, comma, init_decl],
    );
    g.production(unresolved_init_decl, [id]);
    g.production(unresolved_init_decl, [id, eq, initializer_clause]);
    g.production(
        unresolved_direct_declaration,
        [id, unresolved_direct_init_decl, semi],
    );
    g.production(
        unresolved_direct_declaration,
        [id, unresolved_direct_init_decl, comma, declarators, semi],
    );
    g.production(unresolved_direct_init_decl, [id, initializer]);
    for prefix in [id, unresolved_array_declarator] {
        g.production(
            unresolved_array_declarator,
            [prefix, lbracket, conditional, rbracket],
        );
        g.production(unresolved_array_declarator, [prefix, lbracket, rbracket]);
    }
    g.production(unresolved_init_decl, [unresolved_array_declarator]);
    g.production(
        unresolved_init_decl,
        [unresolved_array_declarator, eq, initializer_clause],
    );
    g.production(
        unresolved_array_declarator,
        [id, scope, id, lbracket, conditional, rbracket],
    );
    g.production(
        unresolved_array_declarator,
        [id, scope, id, lbracket, rbracket],
    );
    let shadowing_declarator_rule = g.production_id(shadowing_declarator, [type_id]);
    g.production(init_decl, [shadowing_declarator]);
    g.production(init_decl, [shadowing_declarator, eq, initializer_clause]);
    g.production(init_decl, [shadowing_declarator, parenthesized_initializer]);
    // ISO C++11 §7.1.7.1 east-const local/member declarations (`Foo const& r = x; Foo const* p = y;`).
    g.production(declaration, [id, k_const, id, semi]);
    g.production(declaration, [id, k_const, id, initializer, semi]);
    g.production(
        declaration,
        [id, k_const, id, parenthesized_initializer, semi],
    );
    g.production(declaration, [id, k_const, pointers, id, semi]);
    g.production(declaration, [id, k_const, pointers, id, initializer, semi]);
    g.production(
        declaration,
        [id, k_const, pointers, id, parenthesized_initializer, semi],
    );
    g.production(
        declaration,
        [id, k_const, andand, id, eq, initializer_clause, semi],
    );
    g.production(
        unresolved_pointer_declaration,
        [id, pointers, id, eq, initializer_clause, semi],
    );
    g.production(
        unresolved_pointer_declaration,
        [id, k_const, pointers, id, eq, initializer_clause, semi],
    );
    g.production(
        unresolved_pointer_declaration,
        [id, k_const, id, eq, initializer_clause, semi],
    );
    g.production(
        unresolved_pointer_declaration,
        [
            unresolved_template_member_type,
            pointers,
            id,
            eq,
            initializer_clause,
            semi,
        ],
    );
    g.production(
        unresolved_pointer_declaration,
        [k_static, unresolved_pointer_declaration],
    );
    g.production(declaration, [k_extern, declaration]);
    g.production(declaration, [k_extension, declaration]);
    g.production(declaration, [k_thread, declaration]);
    g.production(declaration, [k_inline, declaration]);
    g.production(declaration, [k_inline, declaration_modifier, declaration]);
    g.production(declaration, [k_constexpr, declaration]);
    g.production(
        declaration,
        [k_constexpr, declaration_modifier, declaration],
    );
    g.production(declaration, [k_constexpr, class]);
    g.production(declaration, [k_consteval, declaration]);
    g.production(declaration, [k_constinit, declaration]);
    g.production(declaration, [k_static, declaration]);
    g.production(declaration, [k_static, declaration_modifier, declaration]);
    g.production(declaration, [k_extern, declaration_modifier, declaration]);
    g.production(
        declaration,
        [k_extern, declaration_modifier, macro_declaration],
    );
    g.production(declaration, [k_friend, declaration]);
    g.production(declaration, [k_virtual, declaration]);
    g.production(declaration, [attribute, declaration]);
    g.production(static_assert, [k_static_assert, lp, assign, rp, semi]);
    for message in [string, raw_string, concatenated_string] {
        g.production(
            static_assert,
            [k_static_assert, lp, assign, comma, message, rp, semi],
        );
    }
    g.production(gnu_attribute, [k_attribute, lp, lp, args, rp, rp]);
    g.production(
        gnu_attribute,
        [k_attribute, lp, lp, structured_macro_args, rp, rp],
    );
    g.production(attribute, [gnu_attribute]);
    g.production(attribute, [k_alignas, lp, assign, rp]);
    g.production(attribute, [k_alignas, lp, type_spec, rp]);
    g.production(attribute, [k_alignas, lp, type_spec, pointers, rp]);
    let cpp_attr_rules = [
        g.production_id(attribute, [lbracket, lbracket, args, rbracket, rbracket]),
        g.production_id(
            attribute,
            [
                lbracket,
                lbracket,
                structured_macro_args,
                rbracket,
                rbracket,
            ],
        ),
        g.production_id(attribute, [lbracket, lbracket, rbracket, rbracket]),
        g.production_id(
            attribute,
            [lbracket, lbracket, annotation, rbracket, rbracket],
        ),
    ];
    g.production(annotation, [eq, conditional]);
    g.production(declarators, [init_decl]);
    g.production(declarators, [declarators, comma, init_decl]);
    g.production(init_decl, [declarator]);
    g.production(init_decl, [id, gnu_attribute]);
    let attr_init_decl_rule = g.production_id(
        init_decl,
        [id, lbracket, lbracket, args, rbracket, rbracket],
    );
    g.production(
        declaration,
        [
            type_spec, id, lbracket, lbracket, args, rbracket, rbracket, parameters, semi,
        ],
    );
    let bitfield_decls = g.nonterminal("bitfield_declarator_list", false);
    let bitfield_decl = g.nonterminal("bitfield_declarator", false);
    g.production(bitfield_decl, [declarator, colon, conditional]);
    g.production(bitfield_decls, [bitfield_decl]);
    g.production(bitfield_decls, [bitfield_decls, comma, bitfield_decl]);
    g.production(bitfield_decls, [bitfield_decls, comma, init_decl]);
    g.production(member, [type_spec, bitfield_decls, semi]);
    g.production(init_decl, [declarator, eq, assign]);
    g.production(init_decl, [declarator, eq, macro_string]);
    g.production(init_decl, [declarator, initializer]);
    g.production(init_decl, [declarator, eq, initializer]);
    g.production(init_decl, [declarator, parenthesized_initializer]);
    // Generic trailing attribute/annotation macro on variable/member declarations.
    let parenthesized_initializer_rule = g.production_id(parenthesized_initializer, [lp, args, rp]);
    let empty_initializer_rule = g.production_id(initializer, [lb, rb]);
    let initializer_rules = [
        empty_initializer_rule,
        g.production_id(initializer, [lb, initializer_values, rb]),
        g.production_id(initializer, [lb, initializer_values, comma, rb]),
    ];
    for (directive, condition) in [(pp_if, expr), (pp_ifdef, pp_id), (pp_ifndef, pp_id)] {
        for first_comma in [false, true] {
            for last_comma in [false, true] {
                let mut parts = vec![
                    lb,
                    directive,
                    condition,
                    directive_newline,
                    initializer_values,
                ];
                parts.extend(first_comma.then_some(comma));
                parts.extend([pp_else, directive_newline, initializer_values]);
                parts.extend(last_comma.then_some(comma));
                parts.extend([pp_endif, directive_newline, rb]);
                let rule = g.production_id(initializer, parts);
                for (token, reduction) in preproc_conditional_rules {
                    if [directive, pp_else, pp_endif].contains(&token) {
                        g.allow_conflict(reduction, rule, directive_newline);
                    }
                }
            }
        }
    }
    for value in [initializer_clause, pack_expansion] {
        g.production(initializer_values, [value]);
        g.production(initializer_values, [initializer_values, comma, value]);
    }
    g.production(
        initializer_values,
        [
            initializer_values,
            comma,
            preproc_conditional,
            directive_newline,
            initializer_clause,
        ],
    );
    g.production(
        initializer,
        [lb, initializer_values, comma, preproc_line, rb],
    );
    let initializer_expression_rule = g.production_id(initializer_clause, [assign]);
    g.production(initializer_clause, [initializer]);
    let macro_string_initializer_rule = g.production_id(initializer_clause, [macro_string]);
    for (lookahead, shift) in preproc_conditional_rules {
        if [pp_else, pp_endif].contains(&lookahead) {
            g.allow_conflict(macro_string_initializer_rule, shift, lookahead);
        }
    }
    g.production(initializer_values, [initializer_pair]);
    g.production(
        initializer_values,
        [initializer_values, comma, initializer_pair],
    );
    g.production(
        initializer_pair,
        [initializer_designator, eq, initializer_clause],
    );
    g.production(initializer_designator, [dot, id]);
    g.production(initializer_designator, [initializer_designator, dot, id]);
    g.production(
        initializer_designator,
        [initializer_designator, lbracket, conditional, rbracket],
    );
    let declarator_identifier_rule = g.production_id(declarator, [id]);
    g.production(
        structured_binding,
        [lbracket, binding_identifiers, rbracket],
    );
    for reference in [amp, andand] {
        g.production(
            structured_binding,
            [reference, lbracket, binding_identifiers, rbracket],
        );
    }
    g.production(binding_identifiers, [id]);
    g.production(binding_identifiers, [binding_identifiers, comma, id]);
    let pointer_declarator_rule = g.production_id(declarator, [pointers, id]);
    let pointer_decl_modifier = g.nonterminal("pointer_declaration_modifier", false);
    // Ordered after `pointer_declarator_rule` so parameter suffix macros `int *a ATTR`
    // remain Choice 0 while `void *volatile ptr = ...;` backtracks cleanly to Choice 1.
    let pointer_decl_modifier_rule = g.production_id(pointer_decl_modifier, [id]);
    g.production(declarator, [pointers, pointer_decl_modifier, id]);
    let rvalue_declarator_rule = g.production_id(declarator, [andand, id]);
    // ISO C++11 §8.3.2 rvalue reference to pointer (`char*&& p`).
    g.production(declarator, [pointers, andand, id]);
    g.production(declarator, [declarator, lbracket, conditional, rbracket]);
    g.production(declarator, [declarator, lbracket, star, rbracket]);
    g.production(declarator, [declarator, lbracket, rbracket]);
    let declarator_function_rule = g.production_id(declarator, [prototype]);
    let grouped_declarator_rule = g.production_id(declarator, [parenthesized_declarator]);
    let pointer_grouped_declarator_rule =
        g.production_id(declarator, [pointers, parenthesized_declarator]);
    g.production(declarator, [qualified_data_declarator]);
    g.production(declarator, [pointers, qualified_data_declarator]);
    let qualified_data_rules = [id, type_id, qualified_type, template_declarator]
        .map(|prefix| g.production_id(qualified_data_declarator, [prefix, scope, id]));
    g.production(parenthesized_declarator, [lp, declarator, rp]);
    let pointer_star_rule = g.production_id(pointers, [star]);
    let pointer_amp_rule = g.production_id(pointers, [amp]);
    g.production(pointers, [pointers, pointer_qualifier]);
    g.production(pointer_qualifier, [k_const]);
    g.production(pointer_qualifier, [k_restrict]);
    g.production(pointer_qualifier, [k_ms_ptr]);
    let recursive_pointer_star_rule = g.production_id(pointers, [pointers, star]);
    let recursive_pointer_amp_rule = g.production_id(pointers, [pointers, amp]);
    g.production(pointers, [member_pointer]);
    g.production(pointers, [pointers, member_pointer]);
    let member_pointer_rules = [id, type_id, qualified_type]
        .map(|name| g.production_id(member_pointer, [name, scope, star]));
    let empty_parameters_rule = g.production_id(parameters, [lp, rp]);
    g.allow_conflict(rvalue_declarator_rule, empty_parameters_rule, lp);
    let parameters_rule = g.production_id(parameters, [lp, params, rp]);
    g.production(variadic_parameter, [ellipsis]);
    g.production(parameters, [lp, variadic_parameter, rp]);
    g.production(parameters, [lp, params, comma, variadic_parameter, rp]);
    g.production(params, [formal_parameter]);
    g.production(params, [params, comma, formal_parameter]);
    g.production(formal_parameter, [parameter]);
    g.production(formal_parameter, [parameter, default_argument]);
    g.production(default_argument, [eq, initializer_clause]);
    g.production(parameter, [type_spec, declarator]);
    g.production(parameter, [type_spec, declarator, declaration_modifier]);
    g.production(parameter, [attribute, parameter]);
    g.production(abstract_function_pointer, [lp, pointers, rp, parameters]);
    g.production(
        abstract_function_pointer,
        [lp, pointers, rp, parameters, function_qualifiers],
    );
    for parameter_type in [type_spec, unresolved_parameter_type] {
        g.production(parameter, [parameter_type, abstract_function_pointer]);
        g.production(
            parameter,
            [parameter_type, pointers, abstract_function_pointer],
        );
        g.production(
            parameter,
            [
                parameter_type,
                pointers,
                parenthesized_declarator,
                parameters,
            ],
        );
        // ISO C++11 §3.3.1 parameter name shadowing a bound type (`void f(T *T);`).
        g.production(parameter, [parameter_type, pointers, shadowing_declarator]);
        g.production(
            parameter,
            [parameter_type, lp, pointers, rp, lbracket, rbracket],
        );
        g.production(
            parameter,
            [
                parameter_type,
                lp,
                pointers,
                rp,
                lbracket,
                conditional,
                rbracket,
            ],
        );
        g.production(parameter, [parameter_type, variadic_declarator]);
        g.production(parameter, [parameter_type, ellipsis]);
        g.production(parameter, [parameter_type, pointers, lbracket, rbracket]);
        g.production(
            parameter,
            [parameter_type, pointers, lbracket, conditional, rbracket],
        );
    }
    g.production(variadic_declarator, [ellipsis, id]);
    g.production(variadic_declarator, [pointers, ellipsis, id]);
    g.production(variadic_declarator, [pointers, ellipsis]);
    g.production(variadic_declarator, [andand, ellipsis, id]);
    let unnamed_parameter_rule = g.production_id(parameter, [type_spec]);
    let unnamed_pointer_parameter_rule = g.production_id(parameter, [type_spec, pointers]);
    g.production(parameter, [unresolved_parameter_type, pointers]);
    g.production(parameter, [unresolved_parameter_type, andand]);
    g.production(parameter, [type_spec, andand]);
    g.production(parameter, [type_spec, pointers, andand]);
    g.production(parameter, [unresolved_parameter_type, pointers, andand]);
    let qualified_type_rule = g.production_id(qualified_type, [id, scope, id]);
    let nested_qualified_type_rule = g.production_id(qualified_type, [qualified_type, scope, id]);
    let bound_qualified_type_rule = g.production_id(qualified_type, [id, scope, type_id]);
    let nested_bound_qualified_type_rule =
        g.production_id(qualified_type, [qualified_type, scope, type_id]);
    let self_bound_type_spec_rule =
        g.production_id(unresolved_qualified_member_type, [type_id, scope, type_id]);
    for &rule in &class_tag_rules {
        g.allow_conflict(rule, qualified_type_rule, scope);
    }
    g.allow_conflict(enum_name_rules[0], qualified_type_rule, scope);
    g.allow_conflict(enum_name_rules[1], qualified_enum_name_rule, scope);
    g.allow_conflict(enum_name_rules[1], self_bound_type_spec_rule, scope);
    g.allow_conflict(bound_enum_tag_rule, self_bound_type_spec_rule, scope);
    for rule in bound_class_tag_rules {
        g.allow_conflict(rule, self_bound_type_spec_rule, scope);
    }
    g.allow_conflict(qualified_enum_type_rule, nested_qualified_type_rule, scope);
    g.production(parameter, [unresolved_parameter_type, declarator]);
    g.production(
        parameter,
        [unresolved_parameter_type, declarator, declaration_modifier],
    );
    g.production(parameter, [unresolved_template_member_type, declarator]);
    g.production(parameter, [unresolved_qualified_member_type, declarator]);
    g.production(parameter, [unresolved_qualified_member_type]);
    g.production(parameter, [unresolved_qualified_member_type, pointers]);
    g.production(parameter, [unresolved_qualified_member_type, andand]);
    g.production(parameter, [unresolved_parameter_type]);
    let unresolved_parameter_type_rule = g.production_id(unresolved_parameter_type, [id]);
    // ISO C++11 §7.1.7.1 east-const on unqualified parameter types (`A const&`).
    let unresolved_east_const_param_rule =
        g.production_id(unresolved_parameter_type, [id, k_const]);
    let empty_lambda_captures_rule = g.production_id(lambda_captures, []);
    g.production(lambda_captures, [lambda_capture_items]);
    for default in [eq, amp] {
        g.production(lambda_captures, [default]);
        g.production(lambda_captures, [default, comma, lambda_capture_items]);
    }
    g.production(lambda_capture_items, [lambda_capture]);
    g.production(
        lambda_capture_items,
        [lambda_capture_items, comma, lambda_capture],
    );
    g.production(lambda_capture, [id]);
    g.production(lambda_capture, [id, ellipsis]);
    g.production(lambda_capture, [id, eq, assign]);
    g.production(lambda_capture, [ellipsis, id, eq, assign]);
    g.production(lambda_capture, [amp, id]);
    g.production(lambda_capture, [amp, id, ellipsis]);
    g.production(lambda_capture, [amp, id, eq, assign]);
    g.production(lambda_capture, [amp, ellipsis, id, eq, assign]);
    g.production(lambda_capture, [k_this]);
    g.production(lambda_capture, [star, k_this]);
    let lambda_specs = g.nonterminal("lambda_specifiers", false);
    g.production(lambda_specs, [k_mutable]);
    g.production(lambda_specs, [noexcept_specifier]);
    g.production(lambda_specs, [k_mutable, noexcept_specifier]);
    g.production(lambda_specs, [trailing_return]);
    g.production(lambda_specs, [k_mutable, trailing_return]);
    g.production(lambda_specs, [noexcept_specifier, trailing_return]);
    g.production(
        lambda_specs,
        [k_mutable, noexcept_specifier, trailing_return],
    );
    g.production(lambda_specs, [k_constexpr]);
    g.production(lambda_specs, [k_constexpr, noexcept_specifier]);
    g.production(lambda_specs, [k_constexpr, trailing_return]);
    g.production(
        lambda_specs,
        [k_constexpr, noexcept_specifier, trailing_return],
    );
    g.production(lambda_specs, [k_consteval]);
    g.production(lambda_specs, [k_consteval, trailing_return]);
    g.production(lambda_specs, [requires_clause]);
    g.production(lambda_specs, [k_mutable, requires_clause]);
    g.production(lambda_specs, [noexcept_specifier, requires_clause]);
    g.production(
        lambda_specs,
        [k_mutable, noexcept_specifier, requires_clause],
    );
    g.production(optional_lambda_parameters, []);
    g.production(optional_lambda_parameters, [parameters]);
    let lambda_rules = [
        g.production_id(
            lambda,
            [
                lbracket,
                lambda_captures,
                rbracket,
                optional_lambda_parameters,
                body,
            ],
        ),
        g.production_id(
            lambda,
            [
                lbracket,
                lambda_captures,
                rbracket,
                optional_lambda_parameters,
                lambda_specs,
                body,
            ],
        ),
        g.production_id(
            lambda,
            [
                lbracket,
                lambda_captures,
                rbracket,
                lt,
                template_parameters,
                gt,
                optional_lambda_parameters,
                body,
            ],
        ),
        g.production_id(
            lambda,
            [
                lbracket,
                lambda_captures,
                rbracket,
                lt,
                template_parameters,
                gt,
                optional_lambda_parameters,
                lambda_specs,
                body,
            ],
        ),
    ];
    let template_declarator_rule =
        g.production_id(template_declarator, [id, lt, template_type_arguments, gt]);
    let bound_template_declarator_rule = g.production_id(
        template_declarator,
        [type_id, lt, template_type_arguments, gt],
    );
    let mut nonvirtual_prototype_rules = Vec::new();
    for name in [
        id,
        template_declarator,
        parenthesized_declarator,
        shadowing_declarator,
    ] {
        nonvirtual_prototype_rules.extend([
            g.production_id(prototype, [name, parameters]),
            g.production_id(prototype, [name, parameters, trailing_return]),
            g.production_id(prototype, [name, parameters, function_qualifiers]),
            g.production_id(
                prototype,
                [name, parameters, function_qualifiers, trailing_return],
            ),
        ]);
        g.production(prototype, [name, parameters, virtual_specifiers]);
        g.production(
            prototype,
            [name, parameters, function_qualifiers, virtual_specifiers],
        );
        g.production(
            prototype,
            [name, parameters, trailing_return, virtual_specifiers],
        );
        g.production(
            prototype,
            [
                name,
                parameters,
                function_qualifiers,
                trailing_return,
                virtual_specifiers,
            ],
        );
    }
    let prototype_scope_rule = g.production_id(prototype, [id, scope, prototype]);
    let bound_prototype_scope_rule = g.production_id(prototype, [type_id, scope, prototype]);
    g.production(prototype, [template_declarator, scope, prototype]);
    for name in [id, type_id, template_declarator] {
        g.production(operator_prototype, [name, scope, operator_prototype]);
    }
    let mut nonvirtual_operator_rules = vec![
        g.production_id(operator_prototype, [k_operator, operator_name, parameters]),
        g.production_id(
            operator_prototype,
            [k_operator, operator_name, parameters, trailing_return],
        ),
        g.production_id(
            operator_prototype,
            [k_operator, operator_name, parameters, function_qualifiers],
        ),
        g.production_id(
            operator_prototype,
            [
                k_operator,
                operator_name,
                parameters,
                function_qualifiers,
                trailing_return,
            ],
        ),
    ];
    g.production(literal_operator_id, [k_operator, user_defined_string]);
    g.production(literal_operator_id, [k_operator, string, id]);
    for tail in [
        vec![parameters],
        vec![parameters, trailing_return],
        vec![parameters, function_qualifiers],
        vec![parameters, function_qualifiers, trailing_return],
    ] {
        nonvirtual_operator_rules.push(g.production_id(
            operator_prototype,
            std::iter::once(literal_operator_id).chain(tail),
        ));
    }
    let throw_spec = g.nonterminal("throw_specifier", false);
    let throw_type_list = g.nonterminal("throw_type_list", false);
    g.production(throw_spec, [k_throw, lp, rp]);
    g.production(throw_spec, [k_throw, lp, throw_type_list, rp]);
    g.production(throw_type_list, [type_descriptor]);
    g.production(throw_type_list, [throw_type_list, comma, type_descriptor]);
    g.production(function_qualifiers, [k_const]);
    g.production(function_qualifiers, [noexcept_specifier]);
    g.production(function_qualifiers, [throw_spec]);
    g.production(function_qualifiers, [requires_clause]);
    g.production(function_qualifiers, [k_const, noexcept_specifier]);
    g.production(function_qualifiers, [k_const, throw_spec]);
    g.production(function_qualifiers, [k_const, requires_clause]);
    g.production(function_qualifiers, [gnu_attribute]);
    g.production(function_qualifiers, [function_qualifiers, gnu_attribute]);
    for asm_str in [string, concatenated_string] {
        g.production(function_qualifiers, [k_asm_ext, lp, asm_str, rp]);
        g.production(
            function_qualifiers,
            [function_qualifiers, k_asm_ext, lp, asm_str, rp],
        );
    }
    for reference in [amp, andand] {
        g.production(function_qualifiers, [reference]);
        g.production(function_qualifiers, [k_const, reference]);
        g.production(function_qualifiers, [reference, noexcept_specifier]);
        g.production(
            function_qualifiers,
            [k_const, reference, noexcept_specifier],
        );
    }
    g.production(function_qualifiers, [function_attribute_macro]);
    g.production(
        function_qualifiers,
        [function_qualifiers, function_attribute_macro],
    );
    // Raw names keep override and final on their explicit qualifier paths.
    let plain_function_attribute_rule = g.production_id(function_attribute_macro, [raw_id]);
    for lookahead in identifier_tokens
        .into_iter()
        .chain([type_id, scope, k_auto, k_decltype, k_const, lb, eq, colon])
    {
        g.allow_conflict(
            identifier_rules[0],
            plain_function_attribute_rule,
            lookahead,
        );
    }
    let empty_function_attribute_rule = g.production_id(function_attribute_macro, [raw_id, lp, rp]);
    g.allow_conflict(identifier_rules[0], empty_function_attribute_rule, lp);
    g.allow_conflict(
        plain_function_attribute_rule,
        empty_function_attribute_rule,
        lp,
    );
    let argument_function_attribute_rules = [args, structured_macro_args]
        .map(|arguments| g.production_id(function_attribute_macro, [raw_id, lp, arguments, rp]));
    let override_final_rule = g.production_id(virtual_specifiers, [k_override, k_final]);
    let final_override_rule = g.production_id(virtual_specifiers, [k_final, k_override]);
    let override_attr_rule = g.production_id(virtual_specifiers, [k_override, attr_seq]);
    let final_attr_rule = g.production_id(virtual_specifiers, [k_final, attr_seq]);
    let override_final_attr_rule =
        g.production_id(virtual_specifiers, [k_override, k_final, attr_seq]);
    let final_override_attr_rule =
        g.production_id(virtual_specifiers, [k_final, k_override, attr_seq]);
    // Keep existing qualifier paths ahead of unresolved macro bodies.
    for reduction in nonvirtual_prototype_rules
        .iter()
        .chain(&nonvirtual_operator_rules)
        .chain(&nonvirtual_conversion_rules)
        .copied()
    {
        for shift in [
            plain_function_attribute_rule,
            empty_function_attribute_rule,
            argument_function_attribute_rules[0],
            argument_function_attribute_rules[1],
        ] {
            g.commit_shift(reduction, shift, raw_id);
        }
    }
    for reduction in nonvirtual_prototype_rules
        .iter()
        .chain(&nonvirtual_conversion_rules)
        .copied()
    {
        for (lookahead, shifts) in [
            (
                k_override,
                [
                    override_specifier_rule,
                    override_final_rule,
                    override_attr_rule,
                    override_final_attr_rule,
                ],
            ),
            (
                k_final,
                [
                    final_specifier_rule,
                    final_override_rule,
                    final_attr_rule,
                    final_override_attr_rule,
                ],
            ),
        ] {
            for shift in shifts {
                g.commit_shift(reduction, shift, lookahead);
            }
        }
    }
    g.commit_shift(override_specifier_rule, override_final_rule, k_final);
    g.commit_shift(override_specifier_rule, override_final_attr_rule, k_final);
    g.commit_shift(final_specifier_rule, final_override_rule, k_override);
    g.commit_shift(final_specifier_rule, final_override_attr_rule, k_override);
    for reduction in [
        override_specifier_rule,
        final_specifier_rule,
        override_final_rule,
        final_override_rule,
        override_attr_rule,
        final_attr_rule,
        override_final_attr_rule,
        final_override_attr_rule,
    ] {
        for attr_rule in cpp_attr_rules {
            g.commit_shift(reduction, attr_rule, lbracket);
        }
    }
    g.allow_conflict(identifier_rules[3], final_specifier_rule, lb);
    g.allow_conflict(identifier_rules[4], override_specifier_rule, lb);
    let noexcept_rule = g.production_id(noexcept_specifier, [k_noexcept]);
    let noexcept_expression_rule = g.production_id(noexcept_specifier, [k_noexcept, lp, expr, rp]);
    g.production(trailing_return, [arrow, type_descriptor]);
    let deleted_function_rule = g.production_id(special_function_body, [eq, k_delete, semi]);
    let defaulted_function_rule = g.production_id(special_function_body, [eq, k_default, semi]);
    g.production(special_function_body, [eq, number, semi]);
    g.production(special_function_body, [macro_definition]);
    for function_body in [body, try_stmt, special_function_body] {
        g.production(function, [type_spec, prototype, function_body]);
        g.production(
            function,
            [type_spec, declaration_modifier, prototype, function_body],
        );
        g.production(function, [unresolved_return_type, prototype, function_body]);
        g.production(function, [type_spec, pointers, prototype, function_body]);
        g.production(
            function,
            [
                type_spec,
                pointers,
                declaration_modifier,
                prototype,
                function_body,
            ],
        );
        g.production(function, [type_spec, andand, prototype, function_body]);
        g.production(
            operator_function,
            [type_spec, operator_prototype, function_body],
        );
        g.production(
            operator_function,
            [type_spec, pointers, operator_prototype, function_body],
        );
        g.production(
            operator_function,
            [type_spec, andand, operator_prototype, function_body],
        );
        g.production(
            operator_function,
            [unresolved_return_type, operator_prototype, function_body],
        );
        g.production(
            function,
            [unresolved_qualified_member_type, prototype, function_body],
        );
        g.production(
            operator_function,
            [
                unresolved_qualified_member_type,
                operator_prototype,
                function_body,
            ],
        );
    }
    g.production(function, [attribute, function]);
    g.production(function, [attribute, declaration_modifier, function]);
    g.production(function, [k_inline, function]);
    g.production(function, [k_inline, declaration_modifier, function]);
    g.production(function, [k_static, function]);
    g.production(function, [k_virtual, function]);
    g.production(function, [k_constexpr, function]);
    g.production(function, [k_constexpr, declaration_modifier, function]);
    g.production(function, [k_consteval, function]);
    g.production(function, [k_friend, function]);
    g.production(operator_function, [k_friend, operator_function]);
    g.production(operator_function, [k_inline, operator_function]);
    g.production(operator_function, [k_constexpr, operator_function]);
    // ISO preprocessor conditional selecting between two function/operator signatures before a shared body.
    for (dir, cond) in [(pp_if, expr), (pp_ifdef, pp_id), (pp_ifndef, pp_id)] {
        let rule = g.production_id(
            operator_function,
            [
                dir,
                cond,
                directive_newline,
                k_inline,
                type_spec,
                operator_prototype,
                pp_else,
                directive_newline,
                k_inline,
                type_spec,
                operator_prototype,
                pp_endif,
                directive_newline,
                body,
            ],
        );
        for (tok, pc_rule) in preproc_conditional_rules {
            if tok == dir {
                g.allow_conflict(pc_rule, rule, directive_newline);
            }
        }
    }
    let pp_fn_branch_head = g.nonterminal("preprocessor_function_branch_head", false);
    g.production(pp_fn_branch_head, [type_spec, prototype]);
    g.production(pp_fn_branch_head, [k_inline, type_spec, prototype]);
    g.production(pp_fn_branch_head, [k_extern, string, type_spec, prototype]);
    g.production(
        pp_fn_branch_head,
        [k_extern, string, type_spec, declaration_modifier, prototype],
    );
    for (dir, cond) in [(pp_if, expr), (pp_ifdef, pp_id), (pp_ifndef, pp_id)] {
        let rule = g.production_id(
            function,
            [
                dir,
                cond,
                directive_newline,
                pp_fn_branch_head,
                lb,
                pp_else,
                directive_newline,
                pp_fn_branch_head,
                lb,
                pp_endif,
                directive_newline,
                statements,
                rb,
            ],
        );
        for (tok, pc_rule) in preproc_conditional_rules {
            if tok == dir {
                g.allow_conflict(pc_rule, rule, directive_newline);
            }
        }
    }
    for name in [id, type_id] {
        g.production(constructor_declaration, [name, parameters, semi]);
        g.production(
            constructor_declaration,
            [name, parameters, noexcept_specifier, semi],
        );
        // Trailing attribute macro / GNU attribute on constructor declaration (`Foo(Foo&&) NOEXCEPT;`).
        g.production(
            constructor_declaration,
            [name, parameters, function_attribute_macro, semi],
        );
        g.production(
            constructor_declaration,
            [name, parameters, gnu_attribute, semi],
        );
        g.production(destructor_declaration, [tilde, name, parameters, semi]);
        g.production(
            destructor_declaration,
            [tilde, name, parameters, noexcept_specifier, semi],
        );
        g.production(
            destructor_declaration,
            [tilde, name, parameters, virtual_specifiers, semi],
        );
        g.production(
            destructor_declaration,
            [
                tilde,
                name,
                parameters,
                noexcept_specifier,
                virtual_specifiers,
                semi,
            ],
        );
        g.production(constructor, [name, parameters, special_function_body]);
        g.production(
            constructor,
            [name, parameters, noexcept_specifier, special_function_body],
        );
        g.production(
            constructor,
            [
                name,
                parameters,
                function_attribute_macro,
                special_function_body,
            ],
        );
        g.production(destructor, [tilde, name, parameters, special_function_body]);
        g.production(
            destructor,
            [
                tilde,
                name,
                parameters,
                virtual_specifiers,
                special_function_body,
            ],
        );
        g.production(
            destructor,
            [
                tilde,
                name,
                parameters,
                noexcept_specifier,
                virtual_specifiers,
                special_function_body,
            ],
        );
        g.production(
            destructor,
            [
                tilde,
                name,
                parameters,
                noexcept_specifier,
                special_function_body,
            ],
        );
        g.production(
            destructor,
            [
                tilde,
                name,
                parameters,
                function_attribute_macro,
                special_function_body,
            ],
        );
        g.production(constructor, [name, parameters, body]);
        g.production(
            constructor,
            [name, parameters, constructor_initializers, body],
        );
        g.production(
            constructor,
            [
                name,
                parameters,
                k_try,
                constructor_initializers,
                body,
                catch_handlers,
            ],
        );
        g.production(constructor, [name, parameters, try_stmt]);
        g.production(constructor, [name, parameters, noexcept_specifier, body]);
        g.production(
            constructor,
            [
                name,
                parameters,
                noexcept_specifier,
                constructor_initializers,
                body,
            ],
        );
        g.production(
            constructor,
            [
                name,
                parameters,
                function_attribute_macro,
                constructor_initializers,
                body,
            ],
        );
        g.production(
            constructor,
            [name, parameters, function_attribute_macro, body],
        );
        g.production(destructor, [tilde, name, parameters, body]);
        g.production(
            destructor,
            [tilde, name, parameters, noexcept_specifier, body],
        );
        g.production(
            destructor,
            [tilde, name, parameters, virtual_specifiers, body],
        );
        g.production(
            destructor,
            [
                tilde,
                name,
                parameters,
                noexcept_specifier,
                virtual_specifiers,
                body,
            ],
        );
    }
    let qualified_special_function_rules =
        [id, type_id, qualified_type, template_type].map(|prefix| {
            [
                g.production_id(qualified_constructor, [prefix, scope, constructor]),
                g.production_id(qualified_destructor, [prefix, scope, destructor]),
            ]
        });
    g.production(constructor, [attribute, constructor]);
    g.production(
        constructor_declaration,
        [attribute, constructor_declaration],
    );
    g.production(constructor, [k_explicit, constructor]);
    g.production(constructor, [k_explicit, lp, expr, rp, constructor]);
    g.production(constructor, [k_explicit, declaration_modifier, constructor]);
    g.production(constructor, [k_constexpr, constructor]);
    g.production(
        constructor,
        [k_constexpr, declaration_modifier, constructor],
    );
    g.production(constructor, [k_inline, constructor]);
    g.production(constructor, [k_inline, declaration_modifier, constructor]);
    g.production(constructor_declaration, [k_inline, constructor_declaration]);
    g.production(destructor, [k_virtual, destructor]);
    g.production(destructor_declaration, [k_virtual, destructor_declaration]);
    g.production(
        constructor_declaration,
        [k_explicit, constructor_declaration],
    );
    g.production(
        constructor_declaration,
        [k_explicit, lp, expr, rp, constructor_declaration],
    );
    g.production(
        constructor_declaration,
        [k_constexpr, constructor_declaration],
    );
    g.production(constructor_initializers, [colon, member_initializer]);
    g.production(constructor_initializers, [colon, constructor_initializer]);
    g.production(
        constructor_initializers,
        [constructor_initializers, comma, member_initializer],
    );
    g.production(
        constructor_initializers,
        [constructor_initializers, comma, constructor_initializer],
    );
    g.production(
        constructor_initializers,
        [constructor_initializers, preproc_line],
    );
    g.production(constructor_initializer, [preproc_line, member_initializer]);
    g.production(
        constructor_initializer,
        [preproc_line, constructor_initializer],
    );
    g.production(member_initializer, [macro_call, member_initializer]);
    g.production(member_initializer, [id, parenthesized_initializer]);
    g.production(member_initializer, [type_id, parenthesized_initializer]);
    g.production(
        member_initializer,
        [template_type, parenthesized_initializer],
    );
    g.production(
        member_initializer,
        [qualified_type, parenthesized_initializer],
    );
    for name in [id, type_id, template_type, qualified_type] {
        g.production(member_initializer, [name, lp, rp]);
        g.production(member_initializer, [name, initializer]);
        g.production(
            member_initializer,
            [name, parenthesized_initializer, ellipsis],
        );
        g.production(member_initializer, [name, initializer, ellipsis]);
    }
    g.production(member_initializer, [dep_template_chain, scope, id, lp, rp]);
    g.production(
        member_initializer,
        [dep_template_chain, scope, id, parenthesized_initializer],
    );
    g.production(
        member_initializer,
        [dep_template_chain, scope, id, initializer],
    );
    for op in [
        plus, minus, star, slash, percent, eq, eqeq, neq, lt, gt, lte, gte, spaceship, shl, shr,
        amp, pipe, caret, bang, tilde, inc, dec, plus_eq, minus_eq, mul_eq, div_eq, andand, oror,
        arrow, arrow_star, comma, k_co_await, k_and, k_or, k_not, k_not_eq, k_and_eq, k_or_eq,
        k_xor, k_xor_eq, k_bitand, k_bitor, k_compl,
    ]
    .into_iter()
    .chain(replacement_operators[..6].iter().copied())
    {
        let rule = g.production_id(operator_name, [op]);
        if op == comma {
            g.allow_conflict(operator_macro_argument_rule.unwrap(), rule, comma);
        }
    }
    g.production(operator_name, [lp, rp]);
    g.production(operator_name, [lbracket, rbracket]);
    for keyword in [k_new, k_delete] {
        let scalar_rule = g.production_id(operator_name, [keyword]);
        let array_rule = g.production_id(operator_name, [keyword, lbracket, rbracket]);
        g.allow_conflict(scalar_rule, array_rule, lbracket);
    }
    let switch_statements = g.nonterminal("switch_statement_list", false);
    let switch_statement_seq = g.nonterminal("switch_statement_sequence", false);
    let switch_stmt_item = g.nonterminal("switch_statement_item", false);
    let empty_switch_statements_rule = g.production_id(switch_statements, []);
    let seq_switch_statements_rule = g.production_id(switch_statements, [switch_statement_seq]);
    g.production(switch_statement_seq, [switch_stmt_item]);
    g.production(
        switch_statement_seq,
        [switch_statement_seq, switch_stmt_item],
    );
    let case_stmt = g.nonterminal("case_labeled_statement", false);
    g.production(case_stmt, [k_case, expr, colon, statement]);
    g.production(case_stmt, [k_default, colon, statement]);
    let body_rule = g.production_id(body, [lb, statements, rb]);
    let empty_statements_rule = g.production_id(statements, []);
    g.production(statements, [statement_sequence]);
    g.production(statement_sequence, [statement]);
    g.production(statement_sequence, [statement_sequence, statement]);
    g.production(statement_sequence, [case_stmt]);
    g.production(statement_sequence, [statement_sequence, case_stmt]);
    g.production(statement, [matched_statement]);
    g.production(statement, [unmatched_statement]);
    g.production(switch_stmt_item, [matched_statement]);
    g.production(switch_stmt_item, [unmatched_statement]);
    g.production(matched_statement, [non_control_statement]);
    g.production(matched_statement, [if_stmt]);
    g.production(matched_statement, [while_stmt]);
    g.production(matched_statement, [for_stmt]);
    g.production(matched_statement, [switch_stmt]);
    g.production(unmatched_statement, [unmatched_if]);
    g.production(unmatched_statement, [unmatched_while]);
    g.production(unmatched_statement, [unmatched_for]);
    g.production(matched_statement, [labeled_statement]);
    g.production(unmatched_statement, [unmatched_labeled_statement]);
    for name in [id, type_id] {
        g.production(labeled_statement, [name, colon, matched_statement]);
        g.production(
            unmatched_labeled_statement,
            [name, colon, unmatched_statement],
        );
        g.production(goto_stmt, [k_goto, name, semi]);
    }
    for target in [
        if_stmt,
        while_stmt,
        for_stmt,
        switch_stmt,
        return_stmt,
        goto_stmt,
        expr_stmt,
        do_stmt,
        labeled_statement,
        body,
    ] {
        g.production(matched_statement, [attribute, target]);
    }
    for target in [
        unmatched_if,
        unmatched_while,
        unmatched_for,
        unmatched_labeled_statement,
    ] {
        g.production(unmatched_statement, [attribute, target]);
    }
    let body_statement_rule = g.production_id(non_control_statement, [body]);
    for rule in &catch_macro_tail_rules {
        g.allow_conflict(*rule, body_rule, lb);
        g.allow_conflict(*rule, body_statement_rule, lb);
    }
    g.production(non_control_statement, [macro_statement]);
    g.production(non_control_statement, [class]);
    g.production(non_control_statement, [declaration]);
    g.production(non_control_statement, [macro_declaration]);
    let statement_macro_prefix_rule = g.production_id(statement_macro_prefix, [id, lp, id, id, rp]);
    let string_statement_macro_prefix_rule =
        g.production_id(statement_macro_prefix, [id, lp, id, id, string, rp]);
    g.allow_conflict(unresolved_return_rule, statement_macro_prefix_rule, lp);
    g.allow_conflict(
        word_macro_arguments_rule,
        string_statement_macro_prefix_rule,
        rp,
    );
    // Word-only macro prefixes require a declaration, not a following body.
    for target in [declaration, macro_declaration] {
        g.production(macro_declaration, [statement_macro_prefix, target]);
    }
    g.production(
        macro_declaration,
        [k_const, declaration_modifier, primitive, declarators, semi],
    );
    for specifier in [primitive, k_auto, id, type_id] {
        g.production(
            macro_declaration,
            [declaration_modifier, specifier, declarators, semi],
        );
    }
    for specifier in [primitive, k_auto] {
        g.production(
            macro_declaration,
            [declaration_modifier, k_const, specifier, declarators, semi],
        );
    }
    g.production(non_control_statement, [unresolved_direct_declaration]);
    g.production(non_control_statement, [bound_member_declaration]);
    g.production(non_control_statement, [unresolved_pointer_declaration]);
    g.production(non_control_statement, [alias]);
    g.production(non_control_statement, [type_definition]);
    g.production(non_control_statement, [using_decl]);
    g.production(non_control_statement, [static_assert]);
    g.production(non_control_statement, [expr_stmt]);
    g.production(non_control_statement, [return_stmt]);
    g.production(non_control_statement, [goto_stmt]);
    g.production(non_control_statement, [co_return_stmt]);
    g.production(non_control_statement, [do_stmt]);
    g.production(non_control_statement, [throw_stmt]);
    g.production(non_control_statement, [try_stmt]);
    g.production(non_control_statement, [preproc_line]);
    g.production(non_control_statement, [k_break, semi]);
    g.production(non_control_statement, [k_continue, semi]);
    g.production(expr_stmt, [expr, semi]);
    g.production(expr_stmt, [macro_string, semi]);
    g.production(expr_stmt, [semi]);
    let paren_expr = g.nonterminal("parenthesized_expression", false);
    g.production(paren_expr, [lp, expr, rp]);
    let asm_operand = g.nonterminal("gnu_asm_operand", false);
    let asm_operands = g.nonterminal("gnu_asm_operands", false);
    let asm_opt_operands = g.nonterminal("gnu_asm_opt_operands", false);
    let asm_clobbers = g.nonterminal("gnu_asm_clobbers", false);
    let asm_str_lit = g.nonterminal("gnu_asm_string", false);
    g.production(asm_str_lit, [string]);
    g.production(asm_str_lit, [concatenated_string]);
    g.production(asm_operand, [asm_str_lit, lp, expr, rp]);
    g.production(asm_operand, [asm_str_lit, lp, paren_expr, id, rp]);
    g.production(
        asm_operand,
        [lbracket, id, rbracket, asm_str_lit, lp, expr, rp],
    );
    g.production(
        asm_operand,
        [lbracket, id, rbracket, asm_str_lit, lp, paren_expr, id, rp],
    );
    g.production(asm_operands, [asm_operand]);
    g.production(asm_operands, [asm_operands, comma, asm_operand]);
    g.production(asm_opt_operands, []);
    g.production(asm_opt_operands, [asm_operands]);
    g.production(asm_clobbers, [asm_str_lit]);
    g.production(asm_clobbers, [asm_clobbers, comma, asm_str_lit]);
    for asm_head in [vec![id, id], vec![k_asm_ext], vec![k_asm_ext, id]] {
        let mut s1 = asm_head.clone();
        s1.extend([lp, asm_str_lit, colon, asm_opt_operands, rp, semi]);
        g.production(asm_stmt, s1);
        let mut s2 = asm_head.clone();
        s2.extend([
            lp,
            asm_str_lit,
            colon,
            asm_opt_operands,
            colon,
            asm_opt_operands,
            rp,
            semi,
        ]);
        g.production(asm_stmt, s2);
        let mut s3 = asm_head;
        s3.extend([
            lp,
            asm_str_lit,
            colon,
            asm_opt_operands,
            colon,
            asm_opt_operands,
            colon,
            asm_clobbers,
            rp,
            semi,
        ]);
        g.production(asm_stmt, s3);
    }
    g.production(non_control_statement, [asm_stmt]);
    g.production(return_stmt, [k_return, semi]);
    g.production(return_stmt, [k_return, expr, semi]);
    g.production(return_stmt, [k_return, initializer, semi]);
    g.production(co_return_stmt, [k_co_return, semi]);
    g.production(co_return_stmt, [k_co_return, expr, semi]);
    g.production(co_return_stmt, [k_co_return, initializer, semi]);
    g.production(coroutine_stmt, [co_await_expr, semi]);
    g.production(coroutine_stmt, [co_yield_expr, semi]);
    g.production(do_stmt, [k_do, statement, k_while, lp, expr, rp, semi]);
    g.production(throw_stmt, [k_throw, expr, semi]);
    g.production(throw_stmt, [k_throw, semi]);
    g.production(try_stmt, [k_try, body, catch_handlers]);
    g.production(catch_handlers, [catch_clause]);
    g.production(catch_handlers, [catch_handlers, catch_clause]);
    g.production(catch_clause, [k_catch, lp, ellipsis, rp, body]);
    g.production(catch_clause, [k_catch, lp, parameter, rp, body]);
    g.production(condition, [expr]);
    g.production(condition, [condition_declaration]);
    g.production(
        condition_declaration,
        [type_spec, declarator, eq, initializer_clause],
    );
    g.production(condition_declaration, [type_spec, declarator, initializer]);
    g.production(
        condition_declaration,
        [id, pointers, id, eq, initializer_clause],
    );
    g.production(condition_declaration, [id, id, eq, initializer_clause]);
    g.production(condition_declaration, [id, pointers, id, initializer]);
    g.production(condition_declaration, [id, id, initializer]);
    g.production(if_prefix, [k_if]);
    g.production(if_prefix, [k_if, k_constexpr]);
    g.production(if_prefix, [k_if, conditional_modifier]);
    g.production(conditional_modifier, [id]);
    // Keep this prefix limited to the original closing-directive form.
    let preprocessor_else_directive_rule =
        g.production_id(preprocessor_else_directive, [pp_endif, directive_newline]);
    g.allow_conflict(
        body_statement_rule,
        preprocessor_else_directive_rule,
        pp_endif,
    );
    g.production(preprocessor_else, [preprocessor_else_directive, k_else]);
    g.production(
        preprocessor_else,
        [preprocessor_else_directive, preprocessor_else],
    );
    g.production(
        if_stmt,
        [
            if_prefix,
            lp,
            for_initializer,
            condition,
            rp,
            matched_statement,
            k_else,
            matched_statement,
        ],
    );
    // ISO preprocessor conditional guarding an `if (...)` header before a shared block/statement.
    for (dir, cond) in [(pp_if, expr), (pp_ifdef, pp_id), (pp_ifndef, pp_id)] {
        let rule = g.production_id(
            if_stmt,
            [
                dir,
                cond,
                directive_newline,
                if_prefix,
                lp,
                for_initializer,
                condition,
                rp,
                pp_endif,
                directive_newline,
                matched_statement,
            ],
        );
        for (tok, pc_rule) in preproc_conditional_rules {
            if tok == dir {
                g.allow_conflict(pc_rule, rule, directive_newline);
            }
        }
    }
    g.production(
        unmatched_if,
        [if_prefix, lp, for_initializer, condition, rp, statement],
    );
    g.production(
        unmatched_if,
        [
            if_prefix,
            lp,
            for_initializer,
            condition,
            rp,
            matched_statement,
            k_else,
            unmatched_statement,
        ],
    );
    g.production(
        if_stmt,
        [
            if_prefix,
            lp,
            condition,
            rp,
            matched_statement,
            k_else,
            matched_statement,
        ],
    );
    g.production(unmatched_if, [if_prefix, lp, condition, rp, statement]);
    g.production(
        if_stmt,
        [if_prefix, lp, condition, rp, body, preprocessor_else, body],
    );
    g.production(
        unmatched_if,
        [
            if_prefix,
            lp,
            condition,
            rp,
            matched_statement,
            k_else,
            unmatched_statement,
        ],
    );
    g.production(while_stmt, [k_while, lp, condition, rp, matched_statement]);
    g.production(
        unmatched_while,
        [k_while, lp, condition, rp, unmatched_statement],
    );
    g.production(
        for_stmt,
        [
            k_for,
            lp,
            for_initializer,
            opt_expr,
            semi,
            opt_expr,
            rp,
            matched_statement,
        ],
    );
    g.production(for_initializer, [declaration]);
    g.production(for_initializer, [alias]);
    g.production(for_initializer, [bound_member_declaration]);
    g.production(for_initializer, [unresolved_pointer_declaration]);
    g.production(for_initializer, [opt_expr, semi]);
    g.production(
        unmatched_for,
        [
            k_for,
            lp,
            for_initializer,
            opt_expr,
            semi,
            opt_expr,
            rp,
            unmatched_statement,
        ],
    );
    for binding in [declarator, structured_binding] {
        g.production(range_declaration, [type_spec, binding]);
    }
    g.production(range_declaration, [id, id]);
    g.production(range_declaration, [id, pointers, id]);
    g.production(range_declaration, [id, k_const, id]);
    g.production(range_declaration, [id, k_const, pointers, id]);
    g.production(range_declaration, [id, k_const, andand, id]);
    let range_rvalue_rule = g.production_id(range_declaration, [id, andand, id]);
    for range_expr in [expr, initializer] {
        g.production(
            for_stmt,
            [
                k_for,
                lp,
                range_declaration,
                colon,
                range_expr,
                rp,
                matched_statement,
            ],
        );
        g.production(
            unmatched_for,
            [
                k_for,
                lp,
                range_declaration,
                colon,
                range_expr,
                rp,
                unmatched_statement,
            ],
        );
        g.production(
            for_stmt,
            [
                k_for,
                lp,
                for_initializer,
                range_declaration,
                colon,
                range_expr,
                rp,
                matched_statement,
            ],
        );
        g.production(
            unmatched_for,
            [
                k_for,
                lp,
                for_initializer,
                range_declaration,
                colon,
                range_expr,
                rp,
                unmatched_statement,
            ],
        );
    }
    g.production(
        switch_stmt,
        [k_switch, lp, condition, rp, lb, switch_sections, rb],
    );
    g.production(
        switch_stmt,
        [
            k_switch,
            lp,
            condition,
            rp,
            lb,
            switch_statement_seq,
            switch_sections,
            rb,
        ],
    );
    let empty_switch_sections_rule = g.production_id(switch_sections, []);
    g.production(switch_sections, [switch_sections, switch_section]);
    g.production(switch_section, [k_case, expr, colon, switch_statements]);
    let attr_case_rule = g.production_id(
        switch_section,
        [
            lbracket,
            lbracket,
            args,
            rbracket,
            rbracket,
            k_case,
            expr,
            colon,
            switch_statements,
        ],
    );
    g.production(switch_section, [k_default, colon, switch_statements]);
    let attr_default_rule = g.production_id(
        switch_section,
        [
            lbracket,
            lbracket,
            args,
            rbracket,
            rbracket,
            k_default,
            colon,
            switch_statements,
        ],
    );
    for switch_red in [
        empty_switch_sections_rule,
        empty_switch_statements_rule,
        seq_switch_statements_rule,
    ] {
        for shift in cpp_attr_rules
            .into_iter()
            .chain(lambda_rules)
            .chain([attr_case_rule, attr_default_rule])
        {
            g.allow_conflict(switch_red, shift, lbracket);
        }
    }
    for attr_rule in [attr_case_rule, attr_default_rule] {
        g.allow_conflict(cpp_attr_rules[0], attr_rule, rbracket);
        g.allow_conflict(cpp_attr_rules[0], attr_rule, k_case);
        g.allow_conflict(cpp_attr_rules[0], attr_rule, k_default);
    }
    g.production(opt_expr, []);
    g.production(opt_expr, [expr]);

    g.production(expr, [comma_expr]);
    let comma_assignment_rule = g.production_id(comma_expr, [assign]);
    let recursive_comma_rule = g.production_id(comma_expr, [comma_expr, comma, assign]);
    g.production(assign, [conditional]);
    g.production(assign, [co_yield_expr]);
    g.production(assign, [throw_expr]);
    let throw_expression_rule = g.production_id(throw_expr, [k_throw, assign]);
    for lookahead in [semi, comma] {
        g.allow_conflict(throw_expression_rule, comma_assignment_rule, lookahead);
    }
    g.production(co_yield_expr, [k_co_yield, assign]);
    g.production(co_yield_expr, [k_co_yield, initializer]);
    for oper in [
        eq, plus_eq, minus_eq, mul_eq, div_eq, k_and_eq, k_or_eq, k_xor_eq,
    ]
    .into_iter()
    .chain(replacement_operators[..6].iter().copied())
    {
        g.production(assign, [unary, oper, initializer_clause]);
    }
    g.production(conditional, [logical_or]);
    g.production(
        conditional,
        [logical_or, question, expr, colon, conditional],
    );
    g.production(logical_or, [logical_and]);
    for oper in [oror, k_or] {
        g.production(logical_or, [logical_or, oper, logical_and]);
    }
    g.production(logical_and, [bitwise_or]);
    for oper in [andand, k_and] {
        g.production(logical_and, [logical_and, oper, bitwise_or]);
    }
    g.production(bitwise_or, [bitwise_xor]);
    for oper in [pipe, k_bitor] {
        g.production(bitwise_or, [bitwise_or, oper, bitwise_xor]);
    }
    g.production(bitwise_xor, [bitwise_and]);
    for oper in [caret, k_xor] {
        g.production(bitwise_xor, [bitwise_xor, oper, bitwise_and]);
    }
    g.production(bitwise_and, [equality]);
    for oper in [amp, k_bitand] {
        g.production(bitwise_and, [bitwise_and, oper, equality]);
    }
    g.production(equality, [relational]);
    for oper in [eqeq, neq, k_not_eq] {
        g.production(equality, [equality, oper, relational]);
    }
    g.production(relational, [comparison]);
    let relational_lt_rule = g.production_id(relational, [relational, lt, comparison]);
    for oper in [gt, lte, gte] {
        g.production(relational, [relational, oper, comparison]);
    }
    g.production(comparison, [shift]);
    g.production(comparison, [comparison, spaceship, shift]);
    g.production(shift, [additive]);
    for oper in [shl, shr] {
        g.production(shift, [shift, oper, additive]);
    }
    g.production(additive, [multiplicative]);
    for oper in [plus, minus] {
        g.production(additive, [additive, oper, multiplicative]);
    }
    let pointer_to_member_unary_rule = g.production_id(pointer_to_member, [unary]);
    for oper in [dot_star, arrow_star] {
        g.production(pointer_to_member, [pointer_to_member, oper, unary]);
    }
    g.production(multiplicative, [pointer_to_member]);
    for oper in [star, slash, percent] {
        g.production(multiplicative, [multiplicative, oper, pointer_to_member]);
    }
    // Template delimiters exclude unparenthesized greater-than and right-shift operators.
    let mut template_operand = additive;
    for (name, operators) in [
        ("template_shift_expression", vec![shl]),
        ("template_comparison_expression", vec![spaceship]),
        ("template_relational_expression", vec![lt, lte, gte]),
        ("template_equality_expression", vec![eqeq, neq, k_not_eq]),
        ("template_bitwise_and_expression", vec![amp, k_bitand]),
        ("template_bitwise_xor_expression", vec![caret, k_xor]),
        ("template_bitwise_or_expression", vec![pipe, k_bitor]),
        ("template_logical_and_expression", vec![andand, k_and]),
        ("template_logical_or_expression", vec![oror, k_or]),
    ] {
        let level = g.nonterminal(name, true);
        g.production(level, [template_operand]);
        for operator in operators {
            g.production(level, [level, operator, template_operand]);
        }
        template_operand = level;
    }
    g.production(template_value_expr, [template_operand]);
    g.production(
        template_value_expr,
        [
            template_operand,
            question,
            template_value_expr,
            colon,
            template_value_expr,
        ],
    );
    g.production(unary, [postfix]);
    g.production(unary, [co_await_expr]);
    g.production(co_await_expr, [k_co_await, unary]);
    g.production(unary, [reflection_expr]);
    for name in [id, type_id] {
        g.production(reflection_expr, [reflection_operator, name]);
    }
    g.production(unary, [c_style_cast]);
    let cast_pointers = g.nonterminal("cast_pointer_list", false);
    let mut compound_lit_rules = Vec::new();
    let mut const_cast_rules = Vec::new();
    let c_style_cast_rules = [primitive, type_id].map(|cast_type| {
        let rule = g.production_id(c_style_cast, [lp, cast_type, rp, unary]);
        g.production(c_style_cast, [lp, cast_type, pointers, rp, unary]);
        let r_const = g.production_id(c_style_cast, [lp, k_const, cast_type, rp, unary]);
        g.production(
            c_style_cast,
            [lp, k_const, cast_type, cast_pointers, rp, unary],
        );
        const_cast_rules.push(r_const);
        compound_lit_rules.push(g.production_id(construction, [lp, cast_type, rp, initializer]));
        rule
    });
    let cast_ptr_star = g.production_id(cast_pointers, [star]);
    let cast_ptr_amp = g.production_id(cast_pointers, [amp]);
    g.production(cast_pointers, [cast_pointers, star]);
    g.production(cast_pointers, [cast_pointers, amp]);
    g.production(cast_pointers, [cast_pointers, pointer_qualifier]);
    g.production(c_style_cast, [lp, k_const, id, cast_pointers, rp, unary]);
    let elaborated_cast_rule = g.production_id(c_style_cast, [lp, elaborated_type, rp, unary]);
    g.production(
        c_style_cast,
        [lp, elaborated_type, cast_pointers, rp, unary],
    );
    let const_elaborated_cast_rule =
        g.production_id(c_style_cast, [lp, k_const, elaborated_type, rp, unary]);
    g.production(
        c_style_cast,
        [lp, k_const, elaborated_type, cast_pointers, rp, unary],
    );
    let const_qualified_cast_rule =
        g.production_id(c_style_cast, [lp, k_const, qualified_type, rp, unary]);
    g.production(
        c_style_cast,
        [lp, k_const, qualified_type, cast_pointers, rp, unary],
    );
    let unresolved_const_cast_rule =
        g.production_id(c_style_cast, [lp, unresolved_type, rp, unary]);
    g.production(c_style_cast, [lp, id, cast_pointers, rp, unary]);
    g.production(c_style_cast, [lp, unresolved_cast_type, rp, unary]);
    let qualified_cast_type = g.nonterminal("qualified_cast_type", false);
    g.production(c_style_cast, [lp, qualified_cast_type, rp, unary]);
    g.production(
        c_style_cast,
        [lp, qualified_cast_type, cast_pointers, rp, unary],
    );
    let template_cast_rule = g.production_id(c_style_cast, [lp, template_type, rp, unary]);
    g.production(c_style_cast, [lp, template_type, cast_pointers, rp, unary]);
    let const_template_cast_rule =
        g.production_id(c_style_cast, [lp, k_const, template_type, rp, unary]);
    g.production(
        c_style_cast,
        [lp, k_const, template_type, cast_pointers, rp, unary],
    );
    let elaborated_compound_lit_rule =
        g.production_id(construction, [lp, elaborated_type, rp, initializer]);
    g.production(
        construction,
        [lp, primitive, k_const, lbracket, rbracket, rp, initializer],
    );
    g.production(construction, [lp, expr, rp, initializer]);
    g.production(unary, [sizeof_expr]);
    g.production(unary, [new_expr]);
    g.production(unary, [delete_expr]);
    g.production(new_prefix, [k_new]);
    g.production(new_prefix, [scope, k_new]);
    let new_type_rules = [type_spec, id].map(|base| {
        let plain = g.production_id(new_type, [base]);
        let pointer = g.production_id(new_type, [base, pointers]);
        g.production(new_type, [base, new_array]);
        g.production(new_type, [base, pointers, new_array]);
        [plain, pointer]
    });
    let new_array_rule = g.production_id(new_array, [lbracket, opt_expr, rbracket]);
    g.production(new_array, [new_array, lbracket, conditional, rbracket]);
    g.production(optional_new_initializer, []);
    g.production(optional_new_initializer, [new_initializer]);
    g.production(new_initializer, [lp, rp]);
    g.production(new_initializer, [parenthesized_initializer]);
    g.production(new_initializer, [initializer]);
    g.production(new_expr, [new_prefix, new_type, optional_new_initializer]);
    g.production(
        new_expr,
        [
            new_prefix,
            parenthesized_initializer,
            new_type,
            optional_new_initializer,
        ],
    );
    g.production(
        new_expr,
        [new_prefix, lp, new_type, rp, optional_new_initializer],
    );
    g.production(
        new_expr,
        [
            new_prefix,
            parenthesized_initializer,
            lp,
            new_type,
            rp,
            optional_new_initializer,
        ],
    );
    g.production(delete_expr, [k_delete, unary]);
    g.production(delete_expr, [scope, k_delete, unary]);
    let delete_array_rules = [
        g.production_id(delete_expr, [k_delete, lbracket, rbracket, unary]),
        g.production_id(delete_expr, [scope, k_delete, lbracket, rbracket, unary]),
    ];
    g.production(unary, [defined_expr]);
    g.production(defined_expr, [pp_defined, pp_id]);
    g.production(defined_expr, [pp_defined, lp, pp_id, rp]);
    g.production(sizeof_expr, [k_sizeof, lp, type_spec, rp]);
    g.production(sizeof_expr, [k_sizeof, lp, type_spec, pointers, rp]);
    for elem in [primitive, type_id] {
        g.production(sizeof_expr, [k_sizeof, lp, elem, typedef_array_dims, rp]);
        g.production(
            sizeof_expr,
            [k_sizeof, lp, k_const, elem, typedef_array_dims, rp],
        );
    }
    g.production(sizeof_expr, [k_sizeof, lp, type_spec, andand, rp]);
    g.production(sizeof_expr, [k_sizeof, lp, type_spec, lp, rp, rp]);
    g.production(sizeof_expr, [k_sizeof, lp, type_spec, pointers, lp, rp, rp]);
    g.production(
        sizeof_expr,
        [k_sizeof, lp, type_spec, pointers, lp, params, rp, rp],
    );
    g.production(
        sizeof_expr,
        [k_sizeof, lp, type_spec, abstract_function_pointer, rp],
    );
    g.production(
        sizeof_expr,
        [
            k_sizeof,
            lp,
            type_spec,
            pointers,
            abstract_function_pointer,
            rp,
        ],
    );
    g.production(
        sizeof_expr,
        [
            k_sizeof,
            lp,
            type_spec,
            andand,
            abstract_function_pointer,
            rp,
        ],
    );
    g.production(sizeof_expr, [k_sizeof, unary]);
    g.production(sizeof_expr, [k_alignof, lp, type_spec, rp]);
    g.production(sizeof_expr, [k_alignof, lp, type_spec, pointers, rp]);
    g.production(sizeof_expr, [k_alignof, lp, expr, rp]);
    g.production(sizeof_expr, [k_noexcept, lp, expr, rp]);
    for name in [id, type_id] {
        g.production(sizeof_expr, [k_sizeof, ellipsis, lp, name, rp]);
    }
    for oper in [
        plus,
        minus,
        bang,
        tilde,
        star,
        amp,
        inc,
        dec,
        k_not,
        k_compl,
        k_extension,
    ] {
        g.production(unary, [oper, unary]);
    }
    let postfix_primary_rule = g.production_id(postfix, [primary]);
    g.production(postfix, [call]);
    g.production(postfix, [construction]);
    g.production(postfix, [value_init]);
    g.production(postfix, [named_cast]);
    g.production(construction, [id, initializer]);
    g.production(construction, [type_spec, initializer]);
    let template_id_construction_rule = g.production_id(construction, [template_id, initializer]);
    g.production(construction, [type_id, parenthesized_initializer]);
    g.production(
        construction,
        [
            type_id,
            lt,
            template_type_arguments,
            gt,
            parenthesized_initializer,
        ],
    );
    g.production(construction, [type_id, lt, gt, parenthesized_initializer]);
    g.production(
        construction,
        [id, scope, type_id, parenthesized_initializer],
    );
    g.production(construction, [scope, type_id, parenthesized_initializer]);
    g.allow_conflict(
        bound_qualified_type_rule,
        parenthesized_initializer_rule,
        lp,
    );
    // ISO C++11 §8.3.5 / §8.3.3 abstract function-pointer and pointer-to-member-function type-ids
    // in named casts (`static_cast<void (*)(int)>(fn)`).
    for cast in [
        k_static_cast,
        k_dynamic_cast,
        k_const_cast,
        k_reinterpret_cast,
    ] {
        g.production(named_cast, [cast, lt, type_descriptor, gt, lp, expr, rp]);
        g.production(
            named_cast,
            [
                cast,
                lt,
                type_spec,
                abstract_function_pointer,
                gt,
                lp,
                expr,
                rp,
            ],
        );
        g.production(
            named_cast,
            [
                cast,
                lt,
                type_spec,
                pointers,
                abstract_function_pointer,
                gt,
                lp,
                expr,
                rp,
            ],
        );
    }
    let postfix_field_rule = g.production_id(postfix, [field]);
    g.production(postfix, [subscript]);
    g.production(postfix, [update]);
    for call_rule in [
        g.production_id(call, [postfix, lp, rp]),
        g.production_id(call, [postfix, lp, args, rp]),
        g.production_id(call, [postfix, lp, header_name, rp]),
        g.production_id(call, [postfix, lp, primitive, rp]),
        g.production_id(call, [postfix, lp, primitive, pointers, rp]),
    ] {
        g.allow_conflict(constraint_atom_rule, call_rule, lp);
    }
    g.production(template_type_argument, [type_spec]);
    let _tta_tn_tmpl_rules = [
        g.production_id(
            template_type_argument,
            [k_typename, template_type, scope, type_id],
        ),
        g.production_id(
            template_type_argument,
            [k_typename, template_type, scope, type_id, pointers],
        ),
    ];
    let _ = using_tn_tmpl_rule;
    g.production(template_type_argument, [type_spec, pointers]);
    g.production(template_type_argument, [type_spec, pointers, raw_id]);
    g.production(template_type_argument, [id, pointers, raw_id]);
    g.production(template_type_argument, [type_spec, andand]);
    g.production(template_type_argument, [type_spec, parameters]);
    g.production(template_type_argument, [type_spec, pointers, parameters]);
    g.production(template_type_argument, [type_spec, andand, parameters]);
    let id_fn_sig_arg_rules = [
        g.production_id(template_type_argument, [id, parameters]),
        g.production_id(template_type_argument, [id, pointers, parameters]),
        g.production_id(template_type_argument, [id, andand, parameters]),
    ];
    g.production(
        template_type_argument,
        [type_spec, lp, pointers, rp, parameters],
    );
    g.production(
        template_type_argument,
        [type_spec, lp, pointers, rp, parameters, k_const],
    );
    let id_fn_ptr_arg_rules = [
        g.production_id(template_type_argument, [id, lp, pointers, rp, parameters]),
        g.production_id(
            template_type_argument,
            [id, lp, pointers, rp, parameters, k_const],
        ),
    ];
    g.production(
        template_type_argument,
        [id, pointers, lp, pointers, rp, parameters],
    );
    g.production(template_type_argument, [type_spec, lp, pointers, rp]);
    g.production(
        template_type_argument,
        [type_spec, lp, pointers, rp, lbracket, conditional, rbracket],
    );
    g.production(template_type_argument, [id, pointers]);
    let unresolved_rvalue_argument_rule = g.production_id(template_type_argument, [id, andand]);
    // ISO C++11 §7.1.7.1 east-const unqualified types inside template argument lists
    // (`unique_ptr<Foo const>`, `MatchExpr<std::string, Matcher const&>`).
    let unresolved_east_const_arg_rule = g.production_id(template_type_argument, [id, k_const]);
    let unresolved_east_const_ptr_arg_rule =
        g.production_id(template_type_argument, [id, k_const, pointers]);
    let unresolved_east_const_rval_arg_rule =
        g.production_id(template_type_argument, [id, k_const, andand]);
    g.production(
        template_type_argument,
        [unresolved_type, lbracket, conditional, rbracket],
    );
    g.production(
        template_type_argument,
        [unresolved_type, lbracket, rbracket],
    );
    g.production(
        template_type_argument,
        [type_id, lbracket, conditional, rbracket],
    );
    g.production(template_type_argument, [type_id, lbracket, rbracket]);
    g.production(
        template_type_argument,
        [primitive, lbracket, conditional, rbracket],
    );
    g.production(template_type_argument, [primitive, lbracket, rbracket]);
    g.production(
        template_type_argument,
        [k_const, primitive, lbracket, conditional, rbracket],
    );
    g.production(
        template_type_argument,
        [k_const, primitive, lbracket, rbracket],
    );
    let id_array_arg_rules = [g.production_id(template_type_argument, [id, lbracket, rbracket])];
    g.production(value_template_argument, [template_value_expr]);
    g.production(template_pack_expansion, [type_spec, ellipsis]);
    g.production(template_pack_expansion, [template_value_expr, ellipsis]);
    for argument in [
        template_type_argument,
        value_template_argument,
        template_pack_expansion,
    ] {
        g.production(template_type_arguments, [argument]);
        g.production(
            template_type_arguments,
            [template_type_arguments, comma, argument],
        );
        g.production(
            template_type_arguments,
            [template_type_arguments, comma, pp_cond_lines, argument],
        );
    }
    let template_id_rule = g.production_id(template_id, [id, lt, template_type_arguments, gt]);
    let empty_template_id_rule = g.production_id(template_id, [id, lt, gt]);
    let operator_template_id_rule = g.production_id(
        template_id,
        [k_operator, operator_name, lt, template_type_arguments, gt],
    );
    let _ = operator_template_id_rule;
    let field_scope_rule = g.production_id(field, [postfix, scope, id]);
    let bound_field_scope_rule = g.production_id(field, [type_id, scope, id]);
    let bound_field_type_scope_rule = g.production_id(field, [type_id, scope, type_id]);
    let _ = bound_field_type_scope_rule;
    let bound_template_field_rules = [
        g.production_id(field, [type_id, lt, template_type_arguments, gt, scope, id]),
        g.production_id(field, [type_id, lt, gt, scope, id]),
    ];
    let global_field_rule = g.production_id(field, [scope, id]);
    let global_type_rule = g.production_id(qualified_type, [scope, id]);
    g.production(field, [scope, k_operator, operator_name]);
    g.production(field, [type_id, scope, k_operator, operator_name]);
    g.production(call, [k_operator, operator_name, lp, rp]);
    g.production(call, [k_operator, operator_name, lp, args, rp]);
    let qualified_template_rule =
        g.production_id(template_id, [field, lt, template_type_arguments, gt]);
    let empty_qualified_template_rule = g.production_id(template_id, [field, lt, gt]);
    let postfix_template_id_rule = g.production_id(postfix, [template_id]);
    g.production(pack_expansion, [assign, ellipsis]);
    for argument in [initializer_clause, pack_expansion] {
        g.production(args, [argument]);
        g.production(args, [args, comma, argument]);
        g.production(args, [args, comma, pp_cond_lines, argument]);
    }
    g.production(statement_argument, [body]);
    g.production(args, [statement_argument]);
    g.production(args, [args, comma, statement_argument]);
    g.production(field, [postfix, dot, id]);
    let arrow_id_rule = g.production_id(field, [postfix, arrow, id]);
    g.allow_conflict(constraint_atom_rule, arrow_id_rule, arrow);
    for access in [dot, arrow] {
        let r1 = g.production_id(field, [postfix, access, type_id]);
        let r2 = g.production_id(field, [postfix, access, k_template, id]);
        let r3 = g.production_id(field, [postfix, access, k_operator, operator_name]);
        let r4 = g.production_id(
            field,
            [postfix, access, k_template, k_operator, operator_name],
        );
        let r5 = g.production_id(field, [postfix, access, tilde, id]);
        let r6 = g.production_id(field, [postfix, access, tilde, type_id]);
        if access == arrow {
            for r in [r1, r2, r3, r4, r5, r6] {
                g.allow_conflict(constraint_atom_rule, r, arrow);
            }
        }
    }
    let decltype_field_rule = g.production_id(field, [decltype_specifier, scope, id]);
    g.allow_conflict(decltype_type_spec_rule, decltype_field_rule, scope);
    let field_type_scope_rule = g.production_id(field, [postfix, scope, type_id]);
    // ISO C++11 §14.2 qualified dependent template call (`Factory::template create<T>(...)`).
    g.production(call, [dep_template_chain, lp, args, rp]);
    g.production(call, [dep_template_chain, lp, rp]);
    for r in [
        field_scope_rule,
        field_type_scope_rule,
        g.production_id(field, [postfix, scope, pp_id]),
        g.production_id(field, [postfix, scope, k_const]),
        g.production_id(field, [postfix, scope, k_template, id]),
        g.production_id(field, [postfix, scope, k_operator, operator_name]),
    ] {
        g.allow_conflict(constraint_atom_rule, r, scope);
    }
    for r in [
        g.production_id(subscript, [postfix, lbracket, expr, rbracket]),
        g.production_id(subscript, [postfix, lbracket, initializer, rbracket]),
    ] {
        g.allow_conflict(constraint_atom_rule, r, lbracket);
    }
    g.production(update, [postfix, inc]);
    g.production(update, [postfix, dec]);
    let primary_identifier_rule = g.production_id(primary, [id]);
    // Ordered after `primary_identifier_rule` so parenthesized expressions remain
    // choice 0 on `rp` and headerless `(Type)expr` casts only backtrack when needed.
    let unresolved_cast_type_rule = g.production_id(unresolved_cast_type, [id]);
    g.allow_conflict(primary_identifier_rule, unresolved_cast_type_rule, rp);
    // Ordered after `field_scope_rule` / `global_field_rule` so parenthesized qualified
    // expressions `(a::b) + 1` remain choice 0 and `(ns::Type)expr` / `(ns::Type *)expr`
    // casts only backtrack when expression parsing fails.
    let qual_cast_id_rule = g.production_id(qualified_cast_type, [postfix, scope, id]);
    let qual_cast_type_rule = g.production_id(qualified_cast_type, [postfix, scope, type_id]);
    let global_cast_id_rule = g.production_id(qualified_cast_type, [scope, id]);
    for lookahead in [rp, star, amp] {
        g.allow_conflict(field_scope_rule, qual_cast_id_rule, lookahead);
        g.allow_conflict(field_type_scope_rule, qual_cast_type_rule, lookahead);
        g.allow_conflict(global_field_rule, global_cast_id_rule, lookahead);
        g.allow_conflict(global_type_rule, global_cast_id_rule, lookahead);
    }
    for base_rule in unresolved_base_argument_rules {
        for lookahead in [comma, gt] {
            g.allow_conflict(base_rule, primary_identifier_rule, lookahead);
        }
    }
    g.allow_conflict(
        primary_identifier_rule,
        unresolved_rvalue_argument_rule,
        andand,
    );
    for rule in [
        unresolved_east_const_arg_rule,
        unresolved_east_const_ptr_arg_rule,
        unresolved_east_const_rval_arg_rule,
    ] {
        g.allow_conflict(primary_identifier_rule, rule, k_const);
    }
    g.production(primary, [pp_id]);
    g.production(primary, [pp_number]);
    g.production(primary, [number]);
    let primary_string_rule = g.production_id(primary, [string]);
    g.production(primary, [char_lit]);
    g.production(primary, [encoded_string]);
    g.production(primary, [encoded_char]);
    g.production(primary, [raw_string]);
    g.production(primary, [user_defined_string]);
    let generic_assocs = g.nonterminal("generic_association_list", false);
    let generic_assoc = g.nonterminal("generic_association", true);
    g.production(generic_assocs, [generic_assoc]);
    g.production(generic_assocs, [generic_assocs, comma, generic_assoc]);
    g.production(generic_assoc, [type_descriptor, colon, assign]);
    g.production(generic_assoc, [k_default, colon, assign]);
    g.production(primary, [k_generic, lp, assign, comma, generic_assocs, rp]);
    g.production(primary, [k_offsetof, lp, type_descriptor, comma, expr, rp]);
    let str_atoms = [string, encoded_string, raw_string, user_defined_string];
    for first in str_atoms {
        for second in str_atoms {
            g.production(concatenated_string, [first, second]);
        }
        g.production(concatenated_string, [concatenated_string, first]);
    }
    g.production(primary, [concatenated_string]);
    g.production(macro_string, [raw_id, string]);
    g.production(macro_string, [macro_string, id]);
    for first in [string, encoded_string, concatenated_string] {
        for second in [string, encoded_string, concatenated_string] {
            g.production(macro_string, [first, id, second]);
        }
        g.production(macro_string, [macro_string, id, first]);
        g.production(macro_string, [macro_string, preproc_line, first]);
    }
    g.production(macro_string, [macro_string, preproc_line]);
    g.production(primary, [k_true]);
    g.production(primary, [k_false]);
    g.production(primary, [null_pointer]);
    g.production(primary, [k_this]);
    g.production(primary, [lambda]);
    g.production(primary, [requires_expr]);
    let req_items = g.nonterminal("requirement_list", false);
    let req_item = g.nonterminal("requirement", false);
    g.production(requires_expr, [k_requires, lb, req_items, rb]);
    g.production(requires_expr, [k_requires, parameters, lb, req_items, rb]);
    g.production(req_items, [req_item]);
    g.production(req_items, [req_items, req_item]);
    g.production(req_item, [expr, semi]);
    g.production(req_item, [k_typename, type_descriptor, semi]);
    g.production(req_item, [k_requires, constraint_or, semi]);
    g.production(req_item, [lb, expr, rb, semi]);
    g.production(req_item, [lb, expr, rb, k_noexcept, semi]);
    g.production(req_item, [lb, expr, rb, arrow, type_descriptor, semi]);
    g.production(
        req_item,
        [lb, expr, rb, k_noexcept, arrow, type_descriptor, semi],
    );
    g.production(primary, [fold]);
    for operator in [plus, minus, star, andand, oror] {
        g.production(fold, [lp, ellipsis, operator, unary, rp]);
        let unary_right_fold_rule = g.production_id(fold, [lp, unary, operator, ellipsis, rp]);
        g.allow_conflict(
            pointer_to_member_unary_rule,
            unary_right_fold_rule,
            operator,
        );
        g.production(fold, [lp, unary, operator, ellipsis, operator, unary, rp]);
    }
    g.production(fold, [lp, ellipsis, comma, primary, rp]);
    let comma_right_fold_rule = g.production_id(fold, [lp, primary, comma, ellipsis, rp]);
    g.allow_conflict(postfix_primary_rule, comma_right_fold_rule, comma);
    let primary_paren_rule = g.production_id(primary, [lp, expr, rp]);

    for initializer_rule in initializer_rules {
        g.allow_conflict(macro_identifier_rule, initializer_rule, lb);
    }
    for macro_rule in [
        macro_arguments_rule,
        empty_macro_arguments_rule,
        variadic_macro_arguments_rule,
        structured_macro_call_rule,
    ] {
        g.allow_conflict(primary_identifier_rule, macro_rule, lp);
    }
    for rule in id_fn_ptr_arg_rules {
        g.allow_conflict(primary_identifier_rule, rule, lp);
    }
    for rule in macro_op_arg_rules {
        g.allow_conflict(primary_identifier_rule, rule, comma);
    }
    g.allow_conflict(primary_identifier_rule, id_fn_sig_arg_rules[0], lp);
    g.allow_conflict(empty_statements_rule, empty_initializer_rule, rb);
    // Identifier alternatives now own the terminal shifts in these conflicts.
    for (lookahead, shift) in identifier_tokens.into_iter().zip(identifier_rules) {
        for reduction in [
            unresolved_return_rule,
            unresolved_pointer_return_rule,
            unresolved_const_ptr_return_rule,
            unresolved_const_rval_return_rule,
            unresolved_member_type_rule,
            unresolved_parameter_type_rule,
            unresolved_east_const_param_rule,
            unresolved_const_type_rule,
            macro_identifier_rule,
            declaration_modifier_rule,
            known_type_rule,
            primitive_type_rule,
        ] {
            g.allow_conflict(reduction, shift, lookahead);
        }
    }
    // Identifiers can start a type suffix or an unresolved macro body.
    for (lookahead, shift) in identifier_tokens.into_iter().zip(identifier_rules) {
        for reduction in type_descriptor_rules {
            g.allow_conflict(reduction, shift, lookahead);
        }
    }
    g.allow_conflict(initializer_expression_rule, comma_assignment_rule, comma);
    g.allow_conflict(initializer_expression_rule, recursive_comma_rule, comma);
    for delete_array_rule in delete_array_rules {
        g.allow_conflict(empty_lambda_captures_rule, delete_array_rule, rbracket);
    }
    for rules in new_type_rules {
        g.commit_shift(rules[0], pointer_star_rule, star);
        g.commit_shift(rules[0], pointer_amp_rule, amp);
        g.commit_shift(rules[1], recursive_pointer_star_rule, star);
        g.commit_shift(rules[1], recursive_pointer_amp_rule, amp);
    }
    g.allow_conflict(new_type_rules[1][0], template_type_rule, lt);
    g.allow_conflict(new_type_rules[1][0], empty_template_type_rule, lt);
    g.allow_conflict(new_type_rules[1][0], qualified_type_rule, scope);
    g.allow_conflict(new_type_rules[1][0], primary_identifier_rule, rp);
    g.allow_conflict(primary_identifier_rule, new_array_rule, lbracket);
    for rule in id_array_arg_rules {
        g.allow_conflict(primary_identifier_rule, rule, lbracket);
    }
    g.allow_conflict(known_type_rule, bound_template_type_rule, lt);
    g.allow_conflict(known_type_rule, empty_bound_template_type_rule, lt);
    g.allow_conflict(bound_template_type_rule, bound_template_value_init_rule, lp);
    g.allow_conflict(
        empty_bound_template_type_rule,
        empty_bound_template_value_init_rule,
        lp,
    );
    g.allow_conflict(qualified_type_spec_rule, qualified_template_type_rule, lt);
    g.allow_conflict(
        qualified_type_spec_rule,
        empty_qualified_template_type_rule,
        lt,
    );
    g.allow_conflict(unresolved_const_type_rule, template_type_rule, lt);
    g.allow_conflict(unresolved_const_type_rule, empty_template_type_rule, lt);
    g.allow_conflict(unresolved_const_type_rule, qualified_type_rule, scope);
    g.allow_conflict(enum_base_rules[1], template_type_rule, lt);
    g.allow_conflict(enum_base_rules[1], empty_template_type_rule, lt);
    g.allow_conflict(enum_base_rules[1], qualified_type_rule, scope);
    for reduction in [
        unresolved_return_rule,
        unresolved_pointer_return_rule,
        unresolved_const_ptr_return_rule,
        unresolved_const_rval_return_rule,
        unresolved_member_type_rule,
        unresolved_parameter_type_rule,
        unresolved_const_type_rule,
        macro_identifier_rule,
        declaration_modifier_rule,
        known_type_rule,
        primitive_type_rule,
    ] {
        g.allow_conflict(reduction, member_pointer_rules[1], type_id);
        g.allow_conflict(reduction, shadowing_declarator_rule, type_id);
    }
    for lookahead in identifier_tokens.into_iter().chain([type_id]) {
        g.allow_conflict(
            unresolved_member_type_rule,
            unresolved_return_rule,
            lookahead,
        );
        g.allow_conflict(macro_identifier_rule, unresolved_return_rule, lookahead);
        g.allow_conflict(declaration_modifier_rule, unresolved_return_rule, lookahead);
        g.allow_conflict(macro_identifier_rule, declaration_modifier_rule, lookahead);
        g.allow_conflict(
            unresolved_member_type_rule,
            declaration_modifier_rule,
            lookahead,
        );
    }
    g.allow_conflict(unresolved_return_rule, macro_arguments_rule, lp);
    g.allow_conflict(unresolved_return_rule, structured_macro_call_rule, lp);
    g.allow_conflict(unresolved_return_rule, empty_parameters_rule, lp);
    g.allow_conflict(unresolved_member_type_rule, empty_parameters_rule, lp);
    g.allow_conflict(unresolved_member_type_rule, unresolved_return_rule, lp);
    g.allow_conflict(unresolved_return_rule, primary_identifier_rule, lp);
    for rule in macro_template_parameter_rules {
        g.allow_conflict(unresolved_parameter_type_rule, rule, lp);
    }
    for lookahead in [lp, rp, comma, star, amp, andand, eq, ellipsis, lbracket] {
        g.allow_conflict(
            unresolved_parameter_type_rule,
            primary_identifier_rule,
            lookahead,
        );
    }
    for lookahead in [rp, comma] {
        g.allow_conflict(macro_type_rule, unnamed_parameter_rule, lookahead);
        g.allow_conflict(
            pointer_macro_type_rule,
            unnamed_pointer_parameter_rule,
            lookahead,
        );
        g.allow_conflict(expression_macro_arg_rule, comma_assignment_rule, lookahead);
        g.allow_conflict(expression_macro_arg_rule, recursive_comma_rule, lookahead);
    }
    g.allow_conflict(primary_identifier_rule, pointer_star_rule, star);
    g.allow_conflict(primary_identifier_rule, cast_ptr_star, star);
    g.allow_conflict(unresolved_member_type_rule, pointer_star_rule, star);
    g.allow_conflict(unresolved_parameter_type_rule, pointer_star_rule, star);
    g.allow_conflict(unresolved_parameter_type_rule, cast_ptr_star, star);
    g.allow_conflict(unresolved_const_type_rule, pointer_star_rule, star);
    g.allow_conflict(unresolved_const_type_rule, cast_ptr_star, star);
    g.allow_conflict(unresolved_member_type_rule, pointer_amp_rule, amp);
    g.allow_conflict(unresolved_parameter_type_rule, pointer_amp_rule, amp);
    g.allow_conflict(unresolved_parameter_type_rule, cast_ptr_amp, amp);
    g.allow_conflict(unresolved_const_type_rule, pointer_amp_rule, amp);
    g.allow_conflict(unresolved_const_type_rule, cast_ptr_amp, amp);
    g.allow_conflict(primary_identifier_rule, pointer_amp_rule, amp);
    g.allow_conflict(primary_identifier_rule, cast_ptr_amp, amp);
    g.allow_conflict(primary_identifier_rule, range_rvalue_rule, andand);
    g.allow_conflict(elaborated_type_spec_rule, elaborated_compound_lit_rule, rp);
    g.allow_conflict(elaborated_type_spec_rule, elaborated_cast_rule, rp);
    g.allow_conflict(elaborated_type_spec_rule, const_elaborated_cast_rule, rp);
    g.allow_conflict(elaborated_type_spec_rule, cast_ptr_star, star);
    g.allow_conflict(elaborated_type_spec_rule, cast_ptr_amp, amp);
    g.allow_conflict(qualified_type_spec_rule, const_qualified_cast_rule, rp);
    g.allow_conflict(qualified_type_spec_rule, cast_ptr_star, star);
    g.allow_conflict(qualified_type_spec_rule, cast_ptr_amp, amp);
    g.allow_conflict(template_type_spec_rule, template_cast_rule, rp);
    g.allow_conflict(template_type_spec_rule, const_template_cast_rule, rp);
    g.allow_conflict(template_type_spec_rule, cast_ptr_star, star);
    g.allow_conflict(template_type_spec_rule, cast_ptr_amp, amp);
    g.allow_conflict(declarator_identifier_rule, attr_init_decl_rule, lbracket);
    for rule in class_tag_rules {
        g.allow_conflict(rule, bound_qualified_type_rule, scope);
        g.allow_conflict(rule, dep_chain_id, scope);
    }
    g.allow_conflict(known_type_rule, parenthesized_initializer_rule, lp);
    for type_rule in [
        known_type_rule,
        bound_qualified_type_rule,
        nested_bound_qualified_type_rule,
    ] {
        g.allow_conflict(type_rule, shadowing_declarator_rule, lp);
    }
    g.allow_conflict(known_type_rule, c_style_cast_rules[1], rp);
    g.allow_conflict(primitive_type_rule, c_style_cast_rules[0], rp);
    g.allow_conflict(primitive_type_rule, const_cast_rules[0], rp);
    g.allow_conflict(known_type_rule, const_cast_rules[1], rp);
    g.allow_conflict(primitive_type_rule, cast_ptr_star, star);
    g.allow_conflict(primitive_type_rule, cast_ptr_amp, amp);
    g.allow_conflict(known_type_rule, cast_ptr_star, star);
    g.allow_conflict(known_type_rule, cast_ptr_amp, amp);
    g.allow_conflict(unresolved_type_spec_rule, unresolved_const_cast_rule, rp);
    g.allow_conflict(known_type_rule, compound_lit_rules[1], rp);
    g.allow_conflict(primitive_type_rule, compound_lit_rules[0], rp);
    g.allow_conflict(primitive_type_rule, pointer_star_rule, star);
    g.allow_conflict(primitive_type_rule, pointer_amp_rule, amp);
    g.allow_conflict(known_type_rule, pointer_star_rule, star);
    g.allow_conflict(known_type_rule, pointer_amp_rule, amp);
    g.allow_conflict(known_type_rule, empty_parameters_rule, lp);
    g.allow_conflict(bound_template_member_type_rule, empty_parameters_rule, lp);
    g.allow_conflict(
        unresolved_qualified_member_type_rule,
        empty_parameters_rule,
        lp,
    );
    g.allow_conflict(unresolved_qualified_member_type_rule, parameters_rule, lp);
    for lookahead in [
        lp, rp, comma, semi, lbracket, star, amp, andand, eq, lt, gt, scope, lb,
    ] {
        g.allow_conflict(
            unresolved_qualified_member_type_rule,
            bound_field_scope_rule,
            lookahead,
        );
        g.allow_conflict(
            self_bound_type_spec_rule,
            bound_field_type_scope_rule,
            lookahead,
        );
    }
    for lookahead in [ellipsis, k_auto, k_const] {
        g.allow_conflict(
            self_bound_type_spec_rule,
            bound_field_type_scope_rule,
            lookahead,
        );
    }
    g.allow_conflict(known_type_rule, global_type_rule, scope);
    g.allow_conflict(known_type_rule, self_bound_type_spec_rule, scope);
    g.allow_conflict(primitive_type_rule, global_type_rule, scope);
    g.allow_conflict(dependent_type_spec_rule, nested_dependent_type_rule, scope);
    for red in [dep_id_id_rule, dep_id_type_rule] {
        for shift in [
            bound_field_scope_rule,
            bound_field_type_scope_rule,
            field_scope_rule,
            global_field_rule,
            global_type_rule,
            bound_template_field_rules[0],
            bound_template_field_rules[1],
        ] {
            g.allow_conflict(red, shift, scope);
        }
    }
    for lookahead in [scope, lt] {
        g.allow_conflict(dep_id_id_rule, qualified_type_rule, lookahead);
        g.allow_conflict(dep_id_type_rule, bound_qualified_type_rule, lookahead);
    }
    g.allow_conflict(
        dependent_type_spec_rule,
        nested_dependent_type_id_rule,
        scope,
    );
    for shift in [nested_qualified_type_rule, qualified_data_rules[2]]
        .into_iter()
        .chain(qualified_special_function_rules[2])
        .chain(qualified_conversion_rules[2])
    {
        g.allow_conflict(qualified_type_spec_rule, shift, scope);
    }
    let scoped_name_reductions = [
        macro_identifier_rule,
        declaration_modifier_rule,
        unresolved_member_type_rule,
        unresolved_parameter_type_rule,
        global_type_rule,
        primary_identifier_rule,
    ];
    for (index, first) in scoped_name_reductions.into_iter().enumerate() {
        for second in &scoped_name_reductions[index + 1..] {
            g.allow_conflict(first, *second, scope);
        }
    }
    for shift in [
        qualified_type_rule,
        member_pointer_rules[0],
        qualified_data_rules[0],
        prototype_scope_rule,
    ]
    .into_iter()
    .chain(qualified_special_function_rules[0])
    .chain(qualified_conversion_rules[0])
    {
        for reduction in scoped_name_reductions {
            g.allow_conflict(reduction, shift, scope);
        }
    }
    for shift in [
        member_pointer_rules[1],
        qualified_data_rules[1],
        bound_prototype_scope_rule,
        bound_field_scope_rule,
    ]
    .into_iter()
    .chain(qualified_special_function_rules[1])
    .chain(qualified_conversion_rules[1])
    {
        g.allow_conflict(known_type_rule, shift, scope);
    }
    g.allow_conflict(declaration_modifier_rule, empty_parameters_rule, lp);
    g.allow_conflict(declaration_modifier_rule, unresolved_return_rule, lp);
    g.allow_conflict(
        declaration_modifier_rule,
        unresolved_return_rule,
        k_operator,
    );
    g.allow_conflict(qualified_type_rule, prototype_scope_rule, scope);
    g.allow_conflict(bound_qualified_type_rule, bound_prototype_scope_rule, scope);
    g.allow_conflict(enum_tag_rule, qualified_type_rule, scope);
    g.allow_conflict(qualified_type_rule, empty_parameters_rule, lp);
    g.allow_conflict(nested_bound_qualified_type_rule, empty_parameters_rule, lp);
    g.allow_conflict(self_bound_type_spec_rule, empty_parameters_rule, lp);
    g.allow_conflict(bound_qualified_type_rule, empty_parameters_rule, lp);
    g.allow_conflict(nested_qualified_type_rule, empty_parameters_rule, lp);
    g.allow_conflict(qualified_type_rule, template_declarator_rule, lt);
    g.allow_conflict(
        bound_qualified_type_rule,
        bound_template_declarator_rule,
        lt,
    );
    g.allow_conflict(template_type_rule, template_declarator_rule, lp);
    g.allow_conflict(bound_template_type_rule, bound_template_declarator_rule, lp);
    g.allow_conflict(template_type_rule, template_declarator_rule, scope);
    g.allow_conflict(
        bound_template_type_rule,
        bound_template_declarator_rule,
        scope,
    );
    for (reduction, shift) in [bound_template_type_rule, empty_bound_template_type_rule]
        .into_iter()
        .zip(bound_template_field_rules)
    {
        g.allow_conflict(reduction, shift, scope);
    }
    g.allow_conflict(noexcept_rule, noexcept_expression_rule, lp);
    g.allow_conflict(declarator_identifier_rule, empty_parameters_rule, lp);
    g.allow_conflict(template_member_declarator_rule, empty_parameters_rule, lp);
    g.allow_conflict(template_member_declarator_rule, parameters_rule, lp);
    g.allow_conflict(grouped_declarator_rule, empty_parameters_rule, lp);
    g.allow_conflict(pointer_grouped_declarator_rule, empty_parameters_rule, lp);
    g.allow_conflict(empty_parameters_rule, empty_member_macro_rule, semi);
    for lookahead in identifier_tokens.into_iter().chain([
        rb,
        semi,
        k_public,
        k_private,
        k_protected,
        k_template,
        k_static,
        k_virtual,
        k_inline,
        k_constexpr,
        k_consteval,
        k_const,
        k_explicit,
        k_friend,
        k_using,
        k_class,
        k_struct,
        k_union,
        k_enum,
        k_mutable,
        k_typedef,
        k_static_assert,
        k_auto,
        k_decltype,
        k_typename,
        k_operator,
        k_attribute,
        k_alignas,
        k_extern,
        k_restrict,
        k_atomic,
        k_void,
        k_bool,
        k_char,
        k_wchar,
        k_short,
        k_int,
        k_long,
        k_float,
        k_double,
        k_signed,
        k_unsigned,
        lbracket,
        scope,
        tilde,
        type_id,
        pp_if,
        pp_ifdef,
        pp_ifndef,
        pp_elif,
        pp_elifdef,
        pp_elifndef,
        pp_else,
        pp_endif,
        pp_include,
        pp_pragma,
        pp_define,
        pp_undef,
        pp_error,
    ]) {
        g.allow_conflict(
            empty_parameters_rule,
            empty_member_macro_nosemi_rule,
            lookahead,
        );
    }
    for rule in qualified_data_rules {
        g.allow_conflict(rule, empty_parameters_rule, lp);
    }
    g.allow_conflict(pointer_declarator_rule, empty_parameters_rule, lp);
    g.allow_conflict(pointer_declarator_rule, declaration_modifier_rule, lp);
    for lookahead in identifier_tokens {
        g.allow_conflict(
            pointer_declarator_rule,
            pointer_decl_modifier_rule,
            lookahead,
        );
        g.allow_conflict(
            declaration_modifier_rule,
            pointer_decl_modifier_rule,
            lookahead,
        );
    }
    g.allow_conflict(declarator_identifier_rule, parameters_rule, lp);
    g.allow_conflict(
        declarator_identifier_rule,
        parenthesized_initializer_rule,
        lp,
    );
    g.allow_conflict(declarator_identifier_rule, declaration_modifier_rule, lp);
    g.allow_conflict(declarator_function_rule, body_rule, lb);
    g.allow_conflict(declarator_function_rule, deleted_function_rule, eq);
    g.allow_conflict(declarator_function_rule, defaulted_function_rule, eq);
    for lookahead in [
        semi, comma, lp, rp, star, amp, andand, gt, eq, lbracket, ellipsis, scope, lb, k_auto,
        k_const,
    ] {
        g.allow_conflict(template_type_rule, template_id_rule, lookahead);
        g.allow_conflict(empty_template_type_rule, empty_template_id_rule, lookahead);
    }
    for lookahead in [
        scope, lt, semi, comma, lp, rp, star, amp, andand, gt, eq, lbracket, ellipsis, lb, k_auto,
        k_const,
    ] {
        g.allow_conflict(global_type_rule, global_field_rule, lookahead);
        g.allow_conflict(global_type_rule, bound_field_scope_rule, lookahead);
        for field_rule in bound_template_field_rules {
            g.allow_conflict(global_type_rule, field_rule, lookahead);
        }
        if lookahead != scope {
            g.allow_conflict(global_type_rule, qualified_type_rule, lookahead);
        }
        g.allow_conflict(global_type_rule, nested_qualified_type_rule, lookahead);
    }
    g.allow_conflict(postfix_template_id_rule, template_id_construction_rule, lb);
    for initializer_rule in initializer_rules {
        g.allow_conflict(primary_identifier_rule, initializer_rule, lb);
        g.allow_conflict(primary_paren_rule, initializer_rule, lb);
        g.allow_conflict(postfix_template_id_rule, initializer_rule, lb);
    }
    g.allow_conflict(macro_identifier_rule, unresolved_return_rule, k_operator);
    for sub in top_level_subscript_rules {
        g.allow_conflict(macro_identifier_rule, sub, lbracket);
    }
    g.allow_conflict(class_name_rules[0], qualified_type_rule, scope);
    g.allow_conflict(primary_string_rule, string_attr_member_rule, rp);
    for (cn, tt, ett) in [
        (
            class_name_rules[0],
            template_type_rule,
            empty_template_type_rule,
        ),
        (
            class_name_rules[1],
            bound_template_type_rule,
            empty_bound_template_type_rule,
        ),
    ] {
        g.allow_conflict(cn, tt, lt);
        g.allow_conflict(cn, ett, lt);
    }
    for red in scoped_name_reductions {
        g.allow_conflict(red, dep_chain_id, scope);
    }
    g.allow_conflict(nested_qualified_type_rule, primary_identifier_rule, scope);
    g.allow_conflict(template_id_rule, relational_lt_rule, lt);
    g.allow_conflict(template_id_rule, primary_identifier_rule, lt);
    g.allow_conflict(template_id_rule, field_scope_rule, lt);
    g.allow_conflict(qualified_template_rule, field_scope_rule, lt);
    g.allow_conflict(qualified_template_rule, relational_lt_rule, lt);
    g.allow_conflict(field_scope_rule, relational_lt_rule, lt);
    g.allow_conflict(qualified_template_rule, postfix_field_rule, lt);
    g.allow_conflict(empty_template_id_rule, relational_lt_rule, lt);
    g.allow_conflict(empty_template_id_rule, primary_identifier_rule, lt);
    g.allow_conflict(empty_template_id_rule, field_scope_rule, lt);
    g.allow_conflict(empty_qualified_template_rule, field_scope_rule, lt);
    g.allow_conflict(empty_qualified_template_rule, relational_lt_rule, lt);
    g.allow_conflict(empty_qualified_template_rule, postfix_field_rule, lt);
    g.bind_name(class, 1, type_id);
    // Class members must see the declared type before the class body is reduced.
    g.bind_name(class_name, 0, type_id);
    g.bind_name(elaborated_type, 1, type_id);
    g.bind_name(union_specifier, 1, type_id);
    g.bind_name(enum_specifier, 1, type_id);
    g.bind_name(enum_name, 0, type_id);
    g.bind_name(shadowing_declarator, 0, raw_id);
    g.bind_name(alias, 1, type_id);
    g.bind_name(type_definition, 2, type_id);
    g.bind_name(template_parameter, 1, type_id);
    g.bind_name(template_parameter_pack, 2, type_id);
    g.bind_name(template_template_parameter, 2, type_id);
    g.bind_name(template_template_parameter_pack, 3, type_id);
    // Close the inner parameter scope before binding the outer template name.
    g.scope_on_shift(template_template_header, k_template, 0, 1);
    g.pop_scope_on_reduce(template_template_header, 1);
    g.scope_on_shift(template, k_template, 0, 1);
    g.pop_scope_on_reduce(template, 1);
    g.scope_on_shift(constructor_template, k_template, 0, 1);
    g.pop_scope_on_reduce(constructor_template, 1);
    g.scope_on_shift(conversion_template, k_template, 0, 1);
    g.pop_scope_on_reduce(conversion_template, 1);
    g.scope_on_shift(conversion_decl_template, k_template, 0, 1);
    g.pop_scope_on_reduce(conversion_decl_template, 1);
    g.scope_on_shift(instantiation, k_template, 0, 1);
    g.pop_scope_on_reduce(instantiation, 1);
    for scoped in [
        namespace,
        class,
        anonymous_class,
        union_specifier,
        anonymous_union,
    ] {
        g.scope_on_shift(scoped, lb, 0, 1);
        g.scope_on_shift(scoped, rb, 1, 0);
    }
    // Initializers and block arguments can share the same brace shifts.
    for scoped in [body, initializer] {
        g.scope_on_shift(scoped, lb, 0, 1);
        g.scope_on_shift(scoped, rb, 1, 0);
    }

    g.start(source);
    g.compile()
}

fn identifier() -> Regex {
    let head = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        Regex::range(0x80, 0xFF),
    ]);
    Regex::sequence([
        head.clone(),
        Regex::choice([head, Regex::range(b'0', b'9')]).zero_or_more(),
    ])
}

fn raw_string_regex() -> Regex {
    let prefix = Regex::choice([
        Regex::literal("u8R"),
        Regex::literal("uR"),
        Regex::literal("UR"),
        Regex::literal("LR"),
        Regex::literal("R"),
    ]);
    let rp_plus = Regex::byte(b')').one_or_more();
    let empty_delim = Regex::sequence([
        Regex::literal("\"("),
        Regex::choice([
            not_bytes(b")"),
            Regex::sequence([rp_plus.clone(), not_bytes(b")\"")]),
        ])
        .zero_or_more(),
        Regex::literal(")\""),
    ]);
    let dchar = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::byte(b'_'),
    ]);
    let not_dchar_or_quote_or_rp = Regex::Bytes(vec![
        (0, b'"' - 1),
        (b'"' + 1, b')' - 1),
        (b')' + 1, b'0' - 1),
        (b'9' + 1, b'A' - 1),
        (b'Z' + 1, b'_' - 1),
        (b'_' + 1, b'a' - 1),
        (b'z' + 1, 255),
    ]);
    let named_delim = Regex::sequence([
        Regex::byte(b'"'),
        dchar.clone().one_or_more(),
        Regex::byte(b'('),
        Regex::choice([
            not_bytes(b")"),
            Regex::sequence([
                rp_plus,
                dchar.clone().zero_or_more(),
                not_dchar_or_quote_or_rp,
            ]),
        ])
        .zero_or_more(),
        Regex::byte(b')'),
        dchar.one_or_more(),
        Regex::byte(b'"'),
    ]);
    Regex::sequence([prefix, Regex::choice([empty_delim, named_delim])])
}

fn number() -> Regex {
    let digit = Regex::range(b'0', b'9');
    let tail = |digit: Regex| {
        Regex::choice([digit.clone(), Regex::sequence([Regex::byte(b'\''), digit])]).zero_or_more()
    };
    let separated = |digit: Regex| Regex::sequence([digit.clone(), tail(digit)]);
    let digits = separated(digit.clone());
    let hex_digits = separated(Regex::choice([
        digit.clone(),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]));
    let udl_suffix = Regex::sequence([
        Regex::byte(b'_'),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::range(b'0', b'9'),
            Regex::byte(b'_'),
            Regex::range(0x80, 0xFF),
        ])
        .zero_or_more(),
    ]);
    let unsigned = Regex::bytes(b"uU");
    let width = Regex::choice(["l", "L", "ll", "LL", "z", "Z"].map(Regex::literal));
    let integer_suffix = Regex::choice([
        unsigned.clone(),
        width.clone(),
        Regex::sequence([unsigned.clone(), width.clone()]),
        Regex::sequence([width, unsigned]),
        udl_suffix.clone(),
    ])
    .optional();
    let integer = Regex::sequence([
        Regex::choice([
            Regex::sequence([Regex::range(b'1', b'9'), tail(digit)]),
            Regex::sequence([Regex::byte(b'0'), tail(Regex::range(b'0', b'7'))]),
            Regex::sequence([Regex::byte(b'0'), Regex::bytes(b"xX"), hex_digits.clone()]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"bB"),
                separated(Regex::bytes(b"01")),
            ]),
        ]),
        integer_suffix,
    ]);
    let exponent = |marker| {
        Regex::sequence([
            Regex::bytes(marker),
            Regex::bytes(b"+-").optional(),
            digits.clone(),
        ])
    };
    let significand = |digits: Regex| {
        Regex::choice([
            Regex::sequence([digits.clone(), Regex::byte(b'.'), digits.clone().optional()]),
            Regex::sequence([Regex::byte(b'.'), digits]),
        ])
    };
    let float_suffix = Regex::choice([
        Regex::choice(
            [
                "f", "F", "l", "L", "f16", "F16", "f32", "F32", "f64", "F64", "f128", "F128",
                "bf16", "BF16",
            ]
            .map(Regex::literal),
        ),
        udl_suffix,
    ])
    .optional();
    let decimal_float = Regex::sequence([
        Regex::choice([
            Regex::sequence([significand(digits.clone()), exponent(b"eE").optional()]),
            Regex::sequence([digits.clone(), exponent(b"eE")]),
        ]),
        float_suffix.clone(),
    ]);
    let hex_float = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"xX"),
        Regex::choice([significand(hex_digits.clone()), hex_digits]),
        exponent(b"pP"),
        float_suffix,
    ]);
    Regex::choice([integer, decimal_float, hex_float])
}

fn preprocessing_number() -> Regex {
    let digit = Regex::range(b'0', b'9');
    let word = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        digit.clone(),
    ]);
    Regex::sequence([
        Regex::choice([digit.clone(), Regex::sequence([Regex::byte(b'.'), digit])]),
        Regex::choice([
            word.clone(),
            Regex::byte(b'.'),
            Regex::sequence([Regex::byte(b'\''), word]),
            Regex::sequence([Regex::bytes(b"eEpP"), Regex::bytes(b"+-")]),
        ])
        .zero_or_more(),
    ])
}

fn quoted(quote: u8) -> Regex {
    Regex::sequence([
        Regex::byte(quote),
        Regex::choice([
            Regex::sequence([Regex::byte(b'\\'), Regex::range(1, 127)]),
            not_bytes(&[quote, b'\\', b'\n', b'\r']),
        ])
        .zero_or_more(),
        Regex::byte(quote),
    ])
}

fn not_bytes(bytes: &[u8]) -> Regex {
    let mut ranges = Vec::new();
    let mut start = 0u16;
    for n in 0..=256u16 {
        if n == 256 || bytes.contains(&(n as u8)) {
            if start < n {
                ranges.push((start as u8, (n - 1) as u8));
            }
            start = n + 1;
        }
    }
    Regex::Bytes(ranges)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ironoak::{Language, Parser};

    fn language() -> Language<'static> {
        Language::from_grammar(tables()).expect("valid C++ grammar tables")
    }

    fn parse(source: &str) -> ironoak::Tree<'static> {
        Parser::new(language())
            .parse(source)
            .expect("parse completes")
    }

    fn collect_kinds(node: ironoak::NodeRef<'_, '_>, output: &mut Vec<String>) {
        output.push(node.kind().to_owned());
        for child in node.children() {
            collect_kinds(child, output);
        }
    }

    #[test]
    fn grammar_is_immutable_and_has_named_root() {
        assert_eq!(grammar() as *const _, grammar() as *const _);
        let language = language();
        assert!(language.symbol_for_name("translation_unit").is_some());
    }

    #[test]
    fn native_contextual_names_keep_source_bound_types() {
        let mut g = GrammarBuilder::new();
        g.skip("whitespace", Regex::bytes(b" \t\r\n").one_or_more());
        let class = g.terminal("class", Regex::literal("class"), false);
        let int = g.terminal("int", Regex::literal("int"), false);
        let module = g.terminal("module", Regex::literal("module"), false);
        let import = g.terminal("import", Regex::literal("import"), false);
        let raw = g.terminal("identifier", identifier(), true);
        let ty = g.terminal("type_identifier", Regex::choice([]), true);
        let dot = g.terminal(".", Regex::byte(b'.'), false);
        let semi = g.terminal(";", Regex::byte(b';'), false);
        let document = g.nonterminal("document", true);
        let items = g.nonterminal("items", false);
        let item = g.nonterminal("item", false);
        let name = g.nonterminal("name", false);
        let class_decl = g.nonterminal("class_declaration", true);
        let value_decl = g.nonterminal("value_declaration", true);
        let type_use = g.nonterminal("type_use", true);
        let expression = g.nonterminal("expression_statement", true);
        let field = g.nonterminal("field_expression", true);
        g.production(document, [items]);
        g.production(items, []);
        g.production(items, [items, item]);
        for node in [class_decl, value_decl, type_use, expression] {
            g.production(item, [node]);
        }
        for token in [raw, module, import] {
            g.production(name, [token]);
            g.classify_names(token);
        }
        g.production(class_decl, [class, name, semi]);
        g.production(value_decl, [int, name, semi]);
        g.production(type_use, [ty, name, semi]);
        g.production(expression, [name, semi]);
        g.production(expression, [field, semi]);
        g.production(field, [name, dot, name]);
        g.bind_name(class_decl, 1, ty);
        g.start(document);
        let tables = g.compile().unwrap();
        let language = Language::from_grammar(&tables).unwrap();
        let image = ironoak::PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
        let type_symbol = language.symbol_for_name("type_identifier").unwrap();
        for (source, typed) in [
            (
                "int module; int import; module; import; object.module; object.import;",
                None,
            ),
            ("class Item; Item object;", Some("Item")),
            (
                "class module; module object; object.import;",
                Some("module"),
            ),
            (
                "class import; import object; object.module;",
                Some("import"),
            ),
        ] {
            let mut parser = Parser::new(language);
            let tree = parser.parse(source).unwrap();
            let loaded = Parser::new(image.language()).parse(source).unwrap();
            assert_eq!(tree.statistics().errors, 0, "{source}");
            assert_eq!(tree.source(), source);
            assert_eq!(tree.nodes(), loaded.nodes());
            let type_nodes = tree
                .nodes()
                .iter()
                .filter(|node| node.symbol == type_symbol)
                .collect::<Vec<_>>();
            assert_eq!(type_nodes.len(), usize::from(typed.is_some()), "{source}");
            if let Some(text) = typed {
                let node = type_nodes[0];
                assert_eq!(
                    &source[node.start_byte as usize..node.end_byte as usize],
                    text
                );
            }
            let changed = format!("{source} int extra;");
            let reparsed = parser
                .reparse(
                    &changed,
                    ironoak::Edit {
                        start_byte: source.len() as u32,
                        old_end_byte: source.len() as u32,
                        new_end_byte: changed.len() as u32,
                    },
                )
                .unwrap();
            let fresh = Parser::new(language).parse(&changed).unwrap();
            assert_eq!(reparsed.statistics().errors, 0);
            assert_eq!(reparsed.nodes(), fresh.nodes());
        }
        for source in ["module object;", "import object;", "Item object;"] {
            let tree = Parser::new(language).parse(source).unwrap();
            let loaded = Parser::new(image.language()).parse(source).unwrap();
            assert!(tree.statistics().errors > 0, "{source}");
            assert_eq!(tree.nodes(), loaded.nodes());
        }
    }

    #[test]
    fn native_committed_shift_probe_keeps_images_and_reparses() {
        let mut g = GrammarBuilder::new();
        let head = g.terminal("head", Regex::byte(b'a'), true);
        let separator = g.terminal("separator", Regex::byte(b';'), false);
        let tail = g.terminal("tail", Regex::bytes(b"bc"), true);
        let document = g.nonterminal("document", true);
        let pair = g.nonterminal("pair", true);
        let prefix = g.nonterminal("prefix", true);
        g.production(document, [pair, tail]);
        g.production(document, [prefix, separator]);
        let shifted = g.production_id(pair, [head, separator]);
        let reduced = g.production_id(prefix, [head]);
        g.commit_shift(reduced, shifted, separator);
        g.start(document);
        let tables = g.compile().unwrap();
        let language = Language::from_grammar(&tables).unwrap();
        let image = ironoak::PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
        let mut parser = Parser::new(language);
        let tree = parser.parse("a;b").unwrap();
        let loaded = Parser::new(image.language()).parse("a;b").unwrap();
        assert_eq!(tree.statistics().errors, 0);
        assert_eq!(tree.nodes(), loaded.nodes());
        let reparsed = parser
            .reparse(
                "a;c",
                ironoak::Edit {
                    start_byte: 2,
                    old_end_byte: 3,
                    new_end_byte: 3,
                },
            )
            .unwrap();
        let fresh = Parser::new(language).parse("a;c").unwrap();
        assert_eq!(reparsed.statistics().errors, 0);
        assert_eq!(reparsed.source(), "a;c");
        assert_eq!(reparsed.nodes(), fresh.nodes());
        let rejected = Parser::new(language).parse("a;").unwrap();
        let loaded_rejected = Parser::new(image.language()).parse("a;").unwrap();
        assert!(rejected.statistics().errors > 0);
        assert_eq!(rejected.nodes(), loaded_rejected.nodes());
    }

    #[test]
    fn native_shift_owner_probe_requires_agreement_per_state_and_terminal() {
        for (shared, annotate_comparison) in [(false, false), (true, false), (true, true)] {
            let mut g = GrammarBuilder::new();
            g.skip("whitespace", Regex::bytes(b" \t\r\n").one_or_more());
            let ret = g.terminal("return", Regex::literal("return"), false);
            let id = g.terminal("identifier", Regex::range(b'a', b'z').one_or_more(), true);
            let lt = g.terminal("<", Regex::literal("<"), false);
            let gt = g.terminal(">", Regex::literal(">"), false);
            let shr = g.terminal(">>", Regex::literal(">>"), false);
            let lp = g.terminal("(", Regex::literal("("), false);
            let rp = g.terminal(")", Regex::literal(")"), false);
            let semi = g.terminal(";", Regex::literal(";"), false);
            let document = g.nonterminal("document", true);
            let ty = g.nonterminal("template_type", true);
            let arg = g.nonterminal("template_argument", true);
            let comparison = g.nonterminal("comparison_expression", true);
            let shift = g.nonterminal("shift_expression", true);
            g.production(document, [ty, id, semi]);
            if shared {
                g.production(document, [comparison, semi]);
            } else {
                g.production(document, [ret, comparison, semi]);
            }
            g.production(document, [ret, shift, semi]);
            g.production(ty, [id]);
            g.production(ty, [id, lt, arg, gt]);
            g.production(arg, [ty]);
            g.production(arg, [lp, shift, rp]);
            g.production(comparison, [id, lt, id]);
            g.production(shift, [id]);
            g.production(shift, [id, shr, id]);
            g.scope_on_shift(ty, lt, 0, 1);
            g.scope_on_shift(ty, gt, 1, 0);
            if annotate_comparison {
                g.scope_on_shift(comparison, lt, 0, 1);
                g.pop_scope_on_reduce(comparison, 1);
            }
            g.start(document);
            if shared && !annotate_comparison {
                assert!(matches!(
                    g.compile(),
                    Err(ironoak_grammar::CompileError::InvalidGrammar(message))
                        if message.contains("conflicting scope events for shift")
                            && message.contains("\"<\"")
                ));
                continue;
            }
            let tables = g.compile().unwrap();
            let language = Language::from_grammar(&tables).unwrap();
            let common = tables.as_abi();
            let actions = tables.parse_actions();
            let scopes = tables.scope_actions().unwrap();
            let terminal = language.symbol_for_name("<").unwrap() as usize;
            let events = (0..common.state_count as usize)
                .filter_map(|state| {
                    let cell = state * common.terminal_count as usize + terminal;
                    (actions[cell] > 0 && actions[cell] != ironoak_abi::ACCEPT)
                        .then_some(scopes[cell])
                })
                .collect::<Vec<_>>();
            assert!(events.contains(&(1 << 16)));
            assert_eq!(events.contains(&0), !annotate_comparison);
            let image = ironoak::PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
            let comparison_source = if shared { "a < b;" } else { "return a < b;" };
            for (source, clean) in [
                (comparison_source, true),
                ("a<b<c> > value;", true),
                ("a<b<c>> value;", false),
                ("return x >> y;", true),
                ("return x > > y;", false),
                ("a<b<(x >> y)> > value;", true),
            ] {
                let tree = Parser::new(language).parse(source).unwrap();
                let loaded = Parser::new(image.language()).parse(source).unwrap();
                assert_eq!(tree.statistics().errors == 0, clean, "{source}");
                assert_eq!(tree.source(), source);
                assert_eq!(tree.nodes(), loaded.nodes());
            }
            let mut parser = Parser::new(language);
            let source = "a<b<c> > value;";
            assert_eq!(parser.parse(source).unwrap().statistics().errors, 0);
            let changed = "a<b<c> > other;";
            let start = source.find("value").unwrap() as u32;
            let reparsed = parser
                .reparse(
                    changed,
                    ironoak::Edit {
                        start_byte: start,
                        old_end_byte: start + 5,
                        new_end_byte: start + 5,
                    },
                )
                .unwrap();
            let fresh = Parser::new(language).parse(changed).unwrap();
            assert_eq!(reparsed.statistics().errors, 0);
            assert_eq!(reparsed.source(), changed);
            assert_eq!(reparsed.nodes(), fresh.nodes());
        }
    }

    #[test]
    fn native_prefix_alternative_keeps_actions_spans_images_and_reparses() {
        for modes in [false, true] {
            let mut g = GrammarBuilder::new();
            g.skip("whitespace", Regex::bytes(b" \t\r\n").one_or_more());
            let ret = g.terminal("return", Regex::literal("return"), false);
            let id = g.terminal(
                "identifier",
                Regex::choice([
                    Regex::range(b'a', b'z').one_or_more(),
                    Regex::literal("\u{e9}"),
                ]),
                true,
            );
            let lt = g.terminal("<", Regex::literal("<"), false);
            let gt = g.terminal(">", Regex::literal(">"), false);
            let shr = g.terminal(">>", Regex::literal(">>"), false);
            let lp = g.terminal("(", Regex::literal("("), false);
            let rp = g.terminal(")", Regex::literal(")"), false);
            let semi = g.terminal(";", Regex::literal(";"), false);
            if modes {
                let other = g.lexer_mode("OTHER");
                g.copy_lexer_mode(ironoak_grammar::LexerMode::DEFAULT, other);
                g.mode_action(
                    ironoak_grammar::LexerMode::DEFAULT,
                    ret,
                    ironoak_grammar::ModeAction {
                        operation: ironoak_abi::MODE_SWITCH,
                        target: other.id(),
                    },
                );
                g.mode_action(
                    other,
                    semi,
                    ironoak_grammar::ModeAction {
                        operation: ironoak_abi::MODE_SWITCH,
                        target: 0,
                    },
                );
            }
            let document = g.nonterminal("document", true);
            let ty = g.nonterminal("template_type", true);
            let arg = g.nonterminal("template_argument", true);
            let shift = g.nonterminal("shift_expression", true);
            g.production(document, [ty, id, semi]);
            g.production(document, [ret, ty, id, semi]);
            g.production(document, [ret, shift, semi]);
            g.production(ty, [id]);
            g.production(ty, [id, lt, arg, gt]);
            g.production(arg, [ty]);
            g.production(arg, [lp, shift, rp]);
            g.production(shift, [id]);
            g.production(shift, [id, shr, id]);
            g.scope_on_shift(ty, lt, 0, 1);
            g.scope_on_shift(ty, gt, 1, 0);
            g.prefix_alternative(shr, gt, 1);
            g.start(document);
            let tables = g.compile().unwrap();
            let common = tables.as_abi();
            assert_eq!(common.abi_version, ironoak_abi::PREFIX_ABI_VERSION);
            let actions = tables.parse_actions();
            let raw = tables.symbol_id(shr).unwrap() as usize;
            let replacement = tables.symbol_id(gt).unwrap() as usize;
            assert!(
                actions
                    .chunks(common.terminal_count as usize)
                    .any(|row| { row[raw] == 0 && row[replacement] < 0 })
            );
            let language = Language::from_grammar(&tables).unwrap();
            let bytes = language.to_bytes();
            let image = ironoak::PrecompiledGrammar::from_bytes(&bytes).unwrap();
            assert_eq!(image.language().to_bytes(), bytes);
            for (source, clean) in [
                ("a<b<c> > value;", true),
                ("a<b<c>> value;", true),
                ("a<b<c<d>>>value;", true),
                ("a<b<\u{e9}>> value;", true),
                ("return a<b<c>> value;", true),
                ("return x >> y;", true),
                ("return x > > y;", false),
                ("a<b<(x >> y)>> value;", true),
                ("a<b<c> value;", false),
                ("a<b<c>>>value;", false),
                ("a<b<c>>", false),
                ("a<b<(x >>)>> value;", false),
            ] {
                let tree = Parser::new(language).parse(source).unwrap();
                let loaded = Parser::new(image.language()).parse(source).unwrap();
                assert_eq!(tree.statistics().errors == 0, clean, "{source}");
                assert_eq!(tree.statistics().reused_tokens, 0);
                assert_eq!(tree.source(), source);
                assert_eq!(tree.nodes(), loaded.nodes());
                for node in tree.nodes() {
                    if node.symbol == replacement as u32 {
                        assert_eq!(node.end_byte, node.start_byte + 1);
                        assert_eq!(
                            &source.as_bytes()[node.start_byte as usize..node.end_byte as usize],
                            b">"
                        );
                    }
                }
            }
            let mut previous = "a<b<c>> value;";
            let mut parser = Parser::new(language);
            assert_eq!(parser.parse(previous).unwrap().statistics().errors, 0);
            for changed in ["a<b<c> > value;", "a<b<c<d>>> value;", "a<b<c>> value;"] {
                let reparsed = parser
                    .reparse(
                        changed,
                        ironoak::Edit {
                            start_byte: 0,
                            old_end_byte: previous.len() as u32,
                            new_end_byte: changed.len() as u32,
                        },
                    )
                    .unwrap();
                let fresh = Parser::new(language).parse(changed).unwrap();
                assert_eq!(reparsed.statistics().errors, 0);
                assert_eq!(reparsed.statistics().reused_tokens, 0);
                assert_eq!(reparsed.nodes(), fresh.nodes());
                previous = changed;
            }
        }
    }

    #[test]
    fn native_prefix_alternative_preserves_raw_reductions() {
        let mut g = GrammarBuilder::new();
        let head = g.terminal("head", Regex::byte(b'a'), true);
        let raw = g.terminal("raw", Regex::literal(">>"), false);
        let prefix = g.terminal("prefix", Regex::literal(">"), false);
        let semi = g.terminal(";", Regex::byte(b';'), false);
        let document = g.nonterminal("document", true);
        let first = g.nonterminal("prefix_reduction", true);
        let second = g.nonterminal("raw_reduction", true);
        g.production(document, [first, prefix, prefix, semi]);
        g.production(document, [second, raw, semi]);
        g.production(first, [head]);
        g.production(second, [head]);
        g.prefix_alternative(raw, prefix, 1);
        g.start(document);
        let tables = g.compile().unwrap();
        let language = Language::from_grammar(&tables).unwrap();
        let image = ironoak::PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
        for language in [language, image.language()] {
            let tree = Parser::new(language).parse("a>>;").unwrap();
            assert_eq!(tree.statistics().errors, 0);
            let mut kinds = Vec::new();
            collect_kinds(tree.root(), &mut kinds);
            assert!(kinds.iter().any(|kind| kind == "raw_reduction"));
            assert!(!kinds.iter().any(|kind| kind == "prefix_reduction"));
        }
    }

    #[test]
    fn native_prefix_alternative_checks_utf8_boundaries() {
        for bytes in [1, 2] {
            let mut g = GrammarBuilder::new();
            let raw = g.terminal("raw", Regex::literal("\u{e9}>"), false);
            let prefix = g.terminal("prefix", Regex::literal("\u{e9}"), true);
            let end = g.terminal("end", Regex::byte(b'>'), false);
            let document = g.nonterminal("document", true);
            g.production(document, [prefix, end]);
            g.prefix_alternative(raw, prefix, bytes);
            g.start(document);
            let tables = g.compile().unwrap();
            let language = Language::from_grammar(&tables).unwrap();
            let image = ironoak::PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
            for language in [language, image.language()] {
                let result = Parser::new(language).parse("\u{e9}>");
                if bytes == 1 {
                    assert!(result.is_err());
                } else {
                    let tree = result.unwrap();
                    assert_eq!(tree.statistics().errors, 0);
                    assert_eq!(tree.root().child(0).unwrap().byte_range(), 0..2);
                    assert_eq!(tree.root().child(1).unwrap().byte_range(), 2..3);
                }
            }
        }
    }

    #[test]
    fn native_longest_match_probe_preserves_shift_tokens() {
        let mut g = GrammarBuilder::new();
        g.skip("whitespace", Regex::bytes(b" \t\r\n").one_or_more());
        let int = g.terminal("int", Regex::literal("int"), false);
        let ret = g.terminal("return", Regex::literal("return"), false);
        let id = g.terminal("identifier", Regex::range(b'a', b'z').one_or_more(), true);
        let lt = g.terminal("<", Regex::literal("<"), false);
        let gt = g.terminal(">", Regex::literal(">"), false);
        let shr = g.terminal(">>", Regex::literal(">>"), false);
        let lp = g.terminal("(", Regex::literal("("), false);
        let rp = g.terminal(")", Regex::literal(")"), false);
        let lb = g.terminal("{", Regex::literal("{"), false);
        let rb = g.terminal("}", Regex::literal("}"), false);
        let semi = g.terminal(";", Regex::literal(";"), false);
        let source = g.nonterminal("translation_unit", true);
        let ty = g.nonterminal("template_type", true);
        let arg = g.nonterminal("template_argument", true);
        let shift = g.nonterminal("shift_expression", true);
        g.production(source, [ty, id, semi]);
        g.production(source, [int, id, lp, rp, lb, ret, shift, semi, rb]);
        g.production(ty, [id]);
        g.production(ty, [id, lt, arg, gt]);
        g.production(arg, [ty]);
        g.production(arg, [lp, shift, rp]);
        g.production(shift, [id]);
        g.production(shift, [id, shr, id]);
        g.start(source);
        let tables = g.compile().unwrap();
        let language = Language::from_grammar(&tables).unwrap();
        let image = ironoak::PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
        for (source, clean) in [
            ("a<b<c> > value;", true),
            ("a<b<c>> value;", false),
            ("int f() { return x >> y; }", true),
            ("int f() { return x > > y; }", false),
            ("a<b<(x >> y)> > value;", true),
            ("a<b<(x >> y)>> value;", false),
            ("a<b<c> value;", false),
        ] {
            let tree = Parser::new(language).parse(source).unwrap();
            let loaded = Parser::new(image.language()).parse(source).unwrap();
            assert_eq!(tree.nodes(), loaded.nodes());
            assert_eq!(tree.source(), source);
            assert_eq!(tree.statistics().errors == 0, clean, "{source}");
            println!(
                "longest_match_probe clean={clean} errors={} source={source:?}",
                tree.statistics().errors,
            );
        }
    }

    #[test]
    fn structured_declarations_classes_and_function_bodies_keep_source() {
        let source = "namespace demo { struct Point { int x; int y; }; Point origin; int sum(int a, int b) { return a + b; } }";
        let tree = parse(source);
        assert!(!tree.root().has_error(), "{}", tree.root().kind());
        assert_eq!(tree.source(), source);
        assert_eq!(tree.root().byte_range(), 0..source.len());
        let class_text = "struct Point { int x; int y; };";
        let class_start = source.find(class_text).unwrap();
        let class = tree
            .root()
            .named_descendant_for_byte_range(class_start, class_start + class_text.len());
        assert_eq!(class.kind(), "class_specifier");
        assert_eq!(class.text(), class_text.as_bytes());
        assert_eq!(
            class.byte_range(),
            class_start..class_start + class_text.len()
        );
        let mut names = Vec::new();
        collect_kinds(tree.root(), &mut names);
        for expected in [
            "namespace_definition",
            "class_specifier",
            "field_declaration",
            "function_definition",
            "return_statement",
            "additive_expression",
        ] {
            assert!(
                names.iter().any(|name| name == expected),
                "missing {expected}: {names:?}"
            );
        }
    }

    #[test]
    fn expressions_and_statements_are_structured_and_malformed_input_is_reported() {
        let source =
            "int main() { int value = 1 + 2 * 3; if (value > 2) return value; else return 0; }";
        let tree = parse(source);
        assert!(!tree.root().has_error());
        assert_eq!(tree.source(), source);
        let malformed = parse("int main() { return (1 + 2; }");
        assert!(malformed.root().has_error());
    }

    #[test]
    fn lambda_capture_parameters_and_body_are_retained() {
        let source =
            "int main() { auto add = [&base](int value) { return base + value; }; return add(2); }";
        let tree = parse(source);
        assert!(!tree.root().has_error());
        assert_eq!(tree.source(), source);
        let mut names = Vec::new();
        collect_kinds(tree.root(), &mut names);
        assert!(names.iter().any(|name| name == "lambda_expression"));
        assert!(names.iter().any(|name| name == "lambda_capture"));
    }

    #[test]
    fn class_templates_retain_parameter_and_definition_nodes() {
        let source = "template<class T> struct Box { int size; };";
        let tree = parse(source);
        assert!(!tree.root().has_error(), "{}", tree.sexp());
        assert_eq!(tree.source(), source);
        let mut names = Vec::new();
        collect_kinds(tree.root(), &mut names);
        for expected in [
            "template_declaration",
            "template_parameter",
            "class_specifier",
        ] {
            assert!(
                names.iter().any(|name| name == expected),
                "missing {expected}: {names:?}"
            );
        }
    }

    #[test]
    fn declared_class_and_template_parameter_names_are_types() {
        let source = "struct Widget {}; Widget value; template<class T> struct Box { T element; }; int f() { Unknown * value; return 0; }";
        let tree = parse(source);
        assert!(!tree.root().has_error(), "{}", tree.sexp());
        let mut names = Vec::new();
        collect_kinds(tree.root(), &mut names);
        assert!(names.iter().any(|name| name == "type_identifier"));
        assert!(names.iter().any(|name| name == "multiplicative_expression"));
    }

    #[test]
    fn dependent_qualified_type_keeps_its_node_span_and_rejects_malformed_name() {
        let source = include_str!("../corpus/dependent-qualified-type.cpp");
        let tree = parse(source);
        assert!(!tree.root().has_error(), "{}", tree.sexp());
        let start = source.find("typename T::A").unwrap();
        let end = start + "typename T::A".len();
        let dependent = tree.root().named_descendant_for_byte_range(start, end);
        assert_eq!(dependent.kind(), "dependent_type");
        assert_eq!(dependent.byte_range(), start..end);
        assert_eq!(dependent.text(), b"typename T::A");
        assert_eq!(tree.source(), source);

        let malformed = parse("template<typename T> struct X { typename T::* pa; };");
        assert!(malformed.root().has_error(), "{}", malformed.sexp());
    }

    #[test]
    fn include_and_pragma_directives_are_structured_without_expansion() {
        let source = "#include <vector>\n#pragma once\nstruct Widget {}; Widget value;";
        let tree = parse(source);
        assert!(!tree.root().has_error());
        let mut names = Vec::new();
        collect_kinds(tree.root(), &mut names);
        assert!(names.iter().any(|name| name == "preprocessor_include"));
        assert!(names.iter().any(|name| name == "header_name"));
        assert!(names.iter().any(|name| name == "preprocessor_pragma"));
    }

    #[test]
    fn switch_labels_and_fallthrough_statements_are_structured() {
        let source = "int choose(int value) { switch (value) { case 0: return 1; case 1: break; default: return 2; } return 0; }";
        let tree = parse(source);
        assert!(!tree.root().has_error());
        let mut names = Vec::new();
        collect_kinds(tree.root(), &mut names);
        for expected in ["switch_statement", "switch_section", "return_statement"] {
            assert!(
                names.iter().any(|name| name == expected),
                "missing {expected}: {names:?}"
            );
        }
    }

    #[test]
    fn declaration_for_initializer_is_structured_and_reparse_matches_fresh_parse() {
        let source =
            include_str!("../../../dataset/cpp/upstream/fmt/test/add-subdirectory-test/main.cc");
        let tree = parse(source);
        assert!(!tree.root().has_error(), "{}", tree.sexp());
        assert_eq!(tree.root().byte_range(), 0..source.len());
        assert_eq!(tree.source(), source);

        for (kind, text) in [
            ("declaration", "int i = 0;"),
            (
                "for_statement",
                "for (int i = 0; i < argc; ++i) fmt::print(\"{}: {}\\n\", i, argv[i]);",
            ),
            ("call_expression", "fmt::print(\"{}: {}\\n\", i, argv[i])"),
        ] {
            let start = source.find(text).unwrap();
            let node = tree
                .root()
                .named_descendant_for_byte_range(start, start + text.len());
            assert_eq!(node.kind(), kind);
            assert_eq!(node.byte_range(), start..start + text.len());
            assert_eq!(node.text(), text.as_bytes());
        }

        for malformed in [
            "int main() { for (int i = ; i < 1; ++i) {} }",
            "int main() { for (int i = 0 i < 1; ++i) {} }",
        ] {
            assert!(parse(malformed).root().has_error(), "{malformed}");
        }
        for control in [
            "int main() { for (; 1; ) {} for (1; 1; 1) {} }",
            "int main() { if (1) for (int i = 0; i < 1; ++i) if (1) return 1; else return 0; }",
        ] {
            assert!(
                !parse(control).root().has_error(),
                "{}",
                parse(control).sexp()
            );
        }

        let language = Language::from_grammar(tables()).unwrap();
        let image = language.to_bytes();
        let decoded = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
        let mut incremental = Parser::new(decoded.language());
        let before = incremental.parse(source).unwrap();
        let changed = source.replace("int i = 0", "int j = 0");
        let changed_at = source.find("int i = 0").unwrap() as u32 + 4;
        let after = incremental
            .reparse(
                &changed,
                ironoak::Edit {
                    start_byte: changed_at,
                    old_end_byte: changed_at + 1,
                    new_end_byte: changed_at + 1,
                },
            )
            .unwrap();
        let fresh = parse(&changed);
        assert!(!before.root().has_error());
        assert!(!after.root().has_error());
        assert_eq!(after.root().byte_range(), fresh.root().byte_range());
        assert_eq!(after.nodes(), fresh.nodes());
    }

    #[test]
    fn fmt_float_fuzzer_uses_structured_qualified_types_linkage_and_templates() {
        let source = include_str!("../../../dataset/cpp/upstream/fmt/test/fuzzing/float.cc");
        for control in [
            "int f() { return std::isnan(value); }",
            "int f() { return std::numeric_limits<double>::is_iec559; }",
        ] {
            assert!(
                !parse(control).root().has_error(),
                "{}",
                parse(control).sexp()
            );
        }
        let tree = parse(source);
        assert!(!tree.root().has_error(), "{}", tree.sexp());
        assert_eq!(tree.root().byte_range(), 0..source.len());
        assert_eq!(tree.source(), source);

        let mut names = Vec::new();
        collect_kinds(tree.root(), &mut names);
        for expected in [
            "qualified_type",
            "unresolved_type_specifier",
            "unresolved_parameter_type",
            "unresolved_parameter_type",
            "linkage_specification",
            "template_id_expression",
            "sizeof_expression",
        ] {
            assert!(
                names.iter().any(|name| name == expected),
                "missing {expected}: {names:?}"
            );
        }

        for (kind, text) in [
            ("unresolved_type_specifier", "const uint8_t"),
            ("qualified_type", "fmt::string_view"),
            ("parameter_declaration", "size_t size"),
            ("template_id_expression", "std::numeric_limits<double>"),
            ("template_id_expression", "assign_from_buf<double>"),
            ("sizeof_expression", "sizeof(double)"),
        ] {
            let start = source.find(text).unwrap();
            let node = tree
                .root()
                .named_descendant_for_byte_range(start, start + text.len());
            assert_eq!(node.kind(), kind);
            assert_eq!(node.byte_range(), start..start + text.len());
            assert_eq!(node.text(), text.as_bytes());
        }

        let linkage_start = source.find("extern \"C\"").unwrap();
        let linkage_end = source.trim_end().len();
        let linkage = tree
            .root()
            .named_descendant_for_byte_range(linkage_start, linkage_end);
        assert_eq!(linkage.kind(), "linkage_specification");
        assert_eq!(linkage.byte_range(), linkage_start..linkage_end);
        assert_eq!(
            linkage.text(),
            &source.as_bytes()[linkage_start..linkage_end]
        );

        assert!(parse("extern \"C\" int f( { }").root().has_error());
        assert!(parse("int f() { fmt::; return 0; }").root().has_error());
        for control in [
            "int f() { return left < right; }",
            "int f() { return left < right < limit; }",
            "int f() { return std::isnan(value); }",
            "int f() { return std::numeric_limits<double>::is_iec559; }",
        ] {
            assert!(
                !parse(control).root().has_error(),
                "{}",
                parse(control).sexp()
            );
        }

        let language = Language::from_grammar(tables()).unwrap();
        let image = language.to_bytes();
        let decoded = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
        let mut incremental = Parser::new(decoded.language());
        let before = incremental.parse(source).unwrap();
        let changed = source.replacen("return 0;", "return 1;", 1);
        let changed_at = source.find("return 0;").unwrap() as u32 + 7;
        let after = incremental
            .reparse(
                &changed,
                ironoak::Edit {
                    start_byte: changed_at,
                    old_end_byte: changed_at + 1,
                    new_end_byte: changed_at + 1,
                },
            )
            .unwrap();
        let fresh = parse(&changed);
        assert!(!before.root().has_error());
        assert!(!after.root().has_error());
        assert_eq!(after.nodes(), fresh.nodes());
    }

    #[test]
    fn class_constructors_destructors_and_operators_are_named_nodes() {
        let source =
            "struct Value { Value() {} ~Value() {} int operator+(int rhs) { return rhs; } };";
        let tree = parse(source);
        assert!(!tree.root().has_error());
        let mut names = Vec::new();
        collect_kinds(tree.root(), &mut names);
        for expected in [
            "constructor_definition",
            "destructor_definition",
            "operator_function_definition",
            "overloaded_operator",
        ] {
            assert!(
                names.iter().any(|name| name == expected),
                "missing {expected}: {names:?}"
            );
        }
    }

    #[test]
    fn grammar_image_loads_and_reparse_matches_a_fresh_parse() {
        let language = Language::from_grammar(tables()).unwrap();
        let image = language.to_bytes();
        let decoded =
            ironoak::PrecompiledGrammar::from_bytes(&image).expect("decode grammar image");
        let source = include_str!("../corpus/dependent-qualified-type.cpp");
        let mut incremental = Parser::new(decoded.language());
        let before = incremental.parse(source).unwrap();
        let changed = source.replace("pa", "pb");
        let changed_at = (source.find("pa").unwrap() + 1) as u32;
        let edit = ironoak::Edit {
            start_byte: changed_at,
            old_end_byte: changed_at + 1,
            new_end_byte: changed_at + 1,
        };
        let after = incremental.reparse(&changed, edit).unwrap();
        let fresh = parse(&changed);
        assert!(!before.root().has_error());
        assert!(!after.root().has_error());
        assert_eq!(after.root().byte_range(), fresh.root().byte_range());
        assert_eq!(after.source(), fresh.source());
    }

    #[test]
    fn wave2_cpp_spec_constructs_positive_and_negative() {
        let valid = [
            // ISO C++17 [dcl.enum] enumerator attributes & #ifdef/#endif in enumerator-list
            "enum Status { Old [[deprecated(\"use New\")]] = 1, New [[maybe_unused]] };",
            "enum class Flag { A [[deprecated]],\n#ifdef EXTRA_FLAG\nB = 2,\n#endif\nC };",
            "enum Guarded {\n#ifdef HAVE_FIRST\nFirst = 1,\n#endif\nSecond = 2\n#ifdef HAVE_LAST\n, Last = 3\n#endif\n};",
            // ISO C++ [expr.cast] C-style cast to template-id pointer/reference
            "void f(void *p) { auto *x = (HttpResponseData<SSL> *)p; }",
            "void f(void *p) { auto *x = (const HttpResponseData<SSL> *)p; }",
            "void f(void *p) { auto &r = (HttpResponseData<SSL> &)p; }",
            "void f(void *p) { auto x = (std::vector<int> *)p; }",
            // ISO C++ [class.mem] empty ; after inline ctor/dtor
            "struct Foo { Foo() {}; virtual ~Foo() {}; void bar() {}; ; };",
            // Class-scope array typedef (known & headerless base type)
            "typedef unsigned int uint32_t; struct S { typedef uint32_t d[5]; typedef int m[2][3]; typedef char u[]; };",
            "struct Headerless { typedef uint32_t d[5]; typedef MyWord *p[4]; typedef Byte buf[NS::SIZE * 2]; };",
            // Trailing C++11/GNU attribute after override/final
            "struct Derived : Base { void f() override [[noreturn]]; void g() final [[nodiscard]] {} void h() override final [[noreturn]]; void k() final override [[deprecated(\"x\")]]; void m() override __attribute__((noreturn)); };",
            // Precedence / Choice-0 preservation: parenthesized template-id comparisons and typedef [[attr]]
            "int f(int a, int b, int c) { return (a < b) && (b > c); }",
            "typedef int attr_alias [[deprecated(\"old\")]];",
        ];
        for src in valid {
            let tree = parse(src);
            assert!(
                !tree.root().has_error(),
                "expected clean C++ parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Verify C-style template-id cast produces a c_style_cast_expression node
        let cast_src = "void f(void *p) { auto *x = (HttpResponseData<SSL> *)p; }";
        let cast_tree = parse(cast_src);
        let mut kinds = Vec::new();
        collect_kinds(cast_tree.root(), &mut kinds);
        assert!(
            kinds.iter().any(|k| k == "c_style_cast_expression"),
            "missing c_style_cast_expression in {kinds:?}"
        );

        let invalid = [
            "enum Bad { A,, B };",
            "enum Bad { A [[deprecated(]] };",
            "void f(void *p) { auto *x = (HttpResponseData<SSL> *) ; }",
            "void f(void *p) { auto *x = (HttpResponseData<SSL> * p; }",
            "struct S { typedef uint32_t d[5; };",
            "struct S { typedef uint32_t d[[a, b]; };",
            "struct D : Base { void f() override [[noreturn; };",
            "struct D : Base { void f() override final override; };",
            "struct D : Base { virtual ~D() { };",
        ];
        for src in invalid {
            let tree = parse(src);
            assert!(
                tree.root().has_error(),
                "expected C++ syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn c_family_scan_cpp_spec_constructs_positive_and_negative() {
        let valid = [
            // ISO C++11 §14.7.2 extern template explicit instantiation declaration
            "extern template Foo parse<10>(const char* a, const char* b);",
            // ISO C++11 §7.3.3 global/qualified operator using-declaration
            "struct S { using ::operator<<; };",
            "struct S { using ns::operator+; };",
            // ISO C++11 §7.1.1 mutable on unresolved member type
            "struct Log { mutable size_t count{0}; };",
            // ISO C++17 §10.6 forward class declaration with attributes
            "class [[nodiscard]] Result;",
            "template <typename T> class [[nodiscard]] Box;",
            // ISO C++11 §7.1.3 typedef function pointer returning reference/pointer
            "struct S { typedef std::ostream& (*Manip)(std::ostream&); };",
            // ISO C++11 §13.5 operator definition returning rvalue reference
            "struct B { B&& operator<<(int x) && { return *this; } };",
            // Trailing attribute macro / GNU attribute on constructor declaration
            "struct S { S(S&& other) MY_NOEXCEPT; S(const S& other) __attribute__((unused)); };",
            // Local declaration modifier before const auto / primitive
            "void f() { MY_CONSTEXPR const auto N = 1 + 2; MY_CONSTEXPR const int M = 3; }",
            // ISO C++11 §8.5.4 local direct-list-initialization of unresolved type
            "void f(int a, int b) { Pair r{}; Pair p{a, b}; }",
            // ISO C++11 §7.1.7.1 east-const parameter, return, and template argument types
            "struct R { Tag const* find(Arg const& a) const override; };",
            "void f(Arg const& a, Other&& b) {}",
            "using List = std::vector<Item const>;",
            "using Match = Box<std::string, Matcher const&>;",
            // ISO C++11 §14.1 template-template parameter with default argument
            "template <template <typename U, typename... Args> class C = std::vector> struct Wrap {};",
            // ISO C++11 §7.1.5 reversed `auto constexpr` specifier order
            "auto constexpr kValue = 42;",
            // ISO C++11 §14.2 qualified dependent template call disambiguator
            "template <typename F> auto make(int x) { return F::template create<ns::Item>(x); }",
            "template <typename F> auto empty() { return F::template create<int>(); }",
        ];
        for src in valid {
            let tree = parse(src);
            assert!(
                !tree.root().has_error(),
                "expected clean C++ parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Adversarial negative & precedence checks
        let invalid = [
            "extern template;",
            "struct S { using ::operator; };",
            "class [[nodiscard]] ;",
            "struct S { S(S&& other) MY_NOEXCEPT }",
            "void f() { auto constexpr = 42; }",
            "template <typename F> auto make() { return F::template <int>(); }",
            "void f() { Pair r{a,, b}; }",
            "struct R { Tag const* find(Arg const& ) const }",
            "template <template <typename> class C = > struct Bad {};",
        ];
        for src in invalid {
            let tree = parse(src);
            assert!(
                tree.root().has_error(),
                "expected C++ syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn cpp_deep_framework_spec_constructs_positive_and_negative() {
        let valid = [
            // ISO C++11 §7.1.6.1 / §7.1.6.4 east-const on auto (preserving volatile as identifier for Choice-0 tests)
            "void f() { int a = 0; auto const c = a; auto const& r = c; }",
            // ISO C++11 §5.4 C-style casts with const primitive & type-id pointers/refs
            "struct T {}; void f(void* p) { auto a = (const char*)p; auto d = (const T*)p; auto e = (const T&)p; }",
            // ISO C++11 §5.1.1 / §13.5 unqualified operator-function-id expressions
            "void f(int a, int b) { auto x = operator==(a, b); operator++(); }",
            // GCC/Clang __int128 and __extension__ alias declaration
            "__extension__ using u128 = unsigned __int128; using s128 = signed __int128; using i128 = __int128;",
            // ISO C++14 §14.5.5 / §14.7.3 variable template specializations
            "template <typename T> static constexpr bool is_x_v<T, decltype(void(a << b))> = true;",
            "template <> inline constexpr bool is_x_v<int> = true;",
            "template <typename T> constexpr int zero_v<T>{};",
            // ISO C++11 §14.1 unnamed non-type template parameters
            "template <detail::value_t> struct Ext;",
            "template <std::size_t = 0> struct Pad {};",
            // ISO C++11 §14.5.4 friend template declarations
            "template <detail::value_t> friend struct detail::external_constructor;",
            // ISO C++17 §7.3.1 namespace attributes & conditional namespace name
            "namespace [[deprecated]] old { int x; }",
            "namespace\n#ifdef USE_STD\nstd\n#else\nfmt\n#endif\n{ int x; }",
            // ISO C++11 §10 base class template member, decltype, and conditional base clause
            "template <typename K, typename V> class Map : public ns::Maker<K, V>::type {};",
            "template <typename F, typename... A> struct is_c<F(A...)> : decltype(t::test<F, A...>(0)) {};",
            "template <typename T> struct Trivial\n#if USE_CONJ\n: std::true_type\n#else\n: std::false_type\n#endif\n{};",
            // ISO C++11 §5.3.3 sizeof abstract function pointer and array types
            "template <typename T> using E = enable_if_t<sizeof(const T& (*)()) != 0, int>;",
            "template <typename T> void f() { auto n = sizeof(T[1]); auto m = sizeof(const char[4]); auto k = sizeof(int[]); }",
            // ISO C++11 §7.1.3 array and function type aliases
            "using Arr = int[4]; using Unb = int[]; using NodeStack = CordRepBtree * [CordRepBtree::kMaxDepth];",
            "template <typename... Args> using Fn = void(int, Args...);",
            // ISO C++11 §8.3.4 / §14.3 empty array bounds in template args & unnamed pointer-to-array params
            "void f() { std::unique_ptr<char[]> p; std::unique_ptr<const char[]> q; }",
            "int f(wchar_t* [], int* [4]);",
            "template <typename T, size_t N> void g(const T(&)[N]) {} void h(const T(&)[]) {}",
            // ISO C++11 §7.4 / GNU asm volatile
            "template <typename T> inline void barrier(T* p) { asm volatile(\"\" : : \"g\"(p) : \"memory\"); }",
            // ISO C++11 §7.1.7.1 east-const local/member declarations and range-for
            "void f(int x) { Foo const& r = x; Foo const* p = nullptr; Foo const v{x}; for (Foo const& item : xs) {} }",
            // ISO C++11 §9.7 / §14.5.2 out-of-line nested & final template specialization classes
            "struct RandomGen<long double>::PImpl { int x; };",
            "struct Outer::Inner final : public Base { int y; };",
            "template <> class RandomGen<long double> final : public IGen<long double> {};",
            // ISO C++11 §14.2 dependent typename with unresolved base and template disambiguator
            "template <typename Alloc, typename M> using A = typename std::allocator_traits<Alloc>::template rebind_alloc<M>;",
            "using R = typename BasicJsonType::array_t;",
            // Out-of-line member enum/type return & parameter types (including self-bound)
            "struct R { enum F { A = 1 }; }; constexpr R::F operator|(R::F a, R::F b) { return a; } constexpr bool is_ok(R::F x) { return (x & R::A) == 0; }",
            "struct P { enum class Side { L, R }; P(size_t w, P::Side s, bool t) {} };",
            // Preprocessor directives in template parameter lists and before template body
            "template <typename T\n#ifdef EXTRA\n, typename U\n#endif\n> struct Pair {};",
            "template <typename... Args>\n#if HAS_FMT\nusing fmt_str = std::format_string<Args...>;\n#else\nusing fmt_str = std::string_view;\n#endif\n",
            // Generic unresolved modifiers / trailing attribute macros (zero hardcoded framework names)
            "static MY_TL unsigned int counter = 0;",
            "[[deprecated(\"use new\")]] MY_INLINE inline void api() {}",
            "void MY_INLINE Obj::run() {}",
            "char* MY_NONNULL format_buf(double d, char* MY_NONNULL out);",
            "template <typename M> MY_INLINE Box<M>::Box(int x) : x_{x} {}",
            "template <typename M> MY_INLINE Box<M>::~Box() {}",
            "Box::Box(Box&& other) MY_NOEXCEPT : x_{other.x_} {}",
            "struct S { S(S&&) MY_NOEXCEPT = default; ~S() MY_NOEXCEPT = default; ATTR(\"old\") bool operator==(S const&) const { return true; } };",
            "REG(BM_Foo)->Range(1, 2)->Arg(3);",
            "void f() { MY_CATCH(std::invalid_argument const&) {} }",
            "constexpr ConvTag ConvTagHolder::value[256];",
        ];
        for src in valid {
            let tree = parse(src);
            assert!(
                !tree.root().has_error(),
                "expected clean C++ parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Choice-0 precedence check: (std::a) + 1 must remain additive_expression, NOT a cast.
        let expr_tree = parse("int f() { return (std::a) + 1; }");
        assert!(!expr_tree.root().has_error(), "{}", expr_tree.sexp());
        let mut expr_kinds = Vec::new();
        collect_kinds(expr_tree.root(), &mut expr_kinds);
        assert!(
            expr_kinds.iter().any(|k| k == "additive_expression"),
            "missing additive_expression: {expr_kinds:?}"
        );
        assert!(
            !expr_kinds.iter().any(|k| k == "c_style_cast_expression"),
            "unexpected c_style_cast_expression for (std::a) + 1: {expr_kinds:?}"
        );

        // Positive cast check: (const char *)p must produce c_style_cast_expression.
        let cast_tree = parse("void f(void* p) { auto x = (const char*)p; }");
        assert!(!cast_tree.root().has_error(), "{}", cast_tree.sexp());
        let mut cast_kinds = Vec::new();
        collect_kinds(cast_tree.root(), &mut cast_kinds);
        assert!(
            cast_kinds.iter().any(|k| k == "c_style_cast_expression"),
            "missing c_style_cast_expression: {cast_kinds:?}"
        );

        // Adversarial negative tests
        let invalid = [
            "void f(void* p) { auto x = (const char*) ; }",
            "void f(void* p) { auto x = (const) p; }",
            "template <typename T> static constexpr bool v<T> = ;",
            "namespace [[deprecated(]] bad {}",
            "struct Bad<int> final : ;",
            "struct Bad:: { int x; };",
            "using Bad = int[;",
            "template <typename T> void f() { auto n = sizeof(T[); }",
            "int f(wchar_t* [) { return 0; }",
            "REG(BM_Foo)->;",
            "void run() { operator()<bool(value); }",
            "void f() { CHECK(\"a\" value); }",
            "void f() { call(\"answer\" _a); }",
            "template <class T, Unbound = 0> void bad() {}",
        ];
        for src in invalid {
            let tree = parse(src);
            assert!(
                tree.root().has_error(),
                "expected C++ syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn smart_cpp_spec_constructs_positive_and_negative() {
        let valid = [
            // ISO C++11 §14.1 named non-type template parameter of bound-qualified member type
            "struct Outer { enum Kind { A, B }; template <Kind k> void set(); }; template <Outer::Kind k> inline void Outer::set() {}",
            // ISO C++11 §7.1.3 using declaration with unresolved macro operator name
            "using a::b::MY_OP(_json);",
            // ISO C++11 §7.1.6.1 / §8.3.5 cv-qualified primitive pointers in type_descriptor / casts
            "void f(void* p) { auto a = static_cast<char volatile*>(p); }",
            // Top-level pragma/warning macro calls with space-separated words or numeric codes
            "MY_PRAGMA(clang diagnostic ignored \"-Wmismatched-tags\")\nnamespace n {}",
            "MY_WARN_PUSH(4251 5046)\nnamespace n {}",
            "MY_DEFINE_TRAIT(lt, <)\nMY_DEFINE_TRAIT(ne, !=)",
            // ISO C++17 class key with attribute followed by unresolved export/linkage macro
            "class [[nodiscard]] MY_API Widget {};",
            // Generic access-specifier macro inside class body
            "class Box { MY_PRIVATE_FOR_TEST: int x_ = 0; };",
            // ISO C++11 §14.5.5 partial/explicit class template specialization forward declaration
            "template <typename T> class Ptr {}; template <typename T> class Ptr<T[]>;",
            // ISO C++11 §7.1.2 inline out-of-line qualified constructor/destructor/conversion
            "struct S { S(); ~S(); operator bool() const; }; inline S::S() = default; inline S::~S() = default; inline S::operator bool() const { return true; }",
            // ISO C++11 §3.3.1 parameter shadowing a bound type name
            "class Logger; struct Reg { bool set(Logger *Logger); };",
            // ISO C++11 §8.3.5 named function-pointer parameter with reference return type
            "struct Stream { Stream& operator<<(std::ostream& (*fn)(std::ostream&)) { return *this; } };",
            // Multiple direct-initialized declarators
            "void f() { Unbound a(1), b(2); }",
            // Generic class-scope empty/arg macro without trailing semicolon
            "class A { public: int x; MY_WARN_POP() };",
            // Generic namespace/template-scope `static MACRO fn`
            "template <typename T> static MY_INLINE bool ok(const T* p) noexcept { return p != nullptr; }",
            // Preprocessor conditionals inside template/call argument lists
            "using T = Pair<int,\n#ifdef EXTRA\nchar,\n#endif\ndouble>;",
            "void f() { call(a,\n#ifdef EXTRA\nb,\n#endif\nc); }",
            // Generic body-less try/catch-style macro tail
            "void f() { MY_TRY { work(); } MY_CATCH(err) }",
            // Top-level benchmark/registrar macro chain with primitive/bound type args
            "REG_TMPL(Bench, char, ns::kDefault)->Range(0, 1 << 16);",
            // ISO C++11 §7.1.3 typedef with unresolved source type (plain, pointer, const pointer)
            "typedef Unbound Alias;\ntypedef Unbound* AliasPtr;\ntypedef const Unbound* ConstAliasPtr;",
            // ISO C++17/20/23 lambda specifiers: noexcept, mutable noexcept, constexpr, consteval
            "void f() { const auto g = [](const char* p) noexcept { return p != nullptr; }; }",
            "void f() { const auto g = [](int x) mutable noexcept -> int { return x + 1; }; }",
            "void f() { const auto g = [](int x) constexpr noexcept { return x; }; }",
            "void f() { const auto g = [](int x) consteval { return x; }; }",
            // ISO C++11 §7.1.1 extern + unresolved linkage/TLS modifier macro
            "extern MY_TLS MyState g_state;",
            // Unresolved pointer nullability/qualifier macro inside template argument lists
            "struct Node {}; void f() { std::vector<const Node* my_nonnull> items; }",
            // ISO C++11 §8.3.2 rvalue reference to pointer (named and unnamed)
            "void f(char*&& p, const char*&& q) {}",
            "void f(char*&&) { return; }",
            // ISO C++11 §11.3 friend declaration without elaborated type specifier
            "struct Host { friend Peer; };",
            // Unresolved return/reference type in function-type template arguments
            "struct S { static std::function<Slot&(Slot*)> fn; static std::function<Slot(Slot*)> fn2; };",
            // Preprocessor conditional guarding an `if` header and operator/function signatures
            "void f(bool flag) {\n#if USE_CHECK\n  if (flag)\n#endif\n  { return; }\n}",
            "#if HAS_SPACESHIP\ninline bool operator<=>(const int a, const int b) noexcept\n#else\ninline bool operator<(const int a, const int b) noexcept\n#endif\n{ return a < b; }",
            "#if USE_WMAIN\nextern \"C\" int __cdecl wmain(int argc, wchar_t* argv[], wchar_t* []) {\n#else\nint main(int argc, char* argv[]) {\n#endif\n  return 0;\n}",
        ];
        for src in valid {
            let tree = parse(src);
            assert!(
                !tree.root().has_error(),
                "expected clean C++ parse for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }

        // Choice-0 precedence check: `(std::a) + 1` must remain additive_expression, NOT a cast.
        let expr_tree = parse("int f() { return (std::a) + 1; }");
        assert!(!expr_tree.root().has_error(), "{}", expr_tree.sexp());
        let mut expr_kinds = Vec::new();
        collect_kinds(expr_tree.root(), &mut expr_kinds);
        assert!(expr_kinds.iter().any(|k| k == "additive_expression"));
        assert!(!expr_kinds.iter().any(|k| k == "c_style_cast_expression"));

        // Adversarial negative tests
        let invalid = [
            "void f() { target(1,); }",
            "class A final final {};",
            "void f() { auto g = [](int x) noexcept noexcept { return x; }; }",
            "void f() { auto g = [](int x) -> { return x; }; }",
            "struct Bad { friend ; };",
            "typedef Unbound ;",
            "void f(char*&& ;) {}",
            "MY_DEFINE_TRAIT(lt, +)",
            "struct S { static std::function<Slot&(> fn; };",
            "class [[nodiscard]] MY_API final final {};",
        ];
        for src in invalid {
            let tree = parse(src);
            assert!(
                tree.root().has_error(),
                "expected C++ syntax error for:\n{src}\ngot:\n{}",
                tree.sexp()
            );
        }
    }
}
