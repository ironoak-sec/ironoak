use super::*;
use ironoak_grammar::{GrammarBuilder, LexerMode, OwnedGrammar, Regex, Symbol};

struct Fixture {
    owned: OwnedGrammar,
    raw: u32,
    prefix: u32,
    other: u32,
    layout: [u32; 3],
}

impl Fixture {
    fn new(with_modes: bool, with_conflicts: bool) -> Self {
        let mut builder = GrammarBuilder::new();
        let raw = builder.terminal("raw", Regex::literal(">>"), true);
        let prefix = builder.terminal("prefix", Regex::literal(">"), true);
        let other = builder.terminal("other", Regex::literal("x"), true);
        let layout = [
            builder.terminal("newline", Regex::choice([]), false),
            builder.terminal("indent", Regex::choice([]), false),
            builder.terminal("dedent", Regex::choice([]), false),
        ];
        builder.skip("space", Regex::byte(b' ').one_or_more());
        if with_modes {
            let extra = builder.lexer_mode("extra");
            builder.set_token_modes(other, &[LexerMode::DEFAULT, extra]);
        }
        let root = builder.nonterminal("document", true);
        builder.production(root, [raw]);
        if with_conflicts {
            let left = builder.nonterminal("left", true);
            let right = builder.nonterminal("right", true);
            builder.production(root, [left]);
            builder.production(root, [right]);
            let left_rule = builder.production_id(left, [other, prefix, prefix]);
            let right_rule = builder.production_id(right, [other, prefix, prefix]);
            builder.allow_conflict(left_rule, right_rule, Symbol::EOF);
        } else {
            builder.production(root, [other, prefix, prefix]);
        }
        builder.prefix_alternative(raw, prefix, 1);
        builder.start(root);
        let owned = builder.compile().unwrap();
        let raw = owned.symbol_id(raw).unwrap();
        let prefix = owned.symbol_id(prefix).unwrap();
        let other = owned.symbol_id(other).unwrap();
        let layout = layout.map(|symbol| owned.symbol_id(symbol).unwrap());
        Self {
            owned,
            raw,
            prefix,
            other,
            layout,
        }
    }

    fn descriptor(&self) -> &abi::PrefixGrammar {
        self.owned.as_prefix_abi().unwrap()
    }

    fn descriptor_copy(&self) -> abi::PrefixGrammar {
        unsafe { std::ptr::read(self.descriptor()) }
    }

    fn alternatives(&self) -> Vec<abi::PrefixAlternative> {
        let descriptor = self.descriptor();
        unsafe {
            table(
                descriptor.prefix_alternatives,
                descriptor.ambiguity.context.modes.common.terminal_count,
                1,
            )
            .unwrap()
            .to_vec()
        }
    }
}

#[test]
fn prefix_accepts_empty_conflicts_and_allocates_ambiguity_buffers() {
    for with_modes in [false, true] {
        let fixture = Fixture::new(with_modes, false);
        let mut descriptor = fixture.descriptor_copy();
        assert_eq!(descriptor.ambiguity.conflict_count, 0);
        assert_eq!(descriptor.ambiguity.choice_count, 0);
        descriptor.ambiguity.conflicts = std::ptr::null();
        descriptor.ambiguity.choices = std::ptr::null();
        let language = unsafe { Language::from_prefix_raw(&descriptor) }.unwrap();
        let parser = Parser::with_ambiguity_bounds(
            language,
            Limits {
                nodes: 32,
                stack: 16,
                tokens: 16,
            },
            3,
            7,
        );
        assert_eq!(parser.ambiguity_decisions.len(), 3);
        assert_eq!(parser.ambiguity_attempt_capacity, 7);
        assert_eq!(parser.name_bindings.len(), 16);
        assert_eq!(parser.name_scopes.len(), 16);
        let image = PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
        assert_eq!(image.language().to_bytes(), language.to_bytes());

        assert!(unsafe { Language::from_raw(&descriptor.ambiguity.context.modes.common) }.is_err());
        assert!(unsafe { Language::from_mode_raw(&descriptor.ambiguity.context.modes) }.is_err());
        assert!(unsafe { Language::from_context_raw(&descriptor.ambiguity.context) }.is_err());
        assert!(unsafe { Language::from_ambiguity_raw(&descriptor.ambiguity) }.is_err());
        descriptor.ambiguity.context.modes.common.abi_version = abi::AMBIGUITY_ABI_VERSION;
        assert!(unsafe { Language::from_ambiguity_raw(&descriptor.ambiguity) }.is_err());
    }
}

#[test]
fn prefix_validation_rejects_malformed_maps_and_chains() {
    let fixture = Fixture::new(false, false);
    let terminal_count = fixture.owned.as_abi().terminal_count;
    for case in 0..14 {
        let mut descriptor = fixture.descriptor_copy();
        let mut alternatives = fixture.alternatives();
        let raw = fixture.raw as usize;
        let prefix = fixture.prefix as usize;
        match case {
            0 => alternatives[raw].symbol = abi::NONE,
            1 => alternatives[raw].prefix_bytes = 0,
            2 => alternatives[raw].prefix_bytes = u32::MAX,
            3 => alternatives[abi::EOF as usize] = alternatives[raw],
            4 => alternatives[abi::ERROR as usize] = alternatives[raw],
            5 => alternatives[raw].symbol = abi::EOF,
            6 => alternatives[raw].symbol = abi::ERROR,
            7 => alternatives[raw].symbol = terminal_count,
            8 => alternatives[raw].symbol = abi::NONE - 1,
            9 => alternatives[raw].symbol = fixture.raw,
            10 => alternatives.fill(abi::PrefixAlternative::default()),
            11 | 12 => {
                alternatives[prefix] = abi::PrefixAlternative {
                    symbol: if case == 11 {
                        fixture.other
                    } else {
                        fixture.raw
                    },
                    prefix_bytes: 1,
                };
            }
            13 => alternatives[prefix].prefix_bytes = 1,
            _ => unreachable!(),
        }
        descriptor.prefix_alternatives = alternatives.as_ptr();
        assert!(
            unsafe { Language::from_prefix_raw(&descriptor) }.is_err(),
            "case {case}"
        );
    }
    let mut alternatives = fixture.alternatives();
    let mut descriptor = fixture.descriptor_copy();
    for pointer in [
        std::ptr::null(),
        alternatives.as_ptr().cast::<u8>().wrapping_add(1).cast(),
    ] {
        descriptor.prefix_alternatives = pointer;
        assert!(unsafe { Language::from_prefix_raw(&descriptor) }.is_err());
    }
    alternatives[fixture.raw as usize].prefix_bytes = u32::MAX - 1;
    descriptor.prefix_alternatives = alternatives.as_ptr();
    assert!(unsafe { Language::from_prefix_raw(&descriptor) }.is_ok());
}

#[test]
fn prefix_validation_rejects_symbol_effects_and_unrelated_layout() {
    let fixture = Fixture::new(false, false);
    let common = fixture.owned.as_abi();
    let original = unsafe { table(common.symbol_flags, common.symbol_count, 1) }.unwrap();
    for symbol in [fixture.raw, fixture.prefix] {
        for effect in [abi::SYMBOL_SKIP, abi::SYMBOL_OPEN, abi::SYMBOL_CLOSE] {
            let mut descriptor = fixture.descriptor_copy();
            let mut flags = original.to_vec();
            flags[symbol as usize] |= effect;
            descriptor.ambiguity.context.modes.common.symbol_flags = flags.as_ptr();
            assert!(unsafe { Language::from_prefix_raw(&descriptor) }.is_err());
        }
    }
    let mut descriptor = fixture.descriptor_copy();
    let mut flags = original.to_vec();
    for (symbol, flag) in fixture.layout.into_iter().zip([
        abi::SYMBOL_NEWLINE,
        abi::SYMBOL_INDENT,
        abi::SYMBOL_DEDENT,
    ]) {
        flags[symbol as usize] = flag;
    }
    descriptor.ambiguity.context.modes.common.symbol_flags = flags.as_ptr();
    assert!(unsafe { Language::from_prefix_raw(&descriptor) }.is_err());
}

#[test]
fn prefix_validation_excludes_classifiers_and_binding_targets() {
    let fixture = Fixture::new(false, false);
    let context = &fixture.descriptor().ambiguity.context;
    let original = unsafe {
        table(
            context.reduction_actions,
            context.modes.common.production_count,
            1,
        )
    }
    .unwrap();
    for symbol in [fixture.raw, fixture.prefix, fixture.other] {
        for bind in [false, true] {
            let mut descriptor = fixture.descriptor_copy();
            let mut reductions = original.to_vec();
            if bind {
                reductions[0] = abi::ReductionAction {
                    operation: abi::REDUCE_BIND,
                    child_index: 0,
                    symbol,
                    count: 0,
                };
                descriptor.ambiguity.context.reduction_actions = reductions.as_ptr();
            } else {
                descriptor.ambiguity.context.classifier_count = 1;
                descriptor.ambiguity.context.classifiers = &symbol;
            }
            assert_eq!(
                unsafe { Language::from_prefix_raw(&descriptor) }.is_ok(),
                symbol == fixture.other,
                "symbol {symbol}, bind {bind}"
            );
        }
    }
}

#[test]
fn prefix_validation_requires_exact_stay_in_every_mode() {
    let fixture = Fixture::new(true, false);
    let modes = &fixture.descriptor().ambiguity.context.modes;
    assert_eq!(modes.mode_count, 2);
    let original = unsafe {
        table(
            modes.mode_actions,
            modes.mode_count,
            modes.common.terminal_count,
        )
    }
    .unwrap();
    for mode in 0..modes.mode_count {
        for symbol in [fixture.raw, fixture.prefix] {
            for action in [
                abi::ModeAction::default().with_prefix(1),
                abi::ModeAction {
                    operation: abi::MODE_OPEN,
                    target: 0,
                },
                abi::ModeAction {
                    operation: abi::MODE_PUSH,
                    target: 1,
                },
                abi::ModeAction {
                    operation: abi::MODE_STAY,
                    target: 1,
                },
            ] {
                let mut descriptor = fixture.descriptor_copy();
                let mut actions = original.to_vec();
                actions[(mode * modes.common.terminal_count + symbol) as usize] = action;
                descriptor.ambiguity.context.modes.mode_actions = actions.as_ptr();
                assert!(unsafe { Language::from_prefix_raw(&descriptor) }.is_err());
            }
        }
    }
}

#[test]
fn prefix_validation_checks_empty_conflict_dimensions_and_lookup() {
    let fixture = Fixture::new(false, false);
    let ambiguity = &fixture.descriptor().ambiguity;
    let common = &ambiguity.context.modes.common;
    let mut lookup = unsafe {
        table(
            ambiguity.conflict_lookup,
            common.state_count,
            common.terminal_count,
        )
    }
    .unwrap()
    .to_vec();
    lookup[0] = 1;
    let mut descriptor = fixture.descriptor_copy();
    descriptor.ambiguity.conflict_lookup = lookup.as_ptr();
    assert!(unsafe { Language::from_prefix_raw(&descriptor) }.is_err());

    let mut descriptor = fixture.descriptor_copy();
    let choices = [-1, -2];
    descriptor.ambiguity.choice_count = choices.len() as u32;
    descriptor.ambiguity.choices = choices.as_ptr();
    assert!(unsafe { Language::from_prefix_raw(&descriptor) }.is_err());

    let mut descriptor = fixture.descriptor_copy();
    let cell = abi::ConflictCell {
        state: 0,
        terminal: fixture.raw,
        first_choice: 0,
        choice_count: 2,
    };
    descriptor.ambiguity.conflict_count = 1;
    descriptor.ambiguity.conflicts = &cell;
    assert!(unsafe { Language::from_prefix_raw(&descriptor) }.is_err());
}

#[test]
fn prefix_language_images_keep_maps_modes_and_conflicts() {
    for with_modes in [false, true] {
        for with_conflicts in [false, true] {
            let fixture = Fixture::new(with_modes, with_conflicts);
            let language = Language::from_grammar(&fixture.owned).unwrap();
            let image = language.to_bytes();
            assert_eq!(&image[..8], b"IRONOAK1");
            assert_eq!(&image[8..12], &abi::PREFIX_ABI_VERSION.to_le_bytes());
            assert_eq!(image, fixture.owned.to_bytes());
            let restored = PrecompiledGrammar::from_bytes(&image).unwrap();
            assert_eq!(restored.language().to_bytes(), image);
            let restored = restored.owned.as_prefix_abi().unwrap();
            assert_eq!(
                restored.ambiguity.conflict_count,
                fixture.descriptor().ambiguity.conflict_count
            );
            assert_eq!(
                restored.ambiguity.context.modes.mode_count,
                fixture.descriptor().ambiguity.context.modes.mode_count
            );
            let map = unsafe {
                table(
                    restored.prefix_alternatives,
                    language.grammar.common().terminal_count,
                    1,
                )
            }
            .unwrap();
            assert_eq!(map, fixture.alternatives());
        }
    }
}

#[test]
fn prefix_image_loading_rejects_disabled_malformed_and_truncated_maps() {
    let fixture = Fixture::new(false, false);
    let image = Language::from_grammar(&fixture.owned).unwrap().to_bytes();
    let map_start = image.len() - fixture.alternatives().len() * 8;
    let raw_start = map_start + fixture.raw as usize * 8;
    let mut malformed = image.clone();
    malformed[raw_start + 4..raw_start + 8].fill(0);
    assert!(PrecompiledGrammar::from_bytes(&malformed).is_err());
    malformed[raw_start..raw_start + 4].copy_from_slice(&abi::NONE.to_le_bytes());
    assert!(PrecompiledGrammar::from_bytes(&malformed).is_err());
    let mut chained = image.clone();
    let target_start = map_start + fixture.prefix as usize * 8;
    chained[target_start..target_start + 4].copy_from_slice(&fixture.other.to_le_bytes());
    chained[target_start + 4..target_start + 8].copy_from_slice(&1u32.to_le_bytes());
    assert!(PrecompiledGrammar::from_bytes(&chained).is_err());
    assert!(PrecompiledGrammar::from_bytes(&image[..image.len() - 1]).is_err());
}

#[test]
fn prefix_parse_and_reparse_never_replay_prior_tokens() {
    for with_modes in [false, true] {
        for with_conflicts in [false, true] {
            let fixture = Fixture::new(with_modes, with_conflicts);
            let language = Language::from_grammar(&fixture.owned).unwrap();
            let mut parser = Parser::new(language);
            let initial = parser.parse(">>").unwrap();
            assert_eq!(initial.statistics().errors, 0);
            assert_eq!(initial.root().child(0).unwrap().kind(), "raw");
            let mut previous = ">>";
            for source in ["x>>", "x> >", "x > >", ">>"] {
                parser.token_count = u32::MAX;
                parser.tokens.fill(abi::Token {
                    symbol: abi::NONE,
                    start_byte: u32::MAX,
                    end_byte: 0,
                    lookahead_end: u32::MAX,
                });
                let actual = parser
                    .reparse(
                        source,
                        Edit {
                            start_byte: 0,
                            old_end_byte: previous.len() as u32,
                            new_end_byte: source.len() as u32,
                        },
                    )
                    .unwrap();
                let fresh = Parser::new(language).parse(source).unwrap();
                assert_eq!(actual.nodes(), fresh.nodes());
                assert_eq!(actual.statistics(), fresh.statistics());
                assert_eq!(actual.statistics().errors, 0);
                assert_eq!(actual.statistics().reused_tokens, 0);
                assert!(actual.statistics().lexed_bytes > 0);
                previous = source;
            }
            parser.token_count = u32::MAX;
            let actual = parser.parse("x>>").unwrap();
            let fresh = Parser::new(language).parse("x>>").unwrap();
            assert_eq!(actual.nodes(), fresh.nodes());
            assert_eq!(actual.statistics(), fresh.statistics());
            assert_eq!(actual.statistics().reused_tokens, 0);
        }
    }
}

#[test]
fn prefix_cache_keeps_raw_lookahead_and_suffix_spans() {
    let mut builder = GrammarBuilder::new();
    let raw = builder.terminal("raw", Regex::literal(">>"), false);
    let greater = builder.terminal("greater", Regex::literal(">"), false);
    let head = builder.terminal("head", Regex::range(b'a', b'z').one_or_more(), true);
    let semi = builder.terminal("semi", Regex::literal(";"), false);
    builder.skip("space", Regex::byte(b' ').one_or_more());
    let document = builder.nonterminal("document", true);
    builder.production(document, [head, greater, greater, semi]);
    builder.prefix_alternative(raw, greater, 1);
    builder.start(document);
    let owned = builder.compile().unwrap();
    let greater = owned.symbol_id(greater).unwrap();
    let language = Language::from_grammar(&owned).unwrap();
    let mut parser = Parser::new(language);
    let first = parser.parse("a>>;").unwrap();
    assert_eq!(first.statistics().errors, 0);
    assert_eq!(first.statistics().reused_tokens, 0);
    let selected: Vec<_> = parser.tokens[..parser.token_count as usize]
        .iter()
        .filter(|token| token.symbol == greater)
        .collect();
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[0].start_byte, 1);
    assert_eq!(selected[0].end_byte, 2);
    assert!(selected[0].lookahead_end >= 3);
    assert_eq!(selected[1].start_byte, 2);
    assert_eq!(selected[1].end_byte, 3);

    for (source, edit) in [
        (
            "ab>>;",
            Edit {
                start_byte: 1,
                old_end_byte: 1,
                new_end_byte: 2,
            },
        ),
        (
            "ab> >;",
            Edit {
                start_byte: 3,
                old_end_byte: 3,
                new_end_byte: 4,
            },
        ),
    ] {
        let actual = parser.reparse(source, edit).unwrap();
        let fresh = Parser::new(language).parse(source).unwrap();
        assert_eq!(actual.nodes(), fresh.nodes());
        assert_eq!(actual.statistics(), fresh.statistics());
        assert_eq!(actual.statistics().errors, 0);
        assert_eq!(actual.statistics().reused_tokens, 0);
        assert_eq!(fresh.statistics().reused_tokens, 0);
    }
}

#[test]
fn parse_with_resume_validates_mode_kind_and_resume_active_contracts() {
    let fixture = Fixture::new(false, true);
    let descriptor = fixture.descriptor();
    let mut nodes = [abi::Node::default(); 128];
    let mut stack = [abi::StackEntry::default(); 128];
    let mut tokens = [abi::Token::default(); 128];
    let mut bindings = [abi::NameBinding::default(); 8];
    let mut scopes = [0u32; 8];
    let mut decisions = [abi::AmbiguityDecision::default(); 16];
    let source = b"x>>";

    let mut make_context = || abi::Context {
        grammar: &descriptor.ambiguity.context.modes.common,
        source: source.as_ptr(),
        source_len: source.len() as u64,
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
    let mut make_names = || abi::NameState {
        bindings: bindings.as_mut_ptr(),
        binding_capacity: bindings.len() as u32,
        binding_count: 0,
        scopes: scopes.as_mut_ptr(),
        scope_capacity: scopes.len() as u32,
        scope_count: 0,
    };
    let mut make_ambiguity = |reserved: u32| abi::AmbiguityState {
        decisions: decisions.as_mut_ptr(),
        decision_capacity: decisions.len() as u32,
        decision_count: 0,
        active_depth: 0,
        attempt_capacity: 16,
        attempts: 0,
        reserved,
    };
    let make_resume = |resume_active: u32| ResumeControl {
        snaps: std::ptr::null_mut(),
        snap_cap: 0,
        snap_count: 0,
        capture_stride: 0,
        next_capture_tok: 0,
        last_snap_tok: 0,
        max_lookahead: 0,
        resume_active,
        resume_snap_idx: 0,
        resume_reused_tokens: 0,
        resume_is_layout: 0,
        reserved0: 0,
        reserved1: 0,
    };

    // 1. mode_kind > 4 must return INVALID_ARGUMENT (2) and set ctx.status = 2.
    let mut context = make_context();
    let mut names = make_names();
    let mut ambig = make_ambiguity(0);
    let mut resume = make_resume(0);
    let status =
        unsafe { ironoak_parse_with_resume(&mut context, &mut names, &mut ambig, 5, &mut resume) };
    assert_eq!(status, abi::INVALID_ARGUMENT);
    assert_eq!(context.status, abi::INVALID_ARGUMENT);

    // 2. mode_kind > 4 with null context must still return INVALID_ARGUMENT (2).
    let status_null = unsafe {
        ironoak_parse_with_resume(std::ptr::null_mut(), &mut names, &mut ambig, 5, &mut resume)
    };
    assert_eq!(status_null, abi::INVALID_ARGUMENT);

    // 3. mode_kind == 4 with resume_active == 1 must be rejected with INVALID_ARGUMENT (2).
    let mut context = make_context();
    let mut names = make_names();
    let mut ambig = make_ambiguity(0);
    let mut resume_active = make_resume(1);
    let status = unsafe {
        ironoak_parse_with_resume(&mut context, &mut names, &mut ambig, 4, &mut resume_active)
    };
    assert_eq!(status, abi::INVALID_ARGUMENT);
    assert_eq!(context.status, abi::INVALID_ARGUMENT);

    // 4. mode_kind == 4 with resume_active == 0 sets reserved = 1 and parses cleanly.
    let mut context = make_context();
    let mut names = make_names();
    let mut ambig = make_ambiguity(0);
    let mut resume_fresh = make_resume(0);
    let status = unsafe {
        ironoak_parse_with_resume(&mut context, &mut names, &mut ambig, 4, &mut resume_fresh)
    };
    assert_eq!(status, abi::OK);
    assert_eq!(ambig.reserved, 1);

    // 5. mode_kind == 3 with resume_active == 1 must explicitly clear stale reserved = 1 to 0.
    let mut snaps = [PrefixSnapshot::default(); 1];
    snaps[0].stack_len = 1;
    let mut context = make_context();
    let mut names = make_names();
    let mut ambig = make_ambiguity(1);
    let mut resume_stale = ResumeControl {
        snaps: snaps.as_mut_ptr(),
        snap_cap: 1,
        snap_count: 1,
        resume_active: 1,
        ..make_resume(1)
    };
    let status = unsafe {
        ironoak_parse_with_resume(&mut context, &mut names, &mut ambig, 3, &mut resume_stale)
    };
    assert_eq!(status, abi::OK);
    assert_eq!(ambig.reserved, 0);
}

#[test]
fn decision_exhaustion_on_final_attempt_grows_decisions_instead_of_falling_back() {
    let c = Language::c();
    let mut parser = Parser::new(c);
    let initial_len = parser.ambiguity_decisions.len();
    assert_eq!(initial_len, Limits::default().stack as usize);

    // Even when attempts == attempt_capacity on the final attempt, if decision slots
    // ran out (active_depth >= decision_capacity), try_grow_for_status must grow
    // ambiguity_decisions instead of misclassifying it as attempt exhaustion.
    let exhausted_decisions_on_final_attempt = abi::AmbiguityState {
        decisions: parser.ambiguity_decisions.as_mut_ptr(),
        decision_capacity: initial_len as u32,
        decision_count: initial_len as u32,
        active_depth: initial_len as u32,
        attempt_capacity: 64,
        attempts: 64,
        reserved: 0,
    };
    assert!(parser.try_grow_for_status(
        abi::AMBIGUITY_CAPACITY,
        &exhausted_decisions_on_final_attempt
    ));
    assert_eq!(parser.ambiguity_decisions.len(), initial_len * 2);

    // Conversely, when active_depth < decision_capacity, attempt/restart exhaustion
    // must NOT grow ambiguity_decisions or double attempt_capacity.
    let prev_attempts = parser.ambiguity_attempt_capacity;
    let exhausted_attempts = abi::AmbiguityState {
        decisions: parser.ambiguity_decisions.as_mut_ptr(),
        decision_capacity: parser.ambiguity_decisions.len() as u32,
        decision_count: 16,
        active_depth: 16,
        attempt_capacity: prev_attempts,
        attempts: prev_attempts,
        reserved: 0,
    };
    assert!(!parser.try_grow_for_status(abi::AMBIGUITY_CAPACITY, &exhausted_attempts));
    assert_eq!(parser.ambiguity_attempt_capacity, prev_attempts);
}
