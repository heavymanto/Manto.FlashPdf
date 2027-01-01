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

//! L-MIRROR (R-12): with `w:mirrorMargins` the pages of the even side swap
//! their left and right margins. The text keeps its width, so the whole page
//! moves sideways; what is anchored to the page itself stays.

use std::cell::RefCell;

use docx_model::{Document, RelativeFrom, TextboxRelative};
use layout::Page;
use mantoconvert_units::Twips;
use ooxml_pkg::Package;
use pdf_out::{RenderLine, RenderPage, RenderTable};

use crate::page_side;
use crate::xmltree::Node;

thread_local! {
    /// How far every page of the document under composition moves.
    static MOVES: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
}

/// Forgets the moves once the pages are drawn.
pub(crate) struct MirrorGuard;

impl Drop for MirrorGuard {
    fn drop(&mut self) {
        MOVES.take();
    }
}

fn mirrors(package: &Package) -> bool {
    package
        .settings_part()
        .and_then(|info| package.read_part(&info.name).ok())
        .and_then(|bytes| Node::parse(&bytes))
        .and_then(|settings| settings.flag("mirrorMargins"))
        .unwrap_or(false)
}

/// Learns how far the pages move, and holds back what stays on the page.
pub(crate) fn install(document: &Document, package: &Package, pages: &mut [Page]) -> MirrorGuard {
    let asymmetric = document.sections.iter().any(|section| {
        let margins = &section.page.margins;
        margins.left != margins.right
    });
    if !asymmetric || !mirrors(package) {
        return MirrorGuard;
    }
    let moves = pages.iter().enumerate().map(|(index, page)| {
        let section = document.sections.get(page.section);
        section
            .filter(|_| page_side::is_even(index))
            .map_or(0, |section| {
                section.page.margins.right.get() - section.page.margins.left.get()
            })
    });
    let moves: Vec<i32> = moves.collect();
    for (page, by) in pages.iter_mut().zip(&moves) {
        for image in &mut page.anchored_images {
            if image.position.horizontal.relative_from == RelativeFrom::Page {
                image.x_tw -= by;
            }
        }
        for textbox in &mut page.textboxes {
            if textbox.position.h_relative == TextboxRelative::Page {
                textbox.x_tw -= by;
            }
        }
        for freeform in &mut page.freeforms {
            if freeform.position.h_relative == TextboxRelative::Page {
                freeform.x_tw -= by;
            }
        }
    }
    MOVES.set(moves);
    MirrorGuard
}

fn move_of(index: usize) -> i32 {
    MOVES.with_borrow(|moves| moves.get(index).copied().unwrap_or(0))
}

/// Where an object of a header or a footer composes: one anchored to the
/// page gives up the move that the page is about to make.
pub(crate) fn part_x(x_tw: i32, on_page: bool, index: usize) -> i32 {
    if on_page { x_tw - move_of(index) } else { x_tw }
}

/// Moves the drawn pages of the even side.
pub(crate) fn turn(pages: &mut [RenderPage]) {
    for (index, page) in pages.iter_mut().enumerate() {
        let by = move_of(index);
        if by != 0 {
            move_page(page, &|x: &mut Twips| *x = Twips::new(x.get() + by));
        }
    }
}

fn move_page(page: &mut RenderPage, shift: &impl Fn(&mut Twips)) {
    for line in &mut page.lines {
        move_line(line, shift);
    }
    for rule in &mut page.rules {
        shift(&mut rule.x0_tw);
        shift(&mut rule.x1_tw);
    }
    for table in &mut page.tables {
        move_table(table, shift);
    }
    for image in &mut page.anchored_images {
        shift(&mut image.x_tw);
    }
    for textbox in &mut page.textboxes {
        shift(&mut textbox.x_tw);
    }
    for freeform in &mut page.freeforms {
        shift(&mut freeform.x_tw);
    }
    for bar in &mut page.change_bars {
        shift(&mut bar.x_tw);
    }
}

fn move_line(line: &mut RenderLine, shift: &impl Fn(&mut Twips)) {
    for run in &mut line.runs {
        shift(&mut run.x_tw);
    }
    for image in &mut line.images {
        shift(&mut image.x_tw);
    }
    for zone in &mut line.math {
        for atom in &mut zone.atoms {
            shift(&mut atom.x_tw);
        }
        for bar in &mut zone.bars {
            shift(&mut bar.x0_tw);
            shift(&mut bar.x1_tw);
        }
    }
    for square in &mut line.checkboxes {
        shift(&mut square.x_tw);
    }
}

fn move_table(table: &mut RenderTable, shift: &impl Fn(&mut Twips)) {
    for fill in &mut table.fills {
        shift(&mut fill.x0_tw);
        shift(&mut fill.x1_tw);
    }
    for stroke in &mut table.horizontals {
        shift(&mut stroke.x0_tw);
        shift(&mut stroke.x1_tw);
    }
    for stroke in &mut table.verticals {
        shift(&mut stroke.x_tw);
    }
}
