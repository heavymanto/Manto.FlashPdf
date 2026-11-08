# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""verify_laundered: bench-side verification of the Word-laundered tier.

Reads the generated originals (SAMPLES/DOCX + manifest.json), the laundered
copies (SAMPLES/DOCX-LAVATI + launder-log.json) and, for every file,
re-checks INDEPENDENTLY on the bench what launder.ps1 claims:

  * the file exists, is a valid zip and all its XML parts are well-formed
  * its bytes differ from the original (it was really re-saved by Word)
  * the laundering edit happened: anchor word gone, replacement present
  * every marker survived untouched
  * the structure is intact at the tier assertion scale
    (paragraph / table / cell - never runs): body paragraphs, tables in
    document order with rows / grid columns / cell count, images, text
    boxes, hyperlinks, list paragraphs, tab stops, breaks, sections (page
    size and columns), footnotes / endnotes / comments, and fields
    (fldSimple OR fldChar form) summed over body, headers and footers

Dialect artifacts that Word is EXPECTED to rewrite are deliberately NOT
asserted: rsids, proofErr, bookmarks, lastRenderedPageBreak, numId
renumbering, fldSimple -> fldChar conversion, VML -> AlternateContent
wrapping. They are reported as information instead.

One declared Word normalization IS allowed and recorded per file
("trailing_paragraph_after_table", discovered 8 Nov 2026 on the first
laundering round): when the generated document ends with a table,
Word re-saves it with one extra EMPTY paragraph after that table
(Word always maintains a paragraph after a trailing table; the
python-docx generator does not emit it). It is accepted only when the
paragraph delta is exactly +1, the original's last block is a table and
the laundered file's last block is an empty paragraph.

On success writes manifest-laundered.json next to the laundered files
(decision 13.2-22: origin, Word version, machine, frozen hashes).
"""
import argparse
import hashlib
import json
import re
import sys
import zipfile
from pathlib import Path

from lxml import etree

from docx.oxml.ns import qn

MARKER_RE = re.compile(r"\[(?:S|T|L|I)\d+\]")
MC_IGNORABLE = "{http://schemas.openxmlformats.org/markup-compatibility/2006}Ignorable"

ROOT = Path(__file__).resolve().parents[3]
LAUNDERED_DEFAULT = ROOT / "SAMPLES" / "DOCX-LAVATI"


def _sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _local(el) -> str:
    return etree.QName(el).localname


def _text_of(doc) -> str:
    return "".join(t.text or "" for t in doc.iter(qn("w:t")))


def _notes_count(z, part):
    root = etree.fromstring(z.read(part))
    return sum(1 for e in root
               if _local(e) in ("footnote", "endnote")
               and e.get(qn("w:type")) is None)


def _fields_count(z, parts):
    n = 0
    for name in parts:
        root = etree.fromstring(z.read(name))
        n += len(root.findall(".//" + qn("w:fldSimple")))
        n += sum(1 for fc in root.iter(qn("w:fldChar"))
                 if fc.get(qn("w:fldCharType")) == "begin")
    return n


def _app_core(z):
    """Informational: app.xml producer fields and core.xml title."""
    out = {"application": "", "app_version": ""}
    if "docProps/app.xml" in z.namelist():
        root = etree.fromstring(z.read("docProps/app.xml"))
        for el in root:
            if _local(el) == "Application":
                out["application"] = el.text or ""
            elif _local(el) == "AppVersion":
                out["app_version"] = el.text or ""
    if "docProps/core.xml" in z.namelist():
        root = etree.fromstring(z.read("docProps/core.xml"))
        for el in root.iter():
            if _local(el) == "title":
                out["title"] = el.text or ""
    return out


def profile(path: Path):
    """Dialect-agnostic structural profile of one docx file."""
    z = zipfile.ZipFile(path)
    names = z.namelist()
    doc = etree.fromstring(z.read("word/document.xml"))
    body = doc.find(qn("w:body"))

    body_paras = [p for p in body.findall(qn("w:p"))]
    body_paragraphs = sum(
        1 for p in body_paras
        if not (p.find(qn("w:pPr")) is not None
                and p.find(qn("w:pPr")).find(qn("w:sectPr")) is not None))

    tables = []
    for tbl in doc.iter(qn("w:tbl")):
        rows = tbl.findall(qn("w:tr"))
        grid = tbl.find(qn("w:tblGrid"))
        tables.append([
            len(rows),
            len(grid.findall(qn("w:gridCol"))) if grid is not None else 0,
            sum(len(tr.findall(qn("w:tc"))) for tr in rows),
        ])

    sections = []
    for sp in doc.iter(qn("w:sectPr")):
        pg = sp.find(qn("w:pgSz"))
        cols = sp.find(qn("w:cols"))
        sections.append([
            pg.get(qn("w:w")), pg.get(qn("w:h")),
            int(cols.get(qn("w:num"), "1")) if cols is not None else 1,
        ])

    brs = list(doc.iter(qn("w:br")))
    headers = sorted(n for n in names if n.startswith("word/header"))
    footers = sorted(n for n in names if n.startswith("word/footer"))

    text = _text_of(doc)

    # Trailing-block shape: used to model the Word normalization that adds
    # an empty paragraph after a trailing table (see module docstring).
    blocks = [el for el in body
              if el.tag in (qn("w:p"), qn("w:tbl"))]
    ends_with_table = bool(blocks) and blocks[-1].tag == qn("w:tbl")
    trailing_empty_paragraph = (
        not ends_with_table and bool(blocks)
        and blocks[-1].tag == qn("w:p")
        and not "".join(blocks[-1].itertext()).strip()
        and blocks[-1].find(".//" + qn("w:drawing")) is None)

    prof = {
        "body_paragraphs": body_paragraphs,
        "ends_with_table": ends_with_table,
        "trailing_empty_paragraph": trailing_empty_paragraph,
        "tables": tables,
        "sections": sections,
        "images": len(list(doc.iter(qn("a:blip")))),
        "textboxes": len(list(doc.iter(qn("w:txbxContent")))),
        "hyperlinks": len(list(doc.iter(qn("w:hyperlink")))),
        "list_paragraphs": len(list(doc.iter(qn("w:numPr")))),
        "tabs_paragraphs": len(list(doc.iter(qn("w:tabs")))),
        "page_breaks": sum(1 for b in brs if b.get(qn("w:type")) == "page"),
        "line_breaks": sum(1 for b in brs
                           if b.get(qn("w:type")) in (None, "textWrapping")),
        "footnotes": (_notes_count(z, "word/footnotes.xml")
                      if "word/footnotes.xml" in names else 0),
        "endnotes": (_notes_count(z, "word/endnotes.xml")
                     if "word/endnotes.xml" in names else 0),
        "comments": (len(etree.fromstring(z.read("word/comments.xml"))
                         .findall(qn("w:comment")))
                     if "word/comments.xml" in names else 0)
        + len(list(doc.iter(qn("w:commentRangeStart")))),
        "fields": _fields_count(z, ["word/document.xml"] + headers + footers),
        "markers": sorted(MARKER_RE.findall(text)),
    }

    # Informational only: dialect artifacts Word is expected to rewrite.
    paras = list(doc.iter(qn("w:p")))
    prof["info"] = {
        "application": "",  # filled by caller via _app_core
        "header_parts": len(headers),
        "footer_parts": len(footers),
        "anchored_shapes": len(list(doc.iter(qn("wp:anchor")))),
        "inline_shapes": len(list(doc.iter(qn("wp:inline")))),
        "media_parts": len([n for n in names if n.startswith("word/media/")]),
        "rsid_paragraphs": sum(1 for p in paras if p.get(qn("w:rsidR"))),
        "mc_ignorable": doc.get(MC_IGNORABLE) is not None,
    }
    info = _app_core(z)
    prof["info"]["application"] = info.get("application", "")
    prof["info"]["app_version"] = info.get("app_version", "")
    prof["title"] = info.get("title", "")
    return prof


def _diff(prof_a, prof_b):
    """Human-readable list of asserted-metric differences (a vs b)."""
    out = []
    for key in ("body_paragraphs", "images", "textboxes", "hyperlinks",
                "list_paragraphs", "tabs_paragraphs", "page_breaks",
                "line_breaks", "footnotes", "endnotes", "comments",
                "fields"):
        if prof_a[key] != prof_b[key]:
            out.append(f"{key}: {prof_a[key]} -> {prof_b[key]}")
    for key in ("tables", "sections", "markers"):
        if prof_a[key] != prof_b[key]:
            out.append(f"{key}: {prof_a[key]} != {prof_b[key]}")
    return out


def count_word(text: str, word: str) -> int:
    return len(re.findall(r"\b" + re.escape(word) + r"\b", text))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--originals", type=Path, default=None,
                    help="folder with the generated docx + manifest.json")
    ap.add_argument("--laundered", type=Path, default=LAUNDERED_DEFAULT,
                    help="folder with the laundered docx + launder-log.json")
    args = ap.parse_args(argv)
    laundered = args.laundered
    originals = args.originals or (laundered.parent / "DOCX")

    manifest_path = originals / "manifest.json"
    log_path = laundered / "launder-log.json"
    for p in (manifest_path, log_path):
        if not p.exists():
            print(f"ERROR: missing {p}")
            return 2
    # PowerShell 5.1 writes UTF-8 with BOM: utf-8-sig reads both forms.
    manifest = json.loads(manifest_path.read_text(encoding="utf-8-sig"))
    log = json.loads(log_path.read_text(encoding="utf-8-sig"))

    log_by_id = {e["id"]: e for e in log.get("files", [])}
    log_bad = [e["id"] for e in log.get("files", []) if e.get("status") != "ok"]
    if log_bad:
        print(f"ERROR: launder-log.json reports non-ok files: {log_bad}")
        return 2

    errors = []
    entries = []
    for f in manifest["files"]:
        fid = f["id"]
        edit = f["ground_truth"].get("edit") or {}
        src = originals / f"{fid}.docx"
        dst = laundered / f"{fid}.docx"
        file_errors = []

        if not dst.exists():
            errors.append(f"{fid}: laundered file missing")
            continue
        if _sha256(src) == _sha256(dst):
            file_errors.append("bytes identical to original: not re-saved")

        try:
            prof_src = profile(src)
            prof_dst = profile(dst)
        except zipfile.BadZipFile as e:
            errors.append(f"{fid}: bad zip: {e}")
            continue
        except etree.XMLSyntaxError as e:
            errors.append(f"{fid}: malformed XML: {e}")
            continue

        # laundering edit: exactly one anchor before, none after, replaced
        text_src = _text_of(etree.fromstring(
            zipfile.ZipFile(src).read("word/document.xml")))
        text_dst = _text_of(etree.fromstring(
            zipfile.ZipFile(dst).read("word/document.xml")))
        find, replace = edit.get("find"), edit.get("replace")
        if find and replace:
            if count_word(text_src, find) != 1:
                file_errors.append(f"original anchor count != 1")
            if count_word(text_dst, find) != 0:
                file_errors.append(f"anchor '{find}' still present")
            if count_word(text_dst, replace) < 1:
                file_errors.append(f"replacement '{replace}' missing")
        else:
            file_errors.append("no edit declared in parent manifest")

        # structure at the tier assertion scale, with the one declared
        # Word normalization (trailing empty paragraph after trailing table)
        norms = []
        prof_cmp = prof_dst
        if (prof_dst["body_paragraphs"] - prof_src["body_paragraphs"] == 1
                and prof_src["ends_with_table"]
                and prof_dst["trailing_empty_paragraph"]):
            norms.append("trailing_paragraph_after_table")
            prof_cmp = dict(prof_dst)
            prof_cmp["body_paragraphs"] -= 1
        file_errors += _diff(prof_src, prof_cmp)
        if prof_src["title"] != prof_dst["title"]:
            file_errors.append(f"title changed: {prof_src['title']!r}")

        if fid not in log_by_id:
            file_errors.append("missing from launder-log.json")

        status = "ok" if not file_errors else "fail"
        for e in file_errors:
            errors.append(f"{fid}: {e}")
        print(f"  {fid:8s} {status:4s}  par={prof_dst['body_paragraphs']:3d} "
              f"tbl={len(prof_dst['tables'])} img={prof_dst['images']} "
              f"fn={prof_dst['footnotes']} en={prof_dst['endnotes']} "
              f"cm={prof_dst['comments']} fld={prof_dst['fields']} "
              f"{'+trailingP ' if norms else ''}"
              f"[{prof_dst['info']['application']}]")
        entries.append({
            "id": fid,
            "origin": "word-laundered",
            "genre": f["genre"],
            "grade": f["grade"],
            "expected_class": f["expected_class"],
            "tags": f["tags"],
            "edit": {"find": find, "replace": replace},
            "word_normalizations": norms,
            "sha256": _sha256(dst),
            "structure": {k: v for k, v in prof_dst.items()
                          if k not in ("info",)},
            "word_dialect_info": prof_dst["info"],
            "status": status,
        })

    print()
    if errors:
        print(f"VERIFY FAILED ({len(errors)} problems):")
        for e in errors:
            print("  " + e)
        return 1

    out_manifest = {
        "tier": "word-laundered",
        "origin": "word-laundered",
        "assertion_scale": "paragraph/table/cell (never run)",
        "parent": {
            "manifest": str(manifest_path),
            "manifest_sha256": _sha256(manifest_path),
            "generator": manifest["generator"],
        },
        "laundering": {
            "script": "GIT/tools/gen-corpus/launder.ps1",
            "machine": log.get("machine"),
            "user": log.get("user"),
            "os": log.get("os"),
            "word": log.get("word"),
            "started": log.get("started"),
            "finished": log.get("finished"),
            "log_sha256": _sha256(log_path),
        },
        "files": entries,
    }
    out_path = laundered / "manifest-laundered.json"
    out_path.write_text(json.dumps(out_manifest, indent=2, ensure_ascii=False),
                        encoding="utf-8")
    print(f"VERIFY OK: {len(entries)} laundered files consistent with the "
          f"generated tier at paragraph/table/cell scale")
    print(f"manifest written: {out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
