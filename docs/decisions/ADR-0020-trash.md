# ADR-0020 - Moving existing PDFs to the Windows Trash (`trash` crate)

> English translation of [`../adr/ADR-0020-cestino-trash.md`](../adr/ADR-0020-cestino-trash.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (user approval, 28 Nov 2026) ·
**Date**: 28 Nov 2026 · **Relations**: ADR-0013 (egui shell),
ADR-0015 (rfd, the same Windows target dependency pattern),
ADR-0019 (UI redesign: §8 of `REDESIGN_UI.md`)

## Context

The redesign spec (`REDESIGN_UI.md` §8.1/§8.2) requires that the
**Clear destination folder first** option move the existing PDFs in
the destination folder to the **Windows Trash** (with undo
support), never a permanent deletion. The required shell APIs
(`IFileOperation` with `FOF_ALLOWUNDO`) are not exposed by any
dependency already present in the graph, and the scope instruction
(ISTRUZIONI-AGENTE.md §3) forbids new dependencies without an ADR:
moving to the Trash "requires a dependency (e.g. the `trash`
crate) → request it in §5 or ask the user". The user approved the
use of the `trash` crate on 28 Nov 2026, before implementation of
phase 6.

## Decision

1. **`trash` dependency** declared in `crates/gui/Cargo.toml` as a
   **Windows-only** target dependency
   (`[target.'cfg(windows)'.dependencies]`),
   the same pattern as `rfd` (ADR-0015): the product is
   Windows-only, the crate's Linux/macOS backends are not needed,
   and the ubuntu CI still compiles thanks to the
   `#[cfg(not(windows))]` stubs.
2. The move port is **injectable**
   (`SpostatoreNelCestino`, like `CorpoDelWorker` for the worker):
   production calls `trash::delete`, tests inject a scripted one —
   no test touches the machine's real Trash
   (Sacred 2: isolation).
3. The move acts **only on the `*.pdf` at the first level** of the
   destination folder (never subfolders, never other types), it
   happens **after** the §8.2 confirmation and **before** starting
   the conversion; a failure blocks the conversion and speaks as a
   typed message.
4. Verified constraints: **MIT** license (compatible with the
   permissive graph exception registered in ADR-0013), no `unsafe`
   in the gui crate, `crates/gui`-only scope.

## Consequences

- Counting the PDFs (for the confirmation popup and the summary
  row) is an `std::fs` read local to the gui crate: no request to
  the backend.
- `RICHIESTE-BACKEND.md` does not gain an entry for the Trash: the
  function is declaredly on the interface side
  (ISTRUZIONI-AGENTE.md §5).
