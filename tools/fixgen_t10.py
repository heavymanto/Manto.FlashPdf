# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Generate the T10 L2 golden fixtures (I-05, rules R-03/R-14).

The three sample paragraphs decided with the reviewer on 2026-11-10
(plan T10, I-05 "Verifica"):
- synthetic/mkt-01 p4  - plain, single run, space breaks only;
- synthetic/mkt-06 p20 - two hyphenated URLs, the golden divides
                         after the hyphen (threshold R-03 par. 4.3);
- synthetic/tec-06 p22 - three hyphens, space breaks, different
                         margins (narrower thread).

Their golden line breaks are extracted from the testbench references
with `pdftotext -layout` (the L2 measurement channel, R-14) and
frozen into `lines.rs` as a generated Rust module. The frozen lines
are normalized on the golden side only (collapse whitespace, strip
the spaces poppler leaves before punctuation, R-13 par. 4.1); a
hyphen division keeps its hyphen at the end of the line, exactly
like `Line::text` (I-05).

`para_index` counts the top-level body paragraphs of the section
(children of w:body, table content excluded), the same count the
gate does over `Block::Paragraph`.

Fixtures are generated ONCE and committed (plan T10): the gate
compares `Line::text` against them, never against a live pdftotext
run. Re-generating is a deliberate act (Sacra 5) and must be
justified in the TDD report.

Usage (from the repo root or anywhere; paths are resolved from the
repo layout):  python tools/fixgen_t10.py
"""

from __future__ import annotations

import json
import pathlib
import re
import subprocess
import sys
import zipfile

from lxml import etree

# (tier, doc id, body-paragraph index) - see the module docstring.
SAMPLES: list[tuple[str, str, int]] = [
    ("synthetic", "mkt-01", 4),
    ("synthetic", "mkt-06", 20),
    ("synthetic", "tec-06", 22),
]

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
TESTBENCH = REPO_ROOT.parent / "testbench"
FIXTURES = REPO_ROOT / "crates" / "shaping" / "tests" / "fixtures" / "t10"

W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"


def qn(tag: str) -> str:
    return f"{{{W}}}{tag.split(':')[-1]}"


def localname(element) -> str:  # noqa: ANN001 - lxml element
    return etree.QName(element).localname


def pdftotext_path() -> pathlib.Path:
    manifest = json.loads((TESTBENCH / "manifest-ambiente.json").read_text("utf-8"))
    return pathlib.Path(manifest["poppler"]["pdftotext"])


def body_paragraph_text(docx: pathlib.Path, para_index: int) -> str:
    """Text of a top-level body paragraph (hyperlink runs included,
    R-13 par. 5), the same slice the gate shapes."""
    with zipfile.ZipFile(docx) as archive:
        root = etree.fromstring(archive.read("word/document.xml"))
    body = root.find(qn("w:body"))
    paragraphs = [child for child in body if localname(child) == "p"]
    paragraph = paragraphs[para_index]
    return "".join(t.text or "" for t in paragraph.iter(qn("w:t")))


def normalize(text: str) -> str:
    return re.sub(r"\s+", " ", text).strip()


def strip_spaces_before_punct(text: str) -> str:
    """Golden-side cleanup only (R-13 par. 4.1): poppler leaves a
    space before punctuation where the document has none."""
    return re.sub(r" ([.;,:!?])", r"\1", text)


def golden_lines(pdftotext: pathlib.Path, pdf: pathlib.Path) -> list[str]:
    """Normalized non-empty lines of `pdftotext -layout`, golden-side
    cleanup applied. Page boundaries are irrelevant here (L2 compares
    line breaks, R-14)."""
    run = subprocess.run(
        [str(pdftotext), "-layout", str(pdf), "-"],
        check=True,
        capture_output=True,
    )
    text = run.stdout.decode("utf-8")
    lines = []
    for page in text.split("\f"):
        for line in page.splitlines():
            normalized = strip_spaces_before_punct(normalize(line))
            if normalized:
                lines.append(normalized)
    return lines


def match_paragraph(
    lines: list[str], paragraph_clean: str
) -> list[str] | None:
    """Find the contiguous line run that reconstructs the paragraph:
    joining the lines with spaces and collapsing the '- ' of a
    hyphen division (the golden keeps the hyphen at line end, as
    `Line::text` does) must yield the paragraph text."""
    for start in range(len(lines)):
        for end in range(start, len(lines)):
            joined = " ".join(lines[start : end + 1])
            collapsed = joined.replace("- ", "-")
            if collapsed == paragraph_clean:
                return lines[start : end + 1]
            if len(collapsed) >= len(paragraph_clean) + 80:
                break
    return None


def rust_str(value: str) -> str:
    """Render a Python string as a Rust string literal."""
    escaped = value.replace("\\", "\\\\").replace('"', '\\"')
    return f'"{escaped}"'


def main() -> int:
    pdftotext = pdftotext_path()
    if not pdftotext.is_file():
        raise SystemExit(f"pdftotext not found: {pdftotext}")
    FIXTURES.mkdir(parents=True, exist_ok=True)

    entries: list[dict] = []
    for tier, doc_id, para_index in SAMPLES:
        docx = TESTBENCH / "corpus" / tier / f"{doc_id}.docx"
        pdf = TESTBENCH / "refs" / tier / f"{doc_id}.pdf"
        if not docx.is_file():
            raise SystemExit(f"missing corpus document: {docx}")
        if not pdf.is_file():
            raise SystemExit(f"missing reference: {pdf}")

        raw_text = body_paragraph_text(docx, para_index)
        paragraph_clean = strip_spaces_before_punct(normalize(raw_text))
        lines = golden_lines(pdftotext, pdf)
        matched = match_paragraph(lines, paragraph_clean)
        if matched is None:
            raise SystemExit(
                f"{tier}/{doc_id} p{para_index}: no golden line run "
                "reconstructs the paragraph"
            )
        entries.append(
            {
                "tier": tier,
                "id": doc_id,
                "para_index": para_index,
                "lines": matched,
            }
        )

    out = [
        "// This Source Code Form is subject to the terms of the Mozilla Public",
        "// License, v. 2.0. If a copy of the MPL was not distributed with this",
        "// file, You can obtain one at http://mozilla.org/MPL/2.0/.",
        "",
        "//! GENERATED by `tools/fixgen_t10.py` (T10): do not edit by hand.",
        "//! The golden line breaks of the three L2 sample paragraphs (I-05",
        "//! par. Verifica): extracted from the references with `pdftotext",
        "//! -layout`, normalized golden-side only (whitespace collapsed,",
        "//! spaces before punctuation stripped, R-13 par. 4.1). A hyphen",
        "//! division keeps its hyphen at the end of the line, like",
        "//! `Line::text`. Regenerating the fixtures is a deliberate act",
        "//! (Sacra 5), recorded in the report.",
        "",
        "pub struct SampleEntry {",
        "    pub tier: &'static str,",
        "    pub id: &'static str,",
        "    /// Index among the top-level body paragraphs of the section",
        "    /// (children of `w:body`, tables excluded), as counted over",
        "    /// `Block::Paragraph` by the gate.",
        "    pub para_index: usize,",
        "    /// Golden line breaks: `Line::text` compared one by one.",
        "    pub expected_lines: &'static [&'static str],",
        "}",
        "",
        "pub const SAMPLES: &[SampleEntry] = &[",
    ]
    for entry in entries:
        out.append("    SampleEntry {")
        out.append(f"        tier: {rust_str(entry['tier'])},")
        out.append(f"        id: {rust_str(entry['id'])},")
        out.append(f"        para_index: {entry['para_index']},")
        out.append("        expected_lines: &[")
        for line in entry["lines"]:
            out.append(f"            {rust_str(line)},")
        out.append("        ],")
        out.append("    },")
    out += ["];", ""]
    (FIXTURES / "lines.rs").write_text(
        "\n".join(out), encoding="utf-8", newline="\n"
    )

    for entry in entries:
        print(
            f"{entry['tier']}/{entry['id']:<8} p{entry['para_index']:<3} "
            f"lines={len(entry['lines'])}"
        )
        for line in entry["lines"]:
            print(f"    | {line}")
    print(f"\n{len(entries)} fixtures written to {FIXTURES}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
