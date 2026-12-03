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
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The revision-mark stroke geometry (DOCX-NEW causa 19,
//! REVISIONI-MARCHE). The measured laws (`verbale-c19-passo0.md`
//! with its errata, and the golden check `probe_c19_6.py`):
//!
//! - the mark WIDTH follows the T12 post law of the run's face
//!   (`ceil0.1(thick * size / upem)`) - the golden L4-70 renders
//!   Calibri->Carlito at 11 pt with w 0.8, exactly the law, and the
//!   frozen Calibri row of the T12 suite IS the revision underline;
//! - the underline offset is the T12 post law as well;
//! - the strike offset has no closed form: the measured Carlito
//!   table (1.7 / 2.3 / 4.8 / 7.8 / 13.9 pt at 8 / 11 / 22 / 36 /
//!   64 pt) with linear interpolation - a declared approximation
//!   (the precedent of the OMML constants), exact on the golden and
//!   on every carrier (Calibri-default 11 pt);
//! - the moved fragments draw DOUBLE 0.5 pt lines at the 11 pt
//!   constants (+2.9 / +1.4 above, -1.1 / -2.6 below), scaled
//!   linearly with the size - only L5-75 carries moves.

use crate::RevisionMarkKind;
use crate::types::RenderFont;
use crate::underline::underline_geometry;

/// The measured strike offsets (Carlito, the golden face): (size in
/// pt, offset above the baseline in pt).
const STRIKE_TABLE: [(f64, f64); 5] = [
    (8.0, 1.7),
    (11.0, 2.3),
    (22.0, 4.8),
    (36.0, 7.8),
    (64.0, 13.9),
];

/// The strike offset at `size` pt: linear interpolation of the
/// measured table, clamped at both ends.
fn strike_offset(size_pt: f64) -> f64 {
    if size_pt <= STRIKE_TABLE[0].0 {
        return STRIKE_TABLE[0].1;
    }
    for window in STRIKE_TABLE.windows(2) {
        let (s0, o0) = window[0];
        let (s1, o1) = window[1];
        if size_pt <= s1 {
            let t = (size_pt - s0) / (s1 - s0);
            return o0 + t * (o1 - o0);
        }
    }
    STRIKE_TABLE[STRIKE_TABLE.len() - 1].1
}

/// The strokes of one revision mark: (width in pt, offset from the
/// baseline in pt - positive above). The width of the single marks
/// is the T12 post law of the face; the doubles keep their own
/// 0.5 pt (11 pt) measure, scaled linearly.
pub fn revision_mark_strokes(
    kind: RevisionMarkKind,
    font: &RenderFont,
    size_pt: f64,
) -> Vec<(f64, f64)> {
    let geometry = underline_geometry(font, size_pt);
    match kind {
        RevisionMarkKind::Strike => vec![(geometry.thickness_pt, strike_offset(size_pt))],
        RevisionMarkKind::Underline => vec![(geometry.thickness_pt, geometry.offset_pt)],
        RevisionMarkKind::DoubleStrike => {
            let scale = size_pt / 11.0;
            vec![(0.5 * scale, 2.9 * scale), (0.5 * scale, 1.4 * scale)]
        }
        RevisionMarkKind::DoubleUnderline => {
            let scale = size_pt / 11.0;
            vec![(0.5 * scale, -1.1 * scale), (0.5 * scale, -2.6 * scale)]
        }
    }
}
