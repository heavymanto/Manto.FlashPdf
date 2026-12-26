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

//! The paper sides (law L-PAPERSIDE, R-12): LibreOffice moves each
//! side of a declared `w:pgSz`, on its own, to the side of a standard
//! paper within 0.43 mm, and lays the text out on the result: a page
//! 11899 tw wide is an A4, 11906 tw. The sides and their order were
//! measured by scanning every size from 3000 to 31680 tw
//! (`sonda177.py`, `sonda178.py`).

use mantoconvert_units::Twips;

/// Largest deviation from a paper side, in hundredths of a millimetre.
const TOLERANCE: i32 = 43;

/// The declared sides the scan covered, in twips.
const SCANNED_TW: std::ops::RangeInclusive<i32> = 3000..=31680;

/// The paper sides, in hundredths of a millimetre. Where two are within
/// reach the first one wins, whatever the distance: hence the first six
/// and the last four are out of order.
#[rustfmt::skip]
const PAPER_SIDES: [i32; 78] = [
    14000, 22900, 11400, 21590, 27940, 45800, 5700, 6200, 7400, 8100,
    8800, 9208, 9842, 10000, 10478, 11000, 11430, 12065, 12500, 12800,
    13000, 13970, 14288, 14800, 15750, 15875, 16200, 16510, 17500, 17600,
    18000, 18200, 18415, 19050, 19500, 19700, 20000, 20300, 21000, 21519,
    22000, 22542, 22700, 22860, 23000, 24130, 25000, 25400, 25700, 26000,
    26352, 26670, 27000, 27300, 27517, 28000, 29210, 29700, 30500, 32233,
    32400, 33020, 33867, 35300, 35560, 36400, 37782, 38100, 42000, 43180,
    45720, 48700, 50000, 55880, 10500, 30480, 33000, 35600,
];

/// The side, in twips, LibreOffice uses for a declared one.
pub(crate) fn paper_side(side: Twips) -> Twips {
    let tw = side.get();
    if !SCANNED_TW.contains(&tw) {
        return side;
    }
    let declared = (tw * 127 + 36) / 72;
    PAPER_SIDES
        .iter()
        .find(|paper| (declared - **paper).abs() <= TOLERANCE)
        .map_or(side, |paper| Twips::new((paper * 72 + 63) / 127))
}
