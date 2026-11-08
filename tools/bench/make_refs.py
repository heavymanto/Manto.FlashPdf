# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Generate the golden-master reference set of the bench (T02).

One command converts a corpus tier with the pinned LibreOffice into
<refs>/<tier>/ and records a per-tier manifest (manifest-<tier>.json)
with the sha256, size and page count of every PDF, plus the
environment that produced it: LibreOffice version (cross-checked
against the environment manifest - generation REFUSES to run on a
different version), poppler version, OS, date and the full font
inventory with hashes.

Multi-tier (T04): every tier gets its own manifest-<tier>.json, so
generating one tier can never overwrite the pin of another. The
synthetic tier manifest was migrated from the original
refs/manifest.json to refs/manifest-synthetic.json with the PDFs
untouched (no re-baseline).

Immutability (plan 4.2/4.5): this script refuses to run when the
target tier directory already exists and is not empty. References are
generated once for a LibreOffice version; regenerating is a
deliberate re-baseline event (delete refs by hand, ADR, threshold
re-tuning), never a refresh.

Note on byte reproducibility: LibreOffice embeds timestamps in the
PDFs and does NOT honor SOURCE_DATE_EPOCH (measured 8 Nov 2026, T02:
two pinned-epoch conversions of the same file differ byte-wise).
Reference determinism is therefore guaranteed at the raster level by
the T00 noise floor (SSIM 1.000000 over two independent runs), which
is the alternative the plan accepts for this task; the manifest
hashes pin the exact bytes of the generated set instead.
"""

from __future__ import annotations

import argparse
import json
import platform
import sys
from datetime import datetime
from pathlib import Path

import bench
import check_env

REFS_SCHEMA = "mrp-testbench/refs-manifest"
REFS_VERSION = 1

DEFAULT_CORPUS = bench.TESTBENCH / "corpus" / "synthetic"
DEFAULT_REFS = bench.TESTBENCH / "refs"


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--corpus", type=Path, default=DEFAULT_CORPUS,
                    help=f"corpus tier directory (default: {DEFAULT_CORPUS})")
    ap.add_argument("--refs", type=Path, default=DEFAULT_REFS,
                    help=f"reference root (default: {DEFAULT_REFS})")
    args = ap.parse_args(argv)

    tier = args.corpus.resolve().name
    if not tier or tier in (".", ".."):
        ap.error(f"cannot derive a tier name from {args.corpus}")
    docs = sorted(args.corpus.glob("*.docx"))
    if not docs:
        print(f"ERROR: no docx files in {args.corpus}")
        return 1

    # 1. Environment must match the recorded one: LibreOffice is
    #    pinned by the environment manifest and the refs must be
    #    generated with exactly that version.
    print("checking bench environment (LibreOffice pinned)...")
    if check_env.main([]) != 0:
        print("\nERROR: environment does not match the manifest - "
              "cannot generate references. Fix the environment or "
              "re-baseline deliberately (plan 4.5).")
        return 1

    # 2. Immutability: refuse to touch an existing tier.
    tier_dir = args.refs / tier
    if tier_dir.exists() and any(tier_dir.iterdir()):
        print(f"ERROR: {tier_dir} already exists and is not empty.")
        print("References are immutable (plan 4.2). Regenerating is a "
              "deliberate re-baseline: delete the tier by hand, record "
              "the ADR, re-measure the noise floor and re-tune the "
              "thresholds (plan 4.5).")
        return 1
    tier_dir.mkdir(parents=True, exist_ok=True)

    # 3. Convert with a fresh cold profile dedicated to this run.
    profile = (bench.TESTBENCH / ".profiles" /
               f"make-refs-{tier}-{datetime.now().strftime('%Y%m%dT%H%M%S')}")
    if profile.exists():
        import shutil
        shutil.rmtree(profile)
    print(f"converting {len(docs)} documents with LibreOffice "
          f"{bench.lo_version()[0]} (cold profile)...")
    report = bench.convert_with_lo(docs, tier_dir, profile)
    if report["failed"]:
        print(f"ERROR: LibreOffice failed on {len(report['failed'])} "
              f"documents: {report['failed'][:5]}")
        return 1

    # 4. Manifest: hashes, sizes, page counts, environment.
    fonts = bench.font_inventory()
    files = []
    for doc in docs:
        pdf = tier_dir / (doc.stem + ".pdf")
        files.append({
            "name": pdf.name,
            "sha256": bench.sha256_file(pdf),
            "bytes": pdf.stat().st_size,
            "pages": bench.pdf_pages(pdf),
        })
    lo_short, lo_full = bench.lo_version()
    manifest = {
        "schema": REFS_SCHEMA,
        "version": REFS_VERSION,
        "generated": datetime.now().astimezone().isoformat(
            timespec="seconds"),
        "tier": tier,
        "source_corpus": str(args.corpus.resolve()),
        "documents": len(docs),
        "libreoffice": {"version": lo_short, "full": lo_full,
                        "path": str(bench.LO_EXE)},
        "poppler": {"version": bench.poppler_version()},
        "os": {
            "system": platform.system(),
            "release": platform.release(),
            "version": platform.version(),
            "arch": platform.machine(),
        },
        "fonts": {"count": len(fonts), "files": fonts},
        "files": files,
    }
    manifest_path = args.refs / f"manifest-{tier}.json"
    manifest_path.write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False),
        encoding="utf-8")

    total_pages = sum(f["pages"] for f in files)
    print(f"\nrefs written: {tier_dir} ({len(files)} PDFs, "
          f"{total_pages} pages)")
    print(f"manifest written: {manifest_path}")
    print(f"  LibreOffice {lo_short}, poppler "
          f"{manifest['poppler']['version']}, "
          f"{len(fonts)} fonts hashed")
    print("\nvalidate with: python check_refs.py "
          f"--refs {args.refs}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
