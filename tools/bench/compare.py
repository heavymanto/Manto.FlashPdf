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
import difflib
import json
import os
import shutil
import sys
import uuid
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from pathlib import Path

import numpy as np
from PIL import Image

import bench
import ssim as ssim_mod

# Realigned mode (campaign DOCX-NEW, TODO 0.6): the row-alignment logic
# lives in the testbench tool compare_lines.py (M4, METRICHE par.2).
sys.path.insert(0, str(bench.TESTBENCH / "tools"))
import compare_lines as cl  # noqa: E402

ENV_MANIFEST = bench.TESTBENCH / "manifest-ambiente.json"

REALIGNED_LOW = 0.85  # METRICHE par.3: pages under this are counted

# Size artifacts of the realigned mode: LibreOffice writes MediaBox
# widths/heights through a mm100 round trip, ours come from the
# twips geometry, so the same nominal page can differ by ~1 pt.
# pdftoppm turns that into a one-pixel raster difference (827 vs
# 828 px at 100 dpi). Within this bound the pages are cropped to
# the common size (never resized); a larger difference is a real
# geometry change and the page stays not comparable.
SHAPE_TOL_PT = 2.0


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
    """Full per-document comparison: gate, SSIM pages, text, bytes.

    2026-12-11 hardening (m61-bisect, registered for ratification): the
    11-dic 20:43 raster-L3 red gate was a poisoned measurement channel,
    not a code regression - stale `ref-*.png`/`out-*.png` left in the
    shared `testbench/.tmp-raster` by another compare were globbed by
    `bench.rasterize` (which never purges its prefix), and three
    1-page documents were classified `diverso` on a phantom "page 4"
    (see TMP/g3/m61-bisect/verbale.md). Three defenses:

    (i) a caller-supplied `save_dir` may be REUSED, so its raster-name
        files (`ref-*.png`, `out-*.png`) are purged before
        rasterizing; the `page-*.png` inspection artifacts survive;
    (ii) the number of globbed rasters must equal the pdfinfo page
        count of each side - anything else is contamination or a
        partial rasterization and raises a loud RuntimeError instead
        of fabricating a `diverso` class from mixed pages;
    (iii) the default raster scratch is a UNIQUE directory per call
        (pid + uuid), so concurrent compares can never share files.
    """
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

    if save_dir is None:
        # (iii) unique scratch per call: concurrent compares never
        # share raster files (the shared .tmp-raster is no longer
        # read or written by this function).
        prefix = bench.TESTBENCH / (
            f".tmp-raster-{os.getpid()}-{uuid.uuid4().hex[:8]}")
    else:
        save_dir.mkdir(parents=True, exist_ok=True)
        # (i) purge the raster name pattern of a reused save_dir: the
        # glob in bench.rasterize would otherwise pick stale pages up.
        prefix = save_dir
        for side in ("ref", "out"):
            for stale in save_dir.glob(f"{side}-*.png"):
                stale.unlink()
    try:
        with ThreadPoolExecutor(max_workers=2) as pool:
            fa = pool.submit(bench.rasterize, pdf_a, prefix / "ref", dpi)
            fb = pool.submit(bench.rasterize, pdf_b, prefix / "out", dpi)
            pages_a, pages_b = fa.result(), fb.result()
        # (ii) loud guard: the globbed raster count must match pdfinfo
        # exactly, or the comparison refuses to run.
        for rast_side, key, pages, pdf in (
                ("ref", "pages_a", pages_a, pdf_a),
                ("out", "pages_b", pages_b, pdf_b)):
            if len(pages) != result[key]:
                raise RuntimeError(
                    f"raster page-count mismatch comparing {pdf_a.name} "
                    f"vs {pdf_b.name}: pdfinfo says {result[key]} page(s) "
                    f"for {pdf} but {len(pages)} rasters were globbed as "
                    f"{rast_side}-*.png in {prefix} - a contaminated or "
                    f"partially failed rasterization; refusing to compare "
                    f"(m61-bisect, 2026-12-11)")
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
                Image.fromarray(img_a).save(
                    save_dir / f"page-{i:03d}-ref.png")
                Image.fromarray(img_b).save(
                    save_dir / f"page-{i:03d}-out.png")
                _diff_png(img_a, img_b, save_dir / f"page-{i:03d}-diff.png")
    finally:
        if save_dir is None:
            # Scratch rasters (in-bench temp): remove them - also on
            # the guard's RuntimeError, so nothing leaks.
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
<title>MantoFlashPdf bench — confronto</title>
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
<h1>MantoFlashPdf bench — confronto</h1>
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


# ------------------------------------------- realigned mode (TODO 0.6)

def _row_alignment(pdf_lo: Path, pdf_mcp: Path):
    """Row-level alignment shared with M4: returns (rows_lo, rows_mcp,
    b2a token map, token owners)."""
    rows_a = cl.extract_rows(pdf_lo)
    rows_b = cl.extract_rows(pdf_mcp)
    ta = cl.build_tokens(rows_a)
    tb = cl.build_tokens(rows_b)
    sm = difflib.SequenceMatcher(None, ta.tokens, tb.tokens, autojunk=False)
    b2a: list[int | None] = [None] * len(tb.tokens)
    for ab in sm.get_matching_blocks():
        for k in range(ab.size):
            b2a[ab.b + k] = ab.a + k
    return rows_a, rows_b, ta, tb, b2a


def _page_pairs(rows_a, rows_b, ta, tb, b2a):
    """MCP page -> (LO page, first common row in A, first common row in B).

    The anchor of an MCP page is the LO page holding the words of its
    first matchable row (METRICHE par.3).
    """
    b_row_first_match: dict[int, int] = {}   # B row -> first matched A row
    for ti, (ri, _wi) in enumerate(tb.owner):
        if b2a[ti] is not None and ri not in b_row_first_match:
            b_row_first_match[ri] = ta.owner[b2a[ti]][0]
    a_first_row_on_page: dict[int, int] = {}
    for ri, r in enumerate(rows_a):
        a_first_row_on_page.setdefault(r.page, ri)
    b_first_row_on_page: dict[int, int] = {}
    for ri, r in enumerate(rows_b):
        b_first_row_on_page.setdefault(r.page, ri)
    pairs: dict[int, tuple[int, int, int]] = {}
    for ri, r in enumerate(rows_b):
        if ri != b_first_row_on_page.get(r.page) or ri not in b_row_first_match:
            continue
        ra = b_row_first_match[ri]
        pairs[r.page] = (rows_a[ra].page, ra, ri)
    return pairs


def _crop_from(img: np.ndarray, y_pt: float, dpi: int) -> np.ndarray:
    return img[int(round(y_pt * dpi / 72)):]


def compare_realigned(pdf_lo: Path, pdf_mcp: Path, dpi: int = 100) -> dict:
    """SSIM riallineato (METRICHE par.3).

    MCP page k is compared with the LO page containing its first row
    (M4 alignment). When the two pages do not start with the same row,
    both rasters are cropped from the first common row. Rasters that
    differ only by a MediaBox rounding artifact (SHAPE_TOL_PT, e.g.
    827 vs 828 px at 100 dpi on the same A4) are cropped to the
    common size, never resized; a real geometry difference keeps the
    page not comparable. Reports mean, median and the number of pages
    under REALIGNED_LOW — never the minimum. The ratified
    compare_pdfs() above is untouched.
    """
    rows_a, rows_b, ta, tb, b2a = _row_alignment(pdf_lo, pdf_mcp)
    pairs = _page_pairs(rows_a, rows_b, ta, tb, b2a)
    result: dict = {
        "schema": "mrp-testbench/compare-realigned",
        "version": 1,
        "pages_lo": len({r.page for r in rows_a}) or bench.pdf_pages(pdf_lo),
        "pages_mcp": len({r.page for r in rows_b}) or bench.pdf_pages(pdf_mcp),
        "pairs": [],
    }
    if not pairs:
        result.update({"mean_ssim": None, "median_ssim": None,
                       "pages_under_low": None, "pages_compared": 0})
        return result

    import shutil
    # 2026-12-11 hardening (m61-bisect, registered for ratification):
    # unique scratch per call - the shared .tmp-raster-realign carried
    # the same cross-process race class as the .tmp-raster incident
    # (two concurrent misure would poison each other's glob).
    prefix = bench.TESTBENCH / (
        f".tmp-raster-realign-{os.getpid()}-{uuid.uuid4().hex[:8]}")
    try:
        with ThreadPoolExecutor(max_workers=2) as pool:
            fa = pool.submit(bench.rasterize, pdf_lo, prefix / "ref", dpi)
            fb = pool.submit(bench.rasterize, pdf_mcp, prefix / "out", dpi)
            pngs_a, pngs_b = fa.result(), fb.result()
        scores = []
        for page_b, (page_a, ra, rb) in sorted(pairs.items()):
            if page_a > len(pngs_a) or page_b > len(pngs_b):
                continue
            img_a = ssim_mod.load_gray(pngs_a[page_a - 1])
            img_b = ssim_mod.load_gray(pngs_b[page_b - 1])
            same_start = (ra == next(
                (i for i, r in enumerate(rows_a) if r.page == page_a), None)
                and rb == next(
                    (i for i, r in enumerate(rows_b) if r.page == page_b),
                    None))
            cropped = False
            size_cropped = False
            if not same_start:
                img_a = _crop_from(img_a, rows_a[ra].y0, dpi)
                img_b = _crop_from(img_b, rows_b[rb].y0, dpi)
                h = min(img_a.shape[0], img_b.shape[0])
                w = min(img_a.shape[1], img_b.shape[1])
                img_a, img_b = img_a[:h, :w], img_b[:h, :w]
                cropped = True
            elif img_a.shape != img_b.shape:
                # Same first row: there is no alignment crop to absorb
                # a raster size difference, so before this branch a
                # one-pixel MediaBox artifact skipped EVERY page and
                # the whole document measured None (misura-38, 15 of
                # the 17 empty rows). Crop to the common size when the
                # difference stays within the artifact bound; a real
                # geometry change stays not comparable.
                tol_px = max(1, int(round(SHAPE_TOL_PT * dpi / 72)))
                dh = abs(img_a.shape[0] - img_b.shape[0])
                dw = abs(img_a.shape[1] - img_b.shape[1])
                if dh > tol_px or dw > tol_px:
                    continue
                h = min(img_a.shape[0], img_b.shape[0])
                w = min(img_a.shape[1], img_b.shape[1])
                img_a, img_b = img_a[:h, :w], img_b[:h, :w]
                size_cropped = True
            if img_a.size == 0 or img_a.shape != img_b.shape:
                continue
            if min(img_a.shape) < 8:
                # The crop left less than the SSIM window: the page is
                # not comparable (a first common row very close to the
                # bottom), skip it rather than crash.
                continue
            s = float(ssim_mod.ssim(img_a, img_b))
            scores.append(s)
            result["pairs"].append({"page_mcp": page_b, "page_lo": page_a,
                                    "ssim": round(s, 6), "cropped": cropped,
                                    "size_cropped": size_cropped})
        result["pages_compared"] = len(scores)
        if scores:
            scores_sorted = sorted(scores)
            n = len(scores_sorted)
            median = (scores_sorted[n // 2] if n % 2
                      else (scores_sorted[n // 2 - 1]
                            + scores_sorted[n // 2]) / 2)
            result.update({
                "mean_ssim": round(sum(scores) / n, 6),
                "median_ssim": round(median, 6),
                "pages_under_low": sum(1 for s in scores if s < REALIGNED_LOW),
            })
        else:
            result.update({"mean_ssim": None, "median_ssim": None,
                           "pages_under_low": None})
    finally:
        import shutil
        shutil.rmtree(prefix, ignore_errors=True)
    return result


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--refs", type=Path,
                    default=bench.TESTBENCH / "refs" / "synthetic",
                    help="reference directory (default: refs/synthetic)")
    ap.add_argument("--out", type=Path, default=None,
                    help="directory with the PDFs to compare")
    ap.add_argument("--dpi", type=int, default=100)
    ap.add_argument("--json", type=Path, default=None,
                    help="save the summary JSON here")
    ap.add_argument("--html", type=Path, default=None,
                    help="save the HTML report here (needs --images)")
    ap.add_argument("--images", type=Path, default=None,
                    help="directory for report images")
    ap.add_argument("--realigned-pair", nargs=2, type=Path, metavar=("LO", "MCP"),
                    default=None,
                    help="new mode (METRICHE par.3): realigned SSIM of one "
                         "document pair; the set comparison is not run")
    args = ap.parse_args(argv)

    if args.realigned_pair:
        pdf_lo, pdf_mcp = args.realigned_pair
        rep = compare_realigned(pdf_lo, pdf_mcp, args.dpi)
        print(f"realigned SSIM: {pdf_lo.name} vs {pdf_mcp.name}")
        print(f"  pages LO={rep['pages_lo']} MCP={rep['pages_mcp']} "
              f"compared={rep['pages_compared']}")
        if rep["mean_ssim"] is not None:
            print(f"  mean={rep['mean_ssim']:.4f} "
                  f"median={rep['median_ssim']:.4f} "
                  f"under {REALIGNED_LOW}: {rep['pages_under_low']}")
        else:
            print("  no comparable pages")
        if args.json:
            args.json.parent.mkdir(parents=True, exist_ok=True)
            args.json.write_text(json.dumps(rep, indent=2,
                                            ensure_ascii=False),
                                 encoding="utf-8")
            print(f"summary written: {args.json}")
        return 0

    if not args.out:
        ap.error("--out is required unless --realigned-pair is given")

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
