use ironoak::{Language, Parser};

fn assert_clean(lang: &str, name: &str, source: &str) {
    let language = Language::by_name(lang).unwrap_or_else(|| panic!("unknown language {lang}"));
    let mut parser = Parser::new(language);
    let tree = parser
        .parse(source)
        .unwrap_or_else(|err| panic!("{lang}/{name}: runtime error {err:?}"));
    assert!(
        !tree.root().has_error(),
        "{lang}/{name}: expected clean parse, got syntax error in:\n{source}"
    );
}

#[test]
fn block_comment_banner_stars_do_not_swallow_code() {
    let cases = [
        ("php", "<?php /** banner **/ $x = 1; /** ok */\n"),
        ("java", "class A { /** banner **/ int x = 1; /** ok */ }\n"),
        ("rust", "/** banner **/ fn f() -> i32 { 1 }\n"),
        ("hcl", "/** banner **/ resource \"a\" \"b\" { x = 1 }\n"),
    ];
    for (lang, src) in cases {
        assert_clean(lang, "banner_block_comment", src);
    }
}

#[test]
fn python_parenthesized_with_items() {
    assert_clean("python", "paren_with", "with (a, b as c, d,):\n    pass\n");
}

#[test]
fn hcl_for_object_multiline_in() {
    assert_clean(
        "hcl",
        "for_object_newline",
        "locals {\n  m = {\n    for k, v in\n    var.items : k => v\n  }\n}\n",
    );
}

#[test]
fn bash_case_assignment_pattern_and_bang_rhs() {
    assert_clean(
        "bash",
        "case_assignment_and_bang",
        "case \"$x\" in\n  ID=*|NAME=*) echo ok ;;\nesac\nif [[ $a == ! ]]; then echo ok; fi\n",
    );
}

#[test]
fn java_cast_lambda_module_ident_and_annotated_generic_method() {
    assert_clean(
        "java",
        "framework_constructs",
        "class A {\n  void f() {\n    var r = (Runnable) () -> {};\n    int module = 1;\n    int open = module + 1;\n  }\n  public <T> @Nullable T get(T x) { return x; }\n}\n",
    );
}

#[test]
fn rust_framework_constructs() {
    assert_clean(
        "rust",
        "axum_serde_ripgrep",
        r#"
fn f() {
    mod inner { pub fn g() {} }
    let x = &&1;
    let y = &&mut 2;
    let r = ..&&x;
    let s = S { a: { 1 } };
    let v = if true { 1 } else { 2 }.to_string();
}
macro_rules! m {
    ($($a:ident)::+ | $($b:ident)=>*) => {};
}
"#,
    );
}

#[test]
fn typescript_and_javascript_framework_constructs() {
    assert_clean(
        "javascript",
        "asi_else_and_new_target",
        "function f() {\n  if (a)\n    return 1\n  else\n    return new.target\n}\nasync function g(xs) {\n  for await (obj.prop of xs) {}\n}\n",
    );
    assert_clean(
        "typescript",
        "trpc_hono_zod",
        r#"
export type * as ns from "./a";
export { type as default } from "./a";
interface I { readonly 1: number; readonly async: boolean; readonly(): void; }
class C {
  [key: string]: unknown;
  get ["x"]() { return 1; }
  set [sym](v: number) {}
  async [sym]() {}
  from() {}
  of() {}
}
const K = class<T> extends (Base as any) {};
const inst = new class { x = 1 }();
function use() { const is = true; const async = 1; const x = readonly; return is ? x : async; }
"#,
    );
}

#[test]
fn c_and_cpp_framework_constructs() {
    assert_clean(
        "c",
        "preproc_warning_line_and_init_include",
        "#warning \"deprecated\"\n#line 1 \"lexer.c\"\nstatic const int table[] = {\n#include \"items.h\"\n};\n",
    );
    assert_clean(
        "cpp",
        "fmt_and_leveldb",
        r#"
#warning "compat"
#line 10 "core.h"
enum class align { none };
enum class state { start, align };
enum class type { a };
struct Base {
  virtual ~Base() noexcept override = default;
};
template <typename Allocator>
class Wrapper : public Allocator {
  using typename Allocator::value_type;
  using grow_fun = void (*)(int& x);
  using parse_fun = auto (*)(int&) -> const char*;
  static auto map(volatile void*) -> const void*;
  static auto map(const volatile void*) -> const void*;
  constexpr FMT_INLINE Wrapper() : Allocator() {}
  FMT_NORETURN FMT_CONSTEXPR void fail(const char* m) {}
};
template <typename T, FMT_ENABLE_IF(!std::is_void<typename std::remove_pointer<T>::type>::value)>
FMT_VISIBILITY("hidden")
FMT_CONSTEXPR auto invoke() -> int {
  auto v = ns::state::align;
  return sizeof(v) + noexcept(v);
}
FMT_TYPE_CONSTANT(const void*, pointer_type);
"#,
    );
}

#[test]
fn csharp_sql_and_asm_framework_constructs() {
    assert_clean(
        "csharp",
        "nbsp_whitespace",
        "\u{00a0}\u{00a0}public class JContainer {}\n",
    );
    assert_clean(
        "sql",
        "alter_tilde_blob_collate_cast",
        "ALTER TABLE users RENAME TO people;\nALTER TABLE people RENAME COLUMN a TO b;\nALTER TABLE people DROP COLUMN IF EXISTS b;\nSELECT 1 + ~(~2 * 3), X'01AF', a COLLATE NOCASE, amount :: FLOAT FROM people;\n",
    );
    assert_clean(
        "asm",
        "nested_macro_invocation",
        "\tFFI_HIDDEN(CNAME(ffi_call_SYSV))\n\tcfi_def_cfa($17, 32)\n",
    );
}
