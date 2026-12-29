// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.
//! Law L-CELLCLIP (R-30): an inline image shows only inside its cell.

//! Law L-CELLBOX (R-26): the borders and the fill of a paragraph inside a
//! table cell. The box obeys the laws of the body; its rules take room
//! also against the edges of the cell.

use docx_model::{BorderBottom, BorderStyle, Color};
use layout::{BoxSides, CellBlock, PageCellLine, PageTable};
use mantoconvert_units::Twips;
use pdf_out::{RenderFill, RenderTableStroke, RenderTableVertical};

use crate::compose::{
    ComposedCellParagraph, ComposedTable, ascent_tw, border_bottom_tw, cell_boundary_spacing_tw,
    descent_tw, fill_color, round_twips, ruled_metrics,
};

/// The box of one cell paragraph.
#[derive(Debug, Clone, PartialEq)]
pub struct CellBox {
    /// The top border.
    pub top: Option<BorderBottom>,
    /// The bottom border.
    pub bottom: Option<BorderBottom>,
    /// The side borders and the fill.
    pub sides: BoxSides,
    /// The left of the cell content, the origin of `sides.left_tw`.
    pub content_left_tw: i32,
    /// The paragraph above, or below, stands in the same box.
    pub joined_above: bool,
    /// See `joined_above`.
    pub joined_below: bool,
}

impl CellBox {
    /// `None` for a paragraph without borders and without a fill.
    pub(crate) fn of(
        top: Option<BorderBottom>,
        bottom: Option<BorderBottom>,
        sides: BoxSides,
        content_left_tw: i32,
    ) -> Option<Box<Self>> {
        let borders = [&top, &bottom, &sides.left, &sides.right];
        let drawn = borders.into_iter().any(|side| room_tw(side) > 0) || sides.fill.is_some();
        drawn.then(|| {
            Box::new(CellBox {
                top,
                bottom,
                sides,
                content_left_tw,
                joined_above: false,
                joined_below: false,
            })
        })
    }

    /// The borders without the space, which does not part two boxes.
    fn ink(&self) -> [Option<(&BorderStyle, u8, Option<Color>)>; 4] {
        [&self.top, &self.bottom, &self.sides.left, &self.sides.right].map(|side| {
            side.as_ref()
                .filter(|side| side.style != BorderStyle::Nil)
                .map(|side| (&side.style, side.width_eighths, side.color))
        })
    }

    fn left_tw(&self) -> i32 {
        self.content_left_tw + self.sides.left_tw.unwrap_or(0)
    }
}

/// The whole room of a border, its space and its pen.
fn room_tw(border: &Option<BorderBottom>) -> i32 {
    border_bottom_tw(border.as_ref())
}

/// The pen alone.
fn pen_tw(border: &Option<BorderBottom>) -> i32 {
    let space_tw = border
        .as_ref()
        .map_or(0, |side| round_twips(f64::from(side.space_pt)));
    (room_tw(border) - space_tw).max(0)
}

fn right_tw(paragraph: &ComposedCellParagraph) -> Option<i32> {
    let ends = paragraph.flow_lines.iter();
    ends.map(|line| line.box_left_tw + line.box_width_tw).max()
}

fn share_box(above: &ComposedCellParagraph, below: &ComposedCellParagraph) -> bool {
    let (Some(a), Some(b)) = (&above.frame, &below.frame) else {
        return false;
    };
    let parted = a.sides.between || a.sides.between_inherited;
    a.ink().iter().any(Option::is_some)
        && a.ink() == b.ink()
        && parted == b.sides.between
        && a.left_tw() == b.left_tw()
        && right_tw(above) == right_tw(below)
}

/// Joins the boxes of one cell and moves the room of their rules into the
/// spacing, where every height of the table reads it.
pub(crate) fn settle_boxes(paragraphs: &mut [ComposedCellParagraph], blocks: &[CellBlock]) {
    if paragraphs.iter().all(|paragraph| paragraph.frame.is_none()) {
        return;
    }
    let at = |index: usize| match blocks.get(index) {
        Some(CellBlock::Paragraph(paragraph)) => Some(*paragraph),
        _ => None,
    };
    for index in 1..blocks.len() {
        if let (Some(above), Some(below)) = (at(index - 1), at(index))
            && share_box(&paragraphs[above], &paragraphs[below])
        {
            if let Some(frame) = &mut paragraphs[above].frame {
                frame.joined_below = true;
            }
            if let Some(frame) = &mut paragraphs[below].frame {
                frame.joined_above = true;
            }
        }
    }
    for index in 0..blocks.len() {
        let Some(own) = at(index) else { continue };
        let Some(frame) = paragraphs[own].frame.clone() else {
            continue;
        };
        let lead_tw = if frame.joined_above {
            0
        } else {
            room_tw(&frame.top)
        };
        if lead_tw > 0 {
            // The larger of the two spaces stays outside the box.
            let above = index.checked_sub(1).and_then(at);
            let gap_tw = above.map_or(paragraphs[own].spacing_before_tw.max(0), |above| {
                cell_boundary_spacing_tw(&paragraphs[above], &paragraphs[own])
            });
            paragraphs[own].spacing_before_tw = gap_tw + lead_tw;
        }
        if frame.joined_below {
            paragraphs[own].border_bottom = None;
        } else if index + 1 == blocks.len() {
            paragraphs[own].border_bottom = None;
            let after_tw = paragraphs[own].spacing_after_tw.max(0);
            paragraphs[own].spacing_after_tw = after_tw + room_tw(&frame.bottom);
        }
    }
}

/// The drawing of the boxes of one table fragment.
#[derive(Default)]
pub(crate) struct BoxInk {
    pub fills: Vec<RenderFill>,
    pub horizontals: Vec<RenderTableStroke>,
    pub verticals: Vec<RenderTableVertical>,
}

/// The paragraph above in the cell, as the one below meets it.
struct Above {
    seat: (usize, usize, usize),
    bottom_tw: i32,
    fill: Option<Color>,
}

pub(crate) fn box_ink(fragment: &PageTable, composed: &ComposedTable) -> BoxInk {
    let mut ink = BoxInk::default();
    for row in &fragment.rows {
        let seat = |line: &PageCellLine| (row.owner(line), line.cell, line.paragraph);
        let mut above: Option<Above> = None;
        for lines in row.lines.chunk_by(|a, b| seat(a) == seat(b)) {
            let seat = seat(&lines[0]);
            above = ink.paragraph(composed, seat, lines, above.as_ref());
        }
    }
    ink
}

impl BoxInk {
    fn paragraph(
        &mut self,
        composed: &ComposedTable,
        seat: (usize, usize, usize),
        lines: &[PageCellLine],
        above: Option<&Above>,
    ) -> Option<Above> {
        let cell = composed.rows.get(seat.0)?.cells.get(seat.1)?;
        let paragraph = cell.paragraphs.get(seat.2)?;
        let frame = paragraph.frame.as_ref().filter(|_| !cell.rotated)?;
        let (first, last) = (lines.first()?, lines.last()?);
        let flow = |line: &PageCellLine| paragraph.flow_lines.get(line.line);
        let opens = first.line == 0 && !frame.joined_above;
        let closes = last.line + 1 == paragraph.flow_lines.len() && !frame.joined_below;
        let metrics = ruled_metrics(&paragraph.line_rule, flow(first)?);
        let text_top_tw = first.baseline_tw - ascent_tw(&metrics);
        let metrics = ruled_metrics(&paragraph.line_rule, flow(last)?);
        let text_bottom_tw = last.baseline_tw + descent_tw(&metrics);
        let lead_tw = if opens { room_tw(&frame.top) } else { 0 };
        let trail_tw = if closes { room_tw(&frame.bottom) } else { 0 };
        let (top_tw, bottom_tw) = (text_top_tw - lead_tw, text_bottom_tw + trail_tw);

        let origin_tw = first.box_tw.x0_tw - flow(first)?.box_left_tw;
        let x0_tw = origin_tw + frame.left_tw();
        let x1_tw = origin_tw + right_tw(paragraph)?;
        let left_tw = x0_tw - room_tw(&frame.sides.left);
        let right_tw = x1_tw + room_tw(&frame.sides.right);

        // The room between two paragraphs of one box, or of one fill,
        // belongs to the lower one.
        let next_to = above
            .filter(|above| (above.seat.0, above.seat.1, above.seat.2 + 1) == seat)
            .filter(|above| above.bottom_tw <= top_tw);
        let joined_tw = next_to.filter(|_| frame.joined_above && first.line == 0);
        let side_top_tw = joined_tw.map_or(top_tw, |above| above.bottom_tw);
        if let Some(color) = frame.sides.fill {
            let filled = next_to.filter(|above| above.fill == frame.sides.fill);
            let framed = frame.joined_above
                || frame.joined_below
                || room_tw(&frame.top) + room_tw(&frame.bottom) > 0;
            let (x0_tw, x1_tw) = if framed {
                (left_tw, right_tw)
            } else {
                (x0_tw, x1_tw)
            };
            self.fills.push(RenderFill {
                x0_tw: Twips::new(x0_tw),
                y0_tw: Twips::new(filled.map_or(top_tw, |above| above.bottom_tw)),
                x1_tw: Twips::new(x1_tw),
                y1_tw: Twips::new(bottom_tw),
                color: fill_color(Some(color)),
            });
        }
        let mut rule = |border: &Option<BorderBottom>, top_tw: i32| {
            let Some(border) = border else { return };
            let thickness_tw = round_twips(f64::from(border.width_eighths) / 8.0);
            let second = (border.style == BorderStyle::Double).then_some(2 * thickness_tw);
            for shift_tw in std::iter::once(0).chain(second) {
                self.horizontals.push(RenderTableStroke {
                    x0_tw: Twips::new(left_tw),
                    x1_tw: Twips::new(right_tw),
                    top_tw: Twips::new(top_tw + shift_tw),
                    thickness_tw: Twips::new(thickness_tw),
                    color: border.color.map(|color| fill_color(Some(color))),
                });
            }
        };
        if lead_tw > 0 {
            rule(&frame.top, top_tw);
        }
        if trail_tw > 0 {
            rule(&frame.bottom, bottom_tw - pen_tw(&frame.bottom));
        }
        let (left_pen_tw, right_pen_tw) = (pen_tw(&frame.sides.left), pen_tw(&frame.sides.right));
        for (border, pen_tw, x_tw) in [
            (&frame.sides.left, left_pen_tw, left_tw),
            (&frame.sides.right, right_pen_tw, right_tw - right_pen_tw),
        ] {
            let Some(border) = border.as_ref().filter(|_| pen_tw > 0) else {
                continue;
            };
            self.verticals.push(RenderTableVertical {
                x_tw: Twips::new(x_tw + pen_tw / 2),
                y0_tw: Twips::new(side_top_tw),
                y1_tw: Twips::new(bottom_tw),
                thickness_tw: Twips::new(pen_tw),
                color: border.color.map(|color| fill_color(Some(color))),
            });
        }
        Some(Above {
            seat,
            bottom_tw,
            fill: frame.sides.fill,
        })
    }
}
