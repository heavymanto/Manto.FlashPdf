# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""License gate of the workspace (Sacra 9): every third-party crate
resolved by Cargo must carry a whitelisted license.

The SPDX expression is honored with AND semantics (ADR-0006
amendment, 10 Nov 2026): every conjunct must be satisfied by the
whitelist. This is what catches the Unicode data clause of crates
like unicode-properties, declared `(MIT OR Apache-2.0) AND
Unicode-3.0`: picking the MIT branch is not enough, the embedded
Unicode data carries its own license. `WITH` exceptions are NOT
interpreted: they fail loudly and the human decides.

The gate is falsifiable by design: an empty license field, an
unknown id or an unhandled expression form is a violation, never a
silent pass.

The check walks the multi-target resolve (the `cargo metadata`
default): a superset of any single build, so target-gated
dependencies are covered too.

Usage (from the repo root or anywhere):  python tools/check_licenses.py
"""

from __future__ import annotations

import json
import pathlib
import subprocess
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent

# The Sacra 9 whitelist (MIT, Apache 2.0, BSD, Zlib, MPL) plus the
# single ratified extension: Unicode-3.0, accepted by the ADR-0006
# amendment (10 Nov 2026) for the Unicode data files embedded in
# transitive crates of the shaping stack. Permissive, notice
# retention only: NOT copyleft, the GPL/AGPL veto stays untouched.
ALLOWED = {
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "Zlib",
    "MPL-2.0",
    "Unicode-3.0",
}


def split_top_level(expression: str, keyword: str) -> list[str]:
    """Split an SPDX expression on `keyword` (AND/OR) at parenthesis
    depth 0, keeping the words whole (`ANDOR` never splits)."""
    parts: list[str] = []
    depth = 0
    start = 0
    index = 0
    while index < len(expression):
        char = expression[index]
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
        elif (
            depth == 0
            and expression.startswith(keyword, index)
            and (index == 0 or not expression[index - 1].isalnum())
            and (
                index + len(keyword) >= len(expression)
                or not expression[index + len(keyword)].isalnum()
            )
        ):
            parts.append(expression[start:index].strip())
            start = index + len(keyword)
            index = start
            continue
        index += 1
    parts.append(expression[start:].strip())
    return [part for part in parts if part]


def outer_parens_only(expression: str) -> bool:
    """True when the first parenthesis closes on the last character:
    `(A) OR (B)` must not be stripped, `((A) OR (B))` must."""
    if not (expression.startswith("(") and expression.endswith(")")):
        return False
    depth = 0
    for index, char in enumerate(expression):
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
            if depth == 0:
                return index == len(expression) - 1
    return False


def satisfied(expression: str) -> bool:
    """Every AND conjunct must be allowed; within a conjunct, one
    allowed OR branch is enough; `MIT/Apache-2.0` reads as OR."""
    expression = expression.strip()
    conjuncts = split_top_level(expression, "AND")
    if len(conjuncts) > 1:
        return all(satisfied(part) for part in conjuncts)
    branches = split_top_level(expression, "OR")
    if len(branches) > 1:
        return any(satisfied(part) for part in branches)
    if outer_parens_only(expression):
        return satisfied(expression[1:-1])
    if "/" in expression:
        return any(satisfied(part) for part in expression.split("/"))
    return expression in ALLOWED


def main() -> int:
    run = subprocess.run(
        ["cargo", "metadata", "--format-version", "1"],
        capture_output=True,
        check=True,
        cwd=REPO_ROOT,
    )
    data = json.loads(run.stdout)
    members = set(data["workspace_members"])
    third_party = sorted(
        (package for package in data["packages"] if package["id"] not in members),
        key=lambda package: package["name"],
    )

    violations: list[str] = []
    for package in third_party:
        declared = (package["license"] or "").strip()
        shown = declared if declared else "(none declared)"
        ok = satisfied(declared) if declared else False
        print(f"{package['name']} {package['version']}: {shown}"
              f"{'' if ok else '  <-- NOT ALLOWED'}")
        if not ok:
            violations.append(f"{package['name']} {package['version']}: {shown}")

    print(f"\n{len(third_party)} third-party crates, "
          f"{len(third_party) - len(violations)} allowed, "
          f"{len(violations)} rejected")
    if violations:
        print("\nrejected (Sacra 9):")
        for violation in violations:
            print(f"  {violation}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
