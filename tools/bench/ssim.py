# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""SSIM for the MantoConvertPdf test bench (Wang et al. 2004).

Parameters are fixed by the bench protocol and mirrored in the
environment manifest:

  * 8-bit grayscale rasters (pdftoppm -gray)
  * 8x8 uniform window, pixel stride
  * C1 = (K1*L)^2, C2 = (K2*L)^2 with K1=0.01, K2=0.03, L=255

The per-document score used by the bench is the MINIMUM per-page SSIM
(plan 4.4: the worst page decides the class).
"""

from __future__ import annotations

import numpy as np
from PIL import Image


def load_gray(path) -> np.ndarray:
    """Load a raster as an 8-bit grayscale numpy array."""
    with Image.open(path) as im:
        return np.asarray(im.convert("L"), dtype=np.uint8)


def _box(x: np.ndarray, w: int) -> np.ndarray:
    """Sum over every w*w window, via integral image (cumsum).

    Output shape is (H - w + 1, W - w + 1); entry (i, j) is the sum of
    x[i:i+w, j:j+w].
    """
    c = np.cumsum(np.cumsum(x, axis=0, dtype=np.float64), axis=1)
    c = np.pad(c, ((1, 0), (1, 0)))
    return c[w:, w:] - c[:-w, w:] - c[w:, :-w] + c[:-w, :-w]


def ssim(a: np.ndarray, b: np.ndarray, win: int = 8,
         k1: float = 0.01, k2: float = 0.03, l: float = 255.0) -> float:
    """Mean SSIM between two equally shaped grayscale images."""
    if a.shape != b.shape:
        raise ValueError(f"shape mismatch: {a.shape} vs {b.shape}")
    if a.ndim != 2:
        raise ValueError("expected 2-D grayscale arrays")
    if min(a.shape) < win:
        raise ValueError(f"image {a.shape} smaller than window {win}")

    x = a.astype(np.float64)
    y = b.astype(np.float64)
    n = float(win * win)
    mx = _box(x, win) / n
    my = _box(y, win) / n
    vx = _box(x * x, win) / n - mx * mx
    vy = _box(y * y, win) / n - my * my
    cov = _box(x * y, win) / n - mx * my

    c1 = (k1 * l) ** 2
    c2 = (k2 * l) ** 2
    num = (2.0 * mx * my + c1) * (2.0 * cov + c2)
    den = (mx * mx + my * my + c1) * (vx + vy + c2)
    return float((num / den).mean())
