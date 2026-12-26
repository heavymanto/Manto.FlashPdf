# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Freeze the T12 L3 raster expectations (I-07, R-14).

Reads the measured report the L3 gate writes
(testbench/reports/raster-l3.txt - generated BEFORE the assertions, so
a failing gate still leaves the full detail behind) and emits
tools/bench/t12_expected.py: one (tier, id, class) entry per document
of the gate plus the frozen reason of every diverso.

The emitted module is committed (plan T12): the gate asserts the
exact equality of the measured and the frozen classes, and of their
document sets, both directions. Re-generating is a deliberate act
(Sacra 5) that must be justified in the TDD report; the frozen
reasons were adjudicated by the human reviewer (R-14) before the
freeze was committed (option A, ratified 11 Nov 2026: freeze now,
fixes in the registered micro-tasks T12a/T12b, improvements get a
deliberate re-freeze).

Reason classification (frozen 2026-11-11, first full run; every cause
verified numerically, probes in TMP/t12/slice/probe_causes_8.py,
probe_leg02_bands.py, probe_tracking_8.py, probe_drift.py,
probe_bands.py):

- synthetic+laundered leg-02 (-0.019): SSIM loss concentrated in the
  title/subtitle zone (page 1 bands 0.51-0.69, rows 128-256): the
  Title/Subtitle tracking is not modeled (T10 gap) and the pBdr
  bottom rule under the title is not drawn (row 212 present in the
  reference only); themed title color off by one. Line breaks are
  identical (T10 L3: 0 divergent) and the body bands sit at the
  baseline of the accettabile documents.
- synthetic+laundered sci-01 and sci-02: the title takes 3 lines in
  the reference vs 2 in MantoFlashPdf (T10 title-tracking gap, P0 divergent in
  lines-l3.txt) + the pBdr bottom rule is not drawn + two themed
  colors off by one (#17365C/#17365D and #365E90/#365F91).
- features/f-05: first-line/hanging indent geometry on 3 paragraphs
  (T10 first-line class) + pBdr bottom rule not drawn + title color
  off by one.
- features/f-06: paragraph-boundary advance in exact line-spacing
  sections 0.35-1.10 pt tighter than the reference (cumulative drift
  -3.30 pt at the page bottom; NEW defect, micro-task T12a) + pBdr
  bottom rule not drawn + title color off by one (NEW defect,
  micro-task T12b).

First re-freeze (12 Nov 2026, T12a, ratified in session): after the
exact line-box fix (errata R-02 par. 4.7 + R-04 par. 4.1, commits
1206288/740c13d/0badff9) f-06 improved from diverso to accettabile
(min_ssim 0.951875 >= 0.93): removed from the diverso set here, the
only class that moved on the whole slice (0 identico / 19 accettabile
/ 7 diverso). Classes only ever improve toward the golden; the
remaining f-06 gaps (pBdr bottom rule not drawn, T12c) stay visible in
its residual SSIM.

Second re-freeze (13 Nov 2026, T12e, batch raster quality): the
character tracking and pair kerning are modeled end to end
(w:rPr/w:spacing + w:kern through docx-model, docx-styles, shaping,
engine). The title-zone and title-three-lines classes closed: leg-02
x2 moved diverso -> accettabile (+0.030 min SSIM, the title/subtitle
zone recovered), sci-01/sci-02 x4 moved diverso -> accettabile
(+0.28/+0.36: the title now wraps like the reference, 3 lines). Four
documents crossed the identico threshold from accettabile (f-02,
mkt-01 x2, tec-02, +0.011..+0.020: single-line titles, glyph
positions only - their line breaks never diverged, which is why the
lines-L3 class never listed them). Before/after per-document table in
TMP/t12e (before = RED-commit build, natural advances): zero
documents worse. New state: 4 identico / 21 accettabile / 1 diverso,
quality gate 25/26 = 96%. The R_TITLE_ZONE and R_TITLE_THREE_LINES
reasons left the taxonomy with their classes.

Third re-freeze (14 Nov 2026, T18a, campaign "50 uguali"): the
first-line geometry lives in the breaking thread now (first line
owns its box: left-hanging widened / left+firstLine narrowed,
break_lines_with(first, rest)). features/f-05 moved from diverso to
accettabile (min_ssim 0.960906 >= 0.93) - the first-line class of
lines-L3 closed with the same change (27 paragraphs removed from
the frozen lines expectations). The R_INDENT_GEOMETRY reason left
the taxonomy: its class is empty. New state: 4 identico / 22
accettabile / 0 diverso, quality gate 26/26 = 100% of the text-only
slice. Evidence: TMP/t18/t18a (diff-lines-freeze.txt,
raster-gate.txt).

Fourth re-freeze (18 Nov 2026, T22g, campaign): the unified glyph
advance law (law_advance single law for r >= 1, span push, cluster
re-anchoring in place_line_law; ccmp on, zero-advance marks exempt
from the fold, no_liga axis for tracked runs) makes the pen
positions match the reference exactly - 31/31 glyphs on the com-01
"Corso delle Nazioni 82 - Padova" line, where the previous build
drifted up to 0.1 pt. Class movements: synthetic/tec-02 moved
accettabile -> identico (0.98350); features/f-02 (0.97933) and
synthetic/mkt-01 (0.97995) fell below the 0.98 knife edge ->
accettabile. New state: 3 identico / 23 accettabile / 0 diverso
(first freeze with zero diverso), quality gate 26/26 = 100%.

Fifth re-freeze (26 Dec 2026, rounds 21-23, approved by the owner:
"approvo documenti identici"): the paper sides, the equal runs and
the portions of a line (R-03, R-12) put the text where the reference
does, and 23 documents moved accettabile -> identico (lowest min_ssim
0.997683, features/f-04). No threshold and no reference changed. New
state: 26 identico / 0 accettabile / 0 diverso.

Adjudication of the 100 dpi deltas (R-14, deferred ratification):
12/26 documents measure 0.003-0.010 SSIM lower than the previous
build at 100 dpi while the content is strictly closer to the
reference. Evidence chain (TMP/t22/fix3, VERBALE-fix3.md): at 400
dpi 0/26 are worse and every document improves +0.020..+0.059
(min SSIM 0.9926..0.9998, dpi400.txt); the com-01 line renders
pixel-perfect at 400 dpi (|ref-new| = 0, line400.txt); all 31 line
glyph records are byte-identical across old/new/ref fonts and the
FontFile2 transplant changes nothing (transplant.txt); the loss is
FreeType grid-fitting phase noise at 15.28 ppem (100 dpi, 11 pt),
where pens within ~0.1 px of a pixel boundary snap whole glyphs by
1 px (n and P of the com-01 line, np100.txt). The classes are
frozen as measured; the noise does not reverse under the frozen
thresholds (no document is anywhere near 0.93).

Usage (from the repo root or anywhere):
    python -X utf8 tools/fixgen_t12_l3.py
"""

from __future__ import annotations

import pathlib
import re
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
TESTBENCH = REPO_ROOT.parent / "testbench"
REPORT = TESTBENCH / "reports" / "raster-l3.txt"
FIXTURE = REPO_ROOT / "tools" / "bench" / "t12_expected.py"

TIER_ORDER = {"features": 0, "synthetic": 1, "laundered": 2, "stress": 3}

#: R_TITLE_ZONE and R_TITLE_THREE_LINES were removed at the T12e
#: re-freeze (13 Nov 2026): the tracking/kern law is modeled end to
#: end, their six documents (leg-02 x2, sci-01 x2, sci-02 x2) moved
#: from diverso to accettabile. The evidence text survives in the
#: docstring history above.
#: R_INDENT_GEOMETRY was removed at the T18a re-freeze (14 Nov 2026):
#: the first-line geometry lives in the breaking thread, f-05 moved
#: to accettabile and the reason has no document left.
#: The f-06 boundary-drift reason was removed at the T12a re-freeze
#: (12 Nov 2026): the exact line-box fix moved the document to
#: accettabile (min_ssim 0.951875 >= 0.93).
#: The title-zone and title-three-lines reasons (leg-02 x2, sci-01
#: x2, sci-02 x2) left the taxonomy at the T12e re-freeze (13 Nov
#: 2026): the tracking/kern law is modeled, the six documents moved
#: to accettabile.
REASONS: dict[str, str] = {}
EXPECTED_DIVERGENT = set(REASONS)

RECORD = re.compile(
    r"^D (?P<tier>\S+)/(?P<id>\S+) class=(?P<class>\w+) "
    r"min_ssim=(?P<s>[\d.]+|n/a) pages=(?P<pages>\d+) "
    r"text=(?P<text>\w+) fonts=(?P<fonts>\w+)"
)

# ---------------------------------------------------------------- read report
docs = {}
for line in REPORT.read_text(encoding="utf-8").splitlines():
    match = RECORD.match(line)
    if match:
        docs[f"{match['tier']}/{match['id']}"] = match["class"]

if len(docs) != 26:
    sys.exit(f"report: expected 26 documents, found {len(docs)}")

# ------------------------------------------------------------- sanity checks
for label, klass in docs.items():
    if klass not in ("identico", "accettabile", "diverso"):
        sys.exit(f"{label}: unexpected class {klass!r} (conversion or "
                 "channel failure: re-run the gate on a clean run)")
for match in RECORD.finditer(REPORT.read_text(encoding="utf-8")):
    if match["text"] != "ok" or match["fonts"] != "ok":
        sys.exit(f"{match['tier']}/{match['id']}: text or fonts channel "
                 "not clean: the freeze only happens on a clean run")

divergent = {label for label, klass in docs.items() if klass == "diverso"}
if divergent != EXPECTED_DIVERGENT:
    sys.exit(
        f"divergence mismatch:\n  measured {sorted(divergent)}\n"
        f"  expected {sorted(EXPECTED_DIVERGENT)}"
    )

# ------------------------------------------------------------------ emit
labels = sorted(
    docs,
    key=lambda label: (TIER_ORDER[label.split("/")[0]], label.split("/")[1]),
)

REASON_NAMES: dict[str, str] = {}

out = []
out.append(
    '''# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Frozen expectations of the T12 L3 raster gate (R-14): the raster
class of every document of the gate, with the reason when it is
diverso. The gate asserts the exact equality of the measured and
these frozen classes, and of their document sets, both directions: a
document that starts or stops diverging fails the gate, so no
regression and no improvement passes silently (Sacra 5).

Frozen once from the first full run of tools/bench/gate_t12_l3.py
(report testbench/reports/raster-l3.txt, 11 Nov 2026), by
tools/fixgen_t12_l3.py; regenerating is a deliberate act justified in
the TDD report. Every reason was verified numerically and adjudicated
(R-14, option A ratified 11 Nov 2026): the known gaps stay frozen
here, the two NEW defects (exact-spacing boundary drift, themed color
off by one) are registered as micro-tasks T12a/T12b and their fixes
get a deliberate re-freeze. First re-freeze: 12 Nov 2026 (T12a) -
features/f-06 moved from diverso to accettabile after the exact
line-box fix (errata R-02 par. 4.7 + R-04 par. 4.1), the only class
that moved on the whole slice."""
'''
)
out.append("")
for reason, name in REASON_NAMES.items():
    out.append(f'#: Reason: see tools/fixgen_t12_l3.py for the evidence.')
    out.append(f'{name} = (')
    out.append(f'    "{reason}"')
    out.append(')')
    out.append("")
out.append("#: (tier, id, class) of every document of the gate.")
out.append("EXPECTED: list[tuple[str, str, str]] = [")
for label in labels:
    tier, doc = label.split("/")
    out.append(f'    ("{tier}", "{doc}", "{docs[label]}"),')
out.append("]")
out.append("")
out.append('#: "tier/id" -> reason, for every document expected to be diverso.')
out.append("REASONS: dict[str, str] = {")
for label in labels:
    if label in REASONS:
        out.append(f'    "{label}": {REASON_NAMES[REASONS[label]]},')
out.append("}")
out.append("")

FIXTURE.write_text("\n".join(out), encoding="utf-8")
print(f"written: {FIXTURE}")
print(f"entries: {len(labels)} documents, {len(divergent)} diverso")
print("next step: python -X utf8 tools/bench/gate_t12_l3.py (must pass)")
