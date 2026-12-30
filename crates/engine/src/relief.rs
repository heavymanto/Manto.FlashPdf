// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-RELIEF (R-19): the `outset` and `inset` borders of a table are two
//! lines, one of a fixed width and half the declared colour, the other of
//! the declared colour.

use docx_model::{Border, BorderStyle};
use mantoconvert_units::Twips;
use pdf_out::{Color, RenderTableStroke, RenderTableVertical};

/// The dark line, in twips.
const DARK_TW: i32 = 15;

/// How a border side is raised or sunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Relief {
    Outset,
    Inset,
}

impl Relief {
    pub(crate) fn of(style: &BorderStyle) -> Option<Relief> {
        match style {
            BorderStyle::Other(name) if name == "outset" => Some(Relief::Outset),
            BorderStyle::Other(name) if name == "inset" => Some(Relief::Inset),
            _ => None,
        }
    }

    pub(crate) fn of_side(border: &Option<Border>) -> Option<Relief> {
        border.as_ref().and_then(|border| Relief::of(&border.style))
    }

    fn turned(self) -> Relief {
        match self {
            Relief::Outset => Relief::Inset,
            Relief::Inset => Relief::Outset,
        }
    }

    /// The offset, the width and the colour of the two lines of a border
    /// that takes `room_tw`.
    fn lines(self, room_tw: i32, color: Option<Color>) -> [(i32, i32, Option<Color>); 2] {
        let light_tw = (room_tw - DARK_TW) / 2;
        let dark = color.map(|color| Color {
            r: color.r / 2.0,
            g: color.g / 2.0,
            b: color.b / 2.0,
        });
        match self {
            Relief::Outset => [(0, DARK_TW, dark), (DARK_TW + light_tw, light_tw, color)],
            Relief::Inset => [(0, light_tw, color), (2 * light_tw, DARK_TW, dark)],
        }
    }
}

/// The room of a relief whose declared pen is `pen_tw` wide: the dark line,
/// a gap and a light line as wide as the gap.
pub(crate) fn room_tw(pen_tw: i32) -> i32 {
    if pen_tw == 0 {
        return 0;
    }
    pen_tw
        .saturating_sub(7)
        .max(1)
        .saturating_mul(2)
        .saturating_add(DARK_TW)
}

/// Draws one horizontal border, whole or in relief.
pub(crate) fn push_horizontal(
    out: &mut Vec<RenderTableStroke>,
    stroke: RenderTableStroke,
    relief: Option<Relief>,
) {
    let Some(relief) = relief else {
        out.push(stroke);
        return;
    };
    let top_tw = stroke.top_tw.get();
    for (shift_tw, thickness_tw, color) in relief.lines(stroke.thickness_tw.get(), stroke.color) {
        out.push(RenderTableStroke {
            top_tw: Twips::new(top_tw + shift_tw),
            thickness_tw: Twips::new(thickness_tw),
            color,
            ..stroke.clone()
        });
    }
}

/// Draws one vertical border; between two cells the pair is turned round.
pub(crate) fn push_vertical(
    out: &mut Vec<RenderTableVertical>,
    stroke: RenderTableVertical,
    relief: Option<Relief>,
    inner: bool,
) {
    let Some(relief) = relief else {
        out.push(stroke);
        return;
    };
    let relief = if inner { relief.turned() } else { relief };
    let room_tw = stroke.thickness_tw.get();
    let left_tw = stroke.x_tw.get() - room_tw / 2;
    for (shift_tw, thickness_tw, color) in relief.lines(room_tw, stroke.color) {
        out.push(RenderTableVertical {
            x_tw: Twips::new(left_tw + shift_tw + thickness_tw / 2),
            thickness_tw: Twips::new(thickness_tw),
            color,
            ..stroke.clone()
        });
    }
}
