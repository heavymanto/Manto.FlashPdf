#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 heavymanto
#
# This program is free software: you can redistribute it and/or modify it
# under the terms of the GNU Affero General Public License, version 3,
# as published by the Free Software Foundation.
#
# This program is distributed in the hope that it will be useful, but
# WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
# Affero General Public License for more details.
#
# You should have received a copy of the GNU Affero General Public
# License along with this program. If not, see
# <https://www.gnu.org/licenses/>.
"""Freeze the T10 L3 expected classes into the Rust fixture (I-05, R-14).

Reads the measured report the L3 gate writes
(testbench/reports/lines-l3.txt - generated BEFORE the assertions, so
a failing gate still leaves the full detail behind), classifies every
divergent paragraph (structural flags first, XML evidence for the
flagless: title-style tracking, two-column sections), verifies the
taxonomy closes against the expected totals, and emits
crates/shaping/tests/fixtures/t10/l3_expected.rs.

The emitted Rust is NOT rustfmt-formatted: the procedure is

    python tools/fixgen_t10_l3.py
    cargo fmt -p shaping

and the two steps together reproduce the committed fixture
byte-for-byte (both are deterministic). Running cargo fmt after the
freeze is mandatory - the CI format lane checks the whole tree.

Fixtures are frozen ONCE and committed (plan T10): the gate asserts
the exact equality of the measured and the frozen paragraph sets,
both directions. Re-generating is a deliberate act (Sacra 5) that
must be justified in the TDD report: it means a paragraph class
started or stopped diverging, and the reason must be known first.

Reason classification (frozen 2026-11-10, first full run; the
title-tracking class left the taxonomy on 2026-11-13, T12e; the
numbering class left it on 2026-11-13, T12f; the hanging/first-line
classes left it on 2026-11-14, T18a; the br-line class left it on
2026-11-14, T18b; the columns class left it on 2026-11-14, T22a):
- numbering 0 since T12f (2026-11-13): the dangling-numPr indent
  suppression (R-05 par. 4.6 errata) models the reference, the 121
  frozen paragraphs match;
- br-page 40: hard page breaks mirrored as spaces by the R-13
  extract (the page split is the paginator's, not the breaker's);
- br-line 0 since T18b (2026-11-14): a `w:br` textWrapping closes
  the line and the next unit breaks at the thread, the 11 frozen
  paragraphs match;
- hanging 0 / first-line 0 since T18a (2026-11-14): the first-line
  geometry lives in the breaking thread (first line owns its box),
  the 27 frozen paragraphs match;
- columns 0 since T22a (2026-11-14): the equal-width column grid is
  modeled end to end (R-15 first-wins included), the 12 frozen
  paragraphs match; one vert-align paragraph that sat inside a
  two-column section matches too (3 -> 2);
- vert-align 2: super/subscript runs shaped at full size;
- title-tracking 0 since T12e (2026-11-13): the w:spacing/w:kern of
  the title styles are modeled, the 11 frozen paragraphs match.

Usage (from the repo root or anywhere; paths are resolved from the
repo layout):  python tools/fixgen_t10_l3.py
"""

from __future__ import annotations

import collections
import pathlib
import sys
import zipfile

from lxml import etree

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
TESTBENCH = REPO_ROOT.parent / "testbench"
CORPUS = TESTBENCH / "corpus"
REPORT = TESTBENCH / "reports" / "lines-l3.txt"
FIXTURE = (
    REPO_ROOT / "crates" / "shaping" / "tests" / "fixtures" / "t10" / "l3_expected.rs"
)

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"


def qn(tag: str) -> str:
    return W + tag.split(":")[-1]


def body_paragraphs(root):
    body = root.find(qn("w:body"))
    return [child for child in body if etree.QName(child).localname == "p"]


REASONS = {
    # "numbering" left the taxonomy on 13 Nov 2026 (T12f): the
    # dangling-numPr indent suppression (R-05 par. 4.6 errata)
    # models the reference, the 121 frozen paragraphs match. A
    # numbered paragraph that diverges again falls through to the
    # other flags or to UNEXPLAINED - the guard fails loudly.
    "br-page": "hard page break (w:br type=page) mirrored as a space by the text "
    "extract",
    # "br-line" left the taxonomy on 14 Nov 2026 (T18b): a `w:br`
    # textWrapping closes the line and the next unit breaks at the
    # thread, the 11 frozen paragraphs match the golden. A hard line
    # break that diverges again falls through to the other flags or
    # to UNEXPLAINED - the guard fails loudly.
    # "hanging" and "first-line" left the taxonomy on 14 Nov 2026
    # (T18a): the first-line geometry lives in the breaking thread
    # now (first line owns its box), the 24+3 frozen paragraphs
    # match the golden. An indented paragraph that diverges again
    # falls through to the other flags or to UNEXPLAINED - the
    # guard fails loudly.
    "vert-align": "super/subscript runs (w:vertAlign) shaped at full size",
    # "title-tracking" left the taxonomy on 13 Nov 2026 (T12e): the
    # character tracking and kerning are modeled end to end now, the
    # 11 frozen paragraphs match the golden. A Title paragraph that
    # diverges again is UNEXPLAINED - the guard fails loudly.
    # "columns" left the taxonomy on 14 Nov 2026 (T22a): the
    # equal-width column grid is modeled end to end (R-15 first-wins
    # included), the 12 frozen paragraphs match the golden. A
    # two-column paragraph that diverges again is UNEXPLAINED - the
    # guard fails loudly.
}

# Flag priority (defensive: no multi-flag paragraph exists in the corpus).
FLAG_PRIORITY = [
    "br-page",
    "vert-align",
]

EXPECTED_TOTALS = {
    # "numbering": 121 - closed by T12f (13 Nov 2026), removed: the
    # dangling-numPr suppression models the reference indent.
    "br-page": 40,
    # "br-line": 11 - closed by T18b (14 Nov 2026), removed: the
    # textWrapping break closes the line.
    # "hanging": 24 / "first-line": 3 - closed by T18a (14 Nov
    # 2026), removed: the first-line geometry lives in the thread.
    "vert-align": 2,
    # "title-tracking": 11 - closed by T12e (13 Nov 2026), removed.
    # "columns": 12 - closed by T22a (14 Nov 2026), removed: the
    # equal-width column grid is modeled end to end; one vert-align
    # paragraph inside a two-column section closed with it (3 -> 2).
}
EXPECTED_NOT_COMPARABLE = 18
# 16 + 2 (T27c, 22 Nov 2026): the mirror golden now reads the OMML
# zones (R-16 Q5, pattern T22c), so the two math paragraphs of
# synthetic/sci-10 (48, 49) leave the aligned-with-zero-lines class
# and become honestly not-comparable - the stacked fragments of the
# reference's fraction never reconstruct the concatenated zone text.

# ---------------------------------------------------------------- read report
divergent = collections.defaultdict(dict)  # label -> {para: flags}
not_comparable = collections.defaultdict(set)  # label -> {para}
current = None
for line in REPORT.read_text(encoding="utf-8").splitlines():
    if line.startswith("D "):
        current = line.split()[1]
    elif line.startswith("  P ") and "divergent" in line:
        para = int(line.split()[1])
        flags = line[line.index("[") + 1 : line.index("]")].split(",")
        flags = [f for f in flags if f]
        divergent[current][para] = flags
    elif line.startswith("  U ") and "not comparable" in line:
        not_comparable[current].add(int(line.split()[1]))

print(
    f"report: {sum(len(v) for v in divergent.values())} divergent, "
    f"{sum(len(v) for v in not_comparable.values())} not comparable"
)

# ------------------------------------------------- XML evidence for flagless
cache = {}


def load(label):
    if label not in cache:
        tier, doc = label.split("/")
        path = CORPUS / tier / f"{doc}.docx"
        with zipfile.ZipFile(path) as archive:
            root = etree.fromstring(archive.read("word/document.xml"))
            styles = etree.fromstring(archive.read("word/styles.xml"))
        # style chain: styleId -> basedOn, rPr has spacing?
        style_info = {}
        for style in styles.iter(qn("w:style")):
            sid = style.get(qn("w:styleId"))
            based = style.find(qn("w:basedOn"))
            rpr = style.find(qn("w:rPr"))
            tracking = rpr is not None and rpr.find(qn("w:spacing")) is not None
            style_info[sid] = {
                "based": based.get(qn("w:val")) if based is not None else None,
                "tracking": tracking,
            }
        body = root.find(qn("w:body"))
        paragraphs = body_paragraphs(root)
        cache[label] = {
            "paragraphs": paragraphs,
            "style_info": style_info,
        }
    return cache[label]


# in_two_column() was removed on 14 Nov 2026 (T22a): the equal-width
# column grid is modeled end to end (R-15 first-wins included), the
# columns class left the taxonomy (see EXPECTED_TOTALS).

# style_chain_tracking() was removed on 13 Nov 2026 (T12e): the
# title-style tracking/kern paragraphs match the golden now, the
# class left the taxonomy (see EXPECTED_TOTALS).


# ----------------------------------------------------------------- classify
classified = collections.Counter()
rows = []  # (label, [(para, reason_key)])
unexplained = []
for label in sorted(divergent):
    per_doc = []
    for para, flags in sorted(divergent[label].items()):
        reason = None
        for flag in FLAG_PRIORITY:
            if flag in flags:
                reason = flag
                break
        if reason is None:
            # "title-tracking" closed by T12e (13 Nov 2026) and
            # "columns" by T22a (14 Nov 2026): both laws are modeled,
            # those paragraphs match the golden now. A flagless
            # paragraph that diverges again falls through to
            # UNEXPLAINED and the tool exits 1.
            unexplained.append((label, para, flags))
            continue
        classified[reason] += 1
        per_doc.append((para, reason))
    rows.append((label, per_doc))

print("classified:", dict(classified.most_common()))
if unexplained:
    print("UNEXPLAINED:")
    for label, para, flags in unexplained:
        print(f"  {label} p{para} flags={flags}")
    sys.exit(1)
if dict(classified) != EXPECTED_TOTALS:
    print(
        f"taxonomy mismatch:\n  measured   {dict(classified)}\n"
        f"  expected   {EXPECTED_TOTALS}"
    )
    sys.exit(1)
total_nc = sum(len(v) for v in not_comparable.values())
if total_nc != EXPECTED_NOT_COMPARABLE:
    print(f"not-comparable mismatch: {total_nc} != {EXPECTED_NOT_COMPARABLE}")
    sys.exit(1)

# ------------------------------------------------------------------ emit
TIER_ORDER = {"features": 0, "synthetic": 1, "laundered": 2, "stress": 3}
labels = sorted(
    set([label for label, _ in rows]) | set(not_comparable.keys()),
    key=lambda label: (TIER_ORDER[label.split("/")[0]], label.split("/")[1]),
)

const_names = {
    "br-page": "BR_PAGE",
    "vert-align": "VERT_ALIGN",
}

out = []
out.append(
    """// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The frozen expected classes of the T10 L3 corpus gate (R-14):
//! which paragraphs of each document the channel cannot compare,
//! and which comparable paragraphs break differently from the
//! golden, with the reason. The gate asserts the exact equality of
//! the measured and these frozen sets, both directions: a paragraph
//! that starts or stops diverging fails the gate, so no regression
//! and no improvement passes silently (Sacra 5).
//!
//! Frozen once from the first full run of
//! `crates/shaping/tests/corpus_lines.rs` (report
//! `testbench/reports/lines-l3.txt`, 10 Nov 2026); regenerating is a
//! deliberate act justified in the TDD report. Every reason is
//! backed by the structural flags of the report or by the session
//! evidence (TMP probes): a documented lacuna of the breaking slice
//! (vertAlign; the numbering, tracking/kerning, first-line,
//! hard-line-break and multi-column lacunas closed with
//! T12f/T12e/T18a/T18b/T22a) or
//! a mirror limit of the text extract
//! (hard page breaks as spaces)."""
)

for key, name in const_names.items():
    out.append(f'const R_{name}: &str = "{REASONS[key]}";')
out.append("")

out.append("/// The expected classes of one document.")
out.append("pub struct ExpectedDoc {")
out.append("    pub tier: &'static str,")
out.append("    pub id: &'static str,")
out.append("    /// Paragraphs the channel cannot reconstruct (`U` in the golden")
out.append("    /// artifact): the set must equal the artifact's, so the frozen")
out.append("    /// measurement and the frozen expectations describe the same")
out.append("    /// alignment.")
out.append("    pub not_comparable: &'static [usize],")
out.append("    /// Comparable paragraphs whose `Line::text` sequence diverges")
out.append("    /// from the golden, with the frozen reason.")
out.append("    pub divergent: &'static [(usize, &'static str)],")
out.append("}")
out.append("")
out.append("/// The frozen expectations, one entry per document that has any;")
out.append("/// a document without an entry defaults to nothing divergent and")
out.append("/// nothing not comparable.")
out.append("pub const EXPECTED: &[ExpectedDoc] = &[")

for label in labels:
    tier, doc = label.split("/")
    nc = sorted(not_comparable.get(label, set()))
    div = []
    for label2, per_doc in rows:
        if label2 == label:
            div = per_doc
            break
    nc_repr = ", ".join(str(i) for i in nc)
    out.append("    ExpectedDoc {")
    out.append(f'        tier: "{tier}",')
    out.append(f'        id: "{doc}",')
    out.append(f"        not_comparable: &[{nc_repr}],")
    if div:
        out.append("        divergent: &[")
        for para, reason in div:
            out.append(f"            ({para}, R_{const_names[reason]}),")
        out.append("        ],")
    else:
        out.append("        divergent: &[],")
    out.append("    },")
out.append("];")
out.append("")

FIXTURE.write_text("\n".join(out), encoding="utf-8")
print(f"written: {FIXTURE}")
print(
    f"entries: {len(labels)} docs, "
    f"{sum(len(d) for _, d in rows)} divergent, {total_nc} not comparable"
)
print("next step (mandatory): cargo fmt -p shaping")
