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

//! The notes-part parser (task T21a, R-09 slice): the content of
//! one `w:footnotes`/`w:endnotes` part, parsed with the run
//! vocabulary - one paragraph at a time, like a header/footer part.
//! The part vocabulary carries entries and whole paragraphs only:
//! a table inside a note (or anything else the paragraph walker
//! does not know) is an honest `Feature::Other` at the part
//! location, never an error. The separator boilerplate entries are
//! entries like any other (id -1/0, kind set from `w:type`) - the
//! marker runs they carry are allowlisted (verbale lacuna 2).

use quick_xml::events::{BytesStart, Event};

use crate::document::{NoteEntry, NoteKind};
use crate::error::ModelError;

use super::paragraph::parse_paragraph;
use super::{ParseContext, Scanner, feature_other, is_allowlisted};

/// Parse the XML of one notes part (T21a). `part` is the canonical
/// part name - the location the part's reports carry; `rels` are
/// the part's own relationships. Returns the entries and the part's
/// report context, for the caller to merge.
pub(crate) fn parse_notes(
    xml: &str,
    part: &str,
    rels: Vec<ooxml_pkg::Relationship>,
    hidden_styles: std::rc::Rc<super::hidden_styles::HiddenStyles>,
    theme: std::rc::Rc<super::theme_ink::ThemeInk>,
) -> Result<(Vec<NoteEntry>, ParseContext), ModelError> {
    let mut context = ParseContext::for_part(rels, part.to_owned(), hidden_styles, theme);
    let mut scanner = Scanner::new(xml, part.to_owned());
    let mut entries = Vec::new();

    // Inside the root wrapper: the direct children are entries. An
    // entry walker consumes its own end tag, a skipped subtree its
    // own - so only the root's end tag surfaces here. An unexpected
    // root name is walked as content - lenient, the relationship
    // says what the part is, not the root (the T20a law).
    let mut in_root = false;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                if !in_root
                    && (element.name().as_ref() == "w:footnotes"
                        || element.name().as_ref() == "w:endnotes")
                {
                    in_root = !empty;
                } else {
                    handle_notes_element(
                        &mut scanner,
                        &mut context,
                        &element,
                        empty,
                        &mut entries,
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
    Ok((entries, context))
}

/// One direct child of the part root: a `w:footnote`/`w:endnote`
/// entry with its paragraphs, an allowlisted element skipped and
/// counted, anything else an honest `Feature::Other` at the part
/// location (the header/footer law mirrored).
fn handle_notes_element(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    empty: bool,
    entries: &mut Vec<NoteEntry>,
) -> Result<(), ModelError> {
    let name = element.name();
    if name.as_ref() != "w:footnote" && name.as_ref() != "w:endnote" {
        if is_allowlisted(name.as_ref()) {
            context.note_skipped(name.as_ref());
        } else {
            context.note_unsupported(feature_other(name.as_ref()));
        }
        scanner.skip_content(empty)?;
        return Ok(());
    }
    // The entry id is signed: the separator boilerplate is -1. A
    // missing or unparseable id stays 0, lenient.
    let id = scanner
        .attribute(element, "w:id")?
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or_default();
    let kind = match scanner.attribute(element, "w:type")?.as_deref() {
        Some("separator") => NoteKind::Separator,
        Some("continuationSeparator") => NoteKind::ContinuationSeparator,
        // "normal" and anything else the ST does not carry: a real
        // note (lenient, the corpus only writes the three).
        _ => NoteKind::Normal,
    };
    let mut paragraphs = Vec::new();
    let mut mark_props = None;
    if !empty {
        // The entry's own closing tag ends the walk: a child pair
        // that opens and closes returns to the entry depth, so the
        // test is strict (the `skip_subtree` law).
        let depth = scanner.depth;
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    context.count_rsid_attributes(&child);
                    match child.name().as_ref() {
                        "w:p" => {
                            let (paragraph, _) = parse_paragraph(scanner, context, empty)?;
                            if mark_props.is_none() {
                                mark_props = paragraph
                                    .runs
                                    .iter()
                                    .find(|run| run.content.is_empty())
                                    .cloned();
                            }
                            paragraphs.push(paragraph);
                        }
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_content(empty)?;
                        }
                        _ => {
                            context.note_unsupported(feature_other(child.name().as_ref()));
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(_) if scanner.depth < depth => break,
                Event::Eof => return Err(scanner.xml_error()),
                // Whitespace between the entry's children.
                _ => {}
            }
        }
    }
    entries.push(NoteEntry {
        id,
        kind,
        paragraphs,
        mark_props,
    });
    Ok(())
}
