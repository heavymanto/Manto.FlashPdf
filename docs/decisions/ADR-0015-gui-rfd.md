# ADR-0015 · gui dependency: rfd 0.18 (native file dialogs)

> English translation of [`../adr/ADR-0015-gui-rfd.md`](../adr/ADR-0015-gui-rfd.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (ratification at the close of the GUI series, 20–21 Nov 2026;
deferred to the series pattern, like ADR-0013/0014 — Sacred 7.1 review approved,
report `TMP\review\relazione-revisione-serie-gui-t15p-t15-icone-ter.md`; micro-task T15r
of the GUI series).
**Task**: T15r · **Interface**: I-13 (shell) · **Evidence**: `cargo
tree -p rfd --target x86_64-pc-windows-gnu` (log, raw-window-handle,
windows-sys 0.61.2 + windows-link — all already in the eframe graph of
ADR-0013), registry manifest (`rfd-0.18.0/Cargo.toml`: MIT,
rust-version 1.92), real-window probe `TMP\t15u\probe2\` ("Select
folder" dialog opened, path typed, selection confirmed,
list populated).

## Context

The actions row (T15r) must ask the user for files and folders with
native Windows dialogs: "Add documents", "Add folder",
the PDF destination, and the report file. The egui shell brings no
system dialogs (eframe does not expose them) and reinventing them is
out of scope.

The product is Windows-only (an nwg-era decision, ADR-0010, confirmed
by ADR-0013): the GUI must not compile heavy Linux backends.

## Decision

1. Dependency **`rfd` 0.18** with `default-features = false`, as a
   **target dependency `[target.'cfg(windows)'.dependencies]`** of the
   `gui` crate only: rfd's Linux backends (gtk3 or xdg-portal) stay
   out of the graph — they are not needed and the ubuntu CI runner
   does not carry their system libraries. The dialog ports are
   `#[cfg(windows)]` with no-op stubs elsewhere, so the crate
   compiles on every target.
2. License **MIT** (literal Sacred 9 whitelist: no exception as in
   ADR-0013). MSRV 1.92 ≤ bench 1.99.1.
3. **Zero new crates** relative to the graph of ADR-0013: on Windows
   rfd pulls only `log`, `raw-window-handle` and `windows-sys` 0.61.2
   (+ `windows-link`), all already present in the eframe tree
   (verified with `cargo tree`).
4. **Synchronous** use (`FileDialog::pick_files`/`pick_folder`) in
   the button ports: the modal dialog blocks the egui frame, accepted
   for a batch tool (the conversion worker lives on a separate thread
   and is untouched by the dialogs).

## Consequences

- The `cargo tree -p gui` invariant of ADR-0010 (never clap, never
  serde_json, never logic crates) remains verified and valid.
- The real-window probe `TMP\t15u\probe2\` is the evidence that the
  dialog works end-to-end in the egui shell: opened by click, path
  typed in the box (located via `EnumChildWindows`, since the
  folder-picker's default focus sits on the tree), selection
  confirmed, 50 documents in the list.
- An rfd bump goes from review with errata to this ADR.

## Operational note for probes (a record, not a decision)

The IFileDialog folder-picker opens with focus on the navigation tree,
NOT on the path box: a test that types the path blindly loses it and
the subsequent ESC closes without a selection. The correct probe
waits for the process's `#32770` dialog, locates the `Edit` box via
`EnumChildWindows`, clicks it and only then types
(`TMP\t15u\probe-interazione.ps1`).
