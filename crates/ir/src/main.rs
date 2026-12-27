use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use ironoak_ir::{CallTarget, WalkOptions, eval_dsl, lower_directory};

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(CliError::BrokenPipe) => ExitCode::from(0),
        Err(CliError::Msg(err)) => {
            let _ = writeln!(io::stderr(), "ironoak-ir: {err}");
            ExitCode::from(2)
        }
    }
}

enum CliError {
    BrokenPipe,
    Msg(String),
}

impl From<String> for CliError {
    fn from(s: String) -> Self {
        Self::Msg(s)
    }
}

impl From<io::Error> for CliError {
    fn from(err: io::Error) -> Self {
        if err.kind() == io::ErrorKind::BrokenPipe {
            Self::BrokenPipe
        } else {
            Self::Msg(err.to_string())
        }
    }
}

fn usage() {
    let _ = writeln!(
        io::stderr(),
        "Usage:\n  \
         ironoak-ir stats [DIR] [--lang LANG,...]\n  \
         ironoak-ir query <DSL_OR_FILE> [DIR] [--json] [--lang LANG,...]\n  \
         ironoak-ir defs <SYMBOL_NAME> [DIR]\n  \
         ironoak-ir callers <CALLEE_NAME> [DIR]\n  \
         ironoak-ir outline <FILE>"
    );
}

fn run() -> Result<u8, CliError> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help") {
        usage();
        return Ok(0);
    }

    let mut json_output = false;
    let mut langs: Option<Vec<String>> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--json" {
            json_output = true;
            args.remove(i);
        } else if args[i] == "--lang" {
            args.remove(i);
            if i >= args.len() {
                return Err("--lang requires a comma-separated language list"
                    .to_string()
                    .into());
            }
            let list: Vec<String> = args
                .remove(i)
                .split(',')
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
            langs = Some(list);
        } else {
            i += 1;
        }
    }

    let opts = WalkOptions {
        languages: langs,
        ..Default::default()
    };

    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    let cmd = args[0].as_str();
    let exit_code = match cmd {
        "stats" => {
            let root = args
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let t0 = Instant::now();
            let ws = lower_directory(&root, &opts)?;
            let elapsed = t0.elapsed();

            let mut by_lang: BTreeMap<&str, (usize, usize, usize, usize, usize, usize)> =
                BTreeMap::new();
            let (
                mut tot_bytes,
                mut tot_errs,
                mut tot_syms,
                mut tot_imps,
                mut tot_calls,
                mut tot_cfgs,
            ) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
            for f in &ws.files {
                tot_bytes += f.byte_len;
                tot_errs += f.parse_errors as usize;
                tot_syms += f.symbols.len();
                tot_imps += f.imports.len();
                tot_calls += f.calls.len();
                tot_cfgs += f.cfgs.len();
                let entry = by_lang.entry(f.language).or_default();
                entry.0 += 1;
                entry.1 += f.symbols.len();
                entry.2 += f.imports.len();
                entry.3 += f.calls.len();
                entry.4 += f.cfgs.len();
                entry.5 += f.parse_errors as usize;
            }
            writeln!(
                out,
                "Indexed {} files ({:.2} MB) in {:.1} ms — {} symbols, {} imports, {} calls, {} CFGs, {} parse errors",
                ws.files.len(),
                tot_bytes as f64 / (1024.0 * 1024.0),
                elapsed.as_secs_f64() * 1000.0,
                tot_syms,
                tot_imps,
                tot_calls,
                tot_cfgs,
                tot_errs
            )?;
            writeln!(
                out,
                "{:<12} {:>6} {:>8} {:>8} {:>9} {:>7} {:>7}",
                "language", "files", "symbols", "imports", "calls", "cfgs", "errors"
            )?;
            for (lang, (fc, sc, ic, cc, cfgc, ec)) in by_lang {
                writeln!(
                    out,
                    "{lang:<12} {fc:>6} {sc:>8} {ic:>8} {cc:>9} {cfgc:>7} {ec:>7}"
                )?;
            }
            0
        }
        "query" => {
            let dsl_arg = args
                .get(1)
                .ok_or_else(|| "query requires a DSL string or .ioq file path".to_string())?;
            let root = args
                .get(2)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let dsl_src = if PathBuf::from(dsl_arg).is_file() {
                fs::read_to_string(dsl_arg).map_err(|e| format!("read {dsl_arg}: {e}"))?
            } else {
                dsl_arg.clone()
            };
            let ws = lower_directory(&root, &opts)?;
            let reports = eval_dsl(&ws, &dsl_src).map_err(|e| e.to_string())?;
            if json_output {
                let parts: Vec<String> = reports.iter().map(|r| r.format_json()).collect();
                writeln!(out, "[{}]", parts.join(","))?;
            } else {
                for r in &reports {
                    write!(out, "{}", r.format_table())?;
                }
            }
            let has_rule_findings = reports.iter().any(|r| r.is_rule && !r.matches.is_empty());
            u8::from(has_rule_findings)
        }
        "defs" => {
            let name = args
                .get(1)
                .ok_or_else(|| "defs requires a symbol name".to_string())?;
            let root = args
                .get(2)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let ws = lower_directory(&root, &opts)?;
            let defs = ws.definitions(name);
            writeln!(out, "Definitions of `{name}` ({}):", defs.len())?;
            for (file, sym) in defs {
                writeln!(
                    out,
                    "  {}:{}:{}  [{} {}] {}",
                    file.path,
                    sym.span.start_line,
                    sym.span.start_col,
                    sym.visibility,
                    sym.kind,
                    sym.signature()
                )?;
            }
            0
        }
        "callers" => {
            let name = args
                .get(1)
                .ok_or_else(|| "callers requires a callee name".to_string())?;
            let root = args
                .get(2)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let ws = lower_directory(&root, &opts)?;
            let callers = ws.callers(name);
            writeln!(out, "Callers of `{name}` ({}):", callers.len())?;
            for (file, call) in callers {
                let enc = call
                    .enclosing_symbol
                    .and_then(|sid| file.symbol(sid))
                    .map(|s| s.qualified_name.as_str())
                    .unwrap_or("<top-level>");
                let target_note = match ws.call_target(file.file, call.id) {
                    CallTarget::Internal(tf, ts) => {
                        if let Some(tf_ir) = ws.file(*tf)
                            && let Some(ts_sym) = tf_ir.symbol(*ts)
                        {
                            format!("[internal -> {}::{}]", tf_ir.path, ts_sym.qualified_name)
                        } else {
                            "[internal]".to_string()
                        }
                    }
                    CallTarget::Ambiguous(cands) => {
                        format!("[ambiguous -> {} targets]", cands.len())
                    }
                    CallTarget::External {
                        module: Some(m), ..
                    } => format!("[external -> {m}]"),
                    CallTarget::External { module: None, .. } => "[external]".to_string(),
                };
                writeln!(
                    out,
                    "  {}:{}:{}  in {}  -> {}  {}",
                    file.path,
                    call.span.start_line,
                    call.span.start_col,
                    enc,
                    call.callee,
                    target_note
                )?;
            }
            0
        }
        "outline" => {
            let file_path = args
                .get(1)
                .ok_or_else(|| "outline requires a file path".to_string())?;
            let ws = lower_directory(file_path, &opts)?;
            for file in &ws.files {
                writeln!(
                    out,
                    "{} ({}, {} symbols, {} imports, {} calls, {} CFGs):",
                    file.path,
                    file.language,
                    file.symbols.len(),
                    file.imports.len(),
                    file.calls.len(),
                    file.cfgs.len()
                )?;
                for sym in &file.symbols {
                    writeln!(
                        out,
                        "  L{:<5} {:<10} {:<8} {}",
                        sym.span.start_line,
                        sym.kind.as_str(),
                        sym.visibility.as_str(),
                        sym.signature()
                    )?;
                }
            }
            0
        }
        _ => {
            usage();
            return Err(format!("unknown subcommand `{cmd}`").into());
        }
    };
    out.flush()?;
    Ok(exit_code)
}
