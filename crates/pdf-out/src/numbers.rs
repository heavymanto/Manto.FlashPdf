// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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

/// Round to a multiple of `0.1`, half away from zero (underline law).
pub(crate) fn round_tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Ceil to a multiple of `0.1` (underline law).
pub(crate) fn ceil_tenth(v: f64) -> f64 {
    (v * 10.0).ceil() / 10.0
}
