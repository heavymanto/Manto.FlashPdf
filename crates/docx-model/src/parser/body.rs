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

//! The `w:body` walker: blocks in document order, section
//! boundaries, and the document skeleton around them.

use quick_xml::events::{BytesStart, Event};

use crate::document::{Block, Section};
use crate::error::ModelError;

use super::paragraph::parse_paragraph;
use super::section::{SectionProps, parse_section};
use super::table;
use super::{ParseContext, Scanner, feature_other, is_allowlisted};

/// Parse the `w:body` of the document part into sections.
///
/// Section boundaries: a `w:sectPr` inside a paragraph's `pPr`
/// closes the section that paragraph belongs to. A `w:sectPr` that
/// is a direct child of the body does NOT close anything (T28x law
/// L1, measured on the LO golden master): the top-level sectPrs
/// merge, per element with the last carrier winning, into the
/// properties of the FINAL section. Without any `sectPr` the
/// document is one section with the fallback properties (I-02:
/// `sections` is never empty).
pub(crate) fn parse_body(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
) -> Result<Vec<Section>, ModelError> {
    expect_document_open(scanner)?;
    expect_body_open(scanner)?;

    let mut sections: Vec<Section> = Vec::new();
    let mut open = OpenSection::default();
    // T28x L1: the merged properties of the final section.
    let mut body_props = SectionProps::default();

    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                handle_body_element(
                    scanner,
                    context,
                    &element,
                    &mut sections,
                    &mut open,
                    &mut body_props,
                    empty,
                )?;
            }
            Event::End(element) if element.name().as_ref() == "w:body" => break,
            Event::Eof => return Err(scanner.xml_error()),
            // Whitespace, comments and PIs between blocks.
            _ => {}
        }
    }

    expect_document_close(scanner)?;

    // The last section: closed by the merged top-level sectPrs (or
    // by the fallback properties when the body carries none).
    // G3 (law L-FINALSECT-EMPTY, the F-family probes
    // `TMP\g3\finalsect\probes.txt`): the final section is emitted
    // even when EMPTY - the body's last block is then the inline
    // host that ends the previous section, and LibreOffice still
    // gives that final section its own page (the parser used to
    // drop the phantom section and its geometry with it, so the
    // layout could never open the page).
    sections.push(open.finalize(body_props));

    // Causa C2 (law L-C2 errata): the style-mapped TOC field's
    // effect is part-wide, not positional - LibreOffice rewrites
    // the document model when it imports the field, so every
    // style-carrying paragraph of the body resolves its direct
    // `w:spacing` from the style chain, BEFORE the field too
    // (measured on the golden: the real document's title, which
    // precedes the field, renders at the style's before of 400
    // instead of the direct 480; bisect of the document, flip at
    // the field's `end`). The parse-time flag only reached the
    // paragraphs after the field - this walk extends it to the
    // whole part.
    if !context.toc_headings.is_empty() {
        for section in &mut sections {
            mark_toc_field_blocks(&mut section.body, &context.toc_headings);
        }
    }
    Ok(sections)
}

/// Set the causa-C2 flag on every paragraph of the `named` headings -
/// paragraphs, table cells and nested tables alike (the field's
/// model rewrite spares nothing).
fn mark_toc_field_blocks(blocks: &mut [Block], named: &[String]) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => {
                let style = paragraph.style_id.as_ref();
                paragraph.after_toc_field = style.is_some_and(|id| named.contains(id));
            }
            Block::Table(table) => {
                for row in &mut table.rows {
                    for cell in &mut row.cells {
                        mark_toc_field_blocks(&mut cell.content, named);
                    }
                }
            }
        }
    }
}

fn handle_body_element(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    sections: &mut Vec<Section>,
    open: &mut OpenSection,
    body_props: &mut SectionProps,
    empty: bool,
) -> Result<(), ModelError> {
    match element.name().as_ref() {
        "w:p" => {
            let (paragraph, section_props) = parse_paragraph(scanner, context, empty)?;
            open.body.push(Block::Paragraph(paragraph));
            if let Some(props) = section_props {
                sections.push(open.finalize(props));
            }
        }
        // T17a: the table structure enters the model (I-02
        // amendment); the vocabulary gate and the rendering
        // fallback live in the subtree parser.
        "w:tbl" => {
            let table = table::parse_table(scanner, context, empty)?;
            open.body.push(Block::Table(table));
        }
        "w:sectPr" => {
            // T28x law L1: a top-level sectPr is not a section
            // break - it merges into the final section's
            // properties, per element, the last carrier winning.
            let props = if empty {
                SectionProps::default()
            } else {
                parse_section(scanner, context)?
            };
            body_props.merge_later(props);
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

/// The section being built: its blocks. The properties arrive at
/// the section break, when it closes.
#[derive(Default)]
struct OpenSection {
    body: Vec<Block>,
}

impl OpenSection {
    /// Close the open section with the given properties and reset
    /// for the next one. The properties are normalized to their
    /// effective values first (T28x law L2: no `w:pgSz` means the
    /// fallback Letter page).
    fn finalize(&mut self, props: SectionProps) -> Section {
        let props = props.effective();
        Section {
            page: props.page,
            headers_footers: props.headers_footers,
            columns: props.columns,
            title_page: props.title_page,
            footnote_num_restart: props.footnote_num_restart.unwrap_or_default(),
            page_num_start: props.page_num_start,
            column_widths: props.column_widths,
            column_spaces: props.column_spaces,
            page_num_fmt: props.page_num_fmt.unwrap_or_default(),
            break_kind: props.break_kind.unwrap_or_default(),
            grid_line_pitch: props.grid_line_pitch,
            grid_char_space: props.grid_char_space,
            line_numbering: props.line_numbering,
            page_borders: props.page_borders,
            text_direction: props.text_direction,
            body: std::mem::take(&mut self.body),
        }
    }
}

/// Consume the prologue (declaration, comments, whitespace) and
/// the `w:document` start tag.
fn expect_document_open(scanner: &mut Scanner<'_>) -> Result<(), ModelError> {
    loop {
        match scanner.next()? {
            Event::Start(element) if element.name().as_ref() == "w:document" => {
                return Ok(());
            }
            Event::Start(_) => return Err(scanner.xml_error()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// Consume everything up to the `w:body` start tag.
fn expect_body_open(scanner: &mut Scanner<'_>) -> Result<(), ModelError> {
    loop {
        match scanner.next()? {
            Event::Start(element) if element.name().as_ref() == "w:body" => return Ok(()),
            Event::Start(_) => return Err(scanner.xml_error()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// Consume the `w:document` end tag and whatever trails it up to
/// the end of input; content after the body is malformed.
fn expect_document_close(scanner: &mut Scanner<'_>) -> Result<(), ModelError> {
    loop {
        match scanner.next()? {
            Event::End(element) if element.name().as_ref() == "w:document" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    loop {
        match scanner.next()? {
            Event::Eof => return Ok(()),
            Event::Start(_) | Event::End(_) => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}
