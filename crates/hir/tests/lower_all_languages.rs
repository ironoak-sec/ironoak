//! End-to-end CST -> HIR tests across all 14 supported languages (15 modes)
//! plus language-exact string/regex unescaping tests.

use ironoak_hir::unescape::{is_valid_string_literal, parse_regex_literal, unescape_string};
use ironoak_hir::{
    AssignOp, BinOp, HirExpr, HirFile, HirLiteral, HirParamMode, HirStmt, HirTarget,
    HirTemplatePart, HirTypeKind, HirVisibility, IntOverflowBehavior, ResourceScopeKind,
    SizeOfOperand, lower_to_hir, parse_type,
};

fn parse_and_lower(lang: &'static str, source: &str) -> HirFile {
    let language = ironoak::Language::by_name(lang).expect("known ironoak language");
    let mut parser = ironoak::Parser::new(language);
    let tree = parser.parse(source).expect("parse succeeds");
    lower_to_hir(lang, &tree, source)
}

fn has_stmt(stmts: &[HirStmt], pred: &impl Fn(&HirStmt) -> bool) -> bool {
    for s in stmts {
        if pred(s) {
            return true;
        }
        match s {
            HirStmt::If {
                then_body,
                else_body,
                ..
            } => {
                if has_stmt(then_body, pred) || has_stmt(else_body, pred) {
                    return true;
                }
            }
            HirStmt::Loop { body, .. } | HirStmt::Block { stmts: body, .. } => {
                if has_stmt(body, pred) {
                    return true;
                }
            }
            HirStmt::Try {
                resources,
                body,
                catches,
                finally,
                ..
            } => {
                if has_stmt(resources, pred)
                    || has_stmt(body, pred)
                    || catches.iter().any(|c| has_stmt(&c.body, pred))
                    || has_stmt(finally, pred)
                {
                    return true;
                }
            }
            HirStmt::ScopedResource {
                resources, body, ..
            } => {
                if has_stmt(resources, pred) || has_stmt(body, pred) {
                    return true;
                }
            }
            HirStmt::Defer { body, .. } => {
                if has_stmt(body, pred) {
                    return true;
                }
            }
            HirStmt::Label { stmt: Some(st), .. } => {
                if has_stmt(std::slice::from_ref(st), pred) {
                    return true;
                }
            }
            HirStmt::Switch { arms, default, .. } => {
                if arms.iter().any(|a| has_stmt(&a.body, pred)) || has_stmt(default, pred) {
                    return true;
                }
            }
            HirStmt::LocalFn(f) if has_stmt(&f.body, pred) => return true,
            _ => {}
        }
    }
    false
}

fn has_expr_in_expr(expr: &HirExpr, pred: &impl Fn(&HirExpr) -> bool) -> bool {
    if pred(expr) {
        return true;
    }
    match expr {
        HirExpr::Field { base, .. }
        | HirExpr::Unary { operand: base, .. }
        | HirExpr::Cast { expr: base, .. }
        | HirExpr::AddressOf { expr: base, .. }
        | HirExpr::Deref { expr: base, .. }
        | HirExpr::Delete { expr: base, .. }
        | HirExpr::Await { expr: base, .. } => has_expr_in_expr(base, pred),
        HirExpr::Index { base, index, .. } => {
            has_expr_in_expr(base, pred) || has_expr_in_expr(index, pred)
        }
        HirExpr::Slice {
            base,
            start,
            end,
            step,
            ..
        } => {
            has_expr_in_expr(base, pred)
                || start.as_ref().is_some_and(|e| has_expr_in_expr(e, pred))
                || end.as_ref().is_some_and(|e| has_expr_in_expr(e, pred))
                || step.as_ref().is_some_and(|e| has_expr_in_expr(e, pred))
        }
        HirExpr::Range { start, end, .. } => {
            start.as_ref().is_some_and(|e| has_expr_in_expr(e, pred))
                || end.as_ref().is_some_and(|e| has_expr_in_expr(e, pred))
        }
        HirExpr::SizeOf { operand, .. } => match operand {
            SizeOfOperand::Expr(e) => has_expr_in_expr(e, pred),
            SizeOfOperand::Type(_) => false,
        },
        HirExpr::Comma { exprs, .. } => exprs.iter().any(|e| has_expr_in_expr(e, pred)),
        HirExpr::Binary { left, right, .. } => {
            has_expr_in_expr(left, pred) || has_expr_in_expr(right, pred)
        }
        HirExpr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => {
            has_expr_in_expr(cond, pred)
                || has_expr_in_expr(then_expr, pred)
                || has_expr_in_expr(else_expr, pred)
        }
        HirExpr::Call { callee, args, .. } => {
            has_expr_in_expr(callee, pred) || args.iter().any(|a| has_expr_in_expr(&a.value, pred))
        }
        HirExpr::Template { parts, .. } => parts.iter().any(|p| match p {
            HirTemplatePart::Expr(e) => has_expr_in_expr(e, pred),
            HirTemplatePart::Literal(_) => false,
        }),
        HirExpr::List { elements, .. } => elements.iter().any(|e| has_expr_in_expr(e, pred)),
        HirExpr::Map { entries, .. } => entries.iter().any(|(k, v)| {
            k.as_ref().is_some_and(|ke| has_expr_in_expr(ke, pred)) || has_expr_in_expr(v, pred)
        }),
        HirExpr::Closure { body, .. } => has_expr(body, pred),
        HirExpr::AssignExpr { value, .. } => has_expr_in_expr(value, pred),
        HirExpr::Lit { .. } | HirExpr::Ident { .. } | HirExpr::Raw { .. } => false,
    }
}

fn has_expr(stmts: &[HirStmt], pred: &impl Fn(&HirExpr) -> bool) -> bool {
    for s in stmts {
        match s {
            HirStmt::VarDecl { init: Some(e), .. }
            | HirStmt::Assign { value: e, .. }
            | HirStmt::Expr { expr: e, .. }
            | HirStmt::Return { value: Some(e), .. }
            | HirStmt::Throw { value: Some(e), .. } => {
                if has_expr_in_expr(e, pred) {
                    return true;
                }
            }
            HirStmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                if has_expr_in_expr(cond, pred)
                    || has_expr(then_body, pred)
                    || has_expr(else_body, pred)
                {
                    return true;
                }
            }
            HirStmt::Loop {
                cond,
                iter_expr,
                body,
                ..
            } => {
                if cond.as_ref().is_some_and(|c| has_expr_in_expr(c, pred))
                    || iter_expr
                        .as_ref()
                        .is_some_and(|i| has_expr_in_expr(i, pred))
                    || has_expr(body, pred)
                {
                    return true;
                }
            }
            HirStmt::Try {
                resources,
                body,
                catches,
                finally,
                ..
            } => {
                if has_expr(resources, pred)
                    || has_expr(body, pred)
                    || catches.iter().any(|c| has_expr(&c.body, pred))
                    || has_expr(finally, pred)
                {
                    return true;
                }
            }
            HirStmt::ScopedResource {
                resources, body, ..
            } => {
                if has_expr(resources, pred) || has_expr(body, pred) {
                    return true;
                }
            }
            HirStmt::Defer { body, .. } => {
                if has_expr(body, pred) {
                    return true;
                }
            }
            HirStmt::Spawn { expr: e, .. } => {
                if has_expr_in_expr(e, pred) {
                    return true;
                }
            }
            HirStmt::Label { stmt: Some(st), .. } => {
                if has_expr(std::slice::from_ref(st), pred) {
                    return true;
                }
            }
            HirStmt::Switch {
                scrutinee,
                arms,
                default,
                ..
            } => {
                if has_expr_in_expr(scrutinee, pred)
                    || arms.iter().any(|a| has_expr(&a.body, pred))
                    || has_expr(default, pred)
                {
                    return true;
                }
            }
            HirStmt::Block { stmts, .. } => {
                if has_expr(stmts, pred) {
                    return true;
                }
            }
            HirStmt::LocalFn(f) if has_expr(&f.body, pred) => return true,
            _ => {}
        }
    }
    false
}

#[test]
fn unescape_all_languages_and_adversarial_concat() {
    // Adversarial concatenation MUST NOT be accepted as a single string literal!
    assert!(!is_valid_string_literal("javascript", r#""/a" + u + "/""#));
    assert!(!is_valid_string_literal("python", r#"'a' + x + 'b'"#));
    assert!(!is_valid_string_literal("go", r#"`a` + x + `b`"#));
    assert!(!is_valid_string_literal("rust", r##"r#"a"# + x + r#"b"#"##));
    assert!(!is_valid_string_literal("csharp", r#"@"a" + x + @"b""#));

    // Language-exact raw and escaped strings
    assert_eq!(
        unescape_string("python", r#"r"\n\t""#),
        Some(r"\n\t".to_string())
    );
    assert_eq!(
        unescape_string("python", r#""a\nb\x41\u0042""#),
        Some("a\nbAB".to_string())
    );
    assert_eq!(
        unescape_string("python", r#""""hello café 🚀""""#),
        Some("hello café 🚀".to_string())
    );
    assert_eq!(
        unescape_string("rust", r##"r#"hello "world"\n"#"##),
        Some(r#"hello "world"\n"#.to_string())
    );
    assert_eq!(
        unescape_string("rust", r#""\u{1F680}\n""#),
        Some("🚀\n".to_string())
    );
    assert_eq!(
        unescape_string("go", "`raw\\nline`"),
        Some("raw\\nline".to_string())
    );
    assert_eq!(
        unescape_string("csharp", r#"@"a""b\n""#),
        Some(r#"a"b\n"#.to_string())
    );
    assert_eq!(
        unescape_string("csharp", r#""""raw "text" """"#),
        Some(r#"raw "text" "#.to_string())
    );
    assert_eq!(
        unescape_string("kotlin", r#""""line\n""""#),
        Some(r"line\n".to_string())
    );
    assert_eq!(
        unescape_string("swift", r##"#"quote " and \n"#"##),
        Some(r#"quote " and \n"#.to_string())
    );
    assert_eq!(
        unescape_string("php", r"'\n\'\\'"),
        Some(r"\n'\".to_string())
    );
    assert_eq!(
        unescape_string("php", r#""\n\t\"\$""#),
        Some("\n\t\"$".to_string())
    );
    assert_eq!(
        unescape_string("c", r#""\101\x42\0""#),
        Some("AB\0".to_string())
    );

    // Regex literals
    assert_eq!(
        parse_regex_literal("javascript", r"/^[a-z\/]+[/]$/gi"),
        Some((r"^[a-z\/]+[/]$".to_string(), "gi".to_string()))
    );
    assert_eq!(parse_regex_literal("javascript", "/a/ + x + /b/"), None);
    assert_eq!(
        parse_regex_literal("php", "#^foo\\#bar$#imu"),
        Some((r"^foo\#bar$".to_string(), "imu".to_string()))
    );
    assert_eq!(
        parse_regex_literal("php", "~abc~i"),
        Some(("abc".to_string(), "i".to_string()))
    );
}

#[test]
fn lower_python_comprehensive() {
    let src = r#"
import os as operating_system
from pathlib import Path

MAX_RETRIES = 3

class Worker(Base):
    def __init__(self, name: str = "anon"):
        self.name = name

@custom_dec
async def process(items: list, limit: int = 10) -> str:
    msg = f"count={len(items)}"
    joined = "hello " "world"
    fn_double = lambda x: x * 2
    if (n := len(items)) > limit:
        raise ValueError("too many")
    elif n == 0:
        return ""
    else:
        for item in items:
            pass
    try:
        with open("f") as fh:
            data = {"k": fh, "arr": [1, 2]}
    except ValueError as err:
        return str(err)
    finally:
        assert limit > 0
    match limit:
        case 1:
            return "one"
        case _:
            return msg

@pytest.mark.unit
def test_process():
    assert True

def test_connection():
    return True
"#;
    let hir = parse_and_lower("python", src);
    assert_eq!(hir.language, "python");
    assert_eq!(hir.imports.len(), 2);
    assert!(
        hir.consts
            .iter()
            .any(|(k, v)| k == "MAX_RETRIES" && *v == HirLiteral::Int(3))
    );
    assert_eq!(hir.classes.len(), 1);
    assert_eq!(hir.classes[0].name, "Worker");
    assert_eq!(hir.classes[0].bases, vec!["Base"]);
    assert!(hir.classes[0].methods[0].is_constructor);
    let proc_fn = hir
        .functions
        .iter()
        .find(|f| f.name == "process")
        .expect("process fn");
    assert!(proc_fn.is_async);
    assert_eq!(proc_fn.return_ty.as_deref(), Some("str"));
    assert_eq!(proc_fn.params.len(), 2);
    assert!(
        proc_fn
            .annotations
            .iter()
            .any(|a| a.contains("@custom_dec"))
    );
    assert!(has_expr(&proc_fn.body, &|e| matches!(
        e,
        HirExpr::Template { .. }
    )));
    assert!(has_expr(
        &proc_fn.body,
        &|e| matches!(e, HirExpr::Lit { value: HirLiteral::Str(s), .. } if s == "hello world")
    ));
    assert!(has_expr(&proc_fn.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));
    assert!(has_expr(&proc_fn.body, &|e| matches!(
        e,
        HirExpr::AssignExpr { .. }
    )));
    assert!(has_stmt(
        &proc_fn.body,
        &|s| matches!(s, HirStmt::Try { catches, finally, .. } if !catches.is_empty() && !finally.is_empty())
    ));
    assert!(has_stmt(&proc_fn.body, &|s| matches!(
        s,
        HirStmt::Switch { .. }
    )));
    assert!(
        hir.functions
            .iter()
            .any(|f| f.name == "test_process" && f.is_test)
    );
    assert!(
        hir.functions
            .iter()
            .any(|f| f.name == "test_connection" && !f.is_test),
        "unannotated test_* function must not be marked is_test"
    );
    assert!(
        collect_raw_leaks_in_file(&hir).is_empty(),
        "python comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&hir)
    );
}

#[test]
fn lower_js_and_ts_comprehensive() {
    let src = r#"
import { readFile as rf } from "fs";

export const VERSION = "1.0";

export class Service extends BaseService {
    constructor(cfg: Config) {
        this.cfg = cfg;
    }
    async fetch(id: string): Promise<string> {
        const { host, port } = this.cfg;
        const url = `https://${host}:${port}/${id}`;
        const re = /^[a-z0-9]+$/i;
        const val = this.cfg?.extra?.[0] as string;
        const list = [1, 2, 3];
        const obj = { url, ...this.cfg };
        const cb = (x: number) => x + 1;
        const inst = new Helper(val, ...list);
        if (re.test(id)) {
            return inst.run(cb(1));
        }
        switch (id) {
            case "a":
                break;
            default:
                return "";
        }
        for (const item of list) {
            console.log(item);
        }
        try {
            return await rf(url);
        } catch (err) {
            throw err;
        }
    }
}
"#;
    for lang in ["typescript", "javascript"] {
        let code = if lang == "javascript" {
            src.replace(": Config", "")
                .replace(": string", "")
                .replace(": Promise<string>", "")
                .replace(" as string", "")
                .replace(": number", "")
        } else {
            src.to_string()
        };
        let hir = parse_and_lower(lang, &code);
        assert_eq!(hir.language, lang);
        assert_eq!(hir.imports.len(), 1);
        assert_eq!(hir.imports[0].module, "fs");
        assert!(
            hir.consts
                .iter()
                .any(|(k, v)| k == "VERSION" && *v == HirLiteral::Str("1.0".into()))
        );
        assert_eq!(hir.classes.len(), 1);
        assert_eq!(hir.classes[0].name, "Service");
        assert!(hir.classes[0].methods.iter().any(|m| m.is_constructor));
        let fetch = hir.classes[0]
            .methods
            .iter()
            .find(|m| m.name == "fetch")
            .expect("fetch method");
        assert!(fetch.is_async);
        assert!(has_expr(&fetch.body, &|e| matches!(
            e,
            HirExpr::Template { .. }
        )));
        assert!(has_expr(&fetch.body, &|e| matches!(
            e,
            HirExpr::Lit {
                value: HirLiteral::Regex { .. },
                ..
            }
        )));
        assert!(has_expr(&fetch.body, &|e| matches!(
            e,
            HirExpr::Closure { .. }
        )));
        assert!(has_expr(&fetch.body, &|e| matches!(
            e,
            HirExpr::Call { is_new: true, .. }
        )));
        assert!(has_expr(&fetch.body, &|e| matches!(
            e,
            HirExpr::Field { optional: true, .. }
        )));
        assert!(has_stmt(&fetch.body, &|s| matches!(
            s,
            HirStmt::VarDecl {
                target: HirTarget::Destructure(_),
                ..
            }
        )));
        assert!(has_stmt(&fetch.body, &|s| matches!(
            s,
            HirStmt::Switch { .. }
        )));
        assert!(has_stmt(&fetch.body, &|s| matches!(s, HirStmt::Try { .. })));
        if lang == "typescript" {
            assert!(has_expr(&fetch.body, &|e| matches!(
                e,
                HirExpr::Cast { .. }
            )));
        }
        assert!(
            collect_raw_leaks_in_file(&hir).is_empty(),
            "{lang} comprehensive leaked Raw: {:?}",
            collect_raw_leaks_in_file(&hir)
        );
    }
}

#[test]
fn lower_java_and_csharp_comprehensive() {
    let java_src = r#"
import java.util.List;

public class Greeter extends Base {
    private final String prefix = "hi";

    public Greeter(String p) {
        this.prefix = p;
    }

    @Test
    public String greet(String name) {
        String out = (String) name;
        StringBuilder sb = new StringBuilder(out);
        if (name != null) {
            return sb.toString();
        }
        try {
            for (String item : items) {
                sb.append(item);
            }
        } catch (Exception e) {
            throw new RuntimeException(e);
        } finally {
            sb.setLength(0);
        }
        return "";
    }
}
"#;
    let jhir = parse_and_lower("java", java_src);
    assert_eq!(jhir.imports.len(), 1);
    assert_eq!(jhir.classes.len(), 1);
    assert_eq!(jhir.classes[0].name, "Greeter");
    assert!(jhir.classes[0].bases.iter().any(|b| b == "Base"));
    let greet = jhir.classes[0]
        .methods
        .iter()
        .find(|m| m.name == "greet")
        .expect("greet");
    assert!(greet.is_test);
    assert!(has_expr(&greet.body, &|e| matches!(
        e,
        HirExpr::Call { is_new: true, .. }
    )));
    assert!(has_stmt(
        &greet.body,
        &|s| matches!(s, HirStmt::Try { catches, finally, .. } if !catches.is_empty() && !finally.is_empty())
    ));

    let cs_src = r#"
using System;

namespace Demo {
    public class Handler {
        [Fact]
        public async Task<string> Handle(string user) {
            var msg = $"Hello {user}";
            var fn = (x) => x + 1;
            if (user != null) {
                return msg;
            }
            return "";
        }
    }
}
"#;
    let chir = parse_and_lower("csharp", cs_src);
    assert_eq!(chir.imports.len(), 1);
    assert_eq!(chir.classes.len(), 1);
    let handle = chir.classes[0]
        .methods
        .iter()
        .find(|m| m.name == "Handle")
        .expect("Handle");
    assert!(handle.is_test);
    assert!(handle.is_async);
    assert!(has_expr(&handle.body, &|e| matches!(
        e,
        HirExpr::Template { .. }
    )));
    assert!(has_expr(&handle.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));
    assert!(
        collect_raw_leaks_in_file(&jhir).is_empty(),
        "java comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&jhir)
    );
    assert!(
        collect_raw_leaks_in_file(&chir).is_empty(),
        "csharp comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&chir)
    );
}

#[test]
fn lower_php_comprehensive() {
    let src = r#"<?php
use App\Models\User as U;

class Controller {
    public function __construct($db) {
        $this->db = $db;
    }

    public function handle($id) {
        $raw = $_GET['q'];
        $msg = "Hello $raw";
        $cb = fn($x) => $x . "!";
        $obj = new Helper($id);
        $val = $obj?->fetch($raw);
        list($a, $b) = $val;
        foreach ($items as $item) {
            echo $cb($item);
        }
        try {
            return $msg;
        } catch (Exception $e) {
            throw $e;
        }
    }
}
"#;
    let hir = parse_and_lower("php", src);
    assert_eq!(hir.imports.len(), 1);
    assert_eq!(hir.classes.len(), 1);
    let handle = hir.classes[0]
        .methods
        .iter()
        .find(|m| m.name == "handle")
        .expect("handle");
    assert_eq!(handle.params[0].name, "id");
    // Superglobal $_GET MUST preserve leading `$`, normal vars strip `$`!
    assert!(has_expr(
        &handle.body,
        &|e| matches!(e, HirExpr::Ident { name, .. } if name == "$_GET")
    ));
    assert!(has_expr(&handle.body, &|e| matches!(
        e,
        HirExpr::Template { .. }
    )));
    assert!(has_expr(&handle.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));
    assert!(has_expr(&handle.body, &|e| matches!(
        e,
        HirExpr::Call { is_new: true, .. }
    )));
    assert!(has_expr(&handle.body, &|e| matches!(
        e,
        HirExpr::Field { optional: true, .. }
    )));
    assert!(has_stmt(&handle.body, &|s| matches!(
        s,
        HirStmt::Assign {
            target: HirTarget::Destructure(_),
            ..
        }
    )));

    let only = parse_and_lower("php_only", src.trim_start_matches("<?php"));
    assert_eq!(only.classes.len(), 1);
    assert!(
        collect_raw_leaks_in_file(&hir).is_empty(),
        "php comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&hir)
    );
    assert!(
        collect_raw_leaks_in_file(&only).is_empty(),
        "php_only comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&only)
    );
}

#[test]
fn lower_go_comprehensive() {
    let src = r#"
package main

import (
    "fmt"
    f "os"
)

const MaxSize = 128

type Server struct {
    Host string
}

func (s *Server) Run(addr string) error {
    val, err := fetch(addr)
    raw := `hello\nworld`
    ptr := &val
    deref := *ptr
    cb := func(x int) int { return x + 1 }
    defer fmt.Println(raw, deref, cb(1))
    go worker(addr)
    if err != nil {
        return err
    }
    switch addr {
    case "a":
        return nil
    default:
        return err
    }
}

func TestRun(t *testing.T) {}
func TestHelper() {}
"#;
    let hir = parse_and_lower("go", src);
    assert_eq!(hir.imports.len(), 2);
    assert!(
        hir.consts
            .iter()
            .any(|(k, v)| k == "MaxSize" && *v == HirLiteral::Int(128))
    );
    assert_eq!(hir.classes.len(), 1);
    assert_eq!(hir.classes[0].name, "Server");
    let run = hir.functions.iter().find(|f| f.name == "Run").expect("Run");
    assert!(run.is_method);
    assert_eq!(run.class_name.as_deref(), Some("Server"));
    assert!(has_stmt(&run.body, &|s| matches!(
        s,
        HirStmt::VarDecl {
            target: HirTarget::Destructure(_),
            ..
        }
    )));
    assert!(has_expr(&run.body, &|e| matches!(
        e,
        HirExpr::AddressOf { .. }
    )));
    assert!(has_expr(&run.body, &|e| matches!(e, HirExpr::Deref { .. })));
    assert!(has_expr(&run.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));
    assert!(has_expr(
        &run.body,
        &|e| matches!(e, HirExpr::Lit { value: HirLiteral::Str(s), .. } if s == r"hello\nworld")
    ));
    assert!(has_stmt(&run.body, &|s| matches!(
        s,
        HirStmt::Switch { .. }
    )));
    assert!(
        hir.functions
            .iter()
            .any(|f| f.name == "TestRun" && f.is_test)
    );
    assert!(
        hir.functions
            .iter()
            .any(|f| f.name == "TestHelper" && !f.is_test),
        "Go function without *testing.T must not be marked is_test"
    );
    assert!(
        collect_raw_leaks_in_file(&hir).is_empty(),
        "go comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&hir)
    );
}

#[test]
fn lower_rust_comprehensive() {
    let src = r##"
use std::collections::HashMap;

const LIMIT: i64 = 42;

struct Engine {
    port: u16,
}

impl Engine {
    pub fn new(port: u16) -> Self {
        Self { port }
    }

    pub async fn run(&self, input: &str) -> String {
        let raw = r#"hello "world""#;
        let msg = format!("{}: {}", raw, input);
        let parsed = parse::<u32>(input);
        let r = &parsed;
        let d = *r;
        let f = |x| x + 1;
        if d > 0 {
            return msg;
        }
        match d {
            0 => msg,
            _ => String::new(),
        }
    }
}

#[test]
fn check_engine() {}
"##;
    let hir = parse_and_lower("rust", src);
    assert_eq!(hir.imports.len(), 1);
    assert!(
        hir.consts
            .iter()
            .any(|(k, v)| k == "LIMIT" && *v == HirLiteral::Int(42))
    );
    assert_eq!(hir.classes.len(), 1);
    assert_eq!(hir.classes[0].name, "Engine");
    let run = hir.functions.iter().find(|f| f.name == "run").expect("run");
    assert!(run.is_method);
    assert!(run.is_async);
    assert_eq!(run.class_name.as_deref(), Some("Engine"));
    assert!(has_expr(
        &run.body,
        &|e| matches!(e, HirExpr::Call { callee, .. } if matches!(callee.as_ref(), HirExpr::Ident { name, .. } if name == "format!"))
    ));
    assert!(has_expr(
        &run.body,
        &|e| matches!(e, HirExpr::Lit { value: HirLiteral::Str(s), .. } if s == r#"hello "world""#)
    ));
    assert!(has_expr(&run.body, &|e| matches!(
        e,
        HirExpr::AddressOf { .. }
    )));
    assert!(has_expr(&run.body, &|e| matches!(e, HirExpr::Deref { .. })));
    assert!(has_expr(&run.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));
    assert!(has_stmt(&run.body, &|s| matches!(
        s,
        HirStmt::Switch { .. }
    )));
    assert!(
        hir.functions
            .iter()
            .any(|f| f.name == "check_engine" && f.is_test)
    );
    assert!(
        collect_raw_leaks_in_file(&hir).is_empty(),
        "rust comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&hir)
    );
}

#[test]
fn lower_c_and_cpp_comprehensive() {
    let c_src = r#"
#include <stdio.h>
#define BUF_LEN 64

struct Node {
    int val;
};

int copy_data(struct Node *p, const char *src) {
    char buf[64];
    int x = p->val;
    int *ptr = &x;
    int y = *ptr;
    int sz = (int) sizeof(buf);
    if (y > 0) {
        return sz;
    }
    for (int i = 0; i < sz; i++) {
        buf[i] = src[i];
    }
    return 0;
}
"#;
    let chir = parse_and_lower("c", c_src);
    assert_eq!(chir.imports.len(), 1);
    assert_eq!(chir.imports[0].module, "stdio.h");
    assert!(
        chir.consts
            .iter()
            .any(|(k, v)| k == "BUF_LEN" && *v == HirLiteral::Int(64))
    );
    assert_eq!(chir.classes.len(), 1);
    let copy_fn = chir
        .functions
        .iter()
        .find(|f| f.name == "copy_data")
        .expect("copy_data");
    assert!(has_stmt(
        &copy_fn.body,
        &|s| matches!(s, HirStmt::VarDecl { target: HirTarget::Ident(n), ty: Some(t), .. } if n == "buf" && t == "char[64]")
    ));
    assert!(has_expr(
        &copy_fn.body,
        &|e| matches!(e, HirExpr::Field { field, .. } if field == "val")
    ));
    assert!(has_expr(&copy_fn.body, &|e| matches!(
        e,
        HirExpr::AddressOf { .. }
    )));
    assert!(has_expr(&copy_fn.body, &|e| matches!(
        e,
        HirExpr::Deref { .. }
    )));
    assert!(has_expr(&copy_fn.body, &|e| matches!(
        e,
        HirExpr::SizeOf {
            is_alignof: false,
            ..
        }
    )));
    assert!(
        has_stmt(&copy_fn.body, &|s| matches!(
            s,
            HirStmt::Loop {
                init: Some(_),
                cond: Some(_),
                update: Some(_),
                ..
            }
        )),
        "C for_statement must preserve init, cond, and update: {:#?}",
        copy_fn.body
    );

    let cpp_src = r#"
#include <vector>

class Box {
public:
    Box(int v) { value = v; }
    int compute(int x) {
        auto f = [&](int a) { return a + x; };
        int *p = new int(x);
        try {
            delete p;
        } catch (...) {
            return -1;
        }
        return f(value);
    }
};
"#;
    let cpphir = parse_and_lower("cpp", cpp_src);
    assert_eq!(cpphir.imports.len(), 1);
    assert_eq!(cpphir.classes.len(), 1);
    let comp = cpphir.classes[0]
        .methods
        .iter()
        .find(|m| m.name == "compute")
        .expect("compute");
    assert!(has_expr(&comp.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));
    assert!(has_expr(&comp.body, &|e| matches!(
        e,
        HirExpr::Call { is_new: true, .. }
    )));
    assert!(has_stmt(&comp.body, &|s| matches!(s, HirStmt::Try { .. })));
    assert!(
        collect_raw_leaks_in_file(&chir).is_empty(),
        "c comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&chir)
    );
    assert!(
        collect_raw_leaks_in_file(&cpphir).is_empty(),
        "cpp comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&cpphir)
    );
}

#[test]
fn lower_bash_comprehensive() {
    let src = r#"
source ./helpers.sh

run_job() {
    local input="$1"
    msg="hello $input"
    if [[ "$input" =~ ^[a-z]+$ ]]; then
        cat "$input" | grep foo
    else
        echo "$msg"
    fi
    case "$input" in
        start)
            echo ok
            ;;
        *)
            echo other
            ;;
    esac
}
"#;
    let hir = parse_and_lower("bash", src);
    assert_eq!(hir.imports.len(), 1);
    assert_eq!(hir.functions.len(), 1);
    let f = &hir.functions[0];
    assert_eq!(f.name, "run_job");
    assert!(has_expr(&f.body, &|e| matches!(
        e,
        HirExpr::Template { .. }
    )));
    assert!(has_expr(&f.body, &|e| matches!(
        e,
        HirExpr::Binary {
            op: BinOp::Pipeline,
            ..
        }
    )));
    assert!(has_expr(&f.body, &|e| matches!(
        e,
        HirExpr::Binary {
            op: BinOp::RegexMatch,
            ..
        }
    )));
    assert!(has_stmt(&f.body, &|s| matches!(s, HirStmt::Switch { .. })));
    assert!(
        collect_raw_leaks_in_file(&hir).is_empty(),
        "bash comprehensive leaked Raw: {:?}",
        collect_raw_leaks_in_file(&hir)
    );
}

#[test]
fn lower_kotlin_swift_ruby_flat_frontends() {
    let kt_src = r#"
import kotlin.io.println

class Greeter : Base {
    val prefix = "hi"
    @Test
    fun greet(name: String): String {
        val msg = "Hello ${name}"
        val items = list.map { x -> x + 1 }
        if (name != "") {
            return msg
        }
        return ""
    }
}
"#;
    let kt = parse_and_lower("kotlin", kt_src);
    assert_eq!(kt.imports.len(), 1);
    assert_eq!(kt.classes.len(), 1);
    let kgreet = kt.classes[0]
        .methods
        .iter()
        .find(|m| m.name == "greet")
        .expect("kt greet");
    assert!(kgreet.is_test);
    assert!(has_expr(&kgreet.body, &|e| matches!(
        e,
        HirExpr::Template { .. }
    )));
    assert!(has_expr(&kgreet.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));

    let sw_src = r#"
import Foundation

struct User {
    let id: Int
    func describe(tag: String) -> String {
        let label = "user-\(tag)"
        let mapped = items.map { x in x + 1 }
        if tag != "" {
            return label
        }
        return ""
    }
}
"#;
    let sw = parse_and_lower("swift", sw_src);
    assert_eq!(sw.imports.len(), 1);
    assert_eq!(sw.classes.len(), 1);
    let desc = sw.classes[0]
        .methods
        .iter()
        .find(|m| m.name == "describe")
        .expect("swift describe");
    assert!(has_expr(&desc.body, &|e| matches!(
        e,
        HirExpr::Template { .. }
    )));
    assert!(has_expr(&desc.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));

    let rb_src = r#"
require "json"

class Account < Entity
    def initialize(name)
        @name = name
    end

    def format(input)
        re = /^[a-z]+$/i
        msg = "hi #{input}"
        items.each do |x|
            puts x
        end
        unless input == ""
            return msg
        end
    end
end
"#;
    let rb = parse_and_lower("ruby", rb_src);
    assert_eq!(rb.imports.len(), 1);
    assert_eq!(rb.classes.len(), 1);
    assert_eq!(rb.classes[0].bases, vec!["Entity"]);
    assert!(rb.classes[0].methods.iter().any(|m| m.is_constructor));
    let fmt_m = rb.classes[0]
        .methods
        .iter()
        .find(|m| m.name == "format")
        .expect("ruby format");
    assert!(has_expr(&fmt_m.body, &|e| matches!(
        e,
        HirExpr::Lit {
            value: HirLiteral::Regex { .. },
            ..
        }
    )));
    assert!(has_expr(&fmt_m.body, &|e| matches!(
        e,
        HirExpr::Template { .. }
    )));
    assert!(has_expr(&fmt_m.body, &|e| matches!(
        e,
        HirExpr::Closure { .. }
    )));
    assert!(has_stmt(&fmt_m.body, &|s| matches!(s, HirStmt::If { .. })));
}

#[test]
fn edge_cases_utf8_empty_errors_and_php_superglobals() {
    // Empty files across all 14+1 languages never panic.
    for lang in [
        "python",
        "javascript",
        "typescript",
        "java",
        "csharp",
        "php",
        "php_only",
        "go",
        "rust",
        "c",
        "cpp",
        "bash",
        "ruby",
        "kotlin",
        "swift",
    ] {
        let hir = parse_and_lower(lang, "");
        assert_eq!(hir.language, lang);
    }

    // Multi-byte UTF-8 identifiers and strings never panic on char boundaries.
    let py_utf8 = "def saluer(nom):\n    return f\"Bonjour café 🚀 {nom}\"\n";
    let hir = parse_and_lower("python", py_utf8);
    assert_eq!(hir.functions.len(), 1);
    assert!(has_expr(&hir.functions[0].body, &|e| matches!(
        e,
        HirExpr::Template { .. }
    )));

    // Syntax errors recover gracefully without panicking.
    let broken = "function oops( { let x = ; return 1 + ; }";
    let _ = parse_and_lower("javascript", broken);

    // PHP preserves all standard language superglobals while stripping `$` from locals.
    let php_sg = "<?php\nfunction f() {\n  $a = $_POST['x'];\n  $b = $_REQUEST['y'];\n  $c = $_COOKIE['z'];\n  $d = $_SERVER['u'];\n  $e = $_FILES['f'];\n  $g = $_ENV['k'];\n  return $a;\n}\n";
    let phir = parse_and_lower("php", php_sg);
    let body = &phir.functions[0].body;
    for sg in [
        "$_POST",
        "$_REQUEST",
        "$_COOKIE",
        "$_SERVER",
        "$_FILES",
        "$_ENV",
    ] {
        assert!(
            has_expr(
                body,
                &|e| matches!(e, HirExpr::Ident { name, .. } if name == sg)
            ),
            "missing PHP superglobal {sg}"
        );
    }
    assert!(has_expr(
        body,
        &|e| matches!(e, HirExpr::Ident { name, .. } if name == "a")
    ));
    assert!(!has_expr(
        body,
        &|e| matches!(e, HirExpr::Ident { name, .. } if name == "$a")
    ));

    // Unknown language falls back cleanly via fallback_lower.
    let lang = ironoak::Language::by_name("json").expect("json");
    let mut parser = ironoak::Parser::new(lang);
    let tree = parser.parse(r#"{"k": 1}"#).expect("parse json");
    let fallback = lower_to_hir("json", &tree, r#"{"k": 1}"#);
    assert_eq!(fallback.language, "json");
    assert_eq!(fallback.top_stmts.len(), 1);
}

#[test]
fn c_expression_statements_and_php_free_calls_lower_cleanly() {
    let c_src = r#"
void work(char *p, char *r, const char *user, int idx) {
    char buf[16];
    free(p);
    buf[idx] = 'a';
    r = r + 4;
    printf(user);
}
"#;
    let chir = parse_and_lower("c", c_src);
    let work = chir
        .functions
        .iter()
        .find(|f| f.name == "work")
        .expect("work fn");
    assert!(
        has_stmt(&work.body, &|s| matches!(
            s,
            HirStmt::Expr {
                expr: HirExpr::Call { callee, args, .. },
                ..
            } if matches!(callee.as_ref(), HirExpr::Ident { name, .. } if name == "free")
                && args.len() == 1
        )),
        "free(p); must lower to HirStmt::Expr(HirExpr::Call(Ident(free)))"
    );
    assert!(
        has_stmt(&work.body, &|s| matches!(
            s,
            HirStmt::Expr {
                expr: HirExpr::Call { callee, args, .. },
                ..
            } if matches!(callee.as_ref(), HirExpr::Ident { name, .. } if name == "printf")
                && args.len() == 1
        )),
        "printf(user); must lower to HirStmt::Expr(HirExpr::Call(Ident(printf)))"
    );
    assert!(
        has_stmt(&work.body, &|s| matches!(
            s,
            HirStmt::Assign {
                target: HirTarget::Index { base, index },
                ..
            } if matches!(base.as_ref(), HirExpr::Ident { name, .. } if name == "buf")
                && matches!(index.as_ref(), HirExpr::Ident { name, .. } if name == "idx")
        )),
        "buf[idx] = 'a'; must lower to HirStmt::Assign with HirTarget::Index"
    );
    assert!(
        has_stmt(&work.body, &|s| matches!(
            s,
            HirStmt::Assign {
                target: HirTarget::Ident(t),
                value: HirExpr::Binary { op: BinOp::Add, .. },
                ..
            } if t == "r"
        )),
        "r = r + 4; must lower to HirStmt::Assign with Binary Add"
    );

    let php_src = r#"<?php
function run($conn) {
    $x = $_GET['q'];
    $esc = mysqli_real_escape_string($conn, $x);
    $safe = htmlspecialchars($x);
    system($x);
    \system($esc);
    return $safe;
}
"#;
    let phir = parse_and_lower("php", php_src);
    let run = phir
        .functions
        .iter()
        .find(|f| f.name == "run")
        .expect("run fn");
    for expected in ["mysqli_real_escape_string", "htmlspecialchars", "system"] {
        assert!(
            has_expr(&run.body, &|e| matches!(
                e,
                HirExpr::Call { callee, .. }
                    if matches!(callee.as_ref(), HirExpr::Ident { name, .. } if name == expected)
            )),
            "PHP free call `{expected}` must populate HirExpr::Call.callee as Ident (not Raw)"
        );
    }
}

fn collect_raw_leaks_in_file(hir: &HirFile) -> Vec<String> {
    let mut leaks = Vec::new();
    fn walk_expr(e: &HirExpr, out: &mut Vec<String>) {
        match e {
            HirExpr::Raw { text, .. } => out.push(text.clone()),
            HirExpr::Field { base, .. }
            | HirExpr::Unary { operand: base, .. }
            | HirExpr::Cast { expr: base, .. }
            | HirExpr::AddressOf { expr: base, .. }
            | HirExpr::Deref { expr: base, .. }
            | HirExpr::Delete { expr: base, .. }
            | HirExpr::Await { expr: base, .. } => walk_expr(base, out),
            HirExpr::Index { base, index, .. } => {
                walk_expr(base, out);
                walk_expr(index, out);
            }
            HirExpr::Slice {
                base,
                start,
                end,
                step,
                ..
            } => {
                walk_expr(base, out);
                if let Some(s) = start {
                    walk_expr(s, out);
                }
                if let Some(e) = end {
                    walk_expr(e, out);
                }
                if let Some(st) = step {
                    walk_expr(st, out);
                }
            }
            HirExpr::Range { start, end, .. } => {
                if let Some(s) = start {
                    walk_expr(s, out);
                }
                if let Some(e) = end {
                    walk_expr(e, out);
                }
            }
            HirExpr::SizeOf { operand, .. } => {
                if let SizeOfOperand::Expr(e) = operand {
                    walk_expr(e, out);
                }
            }
            HirExpr::Comma { exprs, .. } => {
                for ex in exprs {
                    walk_expr(ex, out);
                }
            }
            HirExpr::Binary { left, right, .. } => {
                walk_expr(left, out);
                walk_expr(right, out);
            }
            HirExpr::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                walk_expr(cond, out);
                walk_expr(then_expr, out);
                walk_expr(else_expr, out);
            }
            HirExpr::Call { callee, args, .. } => {
                walk_expr(callee, out);
                for a in args {
                    walk_expr(&a.value, out);
                }
            }
            HirExpr::Template { parts, .. } => {
                for p in parts {
                    if let HirTemplatePart::Expr(ex) = p {
                        walk_expr(ex, out);
                    }
                }
            }
            HirExpr::List { elements, .. } => {
                for el in elements {
                    walk_expr(el, out);
                }
            }
            HirExpr::Map { entries, .. } => {
                for (k, v) in entries {
                    if let Some(ke) = k {
                        walk_expr(ke, out);
                    }
                    walk_expr(v, out);
                }
            }
            HirExpr::Closure { body, .. } => walk_stmts(body, out),
            HirExpr::AssignExpr { value, .. } => walk_expr(value, out),
            HirExpr::Lit { .. } | HirExpr::Ident { .. } => {}
        }
    }
    fn walk_stmts(stmts: &[HirStmt], out: &mut Vec<String>) {
        for s in stmts {
            match s {
                HirStmt::VarDecl { init: Some(e), .. }
                | HirStmt::Assign { value: e, .. }
                | HirStmt::Expr { expr: e, .. }
                | HirStmt::Return { value: Some(e), .. }
                | HirStmt::Throw { value: Some(e), .. } => walk_expr(e, out),
                HirStmt::If {
                    cond,
                    then_body,
                    else_body,
                    ..
                } => {
                    walk_expr(cond, out);
                    walk_stmts(then_body, out);
                    walk_stmts(else_body, out);
                }
                HirStmt::Switch {
                    scrutinee,
                    arms,
                    default,
                    ..
                } => {
                    walk_expr(scrutinee, out);
                    for a in arms {
                        for p in &a.patterns {
                            walk_expr(p, out);
                        }
                        walk_stmts(&a.body, out);
                    }
                    walk_stmts(default, out);
                }
                HirStmt::Loop {
                    init,
                    cond,
                    update,
                    iter_expr,
                    body,
                    ..
                } => {
                    if let Some(i) = init {
                        walk_stmts(std::slice::from_ref(i.as_ref()), out);
                    }
                    if let Some(c) = cond {
                        walk_expr(c, out);
                    }
                    if let Some(u) = update {
                        walk_stmts(std::slice::from_ref(u.as_ref()), out);
                    }
                    if let Some(it) = iter_expr {
                        walk_expr(it, out);
                    }
                    walk_stmts(body, out);
                }
                HirStmt::Try {
                    resources,
                    body,
                    catches,
                    finally,
                    ..
                } => {
                    walk_stmts(resources, out);
                    walk_stmts(body, out);
                    for c in catches {
                        walk_stmts(&c.body, out);
                    }
                    walk_stmts(finally, out);
                }
                HirStmt::ScopedResource {
                    resources, body, ..
                } => {
                    walk_stmts(resources, out);
                    walk_stmts(body, out);
                }
                HirStmt::Defer { body, .. } => walk_stmts(body, out),
                HirStmt::Spawn { expr: e, .. } => walk_expr(e, out),
                HirStmt::Label { stmt: Some(st), .. } => {
                    walk_stmts(std::slice::from_ref(st), out);
                }
                HirStmt::Block { stmts, .. } => walk_stmts(stmts, out),
                HirStmt::LocalFn(f) => walk_stmts(&f.body, out),
                _ => {}
            }
        }
    }
    walk_stmts(&hir.top_stmts, &mut leaks);
    for f in &hir.functions {
        walk_stmts(&f.body, &mut leaks);
    }
    for c in &hir.classes {
        for fld in &c.fields {
            if let Some(init) = &fld.init {
                walk_expr(init, &mut leaks);
            }
        }
        for m in &c.methods {
            walk_stmts(&m.body, &mut leaks);
        }
    }
    leaks
}

#[test]
fn realistic_polyglot_zero_raw_leaks_all_15_modes() {
    let cases: &[(&'static str, &str)] = &[
        (
            "python",
            r#"
def init(app):
    @app.route("/run")
    def handler(req):
        q = req.args.get("q")
        msg = f"val={q}"
        if (n := len(msg)) > 0:
            return msg
        return ""
"#,
        ),
        (
            "go",
            r#"
package main
import "net/http"
func Serve(w http.ResponseWriter, r *http.Request) {
    v, err := r.URL.Query().Get("q"), error(nil)
    if err != nil {
        return
    }
    w.Write([]byte(v))
}
"#,
        ),
        (
            "java",
            r#"
public record Item(String key, int count) {}
public class Endpoint {
    public String handle(HttpServletRequest req) {
        String x = req.getParameter("q");
        StringBuilder sb = new StringBuilder(x);
        if (x != null) {
            return sb.toString();
        }
        return "";
    }
}
"#,
        ),
        (
            "csharp",
            r#"
namespace App {
    public class Controller(string root) {
        public string Handle(HttpRequest req) {
            var q = req.Query["q"];
            var msg = $"path={root}/{q}";
            var f = (x) => x + "!";
            return f(msg);
        }
    }
}
"#,
        ),
        (
            "rust",
            r#"
use std::process::Command;
pub fn exec_cmd(u: &str) -> String {
    let out = Command::new("sh").arg("-c").arg(u).output();
    let f = |x| x + 1;
    let _ = f(1);
    match out {
        Ok(v) => v,
        _ => String::new(),
    }
}
"#,
        ),
        (
            "php",
            r#"<?php
function run($conn) {
    $x = $_GET['q'];
    $msg = "hi $x";
    echo $msg;
    \system($x);
}
"#,
        ),
        (
            "php_only",
            r#"
function run($conn) {
    $x = $_GET['q'];
    echo $x;
}
"#,
        ),
        (
            "javascript",
            r#"
export function run(req) {
    const { q } = req.query;
    const url = `https://example.com/${q}`;
    const cb = x => x.trim();
    return cb(url);
}
"#,
        ),
        (
            "typescript",
            r#"
export function run(req: Request): string {
    const { q } = req.query;
    const url = `https://example.com/${q}`;
    const cb = (x: string) => x.trim();
    return cb(url as string);
}
"#,
        ),
        (
            "c",
            r#"
void work(char *p, const char *u, int idx) {
    char buf[16];
    free(p);
    buf[idx] = 'a';
    printf(u);
}
"#,
        ),
        (
            "cpp",
            r#"
class Worker {
public:
    int run(int x) {
        auto f = [&](int a) { return a + x; };
        int *p = new int(x);
        delete p;
        return f(1);
    }
};
"#,
        ),
        (
            "bash",
            r#"
run() {
    local x="$1"
    eval "$x"
}
"#,
        ),
        (
            "kotlin",
            r#"
class Svc {
    fun run(q: String): String {
        val msg = "hi ${q}"
        return msg
    }
}
"#,
        ),
        (
            "swift",
            r#"
struct Svc {
    func run(q: String) -> String {
        let msg = "hi \(q)"
        return msg
    }
}
"#,
        ),
        (
            "ruby",
            r#"
class Svc
    def run(q)
        msg = "hi #{q}"
        return msg
    end
end
"#,
        ),
    ];

    for &(lang, src) in cases {
        let hir = parse_and_lower(lang, src);
        let leaks = collect_raw_leaks_in_file(&hir);
        assert!(
            leaks.is_empty(),
            "language `{lang}` leaked HirExpr::Raw nodes: {leaks:?}"
        );
    }

    // Verify nested decorated Python handler is lowered as LocalFn with decorator + body.
    let py = parse_and_lower("python", cases[0].1);
    let init_fn = py
        .functions
        .iter()
        .find(|f| f.name == "init")
        .expect("init");
    assert!(
        has_stmt(&init_fn.body, &|s| matches!(
            s,
            HirStmt::LocalFn(f)
                if f.name == "handler"
                    && f.annotations.iter().any(|a| a.contains("@app.route"))
                    && has_expr(&f.body, &|e| matches!(e, HirExpr::Template { .. }))
        )),
        "nested decorated Python LocalFn must preserve decorator and body"
    );

    // Verify Java record fields and C# primary constructor fields are captured.
    let jhir = parse_and_lower("java", cases[2].1);
    let rec = jhir
        .classes
        .iter()
        .find(|c| c.name == "Item")
        .expect("Item record");
    assert_eq!(rec.fields.len(), 2);

    let chir = parse_and_lower("csharp", cases[3].1);
    let ctrl = chir
        .classes
        .iter()
        .find(|c| c.name == "Controller")
        .expect("Controller");
    assert_eq!(ctrl.fields.len(), 1);
    assert_eq!(ctrl.fields[0].name, "root");

    // Verify Go multi-LHS `v, err := r.URL.Query().Get("q"), ...` lowers cleanly with Call chain.
    let ghir = parse_and_lower("go", cases[1].1);
    let serve = ghir
        .functions
        .iter()
        .find(|f| f.name == "Serve")
        .expect("Serve");
    assert!(has_expr(&serve.body, &|e| matches!(
        e,
        HirExpr::Call { callee, .. }
            if matches!(callee.as_ref(), HirExpr::Field { field, .. } if field == "Get")
    )));

    // Verify Rust `Command::new("sh").arg("-c").arg(u).output()` chain lowers cleanly.
    let rhir = parse_and_lower("rust", cases[4].1);
    let exec_fn = rhir
        .functions
        .iter()
        .find(|f| f.name == "exec_cmd")
        .expect("exec_cmd");
    assert!(has_expr(&exec_fn.body, &|e| matches!(
        e,
        HirExpr::Call { callee, .. }
            if matches!(callee.as_ref(), HirExpr::Field { field, .. } if field == "new")
    )));
    assert!(has_expr(&exec_fn.body, &|e| matches!(
        e,
        HirExpr::Call { callee, .. }
            if matches!(callee.as_ref(), HirExpr::Field { field, .. } if field == "output")
    )));
}

#[test]
fn python_tuple_go_case_list_rust_turbofish_and_ts_async_template() {
    // 1. Python tuple literal in membership expression `("status", "version")` -> HirExpr::List
    let py = parse_and_lower(
        "python",
        "def run(action):\n    if action not in (\"status\", \"version\"):\n        return\n",
    );
    let run = py.functions.iter().find(|f| f.name == "run").expect("run");
    assert!(
        has_expr(&run.body, &|e| matches!(
            e,
            HirExpr::List { elements, .. } if elements.len() == 2
        )),
        "Python tuple literal must lower to 2-element HirExpr::List"
    );

    // 2. Go multi-expression `case "fast", "full":` -> SwitchArm with 2 patterns
    let go = parse_and_lower(
        "go",
        "package p\nfunc f(m string) {\n    switch m {\n    case \"fast\", \"full\":\n        return\n    }\n}\n",
    );
    let gf = go.functions.iter().find(|f| f.name == "f").expect("f");
    assert!(
        has_stmt(&gf.body, &|s| matches!(
            s,
            HirStmt::Switch { arms, .. } if arms.iter().any(|a| a.patterns.len() == 2)
        )),
        "Go multi-value case clause must populate 2 switch arm patterns"
    );

    // 3. Rust method turbofish `raw.parse::<u64>()` preserves `parse::<u64>`
    let rs = parse_and_lower("rust", "fn f(raw: &str) { let id = raw.parse::<u64>(); }\n");
    let rf = rs.functions.iter().find(|f| f.name == "f").expect("f");
    assert!(
        has_expr(&rf.body, &|e| matches!(
            e,
            HirExpr::Call { callee, .. }
                if matches!(callee.as_ref(), HirExpr::Field { field, .. } if field == "parse::<u64>")
        )),
        "Rust turbofish method call must preserve `parse::<u64>`"
    );

    // 4. TS `export async function` + `await` + template string
    let ts = parse_and_lower(
        "typescript",
        "export async function executeRaw(code: string) {\n  const sql = `SELECT * FROM t WHERE c = '${code}'`;\n  return await pool.query(sql);\n}\n",
    );
    let tf = ts
        .functions
        .iter()
        .find(|f| f.name == "executeRaw")
        .expect("executeRaw");
    assert!(
        has_expr(&tf.body, &|e| matches!(
            e,
            HirExpr::Template { parts, .. } if parts.len() == 3
        )),
        "TS template literal must lower to 3-part HirExpr::Template, got: {:?}",
        tf.body
    );
    assert_eq!(tf.params.len(), 1);
    assert_eq!(tf.params[0].name, "code");
    assert_eq!(tf.params[0].ty.as_deref(), Some("string"));

    // 5. Java nested inner class, switch arm statements, and `new String[]{...}` array init
    let java = parse_and_lower(
        "java",
        r#"class Outer {
            void run(String p) {
                String bar = new Inner().doSomething(p);
                String[] arr = new String[]{"a", bar};
                switch ('A') {
                    case 'A':
                        bar = "safe";
                        break;
                    default:
                        bar = arr[1];
                        break;
                }
            }
            private class Inner {
                String doSomething(String x) { return "const"; }
            }
        }"#,
    );
    assert!(
        java.classes
            .iter()
            .any(|c| c.name == "Inner" && c.methods.iter().any(|m| m.name == "doSomething")),
        "Java nested inner class must be emitted in HirFile.classes: {:?}",
        java.classes.iter().map(|c| &c.name).collect::<Vec<_>>()
    );
    let outer = java
        .classes
        .iter()
        .find(|c| c.name == "Outer")
        .expect("Outer");
    let run = outer.methods.iter().find(|m| m.name == "run").expect("run");
    assert!(
        has_stmt(&run.body, &|s| matches!(
            s,
            HirStmt::Switch { arms, .. } if arms.iter().any(|a| a.body.len() >= 2)
        )),
        "Java switch arm statements must populate arm.body: {:?}",
        run.body
    );
    assert!(
        has_expr(&run.body, &|e| matches!(
            e,
            HirExpr::List { elements, .. } if elements.len() == 2
        )),
        "Java `new String[]{{...}}` must lower to 2-element HirExpr::List: {:?}",
        run.body
    );

    // PHP language-spec backtick execution operator (`cmd`) lowers to `shell_exec(...)`
    let php_bt = parse_and_lower(
        "php",
        "<?php\n$out = `cat /tmp/tainted.txt`;\n$dyn = `ls $out`;\n?>",
    );
    assert!(
        has_expr(&php_bt.top_stmts, &|e| matches!(
            e,
            HirExpr::Call { callee, args, .. }
                if matches!(callee.as_ref(), HirExpr::Ident { name, .. } if name == "shell_exec")
                && args.len() == 1
        )),
        "PHP backtick operator must lower to shell_exec(...): {:?}",
        php_bt.top_stmts
    );
    assert!(
        has_expr(&php_bt.top_stmts, &|e| matches!(
            e,
            HirExpr::Template { parts, .. }
                if parts.iter().any(|p| matches!(p, HirTemplatePart::Expr(HirExpr::Ident { name, .. }) if name == "out"))
        )),
        "PHP backtick operator with $var must preserve template interpolation: {:?}",
        php_bt.top_stmts
    );

    // C preprocessor conditional trivia (#ifdef/#endif) inside blocks must not swallow
    // the immediately following statement/LHS identifier into HirExpr::Raw.
    let c_preproc = parse_and_lower(
        "c",
        r#"
void f(const char *s) {
    int data = -1;
    do {
#ifdef _WIN32
        if (foo() != 0) { break; }
        int w = 1;
#endif
        data = atoi(s);
    } while (0);
}
"#,
    );
    let f_fn = c_preproc
        .functions
        .iter()
        .find(|f| f.name == "f")
        .expect("f function");
    assert!(
        has_stmt(&f_fn.body, &|s| matches!(
            s,
            HirStmt::Assign { target: HirTarget::Ident(n), .. } if n == "data"
        )),
        "C assignment immediately after #endif must lower to HirStmt::Assign on `data`: {:?}",
        f_fn.body
    );

    // C function-pointer variable declaration `void (*fp)(int *) = do_free;` must lower
    // `ordinary_function_pointer_declarator` to `HirStmt::VarDecl` targeting `fp` with `init = do_free`.
    let c_fnptr = parse_and_lower(
        "c",
        r#"
void do_free(int *q) { free(q); }
void test_fnptr() {
    void (*fp)(int *) = do_free;
    fp(0);
}
"#,
    );
    let tf = c_fnptr
        .functions
        .iter()
        .find(|f| f.name == "test_fnptr")
        .expect("test_fnptr");
    assert!(
        has_stmt(&tf.body, &|s| matches!(
            s,
            HirStmt::VarDecl {
                target: HirTarget::Ident(n),
                init: Some(HirExpr::Ident { name: init_name, .. }),
                ..
            } if n == "fp" && init_name == "do_free"
        )),
        "C ordinary_function_pointer_declarator must lower to VarDecl `fp = do_free`: {:?}",
        tf.body
    );
}

#[test]
fn p2_goto_label_defer_spawn_and_scoped_resources_across_languages() {
    // 1. C: goto + label cleanup, static/extern linkage, pointer/array params
    let c_hir = parse_and_lower(
        "c",
        r#"
extern void release(void *p);
static int helper(const char *src, char dst[64]) {
    void *p = alloc(64);
    if (!p) goto cleanup;
    copy(dst, src);
cleanup:
    release(p);
    return 0;
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&c_hir).is_empty());
    let helper = c_hir
        .functions
        .iter()
        .find(|f| f.name == "helper")
        .expect("helper");
    assert_eq!(helper.visibility, HirVisibility::Unknown);
    assert!(helper.is_static);
    assert_eq!(helper.return_ty.as_deref(), Some("int"));
    assert_eq!(helper.params.len(), 2);
    let p0_ty = helper.params[0].parsed_type("c").expect("src type");
    assert!(p0_ty.is_pointer());
    assert!(p0_ty.is_const);
    assert_eq!(p0_ty.kind, HirTypeKind::Char);
    let p1_ty = helper.params[1].parsed_type("c").expect("dst type");
    assert_eq!(p1_ty.fixed_array_len(), Some(64));
    assert_eq!(p1_ty.kind, HirTypeKind::Char);
    assert!(
        has_stmt(&helper.body, &|s| matches!(
            s,
            HirStmt::Goto { label, .. } if label == "cleanup"
        )),
        "C goto must lower to HirStmt::Goto: {:?}",
        helper.body
    );
    assert!(
        has_stmt(&helper.body, &|s| matches!(
            s,
            HirStmt::Label { name, stmt: Some(_), .. } if name == "cleanup"
        )),
        "C label must lower to HirStmt::Label with attached stmt: {:?}",
        helper.body
    );

    // 2. C++: delete, delete[], alignof, sizeof, co_await, ref parameter modes
    let cpp_hir = parse_and_lower(
        "cpp",
        r#"
void process(const int &in_val, int &out_val) {
    int *p = new int(in_val);
    int *arr = new int[4];
    int a = alignof(double);
    int b = sizeof(int *);
    out_val = a + b;
    delete p;
    delete[] arr;
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&cpp_hir).is_empty());
    let proc_fn = cpp_hir
        .functions
        .iter()
        .find(|f| f.name == "process")
        .expect("process");
    assert_eq!(
        proc_fn.params[0].mode,
        HirParamMode::ByRef,
        "cpp params: {:?}",
        proc_fn.params
    );
    assert_eq!(proc_fn.params[1].mode, HirParamMode::ByMutRef);
    assert!(has_expr(&proc_fn.body, &|e| matches!(
        e,
        HirExpr::Delete {
            is_array: false,
            ..
        }
    )));
    assert!(has_expr(&proc_fn.body, &|e| matches!(
        e,
        HirExpr::Delete { is_array: true, .. }
    )));
    assert!(has_expr(&proc_fn.body, &|e| matches!(
        e,
        HirExpr::SizeOf {
            is_alignof: true,
            operand: SizeOfOperand::Type(_),
            ..
        }
    )));
    assert!(has_expr(&proc_fn.body, &|e| matches!(
        e,
        HirExpr::SizeOf {
            is_alignof: false,
            operand: SizeOfOperand::Type(t),
            ..
        } if t.contains('*')
    )));

    // 3. Go: defer, spawn (go), slice, goto/label, exported vs internal visibility
    let go_hir = parse_and_lower(
        "go",
        r#"
package main

func Serve(buf []byte, n int) []byte {
    defer closeConn()
    go audit(n)
    if n < 0 {
        goto done
    }
    return buf[1:n]
done:
    return buf[:0]
}

func helper() {}
"#,
    );
    assert!(collect_raw_leaks_in_file(&go_hir).is_empty());
    let serve = go_hir
        .functions
        .iter()
        .find(|f| f.name == "Serve")
        .expect("Serve");
    assert_eq!(serve.visibility, HirVisibility::Public);
    assert!(serve.is_exported);
    let go_helper = go_hir
        .functions
        .iter()
        .find(|f| f.name == "helper")
        .expect("helper");
    assert_eq!(go_helper.visibility, HirVisibility::Internal);
    assert!(!go_helper.is_exported);
    assert!(has_stmt(&serve.body, &|s| matches!(
        s,
        HirStmt::Defer { body, .. } if !body.is_empty()
    )));
    assert!(has_stmt(&serve.body, &|s| matches!(
        s,
        HirStmt::Spawn { .. }
    )));
    assert!(has_stmt(&serve.body, &|s| matches!(
        s,
        HirStmt::Goto { label, .. } if label == "done"
    )));
    assert!(has_stmt(&serve.body, &|s| matches!(
        s,
        HirStmt::Label { name, stmt: Some(_), .. } if name == "done"
    )));
    assert!(has_expr(&serve.body, &|e| matches!(
        e,
        HirExpr::Slice {
            start: Some(_),
            end: Some(_),
            ..
        }
    )));
    assert!(has_expr(&serve.body, &|e| matches!(
        e,
        HirExpr::Slice {
            start: None,
            end: Some(_),
            ..
        }
    )));

    // 4. Python: with / async with -> ScopedResource, await -> Await, slice -> Slice
    let py_hir = parse_and_lower(
        "python",
        r#"
async def fetch(arr, n):
    with open("a") as f:
        part = arr[1:n:2]
    async with acquire() as lk:
        res = await read(lk)
    return part
"#,
    );
    assert!(collect_raw_leaks_in_file(&py_hir).is_empty());
    let fetch = py_hir
        .functions
        .iter()
        .find(|f| f.name == "fetch")
        .expect("fetch");
    assert!(has_stmt(&fetch.body, &|s| matches!(
        s,
        HirStmt::ScopedResource {
            kind: ResourceScopeKind::With,
            is_async: false,
            resources,
            body,
            ..
        } if !resources.is_empty() && !body.is_empty()
    )));
    assert!(has_stmt(&fetch.body, &|s| matches!(
        s,
        HirStmt::ScopedResource {
            kind: ResourceScopeKind::With,
            is_async: true,
            ..
        }
    )));
    assert!(has_expr(&fetch.body, &|e| matches!(
        e,
        HirExpr::Await { .. }
    )));
    assert!(has_expr(&fetch.body, &|e| matches!(
        e,
        HirExpr::Slice {
            start: Some(_),
            end: Some(_),
            step: Some(_),
            ..
        }
    )));

    // 5. Java: try-with-resources, synchronized -> ScopedResource(Lock), visibility/static
    let java_hir = parse_and_lower(
        "java",
        r#"
public class Vault {
    private static int count = 0;
    public static void run(Object mu) {
        synchronized (mu) {
            count = count + 1;
        }
        try (Stream s = open()) {
            use(s);
        } catch (Exception e) {
            log(e);
        }
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&java_hir).is_empty());
    let vault = &java_hir.classes[0];
    assert_eq!(vault.visibility, HirVisibility::Public);
    assert!(vault.is_exported);
    assert_eq!(vault.fields[0].visibility, HirVisibility::Private);
    assert!(vault.fields[0].is_static);
    let run_m = &vault.methods[0];
    assert_eq!(run_m.visibility, HirVisibility::Public);
    assert!(run_m.is_static);
    assert!(has_stmt(&run_m.body, &|s| matches!(
        s,
        HirStmt::ScopedResource {
            kind: ResourceScopeKind::Lock,
            resources,
            body,
            ..
        } if !resources.is_empty() && !body.is_empty()
    )));
    assert!(has_stmt(&run_m.body, &|s| matches!(
        s,
        HirStmt::Try {
            resources,
            body,
            catches,
            ..
        } if !resources.is_empty() && !body.is_empty() && !catches.is_empty()
    )));

    // 6. C#: using/lock/fixed ScopedResource, goto/label, in/ref/out param modes
    let cs_hir = parse_and_lower(
        "csharp",
        r#"
public class Worker {
    internal void Run(in int a, ref int b, out int c) {
        c = a + b;
        lock (syncObj) {
            b = c;
        }
        using var r = Open();
        if (b < 0) goto finish;
    finish:
        return;
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&cs_hir).is_empty());
    let run_cs = &cs_hir.classes[0].methods[0];
    assert_eq!(run_cs.visibility, HirVisibility::Internal);
    assert_eq!(
        run_cs.params[0].mode,
        HirParamMode::ByRef,
        "cs params: {:?}",
        run_cs.params
    );
    assert_eq!(run_cs.params[1].mode, HirParamMode::ByMutRef);
    assert_eq!(run_cs.params[2].mode, HirParamMode::Out);
    assert!(has_stmt(&run_cs.body, &|s| matches!(
        s,
        HirStmt::ScopedResource {
            kind: ResourceScopeKind::Lock,
            ..
        }
    )));
    assert!(has_stmt(&run_cs.body, &|s| matches!(
        s,
        HirStmt::ScopedResource {
            kind: ResourceScopeKind::Using,
            resources,
            body,
            ..
        } if !resources.is_empty() && body.is_empty()
    )));
    assert!(has_stmt(&run_cs.body, &|s| matches!(
        s,
        HirStmt::Goto { label, .. } if label == "finish"
    )));
    assert!(has_stmt(&run_cs.body, &|s| matches!(
        s,
        HirStmt::Label { name, .. } if name == "finish"
    )));

    // 7. PHP: goto/label, by-ref parameter, nullable type, visibility
    let php_hir = parse_and_lower(
        "php",
        r#"<?php
class Store {
    private static function bump(?int &$x): void {
        if ($x === null) { goto end; }
        $x = $x + 1;
    end:
        return;
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&php_hir).is_empty());
    let bump = &php_hir.classes[0].methods[0];
    assert_eq!(bump.visibility, HirVisibility::Private);
    assert!(bump.is_static);
    assert_eq!(bump.params[0].mode, HirParamMode::ByMutRef);
    let p_ty = bump.params[0].parsed_type("php").expect("?int");
    assert!(p_ty.is_nullable);
    assert_eq!(p_ty.kind, HirTypeKind::SignedInt(64));
    assert!(has_stmt(&bump.body, &|s| matches!(
        s,
        HirStmt::Goto { label, .. } if label == "end"
    )));
    assert!(has_stmt(&bump.body, &|s| matches!(
        s,
        HirStmt::Label { name, .. } if name == "end"
    )));

    // 8. Rust: pub / pub(crate) visibility, & / &mut param modes, .await, ranges
    let rs_hir = parse_and_lower(
        "rust",
        r#"
pub async fn api(a: &u8, b: &mut [u8; 16]) {
    let x = fetch().await;
    for i in 0..16 {
        b[i] = *a;
    }
    let inclusive = 0..=15;
    let open = ..8;
}

pub(crate) fn internal_fn() {}
"#,
    );
    assert!(collect_raw_leaks_in_file(&rs_hir).is_empty());
    let api = rs_hir
        .functions
        .iter()
        .find(|f| f.name == "api")
        .expect("api");
    assert_eq!(api.visibility, HirVisibility::Public);
    assert!(api.is_exported);
    assert_eq!(api.params[0].mode, HirParamMode::ByRef);
    assert_eq!(api.params[1].mode, HirParamMode::ByMutRef);
    let rs_int = rs_hir
        .functions
        .iter()
        .find(|f| f.name == "internal_fn")
        .expect("internal_fn");
    assert_eq!(rs_int.visibility, HirVisibility::Internal);
    assert!(!rs_int.is_exported);
    assert!(has_expr(&api.body, &|e| matches!(e, HirExpr::Await { .. })));
    assert!(has_expr(&api.body, &|e| matches!(
        e,
        HirExpr::Range {
            start: Some(_),
            end: Some(_),
            inclusive: false,
            ..
        }
    )));
    assert!(has_expr(&api.body, &|e| matches!(
        e,
        HirExpr::Range {
            start: Some(_),
            end: Some(_),
            inclusive: true,
            ..
        }
    )));
    assert!(has_expr(&api.body, &|e| matches!(
        e,
        HirExpr::Range {
            start: None,
            end: Some(_),
            inclusive: false,
            ..
        }
    )));
}

#[test]
fn p3_c_multi_init_comma_loops_sizeof_macros_and_semantics() {
    let c_hir = parse_and_lower(
        "c",
        r#"
#define BUF_SZ (1 << 10)
#define HALF (4 * 128)
#define ERR (-1)

int scan(int mat[4][8], int n) {
    int sz_t = sizeof(unsigned long);
    int sz_e = sizeof(mat);
    int sum = 0;
    for (int i = 0, j = n - 1; i < j; i++, j--) {
        sum = sum + i + j;
    }
    return sum + sz_t + sz_e;
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&c_hir).is_empty());
    assert!(
        c_hir
            .consts
            .iter()
            .any(|(k, v)| k == "BUF_SZ" && *v == HirLiteral::Int(1024)),
        "expected BUF_SZ == 1024 in {:?}",
        c_hir.consts
    );
    assert!(
        c_hir
            .consts
            .iter()
            .any(|(k, v)| k == "HALF" && *v == HirLiteral::Int(512)),
        "expected HALF == 512 in {:?}",
        c_hir.consts
    );
    assert!(
        c_hir
            .consts
            .iter()
            .any(|(k, v)| k == "ERR" && *v == HirLiteral::Int(-1)),
        "expected ERR == -1 in {:?}",
        c_hir.consts
    );
    assert_eq!(
        c_hir.semantics().signed_int_overflow,
        IntOverflowBehavior::UndefinedBehavior
    );
    assert!(!c_hir.semantics().bounds_checked_indexing);

    let scan = c_hir
        .functions
        .iter()
        .find(|f| f.name == "scan")
        .expect("scan");
    let mat_ty = scan.params[0].parsed_type("c").expect("mat type");
    assert_eq!(mat_ty.array_dims, vec![Some(4), Some(8)]);
    assert_eq!(mat_ty.kind, HirTypeKind::SignedInt(32));

    assert!(has_expr(&scan.body, &|e| matches!(
        e,
        HirExpr::SizeOf {
            operand: SizeOfOperand::Type(t),
            is_alignof: false,
            ..
        } if t == "unsigned long"
    )));
    assert!(has_expr(&scan.body, &|e| matches!(
        e,
        HirExpr::SizeOf {
            operand: SizeOfOperand::Expr(inner),
            is_alignof: false,
            ..
        } if matches!(inner.as_ref(), HirExpr::Ident { name, .. } if name == "mat")
    )));
    assert!(
        has_stmt(&scan.body, &|s| matches!(
            s,
            HirStmt::Loop {
                init: Some(init_stmt),
                update: Some(upd_stmt),
                ..
            } if matches!(init_stmt.as_ref(), HirStmt::Block { stmts, .. } if stmts.len() == 2)
                && matches!(upd_stmt.as_ref(), HirStmt::Expr { expr: HirExpr::Comma { exprs, .. }, .. } if exprs.len() == 2)
        )),
        "multi-init + comma-update C for loop must preserve both decls and both updates: {:#?}",
        scan.body
    );

    // Structured type parser checks across languages
    let ts_u = parse_type("typescript", "number | undefined");
    assert!(ts_u.is_nullable);
    assert_eq!(ts_u.kind, HirTypeKind::Float(64));
    let rust_slice = parse_type("rust", "&[u8]");
    assert!(rust_slice.is_reference);
    assert!(!rust_slice.is_mutable_ref);
    assert!(rust_slice.is_array());
    assert_eq!(rust_slice.kind, HirTypeKind::UnsignedInt(8));
}

#[test]
fn p2_p3_tier2_kotlin_swift_ruby_parity() {
    // Kotlin: visibility, suspend -> async, typed val/var, inclusive for-range
    let kt_hir = parse_and_lower(
        "kotlin",
        r#"
public class Service {
    private val limit: Int? = null
    private suspend fun load(id: Int?): String? {
        val local: Int = 10
        for (i in 0..local) {
            ping(i)
        }
        return null
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&kt_hir).is_empty());
    let svc = &kt_hir.classes[0];
    assert_eq!(svc.visibility, HirVisibility::Public);
    assert!(svc.is_exported);
    assert_eq!(svc.fields[0].visibility, HirVisibility::Private);
    let fld_ty = svc.fields[0].parsed_type("kotlin").expect("Int?");
    assert!(fld_ty.is_nullable);
    assert_eq!(fld_ty.kind, HirTypeKind::SignedInt(32));
    let load = &svc.methods[0];
    assert_eq!(load.visibility, HirVisibility::Private);
    assert!(load.is_async);
    assert!(load.parsed_return_type("kotlin").unwrap().is_nullable);
    assert!(has_stmt(&load.body, &|s| matches!(
        s,
        HirStmt::VarDecl { ty: Some(t), .. } if t == "Int"
    )));
    assert!(has_stmt(&load.body, &|s| matches!(
        s,
        HirStmt::Loop {
            iter_var: Some(HirTarget::Ident(v)),
            iter_expr: Some(HirExpr::Range { inclusive: true, .. }),
            ..
        } if v == "i"
    )));

    // Swift: defer, guard, guard let, inout param, await, exclusive range, typed var
    let sw_hir = parse_and_lower(
        "swift",
        r#"
public struct Store {
    private func step(x: inout Int, n: Int) async {
        defer {
            close(x)
        }
        var count: Int? = nil
        guard n > 0 else {
            return
        }
        guard let cur = count else {
            return
        }
        let val = await fetch(cur)
        for i in 0..<n {
            x = x + i + val
        }
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&sw_hir).is_empty());
    let store = &sw_hir.classes[0];
    assert_eq!(store.visibility, HirVisibility::Public);
    let step = &store.methods[0];
    assert_eq!(step.visibility, HirVisibility::Private);
    assert!(step.is_async);
    assert_eq!(step.params[0].mode, HirParamMode::ByMutRef);
    assert!(has_stmt(&step.body, &|s| matches!(
        s,
        HirStmt::Defer { body, .. } if !body.is_empty()
    )));
    assert!(has_stmt(&step.body, &|s| matches!(
        s,
        HirStmt::VarDecl { target: HirTarget::Ident(n), ty: Some(t), .. } if n == "count" && t == "Int?"
    )));
    assert!(has_stmt(&step.body, &|s| matches!(
        s,
        HirStmt::If { then_body, .. } if !then_body.is_empty()
    )));
    assert!(has_stmt(&step.body, &|s| matches!(
        s,
        HirStmt::Block { stmts, .. } if stmts.len() == 2
            && matches!(&stmts[0], HirStmt::VarDecl { target: HirTarget::Ident(n), .. } if n == "cur")
            && matches!(&stmts[1], HirStmt::If { .. })
    )));
    assert!(has_expr(&step.body, &|e| matches!(
        e,
        HirExpr::Await { .. }
    )));
    assert!(has_stmt(&step.body, &|s| matches!(
        s,
        HirStmt::Loop {
            iter_var: Some(HirTarget::Ident(v)),
            iter_expr: Some(HirExpr::Range { inclusive: false, .. }),
            ..
        } if v == "i"
    )));

    // Ruby: self.method -> is_static, private section visibility, inclusive/exclusive ranges
    let rb_hir = parse_and_lower(
        "ruby",
        r#"
class Repo
  def self.open(path)
    path
  end

  def query(n)
    a = 0..n
    b = 0...n
    a
  end

  private

  def secret_helper
    1
  end
end
"#,
    );
    assert!(collect_raw_leaks_in_file(&rb_hir).is_empty());
    let repo = &rb_hir.classes[0];
    let open_m = repo
        .methods
        .iter()
        .find(|m| m.name == "open")
        .expect("open");
    assert!(open_m.is_static);
    assert_eq!(open_m.visibility, HirVisibility::Public);
    let query_m = repo
        .methods
        .iter()
        .find(|m| m.name == "query")
        .expect("query");
    assert_eq!(query_m.visibility, HirVisibility::Public);
    assert!(has_expr(&query_m.body, &|e| matches!(
        e,
        HirExpr::Range {
            inclusive: true,
            ..
        }
    )));
    assert!(has_expr(&query_m.body, &|e| matches!(
        e,
        HirExpr::Range {
            inclusive: false,
            ..
        }
    )));
    let secret_m = repo
        .methods
        .iter()
        .find(|m| m.name == "secret_helper")
        .expect("secret_helper");
    assert_eq!(secret_m.visibility, HirVisibility::Private);
}

#[test]
fn c_and_cpp_switch_multi_statement_stacked_and_nested_arms() {
    // 1. C multi-statement `case:` arm starting with unmatched `if` guard + deref + `break;`,
    //    and multi-statement `default:` arm.
    let c_guard_src = r#"
void printIntLine(int x);
void printLine(const char *s);
void cleanup(void);
void exit(int code);
void handle(int *data) {
    switch (6) {
        case 6:
            if (data == NULL) { exit(-1); }
            printIntLine(*data);
            break;
        default:
            printLine("Benign");
            cleanup();
            break;
    }
}
"#;
    let c_guard_hir = parse_and_lower("c", c_guard_src);
    assert!(
        collect_raw_leaks_in_file(&c_guard_hir).is_empty(),
        "C switch must have zero Raw leaks: {:?}",
        collect_raw_leaks_in_file(&c_guard_hir)
    );
    let handle = c_guard_hir
        .functions
        .iter()
        .find(|f| f.name == "handle")
        .expect("handle fn");
    let (arms, default) = match handle.body.as_slice() {
        [
            HirStmt::Switch {
                scrutinee:
                    HirExpr::Lit {
                        value: HirLiteral::Int(6),
                        ..
                    },
                arms,
                default,
                ..
            },
        ] => (arms, default),
        other => panic!("expected single Switch(6) in handle(), got: {other:?}"),
    };
    assert_eq!(arms.len(), 1, "expected 1 case arm, got: {arms:?}");
    assert!(arms[0].falls_through);
    assert_eq!(arms[0].patterns.len(), 1);
    assert!(matches!(
        arms[0].patterns[0],
        HirExpr::Lit {
            value: HirLiteral::Int(6),
            ..
        }
    ));
    assert_eq!(
        arms[0].body.len(),
        3,
        "case 6 must keep all 3 sibling statements (if, printIntLine(*data), break): {:?}",
        arms[0].body
    );
    assert!(matches!(arms[0].body[0], HirStmt::If { .. }));
    assert!(has_expr(std::slice::from_ref(&arms[0].body[1]), &|e| {
        matches!(
            e,
            HirExpr::Deref { expr, .. }
                if matches!(expr.as_ref(), HirExpr::Ident { name, .. } if name == "data")
        )
    }));
    assert!(matches!(arms[0].body[2], HirStmt::Break { .. }));
    assert_eq!(
        default.len(),
        3,
        "default must keep all 3 sibling statements (printLine, cleanup, break): {default:?}"
    );
    assert!(matches!(default[2], HirStmt::Break { .. }));

    // 2. C stacked fallthrough labels (`case 1: case 2: s1; s2; break;`,
    //    unmatched stacked `case 3: case 4: if (...) s3; s4; break;`,
    //    and `case 5: default: d1; d2; break;`), plus GNU C range & trailing empty label.
    let c_stacked_src = r#"
void s1(void); void s2(void); void s3(void); void s4(void);
void d1(void); void d2(void);
void stacked(int x, int flag) {
    switch (x) {
        case 1:
        case 2:
            s1();
            s2();
            break;
        case 3:
        case 4:
            if (flag) { s3(); }
            s4();
            break;
        case 10 ... 20:
            s1();
            break;
        case 5:
        default:
            d1();
            d2();
            break;
    }
}
"#;
    let c_stacked_hir = parse_and_lower("c", c_stacked_src);
    assert!(
        collect_raw_leaks_in_file(&c_stacked_hir).is_empty(),
        "C stacked switch must have zero Raw leaks: {:?}",
        collect_raw_leaks_in_file(&c_stacked_hir)
    );
    let stacked = c_stacked_hir
        .functions
        .iter()
        .find(|f| f.name == "stacked")
        .expect("stacked fn");
    let (s_arms, s_default) = match stacked.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => (arms, default),
        other => panic!("expected Switch in stacked(), got: {other:?}"),
    };
    assert_eq!(
        s_arms.len(),
        6,
        "expected cases 1,2,3,4,10..=20,5: {s_arms:?}"
    );
    // case 1 falls through (empty body) into case 2 which has [s1(), s2(), break]
    assert!(s_arms[0].body.is_empty() && s_arms[0].falls_through);
    assert_eq!(s_arms[1].body.len(), 3, "case 2 body: {:?}", s_arms[1].body);
    assert!(matches!(s_arms[1].body[2], HirStmt::Break { .. }));
    // case 3 falls through (empty body) into case 4 which has [if(flag), s4(), break]
    assert!(s_arms[2].body.is_empty() && s_arms[2].falls_through);
    assert_eq!(s_arms[3].body.len(), 3, "case 4 body: {:?}", s_arms[3].body);
    assert!(matches!(s_arms[3].body[0], HirStmt::If { .. }));
    assert!(matches!(s_arms[3].body[2], HirStmt::Break { .. }));
    // GNU C range `case 10 ... 20:`
    assert!(matches!(
        s_arms[4].patterns.as_slice(),
        [HirExpr::Range {
            inclusive: true,
            ..
        }]
    ));
    assert_eq!(s_arms[4].body.len(), 2);
    // case 5 falls through (empty body) into default which has [d1(), d2(), break]
    assert!(s_arms[5].body.is_empty() && s_arms[5].falls_through);
    assert_eq!(s_default.len(), 3, "default body: {s_default:?}");
    assert!(matches!(s_default[2], HirStmt::Break { .. }));

    // 3. C nested `switch` inside a `case` arm (both as first stmt and as sibling stmt)
    //    must keep inner arms inside the inner `HirStmt::Switch` and NEVER leak into outer switch.
    let c_nested_src = r#"
void before(void); void inner1(void); void inner2(void);
void inner_def1(void); void inner_def2(void); void after(void);
void outer_def(void);
void nested(int x, int y) {
    switch (x) {
        case 1:
            switch (y) {
                case 10:
                    inner1();
                    inner2();
                    break;
                default:
                    inner_def1();
                    inner_def2();
                    break;
            }
            after();
            break;
        case 2:
            before();
            switch (y) {
                case 20:
                    inner1();
                    break;
                default:
                    inner_def1();
                    break;
            }
            after();
            break;
        default:
            outer_def();
            break;
    }
}
"#;
    let c_nested_hir = parse_and_lower("c", c_nested_src);
    assert!(
        collect_raw_leaks_in_file(&c_nested_hir).is_empty(),
        "C nested switch must have zero Raw leaks: {:?}",
        collect_raw_leaks_in_file(&c_nested_hir)
    );
    let nested_fn = c_nested_hir
        .functions
        .iter()
        .find(|f| f.name == "nested")
        .expect("nested fn");
    let (o_arms, o_default) = match nested_fn.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => (arms, default),
        other => panic!("expected outer Switch, got: {other:?}"),
    };
    assert_eq!(
        o_arms.len(),
        2,
        "outer switch must have ONLY cases 1 and 2 (no leaked inner cases): {o_arms:?}"
    );
    assert_eq!(
        o_default.len(),
        2,
        "outer default must have ONLY [outer_def(), break] (no leaked inner defaults): {o_default:?}"
    );
    // Outer case 1: [Switch(y), after(), break]
    assert_eq!(
        o_arms[0].body.len(),
        3,
        "outer case 1: {:?}",
        o_arms[0].body
    );
    match &o_arms[0].body[0] {
        HirStmt::Switch { arms, default, .. } => {
            assert_eq!(arms.len(), 1);
            assert_eq!(arms[0].body.len(), 3);
            assert_eq!(default.len(), 3);
        }
        other => panic!("expected inner Switch as first stmt of outer case 1, got: {other:?}"),
    }
    assert!(matches!(o_arms[0].body[2], HirStmt::Break { .. }));
    // Outer case 2: [before(), Switch(y), after(), break]
    assert_eq!(
        o_arms[1].body.len(),
        4,
        "outer case 2: {:?}",
        o_arms[1].body
    );
    match &o_arms[1].body[1] {
        HirStmt::Switch { arms, default, .. } => {
            assert_eq!(arms.len(), 1);
            assert_eq!(arms[0].body.len(), 2);
            assert_eq!(default.len(), 2);
        }
        other => panic!("expected inner Switch as second stmt of outer case 2, got: {other:?}"),
    }
    assert!(matches!(o_arms[1].body[3], HirStmt::Break { .. }));

    // 4. C++ switch with multi-statement `case:` and `default:`, stacked labels,
    //    `[[likely]]` attributes, and nested `switch`.
    let cpp_src = r#"
void printIntLine(int x);
void printLine(const char *s);
void exit(int code);
void a(); void b(); void inner1(); void inner2(); void after();
void handle_cpp(int *data, int x, int y) {
    switch (x) {
        case 6:
            if (data == nullptr) { exit(-1); }
            printIntLine(*data);
            break;
        case 1:
        case 2:
            a();
            b();
            break;
        case 3:
            switch (y) {
                case 10:
                    inner1();
                    inner2();
                    break;
                default:
                    b();
                    break;
            }
            after();
            break;
        default:
            printLine("Benign");
            a();
            break;
    }
}
"#;
    let cpp_hir = parse_and_lower("cpp", cpp_src);
    assert!(
        collect_raw_leaks_in_file(&cpp_hir).is_empty(),
        "C++ switch must have zero Raw leaks: {:?}",
        collect_raw_leaks_in_file(&cpp_hir)
    );
    let cpp_fn = cpp_hir
        .functions
        .iter()
        .find(|f| f.name == "handle_cpp")
        .expect("handle_cpp fn");
    let (cpp_arms, cpp_def) = match cpp_fn.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => (arms, default),
        other => panic!("expected Switch in handle_cpp(), got: {other:?}"),
    };
    assert_eq!(
        cpp_arms.len(),
        4,
        "C++ outer switch must have cases 6, 1, 2, 3 (no leaked inner arms): {cpp_arms:?}"
    );
    assert_eq!(
        cpp_arms[0].body.len(),
        3,
        "C++ case 6: {:?}",
        cpp_arms[0].body
    );
    assert!(matches!(cpp_arms[0].body[0], HirStmt::If { .. }));
    assert!(has_expr(std::slice::from_ref(&cpp_arms[0].body[1]), &|e| {
        matches!(
            e,
            HirExpr::Deref { expr, .. }
                if matches!(expr.as_ref(), HirExpr::Ident { name, .. } if name == "data")
        )
    }));
    assert!(matches!(cpp_arms[0].body[2], HirStmt::Break { .. }));
    assert!(cpp_arms[1].body.is_empty());
    assert_eq!(
        cpp_arms[2].body.len(),
        3,
        "C++ case 2: {:?}",
        cpp_arms[2].body
    );
    assert_eq!(
        cpp_arms[3].body.len(),
        3,
        "C++ case 3: {:?}",
        cpp_arms[3].body
    );
    match &cpp_arms[3].body[0] {
        HirStmt::Switch { arms, default, .. } => {
            assert_eq!(arms.len(), 1);
            assert_eq!(arms[0].body.len(), 3);
            assert_eq!(default.len(), 2);
        }
        other => panic!("expected inner C++ Switch in case 3, got: {other:?}"),
    }
    assert_eq!(cpp_def.len(), 3, "C++ default: {cpp_def:?}");
}

#[test]
fn polyglot_switch_and_match_multi_statement_and_nested_non_regression() {
    // Java (classic multi-statement + nested switch + arrow switch)
    let java_hir = parse_and_lower(
        "java",
        r#"
class Sw {
    void f(int x, int y) {
        switch (x) {
            case 1:
            case 2:
                a();
                b();
                break;
            case 3:
                switch (y) {
                    case 9:
                        g();
                        h();
                        break;
                    default:
                        k();
                        break;
                }
                c();
                break;
            default:
                d();
                e();
                break;
        }
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&java_hir).is_empty());
    let jf = java_hir.classes[0]
        .methods
        .iter()
        .find(|f| f.name == "f")
        .expect("java f");
    match jf.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => {
            assert_eq!(arms.len(), 3);
            assert!(arms[0].body.is_empty());
            assert_eq!(arms[1].body.len(), 3);
            assert_eq!(arms[2].body.len(), 3);
            assert!(matches!(arms[2].body[0], HirStmt::Switch { .. }));
            assert_eq!(default.len(), 3);
        }
        other => panic!("Java switch mismatch: {other:?}"),
    }

    // JavaScript & TypeScript
    for (lang, sig) in [
        ("javascript", "(x, y)"),
        ("typescript", "(x: number, y: number)"),
    ] {
        let src = format!(
            r#"
function f{sig} {{
    switch (x) {{
        case 1:
        case 2:
            a();
            b();
            break;
        case 3:
            switch (y) {{
                case 9:
                    g();
                    h();
                    break;
                default:
                    k();
                    break;
            }}
            c();
            break;
        default:
            d();
            e();
            break;
    }}
}}
"#
        );
        let hir = parse_and_lower(lang, &src);
        assert!(
            collect_raw_leaks_in_file(&hir).is_empty(),
            "{lang} raw leaks: {:?}",
            collect_raw_leaks_in_file(&hir)
        );
        let f = hir.functions.iter().find(|f| f.name == "f").expect("fn f");
        match f.body.as_slice() {
            [HirStmt::Switch { arms, default, .. }] => {
                assert_eq!(arms.len(), 3, "{lang} outer arms: {arms:?}");
                assert!(arms[0].body.is_empty());
                assert_eq!(arms[1].body.len(), 3);
                assert_eq!(arms[2].body.len(), 3);
                assert!(matches!(arms[2].body[0], HirStmt::Switch { .. }));
                assert_eq!(default.len(), 3);
            }
            other => panic!("{lang} switch mismatch: {other:?}"),
        }
    }

    // PHP
    let php_hir = parse_and_lower(
        "php",
        r#"<?php
function f($x, $y) {
    switch ($x) {
        case 1:
        case 2:
            a();
            b();
            break;
        case 3:
            switch ($y) {
                case 9:
                    g();
                    h();
                    break;
                default:
                    k();
                    break;
            }
            c();
            break;
        default:
            d();
            e();
            break;
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&php_hir).is_empty());
    let pf = php_hir
        .functions
        .iter()
        .find(|f| f.name == "f")
        .expect("php f");
    match pf.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => {
            assert_eq!(arms.len(), 3);
            assert!(arms[0].body.is_empty());
            assert_eq!(arms[1].body.len(), 3);
            assert_eq!(arms[2].body.len(), 3);
            assert!(matches!(arms[2].body[0], HirStmt::Switch { .. }));
            assert_eq!(default.len(), 3);
        }
        other => panic!("PHP switch mismatch: {other:?}"),
    }

    // C# (verifies `statements_nonempty` multi-statement arms + nested switch)
    let cs_hir = parse_and_lower(
        "csharp",
        r#"
class Sw {
    void F(int x, int y) {
        switch (x) {
            case 1:
            case 2:
                a();
                b();
                break;
            case 3:
                switch (y) {
                    case 9:
                        g();
                        h();
                        break;
                    default:
                        k();
                        break;
                }
                c();
                break;
            default:
                d();
                e();
                break;
        }
    }
}
"#,
    );
    assert!(
        collect_raw_leaks_in_file(&cs_hir).is_empty(),
        "C# raw leaks: {:?}",
        collect_raw_leaks_in_file(&cs_hir)
    );
    let csf = cs_hir.classes[0]
        .methods
        .iter()
        .find(|f| f.name == "F")
        .expect("cs F");
    match csf.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => {
            assert_eq!(arms.len(), 3);
            assert!(arms[0].body.is_empty());
            assert_eq!(arms[1].body.len(), 3);
            assert_eq!(arms[2].body.len(), 3);
            assert!(matches!(arms[2].body[0], HirStmt::Switch { .. }));
            assert_eq!(default.len(), 3);
        }
        other => panic!("C# switch mismatch: {other:?}"),
    }

    // Go
    let go_hir = parse_and_lower(
        "go",
        r#"
package p
func f(x, y int) {
    switch x {
    case 1, 2:
        a()
        b()
    case 3:
        switch y {
        case 9:
            g()
            h()
        default:
            k()
        }
        c()
    default:
        d()
        e()
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&go_hir).is_empty());
    let gf = go_hir
        .functions
        .iter()
        .find(|f| f.name == "f")
        .expect("go f");
    match gf.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => {
            assert_eq!(arms.len(), 2);
            assert_eq!(arms[0].patterns.len(), 2);
            assert_eq!(arms[0].body.len(), 2);
            assert_eq!(arms[1].body.len(), 2);
            assert!(matches!(arms[1].body[0], HirStmt::Switch { .. }));
            assert_eq!(default.len(), 2);
        }
        other => panic!("Go switch mismatch: {other:?}"),
    }

    // Rust
    let rs_hir = parse_and_lower(
        "rust",
        r#"
fn f(x: i32, y: i32) {
    match x {
        1 => {
            a();
            b();
        }
        2 => {
            match y {
                9 => {
                    g();
                    h();
                }
                _ => k(),
            }
            c();
        }
        _ => {
            d();
            e();
        }
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&rs_hir).is_empty());
    let rf = rs_hir
        .functions
        .iter()
        .find(|f| f.name == "f")
        .expect("rust f");
    match rf.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => {
            assert_eq!(arms.len(), 2);
            assert_eq!(arms[0].body.len(), 2);
            assert_eq!(arms[1].body.len(), 2);
            assert!(matches!(arms[1].body[0], HirStmt::Switch { .. }));
            assert_eq!(default.len(), 2);
        }
        other => panic!("Rust match mismatch: {other:?}"),
    }

    // Bash
    let sh_hir = parse_and_lower(
        "bash",
        r#"
f() {
    case "$x" in
        1)
            a
            b
            ;;
        2)
            case "$y" in
                9) g; h;;
                *) k;;
            esac
            c
            ;;
        *)
            d
            e
            ;;
    esac
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&sh_hir).is_empty());
    let sf = sh_hir
        .functions
        .iter()
        .find(|f| f.name == "f")
        .expect("bash f");
    match sf.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => {
            assert_eq!(arms.len(), 2);
            assert_eq!(arms[0].body.len(), 2);
            assert_eq!(arms[1].body.len(), 2);
            assert!(matches!(arms[1].body[0], HirStmt::Switch { .. }));
            assert_eq!(default.len(), 2);
        }
        other => panic!("Bash case mismatch: {other:?}"),
    }

    // Python
    let py_hir = parse_and_lower(
        "python",
        r#"
def f(x, y):
    match x:
        case 1:
            a()
            b()
        case 2:
            match y:
                case 9:
                    g()
                    h()
                case _:
                    k()
            c()
        case _:
            d()
            e()
"#,
    );
    assert!(collect_raw_leaks_in_file(&py_hir).is_empty());
    let pyf = py_hir
        .functions
        .iter()
        .find(|f| f.name == "f")
        .expect("python f");
    match pyf.body.as_slice() {
        [HirStmt::Switch { arms, default, .. }] => {
            assert_eq!(arms.len(), 2);
            assert_eq!(arms[0].body.len(), 2);
            assert_eq!(arms[1].body.len(), 2);
            assert!(matches!(arms[1].body[0], HirStmt::Switch { .. }));
            assert_eq!(default.len(), 2);
        }
        other => panic!("Python match mismatch: {other:?}"),
    }
}

#[test]
fn cpp_local_reference_declarators_preserve_reference_type() {
    let src = r#"
void refs() {
    int data;
    int &dataRef = data;
    int *ptr = nullptr;
    int *&ptrRef = ptr;
    int &&rref = 5;
}
"#;
    let hir = parse_and_lower("cpp", src);
    assert!(collect_raw_leaks_in_file(&hir).is_empty());
    let f = hir.functions.iter().find(|f| f.name == "refs").unwrap();
    let find_ty = |var: &str| {
        f.body
            .iter()
            .find_map(|s| match s {
                HirStmt::VarDecl {
                    target: HirTarget::Ident(n),
                    ty,
                    ..
                } if n == var => ty.as_deref(),
                _ => None,
            })
            .map(|t| ironoak_hir::parse_type("cpp", t))
    };
    let dr = find_ty("dataRef").expect("dataRef ty");
    assert!(dr.is_reference, "expected dataRef to be reference: {dr:?}");
    assert_eq!(dr.pointer_depth, 0);

    let pr = find_ty("ptrRef").expect("ptrRef ty");
    assert!(pr.is_reference, "expected ptrRef to be reference: {pr:?}");
    assert_eq!(pr.pointer_depth, 1);

    let rr = find_ty("rref").expect("rref ty");
    assert!(rr.is_reference, "expected rref to be reference: {rr:?}");
}

#[test]
fn c99_for_loops_lower_init_cond_and_update_cleanly() {
    let src = r#"
void loops(size_t n, int *p) {
    for (int i = 0; i <= 5; i++) { a(i); }
    for (int i = 0, j = 10; i < j; i++, j--) { a(i); }
    for (size_t i = 0; i < n; i++) { a(i); }
    for (int *q = p, *r = p; q != r; q++) { a(q); }
    int k;
    for (k = 0; k < 5; k++) { a(k); }
    for (; k < 5; k++) { a(k); }
    for (;;) {}
}
"#;
    let hir = parse_and_lower("c", src);
    assert!(
        collect_raw_leaks_in_file(&hir).is_empty(),
        "C for-loop raw leaks: {:?}",
        collect_raw_leaks_in_file(&hir)
    );
    let f = hir.functions.iter().find(|f| f.name == "loops").unwrap();
    let loops: Vec<&HirStmt> = f
        .body
        .iter()
        .filter(|s| matches!(s, HirStmt::Loop { .. }))
        .collect();
    assert_eq!(loops.len(), 7, "expected 7 loops, got {loops:?}");

    // 1. for (int i = 0; i <= 5; i++)
    match loops[0] {
        HirStmt::Loop {
            init: Some(init),
            cond:
                Some(HirExpr::Binary {
                    op: BinOp::Le,
                    left,
                    right,
                    ..
                }),
            update: Some(upd),
            iter_var: None,
            iter_expr: None,
            ..
        } => {
            assert!(
                matches!(
                    init.as_ref(),
                    HirStmt::VarDecl {
                        target: HirTarget::Ident(nm),
                        ty: Some(ty),
                        init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }),
                        is_const: false,
                        ..
                    } if nm == "i" && ty == "int"
                ),
                "unexpected C basic init: {init:?}"
            );
            assert!(matches!(left.as_ref(), HirExpr::Ident { name, .. } if name == "i"));
            assert!(matches!(
                right.as_ref(),
                HirExpr::Lit {
                    value: HirLiteral::Int(5),
                    ..
                }
            ));
            assert!(
                matches!(
                    upd.as_ref(),
                    HirStmt::Assign {
                        target: HirTarget::Ident(nm),
                        op: AssignOp::AddAssign,
                        value: HirExpr::Lit { value: HirLiteral::Int(1), .. },
                        ..
                    } if nm == "i"
                ),
                "unexpected C basic update: {upd:?}"
            );
        }
        other => panic!("unexpected C basic loop: {other:?}"),
    }

    // 2. for (int i = 0, j = 10; i < j; i++, j--)
    match loops[1] {
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } => {
            match init.as_ref() {
                HirStmt::Block { stmts, .. } => {
                    assert_eq!(stmts.len(), 2, "expected 2 var decls: {stmts:?}");
                    assert!(matches!(
                        &stmts[0],
                        HirStmt::VarDecl {
                            target: HirTarget::Ident(nm),
                            ty: Some(ty),
                            init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }),
                            ..
                        } if nm == "i" && ty == "int"
                    ));
                    assert!(matches!(
                        &stmts[1],
                        HirStmt::VarDecl {
                            target: HirTarget::Ident(nm),
                            ty: Some(ty),
                            init: Some(HirExpr::Lit { value: HirLiteral::Int(10), .. }),
                            ..
                        } if nm == "j" && ty == "int"
                    ));
                }
                other => panic!("expected Block init for C multi-var for-loop: {other:?}"),
            }
            assert!(
                matches!(
                    upd.as_ref(),
                    HirStmt::Expr {
                        expr: HirExpr::Comma { exprs, .. },
                        ..
                    } if exprs.len() == 2
                        && matches!(
                            &exprs[0],
                            HirExpr::AssignExpr {
                                target: HirTarget::Ident(a),
                                op: AssignOp::AddAssign,
                                value,
                                ..
                            } if a == "i" && matches!(value.as_ref(), HirExpr::Lit { value: HirLiteral::Int(1), .. })
                        )
                        && matches!(
                            &exprs[1],
                            HirExpr::AssignExpr {
                                target: HirTarget::Ident(b),
                                op: AssignOp::SubAssign,
                                value,
                                ..
                            } if b == "j" && matches!(value.as_ref(), HirExpr::Lit { value: HirLiteral::Int(1), .. })
                        )
                ),
                "unexpected C multi-var update: {upd:?}"
            );
        }
        other => panic!("unexpected C multi-var loop: {other:?}"),
    }

    // 3. for (size_t i = 0; i < n; i++)
    match loops[2] {
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } => {
            assert!(
                matches!(
                    init.as_ref(),
                    HirStmt::VarDecl {
                        target: HirTarget::Ident(nm),
                        ty: Some(ty),
                        init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }),
                        ..
                    } if nm == "i" && ty == "size_t"
                ),
                "unexpected C size_t init: {init:?}"
            );
            assert!(matches!(
                upd.as_ref(),
                HirStmt::Assign {
                    target: HirTarget::Ident(nm),
                    op: AssignOp::AddAssign,
                    ..
                } if nm == "i"
            ));
        }
        other => panic!("unexpected C size_t loop: {other:?}"),
    }

    // 4. for (int *q = p, *r = p; q != r; q++)
    match loops[3] {
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Ne, .. }),
            ..
        } => match init.as_ref() {
            HirStmt::Block { stmts, .. } => {
                assert_eq!(stmts.len(), 2);
                assert!(matches!(
                    &stmts[0],
                    HirStmt::VarDecl {
                        target: HirTarget::Ident(nm),
                        ty: Some(ty),
                        init: Some(HirExpr::Ident { name, .. }),
                        ..
                    } if nm == "q" && ty == "int*" && name == "p"
                ));
                assert!(matches!(
                    &stmts[1],
                    HirStmt::VarDecl {
                        target: HirTarget::Ident(nm),
                        ty: Some(ty),
                        init: Some(HirExpr::Ident { name, .. }),
                        ..
                    } if nm == "r" && ty == "int*" && name == "p"
                ));
            }
            other => panic!("expected Block for pointer for-decl: {other:?}"),
        },
        other => panic!("unexpected C pointer loop: {other:?}"),
    }

    // 5. for (k = 0; k < 5; k++)
    match loops[4] {
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } => {
            assert!(matches!(
                init.as_ref(),
                HirStmt::Assign {
                    target: HirTarget::Ident(nm),
                    op: AssignOp::Assign,
                    value: HirExpr::Lit { value: HirLiteral::Int(0), .. },
                    ..
                } if nm == "k"
            ));
            assert!(matches!(
                upd.as_ref(),
                HirStmt::Assign {
                    target: HirTarget::Ident(nm),
                    op: AssignOp::AddAssign,
                    ..
                } if nm == "k"
            ));
        }
        other => panic!("unexpected C expr-init loop: {other:?}"),
    }

    // 6. for (; k < 5; k++)
    assert!(matches!(
        loops[5],
        HirStmt::Loop {
            init: None,
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(_),
            ..
        }
    ));

    // 7. for (;;) {}
    assert!(matches!(
        loops[6],
        HirStmt::Loop {
            init: None,
            cond: None,
            update: None,
            iter_var: None,
            iter_expr: None,
            ..
        }
    ));
}

#[test]
fn cpp_for_loops_and_range_for_lower_cleanly() {
    let src = r#"
void loops() {
    for (int i = 0; i < 5; ++i) { a(i); }
    for (int i = 0, j = 10; i < j; ++i, --j) { a(i); }
    int k;
    for (k = 0; k < 5; ++k) { a(k); }
    for (; k < 5; ++k) { a(k); }
    for (;;) {}
    for (auto &x : vec) { a(x); }
    for (auto &[key, val] : map) { a(key); }
}
"#;
    let hir = parse_and_lower("cpp", src);
    assert!(
        collect_raw_leaks_in_file(&hir).is_empty(),
        "C++ for-loop raw leaks: {:?}",
        collect_raw_leaks_in_file(&hir)
    );
    let f = hir.functions.iter().find(|f| f.name == "loops").unwrap();
    let loops: Vec<&HirStmt> = f
        .body
        .iter()
        .filter(|s| matches!(s, HirStmt::Loop { .. }))
        .collect();
    assert_eq!(loops.len(), 7, "expected 7 C++ loops, got {loops:?}");

    // 1. for (int i = 0; i < 5; ++i)
    match loops[0] {
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } => {
            assert!(matches!(
                init.as_ref(),
                HirStmt::VarDecl {
                    target: HirTarget::Ident(nm),
                    ty: Some(ty),
                    init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }),
                    ..
                } if nm == "i" && ty == "int"
            ));
            assert!(matches!(
                upd.as_ref(),
                HirStmt::Assign {
                    target: HirTarget::Ident(nm),
                    op: AssignOp::AddAssign,
                    value: HirExpr::Lit { value: HirLiteral::Int(1), .. },
                    ..
                } if nm == "i"
            ));
        }
        other => panic!("unexpected C++ basic loop: {other:?}"),
    }

    // 2. for (int i = 0, j = 10; i < j; ++i, --j)
    match loops[1] {
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } => {
            assert!(matches!(init.as_ref(), HirStmt::Block { stmts, .. } if stmts.len() == 2));
            assert!(matches!(
                upd.as_ref(),
                HirStmt::Expr {
                    expr: HirExpr::Comma { exprs, .. },
                    ..
                } if exprs.len() == 2
            ));
        }
        other => panic!("unexpected C++ multi-var loop: {other:?}"),
    }

    // 3. for (k = 0; k < 5; ++k)
    assert!(matches!(
        loops[2],
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(_),
            ..
        } if matches!(
            init.as_ref(),
            HirStmt::Assign {
                target: HirTarget::Ident(nm),
                op: AssignOp::Assign,
                ..
            } if nm == "k"
        )
    ));

    // 4. for (; k < 5; ++k)
    assert!(matches!(
        loops[3],
        HirStmt::Loop {
            init: None,
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(_),
            ..
        }
    ));

    // 5. for (;;) {}
    assert!(matches!(
        loops[4],
        HirStmt::Loop {
            init: None,
            cond: None,
            update: None,
            iter_var: None,
            iter_expr: None,
            ..
        }
    ));

    // 6. for (auto &x : vec)
    assert!(
        matches!(
            loops[5],
            HirStmt::Loop {
                init: None,
                cond: None,
                update: None,
                iter_var: Some(HirTarget::Ident(nm)),
                iter_expr: Some(HirExpr::Ident { name: ie, .. }),
                ..
            } if nm == "x" && ie == "vec"
        ),
        "unexpected C++ range-for: {:?}",
        loops[5]
    );

    // 7. for (auto &[key, val] : map)
    assert!(
        matches!(
            loops[6],
            HirStmt::Loop {
                iter_var: Some(HirTarget::Destructure(items)),
                iter_expr: Some(HirExpr::Ident { name: ie, .. }),
                ..
            } if ie == "map"
                && items.len() == 2
                && matches!(&items[0], HirTarget::Ident(k) if k == "key")
                && matches!(&items[1], HirTarget::Ident(v) if v == "val")
        ),
        "unexpected C++ structured-binding range-for: {:?}",
        loops[6]
    );
}

#[test]
fn c_and_cpp_fixed_size_array_initializers_preserve_type_and_elements() {
    let src = r#"
void arrs() {
    int array[5] = {1, 2, 3, 4, 5};
    int matrix[2][3] = {{1, 2, 3}, {4, 5, 6}};
}
"#;
    for lang in ["c", "cpp"] {
        let hir = parse_and_lower(lang, src);
        assert!(
            collect_raw_leaks_in_file(&hir).is_empty(),
            "{lang} array init raw leaks: {:?}",
            collect_raw_leaks_in_file(&hir)
        );
        let f = hir.functions.iter().find(|f| f.name == "arrs").unwrap();
        assert_eq!(f.body.len(), 2, "{lang}: expected 2 decls: {:?}", f.body);
        match &f.body[0] {
            HirStmt::VarDecl {
                target: HirTarget::Ident(nm),
                ty: Some(ty),
                init: Some(HirExpr::List { elements, .. }),
                ..
            } => {
                assert_eq!(nm, "array");
                assert_eq!(ty, "int[5]", "{lang} array ty");
                let parsed = parse_type(lang, ty);
                assert_eq!(parsed.array_dims, vec![Some(5)]);
                assert_eq!(elements.len(), 5);
                for (idx, el) in elements.iter().enumerate() {
                    assert!(matches!(
                        el,
                        HirExpr::Lit { value: HirLiteral::Int(v), .. } if *v == (idx as i64 + 1)
                    ));
                }
            }
            other => panic!("{lang}: unexpected array decl: {other:?}"),
        }
        match &f.body[1] {
            HirStmt::VarDecl {
                target: HirTarget::Ident(nm),
                ty: Some(ty),
                init: Some(HirExpr::List { elements, .. }),
                ..
            } => {
                assert_eq!(nm, "matrix");
                assert_eq!(ty, "int[2][3]", "{lang} matrix ty");
                let parsed = parse_type(lang, ty);
                assert_eq!(parsed.array_dims, vec![Some(2), Some(3)]);
                assert_eq!(elements.len(), 2);
                assert!(matches!(
                    &elements[0],
                    HirExpr::List { elements: row, .. } if row.len() == 3
                ));
                assert!(matches!(
                    &elements[1],
                    HirExpr::List { elements: row, .. } if row.len() == 3
                ));
            }
            other => panic!("{lang}: unexpected matrix decl: {other:?}"),
        }
    }
}

#[test]
fn polyglot_for_loops_init_cond_update_non_regression() {
    // Java
    let java_hir = parse_and_lower(
        "java",
        r#"
class A {
    void f() {
        for (int i = 0; i < 5; i++) { a(); }
        for (int i = 0, j = 10; i < j; i++, j--) { a(); }
        int k;
        for (k = 0; k < 5; k++) { a(); }
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&java_hir).is_empty());
    let jf = &java_hir.classes[0].methods[0];
    let jloops: Vec<&HirStmt> = jf
        .body
        .iter()
        .filter(|s| matches!(s, HirStmt::Loop { .. }))
        .collect();
    assert_eq!(jloops.len(), 3);
    assert!(matches!(
        jloops[0],
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } if matches!(
            init.as_ref(),
            HirStmt::VarDecl { target: HirTarget::Ident(n), ty: Some(t), init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }), .. }
                if n == "i" && t == "int"
        ) && matches!(
            upd.as_ref(),
            HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::AddAssign, .. } if n == "i"
        )
    ));
    assert!(matches!(
        jloops[1],
        HirStmt::Loop {
            init: Some(init),
            update: Some(upd),
            ..
        } if matches!(init.as_ref(), HirStmt::Block { stmts, .. } if stmts.len() == 2)
            && matches!(upd.as_ref(), HirStmt::Expr { expr: HirExpr::Comma { exprs, .. }, .. } if exprs.len() == 2)
    ));
    assert!(matches!(
        jloops[2],
        HirStmt::Loop {
            init: Some(init),
            ..
        } if matches!(init.as_ref(), HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::Assign, .. } if n == "k")
    ));

    // C#
    let cs_hir = parse_and_lower(
        "csharp",
        r#"
class A {
    void f() {
        for (int i = 0; i < 5; i++) { a(); }
        for (int i = 0, j = 10; i < j; i++, j--) { a(); }
        int k;
        for (k = 0; k < 5; k++) { a(); }
    }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&cs_hir).is_empty());
    let csf = &cs_hir.classes[0].methods[0];
    let csloops: Vec<&HirStmt> = csf
        .body
        .iter()
        .filter(|s| matches!(s, HirStmt::Loop { .. }))
        .collect();
    assert_eq!(csloops.len(), 3);
    assert!(matches!(
        csloops[0],
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } if matches!(
            init.as_ref(),
            HirStmt::VarDecl { target: HirTarget::Ident(n), ty: Some(t), init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }), .. }
                if n == "i" && t == "int"
        ) && matches!(
            upd.as_ref(),
            HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::AddAssign, .. } if n == "i"
        )
    ));
    assert!(matches!(
        csloops[1],
        HirStmt::Loop {
            init: Some(init),
            update: Some(upd),
            ..
        } if matches!(init.as_ref(), HirStmt::Block { stmts, .. } if stmts.len() == 2)
            && matches!(upd.as_ref(), HirStmt::Expr { expr: HirExpr::Comma { exprs, .. }, .. } if exprs.len() == 2)
    ));
    assert!(matches!(
        csloops[2],
        HirStmt::Loop {
            init: Some(init),
            ..
        } if matches!(init.as_ref(), HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::Assign, .. } if n == "k")
    ));

    // JavaScript
    let js_hir = parse_and_lower(
        "javascript",
        r#"
function f() {
    for (let i = 0; i < 5; i++) { a(); }
    for (let i = 0, j = 10; i < j; i++, j--) { a(); }
    let k;
    for (k = 0; k < 5; k++) { a(); }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&js_hir).is_empty());
    let jsloops: Vec<&HirStmt> = js_hir.functions[0]
        .body
        .iter()
        .filter(|s| matches!(s, HirStmt::Loop { .. }))
        .collect();
    assert_eq!(jsloops.len(), 3);
    assert!(matches!(
        jsloops[0],
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } if matches!(
            init.as_ref(),
            HirStmt::VarDecl { target: HirTarget::Ident(n), init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }), .. }
                if n == "i"
        ) && matches!(
            upd.as_ref(),
            HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::AddAssign, .. } if n == "i"
        )
    ));
    assert!(matches!(
        jsloops[1],
        HirStmt::Loop {
            init: Some(init),
            update: Some(upd),
            ..
        } if matches!(init.as_ref(), HirStmt::Block { stmts, .. } if stmts.len() == 2)
            && matches!(upd.as_ref(), HirStmt::Expr { expr: HirExpr::Comma { exprs, .. }, .. } if exprs.len() == 2)
    ));
    assert!(matches!(
        jsloops[2],
        HirStmt::Loop {
            init: Some(init),
            ..
        } if matches!(init.as_ref(), HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::Assign, .. } if n == "k")
    ));

    // TypeScript
    let ts_hir = parse_and_lower(
        "typescript",
        r#"
function f() {
    for (let i: number = 0; i < 5; i++) { a(); }
    let k = 0;
    for (k = 0; k < 5; k++) { a(); }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&ts_hir).is_empty());
    let tsloops: Vec<&HirStmt> = ts_hir.functions[0]
        .body
        .iter()
        .filter(|s| matches!(s, HirStmt::Loop { .. }))
        .collect();
    assert_eq!(tsloops.len(), 2);
    assert!(matches!(
        tsloops[0],
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } if matches!(
            init.as_ref(),
            HirStmt::VarDecl { target: HirTarget::Ident(n), ty: Some(t), init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }), .. }
                if n == "i" && t == "number"
        ) && matches!(
            upd.as_ref(),
            HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::AddAssign, .. } if n == "i"
        )
    ));
    assert!(matches!(
        tsloops[1],
        HirStmt::Loop {
            init: Some(init),
            ..
        } if matches!(init.as_ref(), HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::Assign, .. } if n == "k")
    ));

    // Go
    let go_hir = parse_and_lower(
        "go",
        r#"
package p
func f() {
    for i := 0; i < 5; i++ { a() }
    var k int
    for k = 0; k < 5; k++ { a() }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&go_hir).is_empty());
    let goloops: Vec<&HirStmt> = go_hir.functions[0]
        .body
        .iter()
        .filter(|s| matches!(s, HirStmt::Loop { .. }))
        .collect();
    assert_eq!(goloops.len(), 2);
    assert!(matches!(
        goloops[0],
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } if matches!(
            init.as_ref(),
            HirStmt::VarDecl { target: HirTarget::Ident(n), init: Some(HirExpr::Lit { value: HirLiteral::Int(0), .. }), .. }
                if n == "i"
        ) && matches!(
            upd.as_ref(),
            HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::AddAssign, .. } if n == "i"
        )
    ));
    assert!(matches!(
        goloops[1],
        HirStmt::Loop {
            init: Some(init),
            ..
        } if matches!(init.as_ref(), HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::Assign, .. } if n == "k")
    ));

    // PHP
    let php_hir = parse_and_lower(
        "php",
        r#"<?php
function f() {
    for ($i = 0; $i < 5; $i++) { a(); }
    for ($i = 0, $j = 10; $i < $j; $i++, $j--) { a(); }
}
"#,
    );
    assert!(collect_raw_leaks_in_file(&php_hir).is_empty());
    let phploops: Vec<&HirStmt> = php_hir.functions[0]
        .body
        .iter()
        .filter(|s| matches!(s, HirStmt::Loop { .. }))
        .collect();
    assert_eq!(phploops.len(), 2);
    assert!(matches!(
        phploops[0],
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } if matches!(
            init.as_ref(),
            HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::Assign, value: HirExpr::Lit { value: HirLiteral::Int(0), .. }, .. }
                if n == "i"
        ) && matches!(
            upd.as_ref(),
            HirStmt::Assign { target: HirTarget::Ident(n), op: AssignOp::AddAssign, .. } if n == "i"
        )
    ));
    assert!(matches!(
        phploops[1],
        HirStmt::Loop {
            init: Some(init),
            cond: Some(HirExpr::Binary { op: BinOp::Lt, .. }),
            update: Some(upd),
            ..
        } if matches!(init.as_ref(), HirStmt::Block { stmts, .. } if stmts.len() == 2)
            && matches!(upd.as_ref(), HirStmt::Expr { expr: HirExpr::Comma { exprs, .. }, .. } if exprs.len() == 2)
    ));
}

#[test]
fn functions_and_methods_named_get_or_set_preserve_names_and_js_accessors_keep_property_name() {
    let py = parse_and_lower(
        "python",
        "def get(url):\n    return url\ndef set(k, v):\n    return v\nclass Client:\n    def get(self, url):\n        return url\n    def set(self, k, v):\n        return v\n",
    );
    let py_fns: Vec<&str> = py.functions.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(py_fns, vec!["get", "set"]);
    let py_cls_m: Vec<&str> = py.classes[0]
        .methods
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(py_cls_m, vec!["get", "set"]);

    let java = parse_and_lower(
        "java",
        "class Box { public String get() { return \"a\"; } public void set(String v) {} }",
    );
    let j_m: Vec<&str> = java.classes[0]
        .methods
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(j_m, vec!["get", "set"]);

    let js = parse_and_lower(
        "javascript",
        "class Holder { get value() { return this._v; } set value(v) { this._v = v; } get(k) { return k; } }",
    );
    let js_m: Vec<&str> = js.classes[0]
        .methods
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    assert_eq!(js_m, vec!["value", "value", "get"]);
}
