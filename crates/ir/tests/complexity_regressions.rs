use ironoak_ir::{
    BasicBlock, BlockId, BlockKind, CallId, CfgEdge, EdgeKind, FileId, FileIr, FunctionCfg,
    ImportTarget, Span, SymbolId, WorkspaceIr, analyze_intra_taint, eval_dsl, lower_source,
    parse_dsl,
};
use std::time::Instant;

#[test]
fn large_single_file_calls_strings_bindings_and_enclosing_call_sweep() {
    let n = 2_000usize;
    let mut src = String::with_capacity(n * 48);
    src.push_str("pub fn big(user: &str) {\n");
    for i in 0..n {
        src.push_str(&format!("    let v{i} = helper_{i}(\"str_{i}\");\n"));
    }
    src.push_str("    let nested = outer(inner(\"inner_arg\"), \"outer_arg\");\n");
    src.push_str("}\n");

    let t0 = Instant::now();
    let file = lower_source(FileId(0), "src/big.rs", "rust", &src).unwrap();
    let elapsed = t0.elapsed();

    assert_eq!(file.parse_errors, 0);
    assert_eq!(file.calls.len(), n + 2);
    assert_eq!(file.strings.len(), n + 2);
    assert!(file.bindings.len() > n);
    assert_eq!(file.cfgs.len(), 1);

    // Every string literal inside a call must point to its innermost enclosing call.
    let inner_str = file
        .strings
        .iter()
        .find(|s| s.value == "inner_arg")
        .expect("missing inner_arg string");
    let inner_call = file
        .call(inner_str.enclosing_call.expect("inner_arg enclosing_call"))
        .unwrap();
    assert_eq!(inner_call.callee, "inner");

    let outer_str = file
        .strings
        .iter()
        .find(|s| s.value == "outer_arg")
        .expect("missing outer_arg string");
    let outer_call = file
        .call(outer_str.enclosing_call.expect("outer_arg enclosing_call"))
        .unwrap();
    assert_eq!(outer_call.callee, "outer");

    for i in [0, n / 2, n - 1] {
        let s = file
            .strings
            .iter()
            .find(|s| s.value == format!("str_{i}"))
            .expect("missing string");
        let c = file
            .call(s.enclosing_call.expect("enclosing_call"))
            .unwrap();
        assert_eq!(c.callee, format!("helper_{i}"));

        let b = file
            .bindings
            .iter()
            .find(|b| b.name == format!("v{i}"))
            .expect("missing binding");
        let rhs_c = file.call(b.rhs_call.expect("rhs_call")).unwrap();
        assert_eq!(rhs_c.callee, format!("helper_{i}"));
    }

    assert!(
        elapsed.as_secs() < 15,
        "lowering {n} statements took unexpectedly long: {elapsed:?}"
    );
}

#[test]
fn many_functions_cfg_and_intra_taint_worklist_scale() {
    let fn_count = 600usize;
    let mut src = String::with_capacity(fn_count * 128);
    for i in 0..fn_count {
        src.push_str(&format!(
            "pub fn f{i}(input: &str) {{\n    let a = transform(input);\n    if a != \"\" {{\n        sink(a);\n    }}\n}}\n"
        ));
    }

    let t0 = Instant::now();
    let file = lower_source(FileId(0), "src/many_fns.rs", "rust", &src).unwrap();
    assert_eq!(file.parse_errors, 0);
    assert_eq!(file.cfgs.len(), fn_count);

    let flows = analyze_intra_taint(
        &file,
        &|b| b.kind == ironoak_ir::BindingKind::Param,
        &|_| false,
        &|_| false,
        &|c| c.callee_name == "sink",
    );
    let elapsed = t0.elapsed();

    assert_eq!(flows.len(), fn_count);
    assert!(
        elapsed.as_secs() < 15,
        "lowering + taint over {fn_count} functions took unexpectedly long: {elapsed:?}"
    );

    // Also verify DSL `calls_count` and `calls(...)` pre-indexing yields exact counts.
    let ws = WorkspaceIr::new(vec![file]);
    let reports = eval_dsl(
        &ws,
        r#"
query with_sink:
    match symbol
    where kind == function and calls("sink")
    select name, calls_count
"#,
    )
    .unwrap();
    assert_eq!(reports[0].matches.len(), fn_count);
    assert_eq!(reports[0].matches[0].fields[1].1, "2");
}

#[test]
fn large_rust_workspace_crate_index_and_external_uses() {
    let crate_count = 300usize;
    let mut files = Vec::with_capacity(crate_count + 1);
    for i in 0..crate_count {
        let path = format!("crates/mod-{i}/src/lib.rs");
        let src = format!(
            "use std::collections::HashMap;\nuse serde::Serialize;\nuse missing_ext_{i}::Thing;\npub fn item_{i}() {{}}\n"
        );
        files.push(lower_source(FileId(i as u32), path, "rust", &src).unwrap());
    }
    let consumer_src = "use mod_0::item_0;\nuse mod_150::item_150;\nuse totally_external::Foo;\npub fn run() { item_0(); item_150(); }\n";
    let consumer_id = FileId(crate_count as u32);
    files.push(lower_source(consumer_id, "crates/app/src/main.rs", "rust", consumer_src).unwrap());

    let t0 = Instant::now();
    let ws = WorkspaceIr::new(files);
    let elapsed = t0.elapsed();

    let consumer = ws.file(consumer_id).unwrap();
    assert_eq!(consumer.imports.len(), 3);
    assert_eq!(
        ws.import_target(consumer_id, consumer.imports[0].id),
        ImportTarget::Internal(vec![FileId(0)])
    );
    assert_eq!(
        ws.import_target(consumer_id, consumer.imports[1].id),
        ImportTarget::Internal(vec![FileId(150)])
    );
    assert_eq!(
        ws.import_target(consumer_id, consumer.imports[2].id),
        ImportTarget::External
    );

    // Verify all external imports in the 300 crates stay External.
    for i in 0..crate_count {
        let fid = FileId(i as u32);
        let f = ws.file(fid).unwrap();
        assert_eq!(ws.external_imports(fid).len(), f.imports.len());
    }

    assert!(
        elapsed.as_secs() < 10,
        "WorkspaceIr::new over {crate_count} Rust crates took unexpectedly long: {elapsed:?}"
    );
}

#[test]
fn deep_nesting_does_not_stack_overflow() {
    // Deeply nested Rust blocks / parens / DSL expressions must return gracefully.
    let depth = 400usize;

    let mut rust_src = String::from("pub fn deep() {\n");
    rust_src.push_str(&"{ ".repeat(depth));
    rust_src.push_str("let x = 1;");
    rust_src.push_str(&" }".repeat(depth));
    rust_src.push_str("\n}\n");
    let _ = lower_source(FileId(0), "deep.rs", "rust", &rust_src);

    let mut py_src = String::from("def deep(x):\n");
    py_src.push_str(&"(".repeat(depth));
    py_src.push('x');
    py_src.push_str(&")".repeat(depth));
    py_src.push('\n');
    let _ = lower_source(FileId(1), "deep.py", "python", &py_src);

    let mut ts_src = String::from("function deep(x) { return ");
    ts_src.push_str(&"(".repeat(depth));
    ts_src.push('x');
    ts_src.push_str(&")".repeat(depth));
    ts_src.push_str("; }\n");
    let _ = lower_source(FileId(2), "deep.ts", "typescript", &ts_src);

    let mut dsl_not = String::from("match symbol where ");
    dsl_not.push_str(&"not ".repeat(depth));
    dsl_not.push_str("is_unsafe");
    assert!(parse_dsl(&dsl_not).is_err());

    let mut dsl_paren = String::from("match symbol where ");
    dsl_paren.push_str(&"(".repeat(depth));
    dsl_paren.push_str("is_unsafe");
    dsl_paren.push_str(&")".repeat(depth));
    assert!(parse_dsl(&dsl_paren).is_err());
}

#[test]
fn cyclic_and_long_chain_cfg_taint_worklist_terminates() {
    let n = 400usize;
    let span = Span::default();
    let mut cfg = FunctionCfg::new(SymbolId(0), span);
    let mut prev = cfg.entry;
    for _ in 0..n {
        let blk = cfg.add_block(BlockKind::Basic, span);
        cfg.connect(prev, blk, EdgeKind::Fallthrough);
        prev = blk;
    }
    // Add a loop-back edge to exercise cyclic convergence.
    cfg.connect(prev, BlockId(2), EdgeKind::LoopBack);
    cfg.connect(prev, cfg.exit, EdgeKind::Fallthrough);

    // Ensure disconnected block with empty bindings stays harmless.
    let _orphan = BasicBlock {
        id: BlockId(cfg.blocks.len() as u32),
        kind: BlockKind::Basic,
        span,
        bindings: Vec::new(),
        calls: Vec::new(),
        defs: Vec::new(),
        uses: Vec::new(),
        successors: vec![CfgEdge {
            to: cfg.exit,
            kind: EdgeKind::Fallthrough,
        }],
    };
    cfg.blocks.push(_orphan);

    let file = FileIr {
        file: FileId(0),
        path: "synthetic.rs".into(),
        language: "rust",
        byte_len: 0,
        parse_errors: 0,
        scopes: Vec::new(),
        symbols: Vec::new(),
        imports: Vec::new(),
        calls: vec![ironoak_ir::CallSite {
            id: CallId(0),
            callee: "sink".into(),
            callee_name: "sink".into(),
            receiver: None,
            args: vec![ironoak_ir::ArgExpr {
                text: "user".into(),
                span,
                is_literal: false,
                literal_value: None,
                identifiers: vec!["user".into()],
            }],
            enclosing_symbol: Some(SymbolId(0)),
            scope: ironoak_ir::ScopeId(0),
            span,
            in_unsafe: false,
            is_method: false,
        }],
        bindings: vec![ironoak_ir::Binding {
            id: ironoak_ir::BindingId(0),
            name: "user".into(),
            kind: ironoak_ir::BindingKind::Param,
            declared_type: None,
            rhs_text: String::new(),
            rhs_identifiers: Vec::new(),
            rhs_literal: None,
            rhs_call: None,
            enclosing_symbol: Some(SymbolId(0)),
            scope: ironoak_ir::ScopeId(0),
            span,
        }],
        strings: Vec::new(),
        cfgs: vec![cfg],
    };
    let mut file = file;
    file.cfgs[0].blocks[prev.0 as usize].calls.push(CallId(0));

    let flows = analyze_intra_taint(
        &file,
        &|b| b.kind == ironoak_ir::BindingKind::Param,
        &|_| false,
        &|_| false,
        &|c| c.callee_name == "sink",
    );
    assert_eq!(flows.len(), 1);
    assert_eq!(flows[0].source_var, "user");
}
