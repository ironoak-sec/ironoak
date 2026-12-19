use ironoak::{Language, Parser};

fn parse(source: &str) -> ironoak::Tree<'_> {
    let mut parser = Parser::new(Language::rust());
    parser.parse(source).expect("parse succeeds")
}

fn assert_valid(source: &str) {
    let tree = parse(source);
    assert!(
        !tree.root().has_error(),
        "failed: {source}\n{}",
        tree.sexp()
    );
}

fn assert_invalid(source: &str) {
    let tree = parse(source);
    assert!(
        tree.root().has_error(),
        "unexpectedly accepted: {source}\n{}",
        tree.sexp()
    );
}

fn has_node(tree: &ironoak::Tree, kind: &str, text: &str) -> bool {
    let src = tree.source();
    let lang = Language::rust();
    tree.nodes().iter().any(|n| {
        lang.symbol_name(n.symbol) == Some(kind)
            && src[n.start_byte as usize..n.end_byte as usize].trim_end() == text
    })
}

fn assert_node(tree: &ironoak::Tree, kind: &str, text: &str) {
    assert!(
        has_node(tree, kind, text),
        "missing ({kind} {text:?}) in:\n{}",
        tree.sexp()
    );
}

#[test]
fn nested_qualified_paths_positive_and_negative() {
    let positive = [
        "type X<T: T1> = <<T as T1>::Assoc as T2>::Item;",
        "type X<T: T1> = <<<T as T1>::A as T2>::B as T3>::C;",
        "type X<T: T1> = <<<<T as T1>::A as T2>::B as T3>::C as T4>::D;",
        "type Limit = <Vec<u8>>::Item;",
        "type Limit = <Value>::Output;",
        "type X = <<Vec<u8>>::Item>::Assoc;",
        "type X<T: T1> = <<T as T1>::Assoc>::Item;",
        "type X<T: T1> = <<T>::Assoc as T2>::Item;",
        "type X<T: T1> = <<T as T1<u8>>::Assoc<i32> as T2<bool>>::Item<String>;",
        "type X<T: T1> = <<T as T1>::Assoc::Inner as T2>::Item::Leaf;",
        "type X<T: T1> = Vec<<<T as T1>::Assoc as T2>::Item>;",
        "type X<T: T1> = Vec<<T as T1>::Assoc, u8>;",
        "type X<T: T1> = Vec<<T>::Assoc>;",
        "type X<T: T1> = Vec<Item = <<T as T1>::Assoc as T2>::Item>;",
        "type X<T: T1> = &<<T as T1>::Assoc as T2>::Item;",
        "type X = <<[u8; 4] as T1>::Assoc as T2>::Item;",
        "type X = <<dyn T1>::Assoc as T2>::Item;",
        "fn f<T>() where <<T as T1>::Assoc as T2>::Item: Clone {}",
        "fn f<T>() where <T>::Assoc: Clone {}",
        "fn f<T>() -> <<T as T1>::Assoc as T2>::Item { loop {} }",
        "impl<T: T1> T2 for <<T as T1>::Assoc as T2>::Item {}",
        "fn f() { let _ = <<T as T1>::Assoc as T2>::call(); }",
        "fn f() { let _ = <<T as T1>::Assoc as T2>::call::<u8>(1); }",
        "fn f() { let _ = <<<T as T1>::A as T2>::B as T3>::call(); }",
        "fn f() { let _ = <<Vec<u8>>::Item>::new(); }",
        "fn f() { let _ = <<T as T1>::Assoc>::method(); }",
        "fn f() { let _ = <<T>::Assoc as T2>::VALUE; }",
        "fn f() { let _ = foo::<<<T as T1>::Assoc as T2>::Item>(); }",
        "fn f() { let _ = foo::<<T>::Item>(); }",
        "fn f() { let _ = 1 << <<T as T1>::Assoc as T2>::VALUE; }",
        "fn f() { let _ = a << b; }",
    ];
    for source in positive {
        assert_valid(source);
    }

    let tree = parse("type X<T: T1> = <<T as T1>::Assoc as T2>::Item;");
    assert_node(&tree, "qualified_type", "<<T as T1>::Assoc as T2>::Item");

    let expr_tree = parse("fn f() { let _ = <<T as T1>::Assoc as T2>::call::<u8>(1); }");
    assert_node(
        &expr_tree,
        "qualified_expression",
        "<<T as T1>::Assoc as T2>::call::<u8>",
    );

    let negative = [
        "type Bad = <Vec<u8>>;",
        "type Bad = <<T as T1>::Assoc as T2>;",
        "type Bad = <<T as T1>::Assoc as>::Item;",
        "type Bad = <<T as>::Assoc as T2>::Item;",
        "type Bad = <<T>::A>;",
        "type Bad = Vec<<T>>;",
        "fn bad() { let _ = <<T as T1>::Assoc as>::call(); }",
        "fn bad() { let _ = <<T as T1>::Assoc as T2>::; }",
        "fn bad() { let _ = <Vec<u8>> }",
    ];
    for source in negative {
        assert_invalid(source);
    }
}

#[test]
fn rfc1559_attribute_delim_token_trees_positive_and_negative() {
    let positive = [
        "#[helper(value =)] fn f() {}",
        "#[helper(value = app::)] fn f() {}",
        "#[helper(value = (1,))] fn f() {}",
        "#[helper(value = AppState())] fn f() {}",
        "#[helper(value = ((),))] fn f() {}",
        "#[settings(version =)] fn f() {}",
        "#[settings(enabled =)] fn f() {}",
        "#[settings(enabled = true, disabled =)] fn f() {}",
        "fn f() { #![settings(value =)] }",
        "#![attr(value =)]",
        "#![attr(a = b, c =)]",
        "#[unsafe(attr(value =))] fn f() {}",
        "#[attr(fn foo(x: i32) -> bool { x > 0 })] fn f() {}",
        "#[attr(let x = (1, 2); [a, b] { c: d })] fn f() {}",
        "#[attr(a = 1 + 2, b = -x, c = (1 + 2))] fn f() {}",
        "#[attr(a = [1, 2], b = { k: v }, c = foo!())] fn f() {}",
        "#[attr(a = foo! + 1)] fn f() {}",
        "#[attr(a = foo!)] fn f() {}",
        "#[attr(a = ::)] fn f() {}",
        "#[attr(::)] fn f() {}",
        "#[attr(app::)] fn f() {}",
        "#[attr(a!)] fn f() {}",
        "#[attr(!)] fn f() {}",
        "#[attr(,)] fn f() {}",
        "#[attr(=)] fn f() {}",
        "#[attr(a = b = c)] fn f() {}",
        "#[attr(a = -)] fn f() {}",
        "#[attr(a(b = ))] fn f() {}",
        "#[attr(a(b) = c)] fn f() {}",
        "#[attr(a = b!() = 1)] fn f() {}",
        "#[attr(a = b::c::)] fn f() {}",
        "#[attr(a = b::, c = 1)] fn f() {}",
        "#[attr(a = b::<u8>)] fn f() {}",
        "#[attr(a = b::<<T as Tr>::A>)] fn f() {}",
        "#[attr(a = b(c))] fn f() {}",
        "#[attr[fn mut struct { [1, (2)] }]] fn f() {}",
        "#[attr{ fn mut struct ( [1, 2] ) }] fn f() {}",
    ];
    for source in positive {
        assert_valid(source);
    }

    // Structured attributes must keep their exact metadata AST nodes.
    let structured = parse("#[cfg(feature = \"json\")] fn f() {}");
    assert!(!structured.root().has_error());
    assert_node(&structured, "meta_item", "cfg(feature = \"json\")");
    assert_node(&structured, "meta_items", "feature = \"json\"");
    assert_node(&structured, "meta_item", "feature = \"json\"");
    assert_node(&structured, "path", "feature");
    assert_node(&structured, "string", "\"json\"");

    let negative = [
        "#[attr((] fn f() {}",
        "#[attr(] fn f() {}",
        "#[attr([)] fn f() {}",
        "#[attr({])] fn f() {}",
        "#[attr(a = (1, 2)] fn f() {}",
        "#[attr(a = b) fn f() {}",
        "#[attr =] fn f() {}",
        "#![attr =]",
        "#[] fn f() {}",
        "#![] fn f() {}",
    ];
    for source in negative {
        assert_invalid(source);
    }
}

#[test]
fn expression_with_block_operators_and_statement_boundaries() {
    let positive = [
        "fn f() { let _ = 1 + { 1 }; }",
        "fn f() { let _ = { 1 } + 2; }",
        "fn f() { let _ = { 1 } * 2; }",
        "fn f() { let _ = { 1 } + { 2 }; }",
        "fn f() { let _ = 1 + { 2 } * 3; }",
        "fn f() { let _ = { 1 } * 2 + 3; }",
        "fn f() { let _ = { 1 } as usize + 2; }",
        "fn f() { let _ = { 1 }?; }",
        "fn f() { let _ = { 1i32 }.abs(); }",
        "fn f() { let _ = { [1, 2] }[0]; }",
        "fn f() { let _ = { || 1 }(); }",
        "fn f() { let _ = ({ 1 }); }",
        "fn f() { let value = ({ 1 }) else { return; }; }",
        "fn f() { let value: usize = ({ 1 }) else { return; }; }",
        "fn f() { let _ = &{ 1 }; }",
        "fn f() { let _ = -{ 1 }; }",
        "fn f() { let _ = ({ 1 }, 2); }",
        "fn f() -> usize { return { 1 }; }",
        "fn f() -> usize { return { 1 } + 2; }",
        "fn f() { consume({ 1 } + 2); }",
        "fn f() { ; ({ 1 }); }",
        "fn f() { 1 + { 1 }; }",
        "fn f(c: bool) { let _ = if c { 1 } else { 2 } + 3; }",
        "fn f(v: Result<i32, ()>) -> Result<(), ()> { let _ = match v { x => x }?; Ok(()) }",
        "fn f(v: i32) { let _ = match v { _ => v } + 1; }",
        "fn f() -> Result<(), ()> { { Ok(()) }?; Ok(()) }",
        "fn f() { { 1i32 }.abs(); }",
        "fn f() -> i32 { { 1i32 }.abs() }",
        "fn f(v: Result<i32, ()>) -> Result<(), ()> { let _ = match v { 0 => { Ok(1) }?, _ => 2 }; Ok(()) }",
        "fn f(v: i32) { let _ = match v { 0 => { 1i32 }.abs(), _ => 2 }; }",
        "fn f(x: (i32, i32)) -> i32 { match x { (0, 0) => { 1 } (a, b) => a + b } }",
        "fn f(p: &mut i32) { { let _ = 1; } *p = 1; }",
        "fn f() { let _ = { 1 }.abs() + 2; }",
        "fn f() { let _ = 1 + { 1 } as usize; }",
        "const X: i32 = { 1 } + 2;",
        "fn f() { let _ = S { a: { 1 } + 2, 0: { 3 } * 4 }; }",
        "fn f() { let _ = { 1 }..{ 2 }; }",
        "fn f() { let _ = { 1 }.. && { true }; }",
        "fn f() { let _ = ({ 1 } + 2) * 3; }",
    ];
    for source in positive {
        assert_valid(source);
    }

    // Statement-boundary disambiguation: `{ let _ = 1; } *p = 1;` must be two
    // statements (block + assignment), NOT `{ let _ = 1; } * p = 1`.
    let stmt_deref = parse("fn f(p: &mut i32) { { let _ = 1; } *p = 1; }");
    assert!(!stmt_deref.root().has_error());
    assert_node(&stmt_deref, "block", "{ let _ = 1; }");
    assert_node(&stmt_deref, "statement_assignment_expression", "*p = 1");
    assert!(
        !has_node(
            &stmt_deref,
            "multiplicative_expression",
            "{ let _ = 1; } * p"
        ),
        "mis-parsed block statement before deref assignment as multiplication:\n{}",
        stmt_deref.sexp()
    );

    // Precedence: `1 + { 2 } * 3` must bind `*` tighter than `+`.
    let prec = parse("fn f() { let _ = 1 + { 2 } * 3; }");
    assert!(!prec.root().has_error());
    assert_node(&prec, "additive_expression", "1 + { 2 } * 3");
    assert!(
        !has_node(&prec, "additive_expression", "1 + { 2 }"),
        "mis-parsed `1 + {{ 2 }} * 3` left-to-right:\n{}",
        prec.sexp()
    );

    // Existing wrapper nodes remain intact for bare blocks.
    assert_node(
        &parse("fn f() { let _ = { 1 }; }"),
        "block_initializer",
        "{ 1 }",
    );
    assert_node(
        &parse("fn f() { consume({ 1 }); }"),
        "block_argument",
        "{ 1 }",
    );
    assert_node(
        &parse("fn f(v: i32) { match v { _ => { 1 } } }"),
        "block_match_arm",
        "_ => { 1 }",
    );

    // Match with comma-less tuple arm after block arm must parse as two arms.
    let two_arms =
        parse("fn f(x: (i32, i32)) -> i32 { match x { (0, 0) => { 1 } (a, b) => a + b } }");
    assert_node(&two_arms, "block_match_arm", "(0, 0) => { 1 }");
    assert_node(&two_arms, "match_arm", "(a, b) => a + b");

    let negative = [
        "fn bad() { { 1 } + 2; }",
        "fn bad() { { 1 } + 2 }",
        "fn bad() { { 1 } as usize; }",
        "fn bad(v: usize) { match v { _ => v } + 1 }",
        "fn bad(v: usize) { match v { _ => () } + 1; }",
        "fn bad(v: usize) { match v { 0 => { 1 } + 2, _ => 3 } }",
        "fn bad(v: usize) { match v { 0 => { || 1 }(), _ => 2 } }",
        "fn bad(v: usize) { match v { 0 => { 1 } * 2, _ => 3 } }",
        "fn bad(c: bool) { if c { 1 } else { 2 } + 3; }",
    ];
    for source in negative {
        assert_invalid(source);
    }
}

#[test]
fn macro_rules_keyword_metavariables_and_transcriber_delimiters() {
    let positive = [
        "macro_rules! m { ($pub:vis $name:ident) => ($pub fn $name() {}); }",
        "macro_rules! m { ($mut:tt $type:ty $async:ident $const:vis $ref:ident) => ($mut $type $async $const $ref); }",
        "macro_rules! m { ($self:ident $Self:ty $super:ident $fn:tt $match:tt $mod:ident $gen:ident $struct:tt) => ($self $Self $super $fn $match $mod $gen $struct); }",
        "macro_rules! m { ($x:expr) => ($x); ($y:expr) => [$y]; ($z:expr) => {$z}; }",
        "macro_rules! m { ($($pub:vis $name:ident),* $(,)?) => ($($pub fn $name() {})*); }",
        "macro_rules! m ( ($pub:vis $x:ident) => ($pub $x); );",
        "macro_rules! m [ ($type:ty) => [$type]; ];",
        "macro_rules! m { () => { $crate::foo() }; }",
        "macro_rules! m { ($default:ident $union:ident $raw:ident) => ($default $union $raw); }",
    ];
    for source in positive {
        assert_valid(source);
    }

    let tree = parse("macro_rules! m { ($pub:vis $mut:tt $type:ty) => ($pub $mut $type); }");
    assert_node(&tree, "macro_metavariable", "$pub:vis");
    assert_node(&tree, "macro_metavariable", "$mut:tt");
    assert_node(&tree, "macro_metavariable", "$type:ty");
    assert_node(&tree, "macro_substitution", "$pub");
    assert_node(&tree, "macro_substitution", "$mut");
    assert_node(&tree, "macro_substitution", "$type");

    let crate_tree = parse("macro_rules! m { () => ($crate::foo()); }");
    assert_node(&crate_tree, "macro_substitution", "$crate");

    let negative = [
        "macro_rules! bad { ($crate:ident) => (); }",
        "macro_rules! bad { ($pub:) => (); }",
        "macro_rules! bad { ($x:fn) => (); }",
        "macro_rules! bad { ($0:ident) => (); }",
        "macro_rules! bad { ($name:ident) (); }",
        "macro_rules! bad { ($pub:vis) => ($pub) ($mut:tt) => ($mut) }",
        "macro_rules! bad { ($pub:vis) => ($pub]; }",
    ];
    for source in negative {
        assert_invalid(source);
    }
}

#[test]
fn rfc1506_numeric_struct_pattern_and_expression_fields() {
    let positive = [
        "fn f(e: E) { match e { E::Variant { 0: x, .. } => { let _ = x; } } }",
        "fn f(s: S) { let S { 0: a, 1: b } = s; }",
        "fn f(s: S) { let S { 0: mut a, 1: ref b, 2: ref mut c, .. } = s; }",
        "fn f(e: E) { if let E::V { 0: A | B, 1: | 1 | 2, .. } = e {} }",
        "fn f(s: S) { let S { #[cfg(all())] 0: x, .. } = s; }",
        "fn f() -> S { S { 0: 1, 1: 2 } }",
        "fn f() -> S { S { #[cfg(all())] 0: 1, 1: { 2 } + 3 } }",
    ];
    for source in positive {
        assert_valid(source);
    }

    let pat_tree = parse("fn f(e: E) { match e { E::Variant { 0: x, 1: A | B, .. } => {} } }");
    assert_node(&pat_tree, "struct_pattern_field", "0: x");
    assert_node(&pat_tree, "struct_pattern_field", "1: A | B");

    let negative = [
        "fn bad(s: S) { let S { 0 } = s; }",
        "fn bad(e: E) { match e { E::Variant { 0, .. } => {} } }",
        "fn bad(s: S) { let S { mut 0 } = s; }",
        "fn bad(s: S) { let S { ref 0 } = s; }",
        "fn bad(s: S) { let S { 0: } = s; }",
        "fn bad() { let _ = S { 0 }; }",
    ];
    for source in negative {
        assert_invalid(source);
    }
}

#[test]
fn utf8_char_and_cstring_hex_escape_literals() {
    let positive = [
        "fn f() { let _ = ('a', 'é', '’', '中', '🦆'); }",
        "fn f() { let _ = ['\\'', '\\n', '\\x7f', '\\u{1F986}']; }",
        "fn f() { let _ = c\"hello\\x01\\x7f\\x80\\xff\\xFF\"; }",
        "fn f() { let _ = c\"line1\\nline2\\t\\u{41}\"; }",
        "fn f() { let _ = c\"\\\\\\\"\"; }",
    ];
    for source in positive {
        assert_valid(source);
    }

    let char_tree = parse("fn f() { let _ = ('’', '🦆'); }");
    assert_node(&char_tree, "character", "'’'");
    assert_node(&char_tree, "character", "'🦆'");

    let cstr_tree = parse("fn f() { let _ = c\"a\\xffb\"; }");
    assert_node(&cstr_tree, "string", "c\"a\\xffb\"");

    let negative = [
        "fn bad() { let _ = ''; }",
        "fn bad() { let _ = 'ab'; }",
        "fn bad() { let _ = 'éa'; }",
        "fn bad() { let _ = c\"\\x00\"; }",
        "fn bad() { let _ = c\"\\0\"; }",
        "fn bad() { let _ = c\"\\x0\"; }",
        "fn bad() { let _ = c\"\\xGG\"; }",
    ];
    for source in negative {
        assert_invalid(source);
    }
}

#[test]
fn range_bitwise_and_shift_precedence() {
    let positive = [
        "fn f(n: usize) { let _ = 0..1usize << n; }",
        "fn f(a: usize, b: usize) { let _ = a | b..a & b; }",
        "fn f(a: usize, b: usize) { let _ = a ^ 1..=b << 2; }",
        "fn f(n: usize) { let _ = ..1usize << n; }",
        "fn f(n: usize) { let _ = 1usize << n..; }",
        "fn f(n: usize) { for i in 0..1usize << n { let _ = i; } }",
        "fn f() { let _ = { 1 } << 2..{ 3 }; }",
        "fn f() { let _ = 1 << 2..{ 3 } | 4; }",
    ];
    for source in positive {
        assert_valid(source);
    }

    // Precedence: `<<` and `|`/`&` must bind tighter than `..`.
    let shift_tree = parse("fn f(n: usize) { let _ = 0..1usize << n; }");
    assert_node(&shift_tree, "shift_expression", "1usize << n");
    assert_node(&shift_tree, "comparison_expression", "0..1usize << n");

    let bit_tree = parse("fn f(a: usize, b: usize) { let _ = a | b..a & b; }");
    assert_node(&bit_tree, "bitwise_or_expression", "a | b");
    assert_node(&bit_tree, "bitwise_and_expression", "a & b");
    assert_node(&bit_tree, "comparison_expression", "a | b..a & b");

    let negative = [
        "fn bad() { let _ = 0.. < 1; }",
        "fn bad() { let _ = 0.. == 1; }",
        "fn bad() { let _ = .. < 1; }",
        "fn bad() { let _ = 0..1 << ; }",
        "fn bad() { let _ = 0..a | ; }",
    ];
    for source in negative {
        assert_invalid(source);
    }
}

#[test]
fn attributed_extern_stmt_block_let_scrutinee_macro_dollar_and_trait_alias() {
    let positive = [
        "fn f() { #[attr] extern \"C\" { fn g(x: i32) -> i32; } }",
        "fn f() { #[a] unsafe extern \"SQL\" { #[b] fn h(); } }",
        "fn f() { while let Some(v) = { Some(1) } { let _ = v; break; } }",
        "fn f() { if let Some(v) = { Some(1) } { let _ = v; } }",
        "fn f() { if let Some(v) = { Some(1) } && let Some(w) = { Some(2) } { let _ = (v, w); } }",
        "macro_rules! m { ($($body:tt)*) => { macro_rules! inner { $($body)* } inner!($); }; }",
        "macro_rules! m { ($x:ident) => { $x + $ }; }",
        "macro_rules! m { ($crate_id:ident) => { $crate::f($crate_id, $); }; }",
        "pub trait NonAggregate = ValidGrouping<()> where <Self as ValidGrouping<()>>::IsAggregate: MixedAggregates<No, Output = No>;",
        "trait Alias<T> = Clone + Send;",
    ];
    for source in positive {
        assert_valid(source);
    }

    // Macro substitution longest-match: `$x` must be `macro_substitution`, not bare `$`.
    let macro_tree = parse("macro_rules! m { ($x:ident) => { $x + $ + $crate::f() + $($x)* }; }");
    assert!(!macro_tree.root().has_error());
    assert_node(&macro_tree, "macro_substitution", "$x");
    assert_node(&macro_tree, "macro_substitution", "$crate");
    assert_node(&macro_tree, "macro_transcriber_repetition", "$($x)*");

    // Ensure `$fn` (keyword metavariable) stays a `macro_substitution`.
    let kw_tree = parse("macro_rules! m { ($fn:tt) => { $fn $ }; }");
    assert_node(&kw_tree, "macro_substitution", "$fn");

    let negative = [
        "fn bad() { #[attr] extern \"C\"; }",
        "fn bad() { while let Some(x) = {} }",
        "fn bad() { if let Some(x) = { 1 } }",
        "macro_rules! bad { ($) => {}; }",
        "macro_rules! bad { ($:ident) => {}; }",
        "unsafe trait Bad = Clone;",
        "trait Bad = Clone {};",
        "trait Bad = ;",
    ];
    for source in negative {
        assert_invalid(source);
    }
}

#[test]
fn prefix_inclusive_range_expressions_and_precedence() {
    for source in [
        "fn f(end: usize) { let _ = ..=end; }",
        "fn f(values: &[u8]) { let _ = &values[..=2]; }",
        "fn f(n: u32) { let _ = ..=1usize << n; }",
        "fn f() { let _ = ..={ 1 }; }",
        "fn f() { if let x = ..=10 { let _ = x; } }",
    ] {
        assert_valid(source);
    }
    let shift_tree = parse("fn f(n: u32) { let _ = ..=1usize << n; }");
    assert_node(&shift_tree, "shift_expression", "1usize << n");

    for invalid in [
        "fn bad() { let _ = ..=; }",
        "fn bad() { let _ = ..= < 1; }",
        "fn bad() { let _ = ..= == 1; }",
        "fn bad() { let _ = ..==1; }",
    ] {
        assert_invalid(invalid);
    }
}

#[test]
fn macro_logical_rep_separators_and_for_block_iterators() {
    for source in [
        "macro_rules! m { ($( $($f:ident)||* ),*) => { $( $(true)&&* );* }; }",
        "macro_rules! eq { ($($f:ident)*) => { $($f == &other.$f)&&* }; }",
        "macro_rules! opt { ($($f:expr)||?) => { $($f)||+ }; }",
        "fn f(x: u8) { for v in match x { 0 => [1], _ => [2] } { let _ = v; } }",
        "fn f(c: bool) { for v in if c { [1] } else { [2] } { let _ = v; } }",
        "fn f(gen: [u8; 1]) { for v in gen { let _ = v; } }",
        "fn f() { 'outer: for v in match 1 { _ => [1] } { break 'outer; } }",
    ] {
        assert_valid(source);
    }
    for invalid in [
        "macro_rules! bad { ($($f:ident)||) => {}; }",
        "macro_rules! bad { ($($f:ident)&&) => {}; }",
        "macro_rules! bad { ($($f:ident)&& &&*) => {}; }",
        "fn bad(x: u8) { for v in match x { 0 => } {} }",
        "fn bad(c: bool) { for v in if c { [1] } { let _ = v; } }",
        "fn bad() { for v in S { a: 1 } { let _ = v; } }",
    ] {
        assert_invalid(invalid);
    }
}
