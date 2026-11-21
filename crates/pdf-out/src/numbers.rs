// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The number laws of the emission (R-06, ratified 11 Nov 2026):
//! every value handed to the PDF writer is rounded to four decimal
//! digits, half away from zero, before it becomes an `f32`. The
//! helper stays private: `mantoconvert-units` has no rounding of its own and
//! the interface I-11 is not amended for this.

/// R-06 at emission: `v` rounded to 4 decimals, half away from zero
/// (`f64::round` is already half-away). The result is cast to `f32`
/// by the caller: the shortest round-trip serialization of that
/// `f32` never exceeds the four fractional digits of the original.
pub(crate) fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

/// T12b at emission: a color component. Components that sit on a
/// byte fraction (`byte / 255`, the only colors OOXML carries) are
/// rounded to 4 decimals and then nudged up one unit while a
/// consumer that parses the emitted decimal, multiplies by 255 and
/// floors would read the neighboring byte (0x5D -> 0.3647 ->
/// 92.9985 -> floor 92). One nudge covers every byte fraction: the
/// round4 error is at most half a unit while a nudge adds 0.0255 in
/// scaled space, so both floor and nearest consumers land on the
/// source byte and the value stays within the R-06 four-decimal
/// law. Any other value (test fixtures with arbitrary fractions)
/// keeps plain `round4`, and positions keep it unconditionally:
/// only the byte color channel is floor-exact.
pub(crate) fn color4(v: f64) -> f64 {
    let scaled = v * 255.0;
    if (scaled - scaled.round()).abs() > 1e-9 {
        return round4(v);
    }
    let byte = scaled.round();
    let mut units = (v * 10_000.0).round();
    // The bound only guards malformed inputs: every byte fraction
    // converges in one nudge.
    for _ in 0..3 {
        if (units / 10_000.0 * 255.0).floor() >= byte {
            break;
        }
        units += 1.0;
    }
    units / 10_000.0
}

/// Round to a multiple of `0.1`, half away from zero (underline law).
pub(crate) fn round_tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Ceil to a multiple of `0.1` (underline law).
pub(crate) fn ceil_tenth(v: f64) -> f64 {
    (v * 10.0).ceil() / 10.0
}

/// T22h at emission: LibreOffice's mm100 round-trip of a page
/// dimension - `pt -> round(1/100 mm) -> pt` (the reference emits
/// its MediaBox through this chain: 11906 tw -> 595.3 pt -> 21001
/// mm100 -> 595.303937...). The round-trip leaves a systematic
/// residue the y law below consumes.
pub(crate) fn mm100_roundtrip(pt: f64) -> f64 {
    (pt * 635.0 / 18.0).round() * 18.0 / 635.0
}

/// T22h at emission: three decimals by truncation. LibreOffice
/// emits every page-space y operand this way (text matrices, path
/// endpoints, rect origins, image transforms), never rounded: the
/// truncation direction is part of the law.
pub(crate) fn trunc3(v: f64) -> f64 {
    (v * 1000.0).floor() / 1000.0
}
