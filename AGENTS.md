# AGENTS.md — Ironoak Engineering Specification

This document is the authoritative guide for AI coding agents and contributors working on **Ironoak**.

## 1. What Ironoak Is

Ironoak is a **zero-dependency, hand-written assembly AST engine** (AArch64 and x86_64) with Rust grammar compilation and host bindings. It ships **23 built-in language modes** across 21 grammar crates, precompiled at build time for millisecond cold boot.

### Product Direction
Ironoak is the parsing foundation for two primary systems:
1. **Polyglot Code-Graph Indexer for AI Agents** — parallel, file-level incremental indexing of repositories into a unified symbol, import, reference, and call graph so coding agents can navigate codebases surgically without burning context on raw grep/file reads.
2. **Next-Generation Polyglot SAST** — a fast static security analysis engine built over the same unified semantic IR (intra-procedural CFG, def-use chains, constant propagation, inter-procedural taint tracking, and secondary parsing of embedded SQL/Bash/HTML sinks).

### Intentional Non-Goals
Do **not** propose or implement the following unless explicitly asked:
- **No GLR:** Ironoak uses deterministic canonical LR(1) (with Pager state merging and bounded ABI v4 disambiguation where needed).
- **No Wagner-Graham subtree reuse:** Indexers and SAST scanners re-parse changed files across worker threads with zero-allocation parser reuse; prefix-snapshot resume (`PrefixSnapshot`) handles within-file edits without abandoning flat contiguous arenas.
- **No drop-in `nvim-treesitter` `.scm` compatibility:** Ironoak provides its own native structural `Query` API over its own AST schemas rather than mirroring upstream Tree-sitter node/field quirks.
- **No non-assembly parser fallback:** All lexing, parsing, recovery, and invalidation execute in assembly.
- **No third-party dependencies in the engine workspace:** Keep the root workspace dependency-free (`tools/benchmark` is an intentionally isolated Cargo workspace for Tree-sitter reference comparisons).

---

## 2. Hard Invariants

Violating any of these will break CI or core design guarantees:

1. **Pure Assembly Runtime:**
   - Runtime execution lives in:
     - `crates/ironoak/asm/aarch64.S` (AArch64 Mach-O & ELF)
     - `crates/ironoak/asm/x86_64.S` (x86_64 SysV AMD64 Mach-O/ELF + Windows COFF/Win64 thunks)
     - `crates/ironoak/asm/python_index.S` and `crates/ironoak/asm/python_index_x86_64.S` (fast Python declaration scanner)
   - Zero heap allocations inside assembly. Every write must respect caller-supplied buffer capacities (`node_cap`, `stack_cap`, `token_cap`, mode/name/ambiguity capacities). Capacity exhaustion must return a status error code, never overwrite guard memory or return a partial tree.
   - Keep AArch64 and x86_64 runtimes strictly behavior-identical, including Win64 calling-convention shims and Mach-O/ELF/COFF symbol prefixes.
2. **Exact C-ABI Layout Parity:**
   - Structs shared across Rust and assembly (`Grammar`, `ModeGrammar`, `ContextGrammar`, `AmbiguityGrammar`, `Context`, `Node`, `Token`, `StackEntry`, `PrefixSnapshot` = 640 bytes, `ResumeControl`, `PythonIndexContext`) must maintain exact byte offsets.
   - Verify with compile-time `offset_of!` / `size_of!` assertions in `crates/ironoak/src/lib.rs` and keep `docs/abi.md` and `include/ironoak.h` synchronized.
3. **Dynamic Extension Crate Separation (Cargo `#6313`):**
   - Loadable `cdylib` extensions **must** live in `grammars/<lang>/extension` (e.g. `ironoak-json-extension`, `ironoak-bash-extension`).
   - **Never** add `crate-type = ["rlib", "cdylib"]` to a library grammar crate that is also in `crates/ironoak`'s `[build-dependencies]` — doing so causes host/target `.rlib` filename collisions when building without `--target`.
4. **Frozen Dataset Baselines:**
   - Never modify `dataset/coverage/*.tsv`, `dataset/manifest.json`, `dataset/sources.lock.json`, or vendored files under `dataset/` unless the user explicitly asks to update pinned baselines.
5. **Warning-Free Builds & Formatting:**
   - `cargo fmt --all --check`, `rustfmt --check --edition 2024 grammars/rust/corpus/valid.rs`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo run -p ironoak-bash --example generate_corpus -- --check` must all pass with zero warnings.
6. **Spec-Driven Grammar Completeness (Zero Whack-a-Mole):**
   - **What "whack-a-mole" means in Ironoak:** Patching a single failing file or repo by adding special-case lexer keywords, repo-specific macro names, ad-hoc error-swallowing rules, or one-off production duplicates instead of implementing the real language-specification grammar rule.
   - **The Litmus Test:** Before adding a grammar rule, ask: *"Is this a genuine construct in the official language specification / compiler grammar, and will it parse arbitrary unseen code using this construct without breaking Choice-0 precedence or LR(1)/ABI-v4 bounds?"* If **no**, do not add it.
   - When real-world codebases or SAST corpora expose parse errors or `(ERROR)` recovery nodes, fix them by adding the missing **standard language-specification productions** to `grammars/<lang>/src/lib.rs` (keeping LR conflicts bounded, preserving Choice 0 expression precedence, and keeping ABI v4 ambiguity search strictly DoS-bounded across AArch64 & x86_64).
   - **Never** hardcode repository names, benchmark identifiers, or third-party framework macros into grammar lexers/parsers. Every grammar addition must include both positive parse tests and adversarial negative precedence/ambiguity tests.

---

## 3. Architecture & Technical Spec

### Build Pipeline (`crates/ironoak/build.rs`)
1. Assembles the host/target `.S` files via `clang` / `clang-cl` and archives them into `libironoak_runtime.a` (`ar` / `llvm-lib` / `lib.exe`).
2. Compiles all 21 built-in grammars in parallel using `ironoak-grammar` (byte-regex NFA → DFA + canonical LR(1) tables), compresses each into a 32-bit word-RLE **`IRONOAK2`** binary image, and writes them to `OUT_DIR`.
3. `crates/ironoak` embeds all 21 `.ir2` images via `include_bytes!` and lazily decompresses each on first use (millisecond cold boot, zero runtime NFA/LR compilation).

### Versioned ABI Tiers (`crates/abi`, `docs/abi.md`)
| ABI | Constant | Capabilities |
| :-: | :--- | :--- |
| v1 | `ABI_VERSION = 1` | Flat byte DFA lexer, canonical LR(1) action/goto tables, flat `Node` arena, token-deletion recovery |
| v2 | `MODE_ABI_VERSION = 2` | Immutable lexer modes (`PUSH`, `POP`, `OPEN`, `CLOSE`, `SWITCH`, `ENTER`, `CAPTURE`, `BEGIN`) and prefix emission (`ModeAction::with_prefix`) |
| v3 | `CONTEXT_ABI_VERSION = 3` | Lexical scope/name-binding stack (`REDUCE_BIND`, `REDUCE_POP`) |
| v4 | `AMBIGUITY_ABI_VERSION = 4` | Bounded lookahead/ambiguity disambiguation state |
| v5 | `PREFIX_ABI_VERSION = 5` | 640-byte `PrefixSnapshot` incremental resume (including Python indentation layout state & mode frame 0) + NEON/SSE2 `ironoak_invalidate` |

### Supported Languages (23 Built-In Modes)
| Category | `Language::by_name` Keys |
| :--- | :--- |
| Systems | `asm`, `c`, `cpp`, `rust`, `go`, `swift` |
| Backend / Web | `python`, `typescript`, `javascript`, `php`, `php_only`, `java`, `csharp`, `kotlin`, `ruby` |
| Shell / Query / Markup / Config | `bash`, `sql`, `html`, `json`, `toml`, `hcl`, `yaml`, `dockerfile` |

### Host API (`crates/ironoak/src/lib.rs`)
- **Parsing:** `Language::by_name` / `Language::<lang>()`, `Parser::new` / `with_limits`, `parse(&str)`, `reparse(&str, Edit)`
- **Tree Navigation:** `Tree`, `NodeRef` (`kind`, `byte_range`, `start_position`, `end_position`, `text`, `is_named`, `has_error`, `parent`, `children`, `named_children`, `descendant_for_byte_range`), `TreeCursor` (`tree.walk()`)
- **Queries:** `Query::new(language, pattern)`, `tree.query(&query)`, `tree.query_kind(kind)`
- **Grammar Images & Extensions:** `PrecompiledGrammar` (`IRONOAK1` / `IRONOAK2`), `unsafe Extension::load(path)` (dlopen / `LoadLibraryW`)
- **Fast Python Indexer:** `PythonIndexer` (separate assembly structural scanner extracting classes/functions/async functions without full expression AST construction)

---

## 4. Repository Map

| Path | Purpose |
| :--- | :--- |
| `crates/abi` | `#![no_std]` C-layout ABI descriptors, status codes, flags, and records |
| `crates/grammar` | 9-module acyclic byte-regex NFA/DFA + canonical LR(1) + `FastTables` compiler and `IRONOAK1`/`IRONOAK2` serializer |
| `crates/ironoak/asm/` | Hand-written AArch64 & x86_64 assembly runtimes (`aarch64.S`, `x86_64.S`, `python_index*.S`) |
| `crates/ironoak/src/` | Safe Rust host, arena/lifecycle management, `Tree`/`Query`/`TreeCursor`, extension loader, CLI |
| `crates/ironoak/tests/` | Runtime, incremental resume, layout, ambiguity, recovery, CLI, and 23-language coverage/parity suites |
| `crates/hir` | `#![forbid(unsafe_code)]` universal cross-language HIR (`ironoak-hir`): pure-syntax CST → 18-type `HirFile` via `roles.rs` + `universal.rs` (+ `flat.rs` for balanced-token languages) and exact per-language unescaping |
| `crates/ir` | Zero-dependency polyglot Semantic IR, per-function CFG + intra-procedural taint engine, 23-language CST→IR extractors, declarative `.ioq` Query & Rule DSL, `ironoak-ir` CLI, and self-hosted `arch_graph` exporter |
| `grammars/<lang>/` | 21 grammar crates (`asm`, `bash`, `c`, `cpp`, `csharp`, `dockerfile`, `go`, `hcl`, `html`, `java`, `json`, `kotlin`, `php`, `python`, `ruby`, `rust`, `sql`, `swift`, `toml`, `typescript`, `yaml`) + per-grammar `README.md` and corpora |
| `grammars/<lang>/extension/` | 18 `cdylib` loadable extension crates (`ironoak-*-extension`) |
| `include/ironoak.h` | C header matching `crates/abi` |
| `docs/abi.md` | Detailed assembly ABI specification and caller obligations |
| `docs/architecture.md` | Self-hosted DSM matrices, execution hot-path graphs, assembly CFG, and Martin stability metrics |
| `dataset/` | Pinned golden dataset (30,160 files across 24 upstream repos) + frozen coverage baselines |
| `tools/` | Dataset verifier (`dataset.py`), architecture graph SVG renderer (`render_arch_graphs.py`), Tree-sitter corpus fetcher/extractor (`parity/corpus.py`), parity report validator (`parity_report.py`) |
| `tools/benchmark/` | Isolated Cargo workspace for Tree-sitter speed and parity benchmarks (`parity` binary) |

---

## 5. Development & Verification Commands

Use `--profile ci` (`opt-level = 2`, `lto = false`, `codegen-units = 16`, optimized `build-override`) for fast local iteration; reserve `--release` (`lto = true`, `codegen-units = 1`) for final release binaries and benchmarks.

```sh
# Formatting, lint, and generated corpus check
cargo fmt --all --check
rustfmt --check --edition 2024 grammars/rust/corpus/valid.rs
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p ironoak-bash --example generate_corpus -- --check

# Full workspace tests (fast optimized profile)
cargo test --workspace --profile ci

# Build CLIs, incremental example, and all 18 dynamic extensions
cargo build --profile ci -p ironoak --bin ironoak --example incremental
cargo build --profile ci -p ironoak-ir --bin ironoak-ir
cargo build --profile ci \
  -p ironoak-asm-extension -p ironoak-bash-extension -p ironoak-c-extension \
  -p ironoak-dockerfile-extension -p ironoak-go-extension -p ironoak-hcl-extension \
  -p ironoak-html-extension -p ironoak-json-extension -p ironoak-kotlin-extension \
  -p ironoak-php-extension -p ironoak-python-extension -p ironoak-ruby-extension \
  -p ironoak-rust-extension -p ironoak-sql-extension -p ironoak-swift-extension \
  -p ironoak-toml-extension -p ironoak-typescript-extension -p ironoak-yaml-extension

# Regenerate self-hosted architecture DSM & hot-path graphs
cargo run --profile ci -p ironoak-ir --example arch_graph
python3 tools/render_arch_graphs.py

# Pinned dataset & Tree-sitter parity verification
python3 -m unittest discover -s tools -p 'test_*.py' -v
python3 -m unittest discover -s tools/parity -p 'test_*.py' -v
python3 tools/dataset.py verify
cargo build -p ironoak --profile ci --example grammar_coverage
cargo build --manifest-path tools/benchmark/Cargo.toml --profile ci --bin parity
cargo test --manifest-path tools/benchmark/Cargo.toml --profile ci --bin parity
```

### CI/CD Notes (`.github/workflows/ci.yml` & `release.yml`)
- CI runs 8 parallel jobs: `fmt & clippy`, `test` across 5 OS/CPU pairs (`macOS arm64`, `macOS x86_64 (Rosetta)`, `Linux x86_64`, `Linux arm64`, `Windows x86_64` covering all 21 grammar crates, `ironoak-ir`, and pure-Rust test suites), and `corpus & parity` on `ubuntu-24.04` + `ubuntu-24.04-arm`. Every `test` job builds and smoke-tests all 18 `cdylib` extensions and `ironoak-ir`.
- `paths-ignore` skips CI on markdown/docs-only commits (`**/*.md`, `docs/**`).
- `corpus & parity` overrides nested vendored `.gitattributes` via `.git/info/attributes` (`dataset/** -text`) so SHA-256 dataset locks remain exact across OSes.

---

## 6. Architecture Guidance for Upcoming Layers

When building the **Code Graph Indexer** and **SAST Engine** on top of Ironoak, keep the assembly runtime lean and push semantics into layered Rust crates:

```
ironoak (assembly CST engine, 23 language modes, zero-alloc arenas)
   │
   ▼
ironoak-ir (Unified Semantic IR, 23 extractors, per-function CFG, intra taint, .ioq DSL)
   ├──► Code Graph Indexer (parallel repo walker, file-hash incremental index,
   │        def/ref/caller/callee/impact queries for AI agents)
   └──► Polyglot SAST Engine (def-use, constant prop, inter-procedural taint
            source→sanitizer→sink, embedded SQL/Bash/HTML sink parsing, SARIF output)
```

Design principles for these layers:
- **Zero-allocation file workers:** Instantiate one `Parser` per worker thread per language and reuse its buffers across thousands of files.
- **File-level incrementalism:** Track `(path, blake3/sha256, mtime)` in the index; re-parse and re-extract only changed files and recompute affected cross-file edges.
- **Exact source spans everywhere:** Every symbol, callsite, CFG node, and taint step carries `(file_id, start_byte, end_byte)` for surgical code slicing (agents) and precise diagnostics (SAST/SARIF).
- **Keep core performance optimizations orthogonal:** Future assembly speedups (SIMD lexer fast-paths, default-reduce states, unit-rule elimination, packed tables) should transparently accelerate both indexing and SAST without changing upper-layer contracts.
