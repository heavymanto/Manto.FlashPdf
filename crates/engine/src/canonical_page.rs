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

//! The canonical page box (task L-DIAG-196, law measured on the
//! LibreOffice golden master of the G3 corpus): LibreOffice emits a
//! page whose literal `w:pgSz` lies within a few twips of a standard
//! paper size at the canonical size of that paper. A landscape A4
//! declared as 16840 x 11900 is emitted as 16838 x 11906 (841.8898 x
//! 595.3039 pt), the 16840 x 11900 literal being a sloppy A4. The
//! census of the 43 landscape documents of the G3 corpus pins the
//! tolerance: the largest deviation of a true A4 variant is 14 twips
//! (11920), and no Letter or other size lies within 20 twips of A4.

/// The canonical A4 short and long sides, in twips.
const A4_SHORT_TW: i32 = 11906;
const A4_LONG_TW: i32 = 16838;

/// Largest per-side deviation, in twips, that LibreOffice folds to
/// the canonical size. Pinned by the census of the G3 corpus.
const CANONICAL_TOLERANCE_TW: i32 = 20;

/// The page box LibreOffice emits for a declared `(width, height)`
/// in twips: the canonical A4 when both sides are within the
/// tolerance of A4 in either orientation, the declared size
/// otherwise.
pub(crate) fn canonical_page_size(width_tw: i32, height_tw: i32) -> (i32, i32) {
    let near = |value: i32, target: i32| (value - target).abs() <= CANONICAL_TOLERANCE_TW;
    if near(width_tw, A4_SHORT_TW) && near(height_tw, A4_LONG_TW) {
        (A4_SHORT_TW, A4_LONG_TW)
    } else if near(width_tw, A4_LONG_TW) && near(height_tw, A4_SHORT_TW) {
        (A4_LONG_TW, A4_SHORT_TW)
    } else {
        (width_tw, height_tw)
    }
}
