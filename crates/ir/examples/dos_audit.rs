//! Self-hosted OOM & non-termination auditor built on Ironoak's Rust CST,
//! `ironoak_ir::WorkspaceIr`, `CallTarget` resolution, and `FunctionCfg`.
//!
//! Usage:
//!   cargo run --profile ci -p ironoak-ir --example dos_audit -- [DIR]
//!
//! Reports 6 structured finding classes per crate:
//! 1. `UNBOUNDED_LOOP_NO_CAP` — `while`/`loop` lacking budget/cap guard text and
//!    containing either `continue` or a collection-growth call.
//! 2. `UNCHECKED_PREALLOC` — `with_capacity`, `reserve`, `reserve_exact`, `resize`,
//!    or `vec![x; n]` with non-literal capacity arguments.
//! 3. `ALLOC_CLONE_IN_LOOP` — `clone`, `to_string`, `to_owned`, `to_vec`, or `format!`
//!    inside any CST loop (`depth >= 1`).
//! 4. `GROW_IN_WHILE_LOOP` — `push`, `push_str`, `push_back`, `extend`, or `insert`
//!    inside a `while` or `loop`.
//! 5. `MULTI_SELF_RECURSION` — functions resolved via `CallTarget::Internal` that
//!    call themselves >= 2 times in their body.
//! 6. `UNCHECKED_SIZE_ARITH` — functions combining allocation calls with raw `*`/`<<`.

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::Path;

use ironoak::{Language, Parser};
use ironoak_ir::{
    CallTarget, FileId, FileIr, SymbolId, SymbolKind, WalkOptions, WorkspaceIr, lower_directory,
};

const PREALLOC_OPS: &[&str] = &["with_capacity", "reserve", "reserve_exact", "resize"];
const ALLOC_CLONE_OPS: &[&str] = &["clone", "to_string", "to_owned", "to_vec", "format!"];
const GROW_OPS: &[&str] = &[
    "push",
    "push_str",
    "push_back",
    "push_front",
    "extend",
    "insert",
];
const CAP_MARKERS: &[&str] = &[
    "max_", "limit", "budget", "steps", "iters", "depth", "fuel", "attempts",
];

#[derive(Clone, Debug)]
struct LoopInfo {
    start: usize,
    end: usize,
    depth: usize,
    line: usize,
    is_while_or_loop: bool,
    has_continue: bool,
    has_cap_guard: bool,
    has_grow: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Finding {
    crate_name: String,
    kind: &'static str,
    path: String,
    line: u32,
    enclosing: String,
    detail: String,
}

fn crate_of(path: &str) -> String {
    let norm = path.replace('\\', "/");
    let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    if let Some(pos) = parts.iter().position(|&s| s == "crates")
        && pos + 1 < parts.len()
    {
        return format!("crates/{}", parts[pos + 1]);
    }
    if parts.len() >= 2 && matches!(parts[0], "ir" | "hir" | "ironoak" | "grammar" | "abi") {
        return format!("crates/{}", parts[0]);
    }
    parts.first().copied().unwrap_or("root").to_string()
}

fn is_audited_source(path: &str) -> bool {
    let norm = path.replace('\\', "/");
    norm.ends_with(".rs")
        && !norm.contains("/tests/")
        && !norm.starts_with("tests/")
        && !norm.contains("/examples/")
        && !norm.starts_with("examples/")
        && !norm.ends_with("_tests.rs")
        && !norm.ends_with("/tests.rs")
}

fn in_ranges(byte: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().any(|&(s, e)| byte >= s && byte <= e)
}

fn enclosing_name(file: &FileIr, sym_id: Option<SymbolId>) -> String {
    sym_id
        .and_then(|id| file.symbol(id))
        .map(|s| s.qualified_name.clone())
        .unwrap_or_else(|| "<top>".to_string())
}

fn enclosing_at_byte(file: &FileIr, byte: u32) -> String {
    let mut best: Option<(u32, &str)> = None;
    for sym in &file.symbols {
        if matches!(sym.kind, SymbolKind::Function | SymbolKind::Method)
            && sym.span.start_byte <= byte
            && byte <= sym.span.end_byte
        {
            let len = sym.span.byte_len();
            if best.is_none_or(|(bl, _)| len < bl) {
                best = Some((len, sym.qualified_name.as_str()));
            }
        }
    }
    best.map(|(_, name)| name.to_string())
        .unwrap_or_else(|| "<top>".to_string())
}

fn is_small_int_literal(text: &str) -> bool {
    let cleaned = text.trim().replace('_', "");
    if cleaned.is_empty() {
        return false;
    }
    cleaned.parse::<u64>().is_ok_and(|v| v <= 256)
}

struct FileScan {
    loops: Vec<LoopInfo>,
    test_ranges: Vec<(u32, u32)>,
    vec_repeat_macros: Vec<(u32, u32, String)>,
    size_arith_fns: HashSet<String>,
}

fn scan_file(root: &Path, file: &FileIr, parser: &mut Parser<'_>) -> FileScan {
    let full = root.join(&file.path);
    let Ok(src) = fs::read_to_string(&full) else {
        return FileScan {
            loops: Vec::new(),
            test_ranges: Vec::new(),
            vec_repeat_macros: Vec::new(),
            size_arith_fns: HashSet::new(),
        };
    };
    let Ok(tree) = parser.parse(&src) else {
        return FileScan {
            loops: Vec::new(),
            test_ranges: Vec::new(),
            vec_repeat_macros: Vec::new(),
            size_arith_fns: HashSet::new(),
        };
    };

    let test_ranges: Vec<(u32, u32)> = file
        .symbols
        .iter()
        .filter(|s| {
            s.kind == SymbolKind::Module
                && (s.name == "tests" || s.attributes.iter().any(|a| a.contains("cfg(test)")))
        })
        .map(|s| (s.span.start_byte, s.span.end_byte))
        .collect();

    let mut loops = Vec::new();
    let mut vec_repeat_macros = Vec::new();
    let mut cursor = tree.walk();
    let mut loop_depth = 0usize;
    let mut loop_stack: Vec<bool> = Vec::new();

    loop {
        let node = cursor.node();
        let kind = node.kind();
        let is_loop = matches!(
            kind,
            "for_expression" | "while_expression" | "loop_expression"
        );
        if is_loop {
            loop_depth += 1;
            let r = node.byte_range();
            let line = tree.point_for_byte(r.start).row + 1;
            let text = src.get(r.start..r.end).unwrap_or("");
            let is_while_or_loop = matches!(kind, "while_expression" | "loop_expression");
            let has_cap_guard = CAP_MARKERS.iter().any(|m| text.contains(m));
            let has_continue = text.contains("continue;") || text.contains("continue ");
            loops.push(LoopInfo {
                start: r.start,
                end: r.end,
                depth: loop_depth,
                line,
                is_while_or_loop,
                has_continue,
                has_cap_guard,
                has_grow: false,
            });
        }
        if kind == "macro_invocation" {
            let r = node.byte_range();
            let text = src.get(r.start..r.end).unwrap_or("").trim();
            if text.starts_with("vec!")
                && let Some((_, rest)) = text.split_once(';')
            {
                let count_expr = rest.trim_end_matches([']', ')']).trim();
                if !is_small_int_literal(count_expr) {
                    let line = tree.point_for_byte(r.start).row + 1;
                    vec_repeat_macros.push((
                        r.start as u32,
                        line as u32,
                        count_expr.replace('\n', " "),
                    ));
                }
            }
        }
        loop_stack.push(is_loop);

        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if let Some(was_loop) = loop_stack.pop()
                && was_loop
            {
                loop_depth = loop_depth.saturating_sub(1);
            }
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                let mut size_arith_fns = HashSet::new();
                for sym in &file.symbols {
                    if matches!(sym.kind, SymbolKind::Function | SymbolKind::Method)
                        && !in_ranges(sym.span.start_byte, &test_ranges)
                    {
                        let body = src
                            .get(sym.span.start_byte as usize..sym.span.end_byte as usize)
                            .unwrap_or("");
                        if body.contains('*') || body.contains("<<") {
                            size_arith_fns.insert(sym.qualified_name.clone());
                        }
                    }
                }
                return FileScan {
                    loops,
                    test_ranges,
                    vec_repeat_macros,
                    size_arith_fns,
                };
            }
        }
    }
}

fn main() {
    let target_dir = env::args().nth(1).unwrap_or_else(|| "crates".to_string());
    let root = Path::new(&target_dir);

    let options = WalkOptions {
        languages: Some(vec!["rust".to_string()]),
        ..WalkOptions::default()
    };
    let ws: WorkspaceIr = lower_directory(root, &options).expect("lower_directory failed");

    let mut rust_parser = Parser::new(Language::rust());
    let mut findings: Vec<Finding> = Vec::new();
    let mut self_calls: HashMap<(FileId, SymbolId), usize> = HashMap::new();
    let mut alloc_fns_seen: HashSet<(FileId, String)> = HashSet::new();
    let mut audited_files = 0usize;

    for file in &ws.files {
        if !is_audited_source(&file.path) {
            continue;
        }
        audited_files += 1;
        let crate_name = crate_of(&file.path);
        let mut scan = scan_file(root, file, &mut rust_parser);

        for (byte, line, count_expr) in &scan.vec_repeat_macros {
            if !in_ranges(*byte, &scan.test_ranges) {
                findings.push(Finding {
                    crate_name: crate_name.clone(),
                    kind: "UNCHECKED_PREALLOC",
                    path: file.path.clone(),
                    line: *line,
                    enclosing: enclosing_at_byte(file, *byte),
                    detail: format!("vec![_; {count_expr}]"),
                });
            }
        }

        for call in &file.calls {
            if in_ranges(call.span.start_byte, &scan.test_ranges) {
                continue;
            }
            let encl = enclosing_name(file, call.enclosing_symbol);
            let pos = call.span.start_byte as usize;

            if let Some(sym_id) = call.enclosing_symbol
                && matches!(ws.call_target(file.file, call.id), CallTarget::Internal(tf, ts) if *tf == file.file && *ts == sym_id)
            {
                *self_calls.entry((file.file, sym_id)).or_default() += 1;
            }

            if PREALLOC_OPS.contains(&call.callee_name.as_str()) {
                let first_arg = call.args.first().map(|a| a.text.trim()).unwrap_or("");
                if !is_small_int_literal(first_arg) {
                    findings.push(Finding {
                        crate_name: crate_name.clone(),
                        kind: "UNCHECKED_PREALLOC",
                        path: file.path.clone(),
                        line: call.span.start_line,
                        enclosing: encl.clone(),
                        detail: format!("{}({})", call.callee_name, first_arg.replace('\n', " ")),
                    });
                }
                if scan.size_arith_fns.contains(&encl)
                    && alloc_fns_seen.insert((file.file, encl.clone()))
                {
                    findings.push(Finding {
                        crate_name: crate_name.clone(),
                        kind: "UNCHECKED_SIZE_ARITH",
                        path: file.path.clone(),
                        line: call.span.start_line,
                        enclosing: encl.clone(),
                        detail: format!("alloc via {} in fn with * or <<", call.callee_name),
                    });
                }
            }

            let mut max_depth = 0usize;
            let mut in_while_or_loop = false;
            for lp in &mut scan.loops {
                if lp.start <= pos && pos <= lp.end {
                    max_depth = max_depth.max(lp.depth);
                    if lp.is_while_or_loop {
                        in_while_or_loop = true;
                        if GROW_OPS.contains(&call.callee_name.as_str()) {
                            lp.has_grow = true;
                        }
                    }
                }
            }

            if max_depth >= 1 && ALLOC_CLONE_OPS.contains(&call.callee_name.as_str()) {
                findings.push(Finding {
                    crate_name: crate_name.clone(),
                    kind: "ALLOC_CLONE_IN_LOOP",
                    path: file.path.clone(),
                    line: call.span.start_line,
                    enclosing: encl.clone(),
                    detail: format!(
                        "depth={max_depth} callee={}",
                        call.callee.replace('\n', " ")
                    ),
                });
            }

            if in_while_or_loop && GROW_OPS.contains(&call.callee_name.as_str()) {
                findings.push(Finding {
                    crate_name: crate_name.clone(),
                    kind: "GROW_IN_WHILE_LOOP",
                    path: file.path.clone(),
                    line: call.span.start_line,
                    enclosing: encl,
                    detail: format!("callee={}", call.callee.replace('\n', " ")),
                });
            }
        }

        for lp in &scan.loops {
            if lp.is_while_or_loop
                && !lp.has_cap_guard
                && (lp.has_continue || lp.has_grow)
                && !in_ranges(lp.start as u32, &scan.test_ranges)
            {
                let reason = match (lp.has_continue, lp.has_grow) {
                    (true, true) => "continue + grow",
                    (true, false) => "continue",
                    _ => "grow",
                };
                findings.push(Finding {
                    crate_name: crate_name.clone(),
                    kind: "UNBOUNDED_LOOP_NO_CAP",
                    path: file.path.clone(),
                    line: lp.line as u32,
                    enclosing: enclosing_at_byte(file, lp.start as u32),
                    detail: format!("depth={} ({reason})", lp.depth),
                });
            }
        }
    }

    for (&(fid, sid), &count) in &self_calls {
        if count >= 2
            && let Some(file) = ws.file(fid)
            && let Some(sym) = file.symbol(sid)
        {
            findings.push(Finding {
                crate_name: crate_of(&file.path),
                kind: "MULTI_SELF_RECURSION",
                path: file.path.clone(),
                line: sym.span.start_line,
                enclosing: sym.qualified_name.clone(),
                detail: format!("{count} self-calls in body"),
            });
        }
    }

    findings.sort();

    let kinds = [
        "UNBOUNDED_LOOP_NO_CAP",
        "UNCHECKED_PREALLOC",
        "ALLOC_CLONE_IN_LOOP",
        "GROW_IN_WHILE_LOOP",
        "MULTI_SELF_RECURSION",
        "UNCHECKED_SIZE_ARITH",
    ];
    let mut summary: HashMap<(String, &'static str), usize> = HashMap::new();
    let mut crates: Vec<String> = Vec::new();
    for f in &findings {
        *summary.entry((f.crate_name.clone(), f.kind)).or_default() += 1;
        if !crates.contains(&f.crate_name) {
            crates.push(f.crate_name.clone());
        }
    }
    crates.sort();

    println!(
        "Ironoak DoS/OOM audit: {} files scanned, {} total findings",
        audited_files,
        findings.len()
    );
    println!(
        "{:<16} {:>12} {:>11} {:>11} {:>11} {:>11} {:>11} {:>8}",
        "CRATE",
        "NO_CAP_LOOP",
        "PREALLOC",
        "CLONE_LOOP",
        "GROW_WHILE",
        "MULTI_REC",
        "SIZE_ARITH",
        "TOTAL"
    );
    for c in &crates {
        let mut counts = [0usize; 6];
        let mut total = 0usize;
        for (i, &k) in kinds.iter().enumerate() {
            let n = summary.get(&(c.clone(), k)).copied().unwrap_or(0);
            counts[i] = n;
            total += n;
        }
        println!(
            "{:<16} {:>12} {:>11} {:>11} {:>11} {:>11} {:>11} {:>8}",
            c, counts[0], counts[1], counts[2], counts[3], counts[4], counts[5], total
        );
    }
    println!();
    for f in &findings {
        println!(
            "[{}] {} {}:{} ({}) — {}",
            f.crate_name, f.kind, f.path, f.line, f.enclosing, f.detail
        );
    }
}
