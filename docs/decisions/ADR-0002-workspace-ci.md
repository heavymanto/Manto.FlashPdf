# ADR-0002 · Cargo workspace and CI fast lane

> English translation of [`../adr/ADR-0002-workspace-ci.md`](../adr/ADR-0002-workspace-ci.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

- **Status**: accepted · 8 Nov 2026 (T01)

## Context

The architecture calls for a workspace with one crate per module: small tasks, clear boundaries, one task = one crate. The private repository `heavymanto/Manto.RustPdf` is already initialized with a verified remote. The bench (LibreOffice golden master, corpus) runs only on the local Windows machine (T00) and cannot live in CI.

## Decision

- **11 crates** as per the architecture: `mrp-units`, `ooxml-pkg`, `docx-model`, `docx-styles`, `fonts`, `shaping`, `layout`, `pdf-out`, `engine`, `ffi` (cdylib), `cli` (bin). The `batch` crate is born at T13 with its own ADR.
- **Edition 2024**, resolver 3, `Cargo.lock` committed (CI reproducibility).
- **CI fast lane** (GitHub Actions, `ubuntu-latest`, stable toolchain): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. The bench does **not** enter CI: its execution stays a local event tracked in the TDD reports.
- The **RED of T01** is a red CI run on the commit that adds the workflow without the workspace (run #42525745638, failed at the `cargo fmt` step); the next commit, with the full workspace, makes it green.
- **MPL 2.0** header in every source file.
- External dependencies enter only with an ADR at the moment of entry; anticipated by the architecture: `zip`, `quick-xml`, `rustybuzz`, `skrifa`/`ttf-parser`, `pdf-writer`, `subsetter`, `unicode-linebreak`, `rayon`, `thiserror`.

## Consequences

- Every future commit passes through the permanent fmt/clippy/test gate: CI is the infrastructure's regression test.
- Crate names follow the architecture tree (no `mrp-` prefix where the architecture does not call for one).
- Bench verification (`tools/bench`) stays manual/local: `ci_status.py` reads CI run status with the git token, never printing it.
