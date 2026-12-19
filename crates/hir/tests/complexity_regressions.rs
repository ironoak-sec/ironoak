//! Regression tests verifying O(N) scaling and bounded recursion across
//! `ironoak-hir` frontends (`universal`, `flat`, and `unescape`).

use ironoak::{Language, Limits, Parser};
use ironoak_hir::unescape::unescape_string;
use ironoak_hir::{BinOp, HirExpr, HirLiteral, HirStmt, lower_to_hir};

fn parse_lower(lang: &'static str, src: &str) -> ironoak_hir::HirFile {
    let language = Language::by_name(lang).expect("supported language");
    let mut parser = Parser::new(language);
    let tree = parser.parse(src).expect("parse succeeds");
    lower_to_hir(lang, &tree, src)
}

fn contains_raw_expr(e: &HirExpr) -> bool {
    let mut stack = vec![e];
    while let Some(cur) = stack.pop() {
        match cur {
            HirExpr::Raw { .. } => return true,
            HirExpr::Binary { left, right, .. } => {
                stack.push(left);
                stack.push(right);
            }
            HirExpr::Unary { operand, .. }
            | HirExpr::Cast { expr: operand, .. }
            | HirExpr::AddressOf { expr: operand, .. }
            | HirExpr::Deref { expr: operand, .. }
            | HirExpr::Delete { expr: operand, .. }
            | HirExpr::Await { expr: operand, .. }
            | HirExpr::Field { base: operand, .. } => stack.push(operand),
            HirExpr::Index { base, index, .. } => {
                stack.push(base);
                stack.push(index);
            }
            HirExpr::Range { start, end, .. } => {
                if let Some(s) = start {
                    stack.push(s);
                }
                if let Some(e) = end {
                    stack.push(e);
                }
            }
            HirExpr::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                stack.push(cond);
                stack.push(then_expr);
                stack.push(else_expr);
            }
            HirExpr::Call { callee, args, .. } => {
                stack.push(callee);
                for a in args {
                    stack.push(&a.value);
                }
            }
            HirExpr::List { elements, .. }
            | HirExpr::Comma {
                exprs: elements, ..
            } => {
                for el in elements {
                    stack.push(el);
                }
            }
            HirExpr::Map { entries, .. } => {
                for (k, v) in entries {
                    if let Some(k) = k {
                        stack.push(k);
                    }
                    stack.push(v);
                }
            }
            _ => {}
        }
    }
    false
}

#[test]
fn ruby_many_params_dedup_preserves_order() {
    let mut params = Vec::new();
    for i in 0..400 {
        params.push(format!("p{i}"));
    }
    // Append duplicates that must be skipped without changing insertion order.
    params.push("p0".into());
    params.push("p199".into());
    params.push("p399".into());
    let src = format!("def wide({})\n  p0\nend\n", params.join(", "));
    let hir = parse_lower("ruby", &src);
    assert_eq!(hir.functions.len(), 1);
    let names: Vec<&str> = hir.functions[0]
        .params
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    let expected: Vec<String> = (0..400).map(|i| format!("p{i}")).collect();
    assert_eq!(
        names,
        expected.iter().map(String::as_str).collect::<Vec<_>>()
    );
}

#[test]
fn flat_long_binary_chain_is_linear_and_zero_raw() {
    let terms: Vec<String> = (0..350).map(|i| format!("x{i}")).collect();
    let expr = terms.join(" + ");
    let src = format!("fun sum(): Int {{\n  return {expr}\n}}\n");
    let hir = parse_lower("kotlin", &src);
    assert_eq!(hir.functions.len(), 1);
    let Some(HirStmt::Return { value: Some(e), .. }) = hir.functions[0].body.first() else {
        panic!("expected return stmt in kotlin fn");
    };
    assert!(
        !contains_raw_expr(e),
        "long flat binary chain must not leak HirExpr::Raw"
    );
    // Verify left-associative binary tree of 349 `+` operators.
    let mut cur = e;
    let mut count = 0usize;
    while let HirExpr::Binary {
        op: BinOp::Add,
        left,
        ..
    } = cur
    {
        count += 1;
        cur = left;
    }
    assert_eq!(count, 349);
}

#[test]
fn flat_binary_precedence_and_unary_ops_preserved() {
    let src = "fun f(): Bool {\n  return a || b && c == d + e * -f\n}\n";
    let hir = parse_lower("kotlin", src);
    let Some(HirStmt::Return { value: Some(e), .. }) = hir.functions[0].body.first() else {
        panic!("expected return stmt");
    };
    assert!(matches!(e, HirExpr::Binary { op: BinOp::Or, .. }));
    if let HirExpr::Binary { right, .. } = e {
        assert!(matches!(
            right.as_ref(),
            HirExpr::Binary { op: BinOp::And, .. }
        ));
    }
}

#[test]
fn java_many_interfaces_dedup_preserves_order() {
    let mut bases: Vec<String> = (0..250).map(|i| format!("Iface{i}")).collect();
    bases.push("Iface0".into());
    bases.push("Iface125".into());
    let src = format!("public class Wide implements {} {{}}\n", bases.join(", "));
    let hir = parse_lower("java", &src);
    assert_eq!(hir.classes.len(), 1);
    let expected: Vec<String> = (0..250).map(|i| format!("Iface{i}")).collect();
    assert_eq!(hir.classes[0].bases, expected);
}

#[test]
fn c_const_macros_handle_deep_parens_long_chains_and_adversarial_input() {
    let opens = "(".repeat(60);
    let closes = ")".repeat(60);
    let long_sum = vec!["1"; 250].join(" + ");
    // Previously triggered exponential backtracking in recursive split_once.
    let adversarial = format!("{}+bad", vec!["1+1*1"; 25].join("+"));
    let src = format!(
        "#define DEEP {opens}64{closes}\n\
         #define CHAIN {long_sum}\n\
         #define MASK ((1 << 10) - 1)\n\
         #define PREC (1 + 2 * 3)\n\
         #define NEG (-1)\n\
         #define ADV {adversarial}\n"
    );
    let hir = parse_lower("c", &src);
    let find = |name: &str| {
        hir.consts
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(find("DEEP"), Some(HirLiteral::Int(64)));
    assert_eq!(find("CHAIN"), Some(HirLiteral::Int(250)));
    assert_eq!(find("MASK"), Some(HirLiteral::Int(1023)));
    assert_eq!(find("PREC"), Some(HirLiteral::Int(7)));
    assert_eq!(find("NEG"), Some(HirLiteral::Int(-1)));
    assert_eq!(find("ADV"), None);
}

#[test]
fn php_nested_array_literal_does_not_misclassify_inner_map() {
    let src = "<?php\n$a = [[1 => 2]];\n";
    let hir = parse_lower("php", src);
    let Some(HirStmt::Assign { value, .. }) = hir.top_stmts.first() else {
        panic!("expected assignment");
    };
    match value {
        HirExpr::List { elements, .. } => {
            assert_eq!(elements.len(), 1);
            assert!(
                matches!(elements[0], HirExpr::Map { .. }),
                "inner array with `=>` should be Map inside outer List, got {:?}",
                elements[0]
            );
        }
        other => panic!("expected outer List, got {other:?}"),
    }
}

#[test]
fn php_deeply_nested_empty_arrays_complete_cleanly() {
    let depth = 80;
    let src = format!("<?php\n$a = {}{};\n", "[".repeat(depth), "]".repeat(depth));
    let hir = parse_lower("php", &src);
    assert!(!hir.top_stmts.is_empty());
}

#[test]
fn bash_long_elif_chain_does_not_overflow_stack() {
    let mut src = String::from("if [ \"$x\" = \"0\" ]; then\n  echo 0\n");
    for i in 1..180 {
        src.push_str(&format!("elif [ \"$x\" = \"{i}\" ]; then\n  echo {i}\n"));
    }
    src.push_str("else\n  echo end\nfi\n");
    let hir = parse_lower("bash", &src);
    assert!(!hir.top_stmts.is_empty());
    let mut cur = hir.top_stmts.first();
    let mut branches = 0usize;
    while let Some(HirStmt::If { else_body, .. }) = cur {
        branches += 1;
        cur = else_body.first();
    }
    assert_eq!(branches, 180);
}

#[test]
fn deeply_nested_with_and_parens_are_bounded() {
    let limits = Limits {
        nodes: 262_144,
        stack: 65_536,
        tokens: 262_144,
    };
    let mut py = String::new();
    for i in 0..160 {
        py.push_str(&"    ".repeat(i));
        py.push_str("with ctx():\n");
    }
    py.push_str(&"    ".repeat(160));
    py.push_str("pass\n");
    let mut py_parser = Parser::with_limits(Language::by_name("python").unwrap(), limits);
    if let Ok(tree) = py_parser.parse(&py) {
        let _ = lower_to_hir("python", &tree, &py);
    }

    let js = format!("const x = {}1{};\n", "(".repeat(160), ")".repeat(160));
    let mut js_parser = Parser::with_limits(Language::by_name("javascript").unwrap(), limits);
    if let Ok(tree) = js_parser.parse(&js) {
        let _ = lower_to_hir("javascript", &tree, &js);
    }

    let kt = format!("val x = {}1{}\n", "(".repeat(160), ")".repeat(160));
    let mut kt_parser = Parser::with_limits(Language::by_name("kotlin").unwrap(), limits);
    if let Ok(tree) = kt_parser.parse(&kt) {
        let _ = lower_to_hir("kotlin", &tree, &kt);
    }
}

#[test]
fn large_statement_lists_across_frontends() {
    let mut py = String::from("def big(x):\n");
    let mut kt = String::from("fun big(x: Int) {\n");
    for i in 0..500 {
        py.push_str(&format!("    v{i} = x + {i}\n"));
        kt.push_str(&format!("  val v{i} = x + {i}\n"));
    }
    kt.push_str("}\n");

    let py_hir = parse_lower("python", &py);
    assert_eq!(py_hir.functions[0].body.len(), 500);
    let kt_hir = parse_lower("kotlin", &kt);
    assert_eq!(kt_hir.functions[0].body.len(), 500);
}

#[test]
fn unescape_long_raw_string_delimiter_is_linear() {
    let hashes = "#".repeat(2000);
    let near_miss = format!("\"{}x", "#".repeat(1999));
    let body = near_miss.repeat(40);
    let raw = format!("r{hashes}\"{body}\"{hashes}");
    let out = unescape_string("rust", &raw).expect("valid raw string");
    assert_eq!(out, body);

    let early_close = format!("r{hashes}\"ok\"{hashes}trailing\"{hashes}");
    assert_eq!(unescape_string("rust", &early_close), None);
}
