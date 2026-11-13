# This Source Code Form is subject to the terms of the Mozilla Public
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


#: Reason: see tools/fixgen_t12_l3.py for the evidence.
R_INDENT_GEOMETRY = (
    "first-line/hanging indent geometry on 3 paragraphs (T10 gap, first-line class) + pBdr bottom rule not drawn (T12 gap) + title color off by one (#17365C vs #17365D, micro-task T12b)"
)

#: (tier, id, class) of every document of the gate.
EXPECTED: list[tuple[str, str, str]] = [
    ("features", "f-01", "accettabile"),
    ("features", "f-02", "identico"),
    ("features", "f-04", "accettabile"),
    ("features", "f-05", "diverso"),
    ("features", "f-06", "accettabile"),
    ("features", "f-07", "accettabile"),
    ("synthetic", "com-01", "accettabile"),
    ("synthetic", "com-02", "accettabile"),
    ("synthetic", "leg-01", "accettabile"),
    ("synthetic", "leg-02", "accettabile"),
    ("synthetic", "mkt-01", "identico"),
    ("synthetic", "mkt-02", "accettabile"),
    ("synthetic", "sci-01", "accettabile"),
    ("synthetic", "sci-02", "accettabile"),
    ("synthetic", "tec-01", "accettabile"),
    ("synthetic", "tec-02", "accettabile"),
    ("laundered", "com-01", "accettabile"),
    ("laundered", "com-02", "accettabile"),
    ("laundered", "leg-01", "accettabile"),
    ("laundered", "leg-02", "accettabile"),
    ("laundered", "mkt-01", "identico"),
    ("laundered", "mkt-02", "accettabile"),
    ("laundered", "sci-01", "accettabile"),
    ("laundered", "sci-02", "accettabile"),
    ("laundered", "tec-01", "accettabile"),
    ("laundered", "tec-02", "identico"),
]

#: "tier/id" -> reason, for every document expected to be diverso.
REASONS: dict[str, str] = {
    "features/f-05": R_INDENT_GEOMETRY,
}
