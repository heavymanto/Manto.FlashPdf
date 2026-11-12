# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Show the latest GitHub Actions runs for the private MantoConvertPdf repository.

Uses the credential stored by git credential manager for github.com;
the token is read in-process and never printed.
"""

from __future__ import annotations

import json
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
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.load(resp)


def show_run(run_id: str) -> int:
    """Print jobs and step conclusions of one run."""
    data = _api(f"https://api.github.com/repos/{REPO}/actions/runs/"
                f"{run_id}/jobs")
    if not data.get("jobs"):
        print(f"run #{run_id}: no jobs found")
        return 1
    for job in data["jobs"]:
        print(f"{job['name']}: {job['conclusion']}")
        for step in job.get("steps", []):
            print(f"    {step['name']:30s} -> {step['conclusion']}")
    return 0


def main(argv: list[str] | None = None) -> int:
    argv = argv or []
    if "--run" in argv:
        return show_run(argv[argv.index("--run") + 1])
    limit = 10
    if argv and argv[0].isdigit():
        limit = int(argv[0])
    data = _api(
        f"https://api.github.com/repos/{REPO}/actions/runs?per_page={limit}")
    runs = data.get("workflow_runs", [])
    if not runs:
        print("no runs yet")
        return 1
    for run in runs:
        print(f"#{run['id']}  {run['head_sha'][:8]}  "
              f"{run['name']:6s} {run['event']:10s} "
              f"{run['status']:11s} {run.get('conclusion') or ''}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
