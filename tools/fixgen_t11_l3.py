# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Freeze the T11 L3 expected page counts into the Rust fixture (I-06, R-14).

Reads the measured report the L3 gate writes
(testbench/reports/pages-l3.txt - generated BEFORE the assertions, so a
failing gate still leaves the full detail behind) and emits
crates/layout/tests/fixtures/t11/pages_expected.rs: one entry per
document of the gate with the MantoConvertPdf page count and, when it differs from
the reference, the frozen reason.

The emitted Rust is NOT rustfmt-formatted: the procedure is

    python -X utf8 tools/fixgen_t11_l3.py
    cargo fmt -p layout

and the two steps together reproduce the committed fixture byte-for-byte
(both are deterministic). Running cargo fmt after the freeze is mandatory
- the CI format lane checks the whole tree.

Fixtures are frozen ONCE and committed (plan T11): the gate asserts the
exact equality of the measured and the frozen counts. Re-generating is a
deliberate act (Sacra 5) that must be justified in the TDD report.
Adjudication (R-14) comes first: the reason of every divergent document
is reviewed by the human reviewer before the freeze is committed.

Reason classification (frozen 2026-11-11, first full run; sci-long
count updated 2026-11-13, T12e):
- stress/tec-long (-1): tables are not modeled (T11 slice lacuna); the
  reference spends their height, MantoConvertPdf paginates the text alone;
- stress/sci-long (-1 since T12e, 2026-11-13: was -2 at the first
  freeze; the title tracking/kern fix recovered one page): tables not
  modeled (as above) AND a page break at the start of an otherwise
  empty paragraph: the reference leaves a text-less page before the
  keepNext heading, MantoConvertPdf keeps the paragraph mark on the
  previous page. The two causes are not separated (declared gap of
  the T11 report).

Usage (from the repo root or anywhere): python -X utf8 tools/fixgen_t11_l3.py
"""

from __future__ import annotations

import pathlib
import re
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
TESTBENCH = REPO_ROOT.parent / "testbench"
REPORT = TESTBENCH / "reports" / "pages-l3.txt"
FIXTURE = (
    REPO_ROOT / "crates" / "layout" / "tests" / "fixtures" / "t11" / "pages_expected.rs"
)

TIER_ORDER = {"features": 0, "synthetic": 1, "laundered": 2, "stress": 3}

R_TABLES = (
    "tables not modeled (T11 slice lacuna): the reference spends their "
    "height, MantoConvertPdf paginates the text alone"
)
R_TABLES_AND_LEADING_BREAK = (
    "tables not modeled (T11 slice lacuna) and a page break at the start of "
    "an empty paragraph: the reference leaves a text-less page before the "
    "keepNext heading, MantoConvertPdf keeps the paragraph mark on the previous page"
)
REASONS = {
    "stress/tec-long": R_TABLES,
    "stress/sci-long": R_TABLES_AND_LEADING_BREAK,
}
EXPECTED_DIVERGENT = set(REASONS)

# T12e note (13 Nov 2026): the T14c rename sweep updated the gate's
# report label (mrp_pages -> mantoconvert_pages) and the dict access
# here, but missed the regex literal below - the tool has been broken
# since T14c and latent until this re-freeze (first run since T11).
RECORD = re.compile(
    r"^D (?P<label>\S+/\S+) .*mantoconvert_pages=(?P<mantoconvert>\d+) "
    r"ref_pages=(?P<ref>\d+) \([+-]\d+\) (?P<status>match|divergent)$"
)

# ---------------------------------------------------------------- read report
docs = {}
for line in REPORT.read_text(encoding="utf-8").splitlines():
    match = RECORD.match(line)
    if match:
        docs[match["label"]] = (int(match["mantoconvert"]), int(match["ref"]), match["status"])

if len(docs) != 29:
    sys.exit(f"report: expected 29 documents, found {len(docs)}")

# ------------------------------------------------------------------ classify
divergent = {label for label, (mrp, ref, _) in docs.items() if mrp != ref}
if divergent != EXPECTED_DIVERGENT:
    sys.exit(
        f"divergence mismatch:\n  measured {sorted(divergent)}\n"
        f"  expected {sorted(EXPECTED_DIVERGENT)}"
    )
for label, (mrp, ref, status) in docs.items():
    if (status == "divergent") != (mrp != ref):
        sys.exit(f"{label}: status column disagrees with the page counts")

# ------------------------------------------------------------------ emit
labels = sorted(
    docs,
    key=lambda label: (TIER_ORDER[label.split("/")[0]], label.split("/")[1]),
)

out = []
out.append(
    """// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The frozen expected page counts of the T11 L3 corpus gate (R-14):
//! the MantoConvertPdf page count of every document of the gate, with the reason
//! when it diverges from the reference count in the golden artifact.
//! The gate asserts the exact equality of the measured and these
//! frozen counts, and of their document sets, both directions: a
//! document that starts or stops diverging fails the gate, so no
//! regression and no improvement passes silently (Sacra 5).
//!
//! Frozen once from the first full run of
//! `crates/layout/tests/corpus_pages.rs` (report
//! `testbench/reports/pages-l3.txt`, 11 Nov 2026), by
//! `tools/fixgen_t11_l3.py`; regenerating is a deliberate act
//! justified in the TDD report."""
)
out.append("")
out.append(
    'const R_TABLES: &str = "'
    + R_TABLES
    + '";'
)
out.append(
    'const R_TABLES_AND_LEADING_BREAK: &str = "'
    + R_TABLES_AND_LEADING_BREAK
    + '";'
)
out.append("")
out.append("/// The expected page count of one document.")
out.append("pub struct ExpectedDoc {")
out.append("    pub tier: &'static str,")
out.append("    pub id: &'static str,")
out.append("    /// The frozen MantoConvertPdf page count of the freeze run.")
out.append("    pub pages: usize,")
out.append("    /// Why MantoConvertPdf differs from the reference page count, when it does")
out.append("    /// (`None` when the counts agree).")
out.append("    pub reason: Option<&'static str>,")
out.append("}")
out.append("")
out.append("/// The frozen expectations, one entry per document of the gate.")
out.append("pub const EXPECTED: &[ExpectedDoc] = &[")
for label in labels:
    tier, doc = label.split("/")
    mrp, _, _ = docs[label]
    reason = REASONS.get(label)
    reason_repr = "None" if reason is None else {
        R_TABLES: "Some(R_TABLES)",
        R_TABLES_AND_LEADING_BREAK: "Some(R_TABLES_AND_LEADING_BREAK)",
    }[reason]
    out.append("    ExpectedDoc {")
    out.append(f'        tier: "{tier}",')
    out.append(f'        id: "{doc}",')
    out.append(f"        pages: {mrp},")
    out.append(f"        reason: {reason_repr},")
    out.append("    },")
out.append("];")
out.append("")

FIXTURE.write_text("\n".join(out), encoding="utf-8")
print(f"written: {FIXTURE}")
print(f"entries: {len(labels)} documents, {len(divergent)} divergent")
print("next step (mandatory): cargo fmt -p layout")
