//! Multi-file polyglot `ImportTarget` and `CallTarget` resolution tests.

use ironoak_ir::{CallTarget, FileId, ImportTarget, SymbolKind, WorkspaceIr, lower_source};

fn find_sym(ws: &WorkspaceIr, file_id: FileId, name: &str) -> ironoak_ir::SymbolId {
    ws.file(file_id)
        .expect("file exists")
        .symbols
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("symbol `{name}` not found in {file_id:?}"))
        .id
}

fn find_call(ws: &WorkspaceIr, file_id: FileId, callee: &str) -> ironoak_ir::CallId {
    ws.file(file_id)
        .expect("file exists")
        .calls
        .iter()
        .find(|c| c.callee == callee)
        .unwrap_or_else(|| panic!("call `{callee}` not found in {file_id:?}"))
        .id
}

fn find_import(ws: &WorkspaceIr, file_id: FileId, module: &str) -> ironoak_ir::ImportId {
    ws.file(file_id)
        .expect("file exists")
        .imports
        .iter()
        .find(|i| i.module == module)
        .unwrap_or_else(|| panic!("import `{module}` not found in {file_id:?}"))
        .id
}

#[test]
fn resolves_python_relative_and_module_imports_and_external_boundary() {
    let init = lower_source(FileId(0), "pkg/__init__.py", "python", "").unwrap();
    let utils = lower_source(
        FileId(1),
        "pkg/utils.py",
        "python",
        "def parse(data):\n    return data.strip()\n",
    )
    .unwrap();
    let core = lower_source(
        FileId(2),
        "pkg/core.py",
        "python",
        "def engine_run(x):\n    return x\n",
    )
    .unwrap();
    let main = lower_source(
        FileId(3),
        "pkg/sub/main.py",
        "python",
        r#"
from ..utils import parse as local_parse
from .. import core
import pkg.core as pc
import json
import foo

def run(x):
    a = local_parse(x)
    b = pc.engine_run(a)
    c = foo.parse(b)
    return json.loads(c)
"#,
    )
    .unwrap();
    let unrelated = lower_source(
        FileId(4),
        "other/parser.py",
        "python",
        "def parse(raw):\n    return raw\n",
    )
    .unwrap();

    let ws = WorkspaceIr::new(vec![init, utils, core, main, unrelated]);

    let imp_utils = find_import(&ws, FileId(3), "..utils");
    assert_eq!(
        ws.import_target(FileId(3), imp_utils),
        ImportTarget::Internal(vec![FileId(1)])
    );

    let imp_rel_core = find_import(&ws, FileId(3), "..");
    assert_eq!(
        ws.import_target(FileId(3), imp_rel_core),
        ImportTarget::Internal(vec![FileId(0), FileId(2)])
    );

    let imp_abs_core = find_import(&ws, FileId(3), "pkg.core");
    assert_eq!(
        ws.import_target(FileId(3), imp_abs_core),
        ImportTarget::Internal(vec![FileId(2)])
    );

    let imp_json = find_import(&ws, FileId(3), "json");
    assert_eq!(
        ws.import_target(FileId(3), imp_json),
        ImportTarget::External
    );

    let imp_foo = find_import(&ws, FileId(3), "foo");
    assert_eq!(ws.import_target(FileId(3), imp_foo), ImportTarget::External);

    // Check internal_imports / external_imports helpers.
    assert_eq!(ws.internal_imports(FileId(3)).len(), 3);
    assert_eq!(ws.external_imports(FileId(3)).len(), 2);

    // Aliased internal call resolves to pkg/utils.py::parse, NOT other/parser.py::parse.
    let call_local_parse = find_call(&ws, FileId(3), "local_parse");
    let utils_parse_sym = find_sym(&ws, FileId(1), "parse");
    let unrelated_parse_sym = find_sym(&ws, FileId(4), "parse");
    assert_eq!(
        ws.call_target(FileId(3), call_local_parse),
        &CallTarget::Internal(FileId(1), utils_parse_sym)
    );

    // Aliased module call pc.engine_run resolves to pkg/core.py::engine_run.
    let call_engine = find_call(&ws, FileId(3), "pc.engine_run");
    let engine_sym = find_sym(&ws, FileId(2), "engine_run");
    assert_eq!(
        ws.call_target(FileId(3), call_engine),
        &CallTarget::Internal(FileId(2), engine_sym)
    );

    // Regression: externally imported foo.parse() must NOT link to pkg/utils.py::parse or other/parser.py::parse!
    let call_foo_parse = find_call(&ws, FileId(3), "foo.parse");
    assert_eq!(
        ws.call_target(FileId(3), call_foo_parse),
        &CallTarget::External {
            import: Some(imp_foo),
            module: Some("foo".to_string()),
        }
    );

    let call_json = find_call(&ws, FileId(3), "json.loads");
    assert_eq!(
        ws.call_target(FileId(3), call_json),
        &CallTarget::External {
            import: Some(imp_json),
            module: Some("json".to_string()),
        }
    );

    // Verify resolved_callers excludes the external foo.parse() call.
    assert_eq!(
        ws.resolved_callers(FileId(1), utils_parse_sym),
        vec![(FileId(3), call_local_parse)]
    );
    assert!(
        ws.resolved_callers(FileId(4), unrelated_parse_sym)
            .is_empty()
    );

    // external_calls contains foo.parse and json.loads (and x.strip if emitted).
    let ext_ids: Vec<_> = ws
        .external_calls(FileId(3))
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert!(ext_ids.contains(&call_foo_parse));
    assert!(ext_ids.contains(&call_json));
}

#[test]
fn resolves_js_ts_extensions_index_cjs_require_and_aliases() {
    let utils = lower_source(
        FileId(0),
        "src/utils.ts",
        "typescript",
        "export function format(v: string): string { return v.trim(); }\n",
    )
    .unwrap();
    let idx = lower_source(
        FileId(1),
        "src/components/index.tsx",
        "typescript",
        "export function render(s: string): string { return s; }\n",
    )
    .unwrap();
    let app = lower_source(
        FileId(2),
        "src/app/page.ts",
        "typescript",
        r#"
import { format as fmt } from '../utils';
import { render } from '../components';
import * as ext from 'ext-lib';
const localUtils = require('../utils.js');
const fs = require('node:fs');

export function main(input: string) {
    const a = fmt(input);
    const b = render(a);
    const c = localUtils.format(b);
    const d = ext.format(c);
    return fs.readFileSync(d);
}
"#,
    )
    .unwrap();

    let ws = WorkspaceIr::new(vec![utils, idx, app]);

    assert_eq!(
        ws.import_target(FileId(2), find_import(&ws, FileId(2), "../utils")),
        ImportTarget::Internal(vec![FileId(0)])
    );
    assert_eq!(
        ws.import_target(FileId(2), find_import(&ws, FileId(2), "../components")),
        ImportTarget::Internal(vec![FileId(1)])
    );
    assert_eq!(
        ws.import_target(FileId(2), find_import(&ws, FileId(2), "../utils.js")),
        ImportTarget::Internal(vec![FileId(0)])
    );
    let imp_ext = find_import(&ws, FileId(2), "ext-lib");
    assert_eq!(ws.import_target(FileId(2), imp_ext), ImportTarget::External);
    let imp_fs = find_import(&ws, FileId(2), "node:fs");
    assert_eq!(ws.import_target(FileId(2), imp_fs), ImportTarget::External);

    let format_sym = find_sym(&ws, FileId(0), "format");
    let render_sym = find_sym(&ws, FileId(1), "render");
    assert_eq!(
        ws.call_target(FileId(2), find_call(&ws, FileId(2), "fmt")),
        &CallTarget::Internal(FileId(0), format_sym)
    );
    assert_eq!(
        ws.call_target(FileId(2), find_call(&ws, FileId(2), "render")),
        &CallTarget::Internal(FileId(1), render_sym)
    );
    assert_eq!(
        ws.call_target(FileId(2), find_call(&ws, FileId(2), "localUtils.format")),
        &CallTarget::Internal(FileId(0), format_sym)
    );
    // Regression: namespace-imported external `ext.format()` must NOT link to internal `format`.
    assert_eq!(
        ws.call_target(FileId(2), find_call(&ws, FileId(2), "ext.format")),
        &CallTarget::External {
            import: Some(imp_ext),
            module: Some("ext-lib".to_string()),
        }
    );
}

#[test]
fn resolves_rust_go_java_c_and_php_imports_and_calls() {
    // Rust: crate::, super::, mod.rs, alias, external std::
    let rs_lib =
        lower_source(FileId(0), "crates/app/src/lib.rs", "rust", "pub mod net;\n").unwrap();
    let rs_util = lower_source(
        FileId(1),
        "crates/app/src/util.rs",
        "rust",
        "pub fn parse(s: &str) -> &str { s }\n",
    )
    .unwrap();
    let rs_net = lower_source(
        FileId(2),
        "crates/app/src/net/mod.rs",
        "rust",
        "use crate::util::parse as local_parse;\nuse std::fs;\npub fn run(s: &str) { let _ = local_parse(s); let _ = fs::read(s); }\n",
    )
    .unwrap();

    // Go: domain-prefixed internal package dir vs external package
    let go_auth = lower_source(
        FileId(3),
        "pkg/auth/auth.go",
        "go",
        "package auth\nfunc Verify(t string) bool { return true }\n",
    )
    .unwrap();
    let go_main = lower_source(
        FileId(4),
        "cmd/server/main.go",
        "go",
        "package main\nimport \"github.com/acme/repo/pkg/auth\"\nimport \"extpkg/fmt\"\nfunc main() { auth.Verify(\"x\"); fmt.Verify(\"y\") }\n",
    )
    .unwrap();

    // Java: dotted class, wildcard, external
    let java_svc = lower_source(
        FileId(5),
        "src/com/acme/AuthService.java",
        "java",
        "package com.acme;\npublic class AuthService { public void login() {} }\n",
    )
    .unwrap();
    let java_ctrl = lower_source(
        FileId(6),
        "src/com/acme/web/Controller.java",
        "java",
        "package com.acme.web;\nimport com.acme.AuthService;\nimport java.util.List;\npublic class Controller { void handle() {} }\n",
    )
    .unwrap();

    // C: relative `#include "local.h"` & nested `#include "net/socket.h"` vs `<stdio.h>`
    let c_local = lower_source(
        FileId(7),
        "src/local.h",
        "c",
        "int local_add(int a, int b) { return a + b; }\n",
    )
    .unwrap();
    let c_sock = lower_source(
        FileId(8),
        "include/net/socket.h",
        "c",
        "int sock_open(void) { return 0; }\n",
    )
    .unwrap();
    let c_main = lower_source(
        FileId(9),
        "src/main.c",
        "c",
        "#include \"local.h\"\n#include \"net/socket.h\"\n#include <stdio.h>\nint main(void) { local_add(1, 2); sock_open(); return 0; }\n",
    )
    .unwrap();

    // PHP: PSR-4 `App\Services\Auth` -> `app/services/auth.php` vs external vendor package
    let php_auth = lower_source(
        FileId(10),
        "app/services/auth.php",
        "php_only",
        "class Auth { public static function verify() { return true; } }\n",
    )
    .unwrap();
    let php_ctrl = lower_source(
        FileId(11),
        "app/controllers/home.php",
        "php_only",
        "use App\\Services\\Auth as AuthSvc;\nuse Vendor\\Pkg\\Client;\nclass Home { public function index() { AuthSvc::verify(); Client::verify(); } }\n",
    )
    .unwrap();

    let ws = WorkspaceIr::new(vec![
        rs_lib, rs_util, rs_net, go_auth, go_main, java_svc, java_ctrl, c_local, c_sock, c_main,
        php_auth, php_ctrl,
    ]);

    // Rust assertions
    assert_eq!(
        ws.import_target(FileId(2), find_import(&ws, FileId(2), "crate::util::parse")),
        ImportTarget::Internal(vec![FileId(1)])
    );
    let imp_std_fs = find_import(&ws, FileId(2), "std::fs");
    assert_eq!(
        ws.import_target(FileId(2), imp_std_fs),
        ImportTarget::External
    );
    assert_eq!(
        ws.call_target(FileId(2), find_call(&ws, FileId(2), "local_parse")),
        &CallTarget::Internal(FileId(1), find_sym(&ws, FileId(1), "parse"))
    );
    assert_eq!(
        ws.call_target(FileId(2), find_call(&ws, FileId(2), "fs::read")),
        &CallTarget::External {
            import: Some(imp_std_fs),
            module: Some("std::fs".to_string()),
        }
    );

    // Go assertions
    assert_eq!(
        ws.import_target(
            FileId(4),
            find_import(&ws, FileId(4), "github.com/acme/repo/pkg/auth")
        ),
        ImportTarget::Internal(vec![FileId(3)])
    );
    let imp_go_ext = find_import(&ws, FileId(4), "extpkg/fmt");
    assert_eq!(
        ws.import_target(FileId(4), imp_go_ext),
        ImportTarget::External
    );
    assert_eq!(
        ws.call_target(FileId(4), find_call(&ws, FileId(4), "auth.Verify")),
        &CallTarget::Internal(FileId(3), find_sym(&ws, FileId(3), "Verify"))
    );
    assert_eq!(
        ws.call_target(FileId(4), find_call(&ws, FileId(4), "fmt.Verify")),
        &CallTarget::External {
            import: Some(imp_go_ext),
            module: Some("extpkg/fmt".to_string()),
        }
    );

    // Java assertions
    assert_eq!(
        ws.import_target(
            FileId(6),
            find_import(&ws, FileId(6), "com.acme.AuthService")
        ),
        ImportTarget::Internal(vec![FileId(5)])
    );
    assert_eq!(
        ws.import_target(FileId(6), find_import(&ws, FileId(6), "java.util.List")),
        ImportTarget::External
    );

    // C assertions
    assert_eq!(
        ws.import_target(FileId(9), find_import(&ws, FileId(9), "local.h")),
        ImportTarget::Internal(vec![FileId(7)])
    );
    assert_eq!(
        ws.import_target(FileId(9), find_import(&ws, FileId(9), "net/socket.h")),
        ImportTarget::Internal(vec![FileId(8)])
    );
    assert_eq!(
        ws.import_target(FileId(9), find_import(&ws, FileId(9), "stdio.h")),
        ImportTarget::External
    );
    assert_eq!(
        ws.call_target(FileId(9), find_call(&ws, FileId(9), "local_add")),
        &CallTarget::Internal(FileId(7), find_sym(&ws, FileId(7), "local_add"))
    );
    assert_eq!(
        ws.call_target(FileId(9), find_call(&ws, FileId(9), "sock_open")),
        &CallTarget::Internal(FileId(8), find_sym(&ws, FileId(8), "sock_open"))
    );

    // PHP assertions
    assert_eq!(
        ws.import_target(
            FileId(11),
            find_import(&ws, FileId(11), "App\\Services\\Auth")
        ),
        ImportTarget::Internal(vec![FileId(10)])
    );
    let imp_php_ext = find_import(&ws, FileId(11), "Vendor\\Pkg\\Client");
    assert_eq!(
        ws.import_target(FileId(11), imp_php_ext),
        ImportTarget::External
    );
    assert_eq!(
        ws.call_target(FileId(11), find_call(&ws, FileId(11), "AuthSvc::verify")),
        &CallTarget::Internal(FileId(10), find_sym(&ws, FileId(10), "verify"))
    );
    assert_eq!(
        ws.call_target(FileId(11), find_call(&ws, FileId(11), "Client::verify")),
        &CallTarget::External {
            import: Some(imp_php_ext),
            module: Some("Vendor\\Pkg\\Client".to_string()),
        }
    );
}

#[test]
fn resolves_priority_order_self_dispatch_ambiguous_and_builtin_external() {
    let f0 = lower_source(
        FileId(0),
        "app/alpha.py",
        "python",
        r#"
class Alpha:
    def helper(self):
        return 1
    def run(self):
        return self.helper()

class Beta:
    def helper(self):
        return 2
"#,
    )
    .unwrap();
    let f1 = lower_source(
        FileId(1),
        "app/dup1.py",
        "python",
        "def dispatch():\n    return 1\n",
    )
    .unwrap();
    let f2 = lower_source(
        FileId(2),
        "app/dup2.py",
        "python",
        "def dispatch():\n    return 2\n",
    )
    .unwrap();
    let f3 = lower_source(
        FileId(3),
        "app/caller.py",
        "python",
        "def go():\n    dispatch()\n    unknown_builtin()\n",
    )
    .unwrap();

    let ws = WorkspaceIr::new(vec![f0, f1, f2, f3]);

    // Same-file `self.helper()` resolves to Alpha.helper, not Beta.helper.
    let alpha_helper = ws
        .file(FileId(0))
        .unwrap()
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Method && s.qualified_name == "Alpha.helper")
        .unwrap()
        .id;
    let self_call = find_call(&ws, FileId(0), "self.helper");
    assert_eq!(
        ws.call_target(FileId(0), self_call),
        &CallTarget::Internal(FileId(0), alpha_helper)
    );

    // Unqualified workspace fallback with 2 matching defs -> Ambiguous.
    let dup1 = find_sym(&ws, FileId(1), "dispatch");
    let dup2 = find_sym(&ws, FileId(2), "dispatch");
    let call_dispatch = find_call(&ws, FileId(3), "dispatch");
    assert_eq!(
        ws.call_target(FileId(3), call_dispatch),
        &CallTarget::Ambiguous(vec![(FileId(1), dup1), (FileId(2), dup2)])
    );
    assert_eq!(
        ws.resolved_callers(FileId(1), dup1),
        vec![(FileId(3), call_dispatch)]
    );
    assert_eq!(
        ws.resolved_callers(FileId(2), dup2),
        vec![(FileId(3), call_dispatch)]
    );

    // Unresolved builtin -> External { import: None, module: None }.
    let call_unknown = find_call(&ws, FileId(3), "unknown_builtin");
    assert_eq!(
        ws.call_target(FileId(3), call_unknown),
        &CallTarget::External {
            import: None,
            module: None,
        }
    );
}

#[test]
fn rust_crate_scoping_and_local_declared_type_prevent_false_cross_crate_links() {
    let crate_a = lower_source(
        FileId(0),
        "crates/a/src/lib.rs",
        "rust",
        r#"
pub fn use_external(opt: Option<i32>) -> i32 {
    let s = HashSet::new();
    s.insert(1);
    let p = Parser::new();
    p.parse();
    let other = get_untyped();
    other.unwrap();
    opt.unwrap()
}
"#,
    )
    .unwrap();
    let crate_b = lower_source(
        FileId(1),
        "crates/b/src/lib.rs",
        "rust",
        r#"
pub struct Ctx;
impl Ctx {
    pub fn unwrap(&self) {}
    pub fn insert(&self, _v: i32) {}
}
"#,
    )
    .unwrap();
    let crate_a_parser = lower_source(
        FileId(2),
        "crates/a/src/parser.rs",
        "rust",
        r#"
pub struct Parser;
impl Parser {
    pub fn new() -> Self { Self }
    pub fn parse(&self) {}
}
"#,
    )
    .unwrap();
    let ws = WorkspaceIr::new(vec![crate_a, crate_b, crate_a_parser]);

    // `opt: Option<i32>` -> `opt.unwrap()` resolves via declared_type to External(module: Some("Option")).
    let unwrap_call = find_call(&ws, FileId(0), "opt.unwrap");
    assert_eq!(
        ws.call_target(FileId(0), unwrap_call),
        &CallTarget::External {
            import: None,
            module: Some("Option".into()),
        }
    );

    // Untyped `other.unwrap()` in crate `a` must NOT fall back to `Ctx::unwrap` in crate `b`.
    let untyped_unwrap = find_call(&ws, FileId(0), "other.unwrap");
    assert_eq!(
        ws.call_target(FileId(0), untyped_unwrap),
        &CallTarget::External {
            import: None,
            module: None,
        }
    );

    // `let s = HashSet::new(); s.insert(1)` must resolve to External(module: Some("HashSet")),
    // NOT `Ctx::insert` in crate `b`.
    let insert_call = find_call(&ws, FileId(0), "s.insert");
    assert_eq!(
        ws.call_target(FileId(0), insert_call),
        &CallTarget::External {
            import: None,
            module: Some("HashSet".into()),
        }
    );

    // `let p = Parser::new(); p.parse()` must resolve to `Parser::parse` inside crate `a`.
    let parse_sym = ws
        .file(FileId(2))
        .unwrap()
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Method && s.name == "parse")
        .unwrap()
        .id;
    let parse_call = find_call(&ws, FileId(0), "p.parse");
    assert_eq!(
        ws.call_target(FileId(0), parse_call),
        &CallTarget::Internal(FileId(2), parse_sym)
    );
}

#[test]
fn static_external_types_field_delegation_and_cross_file_private_methods() {
    let f_main = lower_source(
        FileId(0),
        "crates/demo/src/a.rs",
        "rust",
        r#"
pub struct Builder;
impl Builder {
    pub fn new() -> Self {
        let _ = Vec::new();
        let _ = HashMap::new();
        Self
    }
}

pub struct Wrapper {
    inner: usize,
}
impl Wrapper {
    pub fn shrink(&mut self) {
        self.inner.shrink();
    }
}

pub struct Inner;
impl Inner {
    pub fn width(&self) -> usize { 4 }
}

pub struct Outer {
    kind: Inner,
}
impl Outer {
    pub fn width(&self) -> usize {
        self.kind.width()
    }
}

pub fn use_iter(chars: &mut std::str::Chars<'_>) {
    let _ = chars.next().unwrap();
    let _ = make_iter().unwrap();
}
"#,
    )
    .unwrap();
    let f_other = lower_source(
        FileId(1),
        "crates/demo/src/b.rs",
        "rust",
        r#"
pub struct Ctx;
impl Ctx {
    pub(super) fn unwrap(&self) {}
    fn priv_helper(&self) {}
}
"#,
    )
    .unwrap();
    let ws = WorkspaceIr::new(vec![f_main, f_other]);

    // 1. External PascalCase static path calls must NOT resolve to `Builder::new`.
    let vec_new = find_call(&ws, FileId(0), "Vec::new");
    assert_eq!(
        ws.call_target(FileId(0), vec_new),
        &CallTarget::External {
            import: None,
            module: Some("Vec".into()),
        }
    );
    let map_new = find_call(&ws, FileId(0), "HashMap::new");
    assert_eq!(
        ws.call_target(FileId(0), map_new),
        &CallTarget::External {
            import: None,
            module: Some("HashMap".into()),
        }
    );

    // 2. Delegated field call `self.inner.shrink()` must NOT self-link to `Wrapper::shrink`.
    let shrink_call = find_call(&ws, FileId(0), "self.inner.shrink");
    assert_eq!(
        ws.call_target(FileId(0), shrink_call),
        &CallTarget::External {
            import: None,
            module: None,
        }
    );

    // 3. Delegated `self.kind.width()` resolves to `Inner::width`, NOT `Outer::width`.
    let inner_width = ws
        .file(FileId(0))
        .unwrap()
        .symbols
        .iter()
        .find(|s| s.qualified_name == "Inner::width")
        .unwrap()
        .id;
    let width_call = find_call(&ws, FileId(0), "self.kind.width");
    assert_eq!(
        ws.call_target(FileId(0), width_call),
        &CallTarget::Internal(FileId(0), inner_width)
    );

    // 4a. `chars.next().unwrap()` resolves via declared_type to External(module: Some("Chars")).
    let unwrap_call = find_call(&ws, FileId(0), "chars.next().unwrap");
    assert_eq!(
        ws.call_target(FileId(0), unwrap_call),
        &CallTarget::External {
            import: None,
            module: Some("Chars".into()),
        }
    );

    // 4b. Untyped `make_iter().unwrap()` must NOT resolve to `pub(super) fn unwrap` in `b.rs`.
    let untyped_unwrap = find_call(&ws, FileId(0), "make_iter().unwrap");
    assert_eq!(
        ws.call_target(FileId(0), untyped_unwrap),
        &CallTarget::External {
            import: None,
            module: None,
        }
    );
}

#[test]
fn rust_free_call_inside_impl_does_not_shadow_with_method() {
    let src = r#"
fn lit_or_id(x: i32) -> i32 {
    x + 1
}

struct Ctx;

impl Ctx {
    fn lit_or_id(&self, x: i32) -> i32 {
        lit_or_id(x)
    }
}
"#;
    let file = lower_source(FileId(0), "src/lib.rs", "rust", src).unwrap();
    assert_eq!(file.parse_errors, 0);
    let ws = WorkspaceIr::new(vec![file]);

    let free_fn = ws
        .file(FileId(0))
        .unwrap()
        .symbols
        .iter()
        .find(|s| s.name == "lit_or_id" && s.parent.is_none())
        .expect("free lit_or_id")
        .id;
    let call = find_call(&ws, FileId(0), "lit_or_id");
    assert_eq!(
        ws.call_target(FileId(0), call),
        &CallTarget::Internal(FileId(0), free_fn),
        "unqualified `lit_or_id(x)` inside `impl Ctx` must resolve to free fn, not `Ctx::lit_or_id`"
    );
}

#[test]
fn use_super_star_does_not_cause_self_link_on_delegated_field_call() {
    let src = r#"
struct Error(Inner);
struct Inner;

impl Error {
    fn fmt(&self, out: &mut String) {
        self.0.fmt(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
}
"#;
    let file = lower_source(FileId(0), "crates/core/src/lib.rs", "rust", src).unwrap();
    assert_eq!(file.parse_errors, 0);
    let ws = WorkspaceIr::new(vec![file]);

    let call = find_call(&ws, FileId(0), "self.0.fmt");
    assert_eq!(
        ws.call_target(FileId(0), call),
        &CallTarget::External {
            import: None,
            module: None,
        },
        "`self.0.fmt` must not self-link to `Error::fmt` even with `use super::*;`"
    );
}

#[test]
fn cross_crate_qualified_static_call_resolves_to_named_type() {
    let grammar = lower_source(
        FileId(0),
        "crates/grammar/src/codec.rs",
        "rust",
        r#"
pub struct OwnedGrammar;

impl OwnedGrammar {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let _ = bytes;
        Some(Self)
    }
}
"#,
    )
    .unwrap();
    let host = lower_source(
        FileId(1),
        "crates/host/src/lib.rs",
        "rust",
        r#"
pub struct PrecompiledGrammar;

impl PrecompiledGrammar {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let _ = bytes;
        Some(Self)
    }
}

pub fn load(bytes: &[u8]) {
    let _ = ironoak_grammar::OwnedGrammar::from_bytes(bytes);
    let _ = PrecompiledGrammar::from_bytes(bytes);
}
"#,
    )
    .unwrap();
    let ws = WorkspaceIr::new(vec![grammar, host]);

    let owned_from_bytes = ws
        .file(FileId(0))
        .unwrap()
        .symbols
        .iter()
        .find(|s| s.qualified_name == "OwnedGrammar::from_bytes")
        .expect("OwnedGrammar::from_bytes")
        .id;
    let precompiled_from_bytes = ws
        .file(FileId(1))
        .unwrap()
        .symbols
        .iter()
        .find(|s| s.qualified_name == "PrecompiledGrammar::from_bytes")
        .expect("PrecompiledGrammar::from_bytes")
        .id;

    let cross_call = find_call(&ws, FileId(1), "ironoak_grammar::OwnedGrammar::from_bytes");
    assert_eq!(
        ws.call_target(FileId(1), cross_call),
        &CallTarget::Internal(FileId(0), owned_from_bytes),
        "cross-crate qualified static call must resolve to OwnedGrammar::from_bytes"
    );

    let local_call = find_call(&ws, FileId(1), "PrecompiledGrammar::from_bytes");
    assert_eq!(
        ws.call_target(FileId(1), local_call),
        &CallTarget::Internal(FileId(1), precompiled_from_bytes)
    );
}

#[test]
fn rust_cross_file_free_call_inside_method_skips_same_name_methods() {
    let helpers = lower_source(
        FileId(0),
        "crates/hir/src/universal/helpers.rs",
        "rust",
        r#"
pub(super) fn lit_or_id(x: i32) -> i32 {
    x + 1
}
"#,
    )
    .unwrap();
    let mod_rs = lower_source(
        FileId(1),
        "crates/hir/src/universal/mod.rs",
        "rust",
        r#"
struct Ctx;

impl Ctx {
    pub fn lit_or_id(self, x: i32) -> i32 {
        lit_or_id(x)
    }
}
"#,
    )
    .unwrap();
    assert_eq!(helpers.parse_errors, 0);
    assert_eq!(mod_rs.parse_errors, 0);
    let ws = WorkspaceIr::new(vec![helpers, mod_rs]);

    let free_fn = find_sym(&ws, FileId(0), "lit_or_id");
    let call = find_call(&ws, FileId(1), "lit_or_id");
    assert_eq!(
        ws.call_target(FileId(1), call),
        &CallTarget::Internal(FileId(0), free_fn),
        "unqualified `lit_or_id(x)` in mod.rs must resolve to helpers.rs free fn, not Ambiguous with Ctx::lit_or_id"
    );
}

#[test]
fn cargo_toml_resolves_renamed_workspace_crate_imports() {
    let abi_toml = lower_source(
        FileId(0),
        "crates/abi/Cargo.toml",
        "toml",
        r#"
[package]
name = "ironoak-abi"
version = "0.1.0"
"#,
    )
    .unwrap();
    let abi_lib = lower_source(
        FileId(1),
        "crates/abi/src/lib.rs",
        "rust",
        "pub struct Node;\n",
    )
    .unwrap();
    let core_lib = lower_source(
        FileId(2),
        "crates/core/src/lib.rs",
        "rust",
        "use ironoak_abi::Node;\npub fn id(n: Node) -> Node { n }\n",
    )
    .unwrap();
    let ws = WorkspaceIr::new(vec![abi_toml, abi_lib, core_lib]);
    let imp = find_import(&ws, FileId(2), "ironoak_abi::Node");
    assert_eq!(
        ws.import_target(FileId(2), imp),
        ImportTarget::Internal(vec![FileId(1)])
    );
}

#[test]
fn rust_sibling_and_child_module_path_calls_resolve_unambiguously() {
    let lib = lower_source(
        FileId(0),
        "crates/hir/src/lib.rs",
        "rust",
        r#"
mod universal;
mod flat;

pub fn dispatch(flag: bool) {
    if flag {
        universal::lower();
    } else {
        flat::lower();
    }
}
"#,
    )
    .unwrap();
    let universal = lower_source(
        FileId(1),
        "crates/hir/src/universal/mod.rs",
        "rust",
        "pub fn lower() {}\n",
    )
    .unwrap();
    let flat = lower_source(
        FileId(2),
        "crates/hir/src/flat.rs",
        "rust",
        "pub fn lower() {}\n",
    )
    .unwrap();
    let ws = WorkspaceIr::new(vec![lib, universal, flat]);

    let univ_fn = find_sym(&ws, FileId(1), "lower");
    let flat_fn = find_sym(&ws, FileId(2), "lower");
    let univ_call = find_call(&ws, FileId(0), "universal::lower");
    let flat_call = find_call(&ws, FileId(0), "flat::lower");
    assert_eq!(
        ws.call_target(FileId(0), univ_call),
        &CallTarget::Internal(FileId(1), univ_fn)
    );
    assert_eq!(
        ws.call_target(FileId(0), flat_call),
        &CallTarget::Internal(FileId(2), flat_fn)
    );
}

#[test]
fn rust_wildcard_scope_files_skip_methods_on_free_calls() {
    let helpers = lower_source(
        FileId(0),
        "crates/hir/src/universal/helpers.rs",
        "rust",
        "pub(super) fn lit_or_id(x: i32) -> i32 { x + 1 }\n",
    )
    .unwrap();
    let mod_rs = lower_source(
        FileId(1),
        "crates/hir/src/universal/mod.rs",
        "rust",
        r#"
pub struct Ctx;
impl Ctx {
    pub fn lit_or_id(self, x: i32) -> i32 { x }
}
"#,
    )
    .unwrap();
    let expr_rs = lower_source(
        FileId(2),
        "crates/hir/src/universal/expr.rs",
        "rust",
        r#"
use super::*;
use super::helpers::*;

pub fn run(x: i32) -> i32 {
    lit_or_id(x)
}
"#,
    )
    .unwrap();
    let ws = WorkspaceIr::new(vec![helpers, mod_rs, expr_rs]);
    let free_fn = find_sym(&ws, FileId(0), "lit_or_id");
    let call = find_call(&ws, FileId(2), "lit_or_id");
    assert_eq!(
        ws.call_target(FileId(2), call),
        &CallTarget::Internal(FileId(0), free_fn)
    );
}

#[test]
fn rust_struct_field_types_resolve_chained_method_calls_and_external_fields() {
    let src = r#"
pub enum SymbolKind {
    Function,
}
impl SymbolKind {
    pub fn as_str(self) -> &'static str { "fn" }
}

pub enum Visibility {
    Public,
}
impl Visibility {
    pub fn as_str(self) -> &'static str { "pub" }
}

pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
}

pub struct Inner;
pub struct Wrapper {
    inner: Inner,
}
impl Wrapper {
    pub fn shrink(&mut self) {
        self.inner.shrink();
    }
}

pub fn inspect(sym: &Symbol, w: &mut Wrapper) {
    let _a = sym.kind.as_str();
    let _b = sym.name.as_str();
    w.inner.shrink();
}
"#;
    let file = lower_source(FileId(0), "crates/ir/src/model.rs", "rust", src).unwrap();
    assert_eq!(file.parse_errors, 0);
    let ws = WorkspaceIr::new(vec![file]);

    let sk_as_str = ws
        .file(FileId(0))
        .unwrap()
        .symbols
        .iter()
        .find(|s| s.qualified_name == "SymbolKind::as_str")
        .expect("SymbolKind::as_str")
        .id;

    let kind_call = find_call(&ws, FileId(0), "sym.kind.as_str");
    assert_eq!(
        ws.call_target(FileId(0), kind_call),
        &CallTarget::Internal(FileId(0), sk_as_str),
        "sym.kind.as_str() must resolve unambiguously via Symbol.kind: SymbolKind"
    );

    let name_call = find_call(&ws, FileId(0), "sym.name.as_str");
    assert_eq!(
        ws.call_target(FileId(0), name_call),
        &CallTarget::External {
            import: None,
            module: Some("String".into()),
        },
        "sym.name.as_str() must resolve as External(String) via Symbol.name: String"
    );

    let w_shrink = find_call(&ws, FileId(0), "w.inner.shrink");
    assert_eq!(
        ws.call_target(FileId(0), w_shrink),
        &CallTarget::External {
            import: None,
            module: None,
        },
        "w.inner.shrink() must NOT link to Wrapper::shrink"
    );
}
