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

//! The underline law (I-07 Q6, ratified 11 Nov 2026): measured
//! black-box on 19 frozen points - 16 generated combos (Cambria R at
//! 8/11/16/24/36 pt, Cambria B at 11/16, Calibri R at 8/11/16/24/36,
//! Calibri B at 11/16, Calibri I at 11/16) plus 3 reference strokes
//! (f-02 at 11 and 12 pt Cambria, com-01 at 11 pt Cambria Bold) -
//! the sonda `TMP\t12\passo0\probe_underline_law.py` fit all of them
//! with:
//!
//! - thickness = `ceil` to 0.1 pt of `thick * size / upem`
//! - offset (from the baseline, negative) =
//!   `-round` to 0.1 pt of `ceil0.1(|pos| * size / upem)
//!   + thick * size / upem / 2)`
//!
//! where `pos`/`thick` are the post header fields (I-04 amendment:
//! valid in every version of the table, including 3.0).

use crate::numbers::{ceil_tenth, round_tenth};
use crate::types::{PostUnderline, RenderFont, UnderlineGeometry};

/// The underline geometry of one face at one body size (the law
/// above). Pure: the same face and size always give the same
/// numbers.
pub fn underline_geometry(font: &RenderFont, size_pt: f64) -> UnderlineGeometry {
    geometry(&font.underline, f64::from(font.units_per_em), size_pt)
}

/// The law itself, on the raw post fields.
pub(crate) fn geometry(post: &PostUnderline, upem: f64, size_pt: f64) -> UnderlineGeometry {
    let scale = size_pt / upem;
    let raw_thickness = f64::from(post.thickness_units) * scale;
    let thickness = ceil_tenth(raw_thickness);
    let position = f64::from(post.position_units.abs()) * scale;
    let offset = -round_tenth(ceil_tenth(position) + raw_thickness / 2.0);
    UnderlineGeometry {
        thickness_pt: thickness,
        offset_pt: offset,
    }
}
