// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L-LINEQ - the line-box quantization bump (G3 diag-c4 law 3, matrix
//! `TMP\g3\lineq\`, 9 Dec 2026).
//!
//! The reference's single-line pitch is the round of the hhea total
//! **plus one twip** on a measured set of (face metrics, half-point
//! size) cells: 44 of the 266 measured cells, every deviation being
//! exactly +1 (never less than the round). The selection rule of the
//! +1 is not reducible to a closed quantizer - per-part and total
//! twip quantizers, three-stage mm100 models and bias families are
//! all refuted by interleaved counterexamples (verbale §2) - so the
//! law is the measured table below. The bump follows the METRICS,
//! not the file (Liberation Serif bumps exactly like Times New
//! Roman, same 2355/2048 signature) and rides the DESCENT of the
//! line box: the first-baseline anchor is identical on the golden
//! (`anchor_pitch.py`, dy0 = 0), the step and the bottom-fit grow.
//!
//! Measured black-box on the golden master (dedicated LO profile,
//! content-stream Td pitches, one wrapped paragraph per cell); the
//! composition with the line rules is the existing arithmetic on the
//! bumped single (auto 480 = 2x231 at the 2355-family 10 pt, auto
//! 259 = 231 + trunc(19/240 x 231) = 249, atLeast 360 = 360).
//!
//! Certified-corpus exposure: ZERO - the 50 (font, size) cells the
//! corpus renders (`rendered_census.txt`) never intersect the table,
//! so the byte gate is immune by construction. Unmeasured pairs keep
//! the plain round (declared lacuna: the +1 fires on ~17% of the
//! measured cells, the unmeasured ones are assumed round).

/// The hhea vertical signature of a face: `(ascender, line gap,
/// descender, upem)` - the bump follows the metrics, not the file.
type Hhea = (i16, i16, i16, u16);

/// The measured +1 tw cells: the hhea signature paired with the
/// half-point sizes that bump. Sizes outside the 6-24 pt sweep (plus
/// Cambria 48 pt) were never measured; a non-integer half-point
/// (e.g. a 7.2 pt effective size) never matches.
const BUMP_CELLS: [(Hhea, &[u32]); 9] = [
    // Consolas
    ((1521, 350, -527, 2048), &[26]),
    // Calibri (the style faces share the regular hhea)
    ((1536, 452, -512, 2048), &[12, 31, 36, 41]),
    // Times New Roman / Liberation Serif (the 2355 family)
    (
        (1825, 87, -443, 2048),
        &[13, 19, 20, 21, 23, 25, 27, 34, 35, 37, 39, 41, 47],
    ),
    // Arial
    (
        (1854, 67, -434, 2048),
        &[15, 17, 21, 23, 26, 27, 29, 32, 33, 35, 38, 39, 43, 45],
    ),
    // Georgia
    ((1878, 0, -449, 2048), &[26]),
    // Cambria (the style faces share the regular hhea)
    ((1946, 0, -455, 2048), &[20, 96]),
    // Tahoma
    ((2049, 0, -423, 2048), &[20, 21]),
    // Verdana
    ((2059, 0, -430, 2048), &[16]),
    // Segoe UI
    ((2210, 0, -514, 2048), &[28, 48]),
];

/// The L-LINEQ bump of one run in twips: 1 when the (hhea metrics,
/// size) pair is a measured bump cell, 0 otherwise. The size joins
/// the table only at an exact half-point (the OOXML `w:sz`
/// granularity); anything finer never bumps.
pub(crate) fn bump_tw(
    ascender: i16,
    line_gap: i16,
    descender: i16,
    upem: u16,
    size_pt: f64,
) -> i32 {
    let half = size_pt * 2.0;
    if (half - half.round()).abs() > 1e-9 {
        return 0;
    }
    #[expect(clippy::cast_possible_truncation, reason = "rounded half-point")]
    let half = half.round() as u32;
    for (key, sizes) in BUMP_CELLS {
        if key == (ascender, line_gap, descender, upem) && sizes.contains(&half) {
            return 1;
        }
    }
    0
}
