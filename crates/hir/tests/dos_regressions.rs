//! Adversarial DoS, OOM, quadratic-scaling, panic, and non-termination
//! regression tests across `ironoak-hir` (`types`, `unescape`, `flat`, `universal`).

use std::time::{Duration, Instant};

use ironoak::{Language, Limits, Parser};
use ironoak_hir::unescape::{parse_regex_literal, unescape_string};
use ironoak_hir::{HirExpr, HirLiteral, HirStmt, HirTypeKind, lower_to_hir, parse_type};

const MAX_TEST_TIME: Duration = Duration::from_secs(5);

fn parse_lower(lang: &'static str, src: &str) -> ironoak_hir::HirFile {
    let language = Language::by_name(lang).expect("supported language");
    let limits = Limits {
        nodes: 262_144,
        stack: 65_536,
        tokens: 262_144,
    };
    let mut parser = Parser::with_limits(language, limits);
    let tree = parser.parse(src).expect("parse succeeds");
    lower_to_hir(lang, &tree, src)
}

#[test]
fn parse_type_adversarial_nested_and_repeated_brackets_are_linear_and_bounded() {
    let start = Instant::now();

    // Previously O(N^2) due to `rfind('[')` re-scanning trailing `]`s.
    let nested = format!("int{}{}", "[".repeat(10_000), "]".repeat(10_000));
    let ty_nested = parse_type("c", &nested);
    assert!(ty_nested.array_dims.len() <= 256);

    // Repeated empty brackets in C and Go: must stay O(N), cap `array_dims`, and preserve element kind.
    let c_many = format!("int{}", "[]".repeat(10_000));
    let ty_c = parse_type("c", &c_many);
    assert_eq!(ty_c.kind, HirTypeKind::SignedInt(32));
    assert_eq!(ty_c.array_dims.len(), 256);

    let go_many = format!("{}byte", "[]".repeat(10_000));
    let ty_go = parse_type("go", &go_many);
    assert_eq!(ty_go.kind, HirTypeKind::UnsignedInt(8));
    assert_eq!(ty_go.array_dims.len(), 256);

    // Verify outermost fixed array dimension is preserved when trailing dims exceed the cap.
    let mut c_indexed = String::from("int[42]");
    for i in 0..1_000 {
        c_indexed.push_str(&format!("[{i}]"));
    }
    let ty_idx = parse_type("c", &c_indexed);
    assert_eq!(ty_idx.array_dims.len(), 256);
    assert_eq!(ty_idx.fixed_array_len(), Some(42));

    // Repeated qualifiers, pointers, references, unions, angles, and spaces.
    let quals = format!("{}int", "const ".repeat(10_000));
    let ty_q = parse_type("c", &quals);
    assert!(ty_q.is_const);
    assert_eq!(ty_q.kind, HirTypeKind::SignedInt(32));

    let ptrs = format!("char{}", "*".repeat(10_000));
    let ty_p = parse_type("c", &ptrs);
    assert_eq!(ty_p.kind, HirTypeKind::Char);
    assert_eq!(ty_p.pointer_depth, u8::MAX);

    let refs = format!("{}u32", "&mut ".repeat(10_000));
    let ty_r = parse_type("rust", &refs);
    assert_eq!(ty_r.kind, HirTypeKind::UnsignedInt(32));
    assert!(ty_r.is_reference);
    assert!(ty_r.is_mutable_ref);

    let angles = format!("Vec{}{}", "<".repeat(10_000), ">".repeat(10_000));
    let _ = parse_type("rust", &angles);

    let union = format!("number{}", " | null".repeat(10_000));
    let ty_u = parse_type("typescript", &union);
    assert_eq!(ty_u.kind, HirTypeKind::Float(64));
    assert!(ty_u.is_nullable);

    let spaced = format!("unsigned{}long long", "   ".repeat(10_000));
    assert_eq!(parse_type("c", &spaced).kind, HirTypeKind::UnsignedInt(64));

    let huge_named = format!("foo{}", "   bar".repeat(10_000));
    assert_eq!(parse_type("c", &huge_named).kind, HirTypeKind::Named);

    let rust_huge_len = format!("[u8; {}]", "9".repeat(10_000));
    let ty_rl = parse_type("rust", &rust_huge_len);
    assert_eq!(ty_rl.kind, HirTypeKind::UnsignedInt(8));
    assert_eq!(ty_rl.array_dims, vec![None]);

    assert!(
        start.elapsed() < MAX_TEST_TIME,
        "parse_type adversarial inputs took too long: {:?}",
        start.elapsed()
    );
}

#[test]
fn unescape_and_regex_adversarial_inputs_terminate_without_oom() {
    let start = Instant::now();

    // Unclosed giant raw delimiters must reject without allocating closing delimiters.
    let rust_unclosed = format!("r{}\"", "#".repeat(100_000));
    assert_eq!(unescape_string("rust", &rust_unclosed), None);

    let swift_unclosed = format!("{} \"\"\"abc", "#".repeat(100_000));
    assert_eq!(unescape_string("swift", &swift_unclosed), None);

    let swift_unclosed_tight = format!("{}\"\"\"abc", "#".repeat(100_000));
    assert_eq!(unescape_string("swift", &swift_unclosed_tight), None);

    let cpp_unclosed = format!("R\"{}(abc", "d".repeat(100_000));
    assert_eq!(unescape_string("cpp", &cpp_unclosed), None);

    let csharp_unclosed = format!("@\"{}", "a".repeat(100_000));
    assert_eq!(unescape_string("csharp", &csharp_unclosed), None);

    // Valid giant raw string uses O(1)-space Two-Way search.
    let hashes = "#".repeat(50_000);
    let rust_valid = format!("r{hashes}\"ok\"{hashes}");
    assert_eq!(unescape_string("rust", &rust_valid).as_deref(), Some("ok"));

    // Pathological `\u{...}` escapes must not grow an unbounded hex buffer.
    let u_overflow = format!("\"\\u{{{}}}\"", "1".repeat(100_000));
    assert_eq!(unescape_string("rust", &u_overflow).as_deref(), Some(""));

    let u_leading_zeros = format!("\"\\u{{{}41}}\"", "0".repeat(100_000));
    assert_eq!(
        unescape_string("rust", &u_leading_zeros).as_deref(),
        Some("A")
    );

    let u_zero = "\"\\u{0}\"";
    assert_eq!(unescape_string("rust", u_zero).as_deref(), Some("\0"));

    // Adversarial regex literals.
    let php_deep = format!("({}{})i", "(".repeat(50_000), ")".repeat(50_000));
    let parsed_php = parse_regex_literal("php", &php_deep);
    assert!(parsed_php.is_some());

    let js_escapes = format!("/{}/g", "\\/".repeat(25_000));
    assert!(parse_regex_literal("javascript", &js_escapes).is_some());

    let js_unclosed = format!("/[{}", "a".repeat(50_000));
    assert_eq!(parse_regex_literal("javascript", &js_unclosed), None);

    assert!(
        start.elapsed() < MAX_TEST_TIME,
        "unescape/regex adversarial inputs took too long: {:?}",
        start.elapsed()
    );
}

#[test]
fn universal_csharp_interp_dotted_chains_are_linear() {
    let start = Instant::now();

    // Previously O(N^2) CPU & allocation in `parse_mini_expr` because `$` kept `maybe_lit = true`.
    let dollar_chain = format!("$a{}", ".b".repeat(8_000));
    let quoted_nonlit_chain = format!("\"a{}", ".b".repeat(8_000));
    let repeated_quoted_chain = format!("\"a\"{}", ".\"b\"".repeat(5_000));
    let src = format!(
        "class C {{ string F() {{ return $\"{{{dollar_chain}}}{{{quoted_nonlit_chain}}}{{{repeated_quoted_chain}}}\"; }} }}"
    );
    let hir = parse_lower("csharp", &src);
    assert_eq!(hir.classes.len(), 1);
    assert!(
        start.elapsed() < MAX_TEST_TIME,
        "csharp dotted interpolation took too long: {:?}",
        start.elapsed()
    );
}

#[test]
fn universal_const_macro_many_parens_and_unaries_are_linear() {
    let start = Instant::now();

    let opens = "(".repeat(10_000);
    let closes = ")".repeat(10_000);
    let negs = "-".repeat(10_000);
    let ident = format!("a{}", "_b".repeat(10_000));
    let src = format!(
        "#define BIG_PARENS {opens}42{closes}\n\
         #define BIG_NEG {negs}1\n\
         #define HUGE_IDENT {ident}\n"
    );
    let hir = parse_lower("c", &src);
    let find = |name: &str| {
        hir.consts
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(find("BIG_PARENS"), Some(HirLiteral::Int(42)));
    assert_eq!(find("BIG_NEG"), Some(HirLiteral::Int(1)));
    assert!(
        start.elapsed() < MAX_TEST_TIME,
        "const macro adversarial inputs took too long: {:?}",
        start.elapsed()
    );
}

#[test]
fn flat_kotlin_string_with_dollar_and_multibyte_tail_does_not_panic() {
    // Error-recovery or truncated string ending in multibyte UTF-8 must not slice mid-codepoint.
    let src = "fun f(): String {\n  val s = \"$é\n  return s\n}\n";
    let language = Language::by_name("kotlin").expect("kotlin supported");
    let mut parser = Parser::new(language);
    if let Ok(tree) = parser.parse(src) {
        let _ = lower_to_hir("kotlin", &tree, src);
    }

    // Valid dollar interpolation with multibyte UTF-8 still lowers cleanly.
    let valid = "fun g(x: String): String {\n  return \"héllo $x wörld\"\n}\n";
    let hir = parse_lower("kotlin", valid);
    assert_eq!(hir.functions.len(), 1);
    let Some(HirStmt::Return {
        value: Some(HirExpr::Template { parts, .. }),
        ..
    }) = hir.functions[0].body.first()
    else {
        panic!("expected kotlin template return");
    };
    assert!(parts.len() >= 2);
}

#[test]
fn flat_giant_inputs_and_many_dollar_interpolations_terminate_quickly() {
    let start = Instant::now();

    let dollars = "$x".repeat(5_000);
    let mut kt = format!("import a.b.c\nval s = \"{dollars}\"\n");
    for i in 0..1_000 {
        kt.push_str(&format!(
            "public fun f{i}(a: Int): Int {{ return a + {i} }}\n"
        ));
    }
    let hir = parse_lower("kotlin", &kt);
    assert_eq!(hir.functions.len(), 1_000);
    assert_eq!(hir.imports.len(), 1);

    let mut mods = String::new();
    for _ in 0..2_000 {
        mods.push_str("public ");
    }
    mods.push_str("fun tail() {}\n");
    let hir_mods = parse_lower("kotlin", &mods);
    assert_eq!(hir_mods.functions.len(), 1);

    assert!(
        start.elapsed() < MAX_TEST_TIME,
        "flat giant inputs took too long: {:?}",
        start.elapsed()
    );
}
