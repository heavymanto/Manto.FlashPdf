# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Promote the Word-laundered canaries into the corpus (T04).

The frozen tier SAMPLES/DOCX-LAVATI (plan decision 13.2-22) holds the
50 synthetic documents rewritten by real Word. This tool promotes into
testbench/corpus/laundered only the 10 canaries whose parent lineage
is coherent: the file Word laundered (SAMPLES/DOCX, the staging copy
of the pre-fix generation) must be byte-identical to the file of the
CURRENT certified synthetic corpus. The files whose generation was
affected by the node-identity defect (fixed in b47ef31) fail that
check by construction and stay out.

Canaries (2 per genre, grades 01-02, all expected identico):
    com-01 com-02 sci-01 sci-02 tec-01 tec-02 leg-01 leg-02 mkt-01
    mkt-02

For every promoted file the manifest records:
  - the laundered bytes (sha256) and the certified parent
    (source_sha256), i.e. the full lineage;
  - the Word build and the machine that rewrote it;
  - genre/grade from the certified parent, tags and expected_class
    from the laundering manifest (cross-checked against the parent);
  - a ground_truth re-counted from the laundered XML with the same
    counting rules of gen_corpus.verify_out, cross-checked against
    the structure recorded at laundering time (independent count).

The target tier is immutable: the script refuses to run when
testbench/corpus/laundered already exists and is not empty.
"""
import argparse
import hashlib
import json
import shutil
import sys
from pathlib import Path

import gen_corpus

PROJECT_ROOT = Path(__file__).resolve().parents[3]
LAUNDERED_DIR = PROJECT_ROOT / "SAMPLES" / "DOCX-LAVATI"
LAUNDERED_MANIFEST = LAUNDERED_DIR / "manifest-laundered.json"
STAGING_DIR = PROJECT_ROOT / "SAMPLES" / "DOCX"
STAGING_MANIFEST = STAGING_DIR / "manifest.json"
SYNTHETIC_DIR = PROJECT_ROOT / "testbench" / "corpus" / "synthetic"
SYNTHETIC_MANIFEST = SYNTHETIC_DIR / "manifest.json"
TARGET_DIR = PROJECT_ROOT / "testbench" / "corpus" / "laundered"

CANARIES = ["com-01", "com-02", "sci-01", "sci-02", "tec-01", "tec-02",
            "leg-01", "leg-02", "mkt-01", "mkt-02"]


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cross_check(fid: str, structure: dict, dialect: dict, ground: dict):
    """Fail loudly when the recount disagrees with the structure
    recorded at laundering time (two counts of the same bytes)."""
    problems = []

    def cmp(label, recorded, recounted):
        if recorded != recounted:
            problems.append(f"{fid}: {label} laundering-time "
                            f"{recorded!r} != recount {recounted!r}")

    cmp("body_paragraphs", structure["body_paragraphs"],
        ground["body_paragraphs"])
    cmp("tables", len(structure["tables"]), len(ground["tables"]))
    cmp("sections", [[int(w), int(h), c] for w, h, c in structure["sections"]],
        [[s["page_w_twips"], s["page_h_twips"], s["columns"]]
         for s in ground["sections"]])
    cmp("markers", sorted(structure["markers"]), ground["markers"])
    for key in ("images", "hyperlinks", "fields"):
        want = structure.get(key, 0) or 0
        got = len(ground[key])
        cmp(key, want, got)
    for key in ("list_paragraphs", "tabs_paragraphs", "page_breaks",
                "line_breaks", "footnotes", "endnotes", "comments",
                "textboxes"):
        want = structure.get(key, 0) or 0
        got = ground.get(key, 0) or 0
        cmp(key, want, got)
    cmp("rsid_paragraphs", dialect.get("rsid_paragraphs", 0),
        ground["quirks"]["rsid_paragraphs"])
    return problems


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.parse_args(argv)

    if TARGET_DIR.exists() and any(TARGET_DIR.iterdir()):
        print(f"ERROR: {TARGET_DIR} already exists and is not empty.")
        print("The laundered tier is immutable once promoted: remove it "
              "by hand only as a deliberate decision.")
        return 1

    laundering = json.loads(
        LAUNDERED_MANIFEST.read_text(encoding="utf-8"))
    staging = {f["id"]: f for f in json.loads(
        STAGING_MANIFEST.read_text(encoding="utf-8"))["files"]}
    synthetic = {f["id"]: f for f in json.loads(
        SYNTHETIC_MANIFEST.read_text(encoding="utf-8"))["files"]}
    laundered = {f["id"]: f for f in laundering["files"]}

    word = laundering["laundering"]["word"]
    machine = laundering["laundering"]["machine"]
    word_version = {"version": word["version"], "build": word["build"]}

    problems = []
    entries = []
    for fid in CANARIES:
        laund = laundered[fid]
        stage = staging[fid]
        parent = synthetic[fid]

        # 1. Frozen tier integrity: the laundered bytes still match the
        #    manifest recorded at laundering time.
        laundered_file = LAUNDERED_DIR / f"{fid}.docx"
        if sha256(laundered_file) != laund["sha256"]:
            problems.append(f"{fid}: laundered file does not match the "
                            f"frozen manifest")
            continue

        # 2. Lineage: the file Word rewrote is byte-identical to the
        #    current certified parent (stable across the node-identity
        #    fix; the 12 defective files fail here by construction).
        stage_sha = sha256(STAGING_DIR / f"{fid}.docx")
        if stage_sha != stage["sha256"]:
            problems.append(f"{fid}: staging file does not match the "
                            f"staging manifest")
            continue
        if stage_sha != parent["sha256"]:
            problems.append(f"{fid}: lineage broken - the laundered "
                            f"parent is NOT the certified corpus file "
                            f"(node-identity defect generation?)")
            continue

        # 3. Tags and expected class survived the laundering.
        if laund["tags"] != parent["tags"]:
            problems.append(f"{fid}: tags changed by laundering "
                            f"{parent['tags']} -> {laund['tags']}")
            continue
        if laund["expected_class"] != parent["expected_class"]:
            problems.append(f"{fid}: expected_class changed by "
                            f"laundering")
            continue

        # 4. Ground truth re-counted from the laundered XML, cross-
        #    checked against the laundering-time structure.
        ground = gen_corpus.recount_ground_truth(laundered_file)
        problems += cross_check(fid, laund["structure"],
                                laund.get("word_dialect_info", {}), ground)

        entries.append({
            "id": fid,
            "genre": parent["genre"],
            "grade": parent["grade"],
            "origin": "word-laundered",
            "expected_class": laund["expected_class"],
            "tags": laund["tags"],
            "quirks": bool(ground["quirks"]),
            "ground_truth": ground,
            "sha256": laund["sha256"],
            "source_sha256": parent["sha256"],
            "word_version": word_version,
            "machine": machine,
            "edit": laund.get("edit"),
        })
        print(f"  {fid}.docx  lineage OK  {laund['expected_class']:9s}  "
              f"{len(laund['tags'])} tag  {ground['body_paragraphs']} par")

    if problems:
        print(f"\nPROMOTION FAILED ({len(problems)} problems):")
        for p in problems:
            print("  - " + p)
        return 1

    TARGET_DIR.mkdir(parents=True, exist_ok=True)
    for fid in CANARIES:
        shutil.copy(LAUNDERED_DIR / f"{fid}.docx",
                    TARGET_DIR / f"{fid}.docx")
    manifest = {
        "tier": "laundered",
        "origin": "word-laundered",
        "promotion": {
            "tool": "promote_laundered.py",
            "date": "2026-11-08",
            "canaries": len(CANARIES),
            "selection": "2 per genre, grades 01-02, parents stable "
                         "across the node-identity fix (b47ef31)",
            "assertion_scale": "paragraph/table/cell (never run)",
        },
        "laundering": laundering["laundering"],
        "files": entries,
    }
    (TARGET_DIR / "manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False),
        encoding="utf-8")
    print(f"\n{len(entries)} canaries -> {TARGET_DIR}")

    ok = gen_corpus.verify_out(TARGET_DIR, manifest)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
