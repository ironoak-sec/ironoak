use ironoak::{Language, Parser};
use ironoak_grammar::{GrammarBuilder, Regex};

#[path = "../common/mod.rs"]
mod common;

fn generic_call_grammar() -> ironoak_grammar::OwnedGrammar {
    generic_call_grammar_with_annotation(true).unwrap()
}

fn generic_call_grammar_with_annotation(
    annotate: bool,
) -> Result<ironoak_grammar::OwnedGrammar, ironoak_grammar::CompileError> {
    let mut builder = GrammarBuilder::new();
    let identifier = builder.terminal("identifier", Regex::range(b'a', b'z').one_or_more(), true);
    builder.skip("space", Regex::byte(b' ').one_or_more());
    let less = builder.terminal("less", Regex::literal("<"), true);
    let greater = builder.terminal("greater", Regex::literal(">"), true);
    let open = builder.terminal("open_paren", Regex::literal("("), true);
    let close = builder.terminal("close_paren", Regex::literal(")"), true);
    let program = builder.nonterminal("program", true);
    let expression = builder.nonterminal("expression", true);
    let call = builder.nonterminal("call", true);
    let type_argument = builder.nonterminal("type_argument", true);
    builder.production(program, [expression]);
    let simple = builder.production_id(expression, [identifier]);
    builder.production_id(expression, [call]);
    builder.production_id(expression, [expression, less, identifier]);
    let generic_call = builder.production_id(
        call,
        [
            identifier,
            less,
            type_argument,
            greater,
            open,
            identifier,
            close,
        ],
    );
    builder.production(type_argument, [identifier]);
    if annotate {
        builder.allow_conflict(simple, generic_call, less);
    }
    builder.start(program);
    builder.compile()
}

fn contextual_ambiguity_grammar() -> ironoak_grammar::OwnedGrammar {
    use ironoak_abi as abi;
    use ironoak_grammar::LexerMode;

    let mut builder = GrammarBuilder::new();
    let type_keyword = builder.terminal("type_keyword", Regex::literal("type"), true);
    let identifier = builder.terminal(
        "identifier",
        Regex::choice([Regex::range(b'a', b'z'), Regex::range(b'A', b'Z')]).one_or_more(),
        true,
    );
    let type_identifier = builder.terminal("type_identifier", Regex::choice([]), true);
    let less = builder.terminal("less", Regex::literal("<"), true);
    let greater = builder.terminal("greater", Regex::literal(">"), true);
    let open = builder.terminal("open_paren", Regex::literal("("), true);
    let close = builder.terminal("close_paren", Regex::literal(")"), true);
    let colon = builder.terminal("colon", Regex::literal(":"), true);
    let newline = builder.terminal("NEWLINE", Regex::byte(b'\n'), false);
    let indent = builder.terminal("INDENT", Regex::choice([]), false);
    let dedent = builder.terminal("DEDENT", Regex::choice([]), false);
    builder.set_symbol_flags(newline, abi::SYMBOL_NEWLINE);
    builder.set_symbol_flags(indent, abi::SYMBOL_INDENT);
    builder.set_symbol_flags(dedent, abi::SYMBOL_DEDENT);
    builder.skip("space", Regex::byte(b' ').one_or_more());

    let opener = builder.terminal("raw_opener", Regex::byte(b'~'), false);
    let delimiter = builder.terminal(
        "raw_delimiter",
        Regex::range(b'A', b'Z').one_or_more(),
        true,
    );
    let body_text = builder.terminal(
        "raw_text",
        Regex::Bytes(vec![(1, 9), (11, 255)]).one_or_more(),
        true,
    );
    let end = builder.terminal("raw_end", Regex::choice([]), true);
    let capture_mode = builder.lexer_mode("capture");
    let body_mode = builder.lexer_mode("body");
    builder.set_token_modes(delimiter, &[capture_mode]);
    builder.set_token_modes(body_text, &[body_mode]);
    builder.set_token_modes(end, &[]);
    builder.set_token_modes(newline, &[LexerMode::DEFAULT, body_mode]);
    builder.mode_action(
        LexerMode::DEFAULT,
        opener,
        abi::ModeAction {
            operation: abi::MODE_PUSH,
            target: capture_mode.id(),
        },
    );
    builder.capture_delimiter(
        capture_mode,
        delimiter,
        body_mode,
        end,
        abi::CAPTURE_STRIP_TABS,
    );
    builder.mode_action(
        LexerMode::DEFAULT,
        newline,
        abi::ModeAction {
            operation: abi::MODE_BEGIN,
            target: 0,
        },
    );
    builder.mode_action(
        body_mode,
        end,
        abi::ModeAction {
            operation: abi::MODE_POP,
            target: 0,
        },
    );

    let document = builder.nonterminal("document", true);
    let statements = builder.nonterminal("statements", false);
    let statement = builder.nonterminal("statement", true);
    let declared_type = builder.nonterminal("declared_type", true);
    let block = builder.nonterminal("block", true);
    let expression = builder.nonterminal("expression", true);
    let call = builder.nonterminal("call", true);
    let type_argument = builder.nonterminal("type_argument", true);
    let template = builder.nonterminal("template", true);
    let lines = builder.nonterminal("lines", false);
    builder.production(document, [statements]);
    builder.production(statements, []);
    builder.production(statements, [statements, statement]);
    builder.production(statement, [type_keyword, declared_type, newline]);
    builder.production(statement, [expression, newline]);
    builder.production(statement, [block]);
    builder.production(statement, [template, newline]);
    builder.production(declared_type, [identifier]);
    builder.production(declared_type, [type_identifier]);
    builder.production(
        block,
        [identifier, colon, newline, indent, statements, dedent],
    );
    let simple = builder.production_id(expression, [identifier]);
    builder.production_id(expression, [call]);
    builder.production_id(expression, [expression, less, identifier]);
    let generic_call = builder.production_id(
        call,
        [
            identifier,
            less,
            type_argument,
            greater,
            open,
            identifier,
            close,
        ],
    );
    builder.production(type_argument, [identifier]);
    builder.production(type_argument, [type_identifier]);
    builder.production(template, [opener, delimiter, newline, lines, end]);
    builder.production(lines, []);
    builder.production(lines, [lines, body_text, newline]);
    builder.production(lines, [lines, newline]);
    builder.classify_names(identifier);
    builder.bind_name(declared_type, 0, type_identifier);
    builder.scope_on_shift(block, indent, 0, 1);
    builder.scope_on_shift(block, dedent, 1, 0);
    builder.allow_conflict(simple, generic_call, less);
    builder.start(document);
    builder.compile().unwrap()
}

#[test]
fn deterministic_grammar_keeps_its_complete_tree() {
    let mut builder = GrammarBuilder::new();
    let token = builder.terminal("letter", Regex::literal("a"), true);
    let root = builder.nonterminal("document", true);
    builder.production(root, [token]);
    builder.start(root);
    let grammar = builder.compile().unwrap();
    let language = Language::from_grammar(&grammar).unwrap();
    let tree = Parser::new(language).parse("a").unwrap();
    assert!(!tree.root().has_error());
    common::assert_tree(&tree);
    assert_eq!(tree.source(), "a");
}

#[test]
fn explicit_shift_reduce_alternative_replays_for_generic_calls() {
    let grammar = generic_call_grammar();
    let descriptor = grammar.as_ambiguity_abi().unwrap();
    assert_eq!(descriptor.context.modes.common.abi_version, 4);
    let language = Language::from_grammar(&grammar).unwrap();
    let tree = Parser::new(language).parse("identity<string>(ok)").unwrap();
    assert_eq!(tree.statistics().errors, 0);
    assert_eq!(tree.root().byte_range(), 0..20);
    assert_eq!(tree.root().kind(), "program");
    assert_eq!(
        tree.root().child(0).unwrap().child(0).unwrap().kind(),
        "call"
    );
    common::assert_tree(&tree);
}

#[test]
fn unannotated_shift_reduce_conflicts_remain_compile_errors() {
    assert!(generic_call_grammar_with_annotation(false).is_err());
}

#[test]
fn php_only_host_entrypoint_roundtrips_its_body_grammar_image() {
    let direct = Language::php_only();
    let named = Language::by_name("php_only").unwrap();
    let source = "echo 1;\n";
    let expected = Parser::new(direct).parse(source).unwrap();
    assert!(!expected.root().has_error(), "{}", expected.sexp());
    let image = direct.to_bytes();
    let loaded = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
    let actual = Parser::new(loaded.language()).parse(source).unwrap();
    let named_tree = Parser::new(named).parse(source).unwrap();
    assert_eq!(expected.nodes(), actual.nodes());
    assert_eq!(expected.nodes(), named_tree.nodes());
    assert_eq!(expected.statistics(), actual.statistics());
    assert_eq!(expected.source(), actual.source());
    common::assert_tree(&actual);
}

#[test]
fn relational_expression_keeps_its_tree_and_malformed_recovery() {
    let grammar = generic_call_grammar();
    let language = Language::from_grammar(&grammar).unwrap();
    let mut parser = Parser::new(language);
    let relational = parser.parse("left<right").unwrap();
    assert_eq!(relational.statistics().errors, 0);
    assert_eq!(relational.root().child(0).unwrap().kind(), "expression");
    assert_eq!(relational.root().byte_range(), 0..10);
    common::assert_tree(&relational);

    let malformed = parser.parse("identity<string>(ok").unwrap();
    assert!(malformed.statistics().errors > 0);
    common::assert_tree(&malformed);
}

#[test]
fn ambiguity_image_roundtrip_and_reparse_match_fresh_parse() {
    let grammar = generic_call_grammar();
    let image = grammar.to_bytes();
    let restored = ironoak_grammar::OwnedGrammar::from_bytes(&image).unwrap();
    let mut malformed_image = image;
    let last = malformed_image.len() - 4;
    malformed_image[last..].fill(0);
    assert!(ironoak_grammar::OwnedGrammar::from_bytes(&malformed_image).is_err());
    let language = Language::from_grammar(&restored).unwrap();
    let mut parser = Parser::new(language);
    let first = parser.parse("identity<string>(ok)").unwrap();
    let reparsed = parser
        .reparse(
            "identity<string>(yes)",
            ironoak::Edit {
                start_byte: 17,
                old_end_byte: 19,
                new_end_byte: 20,
            },
        )
        .unwrap();
    let fresh = Parser::new(language)
        .parse("identity<string>(yes)")
        .unwrap();
    assert_eq!(reparsed.statistics().errors, fresh.statistics().errors);
    assert_eq!(reparsed.root().byte_range(), fresh.root().byte_range());
    assert_eq!(reparsed.root().kind(), fresh.root().kind());
    common::assert_tree(&first);
    common::assert_tree(&reparsed);
    common::assert_tree(&fresh);
}

#[test]
fn exhausted_ambiguity_bounds_are_runtime_errors() {
    let grammar = generic_call_grammar();
    let language = Language::from_grammar(&grammar).unwrap();
    let mut no_decisions =
        Parser::with_ambiguity_bounds(language, ironoak::Limits::default(), 0, 8);
    assert!(no_decisions.parse("identity<string>(ok)").is_err());

    let mut no_retries = Parser::with_ambiguity_bounds(language, ironoak::Limits::default(), 16, 1);
    assert!(no_retries.parse("identity<string>(ok").is_err());
}

#[test]
fn explicit_reduce_reduce_alternative_produces_a_complete_tree() {
    let mut builder = GrammarBuilder::new();
    let identifier = builder.terminal("identifier", Regex::range(b'a', b'z').one_or_more(), true);
    let program = builder.nonterminal("program", true);
    let left = builder.nonterminal("left_branch", true);
    let right = builder.nonterminal("right_branch", true);
    builder.production(program, [left]);
    builder.production(program, [right]);
    let left_rule = builder.production_id(left, [identifier]);
    let right_rule = builder.production_id(right, [identifier]);
    builder.allow_conflict(left_rule, right_rule, ironoak_grammar::Symbol::EOF);
    builder.start(program);
    let grammar = builder.compile().unwrap();
    let language = Language::from_grammar(&grammar).unwrap();
    let tree = Parser::new(language).parse("value").unwrap();
    assert_eq!(tree.statistics().errors, 0);
    assert_eq!(tree.root().child(0).unwrap().kind(), "left_branch");
    assert_eq!(tree.root().byte_range(), 0..5);
    common::assert_tree(&tree);
}

#[test]
fn retries_isolate_modes_layout_names_and_parser_reuse() {
    let grammar = contextual_ambiguity_grammar();
    let descriptor = grammar.as_ambiguity_abi().unwrap();
    assert!(descriptor.context.modes.mode_count > 0);
    assert!(descriptor.context.classifier_count > 0);
    let language = Language::from_grammar(&grammar).unwrap();
    let image = grammar.to_bytes();
    let mut bad_mode_count = image.clone();
    bad_mode_count[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(ironoak_grammar::OwnedGrammar::from_bytes(&bad_mode_count).is_err());
    let restored = ironoak_grammar::OwnedGrammar::from_bytes(&image).unwrap();
    let image_language = Language::from_grammar(&restored).unwrap();
    let source =
        "type T\n~END\nbody\nEND\nblock:\n    type U\n    identity<T>(value)\nidentity<T>(other)\n";
    let mut parser = Parser::new(language);
    let tree = parser.parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    common::assert_tree(&tree);

    let from_image = Parser::new(image_language).parse(source).unwrap();
    assert_eq!(tree.nodes(), from_image.nodes());
    assert_eq!(tree.statistics(), from_image.statistics());

    let start = source.find("value").unwrap();
    let changed = source.replacen("value", "other", 1);
    let reparsed = parser
        .reparse(
            &changed,
            ironoak::Edit {
                start_byte: start as u32,
                old_end_byte: (start + 5) as u32,
                new_end_byte: (start + 5) as u32,
            },
        )
        .unwrap();
    let fresh = Parser::new(language).parse(&changed).unwrap();
    assert_eq!(reparsed.nodes(), fresh.nodes());
    assert_eq!(reparsed.statistics(), fresh.statistics());
    assert_eq!(reparsed.statistics().reused_tokens, 0);

    let malformed = parser
        .parse("type T\n~END\nbody\nEND\nblock:\n    type U\n    identity<T>(value\n")
        .unwrap();
    assert!(malformed.statistics().errors > 0);
    common::assert_tree(&malformed);
    let after_error = parser.parse(source).unwrap();
    let fresh_after_error = Parser::new(language).parse(source).unwrap();
    assert_eq!(after_error.nodes(), fresh_after_error.nodes());
    assert_eq!(after_error.statistics(), fresh_after_error.statistics());
    common::assert_tree(&after_error);
}

#[test]
fn language_abi4_image_roundtrip_keeps_conflict_tables() {
    for grammar in [generic_call_grammar(), contextual_ambiguity_grammar()] {
        let language = Language::from_grammar(&grammar).unwrap();
        let loaded = ironoak::PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
        let source = if grammar.as_ambiguity_abi().unwrap().context.classifier_count == 0 {
            "identity<string>(ok)"
        } else {
            "type T\nidentity<T>(ok)\n"
        };
        let expected = Parser::new(language).parse(source).unwrap();
        let actual = Parser::new(loaded.language()).parse(source).unwrap();
        assert_eq!(expected.nodes(), actual.nodes());
        assert_eq!(expected.statistics(), actual.statistics());
        common::assert_tree(&actual);
    }
}

#[test]
fn name_padding_keeps_ambiguity_choices_for_raw_identifier_columns() {
    let mut builder = GrammarBuilder::new();
    let id = builder.terminal("id", Regex::range(b'A', b'Z').one_or_more(), true);
    let type_id = builder.terminal("type_id", Regex::choice([]), true);
    builder.skip("space", Regex::byte(b' ').one_or_more());
    let start = builder.nonterminal("S", true);
    let a = builder.nonterminal("A", true);
    let b = builder.nonterminal("B", true);
    builder.production(start, [a, type_id]);
    builder.production(start, [b, type_id]);
    let a_rule = builder.production_id(a, [id]);
    let b_rule = builder.production_id(b, [id]);
    builder.classify_names(id);
    builder.bind_name(b, 0, type_id);
    builder.allow_conflict(a_rule, b_rule, type_id);
    builder.start(start);
    let grammar = builder.compile().unwrap();
    let tree = Parser::new(Language::from_grammar(&grammar).unwrap())
        .parse("T T")
        .unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    assert_eq!(tree.root().child(0).unwrap().kind(), "B");
    assert_eq!(tree.root().byte_range(), 0..3);
}

fn multiway_grammar(
    annotate_bc: bool,
) -> Result<ironoak_grammar::OwnedGrammar, ironoak_grammar::CompileError> {
    let mut builder = GrammarBuilder::new();
    let id = builder.terminal("id", Regex::literal("x"), true);
    let start = builder.nonterminal("S", true);
    let a = builder.nonterminal("A", true);
    let b = builder.nonterminal("B", true);
    let c = builder.nonterminal("C", true);
    builder.production(start, [a]);
    builder.production(start, [b]);
    builder.production(start, [c]);
    let a_rule = builder.production_id(a, [id]);
    let b_rule = builder.production_id(b, [id]);
    let c_rule = builder.production_id(c, [id]);
    builder.allow_conflict(a_rule, b_rule, ironoak_grammar::Symbol::EOF);
    builder.allow_conflict(a_rule, c_rule, ironoak_grammar::Symbol::EOF);
    if annotate_bc {
        builder.allow_conflict(b_rule, c_rule, ironoak_grammar::Symbol::EOF);
    }
    builder.start(start);
    builder.compile()
}

#[test]
fn multiway_conflicts_require_every_pair_annotation() {
    assert!(multiway_grammar(false).is_err());
    let grammar = multiway_grammar(true).unwrap();
    let tree = Parser::new(Language::from_grammar(&grammar).unwrap())
        .parse("x")
        .unwrap();
    assert_eq!(tree.statistics().errors, 0);
    assert_eq!(tree.root().byte_range(), 0..1);
}

#[test]
fn ambiguity_outer_capacity_updates_context_status() {
    use ironoak_abi as abi;

    let grammar = generic_call_grammar();
    let ambiguity = grammar.as_ambiguity_abi().unwrap();
    let mut nodes = [abi::Node::default(); 128];
    let mut stack = [abi::StackEntry::default(); 128];
    let mut tokens = [abi::Token::default(); 128];
    let mut bindings = [abi::NameBinding::default(); 8];
    let mut scopes = [0u32; 8];
    let mut decisions = [];
    for attempt_capacity in [0, 1] {
        let mut context = abi::Context {
            grammar: &ambiguity.context.modes.common,
            source: b"identity<string>(ok)".as_ptr(),
            source_len: 20,
            nodes: nodes.as_mut_ptr(),
            node_capacity: nodes.len() as u32,
            node_count: 0,
            stack: stack.as_mut_ptr(),
            stack_capacity: stack.len() as u32,
            stack_len: 0,
            tokens: tokens.as_mut_ptr(),
            token_capacity: tokens.len() as u32,
            token_count: 0,
            root: abi::NONE,
            error_count: 0,
            status: abi::OK,
            lexed_bytes: 0,
            reused_tokens: 0,
            last_error_byte: abi::NONE,
        };
        let mut names = abi::NameState {
            bindings: bindings.as_mut_ptr(),
            binding_capacity: bindings.len() as u32,
            binding_count: 0,
            scopes: scopes.as_mut_ptr(),
            scope_capacity: scopes.len() as u32,
            scope_count: 0,
        };
        let mut state = abi::AmbiguityState {
            decisions: decisions.as_mut_ptr(),
            decision_capacity: 0,
            decision_count: 0,
            active_depth: 0,
            attempt_capacity,
            attempts: 0,
            reserved: 0,
        };
        assert_eq!(
            unsafe { abi::ironoak_parse_ambiguous(&mut context, &mut names, &mut state) },
            abi::AMBIGUITY_CAPACITY
        );
        assert_eq!(context.status, abi::AMBIGUITY_CAPACITY);
    }
}

#[test]
fn auto_grow_scales_ambiguity_decisions_and_recovers_after_attempt_cap() {
    let c = Language::c();

    // 1. Large valid C file exceeding initial default ambiguity decision slots (>16,384)
    // must auto-grow decision storage and parse cleanly with zero errors.
    let mut large_valid = String::with_capacity(450_000);
    large_valid.push_str("int main(void) {\n");
    for i in 0..18_000 {
        large_valid.push_str(&format!("  my_type_t v{i} = (my_type_t){i};\n"));
    }
    large_valid.push_str("  return 0;\n}\n");
    let mut auto_parser = Parser::new(c);
    let clean_tree = auto_parser.parse(&large_valid).unwrap();
    assert_eq!(clean_tree.statistics().errors, 0);
    common::assert_tree(&clean_tree);

    // 2. C file with >30 ambiguity decisions followed by a genuine syntax error would
    // require >2^30 exhaustive DFS attempts. Parser::new must hit the strict bounded
    // anti-DoS attempt cap and fall back cleanly to deterministic primary-choice error
    // recovery (returning Ok with error_count > 0 and surrounding AST intact).
    let mut ambiguous_with_error = String::new();
    ambiguous_with_error.push_str("int before_err(void) {\n");
    for i in 0..36 {
        ambiguous_with_error.push_str(&format!("  custom_ret_t a{i} = (custom_ret_t){i};\n"));
    }
    ambiguous_with_error.push_str("  return 0;\n}\n");
    ambiguous_with_error.push_str(
        "int broken(int x,\n#ifdef FEATURE\n  int y,\n#endif\n  int z) { return x + z; }\n",
    );
    ambiguous_with_error.push_str("int after_err(void) { return 42; }\n");

    let recovered = auto_parser.parse(&ambiguous_with_error).unwrap();
    assert!(recovered.statistics().errors > 0);
    assert_eq!(recovered.root().kind(), "source_file");
    assert_eq!(recovered.root().byte_range(), 0..ambiguous_with_error.len());
    common::assert_tree(&recovered);

    // 3. Explicit Parser::with_ambiguity_bounds keeps strict runtime capacity failure
    // and never silently enters auto-grow fallback.
    let mut bounded = Parser::with_ambiguity_bounds(c, ironoak::Limits::default(), 16_384, 64);
    assert!(bounded.parse(&ambiguous_with_error).is_err());

    // 4. Auto-grow also expands attempt capacity up to MAX_AUTO_ATTEMPTS when a valid
    // input genuinely needs retries beyond small explicit attempt bounds.
    let valid_backtracking = concat!(
        "int f(void) {\n",
        "  custom_t a = 1; custom_t b = 2; custom_t c = 3; custom_t d = 4;\n",
        "  custom_t e = 5; custom_t g = 6; custom_t h = 7; custom_t i = 8;\n",
        "  return a + b + c + d + e + g + h + i;\n",
        "}\n",
    );
    let mut tiny_attempts = Parser::with_ambiguity_bounds(c, ironoak::Limits::default(), 16_384, 1);
    assert!(tiny_attempts.parse(valid_backtracking).is_err());
    let valid_tree = auto_parser.parse(valid_backtracking).unwrap();
    assert_eq!(valid_tree.statistics().errors, 0);
    common::assert_tree(&valid_tree);
}

#[test]
fn abi5_cpp_deterministic_fallback_and_full_restart_dos_bound() {
    let cpp = Language::cpp();

    // 1. ABI5 (C++) with >30 ambiguity decisions followed by a genuine syntax error
    // must recover cleanly via deterministic fallback under Parser::new, while
    // explicit Parser::with_ambiguity_bounds continues to fail strictly.
    let mut cpp_ambiguous_err = String::from("void f(int a, int b) {\n");
    for i in 0..36 {
        cpp_ambiguous_err.push_str(&format!("  int v{i} = (a) + b;\n"));
    }
    cpp_ambiguous_err.push_str("  int broken = ;\n}\n");

    let mut auto_cpp = Parser::new(cpp);
    let recovered = auto_cpp.parse(&cpp_ambiguous_err).unwrap();
    assert!(recovered.statistics().errors > 0);
    assert_eq!(recovered.root().byte_range(), 0..cpp_ambiguous_err.len());
    common::assert_tree(&recovered);

    let mut bounded_cpp =
        Parser::with_ambiguity_bounds(cpp, ironoak::Limits::default(), 16_384, 64);
    assert!(bounded_cpp.parse(&cpp_ambiguous_err).is_err());

    // 2. Red-Team 50 KB full-restart DoS PoC: 20 early `(a) + 1;` ambiguity
    // checkpoints + 5,000 filler statements (overflowing the 4,096-entry undo ring)
    // + 1 syntax error at EOF. Must stay strictly bounded and finish rapidly (< 1s).
    let mut dos_poc = String::with_capacity(60_000);
    dos_poc.push_str("void dos(int a) {\n");
    for i in 0..20 {
        dos_poc.push_str(&format!("  int p{i} = (a) + 1;\n"));
    }
    for _ in 0..5_000 {
        dos_poc.push_str("  a = 1;\n");
    }
    dos_poc.push_str("  int broken = ;\n}\n");
    assert!(dos_poc.len() >= 40_000);

    let start = std::time::Instant::now();
    let dos_tree = auto_cpp.parse(&dos_poc).unwrap();
    let elapsed = start.elapsed();
    assert!(dos_tree.statistics().errors > 0);
    assert_eq!(dos_tree.root().byte_range(), 0..dos_poc.len());
    common::assert_tree(&dos_tree);
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "50 KB full-restart DoS PoC took {elapsed:?}, exceeding 1s anti-DoS bound"
    );

    // 3. Parser::with_limits must also enforce full-restart bounds (returning a bounded
    // capacity error rapidly rather than hanging on up to limits.tokens full restarts).
    let mut fixed_cpp = Parser::with_limits(
        cpp,
        ironoak::Limits {
            nodes: 1_048_576,
            stack: 262_144,
            tokens: 524_288,
        },
    );
    let fixed_start = std::time::Instant::now();
    assert!(fixed_cpp.parse(&dos_poc).is_err());
    let fixed_elapsed = fixed_start.elapsed();
    assert!(
        fixed_elapsed < std::time::Duration::from_secs(1),
        "Parser::with_limits full-restart DoS PoC took {fixed_elapsed:?}, exceeding 1s bound"
    );
}

#[test]
fn minified_js_bundle_and_large_error_tree_stay_linear() {
    let js = Language::javascript();
    let mut parser = Parser::new(js);

    // Minified single-line esbuild-style bundle with nested arrows & paren comma sequences.
    let minified = concat!(
        "var S=Object.create;var p=Object.defineProperty;",
        "var a=(r,o)=>()=>(o||r((o={exports:{}}).exports,o),o.exports);",
        "var n=(r,o,e)=>(e=r!=null?S(Object.getPrototypeOf(r)):{},",
        "y(o||!r||!r.__esModule?p(e,\"default\",{value:r,enumerable:!0}):e,r));",
        "export{n as route};"
    );
    let clean = parser.parse(minified).unwrap();
    assert_eq!(clean.statistics().errors, 0, "{}", clean.sexp());
    common::assert_tree(&clean);

    // Large malformed single-line JS producing thousands of flat error children must parse
    // and pass O(N) assert_tree validation in well under 1s (guards against O(K^2) regression).
    let mut broken_bundle = String::with_capacity(60_000);
    broken_bundle.push_str("var a = (x = 1, y = 2);\n");
    for _ in 0..5_000 {
        broken_bundle.push_str("@@@ ");
    }
    let start = std::time::Instant::now();
    let tree = parser.parse(&broken_bundle).unwrap();
    assert!(tree.statistics().errors > 0);
    common::assert_tree(&tree);
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "large malformed JS bundle + assert_tree took {elapsed:?}, exceeding 1s linear bound"
    );
}
