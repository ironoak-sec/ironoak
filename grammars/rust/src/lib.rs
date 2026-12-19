//! A useful Rust syntax subset for the assembly runtime.
//!
//! This grammar supports ASCII identifiers, functions, basic items, named
//! and tuple structs, enum payloads, simple generic declarations and bounds,
//! lifetimes, impl blocks, blocks, local bindings, control flow, paths, calls,
//! fields, indexing, references, and precedence-ordered expressions. It supports
//! balanced macro invocation groups and structured macro definitions.
//! It supports bounded trait declarations, generic impl
//! where clauses, and a limited match-pattern subset. Raw strings support
//! zero to three hashes. It omits nested comments and Unicode identifiers.
//! Block comments are not nested. Lexer keywords are reserved in all positions.

use std::sync::OnceLock;

use ironoak_abi::Grammar;
use ironoak_grammar::{GrammarBuilder, Limits, OwnedGrammar, Regex};

/// Returns immutable tables that remain valid for the life of the process.
pub fn grammar() -> &'static Grammar {
    tables().as_abi()
}

/// Returns owned compiled Rust grammar tables.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(|| build().expect("valid built-in Rust grammar"))
}

fn build() -> Result<OwnedGrammar, ironoak_grammar::CompileError> {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    g.limits(Limits {
        max_nfa_states: 65_536,
        max_dfa_states: 16_384,
        max_lr_states: 16_384,
        max_lr_items: 8_000_000,
        ..Limits::default()
    });
    let mut tokens = Vec::new();
    let kws = [
        "fn", "let", "mut", "pub", "struct", "enum", "impl", "use", "mod", "const", "static",
        "type", "if", "else", "while", "for", "in", "loop", "break", "continue", "return", "as",
        "true", "false", "self", "Self", "async", "await", "trait", "where", "move", "match",
    ];
    let mut kw = Vec::new();
    for word in kws {
        kw.push(g.terminal(format!("keyword_{word}"), Regex::literal(word), false));
    }
    let (
        fn_kw,
        let_kw,
        mut_kw,
        pub_kw,
        struct_kw,
        enum_kw,
        impl_kw,
        use_kw,
        mod_kw,
        const_kw,
        static_kw,
        type_kw,
        if_kw,
        else_kw,
        while_kw,
        for_kw,
        in_kw,
        loop_kw,
        break_kw,
        continue_kw,
        return_kw,
        as_kw,
        true_kw,
        false_kw,
        self_kw,
        self_type_kw,
        async_kw,
        await_kw,
        trait_kw,
        where_kw,
        move_kw,
    ) = (
        kw[0], kw[1], kw[2], kw[3], kw[4], kw[5], kw[6], kw[7], kw[8], kw[9], kw[10], kw[11],
        kw[12], kw[13], kw[14], kw[15], kw[16], kw[17], kw[18], kw[19], kw[20], kw[21], kw[22],
        kw[23], kw[24], kw[25], kw[26], kw[27], kw[28], kw[29], kw[30],
    );
    let match_kw = kw[31];
    let ref_kw = g.terminal("keyword_ref", Regex::literal("ref"), false);
    tokens.push(ref_kw);
    let dyn_kw = g.terminal("keyword_dyn", Regex::literal("dyn"), false);
    tokens.push(dyn_kw);
    let macro_rules_kw = g.terminal("keyword_macro_rules", Regex::literal("macro_rules"), false);
    tokens.push(macro_rules_kw);
    let extern_kw = g.terminal("keyword_extern", Regex::literal("extern"), false);
    let crate_kw = g.terminal("keyword_crate", Regex::literal("crate"), false);
    let unsafe_kw = g.terminal("keyword_unsafe", Regex::literal("unsafe"), false);
    let super_kw = g.terminal("keyword_super", Regex::literal("super"), false);
    let union_kw = g.terminal("keyword_union", Regex::literal("union"), false);
    let default_kw = g.terminal("keyword_default", Regex::literal("default"), false);
    let try_kw = g.terminal("keyword_try", Regex::literal("try"), false);
    let gen_kw = g.terminal("keyword_gen", Regex::literal("gen"), false);
    let yield_kw = g.terminal("keyword_yield", Regex::literal("yield"), false);
    let raw_kw = g.terminal("keyword_raw", Regex::literal("raw"), false);
    tokens.extend([
        extern_kw, crate_kw, unsafe_kw, super_kw, union_kw, default_kw, try_kw, gen_kw, yield_kw,
        raw_kw,
    ]);
    let punct = [
        "{", "}", "(", ")", "[", "]", ";", ",", ":", "::", ".", "..", "->", "=", "+", "-", "*",
        "/", "%", "!", "&", "|", "^", "<", ">", "<=", ">=", "==", "!=", "&&", "||", "+=", "-=",
        "*=", "/=", "%=", "#", "?",
    ];
    let mut p = Vec::new();
    for s in punct {
        let t = g.terminal(s, Regex::literal(s), false);
        tokens.push(t);
        p.push(t);
    }
    let (
        lb,
        rb,
        lp,
        rp,
        ls,
        rs,
        semi,
        comma,
        colon,
        path_sep,
        dot,
        range,
        arrow,
        eq,
        plus,
        minus,
        star,
        slash,
        percent,
        bang,
        amp,
        pipe,
        caret,
        lt,
        gt,
        le,
        ge,
        eqeq,
        ne,
        andand,
        oror,
        add_eq,
        sub_eq,
        mul_eq,
        div_eq,
        rem_eq,
        hash,
        question,
    ) = (
        p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], p[8], p[9], p[10], p[11], p[12], p[13],
        p[14], p[15], p[16], p[17], p[18], p[19], p[20], p[21], p[22], p[23], p[24], p[25], p[26],
        p[27], p[28], p[29], p[30], p[31], p[32], p[33], p[34], p[35], p[36], p[37],
    );
    let ident = identifier();
    let inclusive_range = g.terminal("punct_..=", Regex::literal("..="), false);
    let ellipsis = g.terminal("punct_...", Regex::literal("..."), false);
    let shl = g.terminal("<<", Regex::literal("<<"), false);
    let shl_eq = g.terminal("<<=", Regex::literal("<<="), false);
    let shr_eq = g.terminal(">>=", Regex::literal(">>="), false);
    tokens.extend([inclusive_range, ellipsis, shl, shl_eq, shr_eq]);
    let at = g.terminal("@", Regex::literal("@"), false);
    let single_quote = g.terminal("single_quote", Regex::literal("'"), false);
    tokens.extend([at, single_quote]);
    let identifier = g.terminal("identifier", ident.clone(), true);
    let integer = g.terminal("integer", integer_pattern(), true);
    let float = g.terminal("float", float_pattern(), true);
    let raw_string = raw_quoted("r", 255);
    let raw_byte_string = raw_quoted("br", 127);
    let raw_c_string = raw_quoted("cr", 255);
    let letter = Regex::choice([Regex::range(b'a', b'z'), Regex::range(b'A', b'Z')]);
    let part = Regex::choice([letter.clone(), Regex::range(b'0', b'9'), Regex::byte(b'_')]);
    let raw_suffix = Regex::sequence([
        Regex::choice([letter, Regex::sequence([Regex::byte(b'_'), part.clone()])]),
        part.zero_or_more(),
    ])
    .optional();
    let string = g.terminal(
        "string",
        Regex::choice([
            quoted(b'"', true, 256, true),
            Regex::sequence([Regex::byte(b'c'), c_string_quoted()]),
            Regex::sequence([raw_string.clone(), raw_suffix.clone()]),
            Regex::sequence([raw_c_string, raw_suffix.clone()]),
        ]),
        true,
    );
    let character = g.terminal("character", quoted(b'\'', false, 256, false), true);
    let byte_string = g.terminal(
        "byte_string",
        Regex::choice([
            Regex::sequence([Regex::byte(b'b'), quoted(b'"', true, 128, true)]),
            Regex::sequence([raw_byte_string.clone(), raw_suffix]),
        ]),
        true,
    );
    let byte_character = g.terminal(
        "byte_character",
        Regex::sequence([Regex::byte(b'b'), quoted(b'\'', false, 128, false)]),
        true,
    );
    // Keep this terminal outside every production, including macro token lists.
    // Longer valid suffixes win, but a lone underscore must cause a parse error.
    g.terminal(
        "invalid_raw_string_suffix",
        Regex::sequence([
            Regex::choice([raw_string, raw_byte_string]),
            Regex::byte(b'_'),
        ]),
        false,
    );
    let lifetime = g.terminal(
        "lifetime",
        Regex::sequence([
            Regex::literal("'"),
            Regex::sequence([
                Regex::choice([
                    Regex::range(b'a', b'z'),
                    Regex::range(b'A', b'Z'),
                    Regex::byte(b'_'),
                ]),
                Regex::choice([
                    Regex::range(b'a', b'z'),
                    Regex::range(b'A', b'Z'),
                    Regex::range(b'0', b'9'),
                    Regex::byte(b'_'),
                ])
                .zero_or_more(),
            ]),
        ]),
        true,
    );
    let dollar = g.terminal("$", Regex::literal("$"), false);
    let fat_arrow = g.terminal("=>", Regex::literal("=>"), false);
    tokens.extend([dollar, fat_arrow]);
    tokens.push(lifetime);
    for s in [
        identifier,
        integer,
        float,
        string,
        character,
        byte_string,
        byte_character,
    ] {
        tokens.push(s);
    }
    let bit_and_eq = g.terminal("&=", Regex::literal("&="), false);
    let bit_xor_eq = g.terminal("^=", Regex::literal("^="), false);
    let bit_or_eq = g.terminal("|=", Regex::literal("|="), false);
    tokens.extend([bit_and_eq, bit_xor_eq, bit_or_eq]);
    let inner_attribute_start = g.terminal("inner_attribute_start", Regex::literal("#!"), false);
    tokens.push(inner_attribute_start);
    g.skip("whitespace", Regex::bytes(b" \t\r\n").one_or_more());
    g.skip(
        "shebang",
        Regex::choice([
            Regex::literal("#!\n"),
            Regex::literal("#!\r\n"),
            Regex::sequence([
                Regex::literal("#!"),
                Regex::Bytes(vec![(0, b'\n' - 1), (b'\n' + 1, b'[' - 1), (b'[' + 1, 255)]),
                Regex::Bytes(vec![(0, b'\n' - 1), (b'\n' + 1, 255)]).zero_or_more(),
            ]),
        ]),
    );
    g.skip(
        "line_comment",
        Regex::sequence([
            Regex::literal("//"),
            Regex::Bytes(vec![(0, b'\n' - 1), (b'\n' + 1, 255)]).zero_or_more(),
        ]),
    );
    g.skip("block_comment", nested_block_comment(3));

    let ident = g.nonterminal("ident_name", false);
    let document = g.nonterminal("source_file", true);
    let items = g.nonterminal("items", false);
    let item = g.nonterminal("item", false);
    let function = g.nonterminal("function_item", true);
    let fn_qualifiers = g.nonterminal("function_qualifiers", false);
    let opt_generics = g.nonterminal("optional_generics", false);
    let opt_return_ty = g.nonterminal("optional_return_type", false);
    let opt_where = g.nonterminal("optional_where_clause", false);
    let opt_abi = g.nonterminal("optional_abi", false);
    let union_item = g.nonterminal("union_item", true);
    let extern_block_item = g.nonterminal("extern_block_item", true);
    let extern_members = g.nonterminal("extern_members", false);
    let extern_member = g.nonterminal("extern_member", false);
    let unsafe_block = g.nonterminal("unsafe_block_expression", true);
    let const_block = g.nonterminal("const_block_expression", true);
    let try_block = g.nonterminal("try_block_expression", true);
    let gen_block = g.nonterminal("gen_block_expression", true);
    let lifetime_list = g.nonterminal("lifetime_list", false);
    let use_capture_args = g.nonterminal("use_capture_args", false);
    let use_capture_arg = g.nonterminal("use_capture_arg", false);
    let attr_arg = g.nonterminal("attributed_argument", false);
    let label_prefix = g.nonterminal("label_prefix", false);
    let function_inner_block = g.nonterminal("function_inner_block", true);
    let function_inner_attributes = g.nonterminal("function_inner_attributes", true);
    let function_inner_attribute = g.nonterminal("function_inner_attribute", true);
    let visibility = g.nonterminal("visibility", false);
    let pub_visibility = g.nonterminal("pub_visibility", false);
    let params = g.nonterminal("parameters", true);
    let param_list = g.nonterminal("parameter_list", false);
    let param = g.nonterminal("parameter", true);
    let parameter_attributes = g.nonterminal("parameter_attributes", true);
    let typed_receiver = g.nonterminal("typed_receiver", true);
    let pattern = g.nonterminal("pattern", true);
    let binding_pattern = g.nonterminal("binding_pattern", true);
    let reference_pattern = g.nonterminal("reference_pattern", true);
    let ref_binding_pattern = g.nonterminal("ref_binding_pattern", true);
    let match_pattern = g.nonterminal("match_pattern", true);
    let nested_pattern_alternatives = g.nonterminal("nested_pattern_alternatives", true);
    let struct_pattern = g.nonterminal("struct_pattern", true);
    let struct_pattern_fields = g.nonterminal("struct_pattern_fields", true);
    let struct_pattern_field_list = g.nonterminal("struct_pattern_field_list", false);
    let struct_pattern_field = g.nonterminal("struct_pattern_field", true);
    let struct_pattern_rest = g.nonterminal("struct_pattern_rest", true);
    let tuple_pattern = g.nonterminal("tuple_pattern", true);
    let tuple_struct_pattern = g.nonterminal("tuple_struct_pattern", true);
    let tuple_struct_rest = g.nonterminal("tuple_struct_rest", true);
    let tuple_pattern_tail = g.nonterminal("tuple_pattern_tail", false);
    let pattern_list = g.nonterminal("pattern_list", false);
    let slice_pattern = g.nonterminal("slice_pattern", true);
    let closure_params = g.nonterminal("closure_parameters", true);
    let ty = g.nonterminal("type", true);
    let ty_no_bounds = g.nonterminal("type_no_bounds", true);
    let grouped_type = g.nonterminal("grouped_type", true);
    let grouped_dynamic_type = g.nonterminal("grouped_dynamic_type", true);
    let long_tuple_type = g.nonterminal("long_tuple_type", true);
    let long_tuple_elements = g.nonterminal("long_tuple_type_elements", false);
    let array_length = g.nonterminal("array_length", true);
    let macro_type = g.nonterminal("macro_type", true);
    let cast_type = g.nonterminal("cast_type", true);
    let path = g.nonterminal("path", true);
    let crate_identifier = g.nonterminal("crate_identifier", true);
    let block = g.nonterminal("block", true);
    let stmts = g.nonterminal("statements", false);
    let stmt = g.nonterminal("statement", false);
    let empty_statement = g.nonterminal("empty_statement", true);
    let attributed_stmt = g.nonterminal("attributed_statement", true);
    let statement_attributes = g.nonterminal("statement_attributes", false);
    let local = g.nonterminal("let_statement", true);
    let local_initializer = g.nonterminal("local_initializer", true);
    let block_initializer = g.nonterminal("block_initializer", true);
    let expr = g.nonterminal("expression", true);
    let assign = g.nonterminal("assignment_expression", true);
    let logic_or = g.nonterminal("logical_or_expression", true);
    let logic_and = g.nonterminal("logical_and_expression", true);
    let compare = g.nonterminal("comparison_expression", true);
    let comparable = g.nonterminal("nonrange_comparison_expression", true);
    let full_range = g.nonterminal("full_range_expression", true);
    let prefix_range = g.nonterminal("prefix_range_expression", true);
    let bit_or = g.nonterminal("bitwise_or_expression", true);
    let bit_xor = g.nonterminal("bitwise_xor_expression", true);
    let bit_and = g.nonterminal("bitwise_and_expression", true);
    let additive = g.nonterminal("additive_expression", true);
    let multiplicative = g.nonterminal("multiplicative_expression", true);
    let cast = g.nonterminal("cast_expression", true);
    let unary = g.nonterminal("unary_expression", true);
    let postfix = g.nonterminal("postfix_expression", true);
    let primary = g.nonterminal("primary_expression", true);
    let statement_expr = g.nonterminal("statement_expression", true);
    let statement_assign = g.nonterminal("statement_assignment_expression", true);
    let statement_or = g.nonterminal("statement_logical_or_expression", true);
    let statement_and = g.nonterminal("statement_logical_and_expression", true);
    let statement_compare = g.nonterminal("statement_comparison_expression", true);
    let statement_comparable = g.nonterminal("statement_nonrange_comparison_expression", true);
    let statement_prefix_range = g.nonterminal("statement_prefix_range_expression", true);
    let statement_bit_or = g.nonterminal("statement_bitwise_or_expression", true);
    let statement_bit_xor = g.nonterminal("statement_bitwise_xor_expression", true);
    let statement_bit_and = g.nonterminal("statement_bitwise_and_expression", true);
    let statement_add = g.nonterminal("statement_additive_expression", true);
    let statement_mul = g.nonterminal("statement_multiplicative_expression", true);
    let statement_cast = g.nonterminal("statement_cast_expression", true);
    let statement_unary = g.nonterminal("statement_unary_expression", true);
    let statement_postfix = g.nonterminal("statement_postfix_expression", true);
    let statement_primary = g.nonterminal("statement_primary_expression", true);
    let bare_match_expr = g.nonterminal("bare_match_expression", true);
    let bare_match_assign = g.nonterminal("bare_match_assignment_expression", true);
    let bare_match_or = g.nonterminal("bare_match_logical_or_expression", true);
    let bare_match_and = g.nonterminal("bare_match_logical_and_expression", true);
    let bare_match_compare = g.nonterminal("bare_match_comparison_expression", true);
    let bare_match_bit_or = g.nonterminal("bare_match_bitwise_or_expression", true);
    let bare_match_bit_xor = g.nonterminal("bare_match_bitwise_xor_expression", true);
    let bare_match_bit_and = g.nonterminal("bare_match_bitwise_and_expression", true);
    let bare_match_add = g.nonterminal("bare_match_additive_expression", true);
    let bare_match_mul = g.nonterminal("bare_match_multiplicative_expression", true);
    let bare_match_cast = g.nonterminal("bare_match_cast_expression", true);
    let bare_match_unary = g.nonterminal("bare_match_unary_expression", true);
    let bare_match_postfix = g.nonterminal("bare_match_postfix_expression", true);
    let bare_match_primary = g.nonterminal("bare_match_primary_expression", true);
    let condition_expr = g.nonterminal("condition_expression", true);
    let condition_assign = g.nonterminal("condition_assignment_expression", true);
    let condition_or = g.nonterminal("condition_logical_or_expression", true);
    let condition_and = g.nonterminal("condition_logical_and_expression", true);
    let condition_compare = g.nonterminal("condition_comparison_expression", true);
    let condition_comparable = g.nonterminal("condition_nonrange_comparison_expression", true);
    let condition_prefix_range = g.nonterminal("condition_prefix_range_expression", true);
    let condition_bit_or = g.nonterminal("condition_bitwise_or_expression", true);
    let condition_bit_xor = g.nonterminal("condition_bitwise_xor_expression", true);
    let condition_bit_and = g.nonterminal("condition_bitwise_and_expression", true);
    let condition_add = g.nonterminal("condition_additive_expression", true);
    let condition_mul = g.nonterminal("condition_multiplicative_expression", true);
    let condition_cast = g.nonterminal("condition_cast_expression", true);
    let condition_unary = g.nonterminal("condition_unary_expression", true);
    let condition_postfix = g.nonterminal("condition_postfix_expression", true);
    let condition_primary = g.nonterminal("condition_primary_expression", true);
    let condition_closure = g.nonterminal("condition_closure_expression", true);
    let [
        comparable_tail,
        bit_or_tail,
        bit_xor_tail,
        bit_and_tail,
        add_tail,
        mul_tail,
        cast_tail,
    ] = [
        "nonrange_comparison_expression_trailing_cast",
        "bitwise_or_expression_trailing_cast",
        "bitwise_xor_expression_trailing_cast",
        "bitwise_and_expression_trailing_cast",
        "additive_expression_trailing_cast",
        "multiplicative_expression_trailing_cast",
        "cast_expression_trailing_cast",
    ]
    .map(|name| g.nonterminal(name, true));
    let [
        condition_comparable_tail,
        condition_bit_or_tail,
        condition_bit_xor_tail,
        condition_bit_and_tail,
        condition_add_tail,
        condition_mul_tail,
        condition_cast_tail,
    ] = [
        "condition_nonrange_comparison_expression_trailing_cast",
        "condition_bitwise_or_expression_trailing_cast",
        "condition_bitwise_xor_expression_trailing_cast",
        "condition_bitwise_and_expression_trailing_cast",
        "condition_additive_expression_trailing_cast",
        "condition_multiplicative_expression_trailing_cast",
        "condition_cast_expression_trailing_cast",
    ]
    .map(|name| g.nonterminal(name, true));
    let [
        statement_comparable_tail,
        statement_bit_or_tail,
        statement_bit_xor_tail,
        statement_bit_and_tail,
        statement_add_tail,
        statement_mul_tail,
        statement_cast_tail,
    ] = [
        "statement_nonrange_comparison_expression_trailing_cast",
        "statement_bitwise_or_expression_trailing_cast",
        "statement_bitwise_xor_expression_trailing_cast",
        "statement_bitwise_and_expression_trailing_cast",
        "statement_additive_expression_trailing_cast",
        "statement_multiplicative_expression_trailing_cast",
        "statement_cast_expression_trailing_cast",
    ]
    .map(|name| g.nonterminal(name, true));
    let struct_expr = g.nonterminal("struct_expression", true);
    let struct_expr_fields = g.nonterminal("struct_expression_fields", true);
    let struct_expr_field_list = g.nonterminal("struct_expression_field_list", false);
    let struct_expr_field = g.nonterminal("struct_expression_field", true);
    let struct_expr_field_attributes = g.nonterminal("struct_expression_field_attributes", false);
    let struct_update = g.nonterminal("struct_update", true);
    let tuple_expr = g.nonterminal("tuple_expression", true);
    let tuple_expr_tail = g.nonterminal("tuple_expression_tail", false);
    let tuple_expr_elements = g.nonterminal("tuple_expression_elements", false);
    let function_type = g.nonterminal("function_pointer_type", true);
    let function_type_params = g.nonterminal("function_type_parameters", true);
    let function_type_list = g.nonterminal("function_type_parameter_list", false);
    let callable_bound = g.nonterminal("callable_trait_bound", true);
    let dynamic_trait_object = g.nonterminal("dynamic_trait_object_type", true);
    let higher_ranked_bound = g.nonterminal("higher_ranked_trait_bound", true);
    let higher_ranked_reference_type = g.nonterminal("higher_ranked_reference_type", true);
    let macro_item = g.nonterminal("macro_invocation_item", true);
    let args = g.nonterminal("arguments", true);
    let arg_list = g.nonterminal("argument_list", false);
    let block_argument = g.nonterminal("block_argument", true);
    let tail = g.nonterminal("block_tail", false);
    let tail_return = g.nonterminal("block_tail_return_expression", true);
    let tail_break = g.nonterminal("block_tail_break_expression", true);
    let continuation = g.nonterminal("block_continuation", false);
    let bare_match_continuation = g.nonterminal("bare_match_continuation", false);
    let nonempty_statement = g.nonterminal("nonempty_statement", false);
    let if_expr = g.nonterminal("if_expression", true);
    let if_statement = g.nonterminal("if_statement", true);
    let loop_expr = g.nonterminal("loop_expression", true);
    let while_expr = g.nonterminal("while_expression", true);
    let for_expr = g.nonterminal("for_expression", true);
    let match_expr = g.nonterminal("match_expression", true);
    let match_arms = g.nonterminal("match_arms", false);
    let match_arm_list = g.nonterminal("match_arm_list", false);
    let match_arm = g.nonterminal("match_arm", true);
    let struct_item = g.nonterminal("struct_item", true);
    let trait_item = g.nonterminal("trait_item", true);
    let trait_members = g.nonterminal("trait_members", false);
    let trait_member = g.nonterminal("trait_member", true);
    let associated_type = g.nonterminal("associated_type", true);
    let associated_constant = g.nonterminal("associated_constant", true);
    let trait_method = g.nonterminal("trait_method", true);
    let where_clause = g.nonterminal("where_clause", false);
    let where_predicates = g.nonterminal("where_predicates", false);
    let where_predicate = g.nonterminal("where_predicate", true);
    let fields = g.nonterminal("fields", false);
    let field = g.nonterminal("field", true);
    let enum_item = g.nonterminal("enum_item", true);
    let variants = g.nonterminal("variants", false);
    let variant = g.nonterminal("variant", true);
    let variant_attributes = g.nonterminal("variant_attributes", false);
    let impl_item = g.nonterminal("impl_item", true);
    let use_item = g.nonterminal("use_item", true);
    let extern_crate_item = g.nonterminal("extern_crate_item", true);
    let extern_crate_name = g.nonterminal("extern_crate_name", true);
    let use_tree = g.nonterminal("use_tree", true);
    let use_tree_list = g.nonterminal("use_tree_list", false);
    let alias_item = g.nonterminal("type_alias", true);
    let const_item = g.nonterminal("const_item", true);
    let static_item = g.nonterminal("static_item", true);
    let const_function = g.nonterminal("const_function", true);
    let outer_attributes = g.nonterminal("outer_attributes", false);
    let outer_attribute = g.nonterminal("outer_attribute", true);
    let meta_item = g.nonterminal("meta_item", true);
    let meta_items = g.nonterminal("meta_items", false);
    let module_item = g.nonterminal("module_item", true);
    let type_path = g.nonterminal("type_path", true);
    let qualified_type = g.nonterminal("qualified_type", true);
    let qualified_expression = g.nonterminal("qualified_expression", true);
    let type_path_segment = g.nonterminal("type_path_segment", false);
    let type_arguments = g.nonterminal("type_arguments", true);
    let type_argument_list = g.nonterminal("type_argument_list", false);
    let type_argument = g.nonterminal("type_argument", true);
    let generic_param_list = g.nonterminal("generic_parameter_list", false);
    let generic_param = g.nonterminal("generic_parameter", true);
    let const_generic_param = g.nonterminal("const_generic_parameter", true);
    let bounds = g.nonterminal("type_bounds", true);
    let tuple_fields = g.nonterminal("tuple_fields", true);
    let tuple_field_list = g.nonterminal("tuple_field_list", false);
    let tuple_field = g.nonterminal("tuple_field", true);
    let inner_attribute = g.nonterminal("inner_attribute", true);
    let closure = g.nonterminal("closure_expression", true);
    let borrowed_closure = g.nonterminal("borrowed_closure_expression", false);
    let condition_borrowed_closure = g.nonterminal("condition_borrowed_closure_expression", false);
    let async_block = g.nonterminal("async_block_expression", true);
    let macro_group = g.nonterminal("macro_token_group", true);
    let nonbrace_macro_group = g.nonterminal("nonbrace_macro_token_group", true);
    let brace_macro_group = g.nonterminal("brace_macro_token_group", true);
    let macro_tokens = g.nonterminal("macro_token_contents", false);
    let macro_token = g.nonterminal("macro_token_tree", true);
    let macro_rules_definition = g.nonterminal("macro_rules_definition", true);
    let macro_rules_arms = g.nonterminal("macro_rules_arms", false);
    let macro_rules_tail = g.nonterminal("macro_rules_tail", false);
    let macro_rule = g.nonterminal("macro_rule", true);
    let macro_matcher = g.nonterminal("macro_matcher", true);
    let macro_matcher_tokens = g.nonterminal("macro_matcher_tokens", false);
    let macro_matcher_nonempty = g.nonterminal("macro_matcher_nonempty", false);
    let macro_matcher_token = g.nonterminal("macro_matcher_token", true);
    let macro_metavariable = g.nonterminal("macro_metavariable", true);
    let macro_matcher_repetition = g.nonterminal("macro_matcher_repetition", true);
    let macro_transcriber = g.nonterminal("macro_transcriber", true);
    let macro_transcriber_tokens = g.nonterminal("macro_transcriber_tokens", false);
    let macro_transcriber_token = g.nonterminal("macro_transcriber_token", true);
    let macro_substitution = g.nonterminal("macro_substitution", true);
    let macro_transcriber_repetition = g.nonterminal("macro_transcriber_repetition", true);

    // Contextual keywords (`default`, `union`, `raw`) are also valid identifiers everywhere.
    let ident_rules = [
        (g.production_id(ident, [identifier]), identifier),
        (g.production_id(ident, [default_kw]), default_kw),
        (g.production_id(ident, [union_kw]), union_kw),
        (g.production_id(ident, [raw_kw]), raw_kw),
    ];
    // Rust 2024 `gen` is a valid identifier in member/fn/field/qualified-path positions
    // while keeping bare `gen { ... }` unambiguous as `gen_block_expression`.
    let member_ident = g.nonterminal("member_ident", false);
    g.production(member_ident, [ident]);
    g.production(member_ident, [gen_kw]);

    let module_items = g.nonterminal("module_items", false);
    g.production(document, [module_items]);
    g.production(module_items, [items, outer_attributes]);
    g.production(items, []);
    g.production(items, [items, item]);
    g.production(item, [outer_attributes, function]);
    g.production(item, [outer_attributes, struct_item]);
    g.production(item, [outer_attributes, union_item]);
    g.production(item, [outer_attributes, enum_item]);
    g.production(item, [outer_attributes, impl_item]);
    g.production(item, [outer_attributes, trait_item]);
    g.production(item, [outer_attributes, use_item]);
    g.production(item, [outer_attributes, extern_crate_item]);
    g.production(item, [outer_attributes, extern_block_item]);
    g.production(item, [outer_attributes, alias_item]);
    g.production(item, [outer_attributes, const_item]);
    g.production(item, [outer_attributes, static_item]);
    g.production(item, [outer_attributes, module_item]);
    g.production(item, [outer_attributes, macro_item]);
    g.production(item, [outer_attributes, macro_rules_definition]);
    // Top-level statements (allowed by tree-sitter-rust corpus).
    let top_expr = g.nonterminal("top_expression", false);
    g.production(item, [outer_attributes, local, semi]);
    g.production(item, [outer_attributes, top_expr, semi]);
    g.production(item, [outer_attributes, match_expr]);
    g.production(item, [outer_attributes, if_expr]);
    g.production(item, [outer_attributes, if_statement]);
    g.production(item, [outer_attributes, while_expr]);
    g.production(item, [outer_attributes, for_expr]);
    g.production(item, [outer_attributes, loop_expr]);
    g.production(item, [outer_attributes, async_block]);
    g.production(item, [outer_attributes, unsafe_block]);
    g.production(item, [outer_attributes, const_block]);
    g.production(item, [outer_attributes, const_block, semi]);
    g.production(item, [outer_attributes, try_block]);
    g.production(item, [outer_attributes, gen_block]);
    g.production(
        macro_rules_definition,
        [macro_rules_kw, bang, ident, lb, macro_rules_arms, rb],
    );
    g.production(
        macro_rules_definition,
        [macro_rules_kw, bang, ident, lp, macro_rules_arms, rp, semi],
    );
    g.production(
        macro_rules_definition,
        [macro_rules_kw, bang, ident, ls, macro_rules_arms, rs, semi],
    );
    g.production(macro_rules_arms, []);
    g.production(macro_rules_arms, [macro_rule, macro_rules_tail]);
    g.production(macro_rules_tail, []);
    g.production(macro_rules_tail, [semi, macro_rules_arms]);
    g.production(macro_rule, [macro_matcher, fat_arrow, macro_transcriber]);
    g.production(macro_item, [path, bang, nonbrace_macro_group, semi]);
    g.production(macro_item, [path, bang, nonbrace_macro_group]);
    g.production(macro_item, [path, bang, brace_macro_group]);
    g.production(macro_item, [path, bang, brace_macro_group, semi]);
    g.production(module_item, [visibility, mod_kw, ident, semi]);
    g.production(
        module_item,
        [visibility, mod_kw, ident, lb, module_items, rb],
    );
    g.production(opt_abi, []);
    g.production(opt_abi, [string]);
    g.production(
        extern_block_item,
        [visibility, extern_kw, lb, extern_members, rb],
    );
    g.production(
        extern_block_item,
        [visibility, extern_kw, string, lb, extern_members, rb],
    );
    g.production(
        extern_block_item,
        [unsafe_kw, extern_kw, lb, extern_members, rb],
    );
    g.production(
        extern_block_item,
        [unsafe_kw, extern_kw, string, lb, extern_members, rb],
    );
    g.production(extern_members, []);
    g.production(extern_members, [extern_members, extern_member]);
    g.production(extern_member, [outer_attributes, trait_method]);
    g.production(extern_member, [outer_attributes, static_item]);
    g.production(extern_member, [outer_attributes, alias_item]);
    g.production(extern_member, [outer_attributes, macro_item]);
    g.production(
        extern_crate_item,
        [visibility, extern_kw, crate_kw, extern_crate_name, semi],
    );
    g.production(
        extern_crate_item,
        [
            visibility,
            extern_kw,
            crate_kw,
            extern_crate_name,
            as_kw,
            ident,
            semi,
        ],
    );
    g.production(extern_crate_name, [ident]);
    g.production(extern_crate_name, [self_kw]);
    g.production(outer_attributes, []);
    g.production(outer_attributes, [outer_attributes, outer_attribute]);
    g.production(outer_attributes, [outer_attributes, inner_attribute]);
    g.production(outer_attribute, [hash, ls, meta_item, rs]);
    g.production(
        outer_attribute,
        [hash, ls, unsafe_kw, lp, meta_item, rp, rs],
    );
    g.production(inner_attribute, [hash, bang, ls, meta_item, rs]);
    g.production(
        inner_attribute,
        [hash, bang, ls, unsafe_kw, lp, meta_item, rp, rs],
    );
    let meta_value = g.nonterminal("meta_value", false);
    let meta_value_non_path = g.nonterminal("meta_value_non_path", false);
    let meta_item_closed = g.nonterminal("meta_item_closed", false);
    let meta_item_non_group_closed = g.nonterminal("meta_item_non_group_closed", false);
    let attr_punct = g.nonterminal("attr_punct", false);
    let meta_items_punct = g.nonterminal("meta_items_punct", false);
    let meta_items_end = g.nonterminal("meta_items_end", false);
    let meta_item_non_group = g.nonterminal("meta_item_non_group", false);
    let meta_token_tail = g.nonterminal("meta_token_tail", false);
    let meta_after_eq_bad = g.nonterminal("meta_after_eq_bad", false);
    let meta_after_path_sep_bad = g.nonterminal("meta_after_path_sep_bad", false);
    let meta_after_eq_path_sep_bad = g.nonterminal("meta_after_eq_path_sep_bad", false);
    let meta_after_bang_bad = g.nonterminal("meta_after_bang_bad", false);
    g.production(meta_value, [path]);
    g.production(meta_value, [meta_value_non_path]);
    g.production(meta_value_non_path, [string]);
    g.production(meta_value_non_path, [float]);
    g.production(meta_value_non_path, [integer]);
    g.production(meta_value_non_path, [minus, integer]);
    g.production(meta_value_non_path, [minus, float]);
    g.production(meta_value_non_path, [character]);
    g.production(meta_value_non_path, [byte_string]);
    g.production(meta_value_non_path, [byte_character]);
    g.production(meta_value_non_path, [true_kw]);
    g.production(meta_value_non_path, [false_kw]);
    g.production(meta_value_non_path, [lp, rp]);
    g.production(meta_value_non_path, [path, bang, macro_group]);
    let meta_non_delim_tokens: Vec<_> = tokens
        .iter()
        .chain(&kw)
        .copied()
        .filter(|tok| ![lb, rb, lp, rp, ls, rs].contains(tok))
        .collect();
    let meta_value_starts = [
        identifier,
        default_kw,
        union_kw,
        raw_kw,
        crate_kw,
        super_kw,
        self_kw,
        self_type_kw,
        path_sep,
        string,
        float,
        integer,
        character,
        byte_string,
        byte_character,
        true_kw,
        false_kw,
        minus,
    ];
    let meta_path_seg_starts = [
        identifier, default_kw, union_kw, raw_kw, gen_kw, crate_kw, super_kw, self_kw, lt, shl,
    ];
    let meta_leading_path_seg_starts = [identifier, default_kw, union_kw, raw_kw, gen_kw];
    for tok in meta_non_delim_tokens.iter().copied() {
        if ![
            comma,
            eq,
            bang,
            identifier,
            default_kw,
            union_kw,
            raw_kw,
            crate_kw,
            super_kw,
            self_kw,
            self_type_kw,
            path_sep,
            string,
            float,
            integer,
            character,
            byte_string,
            byte_character,
            true_kw,
            false_kw,
        ]
        .contains(&tok)
        {
            g.production(attr_punct, [tok]);
        }
        g.production(meta_token_tail, [tok]);
        if !meta_value_starts.contains(&tok) {
            g.production(meta_after_eq_bad, [tok]);
        }
        if !meta_path_seg_starts.contains(&tok) {
            g.production(meta_after_path_sep_bad, [tok]);
        }
        if !meta_leading_path_seg_starts.contains(&tok) {
            g.production(meta_after_eq_path_sep_bad, [tok]);
        }
        g.production(meta_after_bang_bad, [tok]);
    }
    g.production(meta_token_tail, [macro_group]);
    g.production(meta_after_eq_bad, [lb, macro_tokens, rb]);
    g.production(meta_after_eq_bad, [ls, macro_tokens, rs]);
    g.production(meta_after_eq_bad, [lp, meta_token_tail, macro_tokens, rp]);
    g.production(meta_after_path_sep_bad, [macro_group]);
    g.production(meta_after_eq_path_sep_bad, [macro_group]);
    // Exclude integer/float after minus for `meta_after_eq_bad`; keep non-number tokens.
    let meta_after_minus_bad = g.nonterminal("meta_after_minus_bad", false);
    for tok in meta_non_delim_tokens.iter().copied() {
        if ![integer, float].contains(&tok) {
            g.production(meta_after_minus_bad, [tok]);
        }
    }
    g.production(meta_after_minus_bad, [macro_group]);
    let meta_after_eq_minus_bad = g.nonterminal("meta_after_eq_minus_bad", false);
    g.production(meta_after_eq_minus_bad, [minus, meta_after_minus_bad]);
    g.production(meta_item, [path]);
    g.production(meta_item, [path, eq, path]);
    g.production(meta_item, [meta_item_closed]);
    for lit in [
        string,
        float,
        integer,
        character,
        byte_string,
        byte_character,
        true_kw,
        false_kw,
    ] {
        g.production(meta_item_closed, [lit]);
    }
    g.production(meta_item_closed, [path, eq, meta_value_non_path]);
    g.production(meta_item_closed, [path, lp, rp]);
    g.production(meta_item_closed, [path, lp, meta_items, rp]);
    g.production(meta_item_closed, [path, lp, meta_items, comma, rp]);
    g.production(meta_item_closed, [path, lp, meta_items_punct, rp]);
    g.production(meta_item_closed, [path, lp, meta_items_end, rp]);
    g.production(meta_item_closed, [path, lb, macro_tokens, rb]);
    g.production(meta_item_closed, [path, ls, macro_tokens, rs]);
    let meta_rel_path = g.nonterminal("meta_rel_path", false);
    g.production(meta_rel_path, [ident]);
    g.production(meta_rel_path, [crate_identifier]);
    g.production(meta_rel_path, [super_kw]);
    g.production(meta_rel_path, [self_kw]);
    g.production(meta_rel_path, [self_type_kw]);
    g.production(meta_rel_path, [meta_rel_path, path_sep, ident]);
    g.production(meta_rel_path, [meta_rel_path, path_sep, crate_identifier]);
    g.production(meta_rel_path, [meta_rel_path, path_sep, super_kw]);
    g.production(meta_rel_path, [meta_rel_path, path_sep, self_kw]);
    g.production(meta_item_non_group, [meta_rel_path]);
    g.production(meta_item_non_group, [meta_rel_path, eq, path]);
    g.production(meta_item_non_group, [meta_item_non_group_closed]);
    for lit in [
        string,
        float,
        integer,
        character,
        byte_string,
        byte_character,
        true_kw,
        false_kw,
    ] {
        g.production(meta_item_non_group_closed, [lit]);
    }
    g.production(
        meta_item_non_group_closed,
        [meta_rel_path, eq, meta_value_non_path],
    );
    g.production(meta_item_non_group_closed, [meta_rel_path, lp, rp]);
    g.production(
        meta_item_non_group_closed,
        [meta_rel_path, lp, meta_items, rp],
    );
    g.production(
        meta_item_non_group_closed,
        [meta_rel_path, lp, meta_items, comma, rp],
    );
    g.production(
        meta_item_non_group_closed,
        [meta_rel_path, lp, meta_items_punct, rp],
    );
    g.production(
        meta_item_non_group_closed,
        [meta_rel_path, lp, meta_items_end, rp],
    );
    g.production(
        meta_item_non_group_closed,
        [meta_rel_path, lb, macro_tokens, rb],
    );
    g.production(
        meta_item_non_group_closed,
        [meta_rel_path, ls, macro_tokens, rs],
    );
    g.production(meta_items, [meta_item]);
    g.production(meta_items, [meta_items, comma, meta_item]);
    g.production(meta_items, [meta_items, meta_item_non_group]);
    // Inside `path(...)`, allow arbitrary balanced RFC 1559 DelimTokenTree
    // sequences that diverge from structured `meta_items`.
    for tok in [attr_punct, macro_group, bang, comma, eq] {
        g.production(meta_items_punct, [tok]);
        g.production(meta_items_punct, [meta_items, comma, tok]);
    }
    g.production(meta_items_punct, [meta_items, attr_punct]);
    // After a bare `path` (or `meta_rel_path`), `(`, `[`, `{`, `=`, and `::` continue
    // structured `meta_item`; only `!` immediately breaks out to `meta_items_punct`.
    // After a closed item, `macro_group`, `!`, `::`, and `=` break out without
    // conflicting with `meta_item` shifts.
    for prefix in [vec![], vec![meta_items, comma]] {
        let mut r = prefix.clone();
        r.extend([path, bang]);
        g.production(meta_items_punct, r);
        let mut r = prefix.clone();
        r.extend([path, eq, path, eq]);
        g.production(meta_items_punct, r);
        let mut r = prefix.clone();
        r.extend([path, eq, path, macro_group]);
        g.production(meta_items_punct, r);
        for tok in [macro_group, bang, path_sep, eq] {
            let mut r = prefix.clone();
            r.extend([meta_item_closed, tok]);
            g.production(meta_items_punct, r);
        }
    }
    g.production(meta_items_punct, [meta_items, meta_rel_path, bang]);
    g.production(meta_items_punct, [meta_items, meta_rel_path, eq, path, eq]);
    g.production(
        meta_items_punct,
        [meta_items, meta_rel_path, eq, path, macro_group],
    );
    for tok in [macro_group, bang, path_sep, eq] {
        g.production(
            meta_items_punct,
            [meta_items, meta_item_non_group_closed, tok],
        );
    }
    g.production(meta_items_punct, [path_sep, meta_after_eq_path_sep_bad]);
    g.production(
        meta_items_punct,
        [meta_items, comma, path_sep, meta_after_eq_path_sep_bad],
    );
    g.production(meta_items_end, [path_sep]);
    g.production(meta_items_end, [meta_items, comma, path_sep]);
    // Partial structured prefixes followed by non-metadata tokens or closing `)`.
    for bad_eq in [meta_after_eq_bad, meta_after_eq_minus_bad] {
        g.production(meta_items_punct, [path, eq, bad_eq]);
        g.production(meta_items_punct, [meta_items, comma, path, eq, bad_eq]);
        g.production(meta_items_punct, [meta_items, meta_rel_path, eq, bad_eq]);
    }
    g.production(meta_items_end, [path, eq]);
    g.production(meta_items_end, [meta_items, comma, path, eq]);
    g.production(meta_items_end, [meta_items, meta_rel_path, eq]);
    g.production(meta_items_end, [path, eq, minus]);
    g.production(meta_items_end, [meta_items, comma, path, eq, minus]);
    g.production(meta_items_end, [meta_items, meta_rel_path, eq, minus]);
    // Trailing `::` on path / value path / standalone leading `::`.
    g.production(meta_items_punct, [path, path_sep, meta_after_path_sep_bad]);
    g.production(
        meta_items_punct,
        [meta_items, comma, path, path_sep, meta_after_path_sep_bad],
    );
    g.production(
        meta_items_punct,
        [meta_items, meta_rel_path, path_sep, meta_after_path_sep_bad],
    );
    g.production(
        meta_items_punct,
        [path, eq, path, path_sep, meta_after_path_sep_bad],
    );
    g.production(
        meta_items_punct,
        [
            meta_items,
            comma,
            path,
            eq,
            path,
            path_sep,
            meta_after_path_sep_bad,
        ],
    );
    g.production(
        meta_items_punct,
        [
            meta_items,
            meta_rel_path,
            eq,
            path,
            path_sep,
            meta_after_path_sep_bad,
        ],
    );
    g.production(
        meta_items_punct,
        [path, eq, path_sep, meta_after_eq_path_sep_bad],
    );
    g.production(
        meta_items_punct,
        [
            meta_items,
            comma,
            path,
            eq,
            path_sep,
            meta_after_eq_path_sep_bad,
        ],
    );
    g.production(
        meta_items_punct,
        [
            meta_items,
            meta_rel_path,
            eq,
            path_sep,
            meta_after_eq_path_sep_bad,
        ],
    );
    g.production(meta_items_end, [path, path_sep]);
    g.production(meta_items_end, [meta_items, comma, path, path_sep]);
    g.production(meta_items_end, [meta_items, meta_rel_path, path_sep]);
    g.production(meta_items_end, [path, eq, path, path_sep]);
    g.production(
        meta_items_end,
        [meta_items, comma, path, eq, path, path_sep],
    );
    g.production(
        meta_items_end,
        [meta_items, meta_rel_path, eq, path, path_sep],
    );
    g.production(meta_items_end, [path, eq, path_sep]);
    g.production(meta_items_end, [meta_items, comma, path, eq, path_sep]);
    g.production(meta_items_end, [meta_items, meta_rel_path, eq, path_sep]);
    // `value = path!` followed by non-group token or closing `)`.
    g.production(
        meta_items_punct,
        [path, eq, path, bang, meta_after_bang_bad],
    );
    g.production(
        meta_items_punct,
        [meta_items, comma, path, eq, path, bang, meta_after_bang_bad],
    );
    g.production(
        meta_items_punct,
        [
            meta_items,
            meta_rel_path,
            eq,
            path,
            bang,
            meta_after_bang_bad,
        ],
    );
    g.production(meta_items_end, [path, eq, path, bang]);
    g.production(meta_items_end, [meta_items, comma, path, eq, path, bang]);
    g.production(meta_items_end, [meta_items, meta_rel_path, eq, path, bang]);
    // Absorb arbitrary balanced tokens once inside `meta_items_punct`.
    g.production(meta_items_punct, [meta_items_punct, macro_token]);
    g.production(pub_visibility, [pub_kw]);
    g.production(pub_visibility, [pub_kw, lp, path, rp]);
    g.production(pub_visibility, [pub_kw, lp, in_kw, path, rp]);
    g.production(pub_visibility, [crate_kw]);
    g.production(visibility, []);
    g.production(visibility, [pub_kw]);
    g.production(visibility, [pub_kw, lp, path, rp]);
    g.production(visibility, [pub_kw, lp, in_kw, path, rp]);
    g.production(visibility, [crate_kw]);
    g.production(opt_generics, []);
    g.production(opt_generics, [lt, gt]);
    g.production(opt_generics, [lt, generic_param_list, gt]);
    g.production(opt_return_ty, []);
    g.production(opt_return_ty, [arrow, ty]);
    g.production(opt_where, []);
    g.production(opt_where, [where_clause]);
    let fn_sig_tail = g.nonterminal("fn_sig_tail", false);
    g.production(
        fn_sig_tail,
        [
            fn_kw,
            member_ident,
            opt_generics,
            lp,
            params,
            rp,
            opt_return_ty,
            opt_where,
            block,
        ],
    );
    g.production(
        fn_sig_tail,
        [
            fn_kw,
            member_ident,
            opt_generics,
            lp,
            params,
            rp,
            opt_return_ty,
            opt_where,
            function_inner_block,
        ],
    );
    let fn_method_tail = g.nonterminal("fn_method_tail", false);
    g.production(
        fn_method_tail,
        [
            fn_kw,
            member_ident,
            opt_generics,
            lp,
            params,
            rp,
            opt_return_ty,
            opt_where,
            semi,
        ],
    );
    g.production(fn_qualifiers, [default_kw]);
    g.production(const_function, [fn_sig_tail]);
    for tail_nt in [(function, fn_sig_tail), (trait_method, fn_method_tail)] {
        let (lhs, tail_sym) = tail_nt;
        // Bare `fn` and `extern [ABI] fn` use optional `visibility` (preserves empty visibility node).
        g.production(lhs, [visibility, tail_sym]);
        g.production(lhs, [visibility, extern_kw, tail_sym]);
        g.production(lhs, [visibility, extern_kw, string, tail_sym]);
        for quals in [
            vec![default_kw],
            vec![async_kw],
            vec![unsafe_kw],
            vec![const_kw, default_kw],
            vec![const_kw, unsafe_kw],
            vec![async_kw, unsafe_kw],
            vec![unsafe_kw, extern_kw],
            vec![unsafe_kw, extern_kw, string],
            vec![const_kw, extern_kw],
            vec![const_kw, extern_kw, string],
            vec![const_kw, unsafe_kw, extern_kw],
            vec![const_kw, unsafe_kw, extern_kw, string],
            vec![default_kw, unsafe_kw],
            vec![default_kw, async_kw],
            vec![default_kw, const_kw],
        ] {
            let effective_tail = if lhs == function && quals.last() == Some(&const_kw) {
                const_function
            } else {
                tail_sym
            };
            let mut rhs = quals.clone();
            rhs.push(effective_tail);
            g.production(lhs, rhs);
            let mut pub_rhs = vec![pub_visibility];
            pub_rhs.extend(quals);
            pub_rhs.push(effective_tail);
            g.production(lhs, pub_rhs);
        }
        if lhs == trait_method {
            g.production(lhs, [const_kw, tail_sym]);
            g.production(lhs, [pub_visibility, const_kw, tail_sym]);
        }
    }
    g.production(params, []);
    g.production(params, [param_list]);
    g.production(param_list, [param]);
    g.production(param_list, [param_list, comma, param]);
    g.production(param_list, [param_list, comma]);
    g.production(parameter_attributes, [outer_attribute]);
    g.production(param, [parameter_attributes, param]);
    g.production(param, [pattern, colon, ty]);
    g.production(param, [pattern, colon, ellipsis]);
    g.production(param, [star, ty]);
    g.production(param, [star, const_kw, ty]);
    g.production(param, [star, mut_kw, ty]);
    g.production(param, [ellipsis]);
    g.production(param, [typed_receiver]);
    g.production(typed_receiver, [mut_kw, self_kw, colon, ty]);
    g.production(param, [self_kw]);
    g.production(param, [mut_kw, self_kw]);
    g.production(param, [amp, self_kw]);
    g.production(param, [amp, mut_kw, self_kw]);
    g.production(param, [amp, lifetime, self_kw]);
    g.production(param, [amp, lifetime, mut_kw, self_kw]);
    let ty_no_qual = g.nonterminal("unqualified_type", false);
    let where_ty = g.nonterminal("where_type", false);
    let plain_function_type = g.nonterminal("plain_function_type", false);
    for context in [ty, ty_no_bounds, ty_no_qual, where_ty] {
        g.production(context, [bang]);
        g.production(context, [type_path]);
        if context != ty_no_qual {
            g.production(context, [qualified_type]);
        }
        if context == where_ty {
            g.production(context, [plain_function_type]);
        } else {
            g.production(context, [function_type]);
        }
        g.production(context, [macro_type]);
        g.production(context, [grouped_type]);
        g.production(context, [long_tuple_type]);
        for ref_tok in [amp, andand] {
            g.production(context, [ref_tok, context]);
            if context == where_ty && ref_tok == amp {
                g.production(context, [higher_ranked_reference_type]);
            } else {
                g.production(context, [ref_tok, lifetime, context]);
            }
            g.production(context, [ref_tok, lifetime, mut_kw, context]);
            g.production(context, [ref_tok, mut_kw, context]);
            g.production(context, [ref_tok, callable_bound]);
            g.production(context, [ref_tok, lifetime, callable_bound]);
            g.production(context, [ref_tok, mut_kw, callable_bound]);
        }
        g.production(context, [star, context]);
        g.production(context, [star, const_kw, context]);
        g.production(context, [star, mut_kw, context]);
        g.production(context, [ls, ty, rs]);
        g.production(context, [ls, ty, semi, array_length, rs]);
        g.production(context, [lp, rp]);
        g.production(context, [lp, ty_no_bounds, rp]);
        g.production(context, [lp, ty, comma, rp]);
        g.production(context, [lp, ty, comma, ty, rp]);
        g.production(context, [lp, ty, comma, ty, comma, rp]);
        g.production(context, [lp, ty, comma, ty, comma, ty, rp]);
        g.production(context, [lp, ty, comma, ty, comma, ty, comma, rp]);
    }
    g.production(
        long_tuple_type,
        [lp, ty, comma, ty, comma, ty, comma, long_tuple_elements, rp],
    );
    g.production(
        long_tuple_type,
        [
            lp,
            ty,
            comma,
            ty,
            comma,
            ty,
            comma,
            long_tuple_elements,
            comma,
            rp,
        ],
    );
    g.production(long_tuple_elements, [ty]);
    g.production(long_tuple_elements, [long_tuple_elements, comma, ty]);
    g.production(grouped_type, [lp, grouped_dynamic_type, rp]);
    g.production(grouped_dynamic_type, [dynamic_trait_object]);
    g.production(grouped_dynamic_type, [impl_kw, bounds]);
    g.production(array_length, [expr]);
    g.production(macro_type, [type_path, bang, macro_group]);
    let bound_atom = g.nonterminal("bound_atom", false);
    g.production(cast_type, [ty_no_bounds]);
    for ref_tok in [amp, andand] {
        g.production(cast_type, [ref_tok, dyn_kw, bound_atom]);
        g.production(cast_type, [ref_tok, mut_kw, dyn_kw, bound_atom]);
        g.production(cast_type, [ref_tok, lifetime, dyn_kw, bound_atom]);
        g.production(cast_type, [ref_tok, lifetime, mut_kw, dyn_kw, bound_atom]);
    }
    g.production(cast_type, [star, const_kw, dyn_kw, bound_atom]);
    g.production(cast_type, [star, mut_kw, dyn_kw, bound_atom]);
    g.production(plain_function_type, [fn_kw, lp, function_type_params, rp]);
    g.production(
        plain_function_type,
        [fn_kw, lp, function_type_params, rp, arrow, ty_no_bounds],
    );
    g.production(
        plain_function_type,
        [unsafe_kw, fn_kw, lp, function_type_params, rp],
    );
    g.production(
        plain_function_type,
        [
            unsafe_kw,
            fn_kw,
            lp,
            function_type_params,
            rp,
            arrow,
            ty_no_bounds,
        ],
    );
    g.production(
        plain_function_type,
        [extern_kw, opt_abi, fn_kw, lp, function_type_params, rp],
    );
    g.production(
        plain_function_type,
        [
            extern_kw,
            opt_abi,
            fn_kw,
            lp,
            function_type_params,
            rp,
            arrow,
            ty_no_bounds,
        ],
    );
    g.production(
        plain_function_type,
        [
            unsafe_kw,
            extern_kw,
            opt_abi,
            fn_kw,
            lp,
            function_type_params,
            rp,
        ],
    );
    g.production(
        plain_function_type,
        [
            unsafe_kw,
            extern_kw,
            opt_abi,
            fn_kw,
            lp,
            function_type_params,
            rp,
            arrow,
            ty_no_bounds,
        ],
    );
    g.production(function_type, [plain_function_type]);
    g.production(
        function_type,
        [for_kw, lt, lifetime_list, gt, plain_function_type],
    );
    g.production(function_type_params, []);
    g.production(function_type_params, [function_type_list]);
    g.production(function_type_params, [function_type_list, comma]);
    g.production(function_type_list, [ty]);
    g.production(function_type_list, [ident, colon, ty]);
    g.production(function_type_list, [function_type_list, comma, ty]);
    g.production(
        function_type_list,
        [function_type_list, comma, ident, colon, ty],
    );
    g.production(function_type_list, [function_type_list, comma, ellipsis]);
    for context in [ty, ty_no_qual, where_ty] {
        g.production(context, [impl_kw, bounds]);
        g.production(context, [dynamic_trait_object]);
        g.production(context, [type_path, plus, bounds]);
    }
    g.production(dynamic_trait_object, [dyn_kw, bounds]);
    let type_path_prefix = g.nonterminal("type_path_prefix", false);
    g.production(type_path_prefix, [crate_identifier]);
    g.production(type_path_prefix, [super_kw]);
    g.production(type_path_prefix, [self_kw]);
    g.production(type_path_prefix, [type_path_prefix, path_sep, super_kw]);
    g.production(type_path_prefix, [type_path_prefix, path_sep, self_kw]);
    g.production(type_path, [type_path_segment]);
    g.production(type_path, [path_sep, type_path_segment]);
    g.production(type_path, [type_path_prefix, path_sep, type_path_segment]);
    g.production(type_path, [type_path, path_sep, type_path_segment]);
    g.production(type_path, [type_path, path_sep, type_arguments]);
    g.production(type_path_segment, [ident]);
    g.production(type_path_segment, [ident, type_arguments]);
    g.production(type_path_segment, [self_type_kw]);
    let qualified_type_tail = g.nonterminal("qualified_type_tail", false);
    let qualified_type_tail_nested = g.nonterminal("qualified_type_tail_nested", false);
    g.production(
        qualified_type_tail,
        [ty, as_kw, type_path, gt, path_sep, type_path],
    );
    g.production(qualified_type_tail, [ty, gt, path_sep, type_path]);
    g.production(
        qualified_type_tail_nested,
        [
            qualified_type_tail,
            as_kw,
            type_path,
            gt,
            path_sep,
            type_path,
        ],
    );
    g.production(
        qualified_type_tail_nested,
        [qualified_type_tail, gt, path_sep, type_path],
    );
    g.production(type_arguments, [lt, gt]);
    g.production(type_arguments, [lt, type_argument_list, gt]);
    g.production(type_arguments, [shl, qualified_type_tail, gt]);
    g.production(type_arguments, [shl, qualified_type_tail, comma, gt]);
    g.production(
        type_arguments,
        [shl, qualified_type_tail, comma, type_argument_list, gt],
    );
    g.production(type_argument, [ty]);
    g.production(type_argument, [lifetime]);
    g.production(type_argument, [ident, eq, ty]);
    g.production(type_argument, [ident, type_arguments, eq, ty]);
    g.production(type_argument, [ident, colon, bounds]);
    g.production(type_argument, [ident, type_arguments, colon, bounds]);
    g.production(type_argument, [integer]);
    g.production(type_argument, [minus, integer]);
    g.production(type_argument, [true_kw]);
    g.production(type_argument, [false_kw]);
    g.production(type_argument, [character]);
    g.production(type_argument, [block]);
    g.production(type_argument_list, [type_argument]);
    g.production(
        type_argument_list,
        [type_argument_list, comma, type_argument],
    );
    g.production(type_argument_list, [type_argument_list, comma]);
    g.production(generic_param_list, [generic_param]);
    g.production(
        generic_param_list,
        [generic_param_list, comma, generic_param],
    );
    g.production(generic_param_list, [generic_param_list, comma]);
    g.production(generic_param, [parameter_attributes, generic_param]);
    g.production(generic_param, [ident]);
    g.production(generic_param, [ident, colon, bounds]);
    g.production(generic_param, [ident, eq, ty]);
    g.production(generic_param, [ident, colon, bounds, eq, ty]);
    g.production(generic_param, [lifetime]);
    g.production(generic_param, [lifetime, colon, bounds]);
    g.production(generic_param, [const_generic_param]);
    let const_default = g.nonterminal("const_generic_default", false);
    g.production(const_default, [integer]);
    g.production(const_default, [minus, integer]);
    g.production(const_default, [true_kw]);
    g.production(const_default, [false_kw]);
    g.production(const_default, [character]);
    g.production(const_default, [path]);
    g.production(const_default, [block]);
    g.production(const_generic_param, [const_kw, ident, colon, ty]);
    g.production(
        const_generic_param,
        [const_kw, ident, colon, ty, eq, const_default],
    );
    g.production(lifetime_list, [lifetime]);
    g.production(lifetime_list, [lifetime_list, comma, lifetime]);
    g.production(lifetime_list, [lifetime_list, comma]);
    g.production(use_capture_args, []);
    g.production(use_capture_args, [use_capture_arg]);
    g.production(use_capture_args, [use_capture_args, comma, use_capture_arg]);
    g.production(use_capture_args, [use_capture_args, comma]);
    g.production(use_capture_arg, [lifetime]);
    g.production(use_capture_arg, [ident]);
    g.production(use_capture_arg, [self_type_kw]);
    g.production(bound_atom, [type_path]);
    g.production(bound_atom, [question, type_path]);
    g.production(bound_atom, [callable_bound]);
    g.production(bound_atom, [higher_ranked_bound]);
    g.production(bound_atom, [lifetime]);
    g.production(bound_atom, [lp, bound_atom, rp]);
    g.production(bound_atom, [use_kw, lt, use_capture_args, gt]);
    g.production(bounds, [bound_atom]);
    g.production(bounds, [bounds, plus, bound_atom]);
    g.production(callable_bound, [type_path, lp, function_type_params, rp]);
    g.production(
        callable_bound,
        [type_path, lp, function_type_params, rp, arrow, ty_no_bounds],
    );
    g.production(
        higher_ranked_bound,
        [for_kw, lt, lifetime_list, gt, callable_bound],
    );
    g.production(
        higher_ranked_bound,
        [for_kw, lt, lifetime_list, gt, type_path],
    );
    g.production(path, [ident]);
    g.production(path, [path_sep, member_ident]);
    let p_crate_ident = g.production_id(crate_identifier, [crate_kw]);
    g.production(path, [crate_identifier]);
    g.production(path, [super_kw]);
    g.production(path, [self_kw]);
    g.production(path, [path, path_sep, member_ident]);
    g.production(path, [path, path_sep, crate_identifier]);
    g.production(path, [path, path_sep, super_kw]);
    g.production(path, [path, path_sep, self_kw]);
    g.production(path, [path, path_sep, type_arguments]);
    g.production(path, [self_type_kw]);
    g.production(block, [lb, stmts, tail, rb]);
    g.production(tail, []);
    g.production(tail, [statement_expr]);
    g.production(tail, [statement_attributes, statement_expr]);
    g.production(tail, [bare_match_expr, bare_match_continuation]);
    g.production(
        tail,
        [
            statement_attributes,
            bare_match_expr,
            bare_match_continuation,
        ],
    );
    g.production(tail, [tail_return]);
    g.production(tail, [tail_break]);
    g.production(tail_return, [return_kw]);
    g.production(tail_return, [return_kw, expr]);
    g.production(tail_return, [return_kw, block]);
    g.production(tail_break, [break_kw]);
    g.production(tail_break, [break_kw, expr]);
    g.production(tail_break, [break_kw, block]);
    g.production(tail_break, [break_kw, lifetime]);
    g.production(tail_break, [break_kw, lifetime, expr]);
    g.production(tail_break, [break_kw, lifetime, block]);
    g.production(tail, [continue_kw]);
    g.production(tail, [continue_kw, lifetime]);
    g.production(tail, [yield_kw]);
    g.production(tail, [yield_kw, expr]);
    for control in [
        if_expr,
        if_statement,
        while_expr,
        for_expr,
        loop_expr,
        unsafe_block,
        const_block,
        try_block,
        gen_block,
    ] {
        g.production(tail, [control, continuation]);
    }
    g.production(continuation, [tail]);
    g.production(continuation, [stmt, continuation]);
    g.production(bare_match_continuation, [tail]);
    g.production(bare_match_continuation, [nonempty_statement, continuation]);
    g.production(stmts, []);
    g.production(stmts, [stmts, stmt]);
    g.production(stmt, [empty_statement]);
    g.production(empty_statement, [semi]);
    g.production(stmt, [local, semi]);
    g.production(stmt, [attributed_stmt]);
    g.production(stmt, [struct_item]);
    g.production(stmt, [union_item]);
    g.production(stmt, [enum_item]);
    g.production(stmt, [trait_item]);
    g.production(stmt, [impl_item]);
    g.production(stmt, [use_item]);
    g.production(stmt, [alias_item]);
    g.production(stmt, [const_item]);
    g.production(stmt, [statement_attributes, const_item]);
    g.production(stmt, [static_item]);
    g.production(stmt, [statement_attributes, static_item]);
    g.production(stmt, [extern_crate_item]);
    g.production(stmt, [extern_block_item]);
    g.production(stmt, [module_item]);
    g.production(stmt, [macro_rules_definition]);
    let block_function = g.nonterminal("block_function_item", true);
    g.production(stmt, [block_function]);
    g.production(block_function, [visibility, extern_kw, fn_sig_tail]);
    g.production(block_function, [visibility, extern_kw, string, fn_sig_tail]);
    for quals in [
        vec![],
        vec![async_kw],
        vec![unsafe_kw],
        vec![const_kw, unsafe_kw],
        vec![async_kw, unsafe_kw],
        vec![unsafe_kw, extern_kw],
        vec![unsafe_kw, extern_kw, string],
    ] {
        let tail_sym = if quals.last() == Some(&const_kw) {
            const_function
        } else {
            fn_sig_tail
        };
        let mut rhs = quals.clone();
        rhs.push(tail_sym);
        g.production(block_function, rhs);
        let mut pub_rhs = vec![pub_visibility];
        pub_rhs.extend(quals);
        pub_rhs.push(tail_sym);
        g.production(block_function, pub_rhs);
    }
    g.production(attributed_stmt, [statement_attributes, local, semi]);
    g.production(attributed_stmt, [statement_attributes, struct_item]);
    g.production(attributed_stmt, [statement_attributes, union_item]);
    g.production(attributed_stmt, [statement_attributes, enum_item]);
    g.production(attributed_stmt, [statement_attributes, trait_item]);
    g.production(attributed_stmt, [statement_attributes, extern_block_item]);
    g.production(attributed_stmt, [statement_attributes, impl_item]);
    g.production(attributed_stmt, [statement_attributes, use_item]);
    g.production(attributed_stmt, [statement_attributes, alias_item]);
    g.production(attributed_stmt, [statement_attributes, module_item]);
    g.production(attributed_stmt, [statement_attributes, block_function]);
    g.production(attributed_stmt, [statement_attributes, if_statement]);
    g.production(attributed_stmt, [statement_attributes, if_expr]);
    g.production(attributed_stmt, [statement_attributes, for_expr]);
    g.production(attributed_stmt, [statement_attributes, while_expr]);
    g.production(attributed_stmt, [statement_attributes, loop_expr]);
    g.production(attributed_stmt, [statement_attributes, unsafe_block]);
    g.production(
        attributed_stmt,
        [statement_attributes, statement_expr, semi],
    );
    g.production(
        attributed_stmt,
        [statement_attributes, bare_match_expr, semi],
    );
    g.production(attributed_stmt, [statement_attributes, return_kw, semi]);
    g.production(
        attributed_stmt,
        [statement_attributes, return_kw, expr, semi],
    );
    g.production(
        attributed_stmt,
        [statement_attributes, return_kw, block, semi],
    );
    g.production(statement_attributes, [outer_attribute]);
    g.production(
        statement_attributes,
        [statement_attributes, outer_attribute],
    );
    g.production(stmt, [statement_expr, semi]);
    g.production(stmt, [bare_match_expr, semi]);
    g.production(stmt, [return_kw, semi]);
    g.production(stmt, [return_kw, expr, semi]);
    g.production(stmt, [return_kw, block, semi]);
    g.production(stmt, [break_kw, semi]);
    g.production(stmt, [break_kw, expr, semi]);
    g.production(stmt, [break_kw, block, semi]);
    g.production(stmt, [break_kw, lifetime, semi]);
    g.production(stmt, [break_kw, lifetime, expr, semi]);
    g.production(stmt, [break_kw, lifetime, block, semi]);
    g.production(stmt, [continue_kw, semi]);
    g.production(stmt, [continue_kw, lifetime, semi]);
    g.production(stmt, [yield_kw, semi]);
    g.production(stmt, [yield_kw, expr, semi]);
    let let_pattern = g.nonterminal("let_pattern", false);
    g.production(let_pattern, [pattern]);
    g.production(let_pattern, [nested_pattern_alternatives]);
    g.production(local_initializer, [expr]);
    g.production(block_initializer, [block]);
    g.production(local, [let_kw, let_pattern]);
    g.production(local, [let_kw, let_pattern, colon, ty]);
    g.production(local, [let_kw, let_pattern, eq, local_initializer]);
    g.production(
        local,
        [let_kw, let_pattern, colon, ty, eq, local_initializer],
    );
    g.production(local, [let_kw, let_pattern, eq, block_initializer]);
    g.production(
        local,
        [let_kw, let_pattern, colon, ty, eq, block_initializer],
    );
    g.production(
        local,
        [let_kw, let_pattern, eq, local_initializer, else_kw, block],
    );
    g.production(
        local,
        [
            let_kw,
            let_pattern,
            colon,
            ty,
            eq,
            local_initializer,
            else_kw,
            block,
        ],
    );
    let pat_literal = g.nonterminal("pattern_literal", false);
    g.production(pat_literal, [integer]);
    g.production(pat_literal, [minus, integer]);
    g.production(pat_literal, [float]);
    g.production(pat_literal, [minus, float]);
    g.production(pat_literal, [string]);
    g.production(pat_literal, [character]);
    g.production(pat_literal, [byte_string]);
    g.production(pat_literal, [byte_character]);
    g.production(pat_literal, [true_kw]);
    g.production(pat_literal, [false_kw]);

    let non_mut_pattern = g.nonterminal("non_mut_pattern", false);
    for p in [pattern, non_mut_pattern] {
        g.production(p, [path]);
        g.production(p, [gen_kw]);
        g.production(p, [tuple_pattern]);
        g.production(p, [slice_pattern]);
        g.production(p, [tuple_struct_pattern]);
        g.production(p, [struct_pattern]);
        g.production(p, [reference_pattern]);
        g.production(p, [ref_binding_pattern]);
        g.production(p, [pat_literal]);
        g.production(p, [pat_literal, inclusive_range, pat_literal]);
        g.production(p, [pat_literal, range, pat_literal]);
        g.production(p, [pat_literal, ellipsis, pat_literal]);
        g.production(p, [pat_literal, range]);
        g.production(p, [range, pat_literal]);
        g.production(p, [inclusive_range, pat_literal]);
        g.production(p, [path, inclusive_range, path]);
        g.production(p, [path, range, path]);
        g.production(p, [path, ellipsis, path]);
        g.production(p, [path, range]);
        g.production(p, [range, path]);
        g.production(p, [inclusive_range, path]);
        g.production(p, [tuple_struct_rest]);
        g.production(p, [const_block]);
        g.production(p, [path, bang, macro_group]);
    }
    g.production(pattern, [mut_kw, ident]);
    g.production(pattern, [mut_kw, gen_kw]);
    g.production(pattern, [binding_pattern]);
    g.production(non_mut_pattern, [ident, at, pattern]);
    g.production(non_mut_pattern, [ref_kw, ident, at, pattern]);
    g.production(non_mut_pattern, [ref_kw, mut_kw, ident, at, pattern]);
    for ref_tok in [amp, andand] {
        g.production(reference_pattern, [ref_tok, non_mut_pattern]);
        g.production(reference_pattern, [ref_tok, mut_kw, pattern]);
    }
    g.production(ref_binding_pattern, [ref_kw, ident]);
    g.production(ref_binding_pattern, [ref_kw, mut_kw, ident]);
    g.production(binding_pattern, [ident, at, pattern]);
    g.production(binding_pattern, [mut_kw, ident, at, pattern]);
    g.production(binding_pattern, [ref_kw, ident, at, pattern]);
    g.production(binding_pattern, [ref_kw, mut_kw, ident, at, pattern]);
    g.production(match_pattern, [path]);
    g.production(match_pattern, [mut_kw, ident]);
    g.production(match_pattern, [tuple_pattern]);
    g.production(match_pattern, [slice_pattern]);
    g.production(match_pattern, [tuple_struct_pattern]);
    g.production(match_pattern, [reference_pattern]);
    g.production(match_pattern, [pat_literal]);
    g.production(match_pattern, [pat_literal, inclusive_range, pat_literal]);
    g.production(match_pattern, [pat_literal, range, pat_literal]);
    g.production(match_pattern, [pat_literal, ellipsis, pat_literal]);
    g.production(match_pattern, [pat_literal, range]);
    g.production(match_pattern, [range, pat_literal]);
    g.production(match_pattern, [inclusive_range, pat_literal]);
    g.production(match_pattern, [path, inclusive_range, path]);
    g.production(match_pattern, [path, range, path]);
    g.production(match_pattern, [path, ellipsis, path]);
    g.production(match_pattern, [path, range]);
    g.production(match_pattern, [range, path]);
    g.production(match_pattern, [inclusive_range, path]);
    g.production(match_pattern, [const_block]);
    g.production(match_pattern, [path, bang, macro_group]);
    g.production(match_pattern, [struct_pattern]);
    g.production(match_pattern, [binding_pattern]);
    g.production(match_pattern, [ref_binding_pattern]);
    // Require a pipe so plain patterns retain their original productions.
    // Each operand excludes top-level alternatives, including after `@` and `&`.
    g.production(nested_pattern_alternatives, [pattern, pipe, pattern]);
    g.production(nested_pattern_alternatives, [pipe, pattern]);
    g.production(
        nested_pattern_alternatives,
        [nested_pattern_alternatives, pipe, pattern],
    );
    g.production(tuple_struct_pattern, [path, lp, tuple_pattern_tail, rp]);
    g.production(tuple_struct_rest, [range]);
    g.production(tuple_pattern, [lp, rp]);
    g.production(tuple_pattern, [lp, pattern, rp]);
    g.production(tuple_pattern, [lp, nested_pattern_alternatives, rp]);
    g.production(tuple_pattern, [lp, pattern, comma, tuple_pattern_tail, rp]);
    g.production(
        tuple_pattern,
        [
            lp,
            nested_pattern_alternatives,
            comma,
            tuple_pattern_tail,
            rp,
        ],
    );
    g.production(tuple_pattern_tail, []);
    g.production(tuple_pattern_tail, [pattern_list]);
    g.production(tuple_pattern_tail, [pattern_list, comma]);
    g.production(pattern_list, [pattern]);
    g.production(pattern_list, [pattern_list, comma, pattern]);
    g.production(pattern_list, [nested_pattern_alternatives]);
    g.production(
        pattern_list,
        [pattern_list, comma, nested_pattern_alternatives],
    );
    g.production(slice_pattern, [ls, rs]);
    g.production(slice_pattern, [ls, pattern_list, rs]);
    g.production(slice_pattern, [ls, pattern_list, comma, rs]);
    g.production(struct_pattern, [path, lb, struct_pattern_fields, rb]);
    g.production(struct_pattern_fields, []);
    g.production(struct_pattern_fields, [struct_pattern_field_list]);
    g.production(struct_pattern_fields, [struct_pattern_field_list, comma]);
    g.production(struct_pattern_fields, [struct_pattern_rest]);
    g.production(
        struct_pattern_fields,
        [struct_pattern_field_list, comma, struct_pattern_rest],
    );
    g.production(struct_pattern_field_list, [struct_pattern_field]);
    g.production(
        struct_pattern_field_list,
        [struct_pattern_field_list, comma, struct_pattern_field],
    );
    g.production(struct_pattern_field, [member_ident]);
    g.production(struct_pattern_field, [mut_kw, member_ident]);
    g.production(struct_pattern_field, [ref_kw, member_ident]);
    g.production(struct_pattern_field, [ref_kw, mut_kw, member_ident]);
    g.production(struct_pattern_field, [member_ident, colon, match_pattern]);
    g.production(
        struct_pattern_field,
        [member_ident, colon, nested_pattern_alternatives],
    );
    g.production(struct_pattern_field, [integer, colon, match_pattern]);
    g.production(
        struct_pattern_field,
        [integer, colon, nested_pattern_alternatives],
    );
    g.production(
        struct_pattern_field,
        [outer_attribute, struct_pattern_field],
    );
    g.production(struct_pattern_rest, [range]);
    let p_full_range = g.production_id(full_range, [range]);
    let mut expr_andand_shifts = Vec::new();
    let mut all_range_from_reduces = Vec::new();
    // A body brace must not become a struct literal in an unparenthesized condition.
    let shift_expr = g.nonterminal("shift_expression", false);
    let shift_tail = g.nonterminal("shift_expression_tail", false);
    let condition_shift = g.nonterminal("condition_shift_expression", false);
    let condition_shift_tail = g.nonterminal("condition_shift_expression_tail", false);
    let condition_top = g.nonterminal("condition_top", false);
    let let_tail = g.nonterminal("let_tail", false);
    g.production(let_tail, [let_kw, let_pattern, eq, condition_expr]);
    g.production(let_tail, [let_kw, let_pattern, eq, block]);
    g.production(
        let_tail,
        [let_kw, let_pattern, eq, condition_and, andand, let_tail],
    );
    g.production(let_tail, [let_kw, let_pattern, eq, block, andand, let_tail]);
    g.production(condition_top, [condition_expr]);
    g.production(condition_top, [condition_and, andand, let_tail]);
    g.production(condition_top, [let_tail]);
    for (
        expression,
        assignment,
        or,
        and,
        comparison,
        operand,
        prefix_range_node,
        bitor,
        bitxor,
        bitand,
        shift_nt,
        add,
        mul,
        conversion,
        prefix,
        suffix,
        atom,
        lambda,
        borrowed_lambda,
        operand_tail,
        bitor_tail,
        bitxor_tail,
        bitand_tail,
        shift_nt_tail,
        additive_tail,
        multiplicative_tail,
        conversion_tail,
    ) in [
        (
            expr,
            assign,
            logic_or,
            logic_and,
            compare,
            comparable,
            prefix_range,
            bit_or,
            bit_xor,
            bit_and,
            shift_expr,
            additive,
            multiplicative,
            cast,
            unary,
            postfix,
            primary,
            closure,
            borrowed_closure,
            comparable_tail,
            bit_or_tail,
            bit_xor_tail,
            bit_and_tail,
            shift_tail,
            add_tail,
            mul_tail,
            cast_tail,
        ),
        (
            condition_expr,
            condition_assign,
            condition_or,
            condition_and,
            condition_compare,
            condition_comparable,
            condition_prefix_range,
            condition_bit_or,
            condition_bit_xor,
            condition_bit_and,
            condition_shift,
            condition_add,
            condition_mul,
            condition_cast,
            condition_unary,
            condition_postfix,
            condition_primary,
            condition_closure,
            condition_borrowed_closure,
            condition_comparable_tail,
            condition_bit_or_tail,
            condition_bit_xor_tail,
            condition_bit_and_tail,
            condition_shift_tail,
            condition_add_tail,
            condition_mul_tail,
            condition_cast_tail,
        ),
    ] {
        g.production(expression, [assignment]);
        g.production(assignment, [or]);
        g.production(assignment, [lambda]);
        g.production(assignment, [borrowed_lambda]);
        for ref_tok in [amp, andand] {
            for target in [lambda, borrowed_lambda] {
                g.production(borrowed_lambda, [ref_tok, target]);
                g.production(borrowed_lambda, [ref_tok, mut_kw, target]);
                g.production(borrowed_lambda, [ref_tok, raw_kw, const_kw, target]);
                g.production(borrowed_lambda, [ref_tok, raw_kw, mut_kw, target]);
            }
        }
        if expression == expr {
            g.production(assignment, [yield_kw]);
            g.production(assignment, [yield_kw, expression]);
        }
        for op in [
            eq, add_eq, sub_eq, mul_eq, div_eq, rem_eq, bit_and_eq, bit_xor_eq, bit_or_eq, shl_eq,
            shr_eq,
        ] {
            g.production(assignment, [or, op, assignment]);
        }
        g.production(or, [and]);
        g.production(or, [or, oror, and]);
        g.production(and, [comparison]);
        g.production(and, [and, andand, comparison]);
        g.production(comparison, [operand]);
        g.production(comparison, [operand_tail]);
        g.production(operand, [bitor]);
        g.production(operand_tail, [bitor_tail]);
        g.production(comparison, [full_range]);
        g.production(comparison, [prefix_range_node]);
        if expression == expr {
            g.production(prefix_range_node, [range, block]);
            g.production(prefix_range_node, [inclusive_range, block]);
        }
        let mut range_from_reduces = vec![p_full_range];
        for endpoint in [bitor, bitor_tail] {
            g.production(prefix_range_node, [range, endpoint]);
            g.production(prefix_range_node, [inclusive_range, endpoint]);
            range_from_reduces.push(g.production_id(comparison, [endpoint, range]));
            if expression == expr {
                g.production(comparison, [endpoint, range, block]);
                g.production(comparison, [endpoint, inclusive_range, block]);
            }
            for end in [bitor, bitor_tail] {
                g.production(comparison, [endpoint, range, end]);
                g.production(comparison, [endpoint, inclusive_range, end]);
            }
        }
        // Only a non-cast right edge can precede a comparison `<`.
        for op in [lt, gt, le, ge, eqeq, ne] {
            g.production(operand, [operand, op, bitor]);
            g.production(operand_tail, [operand, op, bitor_tail]);
            if op != lt {
                g.production(operand, [operand_tail, op, bitor]);
                g.production(operand_tail, [operand_tail, op, bitor_tail]);
            }
        }
        // Right shift `>>` uses two `gt` tokens so nested generic `>>` stays unambiguous.
        g.production(operand, [operand, gt, gt, bitor]);
        g.production(operand_tail, [operand, gt, gt, bitor_tail]);
        g.production(operand, [operand_tail, gt, gt, bitor]);
        g.production(operand_tail, [operand_tail, gt, gt, bitor_tail]);
        // Keep every precedence level, classified by its right operand.
        for (normal, trailing, lower, lower_tail, ops) in [
            (bitor, bitor_tail, bitxor, bitxor_tail, vec![pipe]),
            (bitxor, bitxor_tail, bitand, bitand_tail, vec![caret]),
            (bitand, bitand_tail, shift_nt, shift_nt_tail, vec![amp]),
            (shift_nt, shift_nt_tail, add, additive_tail, vec![shl]),
            (
                add,
                additive_tail,
                mul,
                multiplicative_tail,
                vec![plus, minus],
            ),
            (
                mul,
                multiplicative_tail,
                conversion,
                conversion_tail,
                vec![star, slash, percent],
            ),
        ] {
            g.production(normal, [lower]);
            g.production(trailing, [lower_tail]);
            for op in ops {
                for left in [normal, trailing] {
                    if op == shl && left == trailing {
                        continue;
                    }
                    g.production(normal, [left, op, lower]);
                    g.production(trailing, [left, op, lower_tail]);
                }
            }
        }
        g.production(conversion, [prefix]);
        g.production(conversion_tail, [prefix, as_kw, cast_type]);
        g.production(conversion_tail, [conversion_tail, as_kw, cast_type]);
        g.production(prefix, [suffix]);
        for op in [minus, bang, star, amp] {
            g.production(prefix, [op, prefix]);
        }
        g.production(prefix, [amp, mut_kw, prefix]);
        g.production(prefix, [amp, raw_kw, const_kw, prefix]);
        g.production(prefix, [amp, raw_kw, mut_kw, prefix]);
        let andand_shifts = [
            g.production_id(prefix, [andand, prefix]),
            g.production_id(prefix, [andand, mut_kw, prefix]),
            g.production_id(prefix, [andand, raw_kw, const_kw, prefix]),
            g.production_id(prefix, [andand, raw_kw, mut_kw, prefix]),
        ];
        for &reduce_rule in &range_from_reduces {
            for shift_rule in andand_shifts {
                g.commit_shift(reduce_rule, shift_rule, andand);
            }
        }
        if expression == expr {
            all_range_from_reduces.extend_from_slice(&range_from_reduces);
        } else {
            all_range_from_reduces.extend_from_slice(&range_from_reduces[1..]);
        }
        if expression == expr {
            expr_andand_shifts.extend_from_slice(&andand_shifts);
        }
        g.production(suffix, [atom]);
        g.production(suffix, [suffix, args]);
        g.production(
            suffix,
            [suffix, dot, member_ident, path_sep, type_arguments, args],
        );
        g.production(suffix, [suffix, dot, member_ident]);
        g.production(suffix, [suffix, dot, integer]);
        g.production(suffix, [suffix, dot, float]);
        g.production(suffix, [suffix, dot, await_kw]);
        g.production(suffix, [suffix, question]);
        g.production(suffix, [suffix, ls, expr, rs]);
        let p_int_dot_call = g.production_id(
            suffix,
            [integer, dot, member_ident, path_sep, type_arguments, args],
        );
        let p_int_dot_ident = g.production_id(suffix, [integer, dot, member_ident]);
        let p_int_dot_int = g.production_id(suffix, [integer, dot, integer]);
        let p_int_dot_float = g.production_id(suffix, [integer, dot, float]);
        let p_int_dot_await = g.production_id(suffix, [integer, dot, await_kw]);
        g.production(atom, [path]);
        g.production(atom, [gen_kw]);
        g.production(atom, [qualified_expression]);
        g.production(atom, [async_block]);
        g.production(atom, [unsafe_block]);
        g.production(atom, [const_block]);
        g.production(atom, [try_block]);
        g.production(atom, [path, bang, macro_group]);
        g.production(atom, [ls, rs]);
        g.production(atom, [ls, arg_list, rs]);
        g.production(atom, [ls, expr, semi, expr, rs]);
        let p_int = g.production_id(atom, [integer]);
        let p_int_dot = g.production_id(atom, [integer, dot]);
        for shift_rule in [
            p_int_dot,
            p_int_dot_call,
            p_int_dot_ident,
            p_int_dot_int,
            p_int_dot_float,
            p_int_dot_await,
        ] {
            g.commit_shift(p_int, shift_rule, dot);
        }
        for literal in [
            float,
            string,
            character,
            byte_string,
            byte_character,
            true_kw,
            false_kw,
        ] {
            g.production(atom, [literal]);
        }
        g.production(atom, [lp, rp]);
        g.production(atom, [lp, expr, rp]);
        g.production(atom, [tuple_expr]);
        if expression == expr {
            g.production(atom, [struct_expr]);
            g.production(atom, [gen_block]);
            g.production(atom, [match_expr]);
            g.production(atom, [if_expr]);
            g.production(atom, [loop_expr]);
            g.production(atom, [while_expr]);
            g.production(atom, [for_expr]);
            // Allow `block` as a non-left-edge operand/subexpression without creating
            // conflicts against `block_initializer`, `block_argument`, or
            // `block_match_arm`. Left-edge block operator chains live in `block_left_expr`.
            g.production(atom, [lp, block, rp]);
            g.production(atom, [ls, expr, semi, block, rs]);
            g.production(atom, [ls, block, semi, expr, rs]);
            g.production(atom, [ls, block, semi, block, rs]);
            for op in [minus, bang, star, amp] {
                g.production(prefix, [op, block]);
            }
            g.production(prefix, [amp, mut_kw, block]);
            g.production(prefix, [amp, raw_kw, const_kw, block]);
            g.production(prefix, [amp, raw_kw, mut_kw, block]);
            for op_rhs in [
                vec![andand, block],
                vec![andand, mut_kw, block],
                vec![andand, raw_kw, const_kw, block],
                vec![andand, raw_kw, mut_kw, block],
            ] {
                let shift_rule = g.production_id(prefix, op_rhs);
                for &reduce_rule in &range_from_reduces {
                    g.commit_shift(reduce_rule, shift_rule, andand);
                }
                expr_andand_shifts.push(shift_rule);
            }
            g.production(suffix, [suffix, ls, block, rs]);
            for (normal, trailing, _lower, _lower_tail, ops) in [
                (bitor, bitor_tail, bitxor, bitxor_tail, vec![pipe]),
                (bitxor, bitxor_tail, bitand, bitand_tail, vec![caret]),
                (bitand, bitand_tail, shift_nt, shift_nt_tail, vec![amp]),
                (shift_nt, shift_nt_tail, add, additive_tail, vec![shl]),
                (
                    add,
                    additive_tail,
                    mul,
                    multiplicative_tail,
                    vec![plus, minus],
                ),
                (
                    mul,
                    multiplicative_tail,
                    conversion,
                    conversion_tail,
                    vec![star, slash, percent],
                ),
            ] {
                for op in ops {
                    for left in [normal, trailing] {
                        if op == shl && left == trailing {
                            continue;
                        }
                        g.production(normal, [left, op, block]);
                    }
                }
            }
            for op in [lt, gt, le, ge, eqeq, ne] {
                g.production(operand, [operand, op, block]);
                if op != lt {
                    g.production(operand, [operand_tail, op, block]);
                }
            }
            g.production(operand, [operand, gt, gt, block]);
            g.production(operand, [operand_tail, gt, gt, block]);
            g.production(and, [and, andand, block]);
            g.production(or, [or, oror, block]);
            for op in [
                eq, add_eq, sub_eq, mul_eq, div_eq, rem_eq, bit_and_eq, bit_xor_eq, bit_or_eq,
                shl_eq, shr_eq,
            ] {
                g.production(assignment, [or, op, block]);
            }
            g.production(assignment, [yield_kw, block]);
        }
        g.production(lambda, [pipe, closure_params, pipe, expression]);
        g.production(lambda, [move_kw, pipe, closure_params, pipe, expression]);
        g.production(lambda, [async_kw, pipe, closure_params, pipe, expression]);
        g.production(
            lambda,
            [async_kw, move_kw, pipe, closure_params, pipe, expression],
        );
        g.production(lambda, [pipe, closure_params, pipe, block]);
        g.production(lambda, [move_kw, pipe, closure_params, pipe, block]);
        g.production(lambda, [async_kw, pipe, closure_params, pipe, block]);
        g.production(
            lambda,
            [async_kw, move_kw, pipe, closure_params, pipe, block],
        );
        g.production(lambda, [pipe, closure_params, pipe, arrow, ty, block]);
        g.production(
            lambda,
            [move_kw, pipe, closure_params, pipe, arrow, ty, block],
        );
        g.production(
            lambda,
            [async_kw, pipe, closure_params, pipe, arrow, ty, block],
        );
        g.production(
            lambda,
            [
                async_kw,
                move_kw,
                pipe,
                closure_params,
                pipe,
                arrow,
                ty,
                block,
            ],
        );
        g.production(lambda, [oror, expression]);
        g.production(lambda, [oror, block]);
        g.production(lambda, [oror, arrow, ty, block]);
        g.production(lambda, [move_kw, oror, expression]);
        g.production(lambda, [move_kw, oror, block]);
        g.production(lambda, [move_kw, oror, arrow, ty, block]);
        g.production(lambda, [async_kw, oror, expression]);
        g.production(lambda, [async_kw, oror, block]);
        g.production(lambda, [async_kw, oror, arrow, ty, block]);
        g.production(lambda, [async_kw, move_kw, oror, expression]);
        g.production(lambda, [async_kw, move_kw, oror, block]);
        g.production(lambda, [async_kw, move_kw, oror, arrow, ty, block]);
    }
    // Restrict only the left edge of a statement expression (`is_block = true`)
    // and top-level expression statements (`is_block = false`, omitting bare nonbrace macro
    // invocations so top-level `foo!(...);` stays `macro_invocation_item`).
    let statement_shift = g.nonterminal("statement_shift_expression", false);
    let statement_shift_tail = g.nonterminal("statement_shift_expression_tail", false);
    let block_postfix_base = g.nonterminal("block_postfix_base", false);
    g.production(block_postfix_base, [block]);
    g.production(block_postfix_base, [unsafe_block]);
    g.production(block_postfix_base, [const_block]);
    g.production(block_postfix_base, [try_block]);
    g.production(block_postfix_base, [gen_block]);
    g.production(block_postfix_base, [if_expr]);
    g.production(block_postfix_base, [loop_expr]);
    g.production(block_postfix_base, [while_expr]);
    g.production(block_postfix_base, [for_expr]);
    let top_assign = g.nonterminal("top_assign", false);
    let top_or = g.nonterminal("top_or", false);
    let top_and = g.nonterminal("top_and", false);
    let top_compare = g.nonterminal("top_compare", false);
    let top_comparable = g.nonterminal("top_comparable", false);
    let top_comparable_tail = g.nonterminal("top_comparable_tail", false);
    let top_prefix_range = g.nonterminal("top_prefix_range", false);
    let top_bit_or = g.nonterminal("top_bit_or", false);
    let top_bit_or_tail = g.nonterminal("top_bit_or_tail", false);
    let top_bit_xor = g.nonterminal("top_bit_xor", false);
    let top_bit_xor_tail = g.nonterminal("top_bit_xor_tail", false);
    let top_bit_and = g.nonterminal("top_bit_and", false);
    let top_bit_and_tail = g.nonterminal("top_bit_and_tail", false);
    let top_shift = g.nonterminal("top_shift", false);
    let top_shift_tail = g.nonterminal("top_shift_tail", false);
    let top_add = g.nonterminal("top_add", false);
    let top_add_tail = g.nonterminal("top_add_tail", false);
    let top_mul = g.nonterminal("top_mul", false);
    let top_mul_tail = g.nonterminal("top_mul_tail", false);
    let top_cast = g.nonterminal("top_cast", false);
    let top_cast_tail = g.nonterminal("top_cast_tail", false);
    let top_unary = g.nonterminal("top_unary", false);
    let top_postfix = g.nonterminal("top_postfix", false);
    let top_primary = g.nonterminal("top_primary", false);
    for (
        is_block,
        s_expr,
        s_assign,
        s_or,
        s_and,
        s_compare,
        s_comparable,
        s_comparable_tail,
        s_prefix_range,
        s_bit_or,
        s_bit_or_tail,
        s_bit_xor,
        s_bit_xor_tail,
        s_bit_and,
        s_bit_and_tail,
        s_shift,
        s_shift_tail,
        s_add,
        s_add_tail,
        s_mul,
        s_mul_tail,
        s_cast,
        s_cast_tail,
        s_unary,
        s_postfix,
        s_primary,
    ) in [
        (
            true,
            statement_expr,
            statement_assign,
            statement_or,
            statement_and,
            statement_compare,
            statement_comparable,
            statement_comparable_tail,
            statement_prefix_range,
            statement_bit_or,
            statement_bit_or_tail,
            statement_bit_xor,
            statement_bit_xor_tail,
            statement_bit_and,
            statement_bit_and_tail,
            statement_shift,
            statement_shift_tail,
            statement_add,
            statement_add_tail,
            statement_mul,
            statement_mul_tail,
            statement_cast,
            statement_cast_tail,
            statement_unary,
            statement_postfix,
            statement_primary,
        ),
        (
            false,
            top_expr,
            top_assign,
            top_or,
            top_and,
            top_compare,
            top_comparable,
            top_comparable_tail,
            top_prefix_range,
            top_bit_or,
            top_bit_or_tail,
            top_bit_xor,
            top_bit_xor_tail,
            top_bit_and,
            top_bit_and_tail,
            top_shift,
            top_shift_tail,
            top_add,
            top_add_tail,
            top_mul,
            top_mul_tail,
            top_cast,
            top_cast_tail,
            top_unary,
            top_postfix,
            top_primary,
        ),
    ] {
        g.production(s_expr, [s_assign]);
        g.production(s_assign, [s_or]);
        g.production(s_assign, [closure]);
        g.production(s_assign, [borrowed_closure]);
        for op in [
            eq, add_eq, sub_eq, mul_eq, div_eq, rem_eq, bit_and_eq, bit_xor_eq, bit_or_eq, shl_eq,
            shr_eq,
        ] {
            g.production(s_assign, [s_or, op, assign]);
        }
        g.production(s_or, [s_and]);
        g.production(s_or, [s_or, oror, logic_and]);
        g.production(s_and, [s_compare]);
        g.production(s_and, [s_and, andand, compare]);
        g.production(s_compare, [s_comparable]);
        g.production(s_compare, [s_comparable_tail]);
        g.production(s_comparable, [s_bit_or]);
        g.production(s_comparable_tail, [s_bit_or_tail]);
        g.production(s_compare, [full_range]);
        g.production(s_compare, [s_prefix_range]);
        g.production(s_prefix_range, [range, bit_or]);
        g.production(s_prefix_range, [range, bit_or_tail]);
        g.production(s_prefix_range, [range, block]);
        g.production(s_prefix_range, [inclusive_range, bit_or]);
        g.production(s_prefix_range, [inclusive_range, bit_or_tail]);
        g.production(s_prefix_range, [inclusive_range, block]);
        for endpoint in [s_bit_or, s_bit_or_tail] {
            let p_s_range_from = g.production_id(s_compare, [endpoint, range]);
            all_range_from_reduces.push(p_s_range_from);
            for &shift_rule in &expr_andand_shifts {
                g.commit_shift(p_s_range_from, shift_rule, andand);
            }
            g.production(s_compare, [endpoint, range, block]);
            g.production(s_compare, [endpoint, inclusive_range, block]);
            for end in [bit_or, bit_or_tail] {
                g.production(s_compare, [endpoint, range, end]);
                g.production(s_compare, [endpoint, inclusive_range, end]);
            }
        }
        for op in [lt, gt, le, ge, eqeq, ne] {
            g.production(s_comparable, [s_comparable, op, bit_or]);
            g.production(s_comparable_tail, [s_comparable, op, bit_or_tail]);
            if op != lt {
                g.production(s_comparable, [s_comparable_tail, op, bit_or]);
                g.production(s_comparable_tail, [s_comparable_tail, op, bit_or_tail]);
            }
        }
        g.production(s_comparable, [s_comparable, gt, gt, bit_or]);
        g.production(s_comparable_tail, [s_comparable, gt, gt, bit_or_tail]);
        g.production(s_comparable, [s_comparable_tail, gt, gt, bit_or]);
        g.production(s_comparable_tail, [s_comparable_tail, gt, gt, bit_or_tail]);
        for (normal, trailing, lower, lower_tail, right, right_tail, ops) in [
            (
                s_bit_or,
                s_bit_or_tail,
                s_bit_xor,
                s_bit_xor_tail,
                bit_xor,
                bit_xor_tail,
                vec![pipe],
            ),
            (
                s_bit_xor,
                s_bit_xor_tail,
                s_bit_and,
                s_bit_and_tail,
                bit_and,
                bit_and_tail,
                vec![caret],
            ),
            (
                s_bit_and,
                s_bit_and_tail,
                s_shift,
                s_shift_tail,
                shift_expr,
                shift_tail,
                vec![amp],
            ),
            (
                s_shift,
                s_shift_tail,
                s_add,
                s_add_tail,
                additive,
                add_tail,
                vec![shl],
            ),
            (
                s_add,
                s_add_tail,
                s_mul,
                s_mul_tail,
                multiplicative,
                mul_tail,
                vec![plus, minus],
            ),
            (
                s_mul,
                s_mul_tail,
                s_cast,
                s_cast_tail,
                cast,
                cast_tail,
                vec![star, slash, percent],
            ),
        ] {
            g.production(normal, [lower]);
            g.production(trailing, [lower_tail]);
            for op in ops {
                for left in [normal, trailing] {
                    if op == shl && left == trailing {
                        continue;
                    }
                    g.production(normal, [left, op, right]);
                    g.production(trailing, [left, op, right_tail]);
                }
            }
        }
        g.production(s_cast, [s_unary]);
        g.production(s_cast_tail, [s_unary, as_kw, cast_type]);
        g.production(s_cast_tail, [s_cast_tail, as_kw, cast_type]);
        g.production(s_unary, [s_postfix]);
        for op in [minus, bang, star, amp, andand] {
            g.production(s_unary, [op, unary]);
        }
        g.production(s_unary, [amp, mut_kw, unary]);
        g.production(s_unary, [amp, raw_kw, const_kw, unary]);
        g.production(s_unary, [amp, raw_kw, mut_kw, unary]);
        g.production(s_unary, [andand, mut_kw, unary]);
        g.production(s_unary, [andand, raw_kw, const_kw, unary]);
        g.production(s_unary, [andand, raw_kw, mut_kw, unary]);
        if is_block {
            g.production(s_postfix, [s_primary]);
            // A bare match, block, or brace macro ends before a following call or array expression.
            for base in [bare_match_postfix, block_postfix_base, s_postfix] {
                g.production(
                    s_postfix,
                    [base, dot, member_ident, path_sep, type_arguments, args],
                );
                g.production(s_postfix, [base, dot, member_ident]);
                g.production(s_postfix, [base, dot, integer]);
                g.production(s_postfix, [base, dot, float]);
                g.production(s_postfix, [base, dot, await_kw]);
                g.production(s_postfix, [base, question]);
            }
            g.production(s_postfix, [s_postfix, args]);
            g.production(s_postfix, [s_postfix, ls, expr, rs]);
            let p_int_dot_call = g.production_id(
                s_postfix,
                [integer, dot, member_ident, path_sep, type_arguments, args],
            );
            let p_int_dot_ident = g.production_id(s_postfix, [integer, dot, member_ident]);
            let p_int_dot_int = g.production_id(s_postfix, [integer, dot, integer]);
            let p_int_dot_float = g.production_id(s_postfix, [integer, dot, float]);
            let p_int_dot_await = g.production_id(s_postfix, [integer, dot, await_kw]);
            g.production(s_primary, [path]);
            g.production(s_primary, [gen_kw]);
            g.production(s_primary, [qualified_expression]);
            g.production(s_primary, [async_block]);
            g.production(s_primary, [path, bang, nonbrace_macro_group]);
            g.production(s_primary, [ls, rs]);
            g.production(s_primary, [ls, arg_list, rs]);
            g.production(s_primary, [ls, expr, semi, expr, rs]);
            let p_int = g.production_id(s_primary, [integer]);
            let p_int_dot = g.production_id(s_primary, [integer, dot]);
            for shift_rule in [
                p_int_dot,
                p_int_dot_call,
                p_int_dot_ident,
                p_int_dot_int,
                p_int_dot_float,
                p_int_dot_await,
            ] {
                g.commit_shift(p_int, shift_rule, dot);
            }
            for literal in [
                float,
                string,
                character,
                byte_string,
                byte_character,
                true_kw,
                false_kw,
            ] {
                g.production(s_primary, [literal]);
            }
            g.production(s_primary, [lp, rp]);
            g.production(s_primary, [lp, expr, rp]);
            g.production(s_primary, [tuple_expr]);
            g.production(s_primary, [struct_expr]);
        } else {
            let s_non_int_primary = g.nonterminal("top_non_int_primary", false);
            let s_dotable_postfix = g.nonterminal("top_dotable_postfix", false);
            g.production(s_postfix, [s_primary]);
            g.production(s_postfix, [s_dotable_postfix]);
            g.production(s_dotable_postfix, [s_primary, args]);
            g.production(s_dotable_postfix, [s_primary, ls, expr, rs]);
            g.production(s_dotable_postfix, [s_primary, question]);
            g.production(s_dotable_postfix, [s_dotable_postfix, args]);
            g.production(s_dotable_postfix, [s_dotable_postfix, ls, expr, rs]);
            g.production(s_dotable_postfix, [s_dotable_postfix, question]);
            for base in [s_non_int_primary, s_dotable_postfix] {
                g.production(
                    s_dotable_postfix,
                    [base, dot, member_ident, path_sep, type_arguments, args],
                );
                g.production(s_dotable_postfix, [base, dot, member_ident]);
                g.production(s_dotable_postfix, [base, dot, integer]);
                g.production(s_dotable_postfix, [base, dot, float]);
                g.production(s_dotable_postfix, [base, dot, await_kw]);
            }
            g.production(
                s_dotable_postfix,
                [integer, dot, member_ident, path_sep, type_arguments, args],
            );
            g.production(s_dotable_postfix, [integer, dot, member_ident]);
            g.production(s_dotable_postfix, [integer, dot, integer]);
            g.production(s_dotable_postfix, [integer, dot, float]);
            g.production(s_dotable_postfix, [integer, dot, await_kw]);
            g.production(s_primary, [s_non_int_primary]);
            g.production(s_primary, [integer]);
            g.production(s_primary, [integer, dot]);
            g.production(s_non_int_primary, [path]);
            g.production(s_non_int_primary, [gen_kw]);
            g.production(s_non_int_primary, [qualified_expression]);
            g.production(s_non_int_primary, [ls, rs]);
            g.production(s_non_int_primary, [ls, arg_list, rs]);
            g.production(s_non_int_primary, [ls, expr, semi, expr, rs]);
            for literal in [
                float,
                string,
                character,
                byte_string,
                byte_character,
                true_kw,
                false_kw,
            ] {
                g.production(s_non_int_primary, [literal]);
            }
            g.production(s_non_int_primary, [lp, rp]);
            g.production(s_non_int_primary, [lp, expr, rp]);
            g.production(s_non_int_primary, [tuple_expr]);
            g.production(s_non_int_primary, [struct_expr]);
        }
    }
    // Keep every expression wrapper when a bare match permits continuation.
    for (outer, inner) in [
        (bare_match_expr, bare_match_assign),
        (bare_match_assign, bare_match_or),
        (bare_match_or, bare_match_and),
        (bare_match_and, bare_match_compare),
        (bare_match_compare, bare_match_bit_or),
        (bare_match_bit_or, bare_match_bit_xor),
        (bare_match_bit_xor, bare_match_bit_and),
        (bare_match_bit_and, bare_match_add),
        (bare_match_add, bare_match_mul),
        (bare_match_mul, bare_match_cast),
        (bare_match_cast, bare_match_unary),
        (bare_match_unary, bare_match_postfix),
        (bare_match_postfix, bare_match_primary),
        (bare_match_primary, match_expr),
    ] {
        g.production(outer, [inner]);
    }
    g.production(bare_match_primary, [path, bang, brace_macro_group]);
    g.production(struct_expr, [path, lb, struct_expr_fields, rb]);
    g.production(struct_expr_fields, []);
    g.production(struct_expr_fields, [struct_expr_field_list]);
    g.production(struct_expr_fields, [struct_expr_field_list, comma]);
    g.production(struct_expr_fields, [struct_update]);
    g.production(
        struct_expr_fields,
        [struct_expr_field_list, comma, struct_update],
    );
    g.production(struct_expr_field_attributes, [outer_attribute]);
    g.production(
        struct_expr_field_attributes,
        [struct_expr_field_attributes, outer_attribute],
    );
    g.production(struct_expr_field_list, [struct_expr_field]);
    g.production(
        struct_expr_field_list,
        [struct_expr_field_list, comma, struct_expr_field],
    );
    g.production(struct_expr_field, [member_ident]);
    g.production(struct_expr_field, [member_ident, colon, expr]);
    g.production(struct_expr_field, [member_ident, colon, block]);
    g.production(struct_expr_field, [integer, colon, expr]);
    g.production(struct_expr_field, [integer, colon, block]);
    g.production(
        struct_expr_field,
        [struct_expr_field_attributes, member_ident],
    );
    g.production(
        struct_expr_field,
        [struct_expr_field_attributes, member_ident, colon, expr],
    );
    g.production(
        struct_expr_field,
        [struct_expr_field_attributes, member_ident, colon, block],
    );
    g.production(
        struct_expr_field,
        [struct_expr_field_attributes, integer, colon, expr],
    );
    g.production(
        struct_expr_field,
        [struct_expr_field_attributes, integer, colon, block],
    );
    g.production(struct_update, [range, expr]);
    let tuple_elem = g.nonterminal("tuple_element", false);
    g.production(tuple_elem, [expr]);
    g.production(tuple_elem, [block]);
    g.production(tuple_elem, [attr_arg]);
    g.production(tuple_expr, [lp, tuple_elem, comma, tuple_expr_tail, rp]);
    g.production(tuple_expr_tail, []);
    g.production(tuple_expr_tail, [tuple_expr_elements]);
    g.production(tuple_expr_tail, [tuple_expr_elements, comma]);
    g.production(tuple_expr_elements, [tuple_elem]);
    g.production(
        tuple_expr_elements,
        [tuple_expr_elements, comma, tuple_elem],
    );
    g.production(closure_params, [pattern]);
    g.production(closure_params, [pattern, colon, ty]);
    g.production(closure_params, [closure_params, comma, pattern]);
    g.production(closure_params, [closure_params, comma, pattern, colon, ty]);
    g.production(closure_params, [closure_params, comma]);
    g.production(async_block, [async_kw, block]);
    g.production(async_block, [async_kw, move_kw, block]);
    g.production(unsafe_block, [unsafe_kw, block]);
    g.production(const_block, [const_kw, block]);
    g.production(try_block, [try_kw, block]);
    g.production(gen_block, [gen_kw, block]);
    g.production(gen_block, [gen_kw, move_kw, block]);
    g.production(macro_group, [lp, macro_tokens, rp]);
    g.production(macro_group, [lb, macro_tokens, rb]);
    g.production(macro_group, [ls, macro_tokens, rs]);
    g.production(nonbrace_macro_group, [lp, macro_tokens, rp]);
    g.production(nonbrace_macro_group, [ls, macro_tokens, rs]);
    g.production(brace_macro_group, [lb, macro_tokens, rb]);
    g.production(macro_tokens, []);
    g.production(macro_tokens, [macro_tokens, macro_token]);
    g.production(macro_token, [macro_group]);
    for token in tokens.iter().chain(&kw).copied() {
        if ![lb, rb, lp, rp, ls, rs].contains(&token) {
            g.production(macro_token, [token]);
        }
    }
    for (open, close) in [(lp, rp), (lb, rb), (ls, rs)] {
        g.production(macro_matcher, [open, macro_matcher_tokens, close]);
        g.production(macro_transcriber, [open, macro_transcriber_tokens, close]);
    }
    g.production(macro_matcher_tokens, []);
    g.production(macro_matcher_tokens, [macro_matcher_nonempty]);
    g.production(macro_matcher_nonempty, [macro_matcher_token]);
    g.production(
        macro_matcher_nonempty,
        [macro_matcher_nonempty, macro_matcher_token],
    );
    g.production(macro_matcher_token, [macro_matcher]);
    g.production(macro_matcher_token, [macro_metavariable]);
    g.production(macro_matcher_token, [macro_matcher_repetition]);
    // Rust Reference `MacroMatch` permits IDENTIFIER_OR_KEYWORD (except `crate`)
    // as a metavariable name; transcriber substitutions also allow `$crate`.
    let macro_meta_ident = g.nonterminal("macro_meta_ident", false);
    g.production(macro_meta_ident, [ident]);
    let mut macro_meta_ident_rules = ident_rules.to_vec();
    for tok in kw.iter().copied().chain([
        ref_kw,
        dyn_kw,
        macro_rules_kw,
        extern_kw,
        unsafe_kw,
        super_kw,
        try_kw,
        gen_kw,
        yield_kw,
    ]) {
        macro_meta_ident_rules.push((g.production_id(macro_meta_ident, [tok]), tok));
    }
    g.production(macro_metavariable, [dollar, macro_meta_ident, colon, ident]);
    g.production(macro_transcriber_tokens, []);
    g.production(
        macro_transcriber_tokens,
        [macro_transcriber_tokens, macro_transcriber_token],
    );
    g.production(macro_transcriber_token, [macro_transcriber]);
    g.production(macro_transcriber_token, [macro_substitution]);
    g.production(macro_transcriber_token, [macro_transcriber_repetition]);
    g.production(macro_substitution, [dollar, macro_meta_ident]);
    g.production(macro_substitution, [dollar, crate_identifier]);
    let mut macro_trans_rep_rules = Vec::new();
    for repeat in [star, plus, question] {
        g.production(
            macro_matcher_repetition,
            [dollar, lp, macro_matcher_nonempty, rp, repeat],
        );
        macro_trans_rep_rules.push(g.production_id(
            macro_transcriber_repetition,
            [dollar, lp, macro_transcriber_tokens, rp, repeat],
        ));
    }
    for repeat in [star, plus, question] {
        for separator in [
            comma, semi, path_sep, pipe, colon, dot, slash, minus, arrow, fat_arrow, andand, oror,
        ] {
            g.production(
                macro_matcher_repetition,
                [dollar, lp, macro_matcher_nonempty, rp, separator, repeat],
            );
            macro_trans_rep_rules.push(g.production_id(
                macro_transcriber_repetition,
                [dollar, lp, macro_transcriber_tokens, rp, separator, repeat],
            ));
        }
    }
    for token in tokens.iter().chain(&kw).copied() {
        if ![lb, rb, lp, rp, ls, rs, dollar].contains(&token) {
            g.production(macro_matcher_token, [token]);
            g.production(macro_transcriber_token, [token]);
        } else if token == dollar {
            // Rust Reference `MacroTranscriber` permits a lone `$` token
            // (e.g. forwarding `$` into a nested `macro_rules!` helper).
            // Prefer shifting `$ident`, `$crate`, and `$(...)` over reducing a bare `$`.
            let p_bare_dollar = g.production_id(macro_transcriber_token, [token]);
            for &(shift_rule, tok) in &macro_meta_ident_rules {
                g.commit_shift(p_bare_dollar, shift_rule, tok);
            }
            g.commit_shift(p_bare_dollar, p_crate_ident, crate_kw);
            for &shift_rule in &macro_trans_rep_rules {
                g.commit_shift(p_bare_dollar, shift_rule, lp);
            }
        }
    }
    g.production(args, [lp, rp]);
    g.production(args, [lp, arg_list, rp]);
    g.production(block_argument, [block]);
    g.production(attr_arg, [statement_attributes, expr]);
    g.production(attr_arg, [statement_attributes, block_argument]);
    g.production(arg_list, [expr]);
    g.production(arg_list, [block_argument]);
    g.production(arg_list, [attr_arg]);
    g.production(arg_list, [arg_list, comma, expr]);
    g.production(arg_list, [arg_list, comma, block_argument]);
    g.production(arg_list, [arg_list, comma, attr_arg]);
    g.production(arg_list, [arg_list, comma]);
    g.production(if_statement, [if_kw, condition_top, block]);
    let elseif_statement = g.nonterminal("else_if_statement", true);
    g.production(
        if_statement,
        [if_kw, condition_top, block, else_kw, elseif_statement],
    );
    g.production(elseif_statement, [if_kw, condition_top, block]);
    g.production(
        elseif_statement,
        [if_kw, condition_top, block, else_kw, elseif_statement],
    );
    g.production(if_expr, [if_kw, condition_top, block, else_kw, block]);
    g.production(if_expr, [if_kw, condition_top, block, else_kw, if_expr]);
    g.production(label_prefix, [lifetime, colon]);
    g.production(loop_expr, [loop_kw, block]);
    g.production(loop_expr, [label_prefix, loop_kw, block]);
    g.production(while_expr, [while_kw, condition_top, block]);
    g.production(while_expr, [label_prefix, while_kw, condition_top, block]);
    // Per Rust Reference `ExpressionExceptStruct`, `for` allows brace-delimited
    // `ExpressionWithBlock` in iterator position (`match`, `if`, `loop`, `while`, `for`).
    // `gen_block` is excluded here because `gen` is a contextual identifier in editions <= 2021
    // (`for x in gen { ... }` must parse `gen` as the iterator variable).
    for iter_expr in [match_expr, if_expr, loop_expr, while_expr, for_expr] {
        g.production(for_expr, [for_kw, let_pattern, in_kw, iter_expr, block]);
        g.production(
            for_expr,
            [label_prefix, for_kw, let_pattern, in_kw, iter_expr, block],
        );
    }
    g.production(
        for_expr,
        [for_kw, let_pattern, in_kw, condition_expr, block],
    );
    g.production(
        for_expr,
        [
            label_prefix,
            for_kw,
            let_pattern,
            in_kw,
            condition_expr,
            block,
        ],
    );
    let opt_inner_attributes = g.nonterminal("opt_inner_attributes", false);
    g.production(opt_inner_attributes, []);
    g.production(
        opt_inner_attributes,
        [opt_inner_attributes, inner_attribute],
    );
    g.production(
        match_expr,
        [
            match_kw,
            condition_expr,
            lb,
            opt_inner_attributes,
            match_arms,
            rb,
        ],
    );
    g.production(match_arms, []);
    g.production(match_arms, [match_arm_list]);
    let block_match_arm = g.nonterminal("block_match_arm", true);
    let match_arm_value = g.nonterminal("match_arm_value", true);
    let match_arm_return = g.nonterminal("match_arm_return_expression", true);
    let match_pattern_alternatives = g.nonterminal("match_pattern_alternatives", true);
    let match_arm_head = g.nonterminal("match_arm_head", true);
    g.production(match_arm_list, [match_arm]);
    g.production(match_arm_list, [match_arm, comma]);
    g.production(match_arm_list, [match_arm, comma, match_arm_list]);
    g.production(match_arm_list, [block_match_arm]);
    g.production(match_arm_list, [block_match_arm, comma]);
    g.production(match_arm_list, [block_match_arm, match_arm_list]);
    g.production(match_arm_list, [block_match_arm, comma, match_arm_list]);
    g.production(match_arm_head, [match_pattern_alternatives]);
    g.production(
        match_arm_head,
        [statement_attributes, match_pattern_alternatives],
    );
    g.production(
        match_arm_head,
        [match_pattern_alternatives, if_kw, condition_top],
    );
    g.production(
        match_arm_head,
        [
            statement_attributes,
            match_pattern_alternatives,
            if_kw,
            condition_top,
        ],
    );
    g.production(match_arm, [match_arm_head, fat_arrow, match_arm_value]);
    g.production(block_match_arm, [match_arm_head, fat_arrow, block]);
    g.production(block_match_arm, [match_arm_head, fat_arrow, if_statement]);
    // Separate block-started operator chains from `expr` so `match_arm_value`
    // stays unambiguous with comma-less `block_match_arm` patterns (e.g.
    // `match x { (0, 0) => { 1 } (a, b) => 2 }`), matching rustc.
    let block_dot_postfix = g.nonterminal("block_dot_postfix", false);
    let block_left_postfix = g.nonterminal("block_left_postfix", false);
    let block_left_cast_tail = g.nonterminal("block_left_cast_tail", false);
    let block_left_mul = g.nonterminal("block_left_mul", false);
    let block_left_mul_tail = g.nonterminal("block_left_mul_tail", false);
    let block_left_add = g.nonterminal("block_left_add", false);
    let block_left_add_tail = g.nonterminal("block_left_add_tail", false);
    let block_left_shift = g.nonterminal("block_left_shift", false);
    let block_left_shift_tail = g.nonterminal("block_left_shift_tail", false);
    let block_left_bit_and = g.nonterminal("block_left_bit_and", false);
    let block_left_bit_and_tail = g.nonterminal("block_left_bit_and_tail", false);
    let block_left_bit_xor = g.nonterminal("block_left_bit_xor", false);
    let block_left_bit_xor_tail = g.nonterminal("block_left_bit_xor_tail", false);
    let block_left_bit_or = g.nonterminal("block_left_bit_or", false);
    let block_left_bit_or_tail = g.nonterminal("block_left_bit_or_tail", false);
    let block_left_comparable = g.nonterminal("block_left_comparable", false);
    let block_left_comparable_tail = g.nonterminal("block_left_comparable_tail", false);
    let block_left_compare = g.nonterminal("block_left_compare", false);
    let block_left_and = g.nonterminal("block_left_and", false);
    let block_left_or = g.nonterminal("block_left_or", false);
    let block_left_expr = g.nonterminal("block_left_expr", false);
    for base in [block, block_dot_postfix] {
        g.production(
            block_dot_postfix,
            [base, dot, member_ident, path_sep, type_arguments, args],
        );
        g.production(block_dot_postfix, [base, dot, member_ident]);
        g.production(block_dot_postfix, [base, dot, integer]);
        g.production(block_dot_postfix, [base, dot, float]);
        g.production(block_dot_postfix, [base, dot, await_kw]);
        g.production(block_dot_postfix, [base, question]);
    }
    g.production(block_dot_postfix, [block_dot_postfix, args]);
    g.production(block_dot_postfix, [block_dot_postfix, ls, expr, rs]);
    g.production(block_dot_postfix, [block_dot_postfix, ls, block, rs]);
    for base in [block, block_left_postfix] {
        g.production(
            block_left_postfix,
            [base, dot, member_ident, path_sep, type_arguments, args],
        );
        g.production(block_left_postfix, [base, dot, member_ident]);
        g.production(block_left_postfix, [base, dot, integer]);
        g.production(block_left_postfix, [base, dot, float]);
        g.production(block_left_postfix, [base, dot, await_kw]);
        g.production(block_left_postfix, [base, question]);
        g.production(block_left_postfix, [base, args]);
        g.production(block_left_postfix, [base, ls, expr, rs]);
        g.production(block_left_postfix, [base, ls, block, rs]);
    }
    g.production(block_left_cast_tail, [block, as_kw, cast_type]);
    g.production(block_left_cast_tail, [block_left_postfix, as_kw, cast_type]);
    g.production(
        block_left_cast_tail,
        [block_left_cast_tail, as_kw, cast_type],
    );
    g.production(block_left_mul, [block_left_postfix]);
    g.production(block_left_mul_tail, [block_left_cast_tail]);
    for (normal, trailing, lower, lower_tail, right, right_tail, ops) in [
        (
            block_left_bit_or,
            block_left_bit_or_tail,
            block_left_bit_xor,
            block_left_bit_xor_tail,
            bit_xor,
            bit_xor_tail,
            vec![pipe],
        ),
        (
            block_left_bit_xor,
            block_left_bit_xor_tail,
            block_left_bit_and,
            block_left_bit_and_tail,
            bit_and,
            bit_and_tail,
            vec![caret],
        ),
        (
            block_left_bit_and,
            block_left_bit_and_tail,
            block_left_shift,
            block_left_shift_tail,
            shift_expr,
            shift_tail,
            vec![amp],
        ),
        (
            block_left_shift,
            block_left_shift_tail,
            block_left_add,
            block_left_add_tail,
            additive,
            add_tail,
            vec![shl],
        ),
        (
            block_left_add,
            block_left_add_tail,
            block_left_mul,
            block_left_mul_tail,
            multiplicative,
            mul_tail,
            vec![plus, minus],
        ),
        (
            block_left_mul,
            block_left_mul_tail,
            block_left_postfix,
            block_left_cast_tail,
            cast,
            cast_tail,
            vec![star, slash, percent],
        ),
    ] {
        if normal != block_left_mul {
            g.production(normal, [lower]);
            g.production(trailing, [lower_tail]);
        }
        for op in ops {
            g.production(normal, [block, op, right]);
            g.production(normal, [block, op, block]);
            g.production(trailing, [block, op, right_tail]);
            for left in [normal, trailing] {
                if op == shl && left == trailing {
                    continue;
                }
                g.production(normal, [left, op, right]);
                g.production(normal, [left, op, block]);
                g.production(trailing, [left, op, right_tail]);
            }
        }
    }
    g.production(block_left_comparable, [block_left_bit_or]);
    g.production(block_left_comparable_tail, [block_left_bit_or_tail]);
    for op in [lt, gt, le, ge, eqeq, ne] {
        g.production(block_left_comparable, [block, op, bit_or]);
        g.production(block_left_comparable, [block, op, block]);
        g.production(block_left_comparable_tail, [block, op, bit_or_tail]);
        g.production(block_left_comparable, [block_left_comparable, op, bit_or]);
        g.production(block_left_comparable, [block_left_comparable, op, block]);
        g.production(
            block_left_comparable_tail,
            [block_left_comparable, op, bit_or_tail],
        );
        if op != lt {
            g.production(
                block_left_comparable,
                [block_left_comparable_tail, op, bit_or],
            );
            g.production(
                block_left_comparable,
                [block_left_comparable_tail, op, block],
            );
            g.production(
                block_left_comparable_tail,
                [block_left_comparable_tail, op, bit_or_tail],
            );
        }
    }
    g.production(block_left_comparable, [block, gt, gt, bit_or]);
    g.production(block_left_comparable, [block, gt, gt, block]);
    g.production(block_left_comparable_tail, [block, gt, gt, bit_or_tail]);
    g.production(
        block_left_comparable,
        [block_left_comparable, gt, gt, bit_or],
    );
    g.production(
        block_left_comparable,
        [block_left_comparable, gt, gt, block],
    );
    g.production(
        block_left_comparable_tail,
        [block_left_comparable, gt, gt, bit_or_tail],
    );
    g.production(
        block_left_comparable,
        [block_left_comparable_tail, gt, gt, bit_or],
    );
    g.production(
        block_left_comparable,
        [block_left_comparable_tail, gt, gt, block],
    );
    g.production(
        block_left_comparable_tail,
        [block_left_comparable_tail, gt, gt, bit_or_tail],
    );
    g.production(block_left_compare, [block_left_comparable]);
    g.production(block_left_compare, [block_left_comparable_tail]);
    for start in [block, block_left_bit_or, block_left_bit_or_tail] {
        let p_range = g.production_id(block_left_compare, [start, range]);
        all_range_from_reduces.push(p_range);
        for &shift_rule in &expr_andand_shifts {
            g.commit_shift(p_range, shift_rule, andand);
        }
        g.production(block_left_compare, [start, range, block]);
        g.production(block_left_compare, [start, inclusive_range, block]);
        for end in [bit_or, bit_or_tail] {
            g.production(block_left_compare, [start, range, end]);
            g.production(block_left_compare, [start, inclusive_range, end]);
        }
    }
    g.production(block_left_and, [block_left_compare]);
    g.production(block_left_and, [block, andand, compare]);
    g.production(block_left_and, [block, andand, block]);
    g.production(block_left_and, [block_left_and, andand, compare]);
    g.production(block_left_and, [block_left_and, andand, block]);
    g.production(block_left_or, [block_left_and]);
    g.production(block_left_or, [block, oror, logic_and]);
    g.production(block_left_or, [block, oror, block]);
    g.production(block_left_or, [block_left_or, oror, logic_and]);
    g.production(block_left_or, [block_left_or, oror, block]);
    g.production(block_left_expr, [block_left_or]);
    for op in [
        eq, add_eq, sub_eq, mul_eq, div_eq, rem_eq, bit_and_eq, bit_xor_eq, bit_or_eq, shl_eq,
        shr_eq,
    ] {
        g.production(block_left_expr, [block, op, assign]);
        g.production(block_left_expr, [block, op, block]);
        g.production(block_left_expr, [block_left_or, op, assign]);
        g.production(block_left_expr, [block_left_or, op, block]);
    }
    g.production(local_initializer, [block_left_expr]);
    g.production(arg_list, [block_left_expr]);
    g.production(arg_list, [arg_list, comma, block_left_expr]);
    g.production(attr_arg, [statement_attributes, block_left_expr]);
    g.production(primary, [lp, block_left_expr, rp]);
    g.production(primary, [ls, block_left_expr, semi, expr, rs]);
    g.production(primary, [ls, expr, semi, block_left_expr, rs]);
    g.production(primary, [ls, block_left_expr, semi, block_left_expr, rs]);
    g.production(primary, [ls, block_left_expr, semi, block, rs]);
    g.production(primary, [ls, block, semi, block_left_expr, rs]);
    g.production(postfix, [postfix, ls, block_left_expr, rs]);
    g.production(tuple_elem, [block_left_expr]);
    g.production(struct_expr_field, [member_ident, colon, block_left_expr]);
    g.production(struct_expr_field, [integer, colon, block_left_expr]);
    g.production(
        struct_expr_field,
        [
            struct_expr_field_attributes,
            member_ident,
            colon,
            block_left_expr,
        ],
    );
    g.production(
        struct_expr_field,
        [
            struct_expr_field_attributes,
            integer,
            colon,
            block_left_expr,
        ],
    );
    g.production(tail_return, [return_kw, block_left_expr]);
    g.production(tail_break, [break_kw, block_left_expr]);
    g.production(tail_break, [break_kw, lifetime, block_left_expr]);
    g.production(stmt, [return_kw, block_left_expr, semi]);
    g.production(stmt, [break_kw, block_left_expr, semi]);
    g.production(stmt, [break_kw, lifetime, block_left_expr, semi]);
    g.production(
        attributed_stmt,
        [statement_attributes, return_kw, block_left_expr, semi],
    );
    g.production(assign, [yield_kw, block_left_expr]);
    // Allow block-started operator chains as right-hand operands in `expr` so
    // precedence binds naturally (e.g., `1 + { 2 } * 3` parses as `1 + ({ 2 } * 3)`).
    for op in [minus, bang, star, amp] {
        g.production(unary, [op, block_left_postfix]);
    }
    g.production(unary, [amp, mut_kw, block_left_postfix]);
    g.production(unary, [amp, raw_kw, const_kw, block_left_postfix]);
    g.production(unary, [amp, raw_kw, mut_kw, block_left_postfix]);
    for op_rhs in [
        vec![andand, block_left_postfix],
        vec![andand, mut_kw, block_left_postfix],
        vec![andand, raw_kw, const_kw, block_left_postfix],
        vec![andand, raw_kw, mut_kw, block_left_postfix],
    ] {
        let shift_rule = g.production_id(unary, op_rhs);
        for &reduce_rule in &all_range_from_reduces {
            g.commit_shift(reduce_rule, shift_rule, andand);
        }
        expr_andand_shifts.push(shift_rule);
    }
    for (normal, trailing, right, right_tail, ops) in [
        (
            bit_or,
            bit_or_tail,
            block_left_bit_xor,
            block_left_bit_xor_tail,
            vec![pipe],
        ),
        (
            bit_xor,
            bit_xor_tail,
            block_left_bit_and,
            block_left_bit_and_tail,
            vec![caret],
        ),
        (
            bit_and,
            bit_and_tail,
            block_left_shift,
            block_left_shift_tail,
            vec![amp],
        ),
        (
            shift_expr,
            shift_tail,
            block_left_add,
            block_left_add_tail,
            vec![shl],
        ),
        (
            additive,
            add_tail,
            block_left_mul,
            block_left_mul_tail,
            vec![plus, minus],
        ),
        (
            multiplicative,
            mul_tail,
            block_left_postfix,
            block_left_cast_tail,
            vec![star, slash, percent],
        ),
    ] {
        for op in ops {
            for left in [normal, trailing] {
                if op == shl && left == trailing {
                    continue;
                }
                g.production(normal, [left, op, right]);
                g.production(trailing, [left, op, right_tail]);
            }
        }
    }
    for op in [lt, gt, le, ge, eqeq, ne] {
        g.production(comparable, [comparable, op, block_left_bit_or]);
        g.production(comparable_tail, [comparable, op, block_left_bit_or_tail]);
        if op != lt {
            g.production(comparable, [comparable_tail, op, block_left_bit_or]);
            g.production(
                comparable_tail,
                [comparable_tail, op, block_left_bit_or_tail],
            );
        }
    }
    g.production(comparable, [comparable, gt, gt, block_left_bit_or]);
    g.production(
        comparable_tail,
        [comparable, gt, gt, block_left_bit_or_tail],
    );
    g.production(comparable, [comparable_tail, gt, gt, block_left_bit_or]);
    g.production(
        comparable_tail,
        [comparable_tail, gt, gt, block_left_bit_or_tail],
    );
    for end in [block_left_bit_or, block_left_bit_or_tail] {
        g.production(prefix_range, [range, end]);
        g.production(prefix_range, [inclusive_range, end]);
        for start in [bit_or, bit_or_tail] {
            g.production(compare, [start, range, end]);
            g.production(compare, [start, inclusive_range, end]);
        }
    }
    g.production(logic_and, [logic_and, andand, block_left_compare]);
    g.production(logic_or, [logic_or, oror, block_left_and]);
    for op in [
        eq, add_eq, sub_eq, mul_eq, div_eq, rem_eq, bit_and_eq, bit_xor_eq, bit_or_eq, shl_eq,
        shr_eq,
    ] {
        g.production(assign, [logic_or, op, block_left_expr]);
    }
    // Mirror non-left-edge block operands in `statement_expr` so statements like
    // `({ 1 });`, `1 + { 2 } * 3;`, `&{ 1 };`, and `x = { 1 } + 2;` work while
    // `{ 1 } + 2;` remains rejected per rustc.
    g.production(statement_primary, [lp, block, rp]);
    g.production(statement_primary, [lp, block_left_expr, rp]);
    g.production(statement_primary, [ls, expr, semi, block, rs]);
    g.production(statement_primary, [ls, block, semi, expr, rs]);
    g.production(statement_primary, [ls, block, semi, block, rs]);
    g.production(statement_primary, [ls, block_left_expr, semi, expr, rs]);
    g.production(statement_primary, [ls, expr, semi, block_left_expr, rs]);
    g.production(
        statement_primary,
        [ls, block_left_expr, semi, block_left_expr, rs],
    );
    g.production(statement_primary, [ls, block_left_expr, semi, block, rs]);
    g.production(statement_primary, [ls, block, semi, block_left_expr, rs]);
    g.production(statement_postfix, [statement_postfix, ls, block, rs]);
    g.production(
        statement_postfix,
        [statement_postfix, ls, block_left_expr, rs],
    );
    for op in [minus, bang, star, amp] {
        g.production(statement_unary, [op, block]);
        g.production(statement_unary, [op, block_left_postfix]);
    }
    g.production(statement_unary, [amp, mut_kw, block]);
    g.production(statement_unary, [amp, raw_kw, const_kw, block]);
    g.production(statement_unary, [amp, raw_kw, mut_kw, block]);
    g.production(statement_unary, [amp, mut_kw, block_left_postfix]);
    g.production(statement_unary, [amp, raw_kw, const_kw, block_left_postfix]);
    g.production(statement_unary, [amp, raw_kw, mut_kw, block_left_postfix]);
    for op_rhs in [
        vec![andand, block],
        vec![andand, mut_kw, block],
        vec![andand, raw_kw, const_kw, block],
        vec![andand, raw_kw, mut_kw, block],
        vec![andand, block_left_postfix],
        vec![andand, mut_kw, block_left_postfix],
        vec![andand, raw_kw, const_kw, block_left_postfix],
        vec![andand, raw_kw, mut_kw, block_left_postfix],
    ] {
        let shift_rule = g.production_id(statement_unary, op_rhs);
        for &reduce_rule in &all_range_from_reduces {
            g.commit_shift(reduce_rule, shift_rule, andand);
        }
    }
    for (normal, trailing, right, right_tail, ops) in [
        (
            statement_bit_or,
            statement_bit_or_tail,
            block_left_bit_xor,
            block_left_bit_xor_tail,
            vec![pipe],
        ),
        (
            statement_bit_xor,
            statement_bit_xor_tail,
            block_left_bit_and,
            block_left_bit_and_tail,
            vec![caret],
        ),
        (
            statement_bit_and,
            statement_bit_and_tail,
            block_left_shift,
            block_left_shift_tail,
            vec![amp],
        ),
        (
            statement_shift,
            statement_shift_tail,
            block_left_add,
            block_left_add_tail,
            vec![shl],
        ),
        (
            statement_add,
            statement_add_tail,
            block_left_mul,
            block_left_mul_tail,
            vec![plus, minus],
        ),
        (
            statement_mul,
            statement_mul_tail,
            block_left_postfix,
            block_left_cast_tail,
            vec![star, slash, percent],
        ),
    ] {
        for op in ops {
            for left in [normal, trailing] {
                if op == shl && left == trailing {
                    continue;
                }
                g.production(normal, [left, op, block]);
                g.production(normal, [left, op, right]);
                g.production(trailing, [left, op, right_tail]);
            }
        }
    }
    for op in [lt, gt, le, ge, eqeq, ne] {
        g.production(statement_comparable, [statement_comparable, op, block]);
        g.production(
            statement_comparable,
            [statement_comparable, op, block_left_bit_or],
        );
        g.production(
            statement_comparable_tail,
            [statement_comparable, op, block_left_bit_or_tail],
        );
        if op != lt {
            g.production(statement_comparable, [statement_comparable_tail, op, block]);
            g.production(
                statement_comparable,
                [statement_comparable_tail, op, block_left_bit_or],
            );
            g.production(
                statement_comparable_tail,
                [statement_comparable_tail, op, block_left_bit_or_tail],
            );
        }
    }
    g.production(statement_comparable, [statement_comparable, gt, gt, block]);
    g.production(
        statement_comparable,
        [statement_comparable, gt, gt, block_left_bit_or],
    );
    g.production(
        statement_comparable_tail,
        [statement_comparable, gt, gt, block_left_bit_or_tail],
    );
    g.production(
        statement_comparable,
        [statement_comparable_tail, gt, gt, block],
    );
    g.production(
        statement_comparable,
        [statement_comparable_tail, gt, gt, block_left_bit_or],
    );
    g.production(
        statement_comparable_tail,
        [statement_comparable_tail, gt, gt, block_left_bit_or_tail],
    );
    for end in [block_left_bit_or, block_left_bit_or_tail] {
        g.production(statement_prefix_range, [range, end]);
        g.production(statement_prefix_range, [inclusive_range, end]);
        for start in [statement_bit_or, statement_bit_or_tail] {
            g.production(statement_compare, [start, range, end]);
            g.production(statement_compare, [start, inclusive_range, end]);
        }
    }
    g.production(statement_and, [statement_and, andand, block]);
    g.production(statement_and, [statement_and, andand, block_left_compare]);
    g.production(statement_or, [statement_or, oror, block]);
    g.production(statement_or, [statement_or, oror, block_left_and]);
    for op in [
        eq, add_eq, sub_eq, mul_eq, div_eq, rem_eq, bit_and_eq, bit_xor_eq, bit_or_eq, shl_eq,
        shr_eq,
    ] {
        g.production(statement_assign, [statement_or, op, block]);
        g.production(statement_assign, [statement_or, op, block_left_expr]);
    }
    g.production(
        const_item,
        [const_kw, ident, colon, ty, eq, block_left_expr, semi],
    );
    g.production(
        const_item,
        [
            pub_visibility,
            const_kw,
            ident,
            colon,
            ty,
            eq,
            block_left_expr,
            semi,
        ],
    );
    g.production(
        static_item,
        [
            visibility,
            static_kw,
            ident,
            colon,
            ty,
            eq,
            block_left_expr,
            semi,
        ],
    );
    g.production(
        static_item,
        [
            visibility,
            static_kw,
            mut_kw,
            ident,
            colon,
            ty,
            eq,
            block_left_expr,
            semi,
        ],
    );
    g.production(
        static_item,
        [
            visibility,
            static_kw,
            ref_kw,
            ident,
            colon,
            ty,
            eq,
            block_left_expr,
            semi,
        ],
    );
    g.production(match_arm_value, [expr]);
    g.production(match_arm_value, [block_dot_postfix]);
    g.production(match_arm_value, [match_arm_return]);
    g.production(match_arm_value, [break_kw]);
    g.production(match_arm_value, [break_kw, expr]);
    g.production(match_arm_value, [break_kw, lifetime]);
    g.production(match_arm_value, [break_kw, lifetime, expr]);
    g.production(match_arm_value, [continue_kw]);
    g.production(match_arm_value, [continue_kw, lifetime]);
    g.production(match_arm_return, [return_kw]);
    g.production(match_arm_return, [return_kw, expr]);
    g.production(match_pattern_alternatives, [match_pattern]);
    g.production(match_pattern_alternatives, [pipe, match_pattern]);
    g.production(
        match_pattern_alternatives,
        [match_pattern_alternatives, pipe, match_pattern],
    );
    g.production(
        struct_item,
        [
            visibility,
            struct_kw,
            ident,
            opt_generics,
            opt_where,
            lb,
            fields,
            rb,
        ],
    );
    g.production(
        struct_item,
        [
            visibility,
            struct_kw,
            ident,
            opt_generics,
            tuple_fields,
            opt_where,
            semi,
        ],
    );
    g.production(
        struct_item,
        [visibility, struct_kw, ident, opt_generics, opt_where, semi],
    );
    g.production(
        union_item,
        [union_kw, ident, opt_generics, opt_where, lb, fields, rb],
    );
    g.production(
        union_item,
        [
            pub_visibility,
            union_kw,
            ident,
            opt_generics,
            opt_where,
            lb,
            fields,
            rb,
        ],
    );
    let vis_restriction = g.nonterminal("visibility_restriction", false);
    g.production(vis_restriction, [crate_identifier]);
    g.production(vis_restriction, [self_kw]);
    g.production(vis_restriction, [super_kw]);
    g.production(vis_restriction, [in_kw, path]);
    let crate_vis_path = g.nonterminal("crate_vis_path", false);
    g.production(crate_vis_path, [type_path_segment]);
    g.production(
        crate_vis_path,
        [type_path_prefix, path_sep, type_path_segment],
    );
    g.production(
        crate_vis_path,
        [crate_vis_path, path_sep, type_path_segment],
    );
    g.production(crate_vis_path, [crate_vis_path, path_sep, type_arguments]);
    g.production(tuple_field, [ty]);
    g.production(tuple_field, [pub_kw, ty]);
    g.production(tuple_field, [pub_kw, lp, vis_restriction, rp, ty]);
    g.production(tuple_field, [crate_kw, crate_vis_path]);
    g.production(tuple_field, [statement_attributes, ty]);
    g.production(tuple_field, [statement_attributes, pub_kw, ty]);
    g.production(
        tuple_field,
        [statement_attributes, pub_kw, lp, vis_restriction, rp, ty],
    );
    g.production(
        tuple_field,
        [statement_attributes, crate_kw, crate_vis_path],
    );
    g.production(tuple_fields, [lp, tuple_field, rp]);
    g.production(tuple_fields, [lp, tuple_field_list, rp]);
    g.production(tuple_fields, [lp, rp]);
    g.production(tuple_fields, [lp, tuple_field, comma, rp]);
    g.production(tuple_fields, [lp, tuple_field_list, comma, rp]);
    g.production(tuple_field_list, [tuple_field, comma, tuple_field]);
    g.production(tuple_field_list, [tuple_field_list, comma, tuple_field]);
    g.production(fields, []);
    g.production(fields, [field]);
    g.production(fields, [fields, comma, field]);
    g.production(fields, [fields, comma]);
    g.production(field, [visibility, member_ident, colon, ty]);
    g.production(
        field,
        [statement_attributes, visibility, member_ident, colon, ty],
    );
    g.production(
        enum_item,
        [
            visibility,
            enum_kw,
            ident,
            opt_generics,
            opt_where,
            lb,
            variants,
            rb,
        ],
    );
    g.production(variants, []);
    g.production(variants, [variant]);
    g.production(variants, [variants, comma, variant]);
    g.production(variants, [variant_attributes, variant]);
    g.production(variants, [variants, comma, variant_attributes, variant]);
    g.production(variant_attributes, [outer_attribute]);
    g.production(variant_attributes, [variant_attributes, outer_attribute]);
    g.production(variants, [variants, comma]);
    g.production(variant, [ident]);
    g.production(variant, [ident, eq, expr]);
    g.production(variant, [ident, tuple_fields]);
    g.production(variant, [ident, tuple_fields, eq, expr]);
    g.production(variant, [ident, lb, fields, rb]);
    g.production(variant, [ident, lb, fields, rb, eq, expr]);
    for (idx, prefix) in [
        vec![visibility, trait_kw],
        vec![unsafe_kw, trait_kw],
        vec![pub_visibility, unsafe_kw, trait_kw],
    ]
    .into_iter()
    .enumerate()
    {
        let mut t1 = prefix.clone();
        t1.extend([ident, opt_generics, opt_where, lb, trait_members, rb]);
        g.production(trait_item, t1);
        let mut t2 = prefix.clone();
        t2.extend([
            ident,
            opt_generics,
            colon,
            bounds,
            opt_where,
            lb,
            trait_members,
            rb,
        ]);
        g.production(trait_item, t2);
        // RFC 1733 / nightly `trait_alias`: `trait Alias<T> = Bounds where ...;`
        // Trait aliases cannot be `unsafe`.
        if idx == 0 {
            let mut t_alias = prefix;
            t_alias.extend([ident, opt_generics, eq, bounds, opt_where, semi]);
            g.production(trait_item, t_alias);
        }
    }
    g.production(trait_members, []);
    g.production(trait_members, [trait_members, trait_member]);
    g.production(trait_member, [trait_method]);
    g.production(trait_member, [statement_attributes, trait_method]);
    g.production(trait_member, [function]);
    g.production(trait_member, [statement_attributes, function]);
    g.production(trait_member, [associated_type]);
    g.production(trait_member, [statement_attributes, associated_type]);
    g.production(trait_member, [associated_constant]);
    g.production(trait_member, [statement_attributes, associated_constant]);
    g.production(trait_member, [macro_item]);
    g.production(trait_member, [statement_attributes, macro_item]);
    g.production(associated_constant, [const_kw, ident, colon, ty, semi]);
    g.production(
        associated_constant,
        [const_kw, ident, colon, ty, eq, expr, semi],
    );
    g.production(
        associated_type,
        [type_kw, ident, opt_generics, opt_where, semi],
    );
    g.production(
        associated_type,
        [type_kw, ident, opt_generics, colon, bounds, opt_where, semi],
    );
    g.production(
        associated_type,
        [type_kw, ident, opt_generics, eq, ty, opt_where, semi],
    );
    g.production(
        associated_type,
        [
            type_kw,
            ident,
            opt_generics,
            colon,
            bounds,
            eq,
            ty,
            opt_where,
            semi,
        ],
    );
    let impl_prefix = g.nonterminal("impl_prefix", false);
    g.production(impl_prefix, [impl_kw]);
    g.production(impl_prefix, [unsafe_kw, impl_kw]);
    g.production(impl_prefix, [default_kw, impl_kw]);
    g.production(impl_prefix, [default_kw, unsafe_kw, impl_kw]);
    let impl_generics = g.nonterminal("impl_generics", false);
    g.production(impl_generics, [lt, gt]);
    g.production(impl_generics, [lt, generic_param_list, gt]);
    g.production(
        impl_item,
        [impl_prefix, ty_no_qual, opt_where, lb, items, rb],
    );
    g.production(
        impl_item,
        [impl_prefix, impl_generics, ty, opt_where, lb, items, rb],
    );
    g.production(
        impl_item,
        [impl_prefix, type_path, for_kw, ty, opt_where, lb, items, rb],
    );
    g.production(
        impl_item,
        [
            impl_prefix,
            impl_generics,
            type_path,
            for_kw,
            ty,
            opt_where,
            lb,
            items,
            rb,
        ],
    );
    g.production(
        impl_item,
        [
            impl_prefix,
            bang,
            type_path,
            for_kw,
            ty,
            opt_where,
            lb,
            items,
            rb,
        ],
    );
    g.production(
        impl_item,
        [
            impl_prefix,
            impl_generics,
            bang,
            type_path,
            for_kw,
            ty,
            opt_where,
            lb,
            items,
            rb,
        ],
    );
    g.production(
        impl_item,
        [impl_prefix, type_path, for_kw, ty, opt_where, semi],
    );
    g.production(
        impl_item,
        [
            impl_prefix,
            impl_generics,
            type_path,
            for_kw,
            ty,
            opt_where,
            semi,
        ],
    );
    g.production(where_clause, [where_kw, where_predicates]);
    g.production(where_predicates, [where_predicate]);
    g.production(where_predicates, [where_predicates, comma, where_predicate]);
    g.production(where_predicates, [where_predicates, comma]);
    g.production(where_predicate, [where_ty, colon, bounds]);
    g.production(where_predicate, [lifetime, colon, bounds]);
    g.production(
        where_predicate,
        [for_kw, lt, lifetime_list, gt, where_ty, colon, bounds],
    );
    g.production(higher_ranked_reference_type, [amp, lifetime, ty]);
    g.production(qualified_type, [lt, qualified_type_tail]);
    g.production(qualified_type, [shl, qualified_type_tail_nested]);
    g.production(
        qualified_expression,
        [lt, ty, as_kw, type_path, gt, path_sep, path],
    );
    g.production(qualified_expression, [lt, ty, gt, path_sep, path]);
    g.production(
        qualified_expression,
        [
            shl,
            qualified_type_tail,
            as_kw,
            type_path,
            gt,
            path_sep,
            path,
        ],
    );
    g.production(
        qualified_expression,
        [shl, qualified_type_tail, gt, path_sep, path],
    );
    g.production(use_item, [visibility, use_kw, use_tree, semi]);
    g.production(use_tree, [path]);
    g.production(use_tree, [gen_kw]);
    g.production(use_tree, [path, as_kw, member_ident]);
    g.production(use_tree, [gen_kw, as_kw, member_ident]);
    g.production(use_tree, [path, path_sep, star]);
    g.production(use_tree, [path_sep, star]);
    g.production(use_tree, [star]);
    g.production(use_tree, [lb, use_tree_list, rb]);
    g.production(use_tree, [lb, use_tree_list, comma, rb]);
    g.production(use_tree, [path, path_sep, lb, use_tree_list, rb]);
    g.production(use_tree, [path, path_sep, lb, use_tree_list, comma, rb]);
    g.production(use_tree_list, [use_tree]);
    g.production(use_tree_list, [use_tree_list, comma, use_tree]);
    let alias_opt_where = g.nonterminal("alias_opt_where", false);
    g.production(alias_opt_where, []);
    g.production(alias_opt_where, [where_clause]);
    g.production(alias_opt_where, [where_kw]);
    g.production(
        alias_item,
        [
            visibility,
            type_kw,
            ident,
            opt_generics,
            alias_opt_where,
            eq,
            ty,
            alias_opt_where,
            semi,
        ],
    );
    g.production(
        alias_item,
        [
            visibility,
            type_kw,
            ident,
            opt_generics,
            alias_opt_where,
            semi,
        ],
    );
    g.production(
        alias_item,
        [
            visibility,
            type_kw,
            ident,
            lt,
            generic_param_list,
            ge,
            ty,
            semi,
        ],
    );
    for vis in [vec![], vec![pub_visibility]] {
        let mut c1 = vis.clone();
        c1.extend([const_kw, ident, colon, ty, eq, expr, semi]);
        g.production(const_item, c1);
        let mut c2 = vis.clone();
        c2.extend([const_kw, ident, colon, ty, eq, block, semi]);
        g.production(const_item, c2);
        let mut c3 = vis.clone();
        c3.extend([const_kw, ident, colon, ty, semi]);
        g.production(const_item, c3);
        let mut cf = vis;
        cf.extend([const_kw, const_function]);
        g.production(const_item, cf);
    }
    g.production(
        static_item,
        [visibility, static_kw, ident, colon, ty, eq, expr, semi],
    );
    g.production(
        static_item,
        [visibility, static_kw, ident, colon, ty, eq, block, semi],
    );
    g.production(
        static_item,
        [
            visibility, static_kw, mut_kw, ident, colon, ty, eq, expr, semi,
        ],
    );
    g.production(
        static_item,
        [
            visibility, static_kw, ref_kw, ident, colon, ty, eq, expr, semi,
        ],
    );
    g.production(static_item, [visibility, static_kw, ident, colon, ty, semi]);
    g.production(
        static_item,
        [visibility, static_kw, mut_kw, ident, colon, ty, semi],
    );

    g.production(inner_attribute, [inner_attribute_start, ls, meta_item, rs]);
    g.production(
        inner_attribute,
        [inner_attribute_start, ls, unsafe_kw, lp, meta_item, rp, rs],
    );
    g.production(
        function_inner_attribute,
        [inner_attribute_start, ls, meta_item, rs],
    );
    g.production(
        function_inner_attribute,
        [inner_attribute_start, ls, unsafe_kw, lp, meta_item, rp, rs],
    );
    g.production(
        function_inner_block,
        [lb, function_inner_attributes, stmts, tail, rb],
    );
    g.production(function_inner_attributes, [function_inner_attribute]);
    g.production(
        function_inner_attributes,
        [function_inner_attributes, function_inner_attribute],
    );
    g.production(stmt, [block]);
    g.production(attributed_stmt, [statement_attributes, block]);
    // The existing match statement owns its first semicolon.
    // Keep the statement level without allowing an immediate empty statement.
    for rhs in [
        vec![local, semi],
        vec![attributed_stmt],
        vec![struct_item],
        vec![union_item],
        vec![enum_item],
        vec![trait_item],
        vec![impl_item],
        vec![use_item],
        vec![alias_item],
        vec![const_item],
        vec![statement_attributes, const_item],
        vec![static_item],
        vec![statement_attributes, static_item],
        vec![macro_rules_definition],
        vec![block_function],
        vec![statement_expr, semi],
        vec![bare_match_expr, semi],
        vec![return_kw, semi],
        vec![return_kw, expr, semi],
        vec![break_kw, semi],
        vec![break_kw, expr, semi],
        vec![break_kw, lifetime, semi],
        vec![break_kw, lifetime, expr, semi],
        vec![continue_kw, semi],
        vec![continue_kw, lifetime, semi],
        vec![block],
    ] {
        g.production(nonempty_statement, rhs);
    }
    g.start(document);
    let _ = (
        tokens,
        loop_expr,
        star,
        range,
        pipe,
        caret,
        as_kw,
        const_kw,
        static_kw,
        mod_kw,
        break_kw,
        continue_kw,
        return_kw,
        self_type_kw,
        mut_kw,
        mul_eq,
        div_eq,
        rem_eq,
        shl,
        array_length,
        higher_ranked_reference_type,
        const_function,
        tuple_struct_rest,
    );
    g.compile()
}

fn identifier() -> Regex {
    let first = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        Regex::range(0x80, 0xff),
    ]);
    let word = Regex::sequence([
        first.clone(),
        Regex::choice([first, Regex::range(b'0', b'9')]).zero_or_more(),
    ]);
    Regex::choice([word.clone(), Regex::sequence([Regex::literal("r#"), word])])
}
fn numeric_suffix() -> Regex {
    Regex::choice([
        Regex::literal("u8"),
        Regex::literal("u16"),
        Regex::literal("u32"),
        Regex::literal("u64"),
        Regex::literal("u128"),
        Regex::literal("usize"),
        Regex::literal("i8"),
        Regex::literal("i16"),
        Regex::literal("i32"),
        Regex::literal("i64"),
        Regex::literal("i128"),
        Regex::literal("isize"),
        Regex::literal("f32"),
        Regex::literal("f64"),
    ])
}
fn integer_pattern() -> Regex {
    let d = Regex::range(b'0', b'9');
    let binary = Regex::range(b'0', b'1');
    let octal = Regex::range(b'0', b'7');
    let hex = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let suffix = numeric_suffix().optional();
    Regex::sequence([
        Regex::choice([
            Regex::sequence([
                d.clone(),
                Regex::choice([d, Regex::byte(b'_')]).zero_or_more(),
            ]),
            Regex::sequence([
                Regex::literal("0b"),
                Regex::byte(b'_').zero_or_more(),
                binary.clone(),
                Regex::choice([binary, Regex::byte(b'_')]).zero_or_more(),
            ]),
            Regex::sequence([
                Regex::literal("0o"),
                Regex::byte(b'_').zero_or_more(),
                octal.clone(),
                Regex::choice([octal, Regex::byte(b'_')]).zero_or_more(),
            ]),
            Regex::sequence([
                Regex::literal("0x"),
                Regex::byte(b'_').zero_or_more(),
                hex.clone(),
                Regex::choice([hex, Regex::byte(b'_')]).zero_or_more(),
            ]),
        ]),
        suffix,
    ])
}
fn float_pattern() -> Regex {
    let d = Regex::range(b'0', b'9');
    let digits = Regex::sequence([
        d.clone(),
        Regex::choice([d, Regex::byte(b'_')]).zero_or_more(),
    ]);
    let exp = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
        Regex::byte(b'_').zero_or_more(),
        digits.clone(),
    ]);
    let float_suffix = Regex::choice([Regex::literal("f32"), Regex::literal("f64")]).optional();
    Regex::sequence([
        Regex::choice([
            Regex::sequence([
                digits.clone(),
                Regex::byte(b'.'),
                digits.clone(),
                exp.clone().optional(),
            ]),
            Regex::sequence([digits, exp]),
        ]),
        float_suffix,
    ])
}
fn nested_block_comment(depth: usize) -> Regex {
    let not_star_slash = Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, b'/' - 1), (b'/' + 1, 255)]);
    let not_star_slash_inner = Regex::choice([
        not_star_slash.clone(),
        Regex::sequence([
            Regex::byte(b'/'),
            Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, 255)]),
        ]),
        Regex::sequence([
            Regex::byte(b'*'),
            Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, b'/' - 1), (b'/' + 1, 255)]),
        ]),
    ]);
    let mut comment = {
        let not_star = Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, 255)]);
        let not_star_or_slash =
            Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, b'/' - 1), (b'/' + 1, 255)]);
        let stars = Regex::byte(b'*').one_or_more();
        let body = Regex::choice([
            not_star,
            Regex::sequence([stars.clone(), not_star_or_slash]),
        ])
        .zero_or_more();
        Regex::sequence([Regex::literal("/*"), body, stars, Regex::byte(b'/')])
    };
    for _ in 1..depth {
        let stars = Regex::byte(b'*').one_or_more();
        let non_end_stars = Regex::sequence([
            stars.clone(),
            Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, b'/' - 1), (b'/' + 1, 255)]),
        ]);
        let body =
            Regex::choice([not_star_slash_inner.clone(), non_end_stars, comment]).zero_or_more();
        comment = Regex::sequence([
            Regex::literal("/*"),
            body,
            Regex::byte(b'/').zero_or_more(),
            stars,
            Regex::byte(b'/'),
        ]);
    }
    comment
}
fn quoted(quote: u8, repeat: bool, limit: u16, multiline: bool) -> Regex {
    let simple_escape = Regex::sequence([Regex::byte(b'\\'), Regex::bytes(b"\\\"'nrt0")]);
    let hex_digit = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let first_hex_digit = if limit == 128 || quote == b'\'' {
        hex_digit.clone()
    } else {
        Regex::range(b'0', b'7')
    };
    let hex_escape = Regex::sequence([Regex::literal("\\x"), first_hex_digit, hex_digit.clone()]);
    let unicode_escape = Regex::sequence([
        Regex::literal("\\u{"),
        Regex::choice([hex_digit, Regex::byte(b'_')]).one_or_more(),
        Regex::byte(b'}'),
    ]);
    let escaped = if limit == 128 {
        Regex::choice([simple_escape, hex_escape])
    } else {
        Regex::choice([simple_escape, hex_escape, unicode_escape])
    };
    let continuation = Regex::choice([
        Regex::sequence([Regex::byte(b'\\'), Regex::byte(b'\n')]),
        Regex::sequence([Regex::byte(b'\\'), Regex::byte(b'\r'), Regex::byte(b'\n')]),
    ]);
    let escape = if multiline {
        Regex::choice([escaped, continuation])
    } else {
        escaped
    };
    let mut ranges = Vec::new();
    let excluded = if multiline {
        vec![quote, b'\\', b'\r']
    } else {
        vec![quote, b'\\', b'\n', b'\r']
    };
    let mut start = 1u16;
    for byte in 1..=limit {
        if byte == limit || excluded.contains(&(byte as u8)) {
            if start < byte {
                ranges.push((start as u8, (byte - 1) as u8));
            }
            start = byte + 1;
        }
    }
    let raw = Regex::Bytes(ranges);
    let raw_crlf = Regex::sequence([Regex::byte(b'\r'), Regex::byte(b'\n')]);
    let unit = if multiline {
        Regex::choice([escape, raw_crlf, raw])
    } else if quote == b'\'' && limit == 256 {
        let ascii_raw = Regex::Bytes(vec![
            (1, b'\n' - 1),
            (b'\n' + 1, b'\r' - 1),
            (b'\r' + 1, b'\'' - 1),
            (b'\'' + 1, b'\\' - 1),
            (b'\\' + 1, 127),
        ]);
        Regex::choice([escape, ascii_raw, raw_utf8_char()])
    } else {
        Regex::choice([escape, raw])
    };
    Regex::sequence([
        Regex::byte(quote),
        if repeat { unit.zero_or_more() } else { unit },
        Regex::byte(quote),
    ])
}

/// Matches a single non-ASCII valid UTF-8 Unicode scalar value (U+0080..=U+10FFFF),
/// excluding surrogates (U+D800..=U+DFFF) and overlong encodings.
fn raw_utf8_char() -> Regex {
    let cont = Regex::range(0x80, 0xBF);
    let two_byte = Regex::sequence([Regex::range(0xC2, 0xDF), cont.clone()]);
    let three_byte = Regex::choice([
        Regex::sequence([Regex::byte(0xE0), Regex::range(0xA0, 0xBF), cont.clone()]),
        Regex::sequence([Regex::range(0xE1, 0xEC), cont.clone(), cont.clone()]),
        Regex::sequence([Regex::byte(0xED), Regex::range(0x80, 0x9F), cont.clone()]),
        Regex::sequence([Regex::range(0xEE, 0xEF), cont.clone(), cont.clone()]),
    ]);
    let four_byte = Regex::choice([
        Regex::sequence([
            Regex::byte(0xF0),
            Regex::range(0x90, 0xBF),
            cont.clone(),
            cont.clone(),
        ]),
        Regex::sequence([
            Regex::range(0xF1, 0xF3),
            cont.clone(),
            cont.clone(),
            cont.clone(),
        ]),
        Regex::sequence([
            Regex::byte(0xF4),
            Regex::range(0x80, 0x8F),
            cont.clone(),
            cont,
        ]),
    ]);
    Regex::choice([two_byte, three_byte, four_byte])
}

/// Matches the double-quoted body of a Rust C-string literal (`c"..."`).
/// Per the Rust Reference (Edition 2021+), `\xNN` allows any non-zero byte
/// (`0x01..=0xFF`), while `\0` and `\x00` are rejected.
fn c_string_quoted() -> Regex {
    let simple_escape = Regex::sequence([Regex::byte(b'\\'), Regex::bytes(b"\\\"'nrt")]);
    let hex_digit = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let nonzero_hex_digit = Regex::choice([
        Regex::range(b'1', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let hex_escape = Regex::choice([
        Regex::sequence([Regex::literal("\\x0"), nonzero_hex_digit.clone()]),
        Regex::sequence([Regex::literal("\\x"), nonzero_hex_digit, hex_digit.clone()]),
    ]);
    let unicode_escape = Regex::sequence([
        Regex::literal("\\u{"),
        Regex::choice([hex_digit, Regex::byte(b'_')]).one_or_more(),
        Regex::byte(b'}'),
    ]);
    let continuation = Regex::choice([
        Regex::sequence([Regex::byte(b'\\'), Regex::byte(b'\n')]),
        Regex::sequence([Regex::byte(b'\\'), Regex::byte(b'\r'), Regex::byte(b'\n')]),
    ]);
    let escape = Regex::choice([simple_escape, hex_escape, unicode_escape, continuation]);
    let raw = Regex::Bytes(vec![
        (1, b'\r' - 1),
        (b'\r' + 1, b'"' - 1),
        (b'"' + 1, b'\\' - 1),
        (b'\\' + 1, 255),
    ]);
    let raw_crlf = Regex::sequence([Regex::byte(b'\r'), Regex::byte(b'\n')]);
    Regex::sequence([
        Regex::byte(b'"'),
        Regex::choice([escape, raw_crlf, raw]).zero_or_more(),
        Regex::byte(b'"'),
    ])
}

fn raw_quoted(prefix: &str, limit: u8) -> Regex {
    let unit = |last_excluded| {
        Regex::choice([
            Regex::Bytes(vec![
                (0, b'\r' - 1),
                (b'\r' + 1, b'"' - 1),
                (last_excluded + 1, limit),
            ]),
            Regex::literal("\r\n"),
        ])
    };
    let n = unit(b'"');
    let c = unit(b'#');
    Regex::choice((0..=8).map(|hash_count| {
        let hashes = Regex::byte(b'#').repeat(hash_count, Some(hash_count));
        let body = if hash_count == 0 {
            n.clone().zero_or_more()
        } else {
            let partial = Regex::sequence([
                Regex::byte(b'"'),
                Regex::byte(b'#').repeat(0, Some(hash_count - 1)),
            ]);
            // A partial closer must end before a non-hash unit or another quote.
            // The body cannot consume the first complete closer.
            Regex::sequence([
                n.clone().zero_or_more(),
                Regex::sequence([
                    partial.clone().one_or_more(),
                    c.clone(),
                    n.clone().zero_or_more(),
                ])
                .zero_or_more(),
                partial.zero_or_more(),
            ])
        };
        Regex::sequence([
            Regex::literal(prefix),
            hashes.clone(),
            Regex::byte(b'"'),
            body,
            Regex::byte(b'"'),
            hashes,
        ])
    }))
}

#[cfg(test)]
#[path = "tests.rs"]
mod spec_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn try_lex_first(source: &[u8]) -> Option<(&'static [u8], usize)> {
        let owned = tables();
        let transitions = owned.lex_transitions();
        let accepts = owned.lex_accepts();
        let mut state = 0usize;
        let mut accepted = None;
        for (index, &byte) in source.iter().enumerate() {
            let next = transitions[state * 256 + usize::from(byte)];
            if next == ironoak_abi::NONE {
                break;
            }
            state = next as usize;
            if accepts[state] != ironoak_abi::NONE {
                accepted = Some((accepts[state] as usize, index + 1));
            }
        }
        let (symbol, end) = accepted?;
        let bytes = owned.symbol_name(symbol as u32)?.as_bytes();
        Some((bytes, end))
    }

    fn lex_first(source: &[u8]) -> (&'static [u8], usize) {
        try_lex_first(source).expect("nonempty token")
    }

    #[test]
    fn build_compiles_tables() {
        let tables = build().expect("Rust subset grammar compiles");
        eprintln!("Rust LR states: {}", tables.as_abi().state_count);
        assert!(tables.as_abi().state_count > 0);
    }

    #[test]
    fn grammar_is_static() {
        let tables = grammar();
        assert!(std::ptr::eq(tables, grammar()));
        assert_eq!(tables.abi_version, ironoak_abi::ABI_VERSION);
        assert!(tables.state_count > 0);
    }

    #[test]
    fn decimal_and_binary_integer_lexing_preserves_separators_and_boundaries() {
        for (source, expected, end) in [
            ("0", "integer", 1),
            ("42", "integer", 2),
            ("3_000_000", "integer", 9),
            ("12_345_678", "integer", 10),
            ("1__2_", "integer", 5),
            ("9_", "integer", 2),
            ("0_0", "integer", 3),
            ("0b0001", "integer", 6),
            ("0b1010_0101", "integer", 11),
            ("0b_101_", "integer", 7),
            ("0b1__0_", "integer", 7),
            ("0b1..=4", "integer", 3),
            ("0b1x", "integer", 3),
            ("0b", "integer", 1),
            ("0b_", "integer", 1),
            ("0b2", "integer", 1),
            ("0b102", "integer", 4),
            ("0B1", "integer", 1),
            ("0xff", "integer", 4),
            ("_3", "identifier", 2),
            ("_", "identifier", 1),
            ("as", "keyword_as", 2),
            ("aspect", "identifier", 6),
            ("3_000_000x", "integer", 9),
            ("3_000_000..=4", "integer", 9),
            ("123.5", "float", 5),
            ("1.80)", "float", 4),
            ("1.80,", "float", 4),
            ("1..80", "integer", 1),
            ("1.80.0", "float", 4),
            ("1_80.0", "float", 6),
            ("ref", "keyword_ref", 3),
            ("refmut", "identifier", 6),
            ("reference", "identifier", 9),
            ("&", "&", 1),
            ("&&", "&&", 2),
            ("&=", "&=", 2),
            ("&=!mask", "&=", 2),
            ("^", "^", 1),
            ("^=", "^=", 2),
            ("|", "|", 1),
            ("||", "||", 2),
            ("|=", "|=", 2),
            ("==", "==", 2),
            ("..=", "punct_..=", 3),
        ] {
            assert_eq!(
                lex_first(source.as_bytes()),
                (expected.as_bytes(), end),
                "{source}"
            );
        }
    }

    #[test]
    fn raw_string_lexing_preserves_delimiters_suffixes_and_boundaries() {
        for (prefix, expected) in [("r", "string"), ("br", "byte_string")] {
            for hash_count in 0..=3 {
                let hashes = "#".repeat(hash_count);
                let mut bodies = vec![
                    String::new(),
                    "raw \\n // /* \0".to_owned(),
                    "line\nnext\r\nlast".to_owned(),
                ];
                for partial_count in 0..hash_count {
                    let partial = format!("\"{}", "#".repeat(partial_count));
                    bodies.push(format!("a{partial}b"));
                    bodies.push(partial.clone());
                    bodies.push(format!("{partial}{partial}b{partial}"));
                }
                for body in bodies {
                    for suffix in ["", "suffix_0123456789", "_name", "_1", "__", "if", "as"] {
                        let source = format!("{prefix}{hashes}\"{body}\"{hashes}{suffix}");
                        assert_eq!(
                            lex_first(source.as_bytes()),
                            (expected.as_bytes(), source.len()),
                            "{source:?}"
                        );
                    }
                }
                for suffix in ["", "suffix_0123456789"] {
                    let first = format!("{prefix}{hashes}\"first\"{hashes}{suffix}");
                    for rest in [format!(" later\"{hashes}"), format!(";{first}")] {
                        let source = format!("{first}{rest}");
                        assert_eq!(
                            lex_first(source.as_bytes()),
                            (expected.as_bytes(), first.len()),
                            "{source:?}"
                        );
                    }
                }
                let unsuffixed = format!("{prefix}{hashes}\"body\"{hashes}");
                let invalid_suffix = format!("{unsuffixed}_");
                assert_eq!(
                    lex_first(invalid_suffix.as_bytes()),
                    (&b"invalid_raw_string_suffix"[..], invalid_suffix.len()),
                    "{invalid_suffix:?}"
                );
                for rest in ["1", "#"] {
                    let source = format!("{unsuffixed}{rest}");
                    assert_eq!(
                        lex_first(source.as_bytes()),
                        (expected.as_bytes(), unsuffixed.len()),
                        "{source:?}"
                    );
                }
                for body in ["a\rb", "a\r\r\nb"] {
                    let source = format!("{prefix}{hashes}\"{body}\"{hashes}");
                    assert_eq!(
                        lex_first(source.as_bytes()),
                        (&b"identifier"[..], prefix.len()),
                        "{source:?}"
                    );
                }
                let unfinished = format!("{prefix}{hashes}\"unterminated");
                assert_eq!(
                    lex_first(unfinished.as_bytes()),
                    (&b"identifier"[..], prefix.len()),
                    "{unfinished:?}"
                );
                if hash_count > 0 {
                    let mismatched =
                        format!("{prefix}{hashes}\"body\"{}", "#".repeat(hash_count - 1));
                    assert_eq!(
                        lex_first(mismatched.as_bytes()),
                        (&b"identifier"[..], prefix.len()),
                        "{mismatched:?}"
                    );
                }
                for body in ["café", "🦀"] {
                    let source = format!("{prefix}{hashes}\"{body}\"{hashes}");
                    let wanted = if prefix == "r" {
                        (expected.as_bytes(), source.len())
                    } else {
                        (&b"identifier"[..], prefix.len())
                    };
                    assert_eq!(lex_first(source.as_bytes()), wanted, "{source:?}");
                }
            }
            let unsupported = format!("{prefix}#########\"body\"#########");
            assert_eq!(
                lex_first(unsupported.as_bytes()),
                (&b"identifier"[..], prefix.len()),
                "{unsupported:?}"
            );
        }
        for (source, expected) in [
            ("\"old\\ntext\"", "string"),
            ("b\"old\\ntext\"", "byte_string"),
            ("\"line\nnext\r\nlast\"", "string"),
            ("b\"line\nnext\r\nlast\"", "byte_string"),
            ("r", "identifier"),
            ("br", "identifier"),
            ("rust", "identifier"),
            ("brown", "identifier"),
        ] {
            assert_eq!(
                lex_first(source.as_bytes()),
                (expected.as_bytes(), source.len()),
                "{source:?}"
            );
        }
    }

    #[test]
    fn hex_escapes_preserve_literal_ranges_and_two_digit_boundaries() {
        for (prefix, quote, expected, byte_literal) in [
            ("\"", '"', "string", false),
            ("'", '\'', "character", false),
            ("b\"", '"', "byte_string", true),
            ("b'", '\'', "byte_character", true),
        ] {
            for value in 0..=255 {
                for digits in [format!("{value:02x}"), format!("{value:02X}")] {
                    let source = format!("{prefix}\\x{digits}{quote}");
                    let wanted = if byte_literal || quote == '\'' || value < 128 {
                        Some((expected.as_bytes(), source.len()))
                    } else {
                        None
                    };
                    assert_eq!(try_lex_first(source.as_bytes()), wanted, "{source:?}");
                }
            }
            for escape in ["x", "x0", "xG0", "x0g", "xFG", "X00"] {
                let source = format!("{prefix}\\{escape}{quote}");
                let wanted = if byte_literal {
                    Some((&b"identifier"[..], 1))
                } else if quote == '\'' {
                    Some((&b"single_quote"[..], 1))
                } else {
                    None
                };
                assert_eq!(try_lex_first(source.as_bytes()), wanted, "{source:?}");
            }
            let source = format!("{prefix}\\x000{quote}");
            let wanted = if quote == '"' {
                Some((expected.as_bytes(), source.len()))
            } else if byte_literal {
                Some((&b"identifier"[..], 1))
            } else if quote == '\'' {
                Some((&b"single_quote"[..], 1))
            } else {
                None
            };
            assert_eq!(try_lex_first(source.as_bytes()), wanted, "{source:?}");
        }
    }

    #[test]
    fn utf8_char_and_cstring_hex_escape_lexing() {
        for source in ["'a'", "'é'", "'’'", "'中'", "'🦆'", "'\\n'", "'\\u{1F986}'"] {
            assert_eq!(
                lex_first(source.as_bytes()),
                (&b"character"[..], source.len()),
                "{source:?}"
            );
        }
        // Invalid UTF-8 sequences must not lex as a `character` token.
        for raw in [
            &b"'\x80'"[..],
            &b"'\xC0\xAF'"[..],
            &b"'\xED\xA0\x80'"[..],
            &b"'\xF4\x90\x80\x80'"[..],
        ] {
            assert_eq!(
                try_lex_first(raw),
                Some((&b"single_quote"[..], 1)),
                "{raw:?}"
            );
        }
        // Multi-char literal `'ab'` lexes `'ab` as a lifetime token, never a `character`.
        assert_eq!(
            try_lex_first(b"'ab'"),
            Some((&b"lifetime"[..], 3)),
            "multi-char literal must not lex as character"
        );
        for value in 0..=255u8 {
            let source = format!("c\"\\x{value:02x}\"");
            let wanted = if value == 0 {
                Some((&b"identifier"[..], 1))
            } else {
                Some((&b"string"[..], source.len()))
            };
            assert_eq!(try_lex_first(source.as_bytes()), wanted, "{source:?}");
        }
    }

    #[test]
    fn nested_generic_where_functions_compile_into_grammar() {
        let names = tables().symbol_names();
        assert!(
            names
                .iter()
                .any(|name| name.as_ref() == "block_function_item")
        );
    }

    #[test]
    fn extended_types_have_named_nodes() {
        let tables = build().expect("extended Rust grammar compiles");
        let names = tables.symbol_names();
        let flags = tables.symbol_flags();
        for expected in [
            "trait_method",
            "block_function_item",
            "type_argument",
            "generic_parameter",
            "const_generic_parameter",
            "type_alias",
            "meta_item",
            "tuple_fields",
            "tuple_field",
            "type_bounds",
            "associated_type",
            "associated_constant",
            "type",
            "type_no_bounds",
            "grouped_type",
            "grouped_dynamic_type",
            "long_tuple_type",
            "long_tuple_type_elements",
            "crate_identifier",
            "extern_crate_item",
            "extern_crate_name",
            "nonbrace_macro_token_group",
            "brace_macro_token_group",
            "parameter_attributes",
            "block_argument",
            "block_initializer",
            "function_inner_block",
            "function_inner_attributes",
            "function_inner_attribute",
            "empty_statement",
            "array_length",
            "macro_type",
            "qualified_type",
            "qualified_expression",
            "full_range_expression",
            "prefix_range_expression",
            "condition_prefix_range_expression",
            "statement_prefix_range_expression",
            "where_predicate",
            "async_block_expression",
            "pattern",
            "tuple_pattern",
            "slice_pattern",
            "tuple_struct_pattern",
            "tuple_struct_rest",
            "ref_binding_pattern",
            "match_expression",
            "match_arms",
            "match_arm_list",
            "match_arm",
            "block_match_arm",
            "match_arm_head",
            "match_arm_value",
            "match_arm_return_expression",
            "block_tail_return_expression",
            "block_tail_break_expression",
            "match_pattern",
            "match_pattern_alternatives",
            "nested_pattern_alternatives",
            "struct_pattern",
            "struct_pattern_fields",
            "struct_pattern_field_list",
            "struct_pattern_field",
            "struct_pattern_rest",
            "closure_parameters",
            "closure_expression",
            "condition_closure_expression",
            "statement_expression",
            "statement_assignment_expression",
            "statement_logical_or_expression",
            "statement_logical_and_expression",
            "statement_comparison_expression",
            "bitwise_or_expression",
            "bitwise_xor_expression",
            "bitwise_and_expression",
            "condition_bitwise_or_expression",
            "condition_bitwise_xor_expression",
            "condition_bitwise_and_expression",
            "statement_bitwise_or_expression",
            "statement_bitwise_xor_expression",
            "statement_bitwise_and_expression",
            "statement_additive_expression",
            "cast_expression",
            "cast_type",
            "condition_cast_expression",
            "statement_cast_expression",
            "cast_expression_trailing_cast",
            "multiplicative_expression_trailing_cast",
            "additive_expression_trailing_cast",
            "bitwise_and_expression_trailing_cast",
            "bitwise_xor_expression_trailing_cast",
            "bitwise_or_expression_trailing_cast",
            "nonrange_comparison_expression_trailing_cast",
            "condition_cast_expression_trailing_cast",
            "condition_multiplicative_expression_trailing_cast",
            "condition_additive_expression_trailing_cast",
            "condition_bitwise_and_expression_trailing_cast",
            "condition_bitwise_xor_expression_trailing_cast",
            "condition_bitwise_or_expression_trailing_cast",
            "condition_nonrange_comparison_expression_trailing_cast",
            "statement_cast_expression_trailing_cast",
            "statement_multiplicative_expression_trailing_cast",
            "statement_additive_expression_trailing_cast",
            "statement_bitwise_and_expression_trailing_cast",
            "statement_bitwise_xor_expression_trailing_cast",
            "statement_bitwise_or_expression_trailing_cast",
            "statement_nonrange_comparison_expression_trailing_cast",
            "statement_unary_expression",
            "statement_postfix_expression",
            "statement_primary_expression",
            "bare_match_expression",
            "bare_match_assignment_expression",
            "bare_match_logical_or_expression",
            "bare_match_logical_and_expression",
            "bare_match_comparison_expression",
            "bare_match_bitwise_or_expression",
            "bare_match_bitwise_xor_expression",
            "bare_match_bitwise_and_expression",
            "bare_match_additive_expression",
            "bare_match_multiplicative_expression",
            "bare_match_cast_expression",
            "bare_match_unary_expression",
            "bare_match_postfix_expression",
            "bare_match_primary_expression",
            "struct_expression",
            "struct_expression_field",
            "struct_update",
            "condition_expression",
            "tuple_expression",
            "function_pointer_type",
            "callable_trait_bound",
            "higher_ranked_trait_bound",
            "higher_ranked_reference_type",
            "dynamic_trait_object_type",
            "macro_invocation_item",
            "macro_rules_definition",
            "macro_rule",
            "macro_matcher",
            "macro_metavariable",
            "macro_matcher_repetition",
            "macro_transcriber",
            "macro_substitution",
            "macro_transcriber_repetition",
            "const_function",
            "statement",
            "nonempty_statement",
            "bare_match_continuation",
            "trait_method",
            "parameter",
        ] {
            let symbol = names
                .iter()
                .position(|name| name.as_ref() == expected)
                .unwrap_or_else(|| panic!("missing named node {expected}"));
            if matches!(
                expected,
                "type"
                    | "type_no_bounds"
                    | "type_alias"
                    | "meta_item"
                    | "tuple_fields"
                    | "tuple_field"
                    | "generic_parameter"
                    | "grouped_type"
                    | "grouped_dynamic_type"
                    | "long_tuple_type"
                    | "crate_identifier"
                    | "extern_crate_item"
                    | "extern_crate_name"
                    | "nonbrace_macro_token_group"
                    | "brace_macro_token_group"
                    | "parameter_attributes"
                    | "block_argument"
                    | "block_initializer"
                    | "function_inner_block"
                    | "function_inner_attributes"
                    | "function_inner_attribute"
                    | "empty_statement"
                    | "array_length"
                    | "const_generic_parameter"
                    | "associated_constant"
                    | "tuple_struct_rest"
                    | "block_tail_return_expression"
                    | "block_tail_break_expression"
                    | "macro_type"
                    | "qualified_type"
                    | "qualified_expression"
                    | "full_range_expression"
                    | "prefix_range_expression"
                    | "condition_prefix_range_expression"
                    | "where_predicate"
                    | "higher_ranked_reference_type"
                    | "ref_binding_pattern"
                    | "nested_pattern_alternatives"
                    | "slice_pattern"
                    | "closure_expression"
                    | "condition_closure_expression"
                    | "cast_expression"
                    | "condition_cast_expression"
            ) || expected.starts_with("statement_")
                || (expected.starts_with("bare_match_") && expected != "bare_match_continuation")
                || expected.contains("bitwise_")
                || expected.ends_with("_trailing_cast")
            {
                assert_ne!(flags[symbol] & ironoak_abi::SYMBOL_NAMED, 0, "{expected}");
            }
        }
        assert!(tables.as_abi().production_count > 100);
    }
}
