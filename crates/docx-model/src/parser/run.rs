// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The `w:r` parser: run content (text, tabs, breaks, footnote
//! references, complex fields) with in-field text suppression
//! (R-13 par. 5).

use quick_xml::events::{BytesStart, Event};

use crate::error::ModelError;
use crate::run::{BreakKind, FootnoteId, Run, RunContent};
use crate::unsupported::Feature;

use super::{ParseContext, Scanner, feature_other, is_allowlisted};

/// Parse one `w:r` whose `Start` was just read.
///
/// `field_depth` is the complex-field state of the enclosing
/// paragraph: `fldChar begin` opens a field, `fldChar end` closes
/// it, and while it is open no text flows (R-13 par. 5:
/// LibreOffice renders the field *result*, which the parser does
/// not evaluate).
pub(crate) fn parse_run(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    field_depth: &mut usize,
) -> Result<Run, ModelError> {
    let mut run = Run::default();
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    // Run properties (style, formatting): T08.
                    "w:rPr" => {
                        if !empty {
                            scanner.skip_subtree()?;
                        }
                    }
                    "w:t" => {
                        if !empty {
                            let text = collect_text(scanner, "w:t")?;
                            if *field_depth == 0 {
                                run.content.push(RunContent::Text(text));
                            }
                        }
                    }
                    "w:tab" => {
                        if *field_depth == 0 {
                            run.content.push(RunContent::Tab);
                        }
                        if !empty {
                            scanner.skip_subtree()?;
                        }
                    }
                    "w:br" => {
                        if *field_depth == 0 {
                            run.content
                                .push(RunContent::Break(break_kind(scanner, &element)?));
                        }
                        if !empty {
                            scanner.skip_subtree()?;
                        }
                    }
                    // R-13 par. 5: `w:cr` behaves like a line
                    // break.
                    "w:cr" => {
                        if *field_depth == 0 {
                            run.content.push(RunContent::Break(BreakKind::Line));
                        }
                        if !empty {
                            scanner.skip_subtree()?;
                        }
                    }
                    "w:footnoteReference" => {
                        let id = scanner.attribute_u32(&element, "w:id")?.unwrap_or_default();
                        run.content.push(RunContent::FootnoteRef(FootnoteId(id)));
                        context.note_unsupported(Feature::Footnote);
                        if !empty {
                            scanner.skip_subtree()?;
                        }
                    }
                    "w:fldChar" => {
                        match scanner.attribute(&element, "w:fldCharType")?.as_deref() {
                            Some("begin") => {
                                if *field_depth == 0 {
                                    context.note_unsupported(Feature::Field);
                                }
                                *field_depth += 1;
                            }
                            Some("end") => {
                                *field_depth = field_depth.saturating_sub(1);
                            }
                            // "separate" and friends: markers only.
                            _ => {}
                        }
                        if !empty {
                            scanner.skip_subtree()?;
                        }
                    }
                    "w:instrText" => {
                        // Field instruction: consumed and discarded
                        // (R-13 par. 5). A stray instruction outside
                        // any field still reports the feature.
                        if *field_depth == 0 {
                            context.note_unsupported(Feature::Field);
                        }
                        if !empty {
                            collect_text(scanner, "w:instrText")?;
                        }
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
            }
            Event::End(element) if element.name().as_ref() == "w:r" => break,
            Event::Eof => return Err(scanner.xml_error()),
            // Whitespace and comments between run children.
            _ => {}
        }
    }
    Ok(run)
}

/// The `w:br` type: absent and "textWrapping" are line breaks
/// (I-02 minor enum, decision 6).
fn break_kind(scanner: &Scanner<'_>, element: &BytesStart<'_>) -> Result<BreakKind, ModelError> {
    Ok(match scanner.attribute(element, "w:type")?.as_deref() {
        Some("page") => BreakKind::Page,
        Some("column") => BreakKind::Column,
        _ => BreakKind::Line,
    })
}

/// The character data of a text element (`w:t` or `w:instrText`),
/// entities unescaped and EOLs normalized per the XML version.
/// R-13 par. 3: no trimming, ever - `xml:space` is honored by not
/// touching the edges (the trailing space of "Oggetto: " is
/// significant).
fn collect_text(scanner: &mut Scanner<'_>, closing: &str) -> Result<String, ModelError> {
    let mut text = String::new();
    loop {
        let event = scanner.next()?;
        match event {
            Event::Text(content) => {
                text.push_str(&content.xml_content(scanner.xml_version()));
            }
            Event::GeneralRef(reference) => {
                text.push(scanner.resolve_reference(&reference)?);
            }
            Event::CData(content) => {
                text.push_str(&content.into_inner());
            }
            Event::End(element) if element.name().as_ref() == closing => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(text)
}
