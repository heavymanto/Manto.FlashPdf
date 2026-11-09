// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The `w:p` parser: paragraph properties (style, tab stops,
//! embedded section break), runs, hyperlinks and simple fields.

use quick_xml::events::{BytesStart, Event};

use crate::error::ModelError;
use crate::paragraph::{Paragraph, TabAlignment, TabLeader, TabStop};
use crate::run::{FieldRef, Hyperlink, Run, RunContent};
use crate::unsupported::Feature;

use super::run::parse_run;
use super::section::SectionProps;
use super::{ParseContext, Scanner, feature_other, is_allowlisted, is_ppr_deferred};

/// Parse one `w:p`. Returns the paragraph and, when its `pPr`
/// carries a `w:sectPr`, the properties of the section that this
/// paragraph closes (the paragraph stays in that section).
pub(crate) fn parse_paragraph(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<(Paragraph, Option<SectionProps>), ModelError> {
    let mut paragraph = Paragraph::default();
    let mut section_props = None;
    // Complex-field state, shared by every run of the paragraph:
    // `fldChar begin`..`fldChar end` suppresses the text in
    // between (R-13 par. 5).
    let mut field_depth = 0usize;

    if !empty {
        loop {
            let event = scanner.next()?;
            match event {
                Event::Start(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "w:pPr" => {
                            let props = parse_ppr(scanner, context)?;
                            paragraph.style_id = props.style_id;
                            paragraph.props.tabs = props.tabs;
                            section_props = props.section;
                        }
                        "w:r" => {
                            paragraph
                                .runs
                                .push(parse_run(scanner, context, &mut field_depth)?);
                        }
                        "w:hyperlink" => {
                            let hyperlink = parse_hyperlink(
                                scanner,
                                context,
                                &element,
                                false,
                                &mut field_depth,
                            )?;
                            attach(&mut paragraph, RunContent::Hyperlink(hyperlink));
                        }
                        "w:fldSimple" => {
                            let field = parse_fld_simple(scanner, context, &element, false)?;
                            attach(&mut paragraph, RunContent::Field(field));
                        }
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_subtree()?;
                        }
                        _ => {
                            context.note_unsupported(feature_other(element.name().as_ref()));
                            scanner.skip_subtree()?;
                        }
                    }
                }
                Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        // An empty `w:pPr` carries nothing.
                        "w:pPr" => {}
                        "w:r" => paragraph.runs.push(Run::default()),
                        "w:hyperlink" => {
                            let hyperlink = parse_hyperlink(
                                scanner,
                                context,
                                &element,
                                true,
                                &mut field_depth,
                            )?;
                            attach(&mut paragraph, RunContent::Hyperlink(hyperlink));
                        }
                        "w:fldSimple" => {
                            let field = parse_fld_simple(scanner, context, &element, true)?;
                            attach(&mut paragraph, RunContent::Field(field));
                        }
                        name if is_allowlisted(name) => context.note_skipped(name),
                        _ => {
                            context.note_unsupported(feature_other(element.name().as_ref()));
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "w:p" => break,
                Event::Eof => return Err(scanner.xml_error()),
                // Whitespace and comments between run-level
                // elements.
                _ => {}
            }
        }
    }

    Ok((paragraph, section_props))
}

/// Append paragraph-level run content to the last run, opening one
/// if none exists yet: the model flattens hyperlinks and simple
/// fields into run content (I-02 decision 10).
fn attach(paragraph: &mut Paragraph, content: RunContent) {
    if let Some(run) = paragraph.runs.last_mut() {
        run.content.push(content);
    } else {
        paragraph.runs.push(Run {
            content: vec![content],
            ..Run::default()
        });
    }
}

/// Parse the `w:pPr` of a paragraph: style, tab stops and the
/// embedded section break. Everything else known is deferred to
/// T08 (skipped silently); the unknown becomes `Feature::Other`.
fn parse_ppr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
) -> Result<ParagraphProperties, ModelError> {
    let mut props = ParagraphProperties {
        style_id: None,
        tabs: Vec::new(),
        section: None,
    };

    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    "w:pStyle" => {
                        props.style_id = scanner.attribute(&element, "w:val")?;
                        if !empty {
                            scanner.skip_subtree()?;
                        }
                    }
                    "w:tabs" => {
                        props.tabs = parse_tabs(scanner, context)?;
                    }
                    "w:sectPr" => {
                        props.section = if empty {
                            Some(SectionProps::default())
                        } else {
                            Some(super::section::parse_section(scanner, context)?)
                        };
                    }
                    name if is_allowlisted(name) => {
                        context.note_skipped(name);
                        if !empty {
                            scanner.skip_subtree()?;
                        }
                    }
                    name if is_ppr_deferred(name) => {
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
            Event::End(element) if element.name().as_ref() == "w:pPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }

    Ok(props)
}

/// What one `w:pPr` contributes to its paragraph (T07 slice).
struct ParagraphProperties {
    style_id: Option<String>,
    tabs: Vec<TabStop>,
    section: Option<SectionProps>,
}

/// Parse the `w:tabs` of a paragraph (I-02 decision 9): explicit
/// tab stops with position, alignment and leader.
fn parse_tabs(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
) -> Result<Vec<TabStop>, ModelError> {
    let mut tabs = Vec::new();
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                if element.name().as_ref() == "w:tab" {
                    let value = scanner.attribute(&element, "w:val")?;
                    // "clear" removes an inherited stop: nothing to
                    // model.
                    if value.as_deref() != Some("clear") {
                        tabs.push(TabStop {
                            position: scanner
                                .attribute_twips(&element, "w:pos")?
                                .unwrap_or_default(),
                            alignment: match value.as_deref() {
                                Some("center") => TabAlignment::Center,
                                Some("right") => TabAlignment::Right,
                                Some("decimal") => TabAlignment::Decimal,
                                Some("bar") => TabAlignment::Bar,
                                _ => TabAlignment::Left,
                            },
                            leader: match scanner.attribute(&element, "w:leader")?.as_deref() {
                                Some("dot") => Some(TabLeader::Dots),
                                Some("hyphen") => Some(TabLeader::Hyphens),
                                Some("underscore") => Some(TabLeader::Underscore),
                                _ => None,
                            },
                        });
                    }
                    if !empty {
                        scanner.skip_subtree()?;
                    }
                } else {
                    context.note_unsupported(feature_other(element.name().as_ref()));
                    if !empty {
                        scanner.skip_subtree()?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == "w:tabs" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(tabs)
}

/// Parse one `w:hyperlink`: the target comes from the document
/// relationships (`r:id`, external mode kept raw per I-01) or from
/// the internal `w:anchor`. The child runs are the visible
/// content (I-02 decision 10).
fn parse_hyperlink(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    empty: bool,
    field_depth: &mut usize,
) -> Result<Hyperlink, ModelError> {
    let id = scanner.attribute(element, "r:id")?;
    let anchor = scanner.attribute(element, "w:anchor")?;
    let (target, external) = if let Some(id) = &id {
        match context.relationship(id) {
            Some(relationship) => (
                relationship.target.clone(),
                relationship.mode == ooxml_pkg::TargetMode::External,
            ),
            // Dangling r:id: kept empty rather than inventing a
            // target (documented gap in the T07 report).
            None => (String::new(), false),
        }
    } else if let Some(anchor) = &anchor {
        (anchor.clone(), false)
    } else {
        (String::new(), false)
    };

    let mut hyperlink = Hyperlink {
        target,
        external,
        runs: Vec::new(),
    };
    if !empty {
        loop {
            let event = scanner.next()?;
            match event {
                Event::Start(element) => {
                    context.count_rsid_attributes(&element);
                    if element.name().as_ref() == "w:r" {
                        hyperlink
                            .runs
                            .push(parse_run(scanner, context, field_depth)?);
                    } else if is_allowlisted(element.name().as_ref()) {
                        context.note_skipped(element.name().as_ref());
                        scanner.skip_subtree()?;
                    } else {
                        context.note_unsupported(feature_other(element.name().as_ref()));
                        scanner.skip_subtree()?;
                    }
                }
                Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    if element.name().as_ref() == "w:r" {
                        hyperlink.runs.push(Run::default());
                    } else if is_allowlisted(element.name().as_ref()) {
                        context.note_skipped(element.name().as_ref());
                    } else {
                        context.note_unsupported(feature_other(element.name().as_ref()));
                    }
                }
                Event::End(element) if element.name().as_ref() == "w:hyperlink" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    // I-02 parser invariant: every hyperlink has at least one run.
    if hyperlink.runs.is_empty() {
        hyperlink.runs.push(Run::default());
    }
    Ok(hyperlink)
}

/// Parse one `w:fldSimple` (R-13 par. 5: fields contribute no
/// text): the instruction is kept verbatim, the cached result
/// (the child runs) is skipped entirely.
fn parse_fld_simple(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    empty: bool,
) -> Result<FieldRef, ModelError> {
    context.note_unsupported(Feature::Field);
    let instruction = scanner.attribute(element, "w:instr")?.unwrap_or_default();
    if !empty {
        scanner.skip_subtree()?;
    }
    Ok(FieldRef { instruction })
}
