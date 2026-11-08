# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Generate the testbench environment manifest (T00).

Records everything the bench needs to be reproducible: LibreOffice and
poppler versions and paths, OS, Python, the raster/SSIM protocol
constants, the 4.4 thresholds and the sha256 of every installed font
file. Output: <root>/testbench/manifest-ambiente.json (outside the
repository, like all bench data).

The companion validator is check_env.py.
"""

from __future__ import annotations

import argparse
import json
import platform
import sys
from datetime import datetime
from pathlib import Path

import bench

MANIFEST_SCHEMA = "mrp-testbench/env-manifest"
MANIFEST_VERSION = 1

# Bench protocol constants (plan 4.3/4.4): the manifest is their single
# recorded source, and check_env.py enforces them.
RASTER_DPI = 100
SSIM_WINDOW = 8
SSIM_K1 = 0.01
SSIM_K2 = 0.03
SSIM_L = 255
SSIM_IDENTICO = 0.98
SSIM_ACCETTABILE = 0.93


def build_manifest() -> dict:
    lo_short, lo_full = bench.lo_version()
    poppler = bench.poppler_bin()
    fonts = bench.font_inventory()
    return {
        "schema": MANIFEST_SCHEMA,
        "version": MANIFEST_VERSION,
        "generated": datetime.now().astimezone().isoformat(timespec="seconds"),
        "machine": {
            "hostname": platform.node(),
            "platform": platform.platform(),
        },
        "os": {
            "system": platform.system(),
            "release": platform.release(),
            "version": platform.version(),
            "arch": platform.machine(),
        },
        "libreoffice": {
            "version": lo_short,
            "full": lo_full,
            "path": str(bench.LO_EXE),
        },
        "poppler": {
            "version": bench.poppler_version(),
            "pdftoppm": str(poppler / "pdftoppm.exe"),
            "pdftotext": str(poppler / "pdftotext.exe"),
        },
        "python": {
            "version": platform.python_version(),
        },
        "raster": {
            "dpi": RASTER_DPI,
            "mode": "gray",
            "format": "png",
            "tool": "pdftoppm",
        },
        "ssim": {
            "window": SSIM_WINDOW,
            "k1": SSIM_K1,
            "k2": SSIM_K2,
            "l": SSIM_L,
            "implementation": "tools/bench/ssim.py (numpy, Wang 2004)",
        },
        "thresholds": {
            "ssim_identico": SSIM_IDENTICO,
            "ssim_accettabile": SSIM_ACCETTABILE,
            "source": "piano 4.4: punti di partenza, tarati a T03",
        },
        "fonts": {
            "dirs": [str(d) for d in bench.font_dirs()],
            "count": len(fonts),
            "files": fonts,
        },
    }


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", type=Path,
                    default=bench.TESTBENCH / "manifest-ambiente.json")
    args = ap.parse_args(argv)

    manifest = build_manifest()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False),
        encoding="utf-8")

    # Re-load and sanity check what was just written.
    reloaded = json.loads(args.out.read_text(encoding="utf-8"))
    if reloaded != manifest:
        print("ERROR: manifest round-trip mismatch")
        return 1
    print(f"manifest written: {args.out}")
    print(f"  LibreOffice {manifest['libreoffice']['version']}")
    print(f"  poppler {manifest['poppler']['version']} "
          f"({manifest['poppler']['pdftoppm']})")
    print(f"  fonts hashed: {manifest['fonts']['count']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
