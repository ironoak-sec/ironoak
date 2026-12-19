use super::*;
use ironoak_abi::{Grammar, PrefixAlternative, PrefixGrammar};

fn lr_context_grammar(
    merge: bool,
    lr1_only: bool,
    limits: Limits,
) -> Result<OwnedGrammar, CompileError> {
    let mut g = GrammarBuilder::new();
    g.merge_compatible_states(merge).limits(limits);
    let [p, q, c, x, y] =
        (*b"pqcxy").map(|byte| g.terminal(char::from(byte).to_string(), Regex::byte(byte), true));
    let source = g.nonterminal("source", true);
    let a = g.nonterminal("A", true);
    g.production(source, [p, a, x]);
    g.production(source, [q, a, y]);
    g.production(a, [c]);
    if lr1_only {
        let b = g.nonterminal("B", true);
        g.production(source, [p, b, y]);
        g.production(source, [q, b, x]);
        g.production(b, [c]);
    }
    g.start(source);
    g.compile()
}

#[test]
fn compatible_states_keep_prefix_and_lr1_contexts() {
    for lr1_only in [false, true] {
        let build = |merge| lr_context_grammar(merge, lr1_only, Limits::default()).unwrap();
        let canonical = build(false);
        let compact = build(true);
        assert_eq!(compact.to_bytes(), build(true).to_bytes());
        if lr1_only {
            assert_eq!(compact.as_abi().state_count, canonical.as_abi().state_count);
        } else {
            assert!(compact.as_abi().state_count < canonical.as_abi().state_count);
        }
        for width in 0..=4 {
            for mut pattern in 0..5usize.pow(width) {
                let mut input = vec![b'p'; width as usize];
                for byte in &mut input {
                    *byte = b"pqcxy"[pattern % 5];
                    pattern /= 5;
                }
                let tokens = lex(&canonical, &input).unwrap();
                assert_eq!(
                    accepts(&compact, &tokens),
                    accepts(&canonical, &tokens),
                    "lr1_only={lr1_only} input={input:?}"
                );
            }
        }
        for input in [b"pcx", b"qcy"] {
            assert!(accepts(&compact, &lex(&compact, input).unwrap()));
        }
        for input in [b"pcy", b"qcx"] {
            assert_eq!(accepts(&compact, &lex(&compact, input).unwrap()), lr1_only);
        }
    }
}

#[test]
fn compatible_states_propagate_recursive_nullable_lookaheads() {
    let build = |merge| {
        let mut g = GrammarBuilder::new();
        g.merge_compatible_states(merge);
        let [p, q, r, c, x, y] = (*b"pqrcxy")
            .map(|byte| g.terminal(char::from(byte).to_string(), Regex::byte(byte), true));
        let source = g.nonterminal("source", true);
        let a = g.nonterminal("A", true);
        g.production(source, [p, a, x]);
        g.production(source, [q, r, a, y]);
        g.production(a, [c, a]);
        g.production(a, []);
        g.start(source);
        g.compile().unwrap()
    };
    let canonical = build(false);
    let compact = build(true);
    assert!(compact.as_abi().state_count < canonical.as_abi().state_count);
    for input in ["px", "qry", "pcx", "qrcy", "pccccx", "qrccccy"] {
        assert!(accepts(
            &canonical,
            &lex(&canonical, input.as_bytes()).unwrap()
        ));
        assert!(accepts(&compact, &lex(&compact, input.as_bytes()).unwrap()));
    }
    for input in ["pcy", "qrcx", "pc", "qr", "pcccxq", "qrccccyx"] {
        assert!(!accepts(
            &compact,
            &lex(&compact, input.as_bytes()).unwrap()
        ));
    }
}

#[test]
fn compatible_states_check_item_growth_and_other_limits() {
    let build = |limits| lr_context_grammar(true, false, limits);
    assert!(
        build(Limits {
            max_lr_items: 14,
            ..Limits::default()
        })
        .is_ok()
    );
    for (limits, expected) in [
        (
            Limits {
                max_lr_items: 13,
                ..Limits::default()
            },
            "LR items",
        ),
        (
            Limits {
                max_lr_states: 1,
                ..Limits::default()
            },
            "LR states",
        ),
        (
            Limits {
                max_table_entries: 1,
                ..Limits::default()
            },
            "table entries",
        ),
    ] {
        assert!(
            matches!(build(limits), Err(CompileError::LimitExceeded { resource, .. }) if resource == expected)
        );
    }
}

#[test]
fn compatible_states_retain_explicit_conflict_checks() {
    let build = |allow| {
        let mut g = GrammarBuilder::new();
        g.merge_compatible_states(true);
        let token = g.terminal("c", Regex::byte(b'c'), true);
        let source = g.nonterminal("source", true);
        let a = g.nonterminal("A", true);
        let b = g.nonterminal("B", true);
        g.production(source, [a]);
        g.production(source, [b]);
        let left = g.production_id(a, [token]);
        let right = g.production_id(b, [token]);
        if allow {
            g.allow_conflict(left, right, Symbol::EOF);
        }
        g.start(source);
        g.compile()
    };
    assert!(matches!(build(false), Err(CompileError::Conflict { .. })));
    let grammar = build(true).unwrap();
    assert!(accepts(&grammar, &lex(&grammar, b"c").unwrap()));
    assert_eq!(grammar.to_bytes(), build(true).unwrap().to_bytes());
}

#[test]
fn layout_flags_require_complete_distinct_terminal_roles() {
    let mut grammar = GrammarBuilder::new();
    let newline = grammar.terminal("NEWLINE", Regex::byte(b'\n'), false);
    grammar.set_symbol_flags(newline, ironoak_abi::SYMBOL_NEWLINE);
    let document = grammar.nonterminal("document", true);
    grammar.production(document, [newline]);
    grammar.start(document);
    assert!(matches!(
        grammar.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));

    let mut grammar = GrammarBuilder::new();
    let word = grammar.terminal("word", Regex::byte(b'a'), true);
    grammar.set_symbol_flags(word, ironoak_abi::SYMBOL_OPEN | ironoak_abi::SYMBOL_CLOSE);
    let document = grammar.nonterminal("document", true);
    grammar.production(document, [word]);
    grammar.start(document);
    assert!(matches!(
        grammar.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));
}

fn single_token(pattern: Regex) -> Result<OwnedGrammar, CompileError> {
    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("token", pattern, true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [token]);
    builder.start(document);
    builder.compile()
}

fn lex(grammar: &OwnedGrammar, source: &[u8]) -> Option<Vec<u32>> {
    let abi = grammar.as_abi();
    let mut tokens = Vec::new();
    let mut position = 0;
    while position < source.len() {
        let mut state = 0usize;
        let mut cursor = position;
        let mut accepted = None;
        while cursor < source.len() {
            let next = grammar._lex_transitions[state * 256 + source[cursor] as usize];
            if next == ironoak_abi::NONE {
                break;
            }
            state = next as usize;
            cursor += 1;
            let token = grammar._lex_accepts[state];
            if token != ironoak_abi::NONE {
                accepted = Some((token, cursor));
            }
        }
        let (token, end) = accepted?;
        if grammar._symbol_flags[token as usize] & ironoak_abi::SYMBOL_SKIP == 0 {
            tokens.push(token);
        }
        position = end;
    }
    assert_eq!(grammar._lex_accepts.len(), abi.lexer_state_count as usize);
    Some(tokens)
}

fn accepts(grammar: &OwnedGrammar, tokens: &[u32]) -> bool {
    let abi = grammar.as_abi();
    let mut stack = vec![0usize];
    let mut position = 0;
    for _ in 0..10_000 {
        let state = *stack.last().unwrap();
        let token = tokens.get(position).copied().unwrap_or(ironoak_abi::EOF);
        let action = grammar._parse_actions[state * abi.terminal_count as usize + token as usize];
        if action == ironoak_abi::ACCEPT {
            return position == tokens.len();
        }
        if action > 0 {
            if position == tokens.len() {
                return false;
            }
            stack.push((action - 1) as usize);
            position += 1;
        } else if action < 0 {
            let production = grammar._productions[(-action - 1) as usize];
            if production.rhs_len as usize >= stack.len() {
                return false;
            }
            stack.truncate(stack.len() - production.rhs_len as usize);
            let next = grammar._parse_gotos[*stack.last().unwrap()
                * abi.nonterminal_count as usize
                + (production.lhs - abi.terminal_count) as usize];
            if next == ironoak_abi::NONE {
                return false;
            }
            stack.push(next as usize);
        } else {
            return false;
        }
    }
    panic!("test parser step limit reached");
}

#[test]
fn rejects_nullable_tokens() {
    for pattern in [
        Regex::Empty,
        Regex::literal(""),
        Regex::byte(b'a').optional(),
        Regex::choice([Regex::byte(b'a'), Regex::Empty]),
        Regex::sequence([Regex::Empty, Regex::byte(b'a').zero_or_more()]),
    ] {
        assert!(matches!(
            single_token(pattern),
            Err(CompileError::NullableToken { .. })
        ));
    }
}

#[test]
fn rejects_nullable_skip_tokens() {
    let mut builder = GrammarBuilder::new();
    let document = builder.nonterminal("document", true);
    builder.skip("space", Regex::byte(b' ').zero_or_more());
    builder.production(document, []);
    builder.start(document);
    assert!(
        matches!(builder.compile(), Err(CompileError::NullableToken { token }) if token == "space")
    );
}

#[test]
fn rejects_shift_reduce_conflict() {
    let mut builder = GrammarBuilder::new();
    let atom = builder.terminal("atom", Regex::byte(b'a'), true);
    let expression = builder.nonterminal("expression", true);
    builder.production(expression, [expression, expression]);
    builder.production(expression, [atom]);
    builder.start(expression);
    let error = builder
        .compile()
        .err()
        .expect("ambiguous grammar must fail");
    assert!(matches!(error, CompileError::Conflict { .. }));
    assert!(error.to_string().contains("LR(1) conflict"));
}

#[test]
fn rejects_reduce_reduce_conflict() {
    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("token", Regex::byte(b'a'), true);
    let document = builder.nonterminal("document", true);
    let a = builder.nonterminal("a", false);
    let b = builder.nonterminal("b", false);
    builder.production(document, [a]);
    builder.production(document, [b]);
    builder.production(a, [token]);
    builder.production(b, [token]);
    builder.start(document);
    assert!(
        matches!(builder.compile(), Err(CompileError::Conflict { existing, incoming, .. })
        if existing < 0 && incoming < 0)
    );
}

#[test]
fn committed_shifts_remove_retries_and_preserve_other_ambiguities() {
    for unrelated in [false, true] {
        let mut g = GrammarBuilder::new();
        let allocate = g.terminal("allocate", Regex::byte(b'n'), false);
        let type_token = g.terminal("type", Regex::byte(b'T'), true);
        let value = g.terminal("value", Regex::byte(b'x'), true);
        let star = g.terminal("star", Regex::byte(b'*'), false);
        let qualifier = g.terminal("qualifier", Regex::byte(b'q'), false);
        let semi = g.terminal("semi", Regex::byte(b';'), false);
        let lp = g.terminal("lp", Regex::byte(b'('), false);
        let rp = g.terminal("rp", Regex::byte(b')'), false);
        let document = g.nonterminal("document", true);
        let expr = g.nonterminal("expression", true);
        let atom = g.nonterminal("atom", true);
        let ty = g.nonterminal("type_id", true);
        let pointers = g.nonterminal("pointers", true);
        g.production(document, [expr, semi]);
        g.production(expr, [atom]);
        g.production(expr, [expr, star, atom]);
        g.production(atom, [allocate, ty]);
        g.production(atom, [value]);
        g.production(atom, [lp, expr, rp]);
        let plain = g.production_id(ty, [type_token]);
        let pointer_type = g.production_id(ty, [type_token, pointers]);
        let first = g.production_id(pointers, [star]);
        let qualified = g.production_id(pointers, [star, qualifier]);
        let repeated = g.production_id(pointers, [pointers, star]);
        g.commit_shift(plain, first, star);
        g.commit_shift(plain, qualified, star);
        g.commit_shift(pointer_type, repeated, star);
        if unrelated {
            let marker = g.terminal("marker", Regex::byte(b'v'), false);
            let left = g.nonterminal("left", false);
            let right = g.nonterminal("right", false);
            let a = g.production_id(left, [value]);
            let b = g.production_id(right, [value]);
            g.production(document, [marker, left, semi]);
            g.production(document, [marker, right, semi]);
            g.allow_conflict(a, b, semi);
        }
        g.start(document);
        let grammar = g.compile().unwrap();
        assert_eq!(
            grammar.as_abi().abi_version,
            if unrelated {
                ironoak_abi::AMBIGUITY_ABI_VERSION
            } else {
                ironoak_abi::ABI_VERSION
            }
        );
        assert!(grammar.as_prefix_abi().is_none());
        assert_eq!(grammar._conflicts.len(), usize::from(unrelated));
        let decoded = OwnedGrammar::from_bytes(&grammar.to_bytes()).unwrap();
        assert_eq!(grammar._parse_actions, decoded._parse_actions);
        assert_eq!(grammar._choices, decoded._choices);
        for source in [b"nT;".as_slice(), b"nT*;", b"nT**;", b"nT*q;", b"(nT)*x;"] {
            assert!(accepts(&decoded, &lex(&decoded, source).unwrap()));
        }
        assert!(!accepts(&decoded, &lex(&decoded, b"nT*x;").unwrap()));
        assert!(!accepts(&decoded, &lex(&decoded, b"nT**x;").unwrap()));
    }
}

#[test]
fn committed_shifts_require_all_owners_and_reduce_reduce_annotations() {
    for (all_owners, allow_pair) in [(false, true), (true, false), (true, true)] {
        let mut g = GrammarBuilder::new();
        let token = g.terminal("token", Regex::byte(b't'), false);
        let next = g.terminal("next", Regex::byte(b's'), false);
        let tail = g.terminal("tail", Regex::byte(b'x'), false);
        let extra = g.terminal("extra", Regex::byte(b'q'), false);
        let document = g.nonterminal("document", true);
        let shifted = g.nonterminal("shifted", true);
        let left = g.nonterminal("left", true);
        let right = g.nonterminal("right", true);
        g.production(document, [shifted, tail]);
        g.production(document, [left, next]);
        g.production(document, [right, next]);
        let a = g.production_id(shifted, [token, next]);
        let b = g.production_id(shifted, [token, next, extra]);
        let left_rule = g.production_id(left, [token]);
        let right_rule = g.production_id(right, [token]);
        g.commit_shift(left_rule, a, next);
        g.commit_shift(right_rule, a, next);
        g.commit_shift(right_rule, b, next);
        if all_owners {
            g.commit_shift(left_rule, b, next);
        } else {
            g.allow_conflict(left_rule, a, next);
        }
        if allow_pair {
            g.allow_conflict(left_rule, right_rule, next);
        }
        g.start(document);
        let result = g.compile();
        if all_owners && allow_pair {
            let grammar = result.unwrap();
            assert!(grammar._conflicts.is_empty());
            assert!(accepts(&grammar, &lex(&grammar, b"tsx").unwrap()));
            assert!(accepts(&grammar, &lex(&grammar, b"tsqx").unwrap()));
            assert!(!accepts(&grammar, &lex(&grammar, b"ts").unwrap()));
        } else {
            assert!(matches!(result, Err(CompileError::Conflict { .. })));
        }
    }
}

#[test]
fn committed_shifts_validate_handles_terminals_and_duplicates() {
    for case in 0..6 {
        let mut g = GrammarBuilder::new();
        let token = g.terminal("token", Regex::byte(b't'), false);
        let other = g.terminal("other", Regex::byte(b'x'), false);
        let document = g.nonterminal("document", true);
        let rule = g.production_id(document, [token]);
        match case {
            0 => {
                g.commit_shift(ProductionId(usize::MAX), rule, token);
            }
            1 => {
                g.commit_shift(rule, ProductionId(usize::MAX), token);
            }
            2 => {
                g.commit_shift(rule, rule, document);
            }
            3 => {
                g.commit_shift(rule, rule, other);
            }
            4 => {
                g.commit_shift(rule, rule, token);
                g.commit_shift(rule, rule, token);
            }
            _ => {
                g.commit_shift(rule, rule, Symbol(usize::MAX));
            }
        }
        g.start(document);
        assert!(matches!(g.compile(), Err(CompileError::InvalidGrammar(_))));
    }
}

#[test]
fn uses_maximal_munch_declaration_order_and_skip_flags() {
    let mut builder = GrammarBuilder::new();
    let keyword = builder.terminal("if", Regex::literal("if"), true);
    let document = builder.nonterminal("document", true);
    let identifier = builder.terminal("identifier", Regex::range(b'a', b'z').one_or_more(), true);
    let space = builder.skip("space", Regex::bytes(b" \t").one_or_more());
    builder.production(document, [keyword, identifier]);
    builder.start(document);
    let grammar = builder.compile().unwrap();
    let keyword_id = grammar.symbol_id(keyword).unwrap();
    let identifier_id = grammar.symbol_id(identifier).unwrap();
    assert_eq!(keyword_id, 2);
    assert_eq!(identifier_id, 3);
    assert_eq!(grammar.symbol_id(space), Some(4));
    assert_eq!(grammar.symbol_id(document), Some(5));
    assert_eq!(
        lex(&grammar, b"if iffy"),
        Some(vec![keyword_id, identifier_id])
    );
    assert!(accepts(&grammar, &lex(&grammar, b"if\tiffy").unwrap()));
    assert!(!accepts(&grammar, &lex(&grammar, b"iffy if").unwrap()));
    assert_eq!(lex(&grammar, b"@"), None);
}

#[test]
fn canonical_lr1_handles_a_non_slr_grammar() {
    // S -> L '=' R | R; L -> '*' R | 'id'; R -> L.
    let mut builder = GrammarBuilder::new();
    let id = builder.terminal("id", Regex::byte(b'i'), true);
    let star = builder.terminal("*", Regex::byte(b'*'), false);
    let equal = builder.terminal("=", Regex::byte(b'='), false);
    let s = builder.nonterminal("S", true);
    let l = builder.nonterminal("L", true);
    let r = builder.nonterminal("R", true);
    builder.production(s, [l, equal, r]);
    builder.production(s, [r]);
    builder.production(l, [star, r]);
    builder.production(l, [id]);
    builder.production(r, [l]);
    builder.start(s);
    let grammar = builder.compile().unwrap();
    for source in ["i", "i=i", "*i=i", "i=**i"] {
        assert!(
            accepts(&grammar, &lex(&grammar, source.as_bytes()).unwrap()),
            "{source}"
        );
    }
}

#[test]
fn nullable_productions_keep_lr1_lookaheads() {
    let mut builder = GrammarBuilder::new();
    let a = builder.terminal("a", Regex::byte(b'a'), true);
    let b = builder.terminal("b", Regex::byte(b'b'), true);
    let document = builder.nonterminal("document", true);
    let optional = builder.nonterminal("optional", false);
    builder.production(document, [optional, b]);
    builder.production(optional, []);
    builder.production(optional, [a]);
    builder.start(document);
    let grammar = builder.compile().unwrap();
    assert!(accepts(&grammar, &lex(&grammar, b"b").unwrap()));
    assert!(accepts(&grammar, &lex(&grammar, b"ab").unwrap()));
    assert!(!accepts(&grammar, &lex(&grammar, b"a").unwrap()));
}

#[test]
fn bounded_repetition_and_byte_sets() {
    let grammar = single_token(Regex::sequence([
        Regex::bytes(b"xy"),
        Regex::range(b'0', b'9').repeat(2, Some(3)),
        Regex::byte(b'!').optional(),
    ]))
    .unwrap();
    assert!(accepts(&grammar, &lex(&grammar, b"x01!").unwrap()));
    assert!(accepts(&grammar, &lex(&grammar, b"y123").unwrap()));
    assert_eq!(lex(&grammar, b"x1"), None);
    assert_eq!(lex(&grammar, b"x1234"), None);
}

#[test]
fn limits_and_invalid_patterns_return_errors() {
    assert!(matches!(
        single_token(Regex::range(b'z', b'a')),
        Err(CompileError::InvalidRegex { .. })
    ));
    assert!(matches!(
        single_token(Regex::byte(b'a').repeat(2, Some(1))),
        Err(CompileError::InvalidRegex { .. })
    ));
    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("token", Regex::byte(b'a'), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [token]);
    builder.start(document);
    builder.limits(Limits {
        max_dfa_states: 1,
        ..Limits::default()
    });
    assert!(matches!(
        builder.compile(),
        Err(CompileError::LimitExceeded {
            resource: "DFA states",
            ..
        })
    ));
}

#[test]
fn owns_stable_utf8_names_and_is_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<OwnedGrammar>();
    let mut builder = GrammarBuilder::new();
    let word = builder.terminal("文字", Regex::literal("a"), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [word]);
    builder.start(document);
    let original = builder.compile().unwrap();
    let header = original.as_abi() as *const Grammar;
    let names = original.as_abi().symbol_names;
    let moved = Box::new(original);
    assert_eq!(header, moved.as_abi() as *const Grammar);
    assert_eq!(names, moved.as_abi().symbol_names);
    // SAFETY: The immutable name storage belongs to `moved` and remains alive.
    let name = unsafe { &*names.add(2) };
    let bytes = unsafe { std::slice::from_raw_parts(name.data, name.len) };
    assert_eq!(std::str::from_utf8(bytes).unwrap(), "文字");
}

#[test]
fn mode_dfas_switch_tokens_and_publish_abi2() {
    let mut builder = GrammarBuilder::new();
    let backtick = builder.terminal("backtick", Regex::byte(b'`'), true);
    let marker = builder.terminal("marker", Regex::literal("${"), true);
    let identifier = builder.terminal("identifier", Regex::byte(b'y'), true);
    let close = builder.terminal("close", Regex::byte(b'}'), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [backtick, marker, identifier, close, backtick]);
    builder.start(document);
    let template = builder.lexer_mode("template");
    let expression = builder.lexer_mode("expression");
    builder.set_token_modes(backtick, &[LexerMode::DEFAULT, template]);
    builder.set_token_modes(marker, &[template]);
    builder.copy_lexer_mode(LexerMode::DEFAULT, expression);
    builder.set_token_modes(identifier, &[expression]);
    builder.set_token_modes(close, &[expression]);
    builder.mode_action(
        LexerMode::DEFAULT,
        backtick,
        ModeAction {
            operation: ironoak_abi::MODE_PUSH,
            target: template.0 as u32,
        },
    );
    builder.mode_action(
        template,
        marker,
        ModeAction {
            operation: ironoak_abi::MODE_PUSH,
            target: expression.0 as u32,
        },
    );
    builder.mode_action(
        expression,
        close,
        ModeAction {
            operation: ironoak_abi::MODE_POP,
            target: 0,
        },
    );
    builder.mode_action(
        template,
        backtick,
        ModeAction {
            operation: ironoak_abi::MODE_POP,
            target: 0,
        },
    );
    let grammar = builder.compile().unwrap();
    let mode_abi = grammar.as_mode_abi().unwrap();
    assert_eq!(grammar.as_abi().abi_version, ironoak_abi::MODE_ABI_VERSION);
    assert_eq!(mode_abi.mode_count, 3);
    let starts = unsafe {
        std::slice::from_raw_parts(mode_abi.mode_start_states, mode_abi.mode_count as usize)
    };
    let actions = unsafe {
        std::slice::from_raw_parts(
            mode_abi.mode_actions,
            mode_abi.mode_count as usize * grammar.as_abi().terminal_count as usize,
        )
    };
    let mut stack = vec![LexerMode::DEFAULT.0];
    let mut position = 0;
    let mut output = Vec::new();
    let source = b"`${y}`";
    while position < source.len() {
        let mode = *stack.last().unwrap();
        let mut state = starts[mode] as usize;
        let mut cursor = position;
        let mut accepted = None;
        while cursor < source.len() {
            let next = grammar._lex_transitions[state * 256 + source[cursor] as usize];
            if next == ironoak_abi::NONE {
                break;
            }
            state = next as usize;
            cursor += 1;
            if grammar._lex_accepts[state] != ironoak_abi::NONE {
                accepted = Some((grammar._lex_accepts[state], cursor));
            }
        }
        let (symbol, end) = accepted.unwrap();
        output.push(symbol);
        let action = actions[mode * grammar.as_abi().terminal_count as usize + symbol as usize];
        match action.operation {
            ironoak_abi::MODE_STAY => {}
            ironoak_abi::MODE_PUSH => stack.push(action.target as usize),
            ironoak_abi::MODE_POP => {
                stack.pop();
            }
            _ => panic!("unexpected action"),
        }
        position = end;
    }
    assert_eq!(
        output,
        [backtick, marker, identifier, close, backtick].map(|s| grammar.symbol_id(s).unwrap())
    );
    assert_eq!(stack, [LexerMode::DEFAULT.0]);
}

#[test]
fn rejects_invalid_mode_actions_and_incomplete_layout() {
    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("token", Regex::byte(b'a'), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [token]);
    builder.start(document);
    builder.lexer_mode("expression");
    builder.mode_action(
        LexerMode::DEFAULT,
        Symbol::EOF,
        ModeAction {
            operation: ironoak_abi::MODE_POP,
            target: 0,
        },
    );
    assert!(matches!(
        builder.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));

    let mut builder = GrammarBuilder::new();
    let newline = builder.terminal("newline", Regex::byte(b'\n'), false);
    builder.set_symbol_flags(newline, ironoak_abi::SYMBOL_NEWLINE);
    let document = builder.nonterminal("document", true);
    builder.production(document, [newline]);
    builder.start(document);
    builder.lexer_mode("expression");
    assert!(matches!(
        builder.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));
}

#[test]
fn prefix_actions_check_the_shortest_possible_match() {
    for (pattern, minimum) in [
        (Regex::literal("abcd"), 4),
        (Regex::bytes(b"ab"), 1),
        (Regex::byte(b'a').repeat(2, Some(4)), 2),
        (
            Regex::choice([Regex::literal("abcd"), Regex::literal("ab")]),
            2,
        ),
        (
            Regex::sequence([Regex::literal("a"), Regex::byte(b'b').one_or_more()]),
            2,
        ),
        (Regex::choice([Regex::choice([]), Regex::literal("ab")]), 2),
    ] {
        for prefix in 1..=minimum + 1 {
            let mut builder = GrammarBuilder::new();
            let token = builder.terminal("token", pattern.clone(), true);
            let document = builder.nonterminal("document", true);
            builder.production(document, [token]);
            builder.start(document);
            builder.lexer_mode("second");
            builder.mode_action(
                LexerMode::DEFAULT,
                token,
                ModeAction::default().with_prefix(prefix),
            );
            assert_eq!(
                builder.compile().is_ok(),
                prefix <= minimum,
                "{pattern:?}: {prefix}"
            );
        }
    }
}

#[test]
fn rejects_mode_configuration_without_an_extra_mode() {
    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("token", Regex::byte(b'a'), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [token]);
    builder.start(document);
    builder.mode_action(LexerMode::DEFAULT, token, ModeAction::default());
    assert!(matches!(
        builder.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));

    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("token", Regex::byte(b'a'), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [token]);
    builder.start(document);
    builder.set_token_modes(token, &[]);
    assert!(matches!(
        builder.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));

    let grammar = single_token(Regex::byte(b'a')).unwrap();
    assert_eq!(grammar.as_abi().abi_version, ironoak_abi::ABI_VERSION);
    assert!(grammar.as_mode_abi().is_none());
}

#[test]
fn switch_and_enter_actions_check_each_target_mode() {
    for (operation, target, valid) in [
        (ironoak_abi::MODE_SWITCH, 1, true),
        (ironoak_abi::MODE_SWITCH, 2, false),
        (ironoak_abi::MODE_ENTER, 1 << 16, true),
        (ironoak_abi::MODE_ENTER, 1, true),
        (ironoak_abi::MODE_ENTER, 2, false),
        (ironoak_abi::MODE_ENTER, 2 << 16, false),
        (ironoak_abi::MODE_BEGIN, 0, true),
        (ironoak_abi::MODE_BEGIN, 1, true),
        (ironoak_abi::MODE_BEGIN, 2, true),
        (ironoak_abi::MODE_BEGIN, 3, false),
    ] {
        let mut builder = GrammarBuilder::new();
        let token = builder.terminal("token", Regex::byte(b'a'), true);
        let document = builder.nonterminal("document", true);
        builder.production(document, [token]);
        builder.start(document);
        builder.lexer_mode("second");
        builder.mode_action(LexerMode::DEFAULT, token, ModeAction { operation, target });
        assert_eq!(builder.compile().is_ok(), valid, "{operation} {target}");
    }
}

#[test]
fn capture_delimiter_resolves_symbolic_close() {
    let mut builder = GrammarBuilder::new();
    let close = builder.terminal("close", Regex::byte(b'}'), true);
    let token = builder.terminal("delimiter", Regex::byte(b'!'), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [token, close]);
    builder.start(document);
    let body = builder.lexer_mode("body");
    builder.capture_delimiter(
        LexerMode::DEFAULT,
        token,
        body,
        close,
        ironoak_abi::CAPTURE_TRIM_PAIR
            | ironoak_abi::CAPTURE_STRIP_TABS
            | ironoak_abi::CAPTURE_IDENTIFIER_BOUNDARY
            | ironoak_abi::CAPTURE_VALIDATE_INDENT,
    );
    let grammar = builder.compile().unwrap();
    let abi = grammar.as_mode_abi().unwrap();
    let count = grammar.as_abi().terminal_count as usize;
    let actions =
        unsafe { std::slice::from_raw_parts(abi.mode_actions, abi.mode_count as usize * count) };
    let action = actions[grammar.symbol_id(token).unwrap() as usize];
    assert_eq!(action.operation, ironoak_abi::MODE_CAPTURE);
    assert_eq!(action.target & 0xff, body.id());
    assert_eq!(
        (action.target >> 8) & 0xffff,
        grammar.symbol_id(close).unwrap()
    );
    assert_eq!(action.target & (15 << 24), 15 << 24);
}

#[test]
fn symbolic_capture_rejects_eof_skip_and_bad_mode() {
    for end_kind in [0, 1] {
        let mut builder = GrammarBuilder::new();
        let token = builder.terminal("delimiter", Regex::byte(b'!'), true);
        let close = builder.terminal("close", Regex::byte(b'}'), true);
        let skip = builder.skip("skip", Regex::byte(b' '));
        let document = builder.nonterminal("document", true);
        builder.production(document, [token, close]);
        builder.start(document);
        let body = builder.lexer_mode("body");
        let end = if end_kind == 0 { Symbol::EOF } else { skip };
        builder.capture_delimiter(LexerMode::DEFAULT, token, body, end, 0);
        assert!(matches!(
            builder.compile(),
            Err(CompileError::InvalidGrammar(_))
        ));
    }
    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("delimiter", Regex::byte(b'!'), true);
    let close = builder.terminal("close", Regex::byte(b'}'), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [token, close]);
    builder.start(document);
    builder.lexer_mode("body");
    builder.capture_delimiter(LexerMode::DEFAULT, token, LexerMode(8), close, 0);
    assert!(matches!(
        builder.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));
}

#[test]
fn symbolic_capture_rejects_unknown_flags() {
    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("delimiter", Regex::byte(b'!'), true);
    let close = builder.terminal("close", Regex::byte(b'}'), true);
    let document = builder.nonterminal("document", true);
    builder.production(document, [token, close]);
    builder.start(document);
    let body = builder.lexer_mode("body");
    builder.capture_delimiter(LexerMode::DEFAULT, token, body, close, 1 << 29);
    assert!(matches!(
        builder.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));
}

#[test]
fn raw_capture_action_checks_packed_fields() {
    for target in [1, 2 | (1 << 29), 2 | (3 << 8), 2] {
        let mut builder = GrammarBuilder::new();
        let token = builder.terminal("token", Regex::byte(b'a'), true);
        let document = builder.nonterminal("document", true);
        builder.production(document, [token]);
        builder.start(document);
        builder.lexer_mode("body");
        builder.mode_action(
            LexerMode::DEFAULT,
            token,
            ModeAction {
                operation: ironoak_abi::MODE_CAPTURE,
                target,
            },
        );
        assert!(matches!(
            builder.compile(),
            Err(CompileError::InvalidGrammar(_))
        ));
    }
}

#[test]
fn precompiled_binary_image_round_trips_standard_and_mode_grammars() {
    let mut builder = GrammarBuilder::new();
    let word = builder.terminal("word", Regex::range(b'a', b'z').one_or_more(), true);
    builder.skip("space", Regex::byte(b' ').one_or_more());
    let document = builder.nonterminal("document", true);
    builder.production(document, [word]);
    builder.start(document);
    let grammar = builder.compile().unwrap();
    let bytes = grammar.to_bytes();
    let restored = OwnedGrammar::from_bytes(&bytes).unwrap();
    assert_eq!(grammar.as_abi().abi_version, ironoak_abi::ABI_VERSION);
    assert!(grammar.as_prefix_abi().is_none());
    assert!(restored.as_prefix_abi().is_none());
    assert_eq!(restored.to_bytes(), bytes);
    assert_eq!(restored.symbol_id(word), grammar.symbol_id(word));
    assert_eq!(restored.as_abi().state_count, grammar.as_abi().state_count);

    let mut mode_builder = GrammarBuilder::new();
    let open = mode_builder.terminal("open", Regex::byte(b'{'), false);
    let close = mode_builder.terminal("close", Regex::byte(b'}'), false);
    let inner = mode_builder.lexer_mode("inner");
    mode_builder.set_token_modes(close, &[inner]);
    mode_builder.mode_action(
        LexerMode::DEFAULT,
        open,
        ModeAction {
            operation: ironoak_abi::MODE_PUSH,
            target: inner.id(),
        },
    );
    mode_builder.mode_action(
        inner,
        close,
        ModeAction {
            operation: ironoak_abi::MODE_POP,
            target: 0,
        },
    );
    let root = mode_builder.nonterminal("document", true);
    mode_builder.production(root, [open, close]);
    mode_builder.start(root);
    let mode_grammar = mode_builder.compile().unwrap();
    assert_eq!(
        mode_grammar.as_abi().abi_version,
        ironoak_abi::MODE_ABI_VERSION
    );
    assert!(mode_grammar.as_prefix_abi().is_none());
    let mode_bytes = mode_grammar.to_bytes();
    let restored_mode = OwnedGrammar::from_bytes(&mode_bytes).unwrap();
    assert_eq!(restored_mode.to_bytes(), mode_bytes);
    assert_eq!(
        restored_mode.as_mode_abi().unwrap().mode_count,
        mode_grammar.as_mode_abi().unwrap().mode_count
    );

    assert!(OwnedGrammar::from_bytes(b"short").is_err());
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(OwnedGrammar::from_bytes(&trailing).is_err());
}

#[test]
fn context_metadata_round_trips_and_keeps_class_terminal_unlexed() {
    let mut b = GrammarBuilder::new();
    let kw = b.terminal("kw", Regex::literal("type"), false);
    let id = b.terminal("id", Regex::range(b'a', b'z').one_or_more(), true);
    let class = b.terminal("type_name", Regex::choice([]), true);
    let lbrace = b.terminal("lbrace", Regex::byte(b'{'), false);
    let rbrace = b.terminal("rbrace", Regex::byte(b'}'), false);
    let decl = b.nonterminal("decl", true);
    let block = b.nonterminal("block", true);
    let root = b.nonterminal("root", true);
    b.production(root, [decl, class])
        .production(root, [block])
        .production(decl, [kw, id])
        .production(block, [lbrace, id, rbrace])
        .classify_names(id)
        .bind_name(decl, 1, class)
        .scope_on_shift(block, lbrace, 0, 1)
        .pop_scope_on_reduce(block, 1)
        .start(root);
    let g = b.compile().unwrap();
    let c = g.as_context_abi().unwrap();
    assert_eq!(c.modes.common.abi_version, ironoak_abi::CONTEXT_ABI_VERSION);
    assert_eq!(c.classifier_count, 1);
    assert_eq!(unsafe { *c.classifiers }, g.symbol_id(id).unwrap());
    let reductions = unsafe {
        std::slice::from_raw_parts(
            c.reduction_actions,
            c.modes.common.production_count as usize,
        )
    };
    assert!(
        reductions
            .iter()
            .any(|a| a.operation == ironoak_abi::REDUCE_BIND
                && a.child_index == 1
                && a.symbol == g.symbol_id(class).unwrap())
    );
    assert!(
        reductions
            .iter()
            .any(|a| a.operation == ironoak_abi::REDUCE_POP && a.count == 1)
    );
    let scope = unsafe {
        std::slice::from_raw_parts(
            c.scope_actions,
            c.modes.common.state_count as usize * c.modes.common.terminal_count as usize,
        )
    };
    assert!(scope.contains(&(1 << 16)));
    let actions = unsafe {
        std::slice::from_raw_parts(
            c.modes.common.parse_actions,
            c.modes.common.state_count as usize * c.modes.common.terminal_count as usize,
        )
    };
    let raw_id = g.symbol_id(id).unwrap() as usize;
    let class_id = g.symbol_id(class).unwrap() as usize;
    assert!(
        actions
            .chunks(c.modes.common.terminal_count as usize)
            .any(|row| row[class_id] < 0 && row[raw_id] == row[class_id])
    );
    let accepts = unsafe {
        std::slice::from_raw_parts(
            c.modes.common.lex_accepts,
            c.modes.common.lexer_state_count as usize,
        )
    };
    assert!(!accepts.contains(&g.symbol_id(class).unwrap()));
    let bytes = g.to_bytes();
    let restored = OwnedGrammar::from_bytes(&bytes).unwrap();
    assert_eq!(restored.to_bytes(), bytes);
    assert!(restored.as_context_abi().is_some());
    assert!(restored.as_prefix_abi().is_none());
}

#[test]
fn context_metadata_rejects_bad_indexes_and_targets() {
    for (index, skip_target) in [(1, false), (0, true)] {
        let mut b = GrammarBuilder::new();
        let token = b.terminal("token", Regex::byte(b'x'), true);
        let target = if skip_target {
            b.skip("target", Regex::byte(b'y'))
        } else {
            b.terminal("target", Regex::choice([]), true)
        };
        let lhs = b.nonterminal("lhs", true);
        b.production(lhs, [token])
            .bind_name(lhs, index, target)
            .start(lhs);
        assert!(matches!(b.compile(), Err(CompileError::InvalidGrammar(_))));
    }
}

#[test]
fn scope_shift_conflicts_with_unannotated_item_on_same_shift() {
    let mut b = GrammarBuilder::new();
    let token = b.terminal("token", Regex::byte(b'x'), false);
    let left = b.nonterminal("left", true);
    let right = b.nonterminal("right", true);
    let root = b.nonterminal("root", true);
    b.production(root, [left])
        .production(root, [right])
        .production(left, [token])
        .production(right, [token])
        .scope_on_shift(left, token, 0, 1)
        .start(root);
    assert!(matches!(b.compile(), Err(CompileError::InvalidGrammar(_))));
}

fn prefix_builder(pattern: Regex) -> (GrammarBuilder, Symbol, Symbol, Symbol) {
    let mut builder = GrammarBuilder::new();
    let raw = builder.terminal("raw", pattern, true);
    let root = builder.nonterminal("root", true);
    let replacement = builder.terminal("replacement", Regex::byte(b'>'), false);
    builder
        .production(root, [raw])
        .production(root, [replacement])
        .start(root);
    (builder, raw, replacement, root)
}

#[test]
fn prefix_alternatives_require_a_strictly_shorter_match() {
    for (pattern, minimum) in [
        (Regex::literal("abcd"), 4),
        (Regex::bytes(b"ab"), 1),
        (Regex::byte(b'a').repeat(2, Some(4)), 2),
        (
            Regex::choice([Regex::literal("abcd"), Regex::literal("ab")]),
            2,
        ),
        (
            Regex::sequence([Regex::byte(b'a'), Regex::byte(b'b').one_or_more()]),
            2,
        ),
        (Regex::choice([Regex::choice([]), Regex::literal("ab")]), 2),
        (Regex::choice([]), 0),
    ] {
        for prefix in 0..=minimum + 1 {
            let (mut builder, raw, replacement, _) = prefix_builder(pattern.clone());
            builder.prefix_alternative(raw, replacement, prefix);
            assert_eq!(
                builder.compile().is_ok(),
                prefix > 0 && prefix < minimum,
                "{pattern:?}: {prefix}"
            );
        }
    }
}

#[test]
fn prefix_alternatives_reject_bad_symbols_roles_duplicates_and_chains() {
    for case in 0..16 {
        let (mut builder, raw, replacement, root) = prefix_builder(Regex::literal(">>"));
        let skip = builder.skip("space", Regex::literal("  "));
        let other = builder.terminal("other", Regex::literal(">>>"), false);
        let (from, to) = match case {
            0 => (Symbol::EOF, replacement),
            1 => (Symbol::ERROR, replacement),
            2 => (root, replacement),
            3 => (Symbol(usize::MAX), replacement),
            4 => (skip, replacement),
            5 => (raw, Symbol::EOF),
            6 => (raw, Symbol::ERROR),
            7 => (raw, root),
            8 => (raw, Symbol(usize::MAX)),
            9 => (raw, skip),
            10 => (raw, raw),
            _ => (raw, replacement),
        };
        builder.prefix_alternative(from, to, 1);
        match case {
            11 => {
                builder.prefix_alternative(raw, replacement, 1);
            }
            12 => {
                builder.set_symbol_flags(raw, ironoak_abi::SYMBOL_OPEN);
            }
            13 => {
                builder.set_symbol_flags(replacement, ironoak_abi::SYMBOL_CLOSE);
            }
            14 => {
                builder.prefix_alternative(other, raw, 1);
            }
            15 => {
                builder.prefix_alternatives.clear();
                builder
                    .prefix_alternative(raw, other, 1)
                    .prefix_alternative(other, raw, 1);
            }
            _ => {}
        }
        assert!(
            matches!(builder.compile(), Err(CompileError::InvalidGrammar(_))),
            "case {case}"
        );
    }
}

#[test]
fn prefix_alternatives_require_default_actions_in_every_mode() {
    for use_raw in [false, true] {
        for mode_index in 0..3 {
            for action in [
                ModeAction::default(),
                ModeAction::default().with_prefix(1),
                ModeAction {
                    operation: ironoak_abi::MODE_POP,
                    target: 0,
                },
            ] {
                let (mut builder, raw, replacement, _) = prefix_builder(Regex::literal(">>"));
                let second = builder.lexer_mode("second");
                let inactive = builder.lexer_mode("inactive");
                builder.copy_lexer_mode(LexerMode::DEFAULT, second);
                builder.mode_action(
                    [LexerMode::DEFAULT, second, inactive][mode_index],
                    if use_raw { raw } else { replacement },
                    action,
                );
                builder.prefix_alternative(raw, replacement, 1);
                assert_eq!(builder.compile().is_ok(), action == ModeAction::default());
            }
        }
    }
}

#[test]
fn prefix_alternatives_exclude_names_regardless_of_configuration_order() {
    for prefix_first in [false, true] {
        for classifier in [false, true] {
            for use_raw in [false, true] {
                let (mut builder, raw, replacement, root) = prefix_builder(Regex::literal(">>"));
                if prefix_first {
                    builder.prefix_alternative(raw, replacement, 1);
                }
                let symbol = if use_raw { raw } else { replacement };
                if classifier {
                    builder.classify_names(symbol);
                } else {
                    builder.bind_name(root, 0, symbol);
                }
                if !prefix_first {
                    builder.prefix_alternative(raw, replacement, 1);
                }
                assert!(matches!(
                    builder.compile(),
                    Err(CompileError::InvalidGrammar(_))
                ));
            }
        }
    }
}

#[test]
fn prefix_alternatives_reject_layout_even_on_unmapped_terminals() {
    let (mut builder, raw, replacement, _) = prefix_builder(Regex::literal(">>"));
    for (name, byte, flag) in [
        ("newline", b'\n', ironoak_abi::SYMBOL_NEWLINE),
        ("indent", b'\t', ironoak_abi::SYMBOL_INDENT),
        ("dedent", b'\r', ironoak_abi::SYMBOL_DEDENT),
    ] {
        let token = builder.terminal(name, Regex::byte(byte), false);
        builder.set_symbol_flags(token, flag);
    }
    builder.prefix_alternative(raw, replacement, 1);
    assert!(matches!(
        builder.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));
}

#[test]
fn prefix_metadata_round_trips_with_and_without_modes_and_conflicts() {
    for modes in [false, true] {
        for conflicts in [false, true] {
            let (mut builder, raw, replacement, root) = prefix_builder(Regex::literal(">>"));
            if conflicts {
                let token = builder.terminal("token", Regex::byte(b'x'), true);
                let left = builder.nonterminal("left", false);
                let right = builder.nonterminal("right", false);
                builder.production(root, [left]).production(root, [right]);
                let first = builder.production_id(left, [token]);
                let second = builder.production_id(right, [token]);
                builder.allow_conflict(first, second, Symbol::EOF);
            }
            if modes {
                let second = builder.lexer_mode("second");
                builder.copy_lexer_mode(LexerMode::DEFAULT, second);
            }
            builder.prefix_alternative(raw, replacement, 1);
            let grammar = builder.compile().unwrap();
            let header = grammar.as_abi() as *const Grammar;
            let grammar = Box::new(grammar);
            assert_eq!(
                grammar.as_abi().abi_version,
                ironoak_abi::PREFIX_ABI_VERSION
            );
            assert_eq!(grammar.as_abi() as *const Grammar, header);
            let prefix = grammar.as_prefix_abi().unwrap();
            assert_eq!(
                header.cast::<PrefixGrammar>(),
                prefix as *const PrefixGrammar
            );
            assert!(std::ptr::eq(
                grammar.as_context_abi().unwrap(),
                &prefix.ambiguity.context
            ));
            assert!(std::ptr::eq(
                grammar.as_ambiguity_abi().unwrap(),
                &prefix.ambiguity
            ));
            let count = grammar.as_abi().terminal_count as usize;
            let alternatives =
                unsafe { std::slice::from_raw_parts(prefix.prefix_alternatives, count) };
            assert_eq!(
                alternatives[grammar.symbol_id(raw).unwrap() as usize],
                PrefixAlternative {
                    symbol: grammar.symbol_id(replacement).unwrap(),
                    prefix_bytes: 1
                }
            );
            assert_eq!(
                alternatives[grammar.symbol_id(replacement).unwrap() as usize],
                PrefixAlternative::default()
            );
            assert_eq!(grammar._scope_actions.len(), grammar._parse_actions.len());
            assert_eq!(grammar._conflict_lookup.len(), grammar._parse_actions.len());
            assert_eq!(prefix.ambiguity.conflict_count > 0, conflicts);
            if !conflicts {
                assert!(grammar._choices.is_empty());
                assert!(grammar._conflict_lookup.iter().all(|&entry| entry == 0));
            }
            let bytes = grammar.to_bytes();
            let restored = OwnedGrammar::from_bytes(&bytes).unwrap();
            assert_eq!(restored.to_bytes(), bytes);
            assert_eq!(restored._prefix_alternatives, grammar._prefix_alternatives);
            assert_eq!(
                (restored.as_abi() as *const Grammar).cast::<PrefixGrammar>(),
                restored.as_prefix_abi().unwrap() as *const PrefixGrammar
            );
        }
    }
}

fn set_image_prefix(
    bytes: &mut [u8],
    terminal_count: usize,
    raw: usize,
    symbol: u32,
    prefix_bytes: u32,
) {
    let offset = bytes.len() - terminal_count * 8 + raw * 8;
    bytes[offset..offset + 4].copy_from_slice(&symbol.to_le_bytes());
    bytes[offset + 4..offset + 8].copy_from_slice(&prefix_bytes.to_le_bytes());
}

#[test]
fn prefix_images_reject_malformed_missing_and_chained_maps() {
    let (mut builder, raw, replacement, root) = prefix_builder(Regex::literal(">>"));
    let other = builder.terminal("other", Regex::literal(">>>"), false);
    builder.prefix_alternative(raw, replacement, 1);
    let grammar = builder.compile().unwrap();
    let raw = grammar.symbol_id(raw).unwrap();
    let replacement = grammar.symbol_id(replacement).unwrap();
    let other = grammar.symbol_id(other).unwrap();
    let count = grammar.as_abi().terminal_count as usize;
    let bytes = grammar.to_bytes();
    for (from, to, length) in [
        (0, replacement, 1),
        (1, replacement, 1),
        (raw, 0, 1),
        (raw, 1, 1),
        (raw, grammar.symbol_id(root).unwrap(), 1),
        (raw, ironoak_abi::NONE, 1),
        (raw, replacement, 0),
        (raw, raw, 1),
        (raw, replacement, u32::MAX),
        (raw, ironoak_abi::NONE, 0),
        (replacement, raw, 1),
        (other, raw, 1),
    ] {
        let mut malformed = bytes.clone();
        set_image_prefix(&mut malformed, count, from as usize, to, length);
        assert!(
            matches!(
                OwnedGrammar::from_bytes(&malformed),
                Err(CompileError::InvalidGrammar(_))
            ),
            "{from} -> {to}, {length}"
        );
    }
    for removed in [1, count * 8] {
        assert!(OwnedGrammar::from_bytes(&bytes[..bytes.len() - removed]).is_err());
    }
    let mut large = bytes;
    set_image_prefix(&mut large, count, raw as usize, replacement, u32::MAX - 1);
    assert!(OwnedGrammar::from_bytes(&large).is_ok());
}

#[test]
fn prefix_images_reject_roles_modes_classifiers_and_binding_targets() {
    for case in 0..10 {
        for use_raw in [false, true] {
            let (mut builder, raw, replacement, root) = prefix_builder(Regex::literal(">>"));
            let identifier = builder.terminal("id", Regex::byte(b'i'), true);
            let class = builder.terminal("class", Regex::choice([]), true);
            let second = builder.lexer_mode("second");
            builder.copy_lexer_mode(LexerMode::DEFAULT, second);
            builder
                .classify_names(identifier)
                .bind_name(root, 0, class)
                .prefix_alternative(raw, replacement, 1);
            let mut grammar = builder.compile().unwrap();
            let id = grammar
                .symbol_id(if use_raw { raw } else { replacement })
                .unwrap() as usize;
            let identifier_id = grammar.symbol_id(identifier).unwrap() as usize;
            let count = grammar.as_abi().terminal_count as usize;
            match case {
                0 => grammar._symbol_flags[id] |= ironoak_abi::SYMBOL_SKIP,
                1 => grammar._symbol_flags[id] |= ironoak_abi::SYMBOL_OPEN,
                2 => grammar._symbol_flags[id] |= ironoak_abi::SYMBOL_CLOSE,
                3 => grammar._symbol_flags[identifier_id] |= ironoak_abi::SYMBOL_NEWLINE,
                4 => grammar._classifiers[0] = id as u32,
                5 => grammar._reduction_actions[0].symbol = id as u32,
                6 | 7 => {
                    grammar._mode_actions.as_mut().unwrap()[(case - 6) * count + id] =
                        ModeAction::default().with_prefix(1)
                }
                _ => {
                    grammar._mode_actions.as_mut().unwrap()[(case - 8) * count + id] = ModeAction {
                        operation: ironoak_abi::MODE_POP,
                        target: 0,
                    }
                }
            }
            assert!(
                matches!(
                    OwnedGrammar::from_bytes(&grammar.to_bytes()),
                    Err(CompileError::InvalidGrammar(_))
                ),
                "case {case}, raw {use_raw}"
            );
        }
    }
}

#[test]
fn prefix_images_preserve_legacy_context_bytes_and_zero_conflict_rules() {
    let build = |prefix| {
        let (mut builder, raw, replacement, root) = prefix_builder(Regex::literal(">>"));
        builder.pop_scope_on_reduce(root, 1);
        if prefix {
            builder.prefix_alternative(raw, replacement, 1);
        }
        builder.compile().unwrap()
    };
    let legacy = build(false);
    let prefix = build(true);
    assert_eq!(
        legacy.as_abi().abi_version,
        ironoak_abi::CONTEXT_ABI_VERSION
    );
    assert!(legacy.as_prefix_abi().is_none());
    let bytes = prefix.to_bytes();
    let map_len = prefix.as_abi().terminal_count as usize * 8;
    let ambiguity_len = 8 + prefix._conflict_lookup.len() * 4;
    let mut legacy_bytes = bytes[..bytes.len() - map_len - ambiguity_len].to_vec();
    legacy_bytes[8..12].copy_from_slice(&ironoak_abi::CONTEXT_ABI_VERSION.to_le_bytes());
    assert_eq!(legacy_bytes, legacy.to_bytes());
    assert_eq!(
        OwnedGrammar::from_bytes(&legacy_bytes).unwrap().to_bytes(),
        legacy_bytes
    );
    let mut empty_abi4 = bytes[..bytes.len() - map_len].to_vec();
    empty_abi4[8..12].copy_from_slice(&ironoak_abi::AMBIGUITY_ABI_VERSION.to_le_bytes());
    assert!(OwnedGrammar::from_bytes(&empty_abi4).is_err());
    let mut unused_choice = bytes.clone();
    let ambiguity_offset = bytes.len() - map_len - ambiguity_len;
    unused_choice[ambiguity_offset + 4..ambiguity_offset + 8].copy_from_slice(&1u32.to_le_bytes());
    unused_choice.splice(
        bytes.len() - map_len..bytes.len() - map_len,
        (-1i32).to_le_bytes(),
    );
    assert!(OwnedGrammar::from_bytes(&unused_choice).is_err());
    let mut bad_lookup = bytes;
    let lookup_offset = bad_lookup.len() - map_len - prefix._conflict_lookup.len() * 4;
    bad_lookup[lookup_offset..lookup_offset + 4].copy_from_slice(&1u32.to_le_bytes());
    assert!(OwnedGrammar::from_bytes(&bad_lookup).is_err());
}

#[test]
fn builder_annotation_indexes_preserve_validation_and_scale() {
    let mut builder = GrammarBuilder::new();
    let count = 64usize;
    let mut toks = Vec::with_capacity(count);
    for i in 0..count {
        let label = format!("t{i:03}");
        toks.push(builder.terminal(label.clone(), Regex::literal(label), false));
    }
    let root = builder.nonterminal("root", true);
    let mut nts = Vec::with_capacity(count);
    let mut prods = Vec::with_capacity(count);
    for i in 0..count {
        let nt = builder.nonterminal(format!("n{i:03}"), true);
        let p = builder.production_id(nt, [toks[i], toks[(i + 1) % count]]);
        nts.push(nt);
        prods.push(p);
        builder.production(root, [nt]);
    }
    // Single rule containing all terminals in RHS, referenced by many shift commitments.
    let long_guard = builder.terminal("long_guard", Regex::literal("long"), false);
    let long_rhs_nt = builder.nonterminal("long_rhs", true);
    let mut long_rhs = Vec::with_capacity(count + 1);
    long_rhs.push(long_guard);
    long_rhs.extend(toks.iter().copied());
    let long_prod = builder.production_id(long_rhs_nt, long_rhs);
    builder.production(root, [long_rhs_nt]);
    builder.start(root);
    for (i, &tok) in toks.iter().enumerate() {
        if i % 2 == 0 {
            builder.bind_name(nts[i], 0, toks[i]);
        } else {
            builder.pop_scope_on_reduce(nts[i], 1);
        }
        builder.scope_on_shift(nts[i], tok, 0, 1);
        builder.commit_shift(prods[i], long_prod, tok);
    }
    let compiled = builder.compile().expect("indexed annotations compile");
    let reductions = compiled.reduction_actions().unwrap();
    let bind_count = reductions
        .iter()
        .filter(|r| r.operation == ironoak_abi::REDUCE_BIND)
        .count();
    let pop_count = reductions
        .iter()
        .filter(|r| r.operation == ironoak_abi::REDUCE_POP)
        .count();
    assert_eq!(bind_count, count / 2);
    assert_eq!(pop_count, count / 2);

    // Negative check: out-of-range child index still names the exact production index.
    let mut bad_bind = GrammarBuilder::new();
    let a = bad_bind.terminal("a", Regex::byte(b'a'), false);
    let r = bad_bind.nonterminal("r", true);
    bad_bind.production(r, [a]);
    bad_bind.production(r, [a, a]);
    bad_bind.bind_name(r, 1, a);
    bad_bind.start(r);
    let err = bad_bind.compile().err().unwrap().to_string();
    assert!(err.contains("production 0"), "unexpected error: {err}");

    // Negative check: scope_shift terminal absent from LHS RHS.
    let mut bad_shift = GrammarBuilder::new();
    let a = bad_shift.terminal("a", Regex::byte(b'a'), false);
    let b = bad_shift.terminal("b", Regex::byte(b'b'), false);
    let r = bad_shift.nonterminal("r", true);
    bad_shift.production(r, [a]);
    bad_shift.scope_on_shift(r, b, 0, 1);
    bad_shift.start(r);
    assert!(matches!(
        bad_shift.compile(),
        Err(CompileError::InvalidGrammar(_))
    ));
}

#[test]
fn parser_long_nullable_rhs_and_many_nullable_edges() {
    let mut builder = GrammarBuilder::new();
    let count = 32usize;
    let end = builder.terminal("end", Regex::byte(b'!'), false);
    let mut nulls = Vec::with_capacity(count);
    let mut null_eps_prods = Vec::with_capacity(count);
    for i in 0..count {
        let nt = builder.nonterminal(format!("opt{i:02}"), false);
        null_eps_prods.push(builder.production_id(nt, []));
        nulls.push(nt);
    }
    let hub = builder.nonterminal("hub", false);
    for (i, &nt) in nulls.iter().enumerate() {
        let lead = builder.nonterminal(format!("lead{i:02}"), false);
        let lit = format!("l{i:02}");
        let ltok = builder.terminal(lit.clone(), Regex::literal(lit), false);
        let klit = format!("k{i:02}");
        let ktok = builder.terminal(klit.clone(), Regex::literal(klit), false);
        builder.production(lead, [ltok]);
        builder.production(nt, [ktok]);
        // Both rules start with `lead` and have a nullable tail, exercising duplicate
        // `nullable_nt_edges[hub]` suppression with an explicitly authorized conflict.
        let p_short = builder.production_id(hub, [lead]);
        builder.production(hub, [lead, nt]);
        builder.allow_conflict(p_short, null_eps_prods[i], end);
    }
    let root = builder.nonterminal("root", true);
    // Distinct prefix guards make the grammar deterministic while keeping a long nullable tail.
    let mut guard_toks = Vec::with_capacity(count);
    for i in 0..count {
        let label = format!("g{i:02}");
        guard_toks.push(builder.terminal(label.clone(), Regex::literal(label), false));
    }
    for (i, &g) in guard_toks.iter().enumerate() {
        let mut rhs = vec![g];
        rhs.extend(nulls[i..].iter().copied());
        rhs.push(end);
        builder.production(root, rhs);
    }
    let h = builder.terminal("h", Regex::byte(b'h'), false);
    builder.production(root, [h, hub, end]);
    builder.start(root);
    let compiled = builder.compile().expect("nullable grammar compiles");
    let ir1 = compiled.to_bytes();
    let ir2 = compiled.to_compressed_bytes();
    assert_eq!(OwnedGrammar::from_bytes(&ir1).unwrap().to_bytes(), ir1);
    assert_eq!(OwnedGrammar::from_bytes(&ir2).unwrap().to_bytes(), ir1);
}

#[test]
fn parser_scope_events_group_per_state_and_detect_conflicts() {
    // Matching scope events on shared shift succeed.
    let mut ok = GrammarBuilder::new();
    let open = ok.terminal("open", Regex::byte(b'{'), false);
    let a = ok.terminal("a", Regex::byte(b'a'), false);
    let b = ok.terminal("b", Regex::byte(b'b'), false);
    let p1 = ok.nonterminal("p1", true);
    let p2 = ok.nonterminal("p2", true);
    let root = ok.nonterminal("root", true);
    ok.production(p1, [open, a]);
    ok.production(p2, [open, b]);
    ok.production(root, [p1]);
    ok.production(root, [p2]);
    ok.scope_on_shift(p1, open, 0, 1);
    ok.scope_on_shift(p2, open, 0, 1);
    ok.start(root);
    let compiled = ok.compile().expect("matching scope events compile");
    let open_id = compiled.symbol_id(open).unwrap() as usize;
    let terms = compiled.as_abi().terminal_count as usize;
    assert_eq!(compiled.scope_actions().unwrap()[open_id], 1u32 << 16);
    assert!(terms > open_id);

    // Conflicting scope events on shared shift are rejected with the terminal name.
    let mut bad = GrammarBuilder::new();
    let open = bad.terminal("open", Regex::byte(b'{'), false);
    let a = bad.terminal("a", Regex::byte(b'a'), false);
    let b = bad.terminal("b", Regex::byte(b'b'), false);
    let p1 = bad.nonterminal("p1", true);
    let p2 = bad.nonterminal("p2", true);
    let root = bad.nonterminal("root", true);
    bad.production(p1, [open, a]);
    bad.production(p2, [open, b]);
    bad.production(root, [p1]);
    bad.production(root, [p2]);
    bad.scope_on_shift(p1, open, 0, 1);
    bad.scope_on_shift(p2, open, 0, 2);
    bad.start(root);
    let err = bad.compile().err().unwrap().to_string();
    assert!(err.contains("conflicting scope events"), "{err}");
    assert!(err.contains("open"), "{err}");
}

#[test]
fn parser_ambiguity_index_and_name_terminals_preserve_semantics() {
    // Reduce-reduce conflict authorized in reversed pair order still compiles cleanly.
    let mut builder = GrammarBuilder::new();
    let id = builder.terminal("id", Regex::byte(b'x'), true);
    let kw = builder.terminal("kw", Regex::choice([]), true);
    let semi = builder.terminal("semi", Regex::byte(b';'), false);
    let a = builder.nonterminal("a", true);
    let b = builder.nonterminal("b", true);
    let root = builder.nonterminal("root", true);
    let pa = builder.production_id(a, [id]);
    let pb = builder.production_id(b, [id]);
    builder.production(root, [a, semi]);
    builder.production(root, [b, semi]);
    builder.production(root, [kw, semi]);
    builder.classify_names(id);
    builder.bind_name(root, 0, kw);
    builder.allow_conflict(pb, pa, semi);
    builder.start(root);
    let compiled = builder.compile().expect("reversed ambiguity pair compiles");
    // Original conflict on `semi` plus propagated conflict entries on `id` and `kw`.
    assert_eq!(compiled.conflict_count(), 3);
    let ir1 = compiled.to_bytes();
    let ir2 = compiled.to_compressed_bytes();
    assert_eq!(OwnedGrammar::from_bytes(&ir1).unwrap().to_bytes(), ir1);
    assert_eq!(OwnedGrammar::from_bytes(&ir2).unwrap().to_bytes(), ir1);

    // Pure reduction state propagates reduction into name_terminals.
    let id_sym = compiled.symbol_id(id).unwrap() as usize;
    let kw_sym = compiled.symbol_id(kw).unwrap() as usize;
    let semi_sym = compiled.symbol_id(semi).unwrap() as usize;
    let terms = compiled.as_abi().terminal_count as usize;
    let found_propagated = compiled.parse_actions().chunks_exact(terms).any(|row| {
        row[semi_sym] < 0 && row[id_sym] == row[semi_sym] && row[kw_sym] == row[semi_sym]
    });
    assert!(found_propagated);
}

#[test]
fn codec_large_conflict_cell_validates_linearly_and_rejects_duplicates() {
    let choice_len = 256usize;
    let mut builder = GrammarBuilder::new();
    let a = builder.terminal("a", Regex::byte(b'a'), false);
    let b = builder.terminal("b", Regex::byte(b'b'), false);
    let lhs_a = builder.nonterminal("lhs_a", true);
    let lhs_b = builder.nonterminal("lhs_b", true);
    let root = builder.nonterminal("root", true);
    let pa = builder.production_id(lhs_a, [a]);
    let pb = builder.production_id(lhs_b, [a]);
    builder.production(root, [lhs_a, b]);
    builder.production(root, [lhs_b, b]);
    // Pad extra productions so 256 distinct valid reduce actions exist.
    for i in 0..choice_len {
        let label = format!("p{i:03}");
        let tok = builder.terminal(label.clone(), Regex::literal(label), false);
        builder.production(root, [tok]);
    }
    builder.allow_conflict(pa, pb, b);
    builder.start(root);
    let mut grammar = builder.compile().unwrap();
    assert_eq!(grammar.conflict_count(), 1);
    let slot = {
        let cell = grammar._conflicts[0];
        cell.state as usize * grammar.as_abi().terminal_count as usize + cell.terminal as usize
    };
    let first = grammar._parse_actions[slot];
    let mut big_choices = Vec::with_capacity(choice_len);
    big_choices.push(first);
    let mut cand = -1i32;
    while big_choices.len() < choice_len {
        if cand != first {
            big_choices.push(cand);
        }
        cand -= 1;
    }
    grammar._conflicts[0].first_choice = 0;
    grammar._conflicts[0].choice_count = big_choices.len() as u32;
    grammar._choices = big_choices.into_boxed_slice();
    grammar.ambiguity_abi.as_mut().unwrap().choice_count = grammar._choices.len() as u32;

    let ir1 = grammar.to_bytes();
    let ir2 = grammar.to_compressed_bytes();
    assert_eq!(OwnedGrammar::from_bytes(&ir1).unwrap().to_bytes(), ir1);
    assert_eq!(OwnedGrammar::from_bytes(&ir2).unwrap().to_bytes(), ir1);

    // Duplicate at the very end must be rejected by both IR1 and IR2 decoders.
    let last_idx = grammar._choices.len() - 1;
    grammar._choices[last_idx] = first;
    let bad_ir1 = grammar.to_bytes();
    let bad_ir2 = grammar.to_compressed_bytes();
    assert!(matches!(
        OwnedGrammar::from_bytes(&bad_ir1),
        Err(CompileError::InvalidGrammar(_))
    ));
    assert!(matches!(
        OwnedGrammar::from_bytes(&bad_ir2),
        Err(CompileError::InvalidGrammar(_))
    ));
}

#[test]
fn validate_prefix_alternatives_caches_mode_actions() {
    let mut builder = GrammarBuilder::new();
    let replacement = builder.terminal("gt", Regex::byte(b'>'), true);
    let root = builder.nonterminal("root", true);
    builder.production(root, [replacement]);
    let mut raws = Vec::new();
    for i in 0..8usize {
        let lit = format!(">{}", (b'a' + i as u8) as char);
        let raw = builder.terminal(format!("raw{i}"), Regex::literal(lit), true);
        builder.production(root, [raw]);
        builder.prefix_alternative(raw, replacement, 1);
        raws.push(raw);
    }
    let m1 = builder.lexer_mode("m1");
    let m2 = builder.lexer_mode("m2");
    builder.copy_lexer_mode(LexerMode::DEFAULT, m1);
    builder.copy_lexer_mode(LexerMode::DEFAULT, m2);
    builder.start(root);
    let mut grammar = builder.compile().expect("shared replacement compiles");
    let rep_id = grammar.symbol_id(replacement).unwrap() as usize;
    let terms = grammar.as_abi().terminal_count as usize;
    // Setting a mode action on the shared replacement in mode m2 must reject.
    grammar._mode_actions.as_mut().unwrap()[2 * terms + rep_id] = ModeAction {
        operation: ironoak_abi::MODE_POP,
        target: 0,
    };
    let bad_bytes = grammar.to_bytes();
    assert!(matches!(
        OwnedGrammar::from_bytes(&bad_bytes),
        Err(CompileError::InvalidGrammar(_))
    ));
    let _ = raws;
}

#[test]
fn codec_rejects_huge_counts_and_truncated_ir1_ir2_headers() {
    let huge = u32::MAX / 2;
    for magic in [b"IRONOAK1", b"ASASTG01"] {
        // Huge core header fields in IR1
        let mut ir1 = Vec::new();
        ir1.extend_from_slice(magic);
        for field in [
            ironoak_abi::ABI_VERSION,
            huge, // symbol_count
            2,    // terminal_count
            huge - 2,
            huge, // state_count
            huge, // production_count
            huge, // lexer_state_count
            2,    // start_symbol
            0,    // mode_count
            huge, // symbol_ids_len
        ] {
            ir1.extend_from_slice(&field.to_le_bytes());
        }
        assert!(matches!(
            OwnedGrammar::from_bytes(&ir1),
            Err(CompileError::InvalidGrammar(_))
        ));

        // Truncated IR1 header
        assert!(matches!(
            OwnedGrammar::from_bytes(&ir1[..20]),
            Err(CompileError::InvalidGrammar(_))
        ));
    }

    // Build a valid minimal ABI1 IR1 and wrap it in IR2 with truncated payloads.
    let mut b = GrammarBuilder::new();
    let a = b.terminal("a", Regex::byte(b'a'), true);
    let r = b.nonterminal("r", true);
    b.production(r, [a]);
    b.start(r);
    let g = b.compile().unwrap();
    let ir2 = g.to_compressed_bytes();
    for cut in [12usize, 16, 20, ir2.len() / 2, ir2.len() - 1] {
        assert!(
            matches!(
                OwnedGrammar::from_bytes(&ir2[..cut]),
                Err(CompileError::InvalidGrammar(_))
            ),
            "truncated IR2 at {cut} bytes must fail"
        );
    }

    // Corrupt IR1 section counts inside valid-sized header to trigger overflow/truncation guards.
    let mut ir1 = g.to_bytes();
    // Corrupt production_count (offset 8 + 5*4 = 28)
    ir1[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        OwnedGrammar::from_bytes(&ir1),
        Err(CompileError::InvalidGrammar(_))
    ));
}

#[test]
fn codec_rejects_ir2_rle_bombs_and_guards_stream_bounds_and_eof() {
    // raw_len > MAX_IR2_RAW_BYTES (both u32::MAX and 256 MiB)
    for raw_len in [u32::MAX, 256 * 1024 * 1024] {
        let mut bomb = Vec::new();
        bomb.extend_from_slice(b"IRONOAK2");
        bomb.extend_from_slice(&raw_len.to_le_bytes());
        bomb.extend_from_slice(&[0u8; 16]);
        assert!(matches!(
            OwnedGrammar::from_bytes(&bomb),
            Err(CompileError::InvalidGrammar(_))
        ));
    }

    // Under 128 MiB raw cap, but extreme RLE expansion ratio (28 bytes -> 64 MiB).
    let mut ratio_bomb = Vec::new();
    ratio_bomb.extend_from_slice(b"IRONOAK2");
    ratio_bomb.extend_from_slice(&(64u32 * 1024 * 1024).to_le_bytes());
    ratio_bomb.extend_from_slice(&(0x8000_0000u32 | (16u32 * 1024 * 1024)).to_le_bytes());
    ratio_bomb.extend_from_slice(&0u32.to_le_bytes());
    ratio_bomb.extend_from_slice(&[0u8; 8]);
    assert!(matches!(
        OwnedGrammar::from_bytes(&ratio_bomb),
        Err(CompileError::InvalidGrammar(_))
    ));

    // Direct Ir2Stream tests: read_i32_vec / read_sparse_* pre-alloc bounds and tail_len == 0 EOF.
    crate::codec::test_ir2_stream_bounds_and_eof().unwrap();
}

#[test]
fn fast_tables_rejects_rle_bomb_comb_blob() {
    for total_words in [u32::MAX, 32 * 1024 * 1024, 16 * 1024 * 1024] {
        let mut blob = Vec::new();
        blob.extend_from_slice(b"IRONFT01");
        blob.extend_from_slice(&total_words.to_le_bytes());
        blob.extend_from_slice(&(0x8000_0000u32 | total_words.min(0x7fff_ffff)).to_le_bytes());
        blob.extend_from_slice(&0u32.to_le_bytes());
        assert!(crate::fast_tables::test_decode_comb_blob_is_none(&blob));
    }
}

#[test]
fn regex_and_lexer_reject_pathological_repeat_depth_and_subset_explosion() {
    let huge_limits = Limits {
        max_nfa_states: usize::MAX,
        max_dfa_states: usize::MAX,
        max_lr_states: usize::MAX,
        max_lr_items: usize::MAX,
        max_table_entries: usize::MAX,
        max_regex_depth: usize::MAX,
        ..Limits::default()
    };

    // Bounded repetition bomb `a{1000000}` and `a{0,1000000}` must fail even with huge limits.
    for pat in [
        Regex::byte(b'a').repeat(1_000_000, Some(1_000_000)),
        Regex::byte(b'a').repeat(0, Some(1_000_000)),
        Regex::byte(b'a').repeat(1_000_000, None),
    ] {
        let mut b = GrammarBuilder::new();
        b.limits(huge_limits);
        let tok = b.terminal("tok", pat, true);
        let root = b.nonterminal("root", true);
        b.production(root, [tok]);
        b.start(root);
        assert!(matches!(
            b.compile(),
            Err(CompileError::LimitExceeded {
                resource: "regex repetition",
                ..
            })
        ));
    }

    // Excessive regex AST nesting depth must fail even with huge limits.
    let mut deep = Regex::byte(b'a');
    for _ in 0..1_100 {
        deep = Regex::sequence([deep]);
    }
    let mut b = GrammarBuilder::new();
    b.limits(huge_limits);
    let tok = b.terminal("deep", deep, true);
    let root = b.nonterminal("root", true);
    b.production(root, [tok]);
    b.start(root);
    assert!(matches!(
        b.compile(),
        Err(CompileError::LimitExceeded {
            resource: "pattern depth",
            ..
        })
    ));

    // Exponential subset explosion `(a|b)*a(a|b){20}` must fail cleanly under default limits.
    let ab = Regex::choice([Regex::byte(b'a'), Regex::byte(b'b')]);
    let exp = Regex::sequence([
        ab.clone().zero_or_more(),
        Regex::byte(b'a'),
        ab.repeat(20, Some(20)),
    ]);
    let mut b = GrammarBuilder::new();
    let tok = b.terminal("exp", exp.clone(), true);
    let root = b.nonterminal("root", true);
    b.production(root, [tok]);
    b.start(root);
    assert!(matches!(
        b.compile(),
        Err(CompileError::LimitExceeded {
            resource: "DFA states" | "NFA states",
            ..
        })
    ));

    // Even with MAX limits, hard MAX_DFA_STATES ceiling stops `(a|b)*a(a|b){18}` (2^19 states).
    let exp_huge = Regex::sequence([
        Regex::choice([Regex::byte(b'a'), Regex::byte(b'b')]).zero_or_more(),
        Regex::byte(b'a'),
        Regex::choice([Regex::byte(b'a'), Regex::byte(b'b')]).repeat(18, Some(18)),
    ]);
    let mut b = GrammarBuilder::new();
    b.limits(huge_limits);
    let tok = b.terminal("exp", exp_huge, true);
    let root = b.nonterminal("root", true);
    b.production(root, [tok]);
    b.start(root);
    assert!(matches!(
        b.compile(),
        Err(CompileError::LimitExceeded {
            resource: "DFA states",
            ..
        })
    ));
}
