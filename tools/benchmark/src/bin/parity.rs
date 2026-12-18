use ironoak::{Language, Parser};
use std::{
    collections::HashSet,
    env, fs,
    path::{Component, Path, PathBuf},
    process::ExitCode,
};
use tree_sitter::{Language as TsLanguage, Node as TsNode, Parser as TsParser};

struct Reference {
    grammar: TsLanguage,
    name: &'static str,
    version: &'static str,
}

fn variant(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?;
    ["php_only", "typescript", "tsx"]
        .into_iter()
        .find(|suffix| name.ends_with(&format!(".{suffix}")))
}

fn reference(language: &str, path: &Path) -> Option<Reference> {
    let variant = variant(path);
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    Some(match language {
        "python" => Reference {
            grammar: tree_sitter_python::LANGUAGE.into(),
            name: "python",
            version: "0.25.0",
        },
        "go" => Reference {
            grammar: tree_sitter_go::LANGUAGE.into(),
            name: "go",
            version: "0.25.0",
        },
        "c" => Reference {
            grammar: tree_sitter_c::LANGUAGE.into(),
            name: "c",
            version: "0.24.2",
        },
        "html" => Reference {
            grammar: tree_sitter_html::LANGUAGE.into(),
            name: "html",
            version: "0.23.2",
        },
        "bash" => Reference {
            grammar: tree_sitter_bash::LANGUAGE.into(),
            name: "bash",
            version: "0.25.1",
        },
        "rust" => Reference {
            grammar: tree_sitter_rust::LANGUAGE.into(),
            name: "rust",
            version: "0.24.2",
        },
        "php" if variant == Some("php_only") => Reference {
            grammar: tree_sitter_php::LANGUAGE_PHP_ONLY.into(),
            name: "php_only",
            version: "0.25.1",
        },
        "php" if variant.is_none() => Reference {
            grammar: tree_sitter_php::LANGUAGE_PHP.into(),
            name: "php",
            version: "0.25.1",
        },
        "typescript" if variant == Some("tsx") || (variant.is_none() && ext == "tsx") => {
            Reference {
                grammar: tree_sitter_typescript::LANGUAGE_TSX.into(),
                name: "tsx",
                version: "0.23.2",
            }
        }
        "typescript" if variant == Some("typescript") || (variant.is_none() && ext != "tsx") => {
            Reference {
                grammar: tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
                name: "typescript",
                version: "0.23.2",
            }
        }
        "javascript" | "js" => Reference {
            grammar: tree_sitter_javascript::LANGUAGE.into(),
            name: "javascript",
            version: "0.25.0",
        },
        "java" => Reference {
            grammar: tree_sitter_java::LANGUAGE.into(),
            name: "java",
            version: "0.23.5",
        },
        "cpp" | "c++" => Reference {
            grammar: tree_sitter_cpp::LANGUAGE.into(),
            name: "cpp",
            version: "0.23.4",
        },
        "csharp" | "c#" => Reference {
            grammar: tree_sitter_c_sharp::LANGUAGE.into(),
            name: "c_sharp",
            version: "0.23.5",
        },
        _ => return None,
    })
}

fn safe_inputs(root: &Path, manifest: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let root = fs::canonicalize(root).map_err(|e| format!("root: {e}"))?;
    let rows = fs::read_to_string(manifest).map_err(|e| format!("manifest: {e}"))?;
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    for (line, raw) in rows.lines().enumerate() {
        if raw.is_empty() {
            continue;
        }
        let rel = Path::new(raw);
        if raw.contains('\\') || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(format!("manifest line {} has unsafe path: {raw}", line + 1));
        }
        if !seen.insert(raw.to_owned()) {
            return Err(format!("manifest line {} duplicates path: {raw}", line + 1));
        }
        let mut current = root.clone();
        for component in rel.components() {
            current.push(component.as_os_str());
            let meta = fs::symlink_metadata(&current)
                .map_err(|e| format!("manifest line {} path {raw}: {e}", line + 1))?;
            if meta.file_type().is_symlink() {
                return Err(format!("manifest line {} uses symlink: {raw}", line + 1));
            }
        }
        if !current.is_file() {
            return Err(format!("manifest line {} is not a file: {raw}", line + 1));
        }
        files.push((raw.to_owned(), current));
    }
    if files.is_empty() {
        return Err("manifest has no inputs".into());
    }
    Ok(files)
}

fn ts_counts(root: TsNode<'_>) -> (u32, u32, usize, Option<usize>) {
    let mut stack = vec![root];
    let (mut errors, mut missing, mut nodes, mut first) = (0, 0, 0, None);
    while let Some(node) = stack.pop() {
        nodes += 1;
        if node.is_error() {
            errors += 1;
            first.get_or_insert(node.start_byte());
        }
        if node.is_missing() {
            missing += 1;
            first.get_or_insert(node.start_byte());
        }
        for i in (0..node.child_count()).rev() {
            stack.push(node.child(i).unwrap());
        }
    }
    (errors, missing, nodes, first)
}

fn check_asast_tree(tree: &ironoak::Tree<'_>) -> Result<(), String> {
    let root = tree.root();
    if root.byte_range() != (0..tree.source().len()) || root.parent().is_some() {
        return Err("invalid root span or parent".into());
    }
    let mut seen = vec![false; tree.nodes().len()];
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let id = node.id() as usize;
        if id >= seen.len() || seen[id] {
            return Err("invalid node graph".into());
        }
        seen[id] = true;
        let mut previous = node.byte_range().start;
        for child in node.children() {
            let range = child.byte_range();
            if child.parent().map(|n| n.id()) != Some(node.id())
                || range.start < previous
                || range.end > node.byte_range().end
            {
                return Err("invalid child span or parent".into());
            }
            previous = range.end;
            pending.push(child);
        }
    }
    if seen.iter().any(|v| !v) {
        return Err("unreachable node".into());
    }
    Ok(())
}

fn check_ts_tree(root: TsNode<'_>, bytes: usize) -> Result<(), String> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.start_byte() > node.end_byte() || node.end_byte() > bytes {
            return Err("invalid node span".into());
        }
        for index in 0..node.child_count() {
            let child = node.child(index).ok_or("child lookup failed")?;
            if child.parent() != Some(node) {
                return Err("invalid parent link".into());
            }
            pending.push(child);
        }
    }
    Ok(())
}

fn quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('"', "\"\"").replace(['\n', '\r', '\t'], " ")
    )
}

fn parity_mismatch(asast_clean: bool, ts_clean: bool) -> bool {
    !asast_clean && ts_clean
}

struct FileResult {
    as_status: &'static str,
    as_errors: usize,
    as_first: Option<usize>,
    as_nodes: usize,
    ts_status: &'static str,
    ts_first: Option<usize>,
    ts_errors: u32,
    ts_missing: u32,
    ts_nodes: usize,
    failed: bool,
    error: Option<String>,
}

fn process_source(lang: &str, path: &Path, bytes: &[u8]) -> FileResult {
    if std::str::from_utf8(bytes).is_err() {
        return FileResult {
            as_status: "invalid_utf8",
            as_errors: 0,
            as_first: None,
            as_nodes: 0,
            ts_status: "invalid_utf8",
            ts_first: None,
            ts_errors: 0,
            ts_missing: 0,
            ts_nodes: 0,
            failed: false,
            error: None,
        };
    }
    let source = std::str::from_utf8(bytes).expect("UTF-8 checked");
    let mut result = FileResult {
        as_status: "unsupported",
        as_errors: 0,
        as_first: None,
        as_nodes: 0,
        ts_status: "unsupported",
        ts_first: None,
        ts_errors: 0,
        ts_missing: 0,
        ts_nodes: 0,
        failed: false,
        error: None,
    };
    let parsed = std::panic::catch_unwind(|| {
        let Some(reference) = reference(lang, path) else {
            return Ok(None);
        };
        let mut parser = TsParser::new();
        parser
            .set_language(&reference.grammar)
            .map_err(|error| error.to_string())?;
        let tree = parser.parse(source, None).ok_or("parse cancelled")?;
        let root = tree.root_node();
        check_ts_tree(root, bytes.len()).map_err(|error| error.to_owned())?;
        let (errors, missing, nodes, first) = ts_counts(root);
        Ok::<_, String>(Some((root.has_error(), errors, missing, nodes, first)))
    });
    match parsed {
        Ok(Ok(Some((rejected, errors, missing, nodes, first)))) => {
            result.ts_status = if rejected { "rejected" } else { "clean" };
            result.ts_first = first;
            result.ts_errors = errors;
            result.ts_missing = missing;
            result.ts_nodes = nodes;
        }
        Ok(Ok(None)) => {}
        Ok(Err(error)) => {
            result.ts_status = "runtime_error";
            result.failed = true;
            result.error = Some(format!("Tree-sitter: {error}"));
        }
        Err(_) => {
            result.ts_status = "runtime_error";
            result.failed = true;
            result.error = Some("Tree-sitter: parser panic".into());
        }
    }
    let asast_lang = if variant(path) == Some("php_only") {
        "php_only"
    } else {
        lang
    };
    let parsed = std::panic::catch_unwind(|| {
        let Some(language) = Language::by_name(asast_lang) else {
            return Ok(None);
        };
        let mut parser = Parser::new(language);
        let tree = parser.parse(source).map_err(|error| error.to_string())?;
        check_asast_tree(&tree)?;
        Ok::<_, String>(Some(tree))
    });
    match parsed {
        Ok(Ok(Some(tree))) => {
            let errors: Vec<_> = tree.errors().collect();
            result.as_first = errors.first().map(|node| node.byte_range().start);
            result.as_status = if tree.root().has_error() {
                "rejected"
            } else {
                "clean"
            };
            result.as_errors = errors.len();
            result.as_nodes = tree.nodes().len();
        }
        Ok(Ok(None)) => {}
        Ok(Err(error)) => {
            result.as_status = "runtime_error";
            result.failed = true;
            result.error = Some(format!("Asast: {error}"));
        }
        Err(_) => {
            result.as_status = "runtime_error";
            result.failed = true;
            result.error = Some("Asast: parser panic".into());
        }
    }
    result
}

fn run() -> Result<ExitCode, String> {
    let mut args = env::args().skip(1);
    let strict = args.next().as_deref() == Some("--require-parity");
    let lang = if strict {
        args.next()
    } else {
        env::args().nth(1)
    };
    let (Some(lang), Some(root), Some(manifest)) = (lang, args.next(), args.next()) else {
        return Err("usage: parity [--require-parity] LANGUAGE ROOT MANIFEST".into());
    };
    if args.next().is_some() {
        return Err("too many arguments".into());
    }
    let files = safe_inputs(Path::new(&root), Path::new(&manifest))?;
    if reference(&lang, Path::new(&files[0].0)).is_none() {
        return Err(format!("unsupported Tree-sitter language: {lang}"));
    }
    let mut summary = (0usize, 0usize, 0usize, 0usize);
    let mut parity_failed = false;
    let mut operational_failed = false;
    let first_reference = reference(&lang, Path::new(&files[0].0));
    println!(
        "# language={lang}\tasast_grammar=Language::by_name\ttree_sitter_grammar={}\ttree_sitter_version={}",
        first_reference.as_ref().map_or("unsupported", |r| r.name),
        first_reference
            .as_ref()
            .map_or("unsupported", |r| r.version)
    );
    println!(
        "path\tbytes\tasast_status\tasast_errors\tasast_first_error\tasast_nodes\ttree_sitter_status\ttree_sitter_first_error\ttree_sitter_errors\ttree_sitter_missing\ttree_sitter_nodes\ttree_sitter_grammar\ttree_sitter_version"
    );
    for (relative, path) in files {
        summary.0 += 1;
        let (grammar_name, grammar_version) = reference(&lang, &path)
            .map(|r| (r.name, r.version))
            .unwrap_or(("unsupported", "unsupported"));
        let (byte_count, result) = match fs::read(&path) {
            Ok(bytes) => {
                summary.1 += bytes.len();
                let byte_count = bytes.len();
                (byte_count, process_source(&lang, &path, &bytes))
            }
            Err(error) => {
                operational_failed = true;
                let size = fs::metadata(&path).map_or(0, |metadata| metadata.len() as usize);
                summary.1 += size;
                println!(
                    "{}\t{}\tread_error\t0\t\t0\tread_error\t\t0\t0\t0\t{}\t{}",
                    quote(&relative),
                    size,
                    grammar_name,
                    grammar_version
                );
                eprintln!(
                    "read_error\t{}\t{}",
                    quote(&relative),
                    quote(&error.to_string())
                );
                continue;
            }
        };
        summary.2 += usize::from(result.as_status == "clean");
        summary.3 += usize::from(result.ts_status == "clean");
        operational_failed |= result.failed;
        if let Some(error) = &result.error {
            eprintln!("runtime_error\t{}\t{}", quote(&relative), quote(error));
        }
        parity_failed |=
            strict && parity_mismatch(result.as_status == "clean", result.ts_status == "clean");
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            quote(&relative),
            byte_count,
            result.as_status,
            result.as_errors,
            result.as_first.map_or_else(|| "".into(), |n| n.to_string()),
            result.as_nodes,
            result.ts_status,
            result.ts_first.map_or_else(|| "".into(), |n| n.to_string()),
            result.ts_errors,
            result.ts_missing,
            result.ts_nodes,
            grammar_name,
            grammar_version
        );
    }
    eprintln!(
        "summary\tfiles={}\tbytes={}\tasast_clean={}\tts_clean={}\tmode={}\toperational_errors={}",
        summary.0,
        summary.1,
        summary.2,
        summary.3,
        if strict { "require-parity" } else { "coverage" },
        operational_failed
    );
    Ok(if operational_failed {
        ExitCode::from(2)
    } else if parity_failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn main() -> ExitCode {
    match std::panic::catch_unwind(run) {
        Ok(Ok(code)) => code,
        Ok(Err(error)) => {
            eprintln!("parity: {error}");
            ExitCode::from(2)
        }
        Err(_) => {
            eprintln!("parity: parser capacity or internal failure");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_rejects_unsafe_duplicate_and_symlink_paths() {
        let base = env::temp_dir().join(format!("asast-parity-{}", std::process::id()));
        let root = base.join("root");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("ok.py"), "pass\n").unwrap();
        let manifest = base.join("inputs.txt");
        fs::write(&manifest, "ok.py\n\n").unwrap();
        assert_eq!(safe_inputs(&root, &manifest).unwrap().len(), 1);
        fs::write(&manifest, "../escape.py\n").unwrap();
        assert!(safe_inputs(&root, &manifest).is_err());
        fs::write(&manifest, "ok.py\nok.py\n").unwrap();
        assert!(safe_inputs(&root, &manifest).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("ok.py"), root.join("link.py")).unwrap();
            fs::write(&manifest, "link.py\n").unwrap();
            assert!(safe_inputs(&root, &manifest).is_err());
        }
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn parity_is_a_cleanliness_comparison_not_tree_identity() {
        assert!(parity_mismatch(false, true));
        assert!(!parity_mismatch(true, true));
        assert!(!parity_mismatch(false, false));
    }

    #[test]
    fn explicit_variant_suffixes_select_reference_grammars() {
        assert_eq!(reference("php", Path::new("x.php")).unwrap().name, "php");
        assert_eq!(
            reference("php", Path::new("x.php.php_only")).unwrap().name,
            "php_only"
        );
        assert_eq!(
            reference("typescript", Path::new("x.tsx")).unwrap().name,
            "tsx"
        );
        assert_eq!(
            reference("typescript", Path::new("x.ts.typescript"))
                .unwrap()
                .name,
            "typescript"
        );
        assert_eq!(
            reference("typescript", Path::new("x.ts.tsx")).unwrap().name,
            "tsx"
        );

        let tsx = reference("typescript", Path::new("x.tsx")).unwrap();
        let mut parser = TsParser::new();
        parser.set_language(&tsx.grammar).unwrap();
        assert!(
            !parser
                .parse("const el = <Component />;", None)
                .unwrap()
                .root_node()
                .has_error()
        );

        let typescript = reference("typescript", Path::new("x.ts")).unwrap();
        parser.set_language(&typescript.grammar).unwrap();
        assert!(
            parser
                .parse("const el = <Component />;", None)
                .unwrap()
                .root_node()
                .has_error()
        );
    }

    #[test]
    fn php_only_uses_body_descriptor_and_rejects_html() {
        let php_only = process_source("php", Path::new("x.php.php_only"), b"echo 1;");
        assert_eq!(php_only.as_status, "clean");
        assert_eq!(php_only.ts_status, "clean");
        assert!(!php_only.failed);

        let html = process_source("php", Path::new("x.php.php_only"), b"<p>HTML</p>");
        assert_eq!(html.as_status, "rejected");
        assert_eq!(html.ts_status, "rejected");
        assert!(!html.failed);

        let mixed = process_source("php", Path::new("x.php"), b"<?php echo 1; ?>tail");
        assert_eq!(mixed.as_status, "clean");
        assert_eq!(mixed.ts_status, "clean");
        assert!(!mixed.failed);
    }

    #[test]
    fn invalid_utf8_row_does_not_stop_following_valid_input() {
        let invalid = b"x=\xff\n";
        let valid = b"x = 1\n";
        let rows = [
            process_source("python", Path::new("bad.py"), invalid),
            process_source("python", Path::new("good.py"), valid),
        ];
        assert_eq!(rows[0].as_status, "invalid_utf8");
        assert_eq!(rows[0].ts_status, "invalid_utf8");
        assert!(!rows[0].failed);
        assert_eq!(rows[1].as_status, "clean");
        assert_eq!(rows[1].ts_status, "clean");
        assert!(!rows[1].failed);
        assert_eq!(invalid.len() + valid.len(), 10);
    }

    #[test]
    fn ambiguous_syntax_error_falls_back_to_rejected_not_runtime_error() {
        let mut src = String::from("void f(int a, int b) {\n");
        for i in 0..36 {
            src.push_str(&format!("  int v{i} = (a) + b;\n"));
        }
        src.push_str("  int broken = ;\n}\n");
        let row = process_source("cpp", Path::new("broken.cpp"), src.as_bytes());
        assert_eq!(row.as_status, "rejected");
        assert!(!row.failed);
        assert!(row.as_errors > 0);
    }
}
