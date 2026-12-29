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

use mantoconvert_units::Twips;
use pdf_out::{RenderImage, RenderLine};

use crate::compose::ComposedTable;

/// The left and right edges of a cell on the page.
pub(crate) fn cell_edges_tw(
    table: &ComposedTable,
    row: usize,
    cell: usize,
    left_tw: i32,
) -> (i32, i32) {
    let cells = &table.rows[row].cells;
    let first: usize = cells[..cell].iter().map(|c| c.span as usize).sum();
    let span = cells[cell].span as usize;
    let width = |columns: &mut dyn Iterator<Item = &Twips>| columns.map(|c| c.get()).sum::<i32>();
    let left_tw = left_tw + width(&mut table.grid.iter().take(first));
    let width_tw = width(&mut table.grid.iter().skip(first).take(span));
    (left_tw, left_tw + width_tw)
}

/// Cut the images of a line at the sides of their cell (law L-CELLCLIP,
/// R-30): each keeps its place and its size, only less of it shows.
pub(crate) fn clip_images_to_cell(
    images: &mut Vec<RenderImage>,
    edges: (i32, i32),
    clip_tw: Option<i32>,
) {
    let (left_tw, right_tw) = edges;
    let right_tw = clip_tw.map_or(right_tw, |clip| clip.min(right_tw));
    if right_tw <= left_tw {
        return;
    }
    images.retain_mut(|image| {
        let (x0, x1) = (image.x_tw.get(), image.x_tw.get() + image.width_tw.get());
        let (cut_left, cut_right) = ((left_tw - x0).max(0), (x1 - right_tw).max(0));
        if cut_left + cut_right == 0 {
            return true;
        }
        let crop = image.crop.get_or_insert_default();
        crop.left_tw = Twips::new(crop.left_tw.get() + cut_left);
        crop.right_tw = Twips::new(crop.right_tw.get() + cut_right);
        image.x_tw = Twips::new(x0 + cut_left);
        image.width_tw = Twips::new(x1 - x0 - cut_left - cut_right);
        image.width_tw.get() > 0
    });
}

/// Move the images that go below the floor of an exact row onto a line that
/// ends there, cut by as much (law L-CELLCLIP, R-30).
pub(crate) fn floor_images(
    images: &mut Vec<RenderImage>,
    baseline_tw: i32,
    floor_tw: i32,
) -> Option<RenderLine> {
    let below_tw = baseline_tw - floor_tw;
    let mut cut = std::mem::take(images);
    cut.retain_mut(|image| {
        let crop = image.crop.get_or_insert_default();
        crop.bottom_tw = Twips::new(crop.bottom_tw.get() + below_tw);
        image.height_tw = Twips::new(image.height_tw.get() - below_tw);
        image.height_tw.get() > 0
    });
    (!cut.is_empty()).then(|| RenderLine {
        rotated: false,
        downward: false,
        baseline_tw: Twips::new(floor_tw),
        runs: Vec::new(),
        images: cut,
        math: Vec::new(),
        checkboxes: Vec::new(),
    })
}
