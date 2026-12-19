use ironoak::{Edit, Language, Parser, Tree};

fn parse_ts(src: &str) -> Tree<'_> {
    Parser::new(Language::typescript()).parse(src).unwrap()
}

fn parse_js(src: &str) -> Tree<'_> {
    Parser::new(Language::javascript()).parse(src).unwrap()
}

fn assert_ts_ok(src: &str) -> Tree<'_> {
    let tree = parse_ts(src);
    assert!(
        !tree.root().has_error(),
        "expected valid TypeScript for {src:?}\nerrors={}\n{}",
        tree.statistics().errors,
        tree.sexp()
    );
    assert_eq!(tree.statistics().errors, 0, "for {src:?}");
    assert_eq!(tree.root().byte_range(), 0..src.len(), "for {src:?}");
    tree
}

fn assert_ts_err(src: &str) {
    let tree = parse_ts(src);
    assert!(
        tree.root().has_error(),
        "expected TypeScript parse error for {src:?}\n{}",
        tree.sexp()
    );
}

fn assert_js_ok(src: &str) -> Tree<'_> {
    let tree = parse_js(src);
    assert!(
        !tree.root().has_error(),
        "expected valid JavaScript for {src:?}\nerrors={}\n{}",
        tree.statistics().errors,
        tree.sexp()
    );
    assert_eq!(tree.statistics().errors, 0, "for {src:?}");
    assert_eq!(tree.root().byte_range(), 0..src.len(), "for {src:?}");
    tree
}

fn assert_js_err(src: &str) {
    let tree = parse_js(src);
    assert!(
        tree.root().has_error(),
        "expected JavaScript parse error for {src:?}\n{}",
        tree.sexp()
    );
}

fn assert_has_node(tree: &Tree, kind: &str, text: &str) {
    let found = tree
        .query_kind(kind)
        .any(|node| node.text() == text.as_bytes());
    assert!(found, "missing ({kind} {text:?}) in:\n{}", tree.sexp());
}

#[test]
fn computed_property_signatures_in_interfaces_and_object_types() {
    for src in [
        "interface I { readonly [SYM]: true; }\n",
        "interface I { readonly [K]?: V; }\n",
        "interface I { readonly [SYM]: true }\n",
        "interface I { readonly [K]?: V }\n",
        "interface I { [SYM](): void; }\n",
        "interface I { [SYM]?(): void; }\n",
        "interface I { [SYM]<T>(): T; }\n",
        "interface I { readonly [Symbol.toStringTag]: string; }\n",
        "type T = { readonly [SYM]: true; readonly [K]?: V; [SYM](): void };\n",
        "type T = { readonly [Symbol.iterator]?: () => Iterator<number> };\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "interface I { readonly [SYM](): void; }\n",
        "interface I { readonly [SYM]: ; }\n",
        "interface I { readonly [SYM]??: true; }\n",
        "interface I { [SYM]:; }\n",
        "interface I { readonly []: true; }\n",
    ] {
        assert_ts_err(invalid);
    }

    assert_js_err("interface I { readonly [SYM]: true; }\n");
}

#[test]
fn combined_type_parameter_modifiers() {
    for src in [
        "type F<const in out T> = T;\n",
        "type F<const in out T extends object = {}> = T;\n",
        "type F<const in T> = T;\n",
        "type F<const out T> = T;\n",
        "type F<in out T> = T;\n",
        "type F<const T> = T;\n",
        "type F<in T> = T;\n",
        "type F<out T> = T;\n",
        "interface Box<const in out T extends unknown> { value: T; }\n",
        "class Box<const in out T> { value!: T; }\n",
        "function id<const in out T>(x: T): T { return x; }\n",
        "const id = <const in out T>(x: T): T => x;\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "type F<const const T> = T;\n",
        "type F<in in T> = T;\n",
        "type F<out out T> = T;\n",
        "type F<out in T> = T;\n",
        "type F<in const T> = T;\n",
        "type F<out const T> = T;\n",
        "type F<in out const T> = T;\n",
        "type F<const in out T extends> = T;\n",
        "type F<const in out> = number;\n",
    ] {
        // `out` is a contextual identifier name, so `<const in out>` parses as param `out`
        // with modifiers `const in`; only missing type param name/constraint is malformed.
        if invalid == "type F<const in out> = number;\n" {
            assert_ts_ok(invalid);
        } else {
            assert_ts_err(invalid);
        }
    }

    assert_js_err("type F<const in out T> = T;\n");
}

#[test]
fn identifier_name_keywords_in_member_property_and_class_positions() {
    for src in [
        "const x = node.as;\n",
        "const x = node?.as;\n",
        "const o = { as: 1 };\n",
        "const o = { as };\n",
        "const o = { as() { return 1; } };\n",
        "const o = { throw: 1, return: 2, default: 3, delete: 4, static: 5, new: 6 };\n",
        "const o = { get as() { return 1; }, set as(v: number) {} };\n",
        "const x = new a.as();\n",
        "const { as: a, throw: t, default: d } = obj;\n",
        "const f = ({ as: a, throw: t }) => a + t;\n",
        "interface I { as: number; throw(): void; return(): void; new: string; }\n",
        "class C { throw() {} }\n",
        "class C { as() {} as: number; }\n",
        "class C { throw: number; return() {} if() {} else() {} while() {} for() {} }\n",
        "class C { const() {} let() {} var() {} function() {} class() {} new() {} }\n",
        "class C { true() {} false() {} null() {} default() {} delete() {} typeof() {} }\n",
        "class C { in() {} instanceof() {} extends() {} implements() {} interface() {} enum() {} }\n",
        "class C { static() {} static: number; }\n",
        "class C { public throw() {} static as() {} readonly default: string; }\n",
        "class C { throw }\n",
        "class C { as: number }\n",
        "class C { export<T>(x: T): T { return x; } }\n",
        "class C { static<T>(x: T): T { return x; } }\n",
    ] {
        assert_ts_ok(src);
    }

    for js_valid in [
        "const x = node.as;\n",
        "const x = node?.as;\n",
        "const o = { as: 1, throw: 2 };\n",
        "const o = { as };\n",
        "const o = { as() { return 1; } };\n",
        "const x = new a.as();\n",
        "class C { throw() {} return() {} static() {} as() {} new() {} }\n",
        "const f = ({ as: a, throw: t }) => a + t;\n",
    ] {
        assert_js_ok(js_valid);
    }

    // Statement/declaration keywords remain invalid outside IdentifierName positions.
    for invalid in [
        "class throw {}\n",
        "const throw = 1;\n",
        "function throw() {}\n",
        "const x = if;\n",
        "const x = a. ;\n",
        "const o = { throw };\n",
        "const o = { return };\n",
        "const o = { as: };\n",
    ] {
        assert_ts_err(invalid);
        assert_js_err(invalid);
    }
}

#[test]
fn angle_bracket_type_assertions_and_tsx_disambiguation() {
    for src in [
        "const x = <string>a;\n",
        "const x = (<any>a).b;\n",
        "const x = (<Foo>a)();\n",
        "const x = <Foo>{ a: 1 };\n",
        "const x = <const>[1, 2];\n",
        "const x = <const>{ a: 1 };\n",
        "const x = <const>'ok';\n",
        "foo(<string>a, <number>b);\n",
        "const x = <string>a + <number>b;\n",
        "const x = <number>a < b;\n",
        "const x = <Foo<Bar>>baz;\n",
        "const x = <Foo>a\nconst y = <Bar>b;\n",
        "const x = <string | number>a;\n",
        "const x = <any><unknown>a;\n",
        "const f = <T>(x: T) => <T>x;\n",
        // TSX elements remain intact.
        "const el = <div>hello</div>;\n",
        "const el = <div>{value}</div>;\n",
        "const el = <Comp a=\"1\"><Child /></Comp>;\n",
        "const el = <SelfClose prop={1} />;\n",
        "const el = <><div /></>;\n",
        "const el = <div>{items.map((x) => { const y = x; return <li>{y}</li>; })}</div>;\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "const x = <>a;\n",
        "const x = <string>;\n",
        "const x = <string> ;\n",
        "const x = <Foo<Bar>a;\n",
    ] {
        assert_ts_err(invalid);
    }

    for js_rejected in [
        "const x = <string>a;\n",
        "const x = <const>[1, 2];\n",
        "const x = <Foo>{ a: 1 };\n",
        "const x = <any><unknown>a;\n",
    ] {
        assert_js_err(js_rejected);
    }
}

#[test]
fn parenthesized_type_operator_operands_and_precedence() {
    let inter = assert_ts_ok("type T = (keyof X) & string;\n");
    assert_has_node(&inter, "parenthesized_type", "(keyof X)");
    assert_has_node(&inter, "keyof_type", "keyof X");

    let ro = assert_ts_ok("type T = readonly (keyof X)[];\n");
    assert_has_node(&ro, "parenthesized_type", "(keyof X)");
    assert_has_node(&ro, "keyof_type", "keyof X");

    for src in [
        "type T = (keyof X)[];\n",
        "type T = (keyof X)[K];\n",
        "type T = (keyof X) | number;\n",
        "type T = ((keyof X)) & string;\n",
        "type T = (keyof (A & B)) & string;\n",
        "type T = (keyof typeof obj) & string;\n",
        "type T = readonly (keyof typeof obj)[];\n",
        "type T = (typeof X) & string;\n",
        "type T = readonly (typeof X)[];\n",
        "type T = (void)[];\n",
        "type T = (\"a\")[];\n",
        "type T = (1)[];\n",
        "type T = (true)[];\n",
        "type T = (false)[];\n",
        "type T = (null)[];\n",
        "type T = (`a${T}`)[];\n",
        "type T = (unique symbol)[];\n",
        "type T = (unique symbol) & { __brand: true };\n",
        "type T = (number | string) & object;\n",
        "type T = (readonly A[]) & B;\n",
        "type T = readonly (readonly A[])[];\n",
        "type T = (A extends B ? C : D) & E;\n",
        "const x = y as (keyof X)[];\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "type T = (keyof) & string;\n",
        "type T = (keyof X & )[];\n",
        "type T = readonly (keyof X)[;\n",
        "type T = (keyof X) & ;\n",
        "type T = readonly (keyof);\n",
        "type T = (unique symbol & );\n",
        "type T = (unique 123);\n",
    ] {
        assert_ts_err(invalid);
    }
    // `unique` alone is a valid contextual type identifier.
    assert_ts_ok("type T = (unique);\n");

    assert_js_err("type T = (keyof X) & string;\n");
    assert_js_err("type T = readonly (keyof X)[];\n");
}

#[test]
fn generic_object_method_shorthands() {
    for src in [
        "const o = { race<T>(p: Promise<T>) {} };\n",
        "const o = { race<T extends object, U = T>(p: Promise<T>): Promise<U> { return p as any; } };\n",
        "const o = { async foo<T>(x: T): Promise<T> { return x; } };\n",
        "const o = { *gen<T>(x: T): Generator<T> { yield x; } };\n",
        "const o = { async *gen<T>(x: T): AsyncGenerator<T> { yield x; } };\n",
        "const o = { [SYM]<T>(x: T): T { return x; } };\n",
        "const o = { async [SYM]<T>(x: T): Promise<T> { return x; } };\n",
        "const o = { \"race\"<T>(x: T): T { return x; } };\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "const o = { get x<T>(): T {} };\n",
        "const o = { set x<T>(v: T) {} };\n",
        "const o = { race<>(p) {} };\n",
        "const o = { race<T extends>(p) {} };\n",
        "const o = { race<T>(p:) {} };\n",
    ] {
        assert_ts_err(invalid);
    }

    for js_rejected in [
        "const o = { race<T>(p) {} };\n",
        "const o = { async foo<T>(x) { return x; } };\n",
        "const o = { *gen<T>(x) { yield x; } };\n",
    ] {
        assert_js_err(js_rejected);
    }
}

#[test]
fn declare_class_fields_ts_only() {
    for src in [
        "class C { declare x: number; }\n",
        "class C { declare readonly x?: string; }\n",
        "class C { declare static x: number; }\n",
        "class C { public declare x: number; }\n",
        "class C { static declare readonly x?: number; }\n",
        "class C { declare protected readonly instance: TInstance; }\n",
        "class C { declare x; }\n",
        "class C { declare x?; }\n",
        "class C { declare [k]?: V; }\n",
        "class C { declare readonly [k]: V; }\n",
        "class C { declare type?: T; }\n",
        "class C { declare x: number }\n",
        "class C { @dec declare x?: number; }\n",
        "class C { @dec public declare readonly x?: string; }\n",
        "class C { declare throw: number; }\n",
        "class C { declare as: number; }\n",
        "class C { declare #priv: number; }\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "class C { declare x!: number; }\n",
        "class C { declare x: number = 1; }\n",
        "class C { declare x = 1; }\n",
        "class C { declare x:; }\n",
        "class C { declare readonly: T; }\n",
        "class C { declare protected readonly: T; }\n",
        "class C { declare instance T; }\n",
        "class C { declare [k]?:; }\n",
    ] {
        assert_ts_err(invalid);
    }

    for js_rejected in [
        "class C { declare x; }\n",
        "class C { declare x: number; }\n",
        "class C { declare readonly x?: string; }\n",
        "class C { declare static x: number; }\n",
        "class C { public declare x: number; }\n",
        "declare type X = number;\n",
    ] {
        assert_js_err(js_rejected);
    }
}

#[test]
fn interface_get_set_accessor_signatures_ts_only() {
    for src in [
        "interface I { get x(): number; set x(v: number); }\n",
        "interface I { get x(): number; set x(v: number) }\n",
        "interface I { get x(); set x(v); }\n",
        "type T = { get x(): number; set x(v: number); };\n",
        "interface I { get [SYM](): number; set [SYM](v: number); }\n",
        "interface I { get \"a\"(): number; set 0(v: string); }\n",
        "interface I { get default(): number; set as(v: string); }\n",
        "interface I { get(): number; set(v: number): void; get: string; set: boolean; }\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "interface I { get x(a: number): number; }\n",
        "interface I { set x(): void; }\n",
        "interface I { set x(v: number): void; }\n",
        "interface I { set x(a: number, b: number); }\n",
        "interface I { set x(v: number = 1); }\n",
        "interface I { get x<T>(): T; }\n",
        "interface I { set x<T>(v: T); }\n",
        "interface I { readonly get x(): number; }\n",
        "interface I { get x():; }\n",
        "interface I { set x(v:); }\n",
    ] {
        assert_ts_err(invalid);
    }

    assert_js_err("interface I { get x(): number; set x(v: number); }\n");
}

#[test]
fn template_interpolation_regex_vs_division_and_reparse() {
    let re = assert_ts_ok("const s = `${a.replace(/=/g, '')}`;\n");
    assert_has_node(&re, "regular_expression", "/=/g");

    let div = assert_ts_ok("const s = `${a / b / c}`;\n");
    assert!(
        div.query_kind("regular_expression").next().is_none(),
        "division inside template misparsed as regex:\n{}",
        div.sexp()
    );

    for src in [
        "const s = `${/=/g}`;\n",
        "const s = `${a /= b}`;\n",
        "const s = `${{ a: /=/g }}`;\n",
        "const s = `${(() => { return /=/g; })()}`;\n",
        "const s = `${a.replace(/foo/gi, '')}`;\n",
        "const s = `${a.replace(/^=/g, '')}`;\n",
        "const s = `${a.replace(/* c */ /=/g, '')}`;\n",
        "const s = `${`inner ${x.replace(/=/g, '')}`}`;\n",
        "const s = `${{ a: 1 }.a / 2}`;\n",
        "const s = `${a.replace(/[/=]/g, '')}`;\n",
    ] {
        assert_ts_ok(src);
        assert_js_ok(src);
    }

    let js_re = assert_js_ok("const s = `${a.replace(/=/g, '')}`;\n");
    assert_has_node(&js_re, "regular_expression", "/=/g");
    let js_div = assert_js_ok("const s = `${a / b / c}`;\n");
    assert!(js_div.query_kind("regular_expression").next().is_none());

    for invalid in [
        "const s = `${a.replace(/=/g, '')`;\n",
        "const s = `${a.replace(/=/g, ,)}`;\n",
        "const s = `${a / / }`;\n",
        "const s = `${a.replace(/unterminated}`;\n",
    ] {
        assert_ts_err(invalid);
        assert_js_err(invalid);
    }

    // Incremental reparse matches fresh parse across regex <-> division edits inside `${...}`.
    let before = "const s = `${a.replace(/=/g, '')}`;\n";
    let after = "const s = `${a.replace(/-/g, '')}`;\n";
    let idx = before.rfind('=').unwrap();
    let mut parser = Parser::new(Language::typescript());
    let _ = parser.parse(before).unwrap();
    let reparsed = parser
        .reparse(
            after,
            Edit {
                start_byte: idx as u32,
                old_end_byte: idx as u32 + 1,
                new_end_byte: idx as u32 + 1,
            },
        )
        .unwrap();
    let fresh = parse_ts(after);
    assert!(!reparsed.root().has_error());
    assert_eq!(reparsed.nodes(), fresh.nodes());
}

#[test]
fn multiline_binary_operators_and_throw_singleline_comment() {
    for src in [
        "const a = x >\n  y;\n",
        "const a = x >=\n  y;\n",
        "const a = x >>\n  1;\n",
        "const a = x >>>\n  1;\n",
        "const a = x /\n  y;\n",
        "if (a >\n  b) {}\n",
        "const a = x >\n  /** @type {number} */ (y);\n",
        "const a = [x >\n  y, x /\n  z];\n",
        "const a = (x >\n  y);\n",
        "throw /** @type {Error} */ (err).cause;\n",
        "function f() { return /* inline */ 1; }\n",
    ] {
        assert_js_ok(src);
        assert_ts_ok(src);
    }

    for invalid in [
        "const a = x >\n;\n",
        "const a = x >>\n;\n",
        "const a = x >>>\n;\n",
        "const a = x /\n;\n",
        "throw /* a\nb */ (err);\n",
    ] {
        assert_js_err(invalid);
        assert_ts_err(invalid);
    }
}

#[test]
fn new_parenthesized_member_targets() {
    for src in [
        "const s = new (a ?? b).C();\n",
        "const s = new (a ?? b)[k](1);\n",
        "function f() { return new /** @type {T} */ (a ?? b).C(1); }\n",
    ] {
        assert_js_ok(src);
        assert_ts_ok(src);
    }

    for invalid in [
        "const s = new (a ?? b.)(1);\n",
        "const s = new (a ?? b).;\n",
    ] {
        assert_js_err(invalid);
        assert_ts_err(invalid);
    }
}

#[test]
fn yield_expressions_in_parens_and_arrays() {
    for src in [
        "function* g() { return (yield* f()).map(x => x); }\n",
        "function* g() { return (yield* f()) ?? ''; }\n",
        "function* g() { return [yield* f()]; }\n",
        "function* g() { return (yield f()); }\n",
        "function* g() { return [yield f(), yield* h()]; }\n",
    ] {
        assert_js_ok(src);
        assert_ts_ok(src);
    }

    for invalid in [
        "function* g() { return (yield* ); }\n",
        "function* g() { return [yield* ]; }\n",
    ] {
        assert_js_err(invalid);
        assert_ts_err(invalid);
    }
}

#[test]
fn jsx_boolean_attributes_entities_and_switch_in_container() {
    for src in [
        "const x = <div aria-hidden className=\"a\" />;\n",
        "const x = <div aria-hidden className='a' />;\n",
        "const x = <div aria-hidden className={cls} />;\n",
        "const x = <span>&nbsp;</span>;\n",
        "const x = <code>&lt;form action=&#123;fn&#125;&gt;</code>;\n",
        "const x = (<div>{(() => { switch (s) {\n  case 'a': return <span />;\n} })()}</div>);\n",
        "export const serveStatic = <E extends Env = Env>(opts: E) => opts;\n",
        "export const handle = <E extends Env = Env, S extends Schema = {}>(e: E, s: S) => [e, s];\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "const x = <div aria-hidden className=\"a\";\n",
        "const x = <span>&nbsp;</span>\n  <div;\n",
        "export const f = <E extends Env = >(e: E) => e;\n",
    ] {
        assert_ts_err(invalid);
    }
}

#[test]
fn ts_mapped_type_assertions_decorators_readonly_and_heritage_calls() {
    for src in [
        "@Dec({ a: 1 })\nexport default class Foo {}\n",
        "const x = a as { [K in keyof T]: R };\n",
        "class A extends B.C<A>()('x', {}) {}\n",
        "import { readonly } from 'vue';\n",
        "import { readonly as ro } from 'vue';\n",
        "export function readonly<T>(x: T): T { return x; }\n",
    ] {
        assert_ts_ok(src);
    }

    for invalid in [
        "const x = a as { [K in ]: R };\n",
        "class A extends B.C<A>()( {}\n",
    ] {
        assert_ts_err(invalid);
    }
}

#[test]
fn contextual_keywords_as_async_readonly_in_js() {
    for src in [
        "const as = 1;\n",
        "var as = 1;\n",
        "const { as } = x;\n",
        "const f = (a, as, b) => as;\n",
        "const x = new a.as();\n",
        "function f({ a, readonly }) { return readonly; }\n",
        "function f({ readonly = 1 }) { return readonly; }\n",
        "async.series([1]);\n",
        "const r = [name, async.map(code)];\n",
    ] {
        assert_js_ok(src);
    }

    // `async.series` / `async.map` also valid in TS.
    assert_ts_ok("async.series([1]);\n");
    assert_ts_ok("const r = [name, async.map(code)];\n");

    // `as` remains a TS assertion operator and cannot be used as a plain variable name in TS.
    assert_ts_err("const as = 1;\n");
    assert_ts_err("var as = 1;\n");
}

#[test]
fn tsx_deeply_nested_callback_braces_in_jsx_attributes() {
    assert_ts_ok(concat!(
        "const App = () => {\n",
        "  return (\n",
        "    <div>\n",
        "      <button\n",
        "        onClick={() => {\n",
        "          run(() => {\n",
        "            wrap(() => {\n",
        "              setCount((c) => c + 1)\n",
        "            })\n",
        "          })\n",
        "        }}\n",
        "      >\n",
        "        {pending ? 'Pending...' : count}\n",
        "      </button>\n",
        "    </div>\n",
        "  )\n",
        "}\n",
    ));
    assert_ts_err(concat!(
        "const App = () => (\n",
        "  <button onClick={() => { run(() => { wrap(() => { setCount(1) }) }) }>\n",
        "    ok\n",
        "  </button>\n",
        ")\n",
    ));
}

#[test]
fn smart_wave_spec_fixes_and_negatives() {
    for src in [
        // 1. `readonly <reserved-kw>` in TS object/interface types
        "interface E { readonly import: { readonly default: string }; }\n",
        "let s: { readonly at: string; readonly for: string } | undefined;\n",
        "interface P { readonly private?: boolean; readonly class: string; }\n",
        "type L = { a: string\n  as?: string\n  b: number\n};\n",
        // 2. Arrow array destructuring defaults & rest patterns
        "const f = ([, login = '', url = '']) => ({ login, url });\n",
        "const g = ([a = 0, b = 0]) => a + b;\n",
        "const h = (...[code, lang]: [string, string]) => code;\n",
        // 3. `declare module` ambient function signature ASI before `}`
        "declare module 'm' { export function f(): void }\n",
        "declare module 'm' {\n  export function f<T>(x: T): Promise<T>\n}\n",
        // 4. Contextual `async` in logical/unary/arrow-param positions
        "if (generator && async) return 'async*';\n",
        "if (async || !ok) return false;\n",
        "const v = async ?? fallback;\n",
        "const w = (!async && ok);\n",
        "const p = (stmt, async) => async;\n",
        // 5. Template expression ASI inside arrow blocks without breaking multiline expressions
        "const x = `${(e: Event) => {\n  e.preventDefault()\n  this.f(a)\n}}`;\n",
        "const y = `${\n  a ? b : c\n}`;\n",
        "const z = `${\n  a\n  ? b\n  : c\n}`;\n",
        // 6. Computed property binding, parenthesized `new`, parenthesized typeof index,
        //    constructor_type assertion target, class_expression `as` in arrow body, leading `|` conditional
        "const { ['k']: v } = obj;\n",
        "const { [k]: _, ...rest } = obj;\n",
        "const n = new (Ctor)(a);\n",
        "const m = new (Mod).Worker(a);\n",
        "const k = key as (typeof props)[number];\n",
        "const P2 = function () {} as unknown as new () => Record<string, any>;\n",
        "const d = (t: any) => class extends t { x = 1; } as any;\n",
        "type U<T> = { [K in keyof T]: K extends\n  | 'a'\n  | 'b'\n  ? 1\n  : 2 };\n",
    ] {
        assert_ts_ok(src);
    }

    for src in [
        "const f = ([, login = '', url = '']) => ({ login, url });\n",
        "const g = ([a = 0, b = 0]) => a + b;\n",
        "if (generator && async) return 'async*';\n",
        "if (async || !ok) return false;\n",
        "const w = (!async && ok);\n",
        "const p = (stmt, async) => async;\n",
        "const declare = (x) => x;\n",
        "const y = `${\n  a ? b : c\n}`;\n",
        "const n = new (Ctor)(a);\n",
        "const m = new (Mod).Worker(a);\n",
        "const { [k]: _, ...rest } = obj;\n",
    ] {
        assert_js_ok(src);
    }

    // Adversarial negative checks
    for invalid in [
        "interface E { readonly : }\n",
        "const f = ([a = ]) => a;\n",
        "declare module 'm' { export function f(: void }\n",
        "const x = `${(e: Event) => {\n  e.preventDefault()\n  this.f(\n}}`;\n",
        "const { []: v } = obj;\n",
        "const n = new (Ctor.)(a);\n",
        "const k = key as (typeof props)[;\n",
        "const declare = (x: number) => x;\n",
    ] {
        assert_ts_err(invalid);
    }
    for invalid in [
        "const f = ([a = ]) => a;\n",
        "if (async || ) return false;\n",
        "const w = (!async && );\n",
        "const n = new (Ctor.)(a);\n",
    ] {
        assert_js_err(invalid);
    }
}
