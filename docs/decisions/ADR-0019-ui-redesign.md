# ADR-0019 — UI redesign: token themes, title bar as menu, Step by step / Single screen views

> English translation of [`../adr/ADR-0019-redesign-ui.md`](../adr/ADR-0019-redesign-ui.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: proposed (ratification deferred to the UX series review) ·
**Date**: 28 Nov 2026 · **Relations**: ADR-0013 (egui/eframe shell),
ADR-0014 (MantoPad themes — **superseded for the GUI**), ADR-0015
(rfd), ADR-0018 (font asset pinning pattern)

## Context

The design study commissioned by the reviewer (`DOC\UX-NEW\REDESIGN_UI.md`
+ `mockups/`) redefines the product's interface: the 2026 GUI
(T15p–T15-icone-ter series, egui shell with MantoPad themes copied
from Manto.RustPad) gives way to a design of its own. The work
proceeds on a dedicated branch (`ui-redesign`, worktree `GIT-UI`)
with a `crates/gui`-only scope: another agent evolves the backend on
`main` in parallel (disjoint scopes, `ISTRUZIONI-AGENTE.md`).

## Decision

1. **Themes: Light and Dark only**, each a **set of design tokens**
   (bg, chrome, card, field, border, strong, soft, text, muted, faint,
   accent, onAccent, accentSoft, ok, warn, warnSoft, danger, track,
   shadow) — exact values from tables §2.1/§2.2 of the spec,
   never scattered colors in code. The **hue** (cool by default,
   neutral, warm) is a variant that overrides only the set's
   monochromatic tokens. The MantoPad themes of ADR-0014 (Night,
   Debian, Console, Minimal) are **eliminated** along with the code
   that defines them (`gui::temi`); ADR-0014 remains historical for
   the MantoPad terminal, no longer valid for this GUI.

2. **The button style (T15-icone) is eliminated** (`StilePulsanti`,
   the `buttons=` key of `settings.txt`): the surviving ports carry
   the glyph by design (the bolt stays next to the word Convert).
   The icon family (emoji-icon-font) stays registered.

3. **The Settings window is eliminated** (later phases of the
   series): language, theme and layout live in the title bar;
   version and licenses in the About popover from the logo.
   Settings apply on change, with no OK/Cancel.

4. **Two views of the same state**: `Step by step` (wizard,
   default on first launch) and `Single screen`; switching views
   resets nothing and asks no confirmation (an informative toast
   only the first time, the flag persisted).

5. **UI fonts pinned as assets** (ADR-0018 pattern), in
   `crates/gui/assets/fonts/` with the OFL 1.1 license verbatim and
   `crates/gui/THIRD-PARTY-NOTICES.md`:   - **Inter** v4.1 (rsms/inter, official GitHub release), static
     weights 400/500/600/700:
     `Inter-Regular.ttf`
     `sha256 40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82`;
     `Inter-Medium.ttf`
     `sha256 97ad806f526e41546d46365bb3a393145f75b7b1568913db74549ad8b8dba872`;
     `Inter-SemiBold.ttf`
     `sha256 78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3`;
     `Inter-Bold.ttf`
     `sha256 288316099b1e0a47a4716d159098005eef7c0066921f34e3200393dbdb01947f`.
   - **JetBrains Mono** v2.304 (JetBrains/JetBrainsMono), weights 400/600:
     `JetBrainsMono-Regular.ttf`
     `sha256 a0bf60ef0f83c5ed4d7a75d45838548b1f6873372dfac88f71804491898d138f`;
     `JetBrainsMono-SemiBold.ttf`
     `sha256 1b3bfa1ed5665a4ce3f9feb68d2d4e40e70bf8b4b7d9a3edd418f321b4e166a0`.
   egui 0.32 has no weight axis (an upstream TODO of epaint): Inter
   leads the Proportional family, JetBrains Mono the Monospace one,
   and every extra weight is a named `FontFamily` that the paint
   code chooses with an explicit `FontId`. Zero new dependencies
   (the TTFs are `include_bytes!`). With the MantoPad port
   (`src/temi/`) the `ratatui` dependency also leaves the crate:
   the tokens speak only egui.

6. **First launch: the theme follows Windows** (reviewer, 28 Nov
   2026): the spec §2.1's "default" speaks of the cool hue, not of
   the theme. `settings.txt` carries an **optional** `theme` —
   absent = follow the system; the user's first explicit choice is
   remembered. **Migration** of the removed theme codes:
   night/debian/console → dark, minimal/light → light; the
   `buttons` key is ignored.

7. **Trash**: emptying the destination (`Clear destination folder
   first`) moves the top-level `.pdf` files to the Windows Trash via
   the `trash` crate — **dedicated ADR-0020** (a Windows-only
   dependency of `crates/gui`, like rfd in ADR-0015); until its
   approval the function stays behind the entry in
   `RICHIESTE-BACKEND.md`. Never a permanent deletion.

## Consequences

- The GUI exits the MantoPad copy: its own palette and visual
  identity (the design study as source), documented by the tokens
  and pinned by the tests (`tests\tema.rs`).
- Contrast is a verified law: text/muted ≥ 4.5:1 on every surface,
  faint ≥ 3:1 (WCAG; spec §2.4 is the authority and is not
  "repaired" by lightening the tokens).
- The UX series proceeds in phases (§12 of the spec): tokens and
  themes → single state → title bar → Single screen → wizard →
  existing files/trash → summary; every phase closes with green
  tests and clippy and a rebase onto `main`.
- Merging onto `main` remains the reviewer's decision.
