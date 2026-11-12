# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Compare produced PDFs against the golden-master references (T03).

Protocol (plan 4.3): symmetric rasterization - both PDFs through the
same pdftoppm at 100 dpi grayscale, so rasterizer differences cancel
out; per-page SSIM (Wang 2004); the MINIMUM per-page score decides
the document class (plan 4.4); page count is a hard gate; text is
compared with pdftotext as an independent signal.

Classes and thresholds come from the environment manifest (T00),
the single calibrated source: identico >= ssim_identico (0.98),
accettabile >= ssim_accettabile (0.93), diverso below that or on any
gate failure.

The comparator measures, it does not judge: the exit code is 0 when
the comparison itself ran (all documents classified, whatever their
class); a non-zero exit means an execution error. Reports: JSON
summary (--json) and an HTML report with pages side by side plus a
difference map per page (--html).
"""

from __future__ import annotations

import argparse
import json
import sys
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from pathlib import Path

import numpy as np
from PIL import Image

import bench
import ssim as ssim_mod

ENV_MANIFEST = bench.TESTBENCH / "manifest-ambiente.json"


def load_thresholds(env_manifest: Path | None = None) -> dict:
    """Thresholds from the environment manifest (single source, T00).

    No silent defaults: without a founded bench there is no
    calibrated threshold to compare against.
    """
    path = env_manifest or ENV_MANIFEST
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        th = data["thresholds"]
        return {
            "ssim_identico": float(th["ssim_identico"]),
            "ssim_accettabile": float(th["ssim_accettabile"]),
        }
    except (OSError, KeyError, TypeError, ValueError) as e:
        raise RuntimeError(
            f"cannot read thresholds from {path} ({e}); the bench "
            f"environment must be founded first (T00)") from e


def classify_document(min_ssim: float, pages_equal: bool) -> str:
    """Document class: page-count gate first, then SSIM bands."""
    if not pages_equal:
        return "diverso"
    th = load_thresholds()
    if min_ssim >= th["ssim_identico"]:
        return "identico"
    if min_ssim >= th["ssim_accettabile"]:
        return "accettabile"
    return "diverso"


def text_of(pdf: Path) -> str:
    """Extract the text of a PDF with pdftotext (UTF-8)."""
    proc = bench._run([str(bench.poppler_bin() / "pdftotext.exe"),
                       "-enc", "UTF-8", str(pdf), "-"], timeout=120)
    return proc.stdout or ""


def _diff_png(img_a: np.ndarray, img_b: np.ndarray, path: Path) -> None:
    """Amplified absolute-difference map (x3, clipped)."""
    diff = np.abs(img_a.astype(np.int16) - img_b.astype(np.int16)) * 3
    Image.fromarray(np.clip(diff, 0, 255).astype(np.uint8)).save(path)


def compare_pdfs(pdf_a: Path, pdf_b: Path, thresholds: dict,
                 dpi: int = 100, save_dir: Path | None = None) -> dict:
    """Full per-document comparison: gate, SSIM pages, text, bytes."""
    result: dict = {
        "pages_a": bench.pdf_pages(pdf_a),
        "pages_b": bench.pdf_pages(pdf_b),
        "pdf_bytes_equal": (bench.sha256_file(pdf_a)
                            == bench.sha256_file(pdf_b)),
    }
    result["pages_equal"] = result["pages_a"] == result["pages_b"]
    result["text_equal"] = text_of(pdf_a) == text_of(pdf_b)

    if not result["pages_equal"]:
        result.update({
            "class": "diverso",
            "reason": (f"page count differs: {result['pages_a']} vs "
                       f"{result['pages_b']}"),
            "page_ssim": [],
            "min_ssim": None,
            "mean_ssim": None,
        })
        return result

    if save_dir is not None:
        save_dir.mkdir(parents=True, exist_ok=True)

    with ThreadPoolExecutor(max_workers=2) as pool:
        prefix = save_dir or bench.TESTBENCH / ".tmp-raster"
        fa = pool.submit(bench.rasterize, pdf_a, prefix / "ref", dpi)
        fb = pool.submit(bench.rasterize, pdf_b, prefix / "out", dpi)
        pages_a, pages_b = fa.result(), fb.result()

    scores: list[float] = []
    for i, (pa, pb) in enumerate(zip(pages_a, pages_b), start=1):
        img_a = ssim_mod.load_gray(pa)
        img_b = ssim_mod.load_gray(pb)
        if img_a.shape != img_b.shape:
            result.update({
                "class": "diverso",
                "reason": (f"raster shape differs on page {i}: "
                           f"{img_a.shape} vs {img_b.shape}"),
                "page_ssim": scores,
                "min_ssim": min(scores) if scores else None,
                "mean_ssim": None,
            })
            return result
        scores.append(ssim_mod.ssim(img_a, img_b))
        if save_dir is not None:
            Image.fromarray(img_a).save(save_dir / f"page-{i:03d}-ref.png")
            Image.fromarray(img_b).save(save_dir / f"page-{i:03d}-out.png")
            _diff_png(img_a, img_b, save_dir / f"page-{i:03d}-diff.png")

    if not save_dir:
        # Scratch rasters (in-bench temp): remove them.
        import shutil
        shutil.rmtree(prefix, ignore_errors=True)

    min_ssim = min(scores)
    result.update({
        "page_ssim": scores,
        "min_ssim": min_ssim,
        "mean_ssim": sum(scores) / len(scores),
    })
    result["class"] = classify_document(min_ssim, True)
    return result


def compare_sets(refs_dir: Path, out_dir: Path, thresholds: dict,
                 dpi: int = 100, images_dir: Path | None = None) -> dict:
    """Compare every reference PDF with its counterpart in out_dir."""
    documents: dict[str, dict] = {}
    for pdf in sorted(refs_dir.glob("*.pdf")):
        other = out_dir / pdf.name
        if not other.exists():
            documents[pdf.stem] = {
                "class": "diverso",
                "reason": f"missing from output: {pdf.name}",
            }
            continue
        save = (images_dir / pdf.stem) if images_dir else None
        documents[pdf.stem] = compare_pdfs(
            pdf, other, thresholds, dpi, save_dir=save)

    counts = {c: 0 for c in ("identico", "accettabile", "diverso")}
    for r in documents.values():
        counts[r["class"]] += 1
    return {
        "schema": "mrp-testbench/compare-summary",
        "version": 1,
        "generated": datetime.now().astimezone().isoformat(
            timespec="seconds"),
        "refs": str(refs_dir),
        "out": str(out_dir),
        "dpi": dpi,
        "thresholds": thresholds,
        "documents": documents,
        "documents_total": len(documents),
        "counts": counts,
    }


_BADGE = {"identico": "#2e7d32", "accettabile": "#f9a825",
          "diverso": "#c62828"}


def write_html(summary: dict, html_path: Path,
               images_rel: str = "images") -> None:
    """HTML report: summary table, then per-document pages side by
    side (reference | output | difference map)."""
    rows = []
    for name, r in sorted(summary["documents"].items()):
        min_s = r.get("min_ssim")
        min_txt = f"{min_s:.6f}" if min_s is not None else "n/a"
        pages = r.get("pages_a", "?")
        reason = f" <small>({r['reason']})</small>" if r.get("reason") else ""
        rows.append(
            f"<tr><td>{name}</td>"
            f"<td><span class='badge' style='background:"
            f"{_BADGE[r['class']]}'>{r['class']}</span>{reason}</td>"
            f"<td>{min_txt}</td><td>{pages}</td>"
            f"<td>{'yes' if r.get('text_equal') else 'NO'}</td></tr>")

    sections = []
    for name, r in sorted(summary["documents"].items()):
        img_dir = Path(images_rel) / name
        page_rows = []
        pages = r.get("pages_a", 0) or 0
        for i in range(1, pages + 1):
            page_rows.append(
                f"<tr><th>page {i}</th>"
                f"<td><img src='{img_dir}/page-{i:03d}-ref.png'></td>"
                f"<td><img src='{img_dir}/page-{i:03d}-out.png'></td>"
                f"<td><img src='{img_dir}/page-{i:03d}-diff.png'></td>"
                f"</tr>")
        if not page_rows:
            page_rows.append(
                f"<tr><td colspan='4'>{r.get('reason', 'no pages')}</td>"
                f"</tr>")
        sections.append(
            f"<section id='{name}'><h2>{name} — "
            f"<span class='badge' style='background:"
            f"{_BADGE[r['class']]}'>{r['class']}</span></h2>"
            f"<table class='pages'>{'' .join(page_rows)}</table></section>")

    c = summary["counts"]
    html = f"""<!doctype html>
<html lang="it"><head><meta charset="utf-8">
<title>MantoConvertPdf bench — confronto</title>
<style>
body {{ font-family: sans-serif; margin: 2rem; }}
table {{ border-collapse: collapse; }}
td, th {{ border: 1px solid #ccc; padding: 4px 8px; }}
.badge {{ color: white; padding: 2px 8px; border-radius: 4px; }}
.pages img {{ width: 340px; display: block; }}
.pages th {{ text-align: left; }}
section {{ margin-top: 3rem; }}
#summary td {{ text-align: right; }}
#summary td:nth-child(1), #summary td:nth-child(2) {{ text-align: left; }}
</style></head><body>
<h1>MantoConvertPdf bench — confronto</h1>
<p>generato {summary['generated']} · dpi {summary['dpi']} ·
soglie identico ≥ {summary['thresholds']['ssim_identico']},
accettabile ≥ {summary['thresholds']['ssim_accettabile']}</p>
<p><b>{summary['documents_total']}</b> documenti:
<span class='badge' style='background:{_BADGE['identico']}'>identico {c['identico']}</span>
<span class='badge' style='background:{_BADGE['accettabile']}'>accettabile {c['accettabile']}</span>
<span class='badge' style='background:{_BADGE['diverso']}'>diverso {c['diverso']}</span></p>
<table id='summary'><tr><th>documento</th><th>classe</th>
<th>min SSIM</th><th>pagine</th><th>testo</th></tr>
{''.join(rows)}</table>
{''.join(sections)}
</body></html>"""
    html_path.write_text(html, encoding="utf-8")


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--refs", type=Path,
                    default=bench.TESTBENCH / "refs" / "synthetic",
                    help="reference directory (default: refs/synthetic)")
    ap.add_argument("--out", type=Path, required=True,
                    help="directory with the PDFs to compare")
    ap.add_argument("--dpi", type=int, default=100)
    ap.add_argument("--json", type=Path, default=None,
                    help="save the summary JSON here")
    ap.add_argument("--html", type=Path, default=None,
                    help="save the HTML report here (needs --images)")
    ap.add_argument("--images", type=Path, default=None,
                    help="directory for report images")
    args = ap.parse_args(argv)

    if not args.refs.is_dir():
        print(f"ERROR: reference directory not found: {args.refs}")
        return 1
    if not args.out.is_dir():
        print(f"ERROR: output directory not found: {args.out}")
        return 1
    if args.html and not args.images:
        args.images = args.html.parent / "images"

    thresholds = load_thresholds()
    summary = compare_sets(args.refs, args.out, thresholds, args.dpi,
                           images_dir=args.images)

    for name, r in sorted(summary["documents"].items()):
        min_s = r.get("min_ssim")
        min_txt = f"{min_s:.6f}" if min_s is not None else "  n/a "
        reason = f"  ({r['reason']})" if r.get("reason") else ""
        print(f"  {name:24s} {r['class']:12s} min={min_txt} "
              f"pages={r.get('pages_a', '?'):>2} "
              f"text={'yes' if r.get('text_equal') else 'NO'}{reason}")
    c = summary["counts"]
    print(f"\nTOTAL: {summary['documents_total']} documents — "
          f"identico {c['identico']}, accettabile {c['accettabile']}, "
          f"diverso {c['diverso']}")

    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(
            json.dumps(summary, indent=2, ensure_ascii=False),
            encoding="utf-8")
        print(f"summary written: {args.json}")
    if args.html:
        args.html.parent.mkdir(parents=True, exist_ok=True)
        write_html(summary, args.html, images_rel=args.images.name)
        print(f"html report written: {args.html}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
