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

//! The line box a font takes (law L-FONTBOX, R-02).
//!
//! The ascender and the descender round to a sixth of a twip and their
//! sum rounds to the twip; the line gap rounds on its own and joins the
//! ascent. Measured black-box on 12 fonts at 52 sizes (`sonda270.py`),
//! without an exception. It takes the place of the table of the sizes
//! that carried one more twip (L-LINEQ), which it explains.

/// The first baseline and the pitch of a font, in whole twips.
pub(crate) struct FontBox {
    pub(crate) ascent_tw: i32,
    pub(crate) single_tw: i32,
}

/// The box of a font at `size_pt`: ascender, line gap and descender (a
/// positive depth) in units of `upem` to the em.
pub(crate) fn font_box(
    ascender: f64,
    line_gap: f64,
    descender: f64,
    upem: f64,
    size_pt: f64,
) -> FontBox {
    let sixths = |units: f64| (units * size_pt * 120.0 / upem).round();
    #[expect(clippy::cast_possible_truncation, reason = "whole twips")]
    let twips = |sixths: f64| (sixths / 6.0).round() as i32;
    let gap_tw = twips(sixths(line_gap));
    let ascent = sixths(ascender);
    FontBox {
        ascent_tw: twips(ascent) + gap_tw,
        single_tw: twips(ascent + sixths(descender)) + gap_tw,
    }
}
