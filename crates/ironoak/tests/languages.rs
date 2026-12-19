use ironoak::{Edit, Language, Parser};
use std::{
    io::Write,
    process::{Command, Stdio},
};

mod common;
use common::assert_tree;

fn assert_syntax_nodes(
    language: Language<'_>,
    source: &str,
    expected: &[(&str, &str)],
    malformed: &[&str],
) {
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(
        tree.statistics().errors,
        0,
        "errors at {:?}",
        tree.errors()
            .map(|node| node.byte_range())
            .collect::<Vec<_>>()
    );
    for &(kind, text) in expected {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for &source in malformed {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn framework_syntax_fixtures_keep_complete_named_trees() {
    for (language, source, required) in [
        (
            Language::rust(),
            include_str!("../../../grammars/rust/corpus/framework.rs"),
            &[
                "function_item",
                "type_arguments",
                "generic_parameter",
                "where_predicate",
                "trait_item",
                "closure_expression",
                "macro_token_group",
                "type_argument",
                "type_bounds",
                "async_block_expression",
                "tuple_pattern",
                "tuple_struct_pattern",
                "closure_parameters",
                "struct_expression",
                "struct_expression_field",
                "struct_update",
                "tuple_expression",
                "function_pointer_type",
                "callable_trait_bound",
                "block_function_item",
                "match_expression",
                "match_arm",
                "struct_pattern",
            ][..],
        ),
        (
            Language::bash(),
            include_str!("../../../grammars/bash/corpus/framework.bash"),
            &[
                "function_definition",
                "extended_test",
                "test_expression",
                "case_pattern",
                "command_substitution",
            ][..],
        ),
        (
            Language::php(),
            include_str!("../../../grammars/php/corpus/framework.php"),
            &[
                "class_declaration",
                "trait_declaration",
                "trait_use",
                "array_entry",
                "anonymous_function",
                "attribute",
                "attribute_group",
                "catch_clause",
                "match_arm",
                "dynamic_object_creation",
                "clone_expression",
                "increment_expression",
                "trait_adaptation",
                "nullsafe_member_access",
                "qualified_object_creation",
            ][..],
        ),
        (
            Language::typescript(),
            include_str!("../../../grammars/typescript/corpus/framework.ts"),
            &[
                "import_declaration",
                "method_signature",
                "decorator",
                "class_declaration",
                "object_literal",
                "typed_arrow_parameter",
                "function_type",
                "generic_parameter",
                "spread_element",
                "non_null_expression",
                "computed_property",
                "object_method",
                "parenthesized_type",
                "final_property_signature",
                "function_expression",
                "object_binding_pattern",
                "array_binding_pattern",
                "binding_element",
                "index_signature",
                "dynamic_import_expression",
                "arrow_function",
                "parenthesized_identifier",
                "conditional_expression",
                "enum_declaration",
                "enum_member",
                "template_string",
                "template_substitution",
            ][..],
        ),
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        let errors = tree
            .errors()
            .map(|node| {
                (
                    node.byte_range(),
                    String::from_utf8_lossy(node.text()).into_owned(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(tree.statistics().errors, 0, "{errors:?}");
        assert_tree(&tree);
        for kind in required {
            assert!(tree.sexp().contains(kind), "missing {kind}");
        }
    }
    let invalid = include_str!("../../../grammars/bash/corpus/framework-invalid.bash");
    let tree = Parser::new(Language::bash()).parse(invalid).unwrap();
    assert!(tree.root().has_error());
    assert_tree(&tree);
}

#[test]
fn bash_append_assignments_keep_nested_command_nodes() {
    let source = "name+=value\nvalues+=(first second)\noutput+=$(printf '%s' nested)\noutput+=\"$(printf '%s' quoted)\"\n";
    let language = Language::bash();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("assignment", "name+=value"),
        ("array_assignment", "values+=(first second)"),
        ("assignment", "output+=$(printf '%s' nested)"),
        ("simple_command", "printf '%s' nested"),
        ("simple_command", "printf '%s' quoted"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "values+=(first",
        "output+=$(echo nested",
        "output+=\"$(echo nested)",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn rust_match_blocks_alternatives_and_return_arms_keep_nodes() {
    let source = "fn inspect(value: Value) { \
        async fn ready() {} fn constrained(value: T) where T: Clone {} \
        let result = match value { \
            State::Ready { code, .. } | State::Pending if ready => { visit(code); } \
            State::Failed => return value, _ => 0 }; result }";
    let language = Language::rust();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("block_function_item", "async fn ready() {}"),
        (
            "block_function_item",
            "fn constrained(value: T) where T: Clone {}",
        ),
        (
            "match_pattern_alternatives",
            "State::Ready { code, .. } | State::Pending",
        ),
        (
            "block_match_arm",
            "State::Ready { code, .. } | State::Pending if ready => { visit(code); }",
        ),
        ("match_arm_return_expression", "return value"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "fn f() { let x = match v { A => 1 B => 2 }; }",
        "fn f() { let x = match v { A | => 1 }; }",
        "fn f() { let x = match v { A => {} ,, B => 2 }; }",
        "fn f() { async fn ready( {} }",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn rust_byte_literals_keep_exact_token_ranges() {
    let source = r#"fn bytes(value: u8) -> u8 { match value { b'\n' => b'\t', _ => b"ok"[0], } }"#;
    let language = Language::rust();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("byte_character", "b'\\n'"),
        ("byte_character", "b'\\t'"),
        ("byte_string", "b\"ok\""),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && &source[node.start_byte as usize..node.end_byte as usize] == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "fn bad() { let x = b'xy'; }",
        "fn bad() { let x = b\"raw\rnewline\"; }",
        "fn bad() { let x = b\"\u{e9}\"; }",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn rust_higher_ranked_callable_bounds_keep_lifetime_and_type_nodes() {
    let source = "pub fn accepts_for_all<F>(callback: F) where F: for<'a> Fn(&'a str) -> &'a str { callback(\"ready\"); } \
        pub fn serves_for_all<L, S>() where S: for<'a> Service<IncomingStream<'a, L>, Error = Infallible, Response = S> {} \
        fn requires_send<S>() where S: Send + for<'a> Service<&'a str> {} \
        fn boxed_error() -> Box<dyn StdError + Send + Sync> { make_error() } \
        use crate::routing::{get, *};";
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            (
                "higher_ranked_trait_bound",
                "for<'a> Fn(&'a str) -> &'a str",
            ),
            ("callable_trait_bound", "Fn(&'a str) -> &'a str"),
            ("where_predicate", "F: for<'a> Fn(&'a str) -> &'a str"),
            ("lifetime", "'a"),
            (
                "higher_ranked_trait_bound",
                "for<'a> Service<IncomingStream<'a, L>, Error = Infallible, Response = S>",
            ),
            ("higher_ranked_trait_bound", "for<'a> Service<&'a str>"),
            ("type_argument", "Error = Infallible"),
            ("dynamic_trait_object_type", "dyn StdError + Send + Sync"),
            ("type_bounds", "StdError + Send + Sync"),
            ("use_tree", "*"),
        ],
        &[
            "fn invalid<F>() where F: for<> Fn() {}",
            "fn invalid<F>() where F: for<'a> {}",
            "fn invalid<F>() where F: for<'a Fn() {}",
            "fn invalid() -> Box<dyn> {}",
            "use crate::{*, ,};",
        ],
    );
}

#[test]
fn typescript_parenthesized_assertion_arrays_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/parenthesized-assertion-arrays.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/parenthesized-assertion-arrays.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/parenthesized-assertion-arrays.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_ambient_type_aliases_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/ambient-type-aliases.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/ambient-type-aliases.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/ambient-type-aliases.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_type_only_export_lists_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/type-only-export-lists.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/type-only-export-lists.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/type-only-export-lists.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_numeric_object_keys_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/numeric-object-keys.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/numeric-object-keys.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/numeric-object-keys.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_bounded_bitwise_or_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/bounded-bitwise-or.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/bounded-bitwise-or.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/bounded-bitwise-or.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_statement_sequence_expressions_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/statement-sequence-expressions.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/statement-sequence-expressions.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/statement-sequence-expressions.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_readonly_type_annotations_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/readonly-type-annotations.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/readonly-type-annotations.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/readonly-type-annotations.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_trailing_readonly_union_types_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/trailing-readonly-union-types.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/trailing-readonly-union-types.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/trailing-readonly-union-types.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_conditional_type_assertions_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/conditional-type-assertions.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/conditional-type-assertions.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/conditional-type-assertions.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_decorated_object_parameters_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/decorated-object-parameters.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/decorated-object-parameters.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/decorated-object-parameters.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_async_catch_class_methods_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/async-catch-class-methods.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/async-catch-class-methods.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/async-catch-class-methods.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_decorated_declare_fields_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/decorated-declare-fields.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/decorated-declare-fields.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/decorated-declare-fields.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_static_type_properties_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/static-type-properties.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/static-type-properties.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/static-type-properties.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_typed_object_arrow_parameters_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/typed-object-arrow-parameters.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/typed-object-arrow-parameters.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/typed-object-arrow-parameters.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_generic_call_signatures_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/generic-call-signatures.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/generic-call-signatures.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/generic-call-signatures.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_template_literal_types_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/template-literal-types.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/template-literal-types.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/template-literal-types.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
    assert_syntax_nodes(
        Language::typescript(),
        "type Self = `${this}`;",
        &[
            ("template_literal_type", "`${this}`"),
            ("template_type_substitution", "${this}"),
            ("type", "this"),
        ],
        &[],
    );
}

#[test]
fn typescript_construct_signatures_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/construct-signatures.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/construct-signatures.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/construct-signatures.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_call_signatures_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/call-signatures.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/call-signatures.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/call-signatures.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_const_enum_declarations_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/const-enum-declarations.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/const-enum-declarations.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/const-enum-declarations.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_grouped_leading_union_types_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/grouped-leading-union-types.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/grouped-leading-union-types.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/grouped-leading-union-types.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_closed_destructured_arrow_lists_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/closed-destructured-arrow-lists.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/closed-destructured-arrow-lists.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/closed-destructured-arrow-lists.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_typed_array_arrow_parameters_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/typed-array-arrow-parameters.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/typed-array-arrow-parameters.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/typed-array-arrow-parameters.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_ambient_variables_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/ambient-variables.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/ambient-variables.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/ambient-variables.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_namespace_type_imports_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/namespace-type-imports.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/namespace-type-imports.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/namespace-type-imports.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_logical_regex_operands_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/logical-regex-operands.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/logical-regex-operands.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/logical-regex-operands.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_logical_assignments_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/logical-assignments.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/logical-assignments.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/logical-assignments.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_argument_lists_reject_empty_arguments() {
    let source = concat!(
        "const plain = fn(first, second,); ",
        "const nested = fn(inner(first,), second); ",
        "fn(first,); ",
        "const optional = fn?.(first,); ",
        "const construct = new Factory(first,); ",
        "@decorate(first,) class Decorated extends Base { constructor() { super(first,); } } ",
        "const spread = fn(first, ...rest,); ",
        "const template = `${fn(first,)}`;",
    );
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            ("arguments", "(first, second,)"),
            ("trailing_argument_list", "first, second,"),
            ("argument_list", "first, second"),
            ("argument_list", "first"),
            ("argument", "second"),
            ("trailing_argument_list", "first,"),
            ("argument_list", "inner(first,), second"),
            ("trailing_argument_list", "first, ...rest,"),
            ("argument_list", "first, ...rest"),
            ("spread_element", "...rest"),
            ("decorator", "@decorate(first,)"),
            ("template_substitution", "${fn(first,)}"),
        ],
        &[
            "fn(first,,);",
            "fn(first,, second);",
            "fn(first,,,);",
            "fn(,first);",
            "const value = fn(first,,);",
            "const value = fn(inner(first,,), second);",
            "const value = fn?.(first,,);",
            "const value = new Factory(first,,);",
            "@decorate(first,,) class Invalid {}",
            "class Invalid extends Base { constructor() { super(first,,); } }",
            "const value = fn(first, ...rest,,);",
            "const value = `${fn(first,,)}`;",
        ],
    );
}

#[test]
fn typescript_is_property_names_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/is-property-names.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/is-property-names.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/is-property-names.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_generic_interface_methods_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/generic-interface-methods.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/generic-interface-methods.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/generic-interface-methods.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_static_object_properties_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/static-object-properties.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/static-object-properties.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/static-object-properties.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_default_export_expressions_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/default-export-expressions.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/default-export-expressions.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/default-export-expressions.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_constructor_types_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/constructor-types.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/constructor-types.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/constructor-types.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_class_expression_arrow_bodies_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/class-expression-arrow-bodies.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/class-expression-arrow-bodies.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/class-expression-arrow-bodies.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_later_object_arrow_bindings_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/later-object-arrow-bindings.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/later-object-arrow-bindings.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/later-object-arrow-bindings.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_grouped_type_queries_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/grouped-type-queries.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/grouped-type-queries.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/grouped-type-queries.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_satisfies_expressions_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/satisfies-expressions.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/satisfies-expressions.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/satisfies-expressions.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_untyped_class_fields_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/untyped-class-fields.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/untyped-class-fields.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/untyped-class-fields.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_infer_types_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/infer-types.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/infer-types.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/infer-types.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_class_and_leading_assertions_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/class-and-leading-assertions.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/class-and-leading-assertions.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/class-and-leading-assertions.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_async_closed_arrow_heads_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/async-closed-arrow-heads.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/async-closed-arrow-heads.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/async-closed-arrow-heads.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_tuple_assertions_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/tuple-assertions.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/tuple-assertions.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/tuple-assertions.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_inline_type_exports_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/inline-type-exports.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/inline-type-exports.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/inline-type-exports.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_binary_and_octal_numbers_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/binary-and-octal-numbers.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/binary-and-octal-numbers.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/binary-and-octal-numbers.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_parenthesized_constructors_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/parenthesized-constructors.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/parenthesized-constructors.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/parenthesized-constructors.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_async_iteration_and_exponents_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/async-iteration-and-exponents.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/async-iteration-and-exponents.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/async-iteration-and-exponents.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_assertion_predicates_keep_line_boundaries() {
    let language = Language::typescript();
    for separator in [" ", "\t", " /* same line */ "] {
        let source =
            format!("function check(value: unknown): asserts{separator}value is Item {{}}");
        let tree = Parser::new(language).parse(&source).unwrap();
        assert!(!tree.root().has_error(), "rejected {source:?}");
        assert_tree(&tree);
    }
    for separator in [
        "\n",
        "\r",
        "\r\n",
        "\u{2028}",
        "\u{2029}",
        " /*\n*/ ",
        " /*\r\n*/ ",
        " /*\u{2028}*/ ",
        " /*\u{2029}*/ ",
        " // comment\n",
    ] {
        let source =
            format!("function check(value: unknown): asserts{separator}value is Item {{}}");
        let tree = Parser::new(language).parse(&source).unwrap();
        assert!(tree.root().has_error(), "accepted {source:?}");
        assert_tree(&tree);
    }
}

#[test]
fn typescript_assertion_return_predicates_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/assertion-return-predicates.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/assertion-return-predicates.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/assertion-return-predicates.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_object_accessors_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/object-accessors.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/object-accessors.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/object-accessors.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_indexed_constructors_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/indexed-constructors.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/indexed-constructors.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/indexed-constructors.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_type_query_assertions_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/type-query-assertions.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/type-query-assertions.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/type-query-assertions.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_object_generators_and_class_heritage_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/object-generators-and-class-heritage.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/object-generators-and-class-heritage.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/object-generators-and-class-heritage.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_class_fields_and_async_generic_arrows_keep_nodes() {
    let source = include_str!(
        "../../../grammars/typescript/corpus/class-fields-and-async-generic-arrows.ts"
    );
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/class-fields-and-async-generic-arrows.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/class-fields-and-async-generic-arrows.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_function_assertions_and_named_tuples_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/function-assertions-and-named-tuples.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/function-assertions-and-named-tuples.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/function-assertions-and-named-tuples.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_literals_and_member_signatures_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/literals-and-member-signatures.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/literals-and-member-signatures.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/literals-and-member-signatures.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_hex_literals_keep_complete_tokens_in_operand_modes() {
    let language = Language::typescript();
    for value in 0..=255u8 {
        for literal in [
            format!("0x{value:02x}"),
            format!("0X{value:02X}"),
            format!("0x{:x}_{:x}", value >> 4, value & 15),
        ] {
            let source = format!(
                "const value = {literal}; const list = [{literal}]; use({literal}); const text = `value ${{{literal}}}`;"
            );
            let tree = Parser::new(language).parse(&source).unwrap();
            assert_eq!(tree.statistics().errors, 0, "{source}: {}", tree.sexp());
            assert_eq!(
                tree.nodes()
                    .iter()
                    .filter(|node| {
                        language.symbol_name(node.symbol) == Some("number")
                            && source[node.start_byte as usize..node.end_byte as usize] == literal
                    })
                    .count(),
                4,
                "{source}"
            );
            assert_tree(&tree);
        }
    }
}

#[test]
fn typescript_switch_delete_and_tagged_templates_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/switch-delete-and-tagged-templates.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/switch-delete-and-tagged-templates.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/switch-delete-and-tagged-templates.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_tagged_template_edits_keep_modes_and_nodes() {
    let language = Language::typescript();
    let mut parser = Parser::new(language);
    for source in [
        r"const value = tag`text ${name / count}` / scale;",
        r"const value = tag`outer ${other`inner ${name}`} end` / scale;",
        r"const value = tag`text ${/^x[}/]$/.test(name)}` / scale;",
    ] {
        let tree = parser.parse(source).unwrap();
        assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
        assert_tree(&tree);
        for offset in 0..=source.len() {
            let end = (offset + 1).min(source.len());
            for replacement in ["", "`", "$", "{", "}", "/", "\\", "[", "]", "+", "\n"] {
                parser.parse(source).unwrap();
                let mut changed = source.to_owned();
                changed.replace_range(offset..end, replacement);
                let reused = parser
                    .reparse(
                        &changed,
                        Edit {
                            start_byte: offset as u32,
                            old_end_byte: end as u32,
                            new_end_byte: (offset + replacement.len()) as u32,
                        },
                    )
                    .unwrap();
                let fresh = Parser::new(language).parse(&changed).unwrap();
                assert_eq!(reused.nodes(), fresh.nodes(), "{offset} {replacement:?}");
                assert_eq!(reused.statistics().errors, fresh.statistics().errors);
                assert_tree(&reused);
            }
        }
    }
}

#[test]
fn typescript_control_members_and_return_regex_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/control-members-and-return-regex.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/control-members-and-return-regex.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/control-members-and-return-regex.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_tuple_types_and_final_index_signatures_keep_nodes() {
    let source = include_str!(
        "../../../grammars/typescript/corpus/tuple-types-and-final-index-signatures.ts"
    );
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/tuple-types-and-final-index-signatures.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/tuple-types-and-final-index-signatures.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_operand_regex_and_quoted_type_keys_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/operand-regex-and-quoted-type-keys.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/operand-regex-and-quoted-type-keys.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/operand-regex-and-quoted-type-keys.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_ambient_classes_and_generic_function_types_keep_nodes() {
    let source = include_str!(
        "../../../grammars/typescript/corpus/ambient-classes-and-generic-function-types.ts"
    );
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/ambient-classes-and-generic-function-types.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/ambient-classes-and-generic-function-types.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_type_operators_and_parenthesized_intersections_keep_nodes() {
    let source = include_str!(
        "../../../grammars/typescript/corpus/type-operators-and-parenthesized-intersections.ts"
    );
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/type-operators-and-parenthesized-intersections.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/type-operators-and-parenthesized-intersections.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_array_arrow_patterns_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/array-arrow-patterns.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/array-arrow-patterns.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/array-arrow-patterns.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_readonly_types_and_member_modifiers_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/readonly-and-member-modifiers.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/readonly-and-member-modifiers.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/readonly-and-member-modifiers.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_anchored_regex_and_nullish_assignments_keep_nodes() {
    let source = include_str!(
        "../../../grammars/typescript/corpus/anchored-regex-and-nullish-assignment.ts"
    );
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/anchored-regex-and-nullish-assignment.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/anchored-regex-and-nullish-assignment.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_operand_regex_edits_restore_default_modes() {
    let language = Language::typescript();
    let mut parser = Parser::new(language);
    for source in [
        r"const value = /a[}/]b\/c/gi.test(name) / 2;",
        r"consume(/* before */ /=x/, /^y$/, total / count);",
        r"const value = `outer ${/^x$/.test(name)} ${`inner ${name}`} end` / 2;",
        r"function sample() { return /* before */ /a[}/]b\/c/gi.test(name) / 2; }",
    ] {
        let tree = parser.parse(source).unwrap();
        assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
        assert_tree(&tree);
        for offset in 0..=source.len() {
            let end = (offset + 1).min(source.len());
            for replacement in ["", "/", "=", "^", "[", "]", "\\", "{", "}", "`", "\n"] {
                parser.parse(source).unwrap();
                let mut changed = source.to_owned();
                changed.replace_range(offset..end, replacement);
                let reused = parser
                    .reparse(
                        &changed,
                        Edit {
                            start_byte: offset as u32,
                            old_end_byte: end as u32,
                            new_end_byte: (offset + replacement.len()) as u32,
                        },
                    )
                    .unwrap();
                let fresh = Parser::new(language).parse(&changed).unwrap();
                assert_eq!(reused.nodes(), fresh.nodes(), "{offset} {replacement:?}");
                assert_eq!(reused.statistics().errors, fresh.statistics().errors);
                assert_tree(&reused);
            }
        }
    }
}

#[test]
fn typescript_regex_edits_restore_template_modes() {
    let language = Language::typescript();
    let source = r"const value = `outer ${/^a[}/]b{1}\/c$/gi.test(name)} ${`inner ${name}`} end`;";
    let mut parser = Parser::new(language);
    let tree = parser.parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    assert_tree(&tree);
    for offset in 0..=source.len() {
        let end = (offset + 1).min(source.len());
        for replacement in ["", "/", "^", "[", "]", "\\", "{", "}", "`", "\n"] {
            parser.parse(source).unwrap();
            let mut changed = source.to_owned();
            changed.replace_range(offset..end, replacement);
            let reused = parser
                .reparse(
                    &changed,
                    Edit {
                        start_byte: offset as u32,
                        old_end_byte: end as u32,
                        new_end_byte: (offset + replacement.len()) as u32,
                    },
                )
                .unwrap();
            let fresh = Parser::new(language).parse(&changed).unwrap();
            assert_eq!(reused.nodes(), fresh.nodes(), "{offset} {replacement:?}");
            assert_eq!(reused.statistics().errors, fresh.statistics().errors);
            assert_tree(&reused);
        }
    }
}

#[test]
fn typescript_indexed_assertions_and_computed_methods_keep_nodes() {
    let source = include_str!(
        "../../../grammars/typescript/corpus/indexed-assertions-and-computed-methods.ts"
    );
    let rejected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/indexed-assertions-and-computed-methods.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            ("type_assertion", "Parameters<Instance['register']>[0]"),
            ("type_assertion", "Parameters<Instance['register']>"),
            ("type_arguments", "<Instance['register']>"),
            ("type", "Instance['register']"),
            ("type_postfix", "Instance['register']"),
            ("type", "0"),
            ("type_assertion", "RecordType['key'][0][]"),
            ("type_assertion", "RecordType['key'][0]"),
            ("type_assertion", "RecordType['key']"),
            ("type_assertion", "RecordType"),
            ("assertion_union", "First['key'] | Second[0] & Marker"),
            ("assertion_intersection", "Second[0] & Marker"),
            ("computed_property", "[QUERY_VALUE]"),
            ("computed_property", "[keys.route]"),
            ("decorator", "@Get()"),
            ("decorator", "@Route('path')"),
            ("decorator", "@Query('test')"),
            ("parenthesized_identifier", "(value)"),
            ("conditional_expression", "ready ? (value) : other"),
        ],
        &rejected,
    );
}

#[test]
fn typescript_void_unary_keeps_expression_and_type_wrappers() {
    let source = include_str!("../../../grammars/typescript/corpus/void-unary.ts");
    let expected: Vec<_> = include_str!("../../../grammars/typescript/corpus/void-unary.nodes.tsv")
        .lines()
        .map(|line| line.split_once('\t').unwrap())
        .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/void-unary.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &rejected);
}

#[test]
fn typescript_arrow_templates_imports_and_literal_assertions_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/arrow-template-imports.ts");
    let rejected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/arrow-template-imports.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            ("arrow_function", "() => `v${version}`"),
            ("arrow_body", "`v${version}`"),
            ("statement_assignment", "`v${version}`"),
            ("statement_logical_or", "`v${version}`"),
            ("statement_logical_and", "`v${version}`"),
            ("statement_equality", "`v${version}`"),
            ("statement_compare", "`v${version}`"),
            ("statement_relational", "`v${version}`"),
            ("statement_additive", "`v${version}`"),
            ("statement_multiply", "`v${version}`"),
            ("statement_unary", "`v${version}`"),
            ("statement_postfix_expression", "`v${version}`"),
            ("statement_primary", "`v${version}`"),
            ("template_string", "`v${version}`"),
            ("template_parts", "v${version}"),
            ("template_substitution", "${version}"),
            ("arrow_function", "async value => `${value}-g`"),
            ("arrow_body", "import('module')"),
            ("statement_assignment", "import('module')"),
            ("statement_primary", "import('module')"),
            ("dynamic_import_expression", "import('module')"),
            ("dynamic_import_expression", "import(value)"),
            (
                "dynamic_import_expression",
                "import('module', { with: { type: 'json' } })",
            ),
            ("import_options", ", { with: { type: 'json' } }"),
            ("type_assertion", "'GET'"),
            ("type_assertion", "'POST'"),
            ("type_assertion", "'shape'"),
            ("assertion_target", "'GET'"),
            ("assertion_intersection", "'GET'"),
            ("assertion_union", "'GET' | 'POST' & Marker"),
            ("assertion_intersection", "'POST' & Marker"),
            ("arrow_body", "value as 'GET'"),
        ],
        &rejected,
    );
}

#[test]
fn typescript_definite_assignments_generic_arrows_and_intersections_keep_nodes() {
    let source =
        include_str!("../../../grammars/typescript/corpus/definite-generic-intersections.ts");
    let expected: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/definite-generic-intersections.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let malformed: Vec<_> = include_str!(
        "../../../grammars/typescript/corpus/definite-generic-intersections.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &malformed);
}

#[test]
fn typescript_async_arrows_and_union_assertions_keep_all_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/async-union-assertions.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/async-union-assertions.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let malformed: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/async-union-assertions.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &malformed);
}

#[test]
fn typescript_shorthand_object_arrows_keep_strict_cover_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/shorthand-object-arrows.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/shorthand-object-arrows.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let malformed: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/shorthand-object-arrows.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &malformed);
}

#[test]
fn typescript_chained_assertions_keep_all_assertion_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/chained-assertions.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/chained-assertions.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let malformed: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/chained-assertions.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &malformed);
}

#[test]
fn typescript_class_accessors_keep_contextual_names_and_parameter_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/class-accessors.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/class-accessors.nodes.tsv")
            .lines()
            .skip(1)
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let malformed: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/class-accessors.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &malformed);
}

#[test]
fn typescript_untyped_rest_arrows_keep_strict_parameter_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/rest-arrows.ts");
    let expected: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/rest-arrows.nodes.tsv")
            .lines()
            .skip(1)
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let malformed: Vec<_> =
        include_str!("../../../grammars/typescript/corpus/rest-arrows.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::typescript(), source, &expected, &malformed);
}

#[test]
fn typescript_typed_rest_arrows_keep_parameter_and_body_nodes() {
    let source = "const forward = (...args: unknown[]) => invoke(...args); \
        const mixed = (first: string, ...args: unknown[]) => invoke(first, ...args); \
        logger.log(class {}); \
        const Logger = (class { log(message: string) { return message; } });";
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            ("typed_arrow_parameter", "...args: unknown[]"),
            ("type", "unknown[]"),
            ("spread_element", "...args"),
            ("arrow_function", "(...args: unknown[]) => invoke(...args)"),
            (
                "arrow_function",
                "(first: string, ...args: unknown[]) => invoke(first, ...args)",
            ),
            ("class_expression", "class {}"),
            (
                "class_expression",
                "class { log(message: string) { return message; } }",
            ),
            ("parameter", "message: string"),
            ("return_statement", "return message;"),
        ],
        &[
            "const invalid = (...args:) => invoke(args);",
            "const invalid = (...: unknown[]) => invoke();",
            "const invalid = (..args: unknown[]) => invoke(args);",
            "logger.log(class { log( });",
            "const invalid = class;",
        ],
    );
}

#[test]
fn typescript_try_statements_and_numeric_separators_keep_nodes() {
    let source = "async function work() { \
        try { await load(1_000); } catch (error) { report(error); } finally { release(); } \
        try { load(); } catch {} try { load(); } finally {} \
        const options = { try: 1, catch: 2, finally: 3 }; options.catch; } \
        interface Filter { catch(error: Error): void; } \
        class FilterImpl { catch(error: Error) { report(error); } }";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        (
            "try_statement",
            "try { await load(1_000); } catch (error) { report(error); } finally { release(); }",
        ),
        ("catch_clause", "catch (error) { report(error); }"),
        ("catch_clause", "catch {}"),
        ("finally_clause", "finally { release(); }"),
        ("number", "1_000"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "try { load(); }",
        "try {} catch () {}",
        "try {} finally",
        "let n = 1__000;",
        "let n = 1000_;",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn rust_macro_rules_and_const_functions_keep_structural_nodes() {
    let source = "macro_rules! route_method { \
        ($(#[$meta:meta])* $name:ident, $method:ident) => { \
            $(#[$meta])* fn $name() { let _ = $method; } \
        }; \
        ($($value:expr),+) => { [$($value),+] } \
        } \
        pub const fn empty_response() -> Option<()> { None } \
        fn nested() { const fn count() -> i32 { 1 } count() }";
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("macro_metavariable", "$meta:meta"),
            ("macro_metavariable", "$name:ident"),
            ("macro_matcher_repetition", "$(#[$meta:meta])*"),
            ("macro_transcriber_repetition", "$(#[$meta])*"),
            ("macro_substitution", "$method"),
            ("macro_matcher_repetition", "$($value:expr),+"),
            ("macro_transcriber_repetition", "$($value),+"),
            (
                "const_function",
                "fn empty_response() -> Option<()> { None }",
            ),
            ("const_function", "fn count() -> i32 { 1 }"),
        ],
        &[
            "macro_rules! bad { ($name:) => {}; }",
            "macro_rules! bad { ($name:ident) {}; }",
            "macro_rules! bad { ($[$name:ident]*) => {}; }",
            "macro_rules! bad { () => {}, () => {} }",
            "const fn bad( {}",
        ],
    );
}

#[test]
fn rust_trait_where_signatures_and_async_block_returns_keep_nodes() {
    let source = "trait Executor { fn execute<Fut>(&self, future: Fut) -> Option<Fut> where Fut: Future, Fut::Output: Clone; } \
        fn outer() { async fn handler(_: i32) -> Option<()> { None } }";
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            (
                "trait_method",
                "fn execute<Fut>(&self, future: Fut) -> Option<Fut> where Fut: Future, Fut::Output: Clone;",
            ),
            ("where_predicate", "Fut: Future"),
            ("where_predicate", "Fut::Output: Clone"),
            (
                "block_function_item",
                "async fn handler(_: i32) -> Option<()> { None }",
            ),
            ("type_arguments", "<Fut>"),
        ],
        &[
            "trait Bad { fn execute<T>() -> T where; }",
            "trait Bad { fn execute<T>() -> T where T:; }",
            "fn outer() { async fn bad() -> {} }",
        ],
    );
}

#[test]
fn typescript_runtime_bindings_and_keyword_properties_keep_nodes() {
    let source = "class Server { listen({ halfClosed = true } = {}): void {} } \
        class Injector { resolve({ token }: InstanceWrapper<T>): void {} } \
        function pairs([first, , last = fallback]: Pair) { return first; } \
        const pluginName = Symbol.for('plugin-meta'); type Callback = (value: string) => void;";
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            ("runtime_parameter", "{ halfClosed = true } = {}"),
            ("object_binding_pattern", "{ halfClosed = true }"),
            ("binding_property", "halfClosed = true"),
            ("runtime_parameter", "{ token }: InstanceWrapper<T>"),
            ("object_binding_pattern", "{ token }"),
            ("runtime_parameter", "[first, , last = fallback]: Pair"),
            ("array_binding_pattern", "[first, , last = fallback]"),
            ("call_expression", "Symbol.for('plugin-meta')"),
            ("function_type", "(value: string) => void"),
        ],
        &[
            "class Bad { listen({ token }:): void {} }",
            "class Bad { listen({ token } = ): void {} }",
            "function bad([first, ...rest, last]) {}",
            "const invalid = (left + right) => left;",
            "const for = 1;",
        ],
    );
}

#[test]
fn typescript_default_arrows_keep_shared_assignment_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/default-arrows.ts");
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            ("arrow_function", "(index = 0) => index"),
            ("arrow_function", "(left = 0, right = 1) => left + right"),
            ("arrow_function", "(left, right = 1) => left + right"),
            (
                "arrow_function",
                "(left: number, right = 1) => left + right",
            ),
            ("arrow_function", "(value = ready ? 1 : 2) => value"),
            ("identifier_assignment", "index = 0"),
            ("identifier_assignment", "right = 1"),
            ("parenthesized_default_assignment", "(value = 0)"),
            ("parenthesized_postfix_expression", "obj.index"),
            ("parenthesized_postfix_expression", "items[0]"),
        ],
        &[
            "const invalid = (obj.index = 0) => 1;",
            "const invalid = (items[0] = 1) => 1;",
            "const invalid = (left + right) => 1;",
            "const invalid = (index = ) => 1;",
            "const invalid = (index += 1) => 1;",
        ],
    );
}

#[test]
fn typescript_qualified_constructors_keep_name_and_argument_nodes() {
    let source = "const bare = new Socket(); const simple = new api.Socket(value); \
        const deep = new api.transport.Socket(); const typed = new api.Socket<Item>(); \
        const chained = (new api.Socket()).connect(); new api.Socket();";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for text in ["Socket", "api.Socket", "api.transport.Socket"] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some("qualified_name")
                    && &source[node.start_byte as usize..node.end_byte as usize] == text
            }),
            "missing constructor name {text}"
        );
    }
    for text in [
        "new Socket()",
        "new api.Socket(value)",
        "new api.transport.Socket()",
        "new api.Socket<Item>()",
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some("primary_expression")
                    && &source[node.start_byte as usize..node.end_byte as usize] == text
            }),
            "missing constructor expression {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "const x = new api.();",
        "new api.Socket(;",
        "const x = new api.<Item>();",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn rust_match_scrutinees_patterns_and_separators_keep_nodes() {
    let source = "fn inspect(value: Value) { \
        let closure = |_: Value, _: Value| 0; \
        let inferred = load::<_>(); _ = inferred; \
        let single = match value { State::Ready => 1 }; \
        let empty = match value {}; \
        let result = match value.inner().project() { \
            State::Ready { code: 1, .. } if ready => 1, \
            State::Pending => 2, _ => 0 }; \
    }";
    let language = Language::rust();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("match_expression", "match value { State::Ready => 1 }"),
        ("match_expression", "match value {}"),
        ("match_arm", "State::Ready { code: 1, .. } if ready => 1"),
        ("struct_pattern", "State::Ready { code: 1, .. }"),
        ("struct_pattern_field", "code: 1"),
        ("struct_pattern_rest", ".."),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "fn bad() { let result = match value { First => 1 Second => 2 }; }",
        "fn bad() { let result = match value { , }; }",
        "fn bad() { let result = match value { State { .., field } => 1 }; }",
        "fn bad() { let result = match value { State { .., .. } => 1 }; }",
        "fn bad() { let result = match value { State if => 1 }; }",
        "fn bad() { let result = match value { State => }; }",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn php_trait_adaptations_and_nullsafe_access_keep_nodes() {
    let source = "<?php trait Combined { use First, Second { \
        First::load insteadof Second, Third; \
        First::load as protected loadFirst; \
        First::load as private; load as public loadPublic; \
        load as private; } } \
        trait Empty { use First {} } \
        $value = $object?->load(); $dynamic = $object?->$method(); \
        $property = $object?->{$name}; \
        $created = new \\Vendor\\Package\\Value(); $root = new \\Value;";
    let language = Language::php();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("trait_adaptation", "First::load insteadof Second, Third;"),
        ("trait_adaptation", "First::load as protected loadFirst;"),
        ("trait_adaptation", "First::load as private;"),
        ("trait_adaptation", "load as private;"),
        ("trait_use", "use First {}"),
        ("nullsafe_member_access", "$object?->load"),
        ("nullsafe_member_access", "$object?->$method"),
        ("nullsafe_member_access", "$object?->{$name}"),
        ("qualified_object_creation", "new \\Vendor\\Package\\Value"),
        ("qualified_object_creation", "new \\Value"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "<?php trait Bad { use First { load insteadof Second; } }",
        "<?php trait Bad { use First { First::load insteadof; } }",
        "<?php trait Bad { use First { First::load insteadof Second,, Third; } }",
        "<?php trait Bad { use First { load as; } }",
        "<?php $value = $object?->;",
        "<?php $value = new \\;",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn php_nested_assignments_keep_native_prefix_and_binary_grouping() {
    let source = "<?php if (!$value = lookup()) { $value = null; } \
        $guarded = $ready && $value = lookup(); \
        $copied = clone $value = lookup(); \
        $cast = (string) $value = lookup(); \
        $suppressed = @$value = lookup(); \
        $sum = 1 + $value = lookup(); \
        $buffer .= 'next'; $count *= 2; $count /= 2; $count %= 2; \
        $object = (object) ['value' => $value]; \
        $fallback = $value ?? $value = lookup(); \
        $short = $value ?: $value = lookup();";
    let language = Language::php();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("assigned_operand", "$value = lookup()"),
        ("assignment_logical_not_expression", "!$value = lookup()"),
        (
            "assignment_logical_and_expression",
            "$ready && $value = lookup()",
        ),
        ("assignment_unary_expression", "clone $value = lookup()"),
        ("assignment_unary_expression", "(string) $value = lookup()"),
        ("assignment_unary_expression", "@$value = lookup()"),
        ("assignment_additive_expression", "1 + $value = lookup()"),
        ("assigned_operand", "$buffer .= 'next'"),
        ("assigned_operand", "$count *= 2"),
        ("unary_expression", "(object) ['value' => $value]"),
        ("assignment_expression", "$value ?? $value = lookup()"),
        ("assignment_expression", "$value ?: $value = lookup()"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "<?php if (!$value =) {}",
        "<?php $ready && $value =;",
        "<?php clone $value =;",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn php_float_types_reference_loops_and_includes_keep_nodes() {
    let source = include_str!("../../../grammars/php/corpus/literals-and-includes.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("float", ".1"),
            ("float", "1."),
            ("float", "1e3"),
            ("float", "1.2E+3"),
            ("float", ".5e-2"),
            ("float", "1.e3"),
            ("float", "1_000.5_0e+1_0"),
            ("integer", "100_000"),
            ("integer", "0xC2"),
            ("integer", "0xCA_FE"),
            ("integer", "0b10_01"),
            ("integer", "0o7_1"),
            ("type", "int|false"),
            ("atomic_type", "false"),
            ("atomic_type", "true"),
            (
                "statement_node",
                "foreach ($items as &$value) {\n    $value = .1;\n}",
            ),
            (
                "statement_node",
                "foreach ($items as $key => &$value) {\n    $value = $key;\n}",
            ),
            ("include_expression", "include 'one.php'"),
            ("include_expression", "include_once __DIR__ . '/two.php'"),
            ("include_expression", "require ('three.php')"),
            ("include_expression", "require_once $path"),
            ("additive_expression", "__DIR__ . '/two.php'"),
            ("yield_statement", "yield;"),
            ("yield_statement", "yield new Value();"),
            ("yield_statement", "yield 'key' => $items[0];"),
            ("yield_statement", "yield from $items;"),
            ("equality_expression", "$left <=> $right"),
            ("equality_expression", "$left < $middle <=> $right"),
            ("comparison_expression", "$left < $middle"),
            (
                "assignment_equality_expression",
                "$left <=> $value = lookup()",
            ),
        ],
        &[
            "<?php $value = .;",
            "<?php $value = 1e;",
            "<?php $value = 1.e+;",
            "<?php $value = 1__000;",
            "<?php $value = 1000_;",
            "<?php $value = 0x_FF;",
            "<?php $value = 0b102;",
            "<?php $value = 0o8;",
            "<?php include;",
            "<?php require_once ();",
            "<?php foreach ($items as &) {}",
            "<?php foreach ($items as &$key => $value) {}",
            "<?php function invalid(): false| {}",
            "<?php function invalid() { yield => $value; }",
            "<?php function invalid() { yield $key =>; }",
            "<?php function invalid() { yield from; }",
        ],
    );
}

#[test]
fn php_contextual_names_reference_parameters_and_increment_targets_keep_nodes() {
    let source = include_str!("../../../grammars/php/corpus/context-and-references.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("primary_expression", "$function"),
            ("primary_expression", "$abstract"),
            ("primary_expression", "$fn"),
            ("postfix_expression", "$object->namespace"),
            ("parameter", "&$result"),
            ("parameter", "int &$value = 1"),
            ("parameter", "&...$rest"),
            ("increment_expression", "$object->count++"),
            ("increment_expression", "--$object->count"),
            ("increment_expression", "ContextNames::$instances++"),
            ("increment_expression", "static::$instances--"),
            ("increment_expression", "$items[0]++"),
            ("increment_expression", "++ $object->{$name}"),
            ("increment_expression", "$object->$name--"),
            ("increment_target", "$object->count"),
        ],
        &[
            "<?php ++call();",
            "<?php $object->++;",
            "<?php $object?->count++;",
            "<?php $items[]++;",
            "<?php function invalid(&$value =) {}",
            "<?php function invalid(&...$values = []) {}",
        ],
    );
}

#[test]
fn php_qualified_types_arrows_and_loops_keep_trees() {
    let source = "<?php class Example { public ?\\Value $item; public function new() {} } \
        $test = $value instanceof \\UnitEnum; \
        $callback = static fn (\\Value $item): ?\\Value => $item; \
        $object->$method($value); for (;;) { $value = 1; } \
        do { $index--; } while ($index > 0); \
        try {} catch (\\RuntimeException $error) {}";
    let language = Language::php();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("type", "?\\Value"),
        ("instanceof_expression", "$value instanceof \\UnitEnum"),
        (
            "assignment_expression",
            "static fn (\\Value $item): ?\\Value => $item",
        ),
        ("postfix_expression", "$object->$method($value)"),
        ("statement_node", "for (;;) { $value = 1; }"),
        ("statement_node", "do { $index--; } while ($index > 0);"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "<?php $value = $value instanceof \\;",
        "<?php $callback = static fn ($value): => $value;",
        "<?php $object->$($value);",
        "<?php for (; ;) {",
        "<?php do {} while ();",
        "<?php do {} while ($value)",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn php_dynamic_types_readonly_parameters_and_switch_keep_nodes() {
    let source = include_str!("../../../grammars/php/corpus/dynamic-types-and-switch.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("parameter", "public readonly int $userId"),
            ("parameter", "readonly protected string $name = 'guest'"),
            ("parameter", "private readonly ?array $options = null"),
            ("instanceof_expression", "$value instanceof $type"),
            ("logical_not_expression", "!$value instanceof $type"),
            ("instanceof_expression", "$value instanceof static"),
            ("loop_control_statement", "continue 2;"),
            ("loop_control_statement", "break (2);"),
            ("loop_control_statement", "break;"),
            ("loop_control_statement", "continue;"),
            ("switch_case", "case 0:"),
            ("switch_case", "case 1;\n                continue 2;"),
            (
                "switch_case",
                "default:\n                        break (2);",
            ),
            (
                "switch_statement",
                "switch ($value + 1) {\n                    default:\n                        break (2);\n                }",
            ),
            ("postfix_expression", "$object->switch()"),
        ],
        &[
            "<?php $value instanceof $;",
            "<?php $value instanceof;",
            "<?php class Invalid { function __construct(public readonly readonly int $value) {} }",
            "<?php switch ($value) { case: break; }",
            "<?php switch ($value) { case 1 break; }",
            "<?php switch ($value) { default break; }",
            "<?php while ($ready) { break (); }",
            "<?php while ($ready) { continue 2 }",
        ],
    );
}

#[test]
fn php_bitwise_layers_static_locals_and_dynamic_new_keep_nodes() {
    let source = include_str!("../../../grammars/php/corpus/bitwise-and-locals.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("equality_expression", "4 == 5"),
            ("bitwise_and_expression", "3 & 4 == 5"),
            ("bitwise_xor_expression", "2 ^ 3 & 4 == 5"),
            ("bitwise_or_expression", "1 | 2 ^ 3 & 4 == 5"),
            ("logical_and_expression", "1 | 2 ^ 3 & 4 == 5 && 6"),
            ("static_local_declaration", "static $count = 1, $cache;"),
            ("static_variable", "$count = 1"),
            ("static_variable", "$cache"),
            ("assignment_operator", "|="),
            ("assignment_operator", "&="),
            ("assignment_operator", "^="),
            (
                "assignment_bitwise_and_expression",
                "$mask & $value = load()",
            ),
            (
                "assignment_bitwise_xor_expression",
                "$mask ^ $value |= load()",
            ),
            ("dynamic_object_creation", "new ($factory->className())"),
            (
                "postfix_expression",
                "new ($factory->className())($argument)",
            ),
            (
                "postfix_expression",
                "(new ($factory->className()))->build()",
            ),
        ],
        &[
            "<?php $flags |=;",
            "<?php $flags &=;",
            "<?php $flags ^=;",
            "<?php $value = $left ^;",
            "<?php $value = $left &;",
            "<?php function invalid() { static $value =; }",
            "<?php function invalid() { static $value,; }",
            "<?php function invalid() { static; }",
            "<?php $created = new ();",
            "<?php $created = new ($factory->className();",
        ],
    );
}

#[test]
fn php_leading_omissions_and_references_keep_assignment_nodes() {
    let source = include_str!("../../../grammars/php/corpus/omitted-assignments.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("leading_omitted_pattern", "[, $text]"),
            ("leading_omitted_pattern", "[, , $caller,]"),
            ("leading_omitted_pattern", "[, $first, $second]"),
            ("leading_omitted_assignment", "[, $text] = $rendered"),
            ("reference_assignment", "$original = &$array"),
            ("reference_assignment", "$member = &$object->value"),
            ("reference_assignment", "$indexed = &$items[0]"),
            ("reference_assignment", "$left = &$array"),
            ("increment_target", "$object->value"),
        ],
        &[
            "<?php [,] = $value;",
            "<?php [,,] = $value;",
            "<?php [, $key => $value] = $source;",
            "<?php [, ...$rest] = $source;",
            "<?php $array = [, $value];",
            "<?php $ref = &$object?->value;",
            "<?php $ref = &;",
        ],
    );
}

#[test]
fn rust_conditional_initializers_and_local_impls_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/local-initializers.rs");
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("local_initializer", "if flag { 1 } else { 2 }"),
            ("if_expression", "if flag { 1 } else { 2 }"),
            (
                "local_initializer",
                "if let Some(value) = Some(3) { value } else { 0 }",
            ),
            (
                "impl_item",
                "impl HasOutput for Local {\n        type Output = ();\n    }",
            ),
            ("type_alias", "type Output = ();"),
        ],
        &[
            "fn build() { let value = if ready {} else; }",
            "fn build() { let value = if let = source {} else {}; }",
            "fn build() { impl HasOutput for {} }",
            "fn build() { impl HasOutput for Local { type Output =; } }",
        ],
    );
}

#[test]
fn rust_higher_ranked_references_and_open_ranges_keep_nodes() {
    let source =
        include_str!("../../../grammars/rust/corpus/higher-ranked-references-and-open-ranges.rs");
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("where_predicate", "for<'a> &'a str: PartialEq<T>"),
            ("higher_ranked_reference_type", "&'a str"),
            ("type", "str"),
            ("comparison_expression", "last_split.."),
            ("comparison_expression", "start.."),
            ("condition_comparison_expression", "start.."),
            ("condition_comparison_expression", "start + 1.."),
            ("comparison_expression", "start..=start + 1"),
        ],
        &[
            "fn invalid<T>() where for<'a> &'a: PartialEq<T> {}",
            "fn invalid<T>() where for<'a> &'a str: {}",
            "fn invalid() { let value = start..=; }",
            "fn invalid() { let value = start...; }",
            "fn invalid() { let value = start..==end; }",
        ],
    );
}

#[test]
fn rust_type_projections_and_integer_separators_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/type-projections-and-integers.rs");
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("qualified_type", "<L as Listener>::Io"),
            ("qualified_type", "<L as Listener>::Addr"),
            ("type", "<L as Listener>::Io"),
            ("type", "&'a <L as Listener>::Io"),
            ("function_pointer_type", "fn() -> <Socket as Listener>::Io"),
            ("where_predicate", "<L as Listener>::Io: Send"),
            ("integer", "3_000_000"),
            ("integer", "12_345_678"),
            ("integer", "1__2_"),
            ("comparison_expression", "1_000..=3_000"),
        ],
        &[
            "fn invalid(value: <L as>::Io) {}",
            "fn invalid() -> <L as Listener>:: {}",
            "fn invalid() { let value: <L Listener>::Io = other; }",
            "fn invalid<L>() where <L as Listener>:::Io: Send {}",
        ],
    );
}

#[test]
fn rust_qualified_where_and_attributed_tail_nodes_keep_ranges() {
    let source = include_str!("../../../grammars/rust/corpus/qualified-types.rs");
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            (
                "qualified_type",
                "<M as Service<IncomingStream<'a, L>>>::Future",
            ),
            (
                "where_predicate",
                "for<'a> <M as Service<IncomingStream<'a, L>>>::Future: Send",
            ),
            ("type", "&'a mut EventDataWriter"),
            ("const_item", "const COUNT: usize = 1;"),
            ("statement_attributes", "#[allow(dead_code)]"),
            ("statement_attributes", "#[cfg(test)]"),
            ("statement_primary_expression", "panic!(\"test only\")"),
        ],
        &[
            "fn invalid<M>() where for<> M: Send {}",
            "fn invalid<M>() where <M as>::Future: Send {}",
            "fn invalid<M>() where <M as Service>:::Future: Send {}",
            "fn invalid() { let value: &'a mut = item; }",
            "fn invalid() { #[cfg(test)] }",
            "fn invalid() { #[allow(dead_code)] const VALUE: usize =; }",
        ],
    );
}

#[test]
fn rust_never_static_and_attributed_controls_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/control-items.rs");
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("static_item", "static COUNT: usize = 3;"),
            ("static_item", "static LOCAL: usize = 1;"),
            ("type", "!"),
            (
                "else_if_statement",
                "if millis < 100 {\n        return;\n    }",
            ),
            ("statement_attributes", "#[cfg(unix)]"),
            (
                "if_statement",
                "if LOCAL > 0 {\n        let _enabled = true;\n    }",
            ),
        ],
        &[
            "type Invalid = !usize;",
            "fn invalid() { static COUNT: usize =; }",
            "fn invalid() { #[cfg(test)] if {} }",
            "fn invalid() { if ready {} else if {} }",
            "fn invalid() { if ready {} else if next {} else }",
        ],
    );
}

#[test]
fn typescript_async_generic_methods_and_predicate_types_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/method-types.ts");
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            (
                "class_member",
                "public async loadInstance<T>(wrapper: T): Promise<T> {\n    return wrapper;\n  }",
            ),
            (
                "parenthesized_type",
                "((req: T, next: Function) => Function)",
            ),
            ("function_type", "(req: T, next: Function) => Function"),
            ("type_predicate", "value is RequestMethod"),
            (
                "arrow_function",
                "(value: number): value is RequestMethod => value > 0",
            ),
        ],
        &[
            "class Injector { public async loadInstance<>(wrapper: T): T { return wrapper; } }",
            "class Injector { public async loadInstance<T(wrapper: T): T { return wrapper; } }",
            "type Handler = ((req: T, next: Function) =>);",
            "const check = (value: number): value is => value > 0;",
            "const check = (value: number): is RequestMethod => value > 0;",
        ],
    );
}

#[test]
fn rust_multiline_strings_and_reference_bindings_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/strings-and-patterns.rs");
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("string", "\"first line\nsecond line\""),
            ("string", "\"first line\\\n            second line\""),
            ("struct_pattern_field", "mut listener"),
            ("reference_pattern", "&byte"),
            ("reference_pattern", "&mut value"),
            ("closure_expression", "|&byte| byte"),
        ],
        &[
            "fn invalid() { let value = \"first\rsecond\"; }",
            "fn invalid() { let value = 'a\nb'; }",
            "fn invalid() { let value = b'a\nb'; }",
            "fn invalid() { let value = \"bad\\q\"; }",
            "fn invalid() { let &mut = value; }",
            "fn invalid() { let Listener { mut } = value; }",
        ],
    );
    for source in [
        "fn parse() { let value = \"first\r\nsecond\"; }",
        "fn parse() { let value = \"first\\\r\nsecond\"; }",
        "fn parse() { let value = b\"first\nsecond\"; }",
        "fn parse() { let value = b\"first\\\r\nsecond\"; }",
    ] {
        assert_syntax_nodes(Language::rust(), source, &[], &[]);
    }
}

#[test]
fn rust_unit_patterns_typed_receivers_and_inclusive_ranges_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/patterns-and-receivers.rs");
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("tuple_pattern", "()"),
            ("tuple_struct_pattern", "Either::Right((Ok(()), _))"),
            ("typed_receiver", "mut self: Pin<&mut Self>"),
            ("parameter", "self: Box<Self>"),
            ("comparison_expression", "last_split..=delimiter"),
            ("condition_comparison_expression", "last_split..=delimiter"),
        ],
        &[
            "fn invalid(mut self:) {}",
            "fn invalid(mut self Pin<Self>) {}",
            "fn invalid((): ) {}",
            "fn invalid() { let value = start..=; }",
            "fn invalid() { let value = start..==end; }",
        ],
    );
}

#[test]
fn typescript_generic_assertions_and_optional_keyword_members_keep_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/generic-assertions.ts");
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            ("type_assertion", "Injector<Result>"),
            ("type_arguments", "<Result>"),
            ("parenthesized_relational_expression", "value < limit"),
            ("postfix_expression", "adapter?.type"),
        ],
        &[
            "const value = item as Injector<>;",
            "const value = item as Injector<Result;",
            "const value = (item as Injector<>);",
            "const value = adapter?.;",
            "const value = (object.field) => object;",
        ],
    );
    for source in [
        "value as Injector<Result>;",
        "adapter?.type;",
        "const optional = (adapter?.type);",
        "const relational = (value < limit) === (other >= minimum);",
    ] {
        assert_syntax_nodes(Language::typescript(), source, &[], &[]);
    }
}

#[test]
fn typescript_named_class_expressions_keep_class_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/class-expressions.ts");
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            ("class_expression", "class TestModule {}"),
            ("class_expression", "class CallModule {}"),
            ("class_expression", "class TestClass {}"),
            ("class_expression", "class GroupedModule {}"),
            ("class_expression", "class StatementModule {}"),
            ("class_expression", "class {}"),
            ("class_declaration", "class DeclarationModule {}"),
        ],
        &[
            "const value = class Named;",
            "const value = class Named {;",
            "const value = class Named Other {};",
            "const value = class Named { get field(arg) {} };",
        ],
    );
}

#[test]
fn typescript_declared_fields_keep_modifiers_and_type_nodes() {
    let source = include_str!("../../../grammars/typescript/corpus/assertion-contexts.ts");
    assert_syntax_nodes(
        Language::typescript(),
        source,
        &[
            (
                "class_member",
                "declare protected readonly instance: TInstance;",
            ),
            ("member_modifiers", "protected readonly"),
            ("type", "TInstance"),
            ("call_expression", "context.resolve(1)"),
        ],
        &[
            "class Container { declare protected readonly instance:; }",
            "class Container { declare protected readonly: TInstance; }",
            "class Container { declare instance TInstance; }",
        ],
    );
}

#[test]
fn typescript_blockless_controls_bind_else_to_the_nearest_if() {
    let source = include_str!("../../../grammars/typescript/corpus/blockless-statements.ts");
    let language = Language::typescript();
    assert_syntax_nodes(
        language,
        source,
        &[
            ("if_statement", "if (kind) return 1; else throw kind;"),
            ("if_statement", "if (second) return 1; else return 2;"),
            (
                "unmatched_if_statement",
                "if (first) if (second) return 1; else return 2;",
            ),
            ("optional_else", "else return 2;"),
            ("optional_else", "else return 6;"),
            (
                "for_statement",
                "for (let item of items) if (item) continueWork(); else finishWork();",
            ),
            (
                "for_statement",
                "for (let index = 0; index < items.length; index++) continueWork();",
            ),
            (
                "while_statement",
                "while (items.length) if (items[0]) return 4; else items.pop();",
            ),
        ],
        &[
            "if (ready) else run();",
            "if (ready) run(); else",
            "if (ready) run() else stop();",
            "if (ready) let value = 1;",
            "if (ready) const value = 1;",
            "while (ready) let value = 1;",
            "for (let item of items) const value = item;",
        ],
    );
    let tree = Parser::new(language).parse(source).unwrap();
    let otherwise = tree
        .nodes()
        .iter()
        .find(|node| {
            language.symbol_name(node.symbol) == Some("optional_else")
                && source[node.start_byte as usize..node.end_byte as usize].trim_end()
                    == "else return 2;"
        })
        .unwrap();
    let parent = &tree.nodes()[otherwise.parent as usize];
    assert_eq!(language.symbol_name(parent.symbol), Some("if_statement"));
    assert_eq!(
        source[parent.start_byte as usize..parent.end_byte as usize].trim_end(),
        "if (second) return 1; else return 2;"
    );
}

#[test]
fn php_enums_and_foreach_patterns_keep_nested_nodes() {
    let source = include_str!("../../../grammars/php/corpus/enums-and-patterns.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("enum_case", "case Taylor;"),
            ("enum_case", "case Admin = 3;"),
            ("enum_backing_type", ": int"),
            ("enum_backing_type", ": string"),
            (
                "method_declaration",
                "public function label(): string {\n        return 'role';\n    }",
            ),
            ("foreach_binding_pattern", "[$body, $expected]"),
            ("foreach_binding_pattern", "[$expected, &$value]"),
            ("foreach_binding", "&$value"),
        ],
        &[
            "<?php enum Invalid: bool { case Ready; }",
            "<?php enum Invalid { case; }",
            "<?php enum Invalid { case Ready =; }",
            "<?php enum Invalid { public $value; }",
            "<?php foreach ($payloads as [call()]) {}",
            "<?php foreach ($payloads as [$body) {}",
        ],
    );
}

#[test]
fn php_powers_keep_precedence_nodes() {
    let source = include_str!("../../../grammars/php/corpus/powers.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("power_expression", "1024 ** 4"),
            ("power_expression", "2 ** 3 ** 2"),
            ("power_expression", "3 ** 2"),
            ("unary_expression", "-2 ** 2"),
            ("power_expression", "2 ** 2"),
            ("power_expression", "2 ** -3"),
            ("unary_expression", "-3"),
            ("multiplicative_expression", "3 * 2 ** 4"),
            ("unary_expression", "(int) 2 ** 3"),
            ("power_expression", "2 ** ($exponent = 3)"),
            ("assigned_operand", "$exponent = 3"),
            ("assignment_operator", "**="),
        ],
        &[
            "<?php $value = 2 **;",
            "<?php $value = ** 2;",
            "<?php $value = 2 ** ** 3;",
            "<?php $value **=;",
        ],
    );
}

#[test]
fn php_includes_throws_and_keyed_foreach_keep_expression_nodes() {
    let source = include_str!("../../../grammars/php/corpus/include-expressions.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("include_expression", "require $path"),
            ("include_expression", "require_once ($path . '.php')"),
            ("include_expression", "include include_once 'inner.php'"),
            ("include_expression", "include_once 'inner.php'"),
            ("include_expression", "require $path . '/app.php'"),
            ("throw_expression", "throw new Failure()"),
            (
                "assignment_logical_and_expression",
                "$ready && throw new Failure()",
            ),
            (
                "instanceof_expression",
                "$value instanceof ((string) $className)",
            ),
            ("keyed_foreach_binding", "'threshold' => $threshold"),
            ("keyed_foreach_binding", "'handler' => &$handler"),
            ("keyed_foreach_binding", "0 => [$first, $second]"),
        ],
        &[
            "<?php return require;",
            "<?php $value = include_once ();",
            "<?php $ready && throw;",
            "<?php foreach ($handlers as ['key' =>]) {}",
            "<?php foreach ($handlers as ['key' => call()]) {}",
            "<?php $value instanceof ();",
        ],
    );
}

#[test]
fn php_dynamic_construction_clone_and_names_keep_trees() {
    let source = "<?php class Example { public null $nothing; \
        public function as() {} public function array() {} public function for() {} \
        public function float() {} public function null() {} public function clone() {} } \
        $as = 1; $array = 2; $for = 3; $float = 4; $null = null; \
        $made = new $className($as); $copy = clone $object->value + 1; \
        ++$index; $index++; --$index; $index--; $object->as(); \
        $clone = clone $object; $object->clone();";
    let language = Language::php();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("dynamic_object_creation", "new $className"),
        ("clone_expression", "clone $object->value"),
        ("increment_expression", "++$index"),
        ("increment_expression", "--$index"),
        ("increment_expression", "$index++"),
        ("increment_expression", "$index--"),
        ("atomic_type", "null"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "<?php $made = new $;",
        "<?php $copy = clone;",
        "<?php ++;",
        "<?php $index++++;",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn php_instanceof_keeps_native_precedence() {
    let source = "<?php $result = 2 * !$value instanceof Collection + 1;";
    let language = Language::php();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0);
    for (kind, text) in [
        ("instanceof_expression", "$value instanceof Collection"),
        ("logical_not_expression", "!$value instanceof Collection"),
        (
            "multiplicative_expression",
            "2 * !$value instanceof Collection",
        ),
        (
            "additive_expression",
            "2 * !$value instanceof Collection + 1",
        ),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}\n{}",
            tree.sexp()
        );
    }
    assert_tree(&tree);

    let source =
        "<?php interface ProcessResult { public function throw(?callable $callback = null); }";
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0);
    assert_tree(&tree);
}

#[test]
fn php_attributes_and_hash_comments_keep_code_nodes() {
    let source = "<?php # ordinary [bracket] comment\n#\n\
        $after = 1; #[\\Attribute] class Marker {} \
        function secret(#[\\SensitiveParameter] string $value) { return $value; } \
        $target->{$member}; $callback = notify(...); $pattern = '/\\d+\\w/';";
    let language = Language::php();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("attribute_group", "#[\\Attribute]"),
        ("attribute_group", "#[\\SensitiveParameter]"),
        ("attribute", "\\Attribute"),
        ("attribute", "\\SensitiveParameter"),
        ("integer", "1"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && &source[node.start_byte as usize..node.end_byte as usize] == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
}

#[test]
fn php_bitwise_or_keeps_native_precedence() {
    let source = "<?php $result = 1 | 2 == 3 && 4;";
    let language = Language::php();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("equality_expression", "2 == 3"),
        ("bitwise_or_expression", "1 | 2 == 3"),
        ("logical_and_expression", "1 | 2 == 3 && 4"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
}

#[test]
fn typescript_nested_templates_keep_expressions_and_incremental_state() {
    let source = "const simple = `hello ${name}`; \
        const nested = `outer ${`inner ${name}`} end`; \
        const object = `value ${select({ name, nested: { ready: true } })}`; \
        const escaped = `dollar:$ escaped:\\` literal:\\${value} slash:\\\\`; \
        const functionValue = `result ${(() => { return { name }; })()}`;";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("template_string", "`hello ${name}`"),
        ("template_string", "`inner ${name}`"),
        ("template_substitution", "${name}"),
        (
            "template_substitution",
            "${select({ name, nested: { ready: true } })}",
        ),
        ("object_literal", "{ ready: true }"),
        ("template_escape", "\\`"),
        ("template_escape", "\\$"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize] == *text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    let base = "const value = `outer ${select({ name: `inner ${name}` })} end`;";
    let mut parser = Parser::new(language);
    for start in 0..=base.len() {
        let end = (start + 1).min(base.len());
        for replacement in ["", "x", "`", "{", "}", "$", "\\"] {
            let changed = format!("{}{}{}", &base[..start], replacement, &base[end..]);
            parser.parse(base).unwrap();
            let reused = parser
                .reparse(
                    &changed,
                    Edit {
                        start_byte: start as u32,
                        old_end_byte: end as u32,
                        new_end_byte: (start + replacement.len()) as u32,
                    },
                )
                .unwrap();
            let fresh = Parser::new(language).parse(&changed).unwrap();
            assert_eq!(reused.nodes(), fresh.nodes(), "{changed}");
            assert_eq!(reused.statistics().errors, fresh.statistics().errors);
            assert_tree(&reused);
        }
    }
    for source in [
        "const bad = `hello ${name`;",
        "const bad = `hello ${}`;",
        "const bad = `hello ${name};",
        "const bad = `hello \\",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn typescript_enums_overloads_and_contextual_members_keep_nodes() {
    let source = "export enum State { Pending, Ready = 1, Failed = 'failed', } \
        enum Empty {} \
        export function choose(value: string): string; \
        export function choose<T>(value: T): T; \
        export function choose(value: any): any { return value; } \
        interface Metadata { type?: string; readonly from: string; of(): string; } \
        const from = 'source';";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        (
            "enum_declaration",
            "enum State { Pending, Ready = 1, Failed = 'failed', }",
        ),
        ("enum_member", "Pending"),
        ("enum_member", "Failed = 'failed'"),
        ("enum_declaration", "enum Empty {}"),
        (
            "function_declaration",
            "function choose(value: string): string;",
        ),
        ("function_declaration", "function choose<T>(value: T): T;"),
        ("property_signature", "type?: string;"),
        ("property_signature", "readonly from: string;"),
        ("method_signature", "of(): string;"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "enum State {,}",
        "enum State { First,, Second }",
        "enum State { First = }",
        "function choose(value: string):;",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn typescript_conditionals_and_single_name_arrows_keep_grouping() {
    let source = "const simple = (value) => value; \
        const block = (value) => { return value; }; \
        const optional = (value?: Item) => value ? value : fallback; \
        const mixed = (value: Item, other, ready?: boolean) => ready ? value : other; \
        const nested = enabled ? first : ready ? second : fallback; \
        const grouped = (enabled ? first : fallback); \
        const computed = (count + offset > limit ? first : fallback); \
        const groupedName = (value); const groupedNumber = (1); \
        const groupedMath = (left * right + offset); \
        const groupedCall = (load(value)); const groupedArrow = ((value) => value); \
        const selected = enabled ? { value: first } : { value: second }; \
        enabled ? activate() : deactivate();";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("arrow_function", "(value) => value"),
        ("arrow_function", "(value) => { return value; }"),
        ("typed_arrow_parameter", "value?: Item"),
        (
            "conditional_expression",
            "enabled ? first : ready ? second : fallback",
        ),
        ("conditional_expression", "ready ? second : fallback"),
        (
            "parenthesized_conditional_expression",
            "enabled ? first : fallback",
        ),
        (
            "parenthesized_conditional_expression",
            "count + offset > limit ? first : fallback",
        ),
        ("parenthesized_identifier", "(value)"),
        ("parenthesized_additive_expression", "left * right + offset"),
        ("parenthesized_postfix_expression", "load(value)"),
        (
            "statement_conditional_expression",
            "enabled ? activate() : deactivate()",
        ),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "const bad = (1) => value;",
        "const bad = (object.value) => value;",
        "const bad = (left + right) => value;",
        "const bad = (left, object.value) => value;",
        "const bad = enabled ? first;",
        "const bad = enabled ? : fallback;",
        "const bad = enabled ? first :;",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn typescript_index_signatures_and_dynamic_imports_keep_trees() {
    let source = "interface Registry { [name: string]: Item; } \
        const pending = import('./module.js'); \
        const checked = import('./data.json', { with: { type: 'json' } });";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("index_signature", "[name: string]: Item;"),
        ("dynamic_import_expression", "import('./module.js')"),
        (
            "dynamic_import_expression",
            "import('./data.json', { with: { type: 'json' } })",
        ),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "interface Registry { [name: ]: Item; }",
        "const pending = import();",
        "const pending = import('a', options, extra);",
        "const pending = import(...values);",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn typescript_mixed_arrows_and_array_bindings_keep_trees() {
    let source = "const mixed = (name: string, value, ready?: boolean): Item => { return { name, value }; }; \
        const reverse = (name, value: string[]): string[] => value; \
        const empty = (): string => name; \
        const [first, , third = fallback, ...rest] = values; \
        for (const [name, value] of entries) { use(name, value); } \
        type Value = | string | number; type Options = & First & Second; \
        interface Factory { create?(value: string): Item; } registry.private();";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("typed_arrow_parameter", "name: string"),
        ("typed_arrow_parameter", "ready?: boolean"),
        ("typed_arrow_parameter", "value: string[]"),
        (
            "array_binding_pattern",
            "[first, , third = fallback, ...rest]",
        ),
        ("binding_element", "third = fallback"),
        ("array_rest_binding", "...rest"),
        ("array_binding_pattern", "[name, value]"),
        ("leading_union_type", "| string | number"),
        ("leading_intersection_type", "& First & Second"),
        ("method_signature", "create?(value: string): Item;"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "const mixed = (name: string, value:) => value;",
        "const empty = (): => value;",
        "const [first = ] = values;",
        "const [...rest, other] = values;",
        "const [...rest,] = values;",
        "const [...rest = value] = values;",
        "for (const [name, value] of ) {}",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn typescript_function_expressions_and_bindings_keep_trees() {
    let source = "const build = function named(value: string): Item { return { value }; }; \
        const pending = async function (value: string): Promise<Item> { return { value }; }; \
        const { name: localName, options = [], ...rest } = input; \
        const {} = input;";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        (
            "function_expression",
            "function named(value: string): Item { return { value }; }",
        ),
        (
            "function_expression",
            "async function (value: string): Promise<Item> { return { value }; }",
        ),
        (
            "object_binding_pattern",
            "{ name: localName, options = [], ...rest }",
        ),
        ("binding_property", "name: localName"),
        ("binding_property", "options = []"),
        ("object_binding_pattern", "{}"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "const build = function (value: string) { return value; ;",
        "const build = function named(value: ) {};",
        "const { name: } = input;",
        "const { name = } = input;",
        "const { ...rest, name } = input;",
        "const { ...rest, } = input;",
        "const { ...rest = value } = input;",
        "const { name,, other } = input;",
        "const { name,, } = input;",
        "const { name,, ...rest } = input;",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn typescript_assertions_keep_native_precedence() {
    let source = "const result = a + b as number;";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0);
    assert!(tree.nodes().iter().any(|node| {
        language.symbol_name(node.symbol) == Some("additive_expression")
            && &source[node.start_byte as usize..node.end_byte as usize] == "a + b"
    }));
    assert!(tree.nodes().iter().any(|node| {
        language.symbol_name(node.symbol) == Some("asserted_comparison_expression")
            && &source[node.start_byte as usize..node.end_byte as usize] == "a + b as number"
    }));
    assert_tree(&tree);
}

#[test]
fn typescript_spreads_and_non_null_keep_expression_nodes() {
    let source = "const values = [first, ...rest]; const value = call(...values); \
        const name = result!.name; result!.refresh(); \
        const handlers = { [key]: result!, read(value: string) { return value; } }; \
        type Name = Options['name']; type Count = 0 | -1; \
        const fallback = first ?? second ?? third; \
        const shaped = a + b as { name: string; }; \
        const choose = type => { throw new Error('missing'); }; \
        for (let index = 0; index < values.length; index++) { visit(values[index]); }";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("spread_element", "...rest"),
        ("spread_element", "...values"),
        ("non_null_expression", "result!"),
        ("computed_property", "[key]"),
        ("object_method", "read(value: string) { return value; }"),
        ("nullish_expression", "first ?? second"),
        ("nullish_expression", "first ?? second ?? third"),
        (
            "asserted_comparison_expression",
            "a + b as { name: string; }",
        ),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && &source[node.start_byte as usize..node.end_byte as usize] == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
}

#[test]
fn typescript_grouped_types_and_optional_calls_keep_nodes() {
    let source = "type Guards = (Guard | Function)[]; \
        type Options = { name: string, count: number }; \
        interface Extra extends Options { readonly enabled: boolean; } \
        class Registry { value!: Options; unwrap<T>(): T { return value as T; } } \
        const result = handler?.(value); const item = registry?.[key];";
    let language = Language::typescript();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("parenthesized_type", "(Guard | Function)"),
        ("final_property_signature", "count: number"),
        ("postfix_expression", "handler?.(value)"),
        ("postfix_expression", "registry?.[key]"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
}

#[test]
fn incomplete_framework_syntax_keeps_diagnostics_and_connected_trees() {
    for (language, sources) in [
        (
            Language::rust(),
            &[
                "use axum::{Router,;",
                "pub(crate fn handler() {}",
                "fn handler() { let value: Result<i32, = 1; }",
                "fn handler<T( {}",
                "fn handler() { call::<i32,(); }",
                "struct Value<T>(T;",
                "struct Value(i32;",
                "impl<T> Value<T> where T: {}",
                "trait Value { type; }",
                "fn handler() { let (first,,) = values; }",
                "fn handler() { let callback = move |value:| value; }",
                "fn handler() { let value = async move; }",
            ][..],
        ),
        (
            Language::bash(),
            &[
                "if [[ -d \"$HOME\"; then echo bad; fi\n",
                "echo \"${HOME:-missing\"\n",
                "case value in pattern) echo bad esac\n",
                "if [[ 1 -lt ]]; then echo bad; fi\n",
                "case word in first|) echo bad ;; esac\n",
                "value=$(echo missing\n",
            ][..],
        ),
        (
            Language::php(),
            &[
                "<?php use function Illuminate\\Support\\;",
                "<?php class Example { public ? $value; }",
                "<?php $values = ['key' => ];",
                "<?php $callback = function ($x { return $x; };",
                "<?php $callback = fn($x) => ;",
                "<?php $result = (string);",
                "<?php $result = $value instanceof;",
                "<?php $result = @;",
                "<?php $result = throw;",
                "<?php $result = new;",
                "<?php call(name: );",
                "<?php $value = [...];",
                "<?php $value = \\Illuminate\\;",
                "<?php #[Marker class Example {}",
                "<?php function invalid(...$args = []) {}",
                "<?php $value = $target->{};",
                "<?php try {}",
                "<?php try {} catch () {}",
                "<?php $value = match ($key) { 1 => };",
                "<?php $value = match ($key) { , };",
                "<?php $value = new class { echo 1; };",
                "<?php $value ??= ;",
            ][..],
        ),
        (
            Language::typescript(),
            &[
                "import { Injectable, from '@nestjs/common';",
                "export interface Example { value: Result<string; }",
                "@Injectable( class Example {}",
                "const options = { value: };",
                "const callback = (value: string) => ;",
                "const callback = () => { return 1; ;",
                "const callback = (1) => {};",
                "const callback = (value + 1) => {};",
                "import { type Value as } from 'module';",
                "export * from;",
                "const value = import.foo;",
                "const callback = (value: string,) => ;",
                "type Callback = (value: string) => ;",
                "function callback<T extends>() {}",
                "const callback = (1, value) => value;",
                "type Options = { value: };",
                "const value = new Holder<>();",
                "const value = call(...);",
                "const value = [...];",
                "const value = { []: 1 };",
                "const value = { read( {} };",
                "type Value = Table['name';",
                "for (let index = 0; index < 2 index++) {}",
                "const value = first ?? second || third;",
                "const value = first && second ?? third;",
                "const value = ready ? first;",
                "type Options = { first: string second: number };",
                "const result = value?.(;",
                "const result = value?.[];",
                "class Value { unwrap<T( {} }",
            ][..],
        ),
    ] {
        let mut parser = Parser::new(language);
        for source in sources {
            let tree = parser.parse(source).unwrap();
            assert!(tree.root().has_error(), "accepted {source}");
            assert!(tree.statistics().errors > 0, "no diagnostics for {source}");
            assert_tree(&tree);
        }
    }
}

#[test]
fn python_layout_and_syntax() {
    let mut parser = Parser::new(Language::python());
    for source in [
        "",
        "\n# empty\n",
        "value = 1",
        "value = 1\n",
        "a = 1\nb = 2\n",
        "if True:\n    value = 1\nelse:\n    value = 2\n",
        "def add(a, b):\n    return a + b\n\nvalue = add(1, 2)\n",
        "for item in [1, 2, 3]:\n    if item > 1:\n        print(item)\n    else:\n        pass\n",
        "values = [\n    1,\n    2\n]\n",
        "if True:\n    # comment in suite\n\n    value = 1\n    print(value)\n",
        "if True:\n    if False:\n        pass\n    print(1)\nprint(2)",
        "a = (1 +\n     2)\n",
        "value = 1 + \\\n    2\n",
        "if True:\r\n    pass\r\n",
    ] {
        let tree = parser.parse(source).unwrap();
        assert!(!tree.root().has_error(), "{source:?}\n{}", tree.sexp());
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }
}

#[test]
fn python_invalid_layout_and_syntax() {
    let mut parser = Parser::new(Language::python());
    for source in [
        "if True:\npass\n",
        "if True:\n    pass\n  pass\n",
        "if True:\n\tpass\n    pass\n",
        "    value = 1\n",
        "\tvalue = 1\n",
        "def broken(:\n    pass\n",
        "value =\n",
        "value = [1,\n",
        "if True:\n",
        "value = 'unterminated\n",
    ] {
        let tree = parser.parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted malformed source: {source:?}"
        );
        assert!(tree.statistics().errors > 0);
        assert_tree(&tree);
    }
}

#[test]
fn python_corpus_is_valid_without_execution() {
    let source = include_str!("../../../grammars/python/corpus/valid.py");
    let tree = Parser::new(Language::python()).parse(source).unwrap();
    assert!(
        !tree.root().has_error(),
        "errors at {:?}",
        tree.errors().map(|n| n.byte_range()).collect::<Vec<_>>()
    );
    assert_tree(&tree);
    let mut child = Command::new("python3")
        .env_clear()
        .args(["-I", "-c", "import ast,sys; ast.parse(sys.stdin.read())"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn rust_corpus_and_core_syntax() {
    let mut parser = Parser::new(Language::rust());
    for source in [
        "",
        "// comment\n",
        "fn main() {}",
        "fn add(a: i32, b: i32) -> i32 { a + b }",
        "fn main() { let mut count: i32 = 0; while count < 3 { count += 1; } }",
        "fn main() { for item in 0..3 { consume(item); } }",
        "fn choose(value: bool) -> i32 { if value { 1 } else { 2 } }",
        "fn main() { let values = [1, 2, 3]; let item = values[0]; }",
        include_str!("../../../grammars/rust/corpus/valid.rs"),
    ] {
        let tree = parser.parse(source).unwrap();
        assert!(
            !tree.root().has_error(),
            "errors at {:?} in {source}",
            tree.errors().map(|n| n.byte_range()).collect::<Vec<_>>()
        );
        assert_tree(&tree);
    }
}

#[test]
fn rust_block_items_and_generic_trait_methods_keep_trees() {
    let source = "trait Reader { fn read<T: Clone>(value: T) -> T; } \
        fn outer() { use crate::Value; struct Local { value: i32 } \
        fn local<T>(value: T) -> T { value } \
        fn constrained<T>(value: T) -> T where T: Clone { value } \
        async fn delayed<T>(value: T) -> T where T: Clone { value } \
        fn check<T>(value: T) where T: Clone { visit(value); } \
        async fn check_async<T>(value: T) where T: Clone { visit(value); } \
        let result = Local { value: local(1) }; visit(result); }";
    let language = Language::rust();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("trait_method", "fn read<T: Clone>(value: T) -> T;"),
        ("use_item", "use crate::Value;"),
        ("struct_item", "struct Local { value: i32 }"),
        (
            "block_function_item",
            "fn local<T>(value: T) -> T { value }",
        ),
        (
            "block_function_item",
            "fn constrained<T>(value: T) -> T where T: Clone { value }",
        ),
        (
            "block_function_item",
            "async fn delayed<T>(value: T) -> T where T: Clone { value }",
        ),
        (
            "block_function_item",
            "fn check<T>(value: T) where T: Clone { visit(value); }",
        ),
        (
            "block_function_item",
            "async fn check_async<T>(value: T) where T: Clone { visit(value); }",
        ),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "fn outer() { fn local(value: ) {} }",
        "fn outer() { struct Local { value: } }",
        "trait Reader { fn read<T:>() ; }",
        "fn outer() { fn inner<T>(x:T)->T where {x} }",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn php_class_modifiers_keep_inheritance_nodes() {
    let source = "<?php abstract class X extends Ns\\Base implements Ns\\Contract {} \
        final class Y extends Ns\\Base implements One, Ns\\Two {} \
        readonly class Z extends Ns\\Base implements Ns\\Contract {}";
    let language = Language::php();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for text in [
        "abstract class X extends Ns\\Base implements Ns\\Contract {}",
        "final class Y extends Ns\\Base implements One, Ns\\Two {}",
        "readonly class Z extends Ns\\Base implements Ns\\Contract {}",
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some("class_declaration")
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing class: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "<?php abstract class X extends {}",
        "<?php final class X implements {}",
        "<?php readonly class X implements Ns\\ {}",
        "<?php abstract class X extends One, Two {}",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn php_absolute_inheritance_and_readonly_combinations_keep_nodes() {
    let source = include_str!("../../../grammars/php/corpus/classes-and-inheritance.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            (
                "class_declaration",
                "class Local extends \\Ns\\Base implements \\Ns\\Contract, Other {}",
            ),
            (
                "class_declaration",
                "final readonly class FinalRecord extends \\Ns\\Base implements \\Ns\\Contract {}",
            ),
            ("class_declaration", "readonly final class OtherRecord {}"),
            (
                "class_declaration",
                "abstract readonly class AbstractRecord extends \\Ns\\Base {}",
            ),
            (
                "class_declaration",
                "readonly abstract class OtherAbstractRecord {}",
            ),
            ("class_name", "\\Ns\\Base"),
            ("class_name", "\\Ns\\Contract"),
            ("class_name", "\\Ns\\FirstTrait"),
            ("class_name", "\\Ns\\SecondTrait"),
            (
                "interface_declaration",
                "interface Contract extends \\Ns\\Contract, Other {}",
            ),
            (
                "primary_expression",
                "new class extends \\Ns\\Base implements \\Ns\\Contract {}",
            ),
            (
                "primary_expression",
                "new class(1) extends \\Ns\\Base implements \\Ns\\Contract {}",
            ),
        ],
        &[
            "<?php final abstract class X {}",
            "<?php abstract final class X {}",
            "<?php readonly readonly class X {}",
            "<?php final final class X {}",
            "<?php readonly final readonly class X {}",
            "<?php class X extends \\ {}",
            "<?php class X implements \\Ns\\ {}",
        ],
    );
}

#[test]
fn php_heredocs_keep_structured_interpolation_nodes() {
    let source = include_str!("../../../grammars/php/corpus/heredocs.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("heredoc_delimiter", "HTML"),
            ("quoted_heredoc_delimiter", "\"TEXT\""),
            ("heredoc_close", "    HTML"),
            ("heredoc_interpolation", "{$this->nonceAttribute()}"),
            ("heredoc_interpolation", "{$this->prefetchEvent}"),
            ("heredoc_interpolation", "{$assets}"),
            ("heredoc_interpolation", "{$object->values['key']}"),
            ("heredoc_interpolation", "{$object->{$field}}"),
            (
                "heredoc_interpolation",
                "{$object->call($first, ['key' => $second])}",
            ),
            ("heredoc_postfix_expression", "this->nonceAttribute()"),
            ("heredoc_simple_variable", "$name"),
            ("heredoc_escape", "\\$"),
            ("heredoc_escape", "\\n"),
            ("heredoc_escape", "\\x41"),
            ("heredoc_escape", "\\101"),
            ("heredoc_escape", "\\u{41}"),
            ("heredoc_literal_backslash", "\\"),
            ("heredoc", "<<<EMPTY\nEMPTY"),
            ("nowdoc_text", "{$literal} $literal"),
            ("power_expression", "2 ** 3"),
        ],
        &[
            "<?php $s = <<<LABEL\nbody\nOTHER;",
            "<?php $s = <<<LABEL\n{$object->}\nLABEL;",
            "<?php $s = <<<LABEL\n{$object->call(}\nLABEL;",
            "<?php $s = <<<LABEL\n{$object['key'}\nLABEL;",
            "<?php $s = <<<LABEL\n body\n  LABEL;",
            "<?php $s = <<<LABEL\n  body\n \tLABEL;",
            "<?php $s = <<<LABEL \nbody\nLABEL;",
        ],
    );
    let source = "<?php $s = <<<H\n  {$obj->{$field}} $name\n  H; $x = 1;";
    let language = Language::php();
    let mut parser = Parser::new(language);
    for offset in 0..=source.len() {
        for replacement in ["", "X", "$", "}", "\n"] {
            parser.parse(source).unwrap();
            let end = (offset + 1).min(source.len());
            let mut changed = source.to_owned();
            changed.replace_range(offset..end, replacement);
            let reused = parser
                .reparse(
                    &changed,
                    Edit {
                        start_byte: offset as u32,
                        old_end_byte: end as u32,
                        new_end_byte: (offset + replacement.len()) as u32,
                    },
                )
                .unwrap();
            let fresh = Parser::new(language).parse(&changed).unwrap();
            assert_eq!(
                reused.nodes(),
                fresh.nodes(),
                "offset={offset} replacement={replacement:?}"
            );
            assert_tree(&reused);
        }
    }
}

#[test]
fn php_indented_nowdocs_validate_body_prefixes_and_keep_nodes() {
    let source = include_str!("../../../grammars/php/corpus/indented-nowdocs.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("nowdoc_close", "    TEXT"),
            ("nowdoc_close", "    EMPTY_TEXT"),
            ("nowdoc_close", "  FIRST"),
            ("nowdoc_close", "    SECOND"),
            ("nowdoc_text", "    first \"$literal\""),
            ("nowdoc_text", "  LABELsuffix"),
        ],
        &[
            "<?php $x = <<<'TAG'\n body\n  TAG;",
            "<?php $x = <<<'TAG'\n \tbody\n  TAG;",
            "<?php $x = <<<'TAG'\n  body\n \tTAG;",
            "<?php $x = <<<'TAG'\n  body\n\tTAG;",
            "<?php $x = <<<'TAG'\n  body\n\t\n  TAG;",
            "<?php $x = <<<'TAG'\n  body\n  TAGsuffix;",
        ],
    );
    for source in [
        "<?php $x = <<<'TAG'\n\tbody\n\tTAG;",
        "<?php $x = <<<'TAG'\r\n  body\r\n \r\n  TAG;",
        "<?php $x = <<<'TAG'\n  \tbody\n  TAG;",
        "<?php $x = <<<'TAG'\n\t body\n\tTAG;",
    ] {
        assert_syntax_nodes(Language::php(), source, &[], &[]);
    }
}

#[test]
fn php_nowdocs_keep_literal_body_nodes_and_closing_suffixes() {
    let source = include_str!("../../../grammars/php/corpus/nowdocs.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("nowdoc_delimiter", "'SQL_TEXT'"),
            (
                "nowdoc_text",
                "select \"$value\", '\\\\literal', {$notExpanded}",
            ),
            ("nowdoc_text", "SQL_TEXTsuffix"),
            ("nowdoc_text", "SQL_TEXT1"),
            ("nowdoc_text", "SQL_TEXT_"),
            ("nowdoc_close", "SQL_TEXT"),
            ("nowdoc", "<<<'FIRST'\none\nFIRST"),
            ("nowdoc", "<<<'SECOND'\ntwo\nSECOND"),
            ("nowdoc", "<<<'EMPTY_TEXT'\nEMPTY_TEXT"),
        ],
        &[
            "<?php $s = <<<'LABEL'\nbody\nOTHER;",
            "<?php $s = <<<'LABEL'\nbody\nLABELsuffix;",
            "<?php $s = <<<'LABEL\nbody\nLABEL;",
            "<?php $s = <<<'LABEL'LABEL;",
            "<?php $s = <<<'LABEL'   \nbody\nLABEL;",
            "<?php $s = <<<'LABEL' // comment\nbody\nLABEL;",
        ],
    );
    let language = Language::php();
    let mut parser = Parser::new(language);
    let source = "<?php $s = <<<'LABEL'\nLABELx\nbody\nLABEL;";
    for offset in 0..=source.len() {
        for replacement in ["", "X", "_", ";", "\n"] {
            parser.parse(source).unwrap();
            let end = (offset + 1).min(source.len());
            let mut changed = source.to_owned();
            changed.replace_range(offset..end, replacement);
            let reused = parser
                .reparse(
                    &changed,
                    Edit {
                        start_byte: offset as u32,
                        old_end_byte: end as u32,
                        new_end_byte: (offset + replacement.len()) as u32,
                    },
                )
                .unwrap();
            let fresh = Parser::new(language).parse(&changed).unwrap();
            assert_eq!(reused.nodes(), fresh.nodes(), "{offset} {replacement:?}");
            assert_eq!(reused.statistics().errors, fresh.statistics().errors);
            assert_tree(&reused);
        }
    }
}

#[test]
fn php_abstract_methods_and_fallback_arrows_keep_nodes() {
    let source = include_str!("../../../grammars/php/corpus/methods-and-fallbacks.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            (
                "method_declaration",
                "abstract public function definition();",
            ),
            (
                "method_declaration",
                "abstract protected function name(): string;",
            ),
            (
                "method_declaration",
                "abstract protected function count(): int;",
            ),
            (
                "method_declaration",
                "abstract static public function make(): static;",
            ),
            (
                "method_declaration",
                "abstract public static function other(): static;",
            ),
            (
                "arrow_function",
                "fn ($scale) => $scale <= 1000 && $scale >= -1000",
            ),
            ("arrow_function", "static fn () => null"),
            ("arrow_function", "fn () => false"),
            ("arrow_function", "fn () => true"),
            ("arrow_function", "fn (): int => 1"),
        ],
        &[
            "<?php abstract class X { abstract public function f() {} }",
            "<?php abstract class X { abstract private function f(); }",
            "<?php abstract class X { abstract abstract function f(); }",
            "<?php abstract class X { abstract final function f(); }",
            "<?php $value = $callback ?: fn () 1;",
            "<?php $value = $callback ?? fn () =>;",
        ],
    );
}

#[test]
fn php_mixed_source_keeps_code_and_inline_nodes() {
    let source = include_str!("../../../grammars/php/corpus/mixed-source.php");
    let malformed: Vec<_> = include_str!("../../../grammars/php/corpus/mixed-source.invalid.txt")
        .lines()
        .collect();
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("inline_text", "<"),
            ("inline_text", "main>"),
            ("php_open_tag", "<?php"),
            ("php_open_tag", "<?PHP"),
            ("close_tag_terminator", "?>"),
            ("short_echo_statement", "<?= $item ?>"),
            ("expression", "$item"),
            ("array_literal", "[1, 2]"),
            ("postfix_expression", "htmlspecialchars('value')"),
        ],
        &malformed,
    );
}

#[test]
fn php_tag_boundaries_keep_inline_text_and_incremental_state() {
    let language = Language::php();
    for source in [
        "",
        " \nplain text\n",
        "<?php",
        "<?PHP",
        "<?php?>",
        "<?phpx echo 1; ?>",
        "<?php\u{000b}echo 1; ?>",
        "<?php\u{000c}echo 1; ?>",
        "<?php<?php echo 1 ?>",
        "<?phpx <?= 1 ?>",
        "<?=1?>\r\ntext",
        "<?php\r\necho 1 ?>\r\ntext",
        "<?php echo 1 ?>\rtext",
        "<?php echo 1 ?>\n\ntext",
        "<?php // comment ?>\ntext",
        "<?php # comment ?>\ntext",
        "<?php #? comment ?>\ntext",
        "<?php // ??x ?>\ntext",
        "<?php /* ?> */ echo 1 ?>\ntext",
        "<?php if (true) { ?>html<?php } ?>",
        "<?php $value = 1 ?>text",
        "<?php return ?>text",
        "<?php return 1 ?>text",
        "@if ($condition)\n<p>{{ $value }}</p>\n@endif\n",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert_eq!(tree.statistics().errors, 0, "{source:?}");
        assert_tree(&tree);
    }
    let source = "text<?php echo 1 ?>\nend";
    let mut parser = Parser::new(language);
    for offset in 0..=source.len() {
        for replacement in ["", "<", "?", "=", " ", "\n", "x"] {
            parser.parse(source).unwrap();
            let end = (offset + 1).min(source.len());
            let mut changed = source.to_owned();
            changed.replace_range(offset..end, replacement);
            let reused = parser
                .reparse(
                    &changed,
                    Edit {
                        start_byte: offset as u32,
                        old_end_byte: end as u32,
                        new_end_byte: (offset + replacement.len()) as u32,
                    },
                )
                .unwrap();
            let fresh = Parser::new(language).parse(&changed).unwrap();
            assert_eq!(reused.nodes(), fresh.nodes(), "{offset} {replacement:?}");
            assert_eq!(reused.statistics().errors, fresh.statistics().errors);
            assert_tree(&reused);
        }
    }
}

#[test]
fn php_static_returns_keep_method_and_closure_nodes() {
    let source = include_str!("../../../grammars/php/corpus/static-return-types.php");
    let malformed: Vec<_> =
        include_str!("../../../grammars/php/corpus/static-return-types.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("return_type", "static"),
            (
                "method_declaration",
                "abstract public function create(): static;",
            ),
            (
                "method_declaration",
                "abstract protected static function &reference(): static;",
            ),
            (
                "method_declaration",
                "public function make(): static { return new static; }",
            ),
            (
                "method_declaration",
                "public function &borrow(): static { return $this; }",
            ),
            (
                "anonymous_function",
                "function (): static { return new static; }",
            ),
            (
                "anonymous_function",
                "function () use ($plain): static { return $this; }",
            ),
            (
                "anonymous_function",
                "function &(): static { return $this; }",
            ),
            (
                "anonymous_function",
                "static function (): static { return new static; }",
            ),
            (
                "anonymous_function",
                "static function &(): static { return new static; }",
            ),
            ("arrow_function", "fn (): static => new static"),
            ("arrow_function", "static fn (): static => new static"),
            ("primary_expression", "new static"),
            ("primary_expression", "$this"),
        ],
        &malformed,
    );
}

#[test]
fn php_intersection_returns_member_classes_and_keyed_references_keep_nodes() {
    let source =
        include_str!("../../../grammars/php/corpus/intersection-returns-and-reference-arrays.php");
    let malformed: Vec<_> = include_str!(
        "../../../grammars/php/corpus/intersection-returns-and-reference-arrays.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("return_type", "FirstContract&SecondContract"),
            ("intersection_type", "FirstContract&SecondContract"),
            (
                "intersection_type",
                "FirstContract&SecondContract&ThirdContract",
            ),
            ("intersection_type", "\\Ns\\First&\\Ns\\Second"),
            ("class_name", "\\Ns\\First"),
            ("return_type", "FirstContract|SecondContract"),
            ("type", "FirstContract|SecondContract"),
            ("parameter_core", "?FirstContract &$value = null"),
            ("instanceof_member_class", "$this->type"),
            ("instanceof_member_class", "$holder->metadata->type"),
            ("instanceof_expression", "$value instanceof $holder->type"),
            (
                "comparison_expression",
                "$value instanceof $holder->type < 1",
            ),
            ("logical_not_expression", "!$value instanceof $holder->type"),
            ("array_entry", "'plain' => &$options"),
            ("array_entry", "'member' => &$holder->value"),
            ("increment_target", "$holder->value"),
            ("increment_target", "$values[0]"),
            ("increment_target", "$holder->{$key}"),
            ("increment_target", "Storage::$value"),
            ("array_entry", "'ordinary' => $value"),
            ("array_entry", "...$others"),
        ],
        &malformed,
    );
}

#[test]
fn php_anonymous_attributes_promoted_references_and_dynamic_scope_keep_nodes() {
    let source = include_str!(
        "../../../grammars/php/corpus/anonymous-attributes-and-promoted-references.php"
    );
    let malformed: Vec<_> = include_str!(
        "../../../grammars/php/corpus/anonymous-attributes-and-promoted-references.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("primary_expression", "new class {}"),
            ("primary_expression", "new #[Marker] class {}"),
            ("attribute_groups", "#[Marker] #[Other(flag: true)]"),
            ("attribute", "Marker('queue')"),
            ("attribute_argument", "flag: true"),
            ("class_name", "Base"),
            ("parameter_core", "private &$called"),
            ("parameter_core", "public int &$count"),
            ("parameter_core", "protected &$fallback = null"),
            ("parameter_core", "private array &$values = []"),
            ("parameter_core", "public $ordinary = null"),
            ("parameter_core", "protected string $label = 'item'"),
            ("parameter_core", "public readonly int $limit = 1"),
            ("postfix_expression", "static::{$method}(...$parameters)"),
            ("postfix_expression", "self::{'call'}(1)"),
            ("postfix_expression", "$object::{__CLASS__}()"),
            ("postfix_expression", "$object::{$method}(...$parameters)"),
            ("postfix_expression", "$object::{pick($method)}(2)->value"),
            ("expression", "pick($method)"),
            ("postfix_expression", "$object::public(3)"),
        ],
        &malformed,
    );
}

#[test]
fn php_yield_from_arrow_bodies_keep_operand_nodes() {
    let source = include_str!("../../../grammars/php/corpus/yield-from-arrows.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("arrow_body", "yield from $iterator"),
            ("yield_from_expression", "yield from $iterator"),
            ("yield_from_expression", "yield from $iterator ?? $fallback"),
            (
                "yield_from_expression",
                "yield from $ready ? $iterator : $fallback",
            ),
            ("yield_from_expression", "yield from $copy = $iterator"),
            ("assigned_operand", "$copy = $iterator"),
            ("include_expression", "include 'generators.php'"),
            ("throw_expression", "throw new Exception"),
            ("arrow_function", "fn () => $iterator"),
            ("yield_statement", "yield from $iterator;"),
        ],
        &[
            "<?php $f = fn () => yield from;",
            "<?php $f = static fn () => yield from;",
            "<?php $f = fn () => yield from $iterator +;",
            "<?php $f = fn () => yield from $copy =;",
            "<?php $f = fn () => yield from include;",
            "<?php $f = fn () => yield from throw;",
            "<?php $f = fn () => yield from $key => $value;",
            "<?php $f = fn () => yield from from $iterator;",
        ],
    );
}

#[test]
fn php_reference_returns_and_labels_keep_syntax_nodes() {
    let source = include_str!("../../../grammars/php/corpus/references-and-labels.php");
    assert_syntax_nodes(
        Language::php(),
        source,
        &[
            ("method_declaration", "public function &entry(): array;"),
            (
                "method_declaration",
                "abstract protected function &value(): string;",
            ),
            ("method_declaration", "public function protected() {}"),
            ("method_declaration", "public function public() {}"),
            ("label_statement", "beginning:"),
            ("label_statement", "finished:"),
            ("goto_statement", "goto beginning;"),
            ("goto_statement", "goto finished;"),
            ("postfix_expression", "$object->private('channel')"),
            ("primary_expression", "$goto"),
        ],
        &[
            "<?php class X { public function &() {} }",
            "<?php class X { public function &&entry() {} }",
            "<?php class X { public function entry&() {} }",
            "<?php class X { public function &entry(): {} }",
            "<?php abstract class X { abstract public function &entry() {} }",
            "<?php function &() {}",
            "<?php function &&entry() {}",
            "<?php goto;",
            "<?php goto $label;",
            "<?php goto label",
            "<?php 123: return;",
            "<?php label : : return;",
        ],
    );
}

#[test]
fn rust_macro_statements_and_hex_escapes_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/macro-statements-and-hex-escapes.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/macro-statements-and-hex-escapes.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/macro-statements-and-hex-escapes.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_aliases_metadata_and_tuple_fields_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/aliases-metadata-and-tuple-fields.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/aliases-metadata-and-tuple-fields.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/aliases-metadata-and-tuple-fields.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_raw_strings_and_empty_statements_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/raw-strings-and-empty-statements.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/raw-strings-and-empty-statements.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/raw-strings-and-empty-statements.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_raw_string_edits_keep_complete_tokens() {
    let language = Language::rust();
    let mut parser = Parser::new(language);
    for source in [
        r###"fn sample() { let value = r##"a "# b"##; ; value; }"###,
        r###"fn sample() { let value = br#"a \n b"#suffix; consume(value); }"###,
        r#"fn sample() { m!{} let value = b"\x00\x7f\x80\xff"; m!{}(); }"#,
    ] {
        let tree = parser.parse(source).unwrap();
        assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
        assert_tree(&tree);
        for offset in 0..=source.len() {
            let end = (offset + 1).min(source.len());
            for replacement in ["", "r", "b", "#", "\"", "\\", ";", "\n", "\r\n"] {
                parser.parse(source).unwrap();
                let mut changed = source.to_owned();
                changed.replace_range(offset..end, replacement);
                let reused = parser
                    .reparse(
                        &changed,
                        Edit {
                            start_byte: offset as u32,
                            old_end_byte: end as u32,
                            new_end_byte: (offset + replacement.len()) as u32,
                        },
                    )
                    .unwrap();
                let fresh = Parser::new(language).parse(&changed).unwrap();
                assert_eq!(reused.nodes(), fresh.nodes(), "{offset} {replacement:?}");
                assert_eq!(reused.statistics().errors, fresh.statistics().errors);
                assert_tree(&reused);
            }
        }
    }
}

#[test]
fn rust_control_flow_fields_and_nested_patterns_keep_nodes() {
    let source =
        include_str!("../../../grammars/rust/corpus/control-flow-fields-and-nested-patterns.rs");
    let expected: Vec<_> = include_str!(
        "../../../grammars/rust/corpus/control-flow-fields-and-nested-patterns.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/rust/corpus/control-flow-fields-and-nested-patterns.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_function_inner_attributes_and_block_statements_keep_nodes() {
    let source = include_str!(
        "../../../grammars/rust/corpus/function-inner-attributes-and-block-statements.rs"
    );
    let expected: Vec<_> = include_str!(
        "../../../grammars/rust/corpus/function-inner-attributes-and-block-statements.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/rust/corpus/function-inner-attributes-and-block-statements.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_grouped_types_and_attributed_parameters_keep_nodes() {
    let source =
        include_str!("../../../grammars/rust/corpus/grouped-types-and-attributed-parameters.rs");
    let expected: Vec<_> = include_str!(
        "../../../grammars/rust/corpus/grouped-types-and-attributed-parameters.nodes.tsv"
    )
    .lines()
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/rust/corpus/grouped-types-and-attributed-parameters.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_block_arguments_and_initializers_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/block-arguments-and-initializers.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/block-arguments-and-initializers.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/block-arguments-and-initializers.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_value_tails_constants_and_rest_patterns_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/tails-constants-and-rest-patterns.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/tails-constants-and-rest-patterns.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/tails-constants-and-rest-patterns.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_deferred_bindings_receivers_and_trait_bodies_keep_nodes() {
    let source =
        include_str!("../../../grammars/rust/corpus/bindings-receivers-and-trait-bodies.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/bindings-receivers-and-trait-bodies.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> = include_str!(
        "../../../grammars/rust/corpus/bindings-receivers-and-trait-bodies.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_casts_and_plain_trait_where_clauses_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/casts-and-trait-where.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/casts-and-trait-where.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/casts-and-trait-where.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_macro_types_and_float_metadata_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/macro-types-and-float-metadata.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/macro-types-and-float-metadata.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let rejected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/macro-types-and-float-metadata.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &rejected);
}

#[test]
fn rust_boolean_metadata_keeps_attribute_and_value_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/boolean-metadata.rs");
    let rejected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/boolean-metadata.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("inner_attribute", "#![settings(enabled = false)]"),
            ("outer_attribute", "#[tokio::test(start_paused = true)]"),
            ("outer_attribute", "#[tokio::test(start_paused = false)]"),
            ("meta_item", "start_paused = true"),
            ("meta_item", "start_paused = false"),
            ("meta_items", "start_paused = true"),
            ("meta_item", "enabled = true"),
            ("meta_item", "disabled = false"),
            ("meta_item", "nested(flag = true)"),
            ("meta_item", "flag = true"),
            ("path", "start_paused"),
            ("path", "tokio::test"),
            ("keyword_true", "true"),
            ("keyword_false", "false"),
        ],
        &rejected,
    );
}

#[test]
fn rust_bitwise_operators_array_types_and_patterns_keep_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/bitwise-and-array-patterns.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/bitwise-and-array-patterns.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let malformed: Vec<_> =
        include_str!("../../../grammars/rust/corpus/bitwise-and-array-patterns.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &malformed);
}

#[test]
fn rust_ranges_projections_and_attributed_local_items_keep_nodes() {
    let source =
        include_str!("../../../grammars/rust/corpus/ranges-projections-and-local-items.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/ranges-projections-and-local-items.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let malformed: Vec<_> = include_str!(
        "../../../grammars/rust/corpus/ranges-projections-and-local-items.invalid.txt"
    )
    .lines()
    .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &malformed);
}

#[test]
fn rust_semiless_matches_and_attributes_keep_full_wrapper_nodes() {
    let source = include_str!("../../../grammars/rust/corpus/semiless-matches-and-attributes.rs");
    let expected: Vec<_> =
        include_str!("../../../grammars/rust/corpus/semiless-matches-and-attributes.nodes.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
    let malformed: Vec<_> =
        include_str!("../../../grammars/rust/corpus/semiless-matches-and-attributes.invalid.txt")
            .lines()
            .collect();
    assert_syntax_nodes(Language::rust(), source, &expected, &malformed);
}

#[test]
fn rust_async_where_ref_bindings_and_return_closures_keep_nodes() {
    let source = include_str!(
        "../../../grammars/rust/corpus/async-where-ref-bindings-and-return-closures.rs"
    );
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("where_predicate", "T: Send"),
            ("ref_binding_pattern", "ref string"),
            ("ref_binding_pattern", "ref data"),
            ("ref_binding_pattern", "ref frame"),
            ("ref_binding_pattern", "ref borrowed"),
            ("ref_binding_pattern", "ref mut string"),
            ("ref_binding_pattern", "ref direct"),
            ("ref_binding_pattern", "ref mut local"),
            (
                "closure_expression",
                "|mut res: usize| -> usize { res += 1; res }",
            ),
            ("closure_expression", "|| -> () {}"),
            (
                "closure_expression",
                "move |value| -> usize { value + offset }",
            ),
            ("closure_expression", "move || -> usize { offset }"),
            ("condition_closure_expression", "|| -> bool { true }"),
        ],
        &[
            "async fn bad<T>(value: T) where {}",
            "async fn bad<T>(value: T) where T: {}",
            "fn bad() { let ref = value; }",
            "fn bad() { let ref mut = value; }",
            "fn bad() { let ref ref value = source; }",
            "fn bad() { let f = |value| -> {}; }",
            "fn bad() { let f = |value| -> usize value; }",
            "fn bad() { let f = || -> usize 1; }",
            "fn bad() { if let f = || -> bool true {} }",
        ],
    );
}

#[test]
fn rust_attributed_local_structs_and_closure_patterns_keep_nodes() {
    let source = "fn outer() { #[derive(Clone)] struct Svc; \
        let handler = |Path(id): Path<i32>| async move { id }; \
        let pair = |(left, right): Pair| left + right; }";
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("attributed_statement", "#[derive(Clone)] struct Svc;"),
            ("struct_item", "struct Svc;"),
            ("closure_parameters", "Path(id): Path<i32>"),
            ("tuple_struct_pattern", "Path(id)"),
            ("closure_parameters", "(left, right): Pair"),
            ("tuple_pattern", "(left, right)"),
            ("async_block_expression", "async move { id }"),
        ],
        &[
            "fn bad() { #[derive(Clone)] struct; }",
            "fn bad() { let f = |Path(,value): Path<i32>| value; }",
            "fn bad() { let f = |(left,,right): Pair| left; }",
            "fn bad() { let f = |Path(value):| value; }",
        ],
    );
}

#[test]
fn rust_struct_and_at_bindings_keep_nested_patterns() {
    let source = include_str!("../../../grammars/rust/corpus/binding-patterns.rs");
    assert_syntax_nodes(
        Language::rust(),
        source,
        &[
            ("struct_pattern", "Parts { body, .. }"),
            ("struct_pattern", "Response { value, .. }"),
            ("struct_pattern", "Params { params, .. }"),
            ("tuple_struct_pattern", "Some(Params { params, .. })"),
            ("binding_pattern", "mut this @ Self::Bytes(_)"),
            ("binding_pattern", "other @ Self::None"),
        ],
        &[
            "fn bad() { let Parts { value,, } = load(); }",
            "fn bad() { let Parts { .., value } = load(); }",
            "fn bad() { let mut value @ = load(); }",
            "fn bad() { let @ Some(value) = load(); }",
        ],
    );
}

#[test]
fn rust_recursive_bindings_keep_pattern_nodes() {
    let source = "fn unpack(Extension(value): Extension<Value>, (left, (mut right,)): Pair) -> Value { \
        let Some((found, count)) = lookup(value) else { return value; }; \
        if let Some(item) = next() { visit(item); } \
        while let core::option::Option::Some(item) = next() { visit(item); } found }";
    let language = Language::rust();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("tuple_struct_pattern", "Extension(value)"),
        ("tuple_struct_pattern", "Some((found, count))"),
        ("tuple_struct_pattern", "core::option::Option::Some(item)"),
        ("tuple_pattern", "(left, (mut right,))"),
        ("tuple_pattern", "(mut right,)"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "fn bad() { let (x,,y) = value; }",
        "fn bad() { let (x,,) = value; }",
        "fn bad() { let Some(,x) = value; }",
        "fn bad() { let Some(x,,) = value; }",
        "fn bad() { if let Some(x) value {} }",
        "fn bad() { while let Some(x) = {} }",
        "fn bad() { let Some(x) = value else; }",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn rust_struct_expressions_keep_condition_bodies_separate() {
    let source = "fn build(ready: bool, values: Vec<Value>) -> Value { \
        let field = 1; let base = Value { field }; \
        let next = module::Value { field: 2, ..base }; \
        if ready { visit(Value { field: 3 }); } \
        if (Value { field: 4 }).field == 4 { visit(next); } \
        while ready { visit(Value { field }); } \
        for value in values { visit(value); } \
        for value in build(Value { field: 5 }) { visit(value); } \
        Value { ..next } }";
    let language = Language::rust();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("struct_expression", "Value { field }"),
        ("struct_expression", "module::Value { field: 2, ..base }"),
        ("struct_expression_field", "field: 2"),
        ("struct_update", "..base"),
        ("condition_expression", "ready"),
        ("condition_expression", "values"),
        ("condition_expression", "(Value { field: 4 }).field == 4"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
    for source in [
        "fn main() { let value = Value { field: }; }",
        "fn main() { let value = Value { .. }; }",
        "fn main() { let value = Value { ..base, field: 1 }; }",
        "fn main() { let value = Value { field: 1,, }; }",
        "fn main() { if Value { field: 1 }.field {} }",
        "fn main() { for value in Value { field: 1 } {} }",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted {source}");
        assert_tree(&tree);
    }
}

#[test]
fn rust_condition_blocks_parse_in_conditions_and_let_chains() {
    let language = Language::rust();
    for source in [
        "fn f(a: bool, c: Option<i32>) { let mut b = 0; if a && { b = 1; true } && let Some(v) = c { use_v(v, b); } }",
        "fn f() { if { true } {} }",
        "fn f(a: bool) { if a || { false } {} }",
        "fn f() { while { next() } {} }",
        "fn f(xs: Vec<i32>) { for x in { xs } { use_x(x); } }",
        "fn f(v: i32) { match { v } { _ => () } }",
        "fn f(a: usize) { for x in a.. {} }",
        "fn f(x: i32, a: bool) { match x { p if a && { ok(p) } => () , _ => () } }",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert_eq!(
            tree.statistics().errors,
            0,
            "failed to parse `{source}`: {}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
    // Struct literals remain rejected in unparenthesized condition position.
    for source in [
        "fn f() { if Foo { a: 1 } {} }",
        "fn f() { while Foo { a: 1 } {} }",
        "fn f() { for x in Foo { a: 1 } {} }",
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(tree.root().has_error(), "accepted `{source}`");
        assert_tree(&tree);
    }
}

#[test]
fn rust_tuple_function_types_and_macro_items_keep_trees() {
    let source = "#![doc = include_str!(\"guide.md\")] \
        struct Value { #[doc = \"field\"] field: i32 } \
        struct Tuple(#[doc = \"field\"] pub i32); \
        fn run<F: FnMut(i32) -> i32>(callback: F, pointer: fn(i32) -> i32) { \
        let pair = (callback(1), pointer(2)); let one = (1,); let first = pair.0; \
        notify!(pair, one, async { pointer(3).await }); } \
        module::notify!(true); \
        fn borrowed<T>(value: &impl Clone, mutable: &mut impl Clone) where T::Item: Clone {}";
    let language = Language::rust();
    let tree = Parser::new(language).parse(source).unwrap();
    assert_eq!(tree.statistics().errors, 0, "{}", tree.sexp());
    for (kind, text) in [
        ("tuple_expression", "(callback(1), pointer(2))"),
        ("tuple_expression", "(1,)"),
        ("function_pointer_type", "fn(i32) -> i32"),
        ("callable_trait_bound", "FnMut(i32) -> i32"),
        ("postfix_expression", "pair.0"),
        ("where_predicate", "T::Item: Clone"),
        ("macro_invocation_item", "module::notify!(true);"),
        ("outer_attribute", "#[doc = \"field\"]"),
    ] {
        assert!(
            tree.nodes().iter().any(|node| {
                language.symbol_name(node.symbol) == Some(kind)
                    && source[node.start_byte as usize..node.end_byte as usize].trim_end() == text
            }),
            "missing {kind}: {text}"
        );
    }
    assert_tree(&tree);
}

#[test]
fn rust_invalid_syntax() {
    let mut parser = Parser::new(Language::rust());
    for source in [
        "fn main( {",
        "fn main() { let value = ; }",
        "fn main() {",
        "fn main() { return 1 + }",
        "struct Thing { field: }",
        "fn main() { let x = \"open; }",
        "fn main() { let pair = (1,, 2); }",
        "fn main() { let one = (1,,); }",
        "fn broken(value: fn( -> i32) {}",
        "fn broken<F: FnMut(i32) ->>() {}",
        "fn broken<T>() where T::Item: {}",
    ] {
        let tree = parser.parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted malformed source: {source}"
        );
        assert_tree(&tree);
    }
}

#[test]
fn both_languages_reparse_to_fresh_trees() {
    for (language, before, after, old, new) in [
        (
            Language::python(),
            "def f():\n    return 10\n",
            "def f():\n    return 20\n",
            "10",
            "20",
        ),
        (
            Language::rust(),
            "fn f() -> i32 { 10 }",
            "fn f() -> i32 { 20 }",
            "10",
            "20",
        ),
    ] {
        let mut parser = Parser::new(language);
        parser.parse(before).unwrap();
        let start = before.find(old).unwrap();
        let changed = parser
            .reparse(
                after,
                Edit {
                    start_byte: start as u32,
                    old_end_byte: (start + old.len()) as u32,
                    new_end_byte: (start + new.len()) as u32,
                },
            )
            .unwrap();
        let fresh = Parser::new(language).parse(after).unwrap();
        assert!(!changed.root().has_error());
        assert_eq!(changed.nodes(), fresh.nodes());
        assert_tree(&changed);
    }
}

#[test]
fn python_edits_that_change_indentation_match_fresh_trees() {
    let language = Language::python();
    let source = "def f():\n    if True:\n        return 1\n    return 2\n\nvalue = f()\n";
    let mut parser = Parser::new(language);
    let mut fresh_parser = Parser::new(language);
    for start in 0..=source.len() {
        for replacement in ["", " ", "    ", "\n", "x", "#", "(", ")", "\t"] {
            parser.parse(source).unwrap();
            let end = (start + 1).min(source.len());
            let changed = format!("{}{}{}", &source[..start], replacement, &source[end..]);
            let tree = parser
                .reparse(
                    &changed,
                    Edit {
                        start_byte: start as u32,
                        old_end_byte: end as u32,
                        new_end_byte: (start + replacement.len()) as u32,
                    },
                )
                .unwrap();
            let fresh = fresh_parser.parse(&changed).unwrap();
            assert_eq!(tree.nodes(), fresh.nodes());
            assert_eq!(tree.statistics().reused_tokens, 0);
            assert_tree(&tree);
        }
    }
}

#[test]
fn python_and_rust_trees_keep_named_structure_and_precedence() {
    for (language, source, kinds) in [
        (
            Language::python(),
            "def add(a, b):\n    result = a + b * 2\n    return result\n",
            vec!["function_definition", "assignment", "sum", "product"],
        ),
        (
            Language::rust(),
            "fn add(a: i32, b: i32) -> i32 { let result = a + b * 2; result }",
            vec![
                "function_item",
                "let_statement",
                "additive_expression",
                "multiplicative_expression",
            ],
        ),
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        assert!(!tree.root().has_error());
        for kind in kinds {
            assert!(
                tree.nodes()
                    .iter()
                    .any(|n| language.symbol_name(n.symbol) == Some(kind)),
                "missing {kind}"
            );
        }
        let multiplication = tree.nodes().iter().find(|n| {
            let name = language.symbol_name(n.symbol).unwrap();
            (name == "product" || name == "multiplicative_expression")
                && &source[n.start_byte as usize..n.end_byte as usize] == "b * 2"
        });
        assert!(
            multiplication.is_some(),
            "multiplication must bind before addition"
        );
        assert_tree(&tree);
    }
}

#[test]
fn go_c_sql_html_and_toml_corpus_files_parse_cleanly() {
    for (language, source, required) in [
        (
            Language::go(),
            include_str!("../../../grammars/go/corpus/valid.go"),
            &[
                "source_file",
                "package_clause",
                "import_declaration",
                "interface_type",
                "struct_type",
                "method_declaration",
                "function_declaration",
                "short_var_declaration",
                "for_statement",
                "if_statement",
                "go_statement",
                "defer_statement",
                "switch_statement",
                "composite_literal",
            ][..],
        ),
        (
            Language::c(),
            include_str!("../../../grammars/c/corpus/valid.c"),
            &[
                "source_file",
                "preproc_include",
                "preproc_def",
                "enum_specifier",
                "struct_specifier",
                "function_definition",
                "declaration",
                "for_statement",
                "do_statement",
                "switch_statement",
                "sizeof_expression",
                "cast_expression",
            ][..],
        ),
        (
            Language::sql(),
            include_str!("../../../grammars/sql/corpus/valid.sql"),
            &[
                "source_file",
                "create_table_statement",
                "insert_statement",
                "select_statement",
                "with_clause",
                "common_table_expression",
                "from_clause",
                "join_clause",
                "where_clause",
                "group_by_clause",
                "having_clause",
                "order_by_clause",
                "limit_clause",
                "case_expression",
                "cast_expression",
                "update_statement",
                "delete_statement",
            ][..],
        ),
        (
            Language::html(),
            include_str!("../../../grammars/html/corpus/valid.html"),
            &[
                "document",
                "doctype",
                "element",
                "start_tag",
                "end_tag",
                "void_element",
                "self_closing_element",
                "attribute",
                "comment",
                "text",
            ][..],
        ),
        (
            Language::toml(),
            include_str!("../../../grammars/toml/corpus/valid.toml"),
            &[
                "document",
                "table",
                "array_of_tables",
                "pair",
                "key",
                "array",
                "inline_table",
                "datetime",
            ][..],
        ),
    ] {
        let tree = Parser::new(language).parse(source).unwrap();
        let errors = tree
            .errors()
            .map(|node| {
                (
                    node.byte_range(),
                    String::from_utf8_lossy(node.text()).into_owned(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(tree.statistics().errors, 0, "{errors:?}");
        assert_tree(&tree);
        let sexp = tree.sexp();
        for kind in required {
            assert!(sexp.contains(kind), "missing {kind} in {sexp}");
        }
    }
}

#[test]
fn go_c_sql_html_and_toml_reject_malformed_syntax_and_reparse() {
    for (language, malformed) in [
        (
            Language::go(),
            &[
                "package main\nfunc broken( {\n}\n",
                "package main\nfunc main() {\n    x :=\n}\n",
            ][..],
        ),
        (
            Language::c(),
            &[
                "int main(void) { int x = ; return 0; }",
                "struct Broken { int a }",
            ][..],
        ),
        (
            Language::sql(),
            &["SELECT FROM WHERE;", "CREATE TABLE broken (id INTEGER , );"][..],
        ),
        (
            Language::html(),
            &["<div class=></div>", "<div><span></div>"][..],
        ),
        (
            Language::toml(),
            &["[table\nkey = 1\n", "key = [1, 2,\n"][..],
        ),
    ] {
        let mut parser = Parser::new(language);
        for &source in malformed {
            let tree = parser.parse(source).unwrap();
            assert!(tree.root().has_error(), "accepted malformed {source}");
            assert_tree(&tree);
        }
    }

    for (language, before, after, old, new) in [
        (
            Language::go(),
            "package main\nfunc f() int {\n    return 10\n}\n",
            "package main\nfunc f() int {\n    return 20\n}\n",
            "10",
            "20",
        ),
        (
            Language::c(),
            "int f(void) { return 10; }\n",
            "int f(void) { return 20; }\n",
            "10",
            "20",
        ),
        (
            Language::sql(),
            "SELECT id FROM users WHERE id = 10;\n",
            "SELECT id FROM users WHERE id = 20;\n",
            "10",
            "20",
        ),
        (
            Language::html(),
            "<div class=\"a\">10</div>\n",
            "<div class=\"a\">20</div>\n",
            "10",
            "20",
        ),
        (
            Language::toml(),
            "[server]\nport = 8080\n",
            "[server]\nport = 9090\n",
            "8080",
            "9090",
        ),
    ] {
        let mut parser = Parser::new(language);
        parser.parse(before).unwrap();
        let start = before.find(old).unwrap();
        let changed = parser
            .reparse(
                after,
                Edit {
                    start_byte: start as u32,
                    old_end_byte: (start + old.len()) as u32,
                    new_end_byte: (start + new.len()) as u32,
                },
            )
            .unwrap();
        let fresh = Parser::new(language).parse(after).unwrap();
        assert!(!changed.root().has_error());
        assert_eq!(changed.nodes(), fresh.nodes());
        assert_tree(&changed);
    }
}

#[test]
fn python_expanded_constructs_keep_named_nodes() {
    let source = concat!(
        "@decorator\n",
        "async def fetch(url: str, timeout: float = 1.5) -> dict:\n",
        "    async with client(timeout=timeout) as session:\n",
        "        try:\n",
        "            data = await session.get(url)\n",
        "            if data is not None and \"ok\" not in data:\n",
        "                yield {\"status\": 200, \"rate\": 3.14,}\n",
        "        except Error as err:\n",
        "            raise err\n",
        "        finally:\n",
        "            return {\"done\": True}\n",
    );
    assert_syntax_nodes(
        Language::python(),
        source,
        &[
            ("decorator", "@decorator"),
            (
                "with_statement",
                "async with client(timeout=timeout) as session:\n        try:\n            data = await session.get(url)\n            if data is not None and \"ok\" not in data:\n                yield {\"status\": 200, \"rate\": 3.14,}\n        except Error as err:\n            raise err\n        finally:\n            return {\"done\": True}",
            ),
            (
                "try_statement",
                "try:\n            data = await session.get(url)\n            if data is not None and \"ok\" not in data:\n                yield {\"status\": 200, \"rate\": 3.14,}\n        except Error as err:\n            raise err\n        finally:\n            return {\"done\": True}",
            ),
            (
                "except_clause",
                "except Error as err:\n            raise err",
            ),
            (
                "finally_clause",
                "finally:\n            return {\"done\": True}",
            ),
            ("dict_entry", "\"status\": 200"),
            ("dict_entry", "\"rate\": 3.14"),
            ("argument", "timeout=timeout"),
        ],
        &[
            "async def broken() -> :\n    pass\n",
            "try:\n    x = 1\n",
            "@\ndef f():\n    pass\n",
        ],
    );
}

#[test]
fn wave5_python_tabs_match_walrus_and_del_await() {
    let mut parser = Parser::new(Language::python());
    for valid in [
        "if True:\n\tpass\n",
        "def init(app):\n\n\t@app.route('/test', methods=['GET'])\n\tdef handler():\n\t\treturn 1\n\n\t@app.route('/post', methods=['POST'])\n\tdef post_handler():\n\t\tfor i in range(4):\n\t\t\tprint(i)\n",
        "if True:\n\tx = 1\n        y = 2\n",
        "def check(req):\n    match sfs := req.headers.get('sec-fetch-site'):\n        case 'same-origin' | 'none':\n            return None\n        case _:\n            return sfs\n",
        "def multi(a, b):\n    match x := a, b:\n        case (1, 2):\n            return x\n",
        "async def cleanup(self, key):\n    del (await self._aget_session())[key]\n    del (await self._aget_obj()).attr\n",
    ] {
        let tree = parser.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid Python: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    for invalid in [
        "if True:\n\tpass\n    pass\n",
        "\tx = 1\n",
        "async def bad(self):\n    del (await self._aget_session())\n",
        "match := 1:\n    case 1:\n        pass\n",
        "match x := :\n    case 1:\n        pass\n",
    ] {
        let tree = parser.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid Python: {invalid:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
}

#[test]
fn wave5_java_contextual_sealed_identifier() {
    let mut parser = Parser::new(Language::java());
    for valid in [
        concat!(
            "class Crypto {\n",
            "  byte[] sealed;\n",
            "  void run(byte[] plain, byte[] sealed) {\n",
            "    byte[] out = new byte[plain.length];\n",
            "    sealed = out;\n",
            "    sealed[0] = plain[0];\n",
            "    int n = sealed.length;\n",
            "    consume(plain, sealed, n);\n",
            "  }\n",
            "}\n",
        ),
        concat!(
            "public sealed class Shape permits Circle, Square {}\n",
            "public non-sealed class Circle extends Shape {}\n",
            "public final class Square extends Shape {}\n",
            "sealed interface Expr permits Lit {}\n",
            "final class Lit implements Expr {}\n",
        ),
    ] {
        let tree = parser.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid Java: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    for invalid in [
        "public sealed class {}\n",
        "class C { void f() { byte[] sealed = ; } }\n",
        "public sealed class Shape permits {}\n",
    ] {
        let tree = parser.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid Java: {invalid:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
}

#[test]
fn wave5_rust_contextual_gen_identifier() {
    let mut parser = Parser::new(Language::rust());
    for valid in [
        concat!(
            "use rand::rngs::OsRng;\n",
            "use foo::gen;\n",
            "struct S { gen: u32 }\n",
            "trait Rng { fn gen(&self) -> u64; }\n",
            "fn gen() -> u64 { 1 }\n",
            "fn run(s: S) -> u64 {\n",
            "    let gen = 1;\n",
            "    let mut gen = gen + s.gen;\n",
            "    let a: u64 = OsRng.gen();\n",
            "    let b = OsRng.gen::<u64>();\n",
            "    let c = foo::gen();\n",
            "    let S { gen: g } = S { gen: 2 };\n",
            "    a + b + c + (g as u64) + (gen as u64)\n",
            "}\n",
        ),
        "fn blocks() { let _a = gen { yield 1; }; let _b = gen move { yield 2; }; }\n",
    ] {
        let tree = parser.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid Rust: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    // Verify `gen { ... }` still parses as `gen_block_expression` (not struct literal).
    let gen_block_tree = parser
        .parse("fn f() { let _g = gen { yield 1; }; }\n")
        .unwrap();
    assert!(!gen_block_tree.root().has_error());
    assert!(
        gen_block_tree.sexp().contains("gen_block_expression"),
        "expected gen_block_expression in {}",
        gen_block_tree.sexp()
    );

    for invalid in [
        "fn gen( {}\n",
        "fn f() { let x = OsRng.gen::<(); }\n",
        "fn f() { let g = gen move; }\n",
    ] {
        let tree = parser.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid Rust: {invalid:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
}

#[test]
fn wave5_typescript_and_javascript_spec_constructs() {
    let mut ts = Parser::new(Language::typescript());
    for valid in [
        "type X = typeof import('./foo');\n",
        "type Y = typeof import('pkg').Bar;\n",
        "const m = require('./cli') as typeof import('./cli');\n",
        "const d = require('./export').default as typeof import('./export').default;\n",
        "const b = x as import('./mod').Bar;\n",
        "export { default } from './types';\n",
        "export { default as Foo } from './foo';\n",
        "export { type default as Bar } from './bar';\n",
        "import { default as Baz } from './baz';\n",
        concat!(
            "interface KeywordMembers {\n",
            "  static(root: string, options?: any): any;\n",
            "  static?: string;\n",
            "  as(v: string): number;\n",
            "  from(x: any): any;\n",
            "  import<T>(spec: string): Promise<T>;\n",
            "  default(): void;\n",
            "  type(t: string): any;\n",
            "  get(k: string): any;\n",
            "  set(k: string, v: any): void;\n",
            "  async(): Promise<void>;\n",
            "  readonly(): boolean;\n",
            "  override(): void;\n",
            "  declare(): void;\n",
            "  abstract(): void;\n",
            "  namespace(): void;\n",
            "  module(): void;\n",
            "}\n",
        ),
        "type ObjLit = { static(a: string): any; default?: number; import: string };\n",
        "declare var process: any;\n",
        "export * from './data.json' with { type: 'json' };\n",
        "export { x } from './data.json' with { type: 'json' };\n",
        "import data from './data.json' with { type: 'json' };\n",
        "const out = items.filter(([, { srcRoute }]) => srcRoute == null);\n",
        "const f = (a = 1, b = 2) => a + b;\n",
        "const x = cond ? (a = 1, b = 2) : c;\n",
    ] {
        let tree = ts.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid TypeScript: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    let mut js = Parser::new(Language::javascript());
    for valid in [
        "if (cond) var e = 1;\n",
        "if (cond) a(); else var e = 2;\n",
        "while (cond) var e = 3;\n",
        "for (var i = 0; i < 1; i++) var e = 4;\n",
        "const x = cond ? (a = 1, b = 2) : c;\n",
        "const y = (a, b);\n",
        "const arr = [(a = 1, b = 2)];\n",
        "var toESM = (mod, isNode, target) => (target = mod != null ? create(mod) : {}, copyProps(target, mod));\n",
        "const f = (a = 1, b = 2) => a + b;\n",
        "const g = (a, b,) => a + b;\n",
        "import*as Popper from\"@popperjs/core\";\n",
        "export{default as Alert}from\"./alert.js\";\n",
        "const { static: r, instance: t } = e;\n",
        "const o = new function() { this.constructor = o; };\n",
        "module.exports = function from(u) { return u; };\n",
    ] {
        let tree = js.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid JavaScript: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    // Precedence & disambiguation checks: ternary with paren sequence vs arrow function.
    let ternary = js.parse("const x = cond ? (a = 1, b = 2) : c;\n").unwrap();
    assert!(!ternary.root().has_error());
    assert!(ternary.sexp().contains("conditional_expression"));
    assert!(
        !ternary.sexp().contains("arrow_function"),
        "ternary branch misparsed as arrow_function: {}",
        ternary.sexp()
    );
    let arrow = js.parse("const f = (a = 1, b = 2) => a + b;\n").unwrap();
    assert!(!arrow.root().has_error());
    assert!(arrow.sexp().contains("arrow_function"));

    // Adversarial negative cases: invalid constructs MUST still be rejected.
    for invalid_js in [
        "if (cond) let x = 1;\n",
        "if (cond) const x = 1;\n",
        "const x = (a, b,);\n",
        "const x = cond ? (a = 1,) : c;\n",
        "if (cond) var = 1;\n",
        "export * from './a' with ;\n",
    ] {
        let tree = js.parse(invalid_js).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid JavaScript: {invalid_js:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }

    for invalid_ts in [
        "const x = req as typeof import();\n",
        "interface E { static(: any; }\n",
        "export * from './a' with ;\n",
    ] {
        let tree = ts.parse(invalid_ts).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid TypeScript: {invalid_ts:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
}

#[test]
fn wave6_cpp_spec_constructs_and_precedence() {
    let mut cpp = Parser::new(Language::cpp());
    for valid in [
        // C++11 [dcl.stc] storage-class specifier combinations with thread_local.
        "static thread_local int counter = 0;\n",
        "thread_local static int counter = 0;\n",
        "extern thread_local int counter;\n",
        "thread_local int counter = 1;\n",
        // C++ [dcl.ptr] / [dcl.type.cv] volatile qualifiers on pointers and types.
        "void f() { void *volatile ptr = 0; volatile int x = 1; const volatile int *const volatile p = 0; }\n",
        // C++ [expr.prim.id.qual] global-scope & qualified operator-function-ids.
        "void f() { void *p = ::operator new((size_t)-1); ::operator delete(p); }\n",
        "void f() { void *p = ::operator new[](16); ::operator delete[](p); }\n",
        // C++ [expr.cast] C-style casts with elaborated and qualified type-ids.
        "void f() { void *p = (struct sockaddr *)&addr; int n = (std::size_t)len; }\n",
        "void f() { auto x = (const struct sockaddr *)p; auto y = (const std::string &)s; }\n",
        "void f() { auto x = (std::string::size_type)n; auto y = (std::string *)p; auto z = (::size_t)n; }\n",
        // Function-type template argument inside typedef alongside static thread_local.
        "namespace n { struct Req {}; struct Res {}; struct S { typedef std::function<void(const Req &, Res &)> Handler; }; static thread_local int x = 0; }\n",
        // Adjacent string literal concatenation across lines.
        "void f() { if (strcmp(m, \"part one \" \"part two\\n\") != 0) abort(); }\n",
    ] {
        let tree = cpp.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid C++: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    // Choice-0 precedence checks: parenthesized qualified expressions before binary operators
    // MUST parse as binary expressions, NEVER as C-style casts of unary +/-/*/&.
    for (source, expected_node) in [
        ("int f() { return (std::a) + 1; }\n", "additive_expression"),
        ("int f() { return (std::a) - b; }\n", "additive_expression"),
        (
            "int f() { return (std::a) * b; }\n",
            "multiplicative_expression",
        ),
        (
            "int f() { return (std::a) & b; }\n",
            "bitwise_and_expression",
        ),
    ] {
        let tree = cpp.parse(source).unwrap();
        assert!(!tree.root().has_error(), "{source}\n{}", tree.sexp());
        let sexp = tree.sexp();
        assert!(sexp.contains(expected_node), "{source}\n{sexp}");
        assert!(
            !sexp.contains("c_style_cast_expression"),
            "parenthesized qualified expression misparsed as cast: {source}\n{sexp}"
        );
    }

    let qual_cast = cpp.parse("int f() { return (std::size_t)n; }\n").unwrap();
    assert!(!qual_cast.root().has_error());
    assert!(qual_cast.sexp().contains("c_style_cast_expression"));

    // Adversarial negative cases: member-access `(a.b) x` is NOT a valid cast, malformed casts/operators must fail.
    for invalid in [
        "int f() { return (a.b) x; }\n",
        "int f() { return (struct) x; }\n",
        "int f() { void *p = ::operator (1); }\n",
        "static thread_local = 1;\n",
        "int f() { int *const = 0; }\n",
    ] {
        let tree = cpp.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid C++: {invalid:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
}

#[test]
fn wave6_php_spec_constructs_and_precedence() {
    let mut php = Parser::new(Language::php());
    for valid in [
        // Namespace-qualified boolean/null constants (case-insensitive).
        "<?php if (\\false) { return \\true; } return \\null;\n",
        "<?php if (\\FALSE || namespace\\true) { $x = \\NULL; }\n",
        "<?php class C { private $ok = \\false; const MAP = ['a' => \\true]; public function f($v = \\false): void {} }\n",
        // PHP 7/8 soft & semi-reserved keywords as standalone function names.
        "<?php function readonly($a, $b = true) { return $a; }\n",
        "<?php function object(string $data, string $type = 'unknown'): string { return $data; }\n",
        "<?php function &enum(int $x): int { return $x; }\n",
        // PHP 5.5+ foreach list() destructuring (keyed, unkeyed, nested, empty slots, by-ref).
        "<?php foreach ($items as $k => list($a, $b)) { echo $a; }\n",
        "<?php foreach ($items as list($a, list($b, $c))) { echo $b; }\n",
        "<?php foreach ($items as list(, $second)) { echo $second; }\n",
        "<?php foreach ($items as $k => list(&$x, 'y' => $y)) { $x = $y; }\n",
        // Stacked unary prefix operators with logical NOT.
        "<?php $a = (bool) ! $this->flag; $b = (int) !self::eq($x, $y);\n",
        "<?php if (@!isset($var->{$prop})) { return !(bool) $x; }\n",
        "<?php $z = (bool) ! (int) ! $x; $w = -!$y; $t = ~!$y;\n",
        "<?php $c = (bool) !$x instanceof Foo;\n",
        // PHP 8.4 abstract properties with property hooks.
        "<?php abstract class C { abstract public array $items { get; } abstract protected string $name { get; set; } }\n",
    ] {
        let tree = php.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid PHP: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    // Precedence check: `(bool) !$x instanceof Foo` must retain `instanceof` under unary `!`.
    let prec = php
        .parse("<?php $c = (bool) !$x instanceof Foo;\n")
        .unwrap();
    assert!(!prec.root().has_error());
    assert!(prec.sexp().contains("instanceof_expression"));
    assert!(prec.sexp().contains("logical_not_expression"));

    // Adversarial negative cases: reserved keywords as function names, malformed foreach/hooks/casts.
    for invalid in [
        "<?php function if($a) {}\n",
        "<?php function class($a) {}\n",
        "<?php function return($a) {}\n",
        "<?php foreach ($a as $k => list($x) {}\n",
        "<?php $a = (bool) !;\n",
        "<?php abstract class C { abstract public array $items; }\n",
    ] {
        let tree = php.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid PHP: {invalid:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
}

#[test]
fn wave6_csharp_spec_constructs_and_precedence() {
    let mut cs = Parser::new(Language::csharp());
    for valid in [
        // C# 9 contextual keyword `with` as lambda parameter, variable, and member identifier.
        "class C { void F() { var b = new Browser(with => with.Module<M>()); } }\n",
        "class C { void F() { var b = new Browser((with) => { with.HttpRequest(); }); } }\n",
        "class C { void F() { var b = new Browser(async with => await with.Run()); } }\n",
        "class C { void F() { var b = ctx ?? (with => { }); } }\n",
        "class C { void F() { var with = 1; var y = with + 2; } }\n",
        // Record `with`-expressions MUST remain intact alongside contextual `with` identifiers.
        "class C { void F() { var b = a with { Prop = 1 }; var c = (a) with { Prop = 2 }; } }\n",
        // C# 15 collection-expression `with(...)` MUST remain intact.
        "class C { void F() { var a = (List<int>)[1, 2]; var b = (List<int>)[..xs]; var c = [with(10), 1, 2]; } }\n",
        // Parenthesized cast followed by indexer and member invocation (must NOT commit to cast-of-collection).
        "class C { void F() { ((IReadOnlyDictionary<string, object>)env)[typeof(object).FullName].ShouldBeSameAs(expected); } }\n",
        "class C { void F() { (arr)[0].ToString(); } }\n",
        // Ternary `<` and LINQ `where x is T select x as T`.
        "class C { void F() { int max = length < 0 ? reader.FieldCount : startBound + length; } }\n",
        "class C { void F() { var q = from x in items where x is IDisposable select x as IDisposable; } }\n",
    ] {
        let tree = cs.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid C#: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    // Disambiguation checks: `a with { Prop = 1 }` is `switch_with_expression`;
    // `((Dict<string, object>)env)[k].Foo()` is indexed `postfix_expression`, NOT `collection_expression`.
    let with_expr = cs
        .parse("class C { void F() { var b = a with { Prop = 1 }; } }\n")
        .unwrap();
    assert!(!with_expr.root().has_error());
    assert!(with_expr.sexp().contains("switch_with_expression"));

    let cast_idx = cs
        .parse("class C { void F() { ((Dict<string, object>)env)[k].Foo(); } }\n")
        .unwrap();
    assert!(!cast_idx.root().has_error());
    assert!(cast_idx.sexp().contains("postfix_expression"));
    assert!(
        !cast_idx.sexp().contains("collection_expression"),
        "cast-indexer misparsed as collection_expression: {}",
        cast_idx.sexp()
    );

    // Adversarial negative cases: C# 10 attributes require parenthesized lambda params (`[Attr] with => 1` is CS8916),
    // malformed `with` expressions and unclosed casts must fail.
    for invalid in [
        "class C { void F() { var f = [Attr] with => 1; } }\n",
        "class C { void F() { var b = a with { Prop = ; }; } }\n",
        "class C { void F() { ((Dict<string, object>)env)[.Foo(); } }\n",
    ] {
        let tree = cs.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid C#: {invalid:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
}

#[test]
fn wave6_c_spec_constructs_and_precedence() {
    let mut c = Parser::new(Language::c());
    for valid in [
        // C99 §6.10.3 leading empty macro arguments on macro invocations.
        "ph_gen(, edata_avail, edata_t, avail_link, edata_comp)\n",
        "rb_gen(,, a, b)\n",
        "void f(void) { MACRO(, a) MACRO(,, a, b) }\n",
        // Macro arguments containing brace initializers, statements, and declarations.
        "void f(void) { item_t x INIT({0}); item_t y INIT({ .a = 1, .b = {2} }); }\n",
        "void f(void) { VERBOSE(const char *txt); VERBOSE(char buffer[64]); }\n",
        "void f(void) { IGNORE_DEPRECATION(free_chain(p);) return; }\n",
        // C99 §6.7.2/§6.7.3 post-void cv-qualifiers in parameters.
        "static int cmp(void const **a, void volatile *b) { return a == (void const **)b; }\n",
        // C-style casts with unresolved qualifier macros.
        "void f(void) { p = (z_const Bytef *)buf; }\n",
        // Preprocessor conditionals inside parameter lists, bitwise-OR chains, and storage declarations.
        "int f(int a,\n#ifdef USE_EXTRA\nint b,\n#endif\nint c) { return a + c; }\n",
        "void f(void) { flags = F_A\n#ifdef USE_B\n | F_B\n#endif\n ; }\n",
        "static\n#ifndef TEST\nint x = 1;\n#endif\n",
    ] {
        let tree = c.parse(valid).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid C: {valid:?}\n{}",
            tree.sexp()
        );
        assert_eq!(tree.statistics().errors, 0);
        assert_tree(&tree);
    }

    // Disambiguation checks: `f()` stays empty argument list; `{0}` vs `{ stmt(); }` stay distinct.
    let zero_arg = c.parse("void f(void) { g(); }\n").unwrap();
    assert!(!zero_arg.root().has_error());
    assert!(zero_arg.sexp().contains("argument_list"));

    let init_arg = c.parse("void f(void) { M({0, 1}); }\n").unwrap();
    assert!(!init_arg.root().has_error());
    let stmt_arg = c.parse("void f(void) { M({ x = 1; }); }\n").unwrap();
    assert!(!stmt_arg.root().has_error());
    assert!(stmt_arg.sexp().contains("compound_statement"));

    // Adversarial negative cases: invalid C syntax and empty args in ordinary calls/includes must fail.
    for invalid in [
        "void f(void) { int x = 1 + ; }\n",
        "void f(void) { foo(1 2); }\n",
        "void f(void) { call(,); }\n",
        "#include MACRO(arg1,, arg2)\n",
        "void f(void) { M({ 0; 1 }); }\n",
        "static int cmp(void const) { return 0; }\n",
    ] {
        let tree = c.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid C: {invalid:?}\n{}",
            tree.sexp()
        );
        assert_tree(&tree);
    }
}
