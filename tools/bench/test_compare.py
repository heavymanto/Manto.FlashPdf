# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Unit tests of the bench comparator (T03).

L1: synthetic images with known SSIM behaviour (identical, slightly
different, very different, mismatched sizes) and the document
classifier bands.

L2: hand-built PDFs with known differences compared through the real
raster pipeline (pdftoppm 100 dpi gray + SSIM per page) and the
expected classes.

The golden check "refs vs refs => everything identical" runs on the
full bench (compare.py CLI, 50 documents) and is recorded in the T03
report; it is not part of this unit suite by design (slow lane).
"""

from __future__ import annotations

import shutil
import tempfile
import unittest
from pathlib import Path

import numpy as np

import compare
import ssim as ssim_mod

# Deterministic page content: 40 text lines per page.
N_LINES = 40


def _page_lines(marker: str = "base", empty_from: int | None = None,
                change_lines: tuple[int, int] | None = None,
                word_line: int | None = None) -> list[str]:
    """Build the text lines of one page with optional known changes."""
    lines = []
    for i in range(N_LINES):
        text = (f"{marker} line {i:02d} alpha bravo charlie delta echo "
                f"foxtrot golf hotel india juliett")
        lines.append(text)
    if empty_from is not None:
        for i in range(empty_from, N_LINES):
            lines[i] = " "
    if change_lines is not None:
        lo, hi = change_lines
        for i in range(lo, hi):
            lines[i] = (f"CHANGED {i:02d} kilo lima mike november oscar "
                        f"papa quebec romeo sierra tango")
    if word_line is not None:
        lines[word_line] = lines[word_line].replace("delta", "DELTA-X")
    return lines


def _build_pdf(pages: list[list[str]],
               mediabox: tuple[float, float] = (612, 792)) -> bytes:
    """Assemble a minimal valid PDF 1.4 (Helvetica text pages).

    Object layout: 1 catalog, 2 pages, 3 font, then page+content
    pairs. Offsets are computed while assembling, so the xref table
    is always correct. The MediaBox is injectable to build pairs
    that differ only by a size artifact (realigned-mode tests).
    """
    parts: dict[int, bytes] = {}
    n = len(pages)
    kids = " ".join(f"{4 + 2 * i} 0 R" for i in range(n))
    parts[1] = b"<< /Type /Catalog /Pages 2 0 R >>"
    parts[2] = (f"<< /Type /Pages /Kids [{kids}] /Count {n} >>").encode()
    parts[3] = (b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica "
                b"/Encoding /WinAnsiEncoding >>")
    for i, lines in enumerate(pages):
        ops = ["BT", "/F1 12 Tf", "72 720 Td", "14 TL"]
        for text in lines:
            safe = text.replace("\\", r"\\").replace("(", r"\(").replace(
                ")", r"\)")
            ops.append(f"({safe}) Tj")
            ops.append("T*")
        ops.append("ET")
        stream = "\n".join(ops).encode("latin-1", "replace")
        parts[4 + 2 * i] = (
            f"<< /Type /Page /Parent 2 0 R "
            f"/MediaBox [0 0 {mediabox[0]} {mediabox[1]}] "
            f"/Contents {5 + 2 * i} 0 R "
            f"/Resources << /Font << /F1 3 0 R >> >> >>").encode()
        parts[5 + 2 * i] = (b"<< /Length " + str(len(stream)).encode()
                            + b" >>\nstream\n" + stream + b"\nendstream")

    out = bytearray(b"%PDF-1.4\n")
    offsets: dict[int, int] = {}
    for num in sorted(parts):
        offsets[num] = len(out)
        out += f"{num} 0 obj\n".encode() + parts[num] + b"\nendobj\n"
    xref_pos = len(out)
    count = max(parts) + 1
    out += f"xref\n0 {count}\n".encode()
    out += b"0000000000 65535 f \n"
    for num in range(1, count):
        out += f"{offsets[num]:010d} 00000 n \n".encode()
    out += (f"trailer\n<< /Size {count} /Root 1 0 R >>\n"
            f"startxref\n{xref_pos}\n%%EOF\n").encode()
    return bytes(out)


class SyntheticImages(unittest.TestCase):
    """L1: SSIM behaviour on synthetic images."""

    def _page(self) -> np.ndarray:
        """A page-like image: white background with text-like bars."""
        img = np.full((400, 300), 255, dtype=np.uint8)
        for row in range(0, 400, 12):
            img[row:row + 5, 20:280] = 40  # text lines
        return img

    def test_identical_images_score_one(self):
        img = self._page()
        self.assertEqual(ssim_mod.ssim(img, img), 1.0)

    def test_slight_difference_stays_identico(self):
        a = self._page()
        b = a.copy()
        b[100:105, 150:200] = 70  # one word-like smudge
        th = compare.load_thresholds()
        score = ssim_mod.ssim(a, b)
        self.assertGreaterEqual(score, th["ssim_identico"])
        self.assertEqual(compare.classify_document(score, True),
                         "identico")

    def test_heavy_difference_falls_below_accettabile(self):
        a = self._page()
        b = a.copy()
        b[200:, :] = 255 - b[200:, :]  # lower half inverted
        th = compare.load_thresholds()
        score = ssim_mod.ssim(a, b)
        self.assertLess(score, th["ssim_accettabile"])
        self.assertEqual(compare.classify_document(score, True),
                         "diverso")

    def test_shape_mismatch_is_rejected(self):
        a = self._page()
        b = a[:200, :]
        with self.assertRaises(ValueError):
            ssim_mod.ssim(a, b)


class ClassifyDocument(unittest.TestCase):
    """L1: classifier bands and the page-count gate."""

    def test_bands(self):
        self.assertEqual(compare.classify_document(1.0, True), "identico")
        self.assertEqual(compare.classify_document(0.985, True),
                         "identico")
        self.assertEqual(compare.classify_document(0.95, True),
                         "accettabile")
        self.assertEqual(compare.classify_document(0.5, True), "diverso")

    def test_page_count_gate_forces_diverso(self):
        self.assertEqual(compare.classify_document(1.0, False), "diverso")


class HandmadePdfPairs(unittest.TestCase):
    """L2: known-difference PDFs through the real raster pipeline."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp(prefix="mrp-t03-"))
        cls.pdfs = {
            "a1": _build_pdf([_page_lines("AAA")]),
            "a1_copy": _build_pdf([_page_lines("AAA")]),
            "a1_word": _build_pdf([_page_lines("AAA",
                                               word_line=20)]),
            "a1_block": _build_pdf([_page_lines(
                "AAA", change_lines=(15, 21))]),
            "a1_half": _build_pdf([_page_lines("AAA", empty_from=20)]),
            "a2": _build_pdf([_page_lines("AAA"),
                              _page_lines("BBB")]),
            "a3": _build_pdf([_page_lines("AAA"),
                              _page_lines("BBB"),
                              _page_lines("CCC")]),
        }
        for name, data in cls.pdfs.items():
            (cls.tmp / f"{name}.pdf").write_bytes(data)
        cls.thresholds = compare.load_thresholds()

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def _compare(self, name_a: str, name_b: str) -> dict:
        return compare.compare_pdfs(
            self.tmp / f"{name_a}.pdf", self.tmp / f"{name_b}.pdf",
            self.thresholds)

    def test_same_content_is_identico_with_ssim_one(self):
        result = self._compare("a1", "a1_copy")
        self.assertEqual(result["class"], "identico")
        self.assertEqual(result["min_ssim"], 1.0)
        self.assertTrue(result["text_equal"])
        self.assertTrue(result["pdf_bytes_equal"])

    def test_one_word_change_stays_identico_but_text_differs(self):
        result = self._compare("a1", "a1_word")
        self.assertEqual(result["class"], "identico")
        self.assertFalse(result["text_equal"])

    def test_block_change_is_accettabile(self):
        result = self._compare("a1", "a1_block")
        self.assertEqual(result["class"], "accettabile")

    def test_half_page_missing_is_diverso(self):
        result = self._compare("a1", "a1_half")
        self.assertEqual(result["class"], "diverso")

    def test_page_count_mismatch_is_gate(self):
        result = self._compare("a2", "a3")
        self.assertEqual(result["class"], "diverso")
        self.assertNotEqual(result["pages_a"], result["pages_b"])

    def test_image_saving_writes_ref_out_diff(self):
        # Regression case for the AttributeError found by the golden
        # run (numpy array has no .save): the report path must write
        # three PNGs per page.
        save_dir = self.tmp / "saved-images"
        result = compare.compare_pdfs(
            self.tmp / "a1.pdf", self.tmp / "a1_word.pdf",
            self.thresholds, save_dir=save_dir)
        self.assertEqual(result["class"], "identico")
        for kind in ("ref", "out", "diff"):
            path = save_dir / f"page-001-{kind}.png"
            self.assertTrue(path.exists(), f"missing {path}")
            with path.open("rb") as fh:
                self.assertEqual(fh.read(8)[:4], b"\x89PNG")


class RealignedMode(unittest.TestCase):
    """L2: compare_realigned size-artifact handling (misura-38 fix).

    Regression of the 15 empty ssim_riall_media rows: pages that
    start with the same row but differ by a one-pixel MediaBox
    rounding artifact were all skipped, so the document measured
    None. The artifact is absorbed by cropping to the common size
    (never resizing); a real geometry difference stays not
    comparable (None is the honest datum).
    """

    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp(prefix="mrp-realign-"))
        base = _page_lines("AAA")
        cls.pairs = {
            # identical content, identical MediaBox
            "same": (_build_pdf([base]), _build_pdf([base])),
            # identical content, MediaBox 1 pt wider (the artifact)
            "artifact": (_build_pdf([base]),
                        _build_pdf([base], mediabox=(613, 792))),
            # identical content, MediaBox 72 pt narrower (real
            # geometry difference, far beyond SHAPE_TOL_PT)
            "geometry": (_build_pdf([base]),
                         _build_pdf([base], mediabox=(540, 792))),
        }
        for name, (a, b) in cls.pairs.items():
            (cls.tmp / f"{name}-lo.pdf").write_bytes(a)
            (cls.tmp / f"{name}-mcp.pdf").write_bytes(b)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def _realigned(self, name: str) -> dict:
        return compare.compare_realigned(self.tmp / f"{name}-lo.pdf",
                                         self.tmp / f"{name}-mcp.pdf")

    def test_identical_pair_measures_one(self):
        result = self._realigned("same")
        self.assertIsNotNone(result["mean_ssim"])
        self.assertEqual(result["pages_compared"], 1)
        self.assertEqual(result["mean_ssim"], 1.0)
        pair = result["pairs"][0]
        self.assertFalse(pair["cropped"])
        self.assertFalse(pair["size_cropped"])

    def test_one_pixel_artifact_is_cropped_and_measured(self):
        result = self._realigned("artifact")
        self.assertIsNotNone(result["mean_ssim"],
                             "a MediaBox rounding artifact must not "
                             "turn the document into None")
        self.assertEqual(result["pages_compared"], 1)
        th = compare.load_thresholds()
        self.assertGreaterEqual(result["mean_ssim"],
                                th["ssim_identico"])
        pair = result["pairs"][0]
        self.assertFalse(pair["cropped"])
        self.assertTrue(pair["size_cropped"])

    def test_real_geometry_difference_stays_not_comparable(self):
        result = self._realigned("geometry")
        self.assertIsNone(result["mean_ssim"],
                          "a real page-size difference is not "
                          "comparable: None is the honest datum")
        self.assertEqual(result["pages_compared"], 0)


if __name__ == "__main__":
    unittest.main()
