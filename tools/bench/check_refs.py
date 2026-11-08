# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Validate the reference sets of the bench (T02, multi-tier in T04).

The golden master is immutable (plan 4.2/4.5): references are
generated ONCE by make_refs.py for the pinned LibreOffice version and
must never be touched again. This checker is the permanent test of
that contract.

Every tier owns its manifest: <refs>/manifest-<tier>.json. By default
the checker discovers and validates ALL of them: the check passes
only when every tier manifest is found, parses, and matches the PDFs
on disk. With --manifest it validates exactly one manifest instead.
It fails (exit 1) when:

  * no manifest-*.json exists in the refs root (and no --manifest);
  * a manifest does not exist or is not valid JSON;
  * the schema name/version is wrong;
  * a recorded PDF is missing from refs/<tier>/;
  * refs/<tier>/ contains PDFs that are not in the manifest;
  * any PDF sha256 or size differs from the manifest (accidental
    touch, partial regeneration, corruption);
  * the LibreOffice version of the refs does not match the one pinned
    in the environment manifest (stale refs after a LO upgrade, i.e.
    a missing re-baseline).

Exit 0 means: every validated reference set is exactly the recorded
one.

Migration note (T04): the original single manifest refs/manifest.json
of the synthetic tier was renamed to manifest-synthetic.json with the
PDFs untouched; --manifest still accepts any explicit path, including
the legacy name.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import bench

REFS_SCHEMA = "mrp-testbench/refs-manifest"
REFS_VERSION = 1


def check_one(manifest_path: Path, refs_root: Path,
              env_manifest: Path) -> tuple[list[str], list[tuple[bool, str]], int]:
    """Validate ONE tier manifest; returns (problems, (ok, label)
    check lines, number of recorded PDFs)."""
    problems: list[str] = []

    if not manifest_path.exists():
        print(f"REFS CHECK FAILED: manifest not found: {manifest_path}")
        print("Generate the reference set with make_refs.py (T02).")
        return ([f"manifest not found: {manifest_path}"], [], 0)
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, UnicodeDecodeError) as e:
        return ([f"manifest is not valid JSON/UTF-8: {e}"], [], 0)

    if manifest.get("schema") != REFS_SCHEMA:
        problems.append(f"schema is {manifest.get('schema')!r}, "
                        f"expected {REFS_SCHEMA!r}")
    if manifest.get("version") != REFS_VERSION:
        problems.append(f"version is {manifest.get('version')!r}, "
                        f"expected {REFS_VERSION}")

    tier = manifest.get("tier")
    if not isinstance(tier, str) or not tier:
        problems.append("tier missing or empty")
        return (problems, [], 0)

    files = manifest.get("files")
    if not isinstance(files, list) or not files:
        problems.append("files list missing or empty")
        return (problems, [], 0)

    tier_dir = refs_root / tier
    if not tier_dir.is_dir():
        problems.append(f"tier directory missing: {tier_dir}")

    checks: list[tuple[bool, str]] = []
    recorded: dict[str, dict] = {}
    for entry in files:
        name = entry.get("name")
        if not name or name in recorded:
            problems.append(f"bad or duplicate entry name: {name!r}")
            continue
        recorded[name] = entry

    if tier_dir.is_dir():
        on_disk = {p.name for p in tier_dir.iterdir()
                   if p.suffix.lower() == ".pdf"}
        missing = sorted(set(recorded) - on_disk)
        extra = sorted(on_disk - set(recorded))
        if missing:
            problems.append(f"recorded PDFs missing from {tier}: "
                            f"{missing[:5]} ({len(missing)} total)")
        if extra:
            problems.append(f"unrecorded PDFs in {tier}: "
                            f"{extra[:5]} ({len(extra)} total)")
        checks.append((not missing and not extra,
                       f"[{tier}] file set: {len(recorded)} recorded, "
                       f"{len(on_disk)} on disk"))

        for name in sorted(set(recorded) & on_disk):
            pdf = tier_dir / name
            entry = recorded[name]
            live_sha = bench.sha256_file(pdf)
            live_size = pdf.stat().st_size
            if live_sha != entry.get("sha256"):
                problems.append(f"sha256 mismatch: {name} "
                                f"(manifest {entry.get('sha256')[:16]}... "
                                f"vs live {live_sha[:16]}...)")
            if live_size != entry.get("bytes"):
                problems.append(f"size mismatch: {name} "
                                f"(manifest {entry.get('bytes')} "
                                f"vs live {live_size})")
        checks.append((not any("mismatch" in p for p in problems),
                       f"[{tier}] sha256+size of {len(recorded)} PDFs"))

    # LibreOffice pinned in the environment vs the refs generation.
    try:
        env = json.loads(env_manifest.read_text(encoding="utf-8"))
        env_lo = env["libreoffice"]["version"]
        refs_lo = manifest.get("libreoffice", {}).get("version")
        if refs_lo is None:
            problems.append("refs manifest does not record the "
                            "LibreOffice version")
        elif refs_lo != env_lo:
            problems.append(f"LibreOffice version mismatch: refs built "
                            f"with {refs_lo}, environment pinned to "
                            f"{env_lo} -> re-baseline required (plan 4.5)")
        checks.append((refs_lo == env_lo,
                       f"[{tier}] LibreOffice version {refs_lo} == "
                       f"environment pin {env_lo}"))
    except (OSError, json.JSONDecodeError, KeyError) as e:
        problems.append(f"cannot cross-check environment manifest: {e}")

    labels = checks
    return (problems, labels, len(recorded))


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--refs", type=Path,
                    default=bench.TESTBENCH / "refs")
    ap.add_argument("--manifest", type=Path, default=None,
                    help="validate exactly this manifest instead of "
                         "discovering every <refs>/manifest-*.json")
    ap.add_argument("--env-manifest", type=Path,
                    default=bench.TESTBENCH / "manifest-ambiente.json")
    args = ap.parse_args(argv)

    if args.manifest is not None:
        manifests = [args.manifest]
    else:
        manifests = sorted(args.refs.glob("manifest-*.json"))
        if not manifests:
            print(f"REFS CHECK FAILED: no manifest-*.json in "
                  f"{args.refs}")
            print("Generate reference sets with make_refs.py (T02) - "
                  "one manifest per tier.")
            return 1

    all_problems: list[str] = []
    total_pdfs = 0
    for manifest_path in manifests:
        problems, checks, n = check_one(manifest_path, args.refs,
                                        args.env_manifest)
        for ok, label in checks:
            print(f"  {'ok  ' if ok else 'FAIL'} {label}")
        all_problems += problems
        total_pdfs += n

    if all_problems:
        return _report(all_problems)
    tiers = ", ".join(
        p.stem[len("manifest-"):] if p.stem.startswith("manifest-")
        else p.name
        for p in manifests)
    print(f"\nREFS CHECK OK: {len(manifests)} tier manifest(s) "
          f"[{tiers}] match the recorded reference sets "
          f"({total_pdfs} PDFs)")
    return 0


def _report(problems: list[str]) -> int:
    print(f"\nREFS CHECK FAILED ({len(problems)} problems):")
    for p in problems:
        print("  - " + p)
    return 1


if __name__ == "__main__":
    sys.exit(main())
