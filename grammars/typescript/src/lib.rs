//! A semicolon-required TypeScript syntax subset for the shared LR runtime.
//!
//! ASCII regex literals use isolated lexer modes after selected operand punctuation and root-level `return`.
//! Anchored `/^.../` literals also keep their existing routes. JSX and automatic semicolon insertion remain unsupported.

use std::sync::OnceLock;

use ironoak_abi::{
    Grammar, MODE_CLOSE, MODE_ENTER, MODE_OPEN, MODE_POP, MODE_PUSH, MODE_STAY, MODE_SWITCH,
    ModeAction, ModeGrammar,
};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};

/// Returns immutable grammar tables that remain valid for the life of the process.
pub fn grammar() -> &'static Grammar {
    tables().as_abi()
}

/// Returns the mode descriptor for nested templates and ASCII regular-expression literals.
pub fn mode_grammar() -> &'static ModeGrammar {
    tables().as_mode_abi().expect("TypeScript lexer modes")
}

/// Returns the strict JavaScript grammar tables for the shared LR runtime.
/// This grammar has no TypeScript annotations, declarations, or assertions.
pub fn javascript_grammar() -> &'static Grammar {
    javascript_tables().as_abi()
}

/// Returns the process-lifetime lexer-mode descriptor for JavaScript.
pub fn javascript_mode_grammar() -> &'static ModeGrammar {
    javascript_tables()
        .as_mode_abi()
        .expect("JavaScript lexer mode")
}

/// Returns the process-lifetime TypeScript grammar and lexer tables.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(|| build_with_dialect(true))
}

/// Returns the process-lifetime strict JavaScript grammar and lexer tables.
pub fn javascript_tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(|| build_with_dialect(false))
}

fn build_with_dialect(typescript: bool) -> OwnedGrammar {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    // Canonical expression contexts need larger state, item, and table budgets.
    g.limits(Limits {
        max_nfa_states: 65_536,
        max_dfa_states: 32_768,
        max_lr_states: 65_536,
        max_lr_items: 24_000_000,
        max_table_entries: 33_554_432,
        ..Limits::default()
    });
    let kw = |g: &mut GrammarBuilder, s: &str| g.terminal(s, Regex::literal(s), false);
    let op = |g: &mut GrammarBuilder, s: &str| g.terminal(s, Regex::literal(s), false);
    let (
        klet,
        kconst,
        kvar,
        kfunction,
        kreturn,
        kif,
        kelse,
        kwhile,
        kfor,
        kof,
        kexport,
        kinterface,
        ktype,
        ktrue,
        kfalse,
        knull,
        knew,
        kclass,
        kasync,
        kawait,
    ) = (
        kw(&mut g, "let"),
        kw(&mut g, "const"),
        kw(&mut g, "var"),
        kw(&mut g, "function"),
        kw(&mut g, "return"),
        kw(&mut g, "if"),
        kw(&mut g, "else"),
        kw(&mut g, "while"),
        kw(&mut g, "for"),
        kw(&mut g, "of"),
        kw(&mut g, "export"),
        kw(&mut g, "interface"),
        g.terminal("type_keyword", Regex::literal("type"), false),
        kw(&mut g, "true"),
        kw(&mut g, "false"),
        kw(&mut g, "null"),
        kw(&mut g, "new"),
        kw(&mut g, "class"),
        kw(&mut g, "async"),
        kw(&mut g, "await"),
    );
    let (kimport, kfrom, as_token, kmeta) = (
        kw(&mut g, "import"),
        kw(&mut g, "from"),
        kw(&mut g, "as"),
        kw(&mut g, "meta"),
    );
    let kthrow = kw(&mut g, "throw");
    let (ktry, kcatch, kfinally) = (
        kw(&mut g, "try"),
        kw(&mut g, "catch"),
        kw(&mut g, "finally"),
    );
    let ktypeof = kw(&mut g, "typeof");
    let kvoid = kw(&mut g, "void");
    let kdelete = kw(&mut g, "delete");
    let (kswitch, kcase, kdefault, kbreak) = (
        kw(&mut g, "switch"),
        kw(&mut g, "case"),
        kw(&mut g, "default"),
        kw(&mut g, "break"),
    );
    let (kdo, kcontinue, kwith, kdebugger, kyield) = (
        kw(&mut g, "do"),
        kw(&mut g, "continue"),
        kw(&mut g, "with"),
        kw(&mut g, "debugger"),
        kw(&mut g, "yield"),
    );
    let (knamespace, kmodule, kusing) = (
        kw(&mut g, "namespace"),
        kw(&mut g, "module"),
        kw(&mut g, "using"),
    );
    let kkeyof = kw(&mut g, "keyof");
    let kis = kw(&mut g, "is");
    let kin = kw(&mut g, "in");
    let kinstanceof = kw(&mut g, "instanceof");
    let kenum = kw(&mut g, "enum");
    let kdeclare = kw(&mut g, "declare");
    let kget = kw(&mut g, "get");
    let kset = kw(&mut g, "set");
    let koverride = kw(&mut g, "override");
    let kunique = kw(&mut g, "unique");
    let kout = kw(&mut g, "out");
    let coalesce = op(&mut g, "??");
    let nullish_assign = op(&mut g, "??=");
    let (or_assign, and_assign) = (op(&mut g, "||="), op(&mut g, "&&="));
    let (plus_assign, minus_assign, multiply_assign, divide_assign, remainder_assign) = (
        op(&mut g, "+="),
        op(&mut g, "-="),
        op(&mut g, "*="),
        op(&mut g, "/="),
        op(&mut g, "%="),
    );
    let (
        exp_assign,
        shl_assign,
        shr_assign,
        ushr_assign,
        bit_and_assign,
        bit_or_assign,
        bit_xor_assign,
    ) = (
        op(&mut g, "**="),
        op(&mut g, "<<="),
        op(&mut g, ">>="),
        op(&mut g, ">>>="),
        op(&mut g, "&="),
        op(&mut g, "|="),
        op(&mut g, "^="),
    );
    let (kextends, kimplements, kpublic, kprivate, kprotected, kstatic, kabstract, kreadonly) = (
        kw(&mut g, "extends"),
        kw(&mut g, "implements"),
        kw(&mut g, "public"),
        kw(&mut g, "private"),
        kw(&mut g, "protected"),
        kw(&mut g, "static"),
        kw(&mut g, "abstract"),
        kw(&mut g, "readonly"),
    );
    let (semi, colon, comma, dot, assign, arrow, lp, rp, lb, rb, ls, rs, question) = (
        op(&mut g, ";"),
        op(&mut g, ":"),
        op(&mut g, ","),
        op(&mut g, "."),
        op(&mut g, "="),
        op(&mut g, "=>"),
        op(&mut g, "("),
        op(&mut g, ")"),
        op(&mut g, "{"),
        op(&mut g, "}"),
        op(&mut g, "["),
        op(&mut g, "]"),
        op(&mut g, "?"),
    );
    // Optional chaining `?.` must not steal `?` before a decimal literal such as `a?.1:.2`.
    let qdot = g.terminal(
        "?.",
        Regex::sequence([Regex::literal("?."), not_bytes(b"0123456789")]),
        false,
    );
    let type_union = op(&mut g, "|");
    let exact_object_open = op(&mut g, "{|");
    let exact_object_close = op(&mut g, "|}");
    let type_intersection = op(&mut g, "&");
    let decorator_mark = op(&mut g, "@");
    let (
        plus,
        minus,
        star,
        slash,
        percent,
        exp,
        shl,
        shr,
        ushr,
        caret,
        tilde,
        eq,
        neq,
        strict_eq,
        strict_neq,
        lt,
        lte,
        gt,
        gte,
        and,
        or,
        not,
        inc,
        dec,
    ) = (
        op(&mut g, "+"),
        op(&mut g, "-"),
        op(&mut g, "*"),
        op(&mut g, "/"),
        op(&mut g, "%"),
        op(&mut g, "**"),
        op(&mut g, "<<"),
        op(&mut g, ">>"),
        op(&mut g, ">>>"),
        op(&mut g, "^"),
        op(&mut g, "~"),
        op(&mut g, "=="),
        op(&mut g, "!="),
        op(&mut g, "==="),
        op(&mut g, "!=="),
        op(&mut g, "<"),
        op(&mut g, "<="),
        op(&mut g, ">"),
        op(&mut g, ">="),
        op(&mut g, "&&"),
        op(&mut g, "||"),
        op(&mut g, "!"),
        op(&mut g, "++"),
        op(&mut g, "--"),
    );
    let asserts_token = g.terminal("asserts_token", Regex::literal("asserts"), true);
    let satisfies_token = g.terminal("satisfies_token", Regex::literal("satisfies"), true);
    let assertion_parameter_token = g.terminal("assertion_parameter_token", identifier(), true);
    g.set_token_modes(assertion_parameter_token, &[]);
    let infer_token = g.terminal("infer_token", Regex::literal("infer"), true);
    let identifier_token = g.terminal("identifier_token", identifier(), true);
    let private_identifier = g.terminal(
        "private_identifier",
        Regex::sequence([Regex::byte(b'#'), identifier()]),
        true,
    );
    let identifier = g.nonterminal("identifier", false);
    let identifier_name = g.nonterminal("identifier_name", false);
    let property_name = g.nonterminal("property_name", false);
    let hex_digit = Regex::Bytes(vec![(b'0', b'9'), (b'A', b'F'), (b'a', b'f')]);
    let dec_digits = Regex::sequence([
        Regex::range(b'0', b'9'),
        Regex::choice([
            Regex::range(b'0', b'9'),
            Regex::sequence([Regex::byte(b'_'), Regex::range(b'0', b'9')]),
        ])
        .zero_or_more(),
    ]);
    let decimal_mantissa = Regex::choice([
        Regex::sequence([
            dec_digits.clone(),
            Regex::sequence([Regex::byte(b'.'), dec_digits.clone().optional()]).optional(),
        ]),
        Regex::sequence([Regex::byte(b'.'), dec_digits.clone()]),
    ]);
    let number = g.terminal(
        "number",
        Regex::choice([
            Regex::sequence([dec_digits.clone(), Regex::byte(b'n')]),
            Regex::sequence([
                decimal_mantissa.clone(),
                Regex::sequence([
                    Regex::bytes(b"eE"),
                    Regex::bytes(b"+-").optional(),
                    dec_digits,
                ])
                .optional(),
            ]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"xX"),
                hex_digit.clone(),
                Regex::choice([
                    hex_digit.clone(),
                    Regex::sequence([Regex::byte(b'_'), hex_digit]),
                ])
                .zero_or_more(),
                Regex::byte(b'n').optional(),
            ]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"bB"),
                Regex::range(b'0', b'1'),
                Regex::choice([
                    Regex::range(b'0', b'1'),
                    Regex::sequence([Regex::byte(b'_'), Regex::range(b'0', b'1')]),
                ])
                .zero_or_more(),
                Regex::byte(b'n').optional(),
            ]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"oO"),
                Regex::range(b'0', b'7'),
                Regex::choice([
                    Regex::range(b'0', b'7'),
                    Regex::sequence([Regex::byte(b'_'), Regex::range(b'0', b'7')]),
                ])
                .zero_or_more(),
                Regex::byte(b'n').optional(),
            ]),
        ]),
        true,
    );
    // The earlier number token wins valid ties. Longer invalid suffixes cannot split into identifiers.
    g.terminal(
        "invalid_hex_number",
        Regex::sequence([
            Regex::byte(b'0'),
            Regex::bytes(b"xX"),
            Regex::Bytes(vec![
                (b'$', b'$'),
                (b'0', b'9'),
                (b'A', b'Z'),
                (b'_', b'_'),
                (b'a', b'z'),
            ])
            .zero_or_more(),
        ]),
        false,
    );
    g.terminal(
        "invalid_binary_or_octal_number",
        Regex::sequence([
            Regex::byte(b'0'),
            Regex::bytes(b"bBoO"),
            Regex::Bytes(vec![
                (b'$', b'$'),
                (b'0', b'9'),
                (b'A', b'Z'),
                (b'_', b'_'),
                (b'a', b'z'),
            ])
            .zero_or_more(),
        ]),
        false,
    );
    // Require an exponent marker. Do not consume old decimal property-access boundaries.
    g.terminal(
        "invalid_decimal_exponent",
        Regex::sequence([
            decimal_mantissa,
            Regex::bytes(b"eE"),
            Regex::bytes(b"+-").optional(),
            Regex::Bytes(vec![
                (b'$', b'$'),
                (b'0', b'9'),
                (b'A', b'Z'),
                (b'_', b'_'),
                (b'a', b'z'),
            ])
            .zero_or_more(),
        ]),
        false,
    );
    let string = g.terminal("string", Regex::choice([quoted(b'\''), quoted(b'"')]), true);
    let template_quote = op(&mut g, "`");
    let template_open = op(&mut g, "${");
    let template_text = g.terminal("template_text", not_bytes(b"`$\\").one_or_more(), true);
    let template_dollar = g.terminal("template_dollar", Regex::byte(b'$'), true);
    let template_escape = g.terminal(
        "template_escape",
        Regex::sequence([Regex::byte(b'\\'), Regex::Bytes(vec![(0, 255)])]),
        true,
    );
    let regex_start = g.terminal("regular_expression_start", Regex::literal("/^"), false);
    let general_regex_start =
        g.terminal("general_regular_expression_start", Regex::byte(b'/'), false);
    // New terminals start in DEFAULT. Exclude this opener before copying any mode.
    g.set_token_modes(general_regex_start, &[]);
    // Regex payloads exclude CR and LF, and allow non-ASCII UTF-8 bytes.
    let regex_text_bytes = Regex::Bytes(vec![(0, 9), (11, 12), (14, 46), (48, 90), (93, 255)]);
    let regex_text = g.terminal(
        "regular_expression_text",
        regex_text_bytes.clone().one_or_more(),
        true,
    );
    // A leading '*' belongs to a comment opener, even if that comment is incomplete.
    let regex_initial_text = g.terminal(
        "regular_expression_initial_text",
        Regex::sequence([
            Regex::Bytes(vec![
                (0, 9),
                (11, 12),
                (14, 41),
                (43, 46),
                (48, 90),
                (93, 255),
            ]),
            regex_text_bytes.clone().zero_or_more(),
        ]),
        true,
    );
    g.set_token_modes(regex_initial_text, &[]);
    let regex_escaped_byte = Regex::Bytes(vec![(0, 9), (11, 12), (14, 255)]);
    let regex_escape_token = g.terminal(
        "regular_expression_escape_token",
        Regex::sequence([Regex::byte(b'\\'), regex_escaped_byte.clone()]),
        true,
    );
    let regex_class_start = g.terminal("regular_expression_class_start", Regex::byte(b'['), false);
    let regex_class_end = g.terminal("regular_expression_class_end", Regex::byte(b']'), false);
    let regex_class_text = g.terminal(
        "regular_expression_class_text",
        Regex::Bytes(vec![(0, 9), (11, 12), (14, 91), (94, 255)]).one_or_more(),
        true,
    );
    let regex_class_escape_token = g.terminal(
        "regular_expression_class_escape_token",
        Regex::sequence([Regex::byte(b'\\'), regex_escaped_byte.clone()]),
        true,
    );
    let regex_flags = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::bytes(b"_$"),
    ])
    .zero_or_more();
    let regex_end = g.terminal(
        "regular_expression_end",
        Regex::sequence([Regex::byte(b'/'), regex_flags.clone()]),
        false,
    );
    // Single-token regex literal in DEFAULT mode (with prefix_alternative -> slash) for
    // `if (x) /re/;` and start-of-file `/re/;`. Excludes `/*`, `//`, `/=`, and `/^`.
    let regex_lit_class = Regex::sequence([
        Regex::byte(b'['),
        Regex::choice([
            Regex::Bytes(vec![(0, 9), (11, 12), (14, 91), (94, 255)]),
            Regex::sequence([Regex::byte(b'\\'), regex_escaped_byte.clone()]),
        ])
        .zero_or_more(),
        Regex::byte(b']'),
    ]);
    let regex_lit_first = Regex::choice([
        Regex::Bytes(vec![
            (0, 9),
            (11, 12),
            (14, 41), // excludes '*' (42)
            (43, 46), // excludes '/' (47)
            (48, 60), // excludes '=' (61)
            (62, 90), // excludes '[' (91), '\\' (92)
            (93, 93), // excludes '^' (94)
            (95, 255),
        ]),
        Regex::sequence([Regex::byte(b'\\'), regex_escaped_byte.clone()]),
        regex_lit_class.clone(),
    ]);
    let regex_lit_body = Regex::choice([
        regex_text_bytes,
        Regex::sequence([Regex::byte(b'\\'), regex_escaped_byte]),
        regex_lit_class,
    ])
    .zero_or_more();
    let regex_lit = g.terminal(
        "regular_expression_literal",
        Regex::sequence([
            Regex::byte(b'/'),
            regex_lit_first,
            regex_lit_body,
            Regex::byte(b'/'),
            regex_flags,
        ]),
        true,
    );
    g.set_token_modes(regex_lit, &[LexerMode::DEFAULT]);

    let unicode_ls_ps = Regex::choice([Regex::literal("\u{2028}"), Regex::literal("\u{2029}")]);
    let ascii_linebreak = Regex::choice([
        Regex::sequence([Regex::byte(b'\r'), Regex::byte(b'\n')]),
        Regex::byte(b'\r'),
        Regex::byte(b'\n'),
    ]);
    let linebreak = Regex::choice([ascii_linebreak.clone(), unicode_ls_ps.clone()]);
    let hspace_char = Regex::choice([
        Regex::bytes(b" \t\x0b\x0c"),
        Regex::literal("\u{00a0}"),
        Regex::literal("\u{200b}"),
        Regex::literal("\u{2060}"),
        Regex::literal("\u{feff}"),
    ]);
    let singleline_non_star = Regex::choice([
        Regex::Bytes(vec![(0, 9), (11, 12), (14, 41), (43, 127)]),
        utf8_non_line_separator(),
    ]);
    let singleline_non_star_slash = Regex::choice([
        Regex::Bytes(vec![(0, 9), (11, 12), (14, 41), (43, 46), (48, 127)]),
        utf8_non_line_separator(),
    ]);
    let singleline_block_comment_re = Regex::sequence([
        Regex::literal("/*"),
        Regex::choice([
            singleline_non_star.clone(),
            Regex::sequence([
                Regex::byte(b'*').one_or_more(),
                singleline_non_star_slash.clone(),
            ]),
        ])
        .zero_or_more(),
        Regex::byte(b'*').one_or_more(),
        Regex::byte(b'/'),
    ]);
    let line_comment_char = Regex::choice([
        Regex::Bytes(vec![(0, 9), (11, 12), (14, 127)]),
        utf8_non_line_separator(),
    ]);
    let line_comment_re = Regex::sequence([
        Regex::literal("//"),
        line_comment_char.clone().zero_or_more(),
    ]);
    let html_open_comment_re = Regex::sequence([
        Regex::literal("<!--"),
        line_comment_char.clone().zero_or_more(),
    ]);
    let html_close_comment_re = Regex::sequence([
        Regex::literal("-->"),
        line_comment_char.clone().zero_or_more(),
    ]);
    let shebang_re = Regex::sequence([Regex::literal("#!"), line_comment_char.zero_or_more()]);
    let comment_star = Regex::byte(b'*');
    let comment_body = Regex::choice([
        not_bytes(b"*"),
        Regex::sequence([comment_star.clone().one_or_more(), not_bytes(b"*/")]),
    ])
    .zero_or_more();
    let block_comment_re = Regex::sequence([
        Regex::literal("/*"),
        comment_body.clone(),
        comment_star.clone().one_or_more(),
        Regex::byte(b'/'),
    ]);

    let assertion_horizontal_space = g.skip(
        "assertion_horizontal_space",
        Regex::bytes(b" \t").one_or_more(),
    );
    g.set_token_modes(assertion_horizontal_space, &[]);
    let assertion_block_comment = g.skip(
        "assertion_block_comment",
        singleline_block_comment_re.clone(),
    );
    g.set_token_modes(assertion_block_comment, &[]);

    let whitespace = g.skip("whitespace", hspace_char.clone().one_or_more());
    let whitespace_nl = g.skip(
        "whitespace_nl",
        Regex::choice([hspace_char.clone(), linebreak.clone()]).one_or_more(),
    );
    g.set_token_modes(whitespace_nl, &[]);
    let shebang = g.skip("shebang", shebang_re);
    let html_open_comment = g.skip("html_open_comment", html_open_comment_re.clone());
    let html_close_comment = g.skip("html_close_comment", html_close_comment_re);
    g.set_token_modes(html_close_comment, &[]);
    let line_comment = g.skip("line_comment", line_comment_re.clone());
    // Single-line block comment wins ties with multiline block comment so line boundaries stay exact.
    let singleline_block_comment = g.skip("singleline_block_comment", singleline_block_comment_re);
    let block_comment = g.skip("block_comment", block_comment_re.clone());

    let line_comment_in_trivia = Regex::sequence([line_comment_re.clone(), linebreak.clone()]);
    let html_open_comment_in_trivia =
        Regex::sequence([html_open_comment_re.clone(), linebreak.clone()]);
    let any_trivia = Regex::choice([
        hspace_char.clone(),
        linebreak.clone(),
        line_comment_in_trivia,
        block_comment_re.clone(),
        html_open_comment_in_trivia,
    ])
    .zero_or_more();
    let non_ident_after_kw = Regex::choice([Regex::Bytes(vec![
        (0, 35),  // excludes '$' (36)
        (37, 47), // excludes '0'-'9' (48..57)
        (58, 64), // excludes 'A'-'Z' (65..90)
        (91, 94), // excludes '_' (95)
        (96, 96), // excludes 'a'-'z' (97..122)
        (123, 127),
    ])]);
    let continuation_start = Regex::choice([
        Regex::sequence([Regex::byte(b'.'), not_bytes(b"0123456789.")]),
        Regex::sequence([Regex::literal("?."), not_bytes(b"0123456789")]),
        Regex::bytes(b",:?)]};=*%|&^"),
        Regex::sequence([Regex::byte(b'+'), not_bytes(b"+")]),
        Regex::sequence([Regex::byte(b'-'), not_bytes(b"-")]),
        Regex::literal("<<"),
        Regex::literal("<="),
        Regex::literal("!="),
        Regex::sequence([Regex::literal("in"), non_ident_after_kw.clone()]),
        Regex::sequence([Regex::literal("instanceof"), non_ident_after_kw.clone()]),
        Regex::sequence([
            Regex::literal("as"),
            non_ident_after_kw.clone(),
            Regex::choice([
                Regex::sequence([
                    hspace_char.clone().zero_or_more(),
                    not_bytes(b" \t:?\x0b\x0c\xa0"),
                ]),
                Regex::byte(b'\n'),
                Regex::byte(b'\r'),
            ]),
        ]),
        Regex::sequence([Regex::literal("satisfies"), non_ident_after_kw.clone()]),
        Regex::sequence([Regex::literal("extends"), non_ident_after_kw.clone()]),
        Regex::sequence([Regex::literal("implements"), non_ident_after_kw.clone()]),
        Regex::sequence([Regex::literal("from"), non_ident_after_kw.clone()]),
        Regex::sequence([Regex::literal("catch"), non_ident_after_kw.clone()]),
        Regex::sequence([Regex::literal("finally"), non_ident_after_kw.clone()]),
    ]);
    let nl_before_else = g.terminal(
        "nl_before_else",
        Regex::sequence([
            Regex::bytes(b"\r\n"),
            any_trivia.clone(),
            Regex::literal("else"),
            non_ident_after_kw,
        ]),
        false,
    );
    let nl_before_gt_ascii = g.skip(
        "nl_before_gt_ascii",
        Regex::sequence([Regex::bytes(b"\r\n"), any_trivia.clone(), Regex::byte(b'>')]),
    );
    let nl_before_gt_unicode = g.skip(
        "nl_before_gt_unicode",
        Regex::sequence([unicode_ls_ps.clone(), any_trivia.clone(), Regex::byte(b'>')]),
    );
    let nl_before_cont_ascii = g.skip(
        "nl_before_cont_ascii",
        Regex::sequence([
            Regex::bytes(b"\r\n"),
            any_trivia.clone(),
            continuation_start.clone(),
        ]),
    );
    let nl_before_cont_unicode = g.skip(
        "nl_before_cont_unicode",
        Regex::sequence([unicode_ls_ps, any_trivia.clone(), continuation_start]),
    );
    let asi_nl = g.terminal(
        "asi_nl",
        Regex::sequence([linebreak.clone(), any_trivia.clone()]),
        false,
    );
    let multiline_block_comment_re = Regex::sequence([
        Regex::literal("/*"),
        Regex::choice([
            singleline_non_star.clone(),
            Regex::sequence([
                Regex::byte(b'*').one_or_more(),
                singleline_non_star_slash.clone(),
            ]),
        ])
        .zero_or_more(),
        Regex::byte(b'*').zero_or_more(),
        linebreak.clone(),
        comment_body.clone(),
        comment_star.clone().one_or_more(),
        Regex::byte(b'/'),
    ]);
    let restricted_nl = g.terminal(
        "restricted_nl",
        Regex::sequence([
            Regex::choice([linebreak, multiline_block_comment_re]),
            any_trivia,
        ]),
        false,
    );
    g.set_token_modes(nl_before_gt_ascii, &[LexerMode::DEFAULT]);
    g.set_token_modes(nl_before_gt_unicode, &[LexerMode::DEFAULT]);
    g.set_token_modes(nl_before_cont_ascii, &[LexerMode::DEFAULT]);
    g.set_token_modes(nl_before_cont_unicode, &[LexerMode::DEFAULT]);
    g.set_token_modes(nl_before_else, &[LexerMode::DEFAULT]);
    g.set_token_modes(asi_nl, &[LexerMode::DEFAULT]);
    g.set_token_modes(restricted_nl, &[]);

    let template_mode = g.lexer_mode("template");
    let template_expression_mode = g.lexer_mode("template_expression");
    let template_expression_operand_mode = g.lexer_mode("template_expression_operand");
    let regex_mode = g.lexer_mode("regular_expression");
    let regex_class_mode = g.lexer_mode("regular_expression_class");
    for token in [
        template_open,
        template_text,
        template_dollar,
        template_escape,
    ] {
        g.set_token_modes(token, &[template_mode]);
    }
    for token in [regex_text, regex_escape_token, regex_class_start, regex_end] {
        g.set_token_modes(token, &[regex_mode]);
    }
    for token in [regex_class_text, regex_class_escape_token, regex_class_end] {
        g.set_token_modes(token, &[regex_class_mode]);
    }
    g.copy_lexer_mode(LexerMode::DEFAULT, template_expression_mode);
    // Inside template expressions, keep newlines as trivia in operand mode (so `${\n  a ? b : c\n}`
    // works), while enabling ASI/continuation lookaheads in template_expression_mode so arrow blocks
    // like `${(e: Event) => {\n  e.preventDefault()\n  this.f(a)\n}}` parse with ASI.
    g.set_token_modes(
        nl_before_gt_ascii,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(
        nl_before_gt_unicode,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(
        nl_before_cont_ascii,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(
        nl_before_cont_unicode,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(
        nl_before_else,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(asi_nl, &[LexerMode::DEFAULT, template_expression_mode]);
    g.set_token_modes(regex_lit, &[LexerMode::DEFAULT, template_expression_mode]);
    g.set_token_modes(regex_start, &[LexerMode::DEFAULT, template_expression_mode]);
    g.set_token_modes(
        template_quote,
        &[
            LexerMode::DEFAULT,
            template_mode,
            template_expression_mode,
            template_expression_operand_mode,
        ],
    );
    for mode in [LexerMode::DEFAULT, template_expression_mode] {
        g.mode_action(
            mode,
            template_quote,
            ModeAction {
                operation: MODE_PUSH,
                target: template_mode.id(),
            },
        );
    }
    g.mode_action(
        template_mode,
        template_quote,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );
    g.mode_action(
        template_mode,
        template_open,
        ModeAction {
            operation: MODE_PUSH,
            target: template_expression_operand_mode.id(),
        },
    );

    // Outside the operand mode, bare '/' remains division unless regex_lit is accepted.
    for mode in [LexerMode::DEFAULT, template_expression_mode] {
        g.mode_action(
            mode,
            regex_start,
            ModeAction {
                operation: MODE_PUSH,
                target: regex_mode.id(),
            },
        );
    }
    g.mode_action(
        regex_mode,
        regex_class_start,
        ModeAction {
            operation: MODE_PUSH,
            target: regex_class_mode.id(),
        },
    );
    for (mode, token) in [(regex_mode, regex_end), (regex_class_mode, regex_class_end)] {
        g.mode_action(
            mode,
            token,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
    }

    // Copy membership only after DEFAULT is complete. Template expressions keep their old actions.
    let operand_mode = g.lexer_mode("operand");
    let type_colon_mode = g.lexer_mode("type_colon");
    let restricted_operand_mode = g.lexer_mode("restricted_operand");
    let regex_first_mode = g.lexer_mode("regular_expression_first");
    let assertion_parameter_mode = g.lexer_mode("assertion_parameter");
    g.copy_lexer_mode(LexerMode::DEFAULT, operand_mode);
    g.copy_lexer_mode(LexerMode::DEFAULT, type_colon_mode);
    g.copy_lexer_mode(LexerMode::DEFAULT, restricted_operand_mode);
    g.copy_lexer_mode(LexerMode::DEFAULT, assertion_parameter_mode);

    // Mode-specific whitespace, ASI, comment, and regex membership.
    g.set_token_modes(
        whitespace,
        &[
            LexerMode::DEFAULT,
            restricted_operand_mode,
            template_expression_mode,
        ],
    );
    g.set_token_modes(
        whitespace_nl,
        &[operand_mode, type_colon_mode, assertion_parameter_mode],
    );
    g.set_token_modes(
        nl_before_gt_ascii,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(
        nl_before_gt_unicode,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(
        nl_before_cont_ascii,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(
        nl_before_cont_unicode,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(
        nl_before_else,
        &[LexerMode::DEFAULT, template_expression_mode],
    );
    g.set_token_modes(asi_nl, &[LexerMode::DEFAULT, template_expression_mode]);
    g.set_token_modes(restricted_nl, &[restricted_operand_mode]);
    g.set_token_modes(html_close_comment, &[operand_mode, type_colon_mode]);
    g.set_token_modes(
        shebang,
        &[
            LexerMode::DEFAULT,
            operand_mode,
            type_colon_mode,
            restricted_operand_mode,
        ],
    );
    g.set_token_modes(
        html_open_comment,
        &[
            LexerMode::DEFAULT,
            operand_mode,
            type_colon_mode,
            restricted_operand_mode,
            template_expression_mode,
        ],
    );
    g.set_token_modes(
        singleline_block_comment,
        &[
            LexerMode::DEFAULT,
            operand_mode,
            type_colon_mode,
            restricted_operand_mode,
            template_expression_mode,
        ],
    );
    g.set_token_modes(
        block_comment,
        &[
            LexerMode::DEFAULT,
            operand_mode,
            type_colon_mode,
            template_expression_mode,
            assertion_parameter_mode,
        ],
    );
    g.set_token_modes(
        line_comment,
        &[
            LexerMode::DEFAULT,
            operand_mode,
            type_colon_mode,
            restricted_operand_mode,
            template_expression_mode,
            assertion_parameter_mode,
        ],
    );
    g.set_token_modes(regex_lit, &[LexerMode::DEFAULT, template_expression_mode]);

    for token in [identifier_token, asserts_token] {
        g.set_token_modes(
            token,
            &[
                LexerMode::DEFAULT,
                template_expression_mode,
                operand_mode,
                type_colon_mode,
                restricted_operand_mode,
            ],
        );
    }
    for token in [
        assertion_parameter_token,
        assertion_horizontal_space,
        assertion_block_comment,
    ] {
        g.set_token_modes(token, &[assertion_parameter_mode]);
    }
    g.set_token_modes(
        general_regex_start,
        &[operand_mode, type_colon_mode, restricted_operand_mode],
    );
    g.set_token_modes(regex_initial_text, &[regex_first_mode]);
    for token in [regex_escape_token, regex_class_start] {
        g.set_token_modes(token, &[regex_mode, regex_first_mode]);
    }
    // Keep `slash` mode-action-free everywhere so `prefix_alternative(regex_lit, slash, 1)` is valid.
    g.set_token_modes(slash, &[LexerMode::DEFAULT, template_expression_mode]);
    g.set_token_modes(
        divide_assign,
        &[
            LexerMode::DEFAULT,
            template_expression_mode,
            assertion_parameter_mode,
        ],
    );
    // Optional chaining `?.` uses prefix=2 to exclude `?.` before digits.
    for mode in [
        LexerMode::DEFAULT,
        template_expression_mode,
        operand_mode,
        type_colon_mode,
        restricted_operand_mode,
        assertion_parameter_mode,
    ] {
        g.mode_action(
            mode,
            qdot,
            ModeAction {
                operation: if mode == template_expression_mode {
                    MODE_STAY
                } else {
                    MODE_SWITCH
                },
                target: if mode == template_expression_mode {
                    0
                } else {
                    operand_mode.id()
                },
            }
            .with_prefix(2),
        );
    }

    // Linebreaks before `>` stay in DEFAULT so closing `>\n` of a multiline generic can still trigger ASI.
    g.mode_action(
        LexerMode::DEFAULT,
        nl_before_gt_ascii,
        ModeAction {
            operation: MODE_STAY,
            target: 0,
        }
        .with_prefix(1),
    );
    g.mode_action(
        LexerMode::DEFAULT,
        nl_before_gt_unicode,
        ModeAction {
            operation: MODE_STAY,
            target: 0,
        }
        .with_prefix(3),
    );
    // Continuation lookahead skips the linebreak byte(s) and switches to operand_mode.
    g.mode_action(
        LexerMode::DEFAULT,
        nl_before_cont_ascii,
        ModeAction {
            operation: MODE_SWITCH,
            target: operand_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        LexerMode::DEFAULT,
        nl_before_else,
        ModeAction {
            operation: MODE_SWITCH,
            target: operand_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        LexerMode::DEFAULT,
        nl_before_cont_unicode,
        ModeAction {
            operation: MODE_SWITCH,
            target: operand_mode.id(),
        }
        .with_prefix(3),
    );
    g.mode_action(
        LexerMode::DEFAULT,
        asi_nl,
        ModeAction {
            operation: MODE_SWITCH,
            target: operand_mode.id(),
        },
    );
    g.mode_action(
        restricted_operand_mode,
        restricted_nl,
        ModeAction {
            operation: MODE_SWITCH,
            target: operand_mode.id(),
        },
    );

    let code_modes = [
        LexerMode::DEFAULT,
        operand_mode,
        type_colon_mode,
        restricted_operand_mode,
        assertion_parameter_mode,
    ];
    // Restricted production triggers: line terminator immediately after ends or invalidates the statement.
    for token in [kreturn, kthrow, kbreak, kcontinue, kyield] {
        for mode in code_modes {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: restricted_operand_mode.id(),
                },
            );
        }
    }
    // `:` and `=>` enter `type_colon_mode` so `asserts` starts an assertion predicate only in return types.
    for token in [colon, arrow] {
        for mode in code_modes {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: type_colon_mode.id(),
                },
            );
        }
    }
    // Operand triggers: skip newlines and allow `/` regex literals immediately after.
    // Note: `gt`, `shr`, `ushr`, `gte`, `slash`, `regex_lit` stay mode-action-free for prefix_alternative.
    for token in [
        assign,
        plus_assign,
        minus_assign,
        multiply_assign,
        divide_assign,
        remainder_assign,
        nullish_assign,
        or_assign,
        and_assign,
        exp_assign,
        shl_assign,
        shr_assign,
        ushr_assign,
        bit_and_assign,
        bit_or_assign,
        bit_xor_assign,
        lp,
        ls,
        lb,
        exact_object_open,
        comma,
        semi,
        dot,
        question,
        and,
        or,
        coalesce,
        plus,
        minus,
        star,
        percent,
        exp,
        shl,
        lt,
        lte,
        eq,
        neq,
        strict_eq,
        strict_neq,
        tilde,
        type_union,
        type_intersection,
        caret,
        decorator_mark,
        kif,
        kelse,
        kwhile,
        kfor,
        kdo,
        kswitch,
        kcase,
        kdefault,
        ktry,
        kcatch,
        kfinally,
        kwith,
        ktypeof,
        kdelete,
        kin,
        kinstanceof,
        kawait,
        knew,
        klet,
        kvar,
        kfunction,
        kinterface,
        kenum,
        kexport,
        kimport,
        kextends,
        kimplements,
    ] {
        for mode in code_modes {
            if token == divide_assign
                && (mode == operand_mode
                    || mode == type_colon_mode
                    || mode == restricted_operand_mode)
            {
                continue;
            }
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: operand_mode.id(),
                },
            );
        }
    }
    // Statement-ending tokens switch back to DEFAULT so a following newline can trigger ASI.
    for token in [
        kof,
        ktype,
        kmeta,
        kfrom,
        as_token,
        kdeclare,
        kabstract,
        kstatic,
        kpublic,
        kprivate,
        kprotected,
        kreadonly,
        koverride,
        kunique,
        kout,
        kvoid,
        kconst,
        ktrue,
        kfalse,
        knull,
        kasync,
        kdebugger,
        knamespace,
        kmodule,
        kusing,
        kkeyof,
        kis,
        kget,
        kset,
        rp,
        rb,
        exact_object_close,
        rs,
        not,
        inc,
        dec,
        asserts_token,
        infer_token,
        satisfies_token,
        identifier_token,
        private_identifier,
        number,
        string,
    ] {
        for mode in [
            operand_mode,
            type_colon_mode,
            restricted_operand_mode,
            assertion_parameter_mode,
        ] {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: LexerMode::DEFAULT.id(),
                },
            );
        }
    }
    // Only type-colon-mode asserts can introduce an assertion return predicate.
    g.mode_action(
        type_colon_mode,
        asserts_token,
        ModeAction {
            operation: MODE_SWITCH,
            target: assertion_parameter_mode.id(),
        },
    );
    // Horizontal ASCII trivia keeps the guard. All other trivia ends it.
    for token in [
        assertion_parameter_token,
        whitespace_nl,
        line_comment,
        block_comment,
    ] {
        g.mode_action(
            assertion_parameter_mode,
            token,
            ModeAction {
                operation: MODE_SWITCH,
                target: LexerMode::DEFAULT.id(),
            },
        );
    }
    // ENTER replaces the caller mode before pushing. Closing tokens then pop to DEFAULT.
    for mode in [operand_mode, type_colon_mode, restricted_operand_mode] {
        for (token, child_mode) in [
            (template_quote, template_mode),
            (regex_start, regex_mode),
            (general_regex_start, regex_first_mode),
        ] {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_ENTER,
                    target: (LexerMode::DEFAULT.id() << 16) | child_mode.id(),
                },
            );
        }
    }

    for (token, child_mode) in [(template_quote, template_mode), (regex_start, regex_mode)] {
        g.mode_action(
            assertion_parameter_mode,
            token,
            ModeAction {
                operation: MODE_ENTER,
                target: (LexerMode::DEFAULT.id() << 16) | child_mode.id(),
            },
        );
    }

    for token in [regex_initial_text, regex_escape_token] {
        g.mode_action(
            regex_first_mode,
            token,
            ModeAction {
                operation: MODE_SWITCH,
                target: regex_mode.id(),
            },
        );
    }
    g.mode_action(
        regex_first_mode,
        regex_class_start,
        ModeAction {
            operation: MODE_ENTER,
            target: (regex_mode.id() << 16) | regex_class_mode.id(),
        },
    );
    // Prefix alternatives for nested generic closing `>>`/`>>>`/`>=` and DEFAULT-mode regex vs `/`.
    g.prefix_alternative(shr, gt, 1);
    g.prefix_alternative(ushr, gt, 1);
    g.prefix_alternative(gte, gt, 1);
    g.prefix_alternative(regex_lit, slash, 1);

    // Template-expression operand mode mirrors JSX expression operand mode so regex literals
    // like `${a.replace(/=/g, '')}` work while `${a / b / c}` and `${a /= b}` stay division.
    g.copy_lexer_mode(operand_mode, template_expression_operand_mode);
    for mode in [template_expression_mode, template_expression_operand_mode] {
        g.mode_action(
            mode,
            lb,
            ModeAction {
                operation: MODE_OPEN,
                target: 0,
            },
        );
        g.mode_action(
            mode,
            rb,
            ModeAction {
                operation: MODE_CLOSE,
                target: 0,
            },
        );
    }
    for token in [
        assign,
        plus_assign,
        minus_assign,
        multiply_assign,
        divide_assign,
        remainder_assign,
        nullish_assign,
        or_assign,
        and_assign,
        exp_assign,
        shl_assign,
        shr_assign,
        ushr_assign,
        bit_and_assign,
        bit_or_assign,
        bit_xor_assign,
        lp,
        ls,
        comma,
        semi,
        colon,
        arrow,
        dot,
        question,
        and,
        or,
        coalesce,
        plus,
        minus,
        star,
        percent,
        exp,
        shl,
        lt,
        lte,
        eq,
        neq,
        strict_eq,
        strict_neq,
        tilde,
        type_union,
        type_intersection,
        caret,
        decorator_mark,
        kif,
        kelse,
        kwhile,
        kfor,
        kdo,
        kswitch,
        kcase,
        kdefault,
        ktry,
        kcatch,
        kfinally,
        kwith,
        ktypeof,
        kdelete,
        kin,
        kinstanceof,
        kawait,
        knew,
        klet,
        kvar,
        kfunction,
        kinterface,
        kenum,
        kexport,
        kimport,
        kextends,
        kimplements,
        kreturn,
        kthrow,
        kbreak,
        kcontinue,
        kyield,
    ] {
        g.mode_action(
            template_expression_mode,
            token,
            ModeAction {
                operation: MODE_SWITCH,
                target: template_expression_operand_mode.id(),
            },
        );
        if token != divide_assign {
            g.mode_action(
                template_expression_operand_mode,
                token,
                ModeAction {
                    operation: MODE_STAY,
                    target: 0,
                },
            );
        }
    }
    g.mode_action(
        template_expression_mode,
        qdot,
        ModeAction {
            operation: MODE_SWITCH,
            target: template_expression_operand_mode.id(),
        }
        .with_prefix(2),
    );
    g.mode_action(
        template_expression_operand_mode,
        qdot,
        ModeAction {
            operation: MODE_STAY,
            target: 0,
        }
        .with_prefix(2),
    );
    g.mode_action(
        template_expression_mode,
        nl_before_gt_ascii,
        ModeAction {
            operation: MODE_STAY,
            target: 0,
        }
        .with_prefix(1),
    );
    g.mode_action(
        template_expression_mode,
        nl_before_gt_unicode,
        ModeAction {
            operation: MODE_STAY,
            target: 0,
        }
        .with_prefix(3),
    );
    g.mode_action(
        template_expression_mode,
        nl_before_cont_ascii,
        ModeAction {
            operation: MODE_SWITCH,
            target: template_expression_operand_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        template_expression_mode,
        nl_before_else,
        ModeAction {
            operation: MODE_SWITCH,
            target: template_expression_operand_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        template_expression_mode,
        nl_before_cont_unicode,
        ModeAction {
            operation: MODE_SWITCH,
            target: template_expression_operand_mode.id(),
        }
        .with_prefix(3),
    );
    g.mode_action(
        template_expression_mode,
        asi_nl,
        ModeAction {
            operation: MODE_SWITCH,
            target: template_expression_operand_mode.id(),
        },
    );
    for token in [
        kof,
        ktype,
        kmeta,
        kfrom,
        as_token,
        kdeclare,
        kabstract,
        kstatic,
        kpublic,
        kprivate,
        kprotected,
        kreadonly,
        koverride,
        kunique,
        kout,
        kvoid,
        kconst,
        ktrue,
        kfalse,
        knull,
        kasync,
        kdebugger,
        knamespace,
        kmodule,
        kusing,
        kkeyof,
        kis,
        kget,
        kset,
        rp,
        rs,
        not,
        inc,
        dec,
        asserts_token,
        infer_token,
        satisfies_token,
        identifier_token,
        private_identifier,
        number,
        string,
    ] {
        g.mode_action(
            template_expression_operand_mode,
            token,
            ModeAction {
                operation: MODE_SWITCH,
                target: template_expression_mode.id(),
            },
        );
    }
    for (token, child_mode) in [
        (template_quote, template_mode),
        (regex_start, regex_mode),
        (general_regex_start, regex_first_mode),
    ] {
        g.mode_action(
            template_expression_operand_mode,
            token,
            ModeAction {
                operation: MODE_ENTER,
                target: (template_expression_mode.id() << 16) | child_mode.id(),
            },
        );
    }

    // JSX / TSX lexer modes.
    let jsx_open_mode = g.lexer_mode("jsx_open");
    let jsx_children_mode = g.lexer_mode("jsx_children");
    let jsx_close_mode = g.lexer_mode("jsx_close");
    let jsx_expr_mode = g.lexer_mode("jsx_expression");
    let jsx_expr_operand_mode = g.lexer_mode("jsx_expression_operand");
    g.copy_lexer_mode(LexerMode::DEFAULT, jsx_expr_mode);
    g.copy_lexer_mode(operand_mode, jsx_expr_operand_mode);
    for mode in [jsx_expr_mode, jsx_expr_operand_mode] {
        g.mode_action(
            mode,
            lb,
            ModeAction {
                operation: MODE_OPEN,
                target: 0,
            },
        );
        g.mode_action(
            mode,
            rb,
            ModeAction {
                operation: MODE_CLOSE,
                target: 0,
            },
        );
    }
    g.mode_action(
        jsx_expr_mode,
        nl_before_gt_ascii,
        ModeAction {
            operation: MODE_STAY,
            target: 0,
        }
        .with_prefix(1),
    );
    g.mode_action(
        jsx_expr_mode,
        nl_before_gt_unicode,
        ModeAction {
            operation: MODE_STAY,
            target: 0,
        }
        .with_prefix(3),
    );
    g.mode_action(
        jsx_expr_mode,
        nl_before_cont_ascii,
        ModeAction {
            operation: MODE_SWITCH,
            target: jsx_expr_operand_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        jsx_expr_mode,
        nl_before_else,
        ModeAction {
            operation: MODE_SWITCH,
            target: jsx_expr_operand_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        jsx_expr_mode,
        nl_before_cont_unicode,
        ModeAction {
            operation: MODE_SWITCH,
            target: jsx_expr_operand_mode.id(),
        }
        .with_prefix(3),
    );
    g.mode_action(
        jsx_expr_mode,
        asi_nl,
        ModeAction {
            operation: MODE_SWITCH,
            target: jsx_expr_operand_mode.id(),
        },
    );
    for token in [
        assign,
        plus_assign,
        minus_assign,
        multiply_assign,
        divide_assign,
        remainder_assign,
        nullish_assign,
        or_assign,
        and_assign,
        exp_assign,
        shl_assign,
        shr_assign,
        ushr_assign,
        bit_and_assign,
        bit_or_assign,
        bit_xor_assign,
        lp,
        ls,
        comma,
        semi,
        colon,
        arrow,
        dot,
        question,
        and,
        or,
        coalesce,
        plus,
        minus,
        star,
        percent,
        exp,
        shl,
        lt,
        lte,
        eq,
        neq,
        strict_eq,
        strict_neq,
        tilde,
        type_union,
        type_intersection,
        caret,
        decorator_mark,
        kif,
        kelse,
        kwhile,
        kfor,
        kdo,
        kswitch,
        kcase,
        kdefault,
        ktry,
        kcatch,
        kfinally,
        kwith,
        ktypeof,
        kdelete,
        kin,
        kinstanceof,
        kawait,
        knew,
        klet,
        kvar,
        kfunction,
        kinterface,
        kenum,
        kexport,
        kimport,
        kextends,
        kimplements,
        kreturn,
        kthrow,
        kbreak,
        kcontinue,
        kyield,
    ] {
        g.mode_action(
            jsx_expr_mode,
            token,
            ModeAction {
                operation: MODE_SWITCH,
                target: jsx_expr_operand_mode.id(),
            },
        );
        if token != divide_assign {
            g.mode_action(
                jsx_expr_operand_mode,
                token,
                ModeAction {
                    operation: MODE_STAY,
                    target: 0,
                },
            );
        }
    }
    g.mode_action(
        jsx_expr_mode,
        qdot,
        ModeAction {
            operation: MODE_SWITCH,
            target: jsx_expr_operand_mode.id(),
        }
        .with_prefix(2),
    );
    g.mode_action(
        jsx_expr_operand_mode,
        qdot,
        ModeAction {
            operation: MODE_STAY,
            target: 0,
        }
        .with_prefix(2),
    );
    for token in [
        kof,
        ktype,
        kmeta,
        kfrom,
        as_token,
        kdeclare,
        kabstract,
        kstatic,
        kpublic,
        kprivate,
        kprotected,
        kreadonly,
        koverride,
        kunique,
        kout,
        kvoid,
        kconst,
        ktrue,
        kfalse,
        knull,
        kasync,
        kdebugger,
        knamespace,
        kmodule,
        kusing,
        kkeyof,
        kis,
        kget,
        kset,
        rp,
        rs,
        not,
        inc,
        dec,
        asserts_token,
        infer_token,
        satisfies_token,
        identifier_token,
        private_identifier,
        number,
        string,
    ] {
        g.mode_action(
            jsx_expr_operand_mode,
            token,
            ModeAction {
                operation: MODE_SWITCH,
                target: jsx_expr_mode.id(),
            },
        );
    }
    for (token, child_mode) in [(template_quote, template_mode), (regex_start, regex_mode)] {
        g.mode_action(
            jsx_expr_mode,
            token,
            ModeAction {
                operation: MODE_PUSH,
                target: child_mode.id(),
            },
        );
    }
    for (token, child_mode) in [
        (template_quote, template_mode),
        (regex_start, regex_mode),
        (general_regex_start, regex_first_mode),
    ] {
        g.mode_action(
            jsx_expr_operand_mode,
            token,
            ModeAction {
                operation: MODE_ENTER,
                target: (jsx_expr_mode.id() << 16) | child_mode.id(),
            },
        );
    }

    let jsx_ws = g.skip(
        "jsx_whitespace",
        Regex::choice([
            Regex::bytes(b" \t\r\n\x0b\x0c"),
            line_comment_re.clone(),
            block_comment_re.clone(),
        ])
        .one_or_more(),
    );
    let jsx_name_re = Regex::sequence([
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::byte(b'_'),
            Regex::byte(b'$'),
        ]),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::range(b'0', b'9'),
            Regex::bytes(b"_$-"),
        ])
        .zero_or_more(),
    ]);
    let jsx_name = g.terminal("jsx_identifier", jsx_name_re.clone(), true);
    let jsx_dot = g.terminal("jsx_dot", Regex::byte(b'.'), false);
    let jsx_colon = g.terminal("jsx_colon", Regex::byte(b':'), false);
    let jsx_eq = g.terminal("jsx_assign", Regex::byte(b'='), false);
    let jsx_string = g.terminal(
        "jsx_string",
        Regex::choice([
            Regex::sequence([
                Regex::byte(b'"'),
                not_bytes(b"\"").zero_or_more(),
                Regex::byte(b'"'),
            ]),
            Regex::sequence([
                Regex::byte(b'\''),
                not_bytes(b"'").zero_or_more(),
                Regex::byte(b'\''),
            ]),
        ]),
        true,
    );
    let jsx_type_args = g.terminal(
        "jsx_type_arguments",
        Regex::sequence([
            Regex::byte(b'<'),
            Regex::choice([
                not_bytes(b"<>"),
                Regex::sequence([
                    Regex::byte(b'<'),
                    not_bytes(b"<>").zero_or_more(),
                    Regex::byte(b'>'),
                ]),
            ])
            .one_or_more(),
            Regex::byte(b'>'),
        ]),
        false,
    );
    let jsx_self_close = g.terminal("jsx_self_close", Regex::literal("/>"), false);
    let jsx_open_gt = g.terminal("jsx_open_gt", Regex::byte(b'>'), false);
    let jsx_expr_open = g.terminal("jsx_expr_open", Regex::byte(b'{'), false);
    let jsx_text = g.terminal("jsx_text", not_bytes(b"<>{}").one_or_more(), true);
    let jsx_close_open = g.terminal("jsx_close_open", Regex::literal("</"), false);
    let jsx_close_gt = g.terminal("jsx_close_gt", Regex::byte(b'>'), false);
    let jsx_frag_open = g.terminal("jsx_fragment_open", Regex::literal("<>"), false);
    let jsx_child_tag_open = g.terminal(
        "jsx_child_tag_open",
        Regex::sequence([
            Regex::byte(b'<'),
            Regex::choice([
                Regex::range(b'a', b'z'),
                Regex::range(b'A', b'Z'),
                Regex::bytes(b"_$"),
            ]),
        ]),
        false,
    );
    let jsx_tag_name_full = Regex::sequence([
        jsx_name_re.clone(),
        Regex::sequence([Regex::bytes(b".:"), jsx_name_re.clone()]).zero_or_more(),
    ]);
    let jsx_tag_open_re = if typescript {
        let opt_ws = Regex::bytes(b" \t\r\n").zero_or_more();
        let req_ws = Regex::bytes(b" \t\r\n").one_or_more();
        let opt_type = Regex::sequence([
            Regex::byte(b'<'),
            Regex::choice([
                not_bytes(b"<>;{}\r\n"),
                Regex::sequence([
                    Regex::byte(b'<'),
                    not_bytes(b"<>;{}\r\n").zero_or_more(),
                    Regex::byte(b'>'),
                ]),
            ])
            .one_or_more(),
            Regex::byte(b'>'),
        ])
        .optional();
        let braced_0 = Regex::sequence([
            Regex::byte(b'{'),
            not_bytes(b"{}").zero_or_more(),
            Regex::byte(b'}'),
        ]);
        let braced_1 = Regex::sequence([
            Regex::byte(b'{'),
            Regex::choice([not_bytes(b"{}"), braced_0]).zero_or_more(),
            Regex::byte(b'}'),
        ]);
        let braced_2 = Regex::sequence([
            Regex::byte(b'{'),
            Regex::choice([not_bytes(b"{}"), braced_1]).zero_or_more(),
            Regex::byte(b'}'),
        ]);
        let braced_3 = Regex::sequence([
            Regex::byte(b'{'),
            Regex::choice([not_bytes(b"{}"), braced_2]).zero_or_more(),
            Regex::byte(b'}'),
        ]);
        let braced_4 = Regex::sequence([
            Regex::byte(b'{'),
            Regex::choice([not_bytes(b"{}"), braced_3]).zero_or_more(),
            Regex::byte(b'}'),
        ]);
        let jsx_entity_re = Regex::sequence([
            Regex::byte(b'&'),
            Regex::choice([
                Regex::bytes(b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789")
                    .one_or_more(),
                Regex::sequence([Regex::byte(b'#'), Regex::range(b'0', b'9').one_or_more()]),
                Regex::sequence([
                    Regex::literal("#x"),
                    Regex::bytes(b"0123456789abcdefABCDEF").one_or_more(),
                ]),
            ]),
            Regex::byte(b';'),
        ]);
        let child_lookahead = Regex::sequence([
            Regex::choice([not_bytes(b";{}"), jsx_entity_re, braced_4]).zero_or_more(),
            Regex::choice([Regex::literal("</"), Regex::literal("/>")]),
        ]);
        let attr_lookahead = Regex::choice([
            Regex::sequence([
                jsx_name_re.clone(),
                Regex::choice([
                    Regex::byte(b'='),
                    Regex::sequence([opt_ws.clone(), Regex::literal("/>")]),
                    Regex::sequence([opt_ws.clone(), Regex::byte(b'>'), child_lookahead.clone()]),
                    Regex::sequence([
                        req_ws.clone(),
                        jsx_name_re.clone(),
                        opt_ws.clone(),
                        Regex::choice([
                            Regex::sequence([Regex::byte(b'='), Regex::bytes(b"\"'{")]),
                            Regex::literal("/>"),
                            Regex::sequence([Regex::byte(b'>'), child_lookahead.clone()]),
                        ]),
                    ]),
                ]),
            ]),
            Regex::sequence([Regex::byte(b'{'), opt_ws.clone(), Regex::literal("...")]),
        ]);
        Regex::sequence([
            Regex::byte(b'<'),
            jsx_tag_name_full,
            opt_type,
            Regex::choice([
                Regex::sequence([req_ws, attr_lookahead]),
                Regex::sequence([opt_ws, Regex::literal("/>")]),
                Regex::sequence([Regex::byte(b'>'), child_lookahead]),
            ]),
        ])
    } else {
        Regex::sequence([
            Regex::byte(b'<'),
            Regex::choice([
                Regex::range(b'a', b'z'),
                Regex::range(b'A', b'Z'),
                Regex::bytes(b"_$"),
            ]),
        ])
    };
    let jsx_tag_open = g.terminal("jsx_tag_open", jsx_tag_open_re, false);

    g.set_token_modes(jsx_ws, &[jsx_open_mode, jsx_close_mode]);
    g.set_token_modes(jsx_name, &[jsx_open_mode, jsx_close_mode]);
    g.set_token_modes(jsx_dot, &[jsx_open_mode, jsx_close_mode]);
    g.set_token_modes(jsx_colon, &[jsx_open_mode, jsx_close_mode]);
    g.set_token_modes(jsx_eq, &[jsx_open_mode]);
    g.set_token_modes(jsx_string, &[jsx_open_mode]);
    g.set_token_modes(jsx_type_args, &[jsx_open_mode]);
    g.set_token_modes(jsx_self_close, &[jsx_open_mode]);
    g.set_token_modes(jsx_open_gt, &[jsx_open_mode]);
    g.set_token_modes(jsx_expr_open, &[jsx_open_mode, jsx_children_mode]);
    g.set_token_modes(jsx_text, &[jsx_children_mode]);
    g.set_token_modes(jsx_close_open, &[jsx_children_mode]);
    g.set_token_modes(jsx_close_gt, &[jsx_close_mode]);
    g.set_token_modes(jsx_child_tag_open, &[jsx_children_mode]);
    g.set_token_modes(
        jsx_frag_open,
        &[
            LexerMode::DEFAULT,
            operand_mode,
            type_colon_mode,
            restricted_operand_mode,
            template_expression_mode,
            template_expression_operand_mode,
            jsx_expr_mode,
            jsx_expr_operand_mode,
            jsx_children_mode,
        ],
    );
    g.set_token_modes(
        jsx_tag_open,
        &[
            operand_mode,
            type_colon_mode,
            restricted_operand_mode,
            template_expression_operand_mode,
            jsx_expr_operand_mode,
        ],
    );
    for mode in [
        LexerMode::DEFAULT,
        operand_mode,
        type_colon_mode,
        restricted_operand_mode,
    ] {
        g.mode_action(
            mode,
            jsx_frag_open,
            ModeAction {
                operation: MODE_ENTER,
                target: (LexerMode::DEFAULT.id() << 16) | jsx_children_mode.id(),
            },
        );
        if mode != LexerMode::DEFAULT {
            g.mode_action(
                mode,
                jsx_tag_open,
                ModeAction {
                    operation: MODE_ENTER,
                    target: (LexerMode::DEFAULT.id() << 16) | jsx_open_mode.id(),
                }
                .with_prefix(1),
            );
        }
    }
    g.mode_action(
        template_expression_mode,
        jsx_frag_open,
        ModeAction {
            operation: MODE_PUSH,
            target: jsx_children_mode.id(),
        },
    );
    g.mode_action(
        template_expression_operand_mode,
        jsx_frag_open,
        ModeAction {
            operation: MODE_ENTER,
            target: (template_expression_mode.id() << 16) | jsx_children_mode.id(),
        },
    );
    g.mode_action(
        template_expression_operand_mode,
        jsx_tag_open,
        ModeAction {
            operation: MODE_ENTER,
            target: (template_expression_mode.id() << 16) | jsx_open_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        jsx_expr_mode,
        jsx_frag_open,
        ModeAction {
            operation: MODE_PUSH,
            target: jsx_children_mode.id(),
        },
    );
    g.mode_action(
        jsx_expr_operand_mode,
        jsx_frag_open,
        ModeAction {
            operation: MODE_ENTER,
            target: (jsx_expr_mode.id() << 16) | jsx_children_mode.id(),
        },
    );
    g.mode_action(
        jsx_expr_operand_mode,
        jsx_tag_open,
        ModeAction {
            operation: MODE_ENTER,
            target: (jsx_expr_mode.id() << 16) | jsx_open_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        jsx_children_mode,
        jsx_frag_open,
        ModeAction {
            operation: MODE_PUSH,
            target: jsx_children_mode.id(),
        },
    );
    g.mode_action(
        jsx_children_mode,
        jsx_child_tag_open,
        ModeAction {
            operation: MODE_PUSH,
            target: jsx_open_mode.id(),
        }
        .with_prefix(1),
    );
    g.mode_action(
        jsx_children_mode,
        jsx_close_open,
        ModeAction {
            operation: MODE_SWITCH,
            target: jsx_close_mode.id(),
        },
    );
    for mode in [jsx_open_mode, jsx_children_mode] {
        g.mode_action(
            mode,
            jsx_expr_open,
            ModeAction {
                operation: MODE_PUSH,
                target: jsx_expr_operand_mode.id(),
            },
        );
    }
    g.mode_action(
        jsx_open_mode,
        jsx_open_gt,
        ModeAction {
            operation: MODE_SWITCH,
            target: jsx_children_mode.id(),
        },
    );
    for (mode, tok) in [
        (jsx_open_mode, jsx_self_close),
        (jsx_close_mode, jsx_close_gt),
    ] {
        g.mode_action(
            mode,
            tok,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
    }

    let doc = g.nonterminal("program", true);
    let stmts = g.nonterminal("statements", false);
    let stmt = g.nonterminal("statement", false);
    let non_if_stmt = g.nonterminal("non_if_statement", false);
    let control_stmt = g.nonterminal("control_statement", false);
    let matched_stmt = g.nonterminal("matched_statement", false);
    let control_matched_stmt = g.nonterminal("control_matched_statement", false);
    let unmatched_stmt = g.nonterminal("unmatched_statement", false);
    let unmatched_if = g.nonterminal("unmatched_if_statement", true);
    let matched_while = g.nonterminal("while_statement", true);
    let unmatched_while = g.nonterminal("unmatched_while_statement", true);
    let matched_for = g.nonterminal("for_statement", true);
    let unmatched_for = g.nonterminal("unmatched_for_statement", true);
    let decl = g.nonterminal("declaration", false);
    let export_decl = g.nonterminal("export_declaration", true);
    let import_decl = g.nonterminal("import_declaration", true);
    let import_names = g.nonterminal("import_names", false);
    let import_name = g.nonterminal("import_name", true);
    let imported_type_name = g.nonterminal("imported_type_name", true);
    let import_clause = g.nonterminal("import_clause", false);
    let export_names = g.nonterminal("export_names", false);
    let trailing_export_names = g.nonterminal("trailing_export_names", false);
    let export_name = g.nonterminal("export_name", true);
    let exported_type_name = g.nonterminal("exported_type_name", true);
    let variable = g.nonterminal("variable_declaration", true);
    let var_statement = g.nonterminal("var_statement", true);
    let vars = g.nonterminal("variable_declarators", false);
    let var = g.nonterminal("variable_declarator", true);
    let binding_pattern = g.nonterminal("binding_pattern", true);
    let object_binding_pattern = g.nonterminal("object_binding_pattern", true);
    let binding_properties = g.nonterminal("binding_properties", false);
    let binding_property = g.nonterminal("binding_property", true);
    let rest_binding = g.nonterminal("rest_binding", true);
    let array_binding_pattern = g.nonterminal("array_binding_pattern", true);
    let array_binding_contents = g.nonterminal("array_binding_contents", false);
    let array_binding_tail = g.nonterminal("array_binding_tail", false);
    let binding_element = g.nonterminal("binding_element", true);
    let array_rest_binding = g.nonterminal("array_rest_binding", true);
    let function = g.nonterminal("function_declaration", true);
    let function_expression = g.nonterminal("function_expression", true);
    let params = g.nonterminal("parameters", false);
    let runtime_params = g.nonterminal("runtime_parameters", false);
    let runtime_param_list = g.nonterminal("runtime_parameter_list", false);
    let trailing_runtime_param_list = g.nonterminal("trailing_runtime_parameter_list", false);
    let runtime_param = g.nonterminal("runtime_parameter", true);
    let typed_arrow_params = g.nonterminal("typed_arrow_parameters", false);
    let typed_arrow_param = g.nonterminal("typed_arrow_parameter", true);
    let typed_object_arrow_parameter = g.nonterminal("typed_object_arrow_parameter", true);
    let untyped_arrow_tail = g.nonterminal("untyped_arrow_tail", false);
    let untyped_arrow_param = g.nonterminal("untyped_arrow_parameter", true);
    let untyped_rest_arrow_param = g.nonterminal("untyped_rest_arrow_parameter", true);
    let arrow_function = g.nonterminal("arrow_function", true);
    let arrow_body = g.nonterminal("arrow_body", false);
    let param = g.nonterminal("parameter", true);
    let param_modifiers = g.nonterminal("parameter_modifiers", false);
    let nonempty_param_modifiers = g.nonterminal("nonempty_parameter_modifiers", false);
    let param_list = g.nonterminal("parameter_list", false);
    let trailing_param_list = g.nonterminal("trailing_parameter_list", false);
    let block = g.nonterminal("statement_block", true);
    let switch_statement = g.nonterminal("switch_statement", true);
    let switch_clauses = g.nonterminal("switch_clauses", false);
    let switch_clause = g.nonterminal("switch_clause", true);
    let break_statement = g.nonterminal("break_statement", true);
    let ty = g.nonterminal("type", true);
    let property_keyword_identifier_name = g.nonterminal("property_keyword_identifier_name", false);
    let property_keyword_identifier = g.nonterminal("property_keyword_identifier", false);
    let void_type_qualified_name = g.nonterminal("void_type_qualified_name", false);
    let void_type_identifier_name = g.nonterminal("void_type_identifier_name", false);
    let void_type_identifier = g.nonterminal("void_type_identifier", false);
    let type_qualified_name = g.nonterminal("type_qualified_name", false);
    let type_identifier_name = g.nonterminal("type_identifier_name", false);
    let type_identifier = g.nonterminal("type_identifier", false);
    let function_type = g.nonterminal("function_type", true);
    let constructor_type = g.nonterminal("constructor_type", true);
    let parenthesized_type = g.nonterminal("parenthesized_type", true);
    let parenthesized_type_query = g.nonterminal("parenthesized_type_query", true);
    let typeof_type_query = g.nonterminal("typeof_type_query", true);
    let template_literal_type = g.nonterminal("template_literal_type", true);
    let template_type_parts = g.nonterminal("template_type_parts", true);
    let template_type_substitution = g.nonterminal("template_type_substitution", true);
    let tuple_type = g.nonterminal("tuple_type", true);
    let tuple_elements = g.nonterminal("tuple_elements", false);
    let trailing_tuple_elements = g.nonterminal("trailing_tuple_elements", false);
    let tuple_element = g.nonterminal("tuple_element", false);
    let named_tuple_element = g.nonterminal("named_tuple_element", true);
    let optional_tuple_type = g.nonterminal("optional_tuple_type", true);
    let rest_tuple_type = g.nonterminal("rest_tuple_type", true);
    let parenthesized_nontrivial_intersection =
        g.nonterminal("parenthesized_nontrivial_intersection", true);
    let keyof_type = g.nonterminal("keyof_type", true);
    let infer_type = g.nonterminal("infer_type", true);
    let mapped_type = g.nonterminal("mapped_type", true);
    let mapped_type_member = g.nonterminal("mapped_type_member", true);
    let mapped_type_optional = g.nonterminal("mapped_type_optional", false);
    let mapped_type_terminator = g.nonterminal("mapped_type_terminator", false);
    let conditional_type = g.nonterminal("conditional_type", true);
    let type_predicate = g.nonterminal("type_predicate", true);
    let assertion_predicate = g.nonterminal("assertion_predicate", true);
    let assertion_type_predicate = g.nonterminal("assertion_type_predicate", true);
    let assertion_parameter_name = g.nonterminal("assertion_parameter_name", false);
    let assertion_parameter_identifier = g.nonterminal("assertion_parameter_identifier", false);
    let parenthesized_union = g.nonterminal("parenthesized_union", false);
    let union = g.nonterminal("union_type", false);
    let readonly_union_member = g.nonterminal("readonly_intersection_type", false);
    let readonly_type = g.nonterminal("readonly_type", true);
    let leading_union = g.nonterminal("leading_union_type", true);
    let leading_intersection = g.nonterminal("leading_intersection_type", true);
    let type_atom = g.nonterminal("type_atom", false);
    let intersection = g.nonterminal("intersection_type", false);
    let type_postfix = g.nonterminal("type_postfix", false);
    let type_arguments = g.nonterminal("type_arguments", false);
    let generic_parameters = g.nonterminal("generic_parameters", true);
    let generic_parameter_list = g.nonterminal("generic_parameter_list", false);
    let trailing_generic_parameter_list = g.nonterminal("trailing_generic_parameter_list", false);
    let generic_parameter = g.nonterminal("generic_parameter", true);
    let type_list = g.nonterminal("type_list", false);
    let interface = g.nonterminal("interface_declaration", true);
    let members = g.nonterminal("interface_members", false);
    let member_list = g.nonterminal("interface_member_list", false);
    let final_member = g.nonterminal("final_property_signature", true);
    let member = g.nonterminal("property_signature", true);
    let method_signature = g.nonterminal("method_signature", true);
    let final_method_signature = g.nonterminal("final_method_signature", true);
    let call_signature = g.nonterminal("call_signature", true);
    let final_call_signature = g.nonterminal("final_call_signature", true);
    let construct_signature = g.nonterminal("construct_signature", true);
    let final_construct_signature = g.nonterminal("final_construct_signature", true);
    let index_signature = g.nonterminal("index_signature", true);
    let final_index_signature = g.nonterminal("final_index_signature", true);
    let computed_type_property = g.nonterminal("computed_type_property", true);
    let computed_type_expr = g.nonterminal("computed_type_expression", true);
    let computed_type_assignment = g.nonterminal("computed_type_assignment_expression", false);
    let computed_type_or = g.nonterminal("computed_type_logical_or_expression", false);
    let computed_type_and = g.nonterminal("computed_type_logical_and_expression", false);
    let computed_type_equality = g.nonterminal("computed_type_equality_expression", false);
    let computed_type_compare = g.nonterminal("computed_type_comparison_expression", false);
    let computed_type_relational = g.nonterminal("computed_type_relational_expression", false);
    let computed_type_additive = g.nonterminal("computed_type_additive_expression", false);
    let computed_type_multiply = g.nonterminal("computed_type_multiplicative_expression", false);
    let computed_type_unary = g.nonterminal("computed_type_unary_expression", false);
    let computed_type_postfix = g.nonterminal("computed_type_postfix_expression", true);
    let computed_type_base_postfix = g.nonterminal("computed_type_base_postfix_expression", true);
    let computed_type_primary = g.nonterminal("computed_type_primary_expression", false);
    let alias = g.nonterminal("type_alias_declaration", true);
    let enumeration = g.nonterminal("enum_declaration", true);
    let enum_members = g.nonterminal("enum_members", false);
    let enum_member_list = g.nonterminal("enum_member_list", false);
    let enum_member = g.nonterminal("enum_member", true);
    let class = g.nonterminal("class_declaration", true);
    let class_expression = g.nonterminal("class_expression", true);
    let class_modifiers = g.nonterminal("class_modifiers", false);
    let class_extends = g.nonterminal("class_extends", false);
    let class_expression_extends = g.nonterminal("class_expression_extends", false);
    let class_expression_implements = g.nonterminal("class_expression_implements", false);
    let decorators = g.nonterminal("decorators", false);
    let decorator = g.nonterminal("decorator", true);
    let qualified_name = g.nonterminal("qualified_name", false);
    let indexed_constructor_target = g.nonterminal("indexed_constructor_target", false);
    let implements_list = g.nonterminal("implements_list", false);
    let member_modifiers = g.nonterminal("member_modifiers", false);
    let class_keyword_identifier = g.nonterminal("class_keyword_identifier", false);
    let class_members = g.nonterminal("class_members", false);
    let class_members_body = g.nonterminal("class_members_body", false);
    let open_class_member = g.nonterminal("open_class_member", false);
    let class_member = g.nonterminal("class_member", true);
    let async_field_identifier = g.nonterminal("async_field_identifier", true);
    let contextual_field_identifier = g.nonterminal("contextual_field_identifier", false);
    let get_accessor = g.nonterminal("get_accessor", true);
    let set_accessor = g.nonterminal("set_accessor", true);
    let setter_parameter = g.nonterminal("setter_parameter", true);
    let decorated_declaration = g.nonterminal("decorated_declaration", false);
    let ret = g.nonterminal("return_statement", true);
    let matched_if = g.nonterminal("if_statement", true);
    let expr = g.nonterminal("expression", true);
    let assignment_expr = g.nonterminal("assignment_expression", false);
    let conditional = g.nonterminal("conditional_expression", true);
    let statement_conditional = g.nonterminal("statement_conditional_expression", true);
    let parenthesized_name = g.nonterminal("parenthesized_identifier", true);
    let parenthesized_default = g.nonterminal("parenthesized_default_assignment", true);
    let parenthesized_sequence = g.nonterminal("parenthesized_sequence_expression", true);
    let parenthesized_shared_sequence =
        g.nonterminal("parenthesized_shared_sequence_expression", true);
    let shared_paren_item = g.nonterminal("shared_paren_item", false);
    let shared_paren_list = g.nonterminal("shared_paren_list", false);
    let shared_paren_prefix = g.nonterminal("shared_paren_prefix", false);
    let arrow_only_param = g.nonterminal("arrow_only_parameter", false);
    let arrow_only_tail = g.nonterminal("arrow_only_tail", false);
    let sequence_expression = g.nonterminal("sequence_expression", true);
    let bare_assignment = g.nonterminal("identifier_assignment", true);
    let bare_name = g.nonterminal("parenthesized_identifier_expression", false);
    let nonbare_assignment = g.nonterminal("parenthesized_assignment_expression", false);
    let nonbare_conditional = g.nonterminal("parenthesized_conditional_expression", true);
    let nonbare_or = g.nonterminal("parenthesized_logical_or_expression", false);
    let nonbare_and = g.nonterminal("parenthesized_logical_and_expression", false);
    let nonbare_equality = g.nonterminal("parenthesized_equality_expression", false);
    let nonbare_compare = g.nonterminal("parenthesized_comparison_expression", false);
    let nonbare_relational = g.nonterminal("parenthesized_relational_expression", false);
    let nonbare_additive = g.nonterminal("parenthesized_additive_expression", false);
    let nonbare_multiply = g.nonterminal("parenthesized_multiplicative_expression", false);
    let nonbare_unary = g.nonterminal("parenthesized_unary_expression", false);
    let nonbare_postfix = g.nonterminal("parenthesized_postfix_expression", true);
    let nonbare_primary = g.nonterminal("parenthesized_primary_expression", false);
    let parenthesized_object_candidate = g.nonterminal("parenthesized_object_candidate", true);
    let candidate_expr = g.nonterminal("object_candidate_expression", true);
    let candidate_expr_list = g.nonterminal("candidate_expression_list", false);
    let candidate_assignment = g.nonterminal("object_candidate_assignment_expression", false);
    let candidate_or = g.nonterminal("object_candidate_logical_or_expression", false);
    let candidate_and = g.nonterminal("object_candidate_logical_and_expression", false);
    let candidate_equality = g.nonterminal("object_candidate_equality_expression", false);
    let candidate_compare = g.nonterminal("object_candidate_comparison_expression", false);
    let candidate_relational = g.nonterminal("object_candidate_relational_expression", false);
    let candidate_additive = g.nonterminal("object_candidate_additive_expression", false);
    let candidate_multiply = g.nonterminal("object_candidate_multiplicative_expression", false);
    let candidate_unary = g.nonterminal("object_candidate_unary_expression", false);
    let candidate_postfix = g.nonterminal("object_candidate_postfix_expression", true);
    let candidate_primary = g.nonterminal("object_candidate_primary_expression", false);
    let candidate_array = g.nonterminal("candidate_array", true);
    let noncandidate_array = g.nonterminal("noncandidate_array", true);
    let candidate_array_elements = g.nonterminal("candidate_array_elements", false);
    let candidate_array_tail = g.nonterminal("candidate_array_tail", false);
    let noncandidate_array_elements = g.nonterminal("noncandidate_array_elements", false);
    let array_element_tail = g.nonterminal("array_element_tail", false);
    let array_identifier_expr = g.nonterminal("array_identifier_expression", true);
    let array_identifier_assignment =
        g.nonterminal("array_identifier_assignment_expression", false);
    let array_identifier_or = g.nonterminal("array_identifier_logical_or_expression", false);
    let array_identifier_and = g.nonterminal("array_identifier_logical_and_expression", false);
    let array_identifier_equality = g.nonterminal("array_identifier_equality_expression", false);
    let array_identifier_compare = g.nonterminal("array_identifier_comparison_expression", false);
    let array_identifier_relational =
        g.nonterminal("array_identifier_relational_expression", false);
    let array_identifier_additive = g.nonterminal("array_identifier_additive_expression", false);
    let array_identifier_multiply =
        g.nonterminal("array_identifier_multiplicative_expression", false);
    let array_identifier_unary = g.nonterminal("array_identifier_unary_expression", false);
    let array_identifier_postfix = g.nonterminal("array_identifier_postfix_expression", true);
    let array_identifier_primary = g.nonterminal("array_identifier_primary_expression", false);
    let array_value_expr = g.nonterminal("array_value_expression", true);
    let array_value_assignment = g.nonterminal("array_value_assignment_expression", false);
    let array_value_conditional = g.nonterminal("array_value_conditional_expression", true);
    let array_value_or = g.nonterminal("array_value_logical_or_expression", false);
    let array_value_and = g.nonterminal("array_value_logical_and_expression", false);
    let array_value_equality = g.nonterminal("array_value_equality_expression", false);
    let array_value_compare = g.nonterminal("array_value_comparison_expression", false);
    let array_value_relational = g.nonterminal("array_value_relational_expression", false);
    let array_value_additive = g.nonterminal("array_value_additive_expression", false);
    let array_value_multiply = g.nonterminal("array_value_multiplicative_expression", false);
    let array_value_unary = g.nonterminal("array_value_unary_expression", false);
    let array_value_postfix = g.nonterminal("array_value_postfix_expression", true);
    let array_value_primary = g.nonterminal("array_value_primary_expression", false);
    let nullish = g.nonterminal("nullish_expression", true);
    let statement_nullish = g.nonterminal("statement_nullish_expression", true);
    let compound_assignment = g.nonterminal("compound_assignment_operator", false);
    let statement_expr = g.nonterminal("statement_expression", false);
    let statement_assignment = g.nonterminal("statement_assignment", false);
    let statement_logical_or = g.nonterminal("statement_logical_or", false);
    let statement_logical_and = g.nonterminal("statement_logical_and", false);
    let statement_equality = g.nonterminal("statement_equality", false);
    let statement_compare = g.nonterminal("statement_compare", false);
    let statement_relational = g.nonterminal("statement_relational", false);
    let statement_asserted_compare = g.nonterminal("statement_asserted_compare", false);
    let statement_satisfies_expression = g.nonterminal("statement_satisfies_expression", true);
    let statement_additive = g.nonterminal("statement_additive", false);
    let statement_multiply = g.nonterminal("statement_multiply", false);
    let statement_unary = g.nonterminal("statement_unary", false);
    let statement_postfix = g.nonterminal("statement_postfix_expression", true);
    let statement_taggable_postfix = g.nonterminal("statement_taggable_postfix_expression", true);
    let statement_tagged_template = g.nonterminal("statement_tagged_template_expression", true);
    let statement_primary = g.nonterminal("statement_primary", false);
    let statement_call = g.nonterminal("statement_call_expression", true);
    let object_literal = g.nonterminal("object_literal", true);
    let candidate_object = g.nonterminal("candidate_object", true);
    let noncandidate_object = g.nonterminal("noncandidate_object", true);
    let import_meta = g.nonterminal("import_meta", true);
    let type_assertion = g.nonterminal("type_assertion", true);
    let keyof_type_assertion = g.nonterminal("keyof_type_assertion", true);
    let assertion_intersection = g.nonterminal("assertion_intersection", true);
    let assertion_union = g.nonterminal("assertion_union", true);
    let leading_assertion_union = g.nonterminal("leading_assertion_union", true);
    let leading_assertion_intersection = g.nonterminal("leading_assertion_intersection", true);
    let function_type_assertion = g.nonterminal("function_type_assertion", true);
    let function_assertion_intersection = g.nonterminal("function_assertion_intersection", true);
    let conditional_type_assertion = g.nonterminal("conditional_type_assertion", true);
    let assertion_target = g.nonterminal("assertion_target", true);
    let candidate_object_properties = g.nonterminal("candidate_object_properties", false);
    let candidate_object_property_tail = g.nonterminal("candidate_object_property_tail", false);
    let noncandidate_object_properties = g.nonterminal("noncandidate_object_properties", false);
    let object_property_tail = g.nonterminal("object_property_tail", false);
    let object_list_line_trivia = g.nonterminal("object_list_line_trivia", false);
    let object_property = g.nonterminal("object_property", true);
    let shorthand_property = g.nonterminal("shorthand_property", true);
    let nonshorthand_property = g.nonterminal("nonshorthand_property", true);
    let spread_property = g.nonterminal("spread_property", true);
    let spread_element = g.nonterminal("spread_element", true);
    let non_null = g.nonterminal("non_null_expression", true);
    let statement_non_null = g.nonterminal("statement_non_null_expression", true);
    let object_method = g.nonterminal("object_method", true);
    let computed_property = g.nonterminal("computed_property", true);
    let logical_or = g.nonterminal("logical_or_expression", false);
    let logical_and = g.nonterminal("logical_and_expression", false);
    let bitwise_or = g.nonterminal("bitwise_or_expression", true);
    let statement_bitwise_or = g.nonterminal("statement_bitwise_or_expression", true);
    let equality = g.nonterminal("equality_expression", false);
    let compare = g.nonterminal("comparison_expression", false);
    let relational = g.nonterminal("relational_expression", false);
    let asserted_compare = g.nonterminal("asserted_comparison_expression", false);
    let satisfies_expression = g.nonterminal("satisfies_expression", true);
    let additive = g.nonterminal("additive_expression", false);
    let multiply = g.nonterminal("multiplicative_expression", false);
    let unary = g.nonterminal("unary_expression", false);
    let postfix = g.nonterminal("postfix_expression", true);
    let taggable_postfix = g.nonterminal("taggable_postfix_expression", true);
    let tagged_template = g.nonterminal("tagged_template_expression", true);
    let primary = g.nonterminal("primary_expression", false);
    let template_string = g.nonterminal("template_string", true);
    let template_parts = g.nonterminal("template_parts", false);
    let template_substitution = g.nonterminal("template_substitution", true);
    let regular_expression = g.nonterminal("regular_expression", true);
    let regex_body = g.nonterminal("regular_expression_body", false);
    let regex_item = g.nonterminal("regular_expression_item", false);
    let regex_character = g.nonterminal("regular_expression_character", true);
    let regex_escape = g.nonterminal("regular_expression_escape", true);
    let regex_class = g.nonterminal("regular_expression_class", true);
    let regex_class_body = g.nonterminal("regular_expression_class_body", false);
    let regex_class_item = g.nonterminal("regular_expression_class_item", false);
    let regex_class_character = g.nonterminal("regular_expression_class_character", true);
    let regex_class_escape = g.nonterminal("regular_expression_class_escape", true);
    let args = g.nonterminal("arguments", false);
    let arglist = g.nonterminal("argument_list", false);
    let trailing_arglist = g.nonterminal("trailing_argument_list", false);
    let argument = g.nonterminal("argument", true);
    let elements = g.nonterminal("array_elements", false);
    let call = g.nonterminal("call_expression", true);
    let dynamic_import = g.nonterminal("dynamic_import_expression", true);
    let import_options = g.nonterminal("import_options", true);
    let opttype = g.nonterminal("optional_type", false);
    let optinit = g.nonterminal("optional_initializer", false);
    let optreturn = g.nonterminal("optional_return_type", false);
    let optelse = g.nonterminal("optional_else", false);
    let open_else = g.nonterminal("unmatched_optional_else", false);
    let empty_else = g.nonterminal("empty_optional_else", false);
    let try_statement = g.nonterminal("try_statement", true);
    let catch_clause = g.nonterminal("catch_clause", true);
    let finally_clause = g.nonterminal("finally_clause", true);

    let opt_asi = g.nonterminal("optional_asi", false);
    let stmt_end = g.nonterminal("statement_end", false);
    let member_end = g.nonterminal("member_end", false);
    let open_stmt = g.nonterminal("open_statement", false);
    let stmts_body = g.nonterminal("statements_body", false);
    let continue_statement = g.nonterminal("continue_statement", true);
    let do_statement = g.nonterminal("do_statement", true);
    let with_statement = g.nonterminal("with_statement", true);
    let debugger_statement = g.nonterminal("debugger_statement", true);
    let labeled_statement = g.nonterminal("labeled_statement", true);
    let opt_for_expr = g.nonterminal("optional_for_expression", false);
    let using_vars = g.nonterminal("using_declarators", false);
    let using_var = g.nonterminal("using_declarator", false);
    let expr_seq = g.nonterminal("expression_sequence", false);
    let stmt_expr_seq = g.nonterminal("statement_expression_sequence", false);
    let namespace_decl = g.nonterminal("namespace_declaration", true);
    let namespace_name = g.nonterminal("namespace_name", false);
    let import_attrs = g.nonterminal("import_attributes", false);

    g.production(expr_seq, [expr]);
    g.production(expr_seq, [expr_seq, comma, expr]);
    g.production(stmt_expr_seq, [statement_expr]);
    g.production(stmt_expr_seq, [stmt_expr_seq, comma, expr]);
    g.production(import_attrs, []);
    g.production(import_attrs, [kwith, object_literal]);
    g.production(import_attrs, [identifier_token, object_literal]);
    g.production(namespace_name, [identifier_name]);
    g.production(namespace_name, [namespace_name, dot, identifier_name]);
    g.production(namespace_decl, [knamespace, namespace_name, opt_asi, block]);
    g.production(namespace_decl, [kmodule, namespace_name, opt_asi, block]);
    g.production(namespace_decl, [kmodule, string, opt_asi, block]);
    g.production(namespace_decl, [kmodule, string, stmt_end]);
    g.production(
        namespace_decl,
        [kdeclare, knamespace, namespace_name, opt_asi, block],
    );
    g.production(
        namespace_decl,
        [kdeclare, kmodule, namespace_name, opt_asi, block],
    );
    g.production(namespace_decl, [kdeclare, kmodule, string, opt_asi, block]);
    g.production(namespace_decl, [kdeclare, kmodule, string, stmt_end]);
    g.production(namespace_decl, [kdeclare, identifier_token, opt_asi, block]);
    if typescript {
        g.production(namespace_decl, [identifier_token, block]);
    }
    g.production(
        namespace_decl,
        [kdeclare, kmodule, dot, identifier_name, colon, ty, stmt_end],
    );

    g.production(opt_asi, []);
    let p_opt_asi_nl = g.production_id(opt_asi, [asi_nl]);
    g.production(stmt_end, [semi]);
    let p_stmt_end_nl = g.production_id(stmt_end, [asi_nl]);
    g.allow_conflict(p_opt_asi_nl, p_stmt_end_nl, lb);
    g.production(member_end, [semi]);
    g.production(member_end, [comma]);
    g.production(member_end, [asi_nl]);
    g.production(using_vars, [using_var]);
    g.production(using_vars, [using_vars, comma, using_var]);
    g.production(using_var, [identifier_token, opttype, assign, expr]);

    g.production(doc, [stmts_body]);
    g.production(stmts_body, [stmts]);
    g.production(stmts_body, [stmts, open_stmt]);
    let mut ident_pids = Vec::new();
    let mut p_ident_satisfies = None;
    let mut p_ident_knamespace = None;
    let mut p_ident_kmodule = None;
    let mut ident_tokens = vec![
        identifier_token,
        asserts_token,
        kget,
        kset,
        koverride,
        kunique,
        kout,
        kkeyof,
        infer_token,
        satisfies_token,
        knamespace,
        kmodule,
        kusing,
    ];
    if !typescript {
        ident_tokens.push(kdeclare);
    }
    for token in ident_tokens {
        let pid = g.production_id(identifier, [token]);
        ident_pids.push((token, pid));
        if token == satisfies_token {
            p_ident_satisfies = Some(pid);
        } else if token == knamespace {
            p_ident_knamespace = Some(pid);
        } else if token == kmodule {
            p_ident_kmodule = Some(pid);
        }
    }
    g.production(identifier_name, [identifier]);
    let p_ident_name_kof = g.production_id(identifier_name, [kof]);
    let p_ident_name_ktype = g.production_id(identifier_name, [ktype]);
    let p_ident_name_kmeta = g.production_id(identifier_name, [kmeta]);
    let p_ident_name_kfrom = g.production_id(identifier_name, [kfrom]);
    if !typescript {
        // In ECMAScript, `as` is contextual (not a reserved word).
        g.production(identifier_name, [as_token]);
    }
    let ident_name_kw_pids = [
        (kof, p_ident_name_kof),
        (ktype, p_ident_name_ktype),
        (kmeta, p_ident_name_kmeta),
        (kfrom, p_ident_name_kfrom),
    ];
    if typescript {
        let p_sat = p_ident_satisfies.unwrap();
        g.allow_conflict(p_ident_name_ktype, p_sat, satisfies_token);
        g.allow_conflict(p_ident_knamespace.unwrap(), p_sat, satisfies_token);
        g.allow_conflict(p_ident_kmodule.unwrap(), p_sat, satisfies_token);
    }
    g.production(property_name, [identifier_name]);
    g.production(property_name, [private_identifier]);
    g.production(property_name, [void_type_identifier_name]);
    g.production(property_name, [property_keyword_identifier_name]);
    g.production(
        property_keyword_identifier_name,
        [property_keyword_identifier],
    );
    for token in [
        kswitch, kcase, kdefault, kbreak, kdelete, kdo, kcontinue, kwith, kdebugger, kyield, kis,
    ] {
        g.production(property_keyword_identifier, [token]);
    }
    for token in [
        ktrue,
        kfalse,
        knull,
        kreturn,
        kif,
        kelse,
        kwhile,
        kfunction,
        kclass,
        kexport,
        kimport,
        knew,
        kconst,
        klet,
        kvar,
        kasync,
        kawait,
        kextends,
        kimplements,
        kinterface,
        kenum,
    ] {
        g.production(property_name, [token]);
    }
    if typescript {
        g.production(property_name, [kdeclare]);
    }
    for token in [kthrow, ktypeof, kin, kinstanceof, kfor] {
        g.production(property_name, [token]);
    }
    for token in [ktry, kcatch, kfinally] {
        g.production(property_name, [token]);
    }
    for token in [kpublic, kprivate, kprotected, kstatic, kabstract, kreadonly] {
        g.production(property_name, [token]);
    }
    if typescript {
        g.production(property_name, [as_token]);
    }
    let p_stmts_empty = g.production_id(stmts, []);
    g.production(stmts, [stmts, stmt]);
    g.production(stmts, [stmts, asi_nl]);
    let stmt_obj_trivia = g.nonterminal("statement_object_trivia", false);
    let p_stmt_obj_trivia_empty = g.production_id(stmt_obj_trivia, []);
    g.production(stmt_obj_trivia, [stmt_obj_trivia, asi_nl]);
    let stmt_object_literal = g.nonterminal("statement_object_literal", false);
    g.production(
        stmt_object_literal,
        [lb, stmt_obj_trivia, noncandidate_object_properties, rb],
    );
    for tok in [
        asi_nl,
        identifier_token,
        asserts_token,
        kget,
        kset,
        koverride,
        kunique,
        kout,
        kkeyof,
        infer_token,
        satisfies_token,
        knamespace,
        kmodule,
        kusing,
        kis,
        kreadonly,
        kof,
        ktype,
        kmeta,
        kfrom,
        as_token,
        string,
        number,
        ls,
        kasync,
        kawait,
        knew,
        kfunction,
        kclass,
        kexport,
        kimport,
        kreturn,
        kif,
        kwhile,
        kfor,
        klet,
        kconst,
        kvar,
        ktrue,
        kfalse,
        knull,
        ktypeof,
        kthrow,
        ktry,
        kvoid,
        kswitch,
        kbreak,
        kdelete,
        kdo,
        kcontinue,
        kwith,
        kdebugger,
        kyield,
        kinterface,
        kenum,
        kdeclare,
        kabstract,
        private_identifier,
    ] {
        g.allow_conflict(p_stmts_empty, p_stmt_obj_trivia_empty, tok);
    }
    g.production(open_stmt, [stmt_expr_seq]);
    g.production(open_stmt, [stmt_object_literal]);
    g.production(open_stmt, [kreturn]);
    g.production(open_stmt, [kreturn, expr_seq]);
    g.production(open_stmt, [kthrow, expr_seq]);
    g.production(open_stmt, [kbreak]);
    g.production(open_stmt, [kbreak, identifier_name]);
    g.production(open_stmt, [kcontinue]);
    g.production(open_stmt, [kcontinue, identifier_name]);
    g.production(open_stmt, [kdebugger]);
    g.production(open_stmt, [klet, vars]);
    g.production(open_stmt, [kconst, opt_asi, vars]);
    g.production(open_stmt, [kvar, vars]);
    g.production(open_stmt, [kusing, using_vars]);
    g.production(open_stmt, [kawait, kusing, using_vars]);
    if typescript {
        g.production(open_stmt, [ktype, identifier, assign, ty]);
        g.production(
            open_stmt,
            [ktype, identifier, generic_parameters, assign, ty],
        );
        g.production(
            open_stmt,
            [kimport, identifier_name, assign, qualified_name],
        );
        g.production(
            open_stmt,
            [kexport, kimport, identifier_name, assign, qualified_name],
        );
        g.production(open_stmt, [kexport, assign, expr]);
        g.production(
            open_stmt,
            [
                kexport,
                kdefault,
                kfunction,
                identifier,
                lp,
                runtime_params,
                rp,
                optreturn,
            ],
        );
        g.production(
            open_stmt,
            [
                kexport,
                kdefault,
                kfunction,
                identifier,
                generic_parameters,
                lp,
                runtime_params,
                rp,
                optreturn,
            ],
        );
        g.production(
            open_stmt,
            [
                kexport,
                kdefault,
                kasync,
                kfunction,
                identifier,
                lp,
                runtime_params,
                rp,
                optreturn,
            ],
        );
    }
    g.production(
        open_stmt,
        [kimport, import_clause, kfrom, opt_asi, string, import_attrs],
    );
    g.production(open_stmt, [kimport, string, import_attrs]);
    g.production(open_stmt, [kexport, kdefault, expr]);
    g.production(open_stmt, [kexport, lb, rb]);
    g.production(open_stmt, [kexport, lb, export_names, rb]);
    g.production(
        open_stmt,
        [
            kexport,
            lb,
            export_names,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
        ],
    );
    g.production(
        open_stmt,
        [kexport, star, kfrom, opt_asi, string, import_attrs],
    );
    if typescript {
        g.production(
            open_stmt,
            [kimport, ktype, lb, rb, kfrom, opt_asi, string, import_attrs],
        );
        g.production(
            open_stmt,
            [
                kimport,
                ktype,
                lb,
                import_names,
                rb,
                kfrom,
                opt_asi,
                string,
                import_attrs,
            ],
        );
        g.production(
            open_stmt,
            [
                kimport,
                ktype,
                star,
                as_token,
                identifier,
                kfrom,
                opt_asi,
                string,
                import_attrs,
            ],
        );
        g.production(
            open_stmt,
            [
                kimport,
                ktype,
                identifier,
                kfrom,
                opt_asi,
                string,
                import_attrs,
            ],
        );
        g.production(
            open_stmt,
            [
                kimport,
                ktype,
                identifier,
                comma,
                lb,
                import_names,
                rb,
                kfrom,
                opt_asi,
                string,
                import_attrs,
            ],
        );
        g.production(
            open_stmt,
            [
                kimport,
                ktypeof,
                lb,
                import_names,
                rb,
                kfrom,
                opt_asi,
                string,
                import_attrs,
            ],
        );
        g.production(
            open_stmt,
            [
                kimport,
                ktypeof,
                identifier,
                kfrom,
                opt_asi,
                string,
                import_attrs,
            ],
        );
        g.production(open_stmt, [kexport, ktype, lb, rb]);
        g.production(open_stmt, [kexport, ktype, lb, export_names, rb]);
        g.production(
            open_stmt,
            [
                kexport,
                ktype,
                lb,
                export_names,
                rb,
                kfrom,
                opt_asi,
                string,
                import_attrs,
            ],
        );
        g.production(
            open_stmt,
            [kexport, ktype, star, kfrom, opt_asi, string, import_attrs],
        );
        g.production(
            open_stmt,
            [
                kexport,
                ktype,
                star,
                as_token,
                identifier_name,
                kfrom,
                opt_asi,
                string,
                import_attrs,
            ],
        );
        g.production(open_stmt, [kexport, ktype, identifier, assign, ty]);
        g.production(
            open_stmt,
            [kexport, ktype, identifier, generic_parameters, assign, ty],
        );
    }
    g.production(open_stmt, [kexport, klet, vars]);
    g.production(open_stmt, [kexport, kconst, opt_asi, vars]);
    g.production(open_stmt, [kexport, kvar, vars]);
    let open_if_consequent = g.nonterminal("open_if_consequent", false);
    g.production(open_stmt, [kif, lp, expr_seq, rp, opt_asi, open_stmt]);
    g.production(
        open_stmt,
        [
            kif,
            lp,
            expr_seq,
            rp,
            opt_asi,
            control_matched_stmt,
            kelse,
            opt_asi,
            open_stmt,
        ],
    );
    g.production(
        open_stmt,
        [
            kif,
            lp,
            expr_seq,
            rp,
            opt_asi,
            open_if_consequent,
            nl_before_else,
            kelse,
            opt_asi,
            open_stmt,
        ],
    );
    g.production(open_stmt, [kwhile, lp, expr_seq, rp, opt_asi, open_stmt]);
    g.production(open_stmt, [identifier_name, colon, open_stmt]);
    g.production(
        open_stmt,
        [
            kfor,
            lp,
            opt_for_expr,
            semi,
            opt_for_expr,
            semi,
            opt_for_expr,
            rp,
            opt_asi,
            open_stmt,
        ],
    );
    for decl_kw in [klet, kconst, kvar] {
        g.production(
            open_stmt,
            [
                kfor,
                lp,
                decl_kw,
                vars,
                semi,
                opt_for_expr,
                semi,
                opt_for_expr,
                rp,
                opt_asi,
                open_stmt,
            ],
        );
        g.production(
            open_stmt,
            [
                kfor,
                lp,
                decl_kw,
                binding_pattern,
                opt_asi,
                kin,
                expr_seq,
                rp,
                opt_asi,
                open_stmt,
            ],
        );
        g.production(
            open_stmt,
            [
                kfor,
                lp,
                decl_kw,
                binding_pattern,
                opt_asi,
                kof,
                expr,
                rp,
                opt_asi,
                open_stmt,
            ],
        );
    }
    let p_open_for_in = g.production_id(
        open_stmt,
        [kfor, lp, postfix, kin, expr_seq, rp, opt_asi, open_stmt],
    );
    g.production(
        open_stmt,
        [kfor, lp, postfix, kof, expr, rp, opt_asi, open_stmt],
    );
    g.production(stmt, [decl]);
    g.production(stmt, [decorated_declaration]);
    g.production(stmt, [export_decl]);
    g.production(stmt, [import_decl]);
    g.production(stmt, [variable]);
    g.production(stmt, [matched_stmt]);
    g.production(stmt, [unmatched_stmt]);
    g.production(non_if_stmt, [semi]);
    g.production(non_if_stmt, [ret]);
    g.production(non_if_stmt, [kthrow, expr_seq, stmt_end]);
    g.production(non_if_stmt, [try_statement]);
    g.production(non_if_stmt, [switch_statement]);
    g.production(non_if_stmt, [break_statement]);
    g.production(non_if_stmt, [continue_statement]);
    g.production(non_if_stmt, [do_statement]);
    g.production(non_if_stmt, [with_statement]);
    g.production(non_if_stmt, [debugger_statement]);
    g.production(non_if_stmt, [labeled_statement]);
    g.production(non_if_stmt, [block]);
    g.production(non_if_stmt, [stmt_object_literal, stmt_end]);
    g.production(non_if_stmt, [stmt_expr_seq, stmt_end]);
    g.production(
        non_if_stmt,
        [
            kfunction,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
            args,
            stmt_end,
        ],
    );
    g.production(
        non_if_stmt,
        [
            kfunction,
            star,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
            args,
            stmt_end,
        ],
    );
    g.production(continue_statement, [kcontinue, semi]);
    g.production(continue_statement, [kcontinue, restricted_nl]);
    g.production(continue_statement, [kcontinue, identifier_name, stmt_end]);
    g.production(continue_statement, [kcontinue, kasync, stmt_end]);
    g.production(continue_statement, [kcontinue, kawait, stmt_end]);
    g.production(debugger_statement, [kdebugger, stmt_end]);
    let p_do_bare = g.production_id(
        do_statement,
        [kdo, opt_asi, control_stmt, opt_asi, kwhile, lp, expr, rp],
    );
    let p_do_semi = g.production_id(
        do_statement,
        [
            kdo,
            opt_asi,
            control_stmt,
            opt_asi,
            kwhile,
            lp,
            expr,
            rp,
            semi,
        ],
    );
    g.commit_shift(p_do_bare, p_do_semi, semi);
    g.production(
        with_statement,
        [kwith, lp, expr, rp, opt_asi, control_matched_stmt],
    );
    g.production(
        labeled_statement,
        [identifier_name, colon, control_matched_stmt],
    );
    g.production(labeled_statement, [kasync, colon, control_matched_stmt]);
    g.production(labeled_statement, [kawait, colon, control_matched_stmt]);
    g.production(matched_stmt, [non_if_stmt]);
    g.production(matched_stmt, [matched_if]);
    g.production(matched_stmt, [matched_while]);
    g.production(matched_stmt, [matched_for]);
    g.production(control_matched_stmt, [matched_stmt]);
    g.production(control_matched_stmt, [var_statement]);
    g.production(control_stmt, [control_matched_stmt]);
    g.production(control_stmt, [unmatched_stmt]);
    g.production(unmatched_stmt, [unmatched_if]);
    g.production(unmatched_stmt, [unmatched_while]);
    g.production(unmatched_stmt, [unmatched_for]);
    g.production(export_decl, [kexport, decl]);
    g.production(export_decl, [decorators, kexport, class]);
    g.production(export_decl, [decorators, kexport, kdefault, class]);
    g.production(export_decl, [kexport, variable]);
    g.production(export_decl, [kexport, kdefault, expr, stmt_end]);
    if typescript {
        g.production(export_decl, [kexport, kdefault, interface]);
        g.production(export_decl, [kexport, assign, expr, stmt_end]);
        g.production(
            export_decl,
            [
                kexport,
                kdefault,
                kfunction,
                identifier,
                lp,
                runtime_params,
                rp,
                optreturn,
                stmt_end,
            ],
        );
        g.production(
            export_decl,
            [
                kexport,
                kdefault,
                kfunction,
                identifier,
                generic_parameters,
                lp,
                runtime_params,
                rp,
                optreturn,
                stmt_end,
            ],
        );
        g.production(
            export_decl,
            [
                kexport,
                kdefault,
                kasync,
                kfunction,
                identifier,
                lp,
                runtime_params,
                rp,
                optreturn,
                stmt_end,
            ],
        );
        g.production(
            export_decl,
            [
                kexport,
                kdefault,
                kabstract,
                kclass,
                identifier,
                class_extends,
                implements_list,
                opt_asi,
                lb,
                class_members_body,
                rb,
            ],
        );
        g.production(
            export_decl,
            [
                kexport,
                kdefault,
                kabstract,
                kclass,
                identifier,
                generic_parameters,
                class_extends,
                implements_list,
                opt_asi,
                lb,
                class_members_body,
                rb,
            ],
        );
    }
    g.production(export_decl, [kexport, lb, rb, stmt_end]);
    g.production(
        export_decl,
        [
            kexport,
            lb,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(export_decl, [kexport, lb, export_names, rb, stmt_end]);
    g.production(
        export_decl,
        [kexport, lb, trailing_export_names, rb, stmt_end],
    );
    g.production(
        export_decl,
        [
            kexport,
            lb,
            export_names,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        export_decl,
        [
            kexport,
            lb,
            trailing_export_names,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(export_decl, [kexport, ktype, lb, rb, stmt_end]);
    g.production(
        export_decl,
        [
            kexport,
            ktype,
            lb,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        export_decl,
        [kexport, ktype, lb, export_names, rb, stmt_end],
    );
    g.production(
        export_decl,
        [kexport, ktype, lb, trailing_export_names, rb, stmt_end],
    );
    g.production(
        export_decl,
        [
            kexport,
            ktype,
            lb,
            export_names,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        export_decl,
        [
            kexport,
            ktype,
            lb,
            trailing_export_names,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        export_decl,
        [
            kexport,
            star,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    if typescript {
        g.production(
            export_decl,
            [
                kexport,
                ktype,
                star,
                kfrom,
                opt_asi,
                string,
                import_attrs,
                stmt_end,
            ],
        );
        g.production(
            export_decl,
            [
                kexport,
                ktype,
                star,
                as_token,
                identifier_name,
                kfrom,
                opt_asi,
                string,
                import_attrs,
                stmt_end,
            ],
        );
        g.production(
            export_decl,
            [
                kexport,
                ktype,
                star,
                as_token,
                string,
                kfrom,
                opt_asi,
                string,
                import_attrs,
                stmt_end,
            ],
        );
    }
    g.production(
        export_decl,
        [
            kexport,
            star,
            as_token,
            identifier_name,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        export_decl,
        [
            kexport,
            star,
            as_token,
            string,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(export_names, [export_name]);
    g.production(export_names, [export_names, comma, export_name]);
    g.production(trailing_export_names, [export_names, comma]);
    g.production(export_name, [identifier_name]);
    g.production(export_name, [identifier_name, as_token, property_name]);
    g.production(export_name, [identifier_name, as_token, string]);
    g.production(export_name, [property_keyword_identifier_name]);
    g.production(
        export_name,
        [property_keyword_identifier_name, as_token, property_name],
    );
    g.production(
        export_name,
        [property_keyword_identifier_name, as_token, string],
    );
    g.production(export_name, [string, as_token, property_name]);
    g.production(export_name, [string, as_token, string]);
    g.production(export_name, [exported_type_name]);
    g.production(exported_type_name, [ktype, identifier]);
    g.production(
        exported_type_name,
        [ktype, identifier, as_token, property_name],
    );
    g.production(
        exported_type_name,
        [ktype, property_keyword_identifier_name],
    );
    g.production(
        exported_type_name,
        [
            ktype,
            property_keyword_identifier_name,
            as_token,
            property_name,
        ],
    );
    g.production(
        import_decl,
        [
            kimport,
            import_clause,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        import_decl,
        [
            kimport,
            ktype,
            lb,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        import_decl,
        [
            kimport,
            ktype,
            lb,
            import_names,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        import_decl,
        [
            kimport,
            ktype,
            star,
            as_token,
            identifier,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        import_decl,
        [
            kimport,
            ktype,
            identifier,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        import_decl,
        [
            kimport,
            ktype,
            identifier,
            comma,
            lb,
            import_names,
            rb,
            kfrom,
            opt_asi,
            string,
            import_attrs,
            stmt_end,
        ],
    );
    g.production(
        import_decl,
        [
            kimport,
            ktypeof,
            lb,
            import_names,
            rb,
            kfrom,
            opt_asi,
            string,
            stmt_end,
        ],
    );
    g.production(
        import_decl,
        [
            kimport, ktypeof, identifier, kfrom, opt_asi, string, stmt_end,
        ],
    );
    if typescript {
        g.production(
            import_decl,
            [kimport, identifier_name, assign, qualified_name, stmt_end],
        );
        g.production(
            import_decl,
            [
                kimport,
                identifier_name,
                assign,
                identifier_name,
                lp,
                string,
                rp,
                stmt_end,
            ],
        );
        g.production(
            export_decl,
            [
                kexport,
                kimport,
                identifier_name,
                assign,
                qualified_name,
                stmt_end,
            ],
        );
        g.production(
            export_decl,
            [
                kexport,
                kimport,
                identifier_name,
                assign,
                identifier_name,
                lp,
                string,
                rp,
                stmt_end,
            ],
        );
    }
    g.production(import_decl, [kimport, string, import_attrs, stmt_end]);
    g.production(import_clause, [identifier]);
    g.production(import_clause, [ktype]);
    g.production(import_clause, [identifier, comma, lb, import_names, rb]);
    g.production(import_clause, [ktype, comma, lb, import_names, rb]);
    g.production(
        import_clause,
        [identifier, comma, star, as_token, identifier],
    );
    g.production(import_clause, [ktype, comma, star, as_token, identifier]);
    g.production(import_clause, [lb, import_names, rb]);
    g.production(import_clause, [lb, rb]);
    g.production(import_clause, [star, as_token, identifier]);
    g.production(import_names, [import_name]);
    g.production(import_names, [import_names, comma, import_name]);
    g.production(import_names, [import_names, comma]);
    g.production(import_name, [identifier_name]);
    g.production(import_name, [kreadonly]);
    g.production(import_name, [kreadonly, as_token, identifier_name]);
    g.production(import_name, [identifier_name, as_token, identifier_name]);
    g.production(
        import_name,
        [property_keyword_identifier_name, as_token, identifier_name],
    );
    g.production(import_name, [string, as_token, identifier_name]);
    g.production(import_name, [imported_type_name]);
    g.production(imported_type_name, [ktype, identifier]);
    g.production(
        imported_type_name,
        [ktype, identifier, as_token, identifier],
    );
    g.production(
        imported_type_name,
        [
            ktype,
            property_keyword_identifier_name,
            as_token,
            identifier_name,
        ],
    );
    g.production(decl, [function]);
    if typescript {
        g.production(decl, [interface]);
        g.production(decl, [alias]);
        g.production(decl, [enumeration]);
        g.production(decl, [namespace_decl]);
        g.production(decl, [kconst, enumeration]);
        g.production(decl, [kdeclare, class]);
        g.production(decl, [kdeclare, variable]);
        g.production(decl, [kdeclare, function]);
        g.production(decl, [kdeclare, interface]);
        g.production(decl, [kdeclare, enumeration]);
        g.production(decl, [kdeclare, kconst, enumeration]);
    }
    g.production(decl, [class]);
    if typescript {
        g.production(decl, [kdeclare, alias]);
    }
    g.production(decorated_declaration, [decorators, class]);
    g.production(variable, [klet, vars, stmt_end]);
    g.production(variable, [kconst, opt_asi, vars, stmt_end]);
    g.production(variable, [kvar, vars, stmt_end]);
    g.production(var_statement, [kvar, vars, stmt_end]);
    g.production(variable, [kusing, using_vars, stmt_end]);
    g.production(variable, [kawait, kusing, using_vars, stmt_end]);
    g.production(vars, [var]);
    g.production(vars, [vars, comma, var]);
    g.production(var, [binding_pattern, opttype, optinit]);
    g.production(var, [identifier_name, not, colon, ty]);
    g.production(binding_pattern, [identifier_name]);
    g.production(binding_pattern, [kis]);
    g.production(binding_pattern, [kasync]);
    g.production(binding_pattern, [object_binding_pattern]);
    g.production(binding_pattern, [array_binding_pattern]);
    let p_array_binding_ls =
        g.production_id(array_binding_pattern, [ls, array_binding_contents, rs]);
    g.production(array_binding_contents, []);
    g.production(array_binding_contents, [comma, array_binding_contents]);
    g.production(
        array_binding_contents,
        [binding_element, array_binding_tail],
    );
    g.production(array_binding_contents, [array_rest_binding]);
    g.production(array_binding_tail, []);
    g.production(array_binding_tail, [comma, array_binding_contents]);
    g.production(binding_element, [binding_pattern, optinit]);
    g.production(array_rest_binding, [dot, dot, dot, binding_pattern]);
    g.production(object_binding_pattern, [lb, binding_properties, rb]);
    g.production(object_binding_pattern, [lb, binding_properties, comma, rb]);
    g.production(object_binding_pattern, [lb, rb]);
    g.production(object_binding_pattern, [lb, rest_binding, rb]);
    g.production(
        object_binding_pattern,
        [lb, binding_properties, comma, rest_binding, rb],
    );
    g.production(binding_properties, [binding_property]);
    g.production(
        binding_properties,
        [binding_properties, comma, binding_property],
    );
    g.production(binding_property, [identifier_name]);
    g.production(binding_property, [kreadonly]);
    g.production(binding_property, [kreadonly, assign, expr]);
    g.production(binding_property, [identifier_name, assign, expr]);
    g.production(binding_property, [identifier_name, colon, binding_pattern]);
    g.production(
        binding_property,
        [identifier_name, colon, binding_pattern, assign, expr],
    );
    g.production(
        binding_property,
        [void_type_identifier_name, colon, binding_pattern],
    );
    for kw_key in [
        kstatic,
        kasync,
        kawait,
        kreadonly,
        kpublic,
        kprivate,
        kprotected,
        kabstract,
        ktry,
        kcatch,
        kfinally,
        class_keyword_identifier,
    ] {
        g.production(binding_property, [kw_key, colon, binding_pattern]);
        g.production(
            binding_property,
            [kw_key, colon, binding_pattern, assign, expr],
        );
    }
    g.production(
        binding_property,
        [property_keyword_identifier_name, colon, binding_pattern],
    );
    g.production(
        binding_property,
        [
            property_keyword_identifier_name,
            colon,
            binding_pattern,
            assign,
            expr,
        ],
    );
    g.production(
        binding_property,
        [
            void_type_identifier_name,
            colon,
            binding_pattern,
            assign,
            expr,
        ],
    );
    g.production(binding_property, [string, colon, binding_pattern]);
    g.production(
        binding_property,
        [string, colon, binding_pattern, assign, expr],
    );
    g.production(binding_property, [number, colon, binding_pattern]);
    g.production(
        binding_property,
        [number, colon, binding_pattern, assign, expr],
    );
    g.production(
        binding_property,
        [computed_property, colon, binding_pattern],
    );
    g.production(
        binding_property,
        [computed_property, colon, binding_pattern, assign, expr],
    );
    g.production(rest_binding, [dot, dot, dot, identifier_name]);
    let p_opttype_empty = g.production_id(opttype, []);
    if typescript {
        g.production(opttype, [colon, ty]);
    }
    g.production(optinit, []);
    g.production(optinit, [assign, expr]);
    let return_type_body = g.nonterminal("return_type_body", false);
    let p_optreturn_colon = if typescript {
        Some(g.production_id(optreturn, [colon, return_type_body]))
    } else {
        None
    };
    for prefix in [
        vec![kfunction],
        vec![kfunction, star],
        vec![kasync, kfunction],
        vec![kasync, kfunction, star],
    ] {
        for generic in [false, true] {
            let mut body = prefix.clone();
            body.push(identifier);
            if generic {
                body.push(generic_parameters);
            }
            body.extend([opt_asi, lp, runtime_params, rp, optreturn, opt_asi, block]);
            g.production(function, body);
            let mut sig = prefix.clone();
            sig.push(identifier);
            if generic {
                sig.push(generic_parameters);
            }
            sig.extend([opt_asi, lp, runtime_params, rp, optreturn, stmt_end]);
            g.production(function, sig.clone());
            if typescript {
                sig.pop();
                g.production(open_stmt, sig.clone());
                let mut export_sig = vec![kexport];
                export_sig.extend(sig);
                g.production(open_stmt, export_sig);
            }
            // Allow generator/generic function expressions too.
            let mut expr_anon = prefix.clone();
            if generic {
                expr_anon.push(generic_parameters);
            }
            expr_anon.extend([lp, runtime_params, rp, optreturn, opt_asi, block]);
            g.production(function_expression, expr_anon);
            let mut expr_named = prefix.clone();
            expr_named.push(identifier);
            if generic {
                expr_named.push(generic_parameters);
            }
            expr_named.extend([lp, runtime_params, rp, optreturn, opt_asi, block]);
            g.production(function_expression, expr_named);
            for kw_name in [kis, kasync, kfrom, kof, ktype, kmeta] {
                let mut expr_kw = prefix.clone();
                expr_kw.push(kw_name);
                if generic {
                    expr_kw.push(generic_parameters);
                }
                expr_kw.extend([lp, runtime_params, rp, optreturn, opt_asi, block]);
                g.production(function_expression, expr_kw);
            }
        }
    }
    g.production(
        function,
        [
            kfunction,
            kawait,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    for kw_fn in [kmeta, kfrom, kof, ktype, kreadonly] {
        for generic in [false, true] {
            if generic && !typescript {
                continue;
            }
            let mut body = vec![kfunction, kw_fn];
            if generic {
                body.push(generic_parameters);
            }
            body.extend([lp, runtime_params, rp, optreturn, opt_asi, block]);
            g.production(function, body);
        }
    }
    g.production(params, []);
    g.production(params, [param_list]);
    g.production(params, [trailing_param_list]);
    g.production(runtime_params, []);
    g.production(runtime_params, [runtime_param_list]);
    g.production(runtime_params, [trailing_runtime_param_list]);
    g.production(runtime_param_list, [runtime_param]);
    g.production(
        runtime_param_list,
        [runtime_param_list, comma, runtime_param],
    );
    g.production(trailing_runtime_param_list, [runtime_param_list, comma]);
    g.production(runtime_param, [param]);
    g.production(runtime_param, [object_binding_pattern, opttype, optinit]);
    g.production(
        runtime_param,
        [decorators, object_binding_pattern, opttype, optinit],
    );
    g.production(runtime_param, [array_binding_pattern, opttype, optinit]);
    g.production(param_list, [param]);
    g.production(param_list, [param_list, comma, param]);
    g.production(trailing_param_list, [param_list, comma]);
    g.production(param, [identifier_name, opttype, optinit]);
    g.production(param, [kasync, opttype, optinit]);
    g.production(param, [kawait, opttype, optinit]);
    g.production(
        param,
        [nonempty_param_modifiers, identifier_name, opttype, optinit],
    );
    g.production(param, [dot, dot, dot, identifier_name, opttype]);
    g.production(param, [identifier_name, question, opttype, optinit]);
    g.production(
        param,
        [
            nonempty_param_modifiers,
            identifier_name,
            question,
            opttype,
            optinit,
        ],
    );
    g.production(
        param,
        [
            decorators,
            param_modifiers,
            identifier_name,
            opttype,
            optinit,
        ],
    );
    g.production(
        param,
        [
            decorators,
            param_modifiers,
            identifier_name,
            question,
            opttype,
            optinit,
        ],
    );
    let mut p_nonempty_pm_readonly = None;
    g.production(param_modifiers, []);
    for modifier in [kpublic, kprivate, kprotected, kreadonly] {
        g.production(param_modifiers, [param_modifiers, modifier]);
        let pid = g.production_id(nonempty_param_modifiers, [modifier]);
        if modifier == kreadonly {
            p_nonempty_pm_readonly = Some(pid);
        }
        g.production(
            nonempty_param_modifiers,
            [nonempty_param_modifiers, modifier],
        );
    }
    let flow_cast_head = g.nonterminal("parenthesized_typed_parameter", false);
    g.production(flow_cast_head, [lp, typed_arrow_params, rp]);
    g.production(typed_arrow_params, [typed_arrow_param]);
    g.production(
        typed_arrow_params,
        [typed_arrow_param, comma, untyped_arrow_tail],
    );
    g.production(
        typed_arrow_params,
        [bare_name, question, comma, untyped_arrow_tail],
    );
    g.production(typed_arrow_params, [bare_name, question]);
    g.production(typed_arrow_params, [bare_name, question, comma]);
    g.production(typed_arrow_params, [typed_arrow_param, comma]);
    g.production(
        typed_arrow_params,
        [typed_object_arrow_parameter, comma, untyped_arrow_tail],
    );
    g.production(typed_arrow_params, [typed_object_arrow_parameter, comma]);
    let noncand_obj_binding = g.nonterminal("noncandidate_object_binding_pattern", false);
    let noncand_obj_binding_props = g.nonterminal("noncandidate_object_binding_properties", false);
    let noncand_obj_binding_prop = g.nonterminal("noncandidate_object_binding_property", false);
    let noncand_obj_binding_tail = g.nonterminal("noncandidate_object_binding_tail", false);
    let noncand_arr_binding = g.nonterminal("noncandidate_array_binding_pattern", false);
    let noncand_arr_binding_elems = g.nonterminal("noncandidate_array_binding_elements", false);
    let noncand_arr_binding_elem = g.nonterminal("noncandidate_array_binding_element", false);
    let empty_object = g.nonterminal("empty_object_literal", false);
    g.production(
        noncand_obj_binding,
        [lb, object_list_line_trivia, noncand_obj_binding_props, rb],
    );
    g.production(
        noncand_obj_binding_props,
        [rest_binding, object_list_line_trivia],
    );
    g.production(
        noncand_obj_binding_props,
        [noncand_obj_binding_prop, noncand_obj_binding_tail],
    );
    g.production(
        noncand_obj_binding_props,
        [
            shorthand_property,
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            noncand_obj_binding_props,
        ],
    );
    g.production(noncand_obj_binding_tail, [object_list_line_trivia]);
    g.production(
        noncand_obj_binding_tail,
        [object_list_line_trivia, comma, object_list_line_trivia],
    );
    g.production(
        noncand_obj_binding_tail,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            rest_binding,
            object_list_line_trivia,
        ],
    );
    g.production(
        noncand_obj_binding_tail,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            binding_property,
            noncand_obj_binding_tail,
        ],
    );
    g.production(noncand_obj_binding_prop, [identifier_name, assign, expr]);
    g.production(
        noncand_obj_binding_prop,
        [identifier_name, colon, binding_pattern],
    );
    g.production(
        noncand_obj_binding_prop,
        [identifier_name, colon, binding_pattern, assign, expr],
    );
    g.production(
        noncand_obj_binding_prop,
        [void_type_identifier_name, colon, binding_pattern],
    );
    for kw_key in [
        kstatic,
        kasync,
        kawait,
        kreadonly,
        kpublic,
        kprivate,
        kprotected,
        kabstract,
        ktry,
        kcatch,
        kfinally,
        class_keyword_identifier,
    ] {
        g.production(noncand_obj_binding_prop, [kw_key, colon, binding_pattern]);
        g.production(
            noncand_obj_binding_prop,
            [kw_key, colon, binding_pattern, assign, expr],
        );
    }
    g.production(
        noncand_obj_binding_prop,
        [property_keyword_identifier_name, colon, binding_pattern],
    );
    g.production(
        noncand_obj_binding_prop,
        [
            property_keyword_identifier_name,
            colon,
            binding_pattern,
            assign,
            expr,
        ],
    );
    g.production(
        noncand_obj_binding_prop,
        [
            void_type_identifier_name,
            colon,
            binding_pattern,
            assign,
            expr,
        ],
    );
    g.production(noncand_obj_binding_prop, [string, colon, binding_pattern]);
    g.production(
        noncand_obj_binding_prop,
        [string, colon, binding_pattern, assign, expr],
    );
    g.production(noncand_obj_binding_prop, [number, colon, binding_pattern]);
    g.production(
        noncand_obj_binding_prop,
        [number, colon, binding_pattern, assign, expr],
    );
    g.production(
        noncand_obj_binding_prop,
        [computed_property, colon, binding_pattern],
    );
    g.production(
        noncand_obj_binding_prop,
        [computed_property, colon, binding_pattern, assign, expr],
    );
    g.production(noncand_arr_binding, [ls, noncand_arr_binding_elems, rs]);
    g.production(
        noncand_arr_binding_elems,
        [noncand_arr_binding_elem, array_binding_tail],
    );
    g.production(noncand_arr_binding_elems, [array_rest_binding]);
    g.production(
        noncand_arr_binding_elems,
        [comma, noncand_arr_binding_elems],
    );
    g.production(
        noncand_arr_binding_elems,
        [array_identifier_expr, comma, noncand_arr_binding_elems],
    );
    g.production(
        noncand_arr_binding_elem,
        [array_identifier_expr, assign, expr],
    );
    g.production(noncand_arr_binding_elem, [object_binding_pattern, optinit]);
    g.production(noncand_arr_binding_elem, [array_binding_pattern, optinit]);
    g.production(typed_arrow_param, [candidate_array, colon, ty]);
    g.production(
        typed_arrow_param,
        [candidate_array, colon, ty, assign, assignment_expr],
    );
    g.production(typed_arrow_param, [bare_name, colon, ty]);
    g.production(typed_arrow_param, [dot, dot, dot, bare_name, colon, ty]);
    g.production(
        typed_arrow_param,
        [dot, dot, dot, array_binding_pattern, colon, ty],
    );
    g.production(
        typed_arrow_param,
        [dot, dot, dot, object_binding_pattern, colon, ty],
    );
    g.production(typed_arrow_param, [bare_name, question, colon, ty]);
    g.production(
        typed_arrow_param,
        [bare_name, colon, ty, assign, assignment_expr],
    );
    g.production(typed_object_arrow_parameter, [candidate_object, colon, ty]);
    g.production(
        typed_object_arrow_parameter,
        [candidate_object, colon, ty, assign, assignment_expr],
    );
    g.production(typed_object_arrow_parameter, [empty_object, colon, ty]);
    g.production(
        typed_object_arrow_parameter,
        [empty_object, colon, ty, assign, assignment_expr],
    );
    g.production(untyped_arrow_tail, [untyped_arrow_param]);
    g.production(
        untyped_arrow_tail,
        [untyped_arrow_param, comma, untyped_arrow_tail],
    );
    g.production(untyped_arrow_tail, [untyped_arrow_param, comma]);
    // Untyped rest ends the tail. It cannot take a default or a following comma.
    g.production(untyped_arrow_tail, [untyped_rest_arrow_param]);
    g.production(untyped_rest_arrow_param, [dot, dot, dot, bare_name]);
    g.production(
        untyped_rest_arrow_param,
        [dot, dot, dot, array_binding_pattern],
    );
    g.production(
        untyped_rest_arrow_param,
        [dot, dot, dot, object_binding_pattern],
    );
    g.production(untyped_arrow_param, [identifier_name]);
    g.production(untyped_arrow_param, [kasync]);
    g.production(untyped_arrow_param, [bare_name, question]);
    g.production(untyped_arrow_param, [typed_arrow_param]);
    g.production(untyped_arrow_param, [bare_assignment]);
    g.production(untyped_arrow_param, [candidate_array, optinit]);
    g.production(untyped_arrow_param, [noncand_arr_binding, opttype, optinit]);
    g.production(
        untyped_arrow_param,
        [object_binding_pattern, opttype, optinit],
    );
    let default_obj_pattern = g.nonterminal("default_object_pattern", false);
    let noncand_arrow_tail = g.nonterminal("noncandidate_arrow_tail", false);
    let noncand_arrow_param = g.nonterminal("noncandidate_arrow_parameter", false);
    g.production(noncand_arrow_tail, [noncand_arrow_param]);
    g.production(
        noncand_arrow_tail,
        [noncand_arrow_param, comma, untyped_arrow_tail],
    );
    g.production(noncand_arrow_tail, [noncand_arrow_param, comma]);
    g.production(noncand_arrow_tail, [untyped_rest_arrow_param]);
    g.production(noncand_arrow_param, [identifier_name]);
    g.production(noncand_arrow_param, [bare_name, question]);
    g.production(noncand_arrow_param, [typed_arrow_param]);
    g.production(noncand_arrow_param, [typed_object_arrow_parameter]);
    g.production(noncand_arrow_param, [bare_assignment]);
    g.production(noncand_arrow_param, [candidate_array, assign, expr]);
    g.production(noncand_arrow_param, [noncand_arr_binding, opttype, optinit]);
    g.production(noncand_arrow_param, [candidate_object, assign, expr]);
    g.production(noncand_arrow_param, [empty_object, optinit]);
    g.production(noncand_arrow_param, [noncand_obj_binding, opttype, optinit]);
    g.production(arrow_only_tail, [arrow_only_param]);
    g.production(
        arrow_only_tail,
        [arrow_only_param, comma, untyped_arrow_tail],
    );
    g.production(arrow_only_tail, [arrow_only_param, comma]);
    g.production(arrow_only_tail, [untyped_rest_arrow_param]);
    g.production(arrow_only_param, [bare_name, question]);
    g.production(arrow_only_param, [typed_arrow_param]);
    g.production(arrow_only_param, [typed_object_arrow_parameter]);
    g.production(arrow_only_param, [candidate_expr]);
    let p_aop_cand_def = g.production_id(
        arrow_only_param,
        [candidate_postfix, assign, assignment_expr],
    );
    g.production(arrow_only_param, [default_obj_pattern, opttype, optinit]);
    g.production(arrow_body, [block]);
    g.production(arrow_body, [statement_assignment]);
    g.production(arrow_body, [kasync]);
    g.production(arrow_body, [function_expression]);
    g.production(arrow_body, [class_expression]);
    if typescript {
        g.production(
            arrow_body,
            [class_expression, as_token, opt_asi, assertion_target],
        );
    }
    g.production(optreturn, []);
    if typescript {
        g.production(return_type_body, [ty]);
        g.production(return_type_body, [type_predicate]);
        g.production(return_type_body, [assertion_predicate]);
    } else {
        g.production(return_type_body, [ty]);
    }
    g.production(block, [lb, stmts_body, rb]);
    g.production(
        switch_statement,
        [
            kswitch,
            lp,
            expr,
            rp,
            opt_asi,
            lb,
            opt_asi,
            switch_clauses,
            rb,
        ],
    );
    g.production(switch_clauses, []);
    g.production(switch_clauses, [switch_clauses, switch_clause]);
    g.production(switch_clause, [kcase, expr, colon, stmts_body]);
    g.production(switch_clause, [kdefault, colon, stmts_body]);
    g.production(break_statement, [kbreak, semi]);
    g.production(break_statement, [kbreak, restricted_nl]);
    g.production(break_statement, [kbreak, identifier_name, stmt_end]);
    g.production(break_statement, [kbreak, kasync, stmt_end]);
    g.production(break_statement, [kbreak, kawait, stmt_end]);
    g.production(ret, [kreturn, semi]);
    g.production(ret, [kreturn, restricted_nl]);
    g.production(ret, [kreturn, expr_seq, stmt_end]);
    g.production(open_if_consequent, [stmt_expr_seq]);
    g.production(open_if_consequent, [kvar, vars]);
    g.production(open_if_consequent, [kreturn]);
    g.production(open_if_consequent, [kreturn, expr_seq]);
    g.production(open_if_consequent, [kthrow, expr_seq]);
    g.production(open_if_consequent, [kbreak]);
    g.production(open_if_consequent, [kcontinue]);
    g.production(
        matched_if,
        [
            kif,
            lp,
            expr_seq,
            rp,
            opt_asi,
            control_matched_stmt,
            optelse,
        ],
    );
    g.production(
        matched_if,
        [
            kif,
            lp,
            expr_seq,
            rp,
            opt_asi,
            open_if_consequent,
            nl_before_else,
            kelse,
            opt_asi,
            control_matched_stmt,
        ],
    );
    g.production(
        unmatched_if,
        [kif, lp, expr_seq, rp, opt_asi, control_stmt, empty_else],
    );
    g.production(
        unmatched_if,
        [
            kif,
            lp,
            expr_seq,
            rp,
            opt_asi,
            control_matched_stmt,
            open_else,
        ],
    );
    g.production(
        unmatched_if,
        [
            kif,
            lp,
            expr_seq,
            rp,
            opt_asi,
            open_if_consequent,
            nl_before_else,
            kelse,
            opt_asi,
            unmatched_stmt,
        ],
    );
    g.production(try_statement, [ktry, block, catch_clause]);
    g.production(try_statement, [ktry, block, finally_clause]);
    g.production(try_statement, [ktry, block, catch_clause, finally_clause]);
    g.production(
        catch_clause,
        [kcatch, lp, binding_pattern, opttype, rp, opt_asi, block],
    );
    g.production(catch_clause, [kcatch, block]);
    g.production(finally_clause, [kfinally, block]);
    g.production(optelse, [kelse, opt_asi, control_matched_stmt]);
    g.production(
        optelse,
        [nl_before_else, kelse, opt_asi, control_matched_stmt],
    );
    g.production(open_else, [kelse, opt_asi, unmatched_stmt]);
    g.production(open_else, [nl_before_else, kelse, opt_asi, unmatched_stmt]);
    g.production(empty_else, []);
    g.production(
        matched_while,
        [kwhile, lp, expr_seq, rp, opt_asi, control_matched_stmt],
    );
    g.production(
        unmatched_while,
        [kwhile, lp, expr_seq, rp, opt_asi, unmatched_stmt],
    );
    g.production(opt_for_expr, []);
    g.production(opt_for_expr, [expr_seq]);
    g.production(
        opt_for_expr,
        [logical_and, and, equality, assign, assignment_expr],
    );
    for (operator, rhs_expr) in [(kof, expr), (kin, expr_seq)] {
        for declaration in [klet, kconst, kvar] {
            g.production(
                matched_for,
                [
                    kfor,
                    lp,
                    declaration,
                    binding_pattern,
                    opt_asi,
                    operator,
                    rhs_expr,
                    rp,
                    opt_asi,
                    control_matched_stmt,
                ],
            );
            g.production(
                unmatched_for,
                [
                    kfor,
                    lp,
                    declaration,
                    binding_pattern,
                    opt_asi,
                    operator,
                    rhs_expr,
                    rp,
                    opt_asi,
                    unmatched_stmt,
                ],
            );
        }
    }
    g.production(
        matched_for,
        [
            kfor,
            lp,
            kusing,
            identifier_token,
            kof,
            expr,
            rp,
            opt_asi,
            control_matched_stmt,
        ],
    );
    g.production(
        unmatched_for,
        [
            kfor,
            lp,
            kusing,
            identifier_token,
            kof,
            expr,
            rp,
            opt_asi,
            unmatched_stmt,
        ],
    );
    for declaration in [klet, kconst, kvar] {
        g.production(
            matched_for,
            [
                kfor,
                kawait,
                lp,
                declaration,
                binding_pattern,
                kof,
                expr,
                rp,
                opt_asi,
                control_matched_stmt,
            ],
        );
        g.production(
            unmatched_for,
            [
                kfor,
                kawait,
                lp,
                declaration,
                binding_pattern,
                kof,
                expr,
                rp,
                opt_asi,
                unmatched_stmt,
            ],
        );
    }
    g.production(
        matched_for,
        [
            kfor,
            kawait,
            lp,
            kusing,
            identifier_token,
            kof,
            expr,
            rp,
            opt_asi,
            control_matched_stmt,
        ],
    );
    g.production(
        unmatched_for,
        [
            kfor,
            kawait,
            lp,
            kusing,
            identifier_token,
            kof,
            expr,
            rp,
            opt_asi,
            unmatched_stmt,
        ],
    );
    g.production(
        matched_for,
        [
            kfor,
            kawait,
            lp,
            kawait,
            kusing,
            identifier_token,
            kof,
            expr,
            rp,
            opt_asi,
            control_matched_stmt,
        ],
    );
    g.production(
        unmatched_for,
        [
            kfor,
            kawait,
            lp,
            kawait,
            kusing,
            identifier_token,
            kof,
            expr,
            rp,
            opt_asi,
            unmatched_stmt,
        ],
    );
    g.production(
        matched_for,
        [
            kfor,
            kawait,
            lp,
            postfix,
            kof,
            expr,
            rp,
            opt_asi,
            control_matched_stmt,
        ],
    );
    g.production(
        unmatched_for,
        [
            kfor,
            kawait,
            lp,
            postfix,
            kof,
            expr,
            rp,
            opt_asi,
            unmatched_stmt,
        ],
    );
    let p_for_in_matched = g.production_id(
        matched_for,
        [
            kfor,
            lp,
            postfix,
            kin,
            expr_seq,
            rp,
            opt_asi,
            control_matched_stmt,
        ],
    );
    let p_for_in_unmatched = g.production_id(
        unmatched_for,
        [
            kfor,
            lp,
            postfix,
            kin,
            expr_seq,
            rp,
            opt_asi,
            unmatched_stmt,
        ],
    );
    if !typescript {
        g.production(
            matched_for,
            [
                kfor,
                lp,
                klet,
                kin,
                expr_seq,
                rp,
                opt_asi,
                control_matched_stmt,
            ],
        );
        g.production(
            unmatched_for,
            [kfor, lp, klet, kin, expr_seq, rp, opt_asi, unmatched_stmt],
        );
    }
    let p_for_var_in_matched = g.production_id(
        matched_for,
        [
            kfor,
            lp,
            kvar,
            binding_pattern,
            opttype,
            assign,
            additive,
            kin,
            expr_seq,
            rp,
            opt_asi,
            control_matched_stmt,
        ],
    );
    let p_for_var_in_unmatched = g.production_id(
        unmatched_for,
        [
            kfor,
            lp,
            kvar,
            binding_pattern,
            opttype,
            assign,
            additive,
            kin,
            expr_seq,
            rp,
            opt_asi,
            unmatched_stmt,
        ],
    );
    g.production(
        matched_for,
        [
            kfor,
            lp,
            postfix,
            kof,
            expr,
            rp,
            opt_asi,
            control_matched_stmt,
        ],
    );
    g.production(
        unmatched_for,
        [kfor, lp, postfix, kof, expr, rp, opt_asi, unmatched_stmt],
    );
    for token in [klet, kconst, kvar] {
        g.production(
            matched_for,
            [
                kfor,
                lp,
                token,
                vars,
                semi,
                opt_for_expr,
                semi,
                opt_for_expr,
                rp,
                opt_asi,
                control_matched_stmt,
            ],
        );
        g.production(
            unmatched_for,
            [
                kfor,
                lp,
                token,
                vars,
                semi,
                opt_for_expr,
                semi,
                opt_for_expr,
                rp,
                opt_asi,
                unmatched_stmt,
            ],
        );
    }
    g.production(
        matched_for,
        [
            kfor,
            lp,
            opt_for_expr,
            semi,
            opt_for_expr,
            semi,
            opt_for_expr,
            rp,
            opt_asi,
            control_matched_stmt,
        ],
    );
    g.production(
        unmatched_for,
        [
            kfor,
            lp,
            opt_for_expr,
            semi,
            opt_for_expr,
            semi,
            opt_for_expr,
            rp,
            opt_asi,
            unmatched_stmt,
        ],
    );
    g.production(ty, [union]);
    g.production(ty, [function_type]);
    g.production(ty, [constructor_type]);
    g.production(ty, [leading_union]);
    g.production(ty, [leading_intersection]);
    g.production(ty, [conditional_type]);
    g.production(
        conditional_type,
        [union, kextends, union, question, ty, colon, ty],
    );
    g.production(
        conditional_type,
        [union, kextends, function_type, question, ty, colon, ty],
    );
    g.production(
        conditional_type,
        [union, kextends, constructor_type, question, ty, colon, ty],
    );
    g.production(
        conditional_type,
        [union, kextends, leading_union, question, ty, colon, ty],
    );
    g.production(
        conditional_type,
        [
            union,
            kextends,
            leading_intersection,
            question,
            ty,
            colon,
            ty,
        ],
    );
    g.production(leading_union, [type_union, union]);
    g.production(leading_intersection, [type_intersection, intersection]);
    let fn_type_obj_binding = g.nonterminal("function_type_object_binding", false);
    let fn_type_obj_props = g.nonterminal("function_type_object_properties", false);
    g.production(fn_type_obj_binding, [lb, fn_type_obj_props, rb]);
    g.production(fn_type_obj_binding, [lb, fn_type_obj_props, comma, rb]);
    let p_fn_obj_1 = g.production_id(fn_type_obj_props, [identifier_name]);
    let p_fn_obj_n = g.production_id(
        fn_type_obj_props,
        [fn_type_obj_props, comma, identifier_name],
    );
    g.allow_conflict(p_opttype_empty, p_fn_obj_1, comma);
    g.allow_conflict(p_opttype_empty, p_fn_obj_n, comma);
    g.production(param_list, [fn_type_obj_binding, colon, ty]);
    g.production(
        param_list,
        [param_list, comma, fn_type_obj_binding, colon, ty],
    );
    g.production(function_type, [lp, params, rp, arrow, ty]);
    g.production(function_type, [lp, params, rp, arrow, type_predicate]);
    g.production(function_type, [lp, params, rp, arrow, assertion_predicate]);
    g.production(
        function_type,
        [generic_parameters, lp, params, rp, arrow, ty],
    );
    g.production(
        function_type,
        [generic_parameters, lp, params, rp, arrow, type_predicate],
    );
    g.production(
        function_type,
        [
            generic_parameters,
            lp,
            params,
            rp,
            arrow,
            assertion_predicate,
        ],
    );
    g.production(constructor_type, [knew, lp, params, rp, arrow, ty]);
    g.production(
        constructor_type,
        [knew, generic_parameters, lp, params, rp, arrow, ty],
    );
    g.production(
        constructor_type,
        [kabstract, knew, lp, params, rp, arrow, ty],
    );
    g.production(
        constructor_type,
        [
            kabstract,
            knew,
            generic_parameters,
            lp,
            params,
            rp,
            arrow,
            ty,
        ],
    );
    g.production(union, [intersection]);
    g.production(union, [readonly_type]);
    g.production(union, [union, type_union, intersection]);
    g.production(union, [union, type_union, readonly_union_member]);
    g.production(readonly_union_member, [readonly_type]);
    g.production(readonly_type, [kreadonly, type_postfix]);
    g.production(intersection, [type_postfix]);
    g.production(intersection, [kunique, identifier_token]);
    g.production(intersection, [question, type_postfix]);
    g.production(intersection, [keyof_type]);
    g.production(intersection, [infer_type]);
    g.production(
        intersection,
        [intersection, type_intersection, type_postfix],
    );
    g.production(
        intersection,
        [intersection, type_intersection, readonly_type],
    );
    g.production(intersection, [intersection, type_intersection, keyof_type]);
    g.production(intersection, [intersection, type_intersection, infer_type]);
    // Ungrouped infer types cannot own array, index, generic, or qualified suffixes.
    let p_infer_bare = g.production_id(infer_type, [infer_token, type_identifier]);
    let p_infer_extends = g.production_id(
        infer_type,
        [infer_token, type_identifier, kextends, type_postfix],
    );
    g.commit_shift(p_infer_bare, p_infer_extends, kextends);
    // Postfix suffixes belong to the operand, not the keyof result.
    g.production(keyof_type, [kkeyof, type_postfix]);
    g.production(keyof_type, [kkeyof, keyof_type]);
    g.production(type_postfix, [type_atom]);
    // Grouped type queries allow array and index suffixes, but not generic suffixes.
    g.production(type_postfix, [parenthesized_type_query]);
    let property_keyword_type_qualified_name =
        g.nonterminal("property_keyword_type_qualified_name", false);
    let import_type_member = g.nonterminal("import_type_member", false);
    g.production(
        property_keyword_type_qualified_name,
        [property_keyword_identifier],
    );
    g.production(
        property_keyword_type_qualified_name,
        [property_keyword_type_qualified_name, dot, identifier],
    );
    g.production(
        property_keyword_type_qualified_name,
        [
            property_keyword_type_qualified_name,
            dot,
            void_type_identifier,
        ],
    );
    g.production(
        property_keyword_type_qualified_name,
        [
            property_keyword_type_qualified_name,
            dot,
            property_keyword_identifier,
        ],
    );
    g.production(import_type_member, [type_qualified_name]);
    g.production(import_type_member, [property_keyword_type_qualified_name]);
    g.production(parenthesized_type_query, [lp, typeof_type_query, rp]);
    g.production(typeof_type_query, [ktypeof, qualified_name]);
    g.production(typeof_type_query, [ktypeof, kimport, lp, string, rp]);
    g.production(
        typeof_type_query,
        [ktypeof, kimport, lp, string, rp, dot, import_type_member],
    );
    g.production(type_postfix, [type_postfix, ls, rs]);
    g.production(type_atom, [type_atom, type_arguments]);
    let type_list_opt = g.nonterminal("type_list_opt", false);
    g.production(type_list_opt, [type_list]);
    g.production(type_list_opt, [type_list, comma]);
    let p_type_args = g.production_id(type_arguments, [lt, type_list_opt, gt]);
    g.production(generic_parameters, [lt, generic_parameter_list, gt]);
    g.production(
        generic_parameters,
        [lt, trailing_generic_parameter_list, gt],
    );
    g.production(generic_parameter_list, [generic_parameter]);
    g.production(
        generic_parameter_list,
        [generic_parameter_list, comma, generic_parameter],
    );
    g.production(
        trailing_generic_parameter_list,
        [generic_parameter_list, comma],
    );
    g.production(generic_parameter, [identifier]);
    g.production(generic_parameter, [identifier, kextends, ty]);
    g.production(generic_parameter, [identifier, colon, ty]);
    g.production(generic_parameter, [identifier, assign, ty]);
    g.production(generic_parameter, [identifier, kextends, ty, assign, ty]);
    for gp_mod in [
        vec![kconst],
        vec![kin],
        vec![kout],
        vec![kin, kout],
        vec![kconst, kin],
        vec![kconst, kout],
        vec![kconst, kin, kout],
    ] {
        for suffix in [
            &[identifier][..],
            &[identifier, kextends, ty][..],
            &[identifier, assign, ty][..],
            &[identifier, kextends, ty, assign, ty][..],
        ] {
            let mut rhs = gp_mod.clone();
            rhs.extend_from_slice(suffix);
            g.production(generic_parameter, rhs);
        }
    }
    g.production(type_list, [ty]);
    g.production(type_list, [type_list, comma, ty]);
    g.production(type_atom, [template_literal_type]);
    g.production(
        template_literal_type,
        [template_quote, template_type_parts, template_quote],
    );
    g.production(template_type_parts, []);
    for token in [
        template_text,
        template_dollar,
        template_escape,
        template_type_substitution,
    ] {
        g.production(template_type_parts, [template_type_parts, token]);
    }
    g.production(template_type_substitution, [template_open, ty, rb]);
    g.production(type_atom, [tuple_type]);
    g.production(tuple_type, [ls, rs]);
    g.production(tuple_type, [ls, tuple_elements, rs]);
    g.production(tuple_type, [ls, trailing_tuple_elements, rs]);
    g.production(tuple_elements, [tuple_element]);
    g.production(tuple_elements, [tuple_elements, comma, tuple_element]);
    g.production(trailing_tuple_elements, [tuple_elements, comma]);
    g.production(tuple_element, [ty]);
    g.production(tuple_element, [named_tuple_element]);
    g.production(tuple_element, [optional_tuple_type]);
    g.production(tuple_element, [rest_tuple_type]);
    g.production(named_tuple_element, [identifier_name, colon, ty]);
    g.production(named_tuple_element, [identifier_name, question, colon, ty]);
    g.production(
        named_tuple_element,
        [dot, dot, dot, identifier_name, colon, ty],
    );
    // A bare union, intersection, or function before ? has a different native AST.
    g.production(optional_tuple_type, [type_postfix, question]);
    g.production(rest_tuple_type, [dot, dot, dot, ty]);
    for token in [ktrue, kfalse, knull, string, number, star] {
        g.production(type_atom, [token]);
    }
    g.production(type_atom, [minus, number]);
    g.production(type_atom, [plus, number]);
    g.production(type_atom, [kimport, lp, string, rp]);
    g.production(
        type_atom,
        [kimport, lp, string, rp, dot, import_type_member],
    );
    g.production(type_atom, [exact_object_open, members, exact_object_close]);
    g.production(type_postfix, [type_postfix, ls, ty, rs]);
    // Keep all three name levels, but exclude leading contextual keyof and infer.
    g.production(type_atom, [type_qualified_name]);
    g.production(type_qualified_name, [type_identifier_name]);
    g.production(type_qualified_name, [type_qualified_name, dot, identifier]);
    g.production(
        type_qualified_name,
        [type_qualified_name, dot, void_type_identifier],
    );
    g.production(
        type_qualified_name,
        [type_qualified_name, dot, property_keyword_identifier],
    );
    g.production(type_identifier_name, [type_identifier]);
    let p_pm_ro = p_nonempty_pm_readonly.unwrap();
    for (token, ident_name_pid) in ident_name_kw_pids {
        let type_pid = g.production_id(type_identifier_name, [token]);
        g.allow_conflict(ident_name_pid, type_pid, rp);
        g.allow_conflict(ident_name_pid, type_pid, question);
        g.allow_conflict(p_pm_ro, type_pid, token);
    }
    let mut p_type_ident_asserts = None;
    for token in [
        identifier_token,
        asserts_token,
        kget,
        kset,
        koverride,
        kunique,
        kout,
        satisfies_token,
    ] {
        let type_pid = g.production_id(type_identifier, [token]);
        if token == asserts_token {
            p_type_ident_asserts = Some(type_pid);
        }
        g.allow_conflict(p_pm_ro, type_pid, token);
        if let Some(&(_, ident_pid)) = ident_pids.iter().find(|&&(t, _)| t == token) {
            g.allow_conflict(ident_pid, type_pid, rp);
            g.allow_conflict(ident_pid, type_pid, question);
            if typescript {
                g.allow_conflict(ident_pid, type_pid, gt);
                g.allow_conflict(ident_pid, type_pid, kextends);
            }
        }
    }
    // Retain the qualified-name and identifier wrapper levels for the void type.
    g.production(type_atom, [void_type_qualified_name]);
    g.production(void_type_qualified_name, [void_type_identifier_name]);
    g.production(void_type_identifier_name, [void_type_identifier]);
    g.production(void_type_identifier, [kvoid]);
    g.production(type_atom, [ktypeof, qualified_name]);
    g.production(type_atom, [ktypeof, kimport, lp, string, rp]);
    g.production(
        type_atom,
        [ktypeof, kimport, lp, string, rp, dot, import_type_member],
    );
    g.production(type_atom, [lb, members, rb]);
    g.production(type_atom, [mapped_type]);
    g.production(
        mapped_type,
        [lb, mapped_type_member, mapped_type_terminator, rb],
    );
    let mapped_as = g.nonterminal("mapped_type_as", false);
    g.production(mapped_as, []);
    g.production(mapped_as, [as_token, ty]);
    for ro_prefix in [
        &[][..],
        &[kreadonly][..],
        &[plus, kreadonly][..],
        &[minus, kreadonly][..],
    ] {
        let mut rhs = ro_prefix.to_vec();
        rhs.extend_from_slice(&[
            ls,
            identifier_name,
            kin,
            ty,
            mapped_as,
            rs,
            mapped_type_optional,
            colon,
            ty,
        ]);
        g.production(mapped_type_member, rhs);
    }
    g.production(mapped_type_optional, []);
    g.production(mapped_type_optional, [question]);
    g.production(mapped_type_optional, [plus, question]);
    g.production(mapped_type_optional, [minus, question]);
    g.production(mapped_type_terminator, []);
    g.production(mapped_type_terminator, [semi]);
    g.production(mapped_type_terminator, [comma]);
    g.production(mapped_type_terminator, [asi_nl]);
    g.production(type_atom, [parenthesized_type]);
    g.production(parenthesized_type, [lp, parenthesized_union, rp]);
    g.production(parenthesized_type, [lp, leading_union, rp]);
    g.production(parenthesized_type, [lp, function_type, rp]);
    g.production(parenthesized_type, [lp, constructor_type, rp]);
    g.production(parenthesized_type, [lp, readonly_type, rp]);
    g.production(parenthesized_type, [lp, infer_type, rp]);
    g.production(parenthesized_type, [lp, type_qualified_name, rp]);
    g.production(parenthesized_type, [lp, type_atom, type_arguments, rp]);
    g.production(parenthesized_type, [lp, lb, members, rb, rp]);
    g.production(parenthesized_type, [lp, tuple_type, rp]);
    g.production(parenthesized_type, [lp, type_postfix, ls, rs, rp]);
    g.production(parenthesized_type, [lp, type_postfix, ls, ty, rs, rp]);
    g.production(parenthesized_type, [lp, parenthesized_type, rp]);
    g.production(
        parenthesized_type,
        [
            lp,
            intersection,
            kextends,
            union,
            question,
            ty,
            colon,
            ty,
            rp,
        ],
    );
    g.production(
        parenthesized_type,
        [
            lp,
            parenthesized_union,
            kextends,
            union,
            question,
            ty,
            colon,
            ty,
            rp,
        ],
    );
    g.production(parenthesized_type, [lp, leading_intersection, rp]);
    g.production(
        parenthesized_type,
        [lp, parenthesized_nontrivial_intersection, rp],
    );
    g.production(parenthesized_type, [lp, keyof_type, rp]);
    g.production(parenthesized_type, [lp, void_type_qualified_name, rp]);
    g.production(parenthesized_type, [lp, kunique, identifier_token, rp]);
    for tok in [ktrue, kfalse, knull, string, number, template_literal_type] {
        g.production(parenthesized_type, [lp, tok, rp]);
    }
    // The existing intersection rule already handles every earlier member.
    g.production(
        parenthesized_nontrivial_intersection,
        [intersection, type_intersection, type_postfix],
    );
    g.production(
        parenthesized_nontrivial_intersection,
        [intersection, type_intersection, keyof_type],
    );
    g.production(type_predicate, [identifier_name, kis, opt_asi, ty]);
    let p_asserts_bare = g.production_id(
        assertion_predicate,
        [asserts_token, assertion_parameter_name],
    );
    g.production(
        assertion_predicate,
        [asserts_token, assertion_type_predicate],
    );
    g.production(
        assertion_type_predicate,
        [assertion_parameter_name, kis, opt_asi, ty],
    );
    let p_asserts_type_nl = g.production_id(
        assertion_type_predicate,
        [assertion_parameter_name, asi_nl, kis, opt_asi, ty],
    );
    g.allow_conflict(p_asserts_bare, p_asserts_type_nl, asi_nl);
    g.production(assertion_parameter_name, [assertion_parameter_identifier]);
    g.production(assertion_parameter_identifier, [assertion_parameter_token]);
    let p_assertion_param_satisfies =
        g.production_id(assertion_parameter_identifier, [satisfies_token]);
    g.allow_conflict(
        p_type_ident_asserts.unwrap(),
        p_assertion_param_satisfies,
        satisfies_token,
    );
    g.production(
        parenthesized_union,
        [intersection, type_union, intersection],
    );
    g.production(
        parenthesized_union,
        [parenthesized_union, type_union, intersection],
    );
    g.production(
        interface,
        [kinterface, identifier, opt_asi, lb, members, rb],
    );
    g.production(
        interface,
        [
            kinterface, identifier, kextends, type_list, opt_asi, lb, members, rb,
        ],
    );
    g.production(
        interface,
        [
            kinterface,
            identifier,
            generic_parameters,
            opt_asi,
            lb,
            members,
            rb,
        ],
    );
    g.production(
        interface,
        [
            kinterface,
            identifier,
            generic_parameters,
            kextends,
            type_list,
            opt_asi,
            lb,
            members,
            rb,
        ],
    );
    g.production(members, []);
    g.production(members, [member_list]);
    g.production(members, [member_list, final_member]);
    g.production(members, [final_member]);
    g.production(member_list, [member]);
    g.production(member_list, [member_list, member]);
    g.production(member, [index_signature]);
    g.production(
        index_signature,
        [ls, identifier_name, colon, ty, rs, colon, ty, member_end],
    );
    g.production(
        index_signature,
        [
            kreadonly,
            ls,
            identifier_name,
            colon,
            ty,
            rs,
            colon,
            ty,
            member_end,
        ],
    );
    g.production(final_member, [final_index_signature]);
    g.production(
        final_index_signature,
        [ls, identifier_name, colon, ty, rs, colon, ty],
    );
    g.production(
        final_index_signature,
        [kreadonly, ls, identifier_name, colon, ty, rs, colon, ty],
    );
    // A qualified key shares identifier_name with index and mapped signatures until the dot.
    // Keep every expression level and the bare base's primary and postfix levels.
    g.production(computed_type_property, [ls, computed_type_expr, rs]);
    g.production(computed_type_property, [ls, identifier_name, rs]);
    g.production(computed_type_property, [ls, string, rs]);
    g.production(computed_type_property, [ls, number, rs]);
    for (lhs, child) in [
        (computed_type_expr, computed_type_assignment),
        (computed_type_assignment, computed_type_or),
        (computed_type_or, computed_type_and),
        (computed_type_and, computed_type_equality),
        (computed_type_equality, computed_type_compare),
        (computed_type_compare, computed_type_relational),
        (computed_type_relational, computed_type_additive),
        (computed_type_additive, computed_type_multiply),
        (computed_type_multiply, computed_type_unary),
        (computed_type_unary, computed_type_postfix),
        (computed_type_base_postfix, computed_type_primary),
        (computed_type_primary, identifier_name),
    ] {
        g.production(lhs, [child]);
    }
    g.production(
        computed_type_postfix,
        [computed_type_base_postfix, dot, property_name],
    );
    g.production(
        computed_type_postfix,
        [computed_type_postfix, dot, property_name],
    );
    for (lhs, ending) in [(member, vec![member_end]), (final_member, vec![])] {
        for is_readonly in [false, true] {
            for optional in [false, true] {
                let mut rhs = Vec::new();
                if is_readonly {
                    rhs.push(kreadonly);
                }
                rhs.push(computed_type_property);
                if optional {
                    rhs.push(question);
                }
                rhs.extend_from_slice(&[colon, ty]);
                rhs.extend_from_slice(&ending);
                g.production(lhs, rhs);
            }
        }
    }
    for (lhs, ending) in [
        (method_signature, vec![member_end]),
        (final_method_signature, vec![]),
    ] {
        for optional in [false, true] {
            for generic in [false, true] {
                let mut rhs = vec![computed_type_property];
                if optional {
                    rhs.push(question);
                }
                if generic {
                    rhs.push(generic_parameters);
                }
                rhs.extend_from_slice(&[lp, runtime_params, rp, optreturn]);
                rhs.extend_from_slice(&ending);
                g.production(lhs, rhs);
            }
        }
    }
    g.production(member, [identifier_name, opttype, member_end]);
    g.production(member, [identifier_name, question, opttype, member_end]);
    g.production(final_member, [identifier_name, colon, ty]);
    g.production(final_member, [identifier_name, question, colon, ty]);
    g.production(member, [kreadonly, colon, ty, member_end]);
    g.production(member, [kreadonly, question, opttype, member_end]);
    g.production(final_member, [kreadonly, colon, ty]);
    g.production(final_member, [kreadonly, question, colon, ty]);
    g.production(member, [kreadonly, identifier_name, opttype, member_end]);
    g.production(
        member,
        [kreadonly, identifier_name, question, opttype, member_end],
    );
    g.production(final_member, [kreadonly, identifier_name, colon, ty]);
    g.production(
        final_member,
        [kreadonly, identifier_name, question, colon, ty],
    );
    g.production(member, [kreadonly, kasync, opttype, member_end]);
    g.production(member, [kreadonly, kasync, question, opttype, member_end]);
    g.production(final_member, [kreadonly, kasync, colon, ty]);
    g.production(final_member, [kreadonly, kasync, question, colon, ty]);
    g.production(
        method_signature,
        [kreadonly, lp, runtime_params, rp, optreturn, member_end],
    );
    g.production(
        final_method_signature,
        [kreadonly, lp, runtime_params, rp, optreturn],
    );
    // Quoted and numeric names apply only to type members. Value and class names keep their old routes.
    for literal_key in [string, number] {
        g.production(member, [literal_key, opttype, member_end]);
        g.production(member, [literal_key, question, opttype, member_end]);
        g.production(final_member, [literal_key, colon, ty]);
        g.production(final_member, [literal_key, question, colon, ty]);
        g.production(member, [kreadonly, literal_key, opttype, member_end]);
        g.production(
            member,
            [kreadonly, literal_key, question, opttype, member_end],
        );
        g.production(final_member, [kreadonly, literal_key, colon, ty]);
        g.production(final_member, [kreadonly, literal_key, question, colon, ty]);
    }
    g.production(member, [method_signature]);
    g.production(final_member, [final_method_signature]);
    g.production(member, [call_signature]);
    g.production(final_member, [final_call_signature]);
    g.production(
        call_signature,
        [lp, runtime_params, rp, optreturn, member_end],
    );
    g.production(final_call_signature, [lp, runtime_params, rp, optreturn]);
    g.production(
        call_signature,
        [
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            member_end,
        ],
    );
    g.production(
        final_call_signature,
        [generic_parameters, lp, runtime_params, rp, optreturn],
    );
    g.production(member, [construct_signature]);
    g.production(final_member, [final_construct_signature]);
    g.production(
        construct_signature,
        [knew, lp, runtime_params, rp, optreturn, member_end],
    );
    g.production(
        final_construct_signature,
        [knew, lp, runtime_params, rp, optreturn],
    );
    // Allow `as` as a member/method name in TS mode (in JS mode `as_token` is part of `identifier_name`).
    let mut member_kw_names = vec![
        ktry,
        kcatch,
        kfinally,
        kin,
        kpublic,
        kprivate,
        kprotected,
        kstatic,
        kabstract,
        kclass,
        kfor,
        kfunction,
        kreturn,
        kif,
        kelse,
        kwhile,
        klet,
        kconst,
        kvar,
        ktrue,
        kfalse,
        knull,
        kasync,
        kawait,
        kexport,
        kimport,
        ktypeof,
        kthrow,
        kextends,
        kimplements,
        kinterface,
        kenum,
        kinstanceof,
        void_type_identifier_name,
        property_keyword_identifier_name,
    ];
    if typescript {
        member_kw_names.push(kdeclare);
        member_kw_names.push(as_token);
    }
    for name in member_kw_names {
        for optional in [false, true] {
            for generic in [false, true] {
                let mut rhs = vec![name];
                if optional {
                    rhs.push(question);
                }
                if generic {
                    rhs.push(generic_parameters);
                }
                rhs.extend_from_slice(&[lp, runtime_params, rp, optreturn, member_end]);
                g.production(method_signature, rhs);

                let mut final_rhs = vec![name];
                if optional {
                    final_rhs.push(question);
                }
                if generic {
                    final_rhs.push(generic_parameters);
                }
                final_rhs.extend_from_slice(&[lp, runtime_params, rp, optreturn]);
                g.production(final_method_signature, final_rhs);
            }
        }
        g.production(member, [name, opttype, member_end]);
        g.production(member, [name, question, opttype, member_end]);
        g.production(final_member, [name, colon, ty]);
        g.production(final_member, [name, question, colon, ty]);
        if name != kasync
            && name != void_type_identifier_name
            && name != property_keyword_identifier_name
        {
            g.production(member, [kreadonly, name, opttype, member_end]);
            g.production(member, [kreadonly, name, question, opttype, member_end]);
        }
        if name != kasync {
            g.production(final_member, [kreadonly, name, colon, ty]);
            g.production(final_member, [kreadonly, name, question, colon, ty]);
        }
    }
    g.production(member, [knew, opttype, member_end]);
    g.production(member, [knew, question, opttype, member_end]);
    g.production(final_member, [knew, colon, ty]);
    g.production(final_member, [knew, question, colon, ty]);
    for vis in [kpublic, kprivate, kprotected] {
        g.production(member, [vis, identifier_name, opttype, member_end]);
        g.production(
            member,
            [vis, identifier_name, question, opttype, member_end],
        );
        g.production(
            member,
            [vis, kreadonly, identifier_name, opttype, member_end],
        );
        g.production(
            member,
            [
                vis,
                kreadonly,
                identifier_name,
                question,
                opttype,
                member_end,
            ],
        );
        g.production(final_member, [vis, identifier_name, colon, ty]);
        g.production(final_member, [vis, kreadonly, identifier_name, colon, ty]);
        g.production(
            method_signature,
            [
                vis,
                identifier_name,
                lp,
                runtime_params,
                rp,
                optreturn,
                member_end,
            ],
        );
        g.production(
            final_method_signature,
            [vis, identifier_name, lp, runtime_params, rp, optreturn],
        );
    }
    if typescript {
        g.production(member, [kexport, function]);
        for (lhs, ending) in [
            (method_signature, vec![member_end]),
            (final_method_signature, vec![]),
        ] {
            for prop in [property_name, computed_type_property, string, number] {
                let mut getter = vec![kget, prop, lp, rp, opttype];
                getter.extend_from_slice(&ending);
                g.production(lhs, getter);
                let mut setter = vec![kset, prop, lp, binding_pattern, opttype, rp];
                setter.extend_from_slice(&ending);
                g.production(lhs, setter);
            }
        }
    }
    g.production(
        method_signature,
        [
            identifier_name,
            lp,
            runtime_params,
            rp,
            optreturn,
            member_end,
        ],
    );
    g.production(
        final_method_signature,
        [identifier_name, lp, runtime_params, rp, optreturn],
    );
    g.production(
        method_signature,
        [
            identifier_name,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            member_end,
        ],
    );
    g.production(
        final_method_signature,
        [
            identifier_name,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
        ],
    );
    g.production(
        final_method_signature,
        [identifier_name, question, lp, runtime_params, rp, optreturn],
    );
    g.production(
        method_signature,
        [
            identifier_name,
            question,
            lp,
            runtime_params,
            rp,
            optreturn,
            member_end,
        ],
    );
    g.production(
        member,
        [kreadonly, void_type_identifier_name, opttype, member_end],
    );
    g.production(
        member,
        [
            kreadonly,
            void_type_identifier_name,
            question,
            opttype,
            member_end,
        ],
    );
    g.production(
        member,
        [
            kreadonly,
            property_keyword_identifier_name,
            opttype,
            member_end,
        ],
    );
    g.production(
        member,
        [
            kreadonly,
            property_keyword_identifier_name,
            question,
            opttype,
            member_end,
        ],
    );
    g.production(alias, [ktype, identifier, assign, ty, stmt_end]);
    g.production(enumeration, [kenum, identifier_name, lb, enum_members, rb]);
    g.production(enum_members, []);
    g.production(enum_members, [enum_member_list]);
    g.production(enum_members, [enum_member_list, comma]);
    g.production(enum_member_list, [enum_member]);
    g.production(enum_member_list, [enum_member_list, comma, enum_member]);
    for name in [property_name, string] {
        g.production(enum_member, [name]);
        g.production(enum_member, [name, assign, assignment_expr]);
    }
    g.production(
        alias,
        [ktype, identifier, generic_parameters, assign, ty, stmt_end],
    );
    g.production(
        class,
        [
            class_modifiers,
            kclass,
            identifier,
            class_extends,
            implements_list,
            opt_asi,
            lb,
            class_members_body,
            rb,
        ],
    );
    g.production(
        class,
        [
            class_modifiers,
            kclass,
            identifier,
            generic_parameters,
            class_extends,
            implements_list,
            opt_asi,
            lb,
            class_members_body,
            rb,
        ],
    );
    g.production(
        class_expression,
        [kclass, opt_asi, lb, class_members_body, rb],
    );
    g.production(
        class_expression,
        [kclass, identifier, opt_asi, lb, class_members_body, rb],
    );
    g.production(
        class_expression,
        [
            kclass,
            class_expression_extends,
            opt_asi,
            lb,
            class_members_body,
            rb,
        ],
    );
    g.production(
        class_expression,
        [
            kclass,
            identifier,
            class_expression_extends,
            opt_asi,
            lb,
            class_members_body,
            rb,
        ],
    );
    g.production(
        class_expression,
        [
            kclass,
            class_expression_implements,
            opt_asi,
            lb,
            class_members_body,
            rb,
        ],
    );
    g.production(
        class_expression,
        [
            kclass,
            identifier,
            class_expression_implements,
            opt_asi,
            lb,
            class_members_body,
            rb,
        ],
    );
    g.production(
        class_expression,
        [
            kclass,
            class_expression_extends,
            class_expression_implements,
            opt_asi,
            lb,
            class_members_body,
            rb,
        ],
    );
    g.production(
        class_expression,
        [
            kclass,
            identifier,
            class_expression_extends,
            class_expression_implements,
            opt_asi,
            lb,
            class_members_body,
            rb,
        ],
    );
    if typescript {
        for (with_name, with_ext, with_impl) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (true, true, false),
            (false, false, true),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ] {
            let mut rhs = vec![kclass];
            if with_name {
                rhs.push(identifier);
            }
            rhs.push(generic_parameters);
            if with_ext {
                rhs.push(class_expression_extends);
            }
            if with_impl {
                rhs.push(class_expression_implements);
            }
            rhs.extend_from_slice(&[opt_asi, lb, class_members_body, rb]);
            g.production(class_expression, rhs);
        }
    }
    g.production(decorators, [decorator, opt_asi]);
    g.production(decorators, [decorators, decorator, opt_asi]);
    g.production(decorator, [decorator_mark, qualified_name]);
    g.production(decorator, [decorator_mark, kreadonly]);
    g.production(decorator, [decorator_mark, qualified_name, args]);
    if typescript {
        g.production(
            decorator,
            [decorator_mark, qualified_name, type_arguments, args],
        );
    }
    g.production(decorator, [decorator_mark, lp, expr, rp]);
    g.production(decorator, [decorator_mark, lp, expr, rp, args]);
    g.production(qualified_name, [identifier_name]);
    let qualified_tail = g.nonterminal("qualified_tail", false);
    g.production(qualified_tail, [identifier]);
    g.production(qualified_tail, [void_type_identifier]);
    g.production(qualified_tail, [property_keyword_identifier]);
    for tok in [
        kvar,
        klet,
        kconst,
        kclass,
        kfunction,
        kreturn,
        kif,
        kelse,
        kfor,
        kwhile,
        knew,
        ktrue,
        kfalse,
        knull,
        kin,
        kof,
        kimport,
        kexport,
        kasync,
        kawait,
        ktypeof,
        kthrow,
        ktry,
        kcatch,
        kfinally,
        ktype,
        kfrom,
        kmeta,
        kpublic,
        kprivate,
        kprotected,
        kstatic,
        kabstract,
        kreadonly,
        kinterface,
        kenum,
        kextends,
        kimplements,
        kinstanceof,
    ] {
        g.production(qualified_tail, [tok]);
    }
    if typescript {
        g.production(qualified_tail, [kdeclare]);
    }
    g.production(qualified_tail, [as_token]);
    let p_qual_dot = g.production_id(qualified_name, [qualified_name, dot, qualified_tail]);
    // Require an index before any tails; keep the old qualified-name routes disjoint.
    let p_idx_ls_1 = g.production_id(indexed_constructor_target, [qualified_name, ls, expr, rs]);
    let p_idx_par_dot = g.production_id(
        indexed_constructor_target,
        [lp, nonbare_assignment, rp, dot, property_name],
    );
    let p_idx_par_ls = g.production_id(
        indexed_constructor_target,
        [lp, nonbare_assignment, rp, ls, expr, rs],
    );
    let p_idx_name_dot = g.production_id(
        indexed_constructor_target,
        [parenthesized_name, dot, property_name],
    );
    let p_idx_name_ls = g.production_id(
        indexed_constructor_target,
        [parenthesized_name, ls, expr, rs],
    );
    let p_idx_ls_2 = g.production_id(
        indexed_constructor_target,
        [indexed_constructor_target, ls, expr, rs],
    );
    let p_idx_dot = g.production_id(
        indexed_constructor_target,
        [indexed_constructor_target, dot, property_name],
    );
    g.production(type_assertion, [type_qualified_name]);
    g.production(type_assertion, [void_type_qualified_name]);
    g.production(type_assertion, [type_qualified_name, type_arguments]);
    g.production(type_assertion, [ktypeof, qualified_name]);
    g.production(type_assertion, [ktypeof, kimport, lp, string, rp]);
    g.production(
        type_assertion,
        [ktypeof, kimport, lp, string, rp, dot, import_type_member],
    );
    g.production(
        type_assertion,
        [kimport, lp, string, rp, dot, import_type_member],
    );
    g.production(type_assertion, [tuple_type]);
    g.production(type_assertion, [parenthesized_type]);
    g.production(type_assertion, [parenthesized_type_query]);
    g.production(type_assertion, [type_assertion, ls, rs]);
    g.production(type_assertion, [type_assertion, ls, ty, rs]);
    g.production(type_assertion, [lb, members, rb]);
    g.production(type_assertion, [mapped_type]);
    g.production(type_assertion, [kconst]);
    g.production(type_assertion, [string]);
    g.production(type_assertion, [number]);
    g.production(type_assertion, [minus, number]);
    g.production(type_assertion, [plus, number]);
    g.production(type_assertion, [ktrue]);
    g.production(type_assertion, [kfalse]);
    g.production(type_assertion, [knull]);
    g.production(type_assertion, [template_literal_type]);
    // Match the named assertion-member level without allowing suffixes outside keyof.
    g.production(keyof_type_assertion, [keyof_type]);
    g.production(assertion_intersection, [type_assertion]);
    g.production(assertion_intersection, [readonly_type]);
    g.production(assertion_intersection, [keyof_type_assertion]);
    g.production(
        assertion_intersection,
        [assertion_intersection, type_intersection, type_assertion],
    );
    g.production(
        assertion_intersection,
        [assertion_intersection, type_intersection, readonly_type],
    );
    g.production(
        assertion_intersection,
        [
            assertion_intersection,
            type_intersection,
            keyof_type_assertion,
        ],
    );
    g.production(
        assertion_union,
        [assertion_intersection, type_union, assertion_intersection],
    );
    g.production(
        assertion_union,
        [assertion_union, type_union, assertion_intersection],
    );
    g.production(assertion_target, [assertion_intersection]);
    g.production(assertion_target, [assertion_union]);
    g.production(
        conditional_type_assertion,
        [
            assertion_intersection,
            kextends,
            union,
            question,
            ty,
            colon,
            ty,
        ],
    );
    g.production(assertion_target, [conditional_type_assertion]);
    g.production(
        leading_assertion_union,
        [type_union, assertion_intersection],
    );
    g.production(leading_assertion_union, [type_union, assertion_union]);
    g.production(
        leading_assertion_intersection,
        [type_intersection, assertion_intersection],
    );
    g.production(assertion_target, [leading_assertion_union]);
    g.production(assertion_target, [leading_assertion_intersection]);
    // Keep assertion levels without making a function an intersection member.
    g.production(function_type_assertion, [function_type]);
    g.production(function_type_assertion, [constructor_type]);
    g.production(function_assertion_intersection, [function_type_assertion]);
    g.production(assertion_target, [function_assertion_intersection]);
    g.production(class_modifiers, []);
    g.production(class_modifiers, [class_modifiers, kabstract]);
    g.production(class_extends, []);
    g.production(class_extends, [kextends, type_list]);
    g.production(class_extends, [kextends, type_atom, args]);
    g.production(class_extends, [kextends, type_atom, args, args]);
    g.production(class_extends, [kextends, type_atom, args, type_arguments]);
    // Keep the heritage level without duplicating the existing bare class expressions.
    g.production(class_expression_extends, [kextends, type_list]);
    g.production(class_expression_extends, [kextends, type_atom, args]);
    g.production(class_expression_extends, [kextends, type_atom, args, args]);
    g.production(
        class_expression_extends,
        [kextends, type_atom, args, type_arguments],
    );
    g.production(
        class_expression_extends,
        [kextends, lp, type_atom, as_token, ty, rp],
    );
    g.production(implements_list, []);
    g.production(implements_list, [kimplements, type_list]);
    // Match the implements level without duplicating nullable class-expression routes.
    g.production(class_expression_implements, [kimplements, type_list]);
    g.production(class_members_body, [class_members]);
    g.production(class_members_body, [class_members, open_class_member]);
    for name in [
        identifier,
        private_identifier,
        computed_property,
        contextual_field_identifier,
        class_keyword_identifier,
        number,
        string,
    ] {
        for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
            for suffix in [
                &[][..],
                &[colon, ty][..],
                &[colon, ty, assign, expr][..],
                &[question, colon, ty][..],
                &[question, colon, ty, assign, expr][..],
                &[not, colon, ty][..],
                &[assign, expr][..],
                &[lp, runtime_params, rp, optreturn][..],
            ] {
                let mut rhs = prefix.clone();
                rhs.push(name);
                rhs.extend_from_slice(suffix);
                g.production(open_class_member, rhs);
            }
        }
    }
    if typescript {
        for name in [
            identifier,
            private_identifier,
            computed_property,
            contextual_field_identifier,
            async_field_identifier,
            void_type_identifier,
            property_keyword_identifier,
            class_keyword_identifier,
            number,
            string,
        ] {
            for prefix in [
                vec![member_modifiers, kdeclare, member_modifiers],
                vec![decorators, member_modifiers, kdeclare, member_modifiers],
            ] {
                for suffix in [
                    &[][..],
                    &[question][..],
                    &[colon, ty][..],
                    &[question, colon, ty][..],
                ] {
                    let mut rhs = prefix.clone();
                    rhs.push(name);
                    rhs.extend_from_slice(suffix);
                    g.production(open_class_member, rhs);
                }
            }
        }
    }
    g.production(class_members, []);
    g.production(class_members, [class_members, class_member]);
    g.production(class_members, [class_members, semi]);
    g.production(class_members, [class_members, asi_nl]);
    let p_static_block = g.production_id(class_member, [kstatic, opt_asi, block]);
    // Match the unnamed identifier level only for new contextual field names.
    for token in [ktype, kof, kfrom, kmeta] {
        g.production(contextual_field_identifier, [token]);
    }
    if !typescript {
        g.production(contextual_field_identifier, [as_token]);
    }
    // Reserved/contextual keywords valid as ECMAScript IdentifierName class members
    // (excluding member modifiers to avoid colliding with modifier sequences and `declare protected readonly: T`).
    let mut class_kw_members = vec![
        kthrow,
        kreturn,
        kif,
        kelse,
        kwhile,
        kfor,
        kfunction,
        kclass,
        kexport,
        kimport,
        knew,
        kconst,
        klet,
        kvar,
        ktrue,
        kfalse,
        knull,
        kextends,
        kimplements,
        kinterface,
        kenum,
        ktypeof,
        kin,
        kinstanceof,
    ];
    if typescript {
        class_kw_members.push(as_token);
    }
    for token in class_kw_members {
        g.production(class_keyword_identifier, [token]);
    }
    if typescript {
        for name in [
            identifier,
            computed_property,
            contextual_field_identifier,
            async_field_identifier,
            private_identifier,
            void_type_identifier,
            property_keyword_identifier,
            class_keyword_identifier,
            number,
            string,
        ] {
            for prefix in [
                vec![member_modifiers, kdeclare, member_modifiers],
                vec![decorators, member_modifiers, kdeclare, member_modifiers],
            ] {
                for suffix in [
                    &[stmt_end][..],
                    &[question, stmt_end][..],
                    &[colon, ty, stmt_end][..],
                    &[question, colon, ty, stmt_end][..],
                ] {
                    let mut rhs = prefix.clone();
                    rhs.push(name);
                    rhs.extend_from_slice(suffix);
                    g.production(class_member, rhs);
                }
            }
        }
    }
    for name in [
        computed_property,
        contextual_field_identifier,
        private_identifier,
        number,
        string,
    ] {
        for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
            for suffix in [
                &[stmt_end][..],
                &[colon, ty, stmt_end][..],
                &[colon, ty, assign, expr, stmt_end][..],
                &[question, colon, ty, stmt_end][..],
                &[question, colon, ty, assign, expr, stmt_end][..],
                &[not, colon, ty, stmt_end][..],
                &[assign, expr, stmt_end][..],
            ] {
                let mut rhs = prefix.clone();
                rhs.push(name);
                rhs.extend_from_slice(suffix);
                g.production(class_member, rhs);
            }
        }
    }
    for name in [
        private_identifier,
        number,
        string,
        kawait,
        kasync,
        kpublic,
        kprivate,
        kprotected,
    ] {
        for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
            let mut rhs = prefix.clone();
            rhs.extend_from_slice(&[name, lp, runtime_params, rp, optreturn, opt_asi, block]);
            g.production(class_member, rhs);
        }
    }
    // Generator and optional class methods & signatures.
    for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
        for gen_prefix in [vec![star], vec![kasync, star]] {
            for name in [identifier, computed_property, private_identifier] {
                for generic in [false, true] {
                    let mut rhs = prefix.clone();
                    rhs.extend_from_slice(&gen_prefix);
                    rhs.push(name);
                    if generic {
                        rhs.push(generic_parameters);
                    }
                    rhs.extend_from_slice(&[lp, runtime_params, rp, optreturn, opt_asi, block]);
                    g.production(class_member, rhs);
                }
            }
        }
        for is_async in [false, true] {
            for generic in [false, true] {
                let mut sig = prefix.clone();
                if is_async {
                    sig.push(kasync);
                }
                sig.push(identifier);
                sig.push(question);
                if generic {
                    sig.push(generic_parameters);
                }
                sig.extend_from_slice(&[lp, runtime_params, rp, optreturn, member_end]);
                g.production(class_member, sig);
            }
        }
    }
    // Keep the field-name level without adding async to general identifiers or methods.
    g.production(async_field_identifier, [kasync]);
    for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
        for suffix in [
            &[colon, ty, stmt_end][..],
            &[colon, ty, assign, expr, stmt_end][..],
            &[question, colon, ty, stmt_end][..],
            &[assign, expr, stmt_end][..],
        ] {
            let mut rhs = prefix.clone();
            rhs.push(async_field_identifier);
            rhs.extend_from_slice(suffix);
            g.production(class_member, rhs);
        }
    }
    for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
        for name in [
            identifier,
            async_field_identifier,
            void_type_identifier,
            property_keyword_identifier,
        ] {
            let mut rhs = prefix.clone();
            rhs.extend_from_slice(&[name, question, colon, ty, assign, expr, stmt_end]);
            g.production(class_member, rhs);
        }
        for name in [
            identifier,
            void_type_identifier,
            property_keyword_identifier,
        ] {
            for generic in [false, true] {
                let mut rhs = prefix.clone();
                rhs.extend_from_slice(&[kasync, name]);
                if generic {
                    rhs.push(generic_parameters);
                }
                rhs.extend_from_slice(&[lp, runtime_params, rp, optreturn, stmt_end]);
                g.production(class_member, rhs);
            }
        }
    }
    for accessor in [get_accessor, set_accessor] {
        g.production(class_member, [member_modifiers, accessor]);
        g.production(class_member, [decorators, member_modifiers, accessor]);
    }
    for prop in [property_name, computed_property, string] {
        g.production(get_accessor, [kget, prop, lp, rp, opttype, opt_asi, block]);
        g.production(get_accessor, [kget, prop, lp, rp, opttype, stmt_end]);
        g.production(
            set_accessor,
            [kset, prop, lp, setter_parameter, rp, opt_asi, block],
        );
        g.production(
            set_accessor,
            [kset, prop, lp, setter_parameter, comma, rp, opt_asi, block],
        );
        g.production(
            set_accessor,
            [kset, prop, lp, setter_parameter, rp, stmt_end],
        );
    }
    g.production(setter_parameter, [binding_pattern, opttype, optinit]);
    for name in [
        ktry,
        kcatch,
        kfinally,
        contextual_field_identifier,
        void_type_identifier,
        property_keyword_identifier,
    ] {
        let is_new_sig_name = name != void_type_identifier && name != property_keyword_identifier;
        for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
            for generic in [false, true] {
                if generic && (!typescript || !is_new_sig_name) {
                    continue;
                }
                let mut rhs = prefix.clone();
                rhs.push(name);
                if generic {
                    rhs.push(generic_parameters);
                }
                rhs.extend_from_slice(&[lp, runtime_params, rp, optreturn, opt_asi, block]);
                g.production(class_member, rhs);
                if typescript && is_new_sig_name {
                    let mut sig = prefix.clone();
                    sig.push(name);
                    if generic {
                        sig.push(generic_parameters);
                    }
                    sig.extend_from_slice(&[lp, runtime_params, rp, optreturn, member_end]);
                    g.production(class_member, sig);
                }
            }
        }
    }
    if typescript {
        for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
            let mut idx_rhs = prefix.clone();
            idx_rhs.extend_from_slice(&[ls, identifier_name, colon, ty, rs, colon, ty, stmt_end]);
            g.production(class_member, idx_rhs);
            let mut ro_sig = prefix.clone();
            ro_sig.extend_from_slice(&[kreadonly, lp, runtime_params, rp, optreturn, member_end]);
            g.production(class_member, ro_sig);
            let mut ro_body = prefix;
            ro_body.extend_from_slice(&[
                kreadonly,
                lp,
                runtime_params,
                rp,
                optreturn,
                opt_asi,
                block,
            ]);
            g.production(class_member, ro_body);
        }
    }
    for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
        let mut async_comp = prefix.clone();
        async_comp.extend_from_slice(&[
            kasync,
            computed_property,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ]);
        g.production(class_member, async_comp);
    }
    g.production(
        class_member,
        [
            member_modifiers,
            computed_property,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            computed_property,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    if typescript {
        for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
            for optional in [false, true] {
                for generic in [false, true] {
                    let mut rhs = prefix.clone();
                    rhs.push(computed_property);
                    if optional {
                        rhs.push(question);
                    }
                    if generic {
                        rhs.push(generic_parameters);
                    }
                    rhs.extend_from_slice(&[lp, runtime_params, rp, optreturn, stmt_end]);
                    g.production(class_member, rhs);
                    if optional || generic {
                        let mut body_rhs = prefix.clone();
                        body_rhs.push(computed_property);
                        if optional {
                            body_rhs.push(question);
                        }
                        if generic {
                            body_rhs.push(generic_parameters);
                        }
                        body_rhs.extend_from_slice(&[
                            lp,
                            runtime_params,
                            rp,
                            optreturn,
                            opt_asi,
                            block,
                        ]);
                        g.production(class_member, body_rhs);
                    }
                }
            }
        }
    }
    g.production(class_member, [member_modifiers, identifier, stmt_end]);
    g.production(
        class_member,
        [decorators, member_modifiers, identifier, stmt_end],
    );
    g.production(
        class_member,
        [member_modifiers, identifier, colon, ty, stmt_end],
    );
    g.production(
        class_member,
        [
            member_modifiers,
            identifier,
            colon,
            ty,
            assign,
            expr,
            stmt_end,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            identifier,
            colon,
            ty,
            stmt_end,
        ],
    );
    g.production(
        class_member,
        [member_modifiers, identifier, question, colon, ty, stmt_end],
    );
    g.production(
        class_member,
        [
            member_modifiers,
            identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            member_end,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            identifier,
            question,
            colon,
            ty,
            stmt_end,
        ],
    );
    g.production(
        class_member,
        [
            member_modifiers,
            identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [
            member_modifiers,
            kasync,
            identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [
            member_modifiers,
            kasync,
            kcatch,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            kasync,
            identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [member_modifiers, identifier, assign, expr, stmt_end],
    );
    g.production(
        class_member,
        [member_modifiers, identifier, not, colon, ty, stmt_end],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            identifier,
            not,
            colon,
            ty,
            stmt_end,
        ],
    );
    g.production(
        class_member,
        [
            member_modifiers,
            identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            stmt_end,
        ],
    );
    g.production(
        class_member,
        [
            member_modifiers,
            identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            identifier,
            assign,
            expr,
            stmt_end,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            identifier,
            colon,
            ty,
            assign,
            expr,
            stmt_end,
        ],
    );
    g.production(
        class_member,
        [
            member_modifiers,
            kasync,
            identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    g.production(
        class_member,
        [
            decorators,
            member_modifiers,
            kasync,
            identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ],
    );
    // Keep the original class-member name levels for reserved property names.
    for rhs in [
        &[member_modifiers, void_type_identifier, colon, ty, stmt_end][..],
        &[
            member_modifiers,
            void_type_identifier,
            colon,
            ty,
            assign,
            expr,
            stmt_end,
        ][..],
        &[
            decorators,
            member_modifiers,
            void_type_identifier,
            colon,
            ty,
            stmt_end,
        ][..],
        &[
            member_modifiers,
            void_type_identifier,
            question,
            colon,
            ty,
            stmt_end,
        ][..],
        &[
            member_modifiers,
            void_type_identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            member_end,
        ][..],
        &[
            decorators,
            member_modifiers,
            void_type_identifier,
            question,
            colon,
            ty,
            stmt_end,
        ][..],
        &[
            member_modifiers,
            kasync,
            void_type_identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ][..],
        &[
            decorators,
            member_modifiers,
            kasync,
            void_type_identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ][..],
        &[
            member_modifiers,
            void_type_identifier,
            assign,
            expr,
            stmt_end,
        ][..],
        &[
            member_modifiers,
            void_type_identifier,
            not,
            colon,
            ty,
            stmt_end,
        ][..],
        &[
            member_modifiers,
            void_type_identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ][..],
        &[
            decorators,
            member_modifiers,
            void_type_identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ][..],
        &[
            decorators,
            member_modifiers,
            void_type_identifier,
            assign,
            expr,
            stmt_end,
        ][..],
        &[
            decorators,
            member_modifiers,
            void_type_identifier,
            colon,
            ty,
            assign,
            expr,
            stmt_end,
        ][..],
        &[
            member_modifiers,
            kasync,
            void_type_identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ][..],
        &[
            decorators,
            member_modifiers,
            kasync,
            void_type_identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ][..],
    ] {
        g.production(class_member, rhs.iter().copied());
        g.production(
            class_member,
            rhs.iter().copied().map(|symbol| {
                if symbol == void_type_identifier {
                    property_keyword_identifier
                } else {
                    symbol
                }
            }),
        );
        g.production(
            class_member,
            rhs.iter().copied().map(|symbol| {
                if symbol == void_type_identifier {
                    class_keyword_identifier
                } else {
                    symbol
                }
            }),
        );
    }
    for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
        let mut body_rhs = prefix.clone();
        body_rhs.extend_from_slice(&[
            class_keyword_identifier,
            lp,
            runtime_params,
            rp,
            optreturn,
            opt_asi,
            block,
        ]);
        g.production(class_member, body_rhs);
        let mut opt_rhs = prefix;
        opt_rhs.extend_from_slice(&[
            class_keyword_identifier,
            question,
            colon,
            ty,
            assign,
            expr,
            stmt_end,
        ]);
        g.production(class_member, opt_rhs);
    }
    for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
        let mut method = prefix.clone();
        method.extend_from_slice(&[kstatic, lp, runtime_params, rp, optreturn, opt_asi, block]);
        g.production(class_member, method);
        let mut field = prefix;
        field.extend_from_slice(&[kstatic, colon, ty, stmt_end]);
        g.production(class_member, field);
    }
    if typescript {
        for prefix in [vec![member_modifiers], vec![decorators, member_modifiers]] {
            let mut sig = prefix.clone();
            sig.extend_from_slice(&[
                kstatic,
                generic_parameters,
                lp,
                runtime_params,
                rp,
                optreturn,
                opt_asi,
                block,
            ]);
            g.production(class_member, sig);
        }
        g.production(
            class_member,
            [
                member_modifiers,
                class_keyword_identifier,
                generic_parameters,
                lp,
                runtime_params,
                rp,
                optreturn,
                semi,
            ],
        );
    }
    g.production(
        class_member,
        [
            member_modifiers,
            property_keyword_identifier,
            generic_parameters,
            lp,
            runtime_params,
            rp,
            optreturn,
            semi,
        ],
    );
    let p_member_modifiers_empty = g.production_id(member_modifiers, []);
    g.allow_conflict(p_member_modifiers_empty, p_static_block, kstatic);
    for modifier in [
        kpublic, kprivate, kprotected, kstatic, kreadonly, kabstract, koverride,
    ] {
        g.production(member_modifiers, [member_modifiers, modifier]);
    }
    g.production(expr, [assignment_expr]);
    g.production(assignment_expr, [logical_or]);
    g.production(assignment_expr, [nullish]);
    g.production(assignment_expr, [conditional]);
    g.production(
        conditional,
        [logical_or, question, expr, colon, assignment_expr],
    );
    g.production(
        conditional,
        [nullish, question, expr, colon, assignment_expr],
    );
    g.production(nullish, [equality, coalesce, equality]);
    g.production(nullish, [nullish, coalesce, equality]);
    g.production(nullish, [equality, coalesce, kasync]);
    g.production(nullish, [nullish, coalesce, kasync]);
    g.production(nullish, [kasync, coalesce, equality]);
    g.production(nullish, [kasync, coalesce, kasync]);
    g.production(assignment_expr, [postfix, assign, assignment_expr]);
    g.production(
        assignment_expr,
        [postfix, compound_assignment, assignment_expr],
    );
    g.production(assignment_expr, [arrow_function]);
    g.production(arrow_function, [identifier_name, arrow, arrow_body]);
    g.production(arrow_function, [kasync, arrow, arrow_body]);
    g.production(arrow_function, [kasync, identifier_name, arrow, arrow_body]);
    g.production(
        arrow_function,
        [parenthesized_name, optreturn, arrow, arrow_body],
    );
    g.production(
        arrow_function,
        [parenthesized_default, optreturn, arrow, arrow_body],
    );
    g.production(
        arrow_function,
        [parenthesized_object_candidate, optreturn, arrow, arrow_body],
    );
    g.production(
        arrow_function,
        [kasync, parenthesized_default, optreturn, arrow, arrow_body],
    );
    g.production(
        arrow_function,
        [
            kasync,
            parenthesized_object_candidate,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            typed_object_arrow_parameter,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    let default_obj_props = g.nonterminal("default_object_properties", false);
    let default_after_nonshorthand = g.nonterminal("default_after_nonshorthand", false);
    let default_obj_prop_tail = g.nonterminal("default_object_property_tail", false);
    let default_binding_prop = g.nonterminal("default_binding_property", false);
    g.production(
        default_obj_pattern,
        [lb, object_list_line_trivia, default_obj_props, rb],
    );
    g.production(
        default_obj_props,
        [default_binding_prop, default_obj_prop_tail],
    );
    g.production(
        default_obj_props,
        [
            shorthand_property,
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            default_obj_props,
        ],
    );
    g.production(
        default_obj_props,
        [nonshorthand_property, default_after_nonshorthand],
    );
    g.production(
        default_after_nonshorthand,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            default_binding_prop,
            default_obj_prop_tail,
        ],
    );
    g.production(
        default_after_nonshorthand,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            object_property,
            default_after_nonshorthand,
        ],
    );
    g.production(default_obj_prop_tail, [object_list_line_trivia]);
    g.production(
        default_obj_prop_tail,
        [object_list_line_trivia, comma, object_list_line_trivia],
    );
    g.production(
        default_obj_prop_tail,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            default_binding_prop,
            default_obj_prop_tail,
        ],
    );
    g.production(
        default_obj_prop_tail,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            object_property,
            default_obj_prop_tail,
        ],
    );
    g.production(default_binding_prop, [identifier_name, assign, expr]);
    {
        let pat = default_obj_pattern;
        g.production(
            arrow_function,
            [lp, pat, opttype, optinit, rp, optreturn, arrow, arrow_body],
        );
        g.production(
            arrow_function,
            [
                lp,
                pat,
                opttype,
                optinit,
                comma,
                untyped_arrow_tail,
                rp,
                optreturn,
                arrow,
                arrow_body,
            ],
        );
    }
    let p_arrow_empty_obj = g.production_id(
        arrow_function,
        [lp, empty_object, rp, optreturn, arrow, arrow_body],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            noncand_obj_binding,
            opttype,
            optinit,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            noncand_arr_binding,
            opttype,
            optinit,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    let p_arrow_cand_def = g.production_id(
        arrow_function,
        [
            lp,
            candidate_postfix,
            assign,
            assignment_expr,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            candidate_postfix,
            assign,
            assignment_expr,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    let p_arrow_empty_obj_comma = g.production_id(
        arrow_function,
        [
            lp,
            empty_object,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            noncand_obj_binding,
            opttype,
            optinit,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            noncand_arr_binding,
            opttype,
            optinit,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    let untyped_generic_first = g.nonterminal("untyped_generic_first_parameter", false);
    g.production(untyped_generic_first, [bare_name]);
    g.production(untyped_generic_first, [bare_assignment]);
    g.production(untyped_generic_first, [candidate_object, optinit]);
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            empty_object,
            optinit,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            empty_object,
            optinit,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(untyped_generic_first, [empty_object, optinit]);
    g.production(
        untyped_generic_first,
        [noncand_obj_binding, opttype, optinit],
    );
    g.production(untyped_generic_first, [candidate_array, optinit]);
    g.production(
        untyped_generic_first,
        [noncand_arr_binding, opttype, optinit],
    );
    for prefix in [vec![generic_parameters], vec![kasync, generic_parameters]] {
        let mut empty = prefix.clone();
        empty.extend([lp, rp, optreturn, arrow, arrow_body]);
        g.production(arrow_function, empty);

        let mut typed = prefix.clone();
        typed.extend([lp, typed_arrow_params, rp, optreturn, arrow, arrow_body]);
        g.production(arrow_function, typed);

        let mut typed_obj = prefix.clone();
        typed_obj.extend([
            lp,
            typed_object_arrow_parameter,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ]);
        g.production(arrow_function, typed_obj);

        let mut rest_only = prefix.clone();
        rest_only.extend([
            lp,
            untyped_rest_arrow_param,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ]);
        g.production(arrow_function, rest_only);

        let mut single = prefix.clone();
        single.extend([lp, untyped_generic_first, rp, optreturn, arrow, arrow_body]);
        g.production(arrow_function, single);

        let mut trailing = prefix.clone();
        trailing.extend([
            lp,
            untyped_generic_first,
            comma,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ]);
        g.production(arrow_function, trailing);

        let mut multi = prefix.clone();
        multi.extend([
            lp,
            untyped_generic_first,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ]);
        g.production(arrow_function, multi);
    }
    g.production(
        arrow_function,
        [
            lp,
            candidate_expr,
            comma,
            candidate_expr_list,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            lp,
            candidate_expr,
            comma,
            candidate_expr_list,
            comma,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            lp,
            candidate_expr,
            comma,
            candidate_expr_list,
            comma,
            noncand_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            lp,
            candidate_expr,
            comma,
            noncand_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [parenthesized_shared_sequence, optreturn, arrow, arrow_body],
    );
    g.production(
        arrow_function,
        [
            lp,
            shared_paren_prefix,
            comma,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            lp,
            shared_paren_prefix,
            comma,
            arrow_only_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            candidate_expr,
            comma,
            candidate_expr_list,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            candidate_expr,
            comma,
            candidate_expr_list,
            comma,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            candidate_expr,
            comma,
            candidate_expr_list,
            comma,
            noncand_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            candidate_expr,
            comma,
            noncand_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            lp,
            untyped_rest_arrow_param,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            untyped_rest_arrow_param,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [flow_cast_head, optreturn, arrow, arrow_body],
    );
    g.production(
        arrow_function,
        [kasync, flow_cast_head, optreturn, arrow, arrow_body],
    );
    g.production(
        arrow_function,
        [
            lp,
            typed_object_arrow_parameter,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            bare_assignment,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            identifier_name,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            identifier_name,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(arrow_function, [lp, rp, optreturn, arrow, arrow_body]);
    g.production(
        arrow_function,
        [kasync, lp, rp, optreturn, arrow, arrow_body],
    );
    g.production(statement_expr, [statement_assignment]);
    g.production(statement_assignment, [statement_logical_or]);
    g.production(statement_assignment, [statement_nullish]);
    g.production(statement_assignment, [statement_conditional]);
    g.production(
        statement_conditional,
        [statement_logical_or, question, expr, colon, assignment_expr],
    );
    g.production(
        statement_conditional,
        [statement_nullish, question, expr, colon, assignment_expr],
    );
    g.production(statement_nullish, [statement_equality, coalesce, equality]);
    g.production(statement_nullish, [statement_nullish, coalesce, equality]);
    g.production(statement_nullish, [statement_equality, coalesce, kasync]);
    g.production(statement_nullish, [statement_nullish, coalesce, kasync]);
    g.production(statement_nullish, [kasync, coalesce, equality]);
    g.production(statement_nullish, [kasync, coalesce, kasync]);
    g.production(
        statement_assignment,
        [statement_postfix, assign, assignment_expr],
    );
    g.production(
        statement_assignment,
        [statement_postfix, compound_assignment, assignment_expr],
    );
    g.production(statement_assignment, [kasync, assign, assignment_expr]);
    g.production(
        statement_assignment,
        [kasync, compound_assignment, assignment_expr],
    );
    g.production(statement_assignment, [arrow_function]);
    g.production(statement_logical_or, [statement_logical_and]);
    g.production(
        statement_logical_or,
        [statement_logical_or, or, logical_and],
    );
    g.production(statement_logical_or, [statement_logical_or, or, kasync]);
    g.production(statement_logical_or, [kasync, or, logical_and]);
    g.production(statement_logical_or, [kasync, or, kasync]);
    g.production(statement_logical_and, [statement_equality]);
    g.production(statement_logical_and, [statement_bitwise_or]);
    for op_bit in [type_union, type_intersection, caret] {
        g.production(
            statement_bitwise_or,
            [statement_relational, op_bit, relational],
        );
        g.production(
            statement_bitwise_or,
            [statement_bitwise_or, op_bit, relational],
        );
    }
    g.production(
        statement_logical_and,
        [statement_logical_and, and, equality],
    );
    g.production(
        statement_logical_and,
        [statement_logical_and, and, bitwise_or],
    );
    g.production(statement_logical_and, [statement_logical_and, and, kasync]);
    g.production(statement_logical_and, [kasync, and, equality]);
    g.production(statement_logical_and, [kasync, and, bitwise_or]);
    g.production(statement_logical_and, [kasync, and, kasync]);
    g.production(statement_equality, [statement_compare]);
    for t in [eq, neq, strict_eq, strict_neq] {
        g.production(statement_equality, [statement_equality, t, compare]);
    }
    g.production(statement_compare, [statement_relational]);
    if typescript {
        g.production(statement_compare, [statement_asserted_compare]);
    }
    g.production(statement_relational, [statement_additive]);
    for t in [lt, lte, kin, kinstanceof] {
        g.production(statement_relational, [statement_relational, t, additive]);
    }
    for t in [gt, gte] {
        g.production(
            statement_relational,
            [statement_relational, t, opt_asi, additive],
        );
    }
    if typescript {
        g.production(
            statement_asserted_compare,
            [statement_relational, as_token, opt_asi, assertion_target],
        );
        g.production(
            statement_asserted_compare,
            [
                statement_asserted_compare,
                as_token,
                opt_asi,
                assertion_target,
            ],
        );
        g.production(
            statement_satisfies_expression,
            [statement_relational, satisfies_token, ty],
        );
        g.production(
            statement_satisfies_expression,
            [statement_asserted_compare, satisfies_token, ty],
        );
        g.production(statement_asserted_compare, [statement_satisfies_expression]);
    } else {
        g.production(statement_asserted_compare, [statement_relational]);
        g.production(statement_satisfies_expression, [statement_asserted_compare]);
    }
    g.production(statement_additive, [statement_multiply]);
    g.production(statement_additive, [kasync, plus, multiply]);
    for t in [plus, minus, shl] {
        g.production(statement_additive, [statement_additive, t, multiply]);
    }
    for t in [shr, ushr] {
        g.production(
            statement_additive,
            [statement_additive, t, opt_asi, multiply],
        );
    }
    g.production(statement_multiply, [statement_unary]);
    for t in [star, percent, exp] {
        g.production(statement_multiply, [statement_multiply, t, unary]);
    }
    g.production(
        statement_multiply,
        [statement_multiply, slash, opt_asi, unary],
    );
    let p_stmt_unary_postfix = g.production_id(statement_unary, [statement_postfix]);
    for t in [
        not, tilde, plus, minus, inc, dec, kawait, ktypeof, kvoid, kdelete,
    ] {
        g.production(statement_unary, [t, unary]);
    }
    g.production(statement_unary, [not, kasync]);
    if typescript {
        g.production(statement_unary, [lt, ty, gt, unary]);
        g.production(statement_unary, [lt, kconst, gt, unary]);
    }
    g.production(statement_assignment, [kyield]);
    g.production(statement_assignment, [kyield, assignment_expr]);
    g.production(statement_assignment, [kyield, star, assignment_expr]);
    g.production(statement_postfix, [statement_primary]);
    g.production(statement_postfix, [statement_postfix, dot, property_name]);
    g.production(statement_postfix, [statement_postfix, qdot, property_name]);
    g.production(statement_postfix, [statement_postfix, qdot, args]);
    g.production(statement_postfix, [statement_postfix, qdot, ls, expr, rs]);
    g.production(statement_postfix, [statement_postfix, ls, expr, rs]);
    g.production(statement_postfix, [statement_call]);
    g.production(statement_call, [statement_postfix, args]);
    if typescript {
        g.production(
            statement_postfix,
            [statement_postfix, qdot, type_arguments, args],
        );
        g.production(statement_call, [statement_postfix, type_arguments, args]);
        g.production(statement_unary, [statement_postfix, type_arguments]);
        g.allow_conflict(p_stmt_unary_postfix, p_type_args, lt);
    }
    g.production(statement_postfix, [statement_postfix, inc]);
    g.production(statement_postfix, [statement_postfix, dec]);
    g.production(statement_postfix, [statement_non_null]);
    g.production(statement_non_null, [statement_postfix, not]);
    // These counterparts retain one postfix level but exclude a direct update ending.
    g.production(statement_taggable_postfix, [statement_primary]);
    g.production(
        statement_taggable_postfix,
        [statement_postfix, dot, property_name],
    );
    g.production(
        statement_taggable_postfix,
        [statement_postfix, qdot, property_name],
    );
    g.production(statement_taggable_postfix, [statement_postfix, qdot, args]);
    g.production(
        statement_taggable_postfix,
        [statement_postfix, qdot, ls, expr, rs],
    );
    g.production(
        statement_taggable_postfix,
        [statement_postfix, ls, expr, rs],
    );
    g.production(statement_taggable_postfix, [statement_call]);
    if typescript {
        g.production(
            statement_taggable_postfix,
            [statement_postfix, type_arguments],
        );
    }
    g.production(statement_taggable_postfix, [statement_non_null]);
    g.production(statement_taggable_postfix, [statement_tagged_template]);
    g.production(
        statement_tagged_template,
        [statement_taggable_postfix, template_string],
    );
    g.production(statement_postfix, [statement_tagged_template]);
    g.production(import_meta, [kimport, dot, kmeta]);
    g.production(statement_primary, [import_meta]);
    g.production(statement_primary, [identifier_name]);
    g.production(statement_primary, [private_identifier]);
    g.production(statement_primary, [number]);
    g.production(statement_primary, [string]);
    g.production(statement_primary, [template_string]);
    g.production(statement_primary, [regular_expression]);
    g.production(statement_primary, [dynamic_import]);
    g.production(statement_primary, [ktrue]);
    g.production(statement_primary, [kfalse]);
    g.production(statement_primary, [knull]);
    if !typescript {
        let p_stmt_primary_klet = g.production_id(statement_primary, [klet]);
        g.commit_shift(p_stmt_primary_klet, p_array_binding_ls, ls);
    }
    if let Some(p_optret) = p_optreturn_colon {
        let p_stmt_flow_cast = g.production_id(statement_primary, [flow_cast_head]);
        g.allow_conflict(p_stmt_flow_cast, p_optret, colon);
    }
    let p_stmt_par_name = g.production_id(statement_primary, [parenthesized_name]);
    let p_stmt_par_def = g.production_id(statement_primary, [parenthesized_default]);
    let p_stmt_par_obj = g.production_id(statement_primary, [parenthesized_object_candidate]);
    let p_stmt_par_shared = g.production_id(statement_primary, [parenthesized_shared_sequence]);
    if let Some(p_optret) = p_optreturn_colon {
        g.allow_conflict(p_stmt_par_name, p_optret, colon);
        g.allow_conflict(p_stmt_par_def, p_optret, colon);
        g.allow_conflict(p_stmt_par_obj, p_optret, colon);
        g.allow_conflict(p_stmt_par_shared, p_optret, colon);
    }
    g.production(statement_primary, [lp, nonbare_assignment, rp]);
    g.production(statement_primary, [parenthesized_sequence]);
    g.production(statement_primary, [candidate_array]);
    g.production(statement_primary, [noncandidate_array]);
    let p_stmt_new_q_args = g.production_id(statement_primary, [knew, qualified_name, args]);
    let p_stmt_new_q_bare = g.production_id(statement_unary, [knew, qualified_name]);
    let p_stmt_new_qt_args = g.production_id(
        statement_primary,
        [knew, qualified_name, type_arguments, args],
    );
    let p_stmt_new_qt_bare =
        g.production_id(statement_unary, [knew, qualified_name, type_arguments]);
    let p_stmt_new_idx_args =
        g.production_id(statement_primary, [knew, indexed_constructor_target, args]);
    let p_stmt_new_idx_bare = g.production_id(statement_unary, [knew, indexed_constructor_target]);
    let p_stmt_new_par_args =
        g.production_id(statement_primary, [knew, lp, nonbare_assignment, rp, args]);
    let p_stmt_new_par_bare = g.production_id(statement_unary, [knew, lp, nonbare_assignment, rp]);
    let p_stmt_new_name_args = g.production_id(statement_primary, [knew, parenthesized_name, args]);
    let p_stmt_new_name_bare = g.production_id(statement_unary, [knew, parenthesized_name]);
    let _ = (
        p_stmt_new_q_args,
        p_stmt_new_qt_args,
        p_stmt_new_idx_args,
        p_stmt_new_par_args,
        p_stmt_new_name_args,
    );
    let p_stmt_new_new_bare = g.production_id(statement_unary, [knew, knew, qualified_name]);
    g.production(statement_primary, [knew, knew, qualified_name, args]);
    g.production(statement_primary, [knew, qualified_name, template_string]);
    g.production(statement_primary, [knew, dot, identifier]);
    g.production(statement_primary, [kreadonly]);
    g.production(statement_primary, [kis]);
    g.production(statement_primary, [kasync, dot, property_name]);
    g.production(statement_primary, [kasync, qdot, property_name]);
    g.production(statement_primary, [knew, class_expression, args]);
    let p_stmt_new_class_bare = g.production_id(statement_unary, [knew, class_expression]);
    g.production(statement_primary, [knew, function_expression, args]);
    let p_stmt_new_fn_bare = g.production_id(statement_unary, [knew, function_expression]);
    g.commit_shift(p_stmt_new_q_bare, p_type_args, lt);
    g.production(logical_or, [logical_and]);
    g.production(logical_or, [logical_or, or, logical_and]);
    g.production(logical_or, [logical_or, or, kasync]);
    g.production(logical_or, [kasync, or, logical_and]);
    g.production(logical_or, [kasync, or, kasync]);
    g.production(logical_and, [equality]);
    g.production(logical_and, [bitwise_or]);
    for op_bit in [type_union, type_intersection, caret] {
        g.production(bitwise_or, [relational, op_bit, relational]);
        g.production(bitwise_or, [bitwise_or, op_bit, relational]);
    }
    g.production(logical_and, [logical_and, and, equality]);
    g.production(logical_and, [logical_and, and, bitwise_or]);
    g.production(logical_and, [logical_and, and, kasync]);
    g.production(logical_and, [kasync, and, equality]);
    g.production(logical_and, [kasync, and, bitwise_or]);
    g.production(logical_and, [kasync, and, kasync]);
    g.production(equality, [compare]);
    for t in [eq, neq, strict_eq, strict_neq] {
        g.production(equality, [equality, t, compare]);
    }
    g.production(compare, [relational]);
    g.production(compare, [asserted_compare]);
    for t in [lt, lte, kin, kinstanceof] {
        g.production(relational, [relational, t, additive]);
    }
    for t in [gt, gte] {
        g.production(relational, [relational, t, opt_asi, additive]);
    }
    let p_relational_additive = g.production_id(relational, [additive]);
    g.allow_conflict(p_relational_additive, p_for_var_in_matched, kin);
    g.allow_conflict(p_relational_additive, p_for_var_in_unmatched, kin);
    g.production(
        asserted_compare,
        [relational, as_token, opt_asi, assertion_target],
    );
    g.production(
        asserted_compare,
        [asserted_compare, as_token, opt_asi, assertion_target],
    );
    g.production(satisfies_expression, [relational, satisfies_token, ty]);
    g.production(
        satisfies_expression,
        [asserted_compare, satisfies_token, ty],
    );
    g.production(asserted_compare, [satisfies_expression]);
    g.production(additive, [multiply]);
    for t in [plus, minus, shl] {
        g.production(additive, [additive, t, multiply]);
    }
    for t in [shr, ushr] {
        g.production(additive, [additive, t, opt_asi, multiply]);
    }
    g.production(multiply, [unary]);
    for t in [star, percent, exp] {
        g.production(multiply, [multiply, t, unary]);
    }
    g.production(multiply, [multiply, slash, opt_asi, unary]);
    let p_unary_postfix = g.production_id(unary, [postfix]);
    g.allow_conflict(p_unary_postfix, p_for_in_matched, kin);
    g.allow_conflict(p_unary_postfix, p_for_in_unmatched, kin);
    g.allow_conflict(p_unary_postfix, p_open_for_in, kin);
    for t in [
        not, tilde, plus, minus, inc, dec, kawait, ktypeof, kvoid, kdelete,
    ] {
        g.production(unary, [t, unary]);
    }
    g.production(unary, [not, kasync]);
    if typescript {
        g.production(unary, [lt, ty, gt, unary]);
        g.production(unary, [lt, kconst, gt, unary]);
    }
    g.production(assignment_expr, [kyield]);
    g.production(assignment_expr, [kyield, assignment_expr]);
    g.production(assignment_expr, [kyield, star, assignment_expr]);
    g.production(assignment_expr, [kasync]);
    g.production(assignment_expr, [kasync, question, expr, colon, expr]);
    g.production(postfix, [primary]);
    g.production(postfix, [postfix, dot, property_name]);
    g.production(postfix, [postfix, qdot, property_name]);
    g.production(postfix, [postfix, qdot, args]);
    g.production(postfix, [postfix, qdot, ls, expr, rs]);
    g.production(postfix, [postfix, ls, expr, rs]);
    g.production(postfix, [call]);
    g.production(postfix, [postfix, inc]);
    g.production(postfix, [postfix, dec]);
    g.production(postfix, [non_null]);
    g.production(non_null, [postfix, not]);
    g.production(call, [postfix, args]);
    if typescript {
        g.production(postfix, [postfix, qdot, type_arguments, args]);
        g.production(call, [postfix, type_arguments, args]);
        g.production(unary, [postfix, type_arguments]);
        g.allow_conflict(p_unary_postfix, p_type_args, lt);
    }
    g.production(taggable_postfix, [primary]);
    g.production(taggable_postfix, [postfix, dot, property_name]);
    g.production(taggable_postfix, [postfix, qdot, property_name]);
    g.production(taggable_postfix, [postfix, qdot, args]);
    g.production(taggable_postfix, [postfix, qdot, ls, expr, rs]);
    g.production(taggable_postfix, [postfix, ls, expr, rs]);
    g.production(taggable_postfix, [call]);
    if typescript {
        g.production(taggable_postfix, [postfix, type_arguments]);
    }
    g.production(taggable_postfix, [non_null]);
    g.production(taggable_postfix, [tagged_template]);
    g.production(tagged_template, [taggable_postfix, template_string]);
    g.production(postfix, [tagged_template]);
    let args_inner = g.nonterminal("arguments_inner", false);
    g.production(args_inner, []);
    g.production(args_inner, [arglist]);
    g.production(args_inner, [trailing_arglist]);
    let p_args = g.production_id(args, [lp, args_inner, rp]);
    g.production(arglist, [argument]);
    g.production(arglist, [arglist, comma, argument]);
    g.production(trailing_arglist, [arglist, comma]);
    g.production(argument, [expr]);
    g.production(argument, [spread_element]);
    g.production(spread_element, [dot, dot, dot, assignment_expr]);
    let p_primary_ident = g.production_id(primary, [identifier_name]);
    g.production(primary, [private_identifier]);
    g.production(primary, [number]);
    g.production(primary, [string]);
    g.production(primary, [template_string]);
    g.production(primary, [regular_expression]);
    g.production(regular_expression, [regex_start, regex_body, regex_end]);
    g.production(
        regular_expression,
        [general_regex_start, regex_body, regex_end],
    );
    g.production(regular_expression, [regex_lit]);
    g.production(regex_body, []);
    g.production(regex_body, [regex_body, regex_item]);
    for node in [regex_character, regex_escape, regex_class] {
        g.production(regex_item, [node]);
    }
    g.production(regex_character, [regex_text]);
    g.production(regex_character, [regex_initial_text]);
    g.production(regex_escape, [regex_escape_token]);
    g.production(
        regex_class,
        [regex_class_start, regex_class_body, regex_class_end],
    );
    g.production(regex_class_body, []);
    g.production(regex_class_body, [regex_class_body, regex_class_item]);
    g.production(regex_class_item, [regex_class_character]);
    g.production(regex_class_item, [regex_class_escape]);
    g.production(regex_class_character, [regex_class_text]);
    g.production(regex_class_escape, [regex_class_escape_token]);
    let p_template_string = g.production_id(
        template_string,
        [template_quote, template_parts, template_quote],
    );
    g.production(template_parts, []);
    for token in [
        template_text,
        template_dollar,
        template_escape,
        template_substitution,
    ] {
        g.production(template_parts, [template_parts, token]);
    }
    g.production(
        template_substitution,
        [template_open, expr_seq, opt_asi, rb],
    );
    g.production(primary, [import_meta]);
    g.production(primary, [dynamic_import]);
    g.production(
        dynamic_import,
        [kimport, lp, assignment_expr, import_options, rp],
    );
    g.production(import_options, []);
    g.production(import_options, [comma]);
    g.production(import_options, [comma, assignment_expr]);
    g.production(import_options, [comma, assignment_expr, comma]);
    g.production(primary, [function_expression]);
    g.production(primary, [class_expression]);
    g.production(primary, [kreadonly]);
    g.production(primary, [kis]);
    g.production(primary, [kasync, dot, property_name]);
    g.production(primary, [kasync, qdot, property_name]);
    g.production(primary, [ktrue]);
    g.production(primary, [kfalse]);
    g.production(primary, [knull]);
    if let Some(p_optret) = p_optreturn_colon {
        let p_prim_flow_cast = g.production_id(primary, [flow_cast_head]);
        g.allow_conflict(p_prim_flow_cast, p_optret, colon);
    }
    let p_prim_par_name = g.production_id(primary, [parenthesized_name]);
    let p_prim_par_def = g.production_id(primary, [parenthesized_default]);
    let p_prim_par_obj = g.production_id(primary, [parenthesized_object_candidate]);
    let p_prim_par_shared = g.production_id(primary, [parenthesized_shared_sequence]);
    if let Some(p_optret) = p_optreturn_colon {
        g.allow_conflict(p_prim_par_name, p_optret, colon);
        g.allow_conflict(p_prim_par_def, p_optret, colon);
        g.allow_conflict(p_prim_par_obj, p_optret, colon);
        g.allow_conflict(p_prim_par_shared, p_optret, colon);
    }
    g.production(primary, [lp, nonbare_assignment, rp]);
    g.production(primary, [parenthesized_sequence]);
    let p_prim_cand_arr = g.production_id(primary, [candidate_array]);
    g.production(primary, [noncandidate_array]);
    g.production(primary, [object_literal]);
    let p_obj_lit_cand = g.production_id(object_literal, [candidate_object]);
    g.production(object_literal, [noncandidate_object]);
    g.production(object_list_line_trivia, []);
    g.production(object_list_line_trivia, [asi_nl, object_list_line_trivia]);
    g.production(
        candidate_object,
        [lb, object_list_line_trivia, candidate_object_properties, rb],
    );
    g.production(
        noncandidate_object,
        [
            lb,
            object_list_line_trivia,
            noncandidate_object_properties,
            rb,
        ],
    );
    let p_nc_obj_empty = g.production_id(noncandidate_object, [empty_object]);
    g.production(empty_object, [lb, object_list_line_trivia, rb]);
    g.production(shorthand_property, [identifier_name]);
    if typescript {
        g.production(shorthand_property, [as_token]);
    }
    g.production(
        candidate_object_properties,
        [shorthand_property, candidate_object_property_tail],
    );
    g.production(candidate_object_property_tail, [object_list_line_trivia]);
    g.production(
        candidate_object_property_tail,
        [object_list_line_trivia, comma, object_list_line_trivia],
    );
    g.production(
        candidate_object_property_tail,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            candidate_object_properties,
        ],
    );
    g.production(
        noncandidate_object_properties,
        [nonshorthand_property, object_property_tail],
    );
    g.production(
        noncandidate_object_properties,
        [
            shorthand_property,
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            noncandidate_object_properties,
        ],
    );
    g.production(object_property_tail, [object_list_line_trivia]);
    g.production(
        object_property_tail,
        [object_list_line_trivia, comma, object_list_line_trivia],
    );
    g.production(
        object_property_tail,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            object_property,
            object_property_tail,
        ],
    );
    g.production(object_property, [shorthand_property]);
    g.production(object_property, [nonshorthand_property]);
    g.production(nonshorthand_property, [identifier_name, colon, expr]);
    g.production(nonshorthand_property, [kstatic, colon, expr]);
    for name in [
        ktry,
        kcatch,
        kfinally,
        kasync,
        kawait,
        kpublic,
        kprivate,
        kprotected,
        kreadonly,
        kabstract,
        void_type_identifier_name,
        property_keyword_identifier_name,
        class_keyword_identifier,
    ] {
        g.production(nonshorthand_property, [name, colon, expr]);
    }
    if typescript {
        g.production(nonshorthand_property, [kdeclare, colon, expr]);
    }
    g.production(nonshorthand_property, [string, colon, expr]);
    g.production(nonshorthand_property, [number, colon, expr]);
    g.production(nonshorthand_property, [spread_property]);
    g.production(nonshorthand_property, [computed_property, colon, expr]);
    g.production(computed_property, [ls, expr, rs]);
    g.production(nonshorthand_property, [object_method]);
    g.production(nonshorthand_property, [get_accessor]);
    g.production(nonshorthand_property, [set_accessor]);
    for prefix in [vec![], vec![star], vec![kasync], vec![kasync, star]] {
        for name in [property_name, string, computed_property] {
            for generic in [false, true] {
                if generic && !typescript {
                    continue;
                }
                let mut rhs = prefix.clone();
                rhs.push(name);
                if generic {
                    rhs.push(generic_parameters);
                }
                rhs.extend_from_slice(&[lp, runtime_params, rp, optreturn, block]);
                g.production(object_method, rhs);
            }
        }
    }
    g.production(spread_property, [dot, dot, dot, expr]);
    let p_new_q_args = g.production_id(primary, [knew, qualified_name, args]);
    let p_new_q_bare = g.production_id(unary, [knew, qualified_name]);
    let p_new_qt_args = g.production_id(primary, [knew, qualified_name, type_arguments, args]);
    let p_new_qt_bare = g.production_id(unary, [knew, qualified_name, type_arguments]);
    let p_new_idx_args = g.production_id(primary, [knew, indexed_constructor_target, args]);
    let p_new_idx_bare = g.production_id(unary, [knew, indexed_constructor_target]);
    let p_new_par_args = g.production_id(primary, [knew, lp, nonbare_assignment, rp, args]);
    let p_new_par_bare = g.production_id(unary, [knew, lp, nonbare_assignment, rp]);
    let p_new_name_args = g.production_id(primary, [knew, parenthesized_name, args]);
    let p_new_name_bare = g.production_id(unary, [knew, parenthesized_name]);
    let _ = (
        p_new_q_args,
        p_new_qt_args,
        p_new_idx_args,
        p_new_par_args,
        p_new_name_args,
    );
    let p_new_new_bare = g.production_id(unary, [knew, knew, qualified_name]);
    g.production(primary, [knew, knew, qualified_name, args]);
    g.production(primary, [knew, qualified_name, template_string]);
    g.production(primary, [knew, dot, identifier]);
    g.production(primary, [knew, class_expression, args]);
    let p_new_class_bare = g.production_id(unary, [knew, class_expression]);
    g.production(primary, [knew, function_expression, args]);
    let p_new_fn_bare = g.production_id(unary, [knew, function_expression]);
    for bare in [
        p_stmt_new_q_bare,
        p_stmt_new_new_bare,
        p_new_q_bare,
        p_new_new_bare,
    ] {
        g.commit_shift(bare, p_qual_dot, dot);
        g.commit_shift(bare, p_idx_ls_1, ls);
    }
    g.commit_shift(p_stmt_new_q_bare, p_template_string, template_quote);
    g.commit_shift(p_new_q_bare, p_template_string, template_quote);
    for bare in [p_stmt_new_idx_bare, p_new_idx_bare] {
        g.commit_shift(bare, p_idx_ls_2, ls);
        g.commit_shift(bare, p_idx_dot, dot);
    }
    for bare in [p_stmt_new_par_bare, p_new_par_bare] {
        g.commit_shift(bare, p_idx_par_dot, dot);
        g.commit_shift(bare, p_idx_par_ls, ls);
    }
    for bare in [p_stmt_new_name_bare, p_new_name_bare] {
        g.commit_shift(bare, p_idx_name_dot, dot);
        g.commit_shift(bare, p_idx_name_ls, ls);
    }
    for bare in [
        p_stmt_new_q_bare,
        p_stmt_new_qt_bare,
        p_stmt_new_idx_bare,
        p_stmt_new_par_bare,
        p_stmt_new_name_bare,
        p_stmt_new_new_bare,
        p_stmt_new_class_bare,
        p_stmt_new_fn_bare,
        p_new_q_bare,
        p_new_qt_bare,
        p_new_idx_bare,
        p_new_par_bare,
        p_new_name_bare,
        p_new_new_bare,
        p_new_class_bare,
        p_new_fn_bare,
    ] {
        g.commit_shift(bare, p_args, lp);
    }
    g.commit_shift(p_new_q_bare, p_type_args, lt);
    // Identifier-only arrays stay candidates until ')' selects a grouped value or an arrow.
    g.production(candidate_array, [ls, candidate_array_elements, rs]);
    g.production(noncandidate_array, [ls, noncandidate_array_elements, rs]);
    g.production(candidate_array_elements, []);
    g.production(candidate_array_elements, [comma, candidate_array_elements]);
    g.production(
        candidate_array_elements,
        [array_identifier_expr, candidate_array_tail],
    );
    g.production(candidate_array_tail, []);
    g.production(candidate_array_tail, [comma, candidate_array_elements]);
    g.production(
        noncandidate_array_elements,
        [array_value_expr, array_element_tail],
    );
    g.production(
        noncandidate_array_elements,
        [spread_element, array_element_tail],
    );
    g.production(
        noncandidate_array_elements,
        [comma, noncandidate_array_elements],
    );
    g.production(
        noncandidate_array_elements,
        [array_identifier_expr, comma, noncandidate_array_elements],
    );
    g.production(array_element_tail, []);
    g.production(array_element_tail, [comma, elements]);
    g.production(elements, []);
    g.production(elements, [comma, elements]);
    g.production(elements, [array_identifier_expr, array_element_tail]);
    g.production(elements, [array_value_expr, array_element_tail]);
    g.production(elements, [spread_element, array_element_tail]);
    // Keep every expression level on both sides of the identifier/value partition.
    let mut p_array_ident_prim = None;
    for (lhs, child) in [
        (array_identifier_expr, array_identifier_assignment),
        (array_identifier_assignment, array_identifier_or),
        (array_identifier_or, array_identifier_and),
        (array_identifier_and, array_identifier_equality),
        (array_identifier_equality, array_identifier_compare),
        (array_identifier_compare, array_identifier_relational),
        (array_identifier_relational, array_identifier_additive),
        (array_identifier_additive, array_identifier_multiply),
        (array_identifier_multiply, array_identifier_unary),
        (array_identifier_unary, array_identifier_postfix),
        (array_identifier_postfix, array_identifier_primary),
        (array_identifier_primary, identifier_name),
    ] {
        let pid = g.production_id(lhs, [child]);
        if lhs == array_identifier_primary {
            p_array_ident_prim = Some(pid);
        }
    }
    g.production(array_value_expr, [array_value_assignment]);
    g.production(array_value_assignment, [array_value_or]);
    g.production(array_value_assignment, [nullish]);
    g.production(array_value_assignment, [array_value_conditional]);
    g.production(array_value_assignment, [postfix, assign, assignment_expr]);
    g.production(
        array_value_assignment,
        [postfix, compound_assignment, assignment_expr],
    );
    g.production(array_value_assignment, [arrow_function]);
    g.production(array_value_assignment, [kyield]);
    g.production(array_value_assignment, [kyield, assignment_expr]);
    g.production(array_value_assignment, [kyield, star, assignment_expr]);
    for head in [logical_or, nullish] {
        g.production(
            array_value_conditional,
            [head, question, expr, colon, assignment_expr],
        );
    }
    for (lhs, child, full, rhs, operators) in [
        (
            array_value_or,
            array_value_and,
            logical_or,
            logical_and,
            &[or][..],
        ),
        (
            array_value_and,
            array_value_equality,
            logical_and,
            equality,
            &[and][..],
        ),
        (
            array_value_equality,
            array_value_compare,
            equality,
            compare,
            &[eq, neq, strict_eq, strict_neq][..],
        ),
        (
            array_value_additive,
            array_value_multiply,
            additive,
            multiply,
            &[plus, minus, shl, shr, ushr][..],
        ),
        (
            array_value_multiply,
            array_value_unary,
            multiply,
            unary,
            &[star, slash, percent, exp][..],
        ),
    ] {
        g.production(lhs, [child]);
        for &operator in operators {
            if operator == shr || operator == ushr || operator == slash {
                g.production(lhs, [full, operator, opt_asi, rhs]);
            } else {
                g.production(lhs, [full, operator, rhs]);
            }
        }
    }
    g.production(array_value_compare, [array_value_relational]);
    g.production(array_value_and, [bitwise_or]);
    g.production(array_value_and, [logical_and, and, bitwise_or]);
    g.production(array_value_compare, [asserted_compare]);
    g.production(array_value_relational, [array_value_additive]);
    for operator in [lt, lte, kin, kinstanceof] {
        g.production(array_value_relational, [relational, operator, additive]);
    }
    for operator in [gt, gte] {
        g.production(
            array_value_relational,
            [relational, operator, opt_asi, additive],
        );
    }
    g.production(array_value_unary, [array_value_postfix]);
    for token in [
        not, tilde, plus, minus, inc, dec, kawait, ktypeof, kvoid, kdelete,
    ] {
        g.production(array_value_unary, [token, unary]);
    }
    g.production(array_value_unary, [not, kasync]);
    if typescript {
        g.production(array_value_unary, [lt, ty, gt, unary]);
        g.production(array_value_unary, [lt, kconst, gt, unary]);
    }
    g.production(array_value_postfix, [array_value_primary]);
    g.production(array_value_postfix, [postfix, dot, property_name]);
    g.production(array_value_postfix, [postfix, qdot, property_name]);
    g.production(array_value_postfix, [postfix, qdot, args]);
    g.production(array_value_postfix, [postfix, qdot, ls, expr, rs]);
    g.production(array_value_postfix, [postfix, ls, expr, rs]);
    g.production(array_value_postfix, [call]);
    if typescript {
        g.production(array_value_postfix, [postfix, qdot, type_arguments, args]);
        g.production(array_value_unary, [postfix, type_arguments]);
    }
    g.production(array_value_postfix, [postfix, inc]);
    g.production(array_value_postfix, [postfix, dec]);
    g.production(array_value_postfix, [non_null]);
    g.production(array_value_postfix, [tagged_template]);
    for node in [
        number,
        string,
        template_string,
        regular_expression,
        import_meta,
        dynamic_import,
        function_expression,
        class_expression,
        ktrue,
        kfalse,
        knull,
        noncandidate_array,
        object_literal,
        private_identifier,
    ] {
        g.production(array_value_primary, [node]);
    }
    let p_av_cand_arr = g.production_id(array_value_primary, [candidate_array]);
    let p_av_par_name = g.production_id(array_value_primary, [parenthesized_name]);
    let p_av_par_def = g.production_id(array_value_primary, [parenthesized_default]);
    let p_av_par_obj = g.production_id(array_value_primary, [parenthesized_object_candidate]);
    let p_av_par_shared = g.production_id(array_value_primary, [parenthesized_shared_sequence]);
    if let Some(p_optret) = p_optreturn_colon {
        g.allow_conflict(p_av_par_name, p_optret, colon);
        g.allow_conflict(p_av_par_def, p_optret, colon);
        g.allow_conflict(p_av_par_obj, p_optret, colon);
        g.allow_conflict(p_av_par_shared, p_optret, colon);
    }
    g.production(array_value_primary, [lp, nonbare_assignment, rp]);
    g.production(array_value_primary, [parenthesized_sequence]);
    let p_av_new_q_args = g.production_id(array_value_primary, [knew, qualified_name, args]);
    let p_av_new_q_bare = g.production_id(array_value_unary, [knew, qualified_name]);
    let p_av_new_qt_args = g.production_id(
        array_value_primary,
        [knew, qualified_name, type_arguments, args],
    );
    let p_av_new_qt_bare =
        g.production_id(array_value_unary, [knew, qualified_name, type_arguments]);
    let p_av_new_idx_args = g.production_id(
        array_value_primary,
        [knew, indexed_constructor_target, args],
    );
    let p_av_new_idx_bare = g.production_id(array_value_unary, [knew, indexed_constructor_target]);
    let p_av_new_par_args = g.production_id(
        array_value_primary,
        [knew, lp, nonbare_assignment, rp, args],
    );
    let p_av_new_par_bare = g.production_id(array_value_unary, [knew, lp, nonbare_assignment, rp]);
    let p_av_new_name_args = g.production_id(array_value_primary, [knew, parenthesized_name, args]);
    let p_av_new_name_bare = g.production_id(array_value_unary, [knew, parenthesized_name]);
    g.production(array_value_primary, [knew, qualified_name, template_string]);
    g.production(array_value_primary, [kasync, dot, property_name]);
    g.production(array_value_primary, [kasync, qdot, property_name]);
    let _ = (
        p_av_new_q_args,
        p_av_new_qt_args,
        p_av_new_idx_args,
        p_av_new_par_args,
        p_av_new_name_args,
    );
    g.commit_shift(p_av_new_q_bare, p_qual_dot, dot);
    g.commit_shift(p_av_new_q_bare, p_idx_ls_1, ls);
    g.commit_shift(p_av_new_q_bare, p_template_string, template_quote);
    g.commit_shift(p_av_new_idx_bare, p_idx_ls_2, ls);
    g.commit_shift(p_av_new_idx_bare, p_idx_dot, dot);
    g.commit_shift(p_av_new_par_bare, p_idx_par_dot, dot);
    g.commit_shift(p_av_new_par_bare, p_idx_par_ls, ls);
    g.commit_shift(p_av_new_name_bare, p_idx_name_dot, dot);
    g.commit_shift(p_av_new_name_bare, p_idx_name_ls, ls);
    for bare in [
        p_av_new_q_bare,
        p_av_new_qt_bare,
        p_av_new_idx_bare,
        p_av_new_par_bare,
        p_av_new_name_bare,
    ] {
        g.commit_shift(bare, p_args, lp);
    }
    g.commit_shift(p_av_new_q_bare, p_type_args, lt);
    // Keep a bare name shared until ')' or '?:' selects its parenthesized form.
    g.production(bare_name, [identifier_name]);
    g.production(parenthesized_name, [lp, bare_name, rp]);
    g.production(bare_assignment, [bare_name, assign, assignment_expr]);
    g.production(parenthesized_default, [lp, bare_assignment, rp]);
    g.production(shared_paren_item, [bare_name]);
    g.production(shared_paren_item, [bare_assignment]);
    g.production(shared_paren_item, [kasync]);
    g.production(shared_paren_prefix, [shared_paren_item]);
    g.production(
        shared_paren_prefix,
        [shared_paren_prefix, comma, shared_paren_item],
    );
    g.production(
        shared_paren_list,
        [shared_paren_prefix, comma, shared_paren_item],
    );
    g.production(parenthesized_shared_sequence, [lp, shared_paren_list, rp]);
    g.production(
        sequence_expression,
        [nonbare_assignment, comma, assignment_expr],
    );
    g.production(
        sequence_expression,
        [shared_paren_prefix, comma, nonbare_assignment],
    );
    g.production(
        sequence_expression,
        [sequence_expression, comma, assignment_expr],
    );
    g.production(parenthesized_sequence, [lp, sequence_expression, rp]);
    // Keep shorthand objects and identifier/holes arrays on the same closed candidate chain.
    g.production(candidate_expr, [candidate_assignment]);
    g.production(candidate_assignment, [candidate_or]);
    g.production(candidate_or, [candidate_and]);
    g.production(candidate_and, [candidate_equality]);
    g.production(candidate_equality, [candidate_compare]);
    g.production(candidate_compare, [candidate_relational]);
    g.production(candidate_relational, [candidate_additive]);
    g.production(candidate_additive, [candidate_multiply]);
    g.production(candidate_multiply, [candidate_unary]);
    g.production(candidate_unary, [candidate_postfix]);
    g.production(candidate_postfix, [candidate_primary]);
    g.production(candidate_primary, [candidate_object]);
    g.production(candidate_primary, [candidate_array]);
    g.production(candidate_expr_list, [candidate_expr]);
    g.production(
        candidate_expr_list,
        [candidate_expr_list, comma, candidate_expr],
    );
    g.production(parenthesized_object_candidate, [lp, candidate_expr, rp]);
    g.production(nonbare_assignment, [nonbare_or]);
    g.production(nonbare_assignment, [nullish]);
    g.production(nonbare_assignment, [nonbare_conditional]);
    g.production(
        nonbare_assignment,
        [nonbare_postfix, assign, assignment_expr],
    );
    let p_nb_assign_cand_def = g.production_id(
        nonbare_assignment,
        [candidate_postfix, assign, assignment_expr],
    );
    g.allow_conflict(p_nb_assign_cand_def, p_arrow_cand_def, rp);
    g.allow_conflict(p_nb_assign_cand_def, p_aop_cand_def, rp);
    g.allow_conflict(p_nb_assign_cand_def, p_aop_cand_def, comma);
    g.production(
        nonbare_assignment,
        [postfix, compound_assignment, assignment_expr],
    );
    g.production(nonbare_assignment, [arrow_function]);
    g.production(nonbare_assignment, [kyield]);
    g.production(nonbare_assignment, [kyield, assignment_expr]);
    g.production(nonbare_assignment, [kyield, star, assignment_expr]);
    for head in [bare_name, nonbare_or, nullish, candidate_or] {
        g.production(
            nonbare_conditional,
            [head, question, expr, colon, assignment_expr],
        );
    }
    for (lhs, child, full, rhs, operators) in [
        (nonbare_or, nonbare_and, logical_or, logical_and, &[or][..]),
        (
            nonbare_and,
            nonbare_equality,
            logical_and,
            equality,
            &[and][..],
        ),
        (
            nonbare_equality,
            nonbare_compare,
            equality,
            compare,
            &[eq, neq, strict_eq, strict_neq][..],
        ),
        (
            nonbare_additive,
            nonbare_multiply,
            additive,
            multiply,
            &[plus, minus, shl, shr, ushr][..],
        ),
        (
            nonbare_multiply,
            nonbare_unary,
            multiply,
            unary,
            &[star, slash, percent, exp][..],
        ),
    ] {
        g.production(lhs, [child]);
        for &operator in operators {
            if operator == shr || operator == ushr || operator == slash {
                g.production(lhs, [full, operator, opt_asi, rhs]);
            } else {
                g.production(lhs, [full, operator, rhs]);
            }
        }
    }
    g.production(nonbare_relational, [nonbare_additive]);
    for operator in [lt, lte, kin, kinstanceof] {
        g.production(nonbare_relational, [relational, operator, additive]);
    }
    for operator in [gt, gte] {
        g.production(
            nonbare_relational,
            [relational, operator, opt_asi, additive],
        );
    }
    g.production(nonbare_compare, [nonbare_relational]);
    g.production(nonbare_and, [bitwise_or]);
    g.production(nonbare_and, [logical_and, and, bitwise_or]);
    g.production(nonbare_compare, [asserted_compare]);
    g.production(nonbare_unary, [nonbare_postfix]);
    for token in [
        not, tilde, plus, minus, inc, dec, kawait, ktypeof, kvoid, kdelete,
    ] {
        g.production(nonbare_unary, [token, unary]);
    }
    g.production(nonbare_unary, [not, kasync]);
    if typescript {
        g.production(nonbare_unary, [lt, ty, gt, unary]);
        g.production(nonbare_unary, [lt, kconst, gt, unary]);
    }
    g.production(nonbare_postfix, [nonbare_primary]);
    g.production(nonbare_postfix, [postfix, dot, property_name]);
    g.production(nonbare_postfix, [postfix, qdot, property_name]);
    g.production(nonbare_postfix, [postfix, qdot, args]);
    g.production(nonbare_postfix, [postfix, qdot, ls, expr, rs]);
    g.production(nonbare_postfix, [postfix, ls, expr, rs]);
    g.production(nonbare_postfix, [call]);
    if typescript {
        g.production(nonbare_postfix, [postfix, qdot, type_arguments, args]);
        g.production(nonbare_unary, [postfix, type_arguments]);
    }
    g.production(nonbare_postfix, [postfix, inc]);
    g.production(nonbare_postfix, [postfix, dec]);
    g.production(nonbare_postfix, [non_null]);
    g.production(nonbare_postfix, [tagged_template]);
    for token in [
        number,
        string,
        template_string,
        regular_expression,
        ktrue,
        kfalse,
        knull,
        private_identifier,
    ] {
        g.production(nonbare_primary, [token]);
    }
    for node in [import_meta, dynamic_import, function_expression] {
        g.production(nonbare_primary, [node]);
    }
    let p_nb_par_name = g.production_id(nonbare_primary, [parenthesized_name]);
    let p_nb_par_def = g.production_id(nonbare_primary, [parenthesized_default]);
    let p_nb_par_obj = g.production_id(nonbare_primary, [parenthesized_object_candidate]);
    let p_nb_par_shared = g.production_id(nonbare_primary, [parenthesized_shared_sequence]);
    g.production(nonbare_primary, [noncandidate_object]);
    g.production(nonbare_primary, [noncandidate_array]);
    g.allow_conflict(p_nc_obj_empty, p_arrow_empty_obj, rp);
    g.allow_conflict(p_nc_obj_empty, p_arrow_empty_obj_comma, comma);
    if let Some(p_optret) = p_optreturn_colon {
        g.allow_conflict(p_nb_par_name, p_optret, colon);
        g.allow_conflict(p_nb_par_def, p_optret, colon);
        g.allow_conflict(p_nb_par_obj, p_optret, colon);
        g.allow_conflict(p_nb_par_shared, p_optret, colon);
    }
    g.production(nonbare_primary, [lp, nonbare_assignment, rp]);
    g.production(nonbare_primary, [parenthesized_sequence]);
    g.production(nonbare_primary, [class_expression]);
    g.production(nonbare_primary, [kreadonly]);
    g.production(nonbare_primary, [kis]);
    g.production(nonbare_primary, [kasync, dot, property_name]);
    g.production(nonbare_primary, [kasync, qdot, property_name]);
    g.production(nonbare_primary, [knew, dot, identifier]);
    g.production(nonbare_primary, [knew, class_expression, args]);
    let p_nb_new_class_bare = g.production_id(nonbare_unary, [knew, class_expression]);
    g.production(nonbare_primary, [knew, function_expression, args]);
    let p_nb_new_fn_bare = g.production_id(nonbare_unary, [knew, function_expression]);
    let p_nb_new_q_args = g.production_id(nonbare_primary, [knew, qualified_name, args]);
    let p_nb_new_q_bare = g.production_id(nonbare_unary, [knew, qualified_name]);
    let p_nb_new_qt_args = g.production_id(
        nonbare_primary,
        [knew, qualified_name, type_arguments, args],
    );
    let p_nb_new_qt_bare = g.production_id(nonbare_unary, [knew, qualified_name, type_arguments]);
    let p_nb_new_idx_args =
        g.production_id(nonbare_primary, [knew, indexed_constructor_target, args]);
    let p_nb_new_idx_bare = g.production_id(nonbare_unary, [knew, indexed_constructor_target]);
    let p_nb_new_par_args =
        g.production_id(nonbare_primary, [knew, lp, nonbare_assignment, rp, args]);
    let p_nb_new_par_bare = g.production_id(nonbare_unary, [knew, lp, nonbare_assignment, rp]);
    let p_nb_new_name_args = g.production_id(nonbare_primary, [knew, parenthesized_name, args]);
    let p_nb_new_name_bare = g.production_id(nonbare_unary, [knew, parenthesized_name]);
    g.production(nonbare_primary, [knew, qualified_name, template_string]);
    let _ = (
        p_nb_new_q_args,
        p_nb_new_qt_args,
        p_nb_new_idx_args,
        p_nb_new_par_args,
        p_nb_new_name_args,
    );
    g.commit_shift(p_nb_new_q_bare, p_qual_dot, dot);
    g.commit_shift(p_nb_new_q_bare, p_idx_ls_1, ls);
    g.commit_shift(p_nb_new_q_bare, p_template_string, template_quote);
    g.commit_shift(p_nb_new_idx_bare, p_idx_ls_2, ls);
    g.commit_shift(p_nb_new_idx_bare, p_idx_dot, dot);
    g.commit_shift(p_nb_new_par_bare, p_idx_par_dot, dot);
    g.commit_shift(p_nb_new_par_bare, p_idx_par_ls, ls);
    g.commit_shift(p_nb_new_name_bare, p_idx_name_dot, dot);
    g.commit_shift(p_nb_new_name_bare, p_idx_name_ls, ls);
    for bare in [
        p_nb_new_q_bare,
        p_nb_new_qt_bare,
        p_nb_new_idx_bare,
        p_nb_new_par_bare,
        p_nb_new_name_bare,
        p_nb_new_class_bare,
        p_nb_new_fn_bare,
    ] {
        g.commit_shift(bare, p_args, lp);
    }
    g.commit_shift(p_nb_new_q_bare, p_type_args, lt);
    // Fallback destructuring arrow heads declared AFTER expression rules so normal
    // grouped expressions stay Branch 0 (zero backtracking) while invalid bindings are rejected.
    let arrow_destr_obj = g.nonterminal("arrow_destructuring_object", false);
    let arrow_destr_obj_props = g.nonterminal("arrow_destructuring_object_properties", false);
    let arrow_destr_obj_prop = g.nonterminal("arrow_destructuring_object_property", false);
    let arrow_destr_obj_tail = g.nonterminal("arrow_destructuring_object_tail", false);
    let arrow_destr_obj_item = g.nonterminal("arrow_destructuring_object_item", false);
    let arrow_destr_bind = g.nonterminal("arrow_destructuring_binding", false);
    let arrow_destr_arr = g.nonterminal("arrow_destructuring_array", false);
    let arrow_destr_arr_elems = g.nonterminal("arrow_destructuring_array_elements", false);
    let arrow_destr_arr_elem = g.nonterminal("arrow_destructuring_array_element", false);
    let arrow_destr_arr_tail = g.nonterminal("arrow_destructuring_array_tail", false);
    let arrow_destr_arr_rest = g.nonterminal("arrow_destructuring_array_rest", false);
    let p_destr_bind_ident = g.production_id(arrow_destr_bind, [identifier_name]);
    let p_destr_bind_cand_obj = g.production_id(arrow_destr_bind, [candidate_object]);
    let p_destr_bind_cand_arr = g.production_id(arrow_destr_bind, [candidate_array]);
    g.production(arrow_destr_bind, [arrow_destr_obj]);
    g.production(arrow_destr_bind, [arrow_destr_arr]);
    g.production(
        arrow_destr_obj,
        [lb, object_list_line_trivia, arrow_destr_obj_props, rb],
    );
    g.production(
        arrow_destr_obj_props,
        [dot, dot, dot, arrow_destr_bind, object_list_line_trivia],
    );
    g.production(
        arrow_destr_obj_props,
        [arrow_destr_obj_prop, arrow_destr_obj_tail],
    );
    g.production(
        arrow_destr_obj_props,
        [
            shorthand_property,
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            arrow_destr_obj_props,
        ],
    );
    g.production(arrow_destr_obj_tail, [object_list_line_trivia]);
    g.production(
        arrow_destr_obj_tail,
        [object_list_line_trivia, comma, object_list_line_trivia],
    );
    g.production(
        arrow_destr_obj_tail,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            dot,
            dot,
            dot,
            arrow_destr_bind,
            object_list_line_trivia,
        ],
    );
    g.production(
        arrow_destr_obj_tail,
        [
            object_list_line_trivia,
            comma,
            object_list_line_trivia,
            arrow_destr_obj_item,
            arrow_destr_obj_tail,
        ],
    );
    g.production(arrow_destr_obj_item, [shorthand_property]);
    g.production(arrow_destr_obj_item, [shorthand_property, assign, expr]);
    g.production(arrow_destr_obj_item, [arrow_destr_obj_prop]);
    for key in [
        identifier_name,
        string,
        number,
        computed_property,
        void_type_identifier_name,
        property_keyword_identifier_name,
        class_keyword_identifier,
    ] {
        g.production(arrow_destr_obj_prop, [key, colon, arrow_destr_bind]);
        g.production(
            arrow_destr_obj_prop,
            [key, colon, arrow_destr_bind, assign, expr],
        );
    }
    /*
    g.production(
        arrow_destr_obj_prop,
        [computed_property, colon, arrow_destr_bind],
    );
    g.production(
        arrow_destr_obj_prop,
        [computed_property, colon, arrow_destr_bind, assign, expr],
    );
    */
    g.production(arrow_destr_arr, [ls, arrow_destr_arr_elems, rs]);
    g.production(
        arrow_destr_arr_elems,
        [arrow_destr_arr_elem, arrow_destr_arr_tail],
    );
    g.production(arrow_destr_arr_elems, [dot, dot, dot, arrow_destr_bind]);
    g.production(arrow_destr_arr_elems, [comma, arrow_destr_arr_elems]);
    g.production(
        arrow_destr_arr_elems,
        [array_identifier_expr, comma, arrow_destr_arr_elems],
    );
    let p_destr_arr_cand_obj = g.production_id(arrow_destr_arr_elem, [candidate_object]);
    let p_destr_arr_cand_arr = g.production_id(arrow_destr_arr_elem, [candidate_array]);
    g.production(arrow_destr_arr_elem, [arrow_destr_obj]);
    g.production(arrow_destr_arr_elem, [arrow_destr_arr]);
    g.production(arrow_destr_arr_elem, [arrow_destr_obj, assign, expr]);
    g.production(arrow_destr_arr_elem, [arrow_destr_arr, assign, expr]);
    // Also allow `([a = 1]) => a` via the shared identifier/value split (see `arrow_destr_bind`).
    let p_destr_arr_ident_def =
        g.production_id(arrow_destr_arr_elem, [array_identifier_expr, assign, expr]);
    let _ = (arrow_destr_obj, arrow_destr_arr, p_destr_arr_ident_def);
    g.production(arrow_destr_arr_tail, []);
    g.production(arrow_destr_arr_tail, [comma, arrow_destr_arr_rest]);
    g.production(arrow_destr_arr_rest, []);
    g.production(arrow_destr_arr_rest, [comma, arrow_destr_arr_rest]);
    g.production(arrow_destr_arr_rest, [dot, dot, dot, arrow_destr_bind]);
    g.production(
        arrow_destr_arr_rest,
        [array_identifier_expr, arrow_destr_arr_tail],
    );
    g.production(
        arrow_destr_arr_rest,
        [arrow_destr_arr_elem, arrow_destr_arr_tail],
    );
    g.production(arrow_only_param, [arrow_destr_obj, opttype, optinit]);
    g.production(arrow_only_param, [arrow_destr_arr, opttype, optinit]);
    let p_aop_empty_obj = g.production_id(arrow_only_param, [empty_object]);
    let p_aop_empty_obj_def = g.production_id(arrow_only_param, [empty_object, assign, expr]);
    g.allow_conflict(p_nc_obj_empty, p_aop_empty_obj, rp);
    g.allow_conflict(p_nc_obj_empty, p_aop_empty_obj, comma);
    g.allow_conflict(p_nc_obj_empty, p_aop_empty_obj_def, assign);
    g.production(
        arrow_function,
        [
            lp,
            arrow_destr_obj,
            opttype,
            optinit,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            lp,
            arrow_destr_obj,
            opttype,
            optinit,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            lp,
            arrow_destr_arr,
            opttype,
            optinit,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.production(
        arrow_function,
        [
            lp,
            arrow_destr_arr,
            opttype,
            optinit,
            comma,
            untyped_arrow_tail,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );
    g.allow_conflict(p_primary_ident, p_array_ident_prim.unwrap(), assign);
    for tok in [rb, rs, comma, assign, asi_nl] {
        g.allow_conflict(p_primary_ident, p_destr_bind_ident, tok);
        g.allow_conflict(p_obj_lit_cand, p_destr_bind_cand_obj, tok);
        g.allow_conflict(p_prim_cand_arr, p_destr_bind_cand_arr, tok);
    }
    for tok in [rs, comma] {
        g.allow_conflict(p_obj_lit_cand, p_destr_arr_cand_obj, tok);
        g.allow_conflict(p_av_cand_arr, p_destr_arr_cand_arr, tok);
    }
    let jsx_element = g.nonterminal("jsx_element", true);
    let jsx_tag_name = g.nonterminal("jsx_tag_name", false);
    let jsx_attrs = g.nonterminal("jsx_attributes", false);
    let jsx_attr = g.nonterminal("jsx_attribute", false);
    let jsx_children = g.nonterminal("jsx_children", false);
    let jsx_child = g.nonterminal("jsx_child", false);
    let jsx_expr_inner = g.nonterminal("jsx_expression_inner", false);
    let jsx_opt_type_args = g.nonterminal("jsx_optional_type_arguments", false);

    g.production(jsx_tag_name, [jsx_name]);
    g.production(jsx_tag_name, [jsx_tag_name, jsx_dot, jsx_name]);
    g.production(jsx_tag_name, [jsx_name, jsx_colon, jsx_name]);
    g.production(jsx_opt_type_args, []);
    g.production(jsx_opt_type_args, [jsx_type_args]);
    g.production(jsx_attrs, []);
    g.production(jsx_attrs, [jsx_attrs, jsx_attr]);
    g.production(jsx_attr, [jsx_name]);
    g.production(jsx_attr, [jsx_name, jsx_colon, jsx_name]);
    g.production(jsx_attr, [jsx_name, jsx_eq, jsx_string]);
    g.production(
        jsx_attr,
        [jsx_name, jsx_colon, jsx_name, jsx_eq, jsx_string],
    );
    g.production(
        jsx_attr,
        [jsx_name, jsx_eq, jsx_expr_open, jsx_expr_inner, rb],
    );
    g.production(
        jsx_attr,
        [
            jsx_name,
            jsx_colon,
            jsx_name,
            jsx_eq,
            jsx_expr_open,
            jsx_expr_inner,
            rb,
        ],
    );
    g.production(jsx_attr, [jsx_name, jsx_eq, jsx_element]);
    g.production(
        jsx_attr,
        [jsx_expr_open, dot, dot, dot, assignment_expr, rb],
    );
    g.production(jsx_expr_inner, []);
    g.production(jsx_expr_inner, [expr_seq]);
    g.production(jsx_expr_inner, [dot, dot, dot, assignment_expr]);
    g.production(jsx_children, []);
    g.production(jsx_children, [jsx_children, jsx_child]);
    g.production(jsx_child, [jsx_text]);
    g.production(jsx_child, [jsx_expr_open, jsx_expr_inner, rb]);
    g.production(jsx_child, [jsx_element]);
    for opener in [jsx_tag_open, jsx_child_tag_open] {
        g.production(
            jsx_element,
            [
                opener,
                jsx_tag_name,
                jsx_opt_type_args,
                jsx_attrs,
                jsx_self_close,
            ],
        );
        g.production(
            jsx_element,
            [
                opener,
                jsx_tag_name,
                jsx_opt_type_args,
                jsx_attrs,
                jsx_open_gt,
                jsx_children,
                jsx_close_open,
                jsx_tag_name,
                jsx_close_gt,
            ],
        );
    }
    g.production(
        jsx_element,
        [jsx_frag_open, jsx_children, jsx_close_open, jsx_close_gt],
    );
    g.production(primary, [jsx_element]);
    g.production(statement_primary, [jsx_element]);
    g.production(nonbare_primary, [jsx_element]);
    g.production(array_value_primary, [jsx_element]);

    g.production(param, [dot, dot, dot, object_binding_pattern, opttype]);
    g.production(param, [dot, dot, dot, array_binding_pattern, opttype]);
    g.production(
        arrow_function,
        [
            kasync,
            lp,
            identifier_name,
            comma,
            rp,
            optreturn,
            arrow,
            arrow_body,
        ],
    );

    for token in [
        plus_assign,
        minus_assign,
        multiply_assign,
        divide_assign,
        remainder_assign,
        nullish_assign,
        or_assign,
        and_assign,
        exp_assign,
        shl_assign,
        shr_assign,
        ushr_assign,
        bit_and_assign,
        bit_or_assign,
        bit_xor_assign,
    ] {
        g.production(compound_assignment, [token]);
    }
    g.start(doc);
    g.compile().expect("valid TypeScript subset grammar")
}

fn utf8_non_line_separator() -> Regex {
    // Valid 2-, 3-, and 4-byte UTF-8 sequences excluding U+2028 (E2 80 A8) and U+2029 (E2 80 A9).
    let cont = Regex::range(0x80, 0xbf);
    let three_non_ls = Regex::choice([
        Regex::sequence([Regex::byte(0xe0), Regex::range(0xa0, 0xbf), cont.clone()]),
        Regex::sequence([Regex::byte(0xe1), cont.clone(), cont.clone()]),
        Regex::sequence([
            Regex::byte(0xe2),
            Regex::byte(0x80),
            Regex::Bytes(vec![(0x80, 0xa7), (0xaa, 0xbf)]),
        ]),
        Regex::sequence([Regex::byte(0xe2), Regex::range(0x81, 0xbf), cont.clone()]),
        Regex::sequence([Regex::range(0xe3, 0xec), cont.clone(), cont.clone()]),
        Regex::sequence([Regex::byte(0xed), Regex::range(0x80, 0x9f), cont.clone()]),
        Regex::sequence([Regex::range(0xee, 0xef), cont.clone(), cont.clone()]),
    ]);
    let four = Regex::choice([
        Regex::sequence([
            Regex::byte(0xf0),
            Regex::range(0x90, 0xbf),
            cont.clone(),
            cont.clone(),
        ]),
        Regex::sequence([
            Regex::range(0xf1, 0xf3),
            cont.clone(),
            cont.clone(),
            cont.clone(),
        ]),
        Regex::sequence([
            Regex::byte(0xf4),
            Regex::range(0x80, 0x8f),
            cont.clone(),
            cont.clone(),
        ]),
    ]);
    Regex::choice([
        Regex::sequence([Regex::range(0xc2, 0xdf), cont]),
        three_non_ls,
        four,
    ])
}

fn utf8_ident_char() -> Regex {
    // Non-ASCII UTF-8 excluding U+00A0, U+200B, U+2028, U+2029, U+2060, and U+FEFF.
    let cont = Regex::range(0x80, 0xbf);
    Regex::choice([
        Regex::sequence([
            Regex::byte(0xc2),
            Regex::Bytes(vec![(0x80, 0x9f), (0xa1, 0xbf)]),
        ]),
        Regex::sequence([Regex::range(0xc3, 0xdf), cont.clone()]),
        Regex::sequence([Regex::byte(0xe0), Regex::range(0xa0, 0xbf), cont.clone()]),
        Regex::sequence([Regex::byte(0xe1), cont.clone(), cont.clone()]),
        Regex::sequence([
            Regex::byte(0xe2),
            Regex::byte(0x80),
            Regex::Bytes(vec![(0x80, 0x8a), (0x8c, 0xa7), (0xaa, 0xbf)]),
        ]),
        Regex::sequence([
            Regex::byte(0xe2),
            Regex::byte(0x81),
            Regex::Bytes(vec![(0x80, 0x9f), (0xa1, 0xbf)]),
        ]),
        Regex::sequence([Regex::byte(0xe2), Regex::range(0x82, 0xbf), cont.clone()]),
        Regex::sequence([Regex::range(0xe3, 0xec), cont.clone(), cont.clone()]),
        Regex::sequence([Regex::byte(0xed), Regex::range(0x80, 0x9f), cont.clone()]),
        Regex::sequence([Regex::byte(0xee), cont.clone(), cont.clone()]),
        Regex::sequence([Regex::byte(0xef), Regex::range(0x80, 0xba), cont.clone()]),
        Regex::sequence([
            Regex::byte(0xef),
            Regex::byte(0xbb),
            Regex::range(0x80, 0xbe),
        ]),
        Regex::sequence([Regex::byte(0xef), Regex::range(0xbc, 0xbf), cont.clone()]),
        Regex::sequence([
            Regex::byte(0xf0),
            Regex::range(0x90, 0xbf),
            cont.clone(),
            cont.clone(),
        ]),
        Regex::sequence([
            Regex::range(0xf1, 0xf3),
            cont.clone(),
            cont.clone(),
            cont.clone(),
        ]),
        Regex::sequence([
            Regex::byte(0xf4),
            Regex::range(0x80, 0x8f),
            cont.clone(),
            cont,
        ]),
    ])
}

fn identifier() -> Regex {
    let hex = Regex::Bytes(vec![(b'0', b'9'), (b'A', b'F'), (b'a', b'f')]);
    let unicode_escape = Regex::sequence([
        Regex::literal("\\u"),
        Regex::choice([
            Regex::sequence([hex.clone(), hex.clone(), hex.clone(), hex.clone()]),
            Regex::sequence([Regex::byte(b'{'), hex.one_or_more(), Regex::byte(b'}')]),
        ]),
    ]);
    let a = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        Regex::byte(b'$'),
        utf8_ident_char(),
        unicode_escape,
    ]);
    Regex::sequence([
        a.clone(),
        Regex::choice([a, Regex::range(b'0', b'9')]).zero_or_more(),
    ])
}
fn quoted(q: u8) -> Regex {
    Regex::sequence([
        Regex::byte(q),
        Regex::choice([
            Regex::sequence([
                Regex::byte(b'\\'),
                Regex::choice([
                    Regex::sequence([Regex::byte(b'\r'), Regex::byte(b'\n')]),
                    Regex::Bytes(vec![(1, 255)]),
                ]),
            ]),
            not_bytes(&[0, b'\\', b'\r', b'\n', q]),
        ])
        .zero_or_more(),
        Regex::byte(q),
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
#[path = "tests.rs"]
mod wave2_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grammar_is_stable() {
        let a = grammar() as *const _;
        assert_eq!(a, grammar() as *const _);
        let j = javascript_grammar() as *const _;
        assert_eq!(j, javascript_grammar() as *const _);
    }
    #[test]
    fn grammar_has_named_syntax_nodes() {
        let owned = tables();
        let names = owned.symbol_names();
        let flags = owned.symbol_flags();
        for name in [
            "program",
            "variable_declaration",
            "function_declaration",
            "function_expression",
            "function_type",
            "constructor_type",
            "tuple_type",
            "tuple_elements",
            "trailing_tuple_elements",
            "tuple_element",
            "named_tuple_element",
            "optional_tuple_type",
            "rest_tuple_type",
            "generic_parameters",
            "generic_parameter",
            "trailing_generic_parameter_list",
            "trailing_parameter_list",
            "trailing_runtime_parameter_list",
            "trailing_argument_list",
            "arrow_function",
            "conditional_expression",
            "parenthesized_identifier",
            "parenthesized_conditional_expression",
            "parenthesized_object_candidate",
            "object_candidate_expression",
            "object_candidate_postfix_expression",
            "candidate_object",
            "noncandidate_object",
            "candidate_array",
            "noncandidate_array",
            "candidate_array_elements",
            "noncandidate_array_elements",
            "array_identifier_expression",
            "array_identifier_postfix_expression",
            "array_value_expression",
            "array_value_conditional_expression",
            "array_value_postfix_expression",
            "shorthand_property",
            "nonshorthand_property",
            "object_literal",
            "type_assertion",
            "satisfies_expression",
            "statement_satisfies_expression",
            "satisfies_token",
            "keyof_type_assertion",
            "void_type_qualified_name",
            "void_type_identifier_name",
            "void_type_identifier",
            "type_qualified_name",
            "type_identifier_name",
            "type_identifier",
            "parenthesized_nontrivial_intersection",
            "keyof_type",
            "infer_type",
            "infer_token",
            "mapped_type",
            "mapped_type_member",
            "mapped_type_optional",
            "mapped_type_terminator",
            "conditional_type",
            "assertion_intersection",
            "assertion_union",
            "function_type_assertion",
            "function_assertion_intersection",
            "assertion_target",
            "enum_declaration",
            "enum_member",
            "template_string",
            "tagged_template_expression",
            "taggable_postfix_expression",
            "statement_tagged_template_expression",
            "statement_taggable_postfix_expression",
            "property_keyword_identifier_name",
            "property_keyword_identifier",
            "template_substitution",
            "template_text",
            "template_escape",
            "regular_expression",
            "regular_expression_body",
            "regular_expression_item",
            "regular_expression_character",
            "regular_expression_escape",
            "regular_expression_class",
            "regular_expression_class_body",
            "regular_expression_class_item",
            "regular_expression_class_character",
            "regular_expression_class_escape",
            "regular_expression_start",
            "general_regular_expression_start",
            "regular_expression_text",
            "regular_expression_initial_text",
            "regular_expression_escape_token",
            "regular_expression_class_start",
            "regular_expression_class_end",
            "regular_expression_class_text",
            "regular_expression_class_escape_token",
            "regular_expression_end",
            "compound_assignment_operator",
            "??=",
            "||=",
            "&&=",
            "binding_pattern",
            "object_binding_pattern",
            "binding_property",
            "rest_binding",
            "array_binding_pattern",
            "array_rest_binding",
            "binding_element",
            "leading_union_type",
            "leading_intersection_type",
            "type_predicate",
            "assertion_predicate",
            "assertion_type_predicate",
            "assertion_parameter_name",
            "assertion_parameter_identifier",
            "assertion_parameter_token",
            "asserts_token",
            "parenthesized_type",
            "parenthesized_type_query",
            "typeof_type_query",
            "parameter",
            "runtime_parameter",
            "runtime_parameters",
            "typed_arrow_parameter",
            "untyped_rest_arrow_parameter",
            "statement_block",
            "switch_statement",
            "switch_clauses",
            "switch_clause",
            "break_statement",
            "if_statement",
            "while_statement",
            "for_statement",
            "unmatched_for_statement",
            "return_statement",
            "interface_declaration",
            "property_signature",
            "final_property_signature",
            "method_signature",
            "final_method_signature",
            "async_field_identifier",
            "contextual_field_identifier",
            "import_declaration",
            "import_name",
            "export_declaration",
            "export_names",
            "trailing_export_names",
            "export_name",
            "exported_type_name",
            "type_keyword",
            "type_alias_declaration",
            "class_declaration",
            "class_expression",
            "class_expression_extends",
            "get_accessor",
            "set_accessor",
            "setter_parameter",
            "spread_element",
            "non_null_expression",
            "statement_non_null_expression",
            "computed_property",
            "computed_type_property",
            "computed_type_expression",
            "computed_type_assignment_expression",
            "computed_type_logical_or_expression",
            "computed_type_logical_and_expression",
            "computed_type_equality_expression",
            "computed_type_comparison_expression",
            "computed_type_relational_expression",
            "computed_type_additive_expression",
            "computed_type_multiplicative_expression",
            "computed_type_unary_expression",
            "computed_type_postfix_expression",
            "computed_type_base_postfix_expression",
            "computed_type_primary_expression",
            "index_signature",
            "final_index_signature",
            "invalid_hex_number",
            "invalid_binary_or_octal_number",
            "invalid_decimal_exponent",
            "dynamic_import_expression",
            "object_method",
            "expression",
            "postfix_expression",
        ] {
            assert!(
                names.iter().any(|value| value.as_ref() == name),
                "missing {name}"
            );
        }
        for name in [
            "async_field_identifier",
            "constructor_type",
            "type_assertion",
            "satisfies_expression",
            "statement_satisfies_expression",
            "satisfies_token",
            "keyof_type_assertion",
            "keyof_type",
            "parenthesized_type_query",
            "typeof_type_query",
            "infer_type",
            "infer_token",
            "assertion_intersection",
            "assertion_union",
            "assertion_target",
            "class_member",
            "class_expression",
            "object_method",
            "computed_property",
            "final_method_signature",
            "identifier_token",
            "asserts_token",
            "assertion_parameter_token",
            "type_predicate",
            "assertion_predicate",
            "assertion_type_predicate",
            "number",
            "expression",
            "postfix_expression",
            "statement_postfix_expression",
            "parenthesized_postfix_expression",
            "array_value_expression",
            "array_value_postfix_expression",
            "call_expression",
            "statement_call_expression",
            "for_statement",
            "unmatched_for_statement",
            "computed_type_property",
            "computed_type_expression",
            "computed_type_postfix_expression",
            "computed_type_base_postfix_expression",
            "export_declaration",
            "export_name",
            "exported_type_name",
        ] {
            let index = names
                .iter()
                .position(|value| value.as_ref() == name)
                .unwrap();
            assert_ne!(
                flags[index] & ironoak_abi::SYMBOL_NAMED,
                0,
                "unnamed {name}",
            );
        }
        for name in [
            "identifier",
            "identifier_name",
            "export_names",
            "trailing_export_names",
            "type_keyword",
            "export",
            "from",
            "as",
            "assertion_parameter_name",
            "assertion_parameter_identifier",
            "qualified_name",
            "type_qualified_name",
            "type_identifier_name",
            "type_identifier",
            "optional_return_type",
            "indexed_constructor_target",
            "arguments",
            "argument_list",
            "trailing_argument_list",
            "assignment_expression",
            "logical_or_expression",
            "logical_and_expression",
            "equality_expression",
            "comparison_expression",
            "relational_expression",
            "additive_expression",
            "multiplicative_expression",
            "unary_expression",
            "primary_expression",
            "statement_expression",
            "statement_assignment",
            "statement_logical_or",
            "statement_logical_and",
            "statement_equality",
            "statement_compare",
            "statement_relational",
            "statement_additive",
            "statement_multiply",
            "statement_unary",
            "statement_primary",
            "parenthesized_assignment_expression",
            "parenthesized_logical_or_expression",
            "parenthesized_logical_and_expression",
            "parenthesized_equality_expression",
            "parenthesized_comparison_expression",
            "parenthesized_relational_expression",
            "parenthesized_additive_expression",
            "parenthesized_multiplicative_expression",
            "parenthesized_unary_expression",
            "parenthesized_primary_expression",
            "array_value_assignment_expression",
            "array_value_logical_or_expression",
            "array_value_logical_and_expression",
            "array_value_equality_expression",
            "array_value_comparison_expression",
            "array_value_relational_expression",
            "array_value_additive_expression",
            "array_value_multiplicative_expression",
            "array_value_unary_expression",
            "array_value_primary_expression",
            "type_postfix",
            "type_atom",
            "class_extends",
            "class_expression_extends",
            "contextual_field_identifier",
            "invalid_hex_number",
            "invalid_binary_or_octal_number",
            "invalid_decimal_exponent",
            "for",
            "await",
            "of",
            "computed_type_assignment_expression",
            "computed_type_logical_or_expression",
            "computed_type_logical_and_expression",
            "computed_type_equality_expression",
            "computed_type_comparison_expression",
            "computed_type_relational_expression",
            "computed_type_additive_expression",
            "computed_type_multiplicative_expression",
            "computed_type_unary_expression",
            "computed_type_primary_expression",
        ] {
            let index = names
                .iter()
                .position(|value| value.as_ref() == name)
                .unwrap();
            assert_eq!(flags[index] & ironoak_abi::SYMBOL_NAMED, 0, "named {name}",);
        }
    }
}
