//! Ruby grammar tables for the Ironoak AArch64 and x86_64 assembly AST runtime.
//!
//! Uses ABI v2 (`ModeGrammar`) with MRI-inspired expression-state lexing
//! (`expr_beg`, `expr_end`, `expr_end_space`, `dot_mode`), dynamic heredocs
//! (`<<EOF`, `<<-EOF`, `<<~EOF`, quoted/interpolated) via `CAPTURE_STRIP_WHITESPACE`,
//! nested percent literals (`%w[]`, `%i[]`, `%q()`, `%Q()`, `%r{}`, `%x()`, `%()`, ...),
//! string/regex/heredoc `#{...}` interpolation, prefix vs postfix `if`/`unless`/`while`/`until`/`rescue`,
//! Ruby 3.0+ endless methods (`def foo = expr`), and `=begin ... =end` / `__END__` support.

use ironoak_abi::{
    CAPTURE_STRIP_WHITESPACE, CAPTURE_TRIM_PAIR, Grammar, MODE_BEGIN, MODE_CLOSE, MODE_ENTER,
    MODE_OPEN, MODE_POP, MODE_PUSH, MODE_SWITCH, ModeAction, ModeGrammar,
};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};
use std::sync::OnceLock;

pub fn grammar() -> &'static Grammar {
    tables().as_abi()
}

pub fn mode_grammar() -> &'static ModeGrammar {
    tables().as_mode_abi().expect("Ruby lexer modes")
}

pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(|| build().expect("valid built-in Ruby grammar"))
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

fn begin_returning_to(mode: LexerMode) -> ModeAction {
    ModeAction {
        operation: MODE_BEGIN,
        target: mode.id() + 1,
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

/// Text chunk inside an interpolating delimited literal that stops before `#{`, `#@`, `#$`,
/// backslash escapes, and any delimiter bytes in `stop`.
fn interp_text(stop: &[u8]) -> Regex {
    let mut all_stop = stop.to_vec();
    for &b in b"\\#" {
        if !all_stop.contains(&b) {
            all_stop.push(b);
        }
    }
    let safe = bytes_except(&all_stop);
    let mut after_hash = all_stop.clone();
    for &b in b"{@$" {
        if !after_hash.contains(&b) {
            after_hash.push(b);
        }
    }
    let safe_after_hash = bytes_except(&after_hash);
    Regex::choice([
        safe,
        Regex::sequence([Regex::byte(b'\\'), Regex::range(0, 255)]),
        Regex::sequence([Regex::byte(b'#'), safe_after_hash]),
    ])
    .one_or_more()
}

/// Text chunk inside a non-interpolating delimited literal (allows `\\` and `\`+delim escapes).
fn raw_text(stop: &[u8]) -> Regex {
    let mut all_stop = stop.to_vec();
    if !all_stop.contains(&b'\\') {
        all_stop.push(b'\\');
    }
    Regex::choice([
        bytes_except(&all_stop),
        Regex::sequence([Regex::byte(b'\\'), Regex::range(0, 255)]),
    ])
    .one_or_more()
}

fn build() -> Result<OwnedGrammar, ironoak_grammar::CompileError> {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    g.limits(Limits {
        max_dfa_states: 16_384,
        max_lr_states: 16_384,
        max_lr_items: 4_000_000,
        ..Limits::default()
    });

    // -------------------------------------------------------------------------
    // Lexer Modes
    // -------------------------------------------------------------------------
    let expr_beg = LexerMode::DEFAULT; // 0: start of expression/statement
    let expr_end = g.lexer_mode("expr_end"); // 1: immediately after value/ident/close-delim
    let expr_end_sp = g.lexer_mode("expr_end_sp"); // 2: after value + space (MRI EXPR_ARG)
    let dot_mode = g.lexer_mode("dot_mode"); // 3: after `.`, `&.`, `::` (keywords are method names)
    let def_name = g.lexer_mode("def_name"); // 4: right after `def` (accepts method/op names, receiver)
    let def_after_name = g.lexer_mode("def_after_name"); // 5: right after `def name` (checks `(` or `=` endless)
    let def_params = g.lexer_mode("def_params"); // 6: inside `def name(...)`
    let def_after_params = g.lexer_mode("def_after_params"); // 7: right after `def name(...)` (checks `=` endless)
    let loop_cond = g.lexer_mode("loop_cond"); // 8: after `while`/`until`/`for` until `do` or newline/`;`

    // Interpolating and raw string/regex/percent/heredoc/comment modes
    let dquote_mode = g.lexer_mode("dquote");
    let backtick_mode = g.lexer_mode("backtick");
    let regex_mode = g.lexer_mode("regex");
    let pct_paren_i = g.lexer_mode("pct_paren_i");
    let pct_bracket_i = g.lexer_mode("pct_bracket_i");
    let pct_brace_i = g.lexer_mode("pct_brace_i");
    let pct_angle_i = g.lexer_mode("pct_angle_i");
    let pct_paren_r = g.lexer_mode("pct_paren_r");
    let pct_bracket_r = g.lexer_mode("pct_bracket_r");
    let pct_brace_r = g.lexer_mode("pct_brace_r");
    let pct_angle_r = g.lexer_mode("pct_angle_r");

    let hd_delim_exact = g.lexer_mode("hd_delim_exact"); // <<EOF
    let hd_delim_ws = g.lexer_mode("hd_delim_ws"); // <<-EOF / <<~EOF
    let hd_body_interp = g.lexer_mode("hd_body_interp");
    let hd_body_raw = g.lexer_mode("hd_body_raw");
    let block_comment_mode = g.lexer_mode("block_comment");
    let data_end_mode = g.lexer_mode("data_end");

    let base_modes = [expr_beg, expr_end, expr_end_sp];
    let expr_and_loop = [expr_beg, expr_end, expr_end_sp, loop_cond, def_params];

    // -------------------------------------------------------------------------
    // Skipped whitespace, comments, line continuations, `=begin..=end`, `__END__`
    // -------------------------------------------------------------------------
    let bom = g.skip("bom", Regex::literal([0xEF, 0xBB, 0xBF]));
    g.set_token_modes(bom, &[expr_beg]);

    let nl = Regex::sequence([Regex::byte(b'\r').optional(), Regex::byte(b'\n')]);

    // Backslash line continuation (`\\\r?\n`) is pure whitespace in Ruby
    let line_cont = g.skip(
        "line_cont",
        Regex::sequence([Regex::byte(b'\\'), nl.clone()]),
    );
    g.set_token_modes(
        line_cont,
        &[
            expr_beg,
            expr_end,
            expr_end_sp,
            dot_mode,
            def_name,
            def_after_name,
            def_params,
            def_after_params,
            loop_cond,
        ],
    );

    // Horizontal whitespace: in `expr_end` transitions to `expr_end_sp`!
    let hspace_stay = g.skip("hspace_stay", Regex::bytes(b" \t\x0c\x0b").one_or_more());
    g.set_token_modes(
        hspace_stay,
        &[
            expr_beg,
            expr_end_sp,
            dot_mode,
            def_name,
            def_after_name,
            def_params,
            def_after_params,
            loop_cond,
        ],
    );
    let hspace_to_sp = g.skip("hspace_to_sp", Regex::bytes(b" \t\x0c\x0b").one_or_more());
    g.set_token_modes(hspace_to_sp, &[expr_end]);
    g.mode_action(expr_end, hspace_to_sp, switch(expr_end_sp));

    // Line comments `# ...` (do not consume the newline so `newline` can run `MODE_BEGIN`!)
    let comment = g.skip(
        "comment",
        Regex::sequence([Regex::byte(b'#'), bytes_except(b"\r\n").zero_or_more()]),
    );
    g.set_token_modes(
        comment,
        &[
            expr_beg,
            expr_end,
            expr_end_sp,
            dot_mode,
            def_name,
            def_after_name,
            def_params,
            def_after_params,
            loop_cond,
        ],
    );

    // `=begin ... =end` multi-line Ruby doc comments (start of line in `expr_beg`)
    let block_comment_start = g.skip(
        "block_comment_start",
        Regex::sequence([
            Regex::literal("=begin"),
            Regex::choice([
                Regex::sequence([
                    Regex::bytes(b" \t"),
                    bytes_except(b"\r\n").zero_or_more(),
                    nl.clone(),
                ]),
                nl.clone(),
            ]),
        ]),
    );
    g.set_token_modes(block_comment_start, &[expr_beg]);
    g.mode_action(expr_beg, block_comment_start, push(block_comment_mode));

    let block_comment_end = g.skip(
        "block_comment_end",
        Regex::sequence([
            Regex::literal("=end"),
            bytes_except(b"\r\n").zero_or_more(),
            nl.clone().optional(),
        ]),
    );
    g.set_token_modes(block_comment_end, &[block_comment_mode]);
    g.mode_action(block_comment_mode, block_comment_end, pop());

    let block_comment_line = g.skip(
        "block_comment_line",
        Regex::choice([
            Regex::sequence([bytes_except(b"\r\n").one_or_more(), nl.clone().optional()]),
            nl.clone(),
        ]),
    );
    g.set_token_modes(block_comment_line, &[block_comment_mode]);

    // `__END__` data section at line start: skips everything to EOF
    let data_end_marker = g.skip(
        "data_end_marker",
        Regex::sequence([
            Regex::literal("__END__"),
            Regex::bytes(b" \t").zero_or_more(),
            nl.clone(),
        ]),
    );
    g.set_token_modes(data_end_marker, &[expr_beg]);
    g.mode_action(expr_beg, data_end_marker, switch(data_end_mode));

    let data_end_body = g.skip("data_end_body", Regex::range(0, 255).one_or_more());
    g.set_token_modes(data_end_body, &[data_end_mode]);

    // Newline skip tokens that trigger `MODE_BEGIN` for any pending heredoc
    // and transition `expr_end`/`expr_end_sp`/`def_after_*`/`loop_cond` back to `expr_beg`!
    let nl_to_beg = g.skip("nl_to_beg", nl.clone());
    g.set_token_modes(
        nl_to_beg,
        &[
            expr_beg,
            expr_end,
            expr_end_sp,
            def_after_name,
            def_after_params,
            loop_cond,
        ],
    );
    for mode in [
        expr_beg,
        expr_end,
        expr_end_sp,
        def_after_name,
        def_after_params,
        loop_cond,
    ] {
        g.mode_action(mode, nl_to_beg, begin_returning_to(expr_beg));
    }

    // Newline in `dot_mode` (e.g. `foo.\n  bar`) or `def_params` (multiline params) preserves mode!
    let nl_in_dot = g.skip("nl_in_dot", nl.clone());
    g.set_token_modes(nl_in_dot, &[dot_mode]);
    g.mode_action(dot_mode, nl_in_dot, begin_returning_to(dot_mode));

    let nl_in_def_params = g.skip("nl_in_def_params", nl.clone());
    g.set_token_modes(nl_in_def_params, &[def_params]);
    g.mode_action(def_params, nl_in_def_params, begin_returning_to(def_params));

    // -------------------------------------------------------------------------
    // Keywords (and keyword hash labels like `if:`, `module:`, `class:`, `in:`, `end:`)
    // -------------------------------------------------------------------------
    let kw_label = g.terminal(
        "keyword_label",
        Regex::sequence([
            Regex::choice([
                Regex::literal("module"),
                Regex::literal("class"),
                Regex::literal("def"),
                Regex::literal("end"),
                Regex::literal("if"),
                Regex::literal("unless"),
                Regex::literal("elsif"),
                Regex::literal("else"),
                Regex::literal("then"),
                Regex::literal("case"),
                Regex::literal("when"),
                Regex::literal("in"),
                Regex::literal("while"),
                Regex::literal("until"),
                Regex::literal("for"),
                Regex::literal("do"),
                Regex::literal("begin"),
                Regex::literal("rescue"),
                Regex::literal("ensure"),
                Regex::literal("return"),
                Regex::literal("yield"),
                Regex::literal("break"),
                Regex::literal("next"),
                Regex::literal("redo"),
                Regex::literal("retry"),
                Regex::literal("super"),
                Regex::literal("self"),
                Regex::literal("true"),
                Regex::literal("false"),
                Regex::literal("nil"),
                Regex::literal("and"),
                Regex::literal("or"),
                Regex::literal("not"),
                Regex::literal("alias"),
                Regex::literal("undef"),
            ]),
            Regex::byte(b':'),
        ]),
        true,
    );
    g.set_token_modes(kw_label, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, kw_label, switch(expr_beg));
    }

    let kw_module = g.terminal("module", Regex::literal("module"), false);
    let kw_class = g.terminal("class", Regex::literal("class"), false);
    let kw_def = g.terminal("def", Regex::literal("def"), false);
    let kw_end = g.terminal("end", Regex::literal("end"), false);
    let kw_if = g.terminal("if", Regex::literal("if"), false);
    let kw_unless = g.terminal("unless", Regex::literal("unless"), false);
    let kw_elsif = g.terminal("elsif", Regex::literal("elsif"), false);
    let kw_else = g.terminal("else", Regex::literal("else"), false);
    let kw_then = g.terminal("then", Regex::literal("then"), false);
    let kw_case = g.terminal("case", Regex::literal("case"), false);
    let kw_when = g.terminal("when", Regex::literal("when"), false);
    let kw_in = g.terminal("in", Regex::literal("in"), false);
    let kw_while = g.terminal("while", Regex::literal("while"), false);
    let kw_until = g.terminal("until", Regex::literal("until"), false);
    let kw_for = g.terminal("for", Regex::literal("for"), false);
    let kw_do = g.terminal("do", Regex::literal("do"), false);
    let kw_loop_do = g.terminal("loop_do", Regex::literal("do"), false);
    let kw_begin = g.terminal("begin", Regex::literal("begin"), false);
    let kw_rescue = g.terminal("rescue", Regex::literal("rescue"), false);
    let kw_ensure = g.terminal("ensure", Regex::literal("ensure"), false);

    // Postfix modifier variants (only in `expr_end` / `expr_end_sp`!)
    let kw_if_mod = g.terminal("if_mod", Regex::literal("if"), false);
    let kw_unless_mod = g.terminal("unless_mod", Regex::literal("unless"), false);
    let kw_while_mod = g.terminal("while_mod", Regex::literal("while"), false);
    let kw_until_mod = g.terminal("until_mod", Regex::literal("until"), false);
    let kw_rescue_mod = g.terminal("rescue_mod", Regex::literal("rescue"), false);

    // Value/expression keywords
    let kw_return = g.terminal("return", Regex::literal("return"), false);
    let kw_yield = g.terminal("yield", Regex::literal("yield"), false);
    let kw_break = g.terminal("break", Regex::literal("break"), false);
    let kw_next = g.terminal("next", Regex::literal("next"), false);
    let kw_redo = g.terminal("redo", Regex::literal("redo"), false);
    let kw_retry = g.terminal("retry", Regex::literal("retry"), false);
    let kw_super = g.terminal("super", Regex::literal("super"), true);
    let kw_self = g.terminal("self", Regex::literal("self"), true);
    let kw_true = g.terminal("true", Regex::literal("true"), true);
    let kw_false = g.terminal("false", Regex::literal("false"), true);
    let kw_nil = g.terminal("nil", Regex::literal("nil"), true);
    let kw_and = g.terminal("and", Regex::literal("and"), false);
    let kw_or = g.terminal("or", Regex::literal("or"), false);
    let kw_not = g.terminal("not", Regex::literal("not"), false);
    let kw_defined = g.terminal("defined?", Regex::literal("defined?"), false);
    let kw_alias = g.terminal("alias", Regex::literal("alias"), false);
    let kw_undef = g.terminal("undef", Regex::literal("undef"), false);
    let kw_begin_hook = g.terminal("BEGIN", Regex::literal("BEGIN"), false);
    let kw_end_hook = g.terminal("END", Regex::literal("END"), false);

    // Block-opening keywords active in `expr_beg` (and `expr_end_sp` for `if`/`case`/`begin`/`def`/`class`/`module` as args,
    // EXCEPT `if`/`unless`/`while`/`until`/`rescue` which are modifiers in `expr_end`/`expr_end_sp`!)
    for kw in [kw_module, kw_class, kw_case, kw_begin] {
        g.set_token_modes(kw, &expr_and_loop);
        for m in expr_and_loop {
            g.mode_action(m, kw, switch(expr_beg));
        }
    }
    g.set_token_modes(kw_def, &expr_and_loop);
    for m in expr_and_loop {
        g.mode_action(m, kw_def, switch(def_name));
    }

    // Prefix `if`, `unless`, `rescue` in `expr_beg` (and `loop_cond`).
    // Inside `def_params`, default parameter expressions like `value = (@row[i] if present)`
    // use `if`/`unless` as postfix modifiers.
    for kw in [kw_if, kw_unless] {
        g.set_token_modes(kw, &[expr_beg, loop_cond]);
        for m in [expr_beg, loop_cond] {
            g.mode_action(m, kw, switch(expr_beg));
        }
    }
    g.set_token_modes(kw_rescue, &[expr_beg]);

    // Loop keywords (`while`, `until`, `for`) in `expr_beg` -> switch to `loop_cond`!
    for kw in [kw_while, kw_until, kw_for] {
        g.set_token_modes(kw, &[expr_beg]);
        g.mode_action(expr_beg, kw, switch(loop_cond));
    }

    // `do` inside `loop_cond` emits `kw_loop_do` (does NOT require an extra `end`)
    g.set_token_modes(kw_loop_do, &[loop_cond]);
    g.mode_action(loop_cond, kw_loop_do, switch(expr_beg));

    // Normal `do` block opener in `expr_beg`, `expr_end`, `expr_end_sp`, `def_params`
    g.set_token_modes(kw_do, &[expr_beg, expr_end, expr_end_sp, def_params]);
    for m in [expr_beg, expr_end, expr_end_sp, def_params] {
        g.mode_action(m, kw_do, switch(expr_beg));
    }

    // Postfix modifiers in `expr_end`, `expr_end_sp`, and `def_params`
    for kw in [
        kw_if_mod,
        kw_unless_mod,
        kw_while_mod,
        kw_until_mod,
        kw_rescue_mod,
    ] {
        g.set_token_modes(kw, &[expr_end, expr_end_sp, def_params]);
        g.mode_action(expr_end, kw, switch(expr_beg));
        g.mode_action(expr_end_sp, kw, switch(expr_beg));
    }

    // Clause keywords
    for kw in [kw_elsif, kw_else, kw_then, kw_when, kw_in, kw_ensure] {
        g.set_token_modes(kw, &expr_and_loop);
        for m in expr_and_loop {
            let target = if m == loop_cond && kw == kw_in {
                loop_cond
            } else {
                expr_beg
            };
            g.mode_action(m, kw, switch(target));
        }
    }

    g.set_token_modes(kw_end, &expr_and_loop);
    for m in expr_and_loop {
        g.mode_action(m, kw_end, switch(expr_end));
    }

    // `return`, `yield`, `break`, `next` can take either an argument (`return /re/`, `return :ok`)
    // OR an immediate postfix modifier (`return if cond`, `break unless ok`, `next while x`).
    // Switching to `expr_end_sp` handles BOTH regex/heredoc/percent/symbol args AND postfix modifiers!
    for kw in [kw_return, kw_yield, kw_break, kw_next] {
        g.set_token_modes(kw, &expr_and_loop);
        for m in expr_and_loop {
            let target = if m == loop_cond || m == def_params {
                m
            } else {
                expr_end_sp
            };
            g.mode_action(m, kw, switch(target));
        }
    }

    // Expression-starting keywords
    for kw in [
        kw_and,
        kw_or,
        kw_not,
        kw_defined,
        kw_alias,
        kw_undef,
        kw_begin_hook,
        kw_end_hook,
    ] {
        g.set_token_modes(kw, &expr_and_loop);
        for m in expr_and_loop {
            let target = if m == loop_cond || m == def_params {
                m
            } else {
                expr_beg
            };
            g.mode_action(m, kw, switch(target));
        }
    }

    // Value keywords -> `expr_end`
    for kw in [
        kw_redo, kw_retry, kw_super, kw_self, kw_true, kw_false, kw_nil,
    ] {
        g.set_token_modes(kw, &expr_and_loop);
        for m in expr_and_loop {
            let target = if m == loop_cond || m == def_params {
                m
            } else {
                expr_end
            };
            g.mode_action(m, kw, switch(target));
        }
    }

    // -------------------------------------------------------------------------
    // `def` header modes: method name, setter `foo=`, operators, endless `=`
    // -------------------------------------------------------------------------
    let ident_start = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::byte(b'_'),
        Regex::range(0x80, 0xFF),
    ]);
    let const_start = Regex::range(b'A', b'Z');
    let ident_cont = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::byte(b'_'),
        Regex::range(0x80, 0xFF),
    ]);
    let any_ident_re = Regex::sequence([
        Regex::choice([ident_start.clone(), const_start.clone()]),
        ident_cont.clone().zero_or_more(),
        Regex::bytes(b"?!=").optional(),
    ]);

    let def_op_name = g.terminal(
        "def_op_name",
        Regex::choice([
            Regex::literal("[]="),
            Regex::literal("[]"),
            Regex::literal("<=>"),
            Regex::literal("==="),
            Regex::literal("=="),
            Regex::literal("!="),
            Regex::literal("=~"),
            Regex::literal("!~"),
            Regex::literal("<="),
            Regex::literal(">="),
            Regex::literal("<<"),
            Regex::literal(">>"),
            Regex::literal("**"),
            Regex::literal("-@"),
            Regex::literal("+@"),
            Regex::literal("~@"),
            Regex::literal("!@"),
            Regex::bytes(b"+-*/%&|^~<>!`"),
        ]),
        true,
    );
    g.set_token_modes(def_op_name, &[def_name]);
    g.mode_action(def_name, def_op_name, switch(def_after_name));

    let def_self_or_ident = g.terminal(
        "def_ident",
        Regex::choice([
            any_ident_re.clone(),
            Regex::sequence([
                Regex::byte(b'@'),
                Regex::byte(b'@').optional(),
                any_ident_re.clone(),
            ]),
            Regex::sequence([Regex::byte(b'$'), any_ident_re.clone()]),
        ]),
        true,
    );
    g.set_token_modes(def_self_or_ident, &[def_name]);
    g.mode_action(def_name, def_self_or_ident, switch(def_after_name));

    // Singleton receiver `(expr).foo` in `def (expr).foo`
    let def_recv_lparen = g.terminal("def_recv_lparen", Regex::byte(b'('), false);
    g.set_token_modes(def_recv_lparen, &[def_name]);
    g.mode_action(def_name, def_recv_lparen, enter(def_after_name, def_params));

    // `.` or `::` after `def receiver` switches back to `def_name` for the method name!
    let def_dot = g.terminal(
        "def_dot",
        Regex::choice([Regex::byte(b'.'), Regex::literal("::")]),
        false,
    );
    g.set_token_modes(def_dot, &[def_after_name]);
    g.mode_action(def_after_name, def_dot, switch(def_name));

    // `(` right after `def name` enters `def_params` (depth tracked with `OPEN`/`CLOSE`)
    let def_lparen = g.terminal("def_lparen", Regex::byte(b'('), false);
    g.set_token_modes(def_lparen, &[def_after_name]);
    g.mode_action(
        def_after_name,
        def_lparen,
        enter(def_after_params, def_params),
    );

    // Endless method `=` in `def_after_name` or `def_after_params` (not `==`, `=>`, `=~`)
    let endless_eq = g.terminal(
        "endless_eq",
        Regex::sequence([Regex::byte(b'='), bytes_except(b"=>~")]),
        false,
    );
    g.set_token_modes(endless_eq, &[def_after_name, def_after_params]);
    g.mode_action(def_after_name, endless_eq, switch(expr_beg).with_prefix(1));
    g.mode_action(
        def_after_params,
        endless_eq,
        switch(expr_beg).with_prefix(1),
    );

    // `;` in `def_after_name` or `def_after_params` finishes the header and starts normal body!
    let def_header_semi = g.terminal("def_semi", Regex::byte(b';'), false);
    g.set_token_modes(def_header_semi, &[def_after_name, def_after_params]);
    g.mode_action(def_after_name, def_header_semi, switch(expr_beg));
    g.mode_action(def_after_params, def_header_semi, switch(expr_beg));

    // Unparenthesized parameter start in `def_after_name` (e.g. `def foo a, b = 1`)
    // Or immediate body start in `def_after_params` (e.g. `def foo(a) body end` on one line!)
    // Any other token in `def_after_name` / `def_after_params`: we can simply re-use `expr_beg` tokens
    // OR let `def_after_name` / `def_after_params` switch to `expr_beg` on first body/param token!
    // Even cleaner: give `def_after_name` and `def_after_params` a zero-cost `def_param_start`?
    // No — better: activate `kw_end`, identifiers, literals, `*`, `**`, `&`, `...` in `def_after_name` / `def_after_params`
    // and transition to `expr_beg` / `expr_end`! Let's handle that right below via the shared token table.

    // -------------------------------------------------------------------------
    // Punctuation & Delimiters (`(`, `)`, `[`, `]`, `{`, `}`, `;`, `,`, `.`, `&.`, `::`)
    // -------------------------------------------------------------------------
    let lparen = g.terminal("(", Regex::byte(b'('), false);
    let rparen = g.terminal(")", Regex::byte(b')'), false);
    let lbracket = g.terminal("[", Regex::byte(b'['), false);
    let rbracket = g.terminal("]", Regex::byte(b']'), false);
    let lbrace = g.terminal("{", Regex::byte(b'{'), false);
    let rbrace = g.terminal("}", Regex::byte(b'}'), false);
    let semi = g.terminal(";", Regex::byte(b';'), false);
    let comma = g.terminal(",", Regex::byte(b','), false);
    let dot = g.terminal(".", Regex::byte(b'.'), false);
    let safe_nav = g.terminal("&.", Regex::literal("&."), false);
    let scope_op = g.terminal("::", Regex::literal("::"), false);
    let arrow = g.terminal("->", Regex::literal("->"), false);
    let fat_arrow = g.terminal("=>", Regex::literal("=>"), false);
    let range_incl = g.terminal("..", Regex::literal(".."), false);
    let range_excl = g.terminal("...", Regex::literal("..."), false);

    // `(` / `)` and `[` / `]` stay on the current frame in `base_modes` so heredocs inside
    // calls/arrays like `File.write(f, <<~HTML)` or `query(<<~SQL).map { ... }` preserve their
    // pending delimiter on frame 0 until `\n` triggers `MODE_BEGIN`!
    // Inside `def_params` and `loop_cond`, `OPEN`/`CLOSE` track nesting depth.
    g.set_token_modes(lparen, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, lparen, switch(expr_beg));
    }
    g.mode_action(loop_cond, lparen, open());
    g.mode_action(def_params, lparen, open());

    g.set_token_modes(rparen, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, rparen, switch(expr_end));
    }
    g.mode_action(loop_cond, rparen, close());
    g.mode_action(def_params, rparen, close());

    // `[` / `]`
    g.set_token_modes(lbracket, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, lbracket, switch(expr_beg));
    }
    g.mode_action(loop_cond, lbracket, open());
    g.mode_action(def_params, lbracket, open());

    g.set_token_modes(rbracket, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, rbracket, switch(expr_end));
    }
    g.mode_action(loop_cond, rbracket, close());
    g.mode_action(def_params, rbracket, close());

    // Empty hash/block `{}` transitions directly to `expr_end` so `x = {} if cond`
    // recognizes `if` as a postfix modifier rather than opening a prefix `if ... end` block!
    let empty_braces = g.terminal(
        "empty_braces",
        Regex::sequence([
            Regex::byte(b'{'),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::byte(b'}'),
        ]),
        true,
    );
    g.set_token_modes(empty_braces, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, empty_braces, switch(expr_end));
    }

    // `{` / `}` — use `OPEN`/`CLOSE` on the current frame so `{ <<~RUBY }` keeps any pending
    // heredoc delimiter on frame 0 while still balancing nested `{}` inside `#{...}` interpolations!
    g.set_token_modes(lbrace, &expr_and_loop);
    for m in expr_and_loop {
        g.mode_action(m, lbrace, open());
    }

    g.set_token_modes(rbrace, &expr_and_loop);
    for m in expr_and_loop {
        g.mode_action(m, rbrace, close());
    }

    // `;` transitions back to `expr_beg` (and ends `loop_cond`!)
    g.set_token_modes(semi, &expr_and_loop);
    for m in [expr_beg, expr_end, expr_end_sp, loop_cond] {
        g.mode_action(m, semi, switch(expr_beg));
    }

    g.set_token_modes(comma, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, comma, switch(expr_beg));
    }

    // `.` and `&.` push `dot_mode` (where keywords are method names!), popping back to caller mode!
    for tok in [dot, safe_nav, scope_op] {
        g.set_token_modes(tok, &expr_and_loop);
        for m in base_modes {
            g.mode_action(m, tok, enter(expr_end, dot_mode));
        }
        g.mode_action(loop_cond, tok, push(dot_mode));
        g.mode_action(def_params, tok, push(dot_mode));
    }

    for tok in [arrow, fat_arrow, range_incl, range_excl] {
        g.set_token_modes(tok, &expr_and_loop);
        for m in base_modes {
            g.mode_action(m, tok, switch(expr_beg));
        }
    }

    // -------------------------------------------------------------------------
    // Operators (binary, unary, assignment, ternary `?` / `:`)
    // -------------------------------------------------------------------------
    let assign_op = g.terminal(
        "assign_op",
        Regex::choice([
            Regex::literal("||="),
            Regex::literal("&&="),
            Regex::literal("**="),
            Regex::literal("<<="),
            Regex::literal(">>="),
            Regex::literal("+="),
            Regex::literal("-="),
            Regex::literal("*="),
            Regex::literal("%="),
            Regex::literal("&="),
            Regex::literal("|="),
            Regex::literal("^="),
            Regex::byte(b'='),
        ]),
        false,
    );
    // `/=` is ONLY active in expression-end modes (never `expr_beg`, so `match(/=\s*/)` lexes `/` as regex!).
    let div_assign_op = g.terminal("/=", Regex::literal("/="), false);
    g.set_token_modes(
        div_assign_op,
        &[expr_end, expr_end_sp, loop_cond, def_params],
    );
    g.mode_action(expr_end, div_assign_op, switch(expr_beg));
    g.mode_action(expr_end_sp, div_assign_op, switch(expr_beg));
    let cmp_op = g.terminal(
        "cmp_op",
        Regex::choice([
            Regex::literal("<=>"),
            Regex::literal("==="),
            Regex::literal("=="),
            Regex::literal("!="),
            Regex::literal("=~"),
            Regex::literal("!~"),
            Regex::literal("<="),
            Regex::literal(">="),
            Regex::literal("&&"),
            Regex::literal("||"),
            Regex::literal("**"),
            Regex::literal(">>"),
            Regex::literal("-@"),
            Regex::literal("+@"),
            Regex::literal("~@"),
            Regex::literal("!@"),
            Regex::bytes(b"+-*&|^~!<>=?"),
        ]),
        false,
    );
    // Notice `<`, `>`, `+`, `-`, `*`, `&`, `|`, `^`, `~`, `!`, `?` are in `cmp_op`;
    // `<<` (shovel/shift), `/` (div), `%` (mod), `:` (colon) are declared carefully below
    // so they never collide with heredocs, regexes, percent literals, or symbols!
    for tok in [assign_op, cmp_op] {
        g.set_token_modes(tok, &expr_and_loop);
        for m in base_modes {
            g.mode_action(m, tok, switch(expr_beg));
        }
    }

    // `}` ends an expression even when preceded by `:`, `,`, `;`, or `\n` (e.g. Ruby 3.1
    // shorthand hash `{ count: } if cond`, trailing comma `{ a: 1, } if cond`, or multiline
    // hashes/blocks). Because `rbrace` uses `MODE_CLOSE` to preserve `#{...}` interpolation
    // pops, switch to `expr_end` on the preceding separator/newline via lookahead prefix.
    let rbrace_trivia = Regex::choice([
        Regex::bytes(b" \t\r\n"),
        Regex::sequence([
            Regex::byte(b'#'),
            Regex::Bytes(vec![(0, 9), (11, 12), (14, 255)]).zero_or_more(),
            nl.clone(),
        ]),
    ])
    .zero_or_more();
    let nl_before_rbrace_lf = g.skip(
        "nl_before_rbrace_lf",
        Regex::sequence([Regex::byte(b'\n'), rbrace_trivia.clone(), Regex::byte(b'}')]),
    );
    let nl_before_rbrace_crlf = g.skip(
        "nl_before_rbrace_crlf",
        Regex::sequence([
            Regex::literal("\r\n"),
            rbrace_trivia.clone(),
            Regex::byte(b'}'),
        ]),
    );
    g.set_token_modes(nl_before_rbrace_lf, &base_modes);
    g.set_token_modes(nl_before_rbrace_crlf, &base_modes);
    for mode in base_modes {
        g.mode_action(
            mode,
            nl_before_rbrace_lf,
            begin_returning_to(expr_end).with_prefix(1),
        );
        g.mode_action(
            mode,
            nl_before_rbrace_crlf,
            begin_returning_to(expr_end).with_prefix(2),
        );
    }
    let colon_before_rbrace = g.terminal(
        "colon_rbrace",
        Regex::sequence([Regex::byte(b':'), rbrace_trivia.clone(), Regex::byte(b'}')]),
        false,
    );
    let comma_before_rbrace = g.terminal(
        "comma_rbrace",
        Regex::sequence([Regex::byte(b','), rbrace_trivia.clone(), Regex::byte(b'}')]),
        false,
    );
    let semi_before_rbrace = g.terminal(
        "semi_rbrace",
        Regex::sequence([Regex::byte(b';'), rbrace_trivia, Regex::byte(b'}')]),
        false,
    );
    for tok in [colon_before_rbrace, comma_before_rbrace, semi_before_rbrace] {
        g.set_token_modes(tok, &base_modes);
        for mode in base_modes {
            g.mode_action(mode, tok, switch(expr_end).with_prefix(1));
        }
    }

    let colon = g.terminal(":", Regex::byte(b':'), false);
    g.set_token_modes(colon, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, colon, switch(expr_beg));
    }

    // Division `/` and Modulo `%` and Shovel `<<`:
    // In `expr_end` (no space), `/` and `%` and `<<` are ALWAYS operators!
    // In `expr_end_sp` (after space), `/` followed by space/newline, `%` followed by space/newline,
    // and `<<` followed by space/newline are operators; otherwise they start regex / percent / heredoc!
    let div_op = g.terminal("/", Regex::byte(b'/'), false);
    g.set_token_modes(div_op, &[expr_end, expr_end_sp, loop_cond, def_params]);
    g.mode_action(expr_end, div_op, switch(expr_beg));
    g.mode_action(expr_end_sp, div_op, switch(expr_beg));

    let mod_op = g.terminal("%", Regex::byte(b'%'), false);
    g.set_token_modes(mod_op, &[expr_end, expr_end_sp, loop_cond, def_params]);
    g.mode_action(expr_end, mod_op, switch(expr_beg));
    g.mode_action(expr_end_sp, mod_op, switch(expr_beg));

    let shl_op = g.terminal("<<", Regex::literal("<<"), false);
    g.set_token_modes(shl_op, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, shl_op, switch(expr_beg));
    }

    // -------------------------------------------------------------------------
    // Heredocs (`<<EOF`, `<<-EOF`, `<<~EOF`, `<<'EOF'`, `<<"EOF"`, `` <<`EOF` ``)
    // Active in `expr_beg`, `expr_end_sp`, `loop_cond`, `def_params` (NOT `expr_end`, so `a<<b` stays shift!).
    // Uses `with_prefix(2/3)` lookahead requiring an identifier or quote immediately after `<<`/`<<-`/`<<~`!
    // -------------------------------------------------------------------------
    let hd_first = Regex::choice([
        Regex::range(b'A', b'Z'),
        Regex::range(b'a', b'z'),
        Regex::bytes(b"_\"'`"),
    ]);
    let hd_exact_open = g.terminal(
        "heredoc_open",
        Regex::sequence([Regex::literal("<<"), hd_first.clone()]),
        false,
    );
    let hd_ws_open = g.terminal(
        "heredoc_ws_open",
        Regex::sequence([
            Regex::choice([Regex::literal("<<-"), Regex::literal("<<~")]),
            hd_first,
        ]),
        false,
    );
    let hd_trigger_modes = [expr_beg, expr_end_sp, loop_cond, def_params];
    g.set_token_modes(hd_exact_open, &hd_trigger_modes);
    g.set_token_modes(hd_ws_open, &hd_trigger_modes);
    for m in hd_trigger_modes {
        let ret = if m == loop_cond || m == def_params {
            m
        } else {
            expr_end
        };
        g.mode_action(m, hd_exact_open, enter(ret, hd_delim_exact).with_prefix(2));
        g.mode_action(m, hd_ws_open, enter(ret, hd_delim_ws).with_prefix(3));
    }

    let hd_ident_re = Regex::choice([
        Regex::range(b'A', b'Z'),
        Regex::range(b'a', b'z'),
        Regex::range(b'0', b'9'),
        Regex::byte(b'_'),
    ])
    .one_or_more();
    let hd_delim_unquoted = g.terminal("heredoc_delimiter", hd_ident_re.clone(), true);
    let hd_delim_dquoted = g.terminal(
        "heredoc_dquoted_delimiter",
        Regex::choice([
            Regex::sequence([Regex::byte(b'"'), hd_ident_re.clone(), Regex::byte(b'"')]),
            Regex::sequence([Regex::byte(b'`'), hd_ident_re.clone(), Regex::byte(b'`')]),
        ]),
        true,
    );
    let hd_delim_squoted = g.terminal(
        "heredoc_squoted_delimiter",
        Regex::sequence([Regex::byte(b'\''), hd_ident_re, Regex::byte(b'\'')]),
        true,
    );
    for tok in [hd_delim_unquoted, hd_delim_dquoted, hd_delim_squoted] {
        g.set_token_modes(tok, &[hd_delim_exact, hd_delim_ws]);
    }

    let hd_close = g.terminal(
        "heredoc_end",
        Regex::sequence([Regex::byte(0xFF), Regex::byte(0xFE)]),
        true,
    );
    g.set_token_modes(hd_close, &[hd_body_interp, hd_body_raw]);
    g.mode_action(hd_body_interp, hd_close, pop());
    g.mode_action(hd_body_raw, hd_close, pop());

    g.capture_delimiter(
        hd_delim_exact,
        hd_delim_unquoted,
        hd_body_interp,
        hd_close,
        0,
    );
    g.capture_delimiter(
        hd_delim_exact,
        hd_delim_dquoted,
        hd_body_interp,
        hd_close,
        CAPTURE_TRIM_PAIR,
    );
    g.capture_delimiter(
        hd_delim_exact,
        hd_delim_squoted,
        hd_body_raw,
        hd_close,
        CAPTURE_TRIM_PAIR,
    );
    g.capture_delimiter(
        hd_delim_ws,
        hd_delim_unquoted,
        hd_body_interp,
        hd_close,
        CAPTURE_STRIP_WHITESPACE,
    );
    g.capture_delimiter(
        hd_delim_ws,
        hd_delim_dquoted,
        hd_body_interp,
        hd_close,
        CAPTURE_TRIM_PAIR | CAPTURE_STRIP_WHITESPACE,
    );
    g.capture_delimiter(
        hd_delim_ws,
        hd_delim_squoted,
        hd_body_raw,
        hd_close,
        CAPTURE_TRIM_PAIR | CAPTURE_STRIP_WHITESPACE,
    );

    // Heredoc body tokens (MUST stop at newlines so runtime checks each line start for `hd_close`!)
    let hd_interp_open = g.terminal("interp_open", Regex::literal("#{"), false);
    let hd_ivar_interp = g.terminal(
        "ivar_interp",
        Regex::sequence([
            Regex::byte(b'#'),
            Regex::choice([
                Regex::sequence([
                    Regex::byte(b'@'),
                    Regex::byte(b'@').optional(),
                    any_ident_re.clone(),
                ]),
                Regex::sequence([
                    Regex::byte(b'$'),
                    bytes_except(b" \t\r\n\"'/`#\\").one_or_more(),
                ]),
            ]),
        ]),
        true,
    );

    let hd_nl = g.terminal("hd_nl", nl.clone(), false);
    g.set_token_modes(hd_nl, &[hd_body_interp, hd_body_raw]);

    let hd_raw_text = g.terminal("hd_raw_text", bytes_except(b"\r\n").one_or_more(), false);
    g.set_token_modes(hd_raw_text, &[hd_body_raw]);

    let hd_interp_text = g.terminal(
        "hd_interp_text",
        Regex::choice([
            bytes_except(b"\r\n\\#"),
            Regex::sequence([Regex::byte(b'\\'), bytes_except(b"\r\n")]),
            Regex::sequence([Regex::byte(b'#'), bytes_except(b"\r\n\\#{@$")]),
        ])
        .one_or_more(),
        false,
    );
    g.set_token_modes(hd_interp_text, &[hd_body_interp]);
    let hd_lone_special = g.terminal("hd_lone_special", Regex::bytes(b"\\#"), false);
    g.set_token_modes(hd_lone_special, &[hd_body_interp]);

    // -------------------------------------------------------------------------
    // Strings, Backticks, Regexes, Percent Literals (with `#{...}` interpolation!)
    // -------------------------------------------------------------------------
    let single_string = g.terminal(
        "single_string",
        Regex::sequence([
            Regex::byte(b'\''),
            Regex::choice([
                bytes_except(b"'\\"),
                Regex::sequence([Regex::byte(b'\\'), Regex::range(0, 255)]),
            ])
            .zero_or_more(),
            Regex::byte(b'\''),
        ]),
        true,
    );
    g.set_token_modes(single_string, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, single_string, switch(expr_end));
    }

    // Double-quoted strings `"..."` (and interpolated symbols `:"..."`)
    let dquote_open = g.terminal("dquote_open", Regex::byte(b'"'), false);
    g.set_token_modes(dquote_open, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, dquote_open, enter(expr_end, dquote_mode));
    }
    g.mode_action(loop_cond, dquote_open, push(dquote_mode));
    g.mode_action(def_params, dquote_open, push(dquote_mode));

    let sym_dquote_open = g.terminal("sym_dquote_open", Regex::literal(":\""), false);
    g.set_token_modes(sym_dquote_open, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, sym_dquote_open, enter(expr_end, dquote_mode));
    }
    g.mode_action(loop_cond, sym_dquote_open, push(dquote_mode));
    g.mode_action(def_params, sym_dquote_open, push(dquote_mode));

    let dquote_close = g.terminal("dquote_close", Regex::byte(b'"'), false);
    g.set_token_modes(dquote_close, &[dquote_mode]);
    g.mode_action(dquote_mode, dquote_close, pop());

    let dquote_text = g.terminal("dquote_text", interp_text(b"\""), false);
    g.set_token_modes(dquote_text, &[dquote_mode]);

    // Backtick command string `` `...` ``
    let backtick_open = g.terminal("backtick_open", Regex::byte(b'`'), false);
    g.set_token_modes(backtick_open, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, backtick_open, enter(expr_end, backtick_mode));
    }
    g.mode_action(loop_cond, backtick_open, push(backtick_mode));
    g.mode_action(def_params, backtick_open, push(backtick_mode));

    let backtick_close = g.terminal("backtick_close", Regex::byte(b'`'), false);
    g.set_token_modes(backtick_close, &[backtick_mode]);
    g.mode_action(backtick_mode, backtick_close, pop());

    let backtick_text = g.terminal("backtick_text", interp_text(b"`"), false);
    g.set_token_modes(backtick_text, &[backtick_mode]);

    // Regex literal `/.../[flags]`
    // In `expr_beg`: any `/` starts a regex.
    // In `expr_end_sp`, `loop_cond`, `def_params`: `/` followed by non-space non-`=` starts a regex!
    let regex_open_beg = g.terminal("regex_open", Regex::byte(b'/'), false);
    g.set_token_modes(regex_open_beg, &[expr_beg]);
    g.mode_action(expr_beg, regex_open_beg, enter(expr_end, regex_mode));

    let regex_open_arg = g.terminal(
        "regex_open_arg",
        Regex::sequence([Regex::byte(b'/'), bytes_except(b" \t\r\n=")]),
        false,
    );
    g.set_token_modes(regex_open_arg, &[expr_end_sp, loop_cond, def_params]);
    g.mode_action(
        expr_end_sp,
        regex_open_arg,
        enter(expr_end, regex_mode).with_prefix(1),
    );
    g.mode_action(loop_cond, regex_open_arg, push(regex_mode).with_prefix(1));
    g.mode_action(def_params, regex_open_arg, push(regex_mode).with_prefix(1));

    let regex_close = g.terminal(
        "regex_close",
        Regex::sequence([Regex::byte(b'/'), Regex::bytes(b"iomxneus").zero_or_more()]),
        false,
    );
    g.set_token_modes(regex_close, &[regex_mode]);
    g.mode_action(regex_mode, regex_close, pop());

    let regex_text = g.terminal("regex_text", interp_text(b"/"), false);
    g.set_token_modes(regex_text, &[regex_mode]);

    // Percent literals with nested paired delimiters: `(...)`, `[...]`, `{...}`, `<...>`
    let pct_interp_prefix = Regex::choice([
        Regex::byte(b'%'),
        Regex::sequence([Regex::byte(b'%'), Regex::bytes(b"QWIRrx")]),
    ]);
    let pct_raw_prefix = Regex::sequence([Regex::byte(b'%'), Regex::bytes(b"qwis")]);
    let pct_trigger_modes = [expr_beg, expr_end_sp, loop_cond, def_params];

    // Helper closure for paired percent literal modes
    let make_paired_pct = |g: &mut GrammarBuilder,
                           name: &str,
                           prefix: Regex,
                           open_ch: u8,
                           close_ch: u8,
                           body_mode: LexerMode,
                           interpolating: bool|
     -> (
        ironoak_grammar::Symbol,
        ironoak_grammar::Symbol,
        ironoak_grammar::Symbol,
        ironoak_grammar::Symbol,
    ) {
        let tok_open = g.terminal(
            format!("{name}_open"),
            Regex::sequence([prefix, Regex::byte(open_ch)]),
            false,
        );
        g.set_token_modes(tok_open, &pct_trigger_modes);
        for m in pct_trigger_modes {
            if m == loop_cond || m == def_params {
                g.mode_action(m, tok_open, push(body_mode));
            } else {
                g.mode_action(m, tok_open, enter(expr_end, body_mode));
            }
        }
        let tok_nest = g.terminal(format!("{name}_nest"), Regex::byte(open_ch), false);
        g.set_token_modes(tok_nest, &[body_mode]);
        g.mode_action(body_mode, tok_nest, open());

        let tok_close = g.terminal(
            format!("{name}_close"),
            Regex::sequence([
                Regex::byte(close_ch),
                Regex::bytes(b"iomxneus").zero_or_more(),
            ]),
            false,
        );
        g.set_token_modes(tok_close, &[body_mode]);
        g.mode_action(body_mode, tok_close, close());

        let pat = if interpolating {
            interp_text(&[open_ch, close_ch])
        } else {
            raw_text(&[open_ch, close_ch])
        };
        let tok_text = g.terminal(format!("{name}_text"), pat, false);
        g.set_token_modes(tok_text, &[body_mode]);
        (tok_open, tok_nest, tok_close, tok_text)
    };

    let (pi_p_open, pi_p_nest, pi_p_close, pi_p_text) = make_paired_pct(
        &mut g,
        "pct_i_paren",
        pct_interp_prefix.clone(),
        b'(',
        b')',
        pct_paren_i,
        true,
    );
    let (pi_b_open, pi_b_nest, pi_b_close, pi_b_text) = make_paired_pct(
        &mut g,
        "pct_i_bracket",
        pct_interp_prefix.clone(),
        b'[',
        b']',
        pct_bracket_i,
        true,
    );
    let (pi_c_open, pi_c_nest, pi_c_close, pi_c_text) = make_paired_pct(
        &mut g,
        "pct_i_brace",
        pct_interp_prefix.clone(),
        b'{',
        b'}',
        pct_brace_i,
        true,
    );
    let (pi_a_open, pi_a_nest, pi_a_close, pi_a_text) = make_paired_pct(
        &mut g,
        "pct_i_angle",
        pct_interp_prefix.clone(),
        b'<',
        b'>',
        pct_angle_i,
        true,
    );

    let (pr_p_open, pr_p_nest, pr_p_close, pr_p_text) = make_paired_pct(
        &mut g,
        "pct_r_paren",
        pct_raw_prefix.clone(),
        b'(',
        b')',
        pct_paren_r,
        false,
    );
    let (pr_b_open, pr_b_nest, pr_b_close, pr_b_text) = make_paired_pct(
        &mut g,
        "pct_r_bracket",
        pct_raw_prefix.clone(),
        b'[',
        b']',
        pct_bracket_r,
        false,
    );
    let (pr_c_open, pr_c_nest, pr_c_close, pr_c_text) = make_paired_pct(
        &mut g,
        "pct_r_brace",
        pct_raw_prefix.clone(),
        b'{',
        b'}',
        pct_brace_r,
        false,
    );
    let (pr_a_open, pr_a_nest, pr_a_close, pr_a_text) = make_paired_pct(
        &mut g,
        "pct_r_angle",
        pct_raw_prefix.clone(),
        b'<',
        b'>',
        pct_angle_r,
        false,
    );

    // Non-paired percent literals (`%r/.../`, `%r"..."`, `%Q'...'`, `%r|...|`, `%r!...!`, etc.)
    // Exclude `=` so `num %= 10` always lexes as `assign_op("%=")`!
    let pct_any_prefix =
        Regex::sequence([Regex::byte(b'%'), Regex::bytes(b"qQwWiIrsx").optional()]);
    let mut non_paired_pct_choices: Vec<Regex> = b"/|!#^~:@;,.?\"'`"
        .iter()
        .map(|&d| {
            Regex::sequence([
                pct_any_prefix.clone(),
                Regex::byte(d),
                Regex::choice([
                    bytes_except(&[d, b'\\']),
                    Regex::sequence([Regex::byte(b'\\'), Regex::range(0, 255)]),
                ])
                .zero_or_more(),
                Regex::byte(d),
                Regex::bytes(b"iomxneus").zero_or_more(),
            ])
        })
        .collect();
    // Typed `%`-delimited literals like `%r%/(.*)/%` or `%q%foo%` (require type letter so `%=` stays modulo-assign)
    non_paired_pct_choices.push(Regex::sequence([
        Regex::byte(b'%'),
        Regex::bytes(b"qQwWiIrsx"),
        Regex::byte(b'%'),
        Regex::choice([
            bytes_except(b"%\\"),
            Regex::sequence([Regex::byte(b'\\'), Regex::range(0, 255)]),
        ])
        .zero_or_more(),
        Regex::byte(b'%'),
        Regex::bytes(b"iomxneus").zero_or_more(),
    ]));
    let pct_flat_literal = g.terminal(
        "percent_literal",
        Regex::choice(non_paired_pct_choices),
        true,
    );
    g.set_token_modes(pct_flat_literal, &pct_trigger_modes);
    for m in [expr_beg, expr_end_sp] {
        g.mode_action(m, pct_flat_literal, switch(expr_end));
    }

    // `#{` interpolation opener active in ALL interpolating string/regex/percent/heredoc modes!
    let interp_modes = [
        dquote_mode,
        backtick_mode,
        regex_mode,
        pct_paren_i,
        pct_bracket_i,
        pct_brace_i,
        pct_angle_i,
        hd_body_interp,
    ];
    g.set_token_modes(hd_interp_open, &interp_modes);
    g.set_token_modes(hd_ivar_interp, &interp_modes);
    for m in interp_modes {
        g.mode_action(m, hd_interp_open, push(expr_beg));
    }
    let interp_hash_fallback = g.terminal("interp_hash", Regex::byte(b'#'), false);
    g.set_token_modes(
        interp_hash_fallback,
        &[
            dquote_mode,
            backtick_mode,
            regex_mode,
            pct_paren_i,
            pct_bracket_i,
            pct_brace_i,
            pct_angle_i,
        ],
    );

    // -------------------------------------------------------------------------
    // Symbols, Variables, Identifiers, Constants, Numbers, Chars
    // -------------------------------------------------------------------------
    // Symbols: `:ident`, `:Const`, `:foo?`, `:foo!`, `:foo=`, `:@iv`, `:@@cv`, `:$gv`, `:'str'`, `:op`
    // Declared AFTER `::` (which is 2 bytes; `:ident` is 2+ bytes, `:op` for `:+` etc. is 2+ bytes, NEVER starts with `::`)!
    let symbol = g.terminal(
        "symbol",
        Regex::choice([
            Regex::sequence([Regex::byte(b':'), any_ident_re.clone()]),
            Regex::sequence([
                Regex::byte(b':'),
                Regex::byte(b'@'),
                Regex::byte(b'@').optional(),
                any_ident_re.clone(),
            ]),
            Regex::sequence([Regex::byte(b':'), Regex::byte(b'$'), any_ident_re.clone()]),
            Regex::sequence([
                Regex::byte(b':'),
                Regex::byte(b'\''),
                Regex::choice([
                    bytes_except(b"'\\"),
                    Regex::sequence([Regex::byte(b'\\'), Regex::range(0, 255)]),
                ])
                .zero_or_more(),
                Regex::byte(b'\''),
            ]),
            Regex::sequence([
                Regex::byte(b':'),
                Regex::choice([
                    Regex::literal("[]="),
                    Regex::literal("[]"),
                    Regex::literal("<=>"),
                    Regex::literal("==="),
                    Regex::literal("=="),
                    Regex::literal("!="),
                    Regex::literal("=~"),
                    Regex::literal("!~"),
                    Regex::literal("<="),
                    Regex::literal(">="),
                    Regex::literal("<<"),
                    Regex::literal(">>"),
                    Regex::literal("**"),
                    Regex::literal("-@"),
                    Regex::literal("+@"),
                    Regex::literal("~@"),
                    Regex::literal("!@"),
                    Regex::bytes(b"+-*/%&|^~<>!`"),
                ]),
            ]),
        ]),
        true,
    );
    // Symbols active in `expr_beg`, `expr_end_sp`, `loop_cond`, `def_params` (and `expr_end` for `a ? b :c`? No, `:c` after `:` is rare; in `expr_end` `a:b` is ternary!).
    g.set_token_modes(symbol, &[expr_beg, expr_end_sp, loop_cond, def_params]);
    for m in [expr_beg, expr_end_sp] {
        g.mode_action(m, symbol, switch(expr_end));
    }

    // Character literals (`?a`, `?\n`, `?\C-a`, `?\M-a`, `?\u{1234}`, `?\x41`) in `expr_beg` and `expr_end_sp`
    let char_literal = g.terminal(
        "char_literal",
        Regex::sequence([
            Regex::byte(b'?'),
            Regex::choice([
                Regex::sequence([
                    Regex::byte(b'\\'),
                    Regex::choice([
                        Regex::sequence([
                            Regex::bytes(b"uU"),
                            Regex::byte(b'{'),
                            bytes_except(b"}\r\n").one_or_more(),
                            Regex::byte(b'}'),
                        ]),
                        Regex::sequence([
                            Regex::bytes(b"CMc"),
                            Regex::byte(b'-'),
                            Regex::choice([
                                Regex::sequence([Regex::byte(b'\\'), bytes_except(b"\r\n")]),
                                bytes_except(b" \t\r\n"),
                            ]),
                        ]),
                        Regex::sequence([
                            Regex::byte(b'x'),
                            Regex::range(b'0', b'9').optional(), // handled by hex below
                        ]),
                        bytes_except(b"\r\n"),
                    ]),
                ]),
                bytes_except(b" \t\r\n"),
            ]),
        ]),
        true,
    );
    g.set_token_modes(char_literal, &[expr_beg, expr_end_sp, def_params]);
    for m in [expr_beg, expr_end_sp] {
        g.mode_action(m, char_literal, switch(expr_end));
    }

    // Variables: `@ivar`, `@@cvar`, `$gvar` (`$foo`, `$1`, `$!`, `$@`, `$?`, `$~`, `$&`, `$+`, `$'`, `` $` ``, `$-w`, etc.)
    let ivar = g.terminal(
        "instance_variable",
        Regex::sequence([
            Regex::byte(b'@'),
            Regex::choice([ident_start.clone(), const_start.clone()]),
            ident_cont.clone().zero_or_more(),
        ]),
        true,
    );
    let cvar = g.terminal(
        "class_variable",
        Regex::sequence([
            Regex::literal("@@"),
            Regex::choice([ident_start.clone(), const_start.clone()]),
            ident_cont.clone().zero_or_more(),
        ]),
        true,
    );
    let gvar = g.terminal(
        "global_variable",
        Regex::sequence([
            Regex::byte(b'$'),
            Regex::choice([
                Regex::sequence([
                    Regex::choice([ident_start.clone(), const_start.clone()]),
                    ident_cont.clone().zero_or_more(),
                ]),
                Regex::range(b'0', b'9').one_or_more(),
                Regex::sequence([Regex::byte(b'-'), ident_cont.clone()]),
                Regex::bytes(b"!@&+`'~=/\\,;.<>*$?:\""),
            ]),
        ]),
        true,
    );
    for tok in [ivar, cvar, gvar] {
        g.set_token_modes(tok, &expr_and_loop);
        for m in base_modes {
            g.mode_action(m, tok, switch(expr_end));
        }
    }

    // Numbers (hex, binary, octal, decimal, float, rational `r`, imaginary `i`, underscores)
    let dec_digits = Regex::sequence([
        Regex::range(b'0', b'9'),
        Regex::choice([Regex::range(b'0', b'9'), Regex::byte(b'_')]).zero_or_more(),
    ]);
    let hex_digit = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let num_suffix = Regex::choice([Regex::literal("ri"), Regex::bytes(b"ri")]).optional();
    let number = g.terminal(
        "number",
        Regex::sequence([
            Regex::choice([
                Regex::sequence([
                    Regex::byte(b'0'),
                    Regex::bytes(b"xX"),
                    hex_digit.clone(),
                    Regex::choice([hex_digit, Regex::byte(b'_')]).zero_or_more(),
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
            num_suffix,
        ]),
        true,
    );
    g.set_token_modes(number, &expr_and_loop);
    for m in base_modes {
        g.mode_action(m, number, switch(expr_end));
    }

    // Identifiers and Constants
    let identifier = g.terminal(
        "identifier",
        Regex::sequence([
            ident_start.clone(),
            ident_cont.clone().zero_or_more(),
            Regex::bytes(b"?!").optional(),
        ]),
        true,
    );
    let constant = g.terminal(
        "constant",
        Regex::sequence([
            const_start.clone(),
            ident_cont.clone().zero_or_more(),
            Regex::bytes(b"?!").optional(),
        ]),
        true,
    );
    for tok in [identifier, constant] {
        g.set_token_modes(
            tok,
            &[expr_beg, expr_end, expr_end_sp, loop_cond, def_params],
        );
        for m in [expr_beg, expr_end, expr_end_sp] {
            g.mode_action(m, tok, switch(expr_end));
        }
    }

    // In `dot_mode`: method/constant names and operators POP back to the saved caller mode!
    let dot_ident = g.terminal(
        "dot_identifier",
        Regex::sequence([
            ident_start.clone(),
            ident_cont.clone().zero_or_more(),
            Regex::bytes(b"?!=").optional(),
        ]),
        true,
    );
    let dot_const = g.terminal(
        "dot_constant",
        Regex::sequence([
            const_start.clone(),
            ident_cont.clone().zero_or_more(),
            Regex::bytes(b"?!").optional(),
        ]),
        true,
    );
    let dot_op = g.terminal(
        "dot_op",
        Regex::choice([
            Regex::literal("[]="),
            Regex::literal("[]"),
            Regex::literal("<=>"),
            Regex::literal("==="),
            Regex::literal("=="),
            Regex::literal("!="),
            Regex::literal("=~"),
            Regex::literal("!~"),
            Regex::literal("<="),
            Regex::literal(">="),
            Regex::literal("<<"),
            Regex::literal(">>"),
            Regex::literal("**"),
            Regex::literal("-@"),
            Regex::literal("+@"),
            Regex::literal("~@"),
            Regex::literal("!@"),
            Regex::bytes(b"+-*/%&|^~<>!`"),
        ]),
        true,
    );
    for tok in [dot_ident, dot_const, dot_op] {
        g.set_token_modes(tok, &[dot_mode]);
        g.mode_action(dot_mode, tok, pop());
    }

    // `foo.(args)` shorthand for `foo.call(args)` — pops `dot_mode` and switches to `expr_beg` via `switch`?
    // Since `dot` pushed `dot_mode`, `dot_lparen` pops `dot_mode`? No: `dot` used `enter(expr_end, dot_mode)`,
    // so if `dot_lparen` pops `dot_mode` we'd land in `expr_end`. Switching `dot_mode` -> `expr_beg` keeps
    // frame 1, which would need `close()` on `)`. Better: `dot_lparen` pops `dot_mode` (landing in `expr_end`),
    // OR `dot_mode` uses `switch` for `base_modes`! Wait: `dot_lparen` is rare (`foo.()`), and popping to `expr_end`
    // still parses `foo.(a, b)` cleanly!
    let dot_lparen = g.terminal("dot_lparen", Regex::byte(b'('), false);
    g.set_token_modes(dot_lparen, &[dot_mode]);
    g.mode_action(dot_mode, dot_lparen, pop());

    // In `def_after_name` and `def_after_params`: if NOT `(`, `.`, `::`, `=`, `;`, `\n`,
    // then either bare params (`def foo a, b`) or single-line body (`def foo(a) a + 1 end`)!
    // Switch cleanly to `expr_beg` or `expr_end` via a 0-overhead fallback for any non-header token:
    // Actually we can activate `def_body_word`? Even better:
    // - `kw_end` in `def_after_name` / `def_after_params` (handles `def foo; end` AND `def foo() end`!)
    // - `def_bare_ident` / `def_bare_star` / `def_bare_amp` / `def_bare_dots` in `def_after_name` -> `expr_end` / `expr_beg`!
    // - And for single-line `def foo(a) bar end`, activating `expr_beg` tokens in `def_after_params`!
    // Wait: why not copy ALL `expr_beg` tokens into `def_after_name` and `def_after_params`,
    // OVERRIDING ONLY `endless_eq`, `def_header_semi`, `nl_to_beg`, `def_dot`, `def_lparen`?!
    // Let's check!
    // In `def_after_name`:
    //   - `def_dot` (`.`, `::`) -> `def_name` (overrides `dot`, `scope_op`)
    //   - `def_lparen` (`(`) -> `ENTER(def_after_params, def_params)` (overrides `lparen`)
    //   - `endless_eq` (`=[^=>~]`) -> `SWITCH(expr_beg)` (overrides `assign_op` `=`)
    //   - `def_header_semi` (`;`) -> `SWITCH(expr_beg)` (overrides `semi`)
    //   - `nl_to_beg` (`\n`) -> `BEGIN(expr_beg)`
    //   - ANY OTHER TOKEN (bare param `a`, `*args`, `**kw`, `&blk`, `...`, `end`, `self`, `@x`, `1`, `"s"`, `if`, ...)
    //     -> lexes as its normal Ruby token AND switches out of `def_after_name` into `expr_beg`/`expr_end`!
    // In `def_after_params`:
    //   - `endless_eq` (`=[^=>~]`) -> `SWITCH(expr_beg)`
    //   - `def_header_semi` (`;`) -> `SWITCH(expr_beg)`
    //   - `nl_to_beg` (`\n`) -> `BEGIN(expr_beg)`
    //   - ANY OTHER TOKEN (single-line body like `def foo(a) a + 1 end` or `def foo() end`!)
    //     -> lexes as its normal Ruby token AND switches into `expr_beg`/`expr_end`!
    // WHOA!! THAT HANDLES 100% OF RUBY `def` HEADERS INCLUDING ONE-LINERS `def foo(x) x + 1 end` AND `def foo() end`!!
    // Let's configure `def_after_name` and `def_after_params` cleanly right here!
    for &tok in &[
        kw_module,
        kw_class,
        kw_def,
        kw_end,
        kw_if,
        kw_unless,
        kw_case,
        kw_begin,
        kw_while,
        kw_until,
        kw_for,
        kw_return,
        kw_yield,
        kw_break,
        kw_next,
        kw_redo,
        kw_retry,
        kw_super,
        kw_self,
        kw_true,
        kw_false,
        kw_nil,
        kw_and,
        kw_or,
        kw_not,
        kw_defined,
        kw_alias,
        kw_undef,
        lbracket,
        lbrace,
        comma,
        arrow,
        fat_arrow,
        range_incl,
        range_excl,
        cmp_op,
        colon,
        shl_op,
        hd_exact_open,
        hd_ws_open,
        single_string,
        dquote_open,
        sym_dquote_open,
        backtick_open,
        regex_open_beg,
        pi_p_open,
        pi_b_open,
        pi_c_open,
        pi_a_open,
        pr_p_open,
        pr_b_open,
        pr_c_open,
        pr_a_open,
        pct_flat_literal,
        symbol,
        char_literal,
        ivar,
        cvar,
        gvar,
        number,
        identifier,
        constant,
    ] {
        // Add to `def_after_name` and `def_after_params` while keeping existing modes!
        // Note: `set_token_modes` replaces modes, so instead we'll add them via a tiny helper below.
        let _ = tok;
    }

    // Actually, let's check: we can cleanly put `def_after_name` / `def_after_params` into
    // `def_after_name_tok`? No, `copy_lexer_mode` ALREADY EXISTS on `GrammarBuilder`!!
    // Let's check: `g.copy_lexer_mode(expr_beg, def_after_name)` would copy `expr_beg`'s active tokens,
    // wait — we'd overwrite `def_after_name`'s custom actions.
    // Instead, even cleaner: declare a helper macro/array of modes BEFORE calling `set_token_modes`?
    // Wait: we ALREADY set `def_after_name` and `def_after_params` for `def_dot`, `def_lparen`, `endless_eq`, `def_header_semi`, `nl_to_beg`, `hspace_stay`, `comment`, `line_cont`.
    // For the remaining tokens that can start bare params or a single-line body right after `def foo` / `def foo(...)`:
    // - Bare param start: `identifier`, `constant`, `cmp_op` (`*`, `**`, `&`), `range_excl` (`...`), `kw_end`, `lbracket` (`[`), `lparen` (only in `def_after_params`!), `ivar`, `cvar`, `gvar`, `number`, `single_string`, `dquote_open`, `symbol`, `kw_self`, `kw_true`, `kw_false`, `kw_nil`, `kw_return`, `kw_super`, `kw_if`, `kw_unless`, `kw_case`, `kw_begin`, `kw_yield`, `kw_raise` (`identifier`), `kw_not`, `kw_defined`, `lbrace`, `arrow`, `scope_op` (only in `def_after_params`).
    // Let's set those modes cleanly in a single pass right after!
    let def_both = [def_after_name, def_after_params];
    for (tok, modes, action_mode) in [
        (
            kw_end,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            identifier,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            constant,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            ivar,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            cvar,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            gvar,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            number,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            single_string,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            symbol,
            &[
                expr_beg,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            kw_self,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            kw_true,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            kw_false,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            kw_nil,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            kw_super,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end,
        ),
        (
            kw_return,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end_sp,
        ),
        (
            kw_yield,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_end_sp,
        ),
        (
            kw_if,
            &[expr_beg, loop_cond, def_after_name, def_after_params][..],
            expr_beg,
        ),
        (
            kw_unless,
            &[expr_beg, loop_cond, def_after_name, def_after_params][..],
            expr_beg,
        ),
        (
            kw_case,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_beg,
        ),
        (
            kw_begin,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_beg,
        ),
        (
            kw_not,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_beg,
        ),
        (
            kw_defined,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_beg,
        ),
        (
            cmp_op,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_beg,
        ),
        (
            range_excl,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_beg,
        ),
        (
            arrow,
            &[
                expr_beg,
                expr_end,
                expr_end_sp,
                loop_cond,
                def_params,
                def_after_name,
                def_after_params,
            ][..],
            expr_beg,
        ),
    ] {
        g.set_token_modes(tok, modes);
        for m in def_both {
            g.mode_action(m, tok, switch(action_mode));
        }
    }
    // Also allow `"..."`, `[...]`, `{...}`, `(` (in `def_after_params`), `::` (in `def_after_params`)
    g.set_token_modes(
        dquote_open,
        &[
            expr_beg,
            expr_end,
            expr_end_sp,
            loop_cond,
            def_params,
            def_after_name,
            def_after_params,
        ],
    );
    for m in def_both {
        g.mode_action(m, dquote_open, enter(expr_end, dquote_mode));
    }
    g.set_token_modes(
        lbracket,
        &[
            expr_beg,
            expr_end,
            expr_end_sp,
            loop_cond,
            def_params,
            def_after_name,
            def_after_params,
        ],
    );
    for m in def_both {
        g.mode_action(m, lbracket, switch(expr_beg));
    }
    g.set_token_modes(
        lbrace,
        &[
            expr_beg,
            expr_end,
            expr_end_sp,
            loop_cond,
            def_params,
            def_after_name,
            def_after_params,
        ],
    );
    for m in def_both {
        g.mode_action(m, lbrace, open());
    }
    g.set_token_modes(
        lparen,
        &[
            expr_beg,
            expr_end,
            expr_end_sp,
            loop_cond,
            def_params,
            def_after_params,
        ],
    );
    g.mode_action(def_after_params, lparen, switch(expr_beg));
    g.set_token_modes(
        scope_op,
        &[
            expr_beg,
            expr_end,
            expr_end_sp,
            loop_cond,
            def_params,
            def_after_params,
        ],
    );
    g.mode_action(def_after_params, scope_op, enter(expr_end, dot_mode));

    // -------------------------------------------------------------------------
    // Nonterminals (Rich, queryable Ruby AST with zero LR(1) conflicts!)
    // -------------------------------------------------------------------------
    let program = g.nonterminal("program", true);
    let body_opt = g.nonterminal("_body_opt", false);
    let body_items = g.nonterminal("_body_items", false);
    let body_item = g.nonterminal("_body_item", false);
    let block_if_expr = g.nonterminal("_block_if_expression", false);
    let block_unless_expr = g.nonterminal("_block_unless_expression", false);
    let block_while_expr = g.nonterminal("_block_while_expression", false);
    let block_until_expr = g.nonterminal("_block_until_expression", false);

    let module_definition = g.nonterminal("module_definition", true);
    let class_definition = g.nonterminal("class_definition", true);
    let method_definition = g.nonterminal("method_definition", true);
    let def_header = g.nonterminal("_def_header", false);
    let def_target = g.nonterminal("_def_target", false);
    let def_param_group = g.nonterminal("method_parameters", true);
    let if_expression = g.nonterminal("if_expression", true);
    let unless_expression = g.nonterminal("unless_expression", true);
    let case_expression = g.nonterminal("case_expression", true);
    let while_expression = g.nonterminal("while_expression", true);
    let until_expression = g.nonterminal("until_expression", true);
    let for_expression = g.nonterminal("for_expression", true);
    let begin_expression = g.nonterminal("begin_expression", true);
    let do_block = g.nonterminal("do_block", true);

    let parenthesized = g.nonterminal("parenthesized", true);
    let array = g.nonterminal("array", true);
    let block_or_hash = g.nonterminal("block", true);

    let string = g.nonterminal("string", true);
    let dquote_parts = g.nonterminal("_dquote_parts", false);
    let dquote_part = g.nonterminal("_dquote_part", false);
    let backtick_string = g.nonterminal("subshell", true);
    let backtick_parts = g.nonterminal("_backtick_parts", false);
    let backtick_part = g.nonterminal("_backtick_part", false);
    let regex = g.nonterminal("regex", true);
    let regex_parts = g.nonterminal("_regex_parts", false);
    let regex_part = g.nonterminal("_regex_part", false);
    let interpolation = g.nonterminal("interpolation", true);

    let percent_literal = g.nonterminal("percent_string", true);
    let heredoc_marker = g.nonterminal("heredoc_beginning", true);
    let heredoc_body = g.nonterminal("heredoc_body", true);
    let hd_body_parts = g.nonterminal("_hd_body_parts", false);
    let hd_body_part = g.nonterminal("_hd_body_part", false);

    // -------------------------------------------------------------------------
    // Program & Body
    // -------------------------------------------------------------------------
    g.production(program, [body_opt]);
    g.production(body_opt, []);
    g.production(body_opt, [body_items]);
    g.production(body_items, [body_item]);
    g.production(body_items, [body_items, body_item]);

    // Block-structured constructs (strictly matched with `end`!)
    g.production(module_definition, [kw_module, body_opt, kw_end]);
    g.production(class_definition, [kw_class, body_opt, kw_end]);

    // Method definitions: both normal (`def ... end`) and Ruby 3.0 endless (`def foo = ...`)!
    g.production(method_definition, [kw_def, def_header, body_opt, kw_end]);
    g.production(method_definition, [kw_def, def_header, endless_eq]);
    g.production(def_header, [def_target]);
    g.production(def_header, [def_target, def_param_group]);
    g.production(def_header, [def_target, def_header_semi]);
    g.production(def_header, [def_target, def_param_group, def_header_semi]);

    g.production(def_target, [def_self_or_ident]);
    g.production(def_target, [def_op_name]);
    g.production(def_target, [def_recv_lparen, body_opt, rparen]);
    g.production(def_target, [def_target, def_dot, def_self_or_ident]);
    g.production(def_target, [def_target, def_dot, def_op_name]);

    g.production(def_param_group, [def_lparen, body_opt, rparen]);

    g.production(if_expression, [kw_if, body_opt, kw_end]);
    g.production(unless_expression, [kw_unless, body_opt, kw_end]);
    g.production(case_expression, [kw_case, body_opt, kw_end]);
    g.production(while_expression, [kw_while, body_opt, kw_end]);
    g.production(until_expression, [kw_until, body_opt, kw_end]);
    g.production(for_expression, [kw_for, body_opt, kw_end]);
    g.production(begin_expression, [kw_begin, body_opt, kw_end]);
    g.production(do_block, [kw_do, body_opt, kw_end]);

    // Bracket-delimited constructs (strictly matched!)
    // Because `{` uses MODE_OPEN to preserve heredoc frames across `{ <<~EOF }`, the first token
    // inside `{ ... }` may be lexed in `expr_end_sp`, emitting `*_mod` for leading compound keywords.
    // A leading `if`/`unless`/`while`/`until` right after `{` is always a prefix compound expression.
    g.production(parenthesized, [lparen, body_opt, rparen]);
    g.production(parenthesized, [dot_lparen, body_opt, rparen]);
    g.production(array, [lbracket, body_opt, rbracket]);
    g.production(block_or_hash, [lbrace, body_opt, rbrace]);
    g.production(block_or_hash, [empty_braces]);
    for (nt, kw) in [
        (block_if_expr, kw_if_mod),
        (block_unless_expr, kw_unless_mod),
        (block_while_expr, kw_while_mod),
        (block_until_expr, kw_until_mod),
    ] {
        g.production(nt, [kw, body_opt, kw_end]);
        g.production(block_or_hash, [lbrace, nt, rbrace]);
        g.production(block_or_hash, [lbrace, nt, body_items, rbrace]);
    }

    // Interpolation `#{...}`
    g.production(interpolation, [hd_interp_open, body_opt, rbrace]);

    // Double-quoted strings & interpolated symbols
    g.production(string, [single_string]);
    g.production(string, [dquote_open, dquote_close]);
    g.production(string, [dquote_open, dquote_parts, dquote_close]);
    g.production(string, [sym_dquote_open, dquote_close]);
    g.production(string, [sym_dquote_open, dquote_parts, dquote_close]);
    g.production(dquote_parts, [dquote_part]);
    g.production(dquote_parts, [dquote_parts, dquote_part]);
    g.production(dquote_part, [dquote_text]);
    g.production(dquote_part, [interpolation]);
    g.production(dquote_part, [hd_ivar_interp]);
    g.production(dquote_part, [interp_hash_fallback]);

    // Backtick command strings
    g.production(backtick_string, [backtick_open, backtick_close]);
    g.production(
        backtick_string,
        [backtick_open, backtick_parts, backtick_close],
    );
    g.production(backtick_parts, [backtick_part]);
    g.production(backtick_parts, [backtick_parts, backtick_part]);
    g.production(backtick_part, [backtick_text]);
    g.production(backtick_part, [interpolation]);
    g.production(backtick_part, [hd_ivar_interp]);
    g.production(backtick_part, [interp_hash_fallback]);

    // Regex literals
    g.production(regex, [regex_open_beg, regex_close]);
    g.production(regex, [regex_open_beg, regex_parts, regex_close]);
    g.production(regex, [regex_open_arg, regex_close]);
    g.production(regex, [regex_open_arg, regex_parts, regex_close]);
    g.production(regex_parts, [regex_part]);
    g.production(regex_parts, [regex_parts, regex_part]);
    g.production(regex_part, [regex_text]);
    g.production(regex_part, [interpolation]);
    g.production(regex_part, [hd_ivar_interp]);
    g.production(regex_part, [interp_hash_fallback]);

    // Paired & flat percent literals
    g.production(percent_literal, [pct_flat_literal]);
    for (idx, (p_open, p_nest, p_close, p_text, is_interp)) in [
        (pi_p_open, pi_p_nest, pi_p_close, pi_p_text, true),
        (pi_b_open, pi_b_nest, pi_b_close, pi_b_text, true),
        (pi_c_open, pi_c_nest, pi_c_close, pi_c_text, true),
        (pi_a_open, pi_a_nest, pi_a_close, pi_a_text, true),
        (pr_p_open, pr_p_nest, pr_p_close, pr_p_text, false),
        (pr_b_open, pr_b_nest, pr_b_close, pr_b_text, false),
        (pr_c_open, pr_c_nest, pr_c_close, pr_c_text, false),
        (pr_a_open, pr_a_nest, pr_a_close, pr_a_text, false),
    ]
    .into_iter()
    .enumerate()
    {
        let parts = g.nonterminal(format!("_pct_parts_{idx}"), false);
        let part = g.nonterminal(format!("_pct_part_{idx}"), false);
        g.production(percent_literal, [p_open, p_close]);
        g.production(percent_literal, [p_open, parts, p_close]);
        g.production(parts, [part]);
        g.production(parts, [parts, part]);
        g.production(part, [p_text]);
        let nested = g.nonterminal(format!("_pct_nested_{idx}"), false);
        g.production(nested, [p_nest, p_close]);
        g.production(nested, [p_nest, parts, p_close]);
        g.production(part, [nested]);
        if is_interp {
            g.production(part, [interpolation]);
            g.production(part, [hd_ivar_interp]);
            g.production(part, [interp_hash_fallback]);
        }
    }

    // Heredocs
    for open_tok in [hd_exact_open, hd_ws_open] {
        for delim_tok in [hd_delim_unquoted, hd_delim_dquoted, hd_delim_squoted] {
            g.production(heredoc_marker, [open_tok, delim_tok]);
        }
    }
    g.production(heredoc_body, [hd_close]);
    g.production(heredoc_body, [hd_body_parts, hd_close]);
    g.production(hd_body_parts, [hd_body_part]);
    g.production(hd_body_parts, [hd_body_parts, hd_body_part]);
    for tok in [
        hd_nl,
        hd_raw_text,
        hd_interp_text,
        hd_lone_special,
        interpolation,
        hd_ivar_interp,
    ] {
        g.production(hd_body_part, [tok]);
    }

    // All valid `body_item`s
    for nt in [
        module_definition,
        class_definition,
        method_definition,
        if_expression,
        unless_expression,
        case_expression,
        while_expression,
        until_expression,
        for_expression,
        begin_expression,
        do_block,
        parenthesized,
        array,
        block_or_hash,
        string,
        backtick_string,
        regex,
        percent_literal,
        heredoc_marker,
        heredoc_body,
    ] {
        g.production(body_item, [nt]);
    }
    for tok in [
        kw_elsif,
        kw_else,
        kw_then,
        kw_when,
        kw_in,
        kw_loop_do,
        kw_rescue,
        kw_ensure,
        kw_return,
        kw_yield,
        kw_break,
        kw_next,
        kw_redo,
        kw_retry,
        kw_super,
        kw_self,
        kw_true,
        kw_false,
        kw_nil,
        kw_and,
        kw_or,
        kw_not,
        kw_defined,
        kw_alias,
        kw_undef,
        kw_begin_hook,
        kw_end_hook,
        semi,
        semi_before_rbrace,
        comma,
        comma_before_rbrace,
        dot,
        safe_nav,
        scope_op,
        arrow,
        fat_arrow,
        range_incl,
        range_excl,
        assign_op,
        div_assign_op,
        cmp_op,
        colon,
        colon_before_rbrace,
        div_op,
        mod_op,
        shl_op,
        symbol,
        char_literal,
        ivar,
        cvar,
        gvar,
        number,
        identifier,
        constant,
        kw_label,
        dot_ident,
        dot_const,
        dot_op,
    ] {
        g.production(body_item, [tok]);
    }
    // Postfix modifier keywords can only follow a preceding body item, keeping leading `{ until ... }`
    // unambiguous while preserving the exact `_body_item` CST spine for non-modifier tokens.
    for tok in [
        kw_if_mod,
        kw_unless_mod,
        kw_while_mod,
        kw_until_mod,
        kw_rescue_mod,
    ] {
        g.production(body_items, [body_items, tok]);
    }

    g.start(program);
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
    fn brace_blocks_parse_leading_inline_loops_and_conditionals() {
        let language = ironoak::Language::from_grammar(tables()).expect("valid Ruby grammar");
        let mut parser = ironoak::Parser::new(language);
        for source in [
            "{ until stop; sleep 0.05; end }\n",
            "t = Thread.new { until stop; sleep 0.05; end }\n",
            "t = Thread.new { while running; sleep 0.05; end }\n",
            "t = Thread.new { if ok; 1; else; 2; end }\n",
            "t = Thread.new { unless ok; 1; end }\n",
            "t = Thread.new { until stop; sleep 0.05; end; done }\n",
            "t = Thread.new { x until stop }\n",
            "x = { a: 1 } until stop\n",
            "let(:src) { <<~RUBY }\n  puts 'hi'\nRUBY\n",
            "s = \"#{ foo { a: 1 } }\"\n",
            "h = { until: 1, while: 2 }\n",
            "return until stop\n",
            "return { reason: :has_topics, count: } if count.positive?\n",
            "attributes = { title: } if title\n",
            "return { icons: ids.map { |id| { id: } }, has_more: } if missing.empty?\n",
            "x = { a: 1, } if ok\n",
            "x = { a: 1; } unless ok\n",
            "x = {\n  a: 1\n} if ok\n",
            "x = { a: # comment\n} if ok\n",
            "s = \"#{ { a: } }\"\n",
        ] {
            let tree = parser.parse(source).expect("parse Ruby");
            assert!(
                !tree.root().has_error(),
                "expected valid Ruby for {source:?}: {}",
                tree.sexp()
            );
        }
        for source in [
            "t = Thread.new { until stop; sleep 0.05 }\n",
            "t = Thread.new { while running; sleep 0.05 }\n",
            "t = Thread.new { if ok; 1 }\n",
            "t = Thread.new { until stop; sleep 0.05; end\n",
            "x = { a: }\nif ok\n  y = 1\n",
            "x = { a: 1, }; if ok\n  y = 1\n",
        ] {
            let tree = parser.parse(source).expect("parse malformed Ruby");
            assert!(
                tree.root().has_error(),
                "expected syntax error for {source:?}: {}",
                tree.sexp()
            );
        }
    }
}
