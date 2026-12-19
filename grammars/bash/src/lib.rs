//! A Bash syntax subset with structured words for the shared assembly runtime.
//!
//! Keywords remain reserved at word starts. Here-documents use captured literal
//! delimiters. Command substitutions retain structured command trees.

use ironoak_abi::{
    Grammar, MODE_BEGIN, MODE_CLOSE, MODE_ENTER, MODE_OPEN, MODE_POP, MODE_PUSH, MODE_SWITCH,
    ModeAction, ModeGrammar,
};
use ironoak_grammar::{GrammarBuilder, LexerMode, Limits, OwnedGrammar, Regex};
use std::sync::OnceLock;

pub fn grammar() -> &'static Grammar {
    tables().as_abi()
}

pub fn mode_grammar() -> &'static ModeGrammar {
    tables().as_mode_abi().expect("Bash lexer modes")
}

pub fn tables() -> &'static OwnedGrammar {
    static TABLES: OnceLock<OwnedGrammar> = OnceLock::new();
    TABLES.get_or_init(|| build().expect("valid built-in Bash grammar"))
}

fn build() -> Result<OwnedGrammar, ironoak_grammar::CompileError> {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(true);
    g.limits(Limits {
        max_lr_states: 16_384,
        max_lr_items: 8_000_000,
        ..Limits::default()
    });
    let keywords = [
        "if", "then", "elif", "else", "fi", "case", "esac", "while", "until", "do", "done", "for",
        "in", "function", "time",
    ]
    .map(|text| g.terminal(text, Regex::literal(text), false));
    let [
        if_kw,
        then_kw,
        elif_kw,
        else_kw,
        fi_kw,
        case_kw,
        esac_kw,
        while_kw,
        until_kw,
        do_kw,
        done_kw,
        for_kw,
        in_kw,
        function_kw,
        time_kw,
    ] = keywords;
    let select_kw = g.terminal("select", Regex::literal("select"), false);
    let bang = g.terminal("!", Regex::byte(b'!'), false);
    let left_brace = g.terminal("{", Regex::byte(b'{'), false);
    let right_brace = g.terminal("}", Regex::byte(b'}'), false);
    let left_paren = g.terminal("(", Regex::byte(b'('), false);
    let right_paren = g.terminal(")", Regex::byte(b')'), false);
    let and = g.terminal("&&", Regex::literal("&&"), false);
    let or = g.terminal("||", Regex::literal("||"), false);
    let pipe = g.terminal("|", Regex::byte(b'|'), false);
    let pipe_error = g.terminal("|&", Regex::literal("|&"), false);
    let semicolon = g.terminal(";", Regex::byte(b';'), false);
    let double_semicolon = g.terminal(";;", Regex::literal(";;"), false);
    let case_fallthrough = g.terminal(";&", Regex::literal(";&"), false);
    let case_continue = g.terminal(";;&", Regex::literal(";;&"), false);
    let background = g.terminal("&", Regex::byte(b'&'), false);
    let newline = g.terminal("newline", Regex::byte(b'\n'), false);
    let horizontal = g.terminal(
        "horizontal_space",
        Regex::bytes(b" \t\r").one_or_more(),
        false,
    );
    let test_open = g.terminal("[[", Regex::literal("[["), false);
    let test_close = g.terminal("]]", Regex::literal("]]"), false);
    let test_equal = g.terminal(
        "test_equal",
        Regex::choice([Regex::literal("=="), Regex::literal("=")]),
        false,
    );
    let test_not_equal = g.terminal("test_not_equal", Regex::literal("!="), false);
    let test_regex = g.terminal("test_regex", Regex::literal("=~"), false);
    let test_less = g.terminal("test_less", Regex::literal("<"), false);
    let test_greater = g.terminal("test_greater", Regex::literal(">"), false);
    let test_binary = [
        "-eq", "-ne", "-lt", "-le", "-gt", "-ge", "-nt", "-ot", "-ef",
    ]
    .map(|text| g.terminal(format!("test_{text}"), Regex::literal(text), false));
    let test_unary = [
        "-a", "-b", "-c", "-d", "-e", "-f", "-g", "-h", "-k", "-n", "-o", "-p", "-r", "-s", "-t",
        "-u", "-v", "-w", "-x", "-z", "-G", "-L", "-N", "-O", "-R", "-S",
    ]
    .map(|text| g.terminal(format!("test_{text}"), Regex::literal(text), false));
    let mut redirect_tokens = Vec::new();
    for text in [">>", "<>", ">|", ">&", "<&", "<<<"] {
        redirect_tokens.push(g.terminal(
            format!("redirect_{text}"),
            Regex::sequence([
                Regex::range(b'0', b'9').zero_or_more(),
                Regex::literal(text),
            ]),
            false,
        ));
    }
    for text in ["&>", "&>>"] {
        redirect_tokens.push(g.terminal(format!("redirect_{text}"), Regex::literal(text), false));
    }
    redirect_tokens.extend([test_less, test_greater]);
    for text in ["<", ">"] {
        redirect_tokens.push(g.terminal(
            format!("redirect_fd_{text}"),
            Regex::sequence([Regex::range(b'0', b'9').one_or_more(), Regex::literal(text)]),
            false,
        ));
    }
    let substitution_open = g.terminal("substitution_open", Regex::literal("$("), false);
    // A first unquoted closing parenthesis before a pipe cannot close arithmetic.
    let subshell_substitution_open = g.terminal(
        "subshell_substitution_open",
        Regex::sequence([
            Regex::literal("$(("),
            identifier(),
            Regex::choice([
                except(b"()'\"`\\$#"),
                Regex::sequence([Regex::literal("${"), identifier(), Regex::literal("}")]),
            ])
            .zero_or_more(),
            Regex::byte(b')'),
            Regex::bytes(b" \t").zero_or_more(),
            Regex::byte(b'|'),
        ]),
        false,
    );
    let arithmetic_open = g.terminal("arithmetic_open", Regex::literal("$(("), false);
    let arithmetic_command_open =
        g.terminal("arithmetic_command_open", Regex::literal("(("), false);
    let heredoc_open = g.terminal(
        "heredoc_open",
        Regex::sequence([
            Regex::range(b'0', b'9').zero_or_more(),
            Regex::literal("<<"),
        ]),
        false,
    );
    let heredoc_strip_open = g.terminal(
        "heredoc_strip_open",
        Regex::sequence([
            Regex::range(b'0', b'9').zero_or_more(),
            Regex::literal("<<-"),
        ]),
        false,
    );
    let process_open = g.terminal(
        "process_substitution_open",
        Regex::choice([Regex::literal("<("), Regex::literal(">(")]),
        false,
    );
    let array_open = g.terminal(
        "array_assignment_open",
        Regex::sequence([
            identifier(),
            Regex::choice([Regex::literal("=("), Regex::literal("+=(")]),
        ]),
        false,
    );
    let glob_open = g.terminal(
        "extended_glob_open",
        Regex::sequence([Regex::bytes(b"@!?*+"), Regex::byte(b'(')]),
        false,
    );
    let assignment_open = g.terminal(
        "assignment_open",
        Regex::sequence([
            identifier(),
            Regex::choice([Regex::literal("="), Regex::literal("+=")]),
        ]),
        false,
    );
    let function_open = g.terminal(
        "function_definition_open",
        Regex::sequence([
            Regex::choice([identifier(), function_name()]),
            Regex::bytes(b" \t").zero_or_more(),
            Regex::byte(b'('),
            Regex::bytes(b" \t").zero_or_more(),
            Regex::byte(b')'),
        ]),
        false,
    );
    let identifier_token = g.terminal("identifier", identifier(), false);
    let function_name_token = g.terminal("function_name", function_name(), false);
    let text = g.terminal(
        "word_text",
        Regex::sequence([
            except(b" \t\r\n\\'\"`$|&;<>()#=@"),
            except(b" \t\r\n\\'\"`$|&;<>()=@").zero_or_more(),
        ]),
        true,
    );
    let hash_text = g.terminal("word_hash", Regex::byte(b'#'), true);
    let escape = g.terminal(
        "word_escape",
        Regex::sequence([Regex::byte(b'\\'), except(b"\0\n")]),
        true,
    );
    let single_quote = g.terminal("single_quote", Regex::byte(b'\''), false);
    let double_quote = g.terminal("double_quote", Regex::byte(b'\"'), false);
    let ansi_open = g.terminal("ansi_c_open", Regex::literal("$'"), false);
    let parameter_open = g.terminal("parameter_open", Regex::literal("${"), false);
    let variable = g.terminal(
        "variable_expansion",
        Regex::sequence([
            Regex::byte(b'$'),
            Regex::choice([identifier(), Regex::bytes(b"0123456789@*#?-$!")]),
        ]),
        true,
    );
    let dollar = g.terminal("literal_dollar", Regex::byte(b'$'), true);
    let backtick_open = g.terminal("backtick_open", Regex::byte(b'`'), false);
    let comment = g.skip(
        "comment",
        Regex::sequence([Regex::byte(b'#'), except(b"\0\n").zero_or_more()]),
    );
    let continuation = g.skip("line_continuation", Regex::literal("\\\n"));

    let single_mode = g.lexer_mode("single_quote");
    let double_mode = g.lexer_mode("double_quote");
    let ansi_mode = g.lexer_mode("ansi_c_quote");
    let parameter_mode = g.lexer_mode("parameter");
    let command_mode = g.lexer_mode("command_substitution");
    let word_mode = g.lexer_mode("word");
    let command_word_mode = g.lexer_mode("command_word");
    let backtick_mode = g.lexer_mode("backtick_command");
    let backtick_word_mode = g.lexer_mode("backtick_word");
    let arithmetic_mode = g.lexer_mode("arithmetic");
    let arithmetic_group_mode = g.lexer_mode("arithmetic_group");
    let regex_start_mode = g.lexer_mode("regex_start");
    let regex_mode = g.lexer_mode("regex_word");
    let regex_group_mode = g.lexer_mode("regex_group");
    let regex_class_mode = g.lexer_mode("regex_class");
    let glob_mode = g.lexer_mode("extended_glob");
    let heredoc_capture_mode = g.lexer_mode("heredoc_delimiter");
    let heredoc_strip_mode = g.lexer_mode("heredoc_tab_delimiter");
    let heredoc_cmd_capture_mode = g.lexer_mode("heredoc_cmd_delimiter");
    let heredoc_cmd_strip_mode = g.lexer_mode("heredoc_cmd_tab_delimiter");
    let heredoc_escaped_mode = g.lexer_mode("heredoc_escaped_delimiter");
    let heredoc_strip_escaped_mode = g.lexer_mode("heredoc_strip_escaped_delimiter");
    let heredoc_cmd_escaped_mode = g.lexer_mode("heredoc_cmd_escaped_delimiter");
    let heredoc_cmd_strip_escaped_mode = g.lexer_mode("heredoc_cmd_strip_escaped_delimiter");
    let heredoc_mode = g.lexer_mode("heredoc_body");
    let heredoc_cont_mode = g.lexer_mode("heredoc_body_cont");
    let heredoc_literal_mode = g.lexer_mode("heredoc_literal_body");
    g.copy_lexer_mode(LexerMode::DEFAULT, command_mode);
    g.copy_lexer_mode(LexerMode::DEFAULT, word_mode);
    g.copy_lexer_mode(LexerMode::DEFAULT, command_word_mode);
    g.copy_lexer_mode(LexerMode::DEFAULT, backtick_mode);
    g.copy_lexer_mode(LexerMode::DEFAULT, backtick_word_mode);
    g.set_token_modes(
        hash_text,
        &[word_mode, command_word_mode, backtick_word_mode],
    );
    let backtick_close = g.terminal("backtick_close", Regex::byte(b'`'), false);
    g.set_token_modes(backtick_close, &[backtick_mode, backtick_word_mode]);
    let backtick_comment = g.skip(
        "backtick_comment",
        Regex::sequence([
            Regex::byte(b'#'),
            Regex::choice([
                except(b"\0\n`\\"),
                Regex::sequence([Regex::byte(b'\\'), except(b"\0")]),
            ])
            .zero_or_more(),
        ]),
    );
    g.set_token_modes(backtick_comment, &[backtick_mode]);
    g.set_token_modes(
        backtick_open,
        &[
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            double_mode,
            parameter_mode,
            arithmetic_mode,
            arithmetic_group_mode,
            regex_start_mode,
            regex_mode,
            regex_group_mode,
            regex_class_mode,
            glob_mode,
            heredoc_cont_mode,
        ],
    );
    let single_text = g.terminal("single_quote_text", except(b"'").one_or_more(), true);
    let double_text = g.terminal("double_quote_text", except(b"\"\\$`").one_or_more(), true);
    let ansi_text = g.terminal("ansi_c_text", except(b"'\\").one_or_more(), true);
    let parameter_number = g.terminal(
        "parameter_number",
        Regex::range(b'0', b'9').one_or_more(),
        true,
    );
    let parameter_text = g.terminal(
        "parameter_text",
        except(b"{}$`'\"\\:-=+?#%/[]!@*,()^ \t\r\n").one_or_more(),
        true,
    );
    let parameter_space = g.terminal(
        "parameter_space",
        Regex::bytes(b" \t\r\n").one_or_more(),
        true,
    );
    let parameter_punctuation = [
        "}", "[", "]", ":-", ":=", ":+", ":?", "-", "=", "+", "?", "##", "%%", "#", "%", ":", "//",
        "/", "!", "@", "*", ",", "(", ")", ",,", "^", "^^",
    ]
    .map(|value| g.terminal(format!("parameter_{value}"), Regex::literal(value), false));
    let [
        parameter_close,
        index_open,
        index_close,
        default_unset,
        assign_unset,
        alternative_unset,
        error_unset,
        minus,
        equal,
        plus,
        question,
        double_hash,
        double_percent,
        hash,
        percent,
        colon,
        double_slash,
        slash,
        indirect,
        at,
        star,
        parameter_comma,
        parameter_flags_open,
        parameter_flags_close,
        parameter_lower_all,
        parameter_upper,
        parameter_upper_all,
    ] = parameter_punctuation;
    let arithmetic_close = g.terminal("arithmetic_close", Regex::literal("))"), false);
    let arithmetic_number = g.terminal(
        "arithmetic_number",
        Regex::choice([
            Regex::range(b'0', b'9').one_or_more(),
            Regex::sequence([
                Regex::literal("0"),
                Regex::bytes(b"xX"),
                Regex::choice([
                    Regex::range(b'0', b'9'),
                    Regex::range(b'a', b'f'),
                    Regex::range(b'A', b'F'),
                ])
                .one_or_more(),
            ]),
            Regex::sequence([
                Regex::range(b'0', b'9').one_or_more(),
                Regex::byte(b'#'),
                Regex::choice([identifier(), Regex::range(b'0', b'9'), Regex::bytes(b"@_")])
                    .one_or_more(),
            ]),
        ]),
        true,
    );
    let arithmetic_base = g.terminal(
        "arithmetic_base",
        Regex::sequence([Regex::range(b'0', b'9').one_or_more(), Regex::byte(b'#')]),
        true,
    );
    let arithmetic_operators = [
        ",", "=", "+=", "-=", "*=", "/=", "%=", "<<=", ">>=", "&=", "^=", "|=", "?", ":", "||",
        "&&", "|", "^", "&", "==", "!=", "<", ">", "<=", ">=", "<<", ">>", "+", "-", "*", "/", "%",
        "**", "!", "~", "++", "--", ";",
    ]
    .map(|value| g.terminal(format!("arithmetic_{value}"), Regex::literal(value), false));
    let [
        a_comma,
        a_equal,
        a_add_equal,
        a_sub_equal,
        a_mul_equal,
        a_div_equal,
        a_rem_equal,
        a_shl_equal,
        a_shr_equal,
        a_and_equal,
        a_xor_equal,
        a_or_equal,
        a_question,
        a_colon,
        a_or,
        a_and,
        a_bit_or,
        a_xor,
        a_bit_and,
        a_eq,
        a_ne,
        a_lt,
        a_gt,
        a_le,
        a_ge,
        a_shl,
        a_shr,
        a_plus,
        a_minus,
        a_star,
        a_slash,
        a_rem,
        a_power,
        a_not,
        a_invert,
        a_inc,
        a_dec,
        a_semi,
    ] = arithmetic_operators;
    let arithmetic_space = g.skip("arithmetic_space", Regex::bytes(b" \t\r\n").one_or_more());
    let regex_text = g.terminal(
        "regex_text",
        except(b" \t\r\n\\'\"`$()[]|.*+?^{}").one_or_more(),
        true,
    );
    let regex_group_space = g.terminal(
        "regex_group_space",
        Regex::bytes(b" \t\r").one_or_more(),
        true,
    );
    let regex_punctuation = ["(", ")", "[", "]", "|", ".", "*", "+", "?", "^", "{", "}"]
        .map(|value| g.terminal(format!("regex_{value}"), Regex::literal(value), false));
    let [
        regex_left,
        regex_right,
        regex_class_open,
        regex_class_close,
        regex_alternation,
        regex_any,
        regex_star,
        regex_plus,
        regex_question,
        regex_anchor,
        regex_repeat_open,
        regex_repeat_close,
    ] = regex_punctuation;
    let regex_class_text = g.terminal(
        "regex_class_text",
        except(b"[]\\$'\"`\n").one_or_more(),
        true,
    );
    let regex_posix_class = g.terminal(
        "regex_posix_class",
        Regex::sequence([
            Regex::literal("[:"),
            Regex::range(b'a', b'z').one_or_more(),
            Regex::literal(":]"),
        ]),
        true,
    );
    let glob_text = g.terminal(
        "glob_text",
        except(b" \t\r\n\\'\"`$()|@!?*+").one_or_more(),
        true,
    );
    let glob_operator = g.terminal("glob_operator", Regex::bytes(b"@!?*+"), false);
    let heredoc_delimiter = g.terminal(
        "heredoc_delimiter",
        except(b" \t\r\n\\'\"|&;<>()").one_or_more(),
        true,
    );
    let heredoc_escape_prefix = g.terminal("heredoc_escape_prefix", Regex::byte(b'\\'), false);
    let heredoc_escaped_delimiter = g.terminal(
        "heredoc_escaped_delimiter",
        except(b" \t\r\n|&;<>()").one_or_more(),
        true,
    );
    let heredoc_quoted_delimiter = g.terminal(
        "heredoc_quoted_delimiter",
        Regex::choice([
            Regex::sequence([
                Regex::byte(b'\''),
                except(b"'\n").one_or_more(),
                Regex::byte(b'\''),
            ]),
            Regex::sequence([
                Regex::byte(b'\"'),
                except(b"\"\\\n").one_or_more(),
                Regex::byte(b'\"'),
            ]),
        ]),
        true,
    );
    let heredoc_space = g.skip("heredoc_space", Regex::bytes(b" \t").one_or_more());
    let heredoc_text = g.terminal("heredoc_text", except(b"\n\\$`").one_or_more(), true);
    let heredoc_literal_text =
        g.terminal("heredoc_literal_text", except(b"\n").one_or_more(), true);
    let heredoc_escape = g.terminal(
        "heredoc_escape",
        Regex::sequence([Regex::byte(b'\\'), Regex::bytes(b"\\$`\n")]),
        true,
    );
    let heredoc_backslash = g.terminal("heredoc_backslash", Regex::byte(b'\\'), true);
    let heredoc_newline = g.terminal("heredoc_newline", Regex::byte(b'\n'), false);
    let heredoc_close = g.terminal("heredoc_close", Regex::choice([]), true);
    let heredoc_variable = g.terminal(
        "heredoc_variable_expansion",
        Regex::sequence([
            Regex::byte(b'$'),
            Regex::choice([identifier(), Regex::bytes(b"0123456789@*#?-$!")]),
        ]),
        true,
    );
    let heredoc_dollar = g.terminal("heredoc_literal_dollar", Regex::byte(b'$'), true);
    let heredoc_parameter_open = g.terminal("heredoc_parameter_open", Regex::literal("${"), false);
    let heredoc_substitution_open =
        g.terminal("heredoc_substitution_open", Regex::literal("$("), false);
    let heredoc_arithmetic_open =
        g.terminal("heredoc_arithmetic_open", Regex::literal("$(("), false);
    let heredoc_backtick_open = g.terminal("heredoc_backtick_open", Regex::byte(b'`'), false);
    for token in arithmetic_operators.into_iter().chain([
        arithmetic_number,
        arithmetic_base,
        arithmetic_space,
    ]) {
        g.set_token_modes(token, &[arithmetic_mode, arithmetic_group_mode]);
    }
    g.set_token_modes(arithmetic_close, &[arithmetic_mode]);
    g.set_token_modes(
        right_paren,
        &[
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            arithmetic_group_mode,
            backtick_mode,
            backtick_word_mode,
        ],
    );
    g.set_token_modes(
        left_paren,
        &[
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            arithmetic_mode,
            arithmetic_group_mode,
            backtick_mode,
            backtick_word_mode,
        ],
    );
    g.set_token_modes(
        arithmetic_open,
        &[
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            double_mode,
            parameter_mode,
            arithmetic_mode,
            arithmetic_group_mode,
            regex_start_mode,
            regex_mode,
            regex_group_mode,
            regex_class_mode,
            glob_mode,
            heredoc_cont_mode,
            backtick_mode,
            backtick_word_mode,
        ],
    );
    for (token, modes) in [
        (single_text, vec![single_mode]),
        (double_text, vec![double_mode]),
        (ansi_text, vec![ansi_mode]),
        (parameter_number, vec![parameter_mode]),
        (parameter_text, vec![parameter_mode]),
        (parameter_space, vec![parameter_mode]),
    ] {
        g.set_token_modes(token, &modes);
    }
    for token in parameter_punctuation {
        let modes = if token == index_open || token == index_close {
            vec![parameter_mode, arithmetic_mode, arithmetic_group_mode]
        } else {
            vec![parameter_mode]
        };
        g.set_token_modes(token, &modes);
    }
    for (token, extra) in [
        (single_quote, vec![single_mode, ansi_mode, parameter_mode]),
        (
            double_quote,
            vec![
                double_mode,
                parameter_mode,
                arithmetic_mode,
                arithmetic_group_mode,
            ],
        ),
        (ansi_open, vec![parameter_mode]),
        (escape, vec![double_mode, ansi_mode, parameter_mode]),
        (
            variable,
            vec![
                double_mode,
                parameter_mode,
                arithmetic_mode,
                arithmetic_group_mode,
            ],
        ),
        (dollar, vec![double_mode, parameter_mode]),
        (
            parameter_open,
            vec![
                double_mode,
                parameter_mode,
                arithmetic_mode,
                arithmetic_group_mode,
            ],
        ),
        (
            substitution_open,
            vec![
                double_mode,
                parameter_mode,
                arithmetic_mode,
                arithmetic_group_mode,
            ],
        ),
        (
            identifier_token,
            vec![parameter_mode, arithmetic_mode, arithmetic_group_mode],
        ),
        (
            continuation,
            vec![
                double_mode,
                parameter_mode,
                arithmetic_mode,
                arithmetic_group_mode,
            ],
        ),
    ] {
        let mut modes = vec![
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            backtick_mode,
            backtick_word_mode,
        ];
        modes.extend(extra);
        if token != identifier_token {
            modes.extend([
                regex_start_mode,
                regex_mode,
                regex_group_mode,
                regex_class_mode,
                glob_mode,
            ]);
        }
        if [variable, dollar, parameter_open, substitution_open].contains(&token) {
            modes.push(heredoc_cont_mode);
        }
        g.set_token_modes(token, &modes);
    }
    g.set_token_modes(
        process_open,
        &[
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            backtick_mode,
            backtick_word_mode,
            parameter_mode,
        ],
    );
    g.mode_action(
        parameter_mode,
        process_open,
        ModeAction {
            operation: MODE_PUSH,
            target: command_mode.id(),
        },
    );
    for mode in [
        parameter_mode,
        regex_mode,
        regex_group_mode,
        regex_class_mode,
        glob_mode,
    ] {
        for (token, target) in [
            (single_quote, single_mode),
            (double_quote, double_mode),
            (ansi_open, ansi_mode),
        ] {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_PUSH,
                    target: target.id(),
                },
            );
        }
    }
    for mode in [
        word_mode,
        command_word_mode,
        backtick_word_mode,
        parameter_mode,
        double_mode,
        arithmetic_mode,
        arithmetic_group_mode,
        regex_mode,
        regex_group_mode,
        regex_class_mode,
        glob_mode,
        heredoc_cont_mode,
    ] {
        for (token, target) in [
            (parameter_open, parameter_mode),
            (substitution_open, command_mode),
            (arithmetic_open, arithmetic_mode),
            (backtick_open, backtick_mode),
        ] {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_PUSH,
                    target: target.id(),
                },
            );
        }
    }
    for mode in [word_mode, command_word_mode, backtick_word_mode] {
        g.mode_action(
            mode,
            process_open,
            ModeAction {
                operation: MODE_PUSH,
                target: command_mode.id(),
            },
        );
    }
    for (mode, token) in [
        (single_mode, single_quote),
        (ansi_mode, single_quote),
        (double_mode, double_quote),
        (parameter_mode, parameter_close),
        (backtick_mode, backtick_close),
        (backtick_word_mode, backtick_close),
    ] {
        g.mode_action(
            mode,
            token,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
    }
    for mode in [command_mode, command_word_mode] {
        for token in [left_paren, array_open] {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_OPEN,
                    target: 0,
                },
            );
        }
        g.mode_action(
            mode,
            right_paren,
            ModeAction {
                operation: MODE_CLOSE,
                target: 0,
            },
        );
    }
    for (mode, continuation_mode) in [
        (LexerMode::DEFAULT, word_mode),
        (command_mode, command_word_mode),
        (backtick_mode, backtick_word_mode),
    ] {
        for token in [
            identifier_token,
            function_name_token,
            text,
            escape,
            variable,
            dollar,
            assignment_open,
            test_equal,
            test_not_equal,
            glob_operator,
        ]
        .into_iter()
        .chain(test_unary)
        .chain(test_binary)
        {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: continuation_mode.id(),
                },
            );
        }
        for (token, nested) in [
            (single_quote, single_mode),
            (double_quote, double_mode),
            (ansi_open, ansi_mode),
            (parameter_open, parameter_mode),
            (substitution_open, command_mode),
            (process_open, command_mode),
            (arithmetic_open, arithmetic_mode),
            (backtick_open, backtick_mode),
        ] {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_ENTER,
                    target: continuation_mode.id() << 16 | nested.id(),
                },
            );
        }
    }
    for mode in [word_mode, command_word_mode, backtick_word_mode] {
        for (token, target) in [
            (single_quote, single_mode),
            (double_quote, double_mode),
            (ansi_open, ansi_mode),
        ] {
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_PUSH,
                    target: target.id(),
                },
            );
        }
        for token in [
            horizontal,
            and,
            or,
            pipe,
            pipe_error,
            semicolon,
            double_semicolon,
            case_fallthrough,
            case_continue,
            background,
        ]
        .into_iter()
        .chain(redirect_tokens.iter().copied())
        {
            let target = if mode == word_mode {
                LexerMode::DEFAULT
            } else if mode == command_word_mode {
                command_mode
            } else {
                backtick_mode
            };
            g.mode_action(
                mode,
                token,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: target.id(),
                },
            );
        }
        let target = if mode == word_mode {
            LexerMode::DEFAULT
        } else if mode == command_word_mode {
            command_mode
        } else {
            backtick_mode
        };
        g.mode_action(
            mode,
            newline,
            ModeAction {
                operation: MODE_BEGIN,
                target: target.id() + 1,
            },
        );
    }
    // Comments stay active in shell modes, but not in quoted or parameter text.
    g.set_token_modes(comment, &[LexerMode::DEFAULT, command_mode]);
    for mode in [
        LexerMode::DEFAULT,
        command_mode,
        word_mode,
        command_word_mode,
        backtick_mode,
        backtick_word_mode,
    ] {
        g.mode_action(
            mode,
            arithmetic_command_open,
            ModeAction {
                operation: MODE_PUSH,
                target: arithmetic_mode.id(),
            },
        );
    }
    for mode in [arithmetic_mode, arithmetic_group_mode] {
        g.mode_action(
            mode,
            left_paren,
            ModeAction {
                operation: MODE_PUSH,
                target: arithmetic_group_mode.id(),
            },
        );
        g.mode_action(
            mode,
            double_quote,
            ModeAction {
                operation: MODE_PUSH,
                target: double_mode.id(),
            },
        );
    }
    for (mode, token) in [
        (arithmetic_mode, arithmetic_close),
        (arithmetic_group_mode, right_paren),
    ] {
        g.mode_action(
            mode,
            token,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
    }

    g.set_token_modes(
        test_regex,
        &[LexerMode::DEFAULT, command_mode, backtick_mode],
    );
    for mode in [LexerMode::DEFAULT, command_mode, backtick_mode] {
        g.mode_action(
            mode,
            test_regex,
            ModeAction {
                operation: MODE_PUSH,
                target: regex_start_mode.id(),
            },
        );
    }
    for token in [horizontal, newline, test_close] {
        g.set_token_modes(
            token,
            &[
                LexerMode::DEFAULT,
                command_mode,
                word_mode,
                command_word_mode,
                regex_start_mode,
                regex_mode,
                backtick_mode,
                backtick_word_mode,
            ],
        );
        g.mode_action(
            regex_mode,
            token,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
    }
    g.mode_action(
        regex_start_mode,
        test_close,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );
    for token in regex_punctuation
        .into_iter()
        .filter(|&token| token != regex_class_close)
        .chain([regex_text])
    {
        g.set_token_modes(token, &[regex_start_mode, regex_mode, regex_group_mode]);
        if token != regex_left {
            g.mode_action(
                regex_start_mode,
                token,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: regex_mode.id(),
                },
            );
        }
    }
    g.set_token_modes(regex_group_space, &[regex_group_mode]);
    g.mode_action(
        regex_start_mode,
        regex_left,
        ModeAction {
            operation: MODE_ENTER,
            target: regex_mode.id() << 16 | regex_group_mode.id(),
        },
    );
    for mode in [regex_mode, regex_group_mode] {
        g.mode_action(
            mode,
            regex_left,
            ModeAction {
                operation: MODE_PUSH,
                target: regex_group_mode.id(),
            },
        );
    }
    g.mode_action(
        regex_group_mode,
        regex_right,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );
    for token in [regex_class_text, regex_posix_class, regex_class_close] {
        g.set_token_modes(token, &[regex_class_mode]);
    }
    // A bracket can also be literal inside a bracket expression.
    g.set_token_modes(
        regex_class_open,
        &[
            regex_start_mode,
            regex_mode,
            regex_group_mode,
            regex_class_mode,
        ],
    );
    for mode in [regex_mode, regex_group_mode] {
        g.mode_action(
            mode,
            regex_class_open,
            ModeAction {
                operation: MODE_PUSH,
                target: regex_class_mode.id(),
            },
        );
    }
    g.mode_action(
        regex_start_mode,
        regex_class_open,
        ModeAction {
            operation: MODE_ENTER,
            target: regex_mode.id() << 16 | regex_class_mode.id(),
        },
    );
    g.mode_action(
        regex_class_mode,
        regex_class_close,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );
    for token in [variable, dollar, escape] {
        g.mode_action(
            regex_start_mode,
            token,
            ModeAction {
                operation: MODE_SWITCH,
                target: regex_mode.id(),
            },
        );
    }
    for (token, nested) in [
        (single_quote, single_mode),
        (double_quote, double_mode),
        (ansi_open, ansi_mode),
        (parameter_open, parameter_mode),
        (substitution_open, command_mode),
        (arithmetic_open, arithmetic_mode),
        (backtick_open, backtick_mode),
    ] {
        g.mode_action(
            regex_start_mode,
            token,
            ModeAction {
                operation: MODE_ENTER,
                target: regex_mode.id() << 16 | nested.id(),
            },
        );
    }

    g.set_token_modes(
        glob_open,
        &[
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            glob_mode,
            backtick_mode,
            backtick_word_mode,
        ],
    );
    for mode in [word_mode, command_word_mode, backtick_word_mode, glob_mode] {
        g.mode_action(
            mode,
            glob_open,
            ModeAction {
                operation: MODE_PUSH,
                target: glob_mode.id(),
            },
        );
    }
    for (mode, continuation_mode) in [
        (LexerMode::DEFAULT, word_mode),
        (command_mode, command_word_mode),
        (backtick_mode, backtick_word_mode),
    ] {
        g.mode_action(
            mode,
            glob_open,
            ModeAction {
                operation: MODE_ENTER,
                target: continuation_mode.id() << 16 | glob_mode.id(),
            },
        );
    }
    g.set_token_modes(glob_text, &[glob_mode]);
    g.set_token_modes(
        glob_operator,
        &[
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            backtick_mode,
            backtick_word_mode,
            glob_mode,
        ],
    );
    g.set_token_modes(
        regex_alternation,
        &[regex_start_mode, regex_mode, regex_group_mode, glob_mode],
    );
    g.set_token_modes(
        regex_right,
        &[regex_start_mode, regex_mode, regex_group_mode, glob_mode],
    );
    g.mode_action(
        glob_mode,
        regex_right,
        ModeAction {
            operation: MODE_POP,
            target: 0,
        },
    );

    for (token, modes) in [
        (
            heredoc_delimiter,
            vec![
                heredoc_capture_mode,
                heredoc_strip_mode,
                heredoc_cmd_capture_mode,
                heredoc_cmd_strip_mode,
            ],
        ),
        (
            heredoc_escape_prefix,
            vec![
                heredoc_capture_mode,
                heredoc_strip_mode,
                heredoc_cmd_capture_mode,
                heredoc_cmd_strip_mode,
            ],
        ),
        (
            heredoc_escaped_delimiter,
            vec![
                heredoc_escaped_mode,
                heredoc_strip_escaped_mode,
                heredoc_cmd_escaped_mode,
                heredoc_cmd_strip_escaped_mode,
            ],
        ),
        (
            heredoc_quoted_delimiter,
            vec![
                heredoc_capture_mode,
                heredoc_strip_mode,
                heredoc_cmd_capture_mode,
                heredoc_cmd_strip_mode,
            ],
        ),
        (
            heredoc_space,
            vec![
                heredoc_capture_mode,
                heredoc_strip_mode,
                heredoc_cmd_capture_mode,
                heredoc_cmd_strip_mode,
            ],
        ),
        (heredoc_text, vec![heredoc_mode, heredoc_cont_mode]),
        (heredoc_escape, vec![heredoc_mode, heredoc_cont_mode]),
        (heredoc_backslash, vec![heredoc_mode, heredoc_cont_mode]),
        (heredoc_variable, vec![heredoc_mode]),
        (heredoc_dollar, vec![heredoc_mode]),
        (heredoc_parameter_open, vec![heredoc_mode]),
        (heredoc_substitution_open, vec![heredoc_mode]),
        (heredoc_arithmetic_open, vec![heredoc_mode]),
        (heredoc_backtick_open, vec![heredoc_mode]),
        (heredoc_literal_text, vec![heredoc_literal_mode]),
        (
            heredoc_newline,
            vec![heredoc_mode, heredoc_cont_mode, heredoc_literal_mode],
        ),
        (heredoc_close, vec![]),
    ] {
        g.set_token_modes(token, &modes);
    }
    for token in [
        heredoc_text,
        heredoc_escape,
        heredoc_backslash,
        heredoc_newline,
        heredoc_variable,
        heredoc_dollar,
    ] {
        g.mode_action(
            heredoc_mode,
            token,
            ModeAction {
                operation: MODE_SWITCH,
                target: heredoc_cont_mode.id(),
            },
        );
    }
    for (token, target) in [
        (heredoc_parameter_open, parameter_mode),
        (heredoc_substitution_open, command_mode),
        (heredoc_arithmetic_open, arithmetic_mode),
        (heredoc_backtick_open, backtick_mode),
    ] {
        g.mode_action(
            heredoc_mode,
            token,
            ModeAction {
                operation: MODE_ENTER,
                target: heredoc_cont_mode.id() << 16 | target.id(),
            },
        );
    }
    for (opener, top_capture, cmd_capture, top_escaped, cmd_escaped, strip) in [
        (
            heredoc_open,
            heredoc_capture_mode,
            heredoc_cmd_capture_mode,
            heredoc_escaped_mode,
            heredoc_cmd_escaped_mode,
            false,
        ),
        (
            heredoc_strip_open,
            heredoc_strip_mode,
            heredoc_cmd_strip_mode,
            heredoc_strip_escaped_mode,
            heredoc_cmd_strip_escaped_mode,
            true,
        ),
    ] {
        for (mode, saved, capture) in [
            (LexerMode::DEFAULT, LexerMode::DEFAULT, top_capture),
            (word_mode, LexerMode::DEFAULT, top_capture),
            (command_mode, command_mode, cmd_capture),
            (command_word_mode, command_mode, cmd_capture),
            (backtick_mode, backtick_mode, top_capture),
            (backtick_word_mode, backtick_mode, top_capture),
        ] {
            g.mode_action(
                mode,
                opener,
                ModeAction {
                    operation: MODE_ENTER,
                    target: saved.id() << 16 | capture.id(),
                },
            );
        }
        let strip_flag = if strip {
            ironoak_abi::CAPTURE_STRIP_TABS
        } else {
            0
        };
        for (capture, escaped, extra_flags) in [
            (top_capture, top_escaped, 0u32),
            (
                cmd_capture,
                cmd_escaped,
                ironoak_abi::CAPTURE_IDENTIFIER_BOUNDARY,
            ),
        ] {
            g.mode_action(
                capture,
                heredoc_escape_prefix,
                ModeAction {
                    operation: MODE_SWITCH,
                    target: escaped.id(),
                },
            );
            g.capture_delimiter(
                capture,
                heredoc_delimiter,
                heredoc_mode,
                heredoc_close,
                strip_flag | extra_flags,
            );
            g.capture_delimiter(
                capture,
                heredoc_quoted_delimiter,
                heredoc_literal_mode,
                heredoc_close,
                ironoak_abi::CAPTURE_TRIM_PAIR | strip_flag | extra_flags,
            );
            g.capture_delimiter(
                escaped,
                heredoc_escaped_delimiter,
                heredoc_literal_mode,
                heredoc_close,
                strip_flag | extra_flags,
            );
        }
    }
    for mode in [LexerMode::DEFAULT, command_mode, backtick_mode] {
        g.mode_action(
            mode,
            newline,
            ModeAction {
                operation: MODE_BEGIN,
                target: 0,
            },
        );
    }
    for mode in [heredoc_mode, heredoc_cont_mode, heredoc_literal_mode] {
        g.mode_action(
            mode,
            heredoc_close,
            ModeAction {
                operation: MODE_POP,
                target: 0,
            },
        );
    }

    g.set_token_modes(
        subshell_substitution_open,
        &[
            LexerMode::DEFAULT,
            command_mode,
            word_mode,
            command_word_mode,
            backtick_mode,
            backtick_word_mode,
            double_mode,
            parameter_mode,
            arithmetic_mode,
            arithmetic_group_mode,
            regex_start_mode,
            regex_mode,
            regex_group_mode,
            regex_class_mode,
            glob_mode,
            heredoc_cont_mode,
        ],
    );
    for mode in [
        word_mode,
        command_word_mode,
        backtick_word_mode,
        double_mode,
        parameter_mode,
        arithmetic_mode,
        arithmetic_group_mode,
        regex_mode,
        regex_group_mode,
        regex_class_mode,
        glob_mode,
    ] {
        g.mode_action(
            mode,
            subshell_substitution_open,
            ModeAction {
                operation: MODE_PUSH,
                target: command_mode.id(),
            }
            .with_prefix(2),
        );
    }
    for (mode, saved) in [
        (LexerMode::DEFAULT, word_mode),
        (command_mode, command_word_mode),
        (backtick_mode, backtick_word_mode),
        (regex_start_mode, regex_mode),
    ] {
        g.mode_action(
            mode,
            subshell_substitution_open,
            ModeAction {
                operation: MODE_ENTER,
                target: saved.id() << 16 | command_mode.id(),
            }
            .with_prefix(2),
        );
    }

    let document = g.nonterminal("document", true);
    let heredoc_header = g.nonterminal("heredoc_header", true);
    let heredoc_body = g.nonterminal("heredoc_body", true);
    let heredoc_parts = g.nonterminal("heredoc_parts", false);
    let heredoc_first_part = g.nonterminal("heredoc_first_part", false);
    let heredoc_part = g.nonterminal("heredoc_part", true);
    let heredoc_parameter = g.nonterminal("heredoc_parameter_expansion", true);
    let heredoc_substitution = g.nonterminal("heredoc_command_substitution", true);
    let heredoc_arithmetic = g.nonterminal("heredoc_arithmetic_expansion", true);
    let extended_glob = g.nonterminal("extended_glob", true);
    let glob_alternatives = g.nonterminal("glob_alternatives", false);
    let glob_parts = g.nonterminal("glob_parts", false);
    let glob_part = g.nonterminal("glob_part", true);
    let contents = g.nonterminal("contents", false);
    let spacing = g.nonterminal("spacing", false);
    let optspace = g.nonterminal("optional_spacing", false);
    let linebreak = g.nonterminal("linebreak", false);
    let list = g.nonterminal("list", true);
    let separator = g.nonterminal("separator", false);
    let block = g.nonterminal("block", false);
    let and_or = g.nonterminal("and_or", true);
    let pipeline = g.nonterminal("pipeline", true);
    let stages = g.nonterminal("pipeline_stages", false);
    let command = g.nonterminal("command", false);
    let simple = g.nonterminal("simple_command", true);
    let prefixes = g.nonterminal("command_prefixes", false);
    let prefix = g.nonterminal("command_prefix", false);
    let suffixes = g.nonterminal("command_suffixes", false);
    let afterspace = g.nonterminal("command_after_space", false);
    let suffix = g.nonterminal("command_suffix", false);
    let word = g.nonterminal("word", true);
    let literal_bang = g.nonterminal("literal_bang_word", true);
    let word_first = g.nonterminal("word_first", false);
    let word_part = g.nonterminal("word_part", true);
    let word_tail = g.nonterminal("word_parts", false);
    let single_string = g.nonterminal("single_quoted_string", true);
    let double_string = g.nonterminal("double_quoted_string", true);
    let double_parts = g.nonterminal("double_quote_parts", false);
    let ansi_string = g.nonterminal("ansi_c_string", true);
    let ansi_parts = g.nonterminal("ansi_c_parts", false);
    let parameter = g.nonterminal("parameter_expansion", true);
    let parameter_header = g.nonterminal("parameter_header", true);
    let parameter_flags = g.nonterminal("parameter_flags", true);
    let parameter_filter = g.nonterminal("parameter_pattern_filter", true);
    let parameter_name = g.nonterminal("parameter_name", true);
    let parameter_index = g.nonterminal("parameter_index", true);
    let index_parts = g.nonterminal("parameter_index_parts", false);
    let index_part = g.nonterminal("parameter_index_part", true);
    let parameter_tail = g.nonterminal("parameter_tail", false);
    let parameter_operation = g.nonterminal("parameter_operation", true);
    let parameter_parts = g.nonterminal("parameter_word_parts", false);
    let parameter_part = g.nonterminal("parameter_word_part", true);
    let slice = g.nonterminal("parameter_slice", true);
    let slice_value = g.nonterminal("parameter_slice_value", true);
    let slice_atom = g.nonterminal("parameter_slice_atom", true);
    let arithmetic_expansion = g.nonterminal("arithmetic_expansion", true);
    let arithmetic_command = g.nonterminal("arithmetic_command", true);
    let arithmetic_expr = g.nonterminal("arithmetic_expression", true);
    let arithmetic_optional = g.nonterminal("optional_arithmetic_expression", false);
    let arithmetic_assignment = g.nonterminal("arithmetic_assignment", true);
    let arithmetic_conditional = g.nonterminal("arithmetic_conditional", true);
    let arithmetic_or = g.nonterminal("arithmetic_logical_or", true);
    let arithmetic_and = g.nonterminal("arithmetic_logical_and", true);
    let arithmetic_bit_or = g.nonterminal("arithmetic_bitwise_or", true);
    let arithmetic_xor = g.nonterminal("arithmetic_bitwise_xor", true);
    let arithmetic_bit_and = g.nonterminal("arithmetic_bitwise_and", true);
    let arithmetic_equality = g.nonterminal("arithmetic_equality", true);
    let arithmetic_compare = g.nonterminal("arithmetic_comparison", true);
    let arithmetic_shift = g.nonterminal("arithmetic_shift", true);
    let arithmetic_add = g.nonterminal("arithmetic_additive", true);
    let arithmetic_mul = g.nonterminal("arithmetic_multiplicative", true);
    let arithmetic_power = g.nonterminal("arithmetic_power", true);
    let arithmetic_unary = g.nonterminal("arithmetic_unary", true);
    let arithmetic_primary = g.nonterminal("arithmetic_primary", true);
    let arithmetic_lvalue = g.nonterminal("arithmetic_lvalue", true);
    let arithmetic_for = g.nonterminal("arithmetic_for_header", true);
    let arithmetic_for_parens = g.nonterminal("arithmetic_for_parens", false);
    let timed = g.nonterminal("time_statement", true);
    let for_header = g.nonterminal("for_header", false);
    let for_spaced_header = g.nonterminal("for_spaced_header", false);
    let substitution = g.nonterminal("command_substitution", true);
    let process_substitution = g.nonterminal("process_substitution", true);
    let assignment = g.nonterminal("assignment", true);
    let array_assignment = g.nonterminal("array_assignment", true);
    let array_reserved_word = g.nonterminal("array_reserved_word", true);
    let argument_reserved_word = g.nonterminal("argument_reserved_word", true);
    let array_elements = g.nonterminal("array_elements", false);
    let array_tail = g.nonterminal("array_element_tail", false);
    let array_afterspace = g.nonterminal("array_after_space", false);
    let redirect = g.nonterminal("redirect", true);
    let redirects = g.nonterminal("redirects", false);
    let compound = g.nonterminal("compound_command", false);
    let brace = g.nonterminal("brace_group", true);
    let subshell = g.nonterminal("subshell", true);
    let if_stmt = g.nonterminal("if_statement", true);
    let if_tail = g.nonterminal("if_tail", false);
    let while_stmt = g.nonterminal("while_statement", true);
    let until_stmt = g.nonterminal("until_statement", true);
    let for_stmt = g.nonterminal("for_statement", true);
    let for_intro = g.nonterminal("for_intro", false);
    let for_afterspace = g.nonterminal("for_after_space", false);
    let for_words = g.nonterminal("for_words", false);
    let for_word_tail = g.nonterminal("for_word_tail", false);
    let for_separator = g.nonterminal("for_separator", false);
    let function = g.nonterminal("function_definition", true);
    let function_name = g.nonterminal("function_definition_name", false);
    let function_end = g.nonterminal("function_end", false);
    let case_stmt = g.nonterminal("case_statement", true);
    let case_arms = g.nonterminal("case_arms", false);
    let case_arm = g.nonterminal("case_arm", true);
    let case_final_arm = g.nonterminal("case_final_arm", true);
    let case_reserved_word = g.nonterminal("case_reserved_word", true);
    let case_pattern = g.nonterminal("case_pattern", true);
    let case_patterns = g.nonterminal("case_patterns", false);
    let case_pattern_tail = g.nonterminal("case_pattern_tail", false);
    let case_pattern_next = g.nonterminal("case_pattern_next", false);
    let test = g.nonterminal("extended_test", true);
    let test_expression = g.nonterminal("test_expression", true);
    let test_or = g.nonterminal("test_or_expression", false);
    let test_and = g.nonterminal("test_and_expression", false);
    let test_atom = g.nonterminal("test_atom", false);
    let test_operand = g.nonterminal("test_operand", false);
    let test_word = g.nonterminal("test_word", false);
    let test_word_tail = g.nonterminal("test_word_parts", false);
    let test_unary_head = g.nonterminal("test_unary_operator", false);
    let test_unary_expression = g.nonterminal("test_unary_expression", false);
    let regex_pattern = g.nonterminal("regex_pattern", true);
    let regex_parts = g.nonterminal("regex_parts", false);
    let regex_part = g.nonterminal("regex_part", true);
    let regex_group = g.nonterminal("regex_group", true);
    let regex_class = g.nonterminal("regex_character_class", true);
    let regex_class_parts = g.nonterminal("regex_class_parts", false);
    let regex_class_part = g.nonterminal("regex_class_part", true);

    g.production(spacing, [horizontal]);
    g.production(spacing, [spacing, horizontal]);
    g.production(optspace, []);
    g.production(optspace, [spacing]);
    g.production(linebreak, []);
    g.production(linebreak, [linebreak, horizontal]);
    g.production(linebreak, [linebreak, newline]);
    g.production(linebreak, [linebreak, heredoc_body]);
    g.production(document, [contents]);
    g.production(document, [contents, double_semicolon, linebreak]);
    g.production(contents, [linebreak]);
    g.production(contents, [linebreak, list]);
    g.production(contents, [linebreak, list, separator]);
    g.production(list, [and_or]);
    g.production(list, [list, separator, and_or]);
    for token in [semicolon, background, newline] {
        g.production(separator, [token, linebreak]);
    }
    g.production(block, [linebreak, list, separator]);
    g.production(and_or, [pipeline]);
    g.production(and_or, [and_or, and, linebreak, pipeline]);
    g.production(and_or, [and_or, or, linebreak, pipeline]);
    g.production(pipeline, [stages]);
    g.production(pipeline, [bang, linebreak, stages]);
    g.production(pipeline, [timed]);
    g.production(timed, [time_kw]);
    g.production(timed, [time_kw, spacing, stages]);
    g.production(timed, [time_kw, spacing, bang, linebreak, stages]);
    g.production(stages, [command]);
    g.production(stages, [stages, pipe, linebreak, command]);
    g.production(stages, [stages, pipe_error, linebreak, command]);
    g.production(command, [simple, optspace]);
    for symbol in [compound, test, function] {
        g.production(command, [symbol, optspace]);
        g.production(command, [symbol, optspace, redirects]);
    }
    g.production(simple, [word]);
    g.production(simple, [prefixes]);
    g.production(simple, [simple, suffixes]);
    g.production(prefixes, [prefix]);
    g.production(prefix, [assignment]);
    g.production(prefix, [redirect]);
    g.production(suffixes, [redirect]);
    g.production(suffixes, [spacing, afterspace]);
    g.production(afterspace, [suffix]);
    g.production(suffix, [word]);
    g.production(suffix, [argument_reserved_word]);
    g.production(suffix, [literal_bang]);
    g.production(literal_bang, [bang]);
    g.production(suffix, [assignment]);
    g.production(suffix, [redirect]);
    g.production(word, [word_first, word_tail]);
    g.production(word_tail, []);
    g.production(word_tail, [word_tail, word_part]);
    g.production(word_part, [hash_text]);
    g.production(word_part, [assignment_open]);
    g.production(test_word_tail, []);
    let ordinary_parts = [
        identifier_token,
        function_name_token,
        text,
        escape,
        variable,
        dollar,
        single_string,
        double_string,
        ansi_string,
        parameter,
        substitution,
        process_substitution,
        arithmetic_expansion,
        extended_glob,
        glob_operator,
    ];
    for symbol in ordinary_parts {
        g.production(word_first, [symbol]);
        g.production(word_part, [symbol]);
        g.production(test_word, [symbol, test_word_tail]);
        g.production(test_word_tail, [test_word_tail, symbol]);
    }
    for symbol in test_binary
        .into_iter()
        .chain([test_equal, test_not_equal])
        .chain(test_unary)
    {
        g.production(word_first, [symbol]);
        g.production(word_part, [symbol]);
    }
    for symbol in keywords
        .into_iter()
        .chain([bang, left_brace, right_brace, select_kw])
    {
        g.production(word_part, [symbol]);
    }
    g.production(single_string, [single_quote, single_quote]);
    g.production(single_string, [single_quote, single_text, single_quote]);
    g.production(double_string, [double_quote, double_parts, double_quote]);
    g.production(double_parts, []);
    for symbol in [
        double_text,
        escape,
        variable,
        dollar,
        parameter,
        substitution,
        arithmetic_expansion,
    ] {
        g.production(double_parts, [double_parts, symbol]);
    }
    g.production(ansi_string, [ansi_open, ansi_parts, single_quote]);
    g.production(ansi_parts, []);
    g.production(ansi_parts, [ansi_parts, ansi_text]);
    g.production(ansi_parts, [ansi_parts, escape]);
    g.production(
        parameter,
        [
            parameter_open,
            parameter_header,
            parameter_tail,
            parameter_close,
        ],
    );
    g.production(parameter, [parameter_open, parameter_close]);
    g.production(
        heredoc_parameter,
        [
            heredoc_parameter_open,
            parameter_header,
            parameter_tail,
            parameter_close,
        ],
    );
    g.production(heredoc_parameter, [heredoc_parameter_open, parameter_close]);
    g.production(parameter_header, [parameter_name]);
    // Shared completion scripts contain guarded Zsh parameter expansions.
    g.production(parameter_header, [parameter_flags, parameter_header]);
    g.production(parameter_header, [parameter_flags, parameter]);
    g.production(parameter_header, [equal, parameter_header]);
    g.production(
        parameter_flags,
        [
            parameter_flags_open,
            identifier_token,
            parameter_flags_close,
        ],
    );
    g.production(parameter_header, [hash]);
    g.production(parameter_header, [hash, identifier_token]);
    g.production(parameter_header, [hash, identifier_token, parameter_index]);
    for token in [star, parameter_number, indirect, dollar] {
        g.production(parameter_header, [hash, token]);
    }
    for token in [identifier_token, parameter_number] {
        g.production(parameter_header, [indirect, token]);
    }
    g.production(parameter_header, [indirect, identifier_token, star]);
    g.production(
        parameter_header,
        [indirect, identifier_token, parameter_index],
    );
    g.production(parameter_name, [identifier_token]);
    g.production(parameter_name, [identifier_token, parameter_index]);
    for token in [
        parameter_number,
        at,
        star,
        question,
        minus,
        dollar,
        indirect,
    ] {
        g.production(parameter_name, [token]);
    }
    g.production(parameter_index, [index_open, index_parts, index_close]);
    g.production(index_parts, [index_part]);
    g.production(index_parts, [index_parts, index_part]);
    for token in [
        identifier_token,
        parameter_number,
        parameter_space,
        variable,
        at,
        star,
        minus,
        plus,
        percent,
        parameter_comma,
        parameter_flags_open,
        parameter_flags_close,
        parameter,
        arithmetic_expansion,
    ] {
        g.production(index_part, [token]);
    }
    g.production(parameter_tail, []);
    g.production(parameter_tail, [parameter_operation]);
    g.production(parameter_tail, [slice]);
    g.production(parameter_tail, [parameter_filter]);
    g.production(parameter_filter, [colon, hash, parameter_parts]);
    for token in [
        default_unset,
        assign_unset,
        alternative_unset,
        error_unset,
        minus,
        equal,
        plus,
        question,
        double_hash,
        double_percent,
        hash,
        percent,
        double_slash,
        slash,
        at,
        parameter_comma,
        parameter_lower_all,
        parameter_upper,
        parameter_upper_all,
    ] {
        g.production(parameter_operation, [token, parameter_parts]);
    }
    g.production(slice, [colon]);
    g.production(slice, [colon, parameter_space]);
    g.production(slice, [colon, slice_value]);
    g.production(slice, [colon, slice_value, colon, slice_value]);
    g.production(slice, [colon, slice_value, default_unset, slice_value]);
    g.production(slice, [colon, colon, slice_value]);
    g.production(slice, [colon, default_unset, slice_value]);
    g.production(slice_value, [slice_atom]);
    g.production(slice_value, [slice_value, parameter_space]);
    for token in [plus, minus, star, slash, percent] {
        g.production(slice_value, [slice_value, token, slice_atom]);
    }
    for token in [plus, minus] {
        g.production(slice_atom, [token, slice_atom]);
    }
    for token in [
        parameter_number,
        identifier_token,
        variable,
        parameter,
        substitution,
        arithmetic_expansion,
    ] {
        g.production(slice_atom, [token]);
    }
    g.production(
        slice_atom,
        [parameter_flags_open, slice_value, parameter_flags_close],
    );
    g.production(slice_atom, [parameter_space, slice_atom]);
    g.production(parameter_parts, []);
    g.production(parameter_parts, [parameter_parts, parameter_part]);
    for symbol in [
        identifier_token,
        parameter_number,
        parameter_text,
        parameter_space,
        escape,
        variable,
        dollar,
        single_string,
        double_string,
        ansi_string,
        parameter,
        substitution,
        process_substitution,
        arithmetic_expansion,
    ] {
        g.production(parameter_part, [symbol]);
    }
    for token in parameter_punctuation
        .into_iter()
        .filter(|&token| token != parameter_close)
    {
        g.production(parameter_part, [token]);
    }
    g.production(substitution, [substitution_open, contents, right_paren]);
    g.production(
        substitution,
        [subshell_substitution_open, contents, right_paren],
    );
    g.production(substitution, [backtick_open, contents, backtick_close]);
    g.production(
        heredoc_substitution,
        [heredoc_substitution_open, contents, right_paren],
    );
    g.production(
        heredoc_substitution,
        [heredoc_backtick_open, contents, backtick_close],
    );
    g.production(process_substitution, [process_open, contents, right_paren]);
    g.production(arithmetic_optional, []);
    g.production(arithmetic_optional, [arithmetic_expr]);
    g.production(
        arithmetic_expansion,
        [arithmetic_open, arithmetic_optional, arithmetic_close],
    );
    g.production(
        heredoc_arithmetic,
        [
            heredoc_arithmetic_open,
            arithmetic_optional,
            arithmetic_close,
        ],
    );
    g.production(
        arithmetic_command,
        [
            arithmetic_command_open,
            arithmetic_optional,
            arithmetic_close,
        ],
    );
    g.production(arithmetic_expr, [arithmetic_assignment]);
    g.production(
        arithmetic_expr,
        [arithmetic_expr, a_comma, arithmetic_assignment],
    );
    g.production(arithmetic_assignment, [arithmetic_conditional]);
    for token in [
        a_equal,
        a_add_equal,
        a_sub_equal,
        a_mul_equal,
        a_div_equal,
        a_rem_equal,
        a_shl_equal,
        a_shr_equal,
        a_and_equal,
        a_xor_equal,
        a_or_equal,
    ] {
        g.production(
            arithmetic_assignment,
            [arithmetic_lvalue, token, arithmetic_assignment],
        );
    }
    g.production(arithmetic_conditional, [arithmetic_or]);
    g.production(
        arithmetic_conditional,
        [
            arithmetic_or,
            a_question,
            arithmetic_expr,
            a_colon,
            arithmetic_conditional,
        ],
    );
    for (parent, child, operators) in [
        (arithmetic_or, arithmetic_and, &[a_or][..]),
        (arithmetic_and, arithmetic_bit_or, &[a_and][..]),
        (arithmetic_bit_or, arithmetic_xor, &[a_bit_or][..]),
        (arithmetic_xor, arithmetic_bit_and, &[a_xor][..]),
        (arithmetic_bit_and, arithmetic_equality, &[a_bit_and][..]),
        (arithmetic_equality, arithmetic_compare, &[a_eq, a_ne][..]),
        (
            arithmetic_compare,
            arithmetic_shift,
            &[a_lt, a_gt, a_le, a_ge][..],
        ),
        (arithmetic_shift, arithmetic_add, &[a_shl, a_shr][..]),
        (arithmetic_add, arithmetic_mul, &[a_plus, a_minus][..]),
        (
            arithmetic_mul,
            arithmetic_power,
            &[a_star, a_slash, a_rem][..],
        ),
    ] {
        g.production(parent, [child]);
        for &operator in operators {
            g.production(parent, [parent, operator, child]);
        }
    }
    g.production(arithmetic_power, [arithmetic_unary]);
    g.production(
        arithmetic_power,
        [arithmetic_unary, a_power, arithmetic_power],
    );
    g.production(arithmetic_unary, [arithmetic_primary]);
    for token in [a_plus, a_minus, a_not, a_invert] {
        g.production(arithmetic_unary, [token, arithmetic_unary]);
    }
    for token in [a_inc, a_dec] {
        g.production(arithmetic_unary, [token, arithmetic_lvalue]);
        g.production(arithmetic_unary, [arithmetic_lvalue, token]);
    }
    for symbol in [
        arithmetic_lvalue,
        arithmetic_number,
        variable,
        parameter,
        substitution,
        arithmetic_expansion,
        double_string,
    ] {
        g.production(arithmetic_primary, [symbol]);
    }
    g.production(arithmetic_primary, [arithmetic_base, parameter]);
    g.production(arithmetic_primary, [arithmetic_base, variable]);
    g.production(
        arithmetic_primary,
        [left_paren, arithmetic_expr, right_paren],
    );
    g.production(arithmetic_lvalue, [identifier_token]);
    g.production(
        arithmetic_lvalue,
        [identifier_token, index_open, arithmetic_expr, index_close],
    );
    g.production(assignment, [assignment_open, word_tail]);
    g.production(assignment, [array_assignment]);
    g.production(array_assignment, [array_open, array_elements, right_paren]);
    g.production(array_elements, []);
    for token in [horizontal, newline] {
        g.production(array_elements, [token, array_elements]);
    }
    g.production(array_elements, [word, array_tail]);
    g.production(array_elements, [assignment, array_tail]);
    g.production(array_elements, [array_reserved_word, array_tail]);
    g.production(array_tail, []);
    for token in [horizontal, newline] {
        g.production(array_tail, [token, array_afterspace]);
        g.production(array_afterspace, [token, array_afterspace]);
    }
    g.production(array_afterspace, []);
    g.production(array_afterspace, [word, array_tail]);
    g.production(array_afterspace, [assignment, array_tail]);
    g.production(array_afterspace, [array_reserved_word, array_tail]);
    for token in keywords
        .into_iter()
        .chain([bang, left_brace, right_brace, select_kw])
    {
        g.production(array_reserved_word, [token, word_tail]);
        if token != esac_kw {
            g.production(case_reserved_word, [token, word_tail]);
        }
        if token != bang {
            g.production(argument_reserved_word, [token, word_tail]);
        }
    }
    for operator in redirect_tokens {
        g.production(redirect, [operator, optspace, word]);
    }
    g.production(redirects, [redirect, optspace]);
    g.production(redirect, [heredoc_header]);
    g.production(heredoc_body, [heredoc_close]);
    g.production(
        heredoc_body,
        [heredoc_first_part, heredoc_parts, heredoc_close],
    );
    for opener in [heredoc_open, heredoc_strip_open] {
        for delimiter in [heredoc_delimiter, heredoc_quoted_delimiter] {
            g.production(heredoc_header, [opener, delimiter]);
        }
        g.production(
            heredoc_header,
            [opener, heredoc_escape_prefix, heredoc_escaped_delimiter],
        );
    }
    g.production(heredoc_parts, []);
    g.production(heredoc_parts, [heredoc_parts, heredoc_part]);
    for symbol in [
        heredoc_text,
        heredoc_literal_text,
        heredoc_escape,
        heredoc_backslash,
        heredoc_newline,
        heredoc_variable,
        heredoc_dollar,
        heredoc_parameter,
        heredoc_substitution,
        heredoc_arithmetic,
    ] {
        g.production(heredoc_first_part, [symbol]);
    }
    for symbol in [
        heredoc_text,
        heredoc_literal_text,
        heredoc_escape,
        heredoc_backslash,
        heredoc_newline,
        variable,
        dollar,
        parameter,
        substitution,
        arithmetic_expansion,
    ] {
        g.production(heredoc_part, [symbol]);
    }
    g.production(redirects, [redirects, redirect, optspace]);
    for symbol in [
        brace,
        subshell,
        if_stmt,
        while_stmt,
        until_stmt,
        for_stmt,
        case_stmt,
        arithmetic_command,
    ] {
        g.production(compound, [symbol]);
    }
    g.production(brace, [left_brace, block, right_brace]);
    g.production(subshell, [left_paren, contents, right_paren]);
    g.production(if_stmt, [if_kw, block, then_kw, block, if_tail]);
    g.production(if_tail, [fi_kw]);
    g.production(if_tail, [else_kw, block, fi_kw]);
    g.production(if_tail, [elif_kw, block, then_kw, block, if_tail]);
    g.production(while_stmt, [while_kw, block, do_kw, block, done_kw]);
    g.production(until_stmt, [until_kw, block, do_kw, block, done_kw]);
    for token in [semicolon, newline] {
        g.production(for_separator, [token, linebreak]);
    }
    g.production(for_intro, [for_separator]);
    g.production(for_intro, [spacing, for_afterspace]);
    // POSIX §2.9.4.2 allows omitting `;` / newline when `in` is omitted (`for name do ... done`).
    g.production(for_afterspace, []);
    g.production(for_afterspace, [for_separator]);
    g.production(for_afterspace, [in_kw, for_words, for_separator]);
    g.production(for_words, []);
    g.production(for_words, [horizontal, for_word_tail]);
    g.production(for_word_tail, []);
    g.production(for_word_tail, [horizontal, for_word_tail]);
    g.production(for_word_tail, [word, for_words]);
    // POSIX §2.9.4.2 / Bash §3.9.4.2: words after `in` are literal words, not assignments.
    g.production(for_word_tail, [assignment_open, word_tail, for_words]);
    g.production(
        for_stmt,
        [
            for_kw,
            spacing,
            identifier_token,
            for_intro,
            do_kw,
            block,
            done_kw,
        ],
    );
    g.production(for_stmt, [for_kw, for_header]);
    g.production(for_stmt, [for_kw, spacing, for_header]);
    g.production(for_header, [arithmetic_for, do_kw, block, done_kw]);
    g.production(for_header, [arithmetic_for_parens, optspace, brace]);
    g.production(for_spaced_header, [identifier_token, for_intro]);
    g.production(
        for_stmt,
        [
            select_kw,
            spacing,
            identifier_token,
            for_intro,
            do_kw,
            block,
            done_kw,
        ],
    );
    g.production(
        arithmetic_for_parens,
        [
            arithmetic_command_open,
            arithmetic_optional,
            a_semi,
            arithmetic_optional,
            a_semi,
            arithmetic_optional,
            arithmetic_close,
        ],
    );
    g.production(
        arithmetic_for,
        [arithmetic_for_parens, optspace, for_separator],
    );
    g.production(function_name, [identifier_token]);
    g.production(function_name, [function_name_token]);
    g.production(function_end, [brace]);
    g.production(
        function_end,
        [left_paren, optspace, right_paren, linebreak, brace],
    );
    g.production(function, [function_open, linebreak, brace]);
    g.production(function, [function_open, linebreak, subshell]);
    g.production(
        function,
        [function_kw, spacing, function_name, linebreak, function_end],
    );
    g.production(
        function,
        [function_kw, spacing, function_open, linebreak, brace],
    );
    g.production(
        function,
        [function_kw, spacing, function_open, linebreak, subshell],
    );
    for body in [test, if_stmt] {
        g.production(function, [function_open, linebreak, body]);
        g.production(
            function,
            [function_kw, spacing, function_open, linebreak, body],
        );
    }
    g.production(
        case_stmt,
        [case_kw, spacing, word, spacing, in_kw, linebreak, esac_kw],
    );
    g.production(
        case_stmt,
        [
            case_kw, spacing, word, spacing, in_kw, linebreak, case_arms, esac_kw,
        ],
    );
    g.production(case_arms, [case_arm]);
    g.production(case_arms, [case_arms, case_arm]);
    // Only the final arm can omit its terminator.
    g.production(case_final_arm, [case_pattern, right_paren, linebreak]);
    g.production(case_final_arm, [case_pattern, right_paren, block]);
    g.production(
        case_stmt,
        [
            case_kw,
            spacing,
            word,
            spacing,
            in_kw,
            linebreak,
            case_final_arm,
            esac_kw,
        ],
    );
    g.production(
        case_stmt,
        [
            case_kw,
            spacing,
            word,
            spacing,
            in_kw,
            linebreak,
            case_arms,
            case_final_arm,
            esac_kw,
        ],
    );
    g.production(case_patterns, [word, case_pattern_tail]);
    g.production(case_patterns, [case_reserved_word, case_pattern_tail]);
    g.production(
        case_patterns,
        [assignment_open, word_tail, case_pattern_tail],
    );
    g.production(case_pattern_tail, [optspace, case_pattern_next]);
    g.production(
        case_pattern_tail,
        [left_paren, case_patterns, right_paren, case_pattern_tail],
    );
    g.production(case_pattern_next, []);
    g.production(case_pattern_next, [pipe, optspace, word, case_pattern_tail]);
    g.production(
        case_pattern_next,
        [pipe, optspace, case_reserved_word, case_pattern_tail],
    );
    g.production(
        case_pattern_next,
        [
            pipe,
            optspace,
            assignment_open,
            word_tail,
            case_pattern_tail,
        ],
    );
    g.production(case_pattern, [case_patterns]);
    g.production(case_pattern, [left_paren, optspace, case_patterns]);
    for terminator in [double_semicolon, case_fallthrough, case_continue] {
        g.production(
            case_arm,
            [case_pattern, right_paren, contents, terminator, linebreak],
        );
    }
    g.production(test_operand, [test_word, linebreak]);
    g.production(test_operand, [test_unary_head]);
    for token in test_unary {
        g.production(test_unary_head, [token, linebreak]);
    }
    g.production(test_unary_expression, [test_unary_head, test_operand]);
    g.production(test_expression, [test_or]);
    g.production(test_or, [test_and]);
    g.production(test_or, [test_or, or, linebreak, test_and]);
    g.production(test_and, [test_atom]);
    g.production(test_and, [test_and, and, linebreak, test_atom]);
    g.production(test_atom, [test_unary_expression]);
    g.production(test_atom, [test_operand]);
    for token in
        test_binary
            .into_iter()
            .chain([test_equal, test_not_equal, test_less, test_greater])
    {
        g.production(test_atom, [test_operand, token, linebreak, word, linebreak]);
        g.production(test_atom, [test_operand, token, linebreak, bang, linebreak]);
        // Bash §3.2.5.2: reserved words are ordinary operands after binary conditional ops.
        g.production(
            test_atom,
            [
                test_operand,
                token,
                linebreak,
                argument_reserved_word,
                linebreak,
            ],
        );
    }
    g.production(
        test_atom,
        [
            test_operand,
            test_regex,
            linebreak,
            regex_pattern,
            linebreak,
        ],
    );
    g.production(regex_pattern, [regex_part, regex_parts]);
    g.production(regex_parts, []);
    g.production(regex_parts, [regex_parts, regex_part]);
    g.production(regex_group, [regex_left, regex_parts, regex_right]);
    g.production(
        regex_class,
        [
            regex_class_open,
            regex_class_part,
            regex_class_parts,
            regex_class_close,
        ],
    );
    g.production(regex_class_parts, []);
    g.production(regex_class_parts, [regex_class_parts, regex_class_part]);
    for symbol in [
        regex_text,
        regex_group_space,
        regex_alternation,
        regex_any,
        regex_star,
        regex_plus,
        regex_question,
        regex_anchor,
        regex_repeat_open,
        regex_repeat_close,
        regex_group,
        regex_class,
    ] {
        g.production(regex_part, [symbol]);
    }
    for symbol in [regex_class_text, regex_posix_class, regex_class_open] {
        g.production(regex_class_part, [symbol]);
    }
    for symbol in [
        variable,
        dollar,
        escape,
        single_string,
        double_string,
        ansi_string,
        parameter,
        substitution,
        arithmetic_expansion,
    ] {
        g.production(regex_part, [symbol]);
        g.production(regex_class_part, [symbol]);
    }
    g.production(extended_glob, [glob_open, glob_alternatives, regex_right]);
    g.production(glob_alternatives, [glob_parts]);
    g.production(
        glob_alternatives,
        [glob_alternatives, regex_alternation, glob_parts],
    );
    g.production(glob_parts, []);
    g.production(glob_parts, [glob_parts, glob_part]);
    for symbol in [
        glob_text,
        glob_operator,
        variable,
        dollar,
        escape,
        single_string,
        double_string,
        ansi_string,
        parameter,
        substitution,
        arithmetic_expansion,
        extended_glob,
    ] {
        g.production(glob_part, [symbol]);
    }
    g.production(test_atom, [bang, linebreak, test_atom]);
    g.production(
        test_atom,
        [
            left_paren,
            linebreak,
            test_expression,
            right_paren,
            linebreak,
        ],
    );
    g.production(test, [test_open, linebreak, test_expression, test_close]);
    g.start(document);
    g.compile()
}

fn identifier() -> Regex {
    let first = Regex::choice([
        Regex::range(b'a', b'z'),
        Regex::range(b'A', b'Z'),
        Regex::byte(b'_'),
    ]);
    Regex::sequence([
        first.clone(),
        Regex::choice([first, Regex::range(b'0', b'9')]).zero_or_more(),
    ])
}

fn function_name() -> Regex {
    Regex::sequence([
        identifier(),
        Regex::bytes(b"-.:"),
        Regex::choice([identifier(), Regex::range(b'0', b'9'), Regex::bytes(b"-.:")])
            .zero_or_more(),
    ])
}

/// Match any non-NUL byte except the listed bytes.
fn except(excluded: &[u8]) -> Regex {
    let mut ranges = Vec::new();
    let mut start = 1u16;
    for byte in 1..=256u16 {
        if byte == 256 || excluded.contains(&(byte as u8)) {
            if start < byte {
                ranges.push((start as u8, (byte - 1) as u8));
            }
            start = byte + 1;
        }
    }
    Regex::Bytes(ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_compiles_and_keeps_static_tables() {
        let first = grammar();
        assert!(std::ptr::eq(first, grammar()));
        assert!(std::ptr::eq(first, &mode_grammar().common));
        assert_eq!(first.abi_version, ironoak_abi::MODE_ABI_VERSION);
        assert_eq!(mode_grammar().mode_count, 28);
        assert!(first.state_count > 0);
        assert!(first.lexer_state_count > 0);
    }

    #[test]
    fn append_assignments_keep_assignment_nodes_named() {
        let names = tables().symbol_names();
        for name in [
            "assignment",
            "array_assignment",
            "array_elements",
            "parameter_expansion",
            "word_part",
            "double_quoted_string",
        ] {
            assert!(names.iter().any(|s| s.as_ref() == name));
        }
    }

    #[test]
    fn for_without_in_allows_omitting_separator_before_do() {
        let language = ironoak::Language::from_grammar(tables()).expect("valid Bash grammar");
        let mut parser = ironoak::Parser::new(language);
        for source in [
            "for arg do echo \"$arg\"; done\n",
            "for arg do\n  echo \"$arg\"\ndone\n",
            "for arg; do echo \"$arg\"; done\n",
            "for arg\ndo echo \"$arg\"; done\n",
            "for arg in a b; do echo \"$arg\"; done\n",
            "select opt do echo \"$opt\"; done\n",
        ] {
            let tree = parser.parse(source).expect("parse Bash");
            assert!(
                !tree.root().has_error(),
                "expected valid Bash for {source:?}: {}",
                tree.sexp()
            );
        }
        for source in [
            "for arg in a b do echo \"$arg\"; done\n",
            "for do echo hi; done\n",
            "for argdo echo hi; done\n",
            "for arg do echo missing\n",
        ] {
            let tree = parser.parse(source).expect("parse malformed Bash");
            assert!(
                tree.root().has_error(),
                "expected syntax error for {source:?}: {}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn for_in_words_accept_key_value_forms_without_assignment_nodes() {
        let language = ironoak::Language::from_grammar(tables()).expect("valid Bash grammar");
        let mut parser = ironoak::Parser::new(language);
        for source in [
            "for name in A=1 B=2 C=3; do echo \"$name\"; done\n",
            "for name in FOO+=bar BAZ=\"a b\" EMPTY=; do echo \"$name\"; done\n",
            "select opt in MODE=fast MODE=safe; do echo \"$opt\"; done\n",
            "for name in K=V1=V2 $VAR=ok; do echo \"$name\"; done\n",
        ] {
            let tree = parser.parse(source).expect("parse Bash");
            assert!(
                !tree.root().has_error(),
                "expected valid Bash for {source:?}: {}",
                tree.sexp()
            );
            assert!(
                tree.query_kind("assignment").next().is_none(),
                "for-in word must not produce an assignment node in {source:?}: {}",
                tree.sexp()
            );
        }
        for source in [
            "for name in a=(1 2); do echo \"$name\"; done\n",
            "for name in a=1 b=2 do echo \"$name\"; done\n",
            "for name in a=1; do echo missing\n",
        ] {
            let tree = parser.parse(source).expect("parse malformed Bash");
            assert!(
                tree.root().has_error(),
                "expected syntax error for {source:?}: {}",
                tree.sexp()
            );
        }
    }

    #[test]
    fn conditional_binary_rhs_accepts_reserved_words() {
        let language = ironoak::Language::from_grammar(tables()).expect("valid Bash grammar");
        let mut parser = ironoak::Parser::new(language);
        for source in [
            "if [[ $(type -t _setup) == function ]];then\n  _setup\nfi\n",
            "[[ $x == if ]]\n",
            "[[ $x != esac ]]\n",
            "[[ $x == do && $y == done ]]\n",
            "[[ $x == in || $y == time ]]\n",
            "[[ $x == function_name ]]\n",
            "[[ $x == { ]]\n",
        ] {
            let tree = parser.parse(source).expect("parse Bash");
            assert!(
                !tree.root().has_error(),
                "expected valid Bash for {source:?}: {}",
                tree.sexp()
            );
        }
        for source in [
            "[[ $x == ]]\n",
            "[[ $x == && $y == function ]]\n",
            "[[ == function ]]\n",
            "[[ $x == function\n",
            "[[ $x == function ]]\nfoo )\n",
        ] {
            let tree = parser.parse(source).expect("parse malformed Bash");
            assert!(
                tree.root().has_error(),
                "expected syntax error for {source:?}: {}",
                tree.sexp()
            );
        }
    }
}
