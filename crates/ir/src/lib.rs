//! Unified Polyglot Semantic IR, intra-procedural CFG/taint engine, and Query/Rule DSL for Ironoak.
//!
//! Designed as the shared semantic layer underneath downstream code-graph indexers (`ironoak-index`)
//! and SAST engines (`ironoak-sast`). Zero third-party dependencies.

pub mod cfg;
pub mod dsl;
pub mod extract;
pub mod model;
mod resolve;

use std::fs;
use std::path::{Path, PathBuf};

use ironoak::{Language, Limits, ParallelConfig, Parser, parse_polyglot_map};

pub use cfg::{
    BasicBlock, BlockId, BlockKind, CfgEdge, EdgeKind, FunctionCfg, TaintFlow, TaintStep,
    analyze_intra_taint,
};
pub use dsl::{
    DslError, EvalReport, MatchRow, Program, QueryDecl, RuleBody, RuleDecl, Severity, Target,
    eval_dsl, eval_program, parse_dsl,
};
pub use extract::lower_tree;
pub use model::{
    ArgExpr, Binding, BindingId, BindingKind, CallId, CallSite, CallTarget, FileId, FileIr, Import,
    ImportId, ImportKind, ImportTarget, ImportedName, Scope, ScopeId, ScopeKind, Span,
    StringLiteral, Symbol, SymbolId, SymbolKind, SymbolModifiers, Visibility, WorkspaceIr,
};

/// Default directory names skipped by [`lower_directory`].
pub const DEFAULT_SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dataset",
    "artifacts",
    ".venv",
    "venv",
    "__pycache__",
    "dist",
    "build",
];

fn limits_for_source(len: usize) -> Limits {
    Limits::for_source_len(len)
}

/// Parse and lower a single in-memory source string into [`FileIr`].
pub fn lower_source(
    file: FileId,
    path: impl Into<String>,
    language_name: &'static str,
    source: &str,
) -> Result<FileIr, ironoak::Error> {
    let lang = Language::by_name(language_name)
        .ok_or_else(|| ironoak::Error(format!("unknown language: {language_name}")))?;
    let mut parser = Parser::new(lang);
    let tree = parser.parse(source)?;
    Ok(lower_tree(file, path, language_name, &tree))
}

/// Options for walking and lowering a repository directory into [`WorkspaceIr`].
#[derive(Clone, Debug)]
pub struct WalkOptions {
    pub skip_dirs: Vec<String>,
    pub languages: Option<Vec<String>>,
    pub max_file_bytes: usize,
}

impl Default for WalkOptions {
    fn default() -> Self {
        Self {
            skip_dirs: DEFAULT_SKIP_DIRS.iter().map(|s| (*s).to_string()).collect(),
            languages: None,
            max_file_bytes: 8 * 1024 * 1024,
        }
    }
}

/// Walk `root` (file or directory), parse all recognized source files in parallel with Ironoak,
/// and lower them into a [`WorkspaceIr`].
pub fn lower_directory(
    root: impl AsRef<Path>,
    options: &WalkOptions,
) -> Result<WorkspaceIr, String> {
    let root = root.as_ref();
    let mut paths = Vec::new();
    collect_files(root, options, &mut paths)?;
    paths.sort();

    let mut entries: Vec<(String, &'static str, String)> = Vec::with_capacity(paths.len());
    for p in paths {
        let Some(lang_name) = Language::name_for_path(&p) else {
            continue;
        };
        if let Some(ref allow) = options.languages
            && !allow.iter().any(|a| a == lang_name)
        {
            continue;
        }
        let Ok(meta) = fs::metadata(&p) else {
            continue;
        };
        if meta.len() as usize > options.max_file_bytes {
            continue;
        }
        let Ok(content) = fs::read_to_string(&p) else {
            continue;
        };
        let display_path = p
            .strip_prefix(root)
            .ok()
            .filter(|rel| !rel.as_os_str().is_empty())
            .unwrap_or(&p)
            .to_string_lossy()
            .into_owned();
        entries.push((display_path, lang_name, content));
    }

    // Parse and lower all files in parallel using Ironoak's polyglot parallel scheduler.
    let jobs: Vec<(Language<'static>, &str)> = entries
        .iter()
        .map(|(_, lang_name, src)| {
            (
                Language::by_name(lang_name).expect("valid language key"),
                src.as_str(),
            )
        })
        .collect();

    let max_len = entries.iter().map(|(_, _, s)| s.len()).max().unwrap_or(0);
    let config = ParallelConfig {
        limits: limits_for_source(max_len),
        ..ParallelConfig::default()
    };

    let lowered: Vec<Option<FileIr>> = parse_polyglot_map(&jobs, config, |idx, res| {
        let (ref path, lang_name, _) = entries[idx];
        match res {
            Ok(tree) => Some(lower_tree(
                FileId(idx as u32),
                path.clone(),
                lang_name,
                &tree,
            )),
            Err(_) => None,
        }
    });

    let mut files = Vec::with_capacity(lowered.len());
    for item in lowered.into_iter().flatten() {
        let mut f = item;
        let new_id = FileId(files.len() as u32);
        f.file = new_id;
        for s in &mut f.scopes {
            s.span.file = new_id;
        }
        for s in &mut f.symbols {
            s.span.file = new_id;
            s.name_span.file = new_id;
        }
        for imp in &mut f.imports {
            imp.span.file = new_id;
        }
        for c in &mut f.calls {
            c.span.file = new_id;
            for a in &mut c.args {
                a.span.file = new_id;
            }
        }
        for b in &mut f.bindings {
            b.span.file = new_id;
        }
        for s in &mut f.strings {
            s.span.file = new_id;
        }
        files.push(f);
    }

    Ok(WorkspaceIr::new(files))
}

fn collect_files(root: &Path, options: &WalkOptions, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if root.is_file() {
        out.push(root.to_path_buf());
        return Ok(());
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let read_dir = fs::read_dir(&dir)
            .map_err(|e| format!("failed to read directory {}: {e}", dir.display()))?;
        for entry in read_dir {
            let entry = entry.map_err(|e| e.to_string())?;
            let p = entry.path();
            let file_name = entry.file_name();
            let name = file_name.to_string_lossy();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if options.skip_dirs.iter().any(|s| s == name.as_ref()) {
                    continue;
                }
                stack.push(p);
            } else if ft.is_file() {
                out.push(p);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowers_polyglot_sources_and_evaluates_dsl_queries_and_taint_rules() {
        let rust_src = r#"
use std::process::Command;

pub struct Runner;

impl Runner {
    #[test]
    pub fn test_helper(&self) {
        let _ = self.run("echo ok");
    }

    pub unsafe fn run(&self, user_cmd: &str) -> i32 {
        let cmd = format_cmd(user_cmd);
        let status = exec_shell(cmd);
        if status != 0 {
            return status;
        }
        0
    }
}
"#;
        let py_src = r#"
import os

def unsafe_endpoint(user_input: str):
    cmd = "ls " + user_input
    return os.system(cmd)

def safe_endpoint(user_input: str):
    cleaned = sanitize(user_input)
    return os.system(cleaned)
"#;
        let asm_src = r#"
.text
.globl ENTRY(ironoak_parse)
ENTRY(ironoak_parse):
    bl helper_fn
    ret
"#;

        let f0 = lower_source(FileId(0), "src/runner.rs", "rust", rust_src).unwrap();
        let f1 = lower_source(FileId(1), "app/views.py", "python", py_src).unwrap();
        let f2 = lower_source(FileId(2), "asm/core.S", "asm", asm_src).unwrap();

        assert_eq!(f0.parse_errors, 0);
        assert_eq!(f1.parse_errors, 0);
        assert_eq!(f2.parse_errors, 0);

        let ws = WorkspaceIr::new(vec![f0, f1, f2]);

        let dsl = r#"
query public_unsafe:
    match symbol
    where lang == "rust" and kind == method and has_modifier(unsafe)
    select qualified_name, visibility, param_count

query asm_exports:
    match symbol
    where lang == "asm" and kind == label and has_modifier(exported)
    select name

rule cmd_injection:
    severity critical
    message "Untrusted parameter reaches command execution sink"
    flow
        from binding where kind == param
        through not call where callee_name == "sanitize"
        to call where callee_name in ["system", "exec_shell"]
"#;

        let reports = eval_dsl(&ws, dsl).unwrap();
        assert_eq!(reports.len(), 3);

        // 1. Rust public unsafe method found
        assert_eq!(reports[0].matches.len(), 1);
        assert_eq!(reports[0].matches[0].fields[0].1, "Runner::run");

        // 2. Assembly exported label found
        assert_eq!(reports[1].matches.len(), 1);
        assert_eq!(reports[1].matches[0].fields[0].1, "ENTRY(ironoak_parse)");

        // 3. Taint flow finds both Runner::run -> exec_shell AND unsafe_endpoint -> os.system,
        //    while safe_endpoint is sanitized!
        assert_eq!(reports[2].matches.len(), 2, "{}", reports[2].format_table());
        let fns: Vec<&str> = reports[2]
            .matches
            .iter()
            .map(|m| m.fields[0].1.as_str())
            .collect();
        assert!(fns.contains(&"Runner::run"));
        assert!(fns.contains(&"unsafe_endpoint"));
        assert!(!fns.contains(&"safe_endpoint"));
    }

    #[test]
    fn yaml_github_actions_and_gitlab_ci_semantic_ir() {
        let gha_src = r#"
name: CI
jobs:
  build:
    runs-on: ubuntu-24.04
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      - name: Cache
        with:
          key: ${{ hashFiles('**/Cargo.lock') }}
      - name: Test
        run: |
          echo "PR: ${{ github.event.pull_request.title }}"
"#;
        let gitlab_src = r#"
include:
  - local: .gitlab/ci/base.gitlab-ci.yml

.rust_template: &rust_base
  script:
    - cargo test

test:rust:
  <<: *rust_base
  rules: !reference [.default_rules, rules]
  script:
    - cargo clippy
"#;

        let gha = lower_source(FileId(10), ".github/workflows/ci.yml", "yaml", gha_src).unwrap();
        assert_eq!(gha.parse_errors, 0);
        assert!(
            gha.symbols
                .iter()
                .any(|s| s.name == "build" && s.attributes.iter().any(|a| a == "job")),
            "expected GitHub Actions job symbol `build`"
        );
        assert!(
            gha.imports
                .iter()
                .any(|i| i.module == "actions/checkout@v4"),
            "expected `uses: actions/checkout@v4` import"
        );
        assert!(
            gha.calls.iter().any(|c| c.callee_name == "hashFiles"),
            "expected `${{{{ hashFiles(...) }}}}` call"
        );
        assert!(
            gha.calls.iter().any(|c| c.callee_name == "run"),
            "expected `run:` execution sink call"
        );

        let gl = lower_source(FileId(11), ".gitlab-ci.yml", "yaml", gitlab_src).unwrap();
        assert_eq!(gl.parse_errors, 0);
        assert!(
            gl.symbols
                .iter()
                .any(|s| s.name == ".rust_template" && s.attributes.iter().any(|a| a == "template")),
            "expected GitLab CI hidden template symbol `.rust_template`"
        );
        assert!(
            gl.imports
                .iter()
                .any(|i| i.module == ".gitlab/ci/base.gitlab-ci.yml"),
            "expected GitLab CI `local:` include import"
        );
        assert!(
            gl.imports.iter().any(|i| i.module == ".default_rules"),
            "expected GitLab CI `!reference` target import"
        );
        assert!(
            gl.calls.iter().any(|c| c.callee == "!reference"),
            "expected GitLab CI `!reference` call"
        );
    }

    #[test]
    fn dockerfile_ruby_kotlin_swift_semantic_ir() {
        let df_src =
            "FROM rust:1.85 AS builder\nENV RUSTFLAGS=\"-D warnings\"\nUSER root\nRUN cargo test\n";
        let df = lower_source(FileId(20), "Dockerfile", "dockerfile", df_src).unwrap();
        assert_eq!(df.parse_errors, 0);
        assert!(df.imports.iter().any(|i| i.module == "rust:1.85"));
        assert!(df.symbols.iter().any(|s| s.name == "builder"));
        assert!(df.calls.iter().any(|c| c.callee == "RUN"));
        assert!(
            df.bindings
                .iter()
                .any(|b| b.name == "USER" && b.rhs_text == "root")
        );

        let rb_src = "require 'json'\nmodule App\n  class Service\n    def self.run(cmd)\n      system(cmd)\n    end\n  end\nend\n";
        let rb = lower_source(FileId(21), "app/service.rb", "ruby", rb_src).unwrap();
        assert_eq!(rb.parse_errors, 0);
        assert!(rb.imports.iter().any(|i| i.module == "json"));
        assert!(rb.symbols.iter().any(|s| s.name == "Service"));
        assert!(rb.symbols.iter().any(|s| s.name == "run"));
        assert!(rb.calls.iter().any(|c| c.callee == "system"));

        let kt_src = "package demo\nimport kotlinx.coroutines.Dispatchers\nclass Repo {\n  suspend fun fetch(id: String) { println(id) }\n}\n";
        let kt = lower_source(FileId(22), "Repo.kt", "kotlin", kt_src).unwrap();
        assert_eq!(kt.parse_errors, 0);
        assert!(
            kt.imports
                .iter()
                .any(|i| i.module == "kotlinx.coroutines.Dispatchers")
        );
        assert!(kt.symbols.iter().any(|s| s.name == "Repo"));
        assert!(kt.symbols.iter().any(|s| s.name == "fetch"));
        assert!(kt.calls.iter().any(|c| c.callee == "println"));

        let sw_src = "import Foundation\npublic actor Store {\n  public func load(key: String) async { print(key) }\n}\n";
        let sw = lower_source(FileId(23), "Store.swift", "swift", sw_src).unwrap();
        assert_eq!(sw.parse_errors, 0);
        assert!(sw.imports.iter().any(|i| i.module == "Foundation"));
        assert!(sw.symbols.iter().any(|s| s.name == "Store"));
        assert!(sw.symbols.iter().any(|s| s.name == "load"));
        assert!(sw.calls.iter().any(|c| c.callee == "print"));
    }
}
