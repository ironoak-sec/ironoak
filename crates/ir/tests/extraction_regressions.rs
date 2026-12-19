use ironoak_ir::{FileId, SymbolKind, Visibility, lower_source};

#[test]
fn c_header_extracts_types_macros_and_prototypes_without_false_positives() {
    let src = r#"
#ifndef MY_HEADER_H
#define MY_HEADER_H
#define VERSION 1u
#define MAX(a, b) ((a) > (b) ? (a) : (b))

struct ForwardOnly;
typedef struct Foo { int a; } Foo;
typedef struct { int b; } Bar;
typedef enum Kind { K_A = 1 } Kind;
typedef enum { E_X } AnonEnum;

const Foo *make_foo(int n);
static void helper(void);
extern int ext_fn(const char *s);
int (*fp)(int);
#endif
"#;
    let ir = lower_source(FileId(0), "include/test.h", "c", src).unwrap();
    assert_eq!(ir.parse_errors, 0, "C header should parse cleanly");

    let has =
        |kind: SymbolKind, name: &str| ir.symbols.iter().any(|s| s.kind == kind && s.name == name);
    let find = |name: &str| ir.symbols.iter().find(|s| s.name == name);

    // Value/function-like macros extracted; bare include guard skipped.
    assert!(has(SymbolKind::Macro, "VERSION"));
    assert!(has(SymbolKind::Macro, "MAX"));
    assert!(!has(SymbolKind::Macro, "MY_HEADER_H"));

    // Named and anonymous typedef structs/enums extracted; forward decl skipped.
    assert!(has(SymbolKind::Struct, "Foo"));
    assert!(has(SymbolKind::Struct, "Bar"));
    assert!(has(SymbolKind::Enum, "Kind"));
    assert!(has(SymbolKind::Enum, "AnonEnum"));
    assert!(!has(SymbolKind::Struct, "ForwardOnly"));
    assert!(!has(SymbolKind::Struct, "b"));

    // Prototypes extracted with proper visibility; function-pointer var skipped.
    let make_foo = find("make_foo").expect("make_foo prototype");
    assert_eq!(make_foo.kind, SymbolKind::Function);
    assert_eq!(make_foo.visibility, Visibility::Public);
    assert_eq!(make_foo.params, vec!["n"]);

    let helper = find("helper").expect("helper prototype");
    assert_eq!(helper.kind, SymbolKind::Function);
    assert_eq!(helper.visibility, Visibility::Private);
    assert!(helper.params.is_empty());

    let ext_fn = find("ext_fn").expect("ext_fn prototype");
    assert_eq!(ext_fn.kind, SymbolKind::Function);
    assert_eq!(ext_fn.visibility, Visibility::Public);
    assert_eq!(ext_fn.params, vec!["s"]);

    assert!(!has(SymbolKind::Function, "fp"));
}

#[test]
fn rust_macro_invocations_extract_nested_calls_and_skip_keywords() {
    let src = r#"
my_item_macro!(a::b::<T>(x), foo.bar(baz(1)), if (cond) { 1 });

fn f(c: u32, n: u32, a: &str, b: usize) {
    let _ = vec![switch_stmt(c, n)];
    let _ = format!("{}", truncate_utf8(a, b));
    println!("{}", foo.bar(baz(1)));
    assert_eq!(a::b::<T>(x), 1);
    let _ = match_macro!(match (x) { _ => real_call(y) });
}
"#;
    let ir = lower_source(FileId(0), "src/lib.rs", "rust", src).unwrap();
    assert_eq!(ir.parse_errors, 0, "Rust fixture should parse cleanly");

    let callees: Vec<&str> = ir.calls.iter().map(|c| c.callee.as_str()).collect();
    for expected in [
        "my_item_macro!",
        "vec!",
        "switch_stmt",
        "format!",
        "truncate_utf8",
        "println!",
        "foo.bar",
        "baz",
        "assert_eq!",
        "a::b",
        "match_macro!",
        "real_call",
    ] {
        assert!(
            callees.contains(&expected),
            "missing call `{expected}` in {callees:?}"
        );
    }
    assert!(
        !callees.contains(&"if"),
        "keyword `if` emitted as call: {callees:?}"
    );
    assert!(
        !callees.contains(&"match"),
        "keyword `match` emitted as call: {callees:?}"
    );
}

#[test]
fn rust_large_macro_token_list_extracts_linearly() {
    let items: Vec<String> = (0..500).map(|i| format!("f{i}({i})")).collect();
    let src = format!("fn big() {{ let _ = vec![{}]; }}\n", items.join(", "));
    let ir = lower_source(FileId(0), "src/big.rs", "rust", &src).unwrap();
    assert_eq!(ir.parse_errors, 0);
    assert!(ir.calls.iter().any(|c| c.callee == "vec!"));
    assert!(ir.calls.iter().any(|c| c.callee == "f0"));
    assert!(ir.calls.iter().any(|c| c.callee == "f499"));
}
