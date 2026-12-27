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

#[test]
fn dsl_exposes_native_cfg_complexity_and_binding_declared_type() {
    use ironoak_ir::{WorkspaceIr, eval_dsl};

    let rs = lower_source(
        FileId(0),
        "crates/demo/src/lib.rs",
        "rust",
        r#"
pub fn branchy(xs: &[i32], cfg: &MyConfig) -> i32 {
    let seen = HashSet::new();
    let mut sum = 0;
    for x in xs {
        if *x > 0 {
            sum += *x;
        }
    }
    sum
}
"#,
    )
    .unwrap();
    let ts = lower_source(
        FileId(1),
        "web/app.ts",
        "typescript",
        r#"
export function run(svc: MyService) {
    const cache = new Map();
    return cache;
}
"#,
    )
    .unwrap();
    let py = lower_source(
        FileId(2),
        "py/app.py",
        "python",
        r#"
def handle(req: RequestObj):
    builder = QueryBuilder()
    return builder
"#,
    )
    .unwrap();

    let ws = WorkspaceIr::new(vec![rs, ts, py]);

    let reports = eval_dsl(
        &ws,
        r#"query q: match symbol where name == "branchy" select line_count, cfg_blocks, cfg_edges, cyclomatic, has_loop"#,
    )
    .unwrap();
    assert_eq!(reports[0].matches.len(), 1);
    let fields: std::collections::HashMap<_, _> = reports[0].matches[0]
        .fields
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert!(fields["line_count"].parse::<usize>().unwrap() >= 8);
    assert!(fields["cfg_blocks"].parse::<usize>().unwrap() >= 4);
    assert!(fields["cfg_edges"].parse::<usize>().unwrap() >= 4);
    assert!(fields["cyclomatic"].parse::<usize>().unwrap() >= 2);
    assert_eq!(fields["has_loop"], "true");

    let binds = eval_dsl(
        &ws,
        r#"query b: match binding where declared_type != "" select name, declared_type"#,
    )
    .unwrap();
    let got: Vec<(&str, &str)> = binds[0]
        .matches
        .iter()
        .map(|m| {
            let n = m
                .fields
                .iter()
                .find(|(k, _)| k == "name")
                .unwrap()
                .1
                .as_str();
            let t = m
                .fields
                .iter()
                .find(|(k, _)| k == "declared_type")
                .unwrap()
                .1
                .as_str();
            (n, t)
        })
        .collect();
    for expected in [
        ("cfg", "MyConfig"),
        ("seen", "HashSet"),
        ("svc", "MyService"),
        ("cache", "Map"),
        ("req", "RequestObj"),
        ("builder", "QueryBuilder"),
    ] {
        assert!(got.contains(&expected), "missing {expected:?} in {got:?}");
    }
}

#[test]
fn split_callee_uses_rightmost_top_level_separator() {
    let src = r#"
fn load(bytes: &[u8]) -> Result<(), ()> {
    let _ = ironoak_grammar::OwnedGrammar::from_bytes(bytes).map_err(|_| ());
    let _ = foo::bar::<Vec<u8>>::baz(1);
    let _ = a.b(c::d).e();
    Ok(())
}
"#;
    let ir = lower_source(FileId(0), "src/lib.rs", "rust", src).unwrap();
    assert_eq!(ir.parse_errors, 0, "fixture should parse cleanly");

    let map_err = ir
        .calls
        .iter()
        .find(|c| c.callee.contains("from_bytes(bytes).map_err"))
        .expect("chained map_err call");
    assert_eq!(map_err.callee_name, "map_err");
    assert_eq!(
        map_err.receiver.as_deref(),
        Some("ironoak_grammar::OwnedGrammar::from_bytes(bytes)")
    );

    let baz = ir
        .calls
        .iter()
        .find(|c| c.callee_name == "baz")
        .expect("mid-path turbofish baz call");
    assert_eq!(baz.receiver.as_deref(), Some("foo::bar"));

    let e_call = ir
        .calls
        .iter()
        .find(|c| c.callee.contains("a.b(c::d).e"))
        .expect("chained e call");
    assert_eq!(e_call.callee_name, "e");
    assert_eq!(e_call.receiver.as_deref(), Some("a.b(c::d)"));
}

#[test]
fn cfg_lowers_tail_match_and_branches_inside_loops() {
    use ironoak_ir::{BlockKind, WorkspaceIr, eval_dsl};

    let src = r#"
fn tail_match(x: i32) -> i32 {
    match x {
        -1 => return -1,
        _ => {}
    }

    match x {
        0 => 1,
        1 => {
            if x > 0 { 2 } else { 3 }
        }
        2 => 4,
        _ => 5,
    }
}

fn loop_with_return(items: &[i32]) -> i32 {
    for &item in items {
        if item > 10 {
            return item;
        }
    }
    0
}
"#;
    let ir = lower_source(FileId(0), "src/cfg_test.rs", "rust", src).unwrap();
    assert_eq!(ir.parse_errors, 0, "fixture should parse cleanly");

    let tail_sym = ir
        .symbols
        .iter()
        .find(|s| s.name == "tail_match")
        .expect("tail_match symbol");
    let tail_cfg = ir
        .cfgs
        .iter()
        .find(|c| c.symbol == tail_sym.id)
        .expect("tail_match cfg");
    assert!(
        tail_cfg.blocks.len() >= 5,
        "expected tail match to lower into >=5 blocks, got {}",
        tail_cfg.blocks.len()
    );

    let loop_sym = ir
        .symbols
        .iter()
        .find(|s| s.name == "loop_with_return")
        .expect("loop_with_return symbol");
    let loop_cfg = ir
        .cfgs
        .iter()
        .find(|c| c.symbol == loop_sym.id)
        .expect("loop_with_return cfg");
    assert!(
        loop_cfg
            .blocks
            .iter()
            .any(|b| b.kind == BlockKind::LoopHeader),
        "expected LoopHeader block"
    );
    assert!(
        loop_cfg.blocks.iter().any(|b| b.kind == BlockKind::Branch),
        "expected Branch block inside loop body"
    );
    assert!(
        loop_cfg.blocks.iter().any(|b| b.kind == BlockKind::Return),
        "expected Return block inside loop body"
    );

    let ws = WorkspaceIr::new(vec![ir]);
    let res = eval_dsl(
        &ws,
        r#"query q: match symbol where name == "tail_match" select cfg_blocks, cyclomatic"#,
    )
    .unwrap();
    assert_eq!(res[0].matches.len(), 1);
    let fields: std::collections::HashMap<&str, &str> = res[0].matches[0]
        .fields
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert!(
        fields["cfg_blocks"].parse::<usize>().unwrap() >= 5,
        "unexpected cfg_blocks: {fields:?}"
    );
    assert!(
        fields["cyclomatic"].parse::<usize>().unwrap() >= 3,
        "unexpected cyclomatic: {fields:?}"
    );
}

#[test]
fn split_callee_handles_quoted_delimiters_and_parenthesized_field_calls() {
    let src = r#"
struct Holder {
    cb: fn(usize) -> usize,
}

impl Holder {
    fn run(&self, s: &str, xs: &[char]) {
        let _ = "(".repeat(3);
        let _ = s.find(['<', '[', '(']).unwrap_or(0);
        let _ = xs.iter().position(|&c| c == '(').and_then(|i| Some(i));
        let _ = (self.cb)(1);
    }
}
"#;
    let ir = lower_source(FileId(0), "src/quotes.rs", "rust", src).unwrap();
    assert_eq!(ir.parse_errors, 0, "fixture should parse cleanly");

    for (needle, expected_name, expected_recv) in [
        ("repeat", "repeat", Some("\"(\"")),
        ("unwrap_or", "unwrap_or", Some("s.find(['<', '[', '('])")),
        (
            "and_then",
            "and_then",
            Some("xs.iter().position(|&c| c == '(')"),
        ),
        ("(self.cb)", "cb", Some("self")),
    ] {
        let call = ir
            .calls
            .iter()
            .find(|c| c.callee.contains(needle))
            .unwrap_or_else(|| panic!("missing call containing `{needle}` in {:?}", ir.calls));
        assert_eq!(
            call.callee_name, expected_name,
            "bad callee_name for `{}`",
            call.callee
        );
        assert_eq!(
            call.receiver.as_deref(),
            expected_recv,
            "bad receiver for `{}`",
            call.callee
        );
    }
}

#[test]
fn dsl_exposes_resolved_call_and_import_targets_and_caller_counts() {
    use ironoak_ir::{WorkspaceIr, eval_dsl};

    let helper = lower_source(
        FileId(0),
        "src/helper.rs",
        "rust",
        r#"
pub fn compute(x: i32) -> i32 {
    x * 2
}
"#,
    )
    .unwrap();
    let main = lower_source(
        FileId(1),
        "src/main.rs",
        "rust",
        r#"
use crate::helper::compute;
use std::collections::HashMap;

fn entry(n: i32) -> i32 {
    let _m = HashMap::new();
    compute(n)
}
"#,
    )
    .unwrap();
    let ws = WorkspaceIr::new(vec![helper, main]);

    let calls = eval_dsl(
        &ws,
        r#"query c: match call select callee_name, target_kind, target_symbol, target_file, target_module, target_count"#,
    )
    .unwrap();
    let call_map: std::collections::HashMap<&str, std::collections::HashMap<&str, &str>> = calls[0]
        .matches
        .iter()
        .map(|m| {
            let fm: std::collections::HashMap<&str, &str> = m
                .fields
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            (fm["callee_name"], fm)
        })
        .collect();
    let comp = &call_map["compute"];
    assert_eq!(comp["target_kind"], "internal");
    assert_eq!(comp["target_symbol"], "compute");
    assert_eq!(comp["target_file"], "src/helper.rs");
    assert_eq!(comp["target_count"], "1");
    let hm_new = &call_map["new"];
    assert_eq!(hm_new["target_kind"], "external");
    assert_eq!(hm_new["target_module"], "std::collections::HashMap");
    assert_eq!(hm_new["target_count"], "0");

    let imports = eval_dsl(
        &ws,
        r#"query i: match import select module, target_kind, target_count"#,
    )
    .unwrap();
    let imp_map: std::collections::HashMap<&str, std::collections::HashMap<&str, &str>> = imports
        [0]
    .matches
    .iter()
    .map(|m| {
        let fm: std::collections::HashMap<&str, &str> = m
            .fields
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        (fm["module"], fm)
    })
    .collect();
    assert_eq!(imp_map["crate::helper::compute"]["target_kind"], "internal");
    assert_eq!(imp_map["crate::helper::compute"]["target_count"], "1");
    assert_eq!(
        imp_map["std::collections::HashMap"]["target_kind"],
        "external"
    );
    assert_eq!(imp_map["std::collections::HashMap"]["target_count"], "0");

    let syms = eval_dsl(
        &ws,
        r#"query s: match symbol where name == "compute" select name, resolved_callers"#,
    )
    .unwrap();
    assert_eq!(syms[0].matches.len(), 1);
    let callers_field = syms[0].matches[0]
        .fields
        .iter()
        .find(|(k, _)| k == "resolved_callers")
        .unwrap();
    assert_eq!(callers_field.1, "1");
}

#[test]
fn rust_struct_fields_extract_parent_and_return_type() {
    let src = r#"
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub declared_type: Option<String>,
}
"#;
    let ir = lower_source(FileId(0), "src/model.rs", "rust", src).unwrap();
    assert_eq!(ir.parse_errors, 0);

    let parent = ir
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Struct && s.name == "Symbol")
        .expect("Symbol struct");
    let fields: Vec<(&str, &str)> = ir
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Field && s.parent == Some(parent.id))
        .map(|s| (s.name.as_str(), s.return_type.as_deref().unwrap_or("")))
        .collect();
    assert_eq!(
        fields,
        vec![
            ("name", "String"),
            ("kind", "SymbolKind"),
            ("declared_type", "Option<String>"),
        ]
    );
}
