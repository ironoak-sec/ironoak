use super::{grammar, mode_grammar};
use std::slice;
use std::str;

fn has_terminal_named(name: &str) -> bool {
    let g = grammar();
    let names = unsafe { slice::from_raw_parts(g.symbol_names, g.terminal_count as usize) };
    names.iter().any(|n| {
        let bytes = unsafe { slice::from_raw_parts(n.data, n.len) };
        str::from_utf8(bytes) == Ok(name)
    })
}

#[test]
fn grammar_tables_are_stable_and_have_layout_symbols() {
    let first = grammar();
    assert!(std::ptr::eq(first, grammar()));
    assert!(first.state_count > 0);
    assert!(first.symbol_count > first.terminal_count);
    let modes = mode_grammar();
    assert!(std::ptr::eq(modes, mode_grammar()));
    assert!(modes.mode_count >= 3);
    assert_eq!(first.state_count, modes.common.state_count);
    assert!(has_terminal_named("fstring_backslash"));
}
