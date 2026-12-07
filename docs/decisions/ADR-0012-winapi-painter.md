# ADR-0012 · GUI dependency: winapi (the dark theme painter, the product's first `unsafe`)

> English translation of [`../adr/ADR-0012-winapi-painter.md`](../adr/ADR-0012-winapi-painter.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: withdrawn (19 Nov 2026 — with the nwg shell, replaced by
eframe/egui in ADR-0013; the Win32 painter is no longer needed because
egui paints every pixel, and the product returned to **zero `unsafe`** at
the close of the T15t series, as foreseen by the Consequences of
ADR-0013).
**Errata (T15t, ratified at the close of the GUI series, 20–21 Nov 2026)**: the direct `winapi` dependency of
`gui` and `src/paint.rs` have been **removed**. winapi 0.3.9 remains
in the tree only as a transitive of eframe/ratatui (verified
`cargo tree -p gui`); no `unsafe` in the `gui` crate. The reviewer's
personal review commitment on `paint.rs` lapses for lack of an
object.
**Task**: T15l · **Interface**: I-13 (nwg shell) · **Evidence**: verification
on the nwg 1.0.13 source (`hook_background_color` / `hook_non_client_size`
return the brush but never `SetTextColor`), question tool in session,
T15l TDD report (project documentation, outside the repository).

## Context

The semi-dark theme ratified at T15j expects `background_color` on
the colorable controls. The pre-RED verification of T15l discovered that nwg
1.0.13, for statics (Label, CheckBox, RadioButton, Frame), does hook
`WM_CTLCOLORSTATIC` and returns a brush of the same color — but **never
`SetTextColor`**: on a [45,45,48] surface the text would stay black,
unreadable. The window surface moreover is not colorable at all
(no API). A full dark theme, zero-unsafe, does not exist in nwg.

## Decision

Dependency **`winapi` 0.3** (MIT OR Apache-2.0), features `winuser` +
`wingdi`, **already present in the tree** as a dependency of
native-windows-gui 1.0.13 (0.3.9): the direct dependency of `gui` **adds
no crate** to the tree (verified with `cargo tree`).

**The product's `unsafe` all lives in `crates/gui/src/paint.rs`** (reviewer
decision 19 Nov, question tool): no other module of the workspace may
introduce any. The painter:

- `WM_ERASEBKGND` → `FillRect` with the surface brush on the window;
- `WM_CTLCOLORSTATIC`/`WM_CTLCOLOREDIT` → `SetTextColor` + `SetBkColor`
  on the message's DC and return of the brush: every child static
  (labels, checkboxes, radios, frames) and the text input speak light
  text on a dark surface;
- hooks on **window + the two framed groups** (the children of a Frame
  send the color requests to the immediate parent);
- `Drop` unhooks the handlers (`unbind_raw_event_handler`) and frees the
  brush (`DeleteObject`): falling back to the light theme falls back to the
  system colors.

Every `unsafe` block is justified inline; Sacra 7.2 applied to the
letter: **the human reviewer personally reviews this file** at the
ratification of the series.

## Consequences

- The default Light theme does not touch the painter: zero pixels moved, zero
  hooks attached.
- What remains system-owned (declared gaps of the dark theme): the
  buttons (Play triangle and MDL2 icons — Win32 does not darken them without
  owner-draw), the list header and the title bar.
- `cargo tree -p gui`: winapi appears twice as 0.3.9 (nwg and gui),
  no new transitive.
