//! A bounded PHP syntax subset for the shared table-driven parser.
//!
//! Supports inline text and PHP tags, including tags inside control blocks.
//! Supports namespaces,
//! qualified imports, interfaces, functions, classes, properties, methods, blocks,
//! common control flow, arrays, calls, and precedence-ordered expressions.
//! It includes traits, typed properties, nullable types, array pairs,
//! static members, common null-coalescing expressions, closures, and arrow functions.
//! It keeps HTML bodies as inline text and omits generics and other PHP syntax.
//! Identifiers are ASCII.

use std::sync::OnceLock;

use ironoak_abi::{Grammar, ModeAction, ModeGrammar};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};

/// Return immutable parser tables that remain valid for the process lifetime.
pub fn grammar() -> &'static Grammar {
    tables(false).as_abi()
}

/// Return mode tables for mixed source, comments, nowdocs, and heredocs.
pub fn mode_grammar() -> &'static ModeGrammar {
    tables(false).as_mode_abi().expect("PHP lexer modes")
}

/// Return mode tables for PHP source without mixed HTML content or PHP tags.
pub fn php_only_mode_grammar() -> &'static ModeGrammar {
    tables(true).as_mode_abi().expect("PHP lexer modes")
}

/// Return owned compiled tables for mixed PHP/HTML source.
pub fn mixed_tables() -> &'static OwnedGrammar {
    tables(false)
}

/// Return owned compiled tables for PHP-only source.
pub fn php_only_tables() -> &'static OwnedGrammar {
    tables(true)
}

fn tables(php_only: bool) -> &'static OwnedGrammar {
    static MIXED_TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    static PHP_ONLY_TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    let tables = if php_only {
        &PHP_ONLY_TABLES
    } else {
        &MIXED_TABLES
    };
    tables.get_or_init(|| build(php_only).expect("valid built-in PHP grammar"))
}

fn build(php_only: bool) -> Result<OwnedGrammar, ironoak_grammar::CompileError> {
    let mut g = GrammarBuilder::new();
    g.limits(Limits {
        max_lr_states: 40_960,
        max_lr_items: 16_000_000,
        ..Limits::default()
    });
    g.merge_compatible_states(true);
    let mut tokens = Vec::new();
    let words = [
        "php",
        "namespace",
        "use",
        "interface",
        "trait",
        "abstract",
        "final",
        "extends",
        "implements",
        "function",
        "fn",
        "class",
        "public",
        "protected",
        "private",
        "static",
        "if",
        "else",
        "while",
        "for",
        "foreach",
        "as",
        "return",
        "echo",
        "new",
        "true",
        "false",
        "null",
        "int",
        "float",
        "string",
        "bool",
        "void",
        "array",
        "const",
        "instanceof",
        "throw",
        "elseif",
        "try",
        "catch",
        "finally",
        "match",
        "readonly",
        "default",
    ];
    let lowercase_only_words = ["int", "float", "string", "bool", "void", "array"];
    let mut kw = Vec::new();
    for word in words {
        let pat = if lowercase_only_words.contains(&word) {
            Regex::literal(word)
        } else {
            ci_literal(word)
        };
        kw.push(g.terminal(format!("keyword_{word}"), pat, false));
    }
    let (
        namespace_kw,
        use_kw,
        interface_kw,
        trait_kw,
        abstract_kw,
        final_kw,
        extends_kw,
        implements_kw,
        function_kw,
        fn_kw,
        class_kw,
        public_kw,
        protected_kw,
        private_kw,
        static_kw,
        if_kw,
        else_kw,
        while_kw,
        for_kw,
        foreach_kw,
        as_kw,
        return_kw,
        echo_kw,
        new_kw,
        true_kw,
        false_kw,
        null_kw,
        int_kw,
        float_kw,
        string_kw,
        bool_kw,
        void_kw,
        array_kw,
        const_kw,
        instanceof_kw,
        throw_kw,
        elseif_kw,
        try_kw,
        catch_kw,
        finally_kw,
        match_kw,
        readonly_kw,
        default_kw,
    ) = (
        kw[1], kw[2], kw[3], kw[4], kw[5], kw[6], kw[7], kw[8], kw[9], kw[10], kw[11], kw[12],
        kw[13], kw[14], kw[15], kw[16], kw[17], kw[18], kw[19], kw[20], kw[21], kw[22], kw[23],
        kw[24], kw[25], kw[26], kw[27], kw[28], kw[29], kw[30], kw[31], kw[32], kw[33], kw[34],
        kw[35], kw[36], kw[37], kw[38], kw[39], kw[40], kw[41], kw[42], kw[43],
    );
    let open = g.terminal(
        "open_tag",
        Regex::sequence([
            Regex::literal("<?"),
            Regex::bytes(b"pP"),
            Regex::bytes(b"hH"),
            Regex::bytes(b"pP"),
        ]),
        false,
    );
    tokens.push(open);
    let clone_kw = g.terminal("keyword_clone", ci_literal("clone"), false);
    tokens.push(clone_kw);
    let do_kw = g.terminal("keyword_do", ci_literal("do"), false);
    tokens.push(do_kw);
    let object_kw = g.terminal("keyword_object", Regex::literal("object"), false);
    tokens.push(object_kw);
    let include_keywords: Vec<_> = ["include", "include_once", "require", "require_once"]
        .into_iter()
        .map(|word| g.terminal(format!("keyword_{word}"), ci_literal(word), false))
        .collect();
    let yield_kw = g.terminal("keyword_yield", ci_literal("yield"), false);
    let from_kw = g.terminal("keyword_from", Regex::literal("from"), false);
    let spaceship = g.terminal("spaceship", Regex::literal("<=>"), false);
    let enum_kw = g.terminal("keyword_enum", Regex::literal("enum"), false);
    let case_kw = g.terminal("keyword_case", ci_literal("case"), false);
    let switch_kw = g.terminal("keyword_switch", ci_literal("switch"), false);
    let break_kw = g.terminal("keyword_break", ci_literal("break"), false);
    let continue_kw = g.terminal("keyword_continue", ci_literal("continue"), false);
    let goto_kw = g.terminal("keyword_goto", ci_literal("goto"), false);
    let and_kw = g.terminal("keyword_and", ci_literal("and"), false);
    let or_kw = g.terminal("keyword_or", ci_literal("or"), false);
    let xor_kw = g.terminal("keyword_xor", ci_literal("xor"), false);
    let global_kw = g.terminal("keyword_global", ci_literal("global"), false);
    let print_kw = g.terminal("keyword_print", ci_literal("print"), false);
    let declare_kw = g.terminal("keyword_declare", ci_literal("declare"), false);
    let list_kw = g.terminal("keyword_list", ci_literal("list"), false);
    let endif_kw = g.terminal("keyword_endif", ci_literal("endif"), false);
    let endwhile_kw = g.terminal("keyword_endwhile", ci_literal("endwhile"), false);
    let endfor_kw = g.terminal("keyword_endfor", ci_literal("endfor"), false);
    let endforeach_kw = g.terminal("keyword_endforeach", ci_literal("endforeach"), false);
    let endswitch_kw = g.terminal("keyword_endswitch", ci_literal("endswitch"), false);
    let enddeclare_kw = g.terminal("keyword_enddeclare", ci_literal("enddeclare"), false);
    let integer_kw = g.terminal("keyword_integer", Regex::literal("integer"), false);
    let boolean_kw = g.terminal("keyword_boolean", Regex::literal("boolean"), false);
    let double_kw = g.terminal("keyword_double", Regex::literal("double"), false);
    let real_kw = g.terminal("keyword_real", Regex::literal("real"), false);
    let binary_kw = g.terminal("keyword_binary", Regex::literal("binary"), false);
    let unset_kw = g.terminal("keyword_unset", Regex::literal("unset"), false);
    let asymmetric_vis = g.terminal(
        "asymmetric_visibility",
        Regex::sequence([
            Regex::choice([
                ci_literal("public"),
                ci_literal("protected"),
                ci_literal("private"),
            ]),
            Regex::byte(b'('),
            ci_literal("set"),
            Regex::byte(b')'),
        ]),
        false,
    );
    let attribute_start = g.terminal("attribute_start", Regex::literal("#["), false);
    tokens.push(attribute_start);
    let punct = [
        "?>", "{", "}", "(", ")", "[", "]", ";", ",", ":", "->", "::", "=", "+=", "-=", ".", "?",
        "||", "&&", "==", "!=", "<=", ">=", "<", ">", "+", "-", "*", "/", "%", "!", "=>", "??",
        "===", "!==", "|", "&", "@", "...", "??=", "++", "--", ".=", "*=", "/=", "%=", "?->",
    ];
    let mut p = Vec::new();
    for s in punct {
        let pattern = if s == "?>" {
            Regex::sequence([
                Regex::literal(s),
                Regex::choice([Regex::literal("\r\n"), Regex::bytes(b"\r\n")]).optional(),
            ])
        } else {
            Regex::literal(s)
        };
        let t = g.terminal(format!("punct_{s}"), pattern, false);
        tokens.push(t);
        p.push(t);
    }
    let insteadof_kw = g.terminal("keyword_insteadof", ci_literal("insteadof"), false);
    tokens.push(insteadof_kw);
    let namespace_separator = g.terminal("namespace_separator", Regex::literal("\\"), false);
    tokens.push(namespace_separator);
    let (
        close,
        lb,
        rb,
        lp,
        rp,
        ls,
        rs,
        semi,
        comma,
        colon,
        arrow,
        scope,
        eq,
        add_eq,
        sub_eq,
        dot,
        question,
        oror,
        andand,
        eqeq,
        ne,
        le,
        ge,
        lt,
        gt,
        plus,
        minus,
        star,
        slash,
        percent,
        bang,
        fat_arrow,
        coalesce,
        strict_eq,
        strict_ne,
        pipe,
        amp,
        at,
    ) = (
        p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], p[8], p[9], p[10], p[11], p[12], p[13],
        p[14], p[15], p[16], p[17], p[18], p[19], p[20], p[21], p[22], p[23], p[24], p[25], p[26],
        p[27], p[28], p[29], p[30], p[31], p[32], p[33], p[34], p[35], p[36], p[37],
    );
    let ellipsis = p[38];
    let coalesce_eq = p[39];
    let increment = p[40];
    let decrement = p[41];
    let concat_eq = p[42];
    let mul_eq = p[43];
    let div_eq = p[44];
    let rem_eq = p[45];
    let nullsafe_arrow = p[46];
    let caret = g.terminal("punct_^", Regex::literal("^"), false);
    let tilde = g.terminal("punct_~", Regex::literal("~"), false);
    let shl = g.terminal("punct_<<", Regex::literal("<<"), false);
    let shr = g.terminal("punct_>>", Regex::literal(">>"), false);
    let shl_eq = g.terminal("punct_<<=", Regex::literal("<<="), false);
    let shr_eq = g.terminal("punct_>>=", Regex::literal(">>="), false);
    let pipe_op = g.terminal("punct_|>", Regex::literal("|>"), false);
    let and_eq = g.terminal("punct_&=", Regex::literal("&="), false);
    let or_eq = g.terminal("punct_|=", Regex::literal("|="), false);
    let xor_eq = g.terminal("punct_^=", Regex::literal("^="), false);
    let power = g.terminal("punct_**", Regex::literal("**"), false);
    let power_eq = g.terminal("punct_**=", Regex::literal("**="), false);
    let dollar = g.terminal("dollar", Regex::literal("$"), false);
    tokens.push(dollar);
    let identifier = g.terminal("identifier", ident(), true);
    let variable = identifier;
    let separated_digits = |digit: Regex| {
        Regex::sequence([
            digit.clone(),
            Regex::sequence([Regex::byte(b'_').optional(), digit]).zero_or_more(),
        ])
    };
    let digits = separated_digits(Regex::range(b'0', b'9'));
    let integer = g.terminal(
        "integer",
        Regex::choice([
            digits.clone(),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"xX"),
                separated_digits(Regex::choice([
                    Regex::range(b'0', b'9'),
                    Regex::range(b'a', b'f'),
                    Regex::range(b'A', b'F'),
                ])),
            ]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"bB"),
                separated_digits(Regex::bytes(b"01")),
            ]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"oO"),
                separated_digits(Regex::range(b'0', b'7')),
            ]),
        ]),
        true,
    );
    let exponent = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
        digits.clone(),
    ]);
    let float = g.terminal(
        "float",
        Regex::choice([
            Regex::sequence([
                Regex::choice([
                    Regex::sequence([digits.clone(), Regex::byte(b'.'), digits.clone().optional()]),
                    Regex::sequence([Regex::byte(b'.'), digits.clone()]),
                ]),
                exponent.clone().optional(),
            ]),
            Regex::sequence([digits, exponent]),
        ]),
        true,
    );
    let single = g.terminal("single_quoted_string", quoted(b'\''), true);
    let backtick_string = g.terminal("shell_command_expression", quoted(b'`'), true);
    let dq_open = g.terminal("double_quote_open", Regex::byte(b'"'), false);
    for t in [
        variable,
        identifier,
        integer,
        float,
        single,
        backtick_string,
    ] {
        tokens.push(t);
    }
    g.skip(
        "whitespace",
        Regex::choice([Regex::bytes(b" \t\r"), Regex::literal("\u{00a0}")]).one_or_more(),
    );
    g.skip("newline", Regex::byte(b'\n'));
    let line_comment = g.skip(
        "line_comment",
        Regex::choice([
            Regex::sequence([
                Regex::literal("//"),
                Regex::Bytes(vec![(0, 9), (11, 12), (14, 255)]).zero_or_more(),
            ]),
            Regex::sequence([
                Regex::byte(b'#'),
                Regex::sequence([
                    Regex::Bytes(vec![(0, 9), (11, 12), (14, b'[' - 1), (b'[' + 1, 255)]),
                    Regex::Bytes(vec![(0, 9), (11, 12), (14, 255)]).zero_or_more(),
                ])
                .optional(),
            ]),
        ]),
    );
    let not_star = Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, 255)]);
    let not_star_or_slash =
        Regex::Bytes(vec![(0, b'*' - 1), (b'*' + 1, b'/' - 1), (b'/' + 1, 255)]);
    let stars = Regex::byte(b'*').one_or_more();
    g.skip(
        "block_comment",
        Regex::sequence([
            Regex::literal("/*"),
            Regex::choice([
                not_star,
                Regex::sequence([stars.clone(), not_star_or_slash]),
            ])
            .zero_or_more(),
            stars,
            Regex::byte(b'/'),
        ]),
    );

    let nowdoc_open = g.terminal("nowdoc_open", Regex::literal("<<<"), false);
    let nowdoc_delimiter = g.terminal(
        "nowdoc_delimiter",
        Regex::sequence([Regex::byte(b'\''), ident(), Regex::byte(b'\'')]),
        true,
    );
    let nowdoc_text = g.terminal(
        "nowdoc_text",
        Regex::Bytes(vec![(0, 9), (11, 255)]).one_or_more(),
        true,
    );
    let nowdoc_newline = g.terminal("nowdoc_newline", Regex::byte(b'\n'), false);
    let nowdoc_close = g.terminal("nowdoc_close", Regex::choice([]), true);
    let php_mode = if php_only {
        LexerMode::DEFAULT
    } else {
        g.lexer_mode("php")
    };
    let capture_mode = g.lexer_mode("nowdoc_delimiter");
    let header_mode = g.lexer_mode("nowdoc_header_end");
    let body_mode = g.lexer_mode("nowdoc_body");
    let header_newline = g.skip(
        "nowdoc_header_newline",
        Regex::sequence([Regex::byte(b'\r').optional(), Regex::byte(b'\n')]),
    );
    let header_inline_space = g.terminal("nowdoc_header_inline_space", Regex::byte(b' '), false);
    g.set_token_modes(header_newline, &[header_mode]);
    g.set_token_modes(header_inline_space, &[header_mode]);
    g.set_token_modes(nowdoc_delimiter, &[capture_mode]);
    g.set_token_modes(nowdoc_text, &[body_mode]);
    g.set_token_modes(nowdoc_newline, &[body_mode]);
    g.set_token_modes(nowdoc_close, &[]);
    let header_space = g.skip("nowdoc_header_space", Regex::bytes(b" \t").one_or_more());
    g.set_token_modes(header_space, &[capture_mode]);
    g.mode_action(
        php_mode,
        nowdoc_open,
        ModeAction {
            operation: ironoak_abi::MODE_ENTER,
            target: header_mode.id() << 16 | capture_mode.id(),
        },
    );
    g.capture_delimiter(
        capture_mode,
        nowdoc_delimiter,
        body_mode,
        nowdoc_close,
        ironoak_abi::CAPTURE_TRIM_PAIR
            | ironoak_abi::CAPTURE_IDENTIFIER_BOUNDARY
            | ironoak_abi::CAPTURE_VALIDATE_INDENT,
    );
    g.mode_action(
        header_mode,
        header_newline,
        ModeAction {
            operation: ironoak_abi::MODE_BEGIN,
            target: php_mode.id() + 1,
        },
    );
    g.mode_action(
        header_mode,
        header_inline_space,
        ModeAction {
            operation: ironoak_abi::MODE_BEGIN,
            target: php_mode.id() + 1,
        },
    );
    g.mode_action(
        body_mode,
        nowdoc_close,
        ModeAction {
            operation: ironoak_abi::MODE_POP,
            target: 0,
        },
    );
    let nowdoc = g.nonterminal("nowdoc", true);
    let nowdoc_body = g.nonterminal("nowdoc_body", true);
    g.production(
        nowdoc,
        [nowdoc_open, nowdoc_delimiter, nowdoc_body, nowdoc_close],
    );
    g.production(
        nowdoc,
        [
            nowdoc_open,
            nowdoc_delimiter,
            header_inline_space,
            nowdoc_close,
        ],
    );
    g.production(nowdoc_body, []);
    g.production(nowdoc_body, [nowdoc_body, nowdoc_text, nowdoc_newline]);
    g.production(nowdoc_body, [nowdoc_body, nowdoc_newline]);

    let heredoc_mode = g.lexer_mode("heredoc_body");
    let interpolation_mode = g.lexer_mode("heredoc_interpolation");
    let heredoc_delimiter = g.terminal("heredoc_delimiter", ident(), true);
    let quoted_heredoc_delimiter = g.terminal(
        "quoted_heredoc_delimiter",
        Regex::sequence([Regex::byte(b'"'), ident(), Regex::byte(b'"')]),
        true,
    );
    let heredoc_close = g.terminal("heredoc_close", Regex::choice([]), true);
    let heredoc_text = g.terminal(
        "heredoc_text",
        Regex::Bytes(vec![(0, 9), (11, 35), (37, 91), (93, 122), (124, 255)]).one_or_more(),
        true,
    );
    let heredoc_escape = g.terminal(
        "heredoc_escape",
        Regex::sequence([
            Regex::byte(b'\\'),
            Regex::choice([
                Regex::bytes(b"nrtvef\\$\""),
                Regex::sequence([
                    Regex::range(b'0', b'7'),
                    Regex::range(b'0', b'7').optional(),
                    Regex::range(b'0', b'7').optional(),
                ]),
                Regex::sequence([
                    Regex::byte(b'x'),
                    Regex::bytes(b"0123456789abcdefABCDEF"),
                    Regex::bytes(b"0123456789abcdefABCDEF").optional(),
                ]),
                Regex::sequence([
                    Regex::literal("u{"),
                    Regex::bytes(b"0123456789abcdefABCDEF").one_or_more(),
                    Regex::byte(b'}'),
                ]),
            ]),
        ]),
        true,
    );
    let heredoc_variable = g.terminal(
        "heredoc_simple_variable",
        Regex::sequence([Regex::byte(b'$'), ident()]),
        true,
    );
    let heredoc_prop_variable = g.terminal(
        "heredoc_member_variable",
        Regex::sequence([
            Regex::byte(b'$'),
            ident(),
            Regex::choice([
                Regex::sequence([
                    Regex::choice([Regex::literal("->"), Regex::literal("?->")]),
                    ident(),
                ]),
                Regex::sequence([
                    Regex::byte(b'['),
                    Regex::choice([
                        Regex::sequence([
                            Regex::byte(b'-').optional(),
                            Regex::range(b'0', b'9').one_or_more(),
                        ]),
                        Regex::sequence([Regex::byte(b'$'), ident()]),
                        ident(),
                    ]),
                    Regex::byte(b']'),
                ]),
            ]),
        ]),
        true,
    );
    let heredoc_brace = g.terminal("heredoc_literal_brace", Regex::byte(b'{'), true);
    let heredoc_dollar = g.terminal("heredoc_literal_dollar", Regex::byte(b'$'), true);
    let heredoc_backslash = g.terminal("heredoc_literal_backslash", Regex::byte(b'\\'), true);
    let interpolation_start =
        g.terminal("heredoc_interpolation_start", Regex::literal("{$"), false);
    let heredoc_dollar_brace = g.terminal("heredoc_dollar_brace", Regex::literal("${"), false);
    for token in [heredoc_delimiter, quoted_heredoc_delimiter] {
        g.set_token_modes(token, &[capture_mode]);
    }
    g.set_token_modes(heredoc_close, &[]);
    for token in [
        heredoc_text,
        heredoc_escape,
        heredoc_variable,
        heredoc_prop_variable,
        heredoc_brace,
        heredoc_dollar,
        heredoc_backslash,
        interpolation_start,
        heredoc_dollar_brace,
    ] {
        g.set_token_modes(token, &[heredoc_mode]);
    }
    g.set_token_modes(nowdoc_newline, &[body_mode, heredoc_mode]);

    let dq_mode = g.lexer_mode("double_string_body");
    let dq_close = g.terminal("double_quote_close", Regex::byte(b'"'), false);
    let dq_text = g.terminal(
        "double_string_text",
        Regex::Bytes(vec![
            (0, b'"' - 1),
            (b'"' + 1, b'$' - 1),
            (b'$' + 1, b'\\' - 1),
            (b'\\' + 1, b'{' - 1),
            (b'{' + 1, 255),
        ])
        .one_or_more(),
        true,
    );
    let dq_escape = g.terminal(
        "double_string_escape",
        Regex::sequence([
            Regex::byte(b'\\'),
            Regex::Bytes((0u16..=255).map(|b| (b as u8, b as u8)).collect()),
        ]),
        true,
    );
    let dq_brace = g.terminal("double_string_brace", Regex::byte(b'{'), true);
    let dq_dollar = g.terminal("double_string_dollar", Regex::byte(b'$'), true);
    let dq_interp_start = g.terminal("double_string_interp_start", Regex::literal("{$"), false);
    let dq_dollar_brace = g.terminal("double_string_dollar_brace", Regex::literal("${"), false);
    for token in [
        dq_close,
        dq_text,
        dq_escape,
        dq_brace,
        dq_dollar,
        dq_interp_start,
        dq_dollar_brace,
    ] {
        g.set_token_modes(token, &[dq_mode]);
    }

    g.copy_lexer_mode(LexerMode::DEFAULT, interpolation_mode);
    // Nested heredocs need a separate saved return mode and remain unsupported.
    g.set_token_modes(nowdoc_open, &[LexerMode::DEFAULT]);
    for (token, trim) in [
        (heredoc_delimiter, 0),
        (quoted_heredoc_delimiter, ironoak_abi::CAPTURE_TRIM_PAIR),
    ] {
        g.capture_delimiter(
            capture_mode,
            token,
            heredoc_mode,
            heredoc_close,
            trim | ironoak_abi::CAPTURE_IDENTIFIER_BOUNDARY | ironoak_abi::CAPTURE_VALIDATE_INDENT,
        );
    }
    g.mode_action(
        heredoc_mode,
        heredoc_close,
        ModeAction {
            operation: ironoak_abi::MODE_POP,
            target: 0,
        },
    );
    for start_tok in [interpolation_start, heredoc_dollar_brace] {
        g.mode_action(
            heredoc_mode,
            start_tok,
            ModeAction {
                operation: ironoak_abi::MODE_PUSH,
                target: interpolation_mode.id(),
            },
        );
    }
    g.mode_action(
        dq_mode,
        dq_close,
        ModeAction {
            operation: ironoak_abi::MODE_POP,
            target: 0,
        },
    );
    for start_tok in [dq_interp_start, dq_dollar_brace] {
        g.mode_action(
            dq_mode,
            start_tok,
            ModeAction {
                operation: ironoak_abi::MODE_PUSH,
                target: interpolation_mode.id(),
            },
        );
    }
    g.mode_action(
        interpolation_mode,
        dq_open,
        ModeAction {
            operation: ironoak_abi::MODE_PUSH,
            target: dq_mode.id(),
        },
    );
    for (token, operation) in [(lb, ironoak_abi::MODE_OPEN), (rb, ironoak_abi::MODE_CLOSE)] {
        g.mode_action(
            interpolation_mode,
            token,
            ModeAction {
                operation,
                target: 0,
            },
        );
    }
    let double = g.nonterminal("double_quoted_string", true);
    let dq_body = g.nonterminal("double_string_body", false);
    let dq_part = g.nonterminal("double_string_part", false);
    g.production(double, [dq_open, dq_body, dq_close]);
    g.production(dq_body, []);
    g.production(dq_body, [dq_body, dq_part]);
    for token in [dq_text, dq_escape, dq_brace, dq_dollar] {
        g.production(dq_part, [token]);
    }
    let heredoc = g.nonterminal("heredoc", true);
    let heredoc_body = g.nonterminal("heredoc_body", true);
    let heredoc_part = g.nonterminal("heredoc_part", true);
    let heredoc_interpolation = g.nonterminal("heredoc_interpolation", true);
    let interpolated_postfix = g.nonterminal("heredoc_postfix_expression", true);
    for delimiter in [heredoc_delimiter, quoted_heredoc_delimiter] {
        g.production(
            heredoc,
            [nowdoc_open, delimiter, heredoc_body, heredoc_close],
        );
        g.production(
            heredoc,
            [nowdoc_open, delimiter, header_inline_space, heredoc_close],
        );
    }
    g.production(heredoc_body, []);
    g.production(heredoc_body, [heredoc_body, heredoc_part]);
    for token in [
        heredoc_text,
        heredoc_escape,
        heredoc_variable,
        heredoc_prop_variable,
        heredoc_brace,
        heredoc_dollar,
        heredoc_backslash,
        nowdoc_newline,
        heredoc_interpolation,
    ] {
        g.production(heredoc_part, [token]);
    }
    g.production(dq_part, [dq_interp_start, interpolated_postfix, rb]);

    // Validate the byte after a PHP prefix before enabling PHP tokens.
    let prefix_mode = g.lexer_mode("php_tag_boundary");
    let comment_mode = g.lexer_mode("php_line_comment");
    if !php_only {
        g.copy_lexer_mode(LexerMode::DEFAULT, php_mode);
        g.copy_lexer_mode(prefix_mode, LexerMode::DEFAULT);
    }
    if php_only {
        g.set_token_modes(open, &[]);
    } else {
        g.set_token_modes(open, &[LexerMode::DEFAULT, prefix_mode]);
    }
    g.set_token_modes(close, &[php_mode, comment_mode]);
    g.set_token_modes(nowdoc_open, &[php_mode]);
    g.set_token_modes(dq_open, &[php_mode, interpolation_mode]);
    g.mode_action(
        php_mode,
        dq_open,
        ModeAction {
            operation: ironoak_abi::MODE_PUSH,
            target: dq_mode.id(),
        },
    );
    g.set_token_modes(line_comment, &[interpolation_mode]);
    let comment_start = g.skip(
        "php_line_comment_start",
        Regex::choice([Regex::literal("//"), Regex::byte(b'#')]),
    );
    g.set_token_modes(comment_start, &[php_mode]);
    let comment_text = g.skip(
        "php_line_comment_text",
        Regex::Bytes(vec![(0, 9), (11, 12), (14, 62), (64, 255)]).one_or_more(),
    );
    g.set_token_modes(comment_text, &[comment_mode]);
    let comment_question = g.skip("php_comment_question", Regex::byte(b'?'));
    g.set_token_modes(comment_question, &[comment_mode]);
    let comment_newline = g.skip(
        "php_comment_newline",
        Regex::choice([Regex::literal("\r\n"), Regex::bytes(b"\r\n")]),
    );
    g.set_token_modes(comment_newline, &[comment_mode]);
    let tag_boundary = g.terminal(
        "php_tag_whitespace",
        Regex::choice([Regex::literal("\r\n"), Regex::bytes(b" \t\r\n")]),
        false,
    );
    g.set_token_modes(tag_boundary, &[prefix_mode]);
    let inline_chunk = g.terminal(
        "inline_text_chunk",
        Regex::Bytes(vec![(0, b'<' - 1), (b'<' + 1, 255)]).one_or_more(),
        true,
    );
    let inline_less = g.terminal("inline_less_than", Regex::byte(b'<'), true);
    if php_only {
        g.set_token_modes(inline_less, &[]);
    } else {
        g.set_token_modes(inline_less, &[LexerMode::DEFAULT, prefix_mode]);
    }
    let invalid_tag_suffix = g.terminal(
        "inline_tag_suffix",
        Regex::Bytes(vec![(0, 8), (11, 12), (14, 31), (33, 59), (61, 255)]).one_or_more(),
        true,
    );
    g.set_token_modes(invalid_tag_suffix, &[prefix_mode]);
    let echo_open = g.terminal("echo_open_tag", Regex::literal("<?="), false);
    if php_only {
        g.set_token_modes(echo_open, &[]);
    } else {
        g.set_token_modes(echo_open, &[LexerMode::DEFAULT, prefix_mode]);
    }
    if php_only {
        g.set_token_modes(inline_chunk, &[]);
    }
    for (mode, token, target) in [
        (LexerMode::DEFAULT, open, prefix_mode),
        (prefix_mode, open, prefix_mode),
        (prefix_mode, tag_boundary, php_mode),
        (prefix_mode, invalid_tag_suffix, LexerMode::DEFAULT),
        (prefix_mode, inline_less, LexerMode::DEFAULT),
        (LexerMode::DEFAULT, echo_open, php_mode),
        (prefix_mode, echo_open, php_mode),
        (php_mode, close, LexerMode::DEFAULT),
        (comment_mode, close, LexerMode::DEFAULT),
        (php_mode, comment_start, comment_mode),
        (comment_mode, comment_newline, php_mode),
    ] {
        g.mode_action(
            mode,
            token,
            ModeAction {
                operation: ironoak_abi::MODE_SWITCH,
                target: target.id(),
            },
        );
    }

    let document = g.nonterminal("program", true);
    let optional_close = g.nonterminal("optional_close_tag", false);
    let php_open_tag = g.nonterminal("php_open_tag", true);
    let php_prefix = g.nonterminal("php_tag_prefix", true);
    let inline_text = g.nonterminal("inline_text", true);
    let php_close_tag = g.nonterminal("php_close_tag", true);
    let close_terminator = g.nonterminal("close_tag_terminator", true);
    let short_echo = g.nonterminal("short_echo_statement", true);
    let name = g.nonterminal("qualified_name", true);
    let name_tail = g.nonterminal("qualified_name_tail", false);
    let class_name = g.nonterminal("class_name", true);
    let name_list = g.nonterminal("name_list", false);
    let interface = g.nonterminal("interface_declaration", true);
    let items = g.nonterminal("statements", false);
    let item = g.nonterminal("statement", false);
    let function = g.nonterminal("function_declaration", true);
    let class = g.nonterminal("class_declaration", true);
    let enum_declaration = g.nonterminal("enum_declaration", true);
    let enum_type = g.nonterminal("enum_backing_type", true);
    let enum_members = g.nonterminal("enum_members", false);
    let enum_member = g.nonterminal("enum_member", false);
    let enum_case = g.nonterminal("enum_case", true);
    let members = g.nonterminal("class_members", false);
    let member = g.nonterminal("class_member", false);
    let method = g.nonterminal("method_declaration", true);
    let property = g.nonterminal("property_declaration", true);
    let modifiers = g.nonterminal("modifiers", false);
    let visibility = g.nonterminal("visibility", false);
    let params = g.nonterminal("parameters", true);
    let plist = g.nonterminal("parameter_list", false);
    let param = g.nonterminal("parameter", true);
    let param_core = g.nonterminal("parameter_core", false);
    let ty = g.nonterminal("type", true);
    let return_ty = g.nonterminal("return_type", true);
    let intersection_ty = g.nonterminal("intersection_type", true);
    let atomic_ty = g.nonterminal("atomic_type", true);
    let type_tail = g.nonterminal("type_union_tail", false);
    let closure = g.nonterminal("anonymous_function", true);
    let arrow_function = g.nonterminal("arrow_function", true);
    let arrow_body = g.nonterminal("arrow_body", true);
    let yield_from_expression = g.nonterminal("yield_from_expression", true);
    let captures = g.nonterminal("closure_captures", false);
    let capture_list = g.nonterminal("capture_list", false);
    let capture = g.nonterminal("capture", false);
    let block = g.nonterminal("block", true);
    let stmt = g.nonterminal("statement_node", true);
    let include_expression = g.nonterminal("include_expression", true);
    let throw_expression = g.nonterminal("throw_expression", true);
    let foreach_pattern = g.nonterminal("foreach_binding_pattern", true);
    let foreach_patterns = g.nonterminal("foreach_binding_patterns", false);
    let foreach_binding = g.nonterminal("foreach_binding", true);
    let keyed_foreach_binding = g.nonterminal("keyed_foreach_binding", true);
    let yield_statement = g.nonterminal("yield_statement", true);
    let label_statement = g.nonterminal("label_statement", true);
    let goto_statement = g.nonterminal("goto_statement", true);
    let switch_statement = g.nonterminal("switch_statement", true);
    let switch_cases = g.nonterminal("switch_cases", false);
    let switch_case = g.nonterminal("switch_case", true);
    let loop_control = g.nonterminal("loop_control_statement", true);
    let static_local = g.nonterminal("static_local_declaration", true);
    let static_variables = g.nonterminal("static_variables", false);
    let static_variable = g.nonterminal("static_variable", true);
    let expr = g.nonterminal("expression", true);
    let assign = g.nonterminal("assignment_expression", true);
    let cond = g.nonterminal("conditional_expression", true);
    let lor = g.nonterminal("logical_or_expression", true);
    let land = g.nonterminal("logical_and_expression", true);
    let equality = g.nonterminal("equality_expression", true);
    let bitwise_or = g.nonterminal("bitwise_or_expression", true);
    let bitwise_xor = g.nonterminal("bitwise_xor_expression", true);
    let bitwise_and = g.nonterminal("bitwise_and_expression", true);
    let compare = g.nonterminal("comparison_expression", true);
    let logical_not = g.nonterminal("logical_not_expression", true);
    let instanceof = g.nonterminal("instanceof_expression", true);
    let instanceof_member = g.nonterminal("instanceof_member_class", true);
    let additive = g.nonterminal("additive_expression", true);
    let multiplicative = g.nonterminal("multiplicative_expression", true);
    let unary = g.nonterminal("unary_expression", true);
    let power_expression = g.nonterminal("power_expression", true);
    let postfix = g.nonterminal("postfix_expression", true);
    let nullsafe_member_access = g.nonterminal("nullsafe_member_access", true);
    let primary = g.nonterminal("primary_expression", true);
    let qualified_object_creation = g.nonterminal("qualified_object_creation", true);
    let args = g.nonterminal("arguments", true);
    let exprs = g.nonterminal("expression_list", false);
    let argument_list = g.nonterminal("argument_list", false);
    let argument = g.nonterminal("argument", true);
    let array = g.nonterminal("array_literal", true);
    let array_entry = g.nonterminal("array_entry", true);
    let array_entries = g.nonterminal("array_entries", false);
    let trait_decl = g.nonterminal("trait_declaration", true);
    let trait_use = g.nonterminal("trait_use", true);
    let trait_adaptations = g.nonterminal("trait_adaptations", false);
    let trait_adaptation = g.nonterminal("trait_adaptation", true);
    let import = g.nonterminal("import_declaration", true);
    let import_kind = g.nonterminal("import_kind", false);
    let elseif_clauses = g.nonterminal("elseif_clauses", false);
    let elseif_clause = g.nonterminal("elseif_clause", false);
    let method_name = g.nonterminal("method_name", false);
    let member_name = g.nonterminal("member_name", false);
    let variable_name = g.nonterminal("variable_name", false);
    let attributes = g.nonterminal("attribute_groups", false);
    let attribute_group = g.nonterminal("attribute_group", true);
    let attribute_list = g.nonterminal("attribute_list", false);
    let attribute = g.nonterminal("attribute", true);
    let attribute_args = g.nonterminal("attribute_arguments", true);
    let attribute_arg_list = g.nonterminal("attribute_argument_list", false);
    let attribute_arg = g.nonterminal("attribute_argument", true);
    let catch_clauses = g.nonterminal("catch_clauses", false);
    let catch_clause = g.nonterminal("catch_clause", true);
    let match_arms = g.nonterminal("match_arms", false);
    let match_arm_list = g.nonterminal("match_arm_list", false);
    let match_arm = g.nonterminal("match_arm", true);
    let match_conditions = g.nonterminal("match_conditions", false);
    let dynamic_object_creation = g.nonterminal("dynamic_object_creation", true);
    let increment_expression = g.nonterminal("increment_expression", true);
    let increment_target = g.nonterminal("increment_target", true);
    let for_exprs = g.nonterminal("for_expression_list", false);
    let assigned_operand = g.nonterminal("assigned_operand", true);
    let omitted_assignment = g.nonterminal("leading_omitted_assignment", true);
    let omitted_pattern = g.nonterminal("leading_omitted_pattern", true);
    let leading_holes = g.nonterminal("leading_omitted_slots", false);
    let omitted_bindings = g.nonterminal("leading_omitted_bindings", false);
    let reference_assignment = g.nonterminal("reference_assignment", true);
    let assignment_operator = g.nonterminal("assignment_operator", true);
    let open_unary = g.nonterminal("assignment_unary_expression", true);
    let open_instanceof = g.nonterminal("assignment_instanceof_expression", true);
    let open_not = g.nonterminal("assignment_logical_not_expression", true);
    let open_mul = g.nonterminal("assignment_multiplicative_expression", true);
    let open_add = g.nonterminal("assignment_additive_expression", true);
    let open_compare = g.nonterminal("assignment_comparison_expression", true);
    let open_equality = g.nonterminal("assignment_equality_expression", true);
    let open_bitwise_or = g.nonterminal("assignment_bitwise_or_expression", true);
    let open_bitwise_xor = g.nonterminal("assignment_bitwise_xor_expression", true);
    let open_bitwise_and = g.nonterminal("assignment_bitwise_and_expression", true);
    let open_land = g.nonterminal("assignment_logical_and_expression", true);
    let open_lor = g.nonterminal("assignment_logical_or_expression", true);

    g.production(method_name, [identifier]);
    g.production(member_name, [method_name]);
    for token in [public_kw, protected_kw, private_kw] {
        g.production(member_name, [token]);
    }
    g.production(variable_name, [identifier]);
    for &keyword in &include_keywords {
        g.production(method_name, [keyword]);
        g.production(variable_name, [keyword]);
        g.production(include_expression, [keyword, assign]);
    }
    for token in kw.iter().copied().chain([
        clone_kw,
        object_kw,
        do_kw,
        insteadof_kw,
        yield_kw,
        from_kw,
        enum_kw,
        case_kw,
        switch_kw,
        break_kw,
        continue_kw,
        goto_kw,
        and_kw,
        or_kw,
        xor_kw,
        global_kw,
        print_kw,
        declare_kw,
        list_kw,
        endif_kw,
        endwhile_kw,
        endfor_kw,
        endforeach_kw,
        endswitch_kw,
        enddeclare_kw,
        integer_kw,
        boolean_kw,
        double_kw,
        real_kw,
        binary_kw,
        unset_kw,
    ]) {
        if ![public_kw, protected_kw, private_kw].contains(&token) {
            g.production(method_name, [token]);
        }
        g.production(variable_name, [token]);
    }

    g.production(document, [items, optional_close]);
    g.production(optional_close, []);
    g.production(items, []);
    g.production(items, [items, item]);
    g.production(php_open_tag, [open, tag_boundary]);
    g.production(php_prefix, [open]);
    g.production(php_close_tag, [close]);
    g.production(close_terminator, [close]);
    for token in [inline_chunk, inline_less, invalid_tag_suffix] {
        g.production(inline_text, [token]);
    }
    for node in [php_open_tag, php_prefix, php_close_tag, inline_text] {
        g.production(item, [node]);
    }
    g.production(item, [function]);
    g.production(item, [attributes, function]);
    g.production(item, [class]);
    g.production(item, [attributes, class]);
    g.production(item, [enum_declaration]);
    g.production(item, [attributes, enum_declaration]);
    g.production(item, [interface]);
    g.production(item, [attributes, interface]);
    g.production(item, [trait_decl]);
    g.production(item, [attributes, trait_decl]);
    let const_decl_list = g.nonterminal("const_declaration_list", false);
    let const_decl_item = g.nonterminal("const_declaration_item", false);
    g.production(const_decl_list, [const_decl_item]);
    g.production(const_decl_list, [const_decl_list, comma, const_decl_item]);
    g.production(const_decl_item, [member_name, eq, expr]);
    g.production(item, [const_kw, const_decl_list, semi]);
    g.production(item, [attributes, const_kw, const_decl_list, semi]);
    g.production(item, [import]);
    g.production(item, [namespace_kw, name, semi]);
    g.production(item, [namespace_kw, name, lb, items, rb]);
    g.production(item, [namespace_kw, lb, items, rb]);
    g.production(import_kind, []);
    g.production(import_kind, [function_kw]);
    g.production(import_kind, [const_kw]);
    let import_entry = g.nonterminal("import_entry", false);
    let import_entries = g.nonterminal("import_entries", false);
    let import_target = g.nonterminal("import_target", false);
    let import_target_tail = g.nonterminal("import_target_tail", false);
    let group_import_list = g.nonterminal("group_import_list", false);
    let group_import_item = g.nonterminal("group_import_item", false);
    g.production(import_entry, [class_name]);
    g.production(import_entry, [class_name, as_kw, identifier]);
    g.production(import_entries, [import_entry]);
    g.production(import_entries, [import_entries, comma, import_entry]);
    g.production(group_import_list, [group_import_item]);
    g.production(
        group_import_list,
        [group_import_list, comma, group_import_item],
    );
    g.production(group_import_list, [group_import_list, comma]);
    g.production(group_import_item, [import_kind, name]);
    g.production(group_import_item, [import_kind, name, as_kw, identifier]);
    g.production(import_target, [identifier, import_target_tail]);
    g.production(
        import_target,
        [namespace_separator, identifier, import_target_tail],
    );
    g.production(import_target_tail, []);
    g.production(import_target_tail, [as_kw, identifier]);
    g.production(import_target_tail, [comma, import_entries]);
    g.production(
        import_target_tail,
        [as_kw, identifier, comma, import_entries],
    );
    g.production(
        import_target_tail,
        [namespace_separator, member_name, import_target_tail],
    );
    g.production(
        import_target_tail,
        [namespace_separator, lb, group_import_list, rb],
    );
    g.production(import, [use_kw, import_kind, import_target, semi]);
    g.production(item, [stmt]);
    let function_name = g.nonterminal("function_name", false);
    let soft_keywords = [
        readonly_kw,
        object_kw,
        enum_kw,
        from_kw,
        int_kw,
        float_kw,
        string_kw,
        bool_kw,
        void_kw,
        integer_kw,
        boolean_kw,
        double_kw,
        real_kw,
        binary_kw,
    ];
    g.production(function_name, [identifier]);
    for token in soft_keywords {
        g.production(function_name, [token]);
    }
    g.production(
        function,
        [function_kw, function_name, lp, params, rp, block],
    );
    g.production(
        function,
        [
            function_kw,
            function_name,
            lp,
            params,
            rp,
            colon,
            return_ty,
            block,
        ],
    );
    for return_type in [vec![], vec![colon, return_ty]] {
        let mut signature = vec![function_kw, amp, function_name, lp, params, rp];
        signature.extend(return_type);
        signature.push(block);
        g.production(function, signature);
    }
    g.production(enum_type, [colon, int_kw]);
    g.production(enum_type, [colon, string_kw]);
    for backing in [vec![], vec![enum_type]] {
        for interfaces in [vec![], vec![implements_kw, name_list]] {
            let mut declaration = vec![enum_kw, identifier];
            declaration.extend_from_slice(&backing);
            declaration.extend_from_slice(&interfaces);
            declaration.extend([lb, enum_members, rb]);
            g.production(enum_declaration, declaration);
        }
    }
    g.production(enum_members, []);
    g.production(enum_members, [enum_members, enum_member]);
    g.production(enum_member, [enum_case]);
    g.production(enum_member, [attributes, enum_case]);
    g.production(enum_member, [method]);
    g.production(enum_member, [attributes, method]);
    g.production(enum_member, [trait_use]);
    g.production(enum_member, [modifiers, const_kw, const_decl_list, semi]);
    g.production(
        enum_member,
        [attributes, modifiers, const_kw, const_decl_list, semi],
    );
    g.production(
        enum_member,
        [modifiers, const_kw, ty, const_decl_list, semi],
    );
    g.production(
        enum_member,
        [attributes, modifiers, const_kw, ty, const_decl_list, semi],
    );
    g.production(enum_case, [case_kw, member_name, semi]);
    g.production(enum_case, [case_kw, member_name, eq, expr, semi]);
    for modifiers in [
        vec![],
        vec![abstract_kw],
        vec![final_kw],
        vec![readonly_kw],
        vec![abstract_kw, readonly_kw],
        vec![readonly_kw, abstract_kw],
        vec![final_kw, readonly_kw],
        vec![readonly_kw, final_kw],
    ] {
        for base in [vec![], vec![extends_kw, class_name]] {
            for interfaces in [vec![], vec![implements_kw, name_list]] {
                let mut declaration = modifiers.clone();
                declaration.extend([class_kw, identifier]);
                declaration.extend_from_slice(&base);
                declaration.extend_from_slice(&interfaces);
                declaration.extend([lb, members, rb]);
                g.production(class, declaration);
            }
        }
    }
    g.production(interface, [interface_kw, identifier, lb, members, rb]);
    g.production(
        interface,
        [
            interface_kw,
            identifier,
            extends_kw,
            name_list,
            lb,
            members,
            rb,
        ],
    );
    g.production(name, [identifier, name_tail]);
    g.production(name_tail, []);
    g.production(name_tail, [name_tail, namespace_separator, member_name]);
    g.production(class_name, [name]);
    g.production(class_name, [namespace_separator, name]);
    g.production(class_name, [namespace_kw, namespace_separator, name]);
    g.production(name_list, [class_name]);
    g.production(name_list, [name_list, comma, class_name]);
    g.production(members, []);
    g.production(members, [members, member]);
    g.production(member, [method]);
    g.production(member, [attributes, method]);
    g.production(member, [property]);
    g.production(member, [attributes, property]);
    g.production(member, [modifiers, const_kw, const_decl_list, semi]);
    g.production(
        member,
        [attributes, modifiers, const_kw, const_decl_list, semi],
    );
    g.production(member, [modifiers, const_kw, ty, const_decl_list, semi]);
    g.production(
        member,
        [attributes, modifiers, const_kw, ty, const_decl_list, semi],
    );
    g.production(member, [trait_use]);
    let trait_members = g.nonterminal("trait_members", false);
    let trait_member = g.nonterminal("trait_member", false);
    let trait_method = g.nonterminal("trait_method_declaration", false);
    g.production(trait_members, []);
    g.production(trait_members, [trait_members, trait_member]);
    g.production(trait_member, [member]);
    g.production(trait_member, [trait_method]);
    g.production(trait_member, [attributes, trait_method]);
    g.production(trait_decl, [trait_kw, identifier, lb, trait_members, rb]);
    g.production(trait_use, [use_kw, name_list, semi]);
    g.production(trait_use, [use_kw, name_list, lb, trait_adaptations, rb]);
    g.production(trait_use, [use_kw, name_list, lb, rb]);
    g.production(trait_adaptations, [trait_adaptation]);
    g.production(trait_adaptations, [trait_adaptations, trait_adaptation]);
    g.production(trait_adaptation, [method_name, as_kw, method_name, semi]);
    g.production(trait_adaptation, [method_name, as_kw, public_kw, semi]);
    g.production(trait_adaptation, [method_name, as_kw, protected_kw, semi]);
    g.production(trait_adaptation, [method_name, as_kw, private_kw, semi]);
    g.production(
        trait_adaptation,
        [name, scope, method_name, insteadof_kw, name_list, semi],
    );
    for modifier in [public_kw, protected_kw, private_kw] {
        g.production(
            trait_adaptation,
            [method_name, as_kw, modifier, method_name, semi],
        );
        g.production(
            trait_adaptation,
            [name, scope, method_name, as_kw, modifier, semi],
        );
        g.production(
            trait_adaptation,
            [name, scope, method_name, as_kw, modifier, method_name, semi],
        );
    }
    g.production(
        trait_adaptation,
        [name, scope, method_name, as_kw, method_name, semi],
    );
    g.production(attributes, [attribute_group]);
    g.production(attributes, [attributes, attribute_group]);
    g.production(attribute_group, [attribute_start, attribute_list, rs]);
    g.production(attribute_list, [attribute]);
    g.production(attribute_list, [attribute_list, comma, attribute]);
    g.production(attribute_list, [attribute_list, comma]);
    g.production(attribute, [class_name]);
    g.production(attribute, [class_name, attribute_args]);
    g.production(attribute_args, [lp, rp]);
    g.production(attribute_args, [lp, ellipsis, rp]);
    g.production(attribute_args, [lp, attribute_arg_list, rp]);
    g.production(attribute_arg_list, [attribute_arg]);
    g.production(
        attribute_arg_list,
        [attribute_arg_list, comma, attribute_arg],
    );
    g.production(attribute_arg_list, [attribute_arg_list, comma]);
    g.production(attribute_arg, [expr]);
    g.production(attribute_arg, [member_name, colon, expr]);
    let shared_mod_item = g.nonterminal("shared_modifier_item", false);
    let non_abstract_mod_item = g.nonterminal("non_abstract_modifier_item", false);
    let shared_mods = g.nonterminal("shared_modifiers", false);
    let any_mod_item = g.nonterminal("any_modifier_item", false);
    let any_mods = g.nonterminal("any_modifiers", false);
    let abstract_modifiers = g.nonterminal("abstract_method_modifiers", false);
    let trait_abstract_modifiers = g.nonterminal("trait_abstract_method_modifiers", false);
    g.production(visibility, []);
    for v in [public_kw, protected_kw, private_kw] {
        g.production(visibility, [v]);
        g.production(any_mod_item, [v]);
    }
    for m in [static_kw, readonly_kw, final_kw, asymmetric_vis] {
        g.production(any_mod_item, [m]);
    }
    for m in [
        public_kw,
        protected_kw,
        static_kw,
        readonly_kw,
        asymmetric_vis,
    ] {
        g.production(shared_mod_item, [m]);
    }
    for m in [private_kw, final_kw] {
        g.production(non_abstract_mod_item, [m]);
    }
    g.production(shared_mods, []);
    g.production(shared_mods, [shared_mods, shared_mod_item]);
    g.production(any_mods, []);
    g.production(any_mods, [any_mods, any_mod_item]);
    g.production(modifiers, [shared_mods]);
    g.production(modifiers, [shared_mods, non_abstract_mod_item, any_mods]);
    g.production(abstract_modifiers, [shared_mods, abstract_kw, shared_mods]);
    g.production(
        trait_abstract_modifiers,
        [
            shared_mods,
            abstract_kw,
            shared_mods,
            private_kw,
            shared_mods,
        ],
    );
    let opt_amp = g.nonterminal("optional_reference", false);
    g.production(opt_amp, []);
    g.production(opt_amp, [amp]);
    let opt_return_ty = g.nonterminal("optional_return_type", false);
    g.production(opt_return_ty, []);
    g.production(opt_return_ty, [colon, return_ty]);
    g.production(
        method,
        [
            modifiers,
            function_kw,
            opt_amp,
            member_name,
            lp,
            params,
            rp,
            opt_return_ty,
            block,
        ],
    );
    g.production(
        method,
        [
            modifiers,
            function_kw,
            opt_amp,
            member_name,
            lp,
            params,
            rp,
            opt_return_ty,
            semi,
        ],
    );
    g.production(
        method,
        [
            abstract_modifiers,
            function_kw,
            opt_amp,
            member_name,
            lp,
            params,
            rp,
            opt_return_ty,
            semi,
        ],
    );
    g.production(
        trait_method,
        [
            trait_abstract_modifiers,
            function_kw,
            opt_amp,
            member_name,
            lp,
            params,
            rp,
            opt_return_ty,
            semi,
        ],
    );
    let property_hooks = g.nonterminal("property_hooks", true);
    let property_hook_list = g.nonterminal("property_hook_list", false);
    let property_hook = g.nonterminal("property_hook", true);
    let property_hook_head = g.nonterminal("property_hook_head", false);
    let property_hook_body = g.nonterminal("property_hook_body", false);
    g.production(property_hooks, [lb, property_hook_list, rb]);
    g.production(property_hook_list, [property_hook]);
    g.production(property_hook_list, [property_hook_list, property_hook]);
    g.production(property_hook, [property_hook_head, property_hook_body]);
    g.production(
        property_hook,
        [attributes, property_hook_head, property_hook_body],
    );
    for fin in [vec![], vec![final_kw]] {
        for rf in [vec![], vec![amp]] {
            for prm in [vec![], vec![lp, params, rp]] {
                let mut h = fin.clone();
                h.extend_from_slice(&rf);
                h.push(identifier);
                h.extend_from_slice(&prm);
                g.production(property_hook_head, h);
            }
        }
    }
    g.production(property_hook_body, [semi]);
    g.production(property_hook_body, [fat_arrow, expr, semi]);
    g.production(property_hook_body, [block]);
    let prop_decls = g.nonterminal("property_declarations", false);
    let prop_decl = g.nonterminal("property_declaration_item", false);
    g.production(prop_decls, [prop_decl]);
    g.production(prop_decls, [prop_decls, comma, prop_decl]);
    g.production(prop_decl, [dollar, variable_name]);
    g.production(prop_decl, [dollar, variable_name, eq, expr]);
    g.production(property, [modifiers, prop_decls, semi]);
    g.production(property, [modifiers, ty, prop_decls, semi]);
    g.production(property, [modifiers, prop_decl, property_hooks]);
    g.production(property, [modifiers, ty, prop_decl, property_hooks]);
    g.production(property, [abstract_modifiers, prop_decl, property_hooks]);
    g.production(
        property,
        [abstract_modifiers, ty, prop_decl, property_hooks],
    );
    g.production(params, []);
    g.production(params, [plist]);
    g.production(plist, [param]);
    g.production(plist, [plist, comma, param]);
    g.production(plist, [plist, comma]);
    g.production(param, [param_core]);
    g.production(param, [attributes, param_core]);
    let param_var = g.nonterminal("parameter_variable", false);
    let param_ref_var = g.nonterminal("parameter_ref_variable", false);
    let param_after_class = g.nonterminal("parameter_after_class", false);
    let param_after_class_amp = g.nonterminal("parameter_after_class_amp", false);
    let non_class_atomic_ty = g.nonterminal("non_class_atomic_type", false);
    let param_modifiers = g.nonterminal("parameter_modifiers", false);
    let param_non_ro_mod = g.nonterminal("parameter_non_readonly_modifier", false);
    let param_non_ro_mods = g.nonterminal("parameter_non_readonly_modifiers", false);
    let param_ending = g.nonterminal("parameter_ending", false);
    g.production(param_ending, []);
    g.production(param_ending, [eq, expr]);
    g.production(param_ending, [property_hooks]);
    g.production(param_ending, [eq, expr, property_hooks]);
    g.production(param_var, [dollar, variable_name, param_ending]);
    g.production(param_var, [ellipsis, dollar, variable_name]);
    g.production(param_ref_var, [param_var]);
    g.production(param_ref_var, [amp, param_var]);
    g.production(param_after_class, [param_var]);
    g.production(
        param_after_class,
        [pipe, atomic_ty, type_tail, param_ref_var],
    );
    g.production(param_after_class, [amp, param_after_class_amp]);
    g.production(param_after_class_amp, [param_var]);
    g.production(param_after_class_amp, [class_name, param_after_class]);
    for v in [
        public_kw,
        protected_kw,
        private_kw,
        asymmetric_vis,
        final_kw,
    ] {
        g.production(param_non_ro_mod, [v]);
    }
    g.production(param_non_ro_mods, [param_non_ro_mod]);
    g.production(param_non_ro_mods, [param_non_ro_mods, param_non_ro_mod]);
    g.production(param_modifiers, [param_non_ro_mods]);
    g.production(param_modifiers, [readonly_kw]);
    g.production(param_modifiers, [readonly_kw, param_non_ro_mods]);
    g.production(param_modifiers, [param_non_ro_mods, readonly_kw]);
    g.production(
        param_modifiers,
        [param_non_ro_mods, readonly_kw, param_non_ro_mods],
    );
    g.production(param_core, [param_ref_var]);
    g.production(param_core, [non_class_atomic_ty, type_tail, param_ref_var]);
    g.production(param_core, [question, atomic_ty, type_tail, param_ref_var]);
    g.production(param_core, [class_name, param_after_class]);
    g.production(param_core, [param_modifiers, param_ref_var]);
    g.production(
        param_core,
        [
            param_modifiers,
            non_class_atomic_ty,
            type_tail,
            param_ref_var,
        ],
    );
    g.production(
        param_core,
        [
            param_modifiers,
            question,
            atomic_ty,
            type_tail,
            param_ref_var,
        ],
    );
    g.production(param_core, [param_modifiers, class_name, param_after_class]);
    for t in [
        int_kw, float_kw, string_kw, bool_kw, void_kw, array_kw, null_kw, object_kw, false_kw,
        true_kw,
    ] {
        g.production(non_class_atomic_ty, [t]);
    }
    g.production(non_class_atomic_ty, [lp, intersection_ty, rp]);
    g.production(atomic_ty, [non_class_atomic_ty]);
    g.production(atomic_ty, [class_name]);
    g.production(ty, [atomic_ty, type_tail]);
    g.production(ty, [question, atomic_ty, type_tail]);
    g.production(ty, [intersection_ty]);
    g.production(type_tail, []);
    g.production(type_tail, [pipe, atomic_ty, type_tail]);
    g.production(type_tail, [pipe, static_kw, type_tail]);
    g.production(return_ty, [ty]);
    g.production(return_ty, [static_kw]);
    g.production(return_ty, [question, static_kw]);
    g.production(return_ty, [static_kw, pipe, ty]);
    g.production(intersection_ty, [class_name, amp, class_name]);
    g.production(intersection_ty, [intersection_ty, amp, class_name]);
    g.production(block, [lb, items, rb]);
    g.production(stmt, [block]);
    g.production(stmt, [yield_statement]);
    g.production(stmt, [label_statement]);
    g.production(stmt, [goto_statement]);
    g.production(label_statement, [identifier, colon]);
    g.production(goto_statement, [goto_kw, identifier, semi]);
    g.production(yield_statement, [yield_kw, semi]);
    g.production(yield_statement, [yield_kw, expr, semi]);
    g.production(yield_statement, [yield_kw, expr, fat_arrow, expr, semi]);
    g.production(yield_statement, [yield_kw, from_kw, expr, semi]);
    g.production(stmt, [expr, semi]);
    g.production(stmt, [return_kw, semi]);
    g.production(stmt, [return_kw, expr, semi]);
    g.production(stmt, [echo_kw, exprs, semi]);
    g.production(stmt, [expr, close_terminator]);
    g.production(stmt, [return_kw, close_terminator]);
    g.production(stmt, [return_kw, expr, close_terminator]);
    g.production(stmt, [echo_kw, exprs, close_terminator]);
    g.production(stmt, [short_echo]);
    g.production(short_echo, [echo_open, exprs, semi]);
    g.production(short_echo, [echo_open, exprs, close_terminator]);
    g.production(stmt, [static_local]);
    g.production(static_local, [static_kw, static_variables, semi]);
    g.production(static_variables, [static_variable]);
    g.production(static_variables, [static_variables, comma, static_variable]);
    g.production(static_variable, [dollar, variable_name]);
    g.production(static_variable, [dollar, variable_name, eq, expr]);
    g.production(stmt, [semi]);
    let global_vars = g.nonterminal("global_variables", false);
    let global_var = g.nonterminal("global_variable", false);
    g.production(stmt, [global_kw, global_vars, semi]);
    g.production(global_vars, [global_var]);
    g.production(global_vars, [global_vars, comma, global_var]);
    g.production(global_var, [dollar, variable_name]);
    g.production(global_var, [dollar, dollar, variable_name]);
    g.production(global_var, [dollar, lb, expr, rb]);
    let declare_dirs = g.nonterminal("declare_directives", false);
    let declare_dir = g.nonterminal("declare_directive", false);
    g.production(declare_dirs, [declare_dir]);
    g.production(declare_dirs, [declare_dirs, comma, declare_dir]);
    g.production(declare_dir, [identifier, eq, expr]);
    g.production(stmt, [declare_kw, lp, declare_dirs, rp, semi]);
    g.production(stmt, [declare_kw, lp, declare_dirs, rp, block]);
    g.production(
        stmt,
        [
            declare_kw,
            lp,
            declare_dirs,
            rp,
            colon,
            items,
            enddeclare_kw,
            semi,
        ],
    );
    g.production(stmt, [loop_control]);
    for keyword in [break_kw, continue_kw] {
        g.production(loop_control, [keyword, semi]);
        g.production(loop_control, [keyword, close_terminator]);
        g.production(loop_control, [keyword, integer, semi]);
        g.production(loop_control, [keyword, lp, integer, rp, semi]);
    }
    g.production(stmt, [switch_statement]);
    g.production(
        switch_statement,
        [switch_kw, lp, expr, rp, lb, switch_cases, rb],
    );
    g.production(
        switch_statement,
        [
            switch_kw,
            lp,
            expr,
            rp,
            colon,
            switch_cases,
            endswitch_kw,
            semi,
        ],
    );
    g.production(
        switch_statement,
        [
            switch_kw,
            lp,
            expr,
            rp,
            colon,
            switch_cases,
            endswitch_kw,
            close_terminator,
        ],
    );
    g.production(switch_cases, []);
    g.production(switch_cases, [switch_cases, switch_case]);
    for separator in [colon, semi] {
        g.production(switch_case, [case_kw, expr, separator, items]);
        g.production(switch_case, [default_kw, separator, items]);
    }
    g.production(stmt, [try_kw, block, catch_clauses]);
    g.production(stmt, [try_kw, block, finally_kw, block]);
    g.production(stmt, [try_kw, block, catch_clauses, finally_kw, block]);
    g.production(catch_clauses, [catch_clause]);
    g.production(catch_clauses, [catch_clauses, catch_clause]);
    g.production(
        catch_clause,
        [catch_kw, lp, ty, dollar, variable_name, rp, block],
    );
    g.production(catch_clause, [catch_kw, lp, ty, rp, block]);
    let alt_elseif_clauses = g.nonterminal("alt_elseif_clauses", false);
    let alt_elseif_clause = g.nonterminal("alt_elseif_clause", false);
    g.production(alt_elseif_clauses, []);
    g.production(alt_elseif_clauses, [alt_elseif_clauses, alt_elseif_clause]);
    g.production(alt_elseif_clause, [elseif_kw, lp, expr, rp, colon, items]);
    let alt_end = g.nonterminal("alt_control_end", false);
    g.production(alt_end, [semi]);
    g.production(alt_end, [close_terminator]);
    g.production(
        stmt,
        [
            if_kw,
            lp,
            expr,
            rp,
            colon,
            items,
            alt_elseif_clauses,
            endif_kw,
            alt_end,
        ],
    );
    g.production(
        stmt,
        [
            if_kw,
            lp,
            expr,
            rp,
            colon,
            items,
            alt_elseif_clauses,
            else_kw,
            colon,
            items,
            endif_kw,
            alt_end,
        ],
    );
    g.production(
        stmt,
        [while_kw, lp, expr, rp, colon, items, endwhile_kw, alt_end],
    );
    g.production(
        stmt,
        [
            for_kw, lp, for_exprs, semi, for_exprs, semi, for_exprs, rp, colon, items, endfor_kw,
            alt_end,
        ],
    );
    let non_if_stmt = g.nonterminal("non_if_statement", false);
    let matched_if = g.nonterminal("matched_if_statement", false);
    let matched_if_only = g.nonterminal("matched_if_only", false);
    let unmatched_if = g.nonterminal("unmatched_if_statement", false);
    g.production(matched_if, [block]);
    g.production(matched_if, [non_if_stmt]);
    g.production(matched_if, [matched_if_only]);
    let p_matched_if_else = g.production_id(
        matched_if_only,
        [if_kw, lp, expr, rp, matched_if, else_kw, matched_if],
    );
    let p_matched_if_elseif_else = g.production_id(
        matched_if_only,
        [
            if_kw,
            lp,
            expr,
            rp,
            matched_if,
            elseif_clauses,
            else_kw,
            matched_if,
        ],
    );
    let p_unmatched_if_base = g.production_id(unmatched_if, [if_kw, lp, expr, rp, matched_if]);
    g.production(unmatched_if, [if_kw, lp, expr, rp, unmatched_if]);
    let p_unmatched_if_else = g.production_id(
        unmatched_if,
        [if_kw, lp, expr, rp, matched_if, else_kw, unmatched_if],
    );
    let p_unmatched_if_elseif = g.production_id(
        unmatched_if,
        [if_kw, lp, expr, rp, matched_if, elseif_clauses],
    );
    let p_unmatched_if_elseif_else = g.production_id(
        unmatched_if,
        [
            if_kw,
            lp,
            expr,
            rp,
            matched_if,
            elseif_clauses,
            else_kw,
            unmatched_if,
        ],
    );
    // Dangling else inside alternative-syntax `if (...): ... else: ... endif;`
    // matches PHP's zend_language_parser.y: always shift `else` onto the inner `if`.
    g.commit_shift(p_unmatched_if_base, p_matched_if_else, else_kw);
    g.commit_shift(p_unmatched_if_base, p_unmatched_if_else, else_kw);
    g.commit_shift(p_unmatched_if_elseif, p_matched_if_elseif_else, else_kw);
    g.commit_shift(p_unmatched_if_elseif, p_unmatched_if_elseif_else, else_kw);
    g.production(stmt, [matched_if_only]);
    g.production(stmt, [unmatched_if]);
    g.production(non_if_stmt, [semi]);
    g.production(non_if_stmt, [expr, semi]);
    g.production(non_if_stmt, [return_kw, semi]);
    g.production(non_if_stmt, [return_kw, expr, semi]);
    g.production(non_if_stmt, [echo_kw, exprs, semi]);
    g.production(non_if_stmt, [loop_control]);
    g.production(non_if_stmt, [goto_statement]);
    g.production(elseif_clauses, [elseif_clause]);
    g.production(elseif_clauses, [elseif_clauses, elseif_clause]);
    let p_elseif = g.production_id(elseif_clause, [elseif_kw, lp, expr, rp, matched_if]);
    g.commit_shift(p_unmatched_if_base, p_elseif, elseif_kw);
    g.commit_shift(p_unmatched_if_elseif, p_elseif, elseif_kw);
    g.production(stmt, [while_kw, lp, expr, rp, stmt]);
    g.production(stmt, [do_kw, stmt, while_kw, lp, expr, rp, semi]);
    g.production(for_exprs, []);
    g.production(for_exprs, [exprs]);
    g.production(
        stmt,
        [
            for_kw, lp, for_exprs, semi, for_exprs, semi, for_exprs, rp, stmt,
        ],
    );
    let foreach_head = g.nonterminal("foreach_head", false);
    let foreach_target = g.nonterminal("foreach_target", false);
    g.production(foreach_target, [dollar, variable_name]);
    g.production(foreach_target, [dollar, dollar, variable_name]);
    g.production(foreach_target, [dollar, lb, expr, rb]);
    g.production(foreach_target, [foreach_target, arrow, member_name]);
    g.production(
        foreach_target,
        [foreach_target, arrow, dollar, variable_name],
    );
    g.production(foreach_target, [foreach_target, arrow, lb, expr, rb]);
    g.production(foreach_target, [foreach_target, ls, expr, rs]);
    g.production(foreach_target, [foreach_target, ls, rs]);
    g.production(foreach_target, [class_name, scope, dollar, variable_name]);
    g.production(foreach_target, [static_kw, scope, dollar, variable_name]);
    g.production(
        foreach_head,
        [foreach_kw, lp, expr, as_kw, foreach_target, rp],
    );
    g.production(
        foreach_head,
        [foreach_kw, lp, expr, as_kw, amp, foreach_target, rp],
    );
    g.production(
        foreach_head,
        [
            foreach_kw,
            lp,
            expr,
            as_kw,
            foreach_target,
            fat_arrow,
            foreach_target,
            rp,
        ],
    );
    g.production(
        foreach_head,
        [
            foreach_kw,
            lp,
            expr,
            as_kw,
            foreach_target,
            fat_arrow,
            amp,
            foreach_target,
            rp,
        ],
    );
    g.production(
        foreach_head,
        [foreach_kw, lp, expr, as_kw, foreach_pattern, rp],
    );
    g.production(
        foreach_head,
        [
            foreach_kw,
            lp,
            expr,
            as_kw,
            foreach_target,
            fat_arrow,
            foreach_pattern,
            rp,
        ],
    );
    g.production(stmt, [foreach_head, stmt]);
    for end_tok in [semi, close_terminator] {
        g.production(stmt, [foreach_head, colon, items, endforeach_kw, end_tok]);
    }
    let low_or = g.nonterminal("low_logical_or_expression", false);
    let low_xor = g.nonterminal("low_logical_xor_expression", false);
    let low_and = g.nonterminal("low_logical_and_expression", false);
    g.production(expr, [low_or]);
    g.production(low_or, [low_xor]);
    g.production(low_or, [low_or, or_kw, low_xor]);
    g.production(low_xor, [low_and]);
    g.production(low_xor, [low_xor, xor_kw, low_and]);
    g.production(low_and, [assign]);
    g.production(low_and, [low_and, and_kw, assign]);
    g.production(dq_part, [dq_dollar_brace, expr, rb]);
    g.production(heredoc_interpolation, [heredoc_dollar_brace, expr, rb]);
    let foreach_opt_binding = g.nonterminal("foreach_optional_binding", false);
    g.production(foreach_pattern, [ls, foreach_patterns, rs]);
    g.production(foreach_pattern, [list_kw, lp, foreach_patterns, rp]);
    g.production(foreach_patterns, [foreach_opt_binding]);
    g.production(
        foreach_patterns,
        [foreach_patterns, comma, foreach_opt_binding],
    );
    g.production(foreach_opt_binding, []);
    g.production(foreach_opt_binding, [foreach_binding]);
    g.production(foreach_binding, [dollar, variable_name]);
    g.production(foreach_binding, [amp, dollar, variable_name]);
    g.production(foreach_binding, [foreach_pattern]);
    g.production(foreach_binding, [keyed_foreach_binding]);
    for key in [single, double, integer] {
        g.production(
            keyed_foreach_binding,
            [key, fat_arrow, dollar, variable_name],
        );
        g.production(
            keyed_foreach_binding,
            [key, fat_arrow, amp, dollar, variable_name],
        );
        g.production(keyed_foreach_binding, [key, fat_arrow, foreach_pattern]);
    }
    g.production(assign, [cond]);
    g.production(assign, [omitted_assignment]);
    g.production(omitted_assignment, [omitted_pattern, eq, assign]);
    g.production(omitted_pattern, [ls, leading_holes, omitted_bindings, rs]);
    g.production(leading_holes, [comma]);
    g.production(leading_holes, [leading_holes, comma]);
    g.production(omitted_bindings, [postfix]);
    g.production(omitted_bindings, [amp, postfix]);
    g.production(omitted_bindings, [omitted_pattern]);
    g.production(omitted_bindings, [omitted_bindings, comma]);
    g.production(omitted_bindings, [omitted_bindings, comma, postfix]);
    g.production(omitted_bindings, [omitted_bindings, comma, amp, postfix]);
    g.production(omitted_bindings, [omitted_bindings, comma, omitted_pattern]);
    g.production(assigned_operand, [postfix, assignment_operator, assign]);
    g.production(
        assigned_operand,
        [postfix, assignment_operator, yield_from_expression],
    );
    g.production(assigned_operand, [postfix, assignment_operator, yield_kw]);
    let p_assign_yield = g.production_id(
        assigned_operand,
        [postfix, assignment_operator, yield_kw, assign],
    );
    let p_assign_yield_kv = g.production_id(
        assigned_operand,
        [
            postfix,
            assignment_operator,
            yield_kw,
            assign,
            fat_arrow,
            assign,
        ],
    );
    g.commit_shift(p_assign_yield, p_assign_yield_kv, fat_arrow);
    g.production(assigned_operand, [reference_assignment]);
    g.production(assigned_operand, [include_expression]);
    g.production(assigned_operand, [throw_expression]);
    g.production(assigned_operand, [print_kw, assign]);
    g.production(throw_expression, [throw_kw, assign]);
    g.production(reference_assignment, [postfix, eq, amp, increment_target]);
    g.production(reference_assignment, [postfix, eq, amp, postfix, args]);
    g.production(reference_assignment, [postfix, eq, amp, postfix, ls, rs]);
    g.production(reference_assignment, [postfix, eq, amp, new_kw, name]);
    g.production(
        reference_assignment,
        [postfix, eq, amp, qualified_object_creation],
    );
    g.production(
        reference_assignment,
        [postfix, eq, amp, dynamic_object_creation],
    );
    for op in [
        eq,
        add_eq,
        sub_eq,
        coalesce_eq,
        concat_eq,
        mul_eq,
        div_eq,
        rem_eq,
        and_eq,
        or_eq,
        xor_eq,
        power_eq,
        shl_eq,
        shr_eq,
    ] {
        g.production(assignment_operator, [op]);
    }
    let cast_type = g.nonterminal("cast_type", false);
    for cast in [
        int_kw, integer_kw, float_kw, double_kw, real_kw, string_kw, binary_kw, bool_kw,
        boolean_kw, array_kw, object_kw, unset_kw,
    ] {
        g.production(cast_type, [cast]);
    }
    // These rules carry an assignment only through the rightmost operand.
    let clone_postfix = g.nonterminal("clone_postfix_expression", false);
    let clone_open_unary = g.nonterminal("clone_open_unary", false);
    g.production(
        clone_open_unary,
        [clone_postfix, assignment_operator, assign],
    );
    g.production(clone_open_unary, [clone_postfix, eq, amp, increment_target]);
    g.production(open_unary, [assigned_operand]);
    g.production(open_unary, [postfix, power, open_unary]);
    g.production(open_unary, [clone_kw, clone_open_unary]);
    for op in [plus, minus, at, tilde] {
        g.production(open_unary, [op, open_unary]);
    }
    g.production(open_unary, [lp, cast_type, rp, open_unary]);
    g.production(open_instanceof, [open_unary]);
    g.production(open_not, [open_instanceof]);
    g.production(open_not, [bang, open_not]);
    g.production(open_not, [lp, cast_type, rp, bang, open_not]);
    for op in [plus, minus, at, tilde] {
        g.production(open_not, [op, bang, open_not]);
    }
    let open_shift = g.nonterminal("assignment_shift_expression", false);
    let shift = g.nonterminal("shift_expression", false);
    let pipe_expr = g.nonterminal("pipe_expression", false);
    let open_pipe = g.nonterminal("assignment_pipe_expression", false);
    for (open, closed, next, operators) in [
        (
            open_mul,
            multiplicative,
            open_not,
            &[star, slash, percent][..],
        ),
        (open_add, additive, open_mul, &[plus, minus, dot][..]),
        (open_shift, shift, open_add, &[shl, shr][..]),
        (open_compare, compare, open_shift, &[lt, gt, le, ge][..]),
        (
            open_equality,
            equality,
            open_compare,
            &[eqeq, ne, strict_eq, strict_ne, spaceship][..],
        ),
        (open_bitwise_and, bitwise_and, open_equality, &[amp][..]),
        (
            open_bitwise_xor,
            bitwise_xor,
            open_bitwise_and,
            &[caret][..],
        ),
        (open_bitwise_or, bitwise_or, open_bitwise_xor, &[pipe][..]),
        (open_land, land, open_bitwise_or, &[andand][..]),
        (open_lor, lor, open_land, &[oror][..]),
        (open_pipe, pipe_expr, open_lor, &[pipe_op][..]),
    ] {
        g.production(open, [next]);
        for op in operators {
            g.production(open, [closed, *op, next]);
        }
    }
    for op in [eqeq, ne, strict_eq, strict_ne] {
        g.production(open_equality, [equality, op, yield_kw]);
        g.production(open_equality, [equality, op, yield_kw, assign]);
        g.production(open_equality, [equality, op, yield_from_expression]);
    }
    g.production(assign, [open_pipe]);
    g.production(assign, [arrow_function]);
    g.production(arrow_body, [assign]);
    g.production(arrow_body, [yield_from_expression]);
    g.production(arrow_body, [yield_kw]);
    let p_arrow_yield = g.production_id(arrow_body, [yield_kw, assign]);
    let p_arrow_yield_kv = g.production_id(arrow_body, [yield_kw, assign, fat_arrow, assign]);
    g.commit_shift(p_arrow_yield, p_arrow_yield_kv, fat_arrow);
    g.production(yield_from_expression, [yield_kw, from_kw, assign]);
    let open_coalesce = g.nonterminal("open_coalesce_expression", false);
    g.production(open_coalesce, [open_pipe]);
    g.production(open_coalesce, [arrow_function]);
    g.production(open_coalesce, [pipe_expr, coalesce, open_coalesce]);
    g.production(assign, [pipe_expr, coalesce, open_coalesce]);
    g.production(assign, [pipe_expr, question, colon, open_coalesce]);
    g.production(assign, [pipe_expr, question, expr, colon, open_coalesce]);
    g.production(
        arrow_function,
        [
            fn_kw,
            opt_amp,
            lp,
            params,
            rp,
            opt_return_ty,
            fat_arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            static_kw,
            fn_kw,
            opt_amp,
            lp,
            params,
            rp,
            opt_return_ty,
            fat_arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            attributes,
            fn_kw,
            opt_amp,
            lp,
            params,
            rp,
            opt_return_ty,
            fat_arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            attributes,
            static_kw,
            fn_kw,
            opt_amp,
            lp,
            params,
            rp,
            opt_return_ty,
            fat_arrow,
            arrow_body,
        ],
    );
    g.production(cond, [pipe_expr]);
    g.production(cond, [pipe_expr, question, expr, colon, cond]);
    g.production(cond, [pipe_expr, coalesce, cond]);
    g.production(cond, [pipe_expr, question, colon, cond]);
    let pipe_arrow = g.nonterminal("pipe_arrow_function", false);
    g.production(
        pipe_arrow,
        [
            fn_kw,
            opt_amp,
            lp,
            params,
            rp,
            opt_return_ty,
            fat_arrow,
            lor,
        ],
    );
    g.production(
        pipe_arrow,
        [
            static_kw,
            fn_kw,
            opt_amp,
            lp,
            params,
            rp,
            opt_return_ty,
            fat_arrow,
            lor,
        ],
    );
    g.production(pipe_expr, [lor]);
    g.production(pipe_expr, [pipe_expr, pipe_op, lor]);
    g.production(pipe_expr, [pipe_expr, pipe_op, pipe_arrow]);
    g.production(lor, [land]);
    g.production(lor, [lor, oror, land]);
    g.production(land, [bitwise_or]);
    g.production(land, [land, andand, bitwise_or]);
    g.production(bitwise_or, [bitwise_xor]);
    g.production(bitwise_or, [bitwise_or, pipe, bitwise_xor]);
    g.production(bitwise_xor, [bitwise_and]);
    g.production(bitwise_xor, [bitwise_xor, caret, bitwise_and]);
    g.production(bitwise_and, [equality]);
    g.production(bitwise_and, [bitwise_and, amp, equality]);
    g.production(equality, [compare]);
    g.production(equality, [equality, eqeq, compare]);
    g.production(equality, [equality, ne, compare]);
    g.production(equality, [equality, strict_eq, compare]);
    g.production(equality, [equality, strict_ne, compare]);
    g.production(equality, [equality, spaceship, compare]);
    g.production(compare, [shift]);
    g.production(shift, [additive]);
    g.production(shift, [shift, shl, additive]);
    g.production(shift, [shift, shr, additive]);
    g.production(instanceof, [unary]);
    g.production(instanceof, [instanceof, instanceof_kw, name]);
    g.production(instanceof, [instanceof, instanceof_kw, static_kw]);
    g.production(
        instanceof,
        [instanceof, instanceof_kw, dollar, variable_name],
    );
    g.production(
        instanceof,
        [instanceof, instanceof_kw, namespace_separator, name],
    );
    g.production(
        instanceof,
        [
            instanceof,
            instanceof_kw,
            namespace_kw,
            namespace_separator,
            name,
        ],
    );
    g.production(instanceof, [instanceof, instanceof_kw, lp, expr, rp]);
    g.production(instanceof, [instanceof, instanceof_kw, instanceof_member]);
    g.production(
        instanceof_member,
        [dollar, variable_name, arrow, member_name],
    );
    g.production(instanceof_member, [dollar, variable_name, ls, expr, rs]);
    g.production(instanceof_member, [instanceof_member, arrow, member_name]);
    g.production(instanceof_member, [instanceof_member, ls, expr, rs]);
    g.production(logical_not, [instanceof]);
    g.production(logical_not, [bang, logical_not]);
    g.production(logical_not, [lp, cast_type, rp, bang, logical_not]);
    for op in [plus, minus, at, tilde] {
        g.production(logical_not, [op, bang, logical_not]);
    }
    for op in [lt, gt, le, ge] {
        g.production(compare, [compare, op, shift]);
    }
    g.production(additive, [multiplicative]);
    for op in [plus, minus, dot] {
        g.production(additive, [additive, op, multiplicative]);
    }
    g.production(multiplicative, [logical_not]);
    for op in [star, slash, percent] {
        g.production(multiplicative, [multiplicative, op, logical_not]);
    }
    g.production(unary, [postfix]);
    g.production(unary, [power_expression]);
    g.production(power_expression, [postfix, power, unary]);
    for op in [plus, minus, at, tilde] {
        g.production(unary, [op, unary]);
    }
    let clone_expression = g.nonterminal("clone_expression", true);
    g.production(clone_postfix, [dollar, variable_name]);
    g.production(clone_postfix, [dollar, dollar, variable_name]);
    g.production(clone_postfix, [dollar, lb, expr, rb]);
    g.production(clone_postfix, [name]);
    g.production(clone_postfix, [namespace_separator, name]);
    g.production(clone_postfix, [namespace_kw, namespace_separator, name]);
    g.production(clone_postfix, [new_kw, name]);
    g.production(clone_postfix, [qualified_object_creation]);
    g.production(clone_postfix, [dynamic_object_creation]);
    g.production(clone_postfix, [new_kw, static_kw]);
    g.production(clone_postfix, [static_kw, scope, member_name]);
    g.production(clone_postfix, [static_kw, scope, dollar, variable_name]);
    g.production(clone_postfix, [clone_postfix, args]);
    g.production(clone_postfix, [clone_postfix, arrow, member_name]);
    g.production(clone_postfix, [clone_postfix, arrow, dollar, variable_name]);
    g.production(clone_postfix, [clone_postfix, arrow, lb, expr, rb]);
    g.production(clone_postfix, [clone_postfix, nullsafe_arrow, member_name]);
    g.production(
        clone_postfix,
        [clone_postfix, nullsafe_arrow, dollar, variable_name],
    );
    g.production(clone_postfix, [clone_postfix, nullsafe_arrow, lb, expr, rb]);
    g.production(clone_postfix, [clone_postfix, scope, member_name]);
    g.production(clone_postfix, [clone_postfix, scope, dollar, variable_name]);
    g.production(clone_postfix, [clone_postfix, ls, expr, rs]);
    g.production(clone_expression, [clone_kw, clone_postfix]);
    g.production(clone_expression, [clone_kw, lp, cast_type, rp, unary]);
    g.production(unary, [clone_expression]);
    g.production(unary, [increment_expression]);
    for op in [increment, decrement] {
        g.production(increment_expression, [op, increment_target]);
        g.production(increment_expression, [increment_target, op]);
    }
    g.production(increment_target, [dollar, variable_name]);
    g.production(increment_target, [dollar, dollar, variable_name]);
    g.production(increment_target, [dollar, lb, expr, rb]);
    g.production(increment_target, [postfix, arrow, member_name]);
    g.production(increment_target, [postfix, arrow, dollar, variable_name]);
    g.production(increment_target, [postfix, arrow, lb, expr, rb]);
    g.production(increment_target, [postfix, scope, dollar, variable_name]);
    g.production(increment_target, [postfix, scope, dollar, lb, expr, rb]);
    g.production(increment_target, [static_kw, scope, dollar, variable_name]);
    g.production(increment_target, [static_kw, scope, dollar, lb, expr, rb]);
    g.production(increment_target, [postfix, ls, expr, rs]);
    g.production(unary, [lp, cast_type, rp, unary]);
    g.production(postfix, [primary]);
    // Both forms retain the same postfix operations after their variable head.
    for context in [postfix, interpolated_postfix] {
        g.production(context, [context, args]);
        g.production(context, [context, arrow, member_name]);
        g.production(context, [context, arrow, dollar, variable_name]);
        g.production(context, [context, arrow, lb, expr, rb]);
        g.production(context, [context, ls, expr, rs]);
    }
    g.production(
        interpolated_postfix,
        [interpolated_postfix, scope, member_name],
    );
    g.production(
        interpolated_postfix,
        [interpolated_postfix, scope, dollar, variable_name],
    );
    g.production(
        interpolated_postfix,
        [interpolated_postfix, nullsafe_arrow, member_name],
    );
    g.production(postfix, [nullsafe_member_access]);
    g.production(
        nullsafe_member_access,
        [postfix, nullsafe_arrow, member_name],
    );
    g.production(
        nullsafe_member_access,
        [postfix, nullsafe_arrow, dollar, variable_name],
    );
    g.production(
        nullsafe_member_access,
        [postfix, nullsafe_arrow, lb, expr, rb],
    );
    g.production(postfix, [postfix, scope, dollar, variable_name]);
    g.production(postfix, [postfix, scope, dollar, lb, expr, rb]);
    g.production(postfix, [postfix, scope, member_name]);
    g.production(postfix, [postfix, scope, lb, expr, rb]);
    g.production(postfix, [static_kw, scope, member_name]);
    g.production(postfix, [static_kw, scope, dollar, variable_name]);
    g.production(postfix, [static_kw, scope, dollar, lb, expr, rb]);
    g.production(postfix, [static_kw, scope, lb, expr, rb]);
    g.production(postfix, [postfix, ls, rs]);
    g.production(primary, [dollar, variable_name]);
    g.production(primary, [dollar, dollar, variable_name]);
    g.production(primary, [dollar, lb, expr, rb]);
    g.production(primary, [name]);
    g.production(primary, [namespace_separator, name]);
    g.production(primary, [namespace_kw, namespace_separator, name]);
    g.production(primary, [integer]);
    g.production(primary, [float]);
    g.production(primary, [single]);
    g.production(primary, [double]);
    g.production(primary, [backtick_string]);
    g.production(primary, [nowdoc]);
    g.production(primary, [heredoc]);
    g.production(primary, [unset_kw, args]);
    g.production(primary, [clone_kw, args]);
    let list_entries = g.nonterminal("list_entries", false);
    let list_entry = g.nonterminal("list_entry", false);
    g.production(primary, [list_kw, lp, list_entries, rp]);
    g.production(list_entries, [list_entry]);
    g.production(list_entries, [list_entries, comma, list_entry]);
    g.production(list_entry, []);
    g.production(list_entry, [expr]);
    g.production(list_entry, [amp, postfix]);
    g.production(list_entry, [expr, fat_arrow, expr]);
    g.production(list_entry, [expr, fat_arrow, amp, postfix]);
    let interpolated_var_head = g.nonterminal("heredoc_variable_head", false);
    g.production(interpolated_var_head, [variable_name]);
    g.production(interpolated_var_head, [lb, expr, rb]);
    g.production(interpolated_var_head, [dollar, interpolated_var_head]);
    g.production(interpolated_postfix, [interpolated_var_head]);
    g.production(
        heredoc_interpolation,
        [interpolation_start, interpolated_postfix, rb],
    );
    g.production(primary, [true_kw]);
    g.production(primary, [false_kw]);
    g.production(primary, [null_kw]);
    for kw_const in [true_kw, false_kw, null_kw] {
        g.production(primary, [namespace_separator, kw_const]);
        g.production(primary, [namespace_kw, namespace_separator, kw_const]);
    }
    g.production(primary, [new_kw, name]);
    g.production(primary, [qualified_object_creation]);
    g.production(
        qualified_object_creation,
        [new_kw, namespace_separator, name],
    );
    g.production(
        qualified_object_creation,
        [new_kw, namespace_kw, namespace_separator, name],
    );
    g.production(dynamic_object_creation, [new_kw, dollar, variable_name]);
    g.production(
        dynamic_object_creation,
        [new_kw, dollar, dollar, variable_name],
    );
    g.production(dynamic_object_creation, [new_kw, dollar, lb, expr, rb]);
    g.production(dynamic_object_creation, [new_kw, lp, expr, rp]);
    g.production(primary, [dynamic_object_creation]);
    // PHP 8.3 allows `readonly` on anonymous classes after any optional attributes.
    for prefix in [
        vec![new_kw],
        vec![new_kw, attributes],
        vec![new_kw, readonly_kw],
        vec![new_kw, attributes, readonly_kw],
    ] {
        for constructor in [vec![], vec![args]] {
            for base in [vec![], vec![extends_kw, class_name]] {
                for interfaces in [vec![], vec![implements_kw, name_list]] {
                    let mut anonymous_class = prefix.clone();
                    anonymous_class.push(class_kw);
                    anonymous_class.extend(&constructor);
                    anonymous_class.extend(&base);
                    anonymous_class.extend(&interfaces);
                    anonymous_class.extend([lb, members, rb]);
                    g.production(primary, anonymous_class);
                }
            }
        }
    }
    g.production(primary, [match_kw, lp, expr, rp, lb, match_arms, rb]);
    g.production(match_arms, [match_arm_list]);
    g.production(match_arms, []);
    g.production(match_arm_list, [match_arm]);
    g.production(match_arm_list, [match_arm_list, comma, match_arm]);
    g.production(match_arm_list, [match_arm_list, comma]);
    g.production(match_arm, [match_conditions, fat_arrow, expr]);
    g.production(match_arm, [match_conditions, comma, fat_arrow, expr]);
    g.production(match_arm, [default_kw, fat_arrow, expr]);
    g.production(match_arm, [default_kw, comma, fat_arrow, expr]);
    g.production(match_conditions, [expr]);
    g.production(match_conditions, [match_conditions, comma, expr]);
    g.production(primary, [new_kw, static_kw]);
    g.production(primary, [lp, expr, rp]);
    g.production(primary, [lp, yield_kw, rp]);
    g.production(primary, [lp, yield_kw, assign, rp]);
    g.production(primary, [lp, yield_kw, assign, fat_arrow, assign, rp]);
    g.production(primary, [lp, yield_kw, from_kw, assign, rp]);
    g.production(primary, [array]);
    g.production(primary, [closure]);
    g.production(primary, [attributes, closure]);
    g.production(
        closure,
        [
            function_kw,
            opt_amp,
            lp,
            params,
            rp,
            captures,
            opt_return_ty,
            block,
        ],
    );
    g.production(
        closure,
        [
            static_kw,
            function_kw,
            opt_amp,
            lp,
            params,
            rp,
            captures,
            opt_return_ty,
            block,
        ],
    );
    g.production(captures, []);
    g.production(captures, [use_kw, lp, capture_list, rp]);
    g.production(capture_list, [capture]);
    g.production(capture_list, [capture_list, comma, capture]);
    g.production(capture_list, [capture_list, comma]);
    g.production(capture, [dollar, variable_name]);
    g.production(capture, [amp, dollar, variable_name]);
    g.production(array, [ls, rs]);
    g.production(array, [ls, array_entries, rs]);
    g.production(array, [array_kw, lp, rp]);
    g.production(array, [array_kw, lp, array_entries, rp]);
    g.production(array_entries, [array_entry]);
    g.production(array_entries, [array_entries, comma, array_entry]);
    g.production(array_entries, [array_entries, comma]);
    g.production(array_entry, [expr]);
    g.production(array_entry, [amp, increment_target]);
    g.production(array_entry, [expr, fat_arrow, expr]);
    g.production(array_entry, [expr, fat_arrow, amp, increment_target]);
    g.production(array_entry, [yield_kw]);
    let p_array_yield = g.production_id(array_entry, [yield_kw, assign]);
    let p_array_yield_kv = g.production_id(array_entry, [yield_kw, assign, fat_arrow, assign]);
    g.commit_shift(p_array_yield, p_array_yield_kv, fat_arrow);
    g.production(array_entry, [ellipsis, expr]);
    g.production(exprs, [expr]);
    g.production(exprs, [exprs, comma, expr]);
    g.production(exprs, [exprs, comma]);
    g.production(args, [lp, rp]);
    g.production(args, [lp, argument_list, rp]);
    g.production(argument_list, [argument]);
    g.production(argument_list, [argument_list, comma, argument]);
    g.production(argument_list, [argument_list, comma]);
    g.production(argument, [expr]);
    g.production(argument, [amp, postfix]);
    g.production(argument, [question]);
    g.production(argument, [ellipsis]);
    g.production(argument, [ellipsis, expr]);
    g.production(argument, [member_name, colon, expr]);
    g.production(argument, [member_name, colon, amp, postfix]);
    g.production(argument, [member_name, colon, question]);
    g.production(argument, [member_name, colon, ellipsis, expr]);
    g.start(document);
    let _ = (
        tokens,
        new_kw,
        pipe,
        variable,
        try_kw,
        catch_kw,
        match_kw,
        readonly_kw,
    );
    g.compile()
}

fn ci_literal(word: &str) -> Regex {
    let mut seq = Vec::with_capacity(word.len());
    for b in word.bytes() {
        if b.is_ascii_alphabetic() {
            seq.push(Regex::bytes([
                b.to_ascii_lowercase(),
                b.to_ascii_uppercase(),
            ]));
        } else {
            seq.push(Regex::byte(b));
        }
    }
    Regex::sequence(seq)
}

fn ident() -> Regex {
    let non_nbsp_utf8 = Regex::choice([
        Regex::range(0x80, 0xC1),
        Regex::range(0xC3, 0xFF),
        Regex::sequence([
            Regex::byte(0xC2),
            Regex::Bytes(vec![(0x80, 0x9F), (0xA1, 0xBF)]),
        ]),
    ]);
    let head = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        non_nbsp_utf8,
    ]);
    Regex::sequence([
        head.clone(),
        Regex::choice([head, Regex::range(b'0', b'9')]).zero_or_more(),
    ])
}

fn quoted(quote: u8) -> Regex {
    let escaped = Regex::sequence([
        Regex::byte(b'\\'),
        Regex::Bytes((0u16..=255).map(|b| (b as u8, b as u8)).collect()),
    ]);
    let mut ranges = Vec::new();
    let excluded = [quote, b'\\'];
    let mut start = 0u16;
    for byte in 0..=256u16 {
        if byte == 256 || excluded.contains(&(byte as u8)) {
            if start < byte {
                ranges.push((start as u8, (byte - 1) as u8));
            }
            start = byte + 1;
        }
    }
    Regex::sequence([
        Regex::byte(quote),
        Regex::choice([escaped, Regex::Bytes(ranges)]).zero_or_more(),
        Regex::byte(quote),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_immutable_tables_with_named_nodes() {
        let tables = grammar();
        assert!(std::ptr::eq(tables, grammar()));
        assert_eq!(tables.abi_version, ironoak_abi::MODE_ABI_VERSION);
        assert!(tables.state_count > 0);
        eprintln!("PHP LR states: {}", tables.state_count);
        let found = mixed_tables().symbol_names();
        for name in [
            "program",
            "function_declaration",
            "class_declaration",
            "statement_node",
            "expression",
            "array_literal",
            "attribute",
            "bitwise_or_expression",
            "catch_clause",
            "match_arm",
            "for_expression_list",
            "assigned_operand",
            "assignment_operator",
            "assignment_logical_and_expression",
            "trait_adaptations",
            "trait_adaptation",
            "nullsafe_member_access",
            "qualified_object_creation",
            "keyword_insteadof",
            "switch_statement",
            "switch_case",
            "loop_control_statement",
            "bitwise_and_expression",
            "bitwise_xor_expression",
            "static_local_declaration",
            "leading_omitted_assignment",
            "leading_omitted_pattern",
            "reference_assignment",
            "include_expression",
            "throw_expression",
            "keyed_foreach_binding",
            "power_expression",
            "heredoc",
            "heredoc_body",
            "heredoc_part",
            "heredoc_interpolation",
            "heredoc_postfix_expression",
        ] {
            assert!(
                found.iter().any(|n| n.as_ref() == name),
                "missing named syntax node {name}"
            );
        }
    }

    #[test]
    fn framework_fixture_contains_structured_control_and_constructor_nodes() {
        let found = mixed_tables().symbol_names();
        for name in [
            "match_arm",
            "catch_clause",
            "dynamic_object_creation",
            "increment_expression",
            "clone_expression",
        ] {
            assert!(
                found.iter().any(|node| node.as_ref() == name),
                "missing {name}"
            );
        }
    }

    #[test]
    fn new_php_forms_have_expected_production_arities() {
        let owned = mixed_tables();
        let names = owned.symbol_names();
        let symbol = |wanted: &str| {
            names
                .iter()
                .position(|name| name.as_ref() == wanted)
                .unwrap() as u32
        };
        let productions = owned.productions();
        for (node, arity) in [
            ("trait_adaptation", 4),
            ("trait_adaptation", 5),
            ("trait_adaptation", 6),
            ("trait_adaptation", 7),
            ("trait_use", 4),
            ("nullsafe_member_access", 3),
            ("nullsafe_member_access", 4),
            ("qualified_object_creation", 3),
        ] {
            assert!(
                productions
                    .iter()
                    .any(|production| production.lhs == symbol(node) && production.rhs_len == arity),
                "missing {node} production with arity {arity}"
            );
        }
    }

    #[test]
    fn php83_anonymous_readonly_classes_parse_and_enforce_modifier_order() {
        let mixed = ironoak::Language::from_grammar(mixed_tables()).expect("valid PHP grammar");
        let php_only =
            ironoak::Language::from_grammar(php_only_tables()).expect("valid PHP-only grammar");
        let mut mixed_parser = ironoak::Parser::new(mixed);
        let mut only_parser = ironoak::Parser::new(php_only);
        for body in [
            "$x = new readonly class(1) {};\n",
            "$x = new readonly class {};\n",
            "$x = new #[Attr] readonly class(1) extends Base implements Iface {};\n",
            "$x = new class(1) {};\n",
            "$x = new #[Attr] class {};\n",
        ] {
            let source = format!("<?php {body}");
            let tree = mixed_parser.parse(&source).expect("parse PHP");
            assert!(
                !tree.root().has_error(),
                "expected valid PHP for {source:?}: {}",
                tree.sexp()
            );
            let only_tree = only_parser.parse(body).expect("parse PHP-only");
            assert!(
                !only_tree.root().has_error(),
                "expected valid PHP-only for {body:?}: {}",
                only_tree.sexp()
            );
        }
        for body in [
            "$x = new readonly #[Attr] class(1) {};\n",
            "$x = new readonly readonly class(1) {};\n",
            "$x = new readonly();\n",
            "$x = new readonly;\n",
        ] {
            let source = format!("<?php {body}");
            let tree = mixed_parser.parse(&source).expect("parse malformed PHP");
            assert!(
                tree.root().has_error(),
                "expected syntax error for {source:?}: {}",
                tree.sexp()
            );
            let only_tree = only_parser.parse(body).expect("parse malformed PHP-only");
            assert!(
                only_tree.root().has_error(),
                "expected syntax error for PHP-only {body:?}: {}",
                only_tree.sexp()
            );
        }
    }

    #[test]
    fn php_semi_reserved_else_member_before_colon_and_alt_if() {
        let mixed = ironoak::Language::from_grammar(mixed_tables()).expect("valid PHP grammar");
        let php_only =
            ironoak::Language::from_grammar(php_only_tables()).expect("valid PHP-only grammar");
        let mut mixed_parser = ironoak::Parser::new(mixed);
        let mut only_parser = ironoak::Parser::new(php_only);
        for body in [
            "return $this->normalizedElse ??= $this->cond === null\n\t? $this->else\n\t: Foo::bar($this->else);\n",
            "$x = $c ? $obj->else : $fallback;\n",
            "$x = $c ? Foo::else : $fallback;\n",
            "switch ($x) { case $this->else: break; }\n",
            "if ($a): echo 1; elseif ($b): echo 2; else: echo 3; endif;\n",
            "if ($a): if ($b) echo 1; else echo 2; endif;\n",
            "class A { public string $name { get => $this->name; set => strtolower($value); } }\n",
            "class A { public private(set) string $x = ''; }\n",
            "new Foo(1, 2)->bar()->baz;\n",
        ] {
            let source = format!("<?php {body}");
            let tree = mixed_parser.parse(&source).expect("parse PHP");
            assert!(
                !tree.root().has_error(),
                "expected valid PHP for {source:?}: {}",
                tree.sexp()
            );
            let only_tree = only_parser.parse(body).expect("parse PHP-only");
            assert!(
                !only_tree.root().has_error(),
                "expected valid PHP-only for {body:?}: {}",
                only_tree.sexp()
            );
        }
        // Matches PHP's own zend_language_parser.y: inner unbraced `if` shifts `else`,
        // so `else:` immediately following an inner unbraced `if` is a syntax error.
        for body in [
            "if ($a): if ($b) echo 1; else: echo 2; endif;\n",
            "if ($a): if ($b) echo 1; elseif ($c) echo 2; else: echo 3; endif;\n",
        ] {
            let source = format!("<?php {body}");
            let tree = mixed_parser.parse(&source).expect("parse invalid PHP");
            assert!(
                tree.root().has_error(),
                "expected syntax error for {source:?}: {}",
                tree.sexp()
            );
            let only_tree = only_parser.parse(body).expect("parse invalid PHP-only");
            assert!(
                only_tree.root().has_error(),
                "expected syntax error for PHP-only {body:?}: {}",
                only_tree.sexp()
            );
        }
    }
}
