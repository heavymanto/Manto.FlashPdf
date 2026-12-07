# ADR-0014 · Copying code from Manto.RustPad (AGPL-3.0-only, same author) into MantoConvertPdf (MPL 2.0)

> English translation of [`../adr/ADR-0014-copia-mantopad-agpl.md`](../adr/ADR-0014-copia-mantopad-agpl.md). The Italian original is the ratified text: in case of doubt, the Italian wins.

**Status**: accepted (19 Nov 2026 — decision by the human reviewer via
the question tool during T15o, "the theme is really ugly... MantoPad's
themes, copy them without reinventing them"; ratified in session
Q1–Q6 of step 0, "egui shell" series, minutes
`TMP\t15p\passo0\verbale-passo0.md`; the ADR puts it in black and
white as requested).
**Task**: T15p–T15t · **Interface**: I-13 · **Evidence**: minutes
`TMP\t15o\passo0\` and `TMP\t15p\passo0\`, question tool 19 Nov.

## Context

The themes and window drawing the reviewer wants for the
MantoConvertPdf GUI already exist, written by the same author, in
Manto.RustPad (`D:\SVILUPPO\MantoRustPad\GIT\Manto.RustPad`,
license **AGPL-3.0-only**). The reviewer explicitly asked to **copy
them without reinventing them**.

Sacred 1 (clean-room) is not involved: it forbids the flow of
LibreOffice code. Here the code is the reviewer's own. The only
problem is licensing: AGPL-3.0 and MPL 2.0 are incompatible in
general; the copy is possible because **the human reviewer is the
sole copyright holder** of Manto.RustPad and may re-license their
own portions at will.

## Decision

The human reviewer, sole copyright holder of Manto.RustPad,
**authorizes the copy** of the portions listed below into
MantoConvertPdf, where they enter as MPL 2.0 code (MPL header in
every file, like the rest of the product). The portions are taken
from the `Manto.RustPad` revision of 19 Nov 2026 and cited in the
TDD report of every micro-task that touches them:

- `mrp-tui\src\theme.rs` — `ThemeId` (6 themes), `Theme`/`LogStyles`,
  `Theme::for_id` (color values verbatim);
- `mrp-tui\src\cells.rs` — only the `colore()` function (ANSI→RGB
  of the Windows console table) and the constants
  `BG_/FG_PREDEFINITO`;
- `mrp-gui\src\stile.rs` — `Tavolozza`, `miscela`/`luce`,
  `visuals`/`colora`/`popup`/`voci_piatte`, `registra/corrente`;
- `mrp-gui\src\icona.rs` — window icon from PNG;
- the **patterns** of headless testing in `mrp-gui\tests\stile_temi.rs` /
  `tema.rs` (the `Context::run` method without a window) and the
  settings pattern — these last two were already ours since T15m
  (recycled back then with the same authorization).

The **`ratatui` 0.30** dependency remains unchanged (MIT, Sacred 9
compatible — Q3 ratification): it is a crates.io dependency, not a
copy, and it is needed so the theme code stays verbatim.

## Consequences

- The MantoConvertPdf GUI has the same themes as MantoPad by
  construction (same source), not by imitation.
- Every copied file carries its provenance in the header comment
  ("ported from Manto.RustPad, AGPL, same author, authorized"
  in addition to the MPL header).
- Future ports from Manto.RustPad require a new explicit registered
  authorization (this ADR covers only the list above).
