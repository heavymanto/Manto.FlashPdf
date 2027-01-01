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

//! The header/footer part parser (task T20a, R-09 slice, law L1 of
//! the passo-0 verbale): the content of one `w:hdr`/`w:ftr` part,
//! parsed with the run vocabulary - one paragraph at a time, like
//! the body. DOCX-NEW causa 3b adds the `blocks` composition view:
//! a `w:tbl` inside a part parses with the same table walker as
//! the body and lands in `blocks` (the `paragraphs` field stays
//! the report view the note/math/f scans read). Anything else the
//! paragraph walker does not know is an honest `Feature::Other` at
//! the part location, never an error. A `w:sectPr` inside a part
//! paragraph is disregarded (declared lacuna: zero instances in
//! the corpus).

use quick_xml::events::{BytesStart, Event};

use crate::document::{Block, HeaderFooterPart};
use crate::error::ModelError;

use super::paragraph::parse_paragraph;
use super::table;
use super::{ParseContext, Scanner, feature_other, is_allowlisted};

/// Parse the XML of one header/footer part (T20a). `part` is the
/// canonical part name - the location the part's reports carry;
/// `rels` are the part's own relationships (an image embedded in a
/// header resolves through them). Returns the part content and the
/// part's report context, for the caller to merge.
pub(crate) fn parse_part(
    xml: &str,
    part: &str,
    rels: Vec<ooxml_pkg::Relationship>,
    hidden_styles: std::rc::Rc<super::hidden_styles::HiddenStyles>,
    theme: std::rc::Rc<super::theme_ink::ThemeInk>,
) -> Result<(HeaderFooterPart, ParseContext), ModelError> {
    let mut context = ParseContext::for_part(rels, part.to_owned(), hidden_styles, theme);
    let mut scanner = Scanner::new(xml, part.to_owned());
    let mut paragraphs = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();

    // Inside the root wrapper: the direct children are content. A
    // paragraph walker consumes its own end tag, a skipped subtree
    // its own - so only the root's end tag surfaces here.
    let mut in_root = false;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                if !in_root
                    && (element.name().as_ref() == "w:hdr" || element.name().as_ref() == "w:ftr")
                {
                    // The root wrapper: a self-closing one is an
                    // empty part, a start tag opens the content. An
                    // unexpected root name is walked as content -
                    // lenient, the relationship says what the part
                    // is, not the root.
                    in_root = !empty;
                } else {
                    handle_part_element(
                        &mut scanner,
                        &mut context,
                        &element,
                        empty,
                        &mut paragraphs,
                        &mut blocks,
                    )?;
                }
            }
            Event::End(_) if in_root => {
                // The root wrapper closes; only whitespace trails.
                in_root = false;
            }
            Event::Eof => break,
            // Whitespace, comments and PIs.
            _ => {}
        }
    }
    Ok((HeaderFooterPart { paragraphs, blocks }, context))
}

/// One direct child of the part root: a paragraph parsed with the
/// run vocabulary, a table parsed with the body's table walker
/// (DOCX-NEW causa 3b), an allowlisted element skipped and counted,
/// anything else an honest `Feature::Other` at the part location.
fn handle_part_element(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    empty: bool,
    paragraphs: &mut Vec<crate::paragraph::Paragraph>,
    blocks: &mut Vec<Block>,
) -> Result<(), ModelError> {
    match element.name().as_ref() {
        "w:p" => {
            // A `w:sectPr` in a part paragraph's pPr is disregarded
            // (declared lacuna): the part belongs to the section
            // that references it, it opens none.
            let (paragraph, _) = parse_paragraph(scanner, context, empty)?;
            // The two views carry the same paragraph (the report
            // view reads it, the composition view places it).
            paragraphs.push(paragraph.clone());
            blocks.push(Block::Paragraph(paragraph));
        }
        // DOCX-NEW causa 3b: the table walker of the body, reused
        // verbatim - the honest `Feature::Table` reasons of the
        // walker (missing grid, autofit) stay its own.
        "w:tbl" => {
            let table = table::parse_table(scanner, context, empty)?;
            blocks.push(Block::Table(table));
        }
        name if is_allowlisted(name) => {
            context.note_skipped(name);
            scanner.skip_content(empty)?;
        }
        _ => {
            context.note_unsupported(feature_other(element.name().as_ref()));
            scanner.skip_content(empty)?;
        }
    }
    Ok(())
}
