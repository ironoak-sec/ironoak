---
trigger: always_on
description: Strict zero-whack-a-mole rule for Ironoak grammars, HIR, and IR
---

# Zero Whack-a-Mole Rule (Ironoak)

Ironoak is a **pure compiler frontend** (assembly CST parser, `ironoak-hir`, `ironoak-ir`). Every change to `grammars/*`, `crates/hir`, or `crates/ir` must obey a strict zero-whack-a-mole standard.

## What "Whack-a-Mole" Means

1. **Grammar Whack-a-Mole:** Patching a single failing file, repo, or benchmark by adding repo-specific macro names, framework identifiers, ad-hoc keywords, one-off production duplicates, or error-swallowing rules instead of implementing the real construct from the official language specification.
2. **Frontend / IR Whack-a-Mole:** Putting security logic, taint sources, sinks, sanitizers, framework names (`django`, `flask`, `spring`, `express`, `gin`, `rails`, `laravel`), or stdlib API dictionaries (`htmlspecialchars`, `unquote_plus`, `HashMap`, `ProcessBuilder`, `fgets`) into `crates/hir` or `crates/ir` to chase downstream SAST recall.

## The Litmus Test (Apply Before Every Change)

Ask:
- **For `grammars/<lang>`:** *"Is this a genuine construct in the official language specification / compiler grammar, and will it parse arbitrary unseen code without breaking Choice-0 precedence or LR(1)/ABI-v4 bounds?"*
- **For `crates/hir` & `crates/ir`:** *"Would a pure language compiler or IDE frontend emit this syntactic/type/control-flow/resolution fact with zero knowledge of security, vulnerabilities, or third-party frameworks?"*

If the answer is **no**, do not add it.

## Hard Prohibitions

- **Never** hardcode repository names, benchmark identifiers, framework names, or stdlib API semantics in `grammars/*`, `crates/hir`, or `crates/ir`.
- **Never** add security/taint/sink/sanitizer concepts to `crates/hir` (`ironoak-hir` is pure syntax, types, control flow, and host-language semantics only).
- **Never** weaken `alpha_equivalence` / negative precedence tests or silently drop constructs into `HirExpr::Raw` when a real language construct can be lowered cleanly.
