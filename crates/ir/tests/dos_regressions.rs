//! Adversarial DoS & OOM regression tests for `ironoak-ir`.

use std::time::Instant;

use ironoak_ir::{
    ArgExpr, BasicBlock, Binding, BindingId, BindingKind, BlockId, BlockKind, CallId, CallSite,
    CfgEdge, EdgeKind, FileId, FileIr, FunctionCfg, Import, ImportId, ImportKind, ImportTarget,
    ScopeId, Span, SymbolId, WorkspaceIr, analyze_intra_taint, eval_dsl, lower_source, parse_dsl,
};

fn dummy_span(byte: u32) -> Span {
    Span {
        file: FileId(0),
        start_byte: byte,
        end_byte: byte + 1,
        start_line: 1,
        start_col: byte + 1,
        end_line: 1,
        end_col: byte + 2,
    }
}

#[test]
fn taint_cfg_1000_blocks_x_500_vars_completes_without_oom() {
    let num_blocks = 1_000usize;
    let num_vars = 500usize;
    let giant_rhs = "x".repeat(4096);

    let mut cfg = FunctionCfg::new(SymbolId(0), dummy_span(0));
    let mut bindings = Vec::with_capacity(num_vars + 2);
    let mut prev = cfg.entry;

    // Create 500 source bindings in block 2 (the first basic block).
    let src_blk = cfg.add_block(BlockKind::Basic, dummy_span(1));
    cfg.connect(prev, src_blk, EdgeKind::Fallthrough);
    for v in 0..num_vars {
        let bid = BindingId(bindings.len() as u32);
        bindings.push(Binding {
            id: bid,
            name: format!("v{v}"),
            kind: BindingKind::Local,
            declared_type: None,
            rhs_text: giant_rhs.clone(),
            rhs_identifiers: Vec::new(),
            rhs_literal: None,
            rhs_call: None,
            enclosing_symbol: Some(SymbolId(0)),
            scope: ScopeId(0),
            span: dummy_span(v as u32),
        });
        cfg.block_mut(src_blk).bindings.push(bid);
    }
    prev = src_blk;

    // Propagate all 500 vars across ~1,000 chained basic blocks (plus a periodic loop-back edge).
    for i in 1..num_blocks {
        let blk = cfg.add_block(BlockKind::Basic, dummy_span((num_vars + i) as u32));
        cfg.connect(prev, blk, EdgeKind::Fallthrough);
        if i % 100 == 0 {
            cfg.connect(blk, BlockId(prev.0), EdgeKind::LoopBack);
        }
        prev = blk;
    }

    // Add a propagation step with giant rhs_text and a sink call at the tail.
    let prop_bid = BindingId(bindings.len() as u32);
    bindings.push(Binding {
        id: prop_bid,
        name: "final_cmd".into(),
        kind: BindingKind::Local,
        declared_type: None,
        rhs_text: giant_rhs.clone(),
        rhs_identifiers: vec!["v0".into()],
        rhs_literal: None,
        rhs_call: None,
        enclosing_symbol: Some(SymbolId(0)),
        scope: ScopeId(0),
        span: dummy_span(10_000),
    });
    cfg.block_mut(prev).bindings.push(prop_bid);

    let sink_call = CallSite {
        id: CallId(0),
        callee: "exec".repeat(200),
        callee_name: "exec".into(),
        receiver: None,
        args: vec![ArgExpr {
            text: "final_cmd".into(),
            span: dummy_span(10_001),
            is_literal: false,
            literal_value: None,
            identifiers: vec!["final_cmd".into(), "v499".into()],
        }],
        enclosing_symbol: Some(SymbolId(0)),
        scope: ScopeId(0),
        span: dummy_span(10_001),
        in_unsafe: false,
        is_method: false,
    };
    cfg.block_mut(prev).calls.push(CallId(0));
    cfg.connect(prev, cfg.exit, EdgeKind::Fallthrough);

    // Ensure an unreachable orphan block stays harmless.
    cfg.blocks.push(BasicBlock {
        id: BlockId(cfg.blocks.len() as u32),
        kind: BlockKind::Basic,
        span: dummy_span(20_000),
        bindings: Vec::new(),
        calls: Vec::new(),
        defs: Vec::new(),
        uses: Vec::new(),
        successors: vec![CfgEdge {
            to: cfg.exit,
            kind: EdgeKind::Fallthrough,
        }],
    });

    let file = FileIr {
        file: FileId(0),
        path: "stress.rs".into(),
        language: "rust",
        byte_len: 0,
        parse_errors: 0,
        scopes: Vec::new(),
        symbols: Vec::new(),
        imports: Vec::new(),
        calls: vec![sink_call],
        bindings,
        strings: Vec::new(),
        cfgs: vec![cfg],
    };

    let start = Instant::now();
    let flows = analyze_intra_taint(
        &file,
        &|b| b.name.starts_with('v'),
        &|_| false,
        &|_| false,
        &|c| c.callee_name == "exec",
    );
    let elapsed = start.elapsed();

    assert_eq!(flows.len(), 2, "expected flows from both v0 and v499");
    for flow in &flows {
        for step in &flow.trace {
            assert!(
                step.description.len() <= 512,
                "expected truncated description, got {} bytes",
                step.description.len()
            );
        }
    }
    assert!(
        elapsed.as_secs() < 10,
        "1000-block x 500-var taint CFG took too long: {elapsed:?}"
    );
}

#[test]
fn taint_cfg_caps_vars_per_block_and_truncates_utf8_safely() {
    let total_vars = 5_000usize;
    let utf8_rhs = "é".repeat(500); // 1000 bytes, every char is 2 bytes

    let mut cfg = FunctionCfg::new(SymbolId(0), dummy_span(0));
    let mut bindings = Vec::with_capacity(total_vars);
    let blk = cfg.add_block(BlockKind::Basic, dummy_span(1));
    cfg.connect(cfg.entry, blk, EdgeKind::Fallthrough);

    for v in 0..total_vars {
        let bid = BindingId(v as u32);
        bindings.push(Binding {
            id: bid,
            name: format!("p{v}"),
            kind: BindingKind::Param,
            declared_type: None,
            rhs_text: utf8_rhs.clone(),
            rhs_identifiers: Vec::new(),
            rhs_literal: None,
            rhs_call: None,
            enclosing_symbol: Some(SymbolId(0)),
            scope: ScopeId(0),
            span: dummy_span(v as u32),
        });
    }

    let sink_call = CallSite {
        id: CallId(0),
        callee: "sink".into(),
        callee_name: "sink".into(),
        receiver: None,
        args: vec![ArgExpr {
            text: "p0, p4999".into(),
            span: dummy_span(6000),
            is_literal: false,
            literal_value: None,
            identifiers: vec!["p0".into(), "p4999".into()],
        }],
        enclosing_symbol: Some(SymbolId(0)),
        scope: ScopeId(0),
        span: dummy_span(6000),
        in_unsafe: false,
        is_method: false,
    };
    cfg.block_mut(blk).calls.push(CallId(0));
    cfg.connect(blk, cfg.exit, EdgeKind::Fallthrough);

    let file = FileIr {
        file: FileId(0),
        path: "cap.rs".into(),
        language: "rust",
        byte_len: 0,
        parse_errors: 0,
        scopes: Vec::new(),
        symbols: Vec::new(),
        imports: Vec::new(),
        calls: vec![sink_call],
        bindings,
        strings: Vec::new(),
        cfgs: vec![cfg],
    };

    let flows = analyze_intra_taint(
        &file,
        &|b| b.kind == BindingKind::Param,
        &|_| false,
        &|_| false,
        &|c| c.callee_name == "sink",
    );
    // p0 is within MAX_TAINT_VARS_PER_BLOCK (4096); p4999 is capped out.
    assert_eq!(flows.len(), 1);
    assert_eq!(flows[0].source_var, "p0");

    // Also exercise source binding UTF-8 truncation (odd byte boundary inside 2-byte chars).
    let mut cfg2 = FunctionCfg::new(SymbolId(0), dummy_span(0));
    let b2 = cfg2.add_block(BlockKind::Basic, dummy_span(1));
    cfg2.connect(cfg2.entry, b2, EdgeKind::Fallthrough);
    cfg2.block_mut(b2).bindings.push(BindingId(0));
    cfg2.block_mut(b2).calls.push(CallId(0));
    cfg2.connect(b2, cfg2.exit, EdgeKind::Fallthrough);
    let file2 = FileIr {
        file: FileId(0),
        path: "utf8.rs".into(),
        language: "rust",
        byte_len: 0,
        parse_errors: 0,
        scopes: Vec::new(),
        symbols: Vec::new(),
        imports: Vec::new(),
        calls: vec![CallSite {
            id: CallId(0),
            callee: "sink".into(),
            callee_name: "sink".into(),
            receiver: None,
            args: vec![ArgExpr {
                text: "s".into(),
                span: dummy_span(2),
                is_literal: false,
                literal_value: None,
                identifiers: vec!["s".into()],
            }],
            enclosing_symbol: Some(SymbolId(0)),
            scope: ScopeId(0),
            span: dummy_span(2),
            in_unsafe: false,
            is_method: false,
        }],
        bindings: vec![Binding {
            id: BindingId(0),
            name: "s".into(),
            kind: BindingKind::Local,
            declared_type: None,
            rhs_text: format!("a{}", "é".repeat(500)),
            rhs_identifiers: Vec::new(),
            rhs_literal: None,
            rhs_call: None,
            enclosing_symbol: Some(SymbolId(0)),
            scope: ScopeId(0),
            span: dummy_span(1),
        }],
        strings: Vec::new(),
        cfgs: vec![cfg2],
    };
    let flows2 = analyze_intra_taint(&file2, &|b| b.name == "s", &|_| false, &|_| false, &|c| {
        c.callee_name == "sink"
    });
    assert_eq!(flows2.len(), 1);
    assert!(flows2[0].trace[0].description.len() <= 300);
}

#[test]
fn deeply_nested_and_giant_expression_strings_are_capped() {
    const CAP: usize = 4096;

    // 1. Python giant string literal & nested call expression
    let giant_str = "é".repeat(6_000); // 12 KiB UTF-8
    let mut py_src = String::from("def f():\n    s = \"");
    py_src.push_str(&giant_str);
    py_src.push_str("\"\n    x = ");
    for _ in 0..80 {
        py_src.push_str("wrap(");
    }
    py_src.push('s');
    for _ in 0..80 {
        py_src.push_str(&format!(", \"{}\")", "z".repeat(120)));
    }
    py_src.push('\n');

    let py = lower_source(FileId(0), "giant.py", "python", &py_src).unwrap();
    for s in &py.strings {
        assert!(
            s.raw.len() <= CAP,
            "string raw exceeded cap: {}",
            s.raw.len()
        );
        assert!(
            s.value.len() <= CAP,
            "string value exceeded cap: {}",
            s.value.len()
        );
    }
    for b in &py.bindings {
        assert!(
            b.rhs_text.len() <= CAP,
            "binding rhs_text exceeded cap: {}",
            b.rhs_text.len()
        );
    }
    for c in &py.calls {
        for a in &c.args {
            assert!(
                a.text.len() <= CAP,
                "arg text exceeded cap: {}",
                a.text.len()
            );
        }
    }

    // 2. Rust giant string and expression
    let mut rs_src = String::from("fn f() {\n    let s = \"");
    rs_src.push_str(&"a".repeat(10_000));
    rs_src.push_str("\";\n    let y = ");
    rs_src.push_str(&"foo(".repeat(40));
    rs_src.push('s');
    rs_src.push_str(&", s)".repeat(40));
    rs_src.push_str(";\n    g(y);\n}\n");

    let rs = lower_source(FileId(1), "giant.rs", "rust", &rs_src).unwrap();
    for s in &rs.strings {
        assert!(s.raw.len() <= CAP);
        assert!(s.value.len() <= CAP);
    }
    for b in &rs.bindings {
        assert!(b.rhs_text.len() <= CAP);
    }
    for c in &rs.calls {
        assert!(c.callee.len() <= CAP);
        for a in &c.args {
            assert!(a.text.len() <= CAP);
        }
    }

    // 3. Normal short strings/expressions remain completely untouched.
    let short = lower_source(
        FileId(2),
        "short.py",
        "python",
        "def f():\n    msg = \"hello world\"\n    print(msg)\n",
    )
    .unwrap();
    assert!(
        short
            .bindings
            .iter()
            .any(|b| b.rhs_text == "\"hello world\"")
    );
    assert!(short.strings.iter().any(|s| s.value == "hello world"));
}

#[test]
fn malformed_ioq_dsl_inputs_terminate_and_enforce_budgets() {
    // Token budget (> 65,536 tokens)
    let many_tokens = "match symbol where name == 1 or ".repeat(10_000);
    assert!(parse_dsl(&many_tokens).is_err());

    // String literal budget (> 65,536 bytes)
    let giant_dsl_str = format!("match symbol where name == \"{}\"", "a".repeat(70_000));
    assert!(parse_dsl(&giant_dsl_str).is_err());

    // AST node budget (> 4,096 nodes)
    let many_nodes = format!(
        "match symbol where name == \"x\"{}",
        " or name == \"x\"".repeat(3_000)
    );
    assert!(parse_dsl(&many_nodes).is_err());

    // Long OR chain right under AST node budget must parse AND drop without stack overflow.
    let long_or = format!(
        "match symbol where name == \"x\"{}",
        " or name == \"x\"".repeat(900)
    );
    let prog = parse_dsl(&long_or).expect("900-clause OR chain should parse cleanly");
    drop(prog);

    // Assorted malformed inputs must never hang or panic.
    let fuzz_cases = [
        "",
        "### comment only",
        "// slash comment\n",
        "query",
        "query :",
        "query q: match",
        "query q: match unknown",
        "query q: match symbol where",
        "query q: match symbol select",
        "query q: match symbol select a, ",
        "query q: match symbol limit -1",
        "query q: match symbol limit 99999999999999999999999",
        "rule r: severity bogus match symbol",
        "rule r: message \"unterminated",
        "rule r: message \"trailing escape\\",
        "rule r: flow",
        "rule r: flow from",
        "rule r: flow from symbol to call",
        "rule r: flow from call through not call where",
        "match symbol where name in [",
        "match symbol where name in [\"a\",",
        "match symbol where calls(",
        "match symbol where calls(\"a\",",
        "match symbol where (((",
        "match symbol where not in [\"a\"]",
        "match symbol where name == 'single\nline'",
        "match symbol where @@@",
        "flow from call to call",
    ];
    for case in fuzz_cases {
        let _ = parse_dsl(case);
    }
}

#[test]
fn pathological_globs_terminate_fast() {
    let text = "a".repeat(30_000);
    let pat = format!("*{}b", "a".repeat(15_000));
    let query = format!("match string where value ~= \"{pat}\"");

    let file = FileIr {
        file: FileId(0),
        path: "glob.txt".into(),
        language: "json",
        byte_len: text.len(),
        parse_errors: 0,
        scopes: Vec::new(),
        symbols: Vec::new(),
        imports: Vec::new(),
        calls: Vec::new(),
        bindings: Vec::new(),
        strings: vec![ironoak_ir::StringLiteral {
            value: text.clone(),
            raw: text,
            span: dummy_span(0),
            enclosing_symbol: None,
            enclosing_call: None,
        }],
        cfgs: Vec::new(),
    };
    let ws = WorkspaceIr::new(vec![file]);

    let start = Instant::now();
    let reports = eval_dsl(&ws, &query).unwrap();
    let elapsed = start.elapsed();

    assert_eq!(reports.len(), 1);
    assert!(reports[0].matches.is_empty());
    assert!(
        elapsed.as_secs() < 5,
        "pathological glob took too long: {elapsed:?}"
    );
}

#[test]
fn path_index_deep_nested_paths_stay_bounded_and_resolve() {
    let deep_dir = vec!["d"; 500].join("/");
    let target_path = format!("{deep_dir}/sub/helper.py");
    let importer_path = format!("{deep_dir}/sub/main.py");

    let target = FileIr {
        file: FileId(0),
        path: target_path,
        language: "python",
        byte_len: 0,
        parse_errors: 0,
        scopes: Vec::new(),
        symbols: Vec::new(),
        imports: Vec::new(),
        calls: Vec::new(),
        bindings: Vec::new(),
        strings: Vec::new(),
        cfgs: Vec::new(),
    };
    let importer = FileIr {
        file: FileId(1),
        path: importer_path,
        language: "python",
        byte_len: 0,
        parse_errors: 0,
        scopes: Vec::new(),
        symbols: Vec::new(),
        imports: vec![Import {
            id: ImportId(0),
            kind: ImportKind::Import,
            module: "sub.helper".into(),
            names: Vec::new(),
            scope: ScopeId(0),
            span: dummy_span(0),
        }],
        calls: Vec::new(),
        bindings: Vec::new(),
        strings: Vec::new(),
        cfgs: Vec::new(),
    };

    let start = Instant::now();
    let ws = WorkspaceIr::new(vec![target, importer]);
    let elapsed = start.elapsed();

    assert!(
        matches!(ws.import_target(FileId(1), ImportId(0)), ImportTarget::Internal(ref ids) if ids == &[FileId(0)]),
        "expected trailing suffix import to still resolve"
    );
    assert!(elapsed.as_secs() < 5);
}
