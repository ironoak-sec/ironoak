//! Scan complete source files without executing them. Report syntax and input failures separately.

use ironoak::{Language, Limits, Parser};
use std::{
    collections::hash_map::DefaultHasher,
    env,
    error::Error,
    fs,
    hash::{Hash, Hasher},
    path::{Component, Path, PathBuf},
    process::ExitCode,
};

#[path = "../tests/common/mod.rs"]
mod common;

#[derive(Default)]
struct Counts {
    files: usize,
    bytes: usize,
    clean_files: usize,
    clean_bytes: usize,
    syntax_errors: usize,
    invalid_utf8: usize,
    runtime_errors: usize,
}

fn collect(path: &Path, extensions: &[String], files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || path.file_name().is_some_and(|name| name == ".git") {
        return Ok(());
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(path)? {
            collect(&entry?.path(), extensions, files)?;
        }
    } else if metadata.is_file()
        && path
            .extension()
            .is_some_and(|ext| extensions.iter().any(|candidate| ext == candidate.as_str()))
    {
        files.push(path.to_owned());
    }
    Ok(())
}

fn expectation(path: &Path) -> usize {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if name.starts_with("y_") || path.components().any(|part| part.as_os_str() == "valid") {
        0
    } else if name.starts_with("n_") || path.components().any(|part| part.as_os_str() == "invalid")
    {
        1
    } else {
        2
    }
}

fn run() -> Result<bool, Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let name = args
        .next()
        .ok_or("usage: grammar_coverage LANGUAGE ROOT [MANIFEST] [--extensions=EXT,...]")?;
    let language = Language::by_name(&name).ok_or("unknown language")?;
    let root = PathBuf::from(args.next().ok_or("missing corpus root")?);
    let defaults: &[&str] = match name.as_str() {
        "python" => &["py"],
        "javascript" => &["js", "jsx", "mjs", "cjs"],
        "java" => &["java"],
        "cpp" => &["cpp", "cc", "cxx", "hpp", "hh", "hxx", "h"],
        "csharp" => &["cs"],
        "go" => &["go"],
        "c" => &["c"],
        "html" => &["html"],
        "toml" => &["toml"],
        "sql" => &["sql"],
        "json" => &["json"],
        "rust" => &["rs"],
        "typescript" => &["ts"],
        "php" | "php_only" => &["php"],
        "bash" => &["sh", "bash"],
        "yaml" => &["yml", "yaml"],
        "dockerfile" => &["dockerfile"],
        "ruby" => &["rb"],
        "kotlin" => &["kt", "kts"],
        "swift" => &["swift"],
        "asm" => &["s", "S", "asm"],
        "hcl" => &["tf", "tfvars", "hcl"],
        _ => return Err("unsupported corpus extension".into()),
    };
    let mut extensions: Vec<String> = defaults
        .iter()
        .map(|extension| (*extension).into())
        .collect();
    let mut manifest = None;
    for arg in args {
        if let Some(list) = arg.strip_prefix("--extensions=") {
            extensions = list.split(',').map(String::from).collect();
            if extensions.iter().any(|extension| {
                extension.is_empty() || !extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
            }) {
                return Err("extensions must be comma-separated letters or digits".into());
            }
        } else if manifest.replace(arg).is_some() {
            return Err("too many arguments".into());
        }
    }
    let mut files = Vec::new();
    if let Some(manifest) = manifest {
        for line in fs::read_to_string(manifest)?.lines() {
            let path = Path::new(line);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if path
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
            {
                return Err(format!("invalid manifest path: {line}").into());
            }
            if path
                .extension()
                .is_some_and(|ext| extensions.iter().any(|candidate| ext == candidate.as_str()))
            {
                files.push(root.join(path));
            }
        }
    } else {
        collect(&root, &extensions, &mut files)?;
    }
    files.sort();
    if files.is_empty() {
        return Err("no source files found".into());
    }
    if files.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("duplicate manifest path".into());
    }
    let base = if root.is_file() {
        root.parent().unwrap_or(Path::new("."))
    } else {
        &root
    };
    let labels = ["valid", "invalid", "unspecified"];
    let mut counts: [Counts; 3] = std::array::from_fn(|_| Counts::default());
    let mut parser = Parser::with_limits(
        language,
        Limits {
            nodes: 1_048_576,
            stack: 262_144,
            tokens: 524_288,
        },
    );
    let mut failed = false;
    let mut fingerprint = DefaultHasher::new();
    language.to_bytes().hash(&mut fingerprint);
    println!("# grammar_image\t{name}\t{:016x}", fingerprint.finish());
    println!("# file\tpath\tbytes\texpected\tresult\tfirst_error_byte");
    for path in files {
        let bytes = fs::read(&path)?;
        let expected = expectation(path.strip_prefix(base)?);
        let count = &mut counts[expected];
        count.files += 1;
        count.bytes += bytes.len();
        let (result, first_error) = match std::str::from_utf8(&bytes) {
            Err(_) => {
                count.invalid_utf8 += 1;
                failed |= expected == 0;
                ("invalid_utf8", None)
            }
            Ok(source) => match parser.parse(source) {
                Err(error) => {
                    count.runtime_errors += 1;
                    eprintln!("{}: {error}", path.display());
                    failed = true;
                    ("runtime_error", None)
                }
                Ok(tree) => {
                    common::assert_tree(&tree);
                    let clean = tree.statistics().errors == 0 && !tree.root().has_error();
                    if clean {
                        count.clean_files += 1;
                        count.clean_bytes += bytes.len();
                        failed |= expected == 1;
                        ("clean", None)
                    } else {
                        count.syntax_errors += 1;
                        failed |= expected == 0;
                        (
                            "syntax_error",
                            tree.errors().next().map(|node| node.byte_range().start),
                        )
                    }
                }
            },
        };
        let path = path
            .strip_prefix(base)?
            .display()
            .to_string()
            .replace(['\t', '\n', '\r'], " ");
        println!(
            "file\t{path}\t{}\t{}\t{result}\t{}",
            bytes.len(),
            labels[expected],
            first_error.map_or_else(String::new, |offset| offset.to_string())
        );
    }
    println!(
        "# summary\texpected\tfiles\tbytes\tclean_files\tclean_bytes\tsyntax_errors\tinvalid_utf8\truntime_errors"
    );
    for (label, count) in labels.into_iter().zip(counts) {
        println!(
            "summary\t{label}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            count.files,
            count.bytes,
            count.clean_files,
            count.clean_bytes,
            count.syntax_errors,
            count.invalid_utf8,
            count.runtime_errors
        );
    }
    Ok(failed)
}

fn main() -> ExitCode {
    match run() {
        Ok(failed) => ExitCode::from(u8::from(failed)),
        Err(error) => {
            eprintln!("grammar_coverage: {error}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_expectations_keep_optional_cases_separate() {
        for (path, expected) in [
            ("y_array.json", 0),
            ("n_array.json", 1),
            ("i_array.json", 2),
            ("valid/array.toml", 0),
            ("invalid/array.toml", 1),
            ("example.sql", 2),
            ("", 2),
        ] {
            assert_eq!(expectation(Path::new(path)), expected, "{path}");
        }
    }
}
