//! Self-hosted static complexity auditor built directly on Ironoak's Rust CST,
//! `ironoak_ir::WorkspaceIr`, `CallTarget` resolution, and `FunctionCfg`.
//!
//! Usage:
//!   cargo run --profile ci -p ironoak-ir --example complexity_audit -- [DIR]
//!
//! Reports 4 structured finding classes per crate:
//! 1. `NESTED_LOOP` — Rust `for`/`while`/`loop` CST nesting depth >= 2.
//! 2. `LINEAR_OP_IN_LOOP` — linear/allocating container ops called inside a loop.
//! 3. `INTERPROC_LOOP_IN_LOOP` — calls inside a loop resolved via `CallTarget` to a
//!    workspace function whose `FunctionCfg` contains a `BlockKind::LoopHeader`.
//! 4. `UNBOUNDED_RECURSION` — direct or 2-hop mutual recursion via `CallTarget::Internal`
//!    without a `depth`/`d`/`max_depth` parameter (excluding `tests` modules).

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::Path;

use ironoak::{Language, Parser};
use ironoak_ir::{
    BlockKind, CallTarget, FileId, FileIr, SymbolId, SymbolKind, WalkOptions, WorkspaceIr,
    lower_directory,
};

const LINEAR_OPS: &[&str] = &[
    "contains",
    "find",
    "position",
    "rposition",
    "remove",
    "retain",
    "insert",
    "dedup",
    "sort",
    "sort_by",
    "sort_unstable",
    "starts_with",
    "ends_with",
    "to_vec",
    "clone",
];

#[derive(Clone, Debug)]
struct LoopSpan {
    start: usize,
    end: usize,
    depth: usize,
    line: usize,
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

fn is_loop_kind(kind: &str) -> bool {
    matches!(
        kind,
        "for_expression" | "while_expression" | "loop_expression"
    )
}

fn collect_loops_and_test_ranges(
    root: &Path,
    file: &FileIr,
    parser: &mut Parser<'_>,
) -> (Vec<LoopSpan>, Vec<(u32, u32)>) {
    let full = root.join(&file.path);
    let Ok(src) = fs::read_to_string(&full) else {
        return (Vec::new(), Vec::new());
    };
    let Ok(tree) = parser.parse(&src) else {
        return (Vec::new(), Vec::new());
    };

    // Detect `#[cfg(test)] mod ...` ranges via Ironoak IR symbols.
    let test_ranges: Vec<(u32, u32)> = file
        .symbols
        .iter()
        .filter(|s| {
            s.kind == SymbolKind::Module
                && (s.name == "tests" || s.attributes.iter().any(|a| a.contains("cfg(test)")))
        })
        .map(|s| (s.span.start_byte, s.span.end_byte))
        .collect();

    // Iterative TreeCursor walk over Ironoak's Rust CST (O(nodes), O(depth) stack).
    let mut loops = Vec::new();
    let mut cursor = tree.walk();
    let mut loop_depth = 0usize;
    let mut loop_stack: Vec<bool> = Vec::new();

    loop {
        let node = cursor.node();
        let is_loop = is_loop_kind(node.kind());
        if is_loop {
            loop_depth += 1;
            let r = node.byte_range();
            let line = tree.point_for_byte(r.start).row + 1;
            loops.push(LoopSpan {
                start: r.start,
                end: r.end,
                depth: loop_depth,
                line,
            });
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
                return (loops, test_ranges);
            }
        }
    }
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

fn has_depth_guard(
    file: &FileIr,
    sym_id: SymbolId,
    calls_in_sym: &[&ironoak_ir::CallSite],
) -> bool {
    let param_guard = file.symbol(sym_id).is_some_and(|s| {
        s.params.iter().any(|p| {
            let clean = p.trim();
            matches!(clean, "depth" | "d" | "max_depth" | "limit" | "fuel")
                || clean.contains("depth")
        })
    });
    if param_guard {
        return true;
    }
    if calls_in_sym
        .iter()
        .any(|c| matches!(c.callee_name.as_str(), "enter_depth" | "dn"))
    {
        return true;
    }
    file.bindings.iter().any(|b| {
        b.enclosing_symbol == Some(sym_id)
            && b.name == "cx"
            && b.declared_type.as_deref() == Some("Ctx")
    })
}

fn receiver_root(recv: &str) -> &str {
    recv.split(['.', ':', '?', '-'])
        .next()
        .unwrap_or(recv)
        .trim_start_matches(['&', '*'])
        .trim()
}

fn is_benign_container_op(
    call: &ironoak_ir::CallSite,
    binding_types: &HashMap<(Option<SymbolId>, &str), &str>,
) -> bool {
    let op = call.callee_name.as_str();
    if matches!(op, "starts_with" | "ends_with") && call.args.len() == 1 && call.args[0].is_literal
    {
        return true;
    }
    let Some(recv) = call.receiver.as_deref() else {
        return false;
    };
    let recv_trim = recv.trim();
    if matches!(op, "contains" | "insert" | "remove") {
        if op == "contains"
            && (recv_trim.starts_with('[')
                || (recv_trim.ends_with(')') && recv_trim.contains("..")))
        {
            return true;
        }
        let root = receiver_root(recv_trim);
        if let Some(&ty) = binding_types
            .get(&(call.enclosing_symbol, root))
            .or_else(|| binding_types.get(&(None, root)))
            && matches!(ty, "HashSet" | "HashMap" | "BTreeSet" | "BTreeMap")
        {
            return true;
        }
    }
    false
}

fn main() {
    let target_dir = env::args().nth(1).unwrap_or_else(|| "crates".to_string());
    let root = Path::new(&target_dir);

    let options = WalkOptions {
        languages: Some(vec!["rust".to_string()]),
        ..WalkOptions::default()
    };
    let ws: WorkspaceIr = lower_directory(root, &options).expect("lower_directory failed");

    // Precompute which (FileId, SymbolId) functions contain a loop in their FunctionCfg.
    let mut has_loop_cfg: HashSet<(FileId, SymbolId)> = HashSet::new();
    for file in &ws.files {
        if !is_audited_source(&file.path) {
            continue;
        }
        for cfg in &file.cfgs {
            if cfg.blocks.iter().any(|b| b.kind == BlockKind::LoopHeader) {
                has_loop_cfg.insert((file.file, cfg.symbol));
            }
        }
    }

    // Build direct internal call graph for recursion detection (skipping `tests` modules).
    let mut rust_parser = Parser::new(Language::rust());
    let mut loops_by_file: HashMap<FileId, Vec<LoopSpan>> = HashMap::new();
    let mut test_ranges_by_file: HashMap<FileId, Vec<(u32, u32)>> = HashMap::new();

    for file in &ws.files {
        if !is_audited_source(&file.path) {
            continue;
        }
        let (loops, test_ranges) = collect_loops_and_test_ranges(root, file, &mut rust_parser);
        loops_by_file.insert(file.file, loops);
        test_ranges_by_file.insert(file.file, test_ranges);
    }

    let mut findings: Vec<Finding> = Vec::new();
    let mut call_edges: HashMap<(FileId, SymbolId), HashSet<(FileId, SymbolId)>> = HashMap::new();

    for file in &ws.files {
        if !is_audited_source(&file.path) {
            continue;
        }
        let crate_name = crate_of(&file.path);
        let loops = loops_by_file
            .get(&file.file)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let test_ranges = test_ranges_by_file
            .get(&file.file)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        // 1. NESTED_LOOP (max depth >= 2, report each loop at depth >= 2 outside test modules).
        for lp in loops {
            if lp.depth >= 2 && !in_ranges(lp.start as u32, test_ranges) {
                findings.push(Finding {
                    crate_name: crate_name.clone(),
                    kind: "NESTED_LOOP",
                    path: file.path.clone(),
                    line: lp.line as u32,
                    enclosing: enclosing_at_byte(file, lp.start as u32),
                    detail: format!("loop_depth={}", lp.depth),
                });
            }
        }

        let mut binding_types: HashMap<(Option<SymbolId>, &str), &str> = HashMap::new();
        for b in &file.bindings {
            if let Some(ref ty) = b.declared_type {
                binding_types
                    .entry((b.enclosing_symbol, b.name.as_str()))
                    .or_insert(ty.as_str());
            }
        }

        // 2 & 3. LINEAR_OP_IN_LOOP & INTERPROC_LOOP_IN_LOOP.
        for call in &file.calls {
            if in_ranges(call.span.start_byte, test_ranges) {
                continue;
            }
            let pos = call.span.start_byte as usize;
            let loop_depth = loops
                .iter()
                .filter(|lp| lp.start <= pos && pos <= lp.end)
                .map(|lp| lp.depth)
                .max()
                .unwrap_or(0);

            if let Some(encl) = call.enclosing_symbol {
                match ws.call_target(file.file, call.id) {
                    CallTarget::Internal(tf, ts) => {
                        call_edges
                            .entry((file.file, encl))
                            .or_default()
                            .insert((*tf, *ts));
                    }
                    CallTarget::Ambiguous(cands) => {
                        for &(tf, ts) in cands {
                            call_edges
                                .entry((file.file, encl))
                                .or_default()
                                .insert((tf, ts));
                        }
                    }
                    CallTarget::External { .. } => {}
                }
            }

            if loop_depth == 0 {
                continue;
            }

            if LINEAR_OPS.contains(&call.callee_name.as_str())
                && !is_benign_container_op(call, &binding_types)
            {
                findings.push(Finding {
                    crate_name: crate_name.clone(),
                    kind: "LINEAR_OP_IN_LOOP",
                    path: file.path.clone(),
                    line: call.span.start_line,
                    enclosing: enclosing_name(file, call.enclosing_symbol),
                    detail: format!(
                        "depth={} callee={}",
                        loop_depth,
                        call.callee.replace('\n', " ")
                    ),
                });
            }

            // Inter-procedural loop-in-loop via resolved `CallTarget::Internal` (skip self-calls).
            let mut target_sym: Option<(FileId, SymbolId)> = None;
            match ws.call_target(file.file, call.id) {
                CallTarget::Internal(tf, ts) if has_loop_cfg.contains(&(*tf, *ts)) => {
                    target_sym = Some((*tf, *ts));
                }
                CallTarget::Ambiguous(cands) => {
                    for &(tf, ts) in cands {
                        if has_loop_cfg.contains(&(tf, ts))
                            && ws.file(tf).is_some_and(|f| is_audited_source(&f.path))
                        {
                            target_sym = Some((tf, ts));
                            break;
                        }
                    }
                }
                _ => {}
            }
            if let Some((tf, ts)) = target_sym
                && Some(ts) != call.enclosing_symbol
                && let Some(target_file) = ws.file(tf)
                && is_audited_source(&target_file.path)
                && let Some(sym) = target_file.symbol(ts)
                && sym.name != "new"
            {
                let t_ranges = test_ranges_by_file
                    .get(&tf)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                if !in_ranges(sym.span.start_byte, t_ranges) {
                    findings.push(Finding {
                        crate_name: crate_name.clone(),
                        kind: "INTERPROC_LOOP_IN_LOOP",
                        path: file.path.clone(),
                        line: call.span.start_line,
                        enclosing: enclosing_name(file, call.enclosing_symbol),
                        detail: format!(
                            "depth={} calls={}:{} ({})",
                            loop_depth, target_file.path, sym.span.start_line, sym.qualified_name
                        ),
                    });
                }
            }
        }
    }

    // 4. UNBOUNDED_RECURSION (direct & 2-hop mutual via resolved CallTarget::Internal).
    let mut seen_rec: HashSet<(FileId, SymbolId)> = HashSet::new();
    for (&(fid, sid), targets) in &call_edges {
        let Some(file) = ws.file(fid) else {
            continue;
        };
        let Some(sym) = file.symbol(sid) else {
            continue;
        };
        let calls_in_sym: Vec<_> = file
            .calls
            .iter()
            .filter(|c| c.enclosing_symbol == Some(sid))
            .collect();
        if has_depth_guard(file, sid, &calls_in_sym) {
            continue;
        }
        let is_direct = targets.contains(&(fid, sid));
        let mutual_partner = if !is_direct {
            targets.iter().copied().find(|&(tf, ts)| {
                (tf, ts) != (fid, sid)
                    && call_edges
                        .get(&(tf, ts))
                        .is_some_and(|back| back.contains(&(fid, sid)))
            })
        } else {
            None
        };
        if (is_direct || mutual_partner.is_some()) && seen_rec.insert((fid, sid)) {
            let detail = if is_direct {
                "direct recursion without depth guard".to_string()
            } else if let Some((pf, ps)) = mutual_partner {
                let pname = ws
                    .file(pf)
                    .and_then(|f| f.symbol(ps))
                    .map(|s| s.qualified_name.as_str())
                    .unwrap_or("?");
                format!("mutual recursion with {pname} without depth guard")
            } else {
                String::new()
            };
            findings.push(Finding {
                crate_name: crate_of(&file.path),
                kind: "UNBOUNDED_RECURSION",
                path: file.path.clone(),
                line: sym.span.start_line,
                enclosing: sym.qualified_name.clone(),
                detail,
            });
        }
    }

    findings.sort();

    // Print per-crate summary.
    let mut summary: HashMap<(String, &'static str), usize> = HashMap::new();
    let mut crates: Vec<String> = Vec::new();
    for f in &findings {
        *summary.entry((f.crate_name.clone(), f.kind)).or_default() += 1;
        if !crates.contains(&f.crate_name) {
            crates.push(f.crate_name.clone());
        }
    }
    crates.sort();

    let kinds = [
        "NESTED_LOOP",
        "LINEAR_OP_IN_LOOP",
        "INTERPROC_LOOP_IN_LOOP",
        "UNBOUNDED_RECURSION",
    ];
    println!(
        "Ironoak complexity audit: {} files scanned, {} total findings",
        ws.files
            .iter()
            .filter(|f| is_audited_source(&f.path))
            .count(),
        findings.len()
    );
    println!(
        "{:<18} {:>12} {:>18} {:>23} {:>20} {:>8}",
        "CRATE",
        "NESTED_LOOP",
        "LINEAR_OP_IN_LOOP",
        "INTERPROC_LOOP_IN_LOOP",
        "UNBOUNDED_RECURSION",
        "TOTAL"
    );
    for c in &crates {
        let mut total = 0usize;
        let mut counts = [0usize; 4];
        for (i, &k) in kinds.iter().enumerate() {
            let n = summary.get(&(c.clone(), k)).copied().unwrap_or(0);
            counts[i] = n;
            total += n;
        }
        println!(
            "{:<18} {:>12} {:>18} {:>23} {:>20} {:>8}",
            c, counts[0], counts[1], counts[2], counts[3], total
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
