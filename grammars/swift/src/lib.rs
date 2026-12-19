//! Swift (`.swift`) grammar tables for the Ironoak assembly AST runtime.
//!
//! Uses ABI v2 (`ModeGrammar`) with nested `/* ... /* ... */ ... */` block comments,
//! regular `"..."`, multiline `"""..."""`, and extended raw strings (`#"..."#`,
//! `##"..."##`, `#"""..."""#`, `##"""..."""##`) with full `\(expr)` / `\#(expr)` /
//! `\##(expr)` interpolation, Swift 5.7+ `#/.../#` extended regex literals,
//! backtick-escaped identifiers, `$0`/`$prop` shorthand/projected variables,
//! `#if`/`#available`/`#expect` compiler directives & macros, attributes (`@Sendable`,
//! `@MainActor`, ...), hex floats (`0x1.fp+3`), and zero LR(1) conflicts.

use ironoak_abi::{
    Grammar, MODE_CLOSE, MODE_OPEN, MODE_POP, MODE_PUSH, MODE_SWITCH, ModeAction, ModeGrammar,
};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};
use std::sync::OnceLock;

pub fn grammar() -> &'static Grammar {
    tables().as_abi()
}

pub fn mode_grammar() -> &'static ModeGrammar {
    tables().as_mode_abi().expect("Swift lexer modes")
}

pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(|| build().expect("valid built-in Swift grammar"))
}

fn push(mode: LexerMode) -> ModeAction {
    ModeAction {
        operation: MODE_PUSH,
        target: mode.id(),
    }
}

fn pop() -> ModeAction {
    ModeAction {
        operation: MODE_POP,
        target: 0,
    }
}

fn open() -> ModeAction {
    ModeAction {
        operation: MODE_OPEN,
        target: 0,
    }
}

fn close() -> ModeAction {
    ModeAction {
        operation: MODE_CLOSE,
        target: 0,
    }
}

fn switch(mode: LexerMode) -> ModeAction {
    ModeAction {
        operation: MODE_SWITCH,
        target: mode.id(),
    }
}

fn bytes_except(excluded: &[u8]) -> Regex {
    let mut ranges = Vec::new();
    let mut start: Option<u8> = None;
    for byte in 0u8..=255u8 {
        if excluded.contains(&byte) {
            if let Some(s) = start.take() {
                ranges.push((s, byte - 1));
            }
        } else if start.is_none() {
            start = Some(byte);
        }
    }
    if let Some(s) = start {
        ranges.push((s, 255));
    }
    Regex::Bytes(ranges)
}

fn build() -> Result<OwnedGrammar, ironoak_grammar::CompileError> {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    g.limits(Limits {
        max_dfa_states: 8_192,
        max_lr_states: 8_192,
        ..Limits::default()
    });

    // Modes:
    // 0 (DEFAULT): code — expression-start Swift code (recognizes Swift 5.7+ bare `/.../` regexes)
    // 1: code_end — immediately after a value/ident/close-delim (treats `/` as division)
    // 2: block_comment — nested `/* ... /* ... */ ... */` comments
    // 3: str_mode — `"..."` with `\escape` and `\(expr)`
    // 4: ml_str_mode — `"""..."""` with `\escape` and `\(expr)`
    // 5: raw1_str_mode — `#"..."#` with `\#escape` and `\#(expr)`
    // 6: raw2_str_mode — `##"..."##` with `\##escape` and `\##(expr)`
    // 7: raw1_ml_mode — `#"""..."""#` with `\#escape` and `\#(expr)`
    // 8: raw2_ml_mode — `##"""..."""##` with `\##escape` and `\##(expr)`
    let code = LexerMode::DEFAULT;
    let code_end = g.lexer_mode("code_end");
    let block_comment = g.lexer_mode("block_comment");
    let str_mode = g.lexer_mode("str_mode");
    let ml_str_mode = g.lexer_mode("ml_str_mode");
    let raw1_str_mode = g.lexer_mode("raw1_str_mode");
    let raw2_str_mode = g.lexer_mode("raw2_str_mode");
    let raw1_ml_mode = g.lexer_mode("raw1_ml_mode");
    let raw2_ml_mode = g.lexer_mode("raw2_ml_mode");
    let code_modes = [code, code_end];

    // -------------------------------------------------------------------------
    // Skipped whitespace, shebang, comments (including nested `/* ... */`)
    // -------------------------------------------------------------------------
    let bom = g.skip("bom", Regex::literal([0xEF, 0xBB, 0xBF]));
    g.set_token_modes(bom, &[code]);

    let hspace = g.skip("hspace", Regex::bytes(b" \t\x0c\x0b").one_or_more());
    g.set_token_modes(hspace, &code_modes);

    let nl_skip = g.skip("nl_skip", Regex::bytes(b"\r\n").one_or_more());
    g.set_token_modes(nl_skip, &code_modes);
    g.mode_action(code_end, nl_skip, switch(code));

    let shebang = g.skip(
        "shebang",
        Regex::sequence([Regex::literal("#!"), bytes_except(b"\r\n").zero_or_more()]),
    );
    g.set_token_modes(shebang, &code_modes);

    let line_comment = g.skip(
        "line_comment",
        Regex::sequence([Regex::literal("//"), bytes_except(b"\r\n").zero_or_more()]),
    );
    g.set_token_modes(line_comment, &code_modes);

    // Nested block comments (`/* ... /* ... */ ... */`), safe on `**/`
    let bc_open = g.skip("bc_open", Regex::literal("/*"));
    g.set_token_modes(bc_open, &code_modes);
    g.mode_action(code, bc_open, push(block_comment));
    g.mode_action(code_end, bc_open, push(block_comment));

    let bc_nest = g.skip("bc_nest", Regex::literal("/*"));
    g.set_token_modes(bc_nest, &[block_comment]);
    g.mode_action(block_comment, bc_nest, open());

    let bc_close = g.skip("bc_close", Regex::literal("*/"));
    g.set_token_modes(bc_close, &[block_comment]);
    g.mode_action(block_comment, bc_close, close());

    let bc_body = g.skip("bc_body", bytes_except(b"/*").one_or_more());
    g.set_token_modes(bc_body, &[block_comment]);

    let bc_lone = g.skip("bc_lone", Regex::bytes(b"/*"));
    g.set_token_modes(bc_lone, &[block_comment]);

    // -------------------------------------------------------------------------
    // Keywords (declaration & control-flow keywords; contextual keywords remain `identifier`)
    // -------------------------------------------------------------------------
    let kw_import = g.terminal("import", Regex::literal("import"), false);
    let kw_class = g.terminal("class", Regex::literal("class"), false);
    let kw_struct = g.terminal("struct", Regex::literal("struct"), false);
    let kw_enum = g.terminal("enum", Regex::literal("enum"), false);
    let kw_actor = g.terminal("actor", Regex::literal("actor"), false);
    let kw_protocol = g.terminal("protocol", Regex::literal("protocol"), false);
    let kw_extension = g.terminal("extension", Regex::literal("extension"), false);
    let kw_func = g.terminal("func", Regex::literal("func"), false);
    let kw_init = g.terminal("init", Regex::literal("init"), false);
    let kw_deinit = g.terminal("deinit", Regex::literal("deinit"), false);
    let kw_subscript = g.terminal("subscript", Regex::literal("subscript"), false);
    let kw_typealias = g.terminal("typealias", Regex::literal("typealias"), false);
    let kw_associatedtype = g.terminal("associatedtype", Regex::literal("associatedtype"), false);
    let kw_var = g.terminal("var", Regex::literal("var"), false);
    let kw_let = g.terminal("let", Regex::literal("let"), false);
    let kw_if = g.terminal("if", Regex::literal("if"), false);
    let kw_else = g.terminal("else", Regex::literal("else"), false);
    let kw_guard = g.terminal("guard", Regex::literal("guard"), false);
    let kw_switch = g.terminal("switch", Regex::literal("switch"), false);
    let kw_case = g.terminal("case", Regex::literal("case"), false);
    let kw_default = g.terminal("default", Regex::literal("default"), false);
    let kw_for = g.terminal("for", Regex::literal("for"), false);
    let kw_in = g.terminal("in", Regex::literal("in"), false);
    let kw_while = g.terminal("while", Regex::literal("while"), false);
    let kw_repeat = g.terminal("repeat", Regex::literal("repeat"), false);
    let kw_do = g.terminal("do", Regex::literal("do"), false);
    let kw_catch = g.terminal("catch", Regex::literal("catch"), false);
    let kw_throw = g.terminal("throw", Regex::literal("throw"), false);
    let kw_throws = g.terminal("throws", Regex::literal("throws"), false);
    let kw_rethrows = g.terminal("rethrows", Regex::literal("rethrows"), false);
    let kw_try = g.terminal("try", Regex::literal("try"), false);
    let kw_defer = g.terminal("defer", Regex::literal("defer"), false);
    let kw_return = g.terminal("return", Regex::literal("return"), false);
    let kw_break = g.terminal("break", Regex::literal("break"), false);
    let kw_continue = g.terminal("continue", Regex::literal("continue"), false);
    let kw_fallthrough = g.terminal("fallthrough", Regex::literal("fallthrough"), false);
    let kw_where = g.terminal("where", Regex::literal("where"), false);
    let kw_as = g.terminal("as", Regex::literal("as"), false);
    let kw_is = g.terminal("is", Regex::literal("is"), false);
    let kw_self = g.terminal("self", Regex::literal("self"), true);
    let kw_cap_self = g.terminal("Self", Regex::literal("Self"), true);
    let kw_super = g.terminal("super", Regex::literal("super"), true);
    let kw_true = g.terminal("true", Regex::literal("true"), true);
    let kw_false = g.terminal("false", Regex::literal("false"), true);
    let kw_nil = g.terminal("nil", Regex::literal("nil"), true);
    let kw_async = g.terminal("async", Regex::literal("async"), false);
    let kw_await = g.terminal("await", Regex::literal("await"), false);
    let kw_some = g.terminal("some", Regex::literal("some"), false);
    let kw_any = g.terminal("any", Regex::literal("any"), false);
    let kw_inout = g.terminal("inout", Regex::literal("inout"), false);
    let kw_operator = g.terminal("operator", Regex::literal("operator"), false);
    let kw_precedencegroup =
        g.terminal("precedencegroup", Regex::literal("precedencegroup"), false);
    let kw_macro = g.terminal("macro", Regex::literal("macro"), false);

    // -------------------------------------------------------------------------
    // Delimiters, Operators, Attributes, Compiler Directives & Macros
    // -------------------------------------------------------------------------
    // `(` / `)` use `OPEN`/`CLOSE` in `code` so `\(expr)` string interpolation pops cleanly on `)`!
    let lparen = g.terminal("(", Regex::byte(b'('), false);
    let rparen = g.terminal(")", Regex::byte(b')'), false);
    g.mode_action(code, lparen, open());
    g.mode_action(code, rparen, close());

    let lbrace = g.terminal("{", Regex::byte(b'{'), false);
    let rbrace = g.terminal("}", Regex::byte(b'}'), false);
    let lbracket = g.terminal("[", Regex::byte(b'['), false);
    let rbracket = g.terminal("]", Regex::byte(b']'), false);
    let semi = g.terminal(";", Regex::byte(b';'), false);
    let comma = g.terminal(",", Regex::byte(b','), false);
    let dot = g.terminal(".", Regex::byte(b'.'), false);
    let colon = g.terminal(":", Regex::byte(b':'), false);
    let at = g.terminal("@", Regex::byte(b'@'), false);

    let ident_start = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        Regex::range(0x80, 0xFF),
    ]);
    let ident_cont = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::byte(b'_'),
        Regex::range(0x80, 0xFF),
    ]);

    // Extended regex literals `#/.../#`, `##/.../##` (active in both code modes)
    let ext_regex = g.terminal(
        "regex_literal",
        Regex::choice([
            Regex::sequence([
                Regex::literal("##/"),
                Regex::choice([
                    bytes_except(b"/"),
                    Regex::sequence([Regex::byte(b'/'), bytes_except(b"#")]),
                    Regex::sequence([Regex::literal("/#"), bytes_except(b"#")]),
                ])
                .zero_or_more(),
                Regex::literal("/##"),
            ]),
            Regex::sequence([
                Regex::literal("#/"),
                Regex::choice([
                    bytes_except(b"/"),
                    Regex::sequence([Regex::byte(b'/'), bytes_except(b"#")]),
                ])
                .zero_or_more(),
                Regex::literal("/#"),
            ]),
        ]),
        true,
    );
    g.set_token_modes(ext_regex, &code_modes);
    g.mode_action(code, ext_regex, switch(code_end));

    // Swift 5.7+ bare `/.../` regex literals (SE-0354): ONLY in expression-start `code` mode,
    // cannot begin with whitespace, `/`, or `*`, and cannot span newlines.
    let bare_regex = g.terminal(
        "bare_regex_literal",
        Regex::sequence([
            Regex::byte(b'/'),
            bytes_except(b" \t\r\n/*\\"),
            Regex::choice([
                bytes_except(b"/\\\r\n"),
                Regex::sequence([Regex::byte(b'\\'), bytes_except(b"\r\n")]),
            ])
            .zero_or_more(),
            Regex::byte(b'/'),
        ]),
        true,
    );
    g.set_token_modes(bare_regex, &[code]);
    g.mode_action(code, bare_regex, switch(code_end));

    // Compiler directives & macros: `#if`, `#elseif`, `#else`, `#endif`, `#available`, `#expect`, `#file`, ...
    let directive = g.terminal(
        "directive",
        Regex::sequence([
            Regex::byte(b'#'),
            ident_start.clone(),
            ident_cont.clone().zero_or_more(),
        ]),
        true,
    );

    // Swift operators (including custom ASCII & standard multi-char operators)
    let op = g.terminal(
        "operator_token",
        Regex::choice([
            Regex::literal("..."),
            Regex::literal("..<"),
            Regex::literal("==="),
            Regex::literal("!=="),
            Regex::literal("<<="),
            Regex::literal(">>="),
            Regex::literal("&<<="),
            Regex::literal("&>>="),
            Regex::literal("&<<"),
            Regex::literal("&>>"),
            Regex::literal("->"),
            Regex::literal("??"),
            Regex::literal("?."),
            Regex::literal("=="),
            Regex::literal("!="),
            Regex::literal("<="),
            Regex::literal(">="),
            Regex::literal("&&"),
            Regex::literal("||"),
            Regex::literal("<<"),
            Regex::literal(">>"),
            Regex::literal("&+"),
            Regex::literal("&-"),
            Regex::literal("&*"),
            Regex::literal("+="),
            Regex::literal("-="),
            Regex::literal("*="),
            Regex::literal("/="),
            Regex::literal("%="),
            Regex::literal("&="),
            Regex::literal("|="),
            Regex::literal("^="),
            Regex::literal("~="),
            Regex::bytes(b"+-*/%<>=!&|^~?\\"),
        ]),
        false,
    );

    // -------------------------------------------------------------------------
    // Swift Strings (`"..."`, `"""..."""`, `#"..."#`, `##"..."##`, `#"""..."""#`, `##"""..."""##`)
    // -------------------------------------------------------------------------
    // Per Swift Language Reference (Lexical Structure -> String Literals), a multiline
    // string literal opening delimiter must be followed by optional horizontal whitespace
    // and a newline. Requiring this prevents single-line extended raw strings like `#"""#`
    // or `##"""##` from being mis-lexed as the start of a multiline string.
    let ml_open_eol = Regex::sequence([
        Regex::bytes(b" \t").zero_or_more(),
        Regex::choice([Regex::literal("\n"), Regex::literal("\r\n")]),
    ]);
    let raw2_ml_open = g.terminal(
        "raw2_ml_open",
        Regex::sequence([Regex::literal("##\"\"\""), ml_open_eol.clone()]),
        false,
    );
    let raw1_ml_open = g.terminal(
        "raw1_ml_open",
        Regex::sequence([Regex::literal("#\"\"\""), ml_open_eol.clone()]),
        false,
    );
    let ml_str_open = g.terminal(
        "ml_str_open",
        Regex::sequence([Regex::literal("\"\"\""), ml_open_eol]),
        false,
    );
    let raw2_str_open = g.terminal("raw2_str_open", Regex::literal("##\""), false);
    let raw1_str_open = g.terminal("raw1_str_open", Regex::literal("#\""), false);
    let str_open = g.terminal("str_open", Regex::byte(b'"'), false);

    g.mode_action(code, raw2_ml_open, push(raw2_ml_mode));
    g.mode_action(code, raw1_ml_open, push(raw1_ml_mode));
    g.mode_action(code, ml_str_open, push(ml_str_mode));
    g.mode_action(code, raw2_str_open, push(raw2_str_mode));
    g.mode_action(code, raw1_str_open, push(raw1_str_mode));
    g.mode_action(code, str_open, push(str_mode));

    // Close delimiters
    let str_close = g.terminal("str_close", Regex::byte(b'"'), false);
    g.set_token_modes(str_close, &[str_mode]);
    g.mode_action(str_mode, str_close, pop());

    let ml_str_close = g.terminal("ml_str_close", Regex::literal("\"\"\""), false);
    g.set_token_modes(ml_str_close, &[ml_str_mode]);
    g.mode_action(ml_str_mode, ml_str_close, pop());

    let raw1_str_close = g.terminal("raw1_str_close", Regex::literal("\"#"), false);
    g.set_token_modes(raw1_str_close, &[raw1_str_mode]);
    g.mode_action(raw1_str_mode, raw1_str_close, pop());

    let raw2_str_close = g.terminal("raw2_str_close", Regex::literal("\"##"), false);
    g.set_token_modes(raw2_str_close, &[raw2_str_mode]);
    g.mode_action(raw2_str_mode, raw2_str_close, pop());

    let raw1_ml_close = g.terminal("raw1_ml_close", Regex::literal("\"\"\"#"), false);
    g.set_token_modes(raw1_ml_close, &[raw1_ml_mode]);
    g.mode_action(raw1_ml_mode, raw1_ml_close, pop());

    let raw2_ml_close = g.terminal("raw2_ml_close", Regex::literal("\"\"\"##"), false);
    g.set_token_modes(raw2_ml_close, &[raw2_ml_mode]);
    g.mode_action(raw2_ml_mode, raw2_ml_close, pop());

    // Interpolations `\(`, `\#(`, `\##(`
    let interp_open = g.terminal("interp_open", Regex::literal("\\("), false);
    g.set_token_modes(interp_open, &[str_mode, ml_str_mode]);
    g.mode_action(str_mode, interp_open, push(code));
    g.mode_action(ml_str_mode, interp_open, push(code));

    let interp1_open = g.terminal("interp1_open", Regex::literal("\\#("), false);
    g.set_token_modes(interp1_open, &[raw1_str_mode, raw1_ml_mode]);
    g.mode_action(raw1_str_mode, interp1_open, push(code));
    g.mode_action(raw1_ml_mode, interp1_open, push(code));

    let interp2_open = g.terminal("interp2_open", Regex::literal("\\##("), false);
    g.set_token_modes(interp2_open, &[raw2_str_mode, raw2_ml_mode]);
    g.mode_action(raw2_str_mode, interp2_open, push(code));
    g.mode_action(raw2_ml_mode, interp2_open, push(code));

    // String text & escapes for each string mode
    let str_escape = g.terminal(
        "str_escape",
        Regex::sequence([Regex::byte(b'\\'), bytes_except(b"(")]),
        false,
    );
    g.set_token_modes(str_escape, &[str_mode, ml_str_mode]);

    let str_text = g.terminal("str_text", bytes_except(b"\"\\\r\n").one_or_more(), false);
    g.set_token_modes(str_text, &[str_mode]);

    let ml_str_text = g.terminal("ml_str_text", bytes_except(b"\"\\").one_or_more(), false);
    g.set_token_modes(ml_str_text, &[ml_str_mode]);

    let ml_str_quote = g.terminal(
        "ml_str_quote",
        Regex::choice([Regex::literal("\"\""), Regex::byte(b'"')]),
        false,
    );
    g.set_token_modes(ml_str_quote, &[ml_str_mode, raw1_ml_mode, raw2_ml_mode]);

    // Raw string escapes & text (`\#x`, `\##x`, plus lone `"` and `\`)
    let raw1_escape = g.terminal(
        "raw1_escape",
        Regex::sequence([Regex::literal("\\#"), bytes_except(b"(")]),
        false,
    );
    g.set_token_modes(raw1_escape, &[raw1_str_mode, raw1_ml_mode]);

    let raw2_escape = g.terminal(
        "raw2_escape",
        Regex::sequence([Regex::literal("\\##"), bytes_except(b"(")]),
        false,
    );
    g.set_token_modes(raw2_escape, &[raw2_str_mode, raw2_ml_mode]);

    let raw_text_single = g.terminal(
        "raw_text_single",
        bytes_except(b"\"\\\r\n").one_or_more(),
        false,
    );
    g.set_token_modes(raw_text_single, &[raw1_str_mode, raw2_str_mode]);

    let raw_text_ml = g.terminal("raw_text_ml", bytes_except(b"\"\\").one_or_more(), false);
    g.set_token_modes(raw_text_ml, &[raw1_ml_mode, raw2_ml_mode]);

    let raw_lone_special = g.terminal("raw_lone_special", Regex::bytes(b"\"\\"), false);
    g.set_token_modes(
        raw_lone_special,
        &[raw1_str_mode, raw2_str_mode, raw1_ml_mode, raw2_ml_mode],
    );

    // -------------------------------------------------------------------------
    // Numbers (decimal, hex, hex-float `0x1.fp+3`, binary, octal), `$0`/`$var`, Identifiers
    // -------------------------------------------------------------------------
    let dec_digits = Regex::sequence([
        Regex::range(b'0', b'9'),
        Regex::choice([Regex::range(b'0', b'9'), Regex::byte(b'_')]).zero_or_more(),
    ]);
    let hex_digit = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let hex_digits = Regex::sequence([
        hex_digit.clone(),
        Regex::choice([hex_digit, Regex::byte(b'_')]).zero_or_more(),
    ]);
    let number = g.terminal(
        "number",
        Regex::choice([
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"xX"),
                hex_digits.clone(),
                Regex::sequence([Regex::byte(b'.'), hex_digits]).optional(),
                Regex::sequence([
                    Regex::bytes(b"pP"),
                    Regex::bytes(b"+-").optional(),
                    dec_digits.clone(),
                ])
                .optional(),
            ]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"bB"),
                Regex::bytes(b"01"),
                Regex::bytes(b"01_").zero_or_more(),
            ]),
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"oO"),
                Regex::range(b'0', b'7'),
                Regex::choice([Regex::range(b'0', b'7'), Regex::byte(b'_')]).zero_or_more(),
            ]),
            Regex::sequence([
                dec_digits.clone(),
                Regex::sequence([Regex::byte(b'.'), dec_digits.clone()]).optional(),
                Regex::sequence([
                    Regex::bytes(b"eE"),
                    Regex::bytes(b"+-").optional(),
                    dec_digits,
                ])
                .optional(),
            ]),
        ]),
        true,
    );

    // Closure shorthand args (`$0`, `$1`) and projected property wrappers (`$state`)
    let dollar_ident = g.terminal(
        "dollar_identifier",
        Regex::sequence([
            Regex::byte(b'$'),
            Regex::choice([
                Regex::range(b'0', b'9').one_or_more(),
                Regex::sequence([ident_start.clone(), ident_cont.clone().zero_or_more()]),
            ]),
        ]),
        true,
    );

    let identifier = g.terminal(
        "identifier",
        Regex::choice([
            Regex::sequence([ident_start, ident_cont.zero_or_more()]),
            Regex::sequence([
                Regex::byte(b'`'),
                bytes_except(b"`\r\n").one_or_more(),
                Regex::byte(b'`'),
            ]),
        ]),
        true,
    );

    // Bare `#` fallback (e.g. `#colorLiteral` or standalone `#` inside macros)
    let hash_fallback = g.terminal("#", Regex::byte(b'#'), false);

    // Wire `code` vs `code_end` transitions across all code tokens:
    // - Value/identifier/closing-delimiter tokens transition to `code_end` (`/` is division).
    // - Operators, opening delimiters, and expression-starting keywords transition to `code` (`/` can start bare regex).
    for tok in [
        kw_import,
        kw_class,
        kw_struct,
        kw_enum,
        kw_actor,
        kw_protocol,
        kw_extension,
        kw_func,
        kw_init,
        kw_deinit,
        kw_subscript,
        kw_typealias,
        kw_associatedtype,
        kw_var,
        kw_let,
        kw_if,
        kw_else,
        kw_guard,
        kw_switch,
        kw_case,
        kw_default,
        kw_for,
        kw_in,
        kw_while,
        kw_repeat,
        kw_do,
        kw_catch,
        kw_throw,
        kw_throws,
        kw_rethrows,
        kw_try,
        kw_defer,
        kw_return,
        kw_break,
        kw_continue,
        kw_fallthrough,
        kw_where,
        kw_as,
        kw_is,
        kw_async,
        kw_await,
        kw_some,
        kw_any,
        kw_inout,
        kw_operator,
        kw_precedencegroup,
        kw_macro,
        lbrace,
        lbracket,
        semi,
        comma,
        dot,
        colon,
        at,
        directive,
        hash_fallback,
        op,
    ] {
        g.set_token_modes(tok, &code_modes);
        g.mode_action(code_end, tok, switch(code));
    }

    g.set_token_modes(lparen, &code_modes);
    g.mode_action(code, lparen, open());
    g.mode_action(code_end, lparen, open());

    g.set_token_modes(rparen, &code_modes);
    g.mode_action(code, rparen, close());
    g.mode_action(code_end, rparen, close());

    for tok in [
        kw_self,
        kw_cap_self,
        kw_super,
        kw_true,
        kw_false,
        kw_nil,
        rbrace,
        rbracket,
        number,
        dollar_ident,
        identifier,
    ] {
        g.set_token_modes(tok, &code_modes);
        g.mode_action(code, tok, switch(code_end));
    }

    for (tok, mode) in [
        (raw2_ml_open, raw2_ml_mode),
        (raw1_ml_open, raw1_ml_mode),
        (ml_str_open, ml_str_mode),
        (raw2_str_open, raw2_str_mode),
        (raw1_str_open, raw1_str_mode),
        (str_open, str_mode),
    ] {
        g.set_token_modes(tok, &code_modes);
        g.mode_action(code, tok, push(mode));
        g.mode_action(code_end, tok, push(mode));
    }

    // -------------------------------------------------------------------------
    // Nonterminals
    // -------------------------------------------------------------------------
    let source_file = g.nonterminal("source_file", true);
    let items_opt = g.nonterminal("_items_opt", false);
    let items = g.nonterminal("_items", false);
    let item = g.nonterminal("_item", false);

    let block = g.nonterminal("block", true);
    let parenthesized = g.nonterminal("parenthesized", true);
    let bracketed = g.nonterminal("bracketed", true);
    let interpolation = g.nonterminal("interpolation", true);

    let string_literal = g.nonterminal("string_literal", true);
    let str_parts = g.nonterminal("_str_parts", false);
    let str_part = g.nonterminal("_str_part", false);

    let multiline_string_literal = g.nonterminal("multiline_string_literal", true);
    let ml_parts = g.nonterminal("_ml_parts", false);
    let ml_part = g.nonterminal("_ml_part", false);

    // -------------------------------------------------------------------------
    // Productions (Zero LR(1) conflicts, exact balanced nesting + interpolation)
    // -------------------------------------------------------------------------
    g.production(source_file, [items_opt]);
    g.production(items_opt, []);
    g.production(items_opt, [items]);
    g.production(items, [item]);
    g.production(items, [items, item]);

    g.production(block, [lbrace, items_opt, rbrace]);
    g.production(parenthesized, [lparen, items_opt, rparen]);
    g.production(bracketed, [lbracket, items_opt, rbracket]);

    for open_tok in [interp_open, interp1_open, interp2_open] {
        g.production(interpolation, [open_tok, items_opt, rparen]);
    }

    for (open_tok, close_tok) in [
        (str_open, str_close),
        (raw1_str_open, raw1_str_close),
        (raw2_str_open, raw2_str_close),
    ] {
        g.production(string_literal, [open_tok, close_tok]);
        g.production(string_literal, [open_tok, str_parts, close_tok]);
    }
    g.production(str_parts, [str_part]);
    g.production(str_parts, [str_parts, str_part]);
    for tok in [
        str_text,
        str_escape,
        raw1_escape,
        raw2_escape,
        raw_text_single,
        raw_lone_special,
        interpolation,
    ] {
        g.production(str_part, [tok]);
    }

    for (open_tok, close_tok) in [
        (ml_str_open, ml_str_close),
        (raw1_ml_open, raw1_ml_close),
        (raw2_ml_open, raw2_ml_close),
    ] {
        g.production(multiline_string_literal, [open_tok, close_tok]);
        g.production(multiline_string_literal, [open_tok, ml_parts, close_tok]);
    }
    g.production(ml_parts, [ml_part]);
    g.production(ml_parts, [ml_parts, ml_part]);
    for tok in [
        ml_str_text,
        ml_str_quote,
        str_escape,
        raw1_escape,
        raw2_escape,
        raw_text_ml,
        raw_lone_special,
        interpolation,
    ] {
        g.production(ml_part, [tok]);
    }

    for nt in [
        block,
        parenthesized,
        bracketed,
        string_literal,
        multiline_string_literal,
    ] {
        g.production(item, [nt]);
    }

    for tok in [
        kw_import,
        kw_class,
        kw_struct,
        kw_enum,
        kw_actor,
        kw_protocol,
        kw_extension,
        kw_func,
        kw_init,
        kw_deinit,
        kw_subscript,
        kw_typealias,
        kw_associatedtype,
        kw_var,
        kw_let,
        kw_if,
        kw_else,
        kw_guard,
        kw_switch,
        kw_case,
        kw_default,
        kw_for,
        kw_in,
        kw_while,
        kw_repeat,
        kw_do,
        kw_catch,
        kw_throw,
        kw_throws,
        kw_rethrows,
        kw_try,
        kw_defer,
        kw_return,
        kw_break,
        kw_continue,
        kw_fallthrough,
        kw_where,
        kw_as,
        kw_is,
        kw_self,
        kw_cap_self,
        kw_super,
        kw_true,
        kw_false,
        kw_nil,
        kw_async,
        kw_await,
        kw_some,
        kw_any,
        kw_inout,
        kw_operator,
        kw_precedencegroup,
        kw_macro,
        semi,
        comma,
        dot,
        colon,
        at,
        ext_regex,
        bare_regex,
        directive,
        hash_fallback,
        op,
        number,
        dollar_ident,
        identifier,
    ] {
        g.production(item, [tok]);
    }

    g.start(source_file);
    g.compile()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_compiles_with_zero_conflicts() {
        let compiled = tables();
        assert_eq!(compiled.as_abi().abi_version, ironoak_abi::MODE_ABI_VERSION);
        assert!(compiled.as_abi().state_count > 0);
        assert!(compiled.as_abi().lexer_state_count > 0);
    }

    #[test]
    fn multiline_open_requires_eol_so_single_line_raw_quote_strings_lex_cleanly() {
        let compiled = tables();
        let names = compiled.symbol_names();
        let find_sym = |name: &str| {
            names
                .iter()
                .position(|s| s.as_ref() == name)
                .unwrap_or_else(|| panic!("missing symbol {name}")) as u32
        };
        let ml_open = find_sym("ml_str_open");
        let raw1_ml_open = find_sym("raw1_ml_open");
        let raw2_ml_open = find_sym("raw2_ml_open");
        let raw1_str_open = find_sym("raw1_str_open");
        let raw1_str_close = find_sym("raw1_str_close");
        let raw2_str_open = find_sym("raw2_str_open");
        let raw2_str_close = find_sym("raw2_str_close");

        let lex = |input: &[u8]| -> Vec<u32> {
            let mut mode_stack = vec![0usize];
            let mut pos = 0usize;
            let mut out = Vec::new();
            let mg = compiled.as_mode_abi().unwrap();
            let tcount = mg.common.terminal_count as usize;
            let actions = unsafe {
                std::slice::from_raw_parts(mg.mode_actions, mg.mode_count as usize * tcount)
            };
            let lex_start =
                |m: usize| -> usize { unsafe { *mg.mode_start_states.add(m) as usize } };
            let accepts = mg.common.lex_accepts;
            let trans = mg.common.lex_transitions;
            while pos < input.len() {
                let mode = *mode_stack.last().unwrap();
                let mut state = lex_start(mode);
                let mut best: Option<(usize, u32)> = None;
                let mut i = pos;
                while i < input.len() {
                    let b = input[i] as usize;
                    let next = unsafe { *trans.add(state * 256 + b) };
                    if next == u32::MAX {
                        break;
                    }
                    state = next as usize;
                    i += 1;
                    let tok = unsafe { *accepts.add(state) };
                    if tok != u32::MAX {
                        best = Some((i, tok));
                    }
                }
                let (end, tok) = best.unwrap_or_else(|| panic!("no token at {pos}"));
                let act = actions[mode * tcount + tok as usize];
                let op = act.operation & ironoak_abi::MODE_OPERATION_MASK;
                let prefix = (act.operation >> ironoak_abi::MODE_PREFIX_SHIFT) as usize;
                let advance = if prefix > 0 { prefix } else { end - pos };
                out.push(tok);
                match op {
                    ironoak_abi::MODE_PUSH => mode_stack.push(act.target as usize),
                    ironoak_abi::MODE_POP => {
                        if mode_stack.len() > 1 {
                            mode_stack.pop();
                        }
                    }
                    ironoak_abi::MODE_SWITCH => {
                        *mode_stack.last_mut().unwrap() = act.target as usize;
                    }
                    _ => {}
                }
                pos += advance;
            }
            out
        };

        // Positive: `#"""#` and `##"""##` stay single-line raw strings.
        let r1 = lex(br###"#"""#"###);
        assert_eq!(r1.first(), Some(&raw1_str_open));
        assert_eq!(r1.last(), Some(&raw1_str_close));
        assert!(!r1.contains(&raw1_ml_open));

        let r2 = lex(br###"##"""##"###);
        assert_eq!(r2.first(), Some(&raw2_str_open));
        assert_eq!(r2.last(), Some(&raw2_str_close));
        assert!(!r2.contains(&raw2_ml_open));

        // Positive: newline-followed triple quotes still open multiline strings.
        assert_eq!(lex(b"\"\"\"\nhi\n\"\"\"").first(), Some(&ml_open));
        assert_eq!(lex(b"#\"\"\"  \nhi\n\"\"\"#").first(), Some(&raw1_ml_open));
        assert_eq!(
            lex(b"##\"\"\"\r\nhi\r\n\"\"\"##").first(),
            Some(&raw2_ml_open)
        );

        // Negative: same-line `"""x` must not be accepted as a multiline opener.
        assert_ne!(lex(b"\"\"\"x").first(), Some(&ml_open));
    }
}
