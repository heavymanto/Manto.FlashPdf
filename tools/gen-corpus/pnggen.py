# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Deterministic PNG generation for the MRP synthetic corpus.

Every image is produced from fixed parameters only (no RNG, no clock),
so the same call always returns the same bytes.
"""
import struct
import zlib


def _chunk(tag: bytes, data: bytes) -> bytes:
    body = tag + data
    return (struct.pack(">I", len(data)) + body
            + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF))


def _png(width: int, height: int, rows) -> bytes:
    """rows: iterable of `width`-pixel rows, each a sequence of (r, g, b)."""
    raw = b"".join(b"\x00" + b"".join(bytes(px) for px in row) for row in rows)
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", ihdr)
            + _chunk(b"IDAT", zlib.compress(raw, 9)) + _chunk(b"IEND", b""))


def solid(width: int, height: int, rgb) -> bytes:
    """A plain color rectangle with a thin darker border."""
    border = tuple(max(0, c - 70) for c in rgb)
    rows = []
    for y in range(height):
        if y in (0, height - 1):
            row = [border] * width
        else:
            row = [border] + [rgb] * (width - 2) + [border]
        rows.append(row)
    return _png(width, height, rows)


def product(width: int, height: int, rgb) -> bytes:
    """Product-like placeholder: solid block inside a white frame."""
    light = tuple(min(255, c + 45) for c in rgb)
    dark = (40, 40, 40)
    rows = []
    for y in range(height):
        row = []
        for x in range(width):
            inset = 6 <= x < width - 6 and 6 <= y < height - 6
            inner = 16 <= x < width - 16 and 16 <= y < height - 16
            if inset and inner:
                row.append(light if (x + y) % 9 else rgb)
            elif inset:
                row.append(rgb)
            else:
                row.append(dark if (x in (5, width - 7) or y in (5, height - 7)) else (250, 250, 248))
        rows.append(row)
    return _png(width, height, rows)


def barchart(width: int, height: int, bars, bg=(252, 252, 250)) -> bytes:
    """Simple bar chart: values 0..1, one color per bar, framed axes."""
    axis = (60, 60, 60)
    colors = [(31, 119, 180), (255, 127, 14), (44, 160, 44),
              (214, 39, 40), (148, 103, 189), (227, 119, 194)]
    left, bottom, top = 42, height - 30, 16
    plot_h = bottom - top
    n = len(bars)
    slot = (width - left - 14) / n
    bar_w = int(slot * 0.62)
    rows = []
    for y in range(height):
        row = []
        for x in range(width):
            if x == left or y == bottom:
                row.append(axis)
            elif x < left or y > bottom or y < top:
                row.append(bg)
            else:
                color = bg
                for i, v in enumerate(bars):
                    x0 = int(left + 8 + i * slot)
                    if x0 <= x < x0 + bar_w:
                        bar_top = int(bottom - v * plot_h)
                        if y >= bar_top:
                            color = colors[i % len(colors)]
                        break
                row.append(color)
        rows.append(row)
    return _png(width, height, rows)


def formula(width: int, height: int) -> bytes:
    """Formula-like placeholder: dark bars of varying width on white."""
    ink = (30, 30, 30)
    bars = [(0.05, 0.22), (0.30, 0.13), (0.47, 0.31), (0.82, 0.18),
            (0.05, 0.60), (0.36, 0.24), (0.66, 0.12), (0.82, 0.42)]
    rows = []
    for y in range(height):
        row = []
        for x in range(width):
            fx, fy = x / width, y / height
            color = (255, 255, 255)
            for bx, by in bars:
                if bx <= fx < bx + by * 0.5 and abs(fy - by) < 0.06:
                    color = ink
                    break
            row.append(color)
        rows.append(row)
    return _png(width, height, rows)


def signature(width: int, height: int) -> bytes:
    """Signature-like placeholder: deterministic ink strokes on white."""
    ink = (25, 25, 35)
    white = (255, 255, 255)
    strokes = [
        [(0.06, 0.55), (0.16, 0.20), (0.24, 0.72), (0.33, 0.35)],
        [(0.38, 0.62), (0.52, 0.18), (0.60, 0.70)],
        [(0.64, 0.55), (0.78, 0.28), (0.90, 0.60)],
        [(0.10, 0.80), (0.55, 0.76), (0.88, 0.82)],
    ]
    grid = [[white] * width for _ in range(height)]

    def draw_line(x0, y0, x1, y1):
        steps = max(abs(x1 - x0), abs(y1 - y0), 1)
        for s in range(steps + 1):
            x = int(x0 + (x1 - x0) * s / steps)
            y = int(y0 + (y1 - y0) * s / steps)
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    gx, gy = x + dx, y + dy
                    if 0 <= gx < width and 0 <= gy < height:
                        grid[gy][gx] = ink

    for stroke in strokes:
        pts = [(int(px * width), int(py * height)) for px, py in stroke]
        for a, b in zip(pts, pts[1:]):
            draw_line(a[0], a[1], b[0], b[1])
    return _png(width, height, grid)
