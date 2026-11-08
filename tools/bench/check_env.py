# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Validate the testbench environment manifest (T00).

Fails (exit 1) when:
  * the manifest file does not exist;
  * any required field is missing or empty;
  * the live environment no longer matches the recorded one:
    LibreOffice/poppler versions and paths, OS/machine, protocol
    constants, or any font file added/removed/changed on disk.

Exit 0 means: the bench environment is exactly the recorded one.
"""

from __future__ import annotations

import argparse
import json
import platform
import sys
from pathlib import Path

import bench

# Expected manifest shape. Leaves are (type, non-empty?) and nested
# dicts are walked recursively. This is the "fails if a field is
# missing" contract of T00 RED (b).
SPEC: dict = {
    "schema": str,
    "version": int,
    "generated": str,
    "machine": {"hostname": str, "platform": str},
    "os": {"system": str, "release": str, "version": str, "arch": str},
    "libreoffice": {"version": str, "full": str, "path": str},
    "poppler": {"version": str, "pdftoppm": str, "pdftotext": str},
    "python": {"version": str},
    "raster": {"dpi": int, "mode": str, "format": str, "tool": str},
    "ssim": {"window": int, "k1": float, "k2": float, "l": int,
             "implementation": str},
    "thresholds": {"ssim_identico": float, "ssim_accettabile": float},
    "fonts": {"dirs": list, "count": int, "files": list},
}

# Protocol constants the manifest must carry (plan 4.3/4.4).
EXPECTED_DPI = 100
EXPECTED_SSIM = {"window": 8, "k1": 0.01, "k2": 0.03, "l": 255}


def _walk(spec: dict, data, path: str, missing: list[str]) -> None:
    for key, want in spec.items():
        here = f"{path}.{key}" if path else key
        if not isinstance(data, dict) or key not in data or data[key] is None:
            missing.append(here)
            continue
        value = data[key]
        if isinstance(want, dict):
            _walk(want, value, here, missing)
        elif want is str and (not isinstance(value, str) or not value.strip()):
            missing.append(here)
        elif want is int and not (isinstance(value, int)
                                  and not isinstance(value, bool)):
            missing.append(here)
        elif want is float and not (isinstance(value, (int, float))
                                    and not isinstance(value, bool)):
            missing.append(here)
        elif want is list and not (isinstance(value, list) and value):
            missing.append(here)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--manifest", type=Path,
                    default=bench.TESTBENCH / "manifest-ambiente.json")
    args = ap.parse_args(argv)

    problems: list[str] = []

    if not args.manifest.exists():
        print(f"ENV CHECK FAILED: manifest not found: {args.manifest}")
        print("Generate it with make_env_manifest.py (T00).")
        return 1
    try:
        manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, UnicodeDecodeError) as e:
        print(f"ENV CHECK FAILED: manifest is not valid JSON/UTF-8: {e}")
        return 1

    # 1. Schema: every required field present and non-empty.
    missing: list[str] = []
    _walk(SPEC, manifest, "", missing)
    if missing:
        problems.append(f"missing or empty fields: {missing}")

    checks: list[tuple[bool, str]] = []

    # 2. Live LibreOffice.
    if not missing:
        lo_short, _ = bench.lo_version()
        checks.append((
            manifest["libreoffice"]["version"] == lo_short,
            f"LibreOffice version {manifest['libreoffice']['version']} "
            f"== live {lo_short}"))
        checks.append((
            Path(manifest["libreoffice"]["path"]).exists(),
            f"LibreOffice path exists: {manifest['libreoffice']['path']}"))

        # 3. Live poppler.
        live_poppler = bench.poppler_version()
        checks.append((
            manifest["poppler"]["version"] == live_poppler,
            f"poppler version {manifest['poppler']['version']} "
            f"== live {live_poppler}"))
        for tool in ("pdftoppm", "pdftotext"):
            checks.append((
                Path(manifest["poppler"][tool]).exists(),
                f"poppler {tool} exists: {manifest['poppler'][tool]}"))

        # 4. Live OS and machine.
        checks.append((
            manifest["os"]["version"] == platform.version()
            and manifest["os"]["release"] == platform.release()
            and manifest["os"]["system"] == platform.system()
            and manifest["os"]["arch"] == platform.machine(),
            f"OS matches live: {manifest['os']['system']} "
            f"{manifest['os']['release']} ({manifest['os']['version']})"))
        checks.append((
            manifest["machine"]["hostname"] == platform.node(),
            f"hostname matches live: {manifest['machine']['hostname']}"))

        # 5. Protocol constants and thresholds.
        th = manifest["thresholds"]
        th_ok = (0 < th["ssim_accettabile"] < th["ssim_identico"] <= 1.0)
        checks.append((th_ok,
                       f"thresholds coherent: identico {th['ssim_identico']}, "
                       f"accettabile {th['ssim_accettabile']}"))
        checks.append((
            manifest["raster"]["dpi"] == EXPECTED_DPI,
            f"raster dpi == {EXPECTED_DPI} (piano 4.3)"))
        ssim_ok = all(manifest["ssim"][k] == v
                      for k, v in EXPECTED_SSIM.items())
        checks.append((ssim_ok,
                       f"ssim constants == {EXPECTED_SSIM}"))

        # 6. Fonts: full re-inventory and exact comparison.
        live = {(f["dir"], f["name"]): f for f in bench.font_inventory()}
        recorded = {(f["dir"], f["name"]): f
                    for f in manifest["fonts"]["files"]}
        gone = sorted(set(recorded) - set(live))
        added = sorted(set(live) - set(recorded))
        changed = sorted(
            k for k in set(recorded) & set(live)
            if recorded[k]["sha256"] != live[k]["sha256"]
            or recorded[k]["bytes"] != live[k]["bytes"])
        if gone:
            problems.append(f"fonts removed since manifest: "
                            f"{[f'{d}/{n}' for d, n in gone][:5]} "
                            f"({len(gone)} total)")
        if added:
            problems.append(f"fonts added since manifest: "
                            f"{[f'{d}/{n}' for d, n in added][:5]} "
                            f"({len(added)} total)")
        if changed:
            problems.append(f"fonts changed since manifest: "
                            f"{[f'{d}/{n}' for d, n in changed][:5]} "
                            f"({len(changed)} total)")
        checks.append((
            manifest["fonts"]["count"] == len(live),
            f"font count {manifest['fonts']['count']} == live {len(live)}"))

    for ok, label in checks:
        print(f"  {'ok  ' if ok else 'FAIL'} {label}")
        if not ok:
            problems.append(f"check failed: {label}")

    if problems:
        print(f"\nENV CHECK FAILED ({len(problems)} problems):")
        for p in problems:
            print("  - " + p)
        return 1
    print("\nENV CHECK OK: bench environment matches the manifest")
    return 0


if __name__ == "__main__":
    sys.exit(main())
