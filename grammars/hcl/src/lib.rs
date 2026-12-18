//! HCL 2.0 (HashiCorp Configuration Language) grammar tables for the Ironoak assembly parser.
//!
//! Uses ABI 2 (`ModeGrammar`) to support:
//! - Bodies, attributes, nested labeled blocks (including one-line blocks), and `#`/`//`/`/* */` comments.
//! - Full expression grammar: conditional `? :`, logical/comparison/arithmetic/unary operators,
//!   tuples, objects (`=` or `:`), `for` tuple/object expressions (with `...` grouping and `if`),
//!   attribute/index/splat (`.*`, `[*]`, legacy `.0`), and function calls (with `...` expansion
//!   and `provider::namespace::fn` syntax).
//! - Quoted templates (`"..."`) and arbitrary-identifier heredocs (`<<EOF` / `<<-EOF`) with
//!   nested `${...}` interpolations, `%{ if ... }...%{ else }...%{ endif }` / `%{ for ... }...%{ endfor }`
//!   directives, and `~` whitespace-strip markers.

use std::sync::OnceLock;

use ironoak_abi::{
    CAPTURE_STRIP_WHITESPACE, Grammar, MODE_BEGIN, MODE_CLOSE, MODE_OPEN, MODE_POP, MODE_PUSH,
    ModeAction, ModeGrammar,
};
use ironoak_grammar::{GrammarBuilder, LexerMode, OwnedGrammar, Regex};

/// Returns immutable HCL grammar tables that remain valid for the life of the process.
pub fn grammar() -> &'static Grammar {
    &mode_grammar().common
}

/// Returns HCL's immutable context-sensitive lexer mode tables.
pub fn mode_grammar() -> &'static ModeGrammar {
    tables()
        .as_mode_abi()
        .expect("HCL grammar uses lexer modes")
}

/// Returns owned compiled HCL grammar tables.
pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(build)
}

fn build() -> OwnedGrammar {
    let mut g = GrammarBuilder::new();
    let tok = |g: &mut GrammarBuilder, name: &str, regex: Regex| g.terminal(name, regex, false);

    // Lexer modes:
    // - DEFAULT: bodies, blocks, objects, line-level expressions (newline is a token).
    // - paren_mode: inside (...) and [...] (newlines are skipped; { pushes DEFAULT).
    // - interp_mode: inside ${...} and %{...} (newlines are skipped; } / ~} pops back).
    // - string_mode: inside "..." quoted templates.
    // - heredoc_cap_mode / heredoc_indent_cap_mode: captures <<IDENT / <<-IDENT delimiter.
    // - heredoc_body_mode: raw heredoc lines with dynamic closing delimiter & interpolations.
    let paren_mode = g.lexer_mode("paren");
    let interp_mode = g.lexer_mode("interp");
    let string_mode = g.lexer_mode("string");
    let heredoc_cap_mode = g.lexer_mode("heredoc_cap");
    let heredoc_indent_cap_mode = g.lexer_mode("heredoc_indent_cap");
    let heredoc_body_mode = g.lexer_mode("heredoc_body");

    let code_modes = [LexerMode::DEFAULT, paren_mode, interp_mode];
    let skip_nl_modes = [paren_mode, interp_mode];
    let cap_modes = [heredoc_cap_mode, heredoc_indent_cap_mode];
    let template_modes = [string_mode, heredoc_body_mode];

    // Whitespace and comments.
    let hws = g.skip("whitespace", Regex::bytes(b" \t\r").one_or_more());
    let line_comment = g.skip(
        "line_comment",
        Regex::sequence([
            Regex::choice([Regex::byte(b'#'), Regex::literal("//")]),
            any_except(b"\r\n").zero_or_more(),
        ]),
    );
    let block_comment = g.skip("block_comment", block_comment_pattern());
    let skip_newline = g.skip("skip_newline", newline_pattern());
    let newline = tok(&mut g, "newline", newline_pattern());

    g.set_token_modes(hws, &code_modes);
    g.set_token_modes(line_comment, &code_modes);
    g.set_token_modes(block_comment, &code_modes);
    g.set_token_modes(newline, &[LexerMode::DEFAULT]);
    g.set_token_modes(skip_newline, &skip_nl_modes);

    // Activate any pending captured heredoc body right after the header line's newline.
    g.mode_action(
        LexerMode::DEFAULT,
        newline,
        ModeAction {
            operation: MODE_BEGIN,
            target: 0,
        },
    );
    for mode in skip_nl_modes {
        g.mode_action(
            mode,
            skip_newline,
            ModeAction {
                operation: MODE_BEGIN,
                target: 0,
            },
        );
    }

    // Punctuation & delimiters.
    let lbrace = tok(&mut g, "{", Regex::literal("{"));
    let rbrace = tok(&mut g, "}", Regex::literal("}"));
    let lbrack = tok(&mut g, "[", Regex::literal("["));
    let rbrack = tok(&mut g, "]", Regex::literal("]"));
    let lparen = tok(&mut g, "(", Regex::literal("("));
    let rparen = tok(&mut g, ")", Regex::literal(")"));
    let comma = tok(&mut g, ",", Regex::literal(","));
    let dot = tok(&mut g, ".", Regex::literal("."));
    let ellipsis = tok(&mut g, "...", Regex::literal("..."));
    let double_colon = tok(&mut g, "::", Regex::literal("::"));
    let colon = tok(&mut g, ":", Regex::literal(":"));
    let question = tok(&mut g, "?", Regex::literal("?"));
    let fat_arrow = tok(&mut g, "=>", Regex::literal("=>"));
    let eq = tok(&mut g, "=", Regex::literal("="));

    // Operators.
    let or_or = tok(&mut g, "||", Regex::literal("||"));
    let and_and = tok(&mut g, "&&", Regex::literal("&&"));
    let eq_eq = tok(&mut g, "==", Regex::literal("=="));
    let not_eq = tok(&mut g, "!=", Regex::literal("!="));
    let lt_eq = tok(&mut g, "<=", Regex::literal("<="));
    let gt_eq = tok(&mut g, ">=", Regex::literal(">="));
    let lt = tok(&mut g, "<", Regex::literal("<"));
    let gt = tok(&mut g, ">", Regex::literal(">"));
    let plus = tok(&mut g, "+", Regex::literal("+"));
    let minus = tok(&mut g, "-", Regex::literal("-"));
    let star = tok(&mut g, "*", Regex::literal("*"));
    let slash = tok(&mut g, "/", Regex::literal("/"));
    let percent = tok(&mut g, "%", Regex::literal("%"));
    let bang = tok(&mut g, "!", Regex::literal("!"));

    // Template & heredoc delimiters.
    let quote_open = tok(&mut g, "\"", Regex::literal("\""));
    let quote_close = tok(&mut g, "quote_close", Regex::literal("\""));
    let heredoc_open = tok(&mut g, "<<", Regex::literal("<<"));
    let heredoc_indent_open = tok(&mut g, "<<-", Regex::literal("<<-"));
    let heredoc_ident = g.terminal("heredoc_identifier", ident_pattern(), true);
    let heredoc_close = g.terminal("heredoc_close", Regex::choice([]), true);
    let interp_open = tok(
        &mut g,
        "${",
        Regex::choice([Regex::literal("${~"), Regex::literal("${")]),
    );
    let dir_else = tok(
        &mut g,
        "directive_else",
        Regex::sequence([
            Regex::literal("%{"),
            Regex::byte(b'~').optional(),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::literal("else"),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::byte(b'~').optional(),
            Regex::byte(b'}'),
        ]),
    );
    let dir_endif = tok(
        &mut g,
        "directive_endif",
        Regex::sequence([
            Regex::literal("%{"),
            Regex::byte(b'~').optional(),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::literal("endif"),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::byte(b'~').optional(),
            Regex::byte(b'}'),
        ]),
    );
    let dir_endfor = tok(
        &mut g,
        "directive_endfor",
        Regex::sequence([
            Regex::literal("%{"),
            Regex::byte(b'~').optional(),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::literal("endfor"),
            Regex::bytes(b" \t\r\n").zero_or_more(),
            Regex::byte(b'~').optional(),
            Regex::byte(b'}'),
        ]),
    );
    let dir_open = tok(
        &mut g,
        "%{",
        Regex::choice([Regex::literal("%{~"), Regex::literal("%{")]),
    );
    let interp_close = tok(
        &mut g,
        "interp_close",
        Regex::choice([Regex::literal("~}"), Regex::literal("}")]),
    );
    let string_literal = g.terminal("template_literal", string_literal_pattern(), true);
    let heredoc_literal = g.terminal("heredoc_literal", heredoc_literal_pattern(), true);

    // Keywords & literals (declared before identifier so exact keywords win maximal munch).
    let kw_true = tok(&mut g, "true", Regex::literal("true"));
    let kw_false = tok(&mut g, "false", Regex::literal("false"));
    let kw_null = g.terminal("null_lit", Regex::literal("null"), true);
    let kw_for = tok(&mut g, "for", Regex::literal("for"));
    let kw_in = tok(&mut g, "in", Regex::literal("in"));
    let kw_if = tok(&mut g, "if", Regex::literal("if"));
    let numeric_lit = g.terminal("numeric_lit", numeric_pattern(), true);
    let identifier = g.terminal("identifier", ident_pattern(), true);

    // Bind tokens to lexer modes.
    for t in [
        lbrace,
        lbrack,
        rbrack,
        lparen,
        rparen,
        comma,
        dot,
        ellipsis,
        double_colon,
        colon,
        question,
        fat_arrow,
        eq,
        or_or,
        and_and,
        eq_eq,
        not_eq,
        lt_eq,
        gt_eq,
        lt,
        gt,
        plus,
        minus,
        star,
        slash,
        percent,
        bang,
        quote_open,
        heredoc_open,
        heredoc_indent_open,
        kw_true,
        kw_false,
        kw_null,
        kw_for,
        kw_in,
        kw_if,
        numeric_lit,
        identifier,
    ] {
        g.set_token_modes(t, &code_modes);
    }
    g.set_token_modes(rbrace, &[LexerMode::DEFAULT, paren_mode]);
    g.set_token_modes(interp_close, &[interp_mode]);

    g.set_token_modes(quote_close, &[string_mode]);
    g.set_token_modes(string_literal, &[string_mode]);
    g.set_token_modes(heredoc_literal, &[heredoc_body_mode]);
    g.set_token_modes(heredoc_close, &[]);
    g.set_token_modes(heredoc_ident, &cap_modes);
    for t in [interp_open, dir_else, dir_endif, dir_endfor, dir_open] {
        g.set_token_modes(t, &template_modes);
    }

    // Mode transitions for braces, parens, brackets, strings, interpolations, and heredocs.
    // DEFAULT: { / } balance nested blocks/objects; ( and [ push paren_mode (newlines skipped).
    g.mode_action(
        LexerMode::DEFAULT,
        lbrace,
        ModeAction {
            operation: MODE_OPEN,
            target: 0,
        },
    );
    g.mode_action(
        LexerMode::DEFAULT,
        rbrace,
        ModeAction {
            operation: MODE_CLOSE,
            target: 0,
        },
    );
    for open in [lparen, lbrack] {
        g.mode_action(
            LexerMode::DEFAULT,
            open,
            ModeAction {
                operation: MODE_PUSH,
                target: paren_mode.id(),
            },
        );
        g.mode_action(
            interp_mode,
            open,
            ModeAction {
                operation: MODE_PUSH,
                target: paren_mode.id(),
            },
        );
        g.mode_action(
            paren_mode,
            open,
            ModeAction {
                operation: MODE_OPEN,
                target: 0,
            },
        );
    }
    for close in [rparen, rbrack] {
        g.mode_action(
            paren_mode,
            close,
            ModeAction {
                operation: MODE_CLOSE,
                target: 0,
            },
        );
    }
    // Inside paren_mode or interp_mode, { pushes DEFAULT so object literals get newline separators.
    for mode in skip_nl_modes {
        g.mode_action(
            mode,
            lbrace,
            ModeAction {
                operation: MODE_PUSH,
                target: LexerMode::DEFAULT.id(),
            },
        );
    }
    g.mode_action(
        interp_mode,
        interp_close,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );

    // Strings & template interpolations / directives.
    for mode in code_modes {
        g.mode_action(
            mode,
            quote_open,
            ModeAction {
                operation: MODE_PUSH,
                target: string_mode.id(),
            },
        );
        g.mode_action(
            mode,
            heredoc_open,
            ModeAction {
                operation: MODE_PUSH,
                target: heredoc_cap_mode.id(),
            },
        );
        g.mode_action(
            mode,
            heredoc_indent_open,
            ModeAction {
                operation: MODE_PUSH,
                target: heredoc_indent_cap_mode.id(),
            },
        );
    }
    g.mode_action(
        string_mode,
        quote_close,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );
    for mode in template_modes {
        for open in [interp_open, dir_open] {
            g.mode_action(
                mode,
                open,
                ModeAction {
                    operation: MODE_PUSH,
                    target: interp_mode.id(),
                },
            );
        }
    }

    // Dynamic heredoc delimiter capture (<<EOF and <<-EOF).
    // HCL2 allows leading spaces or tabs before the closing marker for both forms.
    g.capture_delimiter(
        heredoc_cap_mode,
        heredoc_ident,
        heredoc_body_mode,
        heredoc_close,
        CAPTURE_STRIP_WHITESPACE,
    );
    g.capture_delimiter(
        heredoc_indent_cap_mode,
        heredoc_ident,
        heredoc_body_mode,
        heredoc_close,
        CAPTURE_STRIP_WHITESPACE,
    );
    g.mode_action(
        heredoc_body_mode,
        heredoc_close,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );

    // Nonterminals.
    let config_file = g.nonterminal("config_file", true);
    let body = g.nonterminal("body", true);
    let body_items = g.nonterminal("body_items", false);
    let body_tail = g.nonterminal("body_tail", false);
    let body_item = g.nonterminal("body_item", false);
    let attribute = g.nonterminal("attribute", true);
    let block = g.nonterminal("block", true);
    let block_labels = g.nonterminal("block_labels", false);
    let block_label = g.nonterminal("block_label", true);

    let newlines = g.nonterminal("newlines", false);
    let opt_newlines = g.nonterminal("opt_newlines", false);
    let attr_name = g.nonterminal("attr_name", false);

    let expr = g.nonterminal("expression", false);
    let cond_expr = g.nonterminal("conditional", true);
    let or_expr = g.nonterminal("or_expr", false);
    let and_expr = g.nonterminal("and_expr", false);
    let eq_expr = g.nonterminal("eq_expr", false);
    let cmp_expr = g.nonterminal("cmp_expr", false);
    let add_expr = g.nonterminal("add_expr", false);
    let mul_expr = g.nonterminal("mul_expr", false);
    let or_bin = g.nonterminal("logical_or_expr", true);
    let and_bin = g.nonterminal("logical_and_expr", true);
    let eq_bin = g.nonterminal("equality_expr", true);
    let cmp_bin = g.nonterminal("comparison_expr", true);
    let add_bin = g.nonterminal("additive_expr", true);
    let mul_bin = g.nonterminal("multiplicative_expr", true);
    let unary_expr = g.nonterminal("unary_expr", false);
    let unary_op = g.nonterminal("unary_op", true);
    let postfix_expr = g.nonterminal("postfix_expr", false);
    let get_attr = g.nonterminal("get_attr", true);
    let index_expr = g.nonterminal("index", true);
    let attr_splat = g.nonterminal("attr_splat", true);
    let full_splat = g.nonterminal("full_splat", true);
    let primary_expr = g.nonterminal("primary_expr", false);
    let paren_expr = g.nonterminal("parenthesized_expr", true);
    let variable_expr = g.nonterminal("variable_expr", true);
    let bool_lit = g.nonterminal("bool_lit", true);
    let literal_value = g.nonterminal("literal_value", true);

    let function_call = g.nonterminal("function_call", true);
    let fn_args = g.nonterminal("function_arguments", false);
    let fn_arg_list = g.nonterminal("fn_arg_list", false);
    let fn_arg_tail = g.nonterminal("fn_arg_tail", false);
    let opt_ellipsis = g.nonterminal("opt_ellipsis", false);

    let tuple = g.nonterminal("tuple", true);
    let tuple_elems = g.nonterminal("tuple_elems", false);
    let tuple_tail = g.nonterminal("tuple_tail", false);
    let for_tuple_expr = g.nonterminal("for_tuple_expr", true);
    let for_vars = g.nonterminal("for_vars", false);
    let opt_for_cond = g.nonterminal("for_cond", true);

    let object = g.nonterminal("object", true);
    let object_items = g.nonterminal("object_items", false);
    let object_tail = g.nonterminal("object_tail", false);
    let object_elem = g.nonterminal("object_elem", true);
    let object_assign = g.nonterminal("object_assign", false);
    let for_object_expr = g.nonterminal("for_object_expr", true);
    let for_obj_cond = g.nonterminal("for_obj_cond", false);

    let quoted_template = g.nonterminal("quoted_template", true);
    let heredoc_template = g.nonterminal("heredoc_template", true);
    let opt_heredoc_nl = g.nonterminal("opt_heredoc_nl", false);
    let str_parts = g.nonterminal("str_parts", false);
    let str_part = g.nonterminal("str_part", false);
    let heredoc_parts = g.nonterminal("heredoc_parts", false);
    let heredoc_part = g.nonterminal("heredoc_part", false);
    let template_interp = g.nonterminal("template_interpolation", true);
    let str_template_if = g.nonterminal("template_if", true);
    let str_template_for = g.nonterminal("template_for", true);
    let hd_template_if = g.nonterminal("heredoc_template_if", true);
    let hd_template_for = g.nonterminal("heredoc_template_for", true);

    // Top-level config_file & body.
    g.production(config_file, [body]);
    g.production(body, [opt_newlines, body_items]);
    g.production(body_items, []);
    g.production(body_items, [body_item, body_tail]);
    g.production(body_tail, []);
    g.production(body_tail, [newlines, body_items]);
    g.production(body_item, [attribute]);
    g.production(body_item, [block]);

    g.production(newlines, [newline]);
    g.production(newlines, [newlines, newline]);
    g.production(opt_newlines, []);
    g.production(opt_newlines, [newlines]);

    // Contextual identifier names allowed for attributes, block types, labels, and `.attr`.
    for sym in [identifier, kw_for, kw_in, kw_if, kw_true, kw_false, kw_null] {
        g.production(attr_name, [sym]);
    }

    // Attributes and blocks.
    g.production(attribute, [attr_name, eq, expr]);
    g.production(block, [attr_name, block_labels, lbrace, body, rbrace]);
    g.production(block_labels, []);
    g.production(block_labels, [block_labels, block_label]);
    g.production(block_label, [quoted_template]);
    g.production(block_label, [attr_name]);

    // Expressions & precedence.
    g.production(expr, [or_expr]);
    g.production(expr, [cond_expr]);
    g.production(cond_expr, [or_expr, question, expr, colon, expr]);

    g.production(or_expr, [and_expr]);
    g.production(or_expr, [or_bin]);
    g.production(or_bin, [or_expr, or_or, and_expr]);

    g.production(and_expr, [eq_expr]);
    g.production(and_expr, [and_bin]);
    g.production(and_bin, [and_expr, and_and, eq_expr]);

    g.production(eq_expr, [cmp_expr]);
    g.production(eq_expr, [eq_bin]);
    g.production(eq_bin, [eq_expr, eq_eq, cmp_expr]);
    g.production(eq_bin, [eq_expr, not_eq, cmp_expr]);

    g.production(cmp_expr, [add_expr]);
    g.production(cmp_expr, [cmp_bin]);
    g.production(cmp_bin, [cmp_expr, lt, add_expr]);
    g.production(cmp_bin, [cmp_expr, lt_eq, add_expr]);
    g.production(cmp_bin, [cmp_expr, gt, add_expr]);
    g.production(cmp_bin, [cmp_expr, gt_eq, add_expr]);

    g.production(add_expr, [mul_expr]);
    g.production(add_expr, [add_bin]);
    g.production(add_bin, [add_expr, plus, mul_expr]);
    g.production(add_bin, [add_expr, minus, mul_expr]);

    g.production(mul_expr, [unary_expr]);
    g.production(mul_expr, [mul_bin]);
    g.production(mul_bin, [mul_expr, star, unary_expr]);
    g.production(mul_bin, [mul_expr, slash, unary_expr]);
    g.production(mul_bin, [mul_expr, percent, unary_expr]);

    g.production(unary_expr, [postfix_expr]);
    g.production(unary_expr, [unary_op]);
    g.production(unary_op, [minus, unary_expr]);
    g.production(unary_op, [bang, unary_expr]);

    // Postfix expressions: .attr, .0, [idx], .*, [*].
    g.production(postfix_expr, [primary_expr]);
    g.production(postfix_expr, [get_attr]);
    g.production(postfix_expr, [index_expr]);
    g.production(postfix_expr, [attr_splat]);
    g.production(postfix_expr, [full_splat]);

    g.production(get_attr, [postfix_expr, dot, attr_name]);
    g.production(get_attr, [postfix_expr, dot, numeric_lit]);
    g.production(index_expr, [postfix_expr, lbrack, expr, rbrack]);
    g.production(attr_splat, [postfix_expr, dot, star]);
    g.production(full_splat, [postfix_expr, lbrack, star, rbrack]);

    // Primary expressions.
    for p in [
        literal_value,
        quoted_template,
        heredoc_template,
        tuple,
        for_tuple_expr,
        object,
        for_object_expr,
        variable_expr,
        function_call,
        paren_expr,
    ] {
        g.production(primary_expr, [p]);
    }
    g.production(paren_expr, [lparen, expr, rparen]);
    g.production(variable_expr, [identifier]);
    g.production(bool_lit, [kw_true]);
    g.production(bool_lit, [kw_false]);
    g.production(literal_value, [numeric_lit]);
    g.production(literal_value, [bool_lit]);
    g.production(literal_value, [kw_null]);

    // Function calls: fn(a, b...) and Terraform 1.8+ provider::ns::fn(a, b).
    g.production(function_call, [identifier, lparen, fn_args, rparen]);
    g.production(
        function_call,
        [
            identifier,
            double_colon,
            identifier,
            double_colon,
            identifier,
            lparen,
            fn_args,
            rparen,
        ],
    );
    g.production(fn_args, []);
    g.production(fn_args, [fn_arg_list]);
    g.production(fn_arg_list, [expr, opt_ellipsis, fn_arg_tail]);
    g.production(fn_arg_tail, []);
    g.production(fn_arg_tail, [comma]);
    g.production(fn_arg_tail, [comma, fn_arg_list]);
    g.production(opt_ellipsis, []);
    g.production(opt_ellipsis, [ellipsis]);

    // Tuples & for_tuple_expr (inside paren_mode so newlines are skipped).
    g.production(tuple, [lbrack, tuple_elems, rbrack]);
    g.production(tuple_elems, []);
    g.production(tuple_elems, [expr, tuple_tail]);
    g.production(tuple_tail, []);
    g.production(tuple_tail, [comma, tuple_elems]);

    g.production(
        for_tuple_expr,
        [
            lbrack,
            kw_for,
            for_vars,
            kw_in,
            expr,
            colon,
            expr,
            opt_for_cond,
            rbrack,
        ],
    );
    g.production(for_vars, [identifier]);
    g.production(for_vars, [identifier, comma, identifier]);
    g.production(opt_for_cond, []);
    g.production(opt_for_cond, [kw_if, expr]);

    // Objects & for_object_expr (inside DEFAULT mode so newlines act as element separators).
    g.production(object, [lbrace, opt_newlines, object_items, rbrace]);
    g.production(object_items, []);
    g.production(object_items, [object_elem, object_tail]);
    g.production(object_tail, []);
    g.production(object_tail, [comma, opt_newlines, object_items]);
    g.production(object_tail, [newlines, object_items]);

    g.production(object_elem, [expr, object_assign, opt_newlines, expr]);
    // Allow keywords `for`, `in`, `if` as bare object keys (`{ for = 1 }`).
    for kw in [kw_for, kw_in, kw_if] {
        g.production(object_elem, [kw, object_assign, opt_newlines, expr]);
    }
    g.production(object_assign, [eq]);
    g.production(object_assign, [colon]);

    g.production(
        for_object_expr,
        [
            lbrace,
            opt_newlines,
            kw_for,
            for_vars,
            kw_in,
            opt_newlines,
            expr,
            opt_newlines,
            colon,
            opt_newlines,
            expr,
            fat_arrow,
            opt_newlines,
            expr,
            opt_ellipsis,
            opt_newlines,
            for_obj_cond,
            rbrace,
        ],
    );
    g.production(for_obj_cond, []);
    g.production(for_obj_cond, [kw_if, opt_newlines, expr, opt_newlines]);

    // Quoted templates ("...") and heredoc templates (<<EOF ... EOF / <<-EOF ... EOF).
    g.production(quoted_template, [quote_open, str_parts, quote_close]);
    g.production(str_parts, []);
    g.production(str_parts, [str_parts, str_part]);
    g.production(str_part, [string_literal]);
    g.production(str_part, [template_interp]);
    g.production(str_part, [str_template_if]);
    g.production(str_part, [str_template_for]);

    g.production(template_interp, [interp_open, expr, interp_close]);
    g.production(
        str_template_if,
        [dir_open, kw_if, expr, interp_close, str_parts, dir_endif],
    );
    g.production(
        str_template_if,
        [
            dir_open,
            kw_if,
            expr,
            interp_close,
            str_parts,
            dir_else,
            str_parts,
            dir_endif,
        ],
    );
    g.production(
        str_template_for,
        [
            dir_open,
            kw_for,
            for_vars,
            kw_in,
            expr,
            interp_close,
            str_parts,
            dir_endfor,
        ],
    );

    g.production(
        heredoc_template,
        [
            heredoc_open,
            heredoc_ident,
            opt_heredoc_nl,
            heredoc_parts,
            heredoc_close,
        ],
    );
    g.production(
        heredoc_template,
        [
            heredoc_indent_open,
            heredoc_ident,
            opt_heredoc_nl,
            heredoc_parts,
            heredoc_close,
        ],
    );
    g.production(opt_heredoc_nl, []);
    g.production(opt_heredoc_nl, [newline]);
    g.production(heredoc_parts, []);
    g.production(heredoc_parts, [heredoc_parts, heredoc_part]);
    g.production(heredoc_part, [heredoc_literal]);
    g.production(heredoc_part, [template_interp]);
    g.production(heredoc_part, [hd_template_if]);
    g.production(heredoc_part, [hd_template_for]);

    g.production(
        hd_template_if,
        [
            dir_open,
            kw_if,
            expr,
            interp_close,
            heredoc_parts,
            dir_endif,
        ],
    );
    g.production(
        hd_template_if,
        [
            dir_open,
            kw_if,
            expr,
            interp_close,
            heredoc_parts,
            dir_else,
            heredoc_parts,
            dir_endif,
        ],
    );
    g.production(
        hd_template_for,
        [
            dir_open,
            kw_for,
            for_vars,
            kw_in,
            expr,
            interp_close,
            heredoc_parts,
            dir_endfor,
        ],
    );

    g.start(config_file);
    g.compile().expect("valid HCL 2.0 grammar")
}

fn newline_pattern() -> Regex {
    Regex::choice([Regex::literal("\r\n"), Regex::byte(b'\n')])
}

fn ident_pattern() -> Regex {
    let start = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
        utf8_non_ascii(),
    ]);
    let cont = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::range(b'0', b'9'),
        Regex::bytes(b"_-"),
        utf8_non_ascii(),
    ]);
    Regex::sequence([start, cont.zero_or_more()])
}

fn numeric_pattern() -> Regex {
    let digits = Regex::range(b'0', b'9').one_or_more();
    let frac = Regex::sequence([Regex::byte(b'.'), digits.clone()]);
    let exp = Regex::sequence([
        Regex::bytes(b"eE"),
        Regex::bytes(b"+-").optional(),
        digits.clone(),
    ]);
    Regex::sequence([digits, frac.optional(), exp.optional()])
}

fn block_comment_pattern() -> Regex {
    let not_star = any_except(b"*");
    let star_not_slash = Regex::sequence([Regex::byte(b'*').one_or_more(), any_except(b"*/")]);
    Regex::sequence([
        Regex::literal("/*"),
        Regex::choice([not_star, star_not_slash]).zero_or_more(),
        Regex::byte(b'*').one_or_more(),
        Regex::byte(b'/'),
    ])
}

fn string_literal_pattern() -> Regex {
    let hex = Regex::choice([
        Regex::range(b'0', b'9'),
        Regex::range(b'a', b'f'),
        Regex::range(b'A', b'F'),
    ]);
    let escape = Regex::sequence([
        Regex::byte(b'\\'),
        Regex::choice([
            Regex::bytes(b"nrt\"\\"),
            Regex::sequence([Regex::byte(b'u'), hex.clone().repeat(4, Some(4))]),
            Regex::sequence([Regex::byte(b'U'), hex.repeat(8, Some(8))]),
        ]),
    ]);
    let plain = any_except(b"\"\\\r\n$%");
    let escaped_dollar = Regex::literal("$$");
    let escaped_percent = Regex::literal("%%");
    let lone_dollar = Regex::sequence([Regex::byte(b'$'), any_except(b"{$\"\\\r\n")]);
    let lone_percent = Regex::sequence([Regex::byte(b'%'), any_except(b"{%\"\\\r\n")]);
    let atom = Regex::choice([
        plain,
        escape,
        escaped_dollar,
        escaped_percent,
        lone_dollar,
        lone_percent,
    ]);
    // Also allow a trailing lone `$` or `%` right before `"`, `\`, or end-of-chunk.
    Regex::choice([atom.one_or_more(), Regex::byte(b'$'), Regex::byte(b'%')])
}

fn heredoc_literal_pattern() -> Regex {
    // Stop after each newline so the assembly dynamic delimiter matcher checks every line start.
    let plain = any_except(b"\n$%");
    let escaped_dollar = Regex::literal("$$");
    let escaped_percent = Regex::literal("%%");
    let lone_dollar = Regex::sequence([Regex::byte(b'$'), any_except(b"{$\n")]);
    let lone_percent = Regex::sequence([Regex::byte(b'%'), any_except(b"{%\n")]);
    let atom = Regex::choice([
        plain,
        escaped_dollar,
        escaped_percent,
        lone_dollar,
        lone_percent,
    ]);
    Regex::choice([
        Regex::sequence([atom.one_or_more(), Regex::byte(b'\n').optional()]),
        Regex::byte(b'\n'),
        Regex::byte(b'$'),
        Regex::byte(b'%'),
    ])
}

fn any_except(excluded: &[u8]) -> Regex {
    Regex::Bytes(
        (1..=u8::MAX)
            .filter(|byte| !excluded.contains(byte))
            .map(|byte| (byte, byte))
            .collect(),
    )
}

fn utf8_non_ascii() -> Regex {
    Regex::range(0x80, 0xff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_is_stable() {
        let a = grammar() as *const _;
        assert_eq!(a, grammar() as *const _);
        let modes = mode_grammar() as *const _;
        assert_eq!(modes, mode_grammar() as *const _);
        assert!(mode_grammar().mode_count >= 6);
    }

    #[test]
    fn grammar_has_named_syntax_nodes() {
        let owned = tables();
        let names = owned.symbol_names();
        let flags = owned.symbol_flags();
        for name in [
            "config_file",
            "body",
            "attribute",
            "block",
            "block_label",
            "conditional",
            "unary_op",
            "get_attr",
            "index",
            "attr_splat",
            "full_splat",
            "function_call",
            "tuple",
            "for_tuple_expr",
            "object",
            "object_elem",
            "for_object_expr",
            "quoted_template",
            "heredoc_template",
            "template_interpolation",
            "template_if",
            "template_for",
            "identifier",
            "numeric_lit",
            "bool_lit",
            "null_lit",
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
    }

    #[test]
    fn heredoc_closing_markers_allow_leading_whitespace() {
        let language = ironoak::Language::from_grammar(tables()).expect("valid HCL grammar");
        let mut parser = ironoak::Parser::new(language);
        for source in [
            "x = <<EOF\nhello\n  EOF\n",
            "x = <<EOF\nhello\n\tEOF\n",
            "x = <<EOF\nEOF\n",
            "x = <<-EOF\nhello\n  EOF\n",
            "x = <<-EOF\n  a\n    b\n      EOF\n",
            "x = <<-EOF\n    line\n  EOF\n",
        ] {
            let tree = parser.parse(source).expect("parse HCL");
            assert!(
                !tree.root().has_error(),
                "expected valid HCL for {source:?}: {}",
                tree.sexp()
            );
        }
        for source in [
            "x = <<EOF\nhello\n  EOFx\n",
            "x = <<-EOF\nhello\n  EOFx\n",
            "x = <<EOF\nhello\n",
            "x = <<EOF\nhello\n  OTHER\n",
        ] {
            let tree = parser.parse(source).expect("parse malformed HCL");
            assert!(
                tree.root().has_error(),
                "expected syntax error for {source:?}: {}",
                tree.sexp()
            );
        }
    }
}
