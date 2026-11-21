# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""L4 performance baseline, batch mode (T14 gate Q6): MantoConvertPdf batch vs
the golden master LibreOffice on the same documents, same machine,
same protocol.

Document set: the whole certified corpus of the four tiers (78
documents) - the batch exists to convert many files, so the batch
baseline measures the whole corpus, unlike the per-invocation
baseline of T12 (29 documents, one MantoConvertPdf-CLI call each).

Protocol:
* MantoConvertPdf: one batch invocation per tier (`mrp <tier-dir> --out-dir
  <scratch>`), release build, wall time per invocation via
  perf_counter, guarded against a stale binary (mtime vs the newest
  .rs under crates/). The font scan amortizes inside each
  invocation (one engine per batch, I-12).
* LibreOffice: one headless soffice.com invocation with a fresh
  cold profile converting all 78 documents (bench.convert_with_lo)
  - the golden master conversion path of the bench (T02).

Both converters write to scratch render directories; nothing in
testbench/refs or testbench/corpus is touched. The report is
written to testbench/reports/l4-batch-baseline.txt. Measurement
only: the exit code is 0 when both converters processed all the
documents.

Usage: python -X utf8 tools/bench/baseline_l4_batch.py
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import bench  # noqa: E402

TIERS = ["features", "synthetic", "laundered", "stress"]

CONVERTER_EXE = bench.BUILD / "target" / "release" / "MantoConvertPdf-CLI.exe"
CONVERTER_OUT = bench.TESTBENCH / "render" / "l4-batch-converter"
LO_OUT = bench.TESTBENCH / "render" / "l4-batch-lo"
LO_PROFILE = bench.TESTBENCH / ".profiles" / "l4-batch-baseline"
REPORT = bench.TESTBENCH / "reports" / "l4-batch-baseline.txt"


def check_binary() -> None:
    """Anti-stale guard: the release binary must be at least as new as
    the newest Rust source under crates/."""
    if not CONVERTER_EXE.exists():
        sys.exit(f"ERROR: {CONVERTER_EXE} not found: build it with "
                 "'cargo build --release -p cli'")
    newest_rs = max(p.stat().st_mtime
                    for p in (bench.GIT / "crates").rglob("*.rs"))
    if CONVERTER_EXE.stat().st_mtime < newest_rs:
        sys.exit(f"ERROR: {CONVERTER_EXE} is older than the newest .rs under "
                 "crates/: rebuild it with 'cargo build --release -p cli' "
                 "before running the baseline")


def corpus_docs() -> list[Path]:
    """Every .docx of the four certified tiers, lexicographic order."""
    docs: list[Path] = []
    for tier in TIERS:
        docs.extend(sorted((bench.TESTBENCH / "corpus" / tier).glob("*.docx")))
    return docs


def run_converter_batches() -> tuple[list[tuple[str, int, float]], int]:
    """One batch invocation per tier; wall time and row count each.

    Returns (per-tier rows, failed rows). The per-document mean comes
    from the batch JSON report (the engine-side `ms`), which excludes
    the font scan of the first invocation: both numbers are reported.
    """
    rows: list[tuple[str, int, float]] = []
    failed = 0
    for tier in TIERS:
        tier_dir = bench.TESTBENCH / "corpus" / tier
        tier_out = CONVERTER_OUT / tier
        tier_out.mkdir(parents=True, exist_ok=True)
        report_path = tier_out / "report.json"
        start = time.perf_counter()
        proc = subprocess.run(
            [str(CONVERTER_EXE), str(tier_dir),
             "--out-dir", str(tier_out),
             "--report", str(report_path)],
            capture_output=True, text=True, timeout=1800,
        )
        elapsed = time.perf_counter() - start
        if proc.returncode != 0:
            sys.exit(f"ERROR: MantoConvertPdf-CLI batch failed on {tier}: "
                     f"rc={proc.returncode} {proc.stderr.strip()[-300:]}")
        import json
        report = json.loads(report_path.read_text(encoding="utf-8"))
        failed += report["failed"]
        rows.append((tier, report["total"], elapsed))
    return rows, failed


def run_lo(docx_files: list[Path]) -> float:
    """One cold-profile headless invocation over all documents."""
    shutil.rmtree(LO_PROFILE, ignore_errors=True)
    result = bench.convert_with_lo(docx_files, LO_OUT, LO_PROFILE,
                                   timeout_s=3600)
    if result["failed"]:
        sys.exit(f"ERROR: LibreOffice failed on {result['failed']}")
    return result["seconds"]


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    check_binary()
    shutil.rmtree(CONVERTER_OUT, ignore_errors=True)
    shutil.rmtree(LO_OUT, ignore_errors=True)
    CONVERTER_OUT.mkdir(parents=True, exist_ok=True)
    LO_OUT.mkdir(parents=True, exist_ok=True)

    docs = corpus_docs()
    batch_rows, failed = run_converter_batches()
    if failed:
        sys.exit(f"ERROR: {failed} batch rows failed")
    lo_seconds = run_lo(docs)

    total = sum(count for _, count, _ in batch_rows)
    converter_total = sum(elapsed for _, _, elapsed in batch_rows)
    lo_mean = lo_seconds / len(docs)
    ratio = lo_seconds / converter_total
    slowest = max(batch_rows, key=lambda row: row[2])

    lines = [
        "# MantoConvertPdf testbench - L4 performance baseline, batch mode (T14 Q6)",
        "# GENERATED by tools/bench/baseline_l4_batch.py - DO NOT EDIT.",
        "# Protocol: the whole certified corpus (4 tiers, 78 documents),",
        "# same machine. MantoConvertPdf = release build, one batch invocation per",
        "# tier (MantoConvertPdf-CLI <tier-dir> --out-dir <scratch> --report <json>): the",
        "# font scan amortizes inside each invocation; LibreOffice =",
        "# golden master 26.2.6.3, one headless soffice.com invocation",
        "# with a fresh cold profile over all the documents.",
        f"# Generated {datetime.now():%Y-%m-%d %H:%M}",
        f"# documents: {total}",
        f"# MantoConvertPdf batch total: {converter_total:.3f} s"
        f"   mean: {converter_total / total:.3f} s/doc"
        f"   slowest tier: {slowest[0]} {slowest[2]:.3f} s",
        f"# LibreOffice total: {lo_seconds:.3f} s   mean: {lo_mean:.3f}"
        " s/doc",
        f"# ratio LO/MantoConvertPdf (total): {ratio:.1f}x",
        "# per-tier batch wall time (s, invocation side):",
    ]
    for tier, count, elapsed in batch_rows:
        lines.append(f"T {tier} docs={count} {elapsed:.3f}")
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    REPORT.write_text("\n".join(lines) + "\n", encoding="utf-8")

    print(f"documents: {total}")
    print(f"MantoConvertPdf batch total: {converter_total:.3f} s "
          f"(mean {converter_total / total:.3f} s/doc)")
    print(f"LibreOffice total: {lo_seconds:.3f} s "
          f"(mean {lo_mean:.3f} s/doc)")
    print(f"ratio LO/MantoConvertPdf: {ratio:.1f}x")
    print(f"report written: {REPORT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
