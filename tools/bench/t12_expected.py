# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.
"""Frozen expectations of the T12 L3 raster gate (R-14).

RED stage of the T12 freeze: the expectations are empty on purpose.
The gate must fail on the document-set mismatch (26 measured
documents vs 0 frozen). tools/fixgen_t12_l3.py then emits the full
freeze from the verified report; regenerating after that is a
deliberate act (Sacra 5) justified in the TDD report.
"""

#: (tier, id, class) of every document of the gate.
EXPECTED: list[tuple[str, str, str]] = []

#: "tier/id" -> reason, for every document expected to be diverso.
REASONS: dict[str, str] = {}
