use ironoak::{Language, Parser};

use crate::owned_grammar;

fn parser() -> Parser<'static> {
    // The grammar tables use OnceLock storage and remain live for this test process.
    let language = Language::from_grammar(owned_grammar()).expect("valid grammar");
    Parser::new(language)
}

#[test]
fn dapper_handlers_source_parses_with_exact_source() {
    let source =
        include_str!("../../../dataset/csharp/upstream/dapper/Dapper.EntityFramework/Handlers.cs");
    let mut parser = parser();
    let tree = parser.parse(source).expect("parse Dapper source");
    assert!(
        !tree.root().has_error(),
        "{} root children: {:?}",
        tree.sexp(),
        tree.root()
            .children()
            .map(|node| (node.kind(), node.byte_range()))
            .collect::<Vec<_>>()
    );
    assert_eq!(tree.source(), source);
    assert_eq!(tree.root().text(), source.as_bytes());
    assert!(tree.sexp().contains("namespace_declaration"));
    assert!(tree.sexp().contains("method_declaration"));
    assert!(tree.sexp().contains("expression_statement"));

    let method_signature = "public static void Register()";
    let start = source.find(method_signature).expect("Register method span");
    let end = start
        + source[start..]
            .find("        }")
            .expect("Register method end")
        + "        }".len();
    let method = tree.root().descendant_for_byte_range(start, end);
    assert_eq!(method.kind(), "method_declaration");
    assert_eq!(method.byte_range(), start..end);
    assert_eq!(&source.as_bytes()[start..end], method.text());
    assert!(method.text().starts_with(method_signature.as_bytes()));
    assert!(
        method
            .text()
            .windows(b"DbGeometryHandler.Default".len())
            .any(|window| window == b"DbGeometryHandler.Default")
    );

    let malformed = "class C { public void F( { } }";
    let tree = parser
        .parse(malformed)
        .expect("error recovery returns a tree");
    assert!(tree.root().has_error(), "{}", tree.sexp());
    assert_eq!(tree.source(), malformed);
    assert_eq!(tree.root().text(), malformed.as_bytes());
}

#[test]
fn declarations_and_expression_bodies_keep_exact_source() {
    let source = "using System;\nnamespace Demo { [Marker(1)] public class Counter { int value = 1; public Counter(int start) { value = start; } public event Action Changed; public int Current { get; set; } public int Add(int n) { value = value + n; return value; } public int Compare(int n) { int result = n; if (n > value) return result; else return value; } } }";
    let mut parser = parser();
    let tree = parser.parse(source).expect("parse source");
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert_eq!(tree.source(), source);
    assert!(tree.sexp().contains("method_declaration"));
    assert!(tree.sexp().contains("local_declaration"));
    assert!(tree.sexp().contains("additive_expression"));
    let method_source = "public int Add(int n) { value = value + n; return value; }";
    let start = source.find(method_source).expect("method source span");
    let method = tree
        .root()
        .descendant_for_byte_range(start, start + method_source.len());
    assert_eq!(method.kind(), "method_declaration");
    assert_eq!(method.byte_range(), start..start + method_source.len());
    assert_eq!(method.text(), method_source.as_bytes());
    let constructor_source = "public Counter(int start) { value = start; }";
    let start = source
        .find(constructor_source)
        .expect("constructor source span");
    let constructor = tree
        .root()
        .descendant_for_byte_range(start, start + constructor_source.len());
    assert_eq!(constructor.kind(), "constructor_declaration");
    assert_eq!(
        constructor.byte_range(),
        start..start + constructor_source.len()
    );
    assert_eq!(constructor.text(), constructor_source.as_bytes());
    assert_eq!(tree.root().text(), source.as_bytes());
}

#[test]
fn malformed_parameter_list_is_not_accepted_as_a_clean_tree() {
    let source = "class C { int F(int x { return x; } }";
    let mut parser = parser();
    let tree = parser.parse(source).expect("error recovery returns a tree");
    assert!(tree.root().has_error(), "{}", tree.sexp());
    assert_eq!(tree.source(), source);
}

#[test]
fn generic_base_types_keep_structure_and_source_span() {
    let source = "namespace Demo { class Base<T> {} class Derived : Base<T>, IWorker {} }";
    let mut parser = parser();
    let tree = parser.parse(source).expect("parse source");
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert!(
        tree.sexp().contains("base_type_arguments"),
        "{}",
        tree.sexp()
    );

    let base_source = "Base<T>";
    let start = source.rfind(base_source).expect("generic base span");
    let base = tree
        .root()
        .descendant_for_byte_range(start, start + base_source.len());
    assert_eq!(base.kind(), "base_type");
    assert_eq!(base.byte_range(), start..start + base_source.len());
    assert_eq!(base.text(), base_source.as_bytes());

    let malformed = "namespace Demo { class Derived : Base<T {} }";
    let tree = parser
        .parse(malformed)
        .expect("error recovery returns a tree");
    assert!(tree.root().has_error(), "{}", tree.sexp());
    assert_eq!(tree.source(), malformed);
}

#[test]
fn nullable_member_types_keep_structure_and_source_span() {
    let source =
        "namespace Demo { class Holder { string? Name { get; set; } DbConnection? connection; } }";
    let mut parser = parser();
    let tree = parser.parse(source).expect("parse source");
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert!(
        tree.sexp().contains("nullable_member_type"),
        "{}",
        tree.sexp()
    );

    let nullable_source = "string?";
    let start = source.find(nullable_source).expect("nullable type span");
    let nullable = tree
        .root()
        .descendant_for_byte_range(start, start + nullable_source.len());
    assert_eq!(nullable.kind(), "nullable_member_type");
    assert_eq!(nullable.byte_range(), start..start + nullable_source.len());
    assert_eq!(nullable.text(), nullable_source.as_bytes());

    let malformed = "class Holder { string? { get; set; } }";
    let tree = parser
        .parse(malformed)
        .expect("error recovery returns a tree");
    assert!(tree.root().has_error(), "{}", tree.sexp());
    assert_eq!(tree.source(), malformed);
}

#[test]
fn reparse_after_literal_edit_preserves_source_image() {
    let before = "class C { int Value = 1; }";
    let after = "class C { int Value = 12; }";
    let start = before.find('1').expect("literal") as u32;
    let mut parser = parser();
    let initial = parser.parse(before).expect("initial parse");
    assert!(!initial.root().has_error(), "{}", initial.sexp());
    let tree = parser
        .reparse(
            after,
            ironoak::Edit {
                start_byte: start,
                old_end_byte: start + 1,
                new_end_byte: start + 2,
            },
        )
        .expect("reparse literal edit");
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert_eq!(tree.source(), after);
    assert_eq!(tree.root().text(), after.as_bytes());
}

#[test]
fn feature_support_nullable_types_and_conditional_access_keep_full_source() {
    let source = include_str!("../../../dataset/csharp/upstream/dapper/Dapper/FeatureSupport.cs");
    assert_eq!(source.len(), 1269);
    let language = Language::from_grammar(owned_grammar()).expect("valid grammar");
    let image = language.to_bytes();
    let loaded = ironoak::PrecompiledGrammar::from_bytes(&image).expect("grammar image");
    let mut parser = Parser::new(loaded.language());
    let tree = parser.parse(source).expect("parse complete Dapper source");
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert_eq!(tree.source(), source);
    assert_eq!(tree.root().text(), source.as_bytes());
    assert_eq!(tree.root().byte_range(), 0..source.len());

    let parameter_text = "IDbConnection? connection";
    let parameter_start = source
        .find(parameter_text)
        .expect("nullable parameter span");
    let parameter = tree
        .root()
        .descendant_for_byte_range(parameter_start, parameter_start + parameter_text.len());
    assert_eq!(parameter.kind(), "parameter");
    assert_eq!(parameter.text(), parameter_text.as_bytes());
    assert_eq!(
        parameter.byte_range(),
        parameter_start..parameter_start + parameter_text.len()
    );
    let nullable_parameter_text = "IDbConnection?";
    let nullable_parameter_start = source
        .find(nullable_parameter_text)
        .expect("nullable parameter type span");
    let nullable_parameter = tree.root().descendant_for_byte_range(
        nullable_parameter_start,
        nullable_parameter_start + nullable_parameter_text.len(),
    );
    assert_eq!(nullable_parameter.kind(), "nullable_type");
    assert_eq!(
        nullable_parameter.text(),
        nullable_parameter_text.as_bytes()
    );

    let local_text = "string? name = connection?.GetType().Name;";
    let local_start = source.find(local_text).expect("nullable local span");
    let local = tree
        .root()
        .descendant_for_byte_range(local_start, local_start + local_text.len());
    assert_eq!(local.kind(), "local_declaration");
    assert_eq!(local.text(), local_text.as_bytes());
    assert_eq!(
        local.byte_range(),
        local_start..local_start + local_text.len()
    );

    let access_text = "connection?.GetType";
    let access_start = source.find(access_text).expect("conditional access span");
    let access = tree
        .root()
        .descendant_for_byte_range(access_start, access_start + access_text.len());
    assert_eq!(access.kind(), "conditional_access_expression");
    assert_eq!(access.text(), access_text.as_bytes());
    assert_eq!(
        access.byte_range(),
        access_start..access_start + access_text.len()
    );
    let chain_text = "connection?.GetType().Name";
    let chain_start = source
        .find(chain_text)
        .expect("conditional access chain span");
    let chain = tree
        .root()
        .descendant_for_byte_range(chain_start, chain_start + chain_text.len());
    assert_eq!(chain.kind(), "postfix_expression");
    assert_eq!(chain.text(), chain_text.as_bytes());

    let ternary = "class C { void M() { var result = flag ? left : right; } }";
    let ternary_tree = Parser::new(language).parse(ternary).unwrap();
    assert!(!ternary_tree.root().has_error(), "{}", ternary_tree.sexp());
    assert!(ternary_tree.sexp().contains("conditional_expression"));
    let nullable_ternary = "class C { void M() { string? result = flag ? left : right; } }";
    let nullable_ternary_tree = Parser::new(language).parse(nullable_ternary).unwrap();
    assert!(
        !nullable_ternary_tree.root().has_error(),
        "{}",
        nullable_ternary_tree.sexp()
    );
    assert!(
        nullable_ternary_tree
            .sexp()
            .contains("conditional_expression")
    );

    let fresh = Parser::new(loaded.language()).parse(source).unwrap();
    assert_eq!(tree.nodes(), fresh.nodes());
    assert_eq!(
        tree.nodes(),
        Parser::new(language).parse(source).unwrap().nodes()
    );
    let changed = format!("{source}\n");
    let end = source.len() as u32;
    let reparsed = parser
        .reparse(
            &changed,
            ironoak::Edit {
                start_byte: end,
                old_end_byte: end,
                new_end_byte: end + 1,
            },
        )
        .expect("reparse full-source edit");
    let fresh_changed = Parser::new(language).parse(&changed).unwrap();
    assert!(!reparsed.root().has_error(), "{}", reparsed.sexp());
    assert_eq!(reparsed.nodes(), fresh_changed.nodes());
    assert_eq!(reparsed.root().text(), changed.as_bytes());

    for malformed in [
        "class C { void M(IDbConnection? ) {} }",
        "class C { void M() { string? name = ; } }",
        "class C { void M() { var name = value?.; } }",
        "class C { void M() { var value = flag ? left; } }",
    ] {
        let malformed_tree = Parser::new(language).parse(malformed).unwrap();
        assert!(
            malformed_tree.root().has_error(),
            "{}",
            malformed_tree.sexp()
        );
        assert_eq!(malformed_tree.root().text(), malformed.as_bytes());
    }
}

#[test]
fn dapper_explicit_constructor_attribute_keeps_bitwise_or_structure() {
    let source = include_str!(
        "../../../dataset/csharp/upstream/dapper/Dapper/ExplicitConstructorAttribute.cs"
    );
    assert_eq!(source.len(), 502);
    let language = Language::from_grammar(owned_grammar()).expect("valid grammar");
    let image = language.to_bytes();
    let loaded = ironoak::PrecompiledGrammar::from_bytes(&image).expect("grammar image");
    let mut parser = Parser::new(loaded.language());
    let tree = parser.parse(source).expect("parse full Dapper source");
    assert!(!tree.root().has_error(), "{}", tree.sexp());
    assert_eq!(tree.source(), source);
    assert_eq!(tree.root().text(), source.as_bytes());

    let bitwise_text = "AttributeTargets.Constructor | AttributeTargets.Method";
    let bitwise_start = source.find(bitwise_text).expect("bitwise expression span");
    let bitwise = tree
        .root()
        .descendant_for_byte_range(bitwise_start, bitwise_start + bitwise_text.len());
    assert_eq!(bitwise.kind(), "bitwise_or_expression");
    assert_eq!(
        bitwise.byte_range(),
        bitwise_start..bitwise_start + bitwise_text.len()
    );
    assert_eq!(bitwise.text(), bitwise_text.as_bytes());

    let member_start = source
        .find("public sealed class ExplicitConstructorAttribute : Attribute")
        .expect("member span");
    let member_end = source.rfind("    }").expect("member body end") + "    }".len();
    let member_text = &source[member_start..member_end];
    let member = tree
        .root()
        .descendant_for_byte_range(member_start, member_end);
    assert_eq!(member.kind(), "type_declaration");
    assert_eq!(member.byte_range(), member_start..member_end);
    assert_eq!(member.text(), member_text.as_bytes());

    let attribute_text = "[AttributeUsage(AttributeTargets.Constructor | AttributeTargets.Method, AllowMultiple = false)]";
    let attribute_start = source.find(attribute_text).expect("attribute span");
    let attribute = tree
        .root()
        .descendant_for_byte_range(attribute_start, attribute_start + attribute_text.len());
    assert_eq!(attribute.kind(), "attribute_section");
    assert_eq!(
        attribute.byte_range(),
        attribute_start..attribute_start + attribute_text.len()
    );
    assert_eq!(attribute.text(), attribute_text.as_bytes());

    let fresh = Parser::new(loaded.language()).parse(source).unwrap();
    assert_eq!(tree.nodes(), fresh.nodes());
    assert_eq!(
        tree.nodes(),
        Parser::new(language).parse(source).unwrap().nodes()
    );
    let changed = format!("{source}\n");
    let end = source.len() as u32;
    let reparsed = parser
        .reparse(
            &changed,
            ironoak::Edit {
                start_byte: end,
                old_end_byte: end,
                new_end_byte: end + 1,
            },
        )
        .expect("reparse full-source edit");
    let fresh_changed = Parser::new(language).parse(&changed).unwrap();
    assert!(!reparsed.root().has_error(), "{}", reparsed.sexp());
    assert_eq!(reparsed.nodes(), fresh_changed.nodes());
    assert_eq!(reparsed.root().text(), changed.as_bytes());
}

#[test]
fn bitwise_or_precedence_associativity_and_missing_operands() {
    let mut parser = parser();
    for (expr, expected) in [
        ("a | b == c && d || e", true),
        ("a | b | c", true),
        ("a || b | c", true),
        ("a | b && c", true),
        ("a |", false),
        ("| a", false),
    ] {
        let source = format!("class C {{ void M() {{ var x = {expr}; }} }}");
        let tree = parser.parse(&source).expect("parse expression fixture");
        assert_eq!(
            !tree.root().has_error(),
            expected,
            "{}\n{}",
            expr,
            tree.sexp()
        );
        if expected {
            assert_eq!(tree.root().text(), source.as_bytes());
            assert!(
                tree.sexp().contains("bitwise_or_expression"),
                "{}",
                tree.sexp()
            );
        }
    }

    let source = "class C { void M() { var x = a | b | c; } }";
    let tree = parser.parse(source).unwrap();
    let start = source.find("a | b | c").unwrap();
    let outer = tree
        .root()
        .descendant_for_byte_range(start, start + "a | b | c".len());
    assert_eq!(outer.kind(), "bitwise_or_expression");
    let inner = outer
        .children()
        .find(|node| node.kind() == "bitwise_or_expression")
        .expect("left-associated inner OR");
    assert_eq!(inner.text(), b"a | b");

    let source = "class C { void M() { var x = a | b == c && d || e; } }";
    let tree = parser.parse(source).unwrap();
    let nodes = {
        let mut nodes = Vec::new();
        let mut pending = vec![tree.root()];
        while let Some(node) = pending.pop() {
            pending.extend(node.children());
            nodes.push(node);
        }
        nodes
    };
    for (kind, text) in [
        ("equality_expression", "b == c"),
        ("bitwise_or_expression", "a | b == c"),
        ("logical_and_expression", "a | b == c && d"),
        ("logical_or_expression", "a | b == c && d || e"),
    ] {
        assert!(
            nodes
                .iter()
                .any(|node| node.kind() == kind && node.text() == text.as_bytes()),
            "missing {kind} for {text}: {}",
            tree.sexp()
        );
    }
}

#[test]
fn modern_csharp_framework_parity_constructs_parse_cleanly() {
    let mut parser = parser();
    let cases = [
        // C# 12-15 collection expressions, spreads, casts, and `[with(...)]` arguments.
        "class C { List<int> a = [with(1024)]; List<int> b = [with(cmp), 1, .. items ?? []]; int[] M(bool f) => f ? [1, 2] : []; IReadOnlyList<int> P => (IReadOnlyList<int>)[]; void Q() { var d = ((IEnumerable<int>)[1, 2,]).ToList(); } }",
        // Nullable, multi-rank, pointer, and tuple arrays + tuple out args + tuple local functions.
        "class C { object?[,] Values { get; set; } = null!; unsafe void M(int n, (string A, string? B)[]? errs = null) { var a = new object?[n]; var b = new object?[] { null }; var c = new object?[]?[] { new object?[] { 1 } }; var d = new void*[n]; var e = typeof(int?[,]); (int A, string? B)[] f = new (int, string?)[n]; if (map.TryGetValue(1, out (string K, int V) entry)) { var (x, y) = ((Foo, Task[]?))entry!; } (Func<int, string>?, int) Local(int v) => (null, v); } }",
        // Attributes on local functions, minimal API lambdas, explicit-return-type lambdas, scoped, fixed, file, C# 13-14.
        "static file class Helpers { extension(EF) { public static T Echo<T>(T x) where T : allows ref struct => x; } } file record XmlComment(string? Summary); class C { private fixed char buf[16]; void M(scoped ReadOnlySpan<byte> data) { scoped Span<byte> tmp = []; [MethodImpl(Inline)] static int Local(int x) => x; app.MapPost(\"/x\", [Auth] ([FromBody] Req r, [FromServices] Svc s) => r); app.MapGet(\"/y\", Shape () => new Shape()); app.MapGet(\"/z\", long? (Entry e) => e.Id); var f = void (Form x) => {}; var g = string? (_) => null; var h = ((Type a, string b) k) => k.a; } }",
        // Contextual keywords in expressions, casts, lambdas, and patterns.
        "class C { void M(bool async, int required, object record, object global, Scope scoped, Part partial, Ext extension, Group group, Eq equals, Sel select) { if (!async && required > 0 && global is not null) { var a = record.ToString(); var b = scoped.ServiceProvider; var c = partial.Length; var d = ((JsonElement)extension.Value).GetInt32(); var e = ((IB)group).Count; var f = (Func<int, bool>)equals.Compile(); var g = (Proj)select.Get(); var h = xs.ToDictionary(group => group.Key); var j = tbl is JoinExpr join ? join.Table : tbl; var k = x is { A: null } select || select.B; } } }",
        // Constant expressions & casts in patterns and switch arms + tuple array type pattern.
        "class C { string M(int x, Flags f, object o) { switch (x) { case (int)Code.Ok: case Types.A + \"<>\": return \"a\"; default: break; } if (x is 4 * 0xff or 0 && o is not (string?, string?)[] arr) return \"b\"; return f switch { Flags.A or Flags.A | Flags.B => \"ab\", (Flags)4 => \"4\", (uint)Flags.C => \"c\", _ => \"_\" }; } }",
        // Multiline `?.`, ternary assignment, query RHS of `=`, nested generic & tuple base types.
        "class D<A, B> : Base<Row<A, B>, (A, B)> {} class E : Outer<float>.Inner { void M(object? o, bool flag, IEnumerable<int> xs) { var x = o?\n    .ToString()?\n    .Length; var y = flag ? .5 : 1; var z = flag ? a : b = 2; var q = new { items = from p in xs orderby p select p }; } }",
        // Lexer edge cases: verbatim interpolated strings with inner quotes and `/*** ... ***/` block comments.
        "class C { /*** doc comment ***/ void M(string s, string[] xs) { var a = $@\"pre {string.Join(\", \", xs)} post\"; var b = @$\"{s.Replace(\"\\n\", \"\\t\")}\"; /* second comment */ var c = ((ISnapshot)(new Snapshot<int>(((ValueComparer<int>)(((IProperty)s).Get())).Snap(((object)(s)))))); } }",
    ];

    for source in cases {
        let tree = parser.parse(source).expect("parse modern C# fixture");
        assert!(
            !tree.root().has_error(),
            "expected clean parse for:\n{source}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), source.as_bytes());
    }

    // Ensure malformed inputs are still rejected.
    for malformed in [
        "class C { List<int> a = [with()]; void M() { var x = [1, , 2]; } }",
        "class C { void M() { var x = new object?[]; } }",
        "class C { extension() {} }",
    ] {
        let tree = parser
            .parse(malformed)
            .expect("error recovery returns a tree");
        assert!(
            tree.root().has_error(),
            "expected syntax error for:\n{malformed}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), malformed.as_bytes());
    }
}

#[test]
fn conditional_preprocessor_headers_and_dapper_corpus() {
    let mut parser = parser();

    for valid in [
        // Alternative method headers (#if/#else/#endif and #if/#elif/#else/#endif).
        "class C {\n#if NET6_0\npublic void Foo()\n#else\npublic int Foo()\n#endif\n{ }\n}\n",
        "class C {\n#if A\npublic void Foo(int x)\n#elif B\npublic void Foo(long x)\n#else\npublic void Foo(string x)\n#endif\n{ }\n}\n",
        "class C {\n#if NET6_0\npublic async Task<int> Foo<T>(T x) where T : class\n#else\npublic Task<int> Foo<T>(T x)\n#endif\n{ return Task.FromResult(0); }\n}\n",
        "class C {\n#if NET6_0\npublic int Foo() =>\n#else\npublic long Foo() =>\n#endif\n1;\n}\n",
        // Alternative member body (#if ... => expr; #else => expr; #endif).
        "class C {\ninternal static bool IsOk(int x)\n#if NET6_0_OR_GREATER\n=> x > 0;\n#else\n=> false;\n#endif\n}\n",
        // Alternative constructor and property headers.
        "class C {\n#if NET6_0\npublic C(int x) : base(x)\n#else\npublic C(int x)\n#endif\n{ }\n}\n",
        "class C {\n#if NET6_0\npublic required string Name\n#else\npublic string Name\n#endif\n{ get; set; }\n}\n",
        // Alternative class, struct, interface, record, nested type, and namespace headers.
        "#if NET6_0\npublic class Foo : BaseA\n#else\npublic class Foo : BaseB\n#endif\n{ }\n",
        "#if A\npublic sealed record Item(int Id)\n#elif B\npublic record struct Item(int Id)\n#else\npublic struct Item\n#endif\n{ }\n",
        "class Outer {\n#if NET6_0\nprivate class Inner : BaseA\n#else\nprivate class Inner : BaseB\n#endif\n{ }\n}\n",
        "#if NET6_0\nnamespace A.B\n#else\nnamespace C.D\n#endif\n{ class E {} }\n",
        // Nested #if inside alternative header.
        "class C {\n#if A\n#if B\npublic void Foo()\n#else\npublic int Foo()\n#endif\n#else\npublic long Foo()\n#endif\n{ }\n}\n",
        // Directive spacing, #if(COND), #if!COND, and unrelated skipped directives.
        "#define FOO\n#nullable enable\n#pragma warning disable CS0168\n#region Demo\n  #  if(NET6_0)\npublic class Foo\n  #else // legacy\npublic class Bar\n  #endif // NET6_0\n{ }\n#endregion\n",
        "#if!NET472\nclass C {}\n#endif\n",
        // Conditional attributes, statements, `else if`, additive terms, and dictionary entries.
        "class C {\n#if DEBUG\n[Obsolete(\"old\")]\n#endif\npublic int P { get; set; }\n}\n",
        "class C { void M(bool a, bool b) {\n#if A\nif (a)\n#else\nif (b)\n#endif\n{ return; }\n} }\n",
        "class C { void M(bool a, bool b) { if (a) { } \n#if B\nelse if (b) { }\n#endif\nelse { } } }\n",
        "class C { void M(bool a) { if (a) { }\n#if B\nvar x = 1;\n#endif\n} }\n",
        "class C { void M() { var n = 41\n#if NET6_0_OR_GREATER\n+ 4\n#endif\n; var d = new Dictionary<int, int> { [1] = 1,\n#if NET6_0_OR_GREATER\n[2] = 2,\n#endif\n}; } }\n",
        // Ordinary #if wrapping empty section and unrelated #ifdef-like line skipped.
        "#if EMPTY\n#endif\nclass C {}\n",
    ] {
        let tree = parser.parse(valid).expect("parse #if fixture");
        assert!(
            !tree.root().has_error(),
            "expected clean parse for:\n{valid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), valid.as_bytes());
    }

    // Dangling else must still bind to the innermost `if`.
    let dangling = "class C { void M(bool a, bool b) { if (a) if (b) Foo(); else Bar(); } }";
    let dangling_tree = parser.parse(dangling).unwrap();
    assert!(
        !dangling_tree.root().has_error(),
        "{}",
        dangling_tree.sexp()
    );
    let inner_if = "if (b) Foo(); else Bar();";
    let start = dangling.find(inner_if).unwrap();
    let node = dangling_tree
        .root()
        .descendant_for_byte_range(start, start + inner_if.len());
    assert_eq!(node.kind(), "if_statement");
    assert_eq!(node.text(), inner_if.as_bytes());

    // Malformed preprocessor conditional structures must produce parse errors.
    for invalid in [
        "#if NET6_0\nclass C {}\n",
        "class C {\n#if A\npublic void Foo()\n#else\npublic int Foo()\n{ }\n}\n",
        "class C {\n#if A\npublic void Foo()\n#else\npublic int Foo()\n#elif B\npublic long Foo()\n#endif\n{ }\n}\n",
        "class C {\n#if A\npublic void Foo()\n#else\npublic int Foo()\n#else\npublic long Foo()\n#endif\n{ }\n}\n",
        "#else\nclass C {}\n#endif\n",
        "#elif FOO\nclass C {}\n#endif\n",
        "class C {}\n#endif\n",
    ] {
        let tree = parser.parse(invalid).expect("error recovery returns tree");
        assert!(
            tree.root().has_error(),
            "expected syntax error for:\n{invalid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), invalid.as_bytes());
    }

    // Full upstream Dapper corpus (including SqlMapper.cs with #if/#else expression bodies,
    // conditional `else if`, conditional additive terms, and conditional initializer entries).
    let sql_mapper = include_str!("../../../dataset/csharp/upstream/dapper/Dapper/SqlMapper.cs");
    let tree = parser.parse(sql_mapper).expect("parse SqlMapper.cs");
    assert!(
        !tree.root().has_error(),
        "SqlMapper.cs had {} errors",
        tree.statistics().errors
    );
    assert_eq!(tree.root().text(), sql_mapper.as_bytes());
}

#[test]
fn ternary_nullable_relational_and_interpolated_disambiguation() {
    let mut parser = parser();

    for valid in [
        "class C { void M(int length, int a, int b) { int max = length < 0 ? a : b; } }",
        "class C { string M(bool isRidMatch, string a, string b) => isRidMatch ? $\"{a}\" : b; }",
        "class C { string M(bool isRidMatch, string a, string b) { var s = isRidMatch ? $\"rid:{a}\" : b; return s; } }",
        "class C { string M(bool isRidMatch, bool f, string a, string b) => isRidMatch ? $\"{(f ? a : b)}\" : b; }",
        "class C { string M(bool isRidMatch, string a, string b) => isRidMatch ? $\"{a ?? \"x\"}\" : b; }",
        "class C { string M(bool isRidMatch, int a, string b) => isRidMatch ? $\"{a:X}\" : b; }",
        "class C { void M(int a, int b, int c, int d) { var ok = a < b && c > d; } }",
        "class C { void M() { int? x = null; string? s = null; List<int>? list = null; } }",
        "class C { int M(object o, int a, int b) => o is int? ? a : b; }",
        "class C { int M(object o, int a, int b) => o is List<int>? ? a : b; }",
        "class C { void M(bool f, int length, int a, int b, int c) { var x = f ? length < 0 ? a : b : c; } }",
        "class C { string? M(int length, string? a, string b) => length < 0 ? a : b; }",
        "class C { void M(bool isRidMatch, string a, string b) { Log(isRidMatch ? $\"{a}\" : b); } }",
    ] {
        let tree = parser.parse(valid).expect("parse ternary fixture");
        assert!(
            !tree.root().has_error(),
            "expected clean parse for:\n{valid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), valid.as_bytes());
    }

    // Verify AST disambiguation (conditional_expression vs nullable_type vs relational_expression).
    let interp_src =
        "class C { string M(bool isRidMatch, string a, string b) => isRidMatch ? $\"{a}\" : b; }";
    let interp_tree = parser.parse(interp_src).unwrap();
    let ternary_text = "isRidMatch ? $\"{a}\" : b";
    let start = interp_src.find(ternary_text).unwrap();
    let node = interp_tree
        .root()
        .descendant_for_byte_range(start, start + ternary_text.len());
    assert_eq!(node.kind(), "conditional_expression");
    assert!(!interp_tree.sexp().contains("nullable_type"));

    let nullable_src = "class C { void M() { int? x = null; } }";
    let nullable_tree = parser.parse(nullable_src).unwrap();
    let null_ty_text = "int?";
    let nt_start = nullable_src.find(null_ty_text).unwrap();
    let nt_node = nullable_tree
        .root()
        .descendant_for_byte_range(nt_start, nt_start + null_ty_text.len());
    assert_eq!(nt_node.kind(), "nullable_type");
    assert_eq!(nt_node.text(), null_ty_text.as_bytes());
    let null_val_start = nullable_src.find("null").unwrap();
    let null_val_node = nullable_tree
        .root()
        .descendant_for_byte_range(null_val_start, null_val_start + 4);
    assert_eq!(null_val_node.kind(), "null");
    assert!(
        !nullable_tree.sexp().contains("(\"?\") (expression"),
        "nullable `?` misparsed as ternary: {}",
        nullable_tree.sexp()
    );

    let rel_src = "class C { void M(int a, int b, int c, int d) { var ok = a < b && c > d; } }";
    let rel_tree = parser.parse(rel_src).unwrap();
    assert!(rel_tree.sexp().contains("relational_expression"));
    assert!(rel_tree.sexp().contains("logical_and_expression"));
    assert!(!rel_tree.sexp().contains("type_arguments"));

    let lt_tern_src =
        "class C { void M(int length, int a, int b) { var x = length < 0 ? a : b; } }";
    let lt_tern_tree = parser.parse(lt_tern_src).unwrap();
    let lt_tern_text = "length < 0 ? a : b";
    let start = lt_tern_src.find(lt_tern_text).unwrap();
    let node = lt_tern_tree
        .root()
        .descendant_for_byte_range(start, start + lt_tern_text.len());
    assert_eq!(node.kind(), "conditional_expression");
    assert!(lt_tern_tree.sexp().contains("relational_expression"));
    assert!(!lt_tern_tree.sexp().contains("type_arguments"));

    for invalid in [
        "class C { void M(bool a, int b) { var x = a ? b; } }",
        "class C { void M(bool a, int b) { var x = a ? b : ; } }",
        "class C { void M() { int? = null; } }",
        "class C { void M(int a, int b) { var x = a < ? b : a; } }",
    ] {
        let tree = parser.parse(invalid).expect("error recovery returns tree");
        assert!(
            tree.root().has_error(),
            "expected syntax error for:\n{invalid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), invalid.as_bytes());
    }
}

#[test]
fn contextual_not_pattern_designation_and_negated_patterns() {
    let mut parser = parser();

    for valid in [
        "class C { void M(object x) { if (x is { } not) { _ = not; } } }",
        "class C { void M(object x) { if (x is { } not) { not.ToString(); var s = not?.ToString(); } } }",
        "class C { void M(object x) { if (x is string not) { _ = not; } } }",
        "class C { void M(object x) { if (x is { Length: > 0 } not) { _ = not; } } }",
        "class C { void M(object x) { if (x is (1, 2) not) { _ = not; } } }",
        "class C { void M(int[] x) { if (x is [1, ..] not) { _ = not; } } }",
        "class C { void M(object? x) { if (x is not null) { } } }",
        "class C { void M(object? x) { if (x is not string s) { } } }",
        "class C { void M(object? x) { if (x is not Foo x2) { } } }",
        "class C { void M(object? x) { if (x is not { } not) { _ = not; } } }",
        "class C { void M(object? x) { if (x is { } not and not null) { _ = not; } } }",
        "class C { void M() { var not = 1; var y = not + 2; Use(not); } }",
        "class C { object? M(object x) { return x switch { { } not => not, _ => null }; } }",
        "class C { object? M(object x) { switch (x) { case { } not: return not; default: return null; } } }",
    ] {
        let tree = parser.parse(valid).expect("parse contextual not fixture");
        assert!(
            !tree.root().has_error(),
            "expected clean parse for:\n{valid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), valid.as_bytes());
    }

    // `is not null` and `is not string s` must remain negated patterns, not variable designations.
    for negated in [
        "class C { void M(object? x) { if (x is not null) { } } }",
        "class C { void M(object? x) { if (x is not string s) { } } }",
    ] {
        let tree = parser.parse(negated).unwrap();
        assert!(!tree.root().has_error());
        assert!(
            tree.sexp().contains("(not) ("),
            "expected negated pattern `not`: {}",
            tree.sexp()
        );
    }

    for invalid in [
        "class C { void M(object x) { if (x is not) { } } }",
        "class C { void M(object x) { if (x is { } not not) { } } }",
        "class C { void M(object x) { if (x is not and null) { } } }",
    ] {
        let tree = parser.parse(invalid).expect("error recovery returns tree");
        assert!(
            tree.root().has_error(),
            "expected syntax error for:\n{invalid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), invalid.as_bytes());
    }
}

#[test]
fn switch_default_label_and_linq_select_expressions() {
    let mut parser = parser();

    for valid in [
        // Switch `default:` after `case ...: return;` variants.
        "class C { void M(int x) { switch (x) { case 1: return; default: break; } } }",
        "class C { int M(int x) { switch (x) { case 1: return 1; case 2: return 2; default: return 3; } } }",
        "class C { void M(int x) { switch (x) { case 1: return; case 2: return; default: break; case 3: return; } } }",
        "class C { int M(int x) { switch (x) { case 1: return default; default: return default(int); } } }",
        "class C { void M(int x) { switch (x) { case 1: return; default: } } }",
        "class C { void M(int x) { switch (x) { default: break; } } }",
        // LINQ `select` with `as`, `is`, nullable, generic, relational, and ternary expressions.
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item as IDisposable; } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item as IDisposable?; } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item is IDisposable; } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item is not null; } }",
        "class C { void M(IEnumerable<int> items) { var q = from item in items select item < 5; } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item as IDisposable into d where d != null select d; } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select (item as IDisposable)?.ToString(); } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item is IDisposable ? item as IDisposable : null; } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item as List<int>; } }",
    ] {
        let tree = parser.parse(valid).expect("parse switch/LINQ fixture");
        assert!(
            !tree.root().has_error(),
            "expected clean parse for:\n{valid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), valid.as_bytes());
    }

    for invalid in [
        "class C { void M(int x) { switch (x) { case 1: return; default break; } } }",
        "class C { void M(int x) { switch (x) { default: return; case: break; } } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item as; } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select; } }",
        "class C { void M(IEnumerable<object> items) { var q = from item in items select item select item; } }",
    ] {
        let tree = parser.parse(invalid).expect("error recovery returns tree");
        assert!(
            tree.root().has_error(),
            "expected syntax error for:\n{invalid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), invalid.as_bytes());
    }
}

#[test]
fn csharp14_lambda_mods_nullable_tuple_fn_and_pp_lists() {
    let mut parser = parser();
    let image = Language::from_grammar(&crate::build()).unwrap().to_bytes();
    let restored = ironoak::PrecompiledGrammar::from_bytes(&image).unwrap();
    let mut restored_parser = Parser::new(restored.language());

    for valid in [
        // C# 14 simple lambda parameters with modifiers.
        "class C { void M() { f = (ref _) => 1; } }",
        "class C { void M() { f = (in x) => x; } }",
        "class C { void M() { f = (out x) => { x = 1; }; } }",
        "class C { void M() { f = (scoped ref x) => x; } }",
        "class C { void M() { f = (ref x = 0) => x; } }",
        "class C { void M() { f = (ref x, int y) => x + y; } }",
        "class C { void M() { f = ([Attr] ref x) => x; } }",
        // Top-level / local functions returning nullable tuple types.
        "(double Line, double Branch, double Method)? Get() => null;",
        "void Outer() { (int A, int B)? Inner(int x) { return x > 0 ? (x, x) : null; } }",
        // Structured #if/#elif/#else/#endif in base lists.
        "public class C : Base\n#if NET\n, IFace\n#endif\n{ }",
        "public class C\n#if NET\n: IFace\n#endif\n{ }",
        // Enum members (with and without trailing comma inside #if).
        "public enum E { A,\n#if NET\nB,\n#endif\nC }",
        "public enum E { A,\n#if NET\nB\n#endif\n}",
        // Switch statement sections and switch expression arms.
        "class C { int M(int x) { switch (x) { case 1: return 1;\n#if NET\ncase 2: return 2;\n#endif\ndefault: return 0; } } }",
        "class C { int M(int x) => x switch { 1 => 1,\n#if NET\n2 => 2,\n#else\n3 => 3,\n#endif\n_ => 0 }; }",
        "class C { int M(int x) => x switch { 1 => 1,\n#if NET\n2 => 2,\n#endif\n_ => 0 }; }",
        // Parameter lists and argument lists (`new` and calls).
        "class C { void M(\n#if NET\nReadOnlySpan<char> s,\n#else\nstring s,\n#endif\nint n) {} }",
        "class C { C() { var x = new C(a,\n#if NET\nnull,\n#endif\nb); F(a,\n#if NET\nb,\n#endif\nc); } }",
        // Expression-bodied members and field initializers with #if/#else.
        "class C { public static string F() =>\n#if NET\n\"a\";\n#else\n\"b\";\n#endif\n}",
        "interface I { I M()\n#if NET\n=> this\n#endif\n; }",
        "class C { static int[] X =\n#if NET\nnew[] { 1 };\n#else\nnew[] { 2 };\n#endif\n}",
        // Initializer elements without trailing comma inside #if.
        "class C { Type[] T = new[] { typeof(int),\n#if NET\ntypeof(long)\n#endif\n}; }",
        // Member modifier and type parameter variance inside #if.
        "class C { public\n#if NET\noverride\n#endif\nvoid M() {} }",
        "interface I<\n#if NET\nout\n#endif\nT> {}",
    ] {
        let tree = parser.parse(valid).expect("parse C# feature fixture");
        assert!(
            !tree.root().has_error(),
            "expected clean parse for:\n{valid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), valid.as_bytes());
        let rt = restored_parser.parse(valid).unwrap();
        assert_eq!(tree.nodes(), rt.nodes(), "round-trip mismatch for {valid}");
    }

    // Adversarial negative tests: unparenthesized modifier lambda, invalid param/tuple forms,
    // and unbalanced #if/#else/#endif inside the newly supported constructs must be rejected.
    for invalid in [
        "class C { void M() { var f = in x => x; } }",
        "class C { void M() { var f = out x => x; } }",
        "class C { void M() { f = (ref int) => 1; } }",
        "class C { void M() { f = (ref 123) => 1; } }",
        "class C { void M() { f = (ref with) => 1; } }",
        "(int A, int B)? () => null;",
        "(int A, int B)?? Get() => null;",
        "public class C : Base\n#if NET\n, IFace\n{ }",
        "public enum E { A,\n#if NET\nB,\nC }",
        "class C { int M(int x) { switch (x) { case 1: return 1;\n#if NET\ncase 2: return 2; } } }",
        "class C { int M(int x) => x switch { 1 => 1,\n#if NET\n2 => 2,\n_ => 0 }; }",
        "class C { void M(\n#if NET\nint a,\nint b) {} }",
        "class C { static int[] X =\n#if NET\nnew[] { 1 };\n}",
        "interface I<\n#if NET\nout\nT> {}",
        "class C { public\n#if NET\noverride\nvoid M() {} }",
    ] {
        let tree = parser.parse(invalid).expect("error recovery returns tree");
        assert!(
            tree.root().has_error(),
            "expected syntax error for:\n{invalid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), invalid.as_bytes());
    }
}

#[test]
fn balanced_preprocessor_expression_and_statement_constructs() {
    let mut parser = parser();

    for valid in [
        // Unbraced if/else body wrapped in balanced #if/#else/#endif.
        "class C { void M(bool c) { if (c)\n#if NET\nF();\n#else\nG();\n#endif\n} }",
        "class C { void M(bool c) { if (c)\n#if NET\nF();\n#else\nG();\n#endif\nelse\n#if NET\nH();\n#else\nK();\n#endif\n} }",
        // Balanced #if wrapping else { ... } branch.
        "class C { void M(bool c) { if (c) { F(); }\n#if NET\nelse { G(); }\n#endif\n} }",
        "class C { void M(bool c) { if (c) { F(); }\n#if NET\nelse if (c) { G(); }\n#endif\n#if DEBUG\nelse { H(); }\n#endif\n} }",
        // Nested #if inside switch sections and #if-wrapped fallthrough case labels.
        "class C { int M(int x) { switch (x) {\n#if A\n#if B\ncase 1: return 1;\n#endif\ncase 2: return 2;\n#endif\ndefault: return 0; } } }",
        "class C { int M(int x) { switch (x) { case 1:\n#if NET\ncase 2:\n#endif\nreturn 1; default: return 0; } } }",
        // Base list prefix with trailing comma inside #if.
        "class C :\n#if NET\nIFoo,\n#endif\nIBar {}",
        // Argument expression wrapped in #if/#else/#endif without trailing comma.
        "class C { void M(char ch) { W(\n#if NET\nnew ReadOnlySpan<char>(in ch)\n#else\nch.ToString()\n#endif\n); } }",
        // Local variable initializer and return ternary RHS with semicolons inside #if/#elif/#else.
        "class C { object M() { object v =\n#if A\n1;\n#elif B\n2;\n#else\n3;\n#endif\nreturn v; } }",
        "class C { int M(bool c) { return c ? 1 :\n#if NET\n2;\n#else\n3;\n#endif\n} }",
        // Pattern combinator tails (`or` / `and`) inside #if.
        "class C { bool M(object o) => o is A\n#if NET\nor B\n#endif\n; }",
        "class C { bool M(object o) => o is A\n#if NET\nand B\n#endif\n; }",
        // Postfix member call tails inside #if (inline and statement-terminating).
        "class C { bool M(string s) => s\n#if NET\n.AsSpan()\n#endif\n.StartsWith(\"a\"); }",
        "class C { void M(int[] xs) { var y = xs\n#if NET\n.Max();\n#else\n.Length;\n#endif\n} }",
        // Logical || / && tails and prefixes inside #if.
        "class C { bool M(int x) => x == 1 ||\n#if NET\nx == 2 ||\n#endif\n#if DEBUG\nx == 3 ||\n#endif\nx == 4; }",
        "class C { bool M(bool a, bool b) => a\n#if NET\n|| b\n#endif\n; }",
        "class C { bool M(bool a, bool b) => a\n#if NET\n&& b\n#endif\n; }",
        "class C { void M(bool a, bool b) { if (\n#if NET\n!a &&\n#else\n!b &&\n#endif\na) {} } }",
        // Variable initializer expression wrapped in #if/#else/#endif without semicolon inside.
        "class C { void M(bool c) { int x =\n#if NET\n1\n#else\n2\n#endif\n; } }",
        // Choice-0 precedence sanity: normal expressions without #if still parse cleanly.
        "class C { bool M(bool a, bool b, bool c) => a || b && c; }",
        "class C { bool M(object o) => o is A and B or C; }",
    ] {
        let tree = parser.parse(valid).expect("parse C# balanced pp fixture");
        assert!(
            !tree.root().has_error(),
            "expected clean parse for:\n{valid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), valid.as_bytes());
    }

    // Adversarial negative tests: unbalanced #if/#else/#endif and malformed tails must fail.
    for invalid in [
        "class C { void M(bool c) { if (c)\n#if NET\nF();\n#else\nG();\n} }",
        "class C { void M(bool c) { if (c) { F(); }\n#if NET\nelse { G(); }\n} }",
        "class C { bool M(object o) => o is A\n#if NET\nor B\n; }",
        "class C { bool M(object o) => o is A\n#if NET\nand B\n; }",
        "class C { bool M(object o) => o is A\n#if NET\n#endif\n; }",
        "class C { bool M(string s) => s\n#if NET\n.AsSpan()\n.StartsWith(\"a\"); }",
        "class C { bool M(bool a, bool b) => a\n#if NET\n|| b\n; }",
        "class C { bool M(bool a, bool b) => a\n#if NET\n&& b\n; }",
        "class C { void M(bool a) { if (\n#if NET\n!a &&\na) {} } }",
        "class C { void M(char ch) { W(\n#if NET\nch\n#else\n); } }",
        "class C :\n#if NET\nIFoo,\nIBar {}",
        "class C { int M(bool c) { return c ? 1 :\n#if NET\n2;\n#else\n3; } }",
        // Duplicate else without #if remains invalid.
        "class C { void M(bool c) { if (c) { F(); } else { G(); } else { H(); } } }",
    ] {
        let tree = parser.parse(invalid).expect("error recovery returns tree");
        assert!(
            tree.root().has_error(),
            "expected syntax error for:\n{invalid}\nsexp:\n{}",
            tree.sexp()
        );
        assert_eq!(tree.root().text(), invalid.as_bytes());
    }
}
