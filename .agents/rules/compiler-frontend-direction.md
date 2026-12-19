---
trigger: always_on
description: Architectural direction for Ironoak as the pure compiler-frontend substrate for Maple P1-P3 analysis
---

# Ironoak Compiler-Frontend Direction

Ironoak is the parsing, HIR, and structural-IR substrate for downstream polyglot analysis (Maple's Constructive Witness `(E, π, x)` engine and code-graph indexing).

## Layer Contract

- **`crates/ironoak` + `grammars/*`:** Spec-driven assembly CST parsing across 23 built-in language modes (15 procedural programming modes + `sql`/`html`/`bash` guest grammars + declarative config/asm modes).
- **`crates/hir` (`ironoak-hir`):** Pure host-language compiler frontend. Owns:
  - Structured types (`HirType` via `parse_type`: bit-widths, signedness, pointer depth, multi-dim `array_dims`, nullability, const/mut refs) and `LanguageSemantics` (`IntOverflowBehavior`, bounds checks, manual memory, RAII).
  - Syntactic visibility & linkage (`HirVisibility`, `is_static`, `is_exported`, `is_extern`, C++ `linkage_specification`, JS/TS `export default`).
  - Full P2/P3 control-flow, cleanup, and aliasing semantics (`Goto`, `Label`, `Defer`, `ScopedResource`, `Try.resources`, `Spawn`, `Await`, `Delete`, `SizeOf`/`AlignOf`, `Slice`, `Range`, `Comma`, `HirParamMode`).
  - Zero `HirExpr::Raw` leaks across all 15 procedural modes (`12` `universal.rs` + `3` `flat.rs`).
- **`crates/ir` (`ironoak-ir`):** Whole-workspace structural resolution (`WorkspaceIr`: `ImportTarget::Internal`/`External`, `CallTarget::Internal`/`Ambiguous`/`External { import, module }`, `resolved_callers_by_sym`).

## Where We Are Going

1. **Close compiler-frontend fidelity gaps upstream in Ironoak** (never duplicate parser/type/resolution workarounds in downstream consumers like Maple).
2. **Drive `HirExpr::Raw` toward zero** on real-world repositories across all 15 procedural modes (`universal.rs` and `flat.rs`).
3. **Keep P1/P2/P3 analysis out of `crates/hir`:** Ironoak supplies exact host-language syntax, types, semantics, guest-grammar CST parsers (`sql`/`html`/`bash`), and `Internal`/`External` repo boundaries — downstream engines own verification and witness synthesis.
4. **Preserve all Hard Invariants:** zero third-party deps in the engine workspace, `#![forbid(unsafe_code)]` in `crates/hir`, AArch64/x86_64 parity, frozen `dataset/` baselines, and warning-free `fmt` + `clippy --workspace --all-targets -- -D warnings` + `cargo test --workspace --profile ci`.
