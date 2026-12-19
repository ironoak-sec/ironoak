use ironoak::{Edit, Language, Parser};

use crate::build;

fn parser() -> Parser<'static> {
    let owned = Box::leak(Box::new(build()));
    Parser::new(Language::from_grammar(owned).unwrap())
}

#[test]
fn declarations_control_flow_and_expressions_keep_real_nodes() {
    let source = "package demo.core;\nimport java.util.List;\npublic class Box<T> { private int size = 1 + 2 * 3; public T get(int i) { while (true) return values; } T[] values; }";
    let tree = parser().parse(source).unwrap();
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    let sexp = tree.sexp();
    for kind in [
        "compilation_unit",
        "class_declaration",
        "field_declaration",
        "method_declaration",
        "block",
        "while",
        "additive_expression",
        "multiplicative_expression",
    ] {
        assert!(sexp.contains(kind), "missing {kind}: {sexp}");
    }
    for node in tree.nodes() {
        assert!(node.start_byte <= node.end_byte);
        assert!(node.end_byte as usize <= source.len());
    }
}

#[test]
fn lambdas_annotations_and_generic_types_parse() {
    let source = "@Deprecated public interface Mapper<T> { T map(T value); } @interface Tag {} class Use { void run() { Mapper<String> m = x -> x; } }";
    let tree = parser().parse(source).unwrap();
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert!(tree.sexp().contains("annotation_type_declaration"));
    let image = Language::from_grammar(&build()).unwrap().to_bytes();
    let restored = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
    let restored_tree = Parser::new(restored.language()).parse(source).unwrap();
    assert_eq!(tree.nodes(), restored_tree.nodes());
}

#[test]
fn malformed_annotation_type_declarations_are_rejected() {
    for source in [
        "@interface {}",
        "@interface Tag { void value( }",
        "class X { @interface {} }",
    ] {
        let tree = parser().parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted {source}: {}",
            tree.sexp()
        );
    }
}

#[test]
fn bounded_wildcards_keep_type_arguments_and_expression_precedence() {
    let source = "class Bounds { Class<?> any; Class<? extends TestCase> upper; Map<String, ? super Number> lower; int value = 1 + 2 * 3; }";
    let tree = parser().parse(source).unwrap();
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    let sexp = tree.sexp();
    assert!(sexp.contains("type_argument"), "{}", sexp);
    assert!(sexp.contains("type_argument_list"), "{}", sexp);
    assert!(sexp.contains("additive_expression"), "{}", sexp);
    assert!(sexp.contains("multiplicative_expression"), "{}", sexp);
    let nodes = tree.nodes();
    for node in nodes {
        assert!(node.start_byte <= node.end_byte);
        assert!(node.end_byte as usize <= source.len());
    }
    assert!(nodes.iter().any(|node| {
        node.end_byte as usize - node.start_byte as usize == "Class<? extends TestCase>".len()
    }));

    for source in [
        "class X { Class<? extends> value; }",
        "class X { Class<? super> value; }",
        "class X { Class<? extends TestCase,> value; }",
    ] {
        let tree = parser().parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted {source}: {}",
            tree.sexp()
        );
    }
}

#[test]
fn explicit_constructor_invocations_keep_argument_nodes() {
    let source = "class Calls { Calls() { super(test); } Calls(int value) { this(value); } }";
    let tree = parser().parse(source).unwrap();
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    let sexp = tree.sexp();
    assert!(sexp.contains("argument_list"), "{}", sexp);
    assert!(sexp.contains("postfix_expression"), "{}", sexp);
    assert!(sexp.contains("qualified_name"), "{}", sexp);

    for source in [
        "class X { X() { super(,); } }",
        "class X { X() { this(1,); } }",
    ] {
        let tree = parser().parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted {source}: {}",
            tree.sexp()
        );
    }
}

#[test]
fn void_methods_with_throws_keep_parameter_and_body_nodes() {
    let source = "class DeclaresThrows { void first() throws IOException {} void second(int value) throws IOException, IllegalStateException { int result = value + 1; } }";
    let tree = parser().parse(source).unwrap();
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    let sexp = tree.sexp();
    for kind in [
        "method_declaration",
        "parameters",
        "throws_list",
        "qualified_name",
        "block",
        "additive_expression",
    ] {
        assert!(sexp.contains(kind), "missing {kind}: {sexp}");
    }
    for node in tree.nodes() {
        assert!(node.start_byte <= node.end_byte);
        assert!(node.end_byte as usize <= source.len());
    }

    for source in [
        "class X { void f() throws {} }",
        "class X { void f() throws IOException, {} }",
    ] {
        let tree = parser().parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted {source}: {}",
            tree.sexp()
        );
    }
}

#[test]
fn rejects_incomplete_declarations_and_reparses_expression_edits() {
    let mut parser = parser();
    for source in [
        "class {",
        "class Broken { void f( { }",
        "package x",
        "class X { int value = ; }",
    ] {
        let tree = parser.parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted {source}: {}",
            tree.sexp()
        );
    }
    let source = "class X { int value = 1; }";
    let tree = parser.parse(source).unwrap();
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    let changed = "class X { int value = 3; }";
    let edit = Edit {
        start_byte: 22,
        old_end_byte: 23,
        new_end_byte: 23,
    };
    let incremental = parser.reparse(changed, edit).unwrap();
    let fresh = Parser::new(Language::from_grammar(Box::leak(Box::new(build()))).unwrap())
        .parse(changed)
        .unwrap();
    assert_eq!(incremental.nodes(), fresh.nodes());
}

#[test]
fn statements_and_unnamed_methods_parse_at_program_root() {
    for source in [
        "null;",
        "value = 1;",
        "if (x) y;",
        "true;",
        "false;",
        "1 + 2;",
        "42;",
        "String.class;",
    ] {
        let tree = parser().parse(source).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected {source}: {}",
            tree.sexp()
        );
    }

    for source in ["if (true)", "value = ;"] {
        let tree = parser().parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted {source}: {}",
            tree.sexp()
        );
    }

    let source = "void main() {}";
    let tree = parser().parse(source).unwrap();
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert!(tree.sexp().contains("method_declaration"));
}

#[test]
fn comments_and_numeric_literal_families_keep_source_spans() {
    let source = "// line comment\n/* block comment */ class Literals { long hex = 0xFFL; int binary = 0b1010; double scaled = 1.25e-3; char newline = '\\n'; String text = \"ok\"; }";
    let tree = parser().parse(source).unwrap();
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert!(tree.sexp().contains("number_literal"));
    for node in tree.nodes() {
        assert!(node.start_byte <= node.end_byte);
        assert!(node.end_byte as usize <= source.len());
    }
}

#[test]
fn junit_annotation_array_values_and_defaults_keep_full_trees() {
    let sources = [
        include_str!(
            "../../../dataset/java/upstream/junit4/src/main/java/org/junit/experimental/theories/DataPoint.java"
        ),
        include_str!(
            "../../../dataset/java/upstream/junit4/src/main/java/org/junit/experimental/theories/DataPoints.java"
        ),
    ];
    let expected_lengths = [2116, 2556];
    let image = Language::from_grammar(&build()).unwrap().to_bytes();
    let restored = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
    let mut parser = parser();
    for (source, expected_len) in sources.into_iter().zip(expected_lengths) {
        assert_eq!(source.len(), expected_len);
        let tree = parser.parse(source).unwrap();
        assert!(!tree.root().has_error(), "{}", tree.sexp());
        assert_eq!(tree.source(), source);
        assert_eq!(tree.root().byte_range(), 0..source.len());
        let nodes = tree.nodes();
        assert!(nodes.iter().any(|node| node.start_byte == 0));
        assert_eq!(
            nodes.iter().map(|node| node.end_byte as usize).max(),
            Some(source.len())
        );
        for node in nodes {
            assert!(node.start_byte <= node.end_byte);
            assert!(node.end_byte as usize <= source.len());
            assert!(source.is_char_boundary(node.start_byte as usize));
            assert!(source.is_char_boundary(node.end_byte as usize));
        }
        let sexp = tree.sexp();
        for kind in [
            "annotation_array_values",
            "annotation_element",
            "type_argument_list",
        ] {
            assert!(sexp.contains(kind), "missing {kind}: {sexp}");
        }
        let target = source.find("@Target(").unwrap() + "@Target".len();
        let target_end = source[target..].find(')').unwrap() + target + 1;
        let target_node = tree
            .root()
            .named_descendant_for_byte_range(target, target_end);
        assert_eq!(target_node.kind(), "annotation_arguments");
        assert_eq!(target_node.text(), &source.as_bytes()[target..target_end]);

        let values_start = source.find("FIELD, METHOD").unwrap();
        let values_end = values_start + "FIELD, METHOD".len();
        let values_node = target_node
            .named_children()
            .find(|node| node.kind() == "annotation_array_values")
            .unwrap();
        assert_eq!(values_node.kind(), "annotation_array_values");
        assert_eq!(values_node.byte_range(), values_start..values_end);
        assert_eq!(values_node.text(), b"FIELD, METHOD");

        for declaration in [
            "String[] value() default {};",
            "Class<? extends Throwable>[] ignoredExceptions() default {};",
        ] {
            let start = source.find(declaration).unwrap();
            let end = start + declaration.len();
            let node = tree.root().named_descendant_for_byte_range(start, end);
            assert_eq!(node.kind(), "annotation_element");
            assert_eq!(node.text(), declaration.as_bytes());
        }

        let restored_tree = Parser::new(restored.language()).parse(source).unwrap();
        assert_eq!(nodes, restored_tree.nodes());

        let declaration = "String[] value() default {};";
        let name_start = source.find(declaration).unwrap() + "String[] ".len();
        let changed = source.replacen(
            "String[] value() default {};",
            "String[] label() default {};",
            1,
        );
        let edit = Edit {
            start_byte: name_start as u32,
            old_end_byte: (name_start + "value".len()) as u32,
            new_end_byte: (name_start + "label".len()) as u32,
        };
        let reparsed = parser.reparse(&changed, edit).unwrap();
        let mut fresh_parser =
            Parser::new(Language::from_grammar(Box::leak(Box::new(build()))).unwrap());
        let fresh = fresh_parser.parse(&changed).unwrap();
        assert_eq!(reparsed.nodes(), fresh.nodes());
    }
}

#[test]
fn annotation_array_values_accept_elements_but_reject_malformed_defaults() {
    for source in [
        "@A({}) class X {}",
        "@A({ONE, TWO}) class X {}",
        "@A({ONE,}) class X {}",
        "@Tag({FIELD, METHOD,}) class X {}",
        "@interface X { String[] value() default {}; Class<? extends Throwable>[] ignored() default {}; }",
        "@interface X { int[] value() default {1,}; }",
    ] {
        let tree = parser().parse(source).unwrap();
        assert!(!tree.root().has_error(), "{}", tree.sexp());
    }
    for source in [
        "@interface X { String[] value() default {,}; }",
        "@Tag({,FIELD}) class X {}",
        "@interface Tag { int[] value() default {,1}; }",
        "class X { String value() default {}; }",
        "class X { int value() default 1; }",
        "@interface X { String value(String argument); }",
    ] {
        let tree = parser().parse(source).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted {source}: {}",
            tree.sexp()
        );
    }
}

#[test]
fn contextual_keywords_in_unparenthesized_lambdas_and_method_calls() {
    let mut parser = parser();
    let image = Language::from_grammar(&build()).unwrap().to_bytes();
    let restored = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
    let mut restored_parser = Parser::new(restored.language());

    let all_contextual = [
        "record",
        "module",
        "open",
        "opens",
        "requires",
        "exports",
        "provides",
        "uses",
        "to",
        "with",
        "transitive",
        "sealed",
        "permits",
        "yield",
        "when",
        "var",
    ];
    for kw in all_contextual {
        for source in [
            format!("class C {{ void f() {{ g({kw} -> {kw}); }} }}"),
            format!("class C {{ void f() {{ g(({kw}) -> {kw}); }} }}"),
            format!("class C {{ void f() {{ g({kw} -> {{ return {kw}; }}); }} }}"),
            format!("class C {{ void f() {{ g({kw} -> {kw}.toString()); }} }}"),
            format!("class C {{ void f() {{ this.{kw}(1); }} }}"),
        ] {
            let tree = parser.parse(&source).unwrap();
            assert!(
                !tree.root().has_error(),
                "rejected valid contextual keyword {kw}: {source}\n{}",
                tree.sexp()
            );
            assert!(
                tree.sexp().contains("lambda_expression")
                    || source.contains(&format!("this.{kw}(")),
                "unexpected tree for {source}: {}",
                tree.sexp()
            );
            for node in tree.nodes() {
                assert!(node.start_byte <= node.end_byte);
                assert!(node.end_byte as usize <= source.len());
            }
            let rt = restored_parser.parse(&source).unwrap();
            assert_eq!(tree.nodes(), rt.nodes(), "round-trip mismatch for {source}");
        }
    }

    // All contextual keywords except `yield` are valid `UnqualifiedMethodIdentifier`s (JLS §3.8 / §15.12).
    for kw in all_contextual.into_iter().filter(|kw| *kw != "yield") {
        for source in [
            format!("class C {{ void f() {{ {kw}(); }} }}"),
            format!("class C {{ void f() {{ {kw}(1, 2); }} }}"),
            format!("class C {{ Object f() {{ return {kw}(1); }} }}"),
            format!("class C {{ void f() {{ var r = {kw}(1).toString(); }} }}"),
            format!("class C {{ void f() {{ g({kw} -> {kw}({kw})); }} }}"),
        ] {
            let tree = parser.parse(&source).unwrap();
            assert!(
                !tree.root().has_error(),
                "rejected valid unqualified method call {kw}: {source}\n{}",
                tree.sexp()
            );
            assert!(
                tree.sexp().contains("arguments"),
                "missing arguments node for {source}: {}",
                tree.sexp()
            );
            let rt = restored_parser.parse(&source).unwrap();
            assert_eq!(tree.nodes(), rt.nodes(), "round-trip mismatch for {source}");
        }
    }

    // Preserve declaration, module, switch/yield, var, sealed, and Choice-0 precedence forms.
    for source in [
        "record Point(int x, int y) { Point { if (x < 0) throw new IllegalArgumentException(); } }",
        "open module com.example.app { requires transitive java.base; requires static java.logging; exports com.example.api to com.example.client; opens com.example.internal to java.base; uses java.lang.Runnable; provides java.lang.Runnable with com.example.Task; }",
        "sealed interface Shape permits Circle, Rect {} final class Circle implements Shape {} non-sealed class Rect implements Shape {}",
        "class C { int f(int x) { var v = 1; return switch (x) { case 1: yield v; case 2: yield (x + 1); case 3: yield ++x; default: yield 1 + 2 * 3; }; } }",
        "class C { int f(Object x) { return switch (x) { case String s when s.isEmpty() -> 0; case Integer i when i > 0 -> 1 + 2 * 3; default -> 2; }; } }",
        "class C { int f(int x, int yield) { return switch (x) { case 1: yield yield; case 2 -> yield; default -> yield + 1; }; } }",
        "class C { void f(boolean cond) { g((Function<String, String>) record -> record, cond ? a : module -> module); } }",
        "class C { void f() { record(open(module(sealed(1)))); new Box(record(1), open(2), module(3), sealed(4)); obj.<String>record(1); } }",
        "class C { void f(int x) { g(switch (x) { case 1 -> record -> record; default -> yield -> yield + 1; }); } }",
        "class C { void f(int x) { switch (x) { case 1: yield(); case 2: yield(1, 2); default: yield 3; } } }",
    ] {
        let tree = parser.parse(source).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid Java: {source}\n{}",
            tree.sexp()
        );
        if source.contains("1 + 2 * 3") {
            let sexp = tree.sexp();
            assert!(sexp.contains("additive_expression"), "{sexp}");
            assert!(sexp.contains("multiplicative_expression"), "{sexp}");
        }
    }

    // Adversarial negative tests: reserved keywords, non-identifier `non-sealed`, JLS §3.8 `yield(...)`,
    // and malformed contextual declarations must still be rejected.
    for invalid in [
        "class C { void f() { g(class -> 1); } }",
        "class C { void f() { g(return -> 1); } }",
        "class C { void f() { g(for -> 1); } }",
        "class C { void f() { g(if -> 1); } }",
        "class C { void f() { g(null -> 1); } }",
        "class C { void f() { g(true -> 1); } }",
        "class C { void f() { g(false -> 1); } }",
        "class C { void f() { g(non-sealed -> 1); } }",
        "class C { void f() { g(var x -> x); } }",
        "class C { void f() { class(1); } }",
        "class C { void f() { return(1, 2); } }",
        "class C { void f() { if(1, 2); } }",
        "class C { void f() { for(1); } }",
        "class C { void f() { new(1); } }",
        "class C { void f() { non-sealed(1); } }",
        "class C { int f() { yield; } }",
        "class C { int f() { return yield(1); } }",
        "record() {}",
        "module() {}",
        "open() module m {}",
        "sealed() class C {}",
        "module m { requires ; }",
        "module m { requires transitive static ; }",
        "record Point() { int x = ; }",
        "class C { int f(Object x) { return switch (x) { case String when -> 1; default -> 0; }; } }",
    ] {
        let tree = parser.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid Java: {invalid}\n{}",
            tree.sexp()
        );
    }
}

#[test]
fn varargs_type_use_annotations_follow_jls() {
    let mut parser = parser();
    let image = Language::from_grammar(&build()).unwrap().to_bytes();
    let restored = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
    let mut restored_parser = Parser::new(restored.language());

    for (source, expected_param) in [
        (
            "class V { void f(Object @Nullable... arguments) {} }",
            "Object @Nullable... arguments",
        ),
        (
            "class V { void f(Object @Nullable ... arguments) {} }",
            "Object @Nullable ... arguments",
        ),
        (
            "class V { void f(Object @A @B... arguments) {} }",
            "Object @A @B... arguments",
        ),
        (
            "class V { void f(Object @A@B... arguments) {} }",
            "Object @A@B... arguments",
        ),
        (
            "class V { void f(Object @pkg.Nullable(\"reason\")... arguments) {} }",
            "Object @pkg.Nullable(\"reason\")... arguments",
        ),
        (
            "class V { void f(Object @A(value = {\"a\", \"b\"}) ... arguments) {} }",
            "Object @A(value = {\"a\", \"b\"}) ... arguments",
        ),
        (
            "class V { void f(@A Object @B... arguments) {} }",
            "@A Object @B... arguments",
        ),
        (
            "class V { void f(final Object @Nullable... arguments) {} }",
            "final Object @Nullable... arguments",
        ),
        (
            "class V { void f(@SuppressWarnings(\"unchecked\") final @A Object @B... arguments) {} }",
            "@SuppressWarnings(\"unchecked\") final @A Object @B... arguments",
        ),
        (
            "class V { void f(String @A [] @B... arguments) {} }",
            "String @A [] @B... arguments",
        ),
        (
            "class V { void f(String @A [] @B [] @C... arguments) {} }",
            "String @A [] @B [] @C... arguments",
        ),
        (
            "class V { void f(String[] @Nullable... arguments) {} }",
            "String[] @Nullable... arguments",
        ),
        (
            "class V { void f(int @Nullable... values) {} }",
            "int @Nullable... values",
        ),
        (
            "class V { void f(int[] @A [] @B... values) {} }",
            "int[] @A [] @B... values",
        ),
        (
            "class V { void f(List<@NonNull String> @Nullable... items) {} }",
            "List<@NonNull String> @Nullable... items",
        ),
        (
            "class V { void f(Map.@NonNull Entry<String, Object> @Nullable... entries) {} }",
            "Map.@NonNull Entry<String, Object> @Nullable... entries",
        ),
        (
            "class V { V(Object @Nullable... arguments) {} }",
            "Object @Nullable... arguments",
        ),
        (
            "interface I { void f(Object @Nullable... arguments); }",
            "Object @Nullable... arguments",
        ),
        (
            "record R(Object @Nullable... arguments) {}",
            "Object @Nullable... arguments",
        ),
        (
            "class V { <T> void f(T @Nullable... record) {} }",
            "T @Nullable... record",
        ),
        (
            "class V { void f() { var fn = (Object @Nullable... args) -> args.length; } }",
            "Object @Nullable... args",
        ),
        (
            "class V { void f(String @A []... arguments) {} }",
            "String @A []... arguments",
        ),
        (
            "class V { void f(String @A [] arguments) {} }",
            "String @A [] arguments",
        ),
    ] {
        let tree = parser.parse(source).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid annotated varargs: {source}\n{}",
            tree.sexp()
        );
        let start = source.find(expected_param).unwrap();
        let end = start + expected_param.len();
        let node = tree.root().named_descendant_for_byte_range(start, end);
        assert_eq!(node.kind(), "parameter", "for {source}: {}", tree.sexp());
        assert_eq!(node.text(), expected_param.as_bytes());
        let rt = restored_parser.parse(source).unwrap();
        assert_eq!(tree.nodes(), rt.nodes(), "round-trip mismatch for {source}");
    }

    for invalid in [
        "class V { void f(Object @Nullable arguments) {} }",
        "class V { void f(Object @Nullable...) {} }",
        "class V { void f(Object @Nullable... arguments[]) {} }",
        "class V { void f(Object @ ... arguments) {} }",
        "class V { void f(Object @Nullable @ ... arguments) {} }",
        "class V { void f(Object @Nullable.. arguments) {} }",
        "class V { void f(@Nullable... arguments) {} }",
        "class V { void f(Object @Nullable... 123) {} }",
        "class V { void f(Object @Nullable ... class) {} }",
    ] {
        let tree = parser.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid varargs annotation syntax: {invalid}\n{}",
            tree.sexp()
        );
    }
}

#[test]
fn module_import_declarations_follow_jls_25() {
    let mut parser = parser();
    let image = Language::from_grammar(&build()).unwrap().to_bytes();
    let restored = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
    let mut restored_parser = Parser::new(restored.language());

    for source in [
        "import module java.base;",
        "import module org.junit.start;\nvoid main() { JUnit.run(); }\n",
        "package p;\nimport module org.junit.jupiter.api;\nclass T { @Test void m() {} }\n",
        "import module my.module.name;",
        // Contextual `module` as package/type name must remain valid.
        "import module.Foo;",
        "import module.Foo.*;",
        // Compact source file combining module import with annotated top-level methods.
        "import module org.junit.start;\nvoid main() {\n    JUnit.run();\n}\n@Test\nvoid addition() {\n    Assertions.assertEquals(2, 1 + 1);\n}\n",
    ] {
        let tree = parser.parse(source).unwrap();
        assert!(
            !tree.root().has_error(),
            "rejected valid module import syntax: {source}\n{}",
            tree.sexp()
        );
        let rt = restored_parser.parse(source).unwrap();
        assert_eq!(tree.nodes(), rt.nodes(), "round-trip mismatch for {source}");
    }

    // Adversarial negative tests: JLS §7.5.5 forbids wildcards and `static` on module imports,
    // and malformed qualified names must still be rejected.
    for invalid in [
        "import module java.base.*;",
        "import static module java.base;",
        "import module static java.base;",
        "import module 123;",
        "import module java.base.;",
        "import module java.base",
        "import module class;",
        "@Test 123;",
        "@Test void;",
    ] {
        let tree = parser.parse(invalid).unwrap();
        assert!(
            tree.root().has_error(),
            "accepted invalid module import syntax: {invalid}\n{}",
            tree.sexp()
        );
    }
}
