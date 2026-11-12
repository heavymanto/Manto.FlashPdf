# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Print the log of one GitHub Actions job (default: first failed
job of a run). Uses the credential stored by git credential manager
for github.com; the token is read in-process and never printed.
"""

from __future__ import annotations

import subprocess
import sys
import urllib.request

REPO = "heavymanto/MantoConvertPdf"


def _token() -> str:
    proc = subprocess.run(
        ["git", "credential", "fill"],
        input="protocol=https\nhost=github.com\n",
        capture_output=True, text=True, encoding="utf-8", timeout=30)
    for line in proc.stdout.splitlines():
        if line.startswith("password="):
            return line.split("=", 1)[1]
    raise RuntimeError("no stored credential for github.com "
                       "(push once to store it)")


def _api(url: str) -> dict:
    req = urllib.request.Request(
        url,
        headers={
            "Authorization": f"Bearer {_token()}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
        })
    with urllib.request.urlopen(req, timeout=60) as resp:
        import json
        return json.load(resp)


def _fetch(url: str) -> bytes:
    """GET following redirects manually: the logs endpoint answers
    302 to a signed blob URL, and forwarding the Authorization
    header to that URL gets it rejected (401)."""
    auth = {"Authorization": f"Bearer {_token()}",
            "X-GitHub-Api-Version": "2022-11-28"}

    class _NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, req, fp, code, msg, headers, newurl):
            return None

    opener = urllib.request.build_opener(_NoRedirect)
    for _ in range(5):
        req = urllib.request.Request(url, headers=auth)
        try:
            resp = opener.open(req, timeout=120)
        except urllib.error.HTTPError as err:
            if err.code in (301, 302, 303, 307, 308):
                url = err.headers["Location"]
                # Signed blob URLs authenticate themselves; the
                # API token would be rejected there.
                auth = {}
                continue
            raise
        with resp:
            return resp.read()
    raise RuntimeError("too many redirects")


def main(argv: list[str] | None = None) -> int:
    argv = argv or []
    if not argv:
        print("usage: ci_log.py <run-id> [job-name-substring]")
        return 2
    run_id = argv[0]
    wanted = argv[1] if len(argv) > 1 else None
    jobs = _api(f"https://api.github.com/repos/{REPO}/actions/runs/"
                f"{run_id}/jobs").get("jobs", [])
    if not jobs:
        print(f"run #{run_id}: no jobs found")
        return 1
    job = None
    for candidate in jobs:
        if candidate.get("conclusion") == "failure":
            job = candidate
            if wanted and wanted in candidate["name"]:
                break
        if wanted and wanted in candidate["name"] and job is None:
            job = candidate
    if job is None:
        job = jobs[0]
    print(f"job: {job['name']} ({job['conclusion']})")
    log = _fetch(f"https://api.github.com/repos/{REPO}/actions/jobs/"
                 f"{job['id']}/logs")
    sys.stdout.buffer.write(log)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
