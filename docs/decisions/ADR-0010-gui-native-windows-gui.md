# ADR-0010 · GUI dependency: native-windows-gui

> English translation of [`../adr/ADR-0010-gui-native-windows-gui.md`](../adr/ADR-0010-gui-native-windows-gui.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: withdrawn (19 Nov 2026 — the shell moved to
eframe/egui in the T15p–T15t series, see ADR-0013 and ADR-0014; this ADR remains as a
record of the original decision).
**Errata (T15t, ratified at the close of the GUI series, 20–21 Nov 2026)**: the
`native-windows-gui` dependency has been **removed** from the `Cargo.toml` of
`gui` together with the `smoke` feature (the nwg shell tests were
replaced by the egui headless fast lane and by the real-window
probes). What remains of ADR-0010: the binary name
`MantoConvertPdf.exe` (then `MantoConvertPdf-GUI.exe` in ADR-0013),
the `cargo tree -p gui` invariant (never clap, never serde_json, never
logic crates) and the Windows-only scope.
**Task**: T15 · **Interface**: I-13 (`DOC/Interfacce/I-13-gui.md`, approved) ·
**Evidence**: minutes and probes `TMP/t15/passo0/` (probe build, dependency/license
census, dlltool diagnosis)

## Context

The desktop GUI (T15) is a thin shell over `batch` (I-09) with the `Engine` injected
(I-08): zero business logic, presentation only. The toolkit choice is
constrained by Sacra 9 (permissive licenses) and by the bench environment, which the
step 0 census redrew:

- **egui/eframe 0.37** (427 crates) and **iced 0.14** (382 crates) are not
  buildable on the bench: both go through winit → `windows-*` crates, which on the
  `x86_64-pc-windows-gnu` target invoke `dlltool` for the import libraries;
  dlltool (binutils 2.44 in the rustup self-contained) spawns the GNU assembler `as`
  resolving it from its own directory, and no GNU `as` exists on the
  bench (diagnosis with a log stub, `TMP/t15/passo0/as-stub/`). The cfg
  `windows_raw_dylib` does not bypass the build script; the msvc toolchain remains without
  a Windows SDK. Unlocking them would require installing binutils on the bench (an
  environment decision deferred: not necessary with nwg).
- **Slint** (GPL-3.0 OR commercial) and **fltk-rs** (FLTK C++ LGPL) are excluded
  by Sacra 9; **gtk-rs** (LGPL) excluded for Windows distribution; **Tauri**
  excluded for architecture (WebView2 runtime + JS frontend, oversized
  for a «small GUI»).
- **native-windows-gui 1.0.13** uses `winapi`, which **includes the
  precompiled import libraries in the crate**: a clean build on the bench's gnu toolchain
  with no environment changes (29 s first full probe build).

## Decision

Dependency **`native-windows-gui` 1.0** (MIT), confined to the `gui` crate, with
`default-features = false` and selective features (`file-dialog`, `progress-bar`,
`list-view`, `listbox`, `menu`, `notice`, `timer`, `message-window`, `tooltip`):
a tree of **7 crates** (nwg, bitflags, lazy_static, winapi, winapi-build,
winapi-x86_64-pc-windows-gnu — all MIT or MIT OR Apache-2.0; census in
`TMP/t15/passo0/` with the `license_census2.py` script). The default features are
rejected because they drag in plotters/wasm-bindgen/futures useless for the scope.

The GUI binary is **`MantoConvertPdf.exe`** (full product
name on the executable the user double-clicks; the CLI stays `mantoconvert.exe`,
reviewer decision of 12 Nov 2026).

## Accepted risks

1. **Upstream in maintenance mode** (1.0.13 stable, stalled development): accepted
   because the shell is thin, the ties are to stable Win32 APIs, and
   the core/shell separation of I-13 makes replacing the toolkit a
   rewrite of layer 2 only.
2. **Windows-only**: the product is Windows-first (`.docx` input, Windows-only
   bench); GUI portability is not a requirement.
3. **Classic Win32 look** (no modern styling): deferred to packaging with
   the bundle ADR, if ever.

## Consequences

- The bench is not touched (no binutils to install; the toolchain
   question stays documented in the minutes for future needs).
- `cargo tree -p gui` remains a verifiable invariant: never clap, never serde_json
   (T14 Q4), never logic crates.
- Updating nwg, if it ever came, would go through review with an ADR errata.
