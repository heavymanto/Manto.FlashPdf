# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Shared drivers for the MantoConvertPdf test bench: LibreOffice and poppler.

Bench-side tooling only: Python, versioned in the repository under
GIT/tools/bench, never part of the shipped product. Paths follow the
project layout (AGENTS.md):

    <root>/GIT/          repository (this file: GIT/tools/bench/bench.py)
    <root>/testbench/    corpus, refs, environment manifest (outside repo)
"""

from __future__ import annotations

import hashlib
import re
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
GIT = ROOT / "GIT"
TESTBENCH = ROOT / "testbench"
# Cargo build cache (target/): relocated outside the repo via the local
# .cargo/config.toml — never under GIT/ (AGENTS.md, Struttura del progetto).
BUILD = ROOT / "BUILD"

# Golden master LibreOffice: console binary, always headless with a
# dedicated profile, never soffice.exe (AGENTS.md, Ambiente).
LO_EXE = Path(r"C:\Program Files\LibreOffice\program\soffice.com")

_FONT_EXTS = {".ttf", ".ttc", ".otf"}


def _run(cmd: list[str], timeout: int = 120) -> subprocess.CompletedProcess:
    """Run a command capturing output, UTF-8 tolerant."""
    return subprocess.run(
        cmd, capture_output=True, text=True, encoding="utf-8",
        errors="replace", timeout=timeout)


# ---------------------------------------------------------------- poppler

def find_poppler() -> Path | None:
    """Locate the poppler binary directory.

    Order: CONVERTER_POPPLER_BIN env var, PATH, then the winget install of
    oschwartz10612.Poppler (T00 prerequisite).
    """
    import os

    env = os.environ.get("CONVERTER_POPPLER_BIN")
    if env and (Path(env) / "pdftoppm.exe").exists():
        return Path(env)
    which = shutil.which("pdftoppm")
    if which:
        return Path(which).parent
    winget = (Path.home() / "AppData" / "Local" / "Microsoft"
              / "WinGet" / "Packages")
    if winget.is_dir():
        for cand in sorted(winget.glob(
                "oschwartz10612.Poppler*/poppler-*/Library/bin")):
            if (cand / "pdftoppm.exe").exists():
                return cand
    return None


_POPPLER_BIN: Path | None = None


def poppler_bin() -> Path:
    """Poppler binary directory, resolved once and cached."""
    global _POPPLER_BIN
    if _POPPLER_BIN is None:
        found = find_poppler()
        if found is None:
            raise RuntimeError(
                "poppler not found: install it with "
                "'winget install oschwartz10612.Poppler' or set "
                "CONVERTER_POPPLER_BIN")
        _POPPLER_BIN = found
    return _POPPLER_BIN


def poppler_version() -> str:
    """pdftoppm version string, e.g. '25.07.0'."""
    proc = _run([str(poppler_bin() / "pdftoppm.exe"), "-v"])
    text = (proc.stderr or "") + (proc.stdout or "")
    m = re.search(r"pdftoppm version (\S+)", text)
    if not m:
        raise RuntimeError(f"cannot parse pdftoppm version from {text!r}")
    return m.group(1)


# ----------------------------------------------------------- libreoffice

def lo_version() -> tuple[str, str]:
    """LibreOffice version as (short, full first line)."""
    proc = _run([str(LO_EXE), "--headless", "--version"], timeout=120)
    text = ((proc.stdout or "") + (proc.stderr or "")).strip()
    m = re.search(r"LibreOffice (\S+)", text)
    if not m:
        raise RuntimeError(f"cannot parse LibreOffice version from {text!r}")
    return m.group(1), text.splitlines()[0] if text else ""


def convert_with_lo(docx_files: list[Path], out_dir: Path, profile_dir: Path,
                    timeout_s: int = 900) -> dict:
    """Convert docx files to PDF with the golden master LibreOffice.

    One headless soffice.com invocation with a dedicated profile. The
    profile directory is expected NOT to exist yet (cold profile): the
    caller creates a fresh one per run so that repeated runs measure
    full, independent invocations.

    Returns a report dict:
      ok       {docx stem: pdf path}
      failed   [docx paths whose pdf is missing or suspiciously small]
      seconds  wall time of the invocation
      stdout   LibreOffice console output (truncated to 4000 chars)
    """
    if not docx_files:
        raise ValueError("no input files")
    out_dir.mkdir(parents=True, exist_ok=True)
    if profile_dir.exists():
        raise RuntimeError(f"profile dir already exists: {profile_dir}")
    profile_dir.mkdir(parents=True, exist_ok=True)

    import time

    cmd = [str(LO_EXE), "--headless", "--norestore",
           f"-env:UserInstallation={profile_dir.resolve().as_uri()}",
           "--convert-to", "pdf", "--outdir", str(out_dir)]
    cmd += [str(p) for p in docx_files]
    start = time.perf_counter()
    proc = _run(cmd, timeout=timeout_s)
    seconds = time.perf_counter() - start

    ok: dict[str, Path] = {}
    failed: list[str] = []
    for src in docx_files:
        pdf = out_dir / (src.stem + ".pdf")
        if pdf.exists() and pdf.stat().st_size >= 1000:
            ok[src.stem] = pdf
        else:
            failed.append(str(src))
    return {
        "ok": ok,
        "failed": failed,
        "seconds": round(seconds, 1),
        "returncode": proc.returncode,
        "stdout": ((proc.stdout or "") + (proc.stderr or ""))[:4000],
    }


# ------------------------------------------------------------- rastering

def _page_number(png: Path) -> int:
    m = re.search(r"-(\d+)\.png$", png.name)
    return int(m.group(1)) if m else 0


def rasterize(pdf: Path, prefix: Path, dpi: int = 100) -> list[Path]:
    """Rasterize one PDF to grayscale PNGs with pdftoppm.

    Bench protocol (plan 4.3): symmetric rasterization, both PDFs
    through the same pdftoppm at 100 dpi so rasterizer differences
    cancel out. Pages are returned in document order.
    """
    prefix.parent.mkdir(parents=True, exist_ok=True)
    proc = _run([str(poppler_bin() / "pdftoppm.exe"),
                 "-r", str(dpi), "-gray", "-png",
                 str(pdf), str(prefix)], timeout=600)
    pages = sorted(prefix.parent.glob(prefix.name + "-*.png"),
                   key=_page_number)
    if not pages:
        raise RuntimeError(
            f"pdftoppm produced no pages for {pdf} "
            f"(stderr: {(proc.stderr or '')[:300]})")
    return pages


def pdf_pages(pdf: Path) -> int:
    """Page count of a PDF, via pdfinfo (poppler)."""
    proc = _run([str(poppler_bin() / "pdfinfo.exe"), str(pdf)])
    m = re.search(r"^Pages:\s+(\d+)", proc.stdout or "", re.MULTILINE)
    if not m:
        raise RuntimeError(
            f"cannot parse page count for {pdf} "
            f"(stdout: {(proc.stdout or '')[:200]})")
    return int(m.group(1))


# ----------------------------------------------------------------- misc

def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def font_dirs() -> list[Path]:
    """Font directories the bench LibreOffice resolves from."""
    dirs = [Path(r"C:\Windows\Fonts")]
    user = (Path.home() / "AppData" / "Local" / "Microsoft"
            / "Windows" / "Fonts")
    if user.is_dir():
        dirs.append(user)
    return dirs


def font_inventory() -> list[dict]:
    """Every installed font file with size and sha256.

    Hashing the full inventory (not just the families referenced by
    the corpus) makes any font change on the bench machine visible:
    font fallback is part of rendering reproducibility (T09).
    """
    out: list[dict] = []
    for d in font_dirs():
        for p in sorted(d.iterdir()):
            if p.suffix.lower() in _FONT_EXTS and p.is_file():
                out.append({
                    "name": p.name,
                    "dir": str(d),
                    "bytes": p.stat().st_size,
                    "sha256": sha256_file(p),
                })
    return out
