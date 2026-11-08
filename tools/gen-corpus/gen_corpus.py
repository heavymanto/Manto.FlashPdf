# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""gen-corpus: deterministic generator of the MRP synthetic corpus.

Usage:
    python gen_corpus.py [--tier synthetic|features|stress]
                         [--out <dir>] [--seed 20261108]
                         [--genres com,sci,tec,leg,mkt] [--grades 1,2,...]
                         [--verify] [--protocol] [--check-determinism]
    python gen_corpus.py --verify-only <dir>

Tiers (plan decision 13.2-19, T04):
    synthetic  50 ladder documents, 5 genres x 10 grades (default out:
               testbench/corpus/synthetic);
    features   15 documents f-01..f-15, one isolated feature each
               (default out: testbench/corpus/features);
    stress     3 volume vehicles com-long/sci-long/tec-long = ladder
               grade 6 + ~1250 neutral prose paragraphs (>= 100 pages
               each, plan 4.1) (default out:
               testbench/corpus/stress).

The word-laundered canary tier is NOT generated here: it is promoted
from the frozen SAMPLES tier by promote_laundered.py (decision
13.2-22), which verifies the parent lineage first.

Default output root: <project root>/testbench/corpus/<tier>.
"""
import argparse
import hashlib
import json
import re
import sys
import zipfile
from pathlib import Path

from lxml import etree

import docx
from docx.oxml.ns import qn

from scenarios import GENRE_NAMES, FEATURES, build, build_feature

GENRES = ["com", "sci", "tec", "leg", "mkt"]
GRADES = list(range(1, 11))
SEED = 20261108
VERSION = "1.1.0"
MARKER_RE = re.compile(r"\[(?:S|T|L|I)\d+\]")

TIERS = ("synthetic", "features", "stress")
STRESS_GENRES = ("com", "sci", "tec")
STRESS_GRADE = 6
# Volume target (plan 4.1): >= 100 pages per document. The grade-6
# vehicles measured up to ~12.2 paragraphs/page on the bench (the
# densest, tec-long), so 1250 extra paragraphs put every vehicle at
# ~1278+ body paragraphs ~= 100+ pages. Guarded by
# test_stress_volume_targets_100_pages.
STRESS_EXTRA_PROSE = 1250

PROJECT_ROOT = Path(__file__).resolve().parents[3]
DEFAULT_OUT = PROJECT_ROOT / "testbench" / "corpus"


def generate(out_dir: Path, seed: int, tier: str = "synthetic",
             genres=None, grades=None, protocol: bool = False,
             verify: bool = False):
    """Generate one corpus tier into out_dir; returns an exit code."""
    if genres is None:
        genres = list(GENRES)
    if grades is None:
        grades = list(GRADES)
    if tier not in TIERS:
        raise ValueError(f"unknown tier {tier!r} (known: {TIERS})")
    if tier != "synthetic" and (genres != GENRES or grades != GRADES):
        raise ValueError("--genres/--grades select files in the "
                         "synthetic tier only")
    out_dir.mkdir(parents=True, exist_ok=True)
    entries = []

    def record(ctx, fid, genre_name, tags, expected, grade=None,
               feature=None):
        path = out_dir / f"{fid}.docx"
        sha = ctx.save(path)
        entry = {
            "id": fid,
            "genre": genre_name,
            "origin": "generated",
            "expected_class": expected,
            "tags": tags,
            "quirks": bool(ctx.ground["quirks"]),
            "ground_truth": ctx.ground,
            "sha256": sha,
        }
        if grade is not None:
            entry["grade"] = grade
        if feature is not None:
            entry["feature"] = feature
        print(f"  {fid}.docx  {expected:11s}  {len(tags):2d} tag  "
              f"{ctx.ground['body_paragraphs']:3d} par  "
              f"{len(ctx.ground['tables'])} tbl")
        return entry

    if tier == "synthetic":
        for genre in genres:
            for grade in grades:
                fid = f"{genre}-{grade:02d}"
                ctx, tags, expected = build(genre, grade, seed)
                entries.append(record(ctx, fid, GENRE_NAMES[genre], tags,
                                      expected, grade=grade))
    elif tier == "features":
        for fid in sorted(FEATURES):
            ctx, tags, expected = build_feature(fid, seed)
            entries.append(record(ctx, fid, GENRE_NAMES["tec"], tags,
                                  expected, feature=fid))
    else:  # stress
        for genre in STRESS_GENRES:
            fid = f"{genre}-long"
            ctx, tags, expected = build(genre, STRESS_GRADE, seed,
                                        extra_prose=STRESS_EXTRA_PROSE)
            entries.append(record(ctx, fid, GENRE_NAMES[genre], tags,
                                  expected, grade=STRESS_GRADE))

    manifest = {
        "generator": {
            "name": "gen-corpus",
            "version": VERSION,
            "seed": seed,
            "date": "2026-11-08",
            "python_docx": docx.__version__,
            "approach": "python-docx + raw XML injection (plan decision 13.2-19)",
        },
        "tier": tier,
        "files": entries,
    }
    (out_dir / "manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False), encoding="utf-8")
    if protocol and tier == "synthetic":
        write_protocol(out_dir, manifest)
    ok = True
    if verify:
        ok = verify_out(out_dir, manifest)
    print(f"\n{len(entries)} files -> {out_dir}")
    return 0 if ok else 1


def write_protocol(out_dir: Path, manifest):
    lines = [
        "# Protocollo di lavatura Word (decisione §13.2-22 del piano TDD)",
        "",
        "I file di questa cartella sono i **synthetic originali** generati da",
        "`GIT\\tools\\gen-corpus\\gen_corpus.py` (deterministici, hash nel manifest).",
        "",
        "## Cosa fare sul PC con Word",
        "",
        "1. Copia tutta la cartella sul PC con Word installato.",
        "2. Per ogni file della tabella: apri il file, sostituisci la parola",
        "   indicata (Ctrl+H, sostituisci tutto: la parola compare una sola volta,",
        "   nel paragrafo con il marcatore indicato) e **salva** (Ctrl+S, stesso",
        "   nome, stesso formato .docx). Non usare «Salva con nome».",
        "3. Riporta qui i file salvati in una nuova cartella (es. `DOCX-LAVATI`):",
        "   gli originali devono restare intatti perché sono la tier synthetic.",
        "4. Segnala la **versione di Word** usata e il nome della macchina:",
        "   finiscono nel manifest della tier laundered.",
        "",
        "Se Word mostra un avviso di contenuto illeggibile o di ripristino su un",
        "file, **non salvarlo**: annota il nome del file e riportalo — è un dato",
        "importante sul generatore.",
        "",
        "## Opzione automatizzata (richiede Word su questa macchina)",
        "",
        "Il repo fornisce `GIT\\tools\\gen-corpus\\launder.ps1` (PowerShell 5.1,",
        "automazione COM di **Word vero**: apre, sostituisce, salva — l'XML",
        "risultante è autentico esattamente come nella via manuale):",
        "",
        "1. Copia `launder.ps1` nella stessa cartella dei .docx e di `manifest.json`.",
        "2. Esegui: `powershell -ExecutionPolicy Bypass -File .\\launder.ps1`",
        "3. I file lavati finiscono in `..\\DOCX-LAVATI` insieme a `launder-log.json`",
        "   (macchina, versione di Word, esito per file): riporta la cartella",
        "   completa, nient'altro.",
        "",
        "Lo script lavora su **copie** (gli originali restano intatti), verifica",
        "che l'ancora compaia una sola volta prima di sostituire e che la",
        "sostituzione sia avvenuta prima di salvare; se un file fallisce non",
        "viene salvato e resta segnalato nel log e a schermo. `-DryRun` mostra il",
        "piano senza aprire Word; `-Only com-01,sci-01` limita ai file indicati.",
        "Prerequisito: Word installato, attivato e avviato almeno una volta.",
        "",
        "## Modifiche scriptate per file",
        "",
        "| File | Paragrafo (marcatore) | Cerca | Sostituisci con |",
        "|------|----------------------|-------|------------------|",
    ]
    for f in manifest["files"]:
        edit = f["ground_truth"].get("edit")
        if not edit:
            lines.append(f"| {f['id']} | — | — | — |")
            continue
        lines.append(f"| {f['id']} | {edit['marker']} | {edit['find']} | {edit['replace']} |")
    lines += [
        "",
        "Dopo la sostituzione il paragrafo resta valido: il ground truth della",
        "tier laundered si asserisce a livello paragrafo/tabella/cella, non run.",
    ]
    (out_dir / "PROTOCOLLO-LAVATURA.md").write_text("\n".join(lines), encoding="utf-8")


# --------------------------------------------------------------------- verify
def _parse(zf, name):
    return etree.fromstring(zf.read(name))


def _count(el, xpath):
    return len(el.findall(xpath))


REQUIRED_META = ("id", "genre", "origin", "expected_class", "tags",
                 "ground_truth", "sha256")
VALID_CLASSES = ("identico", "accettabile", "diverso")


def verify_out(out_dir: Path, manifest):
    errors = []
    for i, f in enumerate(manifest["files"]):
        fid = f.get("id") or f"<entry {i}>"
        # T04: metadata is mandatory for every corpus file (plan 6:
        # tags serve the gating; the assertions count on the manifest).
        missing = [k for k in REQUIRED_META if not f.get(k)]
        if missing:
            errors.append(f"{fid}: missing or empty metadata: {missing}")
        if f.get("expected_class") not in VALID_CLASSES and f.get(
                "expected_class"):
            errors.append(f"{fid}: invalid expected_class "
                          f"{f['expected_class']!r}")
        if not isinstance(f.get("tags"), list) or not all(
                isinstance(t, str) and t for t in f.get("tags", [])):
            errors.append(f"{fid}: tags must be a non-empty list of "
                          f"non-empty strings")
        if f.get("origin") == "word-laundered":
            for extra in ("source_sha256", "word_version", "machine"):
                if not f.get(extra):
                    errors.append(f"{fid}: laundered entry missing "
                                  f"{extra} (plan decision 13.2-22)")
        path = out_dir / f"{fid}.docx"
        if not path.exists():
            errors.append(f"{fid}: file missing")
            continue
        if hashlib.sha256(path.read_bytes()).hexdigest() != f["sha256"]:
            errors.append(f"{fid}: sha256 mismatch")
        if not isinstance(f.get("ground_truth"), dict):
            continue
        z = zipfile.ZipFile(path)
        names = z.namelist()
        if len(names) != len(set(names)):
            errors.append(f"{fid}: duplicate zip entries")
        for name in names:
            if name.endswith((".xml", ".rels")):
                try:
                    etree.fromstring(z.read(name))
                except etree.XMLSyntaxError as e:
                    errors.append(f"{fid}: malformed {name}: {e}")
        g = f["ground_truth"]
        doc = _parse(z, "word/document.xml")
        body = doc.find(qn("w:body"))

        def chk(label, got, want):
            if got != want:
                errors.append(f"{fid}: {label} got {got}, want {want}")

        n_bp = sum(
            1 for p in body.findall(qn("w:p"))
            if not (p.find(qn("w:pPr")) is not None
                    and p.find(qn("w:pPr")).find(qn("w:sectPr")) is not None))
        chk("body_paragraphs", n_bp, g["body_paragraphs"])

        want_tables = len(g["tables"]) + sum(t.get("nested_tables", 0) for t in g["tables"])
        chk("tables", _count(doc, ".//" + qn("w:tbl")), want_tables)
        chk("images", _count(doc, ".//" + qn("w:drawing")), len(g["images"]))
        chk("hyperlinks", _count(doc, ".//" + qn("w:hyperlink")), len(g["hyperlinks"]))
        chk("numPr", _count(doc, ".//" + qn("w:numPr")), g["list_paragraphs"])
        chk("tabs", _count(doc, ".//" + qn("w:pPr") + "/" + qn("w:tabs")),
            g["tabs_paragraphs"])
        brs = doc.findall(".//" + qn("w:br"))
        chk("page_breaks", sum(1 for b in brs if b.get(qn("w:type")) == "page"),
            g["page_breaks"])
        chk("line_breaks", sum(1 for b in brs if b.get(qn("w:type")) is None),
            g["line_breaks"])

        for level, want in g["headings"].items():
            chk(f"headings{level}",
                _count(doc, ".//" + qn("w:pStyle")
                       + "[@%s='Heading%s']" % (qn("w:val"), level)),
                want)

        headers = [n for n in names if n.startswith("word/header")]
        footers = [n for n in names if n.startswith("word/footer")]
        chk("header_parts", len(headers), g["headers"])
        chk("footer_parts", len(footers), g["footers"])

        sectprs = doc.findall(".//" + qn("w:sectPr"))
        chk("sections", len(sectprs), len(g["sections"]))
        for sp, want in zip(sectprs, g["sections"]):
            pgsz = sp.find(qn("w:pgSz"))
            chk("sect_w", pgsz.get(qn("w:w")), str(want["page_w_twips"]))
            chk("sect_h", pgsz.get(qn("w:h")), str(want["page_h_twips"]))
            cols = sp.find(qn("w:cols"))
            got_cols = int(cols.get(qn("w:num"), "1")) if cols is not None else 1
            chk("sect_cols", got_cols, want["columns"])

        text = "".join(t.text or "" for t in doc.iter(qn("w:t")))
        found = set(MARKER_RE.findall(text))
        want_markers = set(g["markers"])
        if found != want_markers:
            errors.append(f"{fid}: markers got {sorted(found)}, want {sorted(want_markers)}")

        if g["footnotes"]:
            fn = _parse(z, "word/footnotes.xml")
            n = sum(1 for e in fn if e.get(qn("w:type")) is None)
            chk("footnotes", n, g["footnotes"])
        elif "word/footnotes.xml" in names:
            errors.append(f"{fid}: unexpected footnotes part")
        if g["endnotes"]:
            en = _parse(z, "word/endnotes.xml")
            n = sum(1 for e in en if e.get(qn("w:type")) is None)
            chk("endnotes", n, g["endnotes"])
        if g["comments"]:
            cm = _parse(z, "word/comments.xml")
            chk("comments", _count(cm, qn("w:comment")), g["comments"])
            chk("comment_ranges", _count(doc, ".//" + qn("w:commentRangeStart")),
                g["comments"])

        fld_body = _count(doc, ".//" + qn("w:fldSimple"))
        fld_hf = 0
        for name in headers + footers:
            fld_hf += _count(_parse(z, name), ".//" + qn("w:fldSimple"))
        want_body = sum(1 for x in g["fields"] if x["where"] == "body")
        want_hf = sum(1 for x in g["fields"] if x["where"] in ("header", "footer"))
        chk("fields_body", fld_body, want_body)
        chk("fields_headerfooter", fld_hf, want_hf)

        if g.get("textboxes"):
            chk("textboxes", _count(doc, ".//" + "{urn:schemas-microsoft-com:vml}textbox"),
                g["textboxes"])
        if g.get("omml"):
            chk("omml",
                _count(doc, ".//" + "{http://schemas.openxmlformats.org/officeDocument/2006/math}oMath"),
                g["omml"])

        if g["quirks"]:
            q = g["quirks"]
            chk("rsid_paragraphs",
                _count(doc, ".//" + qn("w:p") + "[@" + qn("w:rsidR") + "]"),
                q["rsid_paragraphs"])
            chk("proofErr", _count(doc, ".//" + qn("w:proofErr")), q["proofErr"])
            chk("bookmarks",
                _count(doc, ".//" + qn("w:bookmarkStart"))
                + _count(doc, ".//" + qn("w:bookmarkEnd")), q["bookmarks"])
            chk("lastRenderedPageBreak",
                _count(doc, ".//" + qn("w:lastRenderedPageBreak")),
                q["lastRenderedPageBreak"])

        core = z.read("docProps/core.xml").decode("utf-8")
        if "<dc:title>" not in core:
            errors.append(f"{fid}: core.xml missing title")
    if errors:
        print("VERIFY FAILED:")
        for e in errors:
            print("  " + e)
        return False
    print(f"VERIFY OK: {len(manifest['files'])} files consistent with manifest")
    return True


def recount_ground_truth(path: Path) -> dict:
    """Count a docx file with the same rules verify_out asserts.

    Used by promote_laundered.py: the ground truth of a laundered
    canary is re-counted from the XML that Word actually wrote. The
    laundering manifest records a coarser structure, which the
    promoter cross-checks against this recount (two independent
    counts of the same frozen bytes).

    Limitation: nested tables are counted as plain tables (canaries
    are grade 01-02 documents, they have none).
    """
    z = zipfile.ZipFile(path)
    names = z.namelist()
    doc = _parse(z, "word/document.xml")
    body = doc.find(qn("w:body"))

    n_bp = sum(
        1 for p in body.findall(qn("w:p"))
        if not (p.find(qn("w:pPr")) is not None
                and p.find(qn("w:pPr")).find(qn("w:sectPr")) is not None))

    headings = {}
    for ps in doc.findall(".//" + qn("w:pStyle")):
        val = ps.get(qn("w:val")) or ""
        if val.startswith("Heading"):
            level = val.split()[-1]
            headings[level] = headings.get(level, 0) + 1

    sections = []
    for sp in doc.findall(".//" + qn("w:sectPr")):
        pgsz = sp.find(qn("w:pgSz"))
        cols = sp.find(qn("w:cols"))
        sections.append({
            "page_w_twips": int(pgsz.get(qn("w:w"))),
            "page_h_twips": int(pgsz.get(qn("w:h"))),
            "columns": int(cols.get(qn("w:num"), "1")) if cols is not None else 1,
        })

    tables = []
    for tbl in doc.findall(".//" + qn("w:tbl")):
        rows = tbl.findall(qn("w:tr"))
        cols = max((len(tr.findall(qn("w:tc"))) for tr in rows), default=0)
        tables.append({"rows": len(rows), "cols": cols})

    brs = doc.findall(".//" + qn("w:br"))
    text = "".join(t.text or "" for t in doc.iter(qn("w:t")))

    headers = [n for n in names if n.startswith("word/header")]
    footers = [n for n in names if n.startswith("word/footer")]
    fields = [{"where": "body"}] * _count(doc, ".//" + qn("w:fldSimple"))
    for name in headers:
        fields += [{"where": "header"}] * _count(
            _parse(z, name), ".//" + qn("w:fldSimple"))
    for name in footers:
        fields += [{"where": "footer"}] * _count(
            _parse(z, name), ".//" + qn("w:fldSimple"))

    def note_count(part, tag):
        if part not in names:
            return 0
        root = _parse(z, part)
        return sum(1 for e in root if e.get(qn("w:type")) is None
                   ) if tag == "notes" else _count(root, qn(tag))

    n_drawings = _count(doc, ".//" + qn("w:drawing"))
    n_hyperlinks = _count(doc, ".//" + qn("w:hyperlink"))
    ground = {
        "sections": sections,
        "body_paragraphs": n_bp,
        "headings": headings,
        "tables": tables,
        # verify_out asserts len() on these: list-shaped like the
        # generator ground truth, one placeholder per element.
        "images": [{"i": i} for i in range(n_drawings)],
        "hyperlinks": [{"i": i} for i in range(n_hyperlinks)],
        "list_paragraphs": _count(doc, ".//" + qn("w:numPr")),
        "numbering": [],
        "tabs_paragraphs": _count(doc, ".//" + qn("w:pPr") + "/" + qn("w:tabs")),
        "page_breaks": sum(1 for b in brs if b.get(qn("w:type")) == "page"),
        "line_breaks": sum(1 for b in brs if b.get(qn("w:type")) is None),
        "footnotes": note_count("word/footnotes.xml", "notes"),
        "endnotes": note_count("word/endnotes.xml", "notes"),
        "comments": note_count("word/comments.xml", "w:comment"),
        "fields": fields,
        "headers": len(headers),
        "footers": len(footers),
        "markers": sorted(set(MARKER_RE.findall(text))),
        "textboxes": _count(
            doc, ".//" + "{urn:schemas-microsoft-com:vml}textbox"),
        "quirks": {
            "rsid_paragraphs": _count(
                doc, ".//" + qn("w:p") + "[@" + qn("w:rsidR") + "]"),
            "proofErr": _count(doc, ".//" + qn("w:proofErr")),
            "bookmarks": _count(doc, ".//" + qn("w:bookmarkStart"))
            + _count(doc, ".//" + qn("w:bookmarkEnd")),
            "lastRenderedPageBreak": _count(
                doc, ".//" + qn("w:lastRenderedPageBreak")),
        },
    }
    return ground


def check_determinism() -> bool:
    """Regression check: every tier must be reproducible across
    SEPARATE processes.

    An in-process double generation cannot catch nondeterminism
    caused by memory-address identity (id() of lxml proxy objects):
    only a fresh interpreter per run reproduces the conditions of
    regenerating the corpus on another day.

    Discovered 8 Nov 2026 on the first corpus regeneration: 12/50
    files got different bytes on every run because merged table
    cells were deduplicated by id(cell._tc), and the Python proxy
    of the same XML node is re-created at a different address once
    the previous one is garbage collected.
    """
    import subprocess
    import tempfile

    script = Path(__file__).resolve()
    ok = True
    with tempfile.TemporaryDirectory(prefix="mrp-det-") as tmp:
        for tier in TIERS:
            # Output paths of DIFFERENT LENGTHS on purpose: the
            # historical bug was allocation-history sensitive, and
            # same-length paths hid it (identical allocation
            # sequences collide identically).
            outs = [Path(tmp) / f"{tier}-a",
                    Path(tmp) / (tier + "-regeneration-" + "x" * 23)]
            for out in outs:
                subprocess.run(
                    [sys.executable, str(script), "--tier", tier,
                     "--out", str(out)],
                    check=True, capture_output=True)
            hashes = []
            for out in outs:
                files = {
                    p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                    for p in sorted(out.glob("*.docx"))}
                files["manifest.json"] = hashlib.sha256(
                    (out / "manifest.json").read_bytes()).hexdigest()
                hashes.append(files)
            diff = sorted(name for name in hashes[0]
                          if hashes[0][name] != hashes[1].get(name))
            missing = sorted(set(hashes[0]) ^ set(hashes[1]))
            count = len(hashes[0]) - 1  # docx files, without manifest
            if diff or missing:
                print(f"DETERMINISM FAILED ({tier}): {len(diff)} of "
                      f"{count} files differ between two separate "
                      f"processes")
                for name in diff:
                    print(f"  {name}")
                if missing:
                    print(f"  file set differs: {missing}")
                ok = False
            else:
                print(f"DETERMINISM OK ({tier}): {count} files + "
                      f"manifest identical across two separate "
                      f"processes")
    return ok


def verify_only(directory: Path) -> int:
    """Validate an existing tier directory without regenerating."""
    manifest_path = directory / "manifest.json"
    if not manifest_path.exists():
        print(f"VERIFY FAILED: no manifest.json in {directory}")
        return 1
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, UnicodeDecodeError) as e:
        print(f"VERIFY FAILED: manifest is not valid JSON/UTF-8: {e}")
        return 1
    return 0 if verify_out(directory, manifest) else 1


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--tier", choices=TIERS, default="synthetic",
                    help="corpus tier to generate (default: synthetic)")
    ap.add_argument("--out", type=Path, default=None,
                    help="output directory (default: "
                         "testbench/corpus/<tier>)")
    ap.add_argument("--seed", type=int, default=SEED)
    ap.add_argument("--genres", default=",".join(GENRES),
                    help="file selection, synthetic tier only")
    ap.add_argument("--grades", default=",".join(str(g) for g in GRADES),
                    help="file selection, synthetic tier only")
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--protocol", action="store_true")
    ap.add_argument("--verify-only", type=Path, metavar="DIR",
                    help="validate an existing tier directory "
                         "(manifest + files) without regenerating")
    ap.add_argument("--check-determinism", action="store_true",
                    help="generate every tier twice in separate "
                         "processes and compare all file hashes "
                         "(regression check)")
    args = ap.parse_args(argv)
    if args.check_determinism:
        return 0 if check_determinism() else 1
    if args.verify_only is not None:
        return verify_only(args.verify_only)
    out = args.out if args.out is not None else DEFAULT_OUT / args.tier
    genres = [g.strip() for g in args.genres.split(",") if g.strip()]
    grades = [int(g.strip()) for g in args.grades.split(",") if g.strip()]
    bad = [g for g in genres if g not in GENRES]
    if bad:
        ap.error(f"unknown genres: {bad}")
    try:
        return generate(out, args.seed, args.tier, genres, grades,
                        args.protocol, args.verify)
    except ValueError as e:
        ap.error(str(e))
        return 2


if __name__ == "__main__":
    sys.exit(main())
