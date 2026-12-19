use ironoak::{Language, Limits, Parser, Point, Query};
use ironoak_abi as abi;
use ironoak_grammar::{GrammarBuilder, Regex};

#[test]
fn deep_ast_5000_levels_sexp_query_and_descendant_do_not_overflow() {
    let depth = 5_000;
    let source = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let mut parser = Parser::with_limits(
        Language::json(),
        Limits {
            nodes: 65_536,
            stack: 16_384,
            tokens: 16_384,
        },
    );
    let tree = parser.parse(&source).expect("parse 5,000-deep JSON array");
    assert!(!tree.root().has_error());

    let sexp = tree.sexp();
    assert!(sexp.starts_with("(document (value (array "));
    assert!(sexp.ends_with(")))"));
    let array_count = sexp.matches("(array ").count();
    assert_eq!(array_count, depth);

    let query = Query::new(Language::json(), "(array)").unwrap();
    assert_eq!(tree.query(&query).len(), depth);

    let inner = tree.root().descendant_for_byte_range(depth - 1, depth + 1);
    assert_eq!(inner.kind(), "array");
    assert_eq!(inner.byte_range(), (depth - 1)..(depth + 1));
    assert_eq!(inner.text(), b"[]");
}

#[test]
fn point_for_byte_handles_large_multiline_input_accurately() {
    let lines = 20_000usize;
    let mut source = String::with_capacity(lines * 6 + 2);
    source.push('[');
    for i in 0..lines {
        if i > 0 {
            source.push(',');
        }
        source.push('\n');
        source.push_str("123");
    }
    source.push_str("\n]");

    let tree = Parser::new(Language::json())
        .parse(&source)
        .expect("parse large multiline array");
    assert!(!tree.root().has_error());
    assert_eq!(tree.line_count(), lines + 2);

    // Query many offsets across start, middle, and end.
    for row in [0usize, 1, 5_000, 10_000, 19_999, lines] {
        let byte = tree
            .byte_for_point(Point { row, column: 0 })
            .expect("valid line start");
        assert_eq!(tree.point_for_byte(byte), Point { row, column: 0 });
        if row >= 1 && row <= lines {
            assert_eq!(tree.point_for_byte(byte + 2), Point { row, column: 2 });
        }
    }
}

#[test]
fn query_large_wildcard_sequence_runs_linearly_without_oom_or_backtracking() {
    // Build a grammar with an unnamed left-recursive list wrapper so `root` has
    // 5,000 flat effective children.
    let mut b = GrammarBuilder::new();
    let num = b.terminal("num", Regex::literal("1"), true);
    let comma = b.terminal(",", Regex::literal(","), false);
    let hit = b.terminal("hit", Regex::literal("ok"), true);
    let root = b.nonterminal("root", true);
    let items = b.nonterminal("items", false);
    let elem = b.nonterminal("elem", false);
    b.production(elem, [num]);
    b.production(elem, [hit]);
    b.production(items, [elem]);
    b.production(items, [items, comma, elem]);
    b.production(root, [items]);
    b.start(root);
    let owned = b.compile().unwrap();
    let lang = Language::from_grammar(&owned).unwrap();

    let count = 5_000usize;
    let mut source = String::with_capacity(count * 2);
    for i in 0..count {
        if i > 0 {
            source.push(',');
        }
        source.push('1');
    }

    let tree = Parser::new(lang).parse(&source).unwrap();
    assert!(!tree.root().has_error());

    // 400 wildcards followed by a non-matching (hit) would allocate ~2 MB per node
    // and execute O(A^2 * P) iterations under the old backtracking memoized matcher.
    let mut pat = String::from("(root");
    for _ in 0..400 {
        pat.push_str(" _");
    }
    pat.push_str(" (hit) @hit)");

    let query = Query::new(lang, &pat).unwrap();
    assert!(tree.query(&query).is_empty());

    // Same pattern with a matching trailing `ok` succeeds and captures the hit.
    let mut matching_source = source;
    matching_source.push_str(",ok");
    let matching_tree = Parser::new(lang).parse(&matching_source).unwrap();
    assert!(!matching_tree.root().has_error());
    let matches = matching_tree.query(&query);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].captures.len(), 1);
    assert_eq!(matches[0].captures[0].name, "hit");
    assert_eq!(matches[0].captures[0].node.text(), b"ok");
}

#[test]
fn query_greedy_matcher_preserves_captures_and_flattens_unnamed_wrappers() {
    // Verify failed nested branches do not leak captures.
    let mut gb = GrammarBuilder::new();
    let lbrace = gb.terminal("{", Regex::literal("{"), false);
    let rbrace = gb.terminal("}", Regex::literal("}"), false);
    let a = gb.terminal("a", Regex::literal("a"), true);
    let btok = gb.terminal("b", Regex::literal("b"), true);
    let c = gb.terminal("c", Regex::literal("c"), true);
    let d = gb.terminal("d", Regex::literal("d"), true);
    let pair = gb.nonterminal("pair", true);
    let list = gb.nonterminal("list", false);
    let root = gb.nonterminal("root", true);
    let item = gb.nonterminal("item", false);
    gb.production(pair, [lbrace, a, btok, rbrace]);
    gb.production(pair, [lbrace, a, c, rbrace]);
    gb.production(item, [pair]);
    gb.production(item, [d]);
    gb.production(list, [item]);
    gb.production(list, [list, item]);
    gb.production(root, [list]);
    gb.start(root);
    let owned_nested = gb.compile().unwrap();
    let lang_nested = Language::from_grammar(&owned_nested).unwrap();

    let tree = Parser::new(lang_nested).parse("{ab}{ac}d").unwrap();
    assert!(!tree.root().has_error());
    let nested_q = Query::new(lang_nested, "(root (pair (a) @k (c) @v) (d) @n)").unwrap();
    let matches = tree.query(&nested_q);
    assert_eq!(matches.len(), 1);
    let caps: Vec<(&str, &[u8])> = matches[0]
        .captures
        .iter()
        .map(|cap| (cap.name, cap.node.text()))
        .collect();
    assert_eq!(
        caps,
        vec![
            ("k", b"a".as_slice()),
            ("v", b"c".as_slice()),
            ("n", b"d".as_slice()),
        ]
    );
    // The captured `a` must come from `{ac}` (bytes 5..6), not the failed `{ab}` (bytes 1..2).
    assert_eq!(matches[0].captures[0].node.byte_range(), 5..6);

    // Verify lazy effective-child iteration still flattens unnamed nonterminal wrappers.
    let mut b = GrammarBuilder::new();
    let item = b.terminal("item", Regex::literal("x"), true);
    let end = b.terminal("end", Regex::literal("z"), true);
    let root = b.nonterminal("root", true);
    let wrap = b.nonterminal("wrap", false);
    b.production(wrap, [item]);
    b.production(wrap, [wrap, item]);
    b.production(root, [wrap, end]);
    b.start(root);
    let owned = b.compile().unwrap();
    let lang = Language::from_grammar(&owned).unwrap();
    let wtree = Parser::new(lang).parse("xxxz").unwrap();
    assert!(!wtree.root().has_error());

    let wq = Query::new(lang, "(root (item) @a (item) @b (end) @e)").unwrap();
    let wmatches = wtree.query(&wq);
    assert_eq!(wmatches.len(), 1);
    let wcaps: Vec<&str> = wmatches[0].captures.iter().map(|c| c.name).collect();
    assert_eq!(wcaps, vec!["a", "b", "e"]);
}

#[test]
fn query_dispatch_preserves_preorder_and_pattern_index_order() {
    let tree = Parser::new(Language::json())
        .parse(r#"[1, true, "hi", false, null]"#)
        .unwrap();
    // >4 patterns activates the symbol/any_named dispatch index.
    let q = Query::new(
        Language::json(),
        "(number) @num _ @any (string) @str (true) @t (false) @f (null) @nil",
    )
    .unwrap();
    let matches = tree.query(&q);
    // Verify strictly non-decreasing (preorder_position, pattern_index) order.
    let mut seen_order = Vec::new();
    let mut preorder_pos = std::collections::HashMap::new();
    let mut cursor = tree.walk();
    let mut idx = 0usize;
    loop {
        preorder_pos.insert(cursor.node().id(), idx);
        idx += 1;
        if !cursor.step_preorder() {
            break;
        }
    }
    for m in &matches {
        seen_order.push((preorder_pos[&m.root.id()], m.pattern_index));
    }
    let mut sorted = seen_order.clone();
    sorted.sort();
    assert_eq!(seen_order, sorted);
    // Every pattern must have matched exactly once.
    let mut pat_counts = [0usize; 6];
    for m in &matches {
        pat_counts[m.pattern_index] += 1;
    }
    assert_eq!(pat_counts[0], 1); // number
    assert_eq!(pat_counts[2], 1); // string
    assert_eq!(pat_counts[3], 1); // true
    assert_eq!(pat_counts[4], 1); // false
    assert_eq!(pat_counts[5], 1); // null
    assert!(pat_counts[1] >= 5); // _ matches all named nodes
}

#[test]
fn descendant_for_byte_range_wide_array_early_middle_late() {
    let count = 5_000usize;
    let mut source = String::with_capacity(count * 4 + 2);
    source.push('[');
    let mut spans = Vec::with_capacity(count);
    for i in 0..count {
        if i > 0 {
            source.push(',');
        }
        let start = source.len();
        source.push_str(&i.to_string());
        let end = source.len();
        spans.push((start, end));
    }
    source.push(']');

    let tree = Parser::new(Language::json()).parse(&source).unwrap();
    assert!(!tree.root().has_error());

    for &idx in &[0usize, 1, count / 2, count - 2, count - 1] {
        let (start, end) = spans[idx];
        let node = tree.root().descendant_for_byte_range(start, end);
        assert_eq!(node.kind(), "number");
        assert_eq!(node.byte_range(), start..end);
        assert_eq!(node.text(), idx.to_string().as_bytes());
    }

    // Reversed range and out-of-subtree safety.
    let (s, e) = spans[0];
    let rev = tree.root().descendant_for_byte_range(e, s);
    assert!(rev.byte_range().start <= e && rev.byte_range().end >= e);
}

#[test]
fn validate_ambiguity_large_conflict_cell_linear_and_detects_duplicates() {
    let n_choices = 1_500u32;
    let state_count = n_choices + 1;
    let terminal_count = 3u32; // EOF=0, ERROR=1, tok=2
    let nonterminal_count = 1u32;
    let symbol_count = terminal_count + nonterminal_count;

    let lex_transitions = vec![abi::NONE; 256];
    let lex_accepts = [abi::NONE; 1];
    let mut parse_actions = vec![0i32; (state_count * terminal_count) as usize];
    parse_actions[2] = 1; // state 0, terminal 2 -> shift state 1
    let parse_gotos = vec![abi::NONE; (state_count * nonterminal_count) as usize];
    let productions = [abi::Production {
        lhs: terminal_count,
        rhs_len: 1,
    }];
    let symbol_flags = vec![0u32; symbol_count as usize];
    let names_data = ["eof", "err", "a", "S"];
    let symbol_names: Vec<abi::SymbolName> = names_data
        .iter()
        .map(|s| abi::SymbolName {
            data: s.as_ptr(),
            len: s.len(),
        })
        .collect();
    let mode_starts = [0u32];
    let mode_actions = vec![abi::ModeAction::default(); terminal_count as usize];
    let reduction_actions = [abi::ReductionAction::default()];
    let scope_actions = vec![0u32; (state_count * terminal_count) as usize];
    let mut conflict_lookup = vec![0u32; (state_count * terminal_count) as usize];
    conflict_lookup[2] = 1;
    let conflicts = [abi::ConflictCell {
        state: 0,
        terminal: 2,
        first_choice: 0,
        choice_count: n_choices,
    }];
    let mut choices: Vec<i32> = (1..=n_choices as i32).collect();

    let make_grammar = |choices: &[i32]| abi::AmbiguityGrammar {
        context: abi::ContextGrammar {
            modes: abi::ModeGrammar {
                common: abi::Grammar {
                    abi_version: abi::AMBIGUITY_ABI_VERSION,
                    symbol_count,
                    terminal_count,
                    nonterminal_count,
                    state_count,
                    production_count: 1,
                    lexer_state_count: 1,
                    start_symbol: terminal_count,
                    lex_transitions: lex_transitions.as_ptr(),
                    lex_accepts: lex_accepts.as_ptr(),
                    parse_actions: parse_actions.as_ptr(),
                    parse_gotos: parse_gotos.as_ptr(),
                    productions: productions.as_ptr(),
                    symbol_flags: symbol_flags.as_ptr(),
                    symbol_names: symbol_names.as_ptr(),
                },
                mode_count: 1,
                reserved: 0,
                mode_start_states: mode_starts.as_ptr(),
                mode_actions: mode_actions.as_ptr(),
            },
            classifier_count: 0,
            reserved: 0,
            classifiers: std::ptr::null(),
            reduction_actions: reduction_actions.as_ptr(),
            scope_actions: scope_actions.as_ptr(),
        },
        conflict_count: 1,
        choice_count: choices.len() as u32,
        conflict_lookup: conflict_lookup.as_ptr(),
        conflicts: conflicts.as_ptr(),
        choices: choices.as_ptr(),
    };

    // Valid large conflict cell passes quickly.
    let valid = make_grammar(&choices);
    assert!(unsafe { Language::from_ambiguity_raw(&valid) }.is_ok());

    // Duplicate at the very end is rejected.
    choices[(n_choices - 1) as usize] = 2;
    let dup = make_grammar(&choices);
    assert!(unsafe { Language::from_ambiguity_raw(&dup) }.is_err());
}

#[test]
fn from_prefix_raw_disallowed_lookup_rejects_effects_and_accepts_clean_entries() {
    let terminal_count = 64u32;
    let nonterminal_count = 1u32;
    let symbol_count = terminal_count + nonterminal_count;
    let lex_transitions = vec![abi::NONE; 256];
    let lex_accepts = [abi::NONE; 1];
    let parse_actions = vec![0i32; terminal_count as usize];
    let parse_gotos = vec![abi::NONE; nonterminal_count as usize];
    let productions = [abi::Production {
        lhs: terminal_count,
        rhs_len: 1,
    }];
    let symbol_flags = vec![abi::SYMBOL_NAMED; symbol_count as usize];
    let names_data: Vec<String> = (0..symbol_count).map(|i| format!("s{i}")).collect();
    let symbol_names: Vec<abi::SymbolName> = names_data
        .iter()
        .map(|s| abi::SymbolName {
            data: s.as_ptr(),
            len: s.len(),
        })
        .collect();
    let mode_starts = [0u32];
    let mut mode_actions = vec![abi::ModeAction::default(); terminal_count as usize];
    let reduction_actions = [abi::ReductionAction::default()];
    let scope_actions = vec![0u32; terminal_count as usize];
    let conflict_lookup = vec![0u32; terminal_count as usize];
    let mut prefix_alternatives = vec![abi::PrefixAlternative::default(); terminal_count as usize];
    // Pair terminals (2 -> 3), (4 -> 5), ..., (60 -> 61)
    for t in (2..62u32).step_by(2) {
        prefix_alternatives[t as usize] = abi::PrefixAlternative {
            symbol: t + 1,
            prefix_bytes: 1,
        };
    }

    let make_prefix = |classifiers: &[u32], mode_actions: &[abi::ModeAction]| abi::PrefixGrammar {
        ambiguity: abi::AmbiguityGrammar {
            context: abi::ContextGrammar {
                modes: abi::ModeGrammar {
                    common: abi::Grammar {
                        abi_version: abi::PREFIX_ABI_VERSION,
                        symbol_count,
                        terminal_count,
                        nonterminal_count,
                        state_count: 1,
                        production_count: 1,
                        lexer_state_count: 1,
                        start_symbol: terminal_count,
                        lex_transitions: lex_transitions.as_ptr(),
                        lex_accepts: lex_accepts.as_ptr(),
                        parse_actions: parse_actions.as_ptr(),
                        parse_gotos: parse_gotos.as_ptr(),
                        productions: productions.as_ptr(),
                        symbol_flags: symbol_flags.as_ptr(),
                        symbol_names: symbol_names.as_ptr(),
                    },
                    mode_count: 1,
                    reserved: 0,
                    mode_start_states: mode_starts.as_ptr(),
                    mode_actions: mode_actions.as_ptr(),
                },
                classifier_count: classifiers.len() as u32,
                reserved: 0,
                classifiers: if classifiers.is_empty() {
                    std::ptr::null()
                } else {
                    classifiers.as_ptr()
                },
                reduction_actions: reduction_actions.as_ptr(),
                scope_actions: scope_actions.as_ptr(),
            },
            conflict_count: 0,
            choice_count: 0,
            conflict_lookup: conflict_lookup.as_ptr(),
            conflicts: std::ptr::null(),
            choices: std::ptr::null(),
        },
        prefix_alternatives: prefix_alternatives.as_ptr(),
    };

    // Clean entries pass.
    let valid = make_prefix(&[], &mode_actions);
    assert!(unsafe { Language::from_prefix_raw(&valid) }.is_ok());

    // Classifier collision on terminal 61 (alternative target) is rejected.
    let bad_classifier = make_prefix(&[61], &mode_actions);
    assert!(unsafe { Language::from_prefix_raw(&bad_classifier) }.is_err());

    // ModeAction collision on terminal 60 (raw terminal) is rejected.
    mode_actions[60] = abi::ModeAction {
        operation: abi::MODE_POP,
        target: 0,
    };
    let bad_mode = make_prefix(&[], &mode_actions);
    assert!(unsafe { Language::from_prefix_raw(&bad_mode) }.is_err());
}
