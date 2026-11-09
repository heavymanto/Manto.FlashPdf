// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The `w:body` walker: blocks in document order, section
//! boundaries, and the document skeleton around them.

use quick_xml::events::{BytesStart, Event};

use crate::document::{Block, Section};
use crate::error::ModelError;
use crate::unsupported::Feature;

use super::paragraph::parse_paragraph;
use super::section::{SectionProps, parse_section};
use super::{ParseContext, Scanner, feature_other, is_allowlisted};

/// Parse the `w:body` of the document part into sections.
///
/// Section boundaries: a `w:sectPr` inside a paragraph's `pPr`
/// closes the section that paragraph belongs to; the body-level
/// trailing `w:sectPr` closes the last section. Without any
/// `sectPr` the document is one section with default properties
/// (I-02: `sections` is never empty).
pub(crate) fn parse_body(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
) -> Result<Vec<Section>, ModelError> {
    expect_document_open(scanner)?;
    expect_body_open(scanner)?;

    let mut sections: Vec<Section> = Vec::new();
    let mut open = OpenSection::default();

    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                handle_body_element(scanner, context, &element, &mut sections, &mut open, empty)?;
            }
            Event::End(element) if element.name().as_ref() == "w:body" => break,
            Event::Eof => return Err(scanner.xml_error()),
            // Whitespace, comments and PIs between blocks.
            _ => {}
        }
    }

    expect_document_close(scanner)?;

    // The last section: still open when no trailing `sectPr`
    // closed it. A phantom empty one is never appended.
    if !open.body.is_empty() || sections.is_empty() {
        sections.push(open.finalize(SectionProps::default()));
    }
    Ok(sections)
}

fn handle_body_element(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    sections: &mut Vec<Section>,
    open: &mut OpenSection,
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
        // Structure is parsed in a later phase; the content is
        // skipped (double threshold, I-02 decision 2).
        "w:tbl" => {
            context.note_unsupported(Feature::Table);
            if !empty {
                scanner.skip_subtree()?;
            }
        }
        "w:sectPr" => {
            let props = if empty {
                SectionProps::default()
            } else {
                parse_section(scanner, context)?
            };
            sections.push(open.finalize(props));
        }
        name if is_allowlisted(name) => {
            context.note_skipped(name);
            if !empty {
                scanner.skip_subtree()?;
            }
        }
        _ => {
            context.note_unsupported(feature_other(element.name().as_ref()));
            if !empty {
                scanner.skip_subtree()?;
            }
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
    /// for the next one.
    fn finalize(&mut self, props: SectionProps) -> Section {
        Section {
            page: props.page,
            headers_footers: props.headers_footers,
            columns: props.columns,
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
