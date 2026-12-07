# ADR-0013 · gui dependency: eframe 0.32 (egui) — a scoped permissive exception for the licenses of its graph

> English translation of [`../adr/ADR-0013-eframe-egui.md`](../adr/ADR-0013-eframe-egui.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (19 Nov 2026 — decision by the human reviewer via
the question tool, step 0 of the "egui shell" series, Q2 "Yes, ADR-0013";
the decision to rewrite the shell on eframe belongs to the same
session, see ADR-0014 and the minutes `TMP\t15o\passo0\`).
**Task**: T15p–T15t · **Interface**: I-13 (shell) · **Evidence**:
build probe `TMP\t15o\probe-eframe\` (eframe 0.32.3 release, exit
0, exe 13.6 MB), censuses `TMP\t15p\passo0\cargo-tree.txt` and
`license-census.txt` (+ `license-census.ps1`, repeatable).

## Context

The reviewer asked for MantoPad's themes ("copy them, don't
reinvent them"). The MantoPad GUI is egui: it paints every pixel, so
there the theme changes everything. The nwg shell cannot follow
(ADR-0012 documented the limit). With the toolchain unblocked
(`stable-gnu` + WinLibs' `as.exe` in the self-contained), eframe 0.32
compiles on the bench.

The census of the eframe 0.32.3 graph with `default-features =
false, features = ["default_fonts", "glow"]` yields **111 unique
crates**. 87 fall inside the Sacred 9 whitelist (MIT, Apache-2.0,
BSD, Zlib, OR-combinations; one `Unlicense OR MIT` resolves to MIT,
the memchr precedent from ADR-0008). **23 crates remain outside the
literal whitelist**:

- **Unicode-3.0 ×18** (icu4x: `icu_*`, `litemap`, `writeable`,
  `yoke*`, `zerovec*`, `zerotrie`, `potential_utf`) — chain
  `egui-winit → webbrowser → url → idna → idna_adapter`;
- **BSL-1.0 ×2** (`clipboard-win`, `error-code`) — chain
  `egui-winit → arboard`;
- **ISC ×1** (`libloading`) — chain `glutin` (feature `glow`);
- `unicode-ident`: `(MIT OR Apache-2.0) AND Unicode-3.0`;
- `epaint_default_fonts`:
  `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` (egui's
  default font is Ubuntu).

Verified against the registry manifests: eframe 0.32 enables the
`clipboard` and `links` features of egui-winit **unconditionally**
on every non-wasm target: these chains **cannot be avoided** by
acting on our features. All licenses in play are **permissive, no
copyleft** (GPL/AGPL stays excluded without exceptions).

## Decision

1. Dependency **`eframe` 0.32** with
   `default-features = false, features = ["default_fonts", "glow"]`
   (mrp-gui's `x11`/`wayland` features are dead on Windows and do
   not come in — Q4 of the same session), confined to the `gui`
   crate (same discipline as ADR-0010: the toolkit does not cross
   the shell).
2. **Scoped exception to Sacred 9**: Unicode-3.0, BSL-1.0, ISC
   and the AND conjunctions above are admitted **only inside
   eframe's graph within the `gui` crate**, as permissive licenses.
   Every future dependency outside eframe's graph continues to
   respect the literal whitelist. The exception lives in this ADR,
   it does not amend AGENTS.md.
3. The census is **repeatable** (`license-census.ps1` reads the
   cargo registry manifests): at every eframe bump it is regenerated
   and compared; a copyleft license entering the graph blocks the
   bump and goes back to the reviewer.

## Consequences

- The workspace tree goes from ~7 GUI crates (nwg) to ~111+ (with
  ratatui, ADR-0014): a declared and accepted weight (probe exe
  13.6 MB release).
- With eframe the Win32 painter is no longer needed: at the end of
  the series (T15t) the product returns to **zero `unsafe`**
  (amendment of ADR-0012).
- The toolchain fragility (`as.exe` in the self-contained,
  deleted by a rustup update) is documented in the T15o minutes and
  to be recorded in the bench's environment manifest.
