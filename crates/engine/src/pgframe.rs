// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! The page border frame (h24, law L-PGBORDERS,
//! `TMP/g3/pgborders/verbale-passo0.md`): the pure function that
//! resolves the `w:pgBorders` declaration of each section into
//! the strokes `pdf-out` paints. No I/O, no state - the geometry
//! is a function of the section's page setup alone.
//!
//! The measured law (LO golden master, black-box probes):
//! - thickness lw = `w:sz / 8` points;
//! - `offsetFrom="page"`: the band's page-side edge sits at
//!   `w:space` points from the page edge (band [s, s+lw]
//!   measured inward);
//! - `offsetFrom="text"` (the ECMA default): the band's
//!   center-side edge sits at `w:space` points outside the text
//!   margin (the thickness extends toward the page edge);
//! - every line spans outer edge to outer edge of the
//!   perpendicular sides AS DRAWN (post-shift); a missing
//!   perpendicular side ends the line at that side's text margin;
//! - the shadow: the right and bottom sides shift inward by
//!   their own thickness and two black bands of the same
//!   thickness occupy the vacated ring (the unshifted band) -
//!   the right band from the top side's inner edge to the
//!   shifted bottom's outer edge, the bottom band from the left
//!   side's inner edge to the unshifted right's outer edge.
//!
//! Emission order: [top, bottom, left, right, shadow-right,
//! shadow-bottom] - every page of the section carries the same
//! frame (the `w:display` attribute is inert in the golden
//! master).

use docx_model::{Document, PageBorderSide, Section};
use mantoconvert_units::Twips;
use pdf_out::{Color, RenderFrameStroke, RenderPageFrame};

/// The stroke thickness of one side: `w:sz` eighths of a point,
/// in twips (sz=24 -> 60 tw). Odd sizes round half-up (declared
/// lacuna: the golden park only carries even sizes).
fn thickness_tw(side: &PageBorderSide) -> i32 {
    (i32::from(side.width_eighths) * 5 + 1) / 2
}

/// The offset of one side: `w:space` points, in twips.
fn space_tw(side: &PageBorderSide) -> i32 {
    i32::from(side.space_pt) * 20
}

/// One resolved side band along its own axis: `inner` is the
/// edge toward the page center, `outer` the edge toward the page
/// edge (the line extents read the outer edges, the shadow shift
/// moves the whole band inward).
#[derive(Clone, Copy)]
struct Band {
    inner: i32,
    outer: i32,
    thickness: i32,
}

impl Band {
    fn centerline(&self) -> i32 {
        (self.inner + self.outer) / 2
    }

    /// The shadow shift: the whole band moves inward by its own
    /// thickness, vacating the outer ring.
    fn shifted_inward(&self) -> Band {
        Band {
            inner: self.inner - self.thickness,
            outer: self.outer - self.thickness,
            thickness: self.thickness,
        }
    }
}

/// The top band: text mode anchors the inner edge at `space`
/// above the margin; page mode anchors the outer edge at `space`
/// from the page top.
fn top_band(side: &PageBorderSide, margin: i32, from_text: bool) -> Band {
    let (space, thickness) = (space_tw(side), thickness_tw(side));
    if from_text {
        let inner = margin - space;
        Band {
            inner,
            outer: inner - thickness,
            thickness,
        }
    } else {
        let outer = space;
        Band {
            inner: outer + thickness,
            outer,
            thickness,
        }
    }
}

/// The bottom band: text mode anchors the inner edge at `space`
/// below the margin; page mode anchors the outer edge at `space`
/// from the page bottom.
fn bottom_band(side: &PageBorderSide, margin_bottom: i32, height: i32, from_text: bool) -> Band {
    let (space, thickness) = (space_tw(side), thickness_tw(side));
    if from_text {
        let inner = height - margin_bottom + space;
        Band {
            inner,
            outer: inner + thickness,
            thickness,
        }
    } else {
        let outer = height - space;
        Band {
            inner: outer - thickness,
            outer,
            thickness,
        }
    }
}

/// The left band: text mode anchors the inner edge at `space`
/// left of the margin; page mode anchors the outer edge at
/// `space` from the page left.
fn left_band(side: &PageBorderSide, margin: i32, from_text: bool) -> Band {
    let (space, thickness) = (space_tw(side), thickness_tw(side));
    if from_text {
        let inner = margin - space;
        Band {
            inner,
            outer: inner - thickness,
            thickness,
        }
    } else {
        let outer = space;
        Band {
            inner: outer + thickness,
            outer,
            thickness,
        }
    }
}

/// The right band: text mode anchors the inner edge at `space`
/// right of the margin; page mode anchors the outer edge at
/// `space` from the page right.
fn right_band(side: &PageBorderSide, margin_right: i32, width: i32, from_text: bool) -> Band {
    let (space, thickness) = (space_tw(side), thickness_tw(side));
    if from_text {
        let inner = width - margin_right + space;
        Band {
            inner,
            outer: inner + thickness,
            thickness,
        }
    } else {
        let outer = width - space;
        Band {
            inner: outer - thickness,
            outer,
            thickness,
        }
    }
}

/// The frame of one section: `None` when the section declares no
/// borders. The page setup (size and margins) comes from the
/// model - the same source `section_sizes` reads.
pub fn section_frame(section: &Section) -> Option<RenderPageFrame> {
    let borders = section.page_borders.as_ref()?;
    let width = section.page.width.get();
    let height = section.page.height.get();
    let margins = &section.page.margins;

    // The bands before the shadow shift.
    let top = borders
        .top
        .as_ref()
        .map(|side| top_band(side, margins.top.get().abs(), borders.from_text));
    let left = borders
        .left
        .as_ref()
        .map(|side| left_band(side, margins.left.get(), borders.from_text));
    let unshifted_right = borders
        .right
        .as_ref()
        .map(|side| right_band(side, margins.right.get(), width, borders.from_text));
    let unshifted_bottom = borders
        .bottom
        .as_ref()
        .map(|side| bottom_band(side, margins.bottom.get().abs(), height, borders.from_text));

    // The shadow shift: the right and bottom sides move inward by
    // their own thickness, vacating the outer ring.
    let shadow_right = matches!(borders.right, Some(side) if side.shadow);
    let shadow_bottom = matches!(borders.bottom, Some(side) if side.shadow);
    let right = unshifted_right.map(|band| {
        if shadow_right {
            band.shifted_inward()
        } else {
            band
        }
    });
    let bottom = unshifted_bottom.map(|band| {
        if shadow_bottom {
            band.shifted_inward()
        } else {
            band
        }
    });

    // The line extents: outer edge to outer edge of the
    // perpendicular sides as drawn; a missing side ends at the
    // text margin (the twoside probe).
    let x_start = left.map(|b| b.outer).unwrap_or(margins.left.get());
    let x_end = right
        .map(|b| b.outer)
        .unwrap_or(width - margins.right.get());
    let y_start = top.map(|b| b.outer).unwrap_or(margins.top.get().abs());
    let y_end = bottom
        .map(|b| b.outer)
        .unwrap_or(height - margins.bottom.get().abs());

    let color_of = |side: &Option<PageBorderSide>| {
        side.and_then(|side| side.color).map(|color| Color {
            r: f64::from(color.r) / 255.0,
            g: f64::from(color.g) / 255.0,
            b: f64::from(color.b) / 255.0,
        })
    };

    let mut strokes: Vec<RenderFrameStroke> = Vec::new();
    let horizontal = |x0: i32, y: i32, x1: i32, thickness: i32, color| RenderFrameStroke {
        x0_tw: Twips::new(x0),
        y0_tw: Twips::new(y),
        x1_tw: Twips::new(x1),
        y1_tw: Twips::new(y),
        thickness_tw: Twips::new(thickness),
        color,
    };
    let vertical = |x: i32, y0: i32, y1: i32, thickness: i32, color| RenderFrameStroke {
        x0_tw: Twips::new(x),
        y0_tw: Twips::new(y0),
        x1_tw: Twips::new(x),
        y1_tw: Twips::new(y1),
        thickness_tw: Twips::new(thickness),
        color,
    };

    if let Some(band) = top {
        strokes.push(horizontal(
            x_start,
            band.centerline(),
            x_end,
            band.thickness,
            color_of(&borders.top),
        ));
    }
    if let Some(band) = bottom {
        strokes.push(horizontal(
            x_start,
            band.centerline(),
            x_end,
            band.thickness,
            color_of(&borders.bottom),
        ));
    }
    if let Some(band) = left {
        strokes.push(vertical(
            band.centerline(),
            y_start,
            y_end,
            band.thickness,
            color_of(&borders.left),
        ));
    }
    if let Some(band) = right {
        strokes.push(vertical(
            band.centerline(),
            y_start,
            y_end,
            band.thickness,
            color_of(&borders.right),
        ));
    }

    // The shadow bands: black strokes of the same thickness on
    // the vacated ring - which IS the unshifted band. The right
    // band runs from the top side's inner edge to the shifted
    // bottom's outer edge (`y_end`); the bottom band from the
    // left side's inner edge to the unshifted right's outer edge
    // (the ring's far edge, `x_end` of the unshifted frame).
    if let (true, Some(ring)) = (shadow_right, unshifted_right) {
        let top_inner = top.map(|b| b.inner).unwrap_or(margins.top.get().abs());
        strokes.push(vertical(
            ring.centerline(),
            top_inner,
            y_end,
            ring.thickness,
            None,
        ));
    }
    if let (true, Some(ring)) = (shadow_bottom, unshifted_bottom) {
        let left_inner = left.map(|b| b.inner).unwrap_or(margins.left.get());
        let far_x = unshifted_right.map(|b| b.outer).unwrap_or(x_end);
        strokes.push(horizontal(
            left_inner,
            ring.centerline(),
            far_x,
            ring.thickness,
            None,
        ));
    }

    if strokes.is_empty() {
        return None;
    }
    Some(RenderPageFrame { strokes })
}

/// The frames of every section, by index - the vector
/// `assemble_document` reads per page.
pub fn section_frames(document: &Document) -> Vec<Option<RenderPageFrame>> {
    document.sections.iter().map(section_frame).collect()
}
