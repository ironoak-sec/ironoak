//! A Python syntax grammar for the table-driven assembly parser.
//!
//! The assembly runtime supplies layout tokens and preserves source spans.
//! Newline, indent, and dedent have zero-width forms; delimiter flags suppress physical line layout.

use std::sync::OnceLock;

use ironoak_abi::{
    Grammar, MODE_CLOSE, MODE_OPEN, MODE_POP, MODE_PUSH, MODE_SWITCH, ModeAction, ModeGrammar,
};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};

/// Returns immutable tables that remain valid for the life of the process.
pub fn grammar() -> &'static Grammar {
    &mode_grammar().common
}

/// Returns Python's immutable lexer-mode and layout grammar tables.
pub fn mode_grammar() -> &'static ModeGrammar {
    tables()
        .as_mode_abi()
        .expect("Python f-strings use lexer modes")
}

/// Returns owned compiled Python grammar tables.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(build)
}

fn build() -> OwnedGrammar {
    let mut b = GrammarBuilder::new();
    b.merge_compatible_states(true);
    b.limits(Limits {
        max_nfa_states: 65_536,
        max_dfa_states: 16_384,
        max_lr_states: 16_384,
        max_lr_items: 8_000_000,
        ..Limits::default()
    });
    const NEWLINE_FLAG: u32 = 4;
    const INDENT_FLAG: u32 = 8;
    const DEDENT_FLAG: u32 = 16;
    const OPEN_DELIMITER_FLAG: u32 = 32;
    const CLOSE_DELIMITER_FLAG: u32 = 64;
    let (nl, indent, dedent) = (NEWLINE_FLAG, INDENT_FLAG, DEDENT_FLAG);
    let newline = b.terminal(
        "NEWLINE",
        Regex::sequence([Regex::byte(b'\r').optional(), Regex::byte(b'\n')]),
        false,
    );
    b.set_symbol_flags(newline, nl);

    let ftext_mode = b.lexer_mode("fstring_text");
    let fsingle_mode = b.lexer_mode("fstring_single_text");
    let ftriple_double_mode = b.lexer_mode("fstring_triple_double_text");
    let ftriple_single_mode = b.lexer_mode("fstring_triple_single_text");
    let fexpr_mode = b.lexer_mode("fstring_expression");
    let fgroup_mode = b.lexer_mode("fstring_group");
    let fspec_mode = b.lexer_mode("fstring_format_spec");

    let ind = b.terminal("INDENT", Regex::Bytes(vec![]), false);
    b.set_symbol_flags(ind, indent);
    let ded = b.terminal("DEDENT", Regex::Bytes(vec![]), false);
    b.set_symbol_flags(ded, dedent);
    b.skip("space", Regex::bytes(b" \t").one_or_more());
    b.skip(
        "continuation",
        Regex::sequence([
            Regex::byte(b'\\'),
            Regex::byte(b'\r').optional(),
            Regex::byte(b'\n'),
        ]),
    );
    b.skip(
        "comment",
        Regex::sequence([
            Regex::byte(b'#'),
            Regex::choice([Regex::range(0x00, 0x09), Regex::range(0x0b, 0xff)]).zero_or_more(),
        ]),
    );

    let word = |b: &mut GrammarBuilder, name: &str, text: &str| {
        b.terminal(name, Regex::literal(text), false)
    };
    let punct = |b: &mut GrammarBuilder, text: &str| b.terminal(text, Regex::literal(text), false);
    let kw = |b: &mut GrammarBuilder, text: &str| word(b, text, text);
    let (
        kdef,
        kclass,
        kif,
        kelif,
        kelse,
        kwhile,
        kfor,
        kin,
        kreturn,
        klambda,
        kpass,
        kbreak,
        kcontinue,
        kraise,
        kassert,
        kimport,
        kfrom,
        kas,
        knot,
        kand,
        kor,
        ktrue,
        kfalse,
        knone,
        kasync,
        kawait,
        kwith,
        ktry,
        kexcept,
        kfinally,
        kis,
        kyield,
    ) = (
        kw(&mut b, "def"),
        kw(&mut b, "class"),
        kw(&mut b, "if"),
        kw(&mut b, "elif"),
        kw(&mut b, "else"),
        kw(&mut b, "while"),
        kw(&mut b, "for"),
        kw(&mut b, "in"),
        kw(&mut b, "return"),
        kw(&mut b, "lambda"),
        kw(&mut b, "pass"),
        kw(&mut b, "break"),
        kw(&mut b, "continue"),
        kw(&mut b, "raise"),
        kw(&mut b, "assert"),
        kw(&mut b, "import"),
        kw(&mut b, "from"),
        kw(&mut b, "as"),
        kw(&mut b, "not"),
        kw(&mut b, "and"),
        kw(&mut b, "or"),
        kw(&mut b, "True"),
        kw(&mut b, "False"),
        kw(&mut b, "None"),
        kw(&mut b, "async"),
        kw(&mut b, "await"),
        kw(&mut b, "with"),
        kw(&mut b, "try"),
        kw(&mut b, "except"),
        kw(&mut b, "finally"),
        kw(&mut b, "is"),
        kw(&mut b, "yield"),
    );
    let kdel = kw(&mut b, "del");
    let kglobal = kw(&mut b, "global");
    let knonlocal = kw(&mut b, "nonlocal");
    // Soft / Python-2 statement keywords (also usable as identifiers).
    let kmatch = kw(&mut b, "match");
    let kcase = kw(&mut b, "case");
    let ktype = kw(&mut b, "type");
    let kprint = kw(&mut b, "print");
    let kexec = kw(&mut b, "exec");

    let id = b.terminal("identifier", ident(), true);
    let number = b.terminal("number", number_pattern(), true);
    let string = b.terminal("string", string_pattern(), true);
    let bytes_string = b.terminal("bytes_string", bytes_string_pattern(), true);

    let ft_prefix = formatted_prefix();
    let fstart_triple_double = b.terminal(
        "fstring_triple_double_start",
        Regex::sequence([ft_prefix.clone(), Regex::literal("\"\"\"")]),
        false,
    );
    let fstart_triple_single = b.terminal(
        "fstring_triple_single_start",
        Regex::sequence([ft_prefix.clone(), Regex::literal("'''")]),
        false,
    );
    let fstart_double = b.terminal(
        "fstring_double_start",
        Regex::sequence([ft_prefix.clone(), Regex::literal("\"")]),
        false,
    );
    let fstart_single = b.terminal(
        "fstring_single_start",
        Regex::sequence([ft_prefix, Regex::literal("'")]),
        false,
    );
    let fend_double = b.terminal("fstring_double_end", Regex::literal("\""), false);
    let fend_single = b.terminal("fstring_single_end", Regex::literal("'"), false);
    let fend_triple_double =
        b.terminal("fstring_triple_double_end", Regex::literal("\"\"\""), false);
    let fend_triple_single = b.terminal("fstring_triple_single_end", Regex::literal("'''"), false);
    let ftext_double = b.terminal("fstring_double_text", fstring_text(b'\"'), true);
    let ftext_single = b.terminal("fstring_single_text", fstring_text(b'\''), true);
    let ftext_triple_double = b.terminal(
        "fstring_triple_double_text",
        fstring_triple_text(b'\"'),
        true,
    );
    let ftext_triple_single = b.terminal(
        "fstring_triple_single_text",
        fstring_triple_text(b'\''),
        true,
    );
    let fquote_double = b.terminal(
        "fstring_double_quote",
        Regex::choice([Regex::literal("\"\""), Regex::literal("\"")]),
        true,
    );
    let fquote_single = b.terminal(
        "fstring_single_quote",
        Regex::choice([Regex::literal("''"), Regex::literal("'")]),
        true,
    );
    let fbrace_escape = b.terminal(
        "fstring_escaped_brace",
        Regex::choice([Regex::literal("{{"), Regex::literal("}}")]),
        true,
    );
    // Single-byte fallback for a lone backslash immediately before `{` or `}`
    // (e.g. `rf"\{x}"` or `f"\}"`). Keeping it out of `fstring_text` prevents
    // `\\"` from splitting into `\` + `\"` and swallowing the closing quote.
    let fbackslash = b.terminal("fstring_backslash", Regex::byte(b'\\'), true);
    let fconversion = b.terminal(
        "fstring_conversion",
        Regex::choice([
            Regex::literal("!r"),
            Regex::literal("!s"),
            Regex::literal("!a"),
        ]),
        false,
    );
    let fopen = b.terminal("fstring_field_open", Regex::literal("{"), false);
    let fspec_colon = b.terminal("fstring_format_colon", Regex::literal(":"), false);
    let fspec_text = b.terminal(
        "fstring_format_text",
        not_bytes(b"{}\r\n").one_or_more(),
        true,
    );
    let fspec_close = b.terminal("fstring_format_close", Regex::literal("}"), false);

    let lpar = punct(&mut b, "(");
    let rpar = punct(&mut b, ")");
    let lbr = punct(&mut b, "[");
    let rbr = punct(&mut b, "]");
    let lcurly = punct(&mut b, "{");
    let rcurly = punct(&mut b, "}");
    for (s, f) in [
        (lpar, OPEN_DELIMITER_FLAG),
        (lbr, OPEN_DELIMITER_FLAG),
        (lcurly, OPEN_DELIMITER_FLAG),
        (rpar, CLOSE_DELIMITER_FLAG),
        (rbr, CLOSE_DELIMITER_FLAG),
        (rcurly, CLOSE_DELIMITER_FLAG),
    ] {
        b.set_symbol_flags(s, f);
    }
    for s in [
        fstart_double,
        fstart_single,
        fstart_triple_double,
        fstart_triple_single,
        fopen,
    ] {
        b.set_symbol_flags(s, OPEN_DELIMITER_FLAG);
    }
    for s in [
        fend_double,
        fend_single,
        fend_triple_double,
        fend_triple_single,
        fspec_close,
    ] {
        b.set_symbol_flags(s, CLOSE_DELIMITER_FLAG);
    }

    let comma = punct(&mut b, ",");
    let colon = punct(&mut b, ":");
    let semi = punct(&mut b, ";");
    let dot = punct(&mut b, ".");
    let assign = punct(&mut b, "=");
    let walrus = punct(&mut b, ":=");
    let plus = punct(&mut b, "+");
    let minus = punct(&mut b, "-");
    let star = punct(&mut b, "*");
    let slash = punct(&mut b, "/");
    let percent = punct(&mut b, "%");
    let floor_div = punct(&mut b, "//");
    let power = punct(&mut b, "**");
    let bit_or = punct(&mut b, "|");
    let bit_xor = punct(&mut b, "^");
    let bit_and = punct(&mut b, "&");
    let bit_not = punct(&mut b, "~");
    let shift_left = punct(&mut b, "<<");
    let shift_right = punct(&mut b, ">>");
    let ellipsis = punct(&mut b, "...");
    let eq = punct(&mut b, "==");
    let ne = b.terminal(
        "!=",
        Regex::choice([Regex::literal("!="), Regex::literal("<>")]),
        false,
    );
    let lt = punct(&mut b, "<");
    let le = punct(&mut b, "<=");
    let gt = punct(&mut b, ">");
    let ge = punct(&mut b, ">=");
    let plus_eq = punct(&mut b, "+=");
    let minus_eq = punct(&mut b, "-=");
    let star_eq = punct(&mut b, "*=");
    let slash_eq = punct(&mut b, "/=");
    let floor_div_eq = punct(&mut b, "//=");
    let percent_eq = punct(&mut b, "%=");
    let power_eq = punct(&mut b, "**=");
    let at_eq = punct(&mut b, "@=");
    let and_eq = punct(&mut b, "&=");
    let or_eq = punct(&mut b, "|=");
    let xor_eq = punct(&mut b, "^=");
    let shl_eq = punct(&mut b, "<<=");
    let shr_eq = punct(&mut b, ">>=");
    let arrow = punct(&mut b, "->");
    let at = punct(&mut b, "@");
    let backtick = punct(&mut b, "`");

    // Configure lexer modes: fexpr_mode and fgroup_mode inherit DEFAULT tokens,
    // except fexpr_mode uses fspec_colon for `:` at depth 0 (outside (), [], {}).
    b.copy_lexer_mode(LexerMode::DEFAULT, fexpr_mode);
    b.copy_lexer_mode(LexerMode::DEFAULT, fgroup_mode);
    b.set_token_modes(colon, &[LexerMode::DEFAULT, fgroup_mode]);
    b.set_token_modes(fspec_colon, &[fexpr_mode]);
    b.set_token_modes(fconversion, &[fexpr_mode]);
    for tok in [
        fstart_double,
        fstart_single,
        fstart_triple_double,
        fstart_triple_single,
    ] {
        b.set_token_modes(tok, &[LexerMode::DEFAULT, fexpr_mode, fgroup_mode]);
    }
    b.set_token_modes(fend_double, &[ftext_mode]);
    b.set_token_modes(fend_single, &[fsingle_mode]);
    b.set_token_modes(fend_triple_double, &[ftriple_double_mode]);
    b.set_token_modes(fend_triple_single, &[ftriple_single_mode]);
    b.set_token_modes(ftext_double, &[ftext_mode]);
    b.set_token_modes(ftext_single, &[fsingle_mode]);
    b.set_token_modes(ftext_triple_double, &[ftriple_double_mode]);
    b.set_token_modes(ftext_triple_single, &[ftriple_single_mode]);
    b.set_token_modes(fquote_double, &[ftriple_double_mode]);
    b.set_token_modes(fquote_single, &[ftriple_single_mode]);
    b.set_token_modes(
        fbrace_escape,
        &[
            ftext_mode,
            fsingle_mode,
            ftriple_double_mode,
            ftriple_single_mode,
        ],
    );
    b.set_token_modes(
        fbackslash,
        &[
            ftext_mode,
            fsingle_mode,
            ftriple_double_mode,
            ftriple_single_mode,
        ],
    );
    b.set_token_modes(
        fopen,
        &[
            ftext_mode,
            fsingle_mode,
            ftriple_double_mode,
            ftriple_single_mode,
            fspec_mode,
        ],
    );
    b.set_token_modes(fspec_text, &[fspec_mode]);
    b.set_token_modes(fspec_close, &[fspec_mode]);

    for mode in [LexerMode::DEFAULT, fexpr_mode, fgroup_mode] {
        for (start, text_mode) in [
            (fstart_double, ftext_mode),
            (fstart_single, fsingle_mode),
            (fstart_triple_double, ftriple_double_mode),
            (fstart_triple_single, ftriple_single_mode),
        ] {
            b.mode_action(
                mode,
                start,
                ModeAction {
                    operation: MODE_PUSH,
                    target: text_mode.id(),
                },
            );
        }
    }
    for (text_mode, end) in [
        (ftext_mode, fend_double),
        (fsingle_mode, fend_single),
        (ftriple_double_mode, fend_triple_double),
        (ftriple_single_mode, fend_triple_single),
    ] {
        b.mode_action(
            text_mode,
            end,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
        b.mode_action(
            text_mode,
            fopen,
            ModeAction {
                operation: MODE_PUSH,
                target: fexpr_mode.id(),
            },
        );
    }
    b.mode_action(
        fspec_mode,
        fopen,
        ModeAction {
            operation: MODE_PUSH,
            target: fexpr_mode.id(),
        },
    );
    b.mode_action(
        fspec_mode,
        fspec_close,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );
    b.mode_action(
        fexpr_mode,
        fspec_colon,
        ModeAction {
            operation: MODE_SWITCH,
            target: fspec_mode.id(),
        },
    );
    b.mode_action(
        fexpr_mode,
        rcurly,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );
    for opener in [lpar, lbr, lcurly] {
        b.mode_action(
            fexpr_mode,
            opener,
            ModeAction {
                operation: MODE_PUSH,
                target: fgroup_mode.id(),
            },
        );
        b.mode_action(
            fgroup_mode,
            opener,
            ModeAction {
                operation: MODE_OPEN,
                target: 0,
            },
        );
    }
    for closer in [rpar, rbr, rcurly] {
        b.mode_action(
            fgroup_mode,
            closer,
            ModeAction {
                operation: MODE_CLOSE,
                target: 0,
            },
        );
    }

    let document = b.nonterminal("document", true);
    let stmts = b.nonterminal("statements", false);
    let stmt = b.nonterminal("statement", false);
    let small_stmts = b.nonterminal("small_statements", false);
    let suite = b.nonterminal("suite", false);
    let strict_suite = b.nonterminal("strict_suite", false);
    let simple = b.nonterminal("simple_statement", false);
    let name = b.nonterminal("name", false);
    let non_soft_name = b.nonterminal("non_soft_name", false);

    let expr = b.nonterminal("expression", true);
    let named_expr = b.nonterminal("named_expression", true);
    let star_expr = b.nonterminal("starred_expression", true);
    let star_exprs = b.nonterminal("starred_expressions", false);
    let star_expr_tail = b.nonterminal("starred_expressions_tail", false);
    let expr_or_star = b.nonterminal("expression_or_star", false);
    let yield_expr = b.nonterminal("yield_expression", true);
    let disj = b.nonterminal("or_expression", true);
    let conj = b.nonterminal("and_expression", true);
    let bit_or_expr = b.nonterminal("bitwise_or", true);
    let bit_xor_expr = b.nonterminal("bitwise_xor", true);
    let bit_and_expr = b.nonterminal("bitwise_and", true);
    let shift_expr = b.nonterminal("shift", true);
    let negation = b.nonterminal("not_expression", true);
    let compare = b.nonterminal("comparison", true);
    let sum = b.nonterminal("sum", true);
    let product = b.nonterminal("product", true);
    let unary = b.nonterminal("unary", true);
    let lambda_expression = b.nonterminal("lambda_expression", true);
    let lambda_nocond = b.nonterminal("lambda_nocond", false);
    let lambda_params = b.nonterminal("lambda_parameters", false);
    let lambda_param_item = b.nonterminal("lambda_parameter_item", false);
    let atom = b.nonterminal("atom", false);
    let non_soft_atom = b.nonterminal("non_soft_atom", false);
    let formatted_string = b.nonterminal("formatted_string", true);
    let formatted_parts = b.nonterminal("formatted_string_parts", false);
    let formatted_part = b.nonterminal("formatted_string_part", true);
    let formatted_field = b.nonterminal("formatted_field", true);
    let formatted_field_expr = b.nonterminal("formatted_field_expression", false);
    let formatted_field_tail = b.nonterminal("formatted_field_tail", false);
    let format_spec_parts = b.nonterminal("format_spec_parts", false);
    let format_spec_part = b.nonterminal("format_spec_part", false);
    let postfix = b.nonterminal("postfix", true);
    let target = b.nonterminal("target", false);
    let target_list = b.nonterminal("target_list", false);
    let target_list_tail = b.nonterminal("target_list_tail", false);
    let target_elem = b.nonterminal("target_element", false);
    let dotted_name = b.nonterminal("dotted_name", false);
    let name_list = b.nonterminal("name_list", false);

    let type_params = b.nonterminal("type_parameters", true);
    let opt_type_params = b.nonterminal("optional_type_parameters", false);
    let type_param_list = b.nonterminal("type_parameter_list", false);
    let type_param = b.nonterminal("type_parameter", true);

    let params = b.nonterminal("parameters", true);
    let keyword_only_suffix = b.nonterminal("keyword_only_parameter_suffix", false);
    let posonly_param = b.nonterminal("positional_only_parameter", false);
    let variadic_param = b.nonterminal("variadic_parameter", false);
    let positional_suffix = b.nonterminal("positional_parameter_suffix", false);
    let variadic_suffix = b.nonterminal("variadic_parameter_suffix", false);
    let post_slash_suffix = b.nonterminal("post_slash_parameter_suffix", false);
    let param = b.nonterminal("parameter", true);
    let param_tuple = b.nonterminal("parameter_tuple", false);
    let param_tuple_items = b.nonterminal("parameter_tuple_items", false);

    let args = b.nonterminal("arguments", true);
    let arg = b.nonterminal("argument", true);
    let items = b.nonterminal("items", false);
    let list_item = b.nonterminal("list_item", false);
    let tuple_items = b.nonterminal("tuple_items", false);
    let tuple_suffix = b.nonterminal("tuple_suffix", false);
    let subscript_items = b.nonterminal("subscript_items", false);
    let subscript_item = b.nonterminal("subscript_item", false);
    let slice_expr = b.nonterminal("slice_expression", true);
    let opt_expr = b.nonterminal("optional_expression", false);

    let comprehension = b.nonterminal("comprehension_clause", true);
    let comprehension_tail = b.nonterminal("comprehension_tail", false);
    let comp_iter = b.nonterminal("comprehension_iterable", false);
    let generator = b.nonterminal("generator_expression", true);
    let adjacent_text_strings = b.nonterminal("adjacent_text_strings", true);
    let adjacent_bytes_strings = b.nonterminal("adjacent_bytes_strings", true);
    let elifs = b.nonterminal("elif_clauses", false);
    let opt_else = b.nonterminal("else_clause", false);

    let match_stmt = b.nonterminal("match_statement", true);
    let match_subject = b.nonterminal("match_subject", false);
    let match_cases = b.nonterminal("match_cases", false);
    let match_case = b.nonterminal("case_clause", true);
    let match_guard = b.nonterminal("case_guard", false);
    let pattern = b.nonterminal("pattern", true);
    let patterns = b.nonterminal("patterns", false);
    let patterns_tail = b.nonterminal("patterns_tail", false);
    let or_pattern = b.nonterminal("or_pattern", false);
    let closed_pattern = b.nonterminal("closed_pattern", false);
    let literal_pattern = b.nonterminal("literal_pattern", false);
    let signed_number = b.nonterminal("signed_number", false);
    let pattern_args = b.nonterminal("pattern_arguments", false);
    let pattern_arg = b.nonterminal("pattern_argument", false);
    let pattern_mapping = b.nonterminal("pattern_mapping", false);
    let pattern_mapping_item = b.nonterminal("pattern_mapping_item", false);
    let pattern_key = b.nonterminal("pattern_key", false);

    // Names: soft keywords are valid identifiers everywhere.
    // `expr_name` excludes `print` only at the very start of a simple statement
    // so `print not True` vs `print not in x` stays deterministic LR(1).
    let expr_name = b.nonterminal("expr_name", false);
    b.production(non_soft_name, [id]);
    b.production(expr_name, [id]);
    for tok in [kmatch, kcase, ktype, kexec] {
        b.production(expr_name, [tok]);
    }
    b.production(name, [expr_name]);
    b.production(name, [kprint]);

    b.production(document, [stmts]);
    b.production(stmts, []);
    b.production(stmts, [stmts, stmt]);
    b.production(stmt, [small_stmts, newline]);
    b.production(stmt, [small_stmts, semi, newline]);
    b.production(stmt, [newline]);
    b.production(small_stmts, [simple]);
    b.production(small_stmts, [small_stmts, semi, simple]);

    // PEP 695 type parameters: [T, *Ts, **P, U: Bound]
    b.production(opt_type_params, []);
    b.production(opt_type_params, [type_params]);
    b.production(type_params, [lbr, type_param_list, rbr]);
    b.production(type_params, [lbr, type_param_list, comma, rbr]);
    b.production(type_param_list, [type_param]);
    b.production(type_param_list, [type_param_list, comma, type_param]);
    b.production(type_param, [name]);
    b.production(type_param, [name, colon, expr]);
    b.production(type_param, [star, name]);
    b.production(type_param, [power, name]);

    let func_tail = b.nonterminal("function_tail", false);
    b.production(
        func_tail,
        [opt_type_params, lpar, params, rpar, colon, suite],
    );
    b.production(func_tail, [opt_type_params, lpar, rpar, colon, suite]);
    b.production(
        func_tail,
        [
            opt_type_params,
            lpar,
            params,
            rpar,
            arrow,
            expr,
            colon,
            suite,
        ],
    );
    b.production(
        func_tail,
        [opt_type_params, lpar, rpar, arrow, expr, colon, suite],
    );

    let decorator = b.nonterminal("decorator", true);
    let decorators = b.nonterminal("decorators", false);
    b.production(decorator, [at, named_expr, newline]);
    b.production(decorators, [decorator]);
    b.production(decorators, [decorators, decorator]);

    let function = b.nonterminal("function_definition", true);
    b.production(function, [kdef, name, func_tail]);
    b.production(function, [kasync, kdef, name, func_tail]);
    b.production(function, [decorators, kdef, name, func_tail]);
    b.production(function, [decorators, kasync, kdef, name, func_tail]);
    b.production(stmt, [function]);

    let class = b.nonterminal("class_definition", true);
    b.production(class, [kclass, name, opt_type_params, colon, suite]);
    b.production(
        class,
        [
            kclass,
            name,
            opt_type_params,
            lpar,
            args,
            rpar,
            colon,
            suite,
        ],
    );
    b.production(
        class,
        [kclass, name, opt_type_params, lpar, rpar, colon, suite],
    );
    b.production(
        class,
        [decorators, kclass, name, opt_type_params, colon, suite],
    );
    b.production(
        class,
        [
            decorators,
            kclass,
            name,
            opt_type_params,
            lpar,
            args,
            rpar,
            colon,
            suite,
        ],
    );
    b.production(
        class,
        [
            decorators,
            kclass,
            name,
            opt_type_params,
            lpar,
            rpar,
            colon,
            suite,
        ],
    );
    b.production(stmt, [class]);

    let ifnode = b.nonterminal("if_statement", true);
    b.production(
        ifnode,
        [kif, named_expr, colon, strict_suite, elifs, opt_else],
    );
    b.production(elifs, []);
    b.production(elifs, [elifs, kelif, named_expr, colon, strict_suite]);
    b.production(opt_else, []);
    b.production(opt_else, [kelse, colon, strict_suite]);
    b.production(stmt, [ifnode]);

    let whilenode = b.nonterminal("while_statement", true);
    b.production(whilenode, [kwhile, named_expr, colon, suite, opt_else]);
    b.production(stmt, [whilenode]);

    // Target list for `for` and `del`: supports nested tuple/list unpacking, starred, trailing comma.
    b.production(target_elem, [target]);
    b.production(target_elem, [star, target]);
    b.production(target_elem, [lpar, target_list, rpar]);
    b.production(target_elem, [lbr, target_list, rbr]);
    b.production(target_list, [target_elem, target_list_tail]);
    b.production(target_list_tail, []);
    b.production(target_list_tail, [comma]);
    b.production(target_list_tail, [comma, target_elem, target_list_tail]);

    let fornode = b.nonterminal("for_statement", true);
    b.production(
        fornode,
        [kfor, target_list, kin, star_exprs, colon, suite, opt_else],
    );
    b.production(
        fornode,
        [
            kasync,
            kfor,
            target_list,
            kin,
            star_exprs,
            colon,
            suite,
            opt_else,
        ],
    );
    b.production(stmt, [fornode]);

    let withnode = b.nonterminal("with_statement", true);
    let with_item = b.nonterminal("with_item", false);
    let with_items = b.nonterminal("with_items", false);
    let paren_with_items = b.nonterminal("paren_with_items", false);
    b.production(with_item, [named_expr]);
    b.production(with_item, [named_expr, kas, target_elem]);
    b.production(with_items, [with_item]);
    b.production(with_items, [with_items, comma, with_item]);
    b.production(paren_with_items, [named_expr, kas, target_elem]);
    b.production(paren_with_items, [named_expr, kas, target_elem, comma]);
    b.production(
        paren_with_items,
        [named_expr, kas, target_elem, comma, with_items],
    );
    b.production(
        paren_with_items,
        [named_expr, kas, target_elem, comma, with_items, comma],
    );
    b.production(paren_with_items, [expr_or_star, comma, paren_with_items]);
    b.production(withnode, [kwith, with_items, colon, suite]);
    b.production(withnode, [kwith, with_items, comma, colon, suite]);
    b.production(
        withnode,
        [kwith, lpar, paren_with_items, rpar, colon, suite],
    );
    b.production(withnode, [kasync, kwith, with_items, colon, suite]);
    b.production(withnode, [kasync, kwith, with_items, comma, colon, suite]);
    b.production(
        withnode,
        [kasync, kwith, lpar, paren_with_items, rpar, colon, suite],
    );
    b.production(stmt, [withnode]);

    let trynode = b.nonterminal("try_statement", true);
    let excepts = b.nonterminal("except_clauses", false);
    let except_clause = b.nonterminal("except_clause", true);
    let finally_clause = b.nonterminal("finally_clause", true);
    b.production(except_clause, [kexcept, expr, colon, suite]);
    b.production(except_clause, [kexcept, expr, kas, name, colon, suite]);
    b.production(except_clause, [kexcept, expr, comma, name, colon, suite]);
    b.production(except_clause, [kexcept, star, expr, colon, suite]);
    b.production(
        except_clause,
        [kexcept, star, expr, kas, name, colon, suite],
    );
    b.production(excepts, [except_clause]);
    b.production(excepts, [excepts, except_clause]);
    let bare_except = b.nonterminal("bare_except", true);
    b.production(bare_except, [kexcept, colon, suite]);
    b.production(finally_clause, [kfinally, colon, suite]);
    b.production(trynode, [ktry, colon, suite, excepts, opt_else]);
    b.production(
        trynode,
        [ktry, colon, suite, excepts, bare_except, opt_else],
    );
    b.production(trynode, [ktry, colon, suite, bare_except, opt_else]);
    b.production(
        trynode,
        [ktry, colon, suite, excepts, opt_else, finally_clause],
    );
    b.production(
        trynode,
        [ktry, colon, suite, bare_except, opt_else, finally_clause],
    );
    b.production(
        trynode,
        [
            ktry,
            colon,
            suite,
            excepts,
            bare_except,
            opt_else,
            finally_clause,
        ],
    );
    b.production(trynode, [ktry, colon, suite, finally_clause]);
    b.production(stmt, [trynode]);

    // PEP 634 match / case statements (soft keywords).
    // Subjects starting with `(` (e.g. `match (0, 1, 2):`) share the `call_postfix`
    // prefix so `match(x)` vs `match (0, 1, 2):` stays deterministic LR(1).
    let call_postfix = b.nonterminal("call_postfix", false);
    let soft_stmt_atom = b.nonterminal("soft_stmt_atom", false);
    let soft_stmt_postfix = b.nonterminal("soft_stmt_postfix", false);
    let soft_stmt_prod = b.nonterminal("soft_stmt_prod", false);
    let soft_stmt_sum = b.nonterminal("soft_stmt_sum", false);
    let soft_stmt_cmp = b.nonterminal("soft_stmt_cmp", false);
    let soft_stmt_conj = b.nonterminal("soft_stmt_conj", false);
    let soft_stmt_expr = b.nonterminal("soft_stmt_expr", false);
    b.production(soft_stmt_atom, [name]);
    b.production(soft_stmt_atom, [number]);
    b.production(soft_stmt_atom, [string]);
    b.production(soft_stmt_atom, [bytes_string]);
    b.production(soft_stmt_atom, [adjacent_text_strings]);
    b.production(soft_stmt_atom, [adjacent_bytes_strings]);
    b.production(soft_stmt_atom, [formatted_string]);
    b.production(soft_stmt_atom, [ktrue]);
    b.production(soft_stmt_atom, [kfalse]);
    b.production(soft_stmt_atom, [knone]);
    b.production(soft_stmt_atom, [ellipsis]);
    b.production(soft_stmt_postfix, [soft_stmt_atom]);
    b.production(soft_stmt_postfix, [soft_stmt_postfix, lpar, args, rpar]);
    b.production(
        soft_stmt_postfix,
        [soft_stmt_postfix, lpar, generator, rpar],
    );
    b.production(soft_stmt_postfix, [soft_stmt_postfix, lpar, rpar]);
    b.production(soft_stmt_postfix, [soft_stmt_postfix, dot, name]);
    b.production(
        soft_stmt_postfix,
        [soft_stmt_postfix, lbr, subscript_items, rbr],
    );
    let soft_stmt_unary = b.nonterminal("soft_stmt_unary", false);
    b.production(soft_stmt_unary, [soft_stmt_postfix]);
    b.production(soft_stmt_unary, [soft_stmt_postfix, power, unary]);
    b.production(soft_stmt_prod, [soft_stmt_unary]);
    for op in [star, slash, percent, floor_div] {
        b.production(soft_stmt_prod, [soft_stmt_prod, op, unary]);
    }
    b.production(soft_stmt_sum, [soft_stmt_prod]);
    b.production(soft_stmt_sum, [soft_stmt_sum, plus, product]);
    b.production(soft_stmt_sum, [soft_stmt_sum, minus, product]);
    b.production(soft_stmt_cmp, [soft_stmt_sum]);
    for op in [eq, ne, lt, le, gt, ge, kin, kis] {
        b.production(soft_stmt_cmp, [soft_stmt_cmp, op, bit_or_expr]);
    }
    b.production(soft_stmt_conj, [soft_stmt_cmp]);
    b.production(soft_stmt_conj, [soft_stmt_conj, kand, negation]);
    b.production(soft_stmt_expr, [soft_stmt_conj]);
    b.production(soft_stmt_expr, [soft_stmt_expr, kor, conj]);
    b.production(match_subject, [soft_stmt_expr, star_expr_tail]);
    b.production(match_subject, [name, walrus, named_expr, star_expr_tail]);
    b.production(
        match_stmt,
        [kmatch, match_subject, colon, newline, ind, match_cases, ded],
    );
    b.production(
        match_stmt,
        [call_postfix, colon, newline, ind, match_cases, ded],
    );
    b.production(match_cases, [match_case]);
    b.production(match_cases, [match_cases, match_case]);
    b.production(match_case, [kcase, patterns, match_guard, colon, suite]);
    b.production(match_guard, []);
    b.production(match_guard, [kif, named_expr]);
    b.production(patterns, [pattern, patterns_tail]);
    b.production(patterns_tail, []);
    b.production(patterns_tail, [comma]);
    b.production(patterns_tail, [comma, pattern, patterns_tail]);
    b.production(pattern, [or_pattern]);
    b.production(pattern, [or_pattern, kas, name]);
    b.production(pattern, [star, name]);
    b.production(or_pattern, [closed_pattern]);
    b.production(or_pattern, [or_pattern, bit_or, closed_pattern]);
    b.production(closed_pattern, [literal_pattern]);
    b.production(closed_pattern, [dotted_name]);
    b.production(closed_pattern, [lpar, rpar]);
    b.production(closed_pattern, [lpar, patterns, rpar]);
    b.production(closed_pattern, [lbr, rbr]);
    b.production(closed_pattern, [lbr, patterns, rbr]);
    b.production(closed_pattern, [lcurly, rcurly]);
    b.production(closed_pattern, [lcurly, pattern_mapping, rcurly]);
    b.production(closed_pattern, [lcurly, pattern_mapping, comma, rcurly]);
    b.production(closed_pattern, [dotted_name, lpar, rpar]);
    b.production(closed_pattern, [dotted_name, lpar, pattern_args, rpar]);
    b.production(
        closed_pattern,
        [dotted_name, lpar, pattern_args, comma, rpar],
    );
    b.production(pattern_args, [pattern_arg]);
    b.production(pattern_args, [pattern_args, comma, pattern_arg]);
    b.production(pattern_arg, [pattern]);
    b.production(pattern_arg, [name, assign, pattern]);
    b.production(pattern_mapping, [pattern_mapping_item]);
    b.production(
        pattern_mapping,
        [pattern_mapping, comma, pattern_mapping_item],
    );
    b.production(pattern_mapping_item, [pattern_key, colon, pattern]);
    b.production(pattern_mapping_item, [power, name]);
    b.production(pattern_key, [literal_pattern]);
    b.production(pattern_key, [dotted_name]);
    b.production(signed_number, [number]);
    b.production(signed_number, [minus, number]);
    b.production(literal_pattern, [signed_number]);
    b.production(literal_pattern, [signed_number, plus, number]);
    b.production(literal_pattern, [signed_number, minus, number]);
    b.production(literal_pattern, [string]);
    b.production(literal_pattern, [bytes_string]);
    b.production(literal_pattern, [adjacent_text_strings]);
    b.production(literal_pattern, [adjacent_bytes_strings]);
    b.production(literal_pattern, [ktrue]);
    b.production(literal_pattern, [kfalse]);
    b.production(literal_pattern, [knone]);
    b.production(stmt, [match_stmt]);

    // Suites: indented block, single-line small_stmts, or empty block (tree-sitter recovery).
    b.production(strict_suite, [newline, ind, stmts, ded]);
    b.production(strict_suite, [small_stmts, newline]);
    b.production(strict_suite, [small_stmts, semi, newline]);
    b.production(suite, [strict_suite]);
    b.production(suite, [newline]);

    // Simple statements.
    b.production(simple, [kreturn]);
    b.production(simple, [kreturn, star_exprs]);
    b.production(simple, [yield_expr]);
    b.production(simple, [kpass]);
    b.production(simple, [kbreak]);
    b.production(simple, [kcontinue]);
    b.production(simple, [kraise]);
    b.production(simple, [kraise, expr]);
    b.production(simple, [kraise, expr, kfrom, expr]);
    b.production(simple, [kassert, expr]);
    b.production(simple, [kassert, expr, comma, expr]);
    b.production(name_list, [name]);
    b.production(name_list, [name_list, comma, name]);
    b.production(simple, [kglobal, name_list]);
    b.production(simple, [knonlocal, name_list]);
    let deletion = b.nonterminal("delete_statement", true);
    b.production(deletion, [kdel, target_list]);
    b.production(simple, [deletion]);

    // PEP 695 type alias statement: `type Point[T] = ...`
    let type_alias = b.nonterminal("type_alias_statement", true);
    b.production(type_alias, [ktype, name, opt_type_params, assign, expr]);
    b.production(simple, [type_alias]);

    // Python 2 print & exec statements (soft keywords).
    // At statement start, `kprint` is factored so `print(...)`, `print = 1`,
    // `print >> a, b`, `print not True`, and `print not in x` are all deterministic LR(1).
    let assign_rhs = b.nonterminal("assignment_rhs", false);
    let print_stmt = b.nonterminal("print_statement", true);
    let print_tail = b.nonterminal("print_tail", false);
    let print_postfix = b.nonterminal("print_postfix", false);
    b.production(print_tail, []);
    b.production(print_tail, [comma]);
    b.production(print_tail, [comma, expr_or_star, print_tail]);
    b.production(print_tail, [comma, kasync, print_tail]);
    b.production(print_tail, [comma, kawait, print_tail]);
    b.production(print_postfix, [kprint, lpar, args, rpar]);
    b.production(print_postfix, [kprint, lpar, generator, rpar]);
    b.production(print_postfix, [kprint, lpar, rpar]);
    b.production(print_postfix, [kprint, dot, name]);
    b.production(print_postfix, [kprint, lbr, subscript_items, rbr]);
    b.production(print_postfix, [print_postfix, lpar, args, rpar]);
    b.production(print_postfix, [print_postfix, lpar, generator, rpar]);
    b.production(print_postfix, [print_postfix, lpar, rpar]);
    b.production(print_postfix, [print_postfix, dot, name]);
    b.production(print_postfix, [print_postfix, lbr, subscript_items, rbr]);
    b.production(print_stmt, [kprint, soft_stmt_expr, print_tail]);
    b.production(print_stmt, [kprint, knot, negation, print_tail]);
    b.production(print_stmt, [kprint, knot, kin, bit_or_expr, print_tail]);
    b.production(print_stmt, [kprint, shift_right, expr, print_tail]);
    b.production(print_stmt, [kprint, kasync, print_tail]);
    b.production(print_stmt, [kprint, kawait, print_tail]);
    b.production(print_stmt, [kprint, assign, assign_rhs]);
    b.production(print_stmt, [kprint, colon, expr]);
    b.production(print_stmt, [kprint, colon, expr, assign, assign_rhs]);
    b.production(print_stmt, [print_postfix]);
    b.production(print_stmt, [print_postfix, assign, assign_rhs]);
    b.production(simple, [print_stmt]);

    let exec_stmt = b.nonterminal("exec_statement", true);
    b.production(exec_stmt, [kexec, soft_stmt_expr]);
    b.production(exec_stmt, [kexec, soft_stmt_expr, comma, expr]);
    b.production(simple, [exec_stmt]);

    // Yield expression (usable standalone, on RHS of `=`, inside parens/f-strings).
    b.production(yield_expr, [kyield]);
    b.production(yield_expr, [kyield, star_exprs]);
    b.production(yield_expr, [kyield, kfrom, expr]);

    let np_atom = b.nonterminal("stmt_atom", false);
    let np_postfix = b.nonterminal("stmt_postfix", false);
    let np_unary = b.nonterminal("stmt_unary", false);
    let np_product = b.nonterminal("stmt_product", false);
    let np_sum = b.nonterminal("stmt_sum", false);
    let np_shift = b.nonterminal("stmt_shift", false);
    let np_bit_and = b.nonterminal("stmt_bit_and", false);
    let np_bit_xor = b.nonterminal("stmt_bit_xor", false);
    let np_bit_or = b.nonterminal("stmt_bit_or", false);
    let np_compare = b.nonterminal("stmt_compare", false);
    let np_negation = b.nonterminal("stmt_negation", false);
    let np_conj = b.nonterminal("stmt_conj", false);
    let np_disj = b.nonterminal("stmt_disj", false);
    let np_expr = b.nonterminal("stmt_expr", false);
    let np_named_expr = b.nonterminal("stmt_named_expr", false);
    let np_star_exprs = b.nonterminal("stmt_star_exprs", false);
    b.production(np_atom, [expr_name]);
    b.production(np_atom, [non_soft_atom]);
    b.production(np_postfix, [np_atom]);
    b.production(call_postfix, [np_postfix, lpar, args, rpar]);
    b.production(call_postfix, [np_postfix, lpar, generator, rpar]);
    b.production(call_postfix, [np_postfix, lpar, rpar]);
    b.production(np_postfix, [call_postfix]);
    b.production(np_postfix, [np_postfix, dot, name]);
    b.production(np_postfix, [np_postfix, lbr, subscript_items, rbr]);
    b.production(np_unary, [np_postfix, power, unary]);
    b.production(np_unary, [minus, unary]);
    b.production(np_unary, [plus, unary]);
    b.production(np_unary, [bit_not, unary]);
    b.production(np_unary, [kawait, unary]);
    b.production(np_unary, [np_postfix]);
    b.production(np_product, [np_unary]);
    for op in [star, slash, percent, at, floor_div] {
        b.production(np_product, [np_product, op, unary]);
    }
    b.production(np_sum, [np_product]);
    b.production(np_sum, [np_sum, plus, product]);
    b.production(np_sum, [np_sum, minus, product]);
    b.production(np_shift, [np_sum]);
    b.production(np_shift, [np_shift, shift_left, sum]);
    b.production(np_shift, [np_shift, shift_right, sum]);
    b.production(np_bit_and, [np_shift]);
    b.production(np_bit_and, [np_bit_and, bit_and, shift_expr]);
    b.production(np_bit_xor, [np_bit_and]);
    b.production(np_bit_xor, [np_bit_xor, bit_xor, bit_and_expr]);
    b.production(np_bit_or, [np_bit_xor]);
    b.production(np_bit_or, [np_bit_or, bit_or, bit_xor_expr]);
    b.production(np_compare, [np_bit_or]);
    for op in [eq, ne, lt, le, gt, ge, kin, kis] {
        b.production(np_compare, [np_compare, op, bit_or_expr]);
    }
    b.production(np_compare, [np_compare, kis, knot, bit_or_expr]);
    b.production(np_compare, [np_compare, knot, kin, bit_or_expr]);
    b.production(np_negation, [knot, negation]);
    b.production(np_negation, [np_compare]);
    b.production(np_conj, [np_negation]);
    b.production(np_conj, [np_conj, kand, negation]);
    b.production(np_disj, [np_conj]);
    b.production(np_disj, [np_disj, kor, conj]);
    b.production(np_expr, [np_disj]);
    b.production(np_expr, [lambda_expression]);
    b.production(np_expr, [np_disj, kif, disj, kelse, expr]);
    b.production(np_named_expr, [np_expr]);
    b.production(np_named_expr, [expr_name, walrus, named_expr]);
    b.production(np_star_exprs, [np_named_expr, star_expr_tail]);
    b.production(np_star_exprs, [star_expr, star_expr_tail]);

    // Assignments: arbitrary-length chains, tuple/starred unpacking, annotated targets, augmented ops.
    let assignment = b.nonterminal("assignment", true);
    let annotated_target = b.nonterminal("annotated_target", false);
    b.production(assign_rhs, [star_exprs]);
    b.production(assign_rhs, [yield_expr]);
    b.production(assign_rhs, [star_exprs, assign, assign_rhs]);
    b.production(assignment, [np_star_exprs, assign, assign_rhs]);
    b.production(assignment, [annotated_target, colon, expr]);
    b.production(
        assignment,
        [annotated_target, colon, expr, assign, assign_rhs],
    );
    // Python 3.5/3.6 compatibility: `async = 4`, `await = 5`
    b.production(assignment, [kasync, assign, assign_rhs]);
    b.production(assignment, [kawait, assign, assign_rhs]);
    b.production(simple, [assignment]);

    for (op, op_name) in [
        (plus_eq, "add"),
        (minus_eq, "sub"),
        (star_eq, "mul"),
        (slash_eq, "div"),
        (floor_div_eq, "floor_div_assign"),
        (percent_eq, "mod_assign"),
        (power_eq, "pow_assign"),
        (at_eq, "matmul_assign"),
        (and_eq, "and_assign"),
        (or_eq, "or_assign"),
        (xor_eq, "xor_assign"),
        (shl_eq, "shl_assign"),
        (shr_eq, "shr_assign"),
    ] {
        let n = b.nonterminal(op_name, true);
        b.production(n, [annotated_target, op, star_exprs]);
        b.production(n, [annotated_target, op, yield_expr]);
        b.production(simple, [n]);
    }

    let import_alias = b.nonterminal("import_alias", false);
    let import_names = b.nonterminal("import_names", false);
    b.production(import_alias, [dotted_name]);
    b.production(import_alias, [dotted_name, kas, name]);
    b.production(import_names, [import_alias]);
    b.production(import_names, [import_names, comma, import_alias]);
    b.production(simple, [kimport, import_names]);
    let relative_prefix = b.nonterminal("relative_import_prefix", false);
    let import_module = b.nonterminal("import_module", false);
    b.production(relative_prefix, [dot]);
    b.production(relative_prefix, [ellipsis]);
    b.production(relative_prefix, [relative_prefix, dot]);
    b.production(relative_prefix, [relative_prefix, ellipsis]);
    b.production(import_module, [dotted_name]);
    b.production(import_module, [relative_prefix]);
    b.production(import_module, [relative_prefix, dotted_name]);
    b.production(simple, [kfrom, import_module, kimport, import_names]);
    b.production(
        simple,
        [kfrom, import_module, kimport, lpar, import_names, rpar],
    );
    b.production(
        simple,
        [
            kfrom,
            import_module,
            kimport,
            lpar,
            import_names,
            comma,
            rpar,
        ],
    );
    b.production(simple, [kfrom, import_module, kimport, star]);
    b.production(simple, [np_star_exprs]);

    let target_base = b.nonterminal("target_base", false);
    b.production(target_base, [name]);
    b.production(target_base, [lpar, kawait, unary, rpar]);
    b.production(target_base, [target_base, dot, name]);
    b.production(target_base, [target_base, lbr, subscript_items, rbr]);
    b.production(target_base, [target_base, lpar, args, rpar]);
    b.production(target_base, [target_base, lpar, generator, rpar]);
    b.production(target_base, [target_base, lpar, rpar]);
    b.production(target, [name]);
    b.production(target, [target_base, dot, name]);
    b.production(target, [target_base, lbr, subscript_items, rbr]);
    b.production(annotated_target, [expr_name]);
    b.production(dotted_name, [name]);
    b.production(dotted_name, [dotted_name, dot, name]);
    b.production(annotated_target, [np_postfix, dot, name]);
    b.production(annotated_target, [np_postfix, lbr, subscript_items, rbr]);

    // Function parameters (strict PEP 570 / keyword-only / Python 2 tuple params).
    b.production(params, [posonly_param, positional_suffix]);
    b.production(params, [variadic_param, variadic_suffix]);
    b.production(params, [star, comma, param, keyword_only_suffix]);
    b.production(keyword_only_suffix, []);
    b.production(keyword_only_suffix, [comma]);
    b.production(keyword_only_suffix, [comma, param, keyword_only_suffix]);
    b.production(keyword_only_suffix, [comma, power, name]);
    b.production(keyword_only_suffix, [comma, power, name, colon, expr]);
    b.production(keyword_only_suffix, [comma, power, name, comma]);
    b.production(
        keyword_only_suffix,
        [comma, power, name, colon, expr, comma],
    );
    b.production(positional_suffix, []);
    b.production(positional_suffix, [comma]);
    b.production(positional_suffix, [comma, posonly_param, positional_suffix]);
    b.production(positional_suffix, [comma, slash, post_slash_suffix]);
    b.production(positional_suffix, [comma, variadic_param, variadic_suffix]);
    b.production(
        positional_suffix,
        [comma, star, comma, param, keyword_only_suffix],
    );
    b.production(post_slash_suffix, [comma, variadic_param, variadic_suffix]);
    b.production(
        post_slash_suffix,
        [comma, star, comma, param, keyword_only_suffix],
    );
    b.production(variadic_suffix, []);
    b.production(variadic_suffix, [comma]);
    b.production(variadic_suffix, [comma, param, variadic_suffix]);
    b.production(variadic_suffix, [comma, power, name]);
    b.production(variadic_suffix, [comma, power, name, colon, expr]);
    b.production(variadic_suffix, [comma, power, name, comma]);
    b.production(variadic_suffix, [comma, power, name, colon, expr, comma]);
    b.production(post_slash_suffix, []);
    b.production(post_slash_suffix, [comma]);
    b.production(post_slash_suffix, [comma, param, post_slash_suffix]);
    b.production(posonly_param, [name]);
    b.production(posonly_param, [name, colon, expr]);
    b.production(posonly_param, [name, assign, named_expr]);
    b.production(posonly_param, [name, colon, expr, assign, named_expr]);
    b.production(posonly_param, [param_tuple]);
    b.production(posonly_param, [param_tuple, assign, named_expr]);
    b.production(param_tuple, [lpar, param_tuple_items, rpar]);
    b.production(param_tuple_items, [name]);
    b.production(param_tuple_items, [param_tuple]);
    b.production(param_tuple_items, [param_tuple_items, comma, name]);
    b.production(param_tuple_items, [param_tuple_items, comma, param_tuple]);
    b.production(variadic_param, [star, name]);
    b.production(variadic_param, [star, name, colon, expr]);
    b.production(variadic_param, [power, name]);
    b.production(variadic_param, [power, name, colon, expr]);
    b.production(param, [name]);
    b.production(param, [name, colon, expr]);
    b.production(param, [name, assign, named_expr]);
    b.production(param, [name, colon, expr, assign, named_expr]);

    // Call arguments.
    b.production(args, [arg]);
    b.production(args, [arg, comma]);
    b.production(args, [arg, comma, args]);
    b.production(arg, [named_expr]);
    b.production(arg, [name, assign, named_expr]);
    b.production(arg, [star, expr]);
    b.production(arg, [power, expr]);

    // List/set/tuple/slice elements.
    b.production(list_item, [named_expr]);
    b.production(list_item, [star, expr]);
    b.production(items, [list_item]);
    b.production(items, [items, comma, list_item]);

    b.production(expr_or_star, [named_expr]);
    b.production(expr_or_star, [star_expr]);
    b.production(star_expr, [star, expr]);
    b.production(star_exprs, [expr_or_star, star_expr_tail]);
    b.production(star_expr_tail, []);
    b.production(star_expr_tail, [comma]);
    b.production(star_expr_tail, [comma, expr_or_star, star_expr_tail]);

    b.production(tuple_items, [expr_or_star, comma]);
    b.production(
        tuple_items,
        [expr_or_star, comma, expr_or_star, tuple_suffix],
    );
    b.production(tuple_items, [expr_or_star, comma, yield_expr]);
    b.production(tuple_suffix, []);
    b.production(tuple_suffix, [comma]);
    b.production(tuple_suffix, [comma, expr_or_star, tuple_suffix]);

    let subscript_list = b.nonterminal("subscript_list", false);
    b.production(opt_expr, []);
    b.production(opt_expr, [expr]);
    b.production(slice_expr, [opt_expr, colon, opt_expr]);
    b.production(slice_expr, [opt_expr, colon, opt_expr, colon, opt_expr]);
    b.production(subscript_item, [expr]);
    b.production(subscript_item, [star_expr]);
    b.production(subscript_item, [slice_expr]);
    b.production(subscript_list, [subscript_item]);
    b.production(subscript_list, [subscript_list, comma, subscript_item]);
    b.production(subscript_items, [subscript_list]);
    b.production(subscript_items, [subscript_list, comma]);

    let dict_items = b.nonterminal("dict_items", false);
    let dict_entry = b.nonterminal("dict_entry", true);
    b.production(dict_entry, [expr, colon, expr]);
    b.production(dict_entry, [power, expr]);
    b.production(dict_items, [dict_entry]);
    b.production(dict_items, [dict_items, comma, dict_entry]);
    let set_items = b.nonterminal("set_items", false);
    b.production(set_items, [list_item]);
    b.production(set_items, [set_items, comma, list_item]);

    // Expressions.
    b.production(named_expr, [expr]);
    b.production(named_expr, [name, walrus, named_expr]);

    b.production(expr, [disj]);
    b.production(expr, [lambda_expression]);
    b.production(expr, [disj, kif, disj, kelse, expr]);

    // Lambda with full parameter list (including *, **, defaults, tuple params).
    b.production(lambda_expression, [klambda, colon, expr]);
    b.production(lambda_expression, [klambda, lambda_params, colon, expr]);
    b.production(
        lambda_expression,
        [klambda, lambda_params, comma, colon, expr],
    );
    b.production(lambda_nocond, [klambda, colon, disj]);
    b.production(lambda_nocond, [klambda, lambda_params, colon, disj]);
    b.production(lambda_nocond, [klambda, lambda_params, comma, colon, disj]);
    b.production(lambda_params, [lambda_param_item]);
    b.production(lambda_params, [lambda_params, comma, lambda_param_item]);
    b.production(lambda_param_item, [name]);
    b.production(lambda_param_item, [name, assign, expr]);
    b.production(lambda_param_item, [star, name]);
    b.production(lambda_param_item, [star]);
    b.production(lambda_param_item, [slash]);
    b.production(lambda_param_item, [power, name]);
    b.production(lambda_param_item, [param_tuple]);
    b.production(lambda_param_item, [param_tuple, assign, expr]);

    b.production(disj, [conj]);
    b.production(disj, [disj, kor, conj]);
    b.production(conj, [negation]);
    b.production(conj, [conj, kand, negation]);
    b.production(negation, [knot, negation]);
    b.production(negation, [compare]);
    b.production(compare, [bit_or_expr]);
    for op in [eq, ne, lt, le, gt, ge, kin, kis] {
        b.production(compare, [compare, op, bit_or_expr]);
    }
    b.production(compare, [compare, kis, knot, bit_or_expr]);
    b.production(compare, [compare, knot, kin, bit_or_expr]);
    b.production(sum, [product]);
    b.production(sum, [sum, plus, product]);
    b.production(sum, [sum, minus, product]);
    b.production(product, [unary]);
    for op in [star, slash, percent, at] {
        b.production(product, [product, op, unary]);
    }
    b.production(product, [product, floor_div, unary]);
    b.production(shift_expr, [sum]);
    b.production(shift_expr, [shift_expr, shift_left, sum]);
    b.production(shift_expr, [shift_expr, shift_right, sum]);
    b.production(bit_and_expr, [shift_expr]);
    b.production(bit_and_expr, [bit_and_expr, bit_and, shift_expr]);
    b.production(bit_xor_expr, [bit_and_expr]);
    b.production(bit_xor_expr, [bit_xor_expr, bit_xor, bit_and_expr]);
    b.production(bit_or_expr, [bit_xor_expr]);
    b.production(bit_or_expr, [bit_or_expr, bit_or, bit_xor_expr]);
    b.production(unary, [postfix, power, unary]);
    b.production(unary, [minus, unary]);
    b.production(unary, [plus, unary]);
    b.production(unary, [bit_not, unary]);
    b.production(unary, [kawait, unary]);
    b.production(unary, [postfix]);

    b.production(postfix, [atom]);
    b.production(postfix, [postfix, lpar, args, rpar]);
    b.production(postfix, [postfix, lpar, generator, rpar]);
    b.production(postfix, [postfix, lpar, rpar]);
    b.production(postfix, [postfix, dot, name]);
    b.production(postfix, [postfix, lbr, subscript_items, rbr]);

    b.production(atom, [name]);
    b.production(atom, [non_soft_atom]);
    b.production(non_soft_atom, [number]);
    b.production(non_soft_atom, [string]);
    b.production(non_soft_atom, [bytes_string]);
    b.production(non_soft_atom, [adjacent_text_strings]);
    b.production(non_soft_atom, [adjacent_bytes_strings]);
    for first in [string, formatted_string] {
        for second in [string, formatted_string] {
            b.production(adjacent_text_strings, [first, second]);
        }
    }
    b.production(adjacent_text_strings, [adjacent_text_strings, string]);
    b.production(
        adjacent_text_strings,
        [adjacent_text_strings, formatted_string],
    );
    b.production(adjacent_bytes_strings, [bytes_string, bytes_string]);
    b.production(
        adjacent_bytes_strings,
        [adjacent_bytes_strings, bytes_string],
    );
    b.production(non_soft_atom, [formatted_string]);
    b.production(
        formatted_string,
        [fstart_double, formatted_parts, fend_double],
    );
    b.production(
        formatted_string,
        [fstart_single, formatted_parts, fend_single],
    );
    b.production(
        formatted_string,
        [fstart_triple_double, formatted_parts, fend_triple_double],
    );
    b.production(
        formatted_string,
        [fstart_triple_single, formatted_parts, fend_triple_single],
    );
    b.production(formatted_parts, []);
    b.production(formatted_parts, [formatted_parts, formatted_part]);
    b.production(formatted_part, [ftext_double]);
    b.production(formatted_part, [ftext_single]);
    b.production(formatted_part, [ftext_triple_double]);
    b.production(formatted_part, [ftext_triple_single]);
    b.production(formatted_part, [fquote_double]);
    b.production(formatted_part, [fquote_single]);
    b.production(formatted_part, [fbrace_escape]);
    b.production(formatted_part, [fbackslash]);
    b.production(formatted_part, [formatted_field]);

    b.production(formatted_field_expr, [star_exprs]);
    b.production(formatted_field_expr, [yield_expr]);
    b.production(formatted_field_tail, [rcurly]);
    b.production(formatted_field_tail, [fconversion, rcurly]);
    b.production(
        formatted_field_tail,
        [fspec_colon, format_spec_parts, fspec_close],
    );
    b.production(
        formatted_field_tail,
        [fconversion, fspec_colon, format_spec_parts, fspec_close],
    );
    b.production(
        formatted_field,
        [fopen, formatted_field_expr, formatted_field_tail],
    );
    b.production(
        formatted_field,
        [fopen, formatted_field_expr, assign, formatted_field_tail],
    );
    b.production(format_spec_parts, []);
    b.production(format_spec_parts, [format_spec_parts, format_spec_part]);
    b.production(format_spec_part, [fspec_text]);
    b.production(format_spec_part, [formatted_field]);

    b.production(non_soft_atom, [ktrue]);
    b.production(non_soft_atom, [kfalse]);
    b.production(non_soft_atom, [knone]);
    b.production(non_soft_atom, [ellipsis]);
    b.production(non_soft_atom, [backtick, expr, backtick]);
    b.production(non_soft_atom, [lpar, rpar]);
    b.production(non_soft_atom, [lpar, named_expr, rpar]);
    b.production(non_soft_atom, [lpar, star_expr, rpar]);
    b.production(non_soft_atom, [lpar, yield_expr, rpar]);
    b.production(non_soft_atom, [lpar, tuple_items, rpar]);
    b.production(non_soft_atom, [lpar, generator, rpar]);
    b.production(non_soft_atom, [lpar, generator, comma, rpar]);
    b.production(generator, [named_expr, comprehension]);
    let list_comp = b.nonterminal("list_comprehension_clause", true);
    let list_comp_tail = b.nonterminal("list_comprehension_tail", false);
    let comp_iter_tuple = b.nonterminal("comprehension_iterable_tuple", false);
    b.production(comp_iter, [disj]);
    b.production(comp_iter, [lambda_nocond]);
    b.production(comp_iter_tuple, [comp_iter, comma, comp_iter]);
    b.production(comp_iter_tuple, [comp_iter_tuple, comma, comp_iter]);
    b.production(
        comprehension,
        [kfor, target_list, kin, comp_iter, comprehension_tail],
    );
    b.production(
        comprehension,
        [
            kasync,
            kfor,
            target_list,
            kin,
            comp_iter,
            comprehension_tail,
        ],
    );
    b.production(comprehension_tail, []);
    b.production(comprehension_tail, [kif, disj, comprehension_tail]);
    b.production(comprehension_tail, [comprehension]);
    b.production(
        list_comp,
        [kfor, target_list, kin, comp_iter_tuple, list_comp_tail],
    );
    b.production(
        list_comp,
        [
            kasync,
            kfor,
            target_list,
            kin,
            comp_iter_tuple,
            list_comp_tail,
        ],
    );
    b.production(list_comp_tail, []);
    b.production(list_comp_tail, [kif, disj, list_comp_tail]);
    b.production(list_comp_tail, [comprehension]);
    b.production(list_comp_tail, [list_comp]);
    b.production(non_soft_atom, [lbr, rbr]);
    b.production(non_soft_atom, [lbr, items, rbr]);
    b.production(non_soft_atom, [lbr, items, comma, rbr]);
    b.production(non_soft_atom, [lbr, named_expr, comprehension, rbr]);
    b.production(non_soft_atom, [lbr, named_expr, list_comp, rbr]);
    b.production(non_soft_atom, [lcurly, rcurly]);
    b.production(non_soft_atom, [lcurly, dict_items, rcurly]);
    b.production(non_soft_atom, [lcurly, dict_items, comma, rcurly]);
    b.production(non_soft_atom, [lcurly, set_items, rcurly]);
    b.production(non_soft_atom, [lcurly, set_items, comma, rcurly]);
    b.production(non_soft_atom, [lcurly, named_expr, comprehension, rcurly]);
    b.production(
        non_soft_atom,
        [lcurly, expr, colon, expr, comprehension, rcurly],
    );

    // Keep unused nonterminal check happy.
    let _ = non_soft_name;

    b.start(document);
    b.compile().expect("built-in Python grammar must compile")
}

fn ident() -> Regex {
    let head = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        Regex::range(0x80, 0xff),
    ]);
    let tail = Regex::choice([head.clone(), Regex::range(b'0', b'9')]);
    Regex::sequence([head, tail.zero_or_more()])
}

fn number_pattern() -> Regex {
    let separated = |digit: Regex| {
        Regex::sequence([
            digit.clone(),
            Regex::sequence([Regex::byte(b'_').optional(), digit]).zero_or_more(),
        ])
    };
    let digit = Regex::range(b'0', b'9');
    let digits = separated(digit.clone());
    let imag = Regex::bytes(b"jJ").optional();
    let int_suffix = Regex::bytes(b"jJlL").optional();
    let integer = Regex::sequence([
        Regex::choice([
            Regex::sequence([
                Regex::range(b'1', b'9'),
                Regex::sequence([Regex::byte(b'_').optional(), digit]).zero_or_more(),
            ]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::sequence([Regex::byte(b'_').optional(), Regex::byte(b'0')]).zero_or_more(),
            ]),
        ]),
        int_suffix.clone(),
    ]);
    let exponent = Regex::sequence([
        Regex::choice([Regex::byte(b'e'), Regex::byte(b'E')]),
        Regex::choice([Regex::byte(b'+'), Regex::byte(b'-')]).optional(),
        digits.clone(),
    ]);
    let fraction = Regex::choice([
        Regex::sequence([digits.clone(), Regex::byte(b'.'), digits.clone().optional()]),
        Regex::sequence([Regex::byte(b'.'), digits.clone()]),
    ]);
    let decimal = Regex::sequence([
        Regex::choice([
            Regex::sequence([fraction, exponent.clone().optional()]),
            Regex::sequence([digits, exponent]),
        ]),
        imag,
    ]);
    let hex = Regex::sequence([
        Regex::byte(b'0'),
        Regex::choice([Regex::byte(b'x'), Regex::byte(b'X')]),
        Regex::byte(b'_').optional(),
        separated(Regex::choice([
            Regex::range(b'0', b'9'),
            Regex::range(b'a', b'f'),
            Regex::range(b'A', b'F'),
        ])),
        int_suffix.clone(),
    ]);
    let octal = Regex::sequence([
        Regex::byte(b'0'),
        Regex::choice([Regex::byte(b'o'), Regex::byte(b'O')]),
        Regex::byte(b'_').optional(),
        separated(Regex::range(b'0', b'7')),
        int_suffix.clone(),
    ]);
    let binary = Regex::sequence([
        Regex::byte(b'0'),
        Regex::choice([Regex::byte(b'b'), Regex::byte(b'B')]),
        Regex::byte(b'_').optional(),
        separated(Regex::choice([Regex::byte(b'0'), Regex::byte(b'1')])),
        int_suffix,
    ]);
    Regex::choice([hex, octal, binary, decimal, integer])
}

fn quoted_string_pattern() -> Regex {
    let esc = Regex::sequence([Regex::byte(b'\\'), Regex::range(1, 255)]);
    let single = Regex::sequence([
        Regex::byte(b'\''),
        Regex::choice([not_bytes(b"'\\\r\n"), esc.clone()]).zero_or_more(),
        Regex::byte(b'\''),
    ]);
    let double = Regex::sequence([
        Regex::byte(b'\"'),
        Regex::choice([not_bytes(b"\"\\\r\n"), esc]).zero_or_more(),
        Regex::byte(b'"'),
    ]);
    let triple_single = triple_string(b'\'', "'''");
    let triple_double = triple_string(b'"', "\"\"\"");
    Regex::choice([triple_single, triple_double, single, double])
}

fn string_pattern() -> Regex {
    let quoted = quoted_string_pattern();
    let r = Regex::bytes(b"rR");
    let u = Regex::bytes(b"uU");
    let prefix = Regex::choice([
        Regex::sequence([u.clone(), r.clone()]),
        Regex::sequence([r.clone(), u.clone()]),
        r,
        u,
    ]);
    Regex::choice([quoted.clone(), Regex::sequence([prefix, quoted])])
}

fn bytes_string_pattern() -> Regex {
    let b = Regex::bytes(b"bB");
    let r = Regex::bytes(b"rR");
    let prefix = Regex::choice([
        Regex::sequence([b.clone(), r.clone()]),
        Regex::sequence([r, b.clone()]),
        b,
    ]);
    Regex::sequence([prefix, quoted_string_pattern()])
}

fn formatted_prefix() -> Regex {
    let ft = Regex::bytes(b"fFtT");
    let r = Regex::bytes(b"rR");
    Regex::choice([
        Regex::sequence([ft.clone(), r.clone()]),
        Regex::sequence([r, ft.clone()]),
        ft,
    ])
}

fn fstring_text(quote: u8) -> Regex {
    let safe = if quote == b'\"' {
        not_bytes(b"\"\\{}\r\n")
    } else {
        not_bytes(b"'\\{}\r\n")
    };
    let named_unicode = Regex::sequence([
        Regex::literal("\\N{"),
        not_bytes(b"}\r\n").one_or_more(),
        Regex::byte(b'}'),
    ]);
    let escaped = Regex::choice([
        named_unicode,
        Regex::sequence([Regex::byte(b'\\'), not_bytes(b"{}\r\n")]),
    ]);
    Regex::choice([safe, escaped]).one_or_more()
}

fn fstring_triple_text(quote: u8) -> Regex {
    let safe = if quote == b'\"' {
        not_bytes(b"\"\\{}")
    } else {
        not_bytes(b"'\\{}")
    };
    let named_unicode = Regex::sequence([
        Regex::literal("\\N{"),
        not_bytes(b"}\r\n").one_or_more(),
        Regex::byte(b'}'),
    ]);
    let escaped = Regex::choice([
        named_unicode,
        Regex::sequence([Regex::byte(b'\\'), not_bytes(b"{}")]),
    ]);
    Regex::choice([safe, escaped]).one_or_more()
}

fn triple_string(quote: u8, delim: &str) -> Regex {
    let atom = Regex::choice([
        not_bytes(&[quote, b'\\']),
        Regex::sequence([Regex::byte(b'\\'), Regex::range(1, 255)]),
    ]);
    let q = Regex::byte(quote);
    let body = Regex::choice([
        atom.clone(),
        Regex::sequence([q.clone(), atom.clone()]),
        Regex::sequence([q.clone(), q, atom]),
    ])
    .zero_or_more();
    Regex::sequence([Regex::literal(delim), body, Regex::literal(delim)])
}

fn not_bytes(excluded: &[u8]) -> Regex {
    let mut ranges = Vec::new();
    let mut start = 0u16;
    for n in 0..=256u16 {
        if n == 256 || excluded.contains(&(n as u8)) {
            if start < n {
                ranges.push((start as u8, (n - 1) as u8));
            }
            start = n + 1;
        }
    }
    Regex::Bytes(ranges)
}

#[cfg(test)]
mod tests;
