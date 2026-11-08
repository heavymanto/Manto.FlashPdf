# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Unit tests of the reference-set tools (T04): multi-tier manifests.

make_refs must write ONE manifest per tier (manifest-<tier>.json) so
that generating a second tier can never overwrite the pin of the
first; check_refs must discover and validate every manifest-*.json in
the refs root by default, while --manifest keeps validating a single
explicit manifest.

The LibreOffice/poppler layer is replaced with stubs (no bench, no
LibreOffice in unit tests); the manifest naming and validation logic
under test is fully real.
"""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import bench
import check_env
import check_refs
import make_refs

LO_VERSION = "26.2.6.3"


def _fake_convert(docs, tier_dir, profile):
    """Stand-in for bench.convert_with_lo: writes one fake PDF."""
    tier_dir.mkdir(parents=True, exist_ok=True)
    for doc in docs:
        (tier_dir / (doc.stem + ".pdf")).write_bytes(
            b"%PDF-1.4 fake " + doc.stem.encode())
    return {"failed": []}


class MakeRefsManifestNamingTests(unittest.TestCase):
    """One manifest per tier: the pin of a tier survives the
    generation of every other tier."""

    def _run_make_refs(self, tmp: Path, tier: str) -> int:
        corpus = tmp / "corpus" / tier
        corpus.mkdir(parents=True)
        (corpus / "doc.docx").write_bytes(b"docx-bytes")
        refs = tmp / "refs"
        with contextlib.redirect_stdout(io.StringIO()):
            with mock.patch.object(bench, "convert_with_lo", _fake_convert), \
                 mock.patch.object(bench, "pdf_pages", lambda p: 1), \
                 mock.patch.object(bench, "font_inventory", lambda: []), \
                 mock.patch.object(bench, "lo_version",
                                   lambda: (LO_VERSION, LO_VERSION)), \
                 mock.patch.object(bench, "poppler_version",
                                   lambda: "25.07.0"), \
                 mock.patch.object(check_env, "main", lambda argv: 0):
                return make_refs.main(["--corpus", str(corpus),
                                       "--refs", str(refs)])

    def test_second_tier_does_not_overwrite_the_first_manifest(self):
        with tempfile.TemporaryDirectory(prefix="mrp-refs-") as tmp:
            tmp = Path(tmp)
            self.assertEqual(self._run_make_refs(tmp, "ta"), 0)
            self.assertEqual(self._run_make_refs(tmp, "tb"), 0)
            refs = tmp / "refs"
            for tier in ("ta", "tb"):
                path = refs / f"manifest-{tier}.json"
                self.assertTrue(path.exists(),
                                f"{path} missing: tier {tier} is not "
                                f"pinned by its own manifest")
                manifest = json.loads(path.read_text(encoding="utf-8"))
                self.assertEqual(manifest["tier"], tier)
            self.assertFalse((refs / "manifest.json").exists(),
                             "a tier-agnostic manifest.json would be "
                             "overwritten by every new tier")


class CheckRefsDiscoveryTests(unittest.TestCase):
    """check_refs validates every manifest-*.json of the refs root."""

    def _write_tier(self, refs: Path, tier: str, name: str,
                    corrupt: bool = False):
        tier_dir = refs / tier
        tier_dir.mkdir(parents=True)
        pdf = tier_dir / name
        content = b"%PDF-1.4 fake " + name.encode()
        if corrupt:
            content += b"-corrupted"
        pdf.write_bytes(content)
        entry = {
            "name": name,
            "sha256": hashlib.sha256(
                (b"%PDF-1.4 fake " + name.encode())).hexdigest(),
            "bytes": len(b"%PDF-1.4 fake " + name.encode()),
            "pages": 1,
        }
        manifest = {
            "schema": "mrp-testbench/refs-manifest",
            "version": 1,
            "tier": tier,
            "documents": 1,
            "libreoffice": {"version": LO_VERSION},
            "files": [entry],
        }
        (refs / f"manifest-{tier}.json").write_text(
            json.dumps(manifest), encoding="utf-8")

    def _env_manifest(self, tmp: Path) -> Path:
        path = tmp / "env.json"
        path.write_text(json.dumps(
            {"libreoffice": {"version": LO_VERSION}}), encoding="utf-8")
        return path

    def test_discovers_and_validates_every_tier_manifest(self):
        with tempfile.TemporaryDirectory(prefix="mrp-refs-") as tmp:
            tmp = Path(tmp)
            refs = tmp / "refs"
            self._write_tier(refs, "ta", "a.pdf")
            self._write_tier(refs, "tb", "b.pdf")
            with contextlib.redirect_stdout(io.StringIO()):
                rc = check_refs.main(
                    ["--refs", str(refs),
                     "--env-manifest", str(self._env_manifest(tmp))])
            self.assertEqual(rc, 0,
                             "multi-tier discovery must validate every "
                             "manifest-*.json")

    def test_failure_in_one_tier_fails_the_check(self):
        with tempfile.TemporaryDirectory(prefix="mrp-refs-") as tmp:
            tmp = Path(tmp)
            refs = tmp / "refs"
            self._write_tier(refs, "ta", "a.pdf")
            self._write_tier(refs, "tb", "b.pdf", corrupt=True)
            with contextlib.redirect_stdout(io.StringIO()):
                rc = check_refs.main(
                    ["--refs", str(refs),
                     "--env-manifest", str(self._env_manifest(tmp))])
            self.assertNotEqual(rc, 0)

    def test_no_tier_manifests_is_a_failure(self):
        with tempfile.TemporaryDirectory(prefix="mrp-refs-") as tmp:
            tmp = Path(tmp)
            refs = tmp / "refs"
            refs.mkdir()
            (refs / "orphan.pdf").write_bytes(b"%PDF-1.4")
            with contextlib.redirect_stdout(io.StringIO()):
                rc = check_refs.main(
                    ["--refs", str(refs),
                     "--env-manifest", str(self._env_manifest(tmp))])
            self.assertNotEqual(rc, 0,
                                "a refs root without manifest-*.json "
                                "is not a valid reference set")

    def test_explicit_manifest_option_still_validates_one(self):
        with tempfile.TemporaryDirectory(prefix="mrp-refs-") as tmp:
            tmp = Path(tmp)
            refs = tmp / "refs"
            self._write_tier(refs, "ta", "a.pdf")
            self._write_tier(refs, "tb", "b.pdf", corrupt=True)
            with contextlib.redirect_stdout(io.StringIO()):
                rc = check_refs.main(
                    ["--refs", str(refs),
                     "--manifest", str(refs / "manifest-ta.json"),
                     "--env-manifest", str(self._env_manifest(tmp))])
            self.assertEqual(rc, 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
