use ironoak::{Edit, Language, Limits, Parser, PrecompiledGrammar};

mod common;
use common::assert_tree;

fn assert_complete_edit(source: &str, named: &[(&str, &str)], old: &str, new: &str) {
    assert_ne!(old, new);
    let language = Language::cpp();
    let image = PrecompiledGrammar::from_bytes(&language.to_bytes()).unwrap();
    let bytes = u32::try_from(source.len()).unwrap();
    let limits = Limits {
        nodes: bytes.saturating_mul(8).max(65_536),
        stack: 32_768,
        tokens: bytes.saturating_mul(4).max(65_536),
    };
    let mut parser = Parser::with_limits(language, limits);
    let tree = parser.parse(source).unwrap();
    assert_eq!(
        tree.statistics().errors,
        0,
        "{:?}",
        tree.errors()
            .take(12)
            .map(|node| (
                node.start_position(),
                node.byte_range(),
                String::from_utf8_lossy(node.text())
            ))
            .collect::<Vec<_>>()
    );
    assert_eq!(tree.source(), source);
    assert_tree(&tree);
    for &(kind, text) in named {
        let mut cursor = tree.root().walk();
        loop {
            let node = cursor.node();
            if node.kind() == kind && node.text() == text.as_bytes() {
                break;
            }
            assert!(cursor.step_preorder(), "missing {kind} with text {text:?}");
        }
    }
    let loaded = Parser::with_limits(image.language(), limits)
        .parse(source)
        .unwrap();
    assert_eq!(tree.nodes(), loaded.nodes());
    assert_tree(&loaded);

    let start = source.find(old).unwrap();
    let changed = source.replacen(old, new, 1);
    let reparsed = parser
        .reparse(
            &changed,
            Edit {
                start_byte: start as u32,
                old_end_byte: (start + old.len()) as u32,
                new_end_byte: (start + new.len()) as u32,
            },
        )
        .unwrap();
    let fresh = Parser::with_limits(language, limits)
        .parse(&changed)
        .unwrap();
    assert_eq!(reparsed.statistics().errors, 0);
    assert_eq!(reparsed.nodes(), fresh.nodes());
    assert_eq!(reparsed.source(), changed);
    assert_tree(&reparsed);
}

fn original_lines(source: &str, first: usize, last: usize) -> &str {
    let lines = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(at, _)| at + 1))
        .collect::<Vec<_>>();
    &source[lines[first - 1]..lines[last]]
}

fn assert_rejected(sources: &[&str]) {
    let mut parser = Parser::new(Language::cpp());
    for &source in sources {
        assert!(
            parser.parse(source).unwrap().statistics().errors > 0,
            "{source}"
        );
    }
}

#[test]
fn format_inline_template_definitions_keep_scope() {
    for (input, kind, text, old, new) in [
        (
            "template<class T> Entry<T>::Entry(T value) { use(value); } void outside() { T(); }",
            "qualified_constructor_definition",
            "Entry<T>::Entry(T value) { use(value); }",
            "use(value)",
            "save(value)",
        ),
        (
            "template<class T> Entry<T>::~Entry() { done(); } void outside() { T(); }",
            "qualified_destructor_definition",
            "Entry<T>::~Entry() { done(); }",
            "done()",
            "finish()",
        ),
    ] {
        assert_complete_edit(input, &[(kind, text), ("call_expression", "T()")], old, new);
    }
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/format-inl.h");
    assert_complete_edit(
        original_lines(source, 168, 172),
        &[(
            "call_expression",
            "detail::use_facet<detail::numpunct<char>>(loc)",
        )],
        "grouping_ = np.grouping();",
        "grouping_ = (np.grouping());",
    );
    assert_rejected(&[
        "template<class T> Entry<T>::Entry(T value) { use(value) }",
        "template<class T> Entry<T>::~Entry( { done(); }",
        "template<class T> Entry<T>::Entry(T value { use(value); }",
    ]);
}

#[test]
fn format_inline_initializers_keep_branches_and_classes() {
    for input in [
        "constexpr struct Entry { int value; } entries[] = {{1}, {2}};",
        "API constexpr struct Entry { int value; } entries[] = {{1}, {2}};",
        "void run() { constexpr struct Entry { int value; } entries[] = {{1}, {2}}; use(entries); }",
    ] {
        assert_complete_edit(
            input,
            &[("class_name", "Entry"), ("initializer_list", "{{1}, {2}}")],
            "{2}",
            "{3}",
        );
    }
    for directive in ["#if OPTION", "#ifdef OPTION", "#ifndef OPTION"] {
        for first_comma in ["", ","] {
            for last_comma in ["", ","] {
                let input = format!(
                    "void run() {{ static constexpr int values[] = {{\n{directive}\n1, 2{first_comma}\n#else\n3, 4{last_comma}\n#endif\n}}; use(values); }}"
                );
                assert_complete_edit(
                    &input,
                    &[
                        ("number_literal", "1"),
                        ("number_literal", "2"),
                        ("number_literal", "3"),
                        ("number_literal", "4"),
                    ],
                    "use(values)",
                    "save(values)",
                );
            }
        }
    }
    assert_complete_edit(
        "void run() { const char* values[] = {\n#if OPTION\nTOKEN \"a\"\n#else\nTOKEN \"b\"\n#endif\n}; use(values); }",
        &[
            ("unresolved_macro_string", "TOKEN \"a\""),
            ("unresolved_macro_string", "TOKEN \"b\""),
        ],
        "use(values)",
        "save(values)",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/format-inl.h");
    assert_complete_edit(
        original_lines(source, 234, 237),
        &[("class_name", "div_small_pow10_infos_struct")],
        "{100, 16}",
        "{100, 17}",
    );
    assert_complete_edit(
        original_lines(source, 384, 1155),
        &[
            (
                "function_declarator",
                "get_cached_power(int k) noexcept -> uint128",
            ),
            ("call_expression", "umul192_lower128(two_f, cache)"),
        ],
        "recovered_cache += middle_low.high();",
        "recovered_cache += (middle_low.high());",
    );
    assert_rejected(&[
        "constexpr struct Entry { int value } entries[] = {{1}, {2}};",
        "void run() { int values[] = {\n#if OPTION\n1 2\n#else\n3, 4\n#endif\n}; }",
        "void run() { int values[] = {1\n#define ITEM 2\n3}; }",
        "void run() { int values[] = {\n#if OPTION\n1, 2\n#else\n3, 4\n}; }",
    ]);
}

#[test]
fn format_inline_using_and_labels_keep_roles() {
    assert_complete_edit(
        "template<class T> struct Entry : Base<T> { using Base<T>::Base; int run(int value) { if (value) goto finish; finish: return value; } };",
        &[
            ("using_declaration", "using Base<T>::Base;"),
            ("goto_statement", "goto finish;"),
            ("labeled_statement", "finish: return value;"),
        ],
        "return value;",
        "return (value);",
    );
    assert_complete_edit(
        "#define JUMP(target) goto target\nstruct finish {}; void run() { goto finish; finish: use(value); }",
        &[
            ("preprocessor_identifier", "goto"),
            ("goto_statement", "goto finish;"),
            ("labeled_statement", "finish: use(value);"),
        ],
        "use(value)",
        "save(value)",
    );
    assert_complete_edit(
        "void run(int a, int b) { if (a) finish: if (b) first(); else second(); else third(); }",
        &[(
            "labeled_statement",
            "finish: if (b) first(); else second();",
        )],
        "third()",
        "last()",
    );
    assert_complete_edit(
        "void run(int value) { finish: if (value) first(); next(); }",
        &[("unmatched_labeled_statement", "finish: if (value) first();")],
        "next()",
        "last()",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/format-inl.h");
    assert_complete_edit(
        original_lines(source, 1274, 1396),
        &[
            ("goto_statement", "goto small_divisor_case_label;"),
            (
                "labeled_statement",
                "small_divisor_case_label:\n  ret_value.significand *= 10;",
            ),
        ],
        "ret_value.significand *= 10;",
        "ret_value.significand *= 11;",
    );
    assert_complete_edit(
        original_lines(source, 1536, 1661),
        &[("using_declaration", "using file_base<F>::file_base;")],
        "this->file_->_p += size;",
        "this->file_->_p += (size);",
    );
    assert_rejected(&[
        "void run() { goto ; }",
        "void run() { goto finish + other; }",
        "void run() { goto finish }",
        "template<class T> struct Entry { using Base<T> Base; };",
        "struct finish {}; void run() { goto finish; finish: use(); return finish; }",
        "struct Owner {}; void run() { use(Owner); }",
    ]);
}

#[test]
fn format_inline_linkage_prefixes_keep_declarations() {
    assert_complete_edit(
        "extern \"C\" API(tag) int CONVENTION run(int value);",
        &[
            ("unresolved_function_attribute", "API(tag)"),
            ("unresolved_declaration_modifier", "CONVENTION"),
            ("function_declarator", "run(int value)"),
        ],
        "tag",
        "other",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/format-inl.h");
    assert_complete_edit(
        original_lines(source, 1726, 1738),
        &[
            ("unresolved_function_attribute", "__declspec(dllimport)"),
            ("unresolved_declaration_modifier", "__stdcall"),
            (
                "function_declarator",
                "WriteConsoleW(  //\n    void*, const void*, dword, dword*, void*)",
            ),
        ],
        "return false;",
        "return true;",
    );
    assert_rejected(&[
        "extern \"C\" API(tag int CONVENTION run(int value);",
        "extern \"C\" API(tag) int CONVENTION run(int value;",
        "void run() { Style(Flag f) {} }",
        "struct Owner {}; void run() { use(Owner); }",
    ]);
}

#[test]
fn format_inline_original_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/format-inl.h");
    assert_eq!(source.len(), 83_843);
    assert_complete_edit(
        source,
        &[
            ("class_name", "div_small_pow10_infos_struct"),
            ("using_declaration", "using file_base<F>::file_base;"),
            ("goto_statement", "goto small_divisor_case_label;"),
            ("unresolved_function_attribute", "__declspec(dllimport)"),
            ("unresolved_declaration_modifier", "__stdcall"),
        ],
        "ret_value.significand *= 10;",
        "ret_value.significand *= 100;",
    );
}

#[test]
fn chrono_header_macro_prefixes_keep_declarations() {
    assert_complete_edit(
        "void run() { PRAGMA(diagnostic push) PRAGMA(diagnostic ignored \"-W\") auto value = get(); PRAGMA(diagnostic pop) auto other = value; use(other); }",
        &[
            (
                "unresolved_statement_macro_prefix",
                "PRAGMA(diagnostic push)",
            ),
            (
                "unresolved_statement_macro_prefix",
                "PRAGMA(diagnostic ignored \"-W\")",
            ),
            ("declaration", "auto value = get();"),
            ("declaration", "auto other = value;"),
        ],
        "use(other)",
        "save(other)",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/chrono.h");
    assert_complete_edit(
        original_lines(source, 321, 334),
        &[
            (
                "unresolved_statement_macro_prefix",
                "FMT_PRAGMA_CLANG(diagnostic push)",
            ),
            (
                "unresolved_statement_macro_prefix",
                "FMT_PRAGMA_CLANG(diagnostic ignored \"-Wdeprecated\")",
            ),
            (
                "unresolved_statement_macro_prefix",
                "FMT_PRAGMA_CLANG(diagnostic pop)",
            ),
            ("call_expression", "std::mbstate_t()"),
        ],
        "from_next = nullptr;",
        "from_next = 0;",
    );
    assert_rejected(&[
        "void run() { Style(Flag f) {} }",
        "Style(Flag f) {}",
        "struct Flag {}; void run() { Style(Flag f) {} }",
        "void run() { PRAGMA(diagnostic push) }",
        "void run() { PRAGMA(diagnostic ignored \"-W\") }",
        "void run() { PRAGMA(diagnostic push int value = 0; }",
        "struct Owner {}; void run() { use(Owner); }",
    ]);
}

#[test]
fn chrono_header_function_and_member_names_keep_roles() {
    for (input, named, old, new) in [
        (
            "using year = int; struct Date { auto year() const -> ns::year { return value; } }; void run() { Date date; use(date.year()); }",
            [
                ("shadowing_declarator", "year"),
                ("function_declarator", "year() const -> ns::year"),
                ("field_expression", "date.year"),
            ]
            .as_slice(),
            "use(date.year())",
            "save(date.year())",
        ),
        (
            "struct Item {}; struct Holder { int Item; }; void run() { Holder value; use(value.Item); use(pointer->Item); }",
            &[
                ("shadowing_declarator", "Item"),
                ("field_expression", "value.Item"),
                ("field_expression", "pointer->Item"),
            ],
            "use(value.Item)",
            "save(value.Item)",
        ),
        (
            "struct Name {}; int Name() { return 1; } int run() { return Name(); }",
            &[
                ("shadowing_declarator", "Name"),
                ("function_declarator", "Name()"),
                ("call_expression", "Name()"),
            ],
            "return 1;",
            "return 2;",
        ),
    ] {
        assert_complete_edit(input, named, old, new);
    }
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/chrono.h");
    assert_complete_edit(
        original_lines(source, 1855, 2057),
        &[
            ("shadowing_declarator", "year"),
            ("function_declarator", "year() const noexcept -> fmt::year"),
            ("field_expression", "val.year"),
            ("field_expression", "val.month"),
            ("field_expression", "val.day"),
        ],
        "return year_;",
        "return (year_);",
    );
    assert_rejected(&[
        "struct Item {}; void run() { return Item; }",
        "using year = int; struct Date { auto year() const -> ns::year { return value; } }; void run() { return year; }",
        "struct Item {}; void run() { use(value.Item); return Item; }",
        "struct Item {}; void run() { use(pointer->Item); return Item; }",
        "struct Item {}; void run() { use(value.); }",
        "struct Name {}; int Name( { return 1; }",
    ]);
}

#[test]
fn chrono_header_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/chrono.h"),
        &[
            ("class_name", "tm_writer"),
            (
                "unresolved_statement_macro_prefix",
                "FMT_PRAGMA_CLANG(diagnostic push)",
            ),
            ("function_declarator", "year() const noexcept -> fmt::year"),
            ("field_expression", "val.year"),
            ("call_expression", "std::memcpy(buf, &digits, len)"),
        ],
        "ec = 1;",
        "ec = 2;",
    );
}

#[test]
fn core_test_type_routes_keep_trees_and_value_roles() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/core-test.cc");
    for (input, named, old, new) in [
        (
            "template<template<class> class Op> void run() { Op<int>()(0, 0); use(value); }",
            [
                ("value_initialization_expression", "Op<int>()"),
                ("call_expression", "Op<int>()(0, 0)"),
            ]
            .as_slice(),
            "use(value)",
            "save(value)",
        ),
        (
            "template<template<class...> class Op> void run() { use(Op<int>()); use(Op<>()); use(Op<int>(value)); use(Op<>(value)); use(value); }",
            &[
                ("value_initialization_expression", "Op<int>()"),
                ("value_initialization_expression", "Op<>()"),
                ("compound_literal_expression", "Op<int>(value)"),
                ("compound_literal_expression", "Op<>(value)"),
            ],
            "use(value)",
            "save(value)",
        ),
        (
            "template<class T = int> struct Box {}; void run() { use(Box<int>()); use(Box<>()); use(Box<int>(value)); use(Box<>(value)); use(value); }",
            &[
                ("call_expression", "Box<int>()"),
                ("call_expression", "Box<>()"),
                ("call_expression", "Box<int>(value)"),
                ("call_expression", "Box<>(value)"),
            ],
            "use(value)",
            "save(value)",
        ),
        (
            original_lines(source, 64, 74),
            &[
                (
                    "template_template_parameter",
                    "template <typename> class Op",
                ),
                ("value_initialization_expression", "Op<int>()"),
                ("value_initialization_expression", "Op<fmt::string_view>()"),
            ],
            "lhs.compare(rhs)",
            "rhs.compare(lhs)",
        ),
        (
            "void run(fmt::Holder<int>::handle h) { use(h); } using Handle = fmt::Holder<int>::handle;",
            &[
                (
                    "unresolved_template_member_type_specifier",
                    "fmt::Holder<int>::handle",
                ),
                ("type_descriptor", "fmt::Holder<int>::handle"),
            ],
            "use(h)",
            "save(h)",
        ),
        (
            "template<class T> struct Holder {}; void run() { use(Holder<int>::value); }",
            &[("field_expression", "Holder<int>::value")],
            "use(Holder<int>::value)",
            "save(Holder<int>::value)",
        ),
        (
            original_lines(source, 408, 423),
            &[
                (
                    "unresolved_template_member_type_specifier",
                    "fmt::basic_format_arg<fmt::format_context>::handle",
                ),
                ("lambda_expression", "[](buffer<char>&, size_t) {}"),
                ("call_expression", "h.format(parse_ctx, ctx)"),
            ],
            "\"test\"",
            "\"changed\"",
        ),
        (
            "template<class T, ns::enable_if_t<T, int> = 0> int run() { return 42; }",
            &[
                ("non_type_template_parameter", "ns::enable_if_t<T, int> = 0"),
                ("template_value_default", "= 0"),
            ],
            "return 42;",
            "return 43;",
        ),
        (
            original_lines(source, 440, 470),
            &[
                (
                    "non_type_template_parameter",
                    "fmt::enable_if_t<std::is_integral<T>::value, int> = 0",
                ),
                ("cast_expression", "static_cast<T>(42)"),
            ],
            "static_cast<T>(42)",
            "static_cast<T>(43)",
        ),
        (
            "void run() { struct s; use(Trait<const wchar_t[3]>::value); use(Trait<int[3]>::value); use(Trait<int(s::*)>::value); use(Trait<int(s::*)()>::value); use(Trait<const char(&)[3]>::value); use(value); }",
            &[
                ("template_type_argument", "const wchar_t[3]"),
                ("template_type_argument", "int[3]"),
                ("template_type_argument", "int(s::*)"),
                ("template_type_argument", "int(s::*)()"),
                ("template_type_argument", "const char(&)[3]"),
                ("member_pointer_declarator", "s::*"),
            ],
            "use(value)",
            "save(value)",
        ),
        (
            "void run() { use(Trait<ns::values[2]>::value); }",
            &[
                ("value_template_argument", "ns::values[2]"),
                ("subscript_expression", "ns::values[2]"),
            ],
            "values[2]",
            "values[3]",
        ),
        (
            "void run() { const volatile int* value = nullptr; use(static_cast<const volatile void*>(value)); }",
            &[
                (
                    "unresolved_macro_declaration",
                    "const volatile int* value = nullptr;",
                ),
                ("type_descriptor", "const volatile void*"),
                ("unresolved_declaration_modifier", "volatile"),
                ("identifier", "volatile"),
            ],
            "nullptr",
            "0",
        ),
        (
            original_lines(source, 400, 406),
            &[
                ("type_descriptor", "const volatile void*"),
                (
                    "unresolved_macro_declaration",
                    "const volatile int* cvip = nullptr;",
                ),
                ("unresolved_declaration_modifier", "volatile"),
            ],
            "const volatile int* cvip = nullptr;",
            "const volatile int* cvip = 0;",
        ),
        (
            original_lines(source, 644, 684),
            &[
                ("template_type_argument", "const wchar_t[3]"),
                ("template_type_argument", "int(s::*)"),
                ("template_type_argument", "int (s::*)()"),
                ("member_pointer_declarator", "s::*"),
            ],
            "EXPECT_EQ(str, \"test\")",
            "EXPECT_EQ(str, \"changed\")",
        ),
    ] {
        assert_complete_edit(input, named, old, new);
    }
    assert_rejected(&[
        "template<template<class> class Op> void run() { return Op; }",
        "template<template<class> class Op> void run() { use(Op); }",
        "template<template<class> class Op> void run() { Op<int>(; }",
        "template<template<class> class Op> void run() { Op<int>();",
        "void run(fmt::Holder<int>::handle h,) {}",
        "void run(fmt::Holder<int>::handle h {}",
        "using Handle = fmt::Holder<int>::;",
        "struct Holder {}; void run() { return Holder; }",
        "template<class T, ns::enable_if_t<T, int> = > void run() {}",
        "template<class T, ns::enable_if_t<T, int> = 0,> void run() {}",
        "template<class T, Unbound = 0> void run() {}",
        "template<class T> void run() { return T; }",
        "void run() { use(Trait<const wchar_t[3>::value); }",
        "void run() { struct s; use(Trait<int(s::)>::value); }",
        "void run() { struct s; use(Trait<int(s::*>::value); }",
        "void run() { use(static_cast<const volatile void*>(value); }",
        "void run() { return const volatile int*; }",
    ]);
}

#[test]
fn conversion_function_templates_keep_scopes_and_bodies() {
    assert_complete_edit(
        "struct Item { template<class T> operator T() const { return T(); } template<class U> explicit operator U() const; int run() { return T; } }; int run() { return U; }",
        &[
            (
                "conversion_function_template",
                "template<class T> operator T() const { return T(); }",
            ),
            (
                "conversion_function_definition",
                "operator T() const { return T(); }",
            ),
            (
                "conversion_function_declaration",
                "explicit operator U() const;",
            ),
            ("value_initialization_expression", "T()"),
            ("primary_expression", "T"),
            ("primary_expression", "U"),
        ],
        "return T();",
        "return T(1);",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/core-test.cc");
    assert_complete_edit(
        original_lines(source, 835, 841),
        &[
            (
                "conversion_function_template",
                "template <typename T> operator T() const {\n    auto v = T();\n    v.x = 42;\n    return v;\n  }",
            ),
            ("value_initialization_expression", "T()"),
            ("field_expression", "v.x"),
        ],
        "v.x = 42;",
        "v.x = 43;",
    );
    assert_rejected(&[
        "template<class T> operator T() const { return T(); }",
        "struct Item { template<class T> operator T(; };",
        "struct Item { template<class T> operator T() const { return T; } };",
        "struct Item { template<class T> operator T() const; }; void run() { return Item; }",
    ]);
}

#[test]
fn core_test_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/core-test.cc"),
        &[
            ("value_initialization_expression", "Op<int>()"),
            (
                "unresolved_template_member_type_specifier",
                "fmt::basic_format_arg<fmt::format_context>::handle",
            ),
            ("template_type_argument", "const char(&)[3]"),
            ("template_type_argument", "const wchar_t[3]"),
            ("template_type_argument", "int(s::*)"),
            ("call_expression", "h.format(parse_ctx, ctx)"),
        ],
        "*out++ = c;",
        "*out++ = 'x';",
    );
}

#[test]
fn printf_test_multiword_type_macros_keep_arguments() {
    for words in [
        "signed char",
        "unsigned char",
        "unsigned short",
        "unsigned int",
        "unsigned long",
        "unsigned long long",
        "long long",
        "long double",
    ] {
        let source = format!("TYPE_INFO({words}); void run() {{ use(value); }}");
        assert_complete_edit(
            &source,
            &[("macro_keyword_argument", words)],
            "use(value)",
            "save(value)",
        );
    }
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/printf-test.cc");
    assert_complete_edit(
        original_lines(source, 388, 466),
        &[
            ("macro_keyword_argument", "signed char"),
            ("macro_keyword_argument", "unsigned long long"),
        ],
        "long long signed_value = 0;",
        "long long signed_value = 1;",
    );
    assert_rejected(&[
        "TYPE_INFO(unsigned char field);",
        "Style(unsigned char field) {}",
        "TYPE_INFO(unsigned long long;",
        "TYPE_INFO(unsigned char, );",
    ]);
}

#[test]
fn printf_test_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/printf-test.cc"),
        &[
            ("class_name", "make_signed"),
            ("macro_keyword_argument", "unsigned long long"),
            ("cast_expression", "static_cast<long long>(value)"),
            ("call_expression", "fmt::sprintf(format, args...)"),
            ("unresolved_declaration_modifier", "volatile"),
        ],
        "long long signed_value = 0;",
        "long long signed_value = 1;",
    );
}

#[test]
fn compile_test_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/compile-test.cc"),
        &[
            ("class_name", "type_with_get"),
            ("non_type_template_parameter", "int"),
            ("template_base_class", "formatter<const char*>"),
            ("unresolved_declaration_modifier", "FMT_CONSTEXPR20"),
            ("call_expression", "fmt::format(FMT_COMPILE(\"{}\"), 42)"),
        ],
        "formatter<int>::format(42, ctx)",
        "formatter<int>::format(43, ctx)",
    );
}

#[test]
fn compile_unnamed_parameters_and_pointer_bases_keep_types() {
    assert_complete_edit(
        "template<int> struct Flag {}; template<class T> struct Item : Parent<const T*, int*> {}; struct Values : Parent<count * 2> {};",
        &[
            ("non_type_template_parameter", "int"),
            ("template_base_class", "Parent<const T*, int*>"),
            ("type_specifier", "const T"),
            ("value_template_argument", "count * 2"),
        ],
        "Parent<const T*, int*>",
        "Parent<const T*, long*>",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/compile-test.cc");
    assert_complete_edit(
        original_lines(source, 29, 40),
        &[("non_type_template_parameter", "int")],
        "format(42, ctx)",
        "format(43, ctx)",
    );
    assert_complete_edit(
        original_lines(source, 47, 66),
        &[("template_base_class", "formatter<const char*>")],
        "return it;",
        "return other;",
    );
    assert_rejected(&[
        "template<int,> struct Item {};",
        "template<int = > struct Item {};",
        "struct Item : Parent<const char*> {;",
        "struct Item : Parent<const char* {} ;",
    ]);
}

#[test]
fn compile_macro_declarations_keep_named_types_and_values() {
    for prefix in ["", "struct Count {}; "] {
        let source = format!("{prefix}void run() {{ ATTR Count count = get(); use(count); }}");
        assert_complete_edit(
            &source,
            &[
                ("unresolved_macro_declaration", "ATTR Count count = get();"),
                ("unresolved_declaration_modifier", "ATTR"),
                ("call_expression", "use(count)"),
            ],
            "get()",
            "read()",
        );
    }
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/compile-test.cc");
    assert_complete_edit(
        original_lines(source, 266, 297),
        &[("unresolved_declaration_modifier", "FMT_CONSTEXPR20")],
        "fmt::formatted_size(FMT_COMPILE(\"{}\"), 42)",
        "fmt::formatted_size(FMT_COMPILE(\"{}\"), 43)",
    );
    assert_rejected(&[
        "void run() { ATTR Count count = ; }",
        "void run() { ATTR Count count = get() }",
        "struct Count {}; void run() { ATTR Count count = Count; }",
        "struct Count {}; void run() { ATTR Count count = get(); use(Count); }",
    ]);
}

#[test]
fn scan_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/scan.h"),
        &[
            ("class_name", "scan_buffer"),
            ("class_name", "basic_scan_arg"),
            ("type_descriptor", "scan_buffer::iterator"),
            (
                "conversion_function_declarator",
                "operator bool() const noexcept",
            ),
            ("trailing_return_type", "-> E const"),
            ("call_expression", "detail::vscan(buf, fmt, args)"),
            ("return_statement", "return c - 'a' + 10;"),
        ],
        "return c - 'a' + 10;",
        "return c - 'a' + 11;",
    );
}

#[test]
fn scan_bound_nested_type_aliases_keep_values() {
    assert_complete_edit(
        "struct Buffer { struct iterator {}; static int value; }; using Iterator = Buffer::iterator; void run() { use(Buffer::value); }",
        &[
            ("alias_declaration", "using Iterator = Buffer::iterator;"),
            ("type_descriptor", "Buffer::iterator"),
            (
                "unresolved_qualified_member_type_specifier",
                "Buffer::iterator",
            ),
            ("field_expression", "Buffer::value"),
        ],
        "use(Buffer::value)",
        "save(Buffer::value)",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/scan.h");
    assert_complete_edit(
        original_lines(source, 28, 143),
        &[
            ("type_descriptor", "scan_buffer::iterator"),
            ("type_descriptor", "scan_buffer::sentinel"),
        ],
        "return *this;",
        "return other;",
    );
    assert_rejected(&[
        "struct Buffer {}; using Iterator = Buffer::;",
        "struct Buffer {}; using Iterator = Buffer::iterator",
        "struct Buffer {}; void run() { return Buffer; }",
        "struct Buffer {}; using Iterator = Buffer::iterator; void run() { use(Iterator); }",
    ]);
}

#[test]
fn scan_constexpr_conversions_keep_bodies_and_qualifiers() {
    for prefix in ["constexpr explicit", "explicit constexpr", "constexpr"] {
        let source = format!(
            "struct Item {{ {prefix} operator bool() const noexcept {{ return ready; }} }};"
        );
        assert_complete_edit(
            &source,
            &[(
                "conversion_function_declarator",
                "operator bool() const noexcept",
            )],
            "return ready;",
            "return other;",
        );
    }
    assert_complete_edit(
        "struct Item { constexpr explicit operator bool() const noexcept; };",
        &[(
            "conversion_function_declaration",
            "constexpr explicit operator bool() const noexcept;",
        )],
        "bool",
        "int",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/scan.h");
    assert_complete_edit(
        original_lines(source, 247, 337),
        &[
            (
                "conversion_function_declarator",
                "operator bool() const noexcept",
            ),
            (
                "anonymous_union_specifier",
                original_lines(source, 251, 262)
                    .trim()
                    .trim_end_matches(';'),
            ),
        ],
        "return type_ != scan_type::none_type;",
        "return type_ == scan_type::none_type;",
    );
    assert_rejected(&[
        "struct Item { constexpr explicit operator bool const { return true; } };",
        "struct Item { constexpr explicit operator bool() const noexcept };",
        "struct Item { constexpr explicit operator bool() const noexcept { return true; }",
    ]);
}

#[test]
fn scan_trailing_const_types_keep_return_descriptors() {
    assert_complete_edit(
        "template<class E> struct Item { auto error() -> E const { return E(); } };",
        &[
            ("type_descriptor", "E const"),
            ("trailing_return_type", "-> E const"),
            ("return_statement", "return E();"),
        ],
        "return E();",
        "return E(value);",
    );
    assert_complete_edit(
        "auto error() -> int const { return 1; } auto other() -> External const { return factory(); }",
        &[
            ("type_descriptor", "int const"),
            ("type_descriptor", "External const"),
        ],
        "return 1;",
        "return 2;",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/scan.h");
    assert_complete_edit(
        original_lines(source, 666, 679),
        &[
            ("type_descriptor", "E const"),
            ("call_expression", "std::move(value)"),
            ("return_statement", "return E();"),
        ],
        "return E();",
        "return E(1);",
    );
    assert_rejected(&[
        "auto error() -> const { return 1; }",
        "auto error() -> int const const { return 1; }",
        "template<class E> struct Item { auto error() -> E const { return E(); }",
    ]);
}

#[test]
fn mixed_macro_statements_keep_type_arguments_and_calls() {
    assert_complete_edit(
        "struct Bad {}; void run() { EXPECT_THROW(use(), Bad); plain(value); }",
        &[
            ("unresolved_macro_statement", "EXPECT_THROW(use(), Bad);"),
            ("macro_type_argument", "Bad"),
            ("call_expression", "use()"),
            ("call_expression", "plain(value)"),
        ],
        "use()",
        "save()",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/ranges-test.cc");
    assert_complete_edit(
        original_lines(source, 231, 248),
        &[
            ("macro_type_argument", "bad_format"),
            (
                "call_expression",
                "fmt::formatter<std::tuple<not_default_formattable>>()",
            ),
            ("call_expression", "f.parse(ctx)"),
        ],
        "f.parse(ctx)",
        "f.parse(other)",
    );
    assert_rejected(&[
        "struct Bad {}; void run() { EXPECT_THROW(use(), Bad; }",
        "struct Bad {}; void run() { EXPECT_THROW(use(), Bad) }",
        "struct Bad {}; void run() { EXPECT_THROW(use(), Bad, ); }",
        "struct Bad {}; void run() { return Bad; }",
        "struct Bad {}; void run() { use(Bad); }",
    ]);
}

#[test]
fn member_reference_qualifiers_keep_returns_and_bodies() {
    for qualifier in [
        "&",
        "&&",
        "const &",
        "const &&",
        "& noexcept",
        "&& noexcept",
        "const & noexcept",
        "const && noexcept",
    ] {
        let source = format!("struct Item {{ int get() {qualifier} {{ return value; }} }};");
        assert_complete_edit(
            &source,
            &[("return_statement", "return value;")],
            "return value;",
            "return other;",
        );
    }
    assert_complete_edit(
        "template<class T> struct Item { T&& get() && { return static_cast<T&&>(value); } };",
        &[("cast_expression", "static_cast<T&&>(value)")],
        "return static_cast<T&&>(value);",
        "return static_cast<T&&>(other);",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/ranges-test.cc");
    assert_complete_edit(
        original_lines(source, 309, 318),
        &[],
        "value() &&",
        "other() &&",
    );
    assert_complete_edit(
        original_lines(source, 748, 753),
        &[("return_statement", "return arr + 5;")],
        "arr + 5",
        "arr + 4",
    );
    assert_complete_edit(
        source,
        &[
            ("using_declaration", "using base::base;"),
            ("return_statement", "return arr + 5;"),
        ],
        "return v.n + 2;",
        "return v.n + 1;",
    );
    assert_rejected(&[
        "struct Item { int get() & &&; };",
        "struct Item { int get() & const; };",
        "struct Item { int get() noexcept &; };",
    ]);
}

#[test]
fn bound_using_imports_keep_type_and_value_names() {
    let source = "struct Base { void call(); static int value; }; using Alias = Base; struct Item : Alias { using Alias::Alias; using Alias::call; using Alias::value; }; void run() { use(Item::value); }";
    assert_complete_edit(
        source,
        &[
            ("using_declaration", "using Alias::Alias;"),
            ("using_declaration", "using Alias::call;"),
            ("using_declaration", "using Alias::value;"),
            ("field_expression", "Item::value"),
        ],
        "use(Item::value)",
        "save(Item::value)",
    );
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/ranges-test.cc");
    assert_complete_edit(
        original_lines(source, 326, 341),
        &[("using_declaration", "using base::base;")],
        "range_format::string",
        "range_format::debug_string",
    );
    assert_rejected(&[
        "struct Base; using Base::;",
        "struct Base; using Base::Base",
    ]);
}

#[test]
fn parameter_suffix_macros_keep_types_names_and_bodies() {
    for source in [
        "void run(int value ATTR) { use(value); }",
        "template<class T> void run(const T& value ATTR) { use(value); }",
        "template<class T, ENABLE(Cond<T>::value)> void run(const T& value ATTR) { use(value); }",
    ] {
        assert_complete_edit(
            source,
            &[
                ("unresolved_declaration_modifier", "ATTR"),
                ("identifier", "value"),
                ("call_expression", "use(value)"),
            ],
            "use(value)",
            "save(value)",
        );
    }
    let range_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/ranges.h");
    assert_complete_edit(
        original_lines(range_header, 884, 888),
        &[
            ("unresolved_declaration_modifier", "FMT_LIFETIMEBOUND"),
            ("initializer_list", "{tuple, sep}"),
        ],
        "return {tuple, sep};",
        "return {tuple, other};",
    );
    assert_rejected(&[
        "void run(int value ATTR { use(value); }",
        "void run(int value ATTR, ) { use(value); }",
    ]);
}

#[test]
fn preprocessor_aliases_keep_both_type_branches() {
    for condition in ["#ifdef OPTION", "#ifndef OPTION", "#if defined(OPTION)"] {
        let source = format!(
            "using value_type =\n{condition}\nLeft;\n#else\nRight;\n#endif\nvalue_type value;"
        );
        assert_complete_edit(
            &source,
            &[
                ("type_descriptor", "Left"),
                ("type_descriptor", "Right"),
                ("declaration", "value_type value;"),
            ],
            "Right;",
            "Other;",
        );
    }
    let range_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/ranges.h");
    assert_complete_edit(
        original_lines(range_header, 681, 721),
        &[
            ("type_descriptor", "std::iter_value_t<It>"),
            (
                "type_descriptor",
                "typename std::iterator_traits<It>::value_type",
            ),
            ("call_expression", "value_formatter_.format(*it, ctx)"),
        ],
        "return out;",
        "return ctx.out();",
    );
    assert_complete_edit(
        range_header,
        &[
            ("type_descriptor", "std::iter_value_t<It>"),
            (
                "type_descriptor",
                "typename std::iterator_traits<It>::value_type",
            ),
            ("member_initializer", "sep{s}"),
            ("cast_expression", "static_cast<T&&>(rng)"),
            ("call_expression", "value_formatter_.format(*it, ctx)"),
        ],
        "if (it == value.end) return out;",
        "if (it == value.end) return ctx.out();",
    );
    assert_rejected(&[
        "using Alias =\n#ifdef OPTION\nLeft;\n#else\nRight;\n",
        "using Alias =\n#ifdef OPTION\nLeft\n#else\nRight;\n#endif\n",
        "using Alias =\n#ifdef OPTION\nLeft;\n#endif\nRight;\n#else\n",
    ]);
}

#[test]
fn template_base_values_keep_expressions_and_packs() {
    for value in ["N - 1", "T::value", "bool(T::value)"] {
        let base = format!("Holder<{value}>");
        let source = format!("template<class T, int N> struct Item : {base} {{}};");
        assert_complete_edit(
            &source,
            &[
                ("template_base_class", &base),
                ("value_template_argument", value),
            ],
            "Holder<",
            "Other<",
        );
    }
    assert_complete_edit(
        "template<class... T> struct Item : Holder<T...> {};",
        &[("template_argument_pack_expansion", "T...")],
        "Holder<",
        "Other<",
    );
    let range_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/ranges.h");
    assert_complete_edit(
        original_lines(range_header, 155, 158),
        &[
            ("value_template_argument", "N - 1"),
            ("template_argument_pack_expansion", "Ns..."),
        ],
        "N - 1",
        "N - 2",
    );
    assert_complete_edit(
        original_lines(range_header, 252, 259),
        &[(
            "field_expression",
            "std::is_same<uncvref_type<T>, T>::value",
        )],
        "range_format::disabled",
        "range_format::sequence",
    );
    assert_rejected(&[
        "template<int N> struct Item : Holder<N -> {};",
        "template<class T> struct Item : Holder<T::> {};",
        "template<class... T> struct Item : Holder<T....> {};",
    ]);
}

#[test]
fn template_defaults_and_arrays_keep_type_roles() {
    assert_complete_edit(
        "template<class T, bool = T::value> struct Item {};",
        &[
            ("non_type_template_parameter", "bool = T::value"),
            ("template_value_default", "= T::value"),
            ("field_expression", "T::value"),
        ],
        "T::value",
        "T::enabled",
    );
    assert_complete_edit(
        "template<class T, int N> struct Item<T[N]> {};",
        &[("template_type_argument", "T[N]")],
        "[N]",
        "[N + 1]",
    );
    let range_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/ranges.h");
    assert_complete_edit(
        original_lines(range_header, 167, 171),
        &[("template_value_default", "= is_tuple_like_<T>::value")],
        "= false;",
        "= true;",
    );
    assert_complete_edit(
        original_lines(range_header, 235, 237),
        &[("template_type_argument", "T[N]")],
        "[N]",
        "[N + 1]",
    );
    assert_rejected(&[
        "template<bool => struct Item {};",
        "template<class T, int N> struct Item<T[N> {};",
    ]);
}

#[test]
fn braced_member_initializers_keep_values_and_bodies() {
    assert_complete_edit(
        "struct Item { Item(int value) : field{value} { use(field); } int field; };",
        &[
            ("member_initializer", "field{value}"),
            ("initializer_list", "{value}"),
            ("call_expression", "use(field)"),
        ],
        "use(field)",
        "save(field)",
    );
    let range_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/ranges.h");
    assert_complete_edit(
        original_lines(range_header, 724, 730),
        &[
            ("member_initializer", "tuple(t)"),
            ("member_initializer", "sep{s}"),
            ("initializer_list", "{s}"),
        ],
        "sep{s}",
        "sep{other}",
    );
    assert_rejected(&[
        "struct Item { Item(int value) : field{value {} int field; };",
        "struct Item { Item(int value) : field{value} int field; };",
    ]);
}

#[test]
fn abstract_rvalue_references_keep_casts_and_template_arguments() {
    assert_complete_edit(
        "template<class T> auto run(T&& value) -> T&& { return static_cast<T&&>(value); }",
        &[
            ("type_descriptor", "T&&"),
            ("cast_expression", "static_cast<T&&>(value)"),
        ],
        "return static_cast<T&&>(value);",
        "return static_cast<T&&>(other);",
    );
    assert_complete_edit(
        "template<class T> void run() { use(std::declval<T&&>()); }",
        &[
            ("template_type_argument", "T&&"),
            ("call_expression", "std::declval<T&&>()"),
        ],
        "use(",
        "save(",
    );
    for source in ["using Alias = int&&;", "struct Item; using Alias = Item&&;"] {
        assert_complete_edit(source, &[], "Alias", "Other");
    }
    let range_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/ranges.h");
    assert_complete_edit(
        original_lines(range_header, 71, 80),
        &[
            ("type_descriptor", "T&&"),
            ("cast_expression", "static_cast<T&&>(rng)"),
            ("call_expression", "static_cast<T&&>(rng).begin()"),
            ("call_expression", "static_cast<T&&>(rng).end()"),
        ],
        "return static_cast<T&&>(rng).begin();",
        "return static_cast<T&&>(rng).other();",
    );
    assert_rejected(&[
        "using Alias = int&&&&;",
        "template<class T> void run() { use(std::declval<T&&&>()); }",
        "template<class T> void run() { use(static_cast<T&&>(value); }",
    ]);
}

#[test]
fn fmt_std_macros_keep_words_types_and_bodies() {
    let words = "FMT_PRAGMA_CLANG(diagnostic push)\nFMT_PRAGMA_CLANG(diagnostic pop)\nFMT_PRAGMA_CLANG(diagnostic ignored \"-Wbit-int-extension\")";
    assert_complete_edit(
        words,
        &[
            ("identifier", "diagnostic"),
            ("identifier", "push"),
            ("identifier", "pop"),
            ("string_literal", "\"-Wbit-int-extension\""),
        ],
        "push",
        "pop",
    );
    assert_complete_edit(
        "void run() { TRY { read(); } CATCH(const std::error&) { save(); } }",
        &[
            ("macro_type_argument", "const std::error&"),
            ("qualified_type", "std::error"),
            ("call_expression", "read()"),
            ("call_expression", "save()"),
        ],
        "save()",
        "finish()",
    );
    assert_rejected(&[
        "FMT_PRAGMA_CLANG(diagnostic push",
        "void run() { CATCH(const std::error&) { save(); }",
    ]);
}

#[test]
fn fmt_dependent_members_keep_template_and_decltype_prefixes() {
    for access in [".", "->"] {
        let field = format!("value{access}template read");
        let template = format!("{field}<int>");
        let call = format!("{template}()");
        let source = format!("void run() {{ {call}; }}");
        assert_complete_edit(
            &source,
            &[
                ("field_expression", &field),
                ("template_id_expression", &template),
                ("call_expression", &call),
                ("identifier", "value"),
            ],
            "<int>",
            "<long>",
        );
    }
    assert_complete_edit(
        "void run() { use(decltype(value)::flag); }",
        &[
            ("decltype_specifier", "decltype(value)"),
            ("field_expression", "decltype(value)::flag"),
            ("identifier", "flag"),
        ],
        "flag",
        "other",
    );
    assert_rejected(&[
        "void run() { value.template<int>(3); }",
        "void run() { value->template read<int(; }",
        "void run() { use(decltype(value)::); }",
    ]);
}

#[test]
fn fmt_function_pointer_template_arguments_keep_parameters() {
    for (argument, parameters) in [
        ("void (*)(void*)", "(void*)"),
        ("void (*const)(void*)", "(void*)"),
        ("void (*)(int value)", "(int value)"),
    ] {
        let source = format!("Holder<{argument}> value;");
        assert_complete_edit(
            &source,
            &[
                ("template_type_argument", argument),
                ("parameter_list", parameters),
                ("primitive_type", "void"),
            ],
            "Holder",
            "Owner",
        );
    }
    assert_complete_edit(
        "void run() { use(tag<void (*)(void*)>()); }",
        &[
            ("template_type_argument", "void (*)(void*)"),
            ("call_expression", "tag<void (*)(void*)>()"),
            ("parameter_list", "(void*)"),
        ],
        "tag<",
        "other<",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/std.h");
    assert_complete_edit(
        original_lines(original, 223, 257),
        &[
            ("template_type_argument", "void (*)(void*)"),
            ("parameter_list", "(void*)"),
            ("call_expression", "ti.name()"),
        ],
        "&free",
        "&release",
    );
    assert_rejected(&[
        "Holder<void (*)(void*> value;",
        "Holder<void (*)(void*) value;",
        "Holder<void (*)(void*,)> value;",
    ]);
}

#[test]
fn fmt_bit_precise_integer_types_keep_width_expressions() {
    for prefix in ["", "signed ", "unsigned "] {
        let primitive = format!("{prefix}_BitInt(7)");
        let source = format!("{primitive} run({primitive} value) {{ return value; }}");
        assert_complete_edit(
            &source,
            &[
                ("primitive_type", &primitive),
                ("number_literal", "7"),
                ("identifier", "value"),
                ("return_statement", "return value;"),
            ],
            "7",
            "9",
        );
    }
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/std.h");
    assert_complete_edit(
        original_lines(original, 94, 95),
        &[
            ("primitive_type", "_BitInt(N)"),
            ("primitive_type", "unsigned _BitInt(N)"),
            ("identifier", "N"),
        ],
        "_BitInt(N)",
        "_BitInt(N + 1)",
    );
    assert_eq!(
        Parser::new(Language::cpp())
            .parse(original)
            .unwrap()
            .nodes()
            .len(),
        27_234,
    );
    assert_complete_edit(
        original,
        &[
            ("primitive_type", "_BitInt(N)"),
            ("primitive_type", "unsigned _BitInt(N)"),
            ("identifier", "push"),
            ("identifier", "pop"),
            ("field_expression", "bs.template to_string"),
            ("template_type_argument", "void (*)(void*)"),
            (
                "return_statement",
                "return this->write(ctx, this->nested(view));",
            ),
        ],
        "bs.template to_string<Char>()",
        "bs.template to_string<wchar_t>()",
    );
    assert_rejected(&[
        "_BitInt() bits;",
        "_BitInt(7 bits;",
        "unsigned _BitInt(7, 8) bits;",
    ]);
}

#[test]
fn fmt_qualified_construction_keeps_known_types_and_values() {
    let unknown = "void run() { use(detail::Handler(value)); }";
    assert_eq!(
        Parser::new(Language::cpp())
            .parse(unknown)
            .unwrap()
            .nodes()
            .len(),
        100,
    );
    assert_complete_edit(
        unknown,
        &[
            ("field_expression", "detail::Handler"),
            ("call_expression", "detail::Handler(value)"),
            ("identifier", "Handler"),
            ("identifier", "value"),
        ],
        "value",
        "other",
    );
    for (source, construction) in [
        (
            "namespace detail { struct Handler {}; void run() { use(detail::Handler(value)); } }",
            "detail::Handler(value)",
        ),
        (
            "struct Handler {}; void run() { use(::Handler(value)); }",
            "::Handler(value)",
        ),
    ] {
        assert_complete_edit(
            source,
            &[
                ("compound_literal_expression", construction),
                ("type_identifier", "Handler"),
                ("parenthesized_initializer", "(value)"),
                ("identifier", "value"),
            ],
            "value",
            "other",
        );
    }
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/printf.h");
    assert_eq!(
        Parser::new(Language::cpp())
            .parse(original)
            .unwrap()
            .nodes()
            .len(),
        22_637,
    );
    assert_complete_edit(
        original,
        &[
            ("template_id_expression", "operator()<bool>"),
            ("call_expression", "operator()<bool>(value)"),
            (
                "compound_literal_expression",
                "detail::printf_width_handler(specs)",
            ),
            ("type_identifier", "printf_width_handler"),
            ("return_statement", "return arg_index;"),
        ],
        "detail::printf_width_handler(specs)",
        "detail::printf_width_handler(other)",
    );
    assert_rejected(&[
        "namespace detail { struct Handler {}; void run() { use(detail::Handler(value); } }",
        "struct Handler {}; void run() { use(::Handler(value,)); }",
    ]);
}

#[test]
fn fmt_operator_template_calls_keep_arguments_and_bodies() {
    for (operator, argument, argument_kind) in [
        ("()", "bool", "template_type_argument"),
        ("()", "7", "value_template_argument"),
        ("+", "int", "template_type_argument"),
        (",", "int", "template_type_argument"),
    ] {
        let callee = format!("operator{operator}<{argument}>");
        let call = format!("{callee}(value)");
        let source = format!("void run() {{ {call}; use(value); }}");
        assert_complete_edit(
            &source,
            &[
                ("template_id_expression", &callee),
                ("overloaded_operator", operator),
                (argument_kind, argument),
                ("call_expression", &call),
                ("identifier", "value"),
                ("call_expression", "use(value)"),
            ],
            "use(value)",
            "save(value)",
        );
    }
    assert_complete_edit(
        "APPLY(operator, value);",
        &[
            ("macro_keyword_argument", "operator"),
            ("identifier", "value"),
        ],
        "value",
        "other",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/printf.h");
    for source in [
        original_lines(original, 131, 133),
        original_lines(original, 120, 159),
    ] {
        assert_complete_edit(
            source,
            &[
                ("template_id_expression", "operator()<bool>"),
                ("overloaded_operator", "()"),
                ("call_expression", "operator()<bool>(value)"),
                ("identifier", "value"),
            ],
            "operator()<bool>(value)",
            "operator()<bool>(other)",
        );
    }
    assert_rejected(&[
        "void run() { operator()<bool(value); }",
        "void run() { operator()<bool,>(value); }",
        "void run() { operator()<bool>(value; }",
    ]);
}

#[test]
fn official_unresolved_direct_lists_keep_declarations_and_values() {
    for source in [
        "A foo = {1, 2};",
        "A foo(1, 2);",
        "void run() { consume(foo{1, 2}); }",
    ] {
        assert_complete_edit(
            source,
            &[("number_literal", "1"), ("number_literal", "2")],
            "1, 2",
            "3, 2",
        );
    }
    let original = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/1df41c72575dd6be65f6db676111dfab69a80bf8a2e277e99b2ca8b21a0fc319.cpp"
    );
    assert_complete_edit(
        original,
        &[
            ("unresolved_direct_list_declaration", "A foo{1, 2};"),
            ("unresolved_direct_init_declarator", "foo{1, 2}"),
            ("number_literal", "1"),
            ("number_literal", "2"),
        ],
        "1, 2",
        "3, 2",
    );
    assert_complete_edit(
        "A foo{value, other}; void run() { use(A); use(foo); }",
        &[
            ("unresolved_direct_init_declarator", "foo{value, other}"),
            ("call_expression", "use(A)"),
            ("call_expression", "use(foo)"),
        ],
        "use(foo)",
        "read(foo)",
    );
    let member = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/e96cd37b4dae64560ba3b391a221b84ef8de5349be75f0c3547337d03f5b64d2.cpp"
    );
    assert_eq!(
        Parser::new(Language::cpp())
            .parse(member)
            .unwrap()
            .nodes()
            .len(),
        170,
    );
    assert_complete_edit(member, &[("identifier", "h")], "F g {h};", "F g {i};");
    assert_rejected(&["foo{1, 2};", "A foo{1, 2;", "A foo{1,, 2};", "A foo{1, 2}"]);
}

#[test]
fn fmt_explicit_macro_constructors_keep_names_and_bodies() {
    let source = "struct Owner { explicit ATTR Owner(int value) { use(value); } };";
    assert_complete_edit(
        source,
        &[
            ("unresolved_declaration_modifier", "ATTR"),
            (
                "constructor_definition",
                "explicit ATTR Owner(int value) { use(value); }",
            ),
            ("constructor_definition", "Owner(int value) { use(value); }"),
            ("call_expression", "use(value)"),
        ],
        "use(value)",
        "save(value)",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/compile.h");
    let constructor = original_lines(original, 576, 578).trim();
    for source in [original_lines(original, 569, 582), original] {
        assert_complete_edit(
            source,
            &[
                ("unresolved_declaration_modifier", "FMT_CONSTEXPR"),
                ("constructor_definition", constructor),
                ("call_expression", "std::forward<T>(args)"),
                ("return_statement", "return {data, N - 1};"),
            ],
            "fmt::format_to(data, fmt, std::forward<T>(args)...)",
            "fmt::write_to(data, fmt, std::forward<T>(args)...)",
        );
    }
    assert_rejected(&[
        "struct Owner { explicit ATTR Owner(int value { use(value); } };",
        "struct Owner { explicit ATTR Owner() { use(Owner); } };",
    ]);
}

#[test]
fn fmt_fold_expressions_keep_operands_operators_and_bodies() {
    for (operator, identity) in [("+", "0"), ("&&", "true"), ("||", "false")] {
        for fold in [
            format!("(use(args) {operator} ...)"),
            format!("(... {operator} use(args))"),
            format!("({identity} {operator} ... {operator} use(args))"),
        ] {
            let source = format!("template<class... T> auto run(T... args) {{ return {fold}; }}");
            assert_complete_edit(
                &source,
                &[("fold_expression", &fold), ("call_expression", "use(args)")],
                "use(args)",
                "save(args)",
            );
        }
    }
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/compile.h");
    assert_complete_edit(
        original_lines(original, 196, 222),
        &[
            (
                "fold_expression",
                "(try_format_argument(out, name, args) || ...)",
            ),
            ("attribute_specifier", "[[maybe_unused]]"),
            ("field_expression", "arg.value"),
            ("return_statement", "return out;"),
        ],
        "return out;",
        "return (out);",
    );
    let official = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/9da936f1235a30b34a3691f6e0cf1dc390c412634648696f5c2e0a9aa9dc7e9c.cpp"
    );
    assert_complete_edit(
        official,
        &[
            ("fold_expression", "(... + IndexOf<T>)"),
            ("fold_expression", "(IndexOf<T> + ...)"),
            ("fold_expression", "(1 + ... + IndexOf<T>)"),
            ("fold_expression", "(IndexOf<T> + ... + 1)"),
        ],
        "(1 + ... + IndexOf<T>)",
        "(2 + ... + IndexOf<T>)",
    );
    assert_rejected(&[
        "template<class... T> auto run(T... args) { return (args + ... || 0); }",
        "template<class... T> auto run(T... args) { return args + ...; }",
        "template<class... T> auto run(T... args) { return (... + ); }",
        "template<class... T> auto run(T... args) { return (args + 1 + ... + 0); }",
        "template<class T> bool run() { return (... || T); }",
    ]);
}

#[test]
fn fmt_constexpr_macro_functions_keep_modifiers_and_bodies() {
    let source = "template<class T> constexpr ATTR auto run(T value) -> T { return value; }";
    assert_complete_edit(
        source,
        &[
            ("unresolved_declaration_modifier", "ATTR"),
            (
                "function_definition",
                "constexpr ATTR auto run(T value) -> T { return value; }",
            ),
            (
                "function_definition",
                "auto run(T value) -> T { return value; }",
            ),
            ("return_statement", "return value;"),
        ],
        "return value;",
        "return (value);",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/compile.h");
    assert_complete_edit(
        original_lines(original, 228, 240),
        &[
            ("unresolved_declaration_modifier", "FMT_INLINE"),
            ("call_expression", "get_arg_checked<V, N>(args...)"),
            (
                "call_expression",
                "fmt.format(get_arg_checked<V, N>(args...), ctx)",
            ),
            ("field_expression", "fmt.format"),
        ],
        "fmt.format(get_arg_checked<V, N>(args...), ctx)",
        "fmt.render(get_arg_checked<V, N>(args...), ctx)",
    );
    assert_rejected(&[
        "template<class T> constexpr ATTR auto run(T value { return value; }",
        "template<class T> constexpr ATTR auto run(T value) -> T { return T; }",
    ]);
}

#[test]
fn fmt_attributed_parameters_keep_references_packs_and_bodies() {
    for source in [
        "void run([[maybe_unused]] int value = 1) { use(value); }",
        "void run([[maybe_unused]] [[vendor::tag]] int value) { use(value); }",
        "void run(__attribute__((unused)) int value) { use(value); }",
        "template<class T> void run([[maybe_unused]] const T& value) { use(value); }",
        "template<class... T> void run([[maybe_unused]] const T&... value) { use(value...); }",
    ] {
        assert_complete_edit(
            source,
            &[("identifier", "value"), ("identifier", "use")],
            "use(value",
            "save(value",
        );
    }
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/compile.h");
    assert_complete_edit(
        original_lines(original, 76, 84),
        &[
            ("attribute_specifier", "[[maybe_unused]]"),
            ("parameter_declaration", "[[maybe_unused]] const T& first"),
            ("parameter_declaration", "const T& first"),
            ("variadic_declarator", "&... rest"),
            ("return_statement", "return first;"),
            ("call_expression", "detail::get<N - 1>(rest...)"),
        ],
        "return first;",
        "return (first);",
    );
    assert_complete_edit(
        "int run() { int maybe_unused = 1; return maybe_unused; }",
        &[("identifier", "maybe_unused")],
        "return maybe_unused;",
        "return (maybe_unused);",
    );
    assert_rejected(&[
        "void run([maybe_unused] int value) { use(value); }",
        "void run([[maybe_unused] int value) { use(value); }",
        "void run([[maybe_unused]] int value,) { use(value); }",
        "template<class T> T run([[maybe_unused]] T value) { return T; }",
    ]);
}

#[test]
fn fmt_constexpr_operator_templates_keep_literals_and_bodies() {
    let source = "template<class T> constexpr auto operator+(T left, T right) { return 1; }";
    assert_complete_edit(
        source,
        &[
            (
                "operator_function_definition",
                "constexpr auto operator+(T left, T right) { return 1; }",
            ),
            (
                "operator_function_definition",
                "auto operator+(T left, T right) { return 1; }",
            ),
            ("keyword_auto", "auto"),
            ("return_statement", "return 1;"),
        ],
        "return 1;",
        "return 2;",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/compile.h");
    assert_complete_edit(
        &original[1_679..1_835],
        &[
            ("non_type_template_parameter", "detail::fixed_string Str"),
            ("literal_operator_id", "operator\"\"_cf"),
            (
                "operator_function_definition",
                "constexpr auto operator\"\"_cf() {\n  return FMT_COMPILE(Str.data);\n}",
            ),
            ("call_expression", "FMT_COMPILE(Str.data)"),
            ("field_expression", "Str.data"),
        ],
        "FMT_COMPILE(Str.data)",
        "FMT_COMPILE(Str.text)",
    );
    assert_rejected(&[
        "template<class T> constexpr auto operator+(T left, T right { return 1; }",
        "template<class T> constexpr auto operator+(T left, T right) { return 1;",
    ]);
}

#[test]
fn gmock_volatile_pointer_casts_keep_modifiers_and_values() {
    let source =
        "int value = 2; void run() { *static_cast<volatile int*>(nullptr) = 1; use(value); }";
    assert_complete_edit(
        source,
        &[
            ("cast_expression", "static_cast<volatile int*>(nullptr)"),
            ("type_descriptor", "volatile int*"),
            ("unresolved_declaration_modifier", "volatile"),
            ("primitive_type", "int"),
            ("pointer_qualifier_list", "*"),
            ("identifier", "value"),
        ],
        "*static_cast<volatile int*>(nullptr) = 1;",
        "*static_cast<volatile int*>(nullptr) = 2;",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    for source in [&original[251_909..254_491], original] {
        assert_complete_edit(
            source,
            &[
                ("cast_expression", "static_cast<volatile int*>(nullptr)"),
                ("unresolved_declaration_modifier", "volatile"),
                ("call_expression", "asm(\"int3\")"),
                ("identifier", "ReportTestPartResult"),
            ],
            "*static_cast<volatile int*>(nullptr) = 1;",
            "*static_cast<volatile int*>(nullptr) = 2;",
        );
    }
    assert_rejected(&[
        "void run() { *static_cast<volatile int*>(nullptr = 1; }",
        "void run() { *static_cast<volatile int*>(nullptr) = 1;",
        "int run() { return prefix int*; }",
        "struct Item { int value; }; int run() { return Item; }",
    ]);
}

#[test]
fn fmt_unnamed_reference_packs_keep_declarators_and_bodies() {
    let source = "template<class... T> void refs(const T&...) { ping(); } template<class... T> void named(T&... values); template<class... T> void pointers(T*...);";
    assert_complete_edit(
        source,
        &[
            ("variadic_declarator", "&..."),
            ("variadic_declarator", "&... values"),
            ("variadic_declarator", "*..."),
            ("call_expression", "ping()"),
        ],
        "ping()",
        "save()",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/compile.h");
    let function = &original[1_879..2_004];
    assert_complete_edit(
        function,
        &[
            ("template_declaration", function.trim_end()),
            ("variadic_declarator", "&..."),
            ("trailing_return_type", "-> const T&"),
            ("return_statement", "return value;"),
        ],
        "return value;",
        "return (value);",
    );
    assert_rejected(&[
        "template<class... T> void refs(T&...,);",
        "template<class... T> void refs(T&... { ping(); }",
        "void run() { value&...; }",
    ]);
}

#[test]
fn gmock_destructor_macro_bodies_keep_names_and_expressions() {
    let source = "struct Owner { ~Owner(); static int mutex_; }; Owner::~Owner() LOCK_(&Owner::mutex_) { done(); } Other::~Other() LOCK_(&Other::mutex_) { stop(); } struct Inline { ~Inline() LOCK_(&Owner::mutex_) { close(); } }; void keep() LOCK_(&Owner::mutex_) { keep_running(); }";
    assert_complete_edit(
        source,
        &[
            (
                "qualified_destructor_definition",
                "Owner::~Owner() LOCK_(&Owner::mutex_) { done(); }",
            ),
            (
                "qualified_destructor_definition",
                "Other::~Other() LOCK_(&Other::mutex_) { stop(); }",
            ),
            (
                "destructor_definition",
                "~Inline() LOCK_(&Owner::mutex_) { close(); }",
            ),
            ("unresolved_macro_call", "LOCK_(&Other::mutex_)"),
            ("unary_expression", "&Other::mutex_"),
            ("field_expression", "Owner::mutex_"),
            ("unresolved_function_attribute", "LOCK_(&Owner::mutex_)"),
            ("call_expression", "keep_running()"),
            ("call_expression", "done()"),
            ("call_expression", "stop()"),
            ("call_expression", "close()"),
        ],
        "done()",
        "release()",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    let function = &original[307_857..307_977];
    for source in [function, &original[304_782..307_978]] {
        assert_complete_edit(
            source,
            &[
                ("qualified_destructor_definition", function.trim_end()),
                (
                    "unresolved_macro_call",
                    "GTEST_LOCK_EXCLUDED_(&UnitTest::mutex_)",
                ),
                ("unary_expression", "&UnitTest::mutex_"),
                (
                    "call_expression",
                    "UnitTest::GetInstance()->PopGTestTrace()",
                ),
            ],
            "PopGTestTrace()",
            "PopOtherTrace()",
        );
    }
    for qualifier in ["override", "final", "override final", "final override"] {
        let source = format!("struct Derived {{ ~Derived() {qualifier} {{ close(); }} }};");
        assert_complete_edit(
            &source,
            &[
                ("virtual_specifier_sequence", qualifier),
                ("call_expression", "close()"),
            ],
            "close()",
            "finish()",
        );
    }
    assert_rejected(&[
        "struct Owner { ~Owner() const {} };",
        "Remote::~Remote() const {}",
        "Remote::~Remote() LOCK_(mutex_ { stop(); }",
        "Remote::~Remote() LOCK_() { stop();",
    ]);
}

#[test]
fn gmock_pointer_array_references_keep_declarators_and_values() {
    let source = "template<int N> void run(const char* const (&array)[N]) { use(array[N - 1]); consume(left * (right + 1)); }";
    assert_complete_edit(
        source,
        &[
            ("parenthesized_declarator", "(&array)"),
            ("declarator", "* const (&array)[N]"),
            ("pointer_qualifier", "const"),
            ("call_expression", "use(array[N - 1])"),
            ("multiplicative_expression", "left * (right + 1)"),
        ],
        "use(array[N - 1])",
        "save(array[N - 1])",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    let function = &original[141_381..141_540];
    for source in [function, &original[138_304..146_790]] {
        assert_complete_edit(
            source,
            &[
                ("non_type_template_parameter", "size_t kSize"),
                ("parenthesized_declarator", "(&array)"),
                ("declarator", "* const (&array)[kSize]"),
                (
                    "call_expression",
                    "std::vector<std::string>(array, array + kSize)",
                ),
            ],
            "array + kSize",
            "array + kSize - 1",
        );
    }
    assert_rejected(&[
        "void run(const char* const (&array)[4] { use(array); }",
        "void run(const char* const (&array)[4) {}",
        "void run(const char* const (&array[4]) {}",
    ]);
}

#[test]
fn gmock_const_template_members_keep_types_and_values() {
    let source = "struct Cursor {}; template<class T> struct Seq { struct Cursor {}; }; const Seq<int>::Cursor result; void run() { const std::vector<Entry>::iterator it = entries.begin(); consume(ns::traits<int>::value * factor); consume<ns::traits<long>::value>(); out = ns::formatter<int>::format(item); use(it); }";
    assert_complete_edit(
        source,
        &[
            ("type_specifier", "const Seq<int>::Cursor"),
            (
                "unresolved_template_member_type_specifier",
                "const std::vector<Entry>::iterator",
            ),
            (
                "unresolved_template_member_init_declarator",
                "it = entries.begin()",
            ),
            ("field_expression", "ns::traits<int>::value"),
            ("value_template_argument", "ns::traits<long>::value"),
            (
                "multiplicative_expression",
                "ns::traits<int>::value * factor",
            ),
            ("call_expression", "ns::formatter<int>::format(item)"),
        ],
        "use(it)",
        "save(it)",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    let function = &original[139_650..140_313];
    assert_complete_edit(
        function,
        &[
            ("function_definition", function.trim_end()),
            (
                "unresolved_template_member_type_specifier",
                "const std::vector<TestProperty>::iterator",
            ),
            (
                "call_expression",
                "ValidateTestProperty(xml_element, test_property)",
            ),
            (
                "call_expression",
                "property_with_matching_key->SetValue(test_property.value())",
            ),
        ],
        "test_property.value()",
        "test_property.other()",
    );
    assert_rejected(&[
        "void run() { const std::vector<Entry>::iterator it = ; }",
        "void run() { const std::vector<Entry>::iterator it }",
        "void run() { const std::vector<Entry>::::iterator it; }",
    ]);
}

#[test]
fn gmock_bound_owner_iterators_keep_types_and_values() {
    let source = "using StateMap = Map<int>; void run() { for (StateMap::const_iterator it = map.begin(); it != map.end(); ++it) use(*it); for (StateMap::value * factor; active; step()) tick(); for (StateMap::call(item); active; step()) tick(); consume(StateMap::value); consume<StateMap::value>(); StateMap::value * factor; StateMap::call(item); out = StateMap::call(item); }";
    assert_complete_edit(
        source,
        &[
            (
                "unresolved_qualified_member_type_specifier",
                "StateMap::const_iterator",
            ),
            (
                "unresolved_qualified_member_declaration",
                "StateMap::const_iterator it = map.begin();",
            ),
            (
                "unresolved_template_member_init_declarator",
                "it = map.begin()",
            ),
            ("field_expression", "StateMap::value"),
            ("value_template_argument", "StateMap::value"),
            ("multiplicative_expression", "StateMap::value * factor"),
            ("call_expression", "StateMap::call(item)"),
            ("call_expression", "use(*it)"),
        ],
        "use(*it)",
        "save(*it)",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    for source in [&original[512_003..516_323], &original[493_254..524_647]] {
        assert_complete_edit(
            source,
            &[
                (
                    "unresolved_qualified_member_type_specifier",
                    "StateMap::const_iterator",
                ),
                ("call_expression", "_exit(1)"),
                ("call_expression", "UninterestingCallReactionMap()"),
            ],
            "leaked_count++",
            "leaked_count += 1",
        );
    }
    assert_rejected(&[
        "using StateMap = Map<int>; void run() { for (StateMap::iterator it = ; it; ++it) use(it); }",
        "using StateMap = Map<int>; void run() { for (StateMap::iterator it it; ++it) use(it); }",
        "using StateMap = Map<int>; void run() { for (StateMap::::iterator it = begin(); it; ++it) use(it); }",
    ]);
}

#[test]
fn gmock_this_captures_keep_lambda_bodies() {
    for capture in ["[this]", "[&, this]", "[=, this]"] {
        let source = format!(
            "struct Owner {{ void run() {{ auto action = {capture} {{ return this->value; }}; consume(action()); }} }};"
        );
        assert_complete_edit(
            &source,
            &[
                ("lambda_capture", "this"),
                ("primary_expression", "this"),
                ("call_expression", "action()"),
                ("call_expression", "consume(action())"),
            ],
            "this->value",
            "this->other",
        );
    }
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    let function = &original[504_330..508_967];
    assert_complete_edit(
        function,
        &[
            ("function_definition", function.trim_end()),
            ("lambda_capture", "this"),
            ("call_expression", "perform_action()"),
            ("call_expression", "handle_failures()"),
        ],
        "return result;",
        "return other;",
    );
    assert_rejected(&[
        "struct Owner { void run() { auto action = [this,] {}; } };",
        "struct Owner { void run() { auto action = [&this] {}; } };",
        "struct Owner { void run() { auto action = [&, this {}; } };",
    ]);
}

#[test]
fn gmock_preprocessor_initializers_keep_values_and_directives() {
    let source = "int values[] = { first(),\n#if FLAG\nsecond(),\n#else\nthird(),\n#endif\n};";
    assert_complete_edit(
        source,
        &[
            ("preprocessor_conditional", "#if FLAG"),
            ("preprocessor_conditional", "#else"),
            ("preprocessor_line", "#endif\n"),
            ("call_expression", "first()"),
            ("call_expression", "second()"),
            ("call_expression", "third()"),
        ],
        "third()",
        "last()",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    let function = &original[391_970..392_364];
    for source in [function, &original[389_998..433_798]] {
        assert_complete_edit(
            source,
            &[
                ("function_definition", function.trim_end()),
                ("preprocessor_conditional", "#if GTEST_OS_NETBSD"),
                ("preprocessor_line", "#endif\n"),
                ("sizeof_expression", "sizeof(struct kinfo_proc)"),
                ("call_expression", "getpid()"),
                (
                    "call_expression",
                    "sysctl(mib, miblen, &info, &size, NULL, 0)",
                ),
            ],
            "return 0;",
            "return 1;",
        );
    }
    assert_rejected(&[
        "int values[] = { first()\n#if FLAG\nsecond(),\n#endif\n};",
        "int values[] = { first(),\n#if FLAG\nsecond() third(),\n#endif\n};",
        "int values[] = { first(),\n#if FLAG\nsecond(),\n#endif\n;",
    ]);
}

#[test]
fn gmock_leading_macro_strings_keep_fragments_and_values() {
    let source = "#define KEEP_PREFIX L \"text\"\nconst char* text = PREFIX_ \"head\" SUFFIX_ \"tail\"; void run() { int L = 1; consume(L, L\"wide\"); consume(PREFIX_ \"suffix\", PREFIX_, \"literal\", value * 2, trait<PREFIX_>::value); }";
    assert_complete_edit(
        source,
        &[
            (
                "unresolved_macro_string",
                "PREFIX_ \"head\" SUFFIX_ \"tail\"",
            ),
            ("unresolved_macro_string", "PREFIX_ \"suffix\""),
            ("primary_expression", "PREFIX_"),
            ("primary_expression", "\"literal\""),
            ("primary_expression", "L"),
            ("encoded_string_literal", "L\"wide\""),
            ("preprocessor_token", "L"),
            ("value_template_argument", "PREFIX_"),
            ("multiplicative_expression", "value * 2"),
        ],
        "\"suffix\"",
        "\"changed\"",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    let function = &original[293_926..294_256];
    for source in [function, &original[261_195..304_782]] {
        assert_complete_edit(
            source,
            &[
                ("function_definition", function.trim_end()),
                (
                    "unresolved_macro_string",
                    "GTEST_FLAG_PREFIX_ \"internal_\"",
                ),
                (
                    "call_expression",
                    "SkipPrefix(GTEST_FLAG_PREFIX_ \"internal_\", &str)",
                ),
                ("primary_expression", "GTEST_FLAG_PREFIX_"),
            ],
            "GTEST_FLAG_PREFIX_ \"internal_\"",
            "GTEST_FLAG_PREFIX_ \"private_\"",
        );
    }
    assert_rejected(&[
        "void run() { consume(PREFIX_ 123 \"suffix\"); }",
        "void run() { consume(PREFIX_ \"suffix\"; }",
        "const char* text = PREFIX_ \"suffix\" 123;",
    ]);
    for prefix in ["u8", "u", "U", "L"] {
        for gap in [" ", "\t", "\n", "/* gap */", "// gap\n"] {
            let source = format!("void run() {{ consume({prefix}{gap}\"text\", value); }}");
            assert_rejected(&[&source]);
        }
    }
}

#[test]
fn gmock_unnamed_pointer_parameters_keep_types_and_values() {
    let source = "void take(Unknown*, Unknown**, Unknown&); void run() { consume(Value * 2); }";
    assert_complete_edit(
        source,
        &[
            ("parameter_declaration", "Unknown*"),
            ("parameter_declaration", "Unknown**"),
            ("parameter_declaration", "Unknown&"),
            ("unresolved_parameter_type", "Unknown"),
            ("multiplicative_expression", "Value * 2"),
            ("call_expression", "consume(Value * 2)"),
        ],
        "Value * 2",
        "Value * 3",
    );
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    assert_complete_edit(
        &original[289_104..289_425],
        &[
            ("parameter_declaration", "UnitTest*"),
            ("unresolved_parameter_type", "UnitTest"),
            ("call_expression", "GetUnitTestImpl()"),
            (
                "call_expression",
                "GetUnitTestImpl()->CurrentOsStackTraceExceptTop(skip_count + 1)",
            ),
        ],
        "skip_count + 1",
        "skip_count + 2",
    );
    assert_rejected(&[
        "void take(Unknown*,);",
        "void take(Unknown*;",
        "void run() { consume(Value *); }",
    ]);
}

#[test]
fn gmock_preprocessor_else_branches_keep_bodies() {
    for tail in ["else { third(); }", "else { if (d) third(); }"] {
        let source = format!(
            "void run() {{\n#if OPTION\nif (a) {{ first(); }}\n#else\n#if OTHER\nif (b) {{ second(); }}\n#else\nif (c) {{ other(); }}\n#endif\n#endif\n{tail}\n}}"
        );
        assert_complete_edit(
            &source,
            &[
                ("preprocessor_else", "#endif\n#endif\nelse"),
                ("preprocessor_line", "#else\n"),
                ("call_expression", "first()"),
                ("call_expression", "second()"),
                ("call_expression", "other()"),
                ("call_expression", "third()"),
            ],
            "third()",
            "last()",
        );
    }
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    let factory = &original[362_968..364_905];
    for source in [factory, &original[310_515..369_860]] {
        assert_complete_edit(
            source,
            &[
                ("function_definition", factory.trim_end()),
                (
                    "preprocessor_else_directive",
                    "# endif  // GTEST_OS_WINDOWS\n",
                ),
                ("call_expression", "std::move(matcher)"),
                ("call_expression", "GetUnitTestImpl()"),
            ],
            "return true;",
            "return false;",
        );
    }
    assert_rejected(&[
        "void run() { if (a) first();\n#endif\nelse }",
        "void run() {\n#if OPTION\n#endif\nelse second(); }",
        "void run() { if (a) first();\n#endif\nelse second(); else third(); }",
    ]);
}

#[test]
fn gmock_template_function_modifiers_keep_bodies() {
    for prefix in [
        "API_A API_B",
        "API_A API_B API_C",
        "API_A API_B API_C API_D",
        "API_A API_B API_C API_D API_E",
    ] {
        let source =
            format!("template<class T> {prefix} static void run(T value) {{ consume(value); }}");
        assert_complete_edit(
            &source,
            &[
                ("template_declaration", &source),
                ("template_parameter", "class T"),
                ("unresolved_declaration_modifier", "API_A"),
                ("unresolved_declaration_modifier", "API_B"),
                (
                    "function_definition",
                    "static void run(T value) { consume(value); }",
                ),
                ("call_expression", "consume(value)"),
            ],
            "consume(value)",
            "consume(other)",
        );
    }
    assert_rejected(&[
        "template<class T> API_A API_B static void run(T value) { consume(value);",
        "template<class T> API_A API_B static void run(T value { consume(value); }",
        "template<class T> API_A API_B static void (T value) { consume(value); }",
    ]);
    let original = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    assert_complete_edit(
        &original[438_074..450_933],
        &[
            (
                "template_declaration",
                original[443_659..444_685].trim_end(),
            ),
            (
                "unresolved_declaration_modifier",
                "GTEST_ATTRIBUTE_NO_SANITIZE_HWADDRESS_",
            ),
            (
                "unresolved_declaration_modifier",
                "GTEST_ATTRIBUTE_NO_SANITIZE_THREAD_",
            ),
            ("call_expression", "PrintAsStringLiteralTo(cur, os)"),
            (
                "call_expression",
                "PrintCharsAsStringTo(begin, len - 1, os)",
            ),
        ],
        "return print_format;",
        "return kAsIs;",
    );
}

#[test]
fn gmock_template_owner_special_functions_keep_bodies() {
    let source = "template<class T> struct Box; template<> struct Box<int> { Box(); ~Box(); }; Box<int>::Box() { ping(); } Box<int>::~Box() { done(); } Raw<const std::string&>::Raw(const char* value) { use(value); } void f() { consume(ns::traits<int>::value); }";
    assert_complete_edit(
        source,
        &[
            (
                "qualified_constructor_definition",
                "Box<int>::Box() { ping(); }",
            ),
            (
                "qualified_destructor_definition",
                "Box<int>::~Box() { done(); }",
            ),
            (
                "qualified_constructor_definition",
                "Raw<const std::string&>::Raw(const char* value) { use(value); }",
            ),
            ("call_expression", "ping()"),
            ("call_expression", "done()"),
            ("call_expression", "use(value)"),
            ("field_expression", "ns::traits<int>::value"),
        ],
        "ping()",
        "pong()",
    );
    assert_rejected(&[
        "Box<int>::Box( { ping(); }",
        "Box<int>::~Box() { done();",
        "Box<,>::Box() { ping(); }",
    ]);
}

#[test]
fn gmock_static_macro_declarations_keep_arguments_and_scope() {
    let source = "static DECLARE_LOCK(lock); static DECLARE_LOCK(); DECLARE_LOCK(plain); void f() { Value * factor; Value * 2; ping(); }";
    assert_complete_edit(
        source,
        &[
            (
                "unresolved_top_level_macro_declaration",
                "static DECLARE_LOCK(lock);",
            ),
            (
                "unresolved_top_level_macro_declaration",
                "DECLARE_LOCK(lock);",
            ),
            (
                "unresolved_top_level_macro_declaration",
                "static DECLARE_LOCK();",
            ),
            (
                "unresolved_top_level_macro_declaration",
                "DECLARE_LOCK(plain);",
            ),
            ("multiplicative_expression", "Value * factor"),
            ("multiplicative_expression", "Value * 2"),
            ("call_expression", "ping()"),
        ],
        "ping()",
        "pong()",
    );
    assert_rejected(&[
        "static DECLARE_LOCK(lock)",
        "static DECLARE_LOCK(lock;",
        "static DECLARE_LOCK(,);",
    ]);
}

#[test]
fn gmock_static_unresolved_pointers_keep_declarations_and_values() {
    let source = "Entry* get() { static Entry* const cached = create(); use(cached); Value * factor; Value * 2; return cached; }";
    assert_complete_edit(
        source,
        &[
            (
                "unresolved_pointer_declaration",
                "static Entry* const cached = create();",
            ),
            (
                "unresolved_pointer_declaration",
                "Entry* const cached = create();",
            ),
            ("call_expression", "create()"),
            ("call_expression", "use(cached)"),
            ("multiplicative_expression", "Value * factor"),
            ("multiplicative_expression", "Value * 2"),
            ("return_statement", "return cached;"),
        ],
        "use(cached)",
        "save(cached)",
    );
    assert_rejected(&[
        "void f() { static Entry* p = ; }",
        "void f() { static Entry* = current; }",
        "void f() { static Value * 2; }",
    ]);
}

#[test]
fn gmock_member_initializers_keep_macro_modifiers_and_directives() {
    let source = "struct Item { Item() : first_(0), PUSH_(4355) second_(this), POP_() third_(0),\n#if OPTION\n fourth_(0),\n#else\n fifth_(0),\n#endif\n last_()\n#if OTHER\n#endif\n { ping(); } };";
    assert_complete_edit(
        source,
        &[
            ("unresolved_macro_call", "PUSH_(4355)"),
            ("unresolved_macro_call", "POP_()"),
            ("member_initializer", "first_(0)"),
            ("member_initializer", "second_(this)"),
            ("member_initializer", "third_(0)"),
            ("member_initializer", "fourth_(0)"),
            ("member_initializer", "fifth_(0)"),
            ("member_initializer", "last_()"),
            ("preprocessor_conditional", "#if OPTION"),
            ("preprocessor_conditional", "#else"),
            ("preprocessor_conditional", "#endif"),
            ("preprocessor_conditional", "#if OTHER"),
            ("call_expression", "ping()"),
        ],
        "ping()",
        "pong()",
    );
    assert_rejected(&[
        "struct Item { Item() : PUSH_(,) value_(0) {} };",
        "struct Item { Item() : PUSH_() value_(0), {} };",
        "struct Item { Item() :\n#if OPTION\n#endif\n {} };",
        "void f() { return PUSH_() value_(0); }",
    ]);
}

#[test]
fn gmock_pointer_for_initializers_keep_declarations_and_values() {
    let source = "void walk() { for (Entry* current = head; current != nullptr; current = current->next) { use(current); } for (Entry* p = head; p; ++p) if (ready) use(p); for (Entry * factor; ready; ++tick) consume(factor); for (Entry * 2; ready; ++tick) consume(tick); }";
    assert_complete_edit(
        source,
        &[
            ("unresolved_pointer_declaration", "Entry* current = head;"),
            ("unresolved_pointer_declaration", "Entry* p = head;"),
            (
                "for_statement",
                "for (Entry* current = head; current != nullptr; current = current->next) { use(current); }",
            ),
            (
                "unmatched_for_statement",
                "for (Entry* p = head; p; ++p) if (ready) use(p);",
            ),
            ("call_expression", "use(current)"),
            ("multiplicative_expression", "Entry * factor"),
            ("multiplicative_expression", "Entry * 2"),
        ],
        "use(current)",
        "save(current)",
    );
    assert_rejected(&[
        "void f() { for (Entry* p = ; p; ++p) use(p); }",
        "void f() { for (Entry* p = head p; ++p) use(p); }",
        "void f() { for (Entry* p = head; p; ++p use(p); }",
    ]);
}

#[test]
fn gmock_template_qualified_iterators_keep_types_and_values() {
    let source = "struct Cursor {}; template<class T> struct Seq { struct Cursor {}; }; Seq<int>::Cursor result; void walk() { std::list<std::pair<char, const char*> >::const_iterator it = hunk.begin(); for (std::list<std::pair<char, const char*> >::const_iterator pos = hunk.begin(); pos != hunk.end(); ++pos) { use(*pos); } consume(ns::traits<int>::value * factor); consume<ns::traits<long>::value>(); out = ns::formatter<int>::format(item); } static_assert(!std::is_copy_constructible<Cursor>::value, \"\");";
    assert_complete_edit(
        source,
        &[
            ("type_specifier", "Seq<int>::Cursor"),
            (
                "unresolved_template_member_type_specifier",
                "std::list<std::pair<char, const char*> >::const_iterator",
            ),
            (
                "unresolved_template_member_init_declarator",
                "it = hunk.begin()",
            ),
            ("call_expression", "use(*pos)"),
            ("field_expression", "ns::traits<int>::value"),
            ("field_expression", "ns::traits<long>::value"),
            (
                "field_expression",
                "std::is_copy_constructible<Cursor>::value",
            ),
            ("call_expression", "ns::formatter<int>::format(item)"),
            (
                "multiplicative_expression",
                "ns::traits<int>::value * factor",
            ),
        ],
        "use(*pos)",
        "save(*pos)",
    );
    assert_complete_edit(
        "void call() { ns::formatter<long>::format(item); ns::traits<char>::value * factor; }",
        &[
            ("call_expression", "ns::formatter<long>::format(item)"),
            (
                "multiplicative_expression",
                "ns::traits<char>::value * factor",
            ),
        ],
        "item",
        "other",
    );
    assert_rejected(&[
        "void f() { std::list<int>::::iterator it; }",
        "void f() { std::list<int>::iterator it = ; }",
        "void f() { std::list<int>::iterator it }",
    ]);
}

#[test]
fn gmock_empty_member_initializers_keep_names_and_bodies() {
    let source = "struct Base {}; namespace ns { struct Other {}; } template<class T> struct Storage {}; struct Item : Base, ns::Other, Storage<int> { Item(int n) : Base(), ns::Other(), Storage<int>(), count_(n), value_() { ping(); } int count_; std::string value_; }; void work();";
    assert_complete_edit(
        source,
        &[
            ("member_initializer", "Base()"),
            ("member_initializer", "ns::Other()"),
            ("member_initializer", "Storage<int>()"),
            ("member_initializer", "count_(n)"),
            ("member_initializer", "value_()"),
            ("call_expression", "ping()"),
            ("function_declarator", "work()"),
        ],
        "ping()",
        "pong()",
    );
    assert_rejected(&[
        "struct Item { Item() : value_(); int value_; };",
        "struct Item { Item() : value_(), {} };",
        "struct Item { Item() : value_( {} };",
    ]);
}

#[test]
fn gmock_qualified_operator_definitions_keep_bodies() {
    let source = "void Remote::operator=(const Message& value) const { save(value); } struct Known { int operator()(int value) const; }; int Known::operator()(int value) const { return value; } template<typename T> struct Box { int operator()(int value) const; }; template<typename T> int Box<T>::operator()(int value) const { return value; } void use() { consume(Remote::value); }";
    assert_complete_edit(
        source,
        &[
            (
                "operator_function_declarator",
                "Remote::operator=(const Message& value) const",
            ),
            (
                "operator_function_definition",
                "void Remote::operator=(const Message& value) const { save(value); }",
            ),
            (
                "operator_function_declarator",
                "Known::operator()(int value) const",
            ),
            (
                "operator_function_declarator",
                "Box<T>::operator()(int value) const",
            ),
            ("return_statement", "return value;"),
            ("field_expression", "Remote::value"),
        ],
        "save(value)",
        "store(value)",
    );
    assert_rejected(&[
        "void Remote::operator=(const Message& value) const { save(value);",
        "void Remote::operator=(const Message& value const {}",
    ]);
}

#[test]
fn gmock_macro_strings_keep_preprocessor_lines_and_both_branches() {
    let source = "const char text[] = \"head\" APP_NAME_ \" tail\"\n#if FLAG\n\"enabled \" FEATURE_NAME_ \" now\"\n#else\n\"disabled\"\n#endif\n\"end\";";
    assert_complete_edit(
        source,
        &[
            ("preprocessor_conditional", "#if FLAG"),
            ("preprocessor_conditional", "#else"),
            ("preprocessor_conditional", "#endif"),
            ("string_literal", "\"enabled \""),
            ("identifier", "FEATURE_NAME_"),
            ("string_literal", "\"disabled\""),
            ("string_literal", "\"end\""),
        ],
        "\"enabled \"",
        "\"active \"",
    );
    assert_rejected(&[
        "const char text[] = \"head\" APP_NAME_ \"tail\"\n#if FLAG\n\"enabled\"\n#endif\n",
        "const char text[] = \"head\" APP_NAME_ \"tail\"\n#if FLAG\n123 \"bad\"\n#endif\n;",
    ]);
}

#[test]
fn gmock_macro_string_fragments_keep_tokens_and_values() {
    let source = "DEFINE_FLAG(catch_errors, true, \"prefix \" APP_NAME_ \" suffix\" \" more\"); const char* marker = \"a\" APP_NAME_ \"b\" HOME_URL_ \"c\"; void f() { consume(trait<APP_NAME_>::value, \"left\" \"right\"); consume(\"before\" APP_NAME_ \"after\"); }";
    assert_complete_edit(
        source,
        &[
            (
                "unresolved_macro_string",
                "\"prefix \" APP_NAME_ \" suffix\" \" more\"",
            ),
            ("string_literal", "\"prefix \""),
            ("identifier", "APP_NAME_"),
            ("concatenated_string", "\" suffix\" \" more\""),
            (
                "unresolved_macro_string",
                "\"a\" APP_NAME_ \"b\" HOME_URL_ \"c\"",
            ),
            ("call_expression", "consume(\"before\" APP_NAME_ \"after\")"),
            ("value_template_argument", "APP_NAME_"),
            ("concatenated_string", "\"left\" \"right\""),
        ],
        "\"prefix \"",
        "\"changed \"",
    );
    assert_rejected(&[
        "DEFINE_FLAG(flag, true, \"prefix \" APP_NAME_ \"suffix\";",
        "DEFINE_FLAG(flag, true, \"prefix \" 123 \"suffix\");",
        "void f() { return \"prefix \" 123 \"suffix\"; }",
    ]);
}

#[test]
#[ignore = "manual probe requiring IRONOAK_CPP_PROBE_LINES"]
fn gmock_original_lines_probe() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gmock-gtest-all.cc");
    let compile = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/compile.h");
    let printf = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/printf.h");
    let standard = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/std.h");
    let range_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/ranges.h");
    let range_tests = include_str!("../../../dataset/cpp/upstream/fmt/test/ranges-test.cc");
    let scan_header = include_str!("../../../dataset/cpp/upstream/fmt/test/scan.h");
    let compile_tests = include_str!("../../../dataset/cpp/upstream/fmt/test/compile-test.cc");
    let printf_tests = include_str!("../../../dataset/cpp/upstream/fmt/test/printf-test.cc");
    let core_tests = include_str!("../../../dataset/cpp/upstream/fmt/test/core-test.cc");
    let chrono_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/chrono.h");
    let format_inline = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/format-inl.h");
    let core_header = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/core.h");
    let standard_lines = std::iter::once(0)
        .chain(standard.match_indices('\n').map(|(at, _)| at + 1))
        .collect::<Vec<_>>();
    let printf_lines = std::iter::once(0)
        .chain(printf.match_indices('\n').map(|(at, _)| at + 1))
        .collect::<Vec<_>>();
    let compile_lines = std::iter::once(0)
        .chain(compile.match_indices('\n').map(|(at, _)| at + 1))
        .collect::<Vec<_>>();
    let lines = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(at, _)| at + 1))
        .collect::<Vec<_>>();
    let ranges = std::env::var("IRONOAK_CPP_PROBE_LINES").unwrap();
    if std::env::var_os("IRONOAK_CPP_PROBE_PRIOR_IMAGE").is_some() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bytes = std::fs::read(
            root.join("artifacts/cpp-all-wave36-format-inl-balanced-linkage-stage.asastg"),
        )
        .unwrap();
        let image = PrecompiledGrammar::from_bytes(&bytes).unwrap();
        let reference_language = image.language();
        let language = Language::cpp();
        let mut compared = 0;
        let mut compared_bytes = 0;
        for (source_root, report) in [
            (
                "dataset/cpp",
                "artifacts/cpp-all-wave36-format-inl-balanced-linkage-stage-release-reference.tsv",
            ),
            (
                "artifacts/parity-corpus-inputs/cpp",
                "artifacts/cpp-all-wave36-format-inl-balanced-linkage-stage-release-upstream.tsv",
            ),
        ] {
            let report = std::fs::read_to_string(root.join(report)).unwrap();
            for line in report
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .skip(1)
            {
                let fields = line.split('\t').collect::<Vec<_>>();
                assert_eq!(fields.len(), 13);
                if fields[2] != "clean" {
                    continue;
                }
                let name = fields[0].trim_matches('"');
                let input = std::fs::read_to_string(root.join(source_root).join(name)).unwrap();
                let bytes = u32::try_from(input.len()).unwrap();
                assert_eq!(bytes, fields[1].parse::<u32>().unwrap());
                let limits = Limits {
                    nodes: bytes.saturating_mul(8).max(65_536),
                    stack: 32_768,
                    tokens: bytes.saturating_mul(4).max(65_536),
                };
                let expected = Parser::with_limits(reference_language, limits)
                    .parse(&input)
                    .unwrap();
                let current = Parser::with_limits(language, limits).parse(&input).unwrap();
                assert_eq!(expected.statistics().errors, 0, "prior {name}");
                assert_eq!(current.statistics().errors, 0, "current {name}");
                assert_eq!(expected.nodes().len(), fields[5].parse::<usize>().unwrap());
                assert_eq!(expected.nodes().len(), current.nodes().len(), "{name}");
                for (index, (before, after)) in
                    expected.nodes().iter().zip(current.nodes()).enumerate()
                {
                    assert_eq!(
                        reference_language.symbol_name(before.symbol),
                        language.symbol_name(after.symbol),
                        "{name}: node {index} kind"
                    );
                    let mut after = *after;
                    after.symbol = before.symbol;
                    assert_eq!(*before, after, "{name}: node {index}");
                }
                assert_eq!(expected.source(), input);
                assert_eq!(current.source(), input);
                assert_tree(&expected);
                assert_tree(&current);
                compared += 1;
                compared_bytes += bytes;
                eprintln!(
                    "prior image {source_root}/{name} bytes={bytes} nodes={} exact=true",
                    current.nodes().len()
                );
            }
        }
        assert_eq!(compared, 168);
        assert_eq!(compared_bytes, 1_271_946);
        eprintln!("prior image comparison files={compared} bytes={compared_bytes} exact=true");
        for (name, input, nodes) in [
            ("compile.h1879..2004", &compile[1_879..2_004], Some(97)),
            ("gmock251909..254491", &source[251_909..254_491], None),
            ("compile.h1679..1835", &compile[1_679..1_835], None),
            (
                "compile.h76..84",
                &compile[compile_lines[75]..compile_lines[84]],
                Some(345),
            ),
            (
                "compile.h196..222",
                &compile[compile_lines[195]..compile_lines[222]],
                Some(747),
            ),
            (
                "compile.h228..240",
                &compile[compile_lines[227]..compile_lines[240]],
                Some(405),
            ),
            (
                "compile.h65..471",
                &compile[compile_lines[64]..compile_lines[471]],
                Some(13_819),
            ),
        ] {
            let limits = Limits {
                nodes: 65_536,
                stack: 32_768,
                tokens: 65_536,
            };
            let expected = Parser::with_limits(reference_language, limits)
                .parse(input)
                .unwrap();
            let current = Parser::with_limits(language, limits).parse(input).unwrap();
            assert_eq!(expected.statistics().errors, 0);
            assert_eq!(current.statistics().errors, 0);
            if let Some(nodes) = nodes {
                assert_eq!(expected.nodes().len(), nodes);
            }
            assert_eq!(expected.nodes().len(), current.nodes().len());
            for (before, after) in expected.nodes().iter().zip(current.nodes()) {
                assert_eq!(
                    reference_language.symbol_name(before.symbol),
                    language.symbol_name(after.symbol)
                );
                let mut after = *after;
                after.symbol = before.symbol;
                assert_eq!(*before, after);
            }
            assert_tree(&expected);
            assert_tree(&current);
            eprintln!(
                "prior original {name} bytes={} nodes={} exact=true",
                input.len(),
                current.nodes().len()
            );
        }
    }
    let mut failed = false;
    let printf_controls = std::env::var_os("IRONOAK_CPP_PROBE_PRINTF")
        .map(|_| {
            [
                "void run() { operator()<bool>(value); }",
                "int run() { return operator()<int>(value); }",
                &printf[printf_lines[130]..printf_lines[133]],
                &printf[printf_lines[119]..printf_lines[159]],
                printf,
            ]
        })
        .into_iter()
        .flatten();
    let printf_ranges = std::env::var("IRONOAK_CPP_PROBE_PRINTF_LINES").unwrap_or_default();
    let printf_synthetic = (!printf_ranges.is_empty())
        .then_some([
            "void run() { use(Box<int>(value)); }",
            "template<class T> struct Box {}; void run() { use(Box<int>(value)); }",
            "template<class T> struct Box {}; void run() { use(Box<int>()); }",
            "template<class T> struct Box {}; void run() { Box<int> value(other); }",
            "void run() { use(detail::Handler(value)); }",
            "namespace detail { struct Handler {}; void run() { use(detail::Handler(value)); } }",
            "struct Handler {}; void run() { use(::Handler(value)); }",
        ])
        .into_iter()
        .flatten();
    let printf_declarations = printf_ranges
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            let first: usize = first.parse().unwrap();
            let last: usize = last.parse().unwrap();
            &printf[printf_lines[first - 1]..printf_lines[last]]
        });
    let standard_ranges = std::env::var("IRONOAK_CPP_PROBE_STD_LINES").unwrap_or_default();
    let standard_controls = standard_ranges
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            let first: usize = first.parse().unwrap();
            let last: usize = last.parse().unwrap();
            &standard[standard_lines[first - 1]..standard_lines[last]]
        });
    let standard_whole = std::env::var_os("IRONOAK_CPP_PROBE_STD").map(|_| standard);
    let standard_synthetic = (!standard_ranges.is_empty())
        .then_some([
            "template<int N> using signed_bits = _BitInt(N);",
            "template<int N> using unsigned_bits = unsigned _BitInt(N);",
            "_BitInt(7) run(_BitInt(7) value) { return value; }",
            "unsigned _BitInt(7) bits;",
            "FMT_PRAGMA_CLANG(diagnostic push)",
            "FMT_PRAGMA_CLANG(diagnostic pop)",
            "FMT_PRAGMA_CLANG(diagnostic ignored \"-Wbit-int-extension\")",
            "void run() { value.template read<int>(); }",
            "void run() { value->template read<int>(); }",
            "void run() { use(decltype(value)::flag); }",
            "void run() { TRY { read(); } CATCH(const std::error&) { save(); } }",
            "Holder<void (*)(void*)> value;",
            "Holder<void (*)(int value)> value;",
            "Holder<void (*const)(void*)> value;",
            "void run() { use(tag<void (*)(void*)>()); }",
        ])
        .into_iter()
        .flatten();
    let range_selectors = std::env::var("IRONOAK_CPP_PROBE_RANGES_LINES").unwrap_or_default();
    let range_controls = range_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("ranges {name} original");
            original_lines(range_header, first.parse().unwrap(), last.parse().unwrap())
        });
    let range_whole = std::env::var_os("IRONOAK_CPP_PROBE_RANGES").map(|_| range_header);
    let range_test_selectors =
        std::env::var("IRONOAK_CPP_PROBE_RANGES_TEST_LINES").unwrap_or_default();
    let range_test_controls = range_test_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("ranges-test {name} original");
            original_lines(range_tests, first.parse().unwrap(), last.parse().unwrap())
        });
    let range_test_whole = std::env::var_os("IRONOAK_CPP_PROBE_RANGES_TEST").map(|_| range_tests);
    let scan_selectors = std::env::var("IRONOAK_CPP_PROBE_SCAN_LINES").unwrap_or_default();
    let scan_controls = scan_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("scan {name} original");
            original_lines(scan_header, first.parse().unwrap(), last.parse().unwrap())
        });
    let scan_whole = std::env::var_os("IRONOAK_CPP_PROBE_SCAN").map(|_| scan_header);
    let compile_test_selectors =
        std::env::var("IRONOAK_CPP_PROBE_COMPILE_TEST_LINES").unwrap_or_default();
    let compile_test_controls = compile_test_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("compile-test {name} original");
            original_lines(compile_tests, first.parse().unwrap(), last.parse().unwrap())
        });
    let compile_test_whole =
        std::env::var_os("IRONOAK_CPP_PROBE_COMPILE_TEST").map(|_| compile_tests);
    let printf_test_selectors =
        std::env::var("IRONOAK_CPP_PROBE_PRINTF_TEST_LINES").unwrap_or_default();
    let printf_test_controls = printf_test_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("printf-test {name} original");
            original_lines(printf_tests, first.parse().unwrap(), last.parse().unwrap())
        });
    let printf_test_whole = std::env::var_os("IRONOAK_CPP_PROBE_PRINTF_TEST").map(|_| printf_tests);
    let core_test_selectors =
        std::env::var("IRONOAK_CPP_PROBE_CORE_TEST_LINES").unwrap_or_default();
    let core_test_controls = core_test_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("core-test {name} original");
            original_lines(core_tests, first.parse().unwrap(), last.parse().unwrap())
        });
    let core_test_whole = std::env::var_os("IRONOAK_CPP_PROBE_CORE_TEST").map(|_| core_tests);
    let chrono_selectors = std::env::var("IRONOAK_CPP_PROBE_CHRONO_LINES").unwrap_or_default();
    let chrono_controls = chrono_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("chrono {name} original");
            original_lines(chrono_header, first.parse().unwrap(), last.parse().unwrap())
        });
    let chrono_whole = std::env::var_os("IRONOAK_CPP_PROBE_CHRONO").map(|_| chrono_header);
    let format_inline_selectors =
        std::env::var("IRONOAK_CPP_PROBE_FORMAT_INL_LINES").unwrap_or_default();
    let format_inline_controls = format_inline_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("format-inl {name} original");
            original_lines(format_inline, first.parse().unwrap(), last.parse().unwrap())
        });
    let format_inline_whole =
        std::env::var_os("IRONOAK_CPP_PROBE_FORMAT_INL").map(|_| format_inline);
    let core_selectors = std::env::var("IRONOAK_CPP_PROBE_CORE_LINES").unwrap_or_default();
    let core_controls = core_selectors
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            eprintln!("core {name} original");
            original_lines(core_header, first.parse().unwrap(), last.parse().unwrap())
        });
    let core_whole = std::env::var_os("IRONOAK_CPP_PROBE_CORE").map(|_| core_header);
    let core_synthetic = (!core_selectors.is_empty())
        .then_some([
            "#if !defined(FLAG) || FLAG >= 520\n#endif\n",
            "#if (!defined(FLAG) || FLAG >= 520)\n#endif\n",
            "#if VERSION >= 700 && (!defined(FLAG) || FLAG >= 520)\n#endif\n",
            "#if VERSION >= 700 && \\\n    (!defined(FLAG) || FLAG >= 520)\n#endif\n",
            "#if 0\n#elif VERSION >= 700 && \\\n    (!defined(__EDG_VERSION__) || __EDG_VERSION__ >= 520)\n#endif\n",
            "#if ATTR(fallthrough)\n#elif defined(__clang__)\n#elif VERSION >= 700 && \\\n    (!defined(__EDG_VERSION__) || __EDG_VERSION__ >= 520)\n#endif\n",
            "template<class T> auto get() -> decltype(std::declval<T>().data());",
            "template<class T> auto get() -> decltype(typename T::value_type());",
            "template<class T> auto get() -> decltype(std::declval<T&>().operator[](size_t()));",
            "template<class T> inline ATTR auto get(T value) -> T { return value; }",
            "template<class T> struct Box {\n#if X\nATTR_A\n#endif\nATTR_B Box(const T* p) : value_(p) {} const T* value_; };",
            "template<class T> struct Box { constexpr Box() noexcept {} constexpr Box(const T* p, int n) noexcept {}\n#if X\nATTR_A\n#endif\nATTR_B Box(const T* p) : value_(p) {} const T* value_; };",
            "template<class T> struct Box { template<class S, ENABLE_IF(ns::Trait<S>::value && ns::Same<typename S::value_type, T>::value)> constexpr Box(const S& s) : value_(s.data()) {} const T* value_; };",
            "struct Box { inline explicit operator bool() const noexcept { return true; } };",
            "PRAGMA(warning(disable : 4702))",
            "template<class T> struct Trait : Base<decltype(std::declval<T>().data())> {};",
            "template<class T> struct Trait; template<class T> struct Trait<T, Base<decltype(std::declval<T>().data())>> {};",
        ])
        .into_iter()
        .flatten();
    let format_inline_synthetic = (!format_inline_selectors.is_empty())
        .then_some([
            "template<class T> Entry<T>::Entry(T value) { use(value); }",
            "template<class T> Entry<T>::~Entry() { done(); }",
            "struct Entry { int value; } entries[] = {{1}, {2}};",
            "constexpr struct Entry { int value; } entries[] = {{1}, {2}};",
            "API constexpr struct Entry { int value; } entries[] = {{1}, {2}};",
            "void run() { constexpr struct Entry { int value; } entries[] = {{1}, {2}}; use(entries); }",
            "void run() { static constexpr int values[] = {\n#if OPTION\n1, 2\n#else\n3, 4\n#endif\n}; use(values); }",
            "void run() { static constexpr int values[] = {\n#if OPTION\n1, 2,\n#else\n3, 4,\n#endif\n}; use(values); }",
            "void run() { FMT_ASSERT(k >= info<double>::min_k && k <= info<double>::max_k, \"range\"); }",
            "void run() { if (q > max_value<uint32_t>() / 100) break; }",
            "void run() { if (q <= max_value<uint64_t>() / 10) use(q); }",
            "void run() { goto finish; finish: use(value); }",
            "template<class T> auto run(T value) { return format_handler<>{parse_context<>(value), {out, args, loc}}; }",
            "template<class F> struct Entry { using Base<F>::Base; };",
            "template<class T> auto run(T x) { using U = typename Info<T>::type; return bit_cast<U>(x); }",
            "extern \"C\" API(tag) int CONVENTION run(int value);",
            "extern \"C\" API(tag) int run(int value);",
            "extern \"C\" int CONVENTION run(int value);",
            "using U = conditional_t<sizeof(long) == 4, unsigned long, unsigned>;",
            "using U = conditional_t<(sizeof(long) == 4), unsigned long, unsigned>;",
        ])
        .into_iter()
        .flatten();
    let chrono_synthetic = (!chrono_selectors.is_empty())
        .then_some([
            "void run() { PRAGMA(diagnostic push) int value = 0; }",
            "void run() { PRAGMA(diagnostic ignored \"-W\") int value = 0; }",
            "void run() { PRAGMA(diagnostic push) PRAGMA(diagnostic ignored \"-W\") auto value = get(); PRAGMA(diagnostic pop) auto other = value; }",
            "using year = int; struct Date { auto year() const noexcept -> ns::year { return value; } };",
            "struct day {}; struct Date { auto day() const noexcept -> ns::day { return value; } };",
            "struct day {}; struct Date { auto other() const noexcept -> ns::day { return value; } };",
            "struct Name {}; int Name() { return 1; }",
            "using year = int; struct Date { auto year() const -> ns::year { return value; } }; void run() { Date date; use(date.year()); }",
            "struct Item {}; struct Holder { int Item; }; void run() { Holder value; use(value.Item); use(pointer->Item); }",
        ])
        .into_iter()
        .flatten();
    let core_test_synthetic = (!core_test_selectors.is_empty())
        .then_some([
            "template<template<typename> class Op> void run() { Op<int>()(0, 0); }",
            "template<template<typename> class Op> void run() { use(Op<int>()); }",
            "template<template<typename> class Op> void run() { Op<int>(); }",
            "void run(fmt::basic_format_arg<fmt::format_context>::handle h) {}",
            "void run(fmt::basic_format_arg<fmt::format_context> h) {}",
            "using Handle = fmt::basic_format_arg<fmt::format_context>::handle;",
            "template<class T, ns::enable_if_t<T, int> = 0> void run() { use(value); }",
            "template<class T, ns::enable_if_t<T, int> value = 0> void run() { use(value); }",
            "void run() { use(fmt::is_formattable<void>::value); }",
            "void run() { use(fmt::is_formattable<int>::value); }",
            "template<class T> void run() { use(std::is_integral<T>::value); }",
            "void run() { use(fmt::is_formattable<const wchar_t[3]>::value); }",
            "void run() { struct s; use(fmt::is_formattable<int(s::*)>::value); }",
            "void run() { struct s; use(fmt::is_formattable<int(s::*)()>::value); }",
            "void run() { use(fmt::is_formattable<void (*)()>::value); }",
            "template<class T> struct Item { MOCK_METHOD(void, call, (T)); };",
            "template<class T> struct Item { MOCK_METHOD(int, call, (T)); };",
            "template<class T> struct Item { MOCK_METHOD(int, call, (int)); };",
            "template<class T> struct Item { MOCK_METHOD(int, call, (T, int)); };",
            "struct Result {}; template<class T> struct Item { MOCK_METHOD(Result, call, (T)); };",
            "struct Item { template<class T> operator T() const { return T(); } };",
            "void run() { if (++*count > limit) throw std::exception(); }",
            "struct Item { auto operator=(char) -> Item& { if (++*count > limit) throw std::exception(); return *this; } };",
            "void run() { const volatile int* value = nullptr; }",
            "void run() { use(static_cast<const volatile void*>(value)); }",
        ])
        .into_iter()
        .flatten();
    let scan_synthetic = (!scan_selectors.is_empty())
        .then_some([
            "struct Item { Unbound* value; };",
            "struct Item { union { Unbound* value; }; };",
            "template<class T> struct Item { union { std::string* first; string_view* second; detail::Arg<T> arg; }; };",
            "template<class T> struct Item { Item(T value) : value_(std::move(value)) {} T value_; };",
            "template<class E> struct Item { auto error() -> E const { return E(); } };",
            "template<class E> struct Item { auto error() -> const E { return E(); } };",
            "auto error() -> int const { return 1; }",
            "struct Item { virtual void consume() = 0; };",
            "struct Buffer { struct iterator {}; }; using Iterator = Buffer::iterator;",
            "struct Buffer { struct iterator {}; }; using Iterator = Buffer::iterator; void run() { use(Buffer::value); }",
            "struct Item { constexpr explicit operator bool() const noexcept { return true; } };",
            "struct Item { explicit operator bool() const noexcept { return true; } };",
        ])
        .into_iter()
        .flatten();
    let range_test_synthetic = (!range_test_selectors.is_empty())
        .then_some([
            "struct Bad {}; void run() { EXPECT_THROW(use(), Bad); }",
            "struct Good {}; void run() { auto f = fmt::formatter<std::tuple<Good>>(); }",
            "struct Bad {}; void run() { auto f = fmt::formatter<std::tuple<Bad>>(); EXPECT_THROW(f.parse(ctx), Bad); }",
        ])
        .into_iter()
        .flatten();
    let range_synthetic = (!range_selectors.is_empty())
        .then_some([
            "template<int N> struct Item : Holder<N - 1> {};",
            "template<class T> struct Item : Holder<T::value> {};",
            "template<class... T> struct Item : Holder<T...> {};",
            "template<class T> struct Item : Holder<bool(T::value)> {};",
            "template<class T> using Alias = decltype(*detail::range_begin(std::declval<T&>()));",
            "template<class T> using Alias = decltype(std::declval<T&>());",
            "template<class T> using Alias = decltype(std::declval<const T&>());",
            "template<class T> using Alias = decltype(std::declval<const remove_cvref_t<T>&>());",
            "template<class T> auto run() -> decltype(*detail::range_begin(std::declval<T&>()));",
            "using Alias =\n#ifdef FOO\nLeft;\n#else\nRight;\n#endif\n",
            "struct Item { Item(int value) : field{value} {} int field; };",
            "struct Item { Item(int value) : field(value) {} int field; };",
            "template<class T, ENABLE(Cond<T>::value)> void run(const T& value);",
            "template<class T, ENABLE(!Cond<T>::value)> void run(const T& value);",
            "template<class T, ENABLE(Cond<T>::value)> void run(const T& value ATTR);",
            "template<class T> void run(const T& value ATTR);",
            "template<class T> void run(const T& value);",
            "void run(int value ATTR);",
        ])
        .into_iter()
        .flatten();
    let compile_get = std::env::var_os("IRONOAK_CPP_PROBE_COMPILE_GET")
        .map(|_| &compile[compile_lines[75]..compile_lines[84]]);
    let compile_prefix = std::env::var_os("IRONOAK_CPP_PROBE_COMPILE_PREFIX").map(|_| {
        [
            &compile[compile_lines[16]..compile_lines[21]],
            &compile[..compile_lines[21]],
            compile,
        ]
    });
    let compile_ranges = std::env::var("IRONOAK_CPP_PROBE_COMPILE_LINES").unwrap_or_default();
    let compile_controls = compile_ranges
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| {
            let (first, last) = name.split_once(':').unwrap();
            let first: usize = first.parse().unwrap();
            let last: usize = last.parse().unwrap();
            &compile[compile_lines[first - 1]..compile_lines[last]]
        });
    let prefix_controls = compile_prefix
        .is_some()
        .then_some([
            "PREFIX class Entry {};",
            "PREFIX_A PREFIX_B class Entry {};",
            "PREFIX_A\nPREFIX_B\nclass Entry {};",
        ])
        .into_iter()
        .flatten();
    let compile_synthetic = (!compile_ranges.is_empty())
        .then_some([
            "template<class T> bool run() { return is_named_arg<typename std::remove_cv<T>::type>::value; }",
            "template<class T> bool run() { if constexpr (is_named_arg<typename std::remove_cv<T>::type>::value) return true; return false; }",
            "template<class T> constexpr static auto run([[maybe_unused]] T& out, const T& arg) -> bool { return true; }",
            "template<class T> constexpr ATTR auto run(T value) -> T { return value; }",
            "template<class... T> bool run(const T&... args) { return (use(args) || ...); }",
            "template<class... T> bool run(const T&... args) { return (... || use(args)); }",
            "template<class... T> bool run(const T&... args) { return (false || ... || use(args)); }",
        ])
        .into_iter()
        .flatten();
    for input in [
        "void plain(int value) { use(value); }",
        "void attributed([[maybe_unused]] int value) { use(value); }",
        "template<class T> void ref(const T& value) { use(value); }",
        "template<class T> void attributed([[maybe_unused]] const T& value) { use(value); }",
        "template<class... T> void pack(const T&... rest) { use(rest...); }",
        "template<class... T> void attributed([[maybe_unused]] const T&... rest) { use(rest...); }",
        "void Remote::Nested::Run() { check(); }",
        "void run() { CHECK_(fd == -1) << \"failed\"; }",
        "void run() { addrinfo hints; addrinfo* p = nullptr; }",
        "void run() { for (addrinfo* p = head; p != nullptr; p = p->next) use(p); }",
        "void run() { for (size_t i = 0; i < count; ++i) use(i); }",
        "void run() { for (addrinfo* p = head; p; ++p) use(p); }",
        "struct Item { Item() : first_(0), PUSH_(4355) second_(this), POP_() third_(0) {} };",
        "struct Item { Item() : first_(0),\n#if OPTION\n second_(0),\n#endif\n third_(0) {} };",
        "struct Item { Item() : first_(0)\n#if OPTION\n#endif\n {} };",
        "Entry* get() { return current; }",
        "API_ Entry* get() { return current; }",
        "void run() { Entry* const p = current; }",
        "void run() { static Entry* const p = current; }",
        "Entry* get() { static Entry* const p = current; return p; }",
        "Owner<int>::Owner() { ping(); }",
        "template<class T> struct Box; template<> struct Box<int> { Box(); ~Box(); }; Box<int>::Box() { ping(); } Box<int>::~Box() { done(); }",
        "template<class T> ATTR_A ATTR_B static void run(T value) { use(value); }",
        "template<class T> ATTR_A ATTR_B ATTR_C ATTR_D static void run(T value) { use(value); }",
        "void run() { if (a) { first(); }\n#endif\n else { second(); } }",
        "void run() { if (a) { first(); }\n#endif\n#endif\n else { if (b) second(); else third(); } }",
        "void run() { AutoHandle handle(::OpenProcess(flag, false, pid)); use(handle); }",
        "struct AutoHandle; void run() { AutoHandle handle(::OpenProcess(flag, false, pid)); use(handle); }",
    ]
    .into_iter()
    .chain(printf_controls)
    .chain(printf_declarations)
    .chain(printf_synthetic)
    .chain(standard_controls)
    .chain(standard_whole)
    .chain(standard_synthetic)
    .chain(range_controls)
    .chain(range_whole)
    .chain(range_test_controls)
    .chain(range_test_synthetic)
    .chain(range_test_whole)
    .chain(scan_controls)
    .chain(scan_synthetic)
    .chain(scan_whole)
    .chain(compile_test_controls)
    .chain(compile_test_whole)
    .chain(printf_test_controls)
    .chain(printf_test_whole)
    .chain(core_test_controls)
    .chain(core_test_whole)
    .chain(core_test_synthetic)
    .chain(chrono_controls)
    .chain(chrono_whole)
    .chain(chrono_synthetic)
    .chain(format_inline_controls)
    .chain(format_inline_whole)
    .chain(format_inline_synthetic)
    .chain(core_controls)
    .chain(core_whole)
    .chain(core_synthetic)
    .chain(range_synthetic)
    .chain(compile_get)
    .chain(prefix_controls)
    .chain(compile_prefix.into_iter().flatten())
    .chain(compile_controls)
    .chain(compile_synthetic)
    {
        let bytes = u32::try_from(input.len()).unwrap();
        let limits = Limits {
            nodes: bytes.saturating_mul(8).max(65_536),
            stack: 32_768,
            tokens: bytes.saturating_mul(4).max(65_536),
        };
        let tree = Parser::with_limits(Language::cpp(), limits)
            .parse(input)
            .unwrap();
        eprintln!(
            "control {:?} bytes={} errors={} nodes={} first={:?}",
            input.lines().next().unwrap_or(""),
            input.len(),
            tree.statistics().errors,
            tree.nodes().len(),
            tree.errors()
                .take(6)
                .map(|node| (
                    node.start_position(),
                    node.byte_range(),
                    String::from_utf8_lossy(node.text())
                ))
                .collect::<Vec<_>>()
        );
        failed |= tree.statistics().errors != 0;
        assert_eq!(tree.source(), input);
        assert_tree(&tree);
    }
    for name in ranges.split(',') {
        let byte_range = name.strip_prefix('b');
        let (first, last) = byte_range.unwrap_or(name).split_once(':').unwrap();
        let first: usize = first.parse().unwrap();
        let last: usize = last.parse().unwrap();
        let (start, end) = if byte_range.is_some() {
            (first, last)
        } else {
            (lines[first - 1], lines[last])
        };
        let input = &source[start..end];
        let bytes = u32::try_from(input.len()).unwrap();
        let limits = Limits {
            nodes: bytes.saturating_mul(8).max(65_536),
            stack: 32_768,
            tokens: bytes.saturating_mul(4).max(65_536),
        };
        let language = Language::cpp();
        let mut parser = Parser::with_limits(language, limits);
        eprintln!("gmock {name} start bytes={bytes}");
        let tree = parser.parse(input).unwrap();
        eprintln!(
            "gmock {name} original={start}..{end} bytes={bytes} errors={} nodes={} first={:?}",
            tree.statistics().errors,
            tree.nodes().len(),
            tree.errors()
                .take(6)
                .map(|node| (
                    start + node.byte_range().start,
                    String::from_utf8_lossy(node.text())
                ))
                .collect::<Vec<_>>()
        );
        failed |= tree.statistics().errors != 0;
        assert_eq!(tree.source(), input);
        assert_tree(&tree);
        if std::env::var_os("IRONOAK_CPP_PROBE_COMPARE_IMAGE").is_some() {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../artifacts/cpp-all-wave36-format-inl-balanced-linkage-stage.asastg");
            let image_bytes = std::fs::read(path).unwrap();
            let image = PrecompiledGrammar::from_bytes(&image_bytes).unwrap();
            let reference_language = image.language();
            let expected = Parser::with_limits(reference_language, limits)
                .parse(input)
                .unwrap();
            assert_eq!(expected.statistics().errors, 0);
            eprintln!(
                "prior range {name} expected={} current={}",
                expected.nodes().len(),
                tree.nodes().len()
            );
            let mut before = expected.walk();
            let mut after = tree.walk();
            loop {
                let old = before.node();
                let new = after.node();
                if old.kind() != new.kind() || old.byte_range() != new.byte_range() {
                    eprintln!(
                        "prior range first difference old={:?} new={:?}",
                        (old.kind(), old.byte_range(), start + old.byte_range().start),
                        (new.kind(), new.byte_range(), start + new.byte_range().start)
                    );
                    eprintln!(
                        "old text={:?} parents={:?}",
                        String::from_utf8_lossy(&old.text()[..old.text().len().min(160)]),
                        std::iter::successors(Some(old), |node| node.parent())
                            .take(6)
                            .map(|node| (node.kind(), node.byte_range()))
                            .collect::<Vec<_>>()
                    );
                    eprintln!(
                        "new text={:?} parents={:?}",
                        String::from_utf8_lossy(&new.text()[..new.text().len().min(160)]),
                        std::iter::successors(Some(new), |node| node.parent())
                            .take(6)
                            .map(|node| (node.kind(), node.byte_range()))
                            .collect::<Vec<_>>()
                    );
                    break;
                }
                if !before.step_preorder() || !after.step_preorder() {
                    break;
                }
            }
            assert_eq!(expected.nodes().len(), tree.nodes().len());
            for (before, after) in expected.nodes().iter().zip(tree.nodes()) {
                assert_eq!(
                    reference_language.symbol_name(before.symbol),
                    language.symbol_name(after.symbol)
                );
                let mut after = *after;
                after.symbol = before.symbol;
                assert_eq!(*before, after);
            }
            assert_tree(&expected);
            eprintln!("prior range {name} exact=true");
        }
    }
    assert!(!failed);
}

#[test]
fn gmock_virtual_method_definitions_keep_bodies() {
    let source = "struct Writer { virtual ~Writer() {} virtual void Send() = 0; virtual void Close() { ping(); } void SendLn() { Send(); } };";
    assert_complete_edit(
        source,
        &[
            ("destructor_definition", "virtual ~Writer() {}"),
            ("function_definition", "virtual void Close() { ping(); }"),
            ("call_expression", "ping()"),
            ("function_definition", "void SendLn() { Send(); }"),
            ("call_expression", "Send()"),
        ],
        "ping()",
        "pong()",
    );
    assert_rejected(&[
        "struct Writer { virtual void Close() { ping(); }",
        "struct Writer { virtual void Close() { ping(); } }",
        "struct Writer { virtual Close() {} };",
    ]);
}

#[test]
fn gmock_qualified_friends_keep_type_paths() {
    let source = "namespace testing { class UnitTest; } namespace ns { struct Other; } struct Item { friend class ::testing::UnitTest; friend struct ns::Other; };";
    assert_complete_edit(
        source,
        &[
            (
                "friend_type_declaration",
                "friend class ::testing::UnitTest;",
            ),
            ("friend_type_declaration", "friend struct ns::Other;"),
        ],
        "ns::Other",
        "::ns::Other",
    );
    assert_rejected(&[
        "struct Item { friend class ::testing::; };",
        "struct Item { friend struct ns::Other };",
    ]);
}

#[test]
fn gmock_post_prototype_macros_keep_qualifiers_and_bodies() {
    let source = "struct Base { virtual int value() const; }; struct Item : Base { std::string trace(int skip) NOINLINE_; int work() const LOCKED(gate) { return 1; } int value() const override { return 2; } };";
    assert_complete_edit(
        source,
        &[
            ("unresolved_function_attribute", "NOINLINE_"),
            ("unresolved_function_attribute", "LOCKED(gate)"),
            ("function_declarator", "trace(int skip) NOINLINE_"),
            ("function_declarator", "work() const LOCKED(gate)"),
            ("virtual_specifier_sequence", "override"),
            (
                "function_definition",
                "int work() const LOCKED(gate) { return 1; }",
            ),
            ("return_statement", "return 1;"),
        ],
        "LOCKED(gate)",
        "LOCKED(other_gate)",
    );
    assert_rejected(&[
        "struct Item { int f() ATTR(; };",
        "void f() ATTR { return 1;",
        "struct Item { int f() override override; };",
        "struct Item { int f() override const; };",
    ]);
}

#[test]
fn xchar_test_unresolved_pointer_arguments_keep_values() {
    let source = "void f() { check(trait<Unbound*>::value, trait<const Unbound*>::value, trait<Value>::value, trait<Value * 2>::value); }";
    assert_complete_edit(
        source,
        &[
            ("template_type_argument", "Unbound*"),
            ("template_type_argument", "const Unbound*"),
            ("value_template_argument", "Value"),
            ("value_template_argument", "Value * 2"),
        ],
        "trait<Unbound*>",
        "trait<Unbound**>",
    );
    assert_rejected(&[
        "void f() { check(trait<Unbound* + >::value); }",
        "void f() { check(trait<Unbound*); }",
    ]);
}

#[test]
fn xchar_test_const_array_arguments_keep_value_subscripts() {
    let source = "void f() { check(trait<const Unbound[2]>::value, trait<values[2]>::value, trait<ns::values[2]>::value); }";
    assert_complete_edit(
        source,
        &[
            ("template_type_argument", "const Unbound[2]"),
            ("value_template_argument", "values[2]"),
            ("value_template_argument", "ns::values[2]"),
            ("subscript_expression", "values[2]"),
            ("subscript_expression", "ns::values[2]"),
        ],
        "const Unbound[2]",
        "const Unbound[3]",
    );
    assert_rejected(&[
        "void f() { check(trait<const Unbound[2>::value); }",
        "void f() { check(trait<const Unbound[+ ]>::value); }",
    ]);
}

#[test]
fn xchar_test_top_level_macros_keep_body_statements() {
    let source = "module; template <typename T> struct suite {}; using types = pack<int>; REGISTER(suite, types); void f() { ; }";
    assert_complete_edit(
        source,
        &[
            ("module_declaration", "module;"),
            (
                "unresolved_top_level_macro_declaration",
                "REGISTER(suite, types);",
            ),
            ("function_definition", "void f() { ; }"),
            ("expression_statement", ";"),
        ],
        "pack<int>",
        "pack<long>",
    );
    assert_rejected(&["REGISTER(suite, types); }", "void f() { ;", "import;"]);
}

#[test]
fn xchar_test_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/xchar-test.cc"),
        &[
            ("using_declaration", "using fmt::detail::max_value;"),
            ("class_name", "has_to_string_view_test"),
            ("call_expression", "fmt::format(L\"{}\", 42)"),
            ("call_expression", "max_value<uint32_t>()"),
            ("call_expression", "std::complex<double>(1, 2)"),
            ("return_statement", "return L\"foo\";"),
        ],
        "buffer[3] = L'x';",
        "buffer[3] = L'y';",
    );
}

#[test]
fn std_pragma_macro_arguments_keep_words_and_bodies() {
    let source = "FMT_PRAGMA_CLANG(diagnostic ignored \"-Wbit-int-extension\")\nCONFIG(option enable \"yes\")\nvoid f() { check(1); }";
    assert_complete_edit(
        source,
        &[
            (
                "unresolved_macro_call",
                "FMT_PRAGMA_CLANG(diagnostic ignored \"-Wbit-int-extension\")",
            ),
            ("unresolved_macro_call", "CONFIG(option enable \"yes\")"),
            ("function_definition", "void f() { check(1); }"),
            ("call_expression", "check(1)"),
        ],
        "-Wbit-int-extension",
        "-Wother-extension",
    );
    assert_rejected(&[
        "PRAGMA(diagnostic ignored \"-Wexample\"",
        "PRAGMA(diagnostic ignored \"-Wexample\") }",
    ]);
}

#[test]
fn std_template_bases_keep_unresolved_identifiers() {
    let source = "struct Item {}; template <> struct formatter<Item> : formatter<string_view> {}; template <typename T> struct other : base<T, string_view> {};";
    assert_complete_edit(
        source,
        &[
            ("class_name", "formatter"),
            ("template_base_class", "formatter<string_view>"),
            ("template_base_class", "base<T, string_view>"),
        ],
        "formatter<string_view>",
        "formatter<other_view>",
    );
    assert_rejected(&[
        "struct Item : base<string_view,> {};",
        "struct Item : base<string_view {};",
    ]);
}

#[test]
fn std_attributed_move_constructor_keeps_body() {
    let source = "struct throws_on_move { throws_on_move() = default; [[noreturn]] throws_on_move(throws_on_move&&) { throw std::runtime_error(\"Thrown by throws_on_move\"); } throws_on_move(const throws_on_move&) = default; };";
    assert_complete_edit(
        source,
        &[
            ("attribute_specifier", "[[noreturn]]"),
            (
                "constructor_definition",
                "[[noreturn]] throws_on_move(throws_on_move&&) { throw std::runtime_error(\"Thrown by throws_on_move\"); }",
            ),
            (
                "throw_statement",
                "throw std::runtime_error(\"Thrown by throws_on_move\");",
            ),
        ],
        "Thrown by throws_on_move",
        "Moved from throws_on_move",
    );
    assert_rejected(&[
        "struct Item { [[noreturn] Item(Item&&) {} };",
        "struct Item { [[noreturn]] Item(Item&&) { throw; };",
    ]);
}

#[test]
fn std_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/std-test.cc"),
        &[
            (
                "constructor_definition",
                "[[noreturn]] throws_on_move(throws_on_move&&) {\n    throw std::runtime_error(\"Thrown by throws_on_move\");\n  }",
            ),
            ("template_base_class", "formatter<string_view>"),
            (
                "unresolved_macro_call",
                "FMT_PRAGMA_CLANG(diagnostic ignored \"-Wbit-int-extension\")",
            ),
            (
                "call_expression",
                "v6.emplace<throws_on_move>(std::move(thrower))",
            ),
            ("return_statement", "return 20;"),
        ],
        "return 20;",
        "return 21;",
    );
}

#[test]
fn chrono_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/chrono-test.cc"),
        &[
            ("call_expression", "make_tm()"),
            ("return_statement", "return time;"),
            ("call_expression", "fmt::format(\"{:%Y}\", tm)"),
            ("call_expression", "fmt::year(2024)"),
        ],
        "tm.tm_year = 116;",
        "tm.tm_year = 117;",
    );
}

#[test]
fn fmt_impl_multilevel_using_declarations_keep_values() {
    let source = "using fmt::detail::bigint; using fmt::detail::max_value; using fmt::detail::dragonbox::floor_log10_pow2; void f() { max_value<int>(); }";
    assert_complete_edit(
        source,
        &[
            ("using_declaration", "using fmt::detail::bigint;"),
            (
                "using_declaration",
                "using fmt::detail::dragonbox::floor_log10_pow2;",
            ),
            ("call_expression", "max_value<int>()"),
        ],
        "max_value<int>()",
        "max_value<long>()",
    );
    assert_rejected(&[
        "using fmt::detail::;",
        "using fmt::detail::bigint",
        "using fmt::detail:::bigint;",
    ]);
}

#[test]
fn fmt_impl_existing_unresolved_locals_keep_declarations() {
    let source = "void f() { bigint n1(42); bigint n4; uint32_t n = 1u; int codes[] = {42, -1}; for (size_t i = 0, count = sizeof(codes) / sizeof(*codes); i < count; ++i) { n1 <<= 32; } }";
    assert_complete_edit(
        source,
        &[
            ("declaration", "bigint n1(42);"),
            ("declaration", "bigint n4;"),
            ("unresolved_init_declarator", "n = 1u"),
            ("sizeof_expression", "sizeof(*codes)"),
        ],
        "n1(42)",
        "n1(43)",
    );
}

#[test]
fn fmt_impl_existing_specializations_keep_bodies() {
    let source = "struct Number { constexpr explicit Number(double value = 0) : value_(value) {} double value_; operator double() const { return value_; } auto operator-() const -> Number { return Number(-value_); } }; namespace std { template <> struct numeric_limits<Number> { static constexpr int digits = 106; }; }";
    assert_complete_edit(
        source,
        &[
            (
                "constructor_definition",
                "constexpr explicit Number(double value = 0) : value_(value) {}",
            ),
            ("class_name", "numeric_limits"),
            ("template_type_argument", "Number"),
            ("return_statement", "return Number(-value_);"),
        ],
        "digits = 106",
        "digits = 107",
    );
}

#[test]
fn fmt_impl_unknown_template_arguments_keep_static_assert_values() {
    let source = "static_assert(!std::is_copy_constructible<bigint>::value, \"\"); static_assert(!std::is_copy_assignable<bigint>::value, \"\");";
    assert_complete_edit(
        source,
        &[
            (
                "field_expression",
                "std::is_copy_constructible<bigint>::value",
            ),
            ("field_expression", "std::is_copy_assignable<bigint>::value"),
        ],
        "is_copy_assignable",
        "is_copy_constructible",
    );
}

#[test]
fn fmt_impl_alias_qualified_members_keep_values() {
    let source = "void f() { using fmt::detail::dragonbox::floor_log10_pow2; using float_info = fmt::detail::dragonbox::float_info<float>; check(float_info::max_k, float_info::kappa - floor_log10_pow2(std::numeric_limits<float>::min_exponent - fmt::detail::num_significand_bits<float>() - 1)); using double_info = fmt::detail::dragonbox::float_info<double>; check(double_info::max_k, double_info::kappa - floor_log10_pow2(std::numeric_limits<double>::min_exponent - 2 * fmt::detail::num_significand_bits<double>() - 1)); }";
    assert_complete_edit(
        source,
        &[
            ("field_expression", "float_info::max_k"),
            ("field_expression", "double_info::kappa"),
            (
                "template_type",
                "fmt::detail::dragonbox::float_info<double>",
            ),
        ],
        "float_info<double>",
        "float_info<long double>",
    );
}

#[test]
fn fmt_impl_qualified_primitive_template_members_keep_values() {
    let source = "void f() { check(std::numeric_limits<float>::min_exponent, 0); }";
    assert_complete_edit(
        source,
        &[(
            "field_expression",
            "std::numeric_limits<float>::min_exponent",
        )],
        "<float>",
        "<double>",
    );
}

#[test]
fn fmt_impl_bound_names_keep_qualified_type_tails() {
    let source = "struct Item {}; using Other = ns::Item; void f() { using info = int; using other = ns::info<double>; }";
    assert_complete_edit(
        source,
        &[
            ("qualified_type", "ns::Item"),
            ("type_identifier", "Item"),
            ("qualified_type", "ns::info"),
            ("type_identifier", "info"),
        ],
        "<double>",
        "<long double>",
    );
    assert_rejected(&[
        "struct Item {}; using Other = ns::;",
        "struct Item {}; void f() { return Item; }",
    ]);
}

#[test]
fn fmt_impl_primitive_functional_casts_keep_values() {
    let source = "void f() { char bytes[] = {char(0xc0), char(0xA4)}; auto value = double(42); check(int(), int(1), bool(0), float(2)); }";
    assert_complete_edit(
        source,
        &[
            ("value_initialization_expression", "char(0xc0)"),
            ("value_initialization_expression", "double(42)"),
            ("value_initialization_expression", "int()"),
            ("value_initialization_expression", "int(1)"),
            ("value_initialization_expression", "bool(0)"),
        ],
        "char(0xc0)",
        "char(0xe0)",
    );
    assert_rejected(&[
        "void f() { auto value = char(; }",
        "void f() { auto value = int(1; }",
    ]);
}

#[test]
fn fmt_impl_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/format-impl-test.cc"),
        &[
            ("using_declaration", "using fmt::detail::bigint;"),
            ("class_name", "numeric_limits"),
            ("template_type_argument", "double_double"),
            (
                "constructor_definition",
                "constexpr explicit slow_float(float val = 0) : value(val) {}",
            ),
            (
                "call_expression",
                "fmt::detail::format_error_code(buffer, 42, \"test\")",
            ),
            ("return_statement", "return s + 4;"),
            ("value_initialization_expression", "char(0xc0)"),
        ],
        "0xbeef, 42",
        "0xbeef, 43",
    );
}

#[test]
fn xchar_sizeof_parameter_packs_keep_complete_trees() {
    let source = "template <typename... T> constexpr int n = sizeof...(T); template <typename... T> int size(T&&... args) { return sizeof...(args); } template <typename... T> using Checker = detail::checker<static_cast<int>(sizeof...(T))>;";
    assert_complete_edit(
        source,
        &[
            ("sizeof_expression", "sizeof...(T)"),
            ("sizeof_expression", "sizeof...(args)"),
            ("return_statement", "return sizeof...(args);"),
        ],
        "sizeof...(T)",
        "(sizeof...(T))",
    );
    assert_rejected(&[
        "template <typename... T> int n = sizeof...();",
        "template <typename... T> int n = sizeof...(T, T);",
        "template <typename... T> int n = sizeof...T;",
    ]);
}

#[test]
fn xchar_inline_namespaces_keep_scopes_and_bodies() {
    let source = "struct Outer {}; namespace fmt { inline namespace literals { struct Tag {}; Tag item; } } Outer outer;";
    assert_complete_edit(
        source,
        &[
            (
                "namespace_definition",
                "inline namespace literals { struct Tag {}; Tag item; }",
            ),
            ("class_name", "Tag"),
            ("type_specifier", "Tag"),
            ("type_specifier", "Outer"),
        ],
        "Tag item;",
        "Tag other;",
    );
    assert_rejected(&["inline namespace literals { int value;"]);
}

#[test]
fn xchar_literal_operators_keep_names_and_bodies() {
    let source = "auto operator\"\"_a(const wchar_t* s, unsigned long) -> int { return 1; } auto operator \"\" _b(const char*) -> int;";
    assert_complete_edit(
        source,
        &[
            ("literal_operator_id", "operator\"\"_a"),
            ("literal_operator_id", "operator \"\" _b"),
            ("user_defined_string_literal", "\"\"_a"),
            ("string_literal", "\"\""),
            ("trailing_return_type", "-> int"),
            ("return_statement", "return 1;"),
        ],
        "return 1;",
        "return 2;",
    );
    assert_rejected(&[
        "auto operator\"\"_a -> int { return 1; }",
        "auto operator \"\" (const char*) -> int;",
        "auto operator\"\"_a(const char* -> int;",
    ]);
}

#[test]
fn xchar_decltype_qualified_types_keep_expressions() {
    let source =
        "template <typename S> using C = typename decltype(call(std::declval<S>()))::value_type;";
    assert_complete_edit(
        source,
        &[
            (
                "dependent_type",
                "typename decltype(call(std::declval<S>()))::value_type",
            ),
            ("decltype_specifier", "decltype(call(std::declval<S>()))"),
            ("call_expression", "std::declval<S>()"),
        ],
        "call(std::declval<S>())",
        "other(std::declval<S>())",
    );
    assert_rejected(&[
        "template <typename S> using C = typename decltype()::value_type;",
        "template <typename S> using C = typename decltype(call())::;",
    ]);
}

#[test]
fn xchar_template_qualified_members_keep_roles() {
    let source = "template <typename T> using is_exotic_char = bool_constant<!std::is_same<T, char>::value>; template <typename S> struct Traits {}; template <typename S> using Result = typename Traits<S>::type; template <typename S> using Other = typename other::traits<S>::type;";
    assert_complete_edit(
        source,
        &[
            ("field_expression", "std::is_same<T, char>::value"),
            ("dependent_type", "typename Traits<S>::type"),
            ("dependent_type", "typename other::traits<S>::type"),
            ("type_identifier", "S"),
        ],
        "char>",
        "wchar_t>",
    );
    assert_rejected(&[
        "template <typename S> using C = typename Traits<S>::;",
        "template <typename S> using C = typename Traits<S::type;",
    ]);
}

#[test]
fn xchar_qualified_template_pack_calls_keep_values() {
    let source = "template <typename... T> int count() { return detail::count<T...>(); } template <typename... T> struct Pack { static constexpr int value = detail::count<T...>(); };";
    assert_complete_edit(
        source,
        &[
            ("call_expression", "detail::count<T...>()"),
            ("return_statement", "return detail::count<T...>();"),
            ("init_declarator", "value = detail::count<T...>()"),
        ],
        "return detail::count<T...>();",
        "return detail::count<T...>() + 1;",
    );
}

#[test]
fn xchar_constructor_modifiers_keep_parameters_and_bodies() {
    let source = "struct Basic { template <typename S> FMT_CONSTEVAL FMT_ALWAYS_INLINE Basic(const S&) {} };";
    assert_complete_edit(
        source,
        &[
            ("unresolved_declaration_modifier", "FMT_CONSTEVAL"),
            ("unresolved_declaration_modifier", "FMT_ALWAYS_INLINE"),
            ("constructor_definition", "Basic(const S&) {}"),
        ],
        "const S&",
        "const S& value",
    );
    assert_rejected(&[
        "struct Basic { template <typename S> FMT_CONSTEVAL FMT_ALWAYS_INLINE Basic(const S& {} };",
    ]);
}

#[test]
fn xchar_local_declaration_modifiers_keep_initializers() {
    let source = "template <typename Char, typename S> void f() { FMT_CONSTEXPR auto sv = basic_string_view<Char>(S()); FMT_CONSTEXPR int ignore = (parse_format_string(sv, checker(sv, arg_pack())), 0); detail::buffer storage; detail::ignore_unused(ignore, sv); int data[2]; data[0] = ignore; }";
    assert_complete_edit(
        source,
        &[
            ("unresolved_declaration_modifier", "FMT_CONSTEXPR"),
            (
                "unresolved_macro_declaration",
                "FMT_CONSTEXPR auto sv = basic_string_view<Char>(S());",
            ),
            ("init_declarator", "sv = basic_string_view<Char>(S())"),
            (
                "init_declarator",
                "ignore = (parse_format_string(sv, checker(sv, arg_pack())), 0)",
            ),
            ("type_specifier", "detail::buffer"),
            ("call_expression", "detail::ignore_unused(ignore, sv)"),
            ("subscript_expression", "data[0]"),
        ],
        ")), 0)",
        ")), 1)",
    );
    assert_rejected(&["void f() { MACRO int value = ; }"]);
}

#[test]
fn xchar_original_keeps_complete_tree() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/xchar.h"),
        &[
            ("class_name", "basic_fstring"),
            ("sizeof_expression", "sizeof...(T)"),
            ("literal_operator_id", "operator\"\"_a"),
            ("dependent_type", "typename format_string_char<S>::type"),
            ("call_expression", "detail::vformat_to(buf, fmt, args)"),
            ("call_expression", "loc.get<std::locale>()"),
            (
                "constructor_definition",
                "basic_fstring(runtime_format_string<Char> fmt) : str_(fmt.str) {}",
            ),
            (
                "decltype_specifier",
                "decltype(detail::to_string_view(\n              std::declval<S>()))",
            ),
            ("return_statement", "return {s};"),
        ],
        "operator\"\"_a",
        "operator\"\"_b",
    );
}

#[test]
fn original_enum_reflection_sources_keep_complete_trees() {
    let originals = [
        (
            include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/enum.h"),
            &[
                ("class_name", "as_identifiers_t"),
                ("reflection_expression", "^^U"),
                ("reflection_expression", "^^A"),
                ("reflection_expression", "^^E"),
                (
                    "return_statement",
                    "return !std::meta::annotations_of_with_type(^^U, ^^A).empty();",
                ),
            ] as &[(&str, &str)],
            "^^A",
            "^^U",
        ),
        (
            include_str!("../../../dataset/cpp/upstream/fmt/test/enum-test.cc"),
            &[
                ("enum_name", "color"),
                ("annotation", "=fmt::as_identifiers"),
                ("attribute_specifier", "[[=fmt::as_underlying]]"),
                ("enum_base_clause", ": unsigned char"),
                ("field_expression", "color::red"),
            ],
            "\"green\"",
            "\"emerald\"",
        ),
        (
            include_str!("../../../dataset/cpp/upstream/fmt/test/module-test.cc"),
            &[
                ("enum_name", "color"),
                ("annotation", "=fmt::as_identifiers"),
                ("throw_expression", "throw fmt::format_error(\"oops\")"),
            ],
            "\"green\"",
            "\"emerald\"",
        ),
    ];
    for (source, named, old, new) in originals {
        assert_complete_edit(source, named, old, new);
    }
}

#[test]
fn enum_reflection_annotations_keep_names_and_types() {
    let source = "enum class [[nodiscard]] [[=fmt::tag]] Color : unsigned char { red = 1 }; enum [[=7]] Plain { first }; Color color = Color::red; Plain value;";
    assert_complete_edit(
        source,
        &[
            ("enum_name", "Color"),
            ("enum_name", "Plain"),
            ("type_specifier", "Color"),
            ("type_specifier", "Plain"),
            ("annotation", "=fmt::tag"),
            ("attribute_specifier", "[[=7]]"),
            ("enum_base_clause", ": unsigned char"),
            ("field_expression", "Color::red"),
        ],
        "red = 1",
        "red = 2",
    );
    assert_rejected(&[
        "enum class [[=]] Color { red };",
        "enum class [[=fmt::tag] Color { red };",
        "enum class [[=fmt::tag]] { red };",
    ]);
}

#[test]
fn enum_reflection_consteval_functions_keep_bound_names() {
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/50f1e5778e7366aeb4583e9b44e79c4840fe5cb055b2db61fb237f629eae8f1c.cpp"
        ),
        &[
            ("declaration", "constexpr double pi = 3.14159;"),
            ("declaration", "consteval int answer();"),
            ("declaration", "constinit int life = answer();"),
            ("init_declarator", "life = answer()"),
        ],
        "3.14159",
        "3.1416",
    );
    let source = "#define CONST_FN consteval\n#define CONST_INIT constinit\n#define REFLECT(T) ^^T\ntemplate <typename T, typename U> consteval auto annotated() -> bool { return has(^^T, ^^U); } consteval int value() { return 1; } constexpr int ordinary() { return 2 ^ 3; } int marker; auto reflected = ^^marker; static_assert(true, \"left\" \"right\");";
    assert_complete_edit(
        source,
        &[
            ("reflection_expression", "^^T"),
            ("reflection_expression", "^^U"),
            ("reflection_expression", "^^marker"),
            ("preprocessor_identifier", "consteval"),
            ("preprocessor_identifier", "constinit"),
            ("function_definition", "consteval int value() { return 1; }"),
            ("bitwise_xor_expression", "2 ^ 3"),
            ("concatenated_string", "\"left\" \"right\""),
        ],
        "has(^^T, ^^U)",
        "has(^^U, ^^T)",
    );
    assert_rejected(&[
        "template <typename T> auto f() { return ^^; }",
        "template <typename T> auto f() { return ^ ^ T; }",
        "template <typename T> auto f() { return ^^42; }",
        "template <typename T> auto f() { return T; }",
    ]);
}

#[test]
fn module_user_defined_strings_keep_tokens_and_edits() {
    let source = "#define SUFFIXED \"macro\"_a\nvoid f() { int answer = 42; auto p = std::bit_cast<int*>(answer); call(\"plain\", L\"plain\", \"answer\"_a = 42, L\"answer\"_a = 4.2, u8\"utf8\"_s, U\"wide\"_s, u\"small\"_s, \"\"_tag, \"text\"s); }";
    assert_complete_edit(
        source,
        &[
            ("string_literal", "\"plain\""),
            ("encoded_string_literal", "L\"plain\""),
            ("template_type_argument", "int*"),
            ("user_defined_string_literal", "\"answer\"_a"),
            ("user_defined_string_literal", "L\"answer\"_a"),
            ("user_defined_string_literal", "u8\"utf8\"_s"),
            ("user_defined_string_literal", "U\"wide\"_s"),
            ("user_defined_string_literal", "u\"small\"_s"),
            ("user_defined_string_literal", "\"\"_tag"),
            ("user_defined_string_literal", "\"text\"s"),
            ("preprocessor_identifier", "_a"),
            ("assignment_expression", "\"answer\"_a = 42"),
        ],
        "\"answer\"_a = 42",
        "\"answer\"_a = 43",
    );
    assert_rejected(&[
        "void f() { call(\"answer\" _a); }",
        "void f() { call(L\"answer\" _a); }",
        "void f() { call(\"answer\"_a _b); }",
        "void f() { call(\"answer\"9_suffix); }",
    ]);
}

#[test]
fn original_gtest_extra_tests_keep_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest-extra-test.cc");
    assert_complete_edit(
        source,
        &[
            ("base_class", "public ::testing::Test"),
            ("throw_statement", "throw std::runtime_error(\"test\");"),
            ("throw_expression", "throw 1"),
            ("field_expression", "::testing::internal::AlwaysFalse"),
        ],
        "throw std::runtime_error(\"test\");",
        "throw std::runtime_error(\"other\");",
    );
}

#[test]
fn gtest_extra_global_types_preserve_existing_value_paths() {
    assert_complete_edit(
        "int f() { return ::ns::value + ::ns::f(); }",
        &[
            ("field_expression", "::ns::value"),
            ("field_expression", "::ns::f"),
        ],
        "::ns::value",
        "::ns::other",
    );
    let source =
        "struct Derived : public ::ns::Base {}; const ::ns::Base* create(); Derived object;";
    assert_complete_edit(
        source,
        &[
            ("qualified_type", "::ns::Base"),
            ("base_class", "public ::ns::Base"),
            ("function_declarator", "create()"),
            ("declaration", "Derived object;"),
        ],
        "create()",
        "make()",
    );
    assert_rejected(&[
        "struct Derived : public ::ns:: {};",
        "int f() { return ::; }",
        "int f() { return ::ns::; }",
        "struct Tag {}; int f() { return Tag; }",
    ]);
}

#[test]
fn gtest_extra_throw_arguments_keep_expressions_and_statements() {
    let source = "void f() { throw Error(); throw ns::Error(\"test\"); throw; } TEST(suite, errors) { EXPECT_THROW(throw Error(), Error); EXPECT_THROW(throw ns::Error(\"test\"), ns::Error); EXPECT_THROW(throw 1, Error); }";
    assert_complete_edit(
        source,
        &[
            ("throw_statement", "throw Error();"),
            ("throw_statement", "throw ns::Error(\"test\");"),
            ("throw_statement", "throw;"),
            ("throw_expression", "throw Error()"),
            ("throw_expression", "throw ns::Error(\"test\")"),
            ("throw_expression", "throw 1"),
        ],
        "throw 1",
        "throw 2",
    );
    assert_rejected(&[
        "TEST(suite, errors) { EXPECT_THROW(throw (), Error); }",
        "TEST(suite, errors) { EXPECT_THROW(throw 1, ); }",
        "void f() { throw Error() }",
    ]);
}

#[test]
fn gtest_extra_streamed_macro_calls_keep_shift_values() {
    let source = "TEST(suite, streaming) { EXPECT_WRITE(stdout, std::printf(\"test\"), \"test\") << \"unexpected\"; EXPECT_NONFATAL_FAILURE(EXPECT_WRITE(stdout, std::printf(\"test\"), \"other\") << \"expected\", \"expected\"); }";
    assert_complete_edit(
        source,
        &[(
            "shift_expression",
            "EXPECT_WRITE(stdout, std::printf(\"test\"), \"test\") << \"unexpected\"",
        )],
        "\"unexpected\"",
        "\"other\"",
    );
    assert_rejected(&["TEST(suite, streaming) { EXPECT_WRITE(stdout, f(), \"test\") << ; }"]);
}

#[test]
fn gtest_extra_adjacent_strings_keep_literal_nodes() {
    let source = "void f() { CHECK(\"Expected\\n\" \"Actual\"); const char* text = \"left\" /* gap */ \"right\" \"end\"; const wchar_t* wide = L\"wide\" \"text\"; }";
    assert_complete_edit(
        source,
        &[
            ("concatenated_string", "\"Expected\\n\" \"Actual\""),
            ("string_literal", "\"Actual\""),
            (
                "concatenated_string",
                "\"left\" /* gap */ \"right\" \"end\"",
            ),
            ("concatenated_string", "L\"wide\" \"text\""),
            ("encoded_string_literal", "L\"wide\""),
        ],
        "\"Actual\"",
        "\"Observed\"",
    );
    assert_rejected(&[
        "void f() { CHECK('a' \"b\"); }",
        "void f() { CHECK(\"a\" value); }",
        "void f() { CHECK(\"a\" \"b); }",
    ]);
}

#[test]
fn original_os_header_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/os.h");
    assert_complete_edit(
        source,
        &[
            ("class_name", "buffered_file"),
            ("class_name", "file"),
            ("base_class", "private detail::buffer<char>"),
            ("member_initializer", "ostream_params(params...)"),
            ("return_statement", "return file_;"),
        ],
        "return file_;",
        "return (file_);",
    );
}

#[test]
fn os_header_inline_constructors_keep_bodies_and_initializers() {
    let source = "struct File { inline explicit File(int value) : value_(value) {} inline File() noexcept : File(0) {} int value_; }; struct Decl { inline Decl(); };";
    assert_complete_edit(
        source,
        &[
            ("member_initializer", "value_(value)"),
            ("member_initializer", "File(0)"),
            ("constructor_declaration", "inline Decl();"),
        ],
        "File(0)",
        "File(1)",
    );
    assert_rejected(&[
        "struct File { inline explicit File(int value) : value_(value); };",
        "struct File { inline File() noexcept : File(,) {} };",
    ]);
}

#[test]
fn os_header_destructor_modifiers_keep_complete_members() {
    let source =
        "struct File { API ~File() noexcept; }; struct Other { API ~Other() { int value = 0; } };";
    assert_complete_edit(
        source,
        &[
            ("unresolved_declaration_modifier", "API"),
            ("destructor_declaration", "~File() noexcept;"),
            ("destructor_definition", "~Other() { int value = 0; }"),
        ],
        "int value = 0;",
        "int value = 1;",
    );
    assert_rejected(&[
        "struct File { API ~File() noexcept };",
        "struct File { API ~File( noexcept; };",
    ]);
}

#[test]
fn os_header_template_base_visibility_keeps_complete_types() {
    let source = "template<class T> struct Base {}; struct Derived : private Base<int>, public ns::Other<int> {}; Derived object;";
    assert_complete_edit(
        source,
        &[
            ("base_class", "private Base<int>"),
            ("base_class", "public ns::Other<int>"),
            ("template_base_class", "ns::Other<int>"),
            ("declaration", "Derived object;"),
        ],
        "Other<int>",
        "Other<long>",
    );
    assert_rejected(&[
        "struct Derived : private ns::Other<> {}; Derived object",
        "struct Derived : private ns::Other<int,> {};",
        "struct Derived : private ns::Other<int> {",
    ]);
}

#[test]
fn os_header_existing_macro_prefixes_and_pack_parameters_keep_roles() {
    let source = "struct Params { template<class... T> Params(T... values, int flag) { int value = flag; } };";
    assert_complete_edit(
        source,
        &[
            ("variadic_declarator", "... values"),
            ("parameter_declaration", "int flag"),
        ],
        "int value = flag;",
        "int other = flag;",
    );
    let source = "API int category() noexcept; INLINE constexpr auto setting = 1; API int f() { return setting; }";
    assert_complete_edit(
        source,
        &[
            ("unresolved_macro_call", "API"),
            ("return_statement", "return setting;"),
        ],
        "setting = 1",
        "setting = 2",
    );
}

#[test]
fn os_header_pointer_return_declarations_keep_prototypes() {
    let source = "const ns::Category& category() noexcept; ns::Category* create();";
    assert_complete_edit(
        source,
        &[
            ("function_declarator", "category() noexcept"),
            ("function_declarator", "create()"),
        ],
        "create()",
        "make()",
    );
    assert_rejected(&["ns::Category* create()", "ns::Category& create(;"]);
}

#[test]
fn original_gtest_spi_header_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest/gtest/gtest-spi.h");
    assert_complete_edit(
        source,
        &[
            ("class_name", "ScopedFakeTestPartResultReporter"),
            ("class_name", "SingleFailureChecker"),
            (
                "destructor_declaration",
                "~ScopedFakeTestPartResultReporter() override;",
            ),
        ],
        "void Init();",
        "void Initialize();",
    );
}

#[test]
fn annotated_classes_keep_actual_names_and_scope() {
    let source =
        "class API Widget { Widget* self; }; Widget object; int API = 0; int f() { return API; }";
    assert_complete_edit(
        source,
        &[
            ("unresolved_declaration_modifier", "API"),
            ("class_name", "Widget"),
            ("declaration", "Widget* self;"),
            ("declaration", "Widget object;"),
            ("return_statement", "return API;"),
        ],
        "Widget* self;",
        "Widget* other;",
    );
    assert_complete_edit(
        "struct API Other final { Other* self; } object; Other second;",
        &[("class_name", "Other"), ("declaration", "Other second;")],
        "Other* self;",
        "Other* other;",
    );
    assert_complete_edit(
        "class Plain final { Plain* self; }; Plain object;",
        &[
            ("class_name", "Plain"),
            ("declaration", "Plain* self;"),
            ("declaration", "Plain object;"),
        ],
        "Plain* self;",
        "Plain* other;",
    );
    assert_rejected(&[
        "class API Widget { Widget* self; }; API* object;",
        "void f() { class API Local {}; Local object; } Local* outside;",
        "class API Widget { Widget* self; }; Widget object",
        "class API Widget { Widget* self;",
    ]);
}

#[test]
fn destructor_virtual_suffixes_keep_complete_structure() {
    let source = "struct Base { virtual ~Base(); }; struct Derived : Base { ~Derived() override; }; struct Final : Base { ~Final() noexcept final override { int value = 0; } }; struct Default : Base { ~Default() override = default; };";
    assert_complete_edit(
        source,
        &[
            ("destructor_declaration", "~Derived() override;"),
            (
                "destructor_definition",
                "~Final() noexcept final override { int value = 0; }",
            ),
            ("virtual_specifier_sequence", "final override"),
            ("function_special_body", "= default;"),
        ],
        "int value = 0;",
        "int value = 1;",
    );
    assert_rejected(&[
        "struct Derived { ~Derived() override override; };",
        "struct Derived { ~Derived() final final; };",
        "struct Derived { ~Derived() override noexcept; };",
        "struct Derived { ~Derived() override const; };",
        "struct Derived { ~Derived() override };",
    ]);
}

#[test]
fn original_ostream_tests_keep_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/ostream-test.cc");
    assert_complete_edit(
        source,
        &[
            ("unresolved_macro_call", "TEST(ostream_test, enum)"),
            ("unresolved_macro_call", "TEST(ostream_test, template)"),
            ("return_statement", "return os << 12345;"),
        ],
        "TEST(ostream_test, enum)",
        "TEST(ostream_test, enum_kind)",
    );
}

#[test]
fn ostream_pure_virtual_declarations_keep_structure() {
    let source = "struct Abstract { virtual void f() = 0; };";
    assert_complete_edit(
        source,
        &[("function_declarator", "f()"), ("number_literal", "0")],
        "f()",
        "other()",
    );
    assert_rejected(&["struct Abstract { virtual void f() = ; };"]);
}

#[test]
fn macro_keyword_arguments_keep_complete_structure() {
    let source = "TEST(suite, enum) { int value = 0; } TEST(suite, template) { int other = 1; } TEST(suite, struct) { int child = 2; }";
    assert_complete_edit(
        source,
        &[
            ("macro_keyword_argument", "enum"),
            ("macro_keyword_argument", "template"),
            ("macro_keyword_argument", "struct"),
            ("number_literal", "0"),
        ],
        "suite, enum",
        "suite, union",
    );
    assert_rejected(&[
        "TEST(suite, enum { int value = 0; }",
        "TEST(suite, enum) { int value = 0;",
    ]);
}

#[test]
fn macro_type_arguments_keep_source_bound_names() {
    let source = "struct Tag {}; TEST(suite, Tag) { Tag object; }";
    assert_complete_edit(
        source,
        &[
            ("macro_type_argument", "Tag"),
            ("declaration", "Tag object;"),
        ],
        "TEST(suite, Tag)",
        "TEST(suite, other)",
    );
    assert_rejected(&["struct Tag {}; int f() { return Tag; }"]);
}

#[test]
fn local_and_nested_classes_keep_names_and_scope_lifetimes() {
    let original = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/b52791d6e4c7f97a0ea2403739b0d53440d260882ae2849683169af05ccbd327.cpp"
    );
    assert_complete_edit(
        original,
        &[("class_name", "B"), ("declaration", "B e, f;")],
        "B e, f;",
        "B other, f;",
    );
    let source = "void f() { struct Local { int value; } object; Local other; object.value = 0; }";
    assert_complete_edit(
        source,
        &[
            ("class_name", "Local"),
            ("declaration", "Local other;"),
            ("assignment_expression", "object.value = 0"),
        ],
        "object.value = 0",
        "object.value = 1",
    );
    assert_rejected(&[
        "void f() { struct Local {}; Local object; } Local* outside;",
        "struct Outer { struct Inner {};",
        "void f() { struct Local { int value; };",
    ]);
}

#[test]
fn original_os_source_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/src/os.cc");
    assert_complete_edit(
        source,
        &[
            ("class_name", "utf8_system_category"),
            ("virtual_specifier_sequence", "override"),
            (
                "conversion_function_declarator",
                "operator bool() const noexcept",
            ),
            ("member_initializer", "buffer<char>(grow)"),
            ("return_statement", "return si.dwPageSize;"),
        ],
        "return si.dwPageSize;",
        "return (si.dwPageSize);",
    );
}

#[test]
fn final_classes_and_virtual_suffixes_keep_complete_originals() {
    for original in [
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/78f7983d54bcfc780bafe4545b1f1424676683e13ebd2d896b8e44ecfb1b32a0.cpp"
        ),
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/b9cba73423ab5da177f5397ba6fe1db427a5efa9808bb995d0aa3fe08ffaec06.cpp"
        ),
    ] {
        assert_complete_edit(original, &[], "{", "{ ");
    }
    assert_rejected(&[
        "class A final final {};",
        "struct A { int f() override override; };",
        "struct A { int f() final final; };",
        "struct A { auto f() override -> int; };",
        "struct A { int f() override const; };",
    ]);
}

#[test]
fn contextual_virtual_names_keep_value_and_type_roles() {
    for source in [
        "int final; int override; int f(int object) { return final + override + object; }",
        "struct Holder { int final; int override; }; int f(Holder& object) { return object.final + object.override; }",
        "struct final {}; final object;",
        "struct override {}; override object;",
        "using final = int; final object;",
        "typedef int override; override object;",
        "template<class override> struct final { override object; }; final<int> value;",
    ] {
        assert_complete_edit(source, &[], "object", "other");
    }
}

#[test]
fn explicit_conversions_and_template_base_initializers_keep_bodies() {
    let source = "template<class T> struct Base {}; struct Derived : Base<int> { Derived() : Base<int>(0) {} explicit operator bool() const noexcept { return true; } };";
    assert_complete_edit(
        source,
        &[
            ("member_initializer", "Base<int>(0)"),
            (
                "conversion_function_declarator",
                "operator bool() const noexcept",
            ),
            ("return_statement", "return true;"),
        ],
        "return true;",
        "return false;",
    );
    assert_rejected(&[
        "struct A { explicit operator bool( {} };",
        "struct A { A() : Base<int>(,) {} };",
    ]);
}

#[test]
fn inline_function_declarations_keep_complete_original() {
    let source = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/48bee9b7b208acff27b9faa7320cbff9837f6ba4c1a5b80092cba976d9e23acd.cpp"
    );
    assert_complete_edit(source, &[("function_declarator", "g()")], "g()", "other()");
}

#[test]
fn fmt_module_keeps_complete_original_source() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/src/fmt.cc");
    assert_complete_edit(
        source,
        &[
            ("module_declaration", "module;"),
            ("module_declaration", "export module fmt;"),
            ("import_declaration", "import std;"),
        ],
        "export module fmt;",
        "export module fmt2;",
    );
}

#[test]
fn scoped_enums_keep_names_underlying_types_and_values() {
    for original in [
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/3c6197bcc6889aeb175f0686776000ae10e90fb891ce106d02a153f9dafa53e3.cpp"
        ),
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/5c3c0bd00465d957374ed5c800a5d4a6097aacac032ecfc6e09b6d704c665c8e.cpp"
        ),
    ] {
        assert_complete_edit(original, &[], "enum", "enum ");
    }
    for source in [
        "enum class Shade : unsigned { red = 1, blue, }; Shade object; int f() { return static_cast<int>(Shade::red); }",
        "enum class Shade : uint32_t { red = 1, blue, }; Shade object;",
        "enum struct Shade { red = 1 }; Shade object;",
        "enum Shade : unsigned { red = 1 }; Shade object;",
        "enum class Shade : unsigned; Shade object;",
        "enum class Shade; Shade object;",
    ] {
        assert_complete_edit(
            source,
            &[("enum_name", "Shade"), ("declaration", "Shade object;")],
            "object",
            "other",
        );
    }
    assert_rejected(&[
        "enum class {};",
        "enum class Shade : {};",
        "enum class Shade : unsigned { red =, };",
        "enum class Shade : unsigned { red,",
        "enum struct Shade : unsigned* { red };",
        "enum class Shade : unsigned : int { red };",
        "enum class Shade { red }; int f() { return Shade; }",
    ]);
}

#[test]
fn original_color_header_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/color.h");
    assert_complete_edit(
        source,
        &[
            ("enum_name", "color"),
            ("enum_base_clause", ": uint32_t"),
            ("enumerator", "alice_blue = 0xF0F8FF"),
            ("assignment_expression", "style_ |= rhs.style_"),
            ("field_expression", "formatter<T, Char>::format"),
            (
                "return_statement",
                "return detail::styled_arg<remove_cvref_t<T>>{value, ts};",
            ),
        ],
        "alice_blue = 0xF0F8FF",
        "alice_blue = 0xF0F8FE",
    );
}

#[test]
fn color_delegating_constructors_keep_type_targets() {
    let source = "struct Color { constexpr Color(int value) : value_(value) {} constexpr Color() : Color(0) {} int value_; };";
    assert_complete_edit(
        source,
        &[("member_initializer", "Color(0)")],
        "Color(0)",
        "Color(1)",
    );
    assert_rejected(&["struct Color { Color() : Color(,) {} };"]);
}

#[test]
fn color_inline_operators_keep_complete_definitions() {
    let source = "struct Style {}; inline auto operator|(Style lhs, Style rhs) noexcept -> Style { return lhs; }";
    assert_complete_edit(
        source,
        &[("return_statement", "return lhs;")],
        "Style rhs",
        "Style other",
    );
    assert_rejected(&[
        "struct Style { int operator.(int); };",
        "struct Style { int operator.*(int); };",
    ]);
}

#[test]
fn color_partial_specializations_keep_names_and_member_bodies() {
    let source = "template<class T, class U> struct Pair {}; template<class T> struct Pair<T, int> { Pair() {} T value; };";
    assert_complete_edit(
        source,
        &[("declaration", "T value;")],
        "T value;",
        "T other;",
    );
}

#[test]
fn color_macro_template_parameters_keep_structured_conditions() {
    let source = "template<class OutputIt, ENABLE_IF(detail::is_iterator<OutputIt, char>::value)> auto f(OutputIt out) -> OutputIt { return out; }";
    assert_complete_edit(
        source,
        &[("return_statement", "return out;")],
        "return out;",
        "return (out);",
    );
}

#[test]
fn color_nested_qualified_constructions_keep_complete_return_values() {
    let source = "template<class T> auto styled(const T& value) -> detail::styled_arg<remove_cvref_t<T>> { return detail::styled_arg<remove_cvref_t<T>>{value}; }";
    assert_complete_edit(source, &[], "{value}", "{value, value}");
}

#[test]
fn color_bound_template_qualifiers_keep_static_member_calls() {
    let source = "template<class T> struct Formatter { static auto format(T value) -> T { return value; } auto f(T value) { return Formatter<T>::format(value); } };";
    assert_complete_edit(
        source,
        &[("field_expression", "Formatter<T>::format")],
        "format(value)",
        "format((value))",
    );
    assert_rejected(&["template<class T> struct Formatter { int f() { return Formatter<T>; } };"]);
}

#[test]
fn color_member_modifiers_keep_declarations_and_complete_bodies() {
    for source in [
        "struct Style { API Style(int value) : value_(value) {} int value_; };",
        "enum class Flag { a }; struct Style { API Style(Flag f = Flag()) : value_(static_cast<unsigned>(f)) {} unsigned value_; };",
        "struct Style { API auto value() const -> unsigned { return 0; } };",
        "struct Style { friend API auto operator|(Style lhs, Style rhs) -> Style { return lhs; } };",
        "struct Style { friend API auto fg(Style value) noexcept -> Style; };",
        "struct Style { API operator bool() const { return true; } };",
    ] {
        assert_complete_edit(
            source,
            &[("unresolved_declaration_modifier", "API")],
            "API",
            "API ",
        );
    }
    let source = "enum class Flag { a }; struct Style { API Style(Flag f = Flag()) : value_(static_cast<unsigned>(f)) {} API auto value() const -> unsigned { return value_; } friend API auto operator|(Style lhs, Style rhs) -> Style { return lhs; } API operator bool() const { return value_ != 0; } unsigned value_; };";
    assert_complete_edit(
        source,
        &[
            ("unresolved_declaration_modifier", "API"),
            ("return_statement", "return value_;"),
            ("return_statement", "return lhs;"),
            ("conversion_function_declarator", "operator bool() const"),
        ],
        "Style rhs",
        "Style other",
    );
    assert_rejected(&[
        "Style(Flag f) {}",
        "struct Style { API operator bool(int value) const {} };",
    ]);
}

#[test]
fn color_local_values_shadow_types_without_leaking() {
    for source in [
        "enum class color : unsigned { red }; struct rgb { rgb(int v) : r(v) {} int r; }; void f() { rgb color(1); color.r = 2; } color object;",
        "enum class color { red }; void f() { int color = 1; color += 1; } color object;",
        "enum class color : unsigned { red }; struct rgb { rgb(int v) : r(v) {} int r; }; template<class T> struct Escape { API Escape(T& value) { rgb color(value.get()); color.r = 2; } }; color object;",
        "enum class color { red }; template<class T> struct Escape { API Escape(color value) { if (has_emphasis(value, color::red)) {} } }; color object;",
        "enum class color { bold }; template<class Char> void f(Char& buf) { if (buf) { auto color = make_emphasis<Char>(buf.get_emphasis()); buf.append(color.begin(), color.end()); } } color object;",
    ] {
        assert_complete_edit(
            source,
            &[("declaration", "color object;")],
            "object",
            "other",
        );
    }
    assert_rejected(&[
        "enum class color { red }; void f() { color.r = 1; }",
        "enum class color { red }; void f() { return color; }",
    ]);
}

#[test]
fn color_compound_assignments_keep_operator_spans_and_values() {
    let source = "int f(int value, int mask) { value |= mask; value &= mask; value ^= mask; value %= 3; value <<= 1; value >>= 1; return value; }";
    assert_complete_edit(
        source,
        &[
            ("assignment_expression", "value |= mask"),
            ("assignment_expression", "value &= mask"),
            ("assignment_expression", "value ^= mask"),
            ("assignment_expression", "value %= 3"),
            ("assignment_expression", "value <<= 1"),
            ("assignment_expression", "value >>= 1"),
        ],
        "value %= 3",
        "value %= 4",
    );
    assert_rejected(&[
        "void f(int value) { value |=; }",
        "void f(int value) { value <<=; }",
    ]);
}

#[test]
fn color_unresolved_array_elements_keep_declarators_and_initializers() {
    let source = "void f() { uint8_t em_codes[8] = {}; em_codes[0] = 1; }";
    assert_complete_edit(
        source,
        &[("initializer_list", "{}")],
        "em_codes[0]",
        "em_codes[1]",
    );
}

#[test]
fn contextual_module_names_keep_value_and_type_roles() {
    for (source, named) in [
        (
            "int module; int import; int f(int object) { return module + import + object; }",
            &[("additive_expression", "module + import")][..],
        ),
        (
            "struct Holder { int module; int import; }; int f(Holder& object) { return object.module + object.import; }",
            &[
                ("field_expression", "object.module"),
                ("field_expression", "object.import"),
            ][..],
        ),
        (
            "struct module {}; module object;",
            &[
                ("type_identifier", "module"),
                ("declaration", "module object;"),
            ][..],
        ),
        (
            "struct import {}; import object;",
            &[
                ("type_identifier", "import"),
                ("declaration", "import object;"),
            ][..],
        ),
        (
            "namespace module { struct import {}; } module::import object;",
            &[("qualified_type", "module::import")][..],
        ),
        (
            "using module = int; module object;",
            &[
                ("type_identifier", "module"),
                ("declaration", "module object;"),
            ][..],
        ),
        (
            "typedef int import; import object;",
            &[
                ("type_identifier", "import"),
                ("declaration", "import object;"),
            ][..],
        ),
        (
            "template<class import> struct module { import value; }; module<int> object;",
            &[
                ("type_identifier", "import"),
                ("declaration", "import value;"),
                ("template_type", "module<int>"),
            ][..],
        ),
        (
            "int import(int module) { int object = module; return object; } int f() { return import(1); }",
            &[
                ("function_declarator", "import(int module)"),
                ("call_expression", "import(1)"),
            ][..],
        ),
    ] {
        assert_complete_edit(source, named, "object", "other");
    }
    assert_rejected(&[
        "struct module {}; int f() { return module; }",
        "struct import {}; int f() { return import; }",
    ]);
}

#[test]
fn module_declarations_imports_and_exports_keep_structure() {
    let source = "module; export module app.core:part; import std; import :local; export import other.part; module : private;";
    assert_complete_edit(
        source,
        &[
            ("module_declaration", "module;"),
            ("module_declaration", "export module app.core:part;"),
            ("import_declaration", "import std;"),
            ("import_declaration", "import :local;"),
            ("import_declaration", "export import other.part;"),
            ("module_declaration", "module : private;"),
        ],
        "app.core",
        "app.next",
    );
    let source = "export { struct Item {}; } Item object; export int f() { return 1; }";
    assert_complete_edit(
        source,
        &[
            ("export_declaration", "export { struct Item {}; }"),
            ("declaration", "Item object;"),
            ("return_statement", "return 1;"),
        ],
        "object",
        "other",
    );
    assert_rejected(&[
        "export module;",
        "module app.;",
        "module app:;",
        "module :;",
        "import;",
        "import :;",
        "export { struct Item {};",
        "int f() { export module app; }",
        "int f() { export import app; }",
    ]);
}

#[test]
fn adjacent_template_closers_keep_nested_types_and_shifts() {
    let original = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/74c44d44839aeb9157f75e78076546a098816b98090671b58d28df39d96d6d46.cpp"
    );
    assert_complete_edit(
        original,
        &[("template_type", "U::V<void>")],
        "class X",
        "class Z",
    );
    let source = "template<class T> struct Box {}; Box<Box<int>> object; int f(int x, int y) { return x >> y; } Box<Box<(x >> y)>> other;";
    assert_complete_edit(
        source,
        &[
            ("template_type", "Box<Box<int>>"),
            ("template_type", "Box<(x >> y)>"),
            ("shift_expression", "x >> y"),
        ],
        "object",
        "value",
    );
    assert_rejected(&[
        "template<class T> struct Box {}; Box<Box<int> object;",
        "template<class T> struct Box {}; Box<Box<int>>> object;",
        "int f(int x, int y) { return x > > y; }",
    ]);
}

#[test]
fn virtual_destructors_keep_complete_definitions_and_declarations() {
    for source in [
        "template<typename = void> struct Node { virtual ~Node() = default; }; Node<> value;",
        "struct Node { virtual ~Node(); };",
        "struct Node { virtual ~Node() noexcept {} };",
    ] {
        assert_complete_edit(source, &[], "~Node", "~Node ");
    }
    assert_rejected(&[
        "struct Node { virtual ~Node( = default; };",
        "struct Node { virtual ~Node() = ; };",
        "virtual ~Node() = default;",
    ]);
}

#[test]
fn empty_template_bases_keep_names_and_complete_bodies() {
    for source in [
        "template<class T = void> struct Base {}; struct Derived : Base<> { int value; };",
        "template<class T> struct Base {}; struct Derived : Base<int> { int value; };",
        "namespace detail { template<class T = void> struct Base {}; } struct Derived : detail::Base<> { int value; };",
    ] {
        assert_complete_edit(source, &[("declaration", "int value;")], "value", "field");
    }
    assert_rejected(&[
        "struct Derived : Base<,> { int value; };",
        "struct Derived : Base<>;",
        "struct Derived : Base<int { int value; };",
    ]);
}

#[test]
fn constructor_templates_and_alias_templates_keep_scoped_parameters() {
    let source = "template<class T> struct Node { T value; template<class U> API Node(const U& arg) : value(arg) { U local; } template<class V> Node(const V& arg); }; template<class T> using Stored = Node<T>; Stored<int> object; int f() { U * value; V * value; T * value; return 0; }";
    assert_complete_edit(
        source,
        &[
            (
                "constructor_template_declaration",
                "template<class U> API Node(const U& arg) : value(arg) { U local; }",
            ),
            ("unresolved_declaration_modifier", "API"),
            ("declaration", "U local;"),
            ("alias_declaration", "using Stored = Node<T>;"),
            ("multiplicative_expression", "U * value"),
            ("multiplicative_expression", "V * value"),
            ("multiplicative_expression", "T * value"),
        ],
        "U local;",
        "U other;",
    );
    assert_rejected(&[
        "template<class U> Node(const U& arg) {}",
        "struct Node { template<class U> API Node(const U& arg {} };",
        "struct Node { template<class U,> Node() {} };",
        "template<class T> using Stored = ;",
    ]);
}

#[test]
fn nested_template_calls_keep_constructed_arguments() {
    for source in [
        "template<class T> void f(const T& arg) { auto value = std::unique_ptr<typed_node<T> >(new typed_node<T>(arg)); }",
        "template<class T> void f(const T& arg) { auto value = std::unique_ptr<typed_node<T>>(new typed_node<T>(arg)); }",
        "class List { template<class T> struct typed_node { T value; template<class Arg> typed_node(const Arg& arg) : value(arg) {} }; public: template<class T, class Arg> auto push(const Arg& arg) -> const T& { auto value = std::unique_ptr<typed_node<T>>(new typed_node<T>(arg)); return value->value; } };",
        concat!(
            "template<typename = void> struct node { virtual ~node() = default; std::unique_ptr<node<>> next; }; ",
            "class dynamic_arg_list { template<typename T> struct typed_node : node<> { T value; ",
            "template<typename Arg> FMT_CONSTEXPR typed_node(const Arg& arg) : value(arg) {} ",
            "template<typename Char> FMT_CONSTEXPR typed_node(const basic_string_view<Char>& arg) : value(arg.data(), arg.size()) {} }; ",
            "std::unique_ptr<node<>> head_; public: template<typename T, typename Arg> auto push(const Arg& arg) -> const T& { ",
            "auto new_node = std::unique_ptr<typed_node<T>>(new typed_node<T>(arg)); auto& value = new_node->value; ",
            "new_node->next = std::move(head_); head_ = std::move(new_node); return value; } };",
        ),
    ] {
        assert_complete_edit(
            source,
            &[("new_expression", "new typed_node<T>(arg)")],
            "value",
            "result",
        );
    }
    assert_rejected(&[
        "template<class T> void f(const T& arg) { auto value = std::unique_ptr<typed_node<T>>(new typed_node<T>(arg); }",
        "template<class T> void f(const T& arg) { auto value = std::unique_ptr<typed_node<T>>(new typed_node<T>(,)); }",
    ]);
}

#[test]
fn dynamic_arguments_template_friends() {
    let source =
        "template<class Context> class Store { friend class basic_format_args<Context>; };";
    assert_complete_edit(
        source,
        &[
            ("template_type", "basic_format_args<Context>"),
            (
                "friend_type_declaration",
                "friend class basic_format_args<Context>;",
            ),
        ],
        "Store",
        "Arguments",
    );
    assert_rejected(&[
        "template<class Context> class Store { friend class basic_format_args<Context; };",
        "template<class Context> class Store { friend class basic_format_args<Context> };",
    ]);
}

#[test]
fn dynamic_arguments_constexpr_constructors() {
    for (source, kind, constructor) in [
        (
            "template<class T> struct Box { constexpr Box() = default; };",
            "constructor_definition",
            "constexpr Box() = default;",
        ),
        (
            "struct Box { constexpr Box(); };",
            "constructor_declaration",
            "constexpr Box();",
        ),
        (
            "struct Box { constexpr Box(int value) : value_(value) {} int value_; };",
            "constructor_definition",
            "constexpr Box(int value) : value_(value) {}",
        ),
    ] {
        assert_complete_edit(source, &[(kind, constructor)], "constexpr", "constexpr ");
    }
    assert_rejected(&[
        "struct Box { constexpr Box() = ; };",
        "constexpr Box() = default;",
    ]);
}

#[test]
fn dynamic_arguments_conversion_operators() {
    for (source, conversion) in [
        (
            "template<class Context> struct Store { operator basic_format_args<Context>() const { return basic_format_args<Context>(data(), size(), true); } };",
            "operator basic_format_args<Context>() const",
        ),
        (
            "struct Store { operator bool() const; };",
            "operator bool() const",
        ),
    ] {
        assert_complete_edit(
            source,
            &[("conversion_function_declarator", conversion)],
            "Store",
            "Arguments",
        );
    }
    assert_rejected(&[
        "struct Store { operator bool(int value) const; };",
        "struct Store { operator () const; };",
        "operator bool() const { return true; }",
    ]);
}

#[test]
fn dynamic_arguments_conditional_modifiers() {
    for source in [
        "int f(int x) { if API (x) return 1; else return 0; }",
        "int f(int x) { if constexpr (x) return 1; else return 0; }",
        "int f(int x) { if (x) if API (x) return 1; else return 2; return 0; }",
    ] {
        assert_complete_edit(source, &[], "return 1;", "return 3;");
    }
    let original = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/1cd6771ab536fe99c82e853c792fca83d1b62a3d0a97980700cb43830274e978.cpp"
    );
    assert_complete_edit(original, &[("return_statement", "return *t;")], "*t", "* t");
    assert_rejected(&[
        "int f(int x) { if API API (x) return 1; }",
        "int f(int x) { if API (x) else return 0; }",
    ]);
}

#[test]
fn dynamic_arguments_braced_assignments() {
    let source =
        "void f() { data_[0] = {named_info_.data(), named_info_.size()}; dynamic_args_ = {}; }";
    assert_complete_edit(
        source,
        &[
            ("initializer_list", "{}"),
            ("assignment_expression", "dynamic_args_ = {}"),
        ],
        "data_[0]",
        "data_[1]",
    );
    assert_rejected(&[
        "void f() { data_[0] = {named_info_.data(),; }",
        "void f() { dynamic_args_ = {; }",
    ]);
}

#[test]
fn dynamic_arguments_nested_type_traits() {
    let source = concat!(
        "template<class Context> class Store { using char_type = typename Context::char_type; ",
        "template<class T> struct need_copy { static constexpr detail::type mapped_type = detail::mapped_type_constant<T, char_type>::value; ",
        "enum { value = !(detail::is_reference_wrapper<T>::value || std::is_same<T, basic_string_view<char_type>>::value || ",
        "std::is_same<T, detail::std_string_view<char_type>>::value || ",
        "(mapped_type != detail::type::cstring_type && mapped_type != detail::type::string_type && mapped_type != detail::type::custom_type)) }; }; ",
        "template<class T> using stored_t = conditional_t<std::is_convertible<T, std::basic_string<char_type>>::value && ",
        "!detail::is_reference_wrapper<T>::value, std::basic_string<char_type>, T>; };",
    );
    assert_complete_edit(
        source,
        &[(
            "alias_declaration",
            "using char_type = typename Context::char_type;",
        )],
        "mapped_type != detail::type::cstring_type",
        "mapped_type != detail::type::cstring_type ",
    );
}

#[test]
fn original_dynamic_arguments_header_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/args.h");
    assert_complete_edit(
        source,
        &[
            ("return_statement", "return value;"),
            ("template_type", "node<>"),
            ("template_type", "stored_t<T>"),
            (
                "friend_type_declaration",
                "friend class basic_format_args<Context>;",
            ),
            (
                "constructor_definition",
                "constexpr dynamic_format_arg_store() = default;",
            ),
            (
                "conversion_function_declarator",
                "operator basic_format_args<Context>() const",
            ),
            ("unresolved_conditional_modifier", "FMT_CONSTEXPR20"),
            ("assignment_expression", "dynamic_args_ = {}"),
        ],
        "new_node->next = std::move(head_);",
        "new_node->next = std::move(head_ );",
    );
}

#[test]
fn ostream_member_pointers_keep_declarations_and_precedence() {
    for (source, named) in [
        (
            "template<typename BufType, FILE* BufType::* FileMemberPtr> class Access { friend auto get_file(BufType& obj) -> FILE* { return obj.*FileMemberPtr; } }; template class Access<std::filebuf, &std::filebuf::_Myfile>;",
            &[
                ("member_pointer_declarator", "BufType::*"),
                (
                    "template_instantiation",
                    "template class Access<std::filebuf, &std::filebuf::_Myfile>;",
                ),
            ][..],
        ),
        (
            "int f() { return obj.*field * value + ptr->*other; }",
            &[
                ("pointer_to_member_expression", "obj.*field"),
                ("multiplicative_expression", "obj.*field * value"),
                ("pointer_to_member_expression", "ptr->*other"),
            ][..],
        ),
    ] {
        assert_complete_edit(source, named, "obj", "object");
    }
    assert_rejected(&[
        "template<typename BufType, FILE* BufType::> class Access {};",
        "int f() { return obj.*; }",
        "int f() { return obj . * field; }",
    ]);
}

#[test]
fn ostream_constexpr_functions_keep_complete_bodies() {
    for source in [
        "constexpr int f() { return 1; }",
        "template<typename T> constexpr auto streamed(const T& value) -> detail::streamed_view<T> { return {value}; }",
    ] {
        assert_complete_edit(source, &[], "constexpr", "constexpr ");
    }
    assert_rejected(&["constexpr int f() { return ;", "constexpr int () {}"]);
}

#[test]
fn ostream_pack_expansions_keep_type_and_value_roles() {
    let source = "template<class... T> void f(T&&... args) { fmt::vargs<T...> vargs = {{args...}}; fmt::print(std::forward<T>(args)...); }";
    assert_complete_edit(
        source,
        &[
            ("template_argument_pack_expansion", "T..."),
            ("pack_expansion", "args..."),
            ("pack_expansion", "std::forward<T>(args)..."),
        ],
        "vargs =",
        "values =",
    );
    assert_rejected(&[
        "void f() { fmt::print(...); }",
        "void f() { fmt::print(args......); }",
        "template<class... T> struct Box {}; Box<...> value;",
        "int f() { return value...; }",
    ]);
}

#[test]
fn original_ostream_header_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/ostream.h");
    assert_complete_edit(
        source,
        &[
            ("return_statement", "return obj.*FileMemberPtr;"),
            ("member_pointer_declarator", "BufType::*"),
            ("template_argument_pack_expansion", "T..."),
            ("pack_expansion", "std::forward<T>(args)..."),
        ],
        "os.flush();",
        "os.flush( );",
    );
}

#[test]
fn comments_keep_exact_sources_images_and_reparses() {
    for source in [
        "// one \\\n   two\n",
        "// one \\\r\n   two \\\r\n   three\r\nint value;",
        "/** A * B ** C / D ***/ struct T { int value; }; T object;",
        "/**/ int value; /* ** nested-looking / text **/",
        include_str!("../../../dataset/cpp/upstream/fmt/test/add-subdirectory-test/main.cc"),
    ] {
        assert_complete_edit(source, &[], "", "\n");
    }
    assert_rejected(&["/*", "/* A * B", "/**/ int value", "int f( /* A **/ {"]);
}

#[test]
fn directive_header_and_attribute_arguments_remain_structured() {
    for (source, named) in [
        (
            "#if FMT_HAS_INCLUDE(<version>)\n#  include <version>\n#endif\n",
            ("call_expression", "FMT_HAS_INCLUDE(<version>)"),
        ),
        (
            "#if FMT_HAS_CPP_ATTRIBUTE(clang::lifetimebound)\n#  define FMT_LIFETIMEBOUND [[clang::lifetimebound]]\n#else\n#  define FMT_LIFETIMEBOUND\n#endif\n",
            ("field_expression", "clang::lifetimebound"),
        ),
    ] {
        assert_complete_edit(source, &[named], "", "\n");
    }
}

#[test]
fn original_qualified_return_declaration_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/static-export-test/main.cc");
    assert_complete_edit(
        source,
        &[
            ("qualified_type", "std::string"),
            ("function_declarator", "foo()"),
            ("expression_statement", "std::cout << foo() << std::endl;"),
        ],
        "foo",
        "get_value",
    );
}

#[test]
fn original_trailing_return_and_static_assert_keep_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/cuda-test/cpp14.cc");
    assert_complete_edit(
        source,
        &[
            ("number_literal", "201402L"),
            ("trailing_return_type", "-> std::string"),
            (
                "static_assert_declaration",
                "static_assert(__cplusplus >= 201402L, \"expect C++ 2014 for host compiler\");",
            ),
        ],
        "make_message_cpp",
        "get_message_cpp",
    );
}

#[test]
fn original_function_attribute_keeps_complete_tree() {
    let source =
        include_str!("../../../dataset/cpp/upstream/fmt/test/static-export-test/library.cc");
    assert_complete_edit(
        source,
        &[
            (
                "attribute_specifier",
                "__attribute__((visibility(\"default\")))",
            ),
            (
                "return_statement",
                "return fmt::format(FMT_COMPILE(\"foo bar {}\"), 4242);",
            ),
        ],
        "4242",
        "4343",
    );
    for source in [
        "[[gnu::visibility(\"default\")]] int f() { static_assert(1); return 0; }",
        "__attribute__((cold, noinline)) int f() { return 0; }",
        "struct S { static_assert(1 == 1, \"ok\"); }; static_assert(1);",
    ] {
        assert_complete_edit(source, &[], "", "\n");
    }
}

#[test]
fn numeric_literals_keep_complete_tokens_and_malformed_controls() {
    for literal in [
        "0",
        "123",
        "0xffUL",
        "077LL",
        "0b10'01ULL",
        "201402L",
        "1'000U",
        ".5f",
        "1.",
        "1e-3",
        "1.25e+3L",
        "0x1.fp-2",
        "0X.8P+2F",
    ] {
        let source = format!("double value = {literal};");
        assert_complete_edit(&source, &[("number_literal", literal)], "value", "other");
    }
    assert_rejected(&[
        "double value = 1e+;",
        "double value = 0x1p-;",
        "double value = .;",
        "int value = 0b2;",
        "int value = 1''000;",
        "static_assert();",
        "auto f() -> {}",
        "__attribute__((visibility(\"default\")) int f() {}",
    ]);
}

#[test]
fn original_macro_definition_keeps_arguments_and_complete_body() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/header-only-test.cc");
    assert_complete_edit(
        source,
        &[
            ("unresolved_macro_call", "TEST(header_only_test, format)"),
            (
                "expression_statement",
                "EXPECT_EQ(fmt::format(\"foo\"), \"foo\");",
            ),
            (
                "compound_statement",
                "{ EXPECT_EQ(fmt::format(\"foo\"), \"foo\"); }",
            ),
        ],
        "header_only_test",
        "another_test",
    );
    assert_rejected(&["TEST(a, b { return 0; }", "TEST(a, b) { int value;"]);
}

#[test]
fn explicit_aliases_and_anonymous_namespaces_keep_scoped_names() {
    let source = concat!(
        "using Count = int; Count value; using namespace std; ",
        "namespace outer { namespace { using Size = int; Size count; } } ",
        "template<class Context> struct Box { ",
        "using char_type = typename Context::char_type; char_type element; }; ",
        "int f() { using Local = int; Local value; return value; } ",
        "int g() { Local * value; return 0; }",
    );
    assert_complete_edit(
        source,
        &[
            ("alias_declaration", "using Count = int;"),
            ("type_identifier", "Count"),
            ("using_declaration", "using namespace std;"),
            (
                "namespace_definition",
                "namespace { using Size = int; Size count; }",
            ),
            (
                "alias_declaration",
                "using char_type = typename Context::char_type;",
            ),
            ("type_identifier", "char_type"),
            ("expression_statement", "Local * value;"),
        ],
        "Count value;",
        "Count another;",
    );
    assert_rejected(&[
        "using Count = ;",
        "using Count = int",
        "using namespace ;",
        "namespace { int value;",
    ]);
}

#[test]
fn original_braced_vector_initializer_keeps_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/ranges-odr-test.cc");
    assert_complete_edit(
        source,
        &[
            (
                "compound_literal_expression",
                "std::vector<int>{1, 2, 3, 5, 7, 11}",
            ),
            ("initializer_list", "{1, 2, 3, 5, 7, 11}"),
        ],
        "1, 2, 3, 5, 7, 11}",
        "1, 2, 3, 5, 7, 13}",
    );
    for source in [
        "using Count = int; int f() { Count value{1}; auto other = Count{2}; return static_cast<int>(value); }",
        "int f() { int value = {1}; target({1, 2}, {}); return {0}; }",
        "int f() { auto value = Holder{{1, 2}, {3, 4},}; return 0; }",
        "int f() { return *reinterpret_cast<const char*>(value); }",
        "int f() { return *const_cast<char*>(value); }",
        "int f() { return *dynamic_cast<Base*>(value); }",
    ] {
        assert_complete_edit(source, &[], "", "\n");
    }
    assert_rejected(&[
        "int f() { auto value = Holder{1, 2; }",
        "int f() { auto value = Holder{1,,2}; }",
        "int f() { return static_cast<int>(); }",
        "int f() { return static_cast<>(value); }",
        "int f() { return static_cast<int>(value; }",
        "using Count = int; int f() { return Count; }",
    ]);
}

#[test]
fn original_external_prototype_cast_and_direct_initializers_keep_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/fuzzing/main.cc");
    assert_complete_edit(
        source,
        &[
            (
                "linkage_specification",
                "extern \"C\" int LLVMFuzzerTestOneInput(const uint8_t* data, size_t size);",
            ),
            ("type_specifier", "const auto"),
            ("cast_expression", "static_cast<size_t>(size)"),
            ("parenthesized_initializer", "(argv[i])"),
            ("parenthesized_initializer", "(static_cast<size_t>(size))"),
        ],
        "i = 1",
        "i = 10",
    );
}

#[test]
fn original_try_and_catch_keep_handlers_and_complete_bodies() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/test-main.cc");
    assert_complete_edit(
        source,
        &[
            (
                "catch_clause",
                "catch (...) {\n    // Catch all exceptions to make Coverity happy.\n  }",
            ),
            ("return_statement", "return RUN_ALL_TESTS();"),
            ("return_statement", "return EXIT_FAILURE;"),
        ],
        "EXIT_FAILURE",
        "1",
    );
    for source in [
        "int f() { try { throw 1; } catch (const std::exception& error) { return 1; } catch (...) { throw; } }",
        "int f() { try { try { target(); } catch (int) {} } catch (...) { return 0; } }",
        "#define HANDLER catch (...)\nint f() { try {} catch (...) {} return 0; }",
    ] {
        assert_complete_edit(source, &[], "", "\n");
    }
    assert_rejected(&[
        "int f() { try {} }",
        "int f() { try {} catch () {} }",
        "int f() { try {} catch (...) }",
        "int f() { catch (...) {} }",
        "int f() { try {} catch (...) { return 0; }",
    ]);
}

#[test]
fn original_nested_dependent_types_and_constexpr_keep_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/fuzzing/chrono-timepoint.cc");
    assert_complete_edit(
        source,
        &[
            (
                "alias_declaration",
                "using Rep = typename C::time_point::rep;",
            ),
            ("dependent_type", "typename C::time_point::rep"),
            ("declaration", "constexpr auto N = sizeof(Rep);"),
            ("declaration", "data_to_string format_str(data, size);"),
            ("parenthesized_initializer", "(data, size)"),
        ],
        "data += N;",
        "data += 0;",
    );
    assert_complete_edit(
        "#define MODIFIER constexpr\nint f() { Unknown * value; return 0; }",
        &[("expression_statement", "Unknown * value;")],
        "return 0",
        "return 1",
    );
    assert_rejected(&[
        "template<typename C> void f() { using Rep = typename C::time_point::; }",
        "int f() { constexpr auto N = ; }",
        "int f() { data_to_string value(data,); }",
        "int f() { data_to_string value(data, size) }",
    ]);
}

#[test]
fn original_qualified_members_and_constructor_initializers_keep_complete_tree() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/test-assert.h");
    assert_complete_edit(
        source,
        &[
            ("base_class", "public std::logic_error"),
            (
                "constructor_definition",
                "explicit assertion_failure(const char* message) : std::logic_error(message) {}",
            ),
            (
                "constructor_initializer_list",
                ": std::logic_error(message)",
            ),
            ("declaration", "virtual void avoid_weak_vtable();"),
            (
                "function_declarator",
                "assertion_failure::avoid_weak_vtable()",
            ),
            ("throw_statement", "throw assertion_failure(message);"),
        ],
        "std::logic_error(message)",
        "std::logic_error(\"changed\")",
    );
    assert_complete_edit(
        "struct Pair { explicit Pair(int x) : first(x), second(0) {} int first; int second; }; Pair make() { return Pair(1); }",
        &[("constructor_initializer_list", ": first(x), second(0)")],
        "Pair(1)",
        "Pair(2)",
    );
    assert_rejected(&[
        "class A { explicit A(int x) : field(x); };",
        "class A { A() : {} };",
        "class A { A(int x) : field(x), {} };",
        "void A::f() { return 0;",
        "struct A {}; int f() { return A; }",
    ]);
}

#[test]
fn original_comma_expressions_keep_argument_separators() {
    for (source, text) in [
        (
            include_str!(
                "../../../artifacts/parity-corpus-inputs/cpp/4a83f733f08c293bff252eb8e917dd3af5f1ef9a0a4a6cb8a5daf9b2ced92ae4.cpp"
            ),
            "1, 2, 3",
        ),
        (
            include_str!(
                "../../../artifacts/parity-corpus-inputs/cpp/1848ab1410223e597a71d5618bb18d0a2f3aa2878cd68226038308817484d106.cpp"
            ),
            "a(), b()",
        ),
    ] {
        assert_complete_edit(source, &[("comma_expression", text)], text, "0");
    }
    assert_complete_edit(
        "int f() { target((1, 2), 3); return 0; }",
        &[("comma_expression", "1, 2")],
        "return 0",
        "return 1",
    );
    assert_rejected(&[
        "auto x = a[1,,2];",
        "auto x = a[1,];",
        "int f() { target(1,); }",
    ]);
}

#[test]
fn original_function_try_block_keeps_complete_definition() {
    let source = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/01419793e8d65dcf360745ca5859feb24e42c5316ef303b2b91e4d54e2310ca0.cpp"
    );
    assert_complete_edit(
        source,
        &[
            ("function_definition", "void foo() try {} catch(...) {}"),
            ("try_statement", "try {} catch(...) {}"),
        ],
        "foo",
        "bar",
    );
    assert_rejected(&[
        "void foo() try {}",
        "void foo() try {} catch() {}",
        "void foo() try catch(...) {}",
    ]);
}

#[test]
fn original_reference_parameters_keep_utility_source() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/util.cc");
    assert_complete_edit(
        source,
        &[("parameter_declaration", "const std::runtime_error&")],
        "return loc;",
        "return std::locale::classic();",
    );
}

#[test]
fn original_reference_declarators_keep_unicode_source() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/unicode-test.cc");
    assert_complete_edit(source, &[("declarator", "&& os")], "\"??\"", "\"missing\"");
    assert_complete_edit(
        "void target(int&&, int&); int f(int&& value) { return value; }",
        &[("declarator", "&& value")],
        "return value",
        "return 0",
    );
    assert_rejected(&["void target(int&&& value);", "int f() { auto&& value = ; }"]);
}

#[test]
fn original_duration_types_do_not_exhaust_native_retries() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/fuzzing/chrono-duration.cc");
    assert_complete_edit(
        source,
        &[
            ("parameter_declaration", "std::exception&"),
            ("primitive_type", "signed char"),
            ("primitive_type", "unsigned short"),
            ("primitive_type", "long double"),
        ],
        "return 0;",
        "return 1;",
    );
    assert_rejected(&[
        "int f() { invoke<signed float>(value); }",
        "int f() { invoke<unsigned double>(value); }",
        "int f() { invoke<long char>(value); }",
        "int f() { invoke<short long>(value); }",
    ]);
}

#[test]
fn original_explicit_template_instantiations_keep_complete_source() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/src/format.cc");
    assert_complete_edit(
        source,
        &[
            ("unresolved_macro_call", "FMT_BEGIN_NAMESPACE"),
            (
                "template_instantiation",
                "template FMT_API locale_ref::locale_ref(const std::locale& loc);",
            ),
            ("template_declarator", "get<std::locale>"),
            ("noexcept_specifier", "noexcept"),
            ("parameter_declaration", "const char*"),
            ("primitive_type", "wchar_t"),
        ],
        "float x",
        "float value",
    );
    assert_complete_edit(
        "#define SPEC noexcept wchar_t\nstruct Value { auto f() const noexcept(true) -> int { return 1; } };",
        &[("noexcept_specifier", "noexcept(true)")],
        "return 1",
        "return 2",
    );
    assert_rejected(&[
        "template FMT_API auto f() noexcept -> ;",
        "template FMT_API auto f() noexcept( -> int;",
        "template FMT_API auto f<int( -> int;",
        "template FMT_API auto f() -> int",
        "template FMT_API;",
    ]);
}

#[test]
fn original_posix_declarations_keep_complete_source() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/posix-mock.h");
    assert_complete_edit(
        source,
        &[
            ("declaration", "struct stat;"),
            ("elaborated_type_specifier", "struct stat"),
            ("unresolved_return_type", "FILE*"),
            (
                "declaration",
                "DWORD GetFileSize(HANDLE hFile, LPDWORD lpFileSizeHigh);",
            ),
            ("function_declarator", "(fileno)(FILE* stream)"),
            ("declarator", "fildes[2]"),
        ],
        "category_mask",
        "category",
    );
    assert_complete_edit(
        "struct Item; Item* p; struct Item* q; int f() { Unknown * value; return 0; }",
        &[
            ("type_specifier", "Item"),
            ("expression_statement", "Unknown * value;"),
        ],
        "return 0",
        "return 1",
    );
    assert_rejected(&[
        "struct ;",
        "struct Missing* value",
        "int(fileno)(FILE* stream;",
        "int()();",
        "FILE* fdopen(int fildes)",
        "FILE* ;",
        "struct Item; int f() { return Item; }",
    ]);
}

#[test]
fn original_enforced_api_casts_and_literals_keep_complete_source() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/enforce-checks-test.cc");
    assert_complete_edit(
        source,
        &[
            (
                "c_style_cast_expression",
                "(void)fmt::format(FMT_STRING(\"{}\"), 42)",
            ),
            ("encoded_string_literal", "L\"{}\""),
            ("template_type", "std::vector<char>"),
            ("initializer_list", "{'h', 'e', 'l', 'l', 'o'}"),
        ],
        "12345",
        "123456",
    );
    assert_complete_edit(
        "using Count = int; int f() { Count c{1}; (void)c; (Count)*ptr; (char*)ptr; (Count*)ptr; (Unknown)value; (Unknown) * value; return 0; }",
        &[
            ("c_style_cast_expression", "(void)c"),
            ("c_style_cast_expression", "(Count)*ptr"),
            ("c_style_cast_expression", "(char*)ptr"),
            ("c_style_cast_expression", "(Count*)ptr"),
            ("c_style_cast_expression", "(Unknown)value"),
            ("expression_statement", "(Unknown) * value;"),
        ],
        "return 0",
        "return 1",
    );
    assert_complete_edit(
        "#define WIDE L\"line\"\nint f() { consume(u8\"one\", u\"two\", U\"three\", L\"four\", u8'a', u'b', U'c', L'd'); return 0; }",
        &[
            ("preprocessor_token", "L\"line\""),
            ("encoded_string_literal", "u8\"one\""),
            ("encoded_char_literal", "L'd'"),
        ],
        "return 0",
        "return 1",
    );
    assert_rejected(&[
        "int f() { (const Unknown); }",
        "int f() { (int); }",
        "int f() { consume(L\"bad); }",
        "int f() { consume(L \"text\"); }",
        "#include L\"file.h\"\n",
        "#include u8\"file.h\"\n",
        "using Count = int; int f() { return Count; }",
    ]);
}

#[test]
fn original_pointer_returns_and_template_defaults_keep_complete_source() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/fuzzing/one-arg.cc");
    assert_complete_edit(
        source,
        &[
            (
                "function_definition",
                "const T* from_repr(const Repr& r) {\n  return &r;\n}",
            ),
            ("template_parameter", "typename Repr = T"),
            ("template_declarator", "from_repr<std::tm>"),
            (
                "template_declaration",
                "template <> const std::tm* from_repr<std::tm>(const std::time_t& t) {\n  return std::localtime(&t);\n}",
            ),
        ],
        "Nfixed is too small",
        "fixed size is too small",
    );
    assert_complete_edit(
        "template <typename T, typename U = T> U* f(const T& value) { return nullptr; } int g() { T * value; return 0; }",
        &[("expression_statement", "T * value;")],
        "return 0",
        "return 1",
    );
    assert_rejected(&[
        "template <typename T, typename U = > U* f() { return nullptr; }",
        "template <typename T,> T* f() { return nullptr; }",
        "template <, typename T> T* f() { return nullptr; }",
        "template <> const int* f( { return 0; }",
        "template <> const int* f() { return 0;",
        "template <> ;",
    ]);
}

#[test]
fn original_multi_argument_fuzzers_keep_complete_source() {
    for (source, type_text) in [
        (
            include_str!("../../../dataset/cpp/upstream/fmt/test/fuzzing/named-arg.cc"),
            "decltype(arg)",
        ),
        (
            include_str!("../../../dataset/cpp/upstream/fmt/test/fuzzing/two-args.cc"),
            "decltype(param1)",
        ),
    ] {
        assert_complete_edit(
            source,
            &[
                ("value_initialization_expression", "bool()"),
                ("lambda_capture_list", "="),
                ("decltype_specifier", type_text),
            ],
            "return 0",
            "return 1",
        );
    }
    assert_complete_edit(
        "int f(int x) { auto a = []() { return 0; }; auto b = [=]() { return x; }; auto c = [&]() { return x; }; auto d = [=, &x]() { return x; }; return 0; }",
        &[
            ("lambda_capture_list", ""),
            ("lambda_capture_list", "=, &x"),
        ],
        "return 0",
        "return 1",
    );
    assert_complete_edit(
        "#define TRAIT decltype(value)\nusing Count = int; int f() { auto c = Count(); return 0; }",
        &[
            ("preprocessor_token", "decltype"),
            ("value_initialization_expression", "Count()"),
        ],
        "return 0",
        "return 1",
    );
    assert_rejected(&[
        "int f() { auto x = [=, =]() { return 0; }; }",
        "int f() { auto x = [x, =]() { return 0; }; }",
        "int f() { auto x = [&, =]() { return 0; }; }",
        "int f() { auto x = [, y]() { return 0; }; }",
        "int f() { auto x = [x,]() { return 0; }; }",
        "using T = decltype();",
        "using T = decltype(value;",
        "int f() { callback(unsigned char()); }",
        "using Count = int; int f() { return Count; }",
    ]);
}

#[test]
fn original_fuzzer_header_keeps_defaults_and_braced_returns() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/fuzzing/fuzzer-common.h");
    assert_complete_edit(
        source,
        &[
            ("default_argument", "= false"),
            ("initializer_list", "{buffer.data(), buffer.size()}"),
            (
                "function_definition",
                "const char* data() const { return get().data(); }",
            ),
        ],
        "fixed_size = 16",
        "fixed_size = 32",
    );
    for source in [
        "int f(int value = 1, bool = false) { return value; }",
        "int f(int value = {2}) { return {value}; }",
        "int f(int value = callback(1, 2)) { return value; }",
        "int f() { try { return {}; } catch (int value) { return value; } }",
    ] {
        assert_complete_edit(source, &[], "", "\n");
    }
    assert_rejected(&[
        "int f(int value =);",
        "int f(int value =, bool next);",
        "int f(, bool value = false);",
        "int f(bool value = false,);",
        "int f(int value = {,});",
        "int f() { try {} catch (int value = 0) {} }",
        "int f() { return {,}; }",
        "int f() { return {1, 2; }",
    ]);
}

#[test]
fn original_google_test_definitions_keep_bodies_and_scopes() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/gtest-extra.cc");
    assert_complete_edit(
        source,
        &[
            ("noexcept_specifier", "noexcept"),
            (
                "do_statement",
                "do {\n    result = fflush(file_);\n  } while (result == EOF && errno == EINTR);",
            ),
            ("enumerator", "BUFFER_SIZE = 4096"),
            ("declarator", "buffer[BUFFER_SIZE]"),
        ],
        "BUFFER_SIZE = 4096",
        "BUFFER_SIZE = 8192",
    );
    assert_complete_edit(
        "int f() { Unknown * value; size_t count = 0, offset = 0; return count; }",
        &[("expression_statement", "Unknown * value;")],
        "return count",
        "return offset",
    );
    assert_rejected(&[
        "Scope::~Scope() const {}",
        "Scope::~Scope() noexcept( {}",
        "int f() { do {} while (); }",
        "int f() { do {} while (ready) }",
        "int f() { enum { , value }; }",
        "int f() { enum { value = }; }",
        "int f() { char buffer[+]; }",
        "int f() { size_t count = ; }",
        "using Count = int; int f() { return Count; }",
    ]);
}

#[test]
fn official_aggregate_declarations_keep_tags_and_members() {
    for (source, named) in [
        (
            include_str!(
                "../../../artifacts/parity-corpus-inputs/cpp/39962351aed660d64c7a6a6a77675bc192cb638026510ff0c0777019ec9d8c9c.cpp"
            ),
            ("union_specifier", "union s2 {\n  int x;\n  float y;\n}"),
        ),
        (
            include_str!(
                "../../../artifacts/parity-corpus-inputs/cpp/42cc64d70ab7d782322f37ee295c1fa39f90ab9fb997c00a129efd95ad6f83ab.cpp"
            ),
            ("anonymous_enum_specifier", "enum { g, h }"),
        ),
    ] {
        assert_complete_edit(source, &[named], "", "\n");
    }
    assert_complete_edit(
        "union U { using Local = int; Local value; }; U item; enum E { first = 1, last, }; E choice; int f() { Local * value; return 0; }",
        &[
            ("enumerator", "first = 1"),
            ("expression_statement", "Local * value;"),
        ],
        "first = 1",
        "first = 2",
    );
    assert_rejected(&[
        "union { int value } object;",
        "union U : Base { int value; };",
        "enum { one,, two };",
        "enum { one = 1,; };",
        "enum E { value }; int f() { return E; }",
    ]);
}

#[test]
fn official_three_way_comparisons_keep_precedence() {
    let source = include_str!(
        "../../../artifacts/parity-corpus-inputs/cpp/06cf8e7c1074efa1cd283e896e585674f2800670c89b84083b2d73cee74d1b18.cpp"
    );
    assert_complete_edit(
        source,
        &[
            ("three_way_comparison_expression", "a <=> b"),
            ("relational_expression", "0 > a <=> b"),
        ],
        "bool y",
        "bool result",
    );
    assert_complete_edit(
        "#define CMP(a, b) a <=> b\nauto x = left << count <=> right;",
        &[
            ("preprocessor_token", "<=>"),
            ("shift_expression", "left << count"),
            ("three_way_comparison_expression", "left << count <=> right"),
        ],
        "auto x",
        "auto result",
    );
    assert_rejected(&[
        "auto x = a <=> ;",
        "auto x = <=> b;",
        "auto x = a <==> b;",
        "auto x = a <= > b;",
    ]);
}

#[test]
fn official_coroutines_keep_keyword_roles_and_complete_expressions() {
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/033efd81b436347f9c736e32d9e0327de88b32dc39cb16fd299236e79f31d3fe.cpp"
        ),
        &[("co_await_expression", "co_await fn()")],
        "fn",
        "other_fn",
    );
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/641fc6329948093904cc388537b657fce2856c7fd6dc5bd996b313fd62f21930.cpp"
        ),
        &[
            ("co_return_statement", "co_return 1;"),
            ("co_yield_expression", "co_yield 1"),
        ],
        "co_return 1",
        "co_return 2",
    );
    assert_complete_edit(
        "#define COROUTINES co_await co_yield co_return\nint f() { auto value = co_await fn() + 1; co_yield {value}; co_return value; }",
        &[("co_await_expression", "co_await fn()")],
        "co_return value",
        "co_return 0",
    );
    assert_rejected(&[
        "co_await ;",
        "co_yield ;",
        "co_return 1",
        "int f() { co_yield {,}; }",
        "int()();",
    ]);
}

#[test]
fn original_google_test_header_keeps_special_member_declarations() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/gtest-extra.h"),
        &[
            (
                "constructor_declaration",
                "explicit output_redirect(FILE* file, bool flush = true);",
            ),
            ("destructor_declaration", "~output_redirect() noexcept;"),
            ("function_special_body", "= delete;"),
            ("unresolved_member_declaration", "FILE* file_;"),
        ],
        "bool flush = true",
        "bool flush = false",
    );
    for source in [
        "class Item { Item() = default; Item(const Item&) = delete; ~Item() noexcept = default; static int get() { return 1; } };",
        "class Item { Item(); ~Item() noexcept; }; Item::Item() {} Item::~Item() noexcept {}",
        "struct Item {}; Item operator+(const Item& left, const Item& right) { return left; }",
        "#define SPECIAL static delete default\n",
    ] {
        assert_complete_edit(source, &[], "", "\n");
    }
    assert_complete_edit(
        "class Item { FILE* field; }; int f() { FILE * field; return 0; }",
        &[("expression_statement", "FILE * field;")],
        "return 0",
        "return 1",
    );
    assert_complete_edit(
        "#define FOREIGN() static int value\nclass Item { Item(); FOREIGN(); }; Item::Item() {}",
        &[
            ("class_name", "Item"),
            ("constructor_declaration", "Item();"),
            ("unresolved_member_macro_declaration", "FOREIGN();"),
        ],
        "int value",
        "int other",
    );
    assert_rejected(&[
        "class Item { Item() = delete {} };",
        "class Item { Item() = default };",
        "class Item { ~Item() const; };",
        "class Item { void operator=(const Item&) = delete };",
        "class Item { FILE* field = ; };",
        "int f() = ;",
    ]);
}

#[test]
fn original_utility_header_keeps_value_parameters_and_declarators() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/util.h"),
        &[
            ("non_type_template_parameter", "size_t SIZE"),
            ("parenthesized_declarator", "(&buffer)"),
            ("variadic_parameter", "..."),
            (
                "qualified_data_declarator",
                "basic_test_string<Char>::empty",
            ),
            ("overloaded_operator", "<<"),
        ],
        "return os",
        "return (os)",
    );
    assert_complete_edit(
        "template <class T, bool Flag = true> struct Box { T item; }; Box<int, true> value; int f() { T * value; Flag * value; return 0; }",
        &[
            ("template_parameter", "class T"),
            ("non_type_template_parameter", "bool Flag = true"),
            ("value_template_argument", "true"),
            ("expression_statement", "T * value;"),
            ("expression_statement", "Flag * value;"),
        ],
        "return 0",
        "return 1",
    );
    for source in ["int f(int count, ...) { return count; }", "void f(...);"] {
        assert_complete_edit(source, &[("variadic_parameter", "...")], "", "\n");
    }
    assert_complete_edit(
        "template <int N = 1 + 2> struct Value {}; Value<(8 >> 1)> a; Value<1 + 2 * 3> b; template <bool B = (3 > 2)> struct Flag {};",
        &[
            ("value_template_argument", "1 + 2 * 3"),
            ("shift_expression", "8 >> 1"),
        ],
        "1 + 2 * 3",
        "1 + 3 * 2",
    );
    assert_rejected(&[
        "template <bool Flag = > struct Box {};",
        "template <bool Flag,> struct Box {};",
        "template <, bool Flag> struct Box {};",
        "void f(..., int count);",
        "void f(int count, ..., ...);",
        "void f(, ...);",
        "void f(char (&buffer)[SIZE);",
        "template <bool Flag = 0 > 1> struct Box {};",
        "template <int N = 8 >> 1> struct Box {};",
    ]);
}

#[test]
fn original_allocator_header_keeps_templates_operators_and_macro_arguments() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/mock-allocator.h"),
        &[
            ("non_type_template_parameter", "bool PropagateOnMove = true"),
            ("value_template_argument", "PropagateOnMove"),
            (
                "template_declaration",
                "template <typename U> struct rebind {\n    using other = mock_allocator<U>;\n  };",
            ),
            (
                "unresolved_member_macro_declaration",
                "MOCK_METHOD(void, deallocate, (T*, size_t));",
            ),
            ("overloaded_operator", "=="),
        ],
        "return !(a == b)",
        "return !(b == a)",
    );
    assert_rejected(&[
        "template <typename T> class Box { MACRO(T*, name, (T*,, int)); };",
        "template <typename T> class Box { MACRO(T*, name, (T*, int); };",
        "template <typename T> class Box { using value = typename T::; };",
        "class Box { friend auto operator==(Box a, Box b) noexcept -> bool { return a ==; } };",
    ]);
}

#[test]
fn original_os_tests_keep_allocations_and_macro_statement_blocks() {
    let source = include_str!("../../../dataset/cpp/upstream/fmt/test/os-test.cc");
    let block = source
        .split_once("EXPECT_WRITE(\n      stderr,\n      ")
        .unwrap()
        .1
        .split_once(",\n      system_error_message")
        .unwrap()
        .0;
    assert_complete_edit(
        source,
        &[
            ("new_expression", "new buffered_file(open_buffered_file())"),
            ("new_expression", "new file(open_file())"),
            (
                "function_definition",
                "file open_buffered_file(int& fd) {\n  file f = open_file();\n  fd = f.descriptor();\n  return f;\n}",
            ),
            ("null_pointer_literal", "nullptr"),
            ("unresolved_pointer_declaration", "FILE* f = nullptr;"),
            ("compound_statement_argument", block),
            ("expression_statement", "SUPPRESS_ASSERT(f.reset(nullptr));"),
        ],
        "return std::fopen(filename, mode)",
        "return std::fopen((filename), mode)",
    );
    assert_complete_edit(
        "class Record { FILE* value = nullptr; }; void f() { BLOCK({ using Local = int; Local item = 0; }); Local * value; auto p = new Foreign(); Foreign * value; }",
        &[
            ("unresolved_member_declaration", "FILE* value = nullptr;"),
            ("expression_statement", "Local * value;"),
            ("expression_statement", "Foreign * value;"),
        ],
        "item = 0",
        "item = 1",
    );
    assert_rejected(&[
        "void f() { auto p = new; }",
        "void f() { auto p = new int[3; }",
        "void f() { EXPECT_WRITE(out, { return 1 }, result); }",
        "void f() { EXPECT_WRITE(out, { return 1; }, result; }",
    ]);
}

#[test]
fn official_allocations_keep_types_placement_arrays_and_deletion() {
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/f12e74f3cbfc355b3668eba768c7d95a0dc6963876d8eea5f9678c03d3e9ff1a.cpp"
        ),
        &[
            ("new_expression", "new T()"),
            ("new_expression", "new (&d) T"),
            ("new_expression", "new T[5][3]()"),
            ("new_expression", "::new (foo(x)) T(this, x)"),
            ("delete_expression", "::delete[] c"),
            ("keyword_this", "this"),
        ],
        "new int[5]",
        "new int[6]",
    );
    assert_rejected(&[
        "void f() { auto p = new () T; }",
        "void f() { auto p = new (2,) T; }",
        "void f(int n) { auto p = new int * n; }",
        "void f() { auto p = new T[5][3; }",
        "void f() { delete[]; }",
        "void f() { ::delete[1] p; }",
    ]);
}

#[test]
fn original_scan_tests_keep_specialization_condition_and_bindings() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/scan-test.cc"),
        &[
            ("primitive_type", "long long"),
            ("primitive_type", "unsigned long long"),
            ("class_name", "scanner"),
            (
                "condition_declaration",
                "auto result = std::scan<std::string, int>(\"answer = 42\", \"{} = {}\")",
            ),
            ("structured_binding_declarator", "& [key, value]"),
            ("expression_statement", "EXPECT_EQ(value, 42);"),
        ],
        "auto range = result->range()",
        "auto range = (result->range())",
    );
    assert_complete_edit(
        "struct Arg {}; template <class T> struct Box { Box(); }; template <> struct Box<Arg> { Box(); }; Box<Arg> value;",
        &[
            ("class_name", "Box"),
            ("constructor_declaration", "Box();"),
            ("template_type_argument", "Arg"),
        ],
        "value",
        "other",
    );
    assert_complete_edit(
        "void f() { auto [left, right] = pair; auto&& [first, last] = pair; if (int n = read()) while (int x{read()}) { use(x); } else use(n); switch (int kind = read()) { case 0: break; default: break; } }",
        &[
            ("structured_binding_declarator", "[left, right]"),
            ("structured_binding_declarator", "&& [first, last]"),
            ("condition_declaration", "int n = read()"),
            ("condition_declaration", "int x{read()}"),
            ("condition_declaration", "int kind = read()"),
        ],
        "use(x)",
        "use((x))",
    );
    assert_rejected(&[
        "long long long value;",
        "unsigned signed long long value;",
        "template <> struct Box<int,> {};",
        "template <> struct Box<int {};",
        "void f() { if (auto value = ) {} }",
        "void f() { if (auto value) {} }",
        "void f() { auto [] = pair; }",
        "void f() { auto [key,] = pair; }",
        "void f() { auto [key, value]; }",
        "void f() { auto* [key, value] = pair; }",
    ]);
}

#[test]
fn original_posix_mock_tests_keep_class_trailing_declarators() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/posix-mock-test.cc"),
        &[
            (
                "class_specifier",
                "struct test_mock {\n  static test_mock* instance;\n}* test_mock::instance;",
            ),
            ("qualified_data_declarator", "test_mock::instance"),
            ("field_expression", "Mock::instance"),
            ("field_expression", "::open"),
            ("template_base_class", "testing::StrictMock<Mock>"),
            ("new_expression", "new file(std::move(pipe.read_end))"),
            ("expression_statement", "Mock::instance = this;"),
        ],
        "static test_mock* instance",
        "static test_mock* instance ",
    );
    assert_complete_edit(
        "class Record { public: static Record* item; }* Record::item; struct Pair { int first; int second; } left, right;",
        &[
            ("declarator", "* Record::item"),
            ("qualified_data_declarator", "Record::item"),
            ("init_declarator", "left"),
            ("init_declarator", "right"),
        ],
        "int first",
        "int other",
    );
    assert_complete_edit(
        "struct Count { static int value; }; int get() { return Count::value; }",
        &[("field_expression", "Count::value")],
        "return Count::value",
        "return (Count::value)",
    );
    assert_rejected(&[
        "struct Record { int value; }* Record::;",
        "struct Record { int value; }*;",
        "struct Record { int value } item;",
        "class Record {} first,;",
        "struct Count {}; int f() { return Count; }",
        "struct Count {}; int f() { return Count::; }",
        "void f() { return ::; }",
        "template <class T> struct Box : testing::Base<T,> {};",
        "template <class T> struct Box : testing::Base<T {};",
    ]);
}

#[test]
fn official_structured_bindings_keep_initializers_and_range_bodies() {
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/9a39da06e6a4716ac870698517e541de0132237ee9c21e9ce4e4f556e1928f5e.cpp"
        ),
        &[
            ("structured_binding_declarator", "[a]"),
            ("structured_binding_declarator", "&&[b, c]"),
            ("initializer_list", "{1, 2}"),
            ("for_statement", "for (const auto &[a, b] : c) {}"),
        ],
        "std::make_tuple(c)",
        "std::make_tuple((c))",
    );
    assert_complete_edit(
        "void f() { if (ready) for (const auto& value : values) if (keep(value)) use(value); else skip(value); auto [left, right](pair); }",
        &[
            ("range_declaration", "const auto& value"),
            (
                "if_statement",
                "if (keep(value)) use(value); else skip(value);",
            ),
            ("structured_binding_declarator", "[left, right]"),
            ("parenthesized_initializer", "(pair)"),
        ],
        "use(value)",
        "use((value))",
    );
    assert_rejected(&[
        "void f() { for (auto [] : values) {} }",
        "void f() { for (auto [key,] : values) {} }",
        "void f() { for (auto [key] = pair : values) {} }",
        "void f() { for (auto key : ) {} }",
        "void f() { for (auto key values) {} }",
        "void f() { for (auto key : values) { use(key) } }",
    ]);
}

#[test]
fn original_arguments_and_official_range_loop_keep_ast_roles() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/test/args-test.cc"),
        &[
            ("class_name", "formatter"),
            ("template_type_argument", "custom_type"),
            ("decltype_specifier", "decltype(ctx.out())"),
            ("constructor_definition", "copy_throwable() {}"),
            ("new_expression", "new store_type()"),
        ],
        "store.push_back(44)",
        "store.push_back(45)",
    );
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/6f51ee51856d6676220153b61131b76714c2615c5621f9c1f3f040862b5551bc.cpp"
        ),
        &[
            ("for_statement", "for (auto i : vec) {}"),
            ("range_declaration", "auto i"),
            ("co_return_statement", "co_return;"),
            ("co_yield_expression", "co_yield a"),
        ],
        "for (auto i : vec)",
        "for (auto i : (vec))",
    );
}

#[test]
fn original_c_api_keeps_macro_statement_bodies() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/src/fmt-c.cc"),
        &[
            ("unresolved_macro_statement", "FMT_CATCH(...) {}"),
            ("unresolved_macro_call", "FMT_TRY"),
            ("return_statement", "return static_cast<int>(result.size);"),
            ("declarator", "format_args[max_c_format_args]"),
        ],
        "return static_cast<int>(result.size)",
        "return static_cast<int>((result.size))",
    );
    assert_complete_edit(
        "void f() { Foreign{}; WRAP { using Local = int; Local item = 0; } Local * value; }",
        &[
            ("compound_literal_expression", "Foreign{}"),
            (
                "unresolved_macro_statement",
                "WRAP { using Local = int; Local item = 0; }",
            ),
            ("expression_statement", "Local * value;"),
        ],
        "item = 0",
        "item = 1",
    );
    assert_rejected(&[
        "void f() { WRAP { return 1 } }",
        "void f() { CATCH(...) { return 1; }",
        "void f() { CATCH(,) {} }",
        "void f() { WRAP { int value = ; } }",
    ]);
}

#[test]
fn official_empty_template_arguments_keep_types_and_calls() {
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/0020da9ba217fdabd99d9b2a02ca6982ab1cef4c4f034bdd34324eea04cae51d.cpp"
        ),
        &[("template_type", "use_future_t<>")],
        "use_future;",
        "other;",
    );
    assert_complete_edit(
        "template <class T = int> struct Box { Box<>* pointer = nullptr; }; Box<> value; void f() { call<>(); ns::call<>(); }",
        &[
            ("template_type", "Box<>"),
            ("template_id_expression", "call<>"),
            ("template_id_expression", "ns::call<>"),
        ],
        "call<>();",
        "call<>(1);",
    );
    assert_rejected(&[
        "Box<,> value;",
        "Box<int,> value;",
        "void f() { call<,>(); }",
        "void f() { call<(); }",
    ]);
}

#[test]
fn official_template_packs_keep_parameter_roles_and_scopes() {
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/93f3d783dcf65f0f5a01564abefe2c0940cdcac352766f10859c337c703d39d6.cpp"
        ),
        &[
            ("template_parameter_pack", "typename... Ts"),
            ("parameter_declaration", "Ts ... args"),
            ("parameter_declaration", "Ts &&... args"),
            ("unnamed_template_parameter", "typename..."),
            ("non_type_template_parameter", "std::size_t..."),
        ],
        "func3(nullptr)",
        "func3((nullptr))",
    );
    assert_complete_edit(
        "template <class... Ts> struct Box { void take(Ts... values) {} }; template <int... N> struct Values {}; template <class> struct Unnamed {}; template <typename = int> struct Default {}; void f() { Ts * value; N * value; }",
        &[
            ("template_parameter_pack", "class... Ts"),
            ("variadic_declarator", "... values"),
            ("non_type_template_parameter", "int... N"),
            ("unnamed_template_parameter", "class"),
            ("unnamed_template_parameter", "typename = int"),
            ("expression_statement", "Ts * value;"),
            ("expression_statement", "N * value;"),
        ],
        "void take(Ts... values)",
        "void take(Ts... other)",
    );
    assert_rejected(&[
        "template <class... Ts = int> struct Box {};",
        "template <class...,> struct Box {};",
        "template <... Ts> struct Box {};",
        "template <class... Ts> void f(Ts... args,);",
        "template <int... N = 0> struct Values {};",
    ]);
}

#[test]
fn official_template_template_parameters_keep_headers_and_scopes() {
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/81b0cabca18d0fcf948575fd2803f3719624e9bbd9700a4dd896f2fe32209615.cpp"
        ),
        &[
            ("template_template_parameter_header", "template <typename>"),
            (
                "template_template_parameter",
                "template <typename> typename T",
            ),
            (
                "unnamed_template_template_parameter",
                "template <typename...> class",
            ),
            (
                "unnamed_template_template_parameter",
                "template <typename> typename...",
            ),
            ("function_definition", "void baz() {}"),
        ],
        "void foo()",
        "void other()",
    );
    assert_complete_edit(
        "template <template <class Inner> class Outer> struct Box { Outer<int> member; void take() { Inner * value; } }; template <template <class> class... Containers> struct Pack { Containers<int> member; }; void f() { Outer * value; Inner * value; Containers * value; }",
        &[
            (
                "template_template_parameter",
                "template <class Inner> class Outer",
            ),
            (
                "template_template_parameter_pack",
                "template <class> class... Containers",
            ),
            ("type_identifier", "Outer"),
            ("type_identifier", "Containers"),
            ("expression_statement", "Inner * value;"),
            ("expression_statement", "Outer * value;"),
            ("expression_statement", "Containers * value;"),
        ],
        "Outer<int> member",
        "Outer<int> other",
    );
    assert_rejected(&[
        "template <template <> class T> struct Box {};",
        "template <template <class,> class T> struct Box {};",
        "template <template <class> T> struct Box {};",
        "template <template <class> class... T = int> struct Box {};",
        "template <template <class> class T> void f() { return T; }",
    ]);
}

#[test]
fn original_c_api_header_keeps_typedefs_and_designated_initializers() {
    assert_complete_edit(
        include_str!("../../../dataset/cpp/upstream/fmt/include/fmt/fmt-c.h"),
        &[
            ("type_definition", "typedef signed char fmt_signed_char;"),
            ("anonymous_enum_specifier", "enum {}"),
            ("unresolved_declaration_modifier", "FMT_CAPI"),
            (
                "compound_literal_expression",
                "(fmt_arg){.type = fmt_int, .value.int_value = x}",
            ),
            ("initializer_pair", ".value.int_value = x"),
            ("type_identifier", "fmt_arg"),
        ],
        "fmt_from_int(long long x)",
        "fmt_from_int(long long other)",
    );
    assert_complete_edit(
        "typedef struct { int value; } Item; typedef enum { first = 1 } Kind; void f() { typedef int Local; Local value = 0; Item item = (Item){.value = value}; } void g() { Local * value; }",
        &[
            ("anonymous_class_specifier", "struct { int value; }"),
            ("type_definition", "typedef int Local;"),
            ("type_identifier", "Local"),
            ("initializer_pair", ".value = value"),
            ("expression_statement", "Local * value;"),
        ],
        "Local value = 0",
        "Local value = 1",
    );
    assert_complete_edit(
        "extern \"C\" { typedef int Count; } Count value; int f() { return (Count)1; }",
        &[
            ("type_definition", "typedef int Count;"),
            ("c_style_cast_expression", "(Count)1"),
        ],
        "Count value",
        "Count other",
    );
    assert_rejected(&[
        "typedef int;",
        "typedef struct { int value } Item;",
        "typedef int Alias = 1;",
        "void f() { int item = {. = 1}; }",
        "void f() { int item = {.value 1}; }",
        "void f() { int item = {.value = }; }",
        "void f() { int item = (int){.value = 1;}; }",
        "void f() { use(.value = 1); }",
        "void f() { int item = {.value = .other = 1}; }",
        "typedef int Count; int f() { return Count; }",
        "extern \"C\" { typedef int Count; } int f() { return Count; }",
    ]);
}

#[test]
fn official_linkage_block_keeps_declarations_and_bodies() {
    assert_complete_edit(
        include_str!(
            "../../../artifacts/parity-corpus-inputs/cpp/29646417bad6206fb4e9c3b22b976d9b3544efe25f007d450acfd11f95cb87ae.cpp"
        ),
        &[
            ("linkage_specification", "extern \"C\" int foo();"),
            ("function_definition", "int foo() { return 0; }"),
            (
                "linkage_specification",
                "extern \"C\" {\n  int bar();\n  int baz();\n}",
            ),
            ("function_declarator", "bar()"),
            ("function_declarator", "baz()"),
        ],
        "return 0",
        "return 1",
    );
    assert_rejected(&[
        "extern \"C\" { int f();",
        "extern \"C\" { int f() { return 0 } }",
    ]);
}

#[test]
fn physical_directive_lines_keep_tokens_images_and_reparses() {
    let source = concat!(
        "#ifndef GUARD\n#define GUARD\n#  include <fmt/core.h>\n",
        "#define WRAP(value, ...) value ## _suffix + .5e+2 \\\n",
        "  + 0x1p-2 + 1'000ULL + __VA_ARGS__\n",
        "#if defined(GUARD) && (VERSION >= 201402L || FLAGS & 0x10)\n",
        "#pragma clang diagnostic push\n#elif !defined OTHER\n",
        "#error \"missing value\"\n#else\n#undef OTHER\n#endif\n",
        "struct Item {\n#if FIELD\nint value;\n#endif\n};\n",
        "int f() {\n#ifdef GUARD\nreturn 1;\n#else\nreturn 0;\n#endif\n}\n",
    );
    assert_complete_edit(
        source,
        &[
            ("preprocessor_include", "#  include <fmt/core.h>"),
            ("header_name", "<fmt/core.h>"),
            ("preprocessor_number", ".5e+2"),
            ("preprocessor_number", "0x1p-2"),
            ("preprocessor_number", "1'000ULL"),
            ("preprocessor_token", "##"),
            ("defined_expression", "defined(GUARD)"),
            ("defined_expression", "defined OTHER"),
            ("preprocessor_error", "#error \"missing value\""),
            ("preprocessor_pragma", "#pragma clang diagnostic push"),
            ("return_statement", "return 1;"),
        ],
        "VERSION",
        "OTHER_VERSION",
    );
    for source in [
        "#define LAST value",
        "#include \"file.h\"",
        "#if defined LAST",
        "#pragma once",
        "#define CRLF(value) value \\\r\n  + 2\r\nint value;\r\n",
        "#define VALUE 1 // comment \\\n continued\nint value;\n",
        "#define VALUE class const true false typename template new delete this nullptr\nint value;\n",
    ] {
        assert_complete_edit(source, &[], "", "\n");
    }
    assert_rejected(&[
        "#if\n",
        "#if defined()\n",
        "#ifdef\n",
        "#define\n",
        "#undef A B\n",
        "#include <fmt/core.h\n",
        "#include \"a.h\" int value;\n",
        "#else unexpected\n",
        "#endif int value;\n",
        "#unsupported value\n",
    ]);
}

#[test]
fn iso_cpp_abstract_fn_ptr_conditions_templates_casts_and_linkage() {
    let source = concat!(
        "struct db_handle;\n",
        "extern \"C\" int run_exec(db_handle *, const char *, int (*)(void *, int, char **, char **), void *, char **);\n",
        "extern \"C\" void *register_cb(void *(*)(int, const char *) noexcept);\n",
        "extern \"C\" xmlDocPtr read_memory(const char *, int, const char *, const char *, int);\n",
        "extern \"C\" inline int helper_fn(int value) { return value + 1; }\n",
        "extern \"C\" API_EXPORT int exported_fn(int value) { return value; }\n",
        "extern \"C\" xmlDocPtr *global_doc = nullptr;\n",
        "extern \"C\" typedef int c_status_t;\n",
        "struct Sink {\n",
        "    std::function<bool(const char *, size_t)> write;\n",
        "    std::function<int(int, int, void *)> invoke;\n",
        "    std::function<void *(const char *, size_t)> alloc;\n",
        "    std::function<void()> done;\n",
        "};\n",
        "void exercise(int a, int b, int c) {\n",
        "    if (const char *env = std::getenv(\"FOO\")) {\n",
        "        long n = std::strtol(env, nullptr, 10);\n",
        "        buf.resize((size_t)n);\n",
        "        buf.resize((const size_t)std::cin.gcount());\n",
        "    }\n",
        "    if (FILE *fp = std::fopen(\"/tmp/data\", \"r\")) {\n",
        "        std::fclose(fp);\n",
        "    }\n",
        "    if (MyHandle h = acquire()) {\n",
        "        release(h);\n",
        "    }\n",
        "    if (a * b == c) {\n",
        "        int sum = (a) + b;\n",
        "        int diff = (a) - b;\n",
        "        int prod = (a) * b;\n",
        "        int masked = (a) & b;\n",
        "        (cb)(sum + diff + prod + masked);\n",
        "    }\n",
        "    if (a * b) {\n",
        "        return;\n",
        "    }\n",
        "}\n",
    );
    assert_complete_edit(
        source,
        &[
            (
                "abstract_function_pointer_declarator",
                "(*)(void *, int, char **, char **)",
            ),
            (
                "abstract_function_pointer_declarator",
                "(*)(int, const char *) noexcept",
            ),
            (
                "linkage_specification",
                "extern \"C\" xmlDocPtr read_memory(const char *, int, const char *, const char *, int);",
            ),
            (
                "linkage_specification",
                "extern \"C\" inline int helper_fn(int value) { return value + 1; }",
            ),
            (
                "linkage_specification",
                "extern \"C\" API_EXPORT int exported_fn(int value) { return value; }",
            ),
            (
                "linkage_specification",
                "extern \"C\" xmlDocPtr *global_doc = nullptr;",
            ),
            ("template_type_argument", "bool(const char *, size_t)"),
            ("template_type_argument", "int(int, int, void *)"),
            ("template_type_argument", "void *(const char *, size_t)"),
            (
                "condition_declaration",
                "const char *env = std::getenv(\"FOO\")",
            ),
            (
                "condition_declaration",
                "FILE *fp = std::fopen(\"/tmp/data\", \"r\")",
            ),
            ("condition_declaration", "MyHandle h = acquire()"),
            ("c_style_cast_expression", "(size_t)n"),
            ("c_style_cast_expression", "(const size_t)std::cin.gcount()"),
            ("equality_expression", "a * b == c"),
            ("additive_expression", "(a) + b"),
            ("additive_expression", "(a) - b"),
            ("multiplicative_expression", "(a) * b"),
            ("bitwise_and_expression", "(a) & b"),
            ("call_expression", "(cb)(sum + diff + prod + masked)"),
        ],
        "return value + 1;",
        "return value + 2;",
    );

    // Ensure expression conditions and parenthesized binary expressions do not
    // misparse as condition declarations or C-style casts.
    let mut parser = Parser::new(Language::cpp());
    for (expr_src, forbidden_kind) in [
        (
            "void f(int a, int b, int c) { if (a * b == c) {} }",
            "condition_declaration",
        ),
        (
            "void f(int a, int b) { if (a * b) {} }",
            "condition_declaration",
        ),
        (
            "void f(int a, int b) { int r = (a) + b; }",
            "c_style_cast_expression",
        ),
        (
            "void f(int a, int b) { int r = (a) - b; }",
            "c_style_cast_expression",
        ),
        (
            "void f(int a, int b) { int r = (a) * b; }",
            "c_style_cast_expression",
        ),
        (
            "void f(int a, int b) { int r = (a) & b; }",
            "c_style_cast_expression",
        ),
        ("void f() { (fn)(1); }", "c_style_cast_expression"),
    ] {
        let tree = parser.parse(expr_src).unwrap();
        assert_eq!(tree.statistics().errors, 0, "{expr_src}: {}", tree.sexp());
        assert!(
            !tree.sexp().contains(forbidden_kind),
            "{expr_src} unexpectedly parsed as {forbidden_kind}: {}",
            tree.sexp()
        );
    }

    assert_rejected(&[
        "extern \"C\" int f(int (*)(void *,));",
        "void f() { if (const char *x = ) {} }",
        "void f() { if (FILE *fp = ) {} }",
        "struct S { std::function<bool(const char *,)> cb; };",
        "void f() { int x = (const size_t); }",
    ]);
}
