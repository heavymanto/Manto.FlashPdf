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

//! L-PAGESIDE (R-12): the number and the side of every page. A section that
//! asks for an odd or an even page, or that numbers its pages again, may
//! leave a sheet blank: it does not print, it counts, and the pages after it
//! change side.

use std::cell::RefCell;

use docx_model::{Document, SectionBreakKind};
use layout::{Page, SectionFrame};
use ooxml_pkg::Package;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

#[derive(Default)]
struct Sides {
    /// Per section, whether its `w:type` asks for an even page.
    asked: Vec<Option<bool>>,
    /// Per page, its number and whether it is an even page of the document.
    pages: Vec<(u32, bool)>,
}

thread_local! {
    static SIDES: RefCell<Sides> = const { RefCell::new(Sides { asked: Vec::new(), pages: Vec::new() }) };
}

/// Forgets the pages of the document once its composition ends.
pub(crate) struct SidesGuard;

impl Drop for SidesGuard {
    fn drop(&mut self) {
        SIDES.take();
    }
}

/// Reads the sections that ask for a side.
pub(crate) fn install(document: &Document, package: &Package) -> SidesGuard {
    let asked = package
        .document_part()
        .and_then(|info| package.read_part(&info.name).ok())
        .and_then(|bytes| asked_sides(&bytes))
        .filter(|asked| asked.len() == document.sections.len())
        .unwrap_or_default();
    SIDES.set(Sides {
        asked,
        pages: Vec::new(),
    });
    SidesGuard
}

/// The side each section asks for, in document order. `None` when no section
/// does.
fn asked_sides(bytes: &[u8]) -> Option<Vec<Option<bool>>> {
    let holds = |word: &[u8]| bytes.windows(word.len()).any(|piece| piece == word);
    if !holds(b"oddPage") && !holds(b"evenPage") {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let mut reader = Reader::from_str(text.trim_start_matches('\u{feff}'));
    let local = |element: &BytesStart<'_>| -> String {
        let name = element.name();
        let name = name.as_ref();
        name.rsplit_once(':')
            .map_or(name, |(_, local)| local)
            .to_owned()
    };
    let mut sides = Vec::new();
    // A tracked change keeps the old properties inside the new ones.
    let mut in_section = false;
    let mut in_change = false;
    loop {
        let event = reader.read_event().ok()?;
        match &event {
            Event::Start(element) | Event::Empty(element) if !in_change => {
                let opens = matches!(event, Event::Start(_));
                match local(element).as_str() {
                    "sectPr" => {
                        sides.push(None);
                        in_section = opens;
                    }
                    "sectPrChange" => in_change = opens,
                    "type" if in_section => {
                        let side = element.attributes().flatten().find_map(|attribute| {
                            match attribute.value.as_ref() {
                                "oddPage" => Some(false),
                                "evenPage" => Some(true),
                                _ => None,
                            }
                        });
                        if let Some(last) = sides.last_mut() {
                            *last = side;
                        }
                    }
                    _ => {}
                }
            }
            Event::End(element) => {
                let name = element.name();
                let name = name.as_ref();
                if name.ends_with("sectPrChange") {
                    in_change = false;
                } else if name.ends_with("sectPr") && !in_change {
                    in_section = false;
                }
            }
            Event::Eof => return Some(sides),
            _ => {}
        }
    }
}

/// Numbers the pages of every section, in document order.
fn count(document: &Document, asked: &[Option<bool>], pages: &[Page]) -> Vec<(u32, bool)> {
    let mut of_section = vec![0u32; document.sections.len()];
    for page in pages {
        if let Some(count) = of_section.get_mut(page.section) {
            *count += 1;
        }
    }
    let mut numbered = Vec::with_capacity(pages.len());
    let mut sheets = 0u32;
    let mut next = 1u32;
    for (index, (section, count)) in document.sections.iter().zip(of_section).enumerate() {
        let restarts = section.page_num_start;
        let wanted = asked.get(index).copied().flatten().or_else(|| {
            restarts
                .filter(|_| sheets > 0 && section.break_kind != SectionBreakKind::Continuous)
                .map(|start| start.is_multiple_of(2))
        });
        if count > 0 && wanted.is_some_and(|even| even == sheets.is_multiple_of(2)) {
            sheets += 1;
            next = next.saturating_add(1);
        }
        let first = restarts.unwrap_or(next);
        for page in 0..count {
            sheets += 1;
            numbered.push((first.saturating_add(page), sheets.is_multiple_of(2)));
        }
        next = first.saturating_add(count);
    }
    numbered
}

/// Learns the number and the side of every page.
pub(crate) fn learn(document: &Document, pages: &[Page]) {
    SIDES.with_borrow_mut(|sides| sides.pages = count(document, &sides.asked, pages));
}

/// The paginator gives the room of the even headers to every second page. A
/// section whose pages changed side swaps its rooms; the answer tells whether
/// the pages must be made again.
pub(crate) fn turn(sections: &mut [SectionFrame], pages: &[Page]) -> bool {
    let mut again = false;
    for (index, page) in pages.iter().enumerate() {
        let opens = index == 0 || pages[index - 1].section != page.section;
        if !opens || is_even(index) == (index % 2 == 1) {
            continue;
        }
        let Some(frame) = sections.get_mut(page.section) else {
            continue;
        };
        let parts = &mut frame.hf_variants;
        let default = (frame.header_extent_bottom_tw, frame.footer_extent_top_tw);
        let even = (parts.even_header_bottom_tw, parts.even_footer_top_tw);
        if parts.even_active && default != even {
            (parts.even_header_bottom_tw, parts.even_footer_top_tw) = default;
            (frame.header_extent_bottom_tw, frame.footer_extent_top_tw) = even;
            again = true;
        }
    }
    again
}

/// Whether the page, counted from zero, is on the even side.
pub(crate) fn is_even(index: usize) -> bool {
    SIDES.with_borrow(|sides| {
        sides
            .pages
            .get(index)
            .map_or(index % 2 == 1, |(_, even)| *even)
    })
}

/// The number of the page, counted from zero.
pub(crate) fn number(index: usize) -> u32 {
    let counted = u32::try_from(index).map_or(u32::MAX, |index| index.saturating_add(1));
    SIDES.with_borrow(|sides| {
        sides
            .pages
            .get(index)
            .map_or(counted, |(number, _)| *number)
    })
}
