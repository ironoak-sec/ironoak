//! Unified GNU/Clang/LLVM assembly (`.s` / `.S`) grammar for Ironoak.
//!
//! Covers AArch64, x86_64 (both Intel and AT&T syntax), ARM, RISC-V, GAS directives
//! and `.macro` bodies, and C preprocessor directives (`#define`, `#ifdef`, `#if`, etc.)
//! in a single deterministic ABI 2 (`ModeGrammar`) parser with zero LR(1) conflicts.

use std::sync::OnceLock;

use ironoak_abi::{Grammar, MODE_SWITCH, ModeAction, ModeGrammar};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};

/// Returns immutable common grammar tables valid for the process lifetime.
pub fn grammar() -> &'static Grammar {
    &mode_grammar().common
}

/// Returns immutable ABI 2 lexer-mode grammar tables valid for the process lifetime.
pub fn mode_grammar() -> &'static ModeGrammar {
    tables()
        .as_mode_abi()
        .expect("assembly grammar uses ABI 2 lexer modes")
}

/// Returns owned compiled assembly grammar tables.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(build)
}

fn build() -> OwnedGrammar {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    g.limits(Limits {
        max_nfa_states: 65_536,
        max_dfa_states: 16_384,
        max_lr_states: 16_384,
        max_lr_items: 4_000_000,
        ..Limits::default()
    });

    // Six ABI 2 lexer modes:
    // - LexerMode::DEFAULT: GAS statement start (recognizes `#ifdef`/`#define` preprocessor
    //   lines, `#`/`@`/`|`/`!` full-line comments, `MACRO(` heads, and branch-hint/qualified mnemonics).
    // - body_mode: GAS mid-statement (`#` is immediate prefix; `;` is statement separator).
    // - after_label_mode: GAS immediately after `:` (next identifier is a mnemonic -> body_mode).
    // - after_val_mode: GAS mid-statement immediately after an operand value (`int_lit`,
    //   `local_label_ref`, `)`, or non-shift `ident`), where `#...` and `!..` (excluding `!=`/`!,`/`!;`)
    //   are trailing inline comments rather than immediate prefixes.
    // - nasm_start / nasm_body: persistent NASM/Yasm/MASM (and `;`-commented Darwin/ARMASM)
    //   modes entered via MODE_SWITCH on unambiguous line-start `;` comments, `%include`/`%define`/
    //   etc. NASM directives, or MASM `PUBLIC`/`EXTERN`/`EXTRN`/`INCLUDELIB` directives.
    //   Inside these modes, `;` is always a line comment to EOL (never a statement separator).
    let body_mode = g.lexer_mode("body");
    let after_label_mode = g.lexer_mode("after_label");
    let after_val_mode = g.lexer_mode("after_val");
    let nasm_start = g.lexer_mode("nasm_start");
    let nasm_body = g.lexer_mode("nasm_body");
    let gas_mid_modes = [body_mode, after_label_mode, after_val_mode];
    let start_modes = [LexerMode::DEFAULT, nasm_start];
    let mid_modes = [body_mode, after_label_mode, after_val_mode, nasm_body];
    let all_modes = [
        LexerMode::DEFAULT,
        body_mode,
        after_label_mode,
        after_val_mode,
        nasm_start,
        nasm_body,
    ];
    let nasm_modes = [nasm_start, nasm_body];
    let token = |g: &mut GrammarBuilder, name: &str, regex: Regex| g.terminal(name, regex, false);

    // --- Trivia (skipped) ---
    let whitespace = g.skip("whitespace", Regex::bytes(b" \t").one_or_more());
    let line_continuation = g.skip(
        "line_continuation",
        Regex::sequence([
            Regex::byte(b'\\'),
            Regex::byte(b'\r').optional(),
            Regex::byte(b'\n'),
        ]),
    );
    let line_comment_slash = g.skip(
        "line_comment_slash",
        Regex::sequence([Regex::literal("//"), not_bytes(b"\r\n").zero_or_more()]),
    );
    let block_comment = g.skip("block_comment", block_comment_pattern());
    // Preprocessor directives (line-start only; declared BEFORE `line_comment_hash_start` so
    // equal-length matches on `#define`, `#ifdef`, `#endif`, etc. emit AST nodes instead of skips).
    let preproc_dir = g.terminal("preprocessor_directive", preprocessor_pattern(), true);
    // NASM/Yasm preprocessor directives (line-start only, switches persistently to nasm_start).
    let nasm_preproc_dir = g.terminal(
        "nasm_preprocessor_directive",
        nasm_preprocessor_pattern(),
        true,
    );
    // At line start, any `#...` that is not a preprocessor directive is a GAS line comment.
    let line_comment_hash_start = g.skip(
        "line_comment_hash_start",
        Regex::sequence([Regex::byte(b'#'), not_bytes(b"\r\n").zero_or_more()]),
    );
    // Mid-line, `#` followed by whitespace or `#` is an inline comment (`movq %rax, %rbx # save`).
    // Bare `#0`, `#-1`, `#:lo12:sym`, `#(1+2)` lexes `#` as immediate prefix instead.
    let line_comment_hash_body = g.skip(
        "line_comment_hash_body",
        Regex::sequence([
            Regex::byte(b'#'),
            Regex::bytes(b" \t#"),
            not_bytes(b"\r\n").zero_or_more(),
        ]),
    );
    // Immediately after an integer literal, local label ref (`1f`/`1b`), or `)`, `#` cannot start
    // an immediate in any GAS arch, so `#...` (even without a space, e.g. `li 0, 119 #__NR_sigreturn`,
    // `beq+ cr7, 1f #jump`) is an inline comment.
    let line_comment_hash_after_val = g.skip(
        "line_comment_hash_after_val",
        Regex::sequence([Regex::byte(b'#'), not_bytes(b"\r\n").zero_or_more()]),
    );
    // Immediately after an operand value, `!...` (except `!=`, `!,`, `!;`, `!\r\n`) is a trailing
    // inline comment (e.g. SH `mov #119, r3 !__NR_sigreturn`, Alpha `ldah $29, 0($26) !gpdisp!1`).
    let line_comment_bang_after_val = g.skip(
        "line_comment_bang_after_val",
        Regex::sequence([
            Regex::byte(b'!'),
            not_bytes(b"=,;\r\n"),
            not_bytes(b"\r\n").zero_or_more(),
        ]),
    );
    // Mid-line, `!` followed by horizontal whitespace is an SH/SPARC/Alpha inline comment
    // (`mov.l @r4, r0 ! comment`, `mov %i0, %o0 ! copy cif`). Leaves `]!`, `r0!`, `!=`, `!expr`.
    let line_comment_bang_body = g.skip(
        "line_comment_bang_body",
        Regex::sequence([
            Regex::byte(b'!'),
            Regex::bytes(b" \t"),
            not_bytes(b"\r\n").zero_or_more(),
        ]),
    );
    // At line start only, `@...` (ARM GAS), `|...` (m68k/m88k GAS), and `!...` (SH GAS)
    // are line comments. Restricting to line-start modes leaves `sym@PLT`, `@progbits`, `|`,
    // and logical `!` / post-index `]!` untouched.
    let line_comment_arch_start = g.skip(
        "line_comment_arch_start",
        Regex::sequence([Regex::bytes(b"@|!"), not_bytes(b"\r\n").zero_or_more()]),
    );
    // Mid-line, `@` followed by horizontal whitespace is an ARM GAS inline comment
    // (`cmp r3, #3 @ load only d0`). Leaves `sym@PLT`, `@progbits`, `@(4,r6)`, `@-r4` untouched.
    let line_comment_at_body = g.skip(
        "line_comment_at_body",
        Regex::sequence([
            Regex::byte(b'@'),
            Regex::bytes(b" \t"),
            not_bytes(b"\r\n").zero_or_more(),
        ]),
    );
    // Line-start `;...` triggers persistent switch from GAS DEFAULT mode into NASM/MASM mode.
    let line_comment_semi_start = g.skip(
        "line_comment_semi_start",
        Regex::sequence([Regex::byte(b';'), not_bytes(b"\r\n").zero_or_more()]),
    );
    // Inside NASM/MASM modes, `;...` is always a line comment (at line start or mid-line).
    let line_comment_semi_nasm = g.skip(
        "line_comment_semi_nasm",
        Regex::sequence([Regex::byte(b';'), not_bytes(b"\r\n").zero_or_more()]),
    );

    g.set_token_modes(whitespace, &all_modes);
    g.set_token_modes(line_continuation, &all_modes);
    g.set_token_modes(line_comment_slash, &all_modes);
    g.set_token_modes(block_comment, &all_modes);
    g.set_token_modes(line_comment_hash_start, &start_modes);
    g.set_token_modes(
        line_comment_hash_body,
        &[body_mode, after_label_mode, nasm_body],
    );
    g.set_token_modes(line_comment_hash_after_val, &[after_val_mode]);
    g.set_token_modes(line_comment_bang_after_val, &[after_val_mode]);
    g.set_token_modes(line_comment_bang_body, &mid_modes);
    g.set_token_modes(line_comment_arch_start, &start_modes);
    g.set_token_modes(line_comment_at_body, &mid_modes);
    g.set_token_modes(line_comment_semi_start, &[LexerMode::DEFAULT]);
    g.set_token_modes(line_comment_semi_nasm, &nasm_modes);

    // --- Statement separators ---
    let newline = token(
        &mut g,
        "newline",
        Regex::choice([Regex::literal("\n"), Regex::literal("\r\n")]),
    );
    let semi = token(&mut g, ";", Regex::literal(";"));

    // --- Keywords (minimal closed sets, still allowed in labels/expressions) ---
    let ptr_kw = token(&mut g, "ptr", ci_word("ptr"));
    let prefix_kw = g.terminal(
        "instruction_prefix",
        Regex::choice([
            ci_word("lock"),
            ci_word("rep"),
            ci_word("repe"),
            ci_word("repz"),
            ci_word("repne"),
            ci_word("repnz"),
            ci_word("data16"),
            ci_word("addr32"),
            ci_word("notrack"),
            ci_word("bnd"),
            ci_word("rex64"),
        ]),
        true,
    );
    // Unambiguous MASM line-start entry keywords (require trailing horizontal whitespace so
    // labels like `public:` stay in GAS mode).
    let masm_start_kw = token(
        &mut g,
        "masm_directive_keyword",
        Regex::sequence([
            Regex::choice([
                ci_word("public"),
                ci_word("extern"),
                ci_word("extrn"),
                ci_word("includelib"),
            ]),
            Regex::bytes(b" \t").one_or_more(),
        ]),
    );
    // NASM/MASM-only statement keywords (inactive in GAS modes).
    let nasm_equ_kw = token(&mut g, "equ", ci_word("equ"));
    let nasm_times_kw = token(&mut g, "times", ci_word("times"));
    let nasm_dup_kw = token(&mut g, "dup", ci_word("dup"));
    let nasm_seg_kw = token(
        &mut g,
        "segment_keyword",
        Regex::choice([
            ci_word("segment"),
            ci_word("ends"),
            ci_word("proc"),
            ci_word("endp"),
            ci_word("label"),
        ]),
    );
    // SuperH SH64 GAS unary relocation operator (`datalabel sym`).
    // Restricted to GAS mid-statement modes so a line-start label `datalabel:` stays valid.
    let datalabel_kw = token(&mut g, "datalabel", ci_word("datalabel"));
    let nasm_data_kw = token(
        &mut g,
        "data_keyword",
        Regex::choice([
            ci_word("db"),
            ci_word("dw"),
            ci_word("dd"),
            ci_word("dq"),
            ci_word("dt"),
            ci_word("do"),
            ci_word("dy"),
            ci_word("dz"),
            ci_word("resb"),
            ci_word("resw"),
            ci_word("resd"),
            ci_word("resq"),
            ci_word("rest"),
            ci_word("reso"),
            ci_word("resy"),
            ci_word("resz"),
        ]),
    );

    // --- Line-start C-macro call/label head (`ENTRY(` with zero whitespace before `(`) ---
    let macro_call_open = g.terminal("macro_call_open", macro_call_open_pattern(), false);
    // --- PowerPC branch-hint mnemonic at line start (`bns+`, `bnslr+`, `beq-`) ---
    let branch_hint_mnem = g.terminal("branch_hint_mnemonic", branch_hint_mnemonic_pattern(), true);
    // --- SPARC / PA-RISC comma-qualified mnemonic at line start (`be,pt`, `ba,a,pt`, `b,n`) ---
    let qual_mnem = g.terminal("qualified_mnemonic", qualified_mnemonic_pattern(), true);
    // --- NASM operand size/modifier prefixes (NASM modes only) ---
    let nasm_size_kw = token(
        &mut g,
        "nasm_size_keyword",
        Regex::choice([
            ci_word("byte"),
            ci_word("word"),
            ci_word("dword"),
            ci_word("qword"),
            ci_word("tword"),
            ci_word("oword"),
            ci_word("yword"),
            ci_word("zword"),
            ci_word("strict"),
            ci_word("short"),
            ci_word("near"),
            ci_word("far"),
            ci_word("rel"),
            ci_word("abs"),
        ]),
    );
    // --- ARM/AArch64 shift/extend modifiers (kept in body_mode so `lsl #SHIFT` stays an immediate) ---
    let shift_kw = token(
        &mut g,
        "shift_keyword",
        Regex::choice([
            ci_word("lsl"),
            ci_word("lsr"),
            ci_word("asr"),
            ci_word("ror"),
            ci_word("msl"),
            ci_word("rrx"),
            ci_word("uxtb"),
            ci_word("uxth"),
            ci_word("uxtw"),
            ci_word("uxtx"),
            ci_word("sxtb"),
            ci_word("sxth"),
            ci_word("sxtw"),
            ci_word("sxtx"),
        ]),
    );

    // --- Literals & identifiers ---
    let register = g.terminal("register", register_pattern(), true);
    let reloc_op = g.terminal("relocation_operator", reloc_op_pattern(), true);
    let dot_ident = g.terminal("dot_identifier", dot_identifier_pattern(), true);
    let ident = g.terminal("identifier", identifier_pattern(), true);
    let macro_param = g.terminal("macro_param", macro_param_pattern(), true);
    let float_lit = g.terminal("float", float_pattern(), true);
    let local_label_ref = g.terminal("local_label_ref", local_label_ref_pattern(), true);
    let int_lit = g.terminal("integer", integer_pattern(), true);
    let nasm_hex_lit = g.terminal("nasm_hex_integer", nasm_hex_pattern(), true);
    let nasm_macro_param = g.terminal("nasm_macro_param", nasm_macro_param_pattern(), true);
    let nasm_local_label = g.terminal("nasm_local_label", nasm_local_label_pattern(), true);
    let nasm_fastcall_sym = g.terminal("nasm_fastcall_symbol", nasm_fastcall_pattern(), true);
    let nasm_paste = token(&mut g, "%+", Regex::literal("%+"));
    let nasm_empty_comma = token(&mut g, "nasm_empty_comma", nasm_empty_comma_pattern());
    let string_lit = g.terminal("string", string_pattern(), true);
    let char_lit = g.terminal("char_literal", char_pattern(), true);
    let nasm_string_lit = g.terminal("nasm_string", nasm_string_pattern(), true);

    // --- Post-increment `+` / `++` (SH `@r4+`, m68k `(%sp)+`, AVR32 `sp++`, MetaG `[A0StP++]`) ---
    let plus_plus = token(&mut g, "++", Regex::literal("++"));
    let post_inc_plus = token(&mut g, "post_inc_plus", post_inc_plus_pattern());
    let post_inc_bracket_plus = token(
        &mut g,
        "post_inc_bracket_plus",
        post_inc_bracket_plus_pattern(),
    );
    let rparen_post_inc = token(&mut g, "rparen_post_inc", rparen_post_inc_pattern());

    // --- Multi-char operators ---
    let colon_colon = token(&mut g, "::", Regex::literal("::"));
    let shl = token(&mut g, "<<", Regex::literal("<<"));
    let shr = token(&mut g, ">>", Regex::literal(">>"));
    let eq_eq = token(&mut g, "==", Regex::literal("=="));
    let bang_eq = token(&mut g, "!=", Regex::literal("!="));
    let lt_eq = token(&mut g, "<=", Regex::literal("<="));
    let gt_eq = token(&mut g, ">=", Regex::literal(">="));
    let and_and = token(&mut g, "&&", Regex::literal("&&"));
    let or_or = token(&mut g, "||", Regex::literal("||"));

    // --- Single-char punctuation & operators ---
    let comma = token(&mut g, ",", Regex::literal(","));
    let colon = token(&mut g, ":", Regex::literal(":"));
    let lparen = token(&mut g, "(", Regex::literal("("));
    let rparen = token(&mut g, ")", Regex::literal(")"));
    let lbracket = token(&mut g, "[", Regex::literal("["));
    let rbracket = token(&mut g, "]", Regex::literal("]"));
    let lbrace = token(&mut g, "{", Regex::literal("{"));
    let rbrace = token(&mut g, "}", Regex::literal("}"));
    let hash = token(&mut g, "#", Regex::literal("#"));
    let dollar = token(&mut g, "$", Regex::literal("$"));
    let at = token(&mut g, "@", Regex::literal("@"));
    let bang = token(&mut g, "!", Regex::literal("!"));
    let tilde = token(&mut g, "~", Regex::literal("~"));
    let plus = token(&mut g, "+", Regex::literal("+"));
    let minus = token(&mut g, "-", Regex::literal("-"));
    let star = token(&mut g, "*", Regex::literal("*"));
    let slash = token(&mut g, "/", Regex::literal("/"));
    let percent = token(&mut g, "%", Regex::literal("%"));
    let amp = token(&mut g, "&", Regex::literal("&"));
    let pipe = token(&mut g, "|", Regex::literal("|"));
    let caret = token(&mut g, "^", Regex::literal("^"));
    let eq = token(&mut g, "=", Regex::literal("="));
    let dot = token(&mut g, ".", Regex::literal("."));
    let lt = token(&mut g, "<", Regex::literal("<"));
    let gt = token(&mut g, ">", Regex::literal(">"));

    // --- Mode membership ---
    g.set_token_modes(preproc_dir, &start_modes);
    g.set_token_modes(nasm_preproc_dir, &start_modes);
    g.set_token_modes(macro_call_open, &start_modes);
    g.set_token_modes(branch_hint_mnem, &[LexerMode::DEFAULT]);
    g.set_token_modes(qual_mnem, &[LexerMode::DEFAULT]);
    g.set_token_modes(nasm_size_kw, &nasm_modes);
    g.set_token_modes(
        semi,
        &[
            LexerMode::DEFAULT,
            body_mode,
            after_label_mode,
            after_val_mode,
        ],
    );
    g.set_token_modes(hash, &[body_mode, after_label_mode, nasm_body]);
    g.set_token_modes(reloc_op, &mid_modes);
    g.set_token_modes(plus_plus, &gas_mid_modes);
    g.set_token_modes(post_inc_plus, &gas_mid_modes);
    g.set_token_modes(post_inc_bracket_plus, &mid_modes);
    g.set_token_modes(rparen_post_inc, &gas_mid_modes);
    g.set_token_modes(shift_kw, &gas_mid_modes);
    g.set_token_modes(datalabel_kw, &gas_mid_modes);
    g.set_token_modes(masm_start_kw, &[LexerMode::DEFAULT, nasm_start, nasm_body]);
    g.set_token_modes(nasm_equ_kw, &nasm_modes);
    g.set_token_modes(nasm_times_kw, &nasm_modes);
    g.set_token_modes(nasm_dup_kw, &nasm_modes);
    g.set_token_modes(nasm_seg_kw, &nasm_modes);
    g.set_token_modes(nasm_data_kw, &nasm_modes);
    g.set_token_modes(nasm_hex_lit, &nasm_modes);
    g.set_token_modes(nasm_macro_param, &nasm_modes);
    g.set_token_modes(nasm_local_label, &nasm_modes);
    g.set_token_modes(nasm_fastcall_sym, &nasm_modes);
    g.set_token_modes(nasm_paste, &nasm_modes);
    g.set_token_modes(nasm_empty_comma, &[nasm_body]);
    g.set_token_modes(colon_colon, &mid_modes);
    g.set_token_modes(nasm_string_lit, &nasm_modes);

    let shared_tokens = [
        newline,
        ptr_kw,
        prefix_kw,
        register,
        dot_ident,
        ident,
        macro_param,
        float_lit,
        local_label_ref,
        int_lit,
        string_lit,
        char_lit,
        shl,
        shr,
        eq_eq,
        bang_eq,
        lt_eq,
        gt_eq,
        and_and,
        or_or,
        comma,
        colon,
        lparen,
        rparen,
        lbracket,
        rbracket,
        lbrace,
        rbrace,
        dollar,
        at,
        bang,
        tilde,
        plus,
        minus,
        star,
        slash,
        percent,
        amp,
        pipe,
        caret,
        eq,
        dot,
        lt,
        gt,
    ];
    for tok in shared_tokens {
        g.set_token_modes(tok, &all_modes);
    }

    // --- Mode transitions ---
    // GAS line-start triggers -> persistent NASM/MASM mode.
    for tok in [line_comment_semi_start, nasm_preproc_dir] {
        g.mode_action(
            LexerMode::DEFAULT,
            tok,
            ModeAction {
                operation: MODE_SWITCH,
                target: nasm_start.id(),
            },
        );
    }
    g.mode_action(
        LexerMode::DEFAULT,
        masm_start_kw,
        ModeAction {
            operation: MODE_SWITCH,
            target: nasm_body.id(),
        },
    );
    // Any other GAS statement-starting token switches to body_mode.
    for tok in [
        macro_call_open,
        branch_hint_mnem,
        qual_mnem,
        prefix_kw,
        dot_ident,
        ident,
        ptr_kw,
        int_lit,
        dot,
        macro_param,
        dollar,
        string_lit,
    ] {
        g.mode_action(
            LexerMode::DEFAULT,
            tok,
            ModeAction {
                operation: MODE_SWITCH,
                target: body_mode.id(),
            },
        );
    }
    // `post_inc_plus` / `rparen_post_inc` / `nasm_empty_comma` emit only 1 byte while keeping lookahead.
    for mode in mid_modes {
        g.mode_action(
            mode,
            post_inc_bracket_plus,
            ModeAction::default().with_prefix(1),
        );
    }
    for mode in gas_mid_modes {
        g.mode_action(mode, post_inc_plus, ModeAction::default().with_prefix(1));
        g.mode_action(mode, rparen_post_inc, ModeAction::default().with_prefix(1));
    }
    g.mode_action(
        nasm_body,
        nasm_empty_comma,
        ModeAction::default().with_prefix(1),
    );
    // In GAS body_mode, after a value (`int_lit`, `local_label_ref`, `)`, or non-shift `ident`),
    // `#...` and `!..` (excluding `!=`, `!,`, `!;`) are trailing inline comments.
    for tok in [int_lit, local_label_ref, rparen, ident] {
        g.mode_action(
            body_mode,
            tok,
            ModeAction {
                operation: MODE_SWITCH,
                target: after_val_mode.id(),
            },
        );
    }
    // After a label `:`, transition to `after_label_mode` so the next identifier is treated as
    // a mnemonic (switching to `body_mode`, where `#imm` is valid) rather than an operand value.
    for mode in [body_mode, after_val_mode] {
        for tok in [colon, colon_colon] {
            g.mode_action(
                mode,
                tok,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: after_label_mode.id(),
                },
            );
        }
    }
    for tok in [
        ident,
        dot_ident,
        prefix_kw,
        shift_kw,
        macro_param,
        int_lit,
        local_label_ref,
        comma,
        lbracket,
        lbrace,
        eq,
    ] {
        g.mode_action(
            after_label_mode,
            tok,
            ModeAction {
                operation: MODE_SWITCH,
                target: body_mode.id(),
            },
        );
    }
    // Leaving `after_val_mode` back to `body_mode` at operand/group/operator boundaries.
    for tok in [
        comma, lbracket, lbrace, lparen, eq, plus, minus, star, slash, percent, amp, pipe, caret,
        and_and, or_or, shl, shr, eq_eq, bang_eq, lt, lt_eq, gt, gt_eq, shift_kw,
    ] {
        g.mode_action(
            after_val_mode,
            tok,
            ModeAction {
                operation: MODE_SWITCH,
                target: body_mode.id(),
            },
        );
    }
    // Newline or `;` resets GAS mid-statement modes back to LexerMode::DEFAULT.
    for mode in gas_mid_modes {
        for tok in [newline, semi] {
            g.mode_action(
                mode,
                tok,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: LexerMode::DEFAULT.id(),
                },
            );
        }
    }
    // Inside NASM/MASM modes, statement-starting tokens switch nasm_start -> nasm_body,
    // and newline always returns to nasm_start (NEVER back to GAS DEFAULT).
    for tok in [
        macro_call_open,
        masm_start_kw,
        nasm_equ_kw,
        nasm_times_kw,
        nasm_dup_kw,
        nasm_seg_kw,
        nasm_data_kw,
        nasm_size_kw,
        nasm_hex_lit,
        nasm_macro_param,
        nasm_local_label,
        nasm_fastcall_sym,
        nasm_string_lit,
        prefix_kw,
        dot_ident,
        ident,
        ptr_kw,
        int_lit,
        dot,
        macro_param,
        dollar,
        string_lit,
    ] {
        g.mode_action(
            nasm_start,
            tok,
            ModeAction {
                operation: MODE_SWITCH,
                target: nasm_body.id(),
            },
        );
    }
    g.mode_action(
        nasm_body,
        newline,
        ModeAction {
            operation: MODE_SWITCH,
            target: nasm_start.id(),
        },
    );

    // --- Nonterminals ---
    let program = g.nonterminal("program", true);
    let opt_seps = g.nonterminal("opt_seps", false);
    let sep_list = g.nonterminal("sep_list", false);
    let sep = g.nonterminal("sep", false);
    let stmt_list = g.nonterminal("stmt_list", false);
    let statement = g.nonterminal("statement", false);
    let rest_of_line = g.nonterminal("rest_of_line", false);

    let label = g.nonterminal("label", true);
    let macro_invocation = g.nonterminal("macro_invocation", true);
    let directive = g.nonterminal("directive", true);
    let directive_name = g.nonterminal("directive_name", true);
    let directive_args = g.nonterminal("directive_args", false);
    let directive_arg = g.nonterminal("directive_arg", true);
    let directive_atom = g.nonterminal("directive_atom", false);
    let directive_atom_seq = g.nonterminal("directive_atom_seq", false);
    let assignment = g.nonterminal("assignment", true);

    let instruction = g.nonterminal("instruction", true);
    let prefix_list = g.nonterminal("prefix_list", false);
    let mnemonic = g.nonterminal("mnemonic", true);
    let operand_list = g.nonterminal("operand_list", false);
    let operand = g.nonterminal("operand", true);
    let operand_core = g.nonterminal("operand_core", false);
    let tail_operand = g.nonterminal("tail_operand", false);
    let immediate = g.nonterminal("immediate", true);
    let literal_pool = g.nonterminal("literal_pool", true);
    let memory_operand = g.nonterminal("memory_operand", true);
    let bracket_mem = g.nonterminal("bracket_mem", false);
    let bracket_items = g.nonterminal("bracket_items", false);
    let bracket_item = g.nonterminal("bracket_item", false);
    let size_specifier = g.nonterminal("size_specifier", true);
    let sized_target = g.nonterminal("sized_target", false);
    let seg_target = g.nonterminal("seg_target", false);
    let register_list = g.nonterminal("register_list", true);
    let reg_list_items = g.nonterminal("reg_list_items", false);
    let shift_operand = g.nonterminal("shift_operand", true);
    let relocation = g.nonterminal("relocation", true);
    let indirect_operand = g.nonterminal("indirect_operand", true);
    let decorator = g.nonterminal("decorator", false);
    let opt_decorators = g.nonterminal("opt_decorators", false);
    let att_tail = g.nonterminal("att_tail", false);
    let opt_expr = g.nonterminal("opt_expr", false);

    // Expressions
    let expr = g.nonterminal("expr", false);
    let or_expr = g.nonterminal("or_expr", false);
    let and_expr = g.nonterminal("and_expr", false);
    let bitor_expr = g.nonterminal("bitor_expr", false);
    let bitxor_expr = g.nonterminal("bitxor_expr", false);
    let bitand_expr = g.nonterminal("bitand_expr", false);
    let cmp_expr = g.nonterminal("cmp_expr", false);
    let shift_expr = g.nonterminal("shift_expr", false);
    let add_expr = g.nonterminal("add_expr", false);
    let mul_expr = g.nonterminal("mul_expr", false);
    let unary_expr = g.nonterminal("unary_expr", false);
    let postfix_expr = g.nonterminal("postfix_expr", false);
    let primary_expr = g.nonterminal("primary_expr", false);
    let expr_list = g.nonterminal("expr_list", false);
    let opt_expr_list = g.nonterminal("opt_expr_list", false);
    let logical_or_expr = g.nonterminal("logical_or_expression", true);
    let logical_and_expr = g.nonterminal("logical_and_expression", true);
    let bitwise_or_expr = g.nonterminal("bitwise_or_expression", true);
    let bitwise_xor_expr = g.nonterminal("bitwise_xor_expression", true);
    let bitwise_and_expr = g.nonterminal("bitwise_and_expression", true);
    let comparison_expr = g.nonterminal("comparison_expression", true);
    let shift_bin_expr = g.nonterminal("shift_expression", true);
    let additive_expr = g.nonterminal("additive_expression", true);
    let multiplicative_expr = g.nonterminal("multiplicative_expression", true);
    let unary_node = g.nonterminal("unary_expression", true);
    let paren_expr = g.nonterminal("parenthesized_expression", true);
    let word_ident = g.nonterminal("word_ident", false);

    // --- Program & Statement Separation ---
    g.start(program);
    g.production(program, [opt_seps]);
    g.production(program, [opt_seps, stmt_list, opt_seps]);

    g.production(opt_seps, []);
    g.production(opt_seps, [sep_list]);
    g.production(sep_list, [sep]);
    g.production(sep_list, [sep_list, sep]);
    g.production(sep, [newline]);
    g.production(sep, [semi]);

    g.production(stmt_list, [statement]);
    g.production(stmt_list, [stmt_list, sep_list, statement]);

    // --- Identifiers that may also coincide with soft keywords ---
    g.production(word_ident, [ident]);
    g.production(word_ident, [shift_kw]);
    g.production(word_ident, [nasm_fastcall_sym]);

    // --- Statements ---
    // 1. Preprocessor directive (`#define`, `#ifdef`, `#if`, `#endif`, `%define`, `%include`, ...)
    g.production(statement, [preproc_dir]);
    g.production(statement, [nasm_preproc_dir]);

    // 2. Macro-call / macro-label head at start of line (`ENTRY(ironoak_parse):` or `SYM_FUNC_START(foo)`)
    let macro_arg = g.nonterminal("macro_arg", false);
    let macro_arg_list = g.nonterminal("macro_arg_list", false);
    let opt_macro_args = g.nonterminal("opt_macro_args", false);
    g.production(opt_macro_args, []);
    g.production(opt_macro_args, [macro_arg_list]);
    g.production(macro_arg_list, [macro_arg]);
    g.production(macro_arg_list, [macro_arg_list, comma, macro_arg]);
    g.production(macro_arg, [expr]);
    g.production(macro_arg, [dollar, expr]);
    g.production(macro_arg, [register_list]);
    g.production(macro_arg, [directive_atom_seq]);
    g.production(label, [macro_call_open, opt_macro_args, rparen, colon]);
    g.production(
        label,
        [macro_call_open, opt_macro_args, rparen, colon_colon],
    );
    g.production(macro_invocation, [macro_call_open, opt_macro_args, rparen]);
    g.production(statement, [macro_invocation]);

    // 3. Standard labels (`foo:`, `foo::`, `.Lbar:`, `1:`, `lock:`, `ptr:`, `$LFB0:`, `%%loop:`, `"L1$spb":`)
    g.production(label, [word_ident, colon]);
    g.production(label, [word_ident, colon_colon]);
    g.production(label, [ptr_kw, colon]);
    g.production(label, [prefix_kw, colon]);
    g.production(label, [dot_ident, colon]);
    g.production(label, [int_lit, colon]);
    g.production(label, [macro_param, colon]);
    g.production(label, [dollar, word_ident, colon]);
    g.production(label, [nasm_local_label, colon]);
    g.production(label, [string_lit, colon]);

    // A statement may be a label alone, or a label followed by another label/directive/instruction/assignment.
    g.production(statement, [label]);
    g.production(statement, [label, rest_of_line]);

    // 4. Directives (`.text`, `.globl ...`, `.section ...`, ...)
    g.production(directive_name, [dot_ident]);
    g.production(directive, [directive_name]);
    g.production(directive, [directive_name, directive_args]);
    g.production(statement, [directive]);

    // 5. Assignments (`FOO = 16`, `.Lfoo = . - bar`, `. = . + 16`, `FOO equ 16`)
    let nasm_label_name = g.nonterminal("nasm_label_name", false);
    g.production(nasm_label_name, [word_ident]);
    g.production(nasm_label_name, [dot_ident]);
    g.production(nasm_label_name, [nasm_local_label]);

    g.production(assignment, [word_ident, eq, expr]);
    g.production(assignment, [ptr_kw, eq, expr]);
    g.production(assignment, [prefix_kw, eq, expr]);
    g.production(assignment, [dot_ident, eq, expr]);
    g.production(assignment, [dot, eq, expr]);
    g.production(assignment, [nasm_label_name, nasm_equ_kw, expr]);
    g.production(statement, [assignment]);

    // 5b. NASM/MASM colon-less declarations & blocks:
    //     `PW_FOO times 8 dw 1, 2`, `PW_FOO dw 1, 2`, `.cur.buf resq 1`,
    //     `_TEXT SEGMENT ALIGN(16) 'CODE'`, `foo PROC`, `C(foo) PROC SEH(frame)`,
    //     `foo ENDP`, `_RDATA ENDS`, `extern sym:near`, `public sym`
    let nasm_decl = g.nonterminal("nasm_declaration", false);
    let seg_attr = g.nonterminal("segment_attr", false);
    let seg_attrs = g.nonterminal("segment_attrs", false);
    g.production(seg_attr, [word_ident]);
    g.production(seg_attr, [word_ident, lparen, att_tail, rparen]);
    g.production(seg_attr, [int_lit]);
    g.production(seg_attr, [nasm_hex_lit]);
    g.production(seg_attr, [string_lit]);
    g.production(seg_attr, [nasm_string_lit]);
    g.production(seg_attr, [nasm_size_kw]);
    g.production(seg_attrs, [seg_attr]);
    g.production(seg_attrs, [seg_attrs, seg_attr]);

    let masm_ext_type = g.nonterminal("masm_extern_type", false);
    g.production(masm_ext_type, [word_ident]);
    g.production(masm_ext_type, [nasm_size_kw]);
    g.production(masm_ext_type, [nasm_seg_kw]);

    g.production(nasm_decl, [masm_start_kw, expr_list]);
    g.production(nasm_decl, [masm_start_kw, expr_list, colon, masm_ext_type]);
    g.production(nasm_decl, [nasm_times_kw, expr, nasm_data_kw, operand_list]);
    g.production(nasm_decl, [nasm_times_kw, primary_expr, instruction]);
    g.production(
        nasm_decl,
        [
            nasm_label_name,
            nasm_times_kw,
            expr,
            nasm_data_kw,
            operand_list,
        ],
    );
    g.production(
        nasm_decl,
        [nasm_label_name, nasm_times_kw, primary_expr, instruction],
    );
    g.production(nasm_decl, [nasm_data_kw, operand_list]);
    g.production(nasm_decl, [nasm_label_name, nasm_data_kw, operand_list]);
    g.production(nasm_decl, [nasm_seg_kw]);
    g.production(nasm_decl, [nasm_seg_kw, seg_attrs]);
    g.production(nasm_decl, [nasm_label_name, nasm_seg_kw]);
    g.production(nasm_decl, [nasm_label_name, nasm_seg_kw, seg_attrs]);
    g.production(
        nasm_decl,
        [macro_call_open, opt_macro_args, rparen, nasm_seg_kw],
    );
    g.production(
        nasm_decl,
        [
            macro_call_open,
            opt_macro_args,
            rparen,
            nasm_seg_kw,
            seg_attrs,
        ],
    );
    g.production(statement, [nasm_decl]);

    // 6. Instructions (`ret`, `mov x0, #1`, `lock cmpxchg [rdi], rsi`, `rep movsb`, `\macro_op x0`, `%4`)
    g.production(mnemonic, [word_ident]);
    g.production(mnemonic, [word_ident, slash, word_ident]);
    g.production(mnemonic, [macro_param]);
    g.production(mnemonic, [nasm_macro_param]);
    g.production(mnemonic, [branch_hint_mnem]);
    g.production(mnemonic, [qual_mnem]);
    g.production(prefix_list, [prefix_kw]);
    g.production(prefix_list, [prefix_list, prefix_kw]);

    g.production(instruction, [mnemonic]);
    g.production(instruction, [mnemonic, operand_list]);
    g.production(instruction, [prefix_list]);
    g.production(instruction, [prefix_list, mnemonic]);
    g.production(instruction, [prefix_list, mnemonic, operand_list]);
    g.production(statement, [instruction]);

    // Same-line tail after a label (`1: mov x0, #1`, `foo: bar: ret`, `.Lx: .quad 0`)
    g.production(rest_of_line, [label]);
    g.production(rest_of_line, [label, rest_of_line]);
    g.production(rest_of_line, [directive]);
    g.production(rest_of_line, [assignment]);
    g.production(rest_of_line, [nasm_decl]);
    g.production(rest_of_line, [instruction]);

    // --- Directive arguments ---
    // Comma-separated (allowing empty slots like `.p2align 4,,15`), with optional `=default`
    // for `.macro` params and space-separated non-operator atoms (`.file 1 "a.c"`, `.loc 1 2 0`,
    // `.macro SAVE r1, r2=x0`, `.intel_syntax noprefix`).
    g.production(directive_args, [directive_arg]);
    g.production(directive_args, [directive_args, comma, directive_arg]);
    g.production(directive_args, [directive_args, comma]);

    g.production(directive_arg, [expr]);
    g.production(directive_arg, [expr, eq]);
    g.production(directive_arg, [expr, eq, expr]);
    g.production(directive_arg, [hash, expr]);
    g.production(directive_arg, [dollar, expr]);
    g.production(directive_arg, [dollar, expr, dollar]);
    g.production(directive_arg, [dollar, dollar, word_ident]);
    g.production(directive_arg, [register_list]);
    g.production(directive_arg, [directive_atom_seq]);
    g.production(directive_arg, [directive_atom_seq, eq]);
    g.production(directive_arg, [directive_atom_seq, eq, expr]);

    g.production(directive_atom, [word_ident]);
    g.production(directive_atom, [ptr_kw]);
    g.production(directive_atom, [prefix_kw]);
    g.production(directive_atom, [dot_ident]);
    g.production(directive_atom, [register]);
    g.production(directive_atom, [register_list]);
    g.production(directive_atom, [int_lit]);
    g.production(directive_atom, [nasm_hex_lit]);
    g.production(directive_atom, [string_lit]);
    g.production(directive_atom, [char_lit]);
    g.production(directive_atom, [nasm_string_lit]);
    g.production(directive_atom, [macro_param]);
    g.production(directive_atom, [nasm_macro_param]);
    g.production(directive_atom, [nasm_local_label]);

    // At least 2 space-separated atoms (1 atom parses cleanly via `expr`).
    g.production(directive_atom_seq, [directive_atom, directive_atom]);
    g.production(directive_atom_seq, [directive_atom_seq, directive_atom]);

    // --- Instruction Operands ---
    g.production(operand_list, [operand]);
    g.production(operand_list, [operand_list, comma, tail_operand]);
    g.production(operand_list, [operand_list, nasm_empty_comma]);
    g.production(tail_operand, [operand]);
    // ARM literal pool operand (`ldr r0, =0x12345678`, `ldr r0, =my_sym`)
    g.production(literal_pool, [eq, expr]);
    g.production(tail_operand, [literal_pool]);

    g.production(operand, [operand_core]);
    // Indirect call/jump operand (`*%rax`, `*(%rax)`, `*8(%rdi)`, `*table(,%rax,8)`)
    g.production(indirect_operand, [star, operand_core]);
    g.production(operand, [indirect_operand]);

    // Immediate (`#0`, `#-1`, `#:lo12:sym`, `#(1 << 4)`, `$0xff`, `$-1`, `$sym`)
    g.production(immediate, [hash, expr]);
    g.production(immediate, [dollar, expr]);
    g.production(operand_core, [immediate]);

    // Register list (`{v16.16b, v17.16b}`, `{r0-r3, lr}`, `{v0.b}[0]`)
    // and NASM macro argument brace groups (`{ xor size, size }`, `{ mov nbits, code_temp }`).
    let reg_list_item = g.nonterminal("reg_list_item", false);
    g.production(reg_list_item, [expr]);
    g.production(reg_list_item, [shift_operand]);
    g.production(reg_list_items, [reg_list_item]);
    g.production(reg_list_items, [reg_list_items, comma, reg_list_item]);
    g.production(register_list, [lbrace, reg_list_items, rbrace]);
    g.production(
        register_list,
        [lbrace, reg_list_items, rbrace, lbracket, expr, rbracket],
    );
    g.production(operand_core, [register_list]);

    // AVX-512 decorators (`{k1}`, `{k1}{z}`, `{1to16}`, `{rn-sae}`)
    g.production(decorator, [lbrace, expr, rbrace]);
    g.production(decorator, [lbrace, int_lit, ident, rbrace]);
    g.production(opt_decorators, []);
    g.production(opt_decorators, [opt_decorators, decorator]);

    // Bracket memory operand (`[sp]`, `[sp, #-192]!`, `[rbp + rax*8 - 16]`, `[x1, x2, lsl #3]`, `[rel sym]`, `[A0FrP+#-20]`)
    g.production(bracket_item, [expr]);
    g.production(bracket_item, [immediate]);
    g.production(bracket_item, [shift_operand]);
    g.production(bracket_item, [nasm_size_kw, expr]);
    g.production(bracket_item, [nasm_seg_kw]);
    g.production(bracket_item, [nasm_seg_kw, plus, expr]);
    g.production(bracket_item, [nasm_seg_kw, minus, expr]);
    g.production(bracket_items, [bracket_item]);
    g.production(bracket_items, [bracket_items, comma, bracket_item]);
    g.production(bracket_mem, [lbracket, bracket_items, rbracket]);
    g.production(bracket_mem, [lbracket, bracket_items, rbracket, bang]);

    // Intel size specifier (`dword ptr`, `qword ptr`, `byte ptr`, `xmmword ptr`, ...)
    g.production(size_specifier, [ident, ptr_kw]);
    g.production(size_specifier, [nasm_size_kw, ptr_kw]);
    g.production(sized_target, [bracket_mem]);
    g.production(sized_target, [word_ident, colon, bracket_mem]);
    g.production(sized_target, [register, colon, bracket_mem]);
    g.production(sized_target, [word_ident, bracket_mem]);
    g.production(sized_target, [dot_ident, bracket_mem]);

    // Segment-prefixed memory / offset targets (`fs:[0x28]`, `%fs:0x28`, `%gs:(%rax)`, `%fs:0x28(%rip)`)
    g.production(seg_target, [bracket_mem]);
    g.production(seg_target, [expr]);
    g.production(seg_target, [lparen, opt_expr, comma, att_tail, rparen]);

    // Memory operands:
    // - AArch64 / Intel brackets: `[sp, #16]`, `[sp, #-192]!`, `[rax + rbx*4]{1to4}`
    g.production(memory_operand, [bracket_mem, opt_decorators]);
    // - Intel sized memory: `dword ptr [rbx + 28]`, `qword ptr fs:[0x28]`, `dword ptr foo[rip]`
    g.production(
        memory_operand,
        [size_specifier, sized_target, opt_decorators],
    );
    // - Segment-prefixed memory: `fs:[0x28]`, `%fs:0x28`, `%gs:(%rax)`, `%fs:0x28(%rip)`
    g.production(
        memory_operand,
        [word_ident, colon, bracket_mem, opt_decorators],
    );
    g.production(
        memory_operand,
        [register, colon, seg_target, opt_decorators],
    );
    // - AT&T / RISC-V parenthesized memory:
    //   `(%rdi, %rsi, 8)`, `(, %rcx, 4)`, `16(%rbp)`, `-8(sp)`, `foo@GOTPCREL(%rip)`, `%lo(sym)(a0)`
    g.production(
        memory_operand,
        [lparen, opt_expr, comma, att_tail, rparen, opt_decorators],
    );
    // MIPS / Alpha / Moxie register-indirect `($ra)`, `($27)`, `($r6)`
    g.production(
        memory_operand,
        [lparen, dollar, expr, rparen, opt_decorators],
    );
    // m68k post-increment `(%sp)+`, `(%a1)+`
    g.production(
        memory_operand,
        [lparen, register, rparen_post_inc, post_inc_plus],
    );
    // AVR32 `sp++` and MetaG `[A0StP++]`
    g.production(memory_operand, [lbracket, word_ident, plus_plus, rbracket]);
    g.production(memory_operand, [word_ident, plus_plus]);
    // CRIS post-increment memory operand: `[$sp+]`, `[$r10+]`, `[r0+]`
    g.production(
        memory_operand,
        [lbracket, expr, post_inc_bracket_plus, rbracket],
    );
    g.production(
        memory_operand,
        [lbracket, immediate, post_inc_bracket_plus, rbracket],
    );
    // SuperH `@` pre-decrement, post-increment, and indexed addressing (`@-r4`, `@r4+`, `@(4+8,r6)`).
    g.production(memory_operand, [at, minus, expr]);
    g.production(memory_operand, [at, ident, post_inc_plus]);
    g.production(memory_operand, [at, lparen, att_tail, rparen]);

    // Allow MIPS/Alpha/LoongArch `$reg`, FR-V `#imm`, and nested GAS `%hi(%neg(%gp_rel(sym)))` inside `(...)`.
    let att_arg = g.nonterminal("att_arg", false);
    g.production(att_arg, [expr]);
    g.production(att_arg, [immediate]);
    g.production(opt_expr, []);
    g.production(opt_expr, [att_arg]);
    g.production(att_tail, [opt_expr]);
    g.production(att_tail, [opt_expr, comma, opt_expr]);
    g.production(att_tail, [opt_expr, comma, opt_expr, comma, opt_expr]);
    g.production(
        att_tail,
        [opt_expr, comma, opt_expr, comma, opt_expr, comma, expr_list],
    );

    g.production(operand_core, [memory_operand]);

    // Shift / extend / Intel modifier operands:
    // `lsl #3`, `uxtw #2`, `ror #16`, `lsl r3`, `offset sym`, `short .Lfoo`, `offset flat:sym`
    g.production(shift_operand, [ident, immediate]);
    g.production(shift_operand, [shift_kw, immediate]);
    g.production(shift_operand, [ident, ident]);
    g.production(shift_operand, [ident, nasm_seg_kw]);
    g.production(shift_operand, [shift_kw, ident]);
    g.production(shift_operand, [ident, dot_ident]);
    g.production(shift_operand, [ident, ident, colon, expr]);
    // NASM/MASM `dup (expr)` in data directives (`dd 8 dup (6A09E667H)`)
    g.production(operand_core, [expr, nasm_dup_kw, paren_expr]);
    // NASM/MASM operand size/modifier prefix (`byte 4`, `byte 2 * SIZEOF_YMMWORD`, `near .return`, `dword [rbx]`)
    g.production(operand_core, [nasm_size_kw, operand_core]);
    // PA-RISC `$$dyncall`
    g.production(operand_core, [dollar, dollar, word_ident]);
    g.production(operand_core, [shift_operand]);

    // General expression operand (registers, labels, numbers, `(%rax)`, `v0.b[0]`, `r0!`, `zmm0{k1}{z}`, `printf@PLT`)
    g.production(operand_core, [expr, opt_decorators]);
    g.production(operand_core, [expr, bang]);

    // --- Expressions (C/GAS precedence, conflict-free) ---
    g.production(expr, [or_expr]);

    g.production(or_expr, [and_expr]);
    g.production(logical_or_expr, [or_expr, or_or, and_expr]);
    g.production(or_expr, [logical_or_expr]);

    g.production(and_expr, [bitor_expr]);
    g.production(logical_and_expr, [and_expr, and_and, bitor_expr]);
    g.production(and_expr, [logical_and_expr]);

    g.production(bitor_expr, [bitxor_expr]);
    g.production(bitwise_or_expr, [bitor_expr, pipe, bitxor_expr]);
    g.production(bitor_expr, [bitwise_or_expr]);

    g.production(bitxor_expr, [bitand_expr]);
    g.production(bitwise_xor_expr, [bitxor_expr, caret, bitand_expr]);
    g.production(bitxor_expr, [bitwise_xor_expr]);

    g.production(bitand_expr, [cmp_expr]);
    g.production(bitwise_and_expr, [bitand_expr, amp, cmp_expr]);
    g.production(bitand_expr, [bitwise_and_expr]);

    g.production(cmp_expr, [shift_expr]);
    for op in [eq_eq, bang_eq, lt, lt_eq, gt, gt_eq] {
        g.production(comparison_expr, [cmp_expr, op, shift_expr]);
    }
    g.production(cmp_expr, [comparison_expr]);

    g.production(shift_expr, [add_expr]);
    for op in [shl, shr] {
        g.production(shift_bin_expr, [shift_expr, op, add_expr]);
    }
    g.production(shift_expr, [shift_bin_expr]);

    g.production(add_expr, [mul_expr]);
    for op in [plus, minus] {
        g.production(additive_expr, [add_expr, op, mul_expr]);
    }
    g.production(add_expr, [additive_expr]);

    g.production(mul_expr, [unary_expr]);
    for op in [star, slash, percent] {
        g.production(multiplicative_expr, [mul_expr, op, unary_expr]);
    }
    g.production(mul_expr, [multiplicative_expr]);

    g.production(unary_expr, [postfix_expr]);
    g.production(unary_node, [minus, unary_expr]);
    g.production(unary_node, [plus, unary_expr]);
    g.production(unary_node, [tilde, unary_expr]);
    g.production(unary_node, [bang, unary_expr]);
    g.production(unary_node, [datalabel_kw, unary_expr]);
    g.production(unary_expr, [unary_node]);

    // Relocation prefixes (`@progbits`, `@function`, `:lo12:sym`, `:got_lo12:sym`)
    let prefix_reloc = g.nonterminal("prefix_relocation", false);
    g.production(prefix_reloc, [at, word_ident]);
    g.production(prefix_reloc, [reloc_op, postfix_expr]);
    g.production(unary_expr, [prefix_reloc]);

    // Postfix expressions:
    // - `sym@PLT`, `foo@GOTPCREL`, `sym@PAGEOFF`, `foo@GOTPCREL(%rip)`, `(N+0)@l(%r11)`
    // - `v0.b[0]`, `foo[rip]`, `JSAMPARRAY [rsi + 4]`
    // - `CNAME(foo)`, `16(%rbp)`, `L(pc1)(%ebx, %ecx, 8)`, `%lo(sym)(a0)`, `PLT(C(abort))`
    // - NASM token pasting `PD_DESCALE_P %+ %9`
    g.production(postfix_expr, [primary_expr]);
    g.production(relocation, [postfix_expr, at, word_ident]);
    g.production(postfix_expr, [relocation]);
    g.production(postfix_expr, [postfix_expr, lbracket, expr, rbracket]);
    g.production(postfix_expr, [postfix_expr, lparen, att_tail, rparen]);
    g.production(postfix_expr, [postfix_expr, nasm_paste, primary_expr]);

    g.production(primary_expr, [word_ident]);
    g.production(primary_expr, [prefix_kw]);
    g.production(primary_expr, [dot_ident]);
    g.production(primary_expr, [dot]);
    g.production(primary_expr, [register]);
    g.production(primary_expr, [int_lit]);
    g.production(primary_expr, [nasm_hex_lit]);
    g.production(primary_expr, [float_lit]);
    g.production(primary_expr, [local_label_ref]);
    g.production(primary_expr, [string_lit]);
    g.production(primary_expr, [char_lit]);
    g.production(primary_expr, [nasm_string_lit]);
    g.production(primary_expr, [macro_param]);
    g.production(primary_expr, [nasm_macro_param]);
    g.production(primary_expr, [nasm_local_label]);
    g.production(paren_expr, [lparen, expr, rparen]);
    g.production(primary_expr, [paren_expr]);

    // MetaG / ARM bracket immediate offset (`[A0FrP+#-20]`)
    g.production(additive_expr, [add_expr, plus, hash, unary_expr]);
    // AIX / NASM location counter & MIPS `$L` symbol subtraction (`LFB..0-$`, `$LECIE0-$LSCIE0`)
    g.production(additive_expr, [add_expr, minus, dollar]);
    g.production(additive_expr, [add_expr, minus, dollar, word_ident]);

    g.production(opt_expr_list, []);
    g.production(opt_expr_list, [expr_list]);
    g.production(expr_list, [expr]);
    g.production(expr_list, [expr_list, comma, expr]);

    g.compile()
        .expect("assembly grammar compiles without conflicts")
}

fn not_bytes(excluded: &[u8]) -> Regex {
    let mut allowed = Vec::with_capacity(256 - excluded.len());
    for byte in 0u8..=255 {
        if !excluded.contains(&byte) {
            allowed.push(byte);
        }
    }
    Regex::bytes(&allowed)
}

fn ci_word(word: &str) -> Regex {
    Regex::sequence(word.bytes().map(|b| {
        if b.is_ascii_alphabetic() {
            Regex::bytes([b.to_ascii_lowercase(), b.to_ascii_uppercase()])
        } else {
            Regex::byte(b)
        }
    }))
}

fn block_comment_pattern() -> Regex {
    let star = Regex::byte(b'*');
    let body = Regex::choice([
        not_bytes(b"*"),
        Regex::sequence([star.clone().one_or_more(), not_bytes(b"*/")]),
    ])
    .zero_or_more();
    Regex::sequence([
        Regex::literal("/*"),
        body,
        star.one_or_more(),
        Regex::byte(b'/'),
    ])
}

fn preprocessor_pattern() -> Regex {
    let gap = Regex::bytes(b" \t").zero_or_more();
    let keyword = Regex::choice(
        [
            "define", "undef", "include", "ifdef", "ifndef", "if", "elifdef", "elifndef", "elif",
            "else", "endif", "pragma", "error", "warning", "line",
        ]
        .map(Regex::literal),
    );
    let cont_or_char = Regex::choice([
        block_comment_pattern(),
        not_bytes(b"\r\n\\"),
        Regex::sequence([
            Regex::byte(b'\\'),
            Regex::choice([
                Regex::sequence([Regex::byte(b'\r').optional(), Regex::byte(b'\n')]),
                not_bytes(b"\r\n"),
            ]),
        ]),
    ]);
    let trailing =
        Regex::sequence([Regex::bytes(b" \t(/*<\"'"), cont_or_char.zero_or_more()]).optional();
    let kw_dir = Regex::sequence([Regex::byte(b'#'), gap.clone(), keyword, trailing]);
    // Also accept GCC/Clang linemarkers (`# 1 "file.S"`).
    let line_marker = Regex::sequence([
        Regex::byte(b'#'),
        gap,
        Regex::range(b'0', b'9').one_or_more(),
        not_bytes(b"\r\n").zero_or_more(),
    ]);
    Regex::choice([kw_dir, line_marker])
}

fn ident_start() -> Regex {
    Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
    ])
}

fn ident_continue() -> Regex {
    Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::bytes(b"_.$"),
        macro_param_pattern(),
    ])
}

fn identifier_pattern() -> Regex {
    Regex::sequence([ident_start(), ident_continue().zero_or_more()])
}

fn macro_call_open_pattern() -> Regex {
    let body = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::byte(b'_'),
    ]);
    Regex::sequence([ident_start(), body.zero_or_more(), Regex::byte(b'(')])
}

fn reloc_op_pattern() -> Regex {
    Regex::sequence([
        Regex::byte(b':'),
        ident_start(),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::range(b'0', b'9'),
            Regex::byte(b'_'),
        ])
        .zero_or_more(),
        Regex::byte(b':'),
    ])
}

fn dot_identifier_pattern() -> Regex {
    let lead_ident = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::bytes(b"_$"),
    ]);
    let digit_prefixed = Regex::sequence([
        Regex::range(b'0', b'9').one_or_more(),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::byte(b'_'),
        ]),
    ]);
    Regex::sequence([
        Regex::byte(b'.'),
        Regex::byte(b'.').optional(),
        Regex::choice([lead_ident, digit_prefixed]),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::range(b'0', b'9'),
            Regex::bytes(b"_.$"),
            macro_param_pattern(),
        ])
        .zero_or_more(),
    ])
}

fn nasm_preprocessor_pattern() -> Regex {
    let gap = Regex::bytes(b" \t").zero_or_more();
    let keyword = Regex::choice(
        [
            "include",
            "define",
            "xdefine",
            "idefine",
            "ixdefine",
            "undef",
            "assign",
            "iassign",
            "ifdef",
            "ifndef",
            "ifctx",
            "ifidni",
            "ifidn",
            "ifid",
            "ifnum",
            "ifstr",
            "ifmacro",
            "ifenv",
            "if",
            "elifdef",
            "elifndef",
            "elifctx",
            "elifidni",
            "elifidn",
            "elifid",
            "elifnum",
            "elifstr",
            "elifmacro",
            "elifenv",
            "elif",
            "else",
            "endif",
            "macro",
            "imacro",
            "endmacro",
            "endm",
            "unmacro",
            "defstr",
            "idefstr",
            "deftok",
            "ideftok",
            "strcat",
            "strlen",
            "substr",
            "push",
            "pop",
            "repl",
            "rep",
            "endrep",
            "exitrep",
            "exitmacro",
            "error",
            "warning",
            "info",
            "pragma",
            "line",
            "use",
            "local",
            "rotate",
            "arg",
            "stacksize",
            "pathsearch",
            "depend",
            "alias",
        ]
        .map(ci_word),
    );
    let cont_or_char = Regex::choice([
        block_comment_pattern(),
        not_bytes(b"\r\n\\"),
        Regex::sequence([
            Regex::byte(b'\\'),
            Regex::choice([
                Regex::sequence([Regex::byte(b'\r').optional(), Regex::byte(b'\n')]),
                not_bytes(b"\r\n"),
            ]),
        ]),
    ]);
    let trailing =
        Regex::sequence([Regex::bytes(b" \t(/*<\"'$%"), cont_or_char.zero_or_more()]).optional();
    Regex::sequence([Regex::byte(b'%'), gap, keyword, trailing])
}

fn branch_hint_mnemonic_pattern() -> Regex {
    let body = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::byte(b'_'),
    ]);
    Regex::sequence([ident_start(), body.zero_or_more(), Regex::bytes(b"+-")])
}

fn qualified_mnemonic_pattern() -> Regex {
    let seg = Regex::sequence([
        ident_start(),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::range(b'0', b'9'),
            Regex::byte(b'_'),
        ])
        .zero_or_more(),
    ]);
    let suffix = Regex::sequence([Regex::byte(b','), seg.clone()]);
    Regex::sequence([seg, suffix.clone(), suffix.optional()])
}

fn post_inc_plus_pattern() -> Regex {
    Regex::sequence([
        Regex::byte(b'+'),
        Regex::bytes(b" \t").zero_or_more(),
        Regex::bytes(b",;\r\n"),
    ])
}

fn post_inc_bracket_plus_pattern() -> Regex {
    Regex::sequence([
        Regex::byte(b'+'),
        Regex::bytes(b" \t").zero_or_more(),
        Regex::byte(b']'),
    ])
}

fn rparen_post_inc_pattern() -> Regex {
    Regex::sequence([
        Regex::byte(b')'),
        Regex::byte(b'+'),
        Regex::bytes(b" \t").zero_or_more(),
        Regex::bytes(b",;\r\n"),
    ])
}

fn nasm_hex_pattern() -> Regex {
    let hex_digit = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    Regex::sequence([
        Regex::range(b'0', b'9'),
        Regex::choice([hex_digit, Regex::byte(b'_')]).zero_or_more(),
        Regex::bytes(b"hH"),
    ])
}

fn nasm_macro_param_pattern() -> Regex {
    Regex::sequence([
        Regex::byte(b'%'),
        Regex::bytes(b"+-").optional(),
        Regex::range(b'0', b'9').one_or_more(),
    ])
}

fn nasm_local_label_pattern() -> Regex {
    Regex::sequence([
        Regex::literal("%%"),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::bytes(b"_."),
        ]),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::range(b'0', b'9'),
            Regex::bytes(b"_."),
        ])
        .zero_or_more(),
    ])
}

fn nasm_string_pattern() -> Regex {
    let item = Regex::choice([
        not_bytes(b"'\\\r\n"),
        Regex::sequence([Regex::byte(b'\\'), not_bytes(b"\r\n")]),
    ]);
    Regex::sequence([Regex::byte(b'\''), item.zero_or_more(), Regex::byte(b'\'')])
}

fn nasm_fastcall_pattern() -> Regex {
    let body = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::byte(b'_'),
    ]);
    Regex::sequence([
        Regex::byte(b'@'),
        ident_start(),
        body.zero_or_more(),
        Regex::byte(b'@'),
        Regex::range(b'0', b'9').one_or_more(),
    ])
}

fn nasm_empty_comma_pattern() -> Regex {
    Regex::sequence([
        Regex::byte(b','),
        Regex::bytes(b" \t").zero_or_more(),
        Regex::byte(b','),
    ])
}

fn register_pattern() -> Regex {
    Regex::sequence([
        Regex::byte(b'%'),
        Regex::choice([Regex::range(b'a', b'z'), Regex::range(b'A', b'Z')]),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::range(b'0', b'9'),
            Regex::bytes(b"_."),
        ])
        .zero_or_more(),
    ])
}

fn macro_param_pattern() -> Regex {
    Regex::sequence([
        Regex::byte(b'\\'),
        Regex::choice([
            Regex::sequence([
                ident_start(),
                Regex::choice([
                    Regex::range(b'a', b'z'),
                    Regex::range(b'A', b'Z'),
                    Regex::range(b'0', b'9'),
                    Regex::byte(b'_'),
                ])
                .zero_or_more(),
            ]),
            Regex::byte(b'@'),
            Regex::literal("()"),
        ]),
    ])
}

fn integer_pattern() -> Regex {
    let hex_digit = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let hex = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"xX"),
        hex_digit.one_or_more(),
    ]);
    let bin = Regex::sequence([
        Regex::byte(b'0'),
        Regex::bytes(b"bB"),
        Regex::bytes(b"01").one_or_more(),
    ]);
    let dec = Regex::range(b'0', b'9').one_or_more();
    Regex::choice([hex, bin, dec])
}

fn local_label_ref_pattern() -> Regex {
    Regex::sequence([Regex::range(b'0', b'9').one_or_more(), Regex::bytes(b"fb")])
}

fn float_pattern() -> Regex {
    let digits = Regex::range(b'0', b'9').one_or_more();
    let exp = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
        digits.clone(),
    ]);
    Regex::sequence([digits.clone(), Regex::byte(b'.'), digits, exp.optional()])
}

fn string_pattern() -> Regex {
    let item = Regex::choice([
        not_bytes(b"\"\\\r\n"),
        Regex::sequence([Regex::byte(b'\\'), not_bytes(b"\r\n")]),
    ]);
    Regex::sequence([Regex::byte(b'"'), item.zero_or_more(), Regex::byte(b'"')])
}

fn char_pattern() -> Regex {
    let item = Regex::choice([
        not_bytes(b"'\\\r\n"),
        Regex::sequence([Regex::byte(b'\\'), not_bytes(b"\r\n")]),
    ]);
    Regex::sequence([Regex::byte(b'\''), item, Regex::byte(b'\'')])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_is_stable() {
        let a = grammar() as *const _;
        assert_eq!(a, grammar() as *const _);
        assert_eq!(grammar().abi_version, ironoak_abi::MODE_ABI_VERSION);
        assert_eq!(mode_grammar().mode_count, 6);
    }

    #[test]
    fn grammar_has_named_syntax_nodes() {
        let owned = tables();
        let names = owned.symbol_names();
        let flags = owned.symbol_flags();
        for name in [
            "program",
            "preprocessor_directive",
            "label",
            "macro_invocation",
            "directive",
            "directive_name",
            "directive_arg",
            "assignment",
            "instruction",
            "instruction_prefix",
            "mnemonic",
            "operand",
            "immediate",
            "register",
            "memory_operand",
            "size_specifier",
            "register_list",
            "shift_operand",
            "relocation",
            "indirect_operand",
            "identifier",
            "dot_identifier",
            "local_label_ref",
            "integer",
            "float",
            "string",
            "char_literal",
            "macro_param",
        ] {
            let index = names
                .iter()
                .position(|value| value.as_ref() == name)
                .unwrap_or_else(|| panic!("missing named node {name}"));
            assert_ne!(
                flags[index] & ironoak_abi::SYMBOL_NAMED,
                0,
                "unnamed {name}"
            );
        }
    }

    #[test]
    fn gnu_gas_arch_extensions_compile_conflict_free() {
        let owned = tables();
        let names = owned.symbol_names();
        for expected in ["att_arg", "memory_operand", "directive_arg", "mnemonic"] {
            assert!(
                names.iter().any(|name| name.as_ref() == expected),
                "missing expected assembly symbol {expected}"
            );
        }
        // Verify ABI-2 mode tables contain the 4 GAS modes + 2 NASM/MASM modes.
        assert_eq!(mode_grammar().mode_count, 6);
    }

    #[test]
    fn nasm_masm_and_gas_mode_transitions_are_configured() {
        let mg = mode_grammar();
        let owned = tables();
        let names = owned.symbol_names();
        let actions = unsafe {
            std::slice::from_raw_parts(
                mg.mode_actions,
                mg.mode_count as usize * mg.common.terminal_count as usize,
            )
        };
        let tcount = mg.common.terminal_count as usize;
        let find_sym = |name: &str| {
            names
                .iter()
                .position(|s| s.as_ref() == name)
                .unwrap_or_else(|| panic!("missing symbol {name}"))
        };

        let semi = find_sym(";");
        let newline = find_sym("newline");
        let nasm_pp = find_sym("nasm_preprocessor_directive");
        let masm_kw = find_sym("masm_directive_keyword");
        let post_inc = find_sym("post_inc_plus");
        let post_inc_bracket = find_sym("post_inc_bracket_plus");
        let empty_comma = find_sym("nasm_empty_comma");

        // Line-start `;` and `%include`/`%define` switch persistently from DEFAULT (0) to nasm_start (4).
        let nasm_pp_act = actions[nasm_pp];
        assert_eq!(
            nasm_pp_act.operation & ironoak_abi::MODE_OPERATION_MASK,
            MODE_SWITCH
        );
        assert_eq!(nasm_pp_act.target, 4);

        // `masm_directive_keyword` switches persistently from DEFAULT (0) to nasm_body (5).
        let masm_act = actions[masm_kw];
        assert_eq!(
            masm_act.operation & ironoak_abi::MODE_OPERATION_MASK,
            MODE_SWITCH
        );
        assert_eq!(masm_act.target, 5);

        // GAS mid-line `;` (modes 1, 2, 3) resets to DEFAULT (0).
        for gas_mid in [1usize, 2, 3] {
            let act = actions[gas_mid * tcount + semi];
            assert_eq!(
                act.operation & ironoak_abi::MODE_OPERATION_MASK,
                MODE_SWITCH
            );
            assert_eq!(act.target, 0);
        }

        // Inside nasm_body (5), newline returns to nasm_start (4), never GAS DEFAULT (0).
        let nl_act = actions[5 * tcount + newline];
        assert_eq!(
            nl_act.operation & ironoak_abi::MODE_OPERATION_MASK,
            MODE_SWITCH
        );
        assert_eq!(nl_act.target, 4);

        // Prefix lookahead tokens emit strictly 1 byte.
        assert_eq!(
            actions[tcount + post_inc].operation >> ironoak_abi::MODE_PREFIX_SHIFT,
            1
        );
        for mid in [1usize, 2, 3, 5] {
            assert_eq!(
                actions[mid * tcount + post_inc_bracket].operation
                    >> ironoak_abi::MODE_PREFIX_SHIFT,
                1
            );
        }
        assert_eq!(
            actions[5 * tcount + empty_comma].operation >> ironoak_abi::MODE_PREFIX_SHIFT,
            1
        );
    }
}
