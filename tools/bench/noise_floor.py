# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Measure the LibreOffice noise floor of the bench (T00).

Protocol (plan 4.3/4.4): convert the same document(s) twice with the
golden master LibreOffice - two independent COLD profiles - rasterize
both PDF sets with the same pdftoppm at the bench DPI, and compute
per-page SSIM. The minimum per-page SSIM over all documents is the
noise floor: the identico threshold must stay below it by a margin,
otherwise LibreOffice's own wobble would fail perfect conversions.

Modes:
  repeat (default)  the measurement: every document converted twice,
                    run A vs run B compared page by page;
  cross             failure-path demonstration (RED evidence for T00):
                    two DIFFERENT documents rendered once each and
                    compared page by page - SSIM must fall below the
                    threshold and the script must exit 1.

Exit code 0 iff every compared page has SSIM >= --threshold.
"""

from __future__ import annotations

import argparse
import json
import sys
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from pathlib import Path

import bench
import ssim as ssim_mod

WORKDIR_DEFAULT = (Path.home() / "AppData" / "Local" / "Temp" / "opencode"
                   / "mantoconvert-t00-noise")


def collect_docs(args) -> list[Path]:
    docs: list[Path] = []
    if args.docs:
        docs = sorted(Path(args.docs).glob("*.docx"))
    docs += [Path(p) for p in args.doc]
    if not docs:
        raise SystemExit("no input: use --docs DIR or --doc FILE")
    stems = [d.stem for d in docs]
    if len(set(stems)) != len(stems):
        raise SystemExit("input stems must be unique")
    return docs


def compare_pdfs(pdf_a: Path, rast_a: Path, pdf_b: Path, rast_b: Path,
                 dpi: int) -> dict:
    """Rasterize two PDFs and compare them page by page."""
    with ThreadPoolExecutor(max_workers=2) as pool:
        fa = pool.submit(bench.rasterize, pdf_a, rast_a, dpi)
        fb = pool.submit(bench.rasterize, pdf_b, rast_b, dpi)
        pages_a, pages_b = fa.result(), fb.result()

    result = {
        "pages_a": len(pages_a),
        "pages_b": len(pages_b),
        "pdf_bytes_equal": (bench.sha256_file(pdf_a)
                            == bench.sha256_file(pdf_b)),
    }
    if len(pages_a) != len(pages_b):
        result["error"] = (f"page count differs: {len(pages_a)} vs "
                           f"{len(pages_b)}")
        return result

    scores: list[float] = []
    for pa, pb in zip(pages_a, pages_b):
        img_a = ssim_mod.load_gray(pa)
        img_b = ssim_mod.load_gray(pb)
        if img_a.shape != img_b.shape:
            # Only reachable with different documents (cross mode):
            # crop to the common shape so the comparison is defined.
            h = min(img_a.shape[0], img_b.shape[0])
            w = min(img_a.shape[1], img_b.shape[1])
            img_a, img_b = img_a[:h, :w], img_b[:h, :w]
        scores.append(ssim_mod.ssim(img_a, img_b))
    result["page_ssim"] = scores
    result["min_ssim"] = min(scores) if scores else None
    result["mean_ssim"] = (sum(scores) / len(scores)) if scores else None
    return result


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--docs", type=Path, default=None,
                    help="folder with the docx files to measure")
    ap.add_argument("--doc", action="append", default=[],
                    help="single docx file (repeatable)")
    ap.add_argument("--mode", choices=["repeat", "cross"],
                    default="repeat")
    ap.add_argument("--threshold", type=float, default=0.98,
                    help="minimum per-page SSIM (default: identico 0.98)")
    ap.add_argument("--dpi", type=int, default=100)
    ap.add_argument("--workdir", type=Path, default=WORKDIR_DEFAULT)
    ap.add_argument("--out", type=Path,
                    default=bench.TESTBENCH / "noise-floor.json")
    args = ap.parse_args(argv)

    docs = collect_docs(args)
    if args.mode == "cross" and len(docs) != 2:
        raise SystemExit("cross mode needs exactly two documents")

    work = args.workdir
    if work.exists():
        import shutil
        shutil.rmtree(work)
    run_a, run_b = work / "runA", work / "runB"
    rast_a, rast_b = work / "rastA", work / "rastB"

    # Run A: cold profile, all docs in one invocation.
    report_a = bench.convert_with_lo(docs, run_a, work / "profile-A")
    if report_a["failed"]:
        print(f"ERROR: LibreOffice failed on {report_a['failed']}")
        return 1

    if args.mode == "cross":
        doc_a, doc_b = docs
        pairs = [{
            "id": f"{doc_a.stem} vs {doc_b.stem}",
            **compare_pdfs(report_a["ok"][doc_a.stem],
                           rast_a / doc_a.stem,
                           report_a["ok"][doc_b.stem],
                           rast_b / doc_b.stem, args.dpi),
        }]
    else:
        # Run B: second independent cold profile.
        report_b = bench.convert_with_lo(docs, run_b, work / "profile-B")
        if report_b["failed"]:
            print(f"ERROR: LibreOffice failed on {report_b['failed']}")
            return 1
        pairs = [{
            "id": d.stem,
            **compare_pdfs(report_a["ok"][d.stem], rast_a / d.stem,
                           report_b["ok"][d.stem], rast_b / d.stem,
                           args.dpi),
        } for d in docs]

    page_scores = [s for p in pairs for s in p.get("page_ssim", [])]
    errors = [p for p in pairs if "error" in p]
    noise_floor = min(page_scores) if page_scores else 0.0

    print(f"mode={args.mode}  docs={len(docs)}  "
          f"LibreOffice={bench.lo_version()[0]}  "
          f"poppler={bench.poppler_version()}  dpi={args.dpi}")
    for p in pairs:
        if "error" in p:
            print(f"  {p['id']:24s} ERROR {p['error']}")
        else:
            print(f"  {p['id']:24s} pages={p['pages_a']:2d} "
                  f"min={p['min_ssim']:.6f} mean={p['mean_ssim']:.6f} "
                  f"bytes_equal={p['pdf_bytes_equal']}")

    verdict = "pass" if (not errors
                         and page_scores
                         and noise_floor >= args.threshold) else "fail"
    margin = noise_floor - args.threshold
    print(f"\nNOISE FLOOR: min per-page SSIM {noise_floor:.6f} "
          f"over {len(page_scores)} pages "
          f"(threshold {args.threshold}, margin {margin:+.6f}) -> {verdict}")

    out = {
        "schema": "mrp-testbench/noise-floor",
        "version": 1,
        "generated": datetime.now().astimezone().isoformat(
            timespec="seconds"),
        "mode": args.mode,
        "dpi": args.dpi,
        "threshold": args.threshold,
        "libreoffice": bench.lo_version()[0],
        "poppler": bench.poppler_version(),
        "docs": len(docs),
        "pairs": pairs,
        "noise_floor": noise_floor,
        "pages_compared": len(page_scores),
        "margin_over_threshold": margin,
        "verdict": verdict,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(out, indent=2, ensure_ascii=False),
                        encoding="utf-8")
    print(f"report written: {args.out}")
    return 0 if verdict == "pass" else 1


if __name__ == "__main__":
    sys.exit(main())
