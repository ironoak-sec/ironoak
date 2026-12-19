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

    // Two lexer modes:
    // - LexerMode::DEFAULT: statement start (recognizes `#ifdef`/`#define` preprocessor lines,
    //   `#` full-line comments, and `MACRO(` heads without conflicting with `movq (%rdi), %rsi`).
    // - body_mode: mid-statement (recognizes `#` as immediate prefix while still skipping
    //   `# ...` / `##...` inline comments, `// ...`, and `/* ... */`).
    let body_mode = g.lexer_mode("body");
    let both_modes = [LexerMode::DEFAULT, body_mode];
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
    // At line start only, `@...` (ARM GAS), `|...` (m68k/m88k GAS), and `!...` (SH GAS)
    // are line comments. Restricting to DEFAULT mode leaves `sym@PLT`, `@progbits`, `|`,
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

    g.set_token_modes(whitespace, &both_modes);
    g.set_token_modes(line_continuation, &both_modes);
    g.set_token_modes(line_comment_slash, &both_modes);
    g.set_token_modes(block_comment, &both_modes);
    g.set_token_modes(line_comment_hash_start, &[LexerMode::DEFAULT]);
    g.set_token_modes(line_comment_hash_body, &[body_mode]);
    g.set_token_modes(line_comment_arch_start, &[LexerMode::DEFAULT]);
    g.set_token_modes(line_comment_at_body, &[body_mode]);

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

    // --- Line-start C-macro call/label head (`ENTRY(` with zero whitespace before `(`) ---
    let macro_call_open = g.terminal("macro_call_open", macro_call_open_pattern(), false);

    // --- Literals & identifiers ---
    let register = g.terminal("register", register_pattern(), true);
    let reloc_op = g.terminal("relocation_operator", reloc_op_pattern(), true);
    let dot_ident = g.terminal("dot_identifier", dot_identifier_pattern(), true);
    let ident = g.terminal("identifier", identifier_pattern(), true);
    let macro_param = g.terminal("macro_param", macro_param_pattern(), true);
    let float_lit = g.terminal("float", float_pattern(), true);
    let local_label_ref = g.terminal("local_label_ref", local_label_ref_pattern(), true);
    let int_lit = g.terminal("integer", integer_pattern(), true);
    let string_lit = g.terminal("string", string_pattern(), true);
    let char_lit = g.terminal("char_literal", char_pattern(), true);

    // --- Multi-char operators ---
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
    g.set_token_modes(preproc_dir, &[LexerMode::DEFAULT]);
    g.set_token_modes(macro_call_open, &[LexerMode::DEFAULT]);
    g.set_token_modes(hash, &[body_mode]);
    g.set_token_modes(reloc_op, &[body_mode]);

    let shared_tokens = [
        newline,
        semi,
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
        g.set_token_modes(tok, &both_modes);
    }

    // --- Mode transitions ---
    // Any statement-starting token (except newline/semi/preprocessor_directive) switches to body_mode.
    for tok in [
        macro_call_open,
        prefix_kw,
        dot_ident,
        ident,
        ptr_kw,
        int_lit,
        dot,
        macro_param,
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
    // Newline or `;` resets back to line-start mode.
    for tok in [newline, semi] {
        g.mode_action(
            body_mode,
            tok,
            ModeAction {
                operation: MODE_SWITCH,
                target: LexerMode::DEFAULT.id(),
            },
        );
    }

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
    g.production(word_ident, [ptr_kw]);

    // --- Statements ---
    // 1. Preprocessor directive (`#define`, `#ifdef`, `#if`, `#endif`, ...)
    g.production(statement, [preproc_dir]);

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
    g.production(macro_arg, [word_ident, lparen, opt_macro_args, rparen]);
    g.production(macro_arg, [directive_atom_seq]);
    g.production(label, [macro_call_open, opt_macro_args, rparen, colon]);
    g.production(macro_invocation, [macro_call_open, opt_macro_args, rparen]);
    g.production(statement, [macro_invocation]);

    // 3. Standard labels (`foo:`, `.Lbar:`, `1:`, `lock:`, `ptr:`)
    g.production(label, [word_ident, colon]);
    g.production(label, [prefix_kw, colon]);
    g.production(label, [dot_ident, colon]);
    g.production(label, [int_lit, colon]);
    g.production(label, [macro_param, colon]);

    // A statement may be a label alone, or a label followed by another label/directive/instruction/assignment.
    g.production(statement, [label]);
    g.production(statement, [label, rest_of_line]);

    // 4. Directives (`.text`, `.globl ...`, `.section ...`, ...)
    g.production(directive_name, [dot_ident]);
    g.production(directive, [directive_name]);
    g.production(directive, [directive_name, directive_args]);
    g.production(statement, [directive]);

    // 5. Assignments (`FOO = 16`, `.Lfoo = . - bar`, `. = . + 16`)
    g.production(assignment, [word_ident, eq, expr]);
    g.production(assignment, [prefix_kw, eq, expr]);
    g.production(assignment, [dot_ident, eq, expr]);
    g.production(assignment, [dot, eq, expr]);
    g.production(statement, [assignment]);

    // 6. Instructions (`ret`, `mov x0, #1`, `lock cmpxchg [rdi], rsi`, `rep movsb`, `\macro_op x0`)
    g.production(mnemonic, [word_ident]);
    g.production(mnemonic, [word_ident, slash, word_ident]);
    g.production(mnemonic, [macro_param]);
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
    g.production(directive_arg, [register_list]);
    g.production(directive_arg, [word_ident, lparen, opt_expr_list, rparen]);
    g.production(directive_arg, [register, lparen, opt_expr_list, rparen]);
    g.production(directive_arg, [directive_atom_seq]);
    g.production(directive_arg, [directive_atom_seq, eq]);
    g.production(directive_arg, [directive_atom_seq, eq, expr]);

    g.production(directive_atom, [word_ident]);
    g.production(directive_atom, [prefix_kw]);
    g.production(directive_atom, [dot_ident]);
    g.production(directive_atom, [int_lit]);
    g.production(directive_atom, [string_lit]);
    g.production(directive_atom, [char_lit]);
    g.production(directive_atom, [macro_param]);

    // At least 2 space-separated atoms (1 atom parses cleanly via `expr`).
    g.production(directive_atom_seq, [directive_atom, directive_atom]);
    g.production(directive_atom_seq, [directive_atom_seq, directive_atom]);

    // --- Instruction Operands ---
    g.production(operand_list, [operand]);
    g.production(operand_list, [operand_list, comma, tail_operand]);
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
    g.production(reg_list_items, [expr]);
    g.production(reg_list_items, [reg_list_items, comma, expr]);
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

    // Bracket memory operand (`[sp]`, `[sp, #-192]!`, `[rbp + rax*8 - 16]`, `[x1, x2, lsl #3]`)
    g.production(bracket_item, [expr]);
    g.production(bracket_item, [immediate]);
    g.production(bracket_item, [shift_operand]);
    g.production(bracket_items, [bracket_item]);
    g.production(bracket_items, [bracket_items, comma, bracket_item]);
    g.production(bracket_mem, [lbracket, bracket_items, rbracket]);
    g.production(bracket_mem, [lbracket, bracket_items, rbracket, bang]);

    // Intel size specifier (`dword ptr`, `qword ptr`, `byte ptr`, `xmmword ptr`, ...)
    g.production(size_specifier, [ident, ptr_kw]);
    g.production(sized_target, [bracket_mem]);
    g.production(sized_target, [word_ident, colon, bracket_mem]);
    g.production(sized_target, [register, colon, bracket_mem]);
    g.production(sized_target, [word_ident, bracket_mem]);
    g.production(sized_target, [dot_ident, bracket_mem]);

    // Segment-prefixed memory / offset targets (`fs:[0x28]`, `%fs:0x28`, `%gs:(%rax)`, `%fs:0x28(%rip)`)
    g.production(seg_target, [bracket_mem]);
    g.production(seg_target, [expr]);
    g.production(seg_target, [expr, lparen, att_tail, rparen]);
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
    // SuperH `@` pre-decrement and indexed addressing (`@-r4`, `@(4+8,r6)`).
    // (Post-increment `@r4+` and m68k `(%sp)+` conflict with binary `+` in pure LR(1).)
    g.production(memory_operand, [at, minus, expr]);
    g.production(memory_operand, [at, lparen, att_tail, rparen]);
    g.production(
        memory_operand,
        [expr, lparen, att_tail, rparen, opt_decorators],
    );
    g.production(
        memory_operand,
        [
            expr,
            lparen,
            att_tail,
            rparen,
            lparen,
            att_tail,
            rparen,
            opt_decorators,
        ],
    );

    // Allow MIPS/Alpha/LoongArch `$reg` and nested GAS `%hi(%neg(%gp_rel(sym)))` inside `(...)`.
    let att_arg = g.nonterminal("att_arg", false);
    g.production(att_arg, [expr]);
    g.production(att_arg, [dollar, expr]);
    g.production(att_arg, [register, lparen, att_arg, rparen]);
    g.production(opt_expr, []);
    g.production(opt_expr, [att_arg]);
    g.production(att_tail, [opt_expr]);
    g.production(att_tail, [opt_expr, comma, opt_expr]);
    g.production(att_tail, [opt_expr, comma, opt_expr, comma, opt_expr]);

    g.production(operand_core, [memory_operand]);

    // Shift / extend / Intel modifier operands:
    // `lsl #3`, `uxtw #2`, `ror #16`, `lsl r3`, `offset sym`, `short .Lfoo`, `offset flat:sym`
    g.production(shift_operand, [ident, immediate]);
    g.production(shift_operand, [ident, ident]);
    g.production(shift_operand, [ident, dot_ident]);
    g.production(shift_operand, [ident, ident, colon, expr]);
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
    g.production(unary_expr, [unary_node]);

    // Relocation prefixes (`@progbits`, `@function`, `:lo12:sym`, `:got_lo12:sym`)
    g.production(relocation, [at, word_ident]);
    g.production(relocation, [reloc_op, postfix_expr]);
    g.production(unary_expr, [relocation]);

    // Postfix expressions:
    // - `sym@PLT`, `foo@GOTPCREL`, `sym@PAGEOFF`
    // - `v0.b[0]`, `foo[rip]`
    g.production(postfix_expr, [primary_expr]);
    g.production(relocation, [postfix_expr, at, word_ident]);
    g.production(postfix_expr, [postfix_expr, lbracket, expr, rbracket]);

    g.production(primary_expr, [word_ident]);
    g.production(primary_expr, [prefix_kw]);
    g.production(primary_expr, [dot_ident]);
    g.production(primary_expr, [dot]);
    g.production(primary_expr, [register]);
    g.production(primary_expr, [int_lit]);
    g.production(primary_expr, [float_lit]);
    g.production(primary_expr, [local_label_ref]);
    g.production(primary_expr, [string_lit]);
    g.production(primary_expr, [char_lit]);
    g.production(primary_expr, [macro_param]);
    g.production(paren_expr, [lparen, expr, rparen]);
    g.production(primary_expr, [paren_expr]);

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
        Regex::bytes(b"_."),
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
    Regex::sequence([
        Regex::byte(b'.'),
        Regex::choice([
            Regex::range(b'a', b'z'),
            Regex::range(b'A', b'Z'),
            Regex::bytes(b"_$"),
        ]),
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
        assert_eq!(mode_grammar().mode_count, 2);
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
        // Verify ABI-2 mode tables remain strictly 2 modes (line-start vs body).
        assert_eq!(mode_grammar().mode_count, 2);
    }
}
