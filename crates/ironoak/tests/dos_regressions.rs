use ironoak::{Language, Limits, Parser, Query, choose_workers_for_lengths};

#[test]
fn limits_for_source_len_saturates_within_auto_caps() {
    let default = Limits::default();
    assert_eq!(Limits::for_source_len(0), default);
    assert_eq!(Limits::for_source_len(16_384), default);

    let max = Limits::for_source_len(usize::MAX);
    assert_eq!(max.nodes, 16_777_216);
    assert_eq!(max.stack, 1_048_576);
    assert_eq!(max.tokens, 8_388_608);

    let mid = Limits::for_source_len(100_000);
    assert!(mid.nodes >= default.nodes && mid.nodes <= max.nodes);
    assert!(mid.stack >= default.stack && mid.stack <= max.stack);
    assert!(mid.tokens >= default.tokens && mid.tokens <= max.tokens);
}

#[test]
fn malformed_and_oversized_queries_fail_cleanly_without_hanging() {
    let lang = Language::json();

    // Unclosed string, trailing escape, deeply nested parens, unexpected bytes, comment without LF.
    let cases = [
        "\"",
        "\"\\",
        "\"unterminated",
        "\"unterminated\\",
        "\"bad\\\"",
        "(array",
        "(array (array",
        ")",
        "@cap",
        "; trailing comment with no newline",
        "   ; only comment",
        "\0",
        "12345",
        &format!("({})", "(".repeat(200)),
        &format!("(\"{}\")", "a".repeat(70_000)),
        &"(_) ".repeat(1_025),
        &" ".repeat(1_048_577),
    ];

    for (i, case) in cases.iter().enumerate() {
        assert!(
            Query::new(lang, case).is_err(),
            "expected malformed/oversized query case #{i} to error"
        );
    }
}

#[test]
fn wildcard_query_dispatch_terminates_with_bounded_matches() {
    let source = format!("[{}]", vec!["1"; 64].join(","));
    let tree = Parser::new(Language::json()).parse(&source).unwrap();
    assert!(!tree.root().has_error());

    // Forces the >4 pattern dispatch path with repeated wildcards.
    let pattern = "(_) ".repeat(16);
    let query = Query::new(Language::json(), &pattern).unwrap();
    let named_count = tree
        .nodes()
        .iter()
        .filter(|n| n.flags & ironoak::NODE_NAMED != 0)
        .count();
    let matches = tree.query(&query);
    assert_eq!(matches.len(), named_count * 16);
}

#[test]
fn choose_workers_caps_adversarial_max_workers_and_avoids_overflow() {
    let lengths = vec![2usize; 10_000];
    let workers = choose_workers_for_lengths(&lengths, usize::MAX, 0);
    assert!((1..=256).contains(&workers));

    let huge_min = choose_workers_for_lengths(&lengths, usize::MAX, usize::MAX);
    assert_eq!(huge_min, 1);

    let two_files = vec![1024usize; 2];
    assert_eq!(choose_workers_for_lengths(&two_files, usize::MAX, 1), 2);
}

#[test]
fn fixed_limits_parser_returns_error_instead_of_retrying_forever() {
    let source = format!("{}{}", "[".repeat(128), "]".repeat(128));
    let mut parser = Parser::with_limits(
        Language::json(),
        Limits {
            nodes: 8,
            stack: 8,
            tokens: 8,
        },
    );
    assert!(parser.parse(&source).is_err());
}

#[test]
fn bounded_tree_walks_preserve_exact_results_on_deep_valid_ast() {
    let depth = 500usize;
    let source = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let tree = Parser::new(Language::json()).parse(&source).unwrap();
    assert!(!tree.root().has_error());

    assert_eq!(tree.sexp().matches("(array ").count(), depth);
    let inner = tree.root().descendant_for_byte_range(depth - 1, depth + 1);
    assert_eq!(inner.kind(), "array");
    assert_eq!(inner.text(), b"[]");

    let named_inner = tree
        .root()
        .named_descendant_for_byte_range(depth - 1, depth + 1);
    assert_eq!(named_inner.id(), inner.id());
    assert!(tree.root().children().count() >= 1);
}
