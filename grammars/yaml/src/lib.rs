//! YAML 1.2 grammar with native GitHub Actions `${{ ... }}` expression ASTs
//! and GitLab CI extensions (`!reference`, anchors/aliases, merge keys, templates).
//!
//! Uses Ironoak ABI v2 (`ModeGrammar`) with zero layout-error traps on valid
//! YAML block scalars or indented sequence-mapping items.

use ironoak_abi::{
    Grammar, MODE_CLOSE, MODE_ENTER, MODE_OPEN, MODE_POP, MODE_PUSH, MODE_STAY, MODE_SWITCH,
    ModeAction, ModeGrammar,
};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};
use std::sync::OnceLock;

pub fn grammar() -> &'static Grammar {
    tables().as_abi()
}

pub fn mode_grammar() -> &'static ModeGrammar {
    tables().as_mode_abi().expect("YAML lexer modes")
}

pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(|| build().expect("valid built-in YAML grammar"))
}

fn stay() -> ModeAction {
    ModeAction {
        operation: MODE_STAY,
        target: 0,
    }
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

fn enter(return_mode: LexerMode, nested_mode: LexerMode) -> ModeAction {
    ModeAction {
        operation: MODE_ENTER,
        target: (return_mode.id() << 16) | nested_mode.id(),
    }
}

/// Builds a byte class matching all bytes `0x00..=0xFF` except those in `excluded`.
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

/// Pattern for a word that stops before `${{` and does not end on `:`.
/// Internal `:+` followed by a safe byte is consumed so URLs (`https://...`),
/// Docker images (`rust:1.80`), and GitHub workflow commands (`::error::msg`)
/// stay intact.
fn word_pattern(first_excluded: &[u8], body_excluded: &[u8]) -> Regex {
    let first_safe = bytes_except(first_excluded);
    let body_safe = bytes_except(body_excluded);

    let mut body_no_lbrace = body_excluded.to_vec();
    if !body_no_lbrace.contains(&b'{') {
        body_no_lbrace.push(b'{');
    }
    let safe_no_lbrace = bytes_except(&body_no_lbrace);

    let mut first_no_lbrace = first_excluded.to_vec();
    if !first_no_lbrace.contains(&b'{') {
        first_no_lbrace.push(b'{');
    }
    let first_safe_no_lbrace = bytes_except(&first_no_lbrace);

    let allow_first_colon = !first_excluded.contains(&b':');
    let allow_body_colon = !body_excluded.contains(&b':');

    let mut first_choices = vec![
        first_safe,
        Regex::sequence([Regex::byte(b'$'), first_safe_no_lbrace.clone()]),
        Regex::sequence([Regex::literal("${"), first_safe_no_lbrace]),
    ];
    if !allow_first_colon {
        // Allow `:+` followed by a non-ws non-colon char (e.g. `::error::msg` or `:foo`)
        first_choices.push(Regex::sequence([
            Regex::byte(b':').one_or_more(),
            body_safe.clone(),
        ]));
    }

    let mut cont_choices = vec![
        body_safe.clone(),
        Regex::sequence([Regex::byte(b'$'), safe_no_lbrace.clone()]),
        Regex::sequence([Regex::literal("${"), safe_no_lbrace]),
    ];
    if !allow_body_colon {
        cont_choices.push(Regex::sequence([
            Regex::byte(b':').one_or_more(),
            body_safe,
        ]));
    }

    Regex::sequence([
        Regex::choice(first_choices),
        Regex::choice(cont_choices).zero_or_more(),
    ])
}

/// Pattern for a word that allows arbitrary `:` (used in `value_mode` / `value_rest`)
/// while stopping before `${{`.
fn value_word_pattern(first_excluded: &[u8], body_excluded: &[u8]) -> Regex {
    let first_safe = bytes_except(first_excluded);
    let body_safe = bytes_except(body_excluded);

    let mut body_no_lbrace = body_excluded.to_vec();
    if !body_no_lbrace.contains(&b'{') {
        body_no_lbrace.push(b'{');
    }
    let safe_no_lbrace = bytes_except(&body_no_lbrace);

    let mut first_no_lbrace = first_excluded.to_vec();
    if !first_no_lbrace.contains(&b'{') {
        first_no_lbrace.push(b'{');
    }
    let first_safe_no_lbrace = bytes_except(&first_no_lbrace);

    let first_atom = Regex::choice([
        first_safe,
        Regex::sequence([Regex::byte(b'$'), first_safe_no_lbrace.clone()]),
        Regex::sequence([Regex::literal("${"), first_safe_no_lbrace]),
    ]);
    let cont_atom = Regex::choice([
        body_safe,
        Regex::sequence([Regex::byte(b'$'), safe_no_lbrace.clone()]),
        Regex::sequence([Regex::literal("${"), safe_no_lbrace]),
    ]);
    Regex::sequence([first_atom, cont_atom.zero_or_more()])
}

/// Pattern for a plain scalar inside flow collections (`[...]` / `{...}`).
/// Stops before flow indicators (`,`, `[`, `]`, `{`, `}`, `: ` / `:,` / `:]` / `:}`) and `${{`.
/// Unlike block words, does not consume `${` so `{...}` remains balanced in flow mode.
fn flow_scalar_pattern(allow_leading_colon: bool) -> Regex {
    let first_safe = bytes_except(b" \t\r\n,[]{}:$\"'");
    let body_safe = bytes_except(b" \t\r\n,[]{}:$");
    let safe_no_lbrace = bytes_except(b" \t\r\n,[]{}:$");

    let mut first_choices = vec![
        first_safe,
        Regex::sequence([Regex::byte(b'$'), safe_no_lbrace.clone()]),
    ];
    if allow_leading_colon {
        first_choices.push(Regex::sequence([
            Regex::byte(b':').one_or_more(),
            body_safe.clone(),
        ]));
    }
    let first = Regex::choice(first_choices);
    let cont = Regex::choice([
        body_safe.clone(),
        Regex::sequence([Regex::byte(b'$'), safe_no_lbrace]),
        Regex::sequence([Regex::byte(b':').one_or_more(), body_safe]),
    ]);
    Regex::sequence([first, cont.zero_or_more()])
}

/// Pattern for text chunks inside a quoted string that stop before `${{`.
fn quoted_text_pattern(quote_and_specials: &[u8]) -> Regex {
    let safe = bytes_except(quote_and_specials);
    let mut no_lbrace = quote_and_specials.to_vec();
    if !no_lbrace.contains(&b'{') {
        no_lbrace.push(b'{');
    }
    let safe_no_lbrace = bytes_except(&no_lbrace);

    Regex::choice([
        safe,
        Regex::sequence([Regex::byte(b'$'), safe_no_lbrace.clone()]),
        Regex::sequence([Regex::literal("${"), safe_no_lbrace]),
    ])
    .one_or_more()
}

fn build() -> Result<OwnedGrammar, ironoak_grammar::CompileError> {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    g.limits(Limits {
        max_dfa_states: 8_192,
        max_lr_states: 8_192,
        ..Limits::default()
    });

    // Lexer modes:
    // 0 (DEFAULT): line_start — start of line or after `- `, `? `, `&anchor`, `!tag`
    // 1: line_rest — after a plain word/atom on a line, before `:` or newline
    // 2: value_mode — right after mapping `:` on a line
    // 3: value_rest — after a value word/atom on a mapping value line
    // 4: flow_mode — inside `[ ... ]` or `{ ... }`
    // 5: flow_after_quote — immediately after a quoted scalar in flow context (YAML 1.2
    //    Section 7.4.2 JSON-like keys: `:` is always a mapping separator even without whitespace)
    // 6: gha_expr_mode — inside `${{ ... }}` GitHub Actions expression
    // 7: dquote_mode — inside `"..."`
    // 8: squote_mode — inside `'...'`
    let line_start = LexerMode::DEFAULT;
    let line_rest = g.lexer_mode("line_rest");
    let value_mode = g.lexer_mode("value_mode");
    let value_rest = g.lexer_mode("value_rest");
    let flow_mode = g.lexer_mode("flow_mode");
    let flow_after_quote = g.lexer_mode("flow_after_quote");
    let gha_expr_mode = g.lexer_mode("gha_expr_mode");
    let dquote_mode = g.lexer_mode("dquote_mode");
    let squote_mode = g.lexer_mode("squote_mode");

    // -------------------------------------------------------------------------
    // Skipped tokens
    // -------------------------------------------------------------------------
    let hspace = g.skip("hspace", Regex::bytes(b" \t").one_or_more());
    g.set_token_modes(hspace, &[line_start, line_rest, value_mode, value_rest]);

    let bom = g.skip("bom", Regex::literal([0xEF, 0xBB, 0xBF]));
    g.set_token_modes(bom, &[line_start]);

    let comment = g.skip(
        "comment",
        Regex::sequence([Regex::byte(b'#'), bytes_except(b"\r\n").zero_or_more()]),
    );
    g.set_token_modes(comment, &[line_start, line_rest, value_mode, value_rest]);

    let flow_ws = g.skip("flow_ws", Regex::bytes(b" \t\r\n").one_or_more());
    g.set_token_modes(flow_ws, &[flow_mode, flow_after_quote, gha_expr_mode]);

    // YAML 1.2 Section 6.6: in flow context, `#` only starts a comment after whitespace,
    // so tokens like `{{#if ...}}` or `[#tag]` are plain scalars rather than comments.
    let flow_comment = g.skip(
        "flow_comment",
        Regex::sequence([
            Regex::bytes(b" \t\r\n").one_or_more(),
            Regex::byte(b'#'),
            bytes_except(b"\r\n").zero_or_more(),
        ]),
    );
    g.set_token_modes(flow_comment, &[flow_mode, flow_after_quote]);

    // -------------------------------------------------------------------------
    // Shared structural tokens (declared before general words for priority)
    // -------------------------------------------------------------------------
    let newline = g.terminal(
        "newline",
        Regex::sequence([Regex::byte(b'\r').optional(), Regex::byte(b'\n')]),
        false,
    );
    g.set_token_modes(newline, &[line_start, line_rest, value_mode, value_rest]);
    g.mode_action(line_rest, newline, switch(line_start));
    g.mode_action(value_mode, newline, switch(line_start));
    g.mode_action(value_rest, newline, switch(line_start));

    let directive = g.terminal(
        "directive",
        Regex::sequence([
            Regex::byte(b'%'),
            Regex::choice([Regex::range(b'A', b'Z'), Regex::range(b'a', b'z')]),
            bytes_except(b"\r\n").zero_or_more(),
        ]),
        true,
    );
    g.set_token_modes(directive, &[line_start]);

    let doc_start = g.terminal("document_start_marker", Regex::literal("---"), false);
    g.set_token_modes(doc_start, &[line_start]);

    let doc_end = g.terminal("document_end_marker", Regex::literal("..."), false);
    g.set_token_modes(doc_end, &[line_start]);

    let seq_dash = g.terminal("-", Regex::byte(b'-'), false);
    g.set_token_modes(seq_dash, &[line_start]);

    let question_mark = g.terminal("?", Regex::byte(b'?'), false);
    g.set_token_modes(question_mark, &[line_start]);

    let colon = g.terminal(":", Regex::byte(b':'), false);
    g.set_token_modes(colon, &[line_start, line_rest]);
    g.mode_action(line_start, colon, switch(value_mode));
    g.mode_action(line_rest, colon, switch(value_mode));

    // Block scalar headers: `|`, `|-`, `|+`, `|2`, `|2-`, `|-2`, `>`, `>-`, `>+`, etc.
    // Match trailing optional spaces, comment, and newline as lookahead, emitting only the indicator.
    let eol_lookahead = Regex::sequence([
        Regex::bytes(b" \t").zero_or_more(),
        Regex::sequence([Regex::byte(b'#'), bytes_except(b"\r\n").zero_or_more()]).optional(),
        Regex::byte(b'\r').optional(),
        Regex::byte(b'\n'),
    ]);
    let block_scalar_1 = g.terminal(
        "block_scalar_1",
        Regex::sequence([Regex::bytes(b"|>"), eol_lookahead.clone()]),
        false,
    );
    let block_scalar_2 = g.terminal(
        "block_scalar_2",
        Regex::sequence([
            Regex::bytes(b"|>"),
            Regex::choice([Regex::bytes(b"+-"), Regex::range(b'1', b'9')]),
            eol_lookahead.clone(),
        ]),
        false,
    );
    let block_scalar_3 = g.terminal(
        "block_scalar_3",
        Regex::sequence([
            Regex::bytes(b"|>"),
            Regex::choice([
                Regex::sequence([Regex::bytes(b"+-"), Regex::range(b'1', b'9')]),
                Regex::sequence([Regex::range(b'1', b'9'), Regex::bytes(b"+-")]),
            ]),
            eol_lookahead,
        ]),
        false,
    );
    for (tok, prefix_len) in [
        (block_scalar_1, 1u16),
        (block_scalar_2, 2u16),
        (block_scalar_3, 3u16),
    ] {
        g.set_token_modes(tok, &[line_start, value_mode]);
        g.mode_action(line_start, tok, switch(line_rest).with_prefix(prefix_len));
        g.mode_action(value_mode, tok, switch(value_rest).with_prefix(prefix_len));
    }

    // YAML node properties: anchors (`&base`), aliases (`*base`), tags (`!reference`, `!!str`)
    let anchor_first = Regex::choice([
        Regex::range(b'A', b'Z'),
        Regex::range(b'a', b'z'),
        Regex::range(b'0', b'9'),
        Regex::byte(b'_'),
    ]);
    let anchor_cont = Regex::choice([
        Regex::range(b'A', b'Z'),
        Regex::range(b'a', b'z'),
        Regex::range(b'0', b'9'),
        Regex::bytes(b"_.-"),
    ]);
    let anchor = g.terminal(
        "anchor",
        Regex::sequence([
            Regex::byte(b'&'),
            anchor_first.clone(),
            anchor_cont.clone().zero_or_more(),
        ]),
        true,
    );
    g.set_token_modes(
        anchor,
        &[line_start, value_mode, flow_mode, flow_after_quote],
    );
    g.mode_action(flow_after_quote, anchor, switch(flow_mode));

    let alias = g.terminal(
        "alias",
        Regex::sequence([Regex::byte(b'*'), anchor_first, anchor_cont.zero_or_more()]),
        true,
    );
    g.set_token_modes(
        alias,
        &[line_start, value_mode, flow_mode, flow_after_quote],
    );
    g.mode_action(flow_after_quote, alias, switch(flow_mode));

    let tag_first = Regex::choice([
        Regex::range(b'A', b'Z'),
        Regex::range(b'a', b'z'),
        Regex::bytes(b"!_<"),
    ]);
    let tag_cont = Regex::choice([
        Regex::range(b'A', b'Z'),
        Regex::range(b'a', b'z'),
        Regex::range(b'0', b'9'),
        Regex::bytes(b"_.:/!<>-"),
    ]);
    let tag = g.terminal(
        "tag",
        Regex::sequence([Regex::byte(b'!'), tag_first, tag_cont.zero_or_more()]),
        true,
    );
    g.set_token_modes(tag, &[line_start, value_mode, flow_mode, flow_after_quote]);
    g.mode_action(flow_after_quote, tag, switch(flow_mode));

    // GitHub Actions `${{ ... }}` expression delimiters
    let gha_expr_open = g.terminal("${{", Regex::literal("${{"), false);
    g.set_token_modes(
        gha_expr_open,
        &[
            line_start,
            line_rest,
            value_mode,
            value_rest,
            flow_mode,
            flow_after_quote,
            dquote_mode,
            squote_mode,
        ],
    );
    g.mode_action(line_start, gha_expr_open, enter(line_rest, gha_expr_mode));
    g.mode_action(line_rest, gha_expr_open, push(gha_expr_mode));
    g.mode_action(value_mode, gha_expr_open, enter(value_rest, gha_expr_mode));
    g.mode_action(value_rest, gha_expr_open, push(gha_expr_mode));
    g.mode_action(flow_mode, gha_expr_open, push(gha_expr_mode));
    g.mode_action(flow_after_quote, gha_expr_open, push(gha_expr_mode));
    g.mode_action(dquote_mode, gha_expr_open, push(gha_expr_mode));
    g.mode_action(squote_mode, gha_expr_open, push(gha_expr_mode));

    let gha_expr_close = g.terminal("}}", Regex::literal("}}"), false);
    g.set_token_modes(gha_expr_close, &[gha_expr_mode]);
    g.mode_action(gha_expr_mode, gha_expr_close, pop());

    // Flow collection delimiters
    let flow_lbracket = g.terminal("[", Regex::byte(b'['), false);
    let flow_rbracket = g.terminal("]", Regex::byte(b']'), false);
    let flow_lbrace = g.terminal("{", Regex::byte(b'{'), false);
    let flow_rbrace = g.terminal("}", Regex::byte(b'}'), false);
    let flow_comma = g.terminal(",", Regex::byte(b','), false);
    let flow_colon = g.terminal("flow_colon", Regex::byte(b':'), false);

    g.set_token_modes(flow_lbracket, &[line_start, value_mode, flow_mode]);
    g.mode_action(line_start, flow_lbracket, enter(line_rest, flow_mode));
    g.mode_action(value_mode, flow_lbracket, enter(value_rest, flow_mode));
    g.mode_action(flow_mode, flow_lbracket, open());

    g.set_token_modes(flow_lbrace, &[line_start, value_mode, flow_mode]);
    g.mode_action(line_start, flow_lbrace, enter(line_rest, flow_mode));
    g.mode_action(value_mode, flow_lbrace, enter(value_rest, flow_mode));
    g.mode_action(flow_mode, flow_lbrace, open());

    g.set_token_modes(flow_rbracket, &[flow_mode, flow_after_quote]);
    g.mode_action(flow_mode, flow_rbracket, close());
    g.mode_action(flow_after_quote, flow_rbracket, close());

    g.set_token_modes(flow_rbrace, &[flow_mode, flow_after_quote]);
    g.mode_action(flow_mode, flow_rbrace, close());
    g.mode_action(flow_after_quote, flow_rbrace, close());

    g.set_token_modes(flow_comma, &[flow_mode, flow_after_quote]);
    g.mode_action(flow_after_quote, flow_comma, switch(flow_mode));
    g.set_token_modes(flow_colon, &[flow_mode, flow_after_quote]);
    g.mode_action(flow_after_quote, flow_colon, switch(flow_mode));

    // Quoted scalar delimiters
    // At `line_start`, require a non-newline byte after the opening quote so a closing quote
    // alone on a line inside a multiline shell block scalar (e.g. `bash -c "\n  ...\n"`)
    // does not open an unclosed YAML quoted scalar.
    let dquote_open_sol = g.terminal(
        "dquote_open_sol",
        Regex::sequence([Regex::byte(b'"'), bytes_except(b"\r\n")]),
        false,
    );
    g.set_token_modes(dquote_open_sol, &[line_start]);
    g.mode_action(
        line_start,
        dquote_open_sol,
        enter(line_rest, dquote_mode).with_prefix(1),
    );

    let dquote_open = g.terminal("dquote_open", Regex::byte(b'"'), false);
    g.set_token_modes(dquote_open, &[value_mode, flow_mode, flow_after_quote]);
    g.mode_action(value_mode, dquote_open, enter(value_rest, dquote_mode));
    g.mode_action(flow_mode, dquote_open, enter(flow_after_quote, dquote_mode));
    g.mode_action(
        flow_after_quote,
        dquote_open,
        enter(flow_after_quote, dquote_mode),
    );

    let dquote_close = g.terminal("dquote_close", Regex::byte(b'"'), false);
    g.set_token_modes(dquote_close, &[dquote_mode]);
    g.mode_action(dquote_mode, dquote_close, pop());

    let dquote_escape = g.terminal(
        "dquote_escape",
        Regex::sequence([Regex::byte(b'\\'), Regex::range(0, 255)]),
        false,
    );
    g.set_token_modes(dquote_escape, &[dquote_mode]);

    let dquote_text = g.terminal("dquote_text", quoted_text_pattern(b"\"\\$"), false);
    g.set_token_modes(dquote_text, &[dquote_mode]);

    let squote_open_sol = g.terminal(
        "squote_open_sol",
        Regex::sequence([Regex::byte(b'\''), bytes_except(b"\r\n")]),
        false,
    );
    g.set_token_modes(squote_open_sol, &[line_start]);
    g.mode_action(
        line_start,
        squote_open_sol,
        enter(line_rest, squote_mode).with_prefix(1),
    );

    let squote_open = g.terminal("squote_open", Regex::byte(b'\''), false);
    g.set_token_modes(squote_open, &[value_mode, flow_mode, flow_after_quote]);
    g.mode_action(value_mode, squote_open, enter(value_rest, squote_mode));
    g.mode_action(flow_mode, squote_open, enter(flow_after_quote, squote_mode));
    g.mode_action(
        flow_after_quote,
        squote_open,
        enter(flow_after_quote, squote_mode),
    );

    let squote_escape = g.terminal("squote_escape", Regex::literal("''"), false);
    g.set_token_modes(squote_escape, &[squote_mode]);

    let squote_close = g.terminal("squote_close", Regex::byte(b'\''), false);
    g.set_token_modes(squote_close, &[squote_mode]);
    g.mode_action(squote_mode, squote_close, pop());

    let squote_text = g.terminal("squote_text", quoted_text_pattern(b"'$"), false);
    g.set_token_modes(squote_text, &[squote_mode]);

    // Bare quote immediately before EOL/EOF in `line_start` (e.g. closing `"` of `bash -c "..."`).
    let lone_quote = g.terminal("lone_quote", Regex::bytes(b"\"'"), false);
    g.set_token_modes(lone_quote, &[line_start]);
    g.mode_action(line_start, lone_quote, switch(line_rest));

    // -------------------------------------------------------------------------
    // Plain word tokens per mode
    // -------------------------------------------------------------------------
    // Mode 0 (`line_start`): cannot start with `[`, `{`, `"`, `'`, `#`, `:`, `$`, ws/newline;
    // stops before `: ` / `:\n` and `${{`. Transitions to `line_rest`.
    let block_word = g.terminal(
        "block_word",
        word_pattern(b" \t\r\n:[{\"'#$", b" \t\r\n:$"),
        false,
    );
    g.set_token_modes(block_word, &[line_start]);
    g.mode_action(line_start, block_word, switch(line_rest));

    // Mode 1 (`line_rest`): allows quotes/brackets/etc. freely inside shell/JS lines,
    // still stops before `: ` / `:\n` (for multi-word YAML keys) and `${{`.
    let rest_word = g.terminal(
        "rest_word",
        word_pattern(b" \t\r\n:#$", b" \t\r\n:$"),
        false,
    );
    g.set_token_modes(rest_word, &[line_rest]);

    // Mode 2 (`value_mode`): inline value start after `:`. Allows `:` anywhere (URLs,
    // Docker images, shell strings), cannot start with `[`, `{`, `"`, `'`, `#`, `$`.
    let value_word = g.terminal(
        "value_word",
        value_word_pattern(b" \t\r\n[{\"'#$", b" \t\r\n$"),
        false,
    );
    g.set_token_modes(value_word, &[value_mode]);
    g.mode_action(value_mode, value_word, switch(value_rest));

    // Mode 3 (`value_rest`): subsequent words on a value line. Allows quotes/brackets/colons.
    let value_rest_word = g.terminal(
        "value_rest_word",
        value_word_pattern(b" \t\r\n#$", b" \t\r\n$"),
        false,
    );
    g.set_token_modes(value_rest_word, &[value_rest]);

    // Mode 4 (`flow_mode`): plain scalar inside `[...]` / `{...}`.
    let flow_scalar = g.terminal("flow_scalar", flow_scalar_pattern(true), true);
    g.set_token_modes(flow_scalar, &[flow_mode]);

    // Mode 5 (`flow_after_quote`): same plain scalar without leading `:` so `:"..."` and `:1`
    // after a quoted key lex `:` as `flow_colon` per YAML 1.2 Section 7.4.2.
    let flow_scalar_after_quote =
        g.terminal("flow_scalar_after_quote", flow_scalar_pattern(false), true);
    g.set_token_modes(flow_scalar_after_quote, &[flow_after_quote]);
    g.mode_action(flow_after_quote, flow_scalar_after_quote, switch(flow_mode));

    // 1-byte `$` fallback in all non-expression modes (3-byte `${{` always wins by maximal munch)
    let dollar = g.terminal("dollar", Regex::byte(b'$'), false);
    g.set_token_modes(
        dollar,
        &[
            line_start,
            line_rest,
            value_mode,
            value_rest,
            flow_mode,
            flow_after_quote,
            dquote_mode,
            squote_mode,
        ],
    );
    g.mode_action(line_start, dollar, switch(line_rest));
    g.mode_action(value_mode, dollar, switch(value_rest));
    g.mode_action(flow_after_quote, dollar, switch(flow_mode));

    // -------------------------------------------------------------------------
    // Mode 5 (`gha_expr_mode`): GitHub Actions `${{ ... }}` expression tokens
    // -------------------------------------------------------------------------
    let expr_or_op = g.terminal("||", Regex::literal("||"), false);
    let expr_and_op = g.terminal("&&", Regex::literal("&&"), false);
    let expr_eq_op = g.terminal("==", Regex::literal("=="), false);
    let expr_ne_op = g.terminal("!=", Regex::literal("!="), false);
    let expr_le_op = g.terminal("<=", Regex::literal("<="), false);
    let expr_ge_op = g.terminal(">=", Regex::literal(">="), false);
    let expr_lt_op = g.terminal("<", Regex::byte(b'<'), false);
    let expr_gt_op = g.terminal(">", Regex::byte(b'>'), false);
    let expr_not_op = g.terminal("!", Regex::byte(b'!'), false);
    let expr_minus_op = g.terminal("expr_minus", Regex::byte(b'-'), false);
    let expr_dot = g.terminal(".", Regex::byte(b'.'), false);
    let expr_star = g.terminal("wildcard", Regex::byte(b'*'), true);
    let expr_lparen = g.terminal("(", Regex::byte(b'('), false);
    let expr_rparen = g.terminal(")", Regex::byte(b')'), false);
    let expr_lbracket = g.terminal("expr_lbracket", Regex::byte(b'['), false);
    let expr_rbracket = g.terminal("expr_rbracket", Regex::byte(b']'), false);
    let expr_comma = g.terminal("expr_comma", Regex::byte(b','), false);

    let expr_boolean = g.terminal(
        "expr_boolean",
        Regex::choice([Regex::literal("true"), Regex::literal("false")]),
        true,
    );
    let expr_null = g.terminal("expr_null", Regex::literal("null"), true);

    let hex_digit = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let digit = Regex::range(b'0', b'9');
    let exponent = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
        digit.clone().one_or_more(),
    ]);
    let expr_number = g.terminal(
        "expr_number",
        Regex::choice([
            Regex::sequence([
                Regex::byte(b'0'),
                Regex::bytes(b"xX"),
                hex_digit.one_or_more(),
            ]),
            Regex::sequence([
                digit.clone().one_or_more(),
                Regex::sequence([Regex::byte(b'.'), digit.clone().one_or_more()]).optional(),
                exponent.clone().optional(),
            ]),
            Regex::sequence([
                Regex::byte(b'.'),
                digit.clone().one_or_more(),
                exponent.optional(),
            ]),
        ]),
        true,
    );

    let expr_string = g.terminal(
        "expr_string",
        Regex::sequence([
            Regex::byte(b'\''),
            Regex::choice([bytes_except(b"'"), Regex::literal("''")]).zero_or_more(),
            Regex::byte(b'\''),
        ]),
        true,
    );

    // GitHub Actions identifiers allow hyphens (e.g. `needs.build-linux.outputs.tag`)
    let expr_ident = g.terminal(
        "expr_identifier",
        Regex::sequence([
            Regex::choice([
                Regex::range(b'A', b'Z'),
                Regex::range(b'a', b'z'),
                Regex::byte(b'_'),
            ]),
            Regex::choice([
                Regex::range(b'A', b'Z'),
                Regex::range(b'a', b'z'),
                Regex::range(b'0', b'9'),
                Regex::bytes(b"_-"),
            ])
            .zero_or_more(),
        ]),
        true,
    );

    for tok in [
        expr_or_op,
        expr_and_op,
        expr_eq_op,
        expr_ne_op,
        expr_le_op,
        expr_ge_op,
        expr_lt_op,
        expr_gt_op,
        expr_not_op,
        expr_minus_op,
        expr_dot,
        expr_star,
        expr_lparen,
        expr_rparen,
        expr_lbracket,
        expr_rbracket,
        expr_comma,
        expr_boolean,
        expr_null,
        expr_number,
        expr_string,
        expr_ident,
    ] {
        g.set_token_modes(tok, &[gha_expr_mode]);
        g.mode_action(gha_expr_mode, tok, stay());
    }

    // -------------------------------------------------------------------------
    // Nonterminals
    // -------------------------------------------------------------------------
    let document = g.nonterminal("document", true);
    let newline_lines = g.nonterminal("_newline_lines", false);
    let newline_line = g.nonterminal("_newline_line", false);
    let line_body = g.nonterminal("_line_body", false);
    let document_start = g.nonterminal("document_start", true);
    let document_end = g.nonterminal("document_end", true);
    let line_content = g.nonterminal("_line_content", false);
    let block_sequence_item = g.nonterminal("block_sequence_item", true);
    let explicit_key_item = g.nonterminal("explicit_key_item", true);
    let block_mapping_pair = g.nonterminal("block_mapping_pair", true);
    let mapping_key = g.nonterminal("mapping_key", true);
    let mapping_value = g.nonterminal("mapping_value", true);
    let block_line = g.nonterminal("block_line", true);
    let block_atoms = g.nonterminal("_block_atoms", false);
    let block_atom = g.nonterminal("_block_atom", false);
    let value_atoms = g.nonterminal("_value_atoms", false);
    let value_atom = g.nonterminal("_value_atom", false);
    let block_scalar_header = g.nonterminal("block_scalar_header", true);

    let double_quoted_scalar = g.nonterminal("double_quoted_scalar", true);
    let dquote_parts = g.nonterminal("_dquote_parts", false);
    let dquote_part = g.nonterminal("_dquote_part", false);

    let single_quoted_scalar = g.nonterminal("single_quoted_scalar", true);
    let squote_parts = g.nonterminal("_squote_parts", false);
    let squote_part = g.nonterminal("_squote_part", false);

    let flow_sequence = g.nonterminal("flow_sequence", true);
    let flow_seq_entries_opt = g.nonterminal("_flow_seq_entries_opt", false);
    let flow_seq_entries = g.nonterminal("_flow_seq_entries", false);
    let flow_seq_entry = g.nonterminal("_flow_seq_entry", false);

    let flow_mapping = g.nonterminal("flow_mapping", true);
    let flow_map_entries_opt = g.nonterminal("_flow_map_entries_opt", false);
    let flow_map_entries = g.nonterminal("_flow_map_entries", false);
    let flow_map_entry = g.nonterminal("_flow_map_entry", false);

    let flow_pair = g.nonterminal("flow_pair", true);
    let flow_value = g.nonterminal("flow_value", true);
    let flow_atoms = g.nonterminal("_flow_atoms", false);
    let flow_atom = g.nonterminal("_flow_atom", false);

    let gha_expression = g.nonterminal("gha_expression", true);
    let expr = g.nonterminal("_expr", false);
    let expr_or = g.nonterminal("_expr_or", false);
    let or_expression = g.nonterminal("or_expression", true);
    let expr_and = g.nonterminal("_expr_and", false);
    let and_expression = g.nonterminal("and_expression", true);
    let expr_eq = g.nonterminal("_expr_eq", false);
    let equality_expression = g.nonterminal("equality_expression", true);
    let expr_cmp = g.nonterminal("_expr_cmp", false);
    let comparison_expression = g.nonterminal("comparison_expression", true);
    let expr_unary = g.nonterminal("_expr_unary", false);
    let unary_expression = g.nonterminal("unary_expression", true);
    let expr_postfix = g.nonterminal("_expr_postfix", false);
    let call_expression = g.nonterminal("call_expression", true);
    let argument_list = g.nonterminal("argument_list", true);
    let expr_args = g.nonterminal("_expr_args", false);
    let member_expression = g.nonterminal("member_expression", true);
    let member_name = g.nonterminal("_member_name", false);
    let index_expression = g.nonterminal("index_expression", true);
    let expr_primary = g.nonterminal("_expr_primary", false);
    let parenthesized_expression = g.nonterminal("parenthesized_expression", true);

    // -------------------------------------------------------------------------
    // Document & line structure
    // -------------------------------------------------------------------------
    g.production(document, []);
    g.production(document, [newline_lines]);
    g.production(document, [newline_lines, line_body]);
    g.production(document, [line_body]);

    g.production(newline_lines, [newline_line]);
    g.production(newline_lines, [newline_lines, newline_line]);

    g.production(newline_line, [newline]);
    g.production(newline_line, [line_body, newline]);

    g.production(line_body, [directive]);
    g.production(line_body, [document_start]);
    g.production(line_body, [document_end]);
    g.production(line_body, [line_content]);

    g.production(document_start, [doc_start]);
    g.production(document_start, [doc_start, line_content]);

    g.production(document_end, [doc_end]);

    g.production(line_content, [block_sequence_item]);
    g.production(line_content, [explicit_key_item]);
    g.production(line_content, [block_mapping_pair]);
    g.production(line_content, [block_line]);

    g.production(block_sequence_item, [seq_dash]);
    g.production(block_sequence_item, [seq_dash, line_content]);

    g.production(explicit_key_item, [question_mark]);
    g.production(explicit_key_item, [question_mark, line_content]);

    g.production(block_mapping_pair, [mapping_key, colon]);
    g.production(block_mapping_pair, [mapping_key, colon, mapping_value]);
    g.production(block_mapping_pair, [colon]);
    g.production(block_mapping_pair, [colon, mapping_value]);

    g.production(mapping_key, [block_atoms]);
    g.production(block_line, [block_atoms]);

    g.production(block_atoms, [block_atom]);
    g.production(block_atoms, [block_atoms, block_atom]);

    for atom in [
        block_word,
        rest_word,
        lone_quote,
        dollar,
        double_quoted_scalar,
        single_quoted_scalar,
        gha_expression,
        flow_sequence,
        flow_mapping,
        anchor,
        alias,
        tag,
        block_scalar_header,
    ] {
        g.production(block_atom, [atom]);
    }

    g.production(mapping_value, [value_atoms]);
    g.production(value_atoms, [value_atom]);
    g.production(value_atoms, [value_atoms, value_atom]);

    for atom in [
        block_scalar_header,
        value_word,
        value_rest_word,
        dollar,
        double_quoted_scalar,
        single_quoted_scalar,
        gha_expression,
        flow_sequence,
        flow_mapping,
        anchor,
        alias,
        tag,
    ] {
        g.production(value_atom, [atom]);
    }

    g.production(block_scalar_header, [block_scalar_1]);
    g.production(block_scalar_header, [block_scalar_2]);
    g.production(block_scalar_header, [block_scalar_3]);

    // -------------------------------------------------------------------------
    // Quoted scalars (with embedded `${{ ... }}` support)
    // -------------------------------------------------------------------------
    g.production(double_quoted_scalar, [dquote_open, dquote_close]);
    g.production(
        double_quoted_scalar,
        [dquote_open, dquote_parts, dquote_close],
    );
    g.production(double_quoted_scalar, [dquote_open_sol, dquote_close]);
    g.production(
        double_quoted_scalar,
        [dquote_open_sol, dquote_parts, dquote_close],
    );
    g.production(dquote_parts, [dquote_part]);
    g.production(dquote_parts, [dquote_parts, dquote_part]);
    g.production(dquote_part, [dquote_text]);
    g.production(dquote_part, [dquote_escape]);
    g.production(dquote_part, [dollar]);
    g.production(dquote_part, [gha_expression]);

    g.production(single_quoted_scalar, [squote_open, squote_close]);
    g.production(
        single_quoted_scalar,
        [squote_open, squote_parts, squote_close],
    );
    g.production(single_quoted_scalar, [squote_open_sol, squote_close]);
    g.production(
        single_quoted_scalar,
        [squote_open_sol, squote_parts, squote_close],
    );
    g.production(squote_parts, [squote_part]);
    g.production(squote_parts, [squote_parts, squote_part]);
    g.production(squote_part, [squote_text]);
    g.production(squote_part, [squote_escape]);
    g.production(squote_part, [dollar]);
    g.production(squote_part, [gha_expression]);

    // -------------------------------------------------------------------------
    // Flow collections (`[ ... ]` and `{ ... }`)
    // -------------------------------------------------------------------------
    g.production(
        flow_sequence,
        [flow_lbracket, flow_seq_entries_opt, flow_rbracket],
    );
    g.production(flow_seq_entries_opt, []);
    g.production(flow_seq_entries_opt, [flow_seq_entries]);
    g.production(flow_seq_entries_opt, [flow_seq_entries, flow_comma]);
    g.production(flow_seq_entries, [flow_seq_entry]);
    g.production(
        flow_seq_entries,
        [flow_seq_entries, flow_comma, flow_seq_entry],
    );
    g.production(flow_seq_entry, [flow_value]);
    g.production(flow_seq_entry, [flow_pair]);

    g.production(
        flow_mapping,
        [flow_lbrace, flow_map_entries_opt, flow_rbrace],
    );
    g.production(flow_map_entries_opt, []);
    g.production(flow_map_entries_opt, [flow_map_entries]);
    g.production(flow_map_entries_opt, [flow_map_entries, flow_comma]);
    g.production(flow_map_entries, [flow_map_entry]);
    g.production(
        flow_map_entries,
        [flow_map_entries, flow_comma, flow_map_entry],
    );
    g.production(flow_map_entry, [flow_pair]);
    g.production(flow_map_entry, [flow_value]);

    g.production(flow_pair, [flow_value, flow_colon]);
    g.production(flow_pair, [flow_value, flow_colon, flow_value]);
    g.production(flow_pair, [flow_colon]);
    g.production(flow_pair, [flow_colon, flow_value]);

    g.production(flow_value, [flow_atoms]);
    g.production(flow_atoms, [flow_atom]);
    g.production(flow_atoms, [flow_atoms, flow_atom]);
    for atom in [
        flow_scalar,
        flow_scalar_after_quote,
        dollar,
        double_quoted_scalar,
        single_quoted_scalar,
        gha_expression,
        flow_sequence,
        flow_mapping,
        anchor,
        alias,
        tag,
    ] {
        g.production(flow_atom, [atom]);
    }

    // -------------------------------------------------------------------------
    // GitHub Actions `${{ ... }}` expression grammar
    // -------------------------------------------------------------------------
    g.production(gha_expression, [gha_expr_open, expr, gha_expr_close]);
    g.production(expr, [expr_or]);

    g.production(expr_or, [expr_and]);
    g.production(expr_or, [or_expression]);
    g.production(or_expression, [expr_or, expr_or_op, expr_and]);

    g.production(expr_and, [expr_eq]);
    g.production(expr_and, [and_expression]);
    g.production(and_expression, [expr_and, expr_and_op, expr_eq]);

    g.production(expr_eq, [expr_cmp]);
    g.production(expr_eq, [equality_expression]);
    g.production(equality_expression, [expr_eq, expr_eq_op, expr_cmp]);
    g.production(equality_expression, [expr_eq, expr_ne_op, expr_cmp]);

    g.production(expr_cmp, [expr_unary]);
    g.production(expr_cmp, [comparison_expression]);
    g.production(comparison_expression, [expr_cmp, expr_lt_op, expr_unary]);
    g.production(comparison_expression, [expr_cmp, expr_le_op, expr_unary]);
    g.production(comparison_expression, [expr_cmp, expr_gt_op, expr_unary]);
    g.production(comparison_expression, [expr_cmp, expr_ge_op, expr_unary]);

    g.production(expr_unary, [expr_postfix]);
    g.production(expr_unary, [unary_expression]);
    g.production(unary_expression, [expr_not_op, expr_unary]);
    g.production(unary_expression, [expr_minus_op, expr_unary]);

    g.production(expr_postfix, [expr_primary]);
    g.production(expr_postfix, [call_expression]);
    g.production(expr_postfix, [member_expression]);
    g.production(expr_postfix, [index_expression]);

    g.production(call_expression, [expr_postfix, argument_list]);
    g.production(argument_list, [expr_lparen, expr_rparen]);
    g.production(argument_list, [expr_lparen, expr_args, expr_rparen]);
    g.production(expr_args, [expr]);
    g.production(expr_args, [expr_args, expr_comma, expr]);

    g.production(member_expression, [expr_postfix, expr_dot, member_name]);
    g.production(member_expression, [expr_postfix, expr_dot, expr_star]);
    g.production(member_name, [expr_ident]);
    g.production(member_name, [expr_boolean]);
    g.production(member_name, [expr_null]);

    g.production(
        index_expression,
        [expr_postfix, expr_lbracket, expr, expr_rbracket],
    );

    g.production(expr_primary, [parenthesized_expression]);
    g.production(expr_primary, [expr_ident]);
    g.production(expr_primary, [expr_string]);
    g.production(expr_primary, [expr_number]);
    g.production(expr_primary, [expr_boolean]);
    g.production(expr_primary, [expr_null]);

    g.production(parenthesized_expression, [expr_lparen, expr, expr_rparen]);

    g.start(document);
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
    fn flow_after_quote_mode_routes_json_like_colons() {
        let compiled = tables();
        let modes = mode_grammar();
        assert_eq!(modes.mode_count, 9);

        let names = compiled.symbol_names();
        let sym = |name: &str| -> usize {
            names
                .iter()
                .position(|s| s.as_ref() == name)
                .unwrap_or_else(|| panic!("missing symbol {name}"))
        };
        let flow_mode = 4usize;
        let flow_after_quote = 5usize;
        let dquote_mode = 7usize;
        let squote_mode = 8usize;
        let mode_count = modes.mode_count as usize;
        let term_count = compiled.as_abi().terminal_count as usize;
        let mode_actions =
            unsafe { std::slice::from_raw_parts(modes.mode_actions, mode_count * term_count) };
        let action = |mode: usize, token: &str| mode_actions[mode * term_count + sym(token)];

        let dq = action(flow_mode, "dquote_open");
        assert_eq!(dq.operation, MODE_ENTER);
        assert_eq!(
            dq.target,
            ((flow_after_quote as u32) << 16) | dquote_mode as u32
        );

        let sq = action(flow_mode, "squote_open");
        assert_eq!(sq.operation, MODE_ENTER);
        assert_eq!(
            sq.target,
            ((flow_after_quote as u32) << 16) | squote_mode as u32
        );

        for tok in [
            "flow_colon",
            ",",
            "flow_scalar_after_quote",
            "dollar",
            "anchor",
            "alias",
            "tag",
        ] {
            let act = action(flow_after_quote, tok);
            assert_eq!(act.operation, MODE_SWITCH, "expected switch for {tok}");
            assert_eq!(act.target, flow_mode as u32, "expected flow_mode for {tok}");
        }
        assert_eq!(action(flow_after_quote, "]").operation, MODE_CLOSE);
        assert_eq!(action(flow_after_quote, "}").operation, MODE_CLOSE);

        // Verify DFA maximal-munch: in `flow_after_quote`, `:` followed by `"`, `'`, or `1`
        // accepts strictly as `flow_colon` (length 1), never `flow_scalar*`.
        let abi = compiled.as_abi();
        let start_states =
            unsafe { std::slice::from_raw_parts(modes.mode_start_states, mode_count) };
        let lex_trans = unsafe {
            std::slice::from_raw_parts(abi.lex_transitions, abi.lexer_state_count as usize * 256)
        };
        let lex_accepts =
            unsafe { std::slice::from_raw_parts(abi.lex_accepts, abi.lexer_state_count as usize) };
        let lex_one = |mode: usize, input: &[u8]| -> (u32, usize) {
            let mut state = start_states[mode];
            let mut last = (ironoak_abi::NONE, 0);
            for (i, &b) in input.iter().enumerate() {
                let next = lex_trans[state as usize * 256 + b as usize];
                if next == ironoak_abi::NONE {
                    break;
                }
                state = next;
                let acc = lex_accepts[state as usize];
                if acc != ironoak_abi::NONE {
                    last = (acc, i + 1);
                }
            }
            last
        };
        let flow_colon = sym("flow_colon") as u32;
        let flow_scalar = sym("flow_scalar") as u32;
        for sample in [b":\"two\"".as_slice(), b":'two'", b":1", b"::sym"] {
            assert_eq!(
                lex_one(flow_after_quote, sample),
                (flow_colon, 1),
                "expected flow_colon for {:?}",
                std::str::from_utf8(sample)
            );
        }
        assert_eq!(lex_one(flow_mode, b":bar"), (flow_scalar, 4));
        assert_eq!(lex_one(flow_mode, b"ubuntu:22.04"), (flow_scalar, 12));
    }
}
