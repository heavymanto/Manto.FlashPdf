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

//! The `w:p` parser: paragraph properties (style, tab stops,
//! embedded section break), runs, hyperlinks and simple fields.

use quick_xml::events::{BytesStart, Event};

use crate::error::ModelError;
use crate::math::MathZone;
use crate::paragraph::{
    Alignment, BorderBottom, FrameProps, Indent, LineSpacing, NumberingRef, Paragraph,
    ParagraphFill, ParagraphProps, TabAlignment, TabLeader, TabStop,
};
use crate::run::{FieldRef, Hyperlink, Revision, RevisionKind, Run, RunContent};
use crate::table::BorderStyle;
use crate::unsupported::Feature;

use super::math::parse_math_zone;
use super::run::{FieldState, parse_run, rgb, run_shading};
use super::section::SectionProps;
use super::{
    ParseContext, Scanner, feature_other, is_allowlisted, is_ppr_unrepresented, on_off,
    on_off_attribute,
};

/// Parse one `w:p`. Returns the paragraph and, when its `pPr`
/// carries a `w:sectPr`, the properties of the section that this
/// paragraph closes (the paragraph stays in that section).
pub(crate) fn parse_paragraph(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<(Paragraph, Option<SectionProps>), ModelError> {
    // Causa C2 (law L-C2): the document-level flag read BEFORE this
    // paragraph's own runs - the field ¶ itself stays clean, every
    // following one carries it.
    let mut paragraph = Paragraph {
        after_toc_field: false,
        ..Paragraph::default()
    };
    let mut section_props = None;
    // A paragraph inside a textbox leaves the one around it as it was.
    let outer_space_tw = std::mem::take(&mut context.space_after_tw);
    let hidden = context.hidden_styles.hides_paragraph(None);
    let outer_hidden = std::mem::replace(&mut context.paragraph_hidden, hidden);
    let mut mark_vanish = None;
    // Complex-field state, shared by every run of the paragraph
    // (R-13 par. 5; the part-mode placeholder law since T20b): see
    // [`FieldState`].
    let mut fields = FieldState::new();
    fields.carry_toc(context.toc_open);
    // Causa 19 (L-CHANGE-BAR): any tracked change in this paragraph
    // raises the bar flag.
    let mut changed = false;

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
                            paragraph.props = props.props;
                            paragraph.props.tabs = props.tabs;
                            paragraph.mark = props.mark;
                            mark_vanish = props.mark_vanish;
                            context.paragraph_hidden = context
                                .hidden_styles
                                .hides_paragraph(paragraph.style_id.as_deref());
                            context.space_after_tw = declared_space_after_tw(&paragraph.props);
                            // Causa 19: the pilcrow del/ins read by
                            // parse_ppr raises the bar flag too.
                            changed |= paragraph.props.mark_revision;
                            section_props = props.section;
                        }
                        "w:r" => {
                            paragraph
                                .runs
                                .push(parse_run(scanner, context, &mut fields)?);
                        }
                        "w:hyperlink" => {
                            let hyperlink =
                                parse_hyperlink(scanner, context, &element, false, &mut fields)?;
                            attach(&mut paragraph, RunContent::Hyperlink(hyperlink));
                        }
                        "w:fldSimple" => {
                            if context.is_part() {
                                if let Some(field) =
                                    parse_fld_simple(scanner, context, &element, false)?
                                {
                                    attach(&mut paragraph, RunContent::Field(field));
                                }
                            } else {
                                parse_fld_simple_body(
                                    scanner,
                                    context,
                                    false,
                                    &mut paragraph,
                                    &mut fields,
                                )?;
                            }
                        }
                        // T27a (I-02 amendment, 22 Nov 2026): the
                        // OMML zone is model vocabulary - the typed
                        // tree of the minimum perimeter (R-16 Q1).
                        // The parser is silent (pattern T21a): the
                        // engine walk owns the honest reasons while
                        // the formulas wait for T27b/T27c.
                        "m:oMath" => {
                            let zone = parse_math_zone(scanner, context, false)?;
                            attach(&mut paragraph, RunContent::Math(zone));
                        }
                        // R-16 L9: the `m:oMathPara` wrapper is
                        // transparent - each `m:oMath` child is its
                        // own zone on the host paragraph. The wrapper
                        // itself is benign and counted.
                        "m:oMathPara" => {
                            context.note_skipped("m:oMathPara");
                            parse_omath_para(scanner, context, &mut paragraph)?;
                        }
                        // DOCX-NEW causa 18 (L-SMARTTAG): the wrapper
                        // is transparent in LibreOffice (L4-51 unwrap
                        // probe, righe_ok 100%) - the runs inside flow
                        // and the element is counted as benign. The
                        // matching End falls through the catch-all.
                        "w:smartTag" => {
                            context.note_skipped("w:smartTag");
                        }
                        // DOCX-NEW causa 19 (REVISIONI-MARCHE): the
                        // tracked-change wrappers push their revision
                        // (L-PALETTE: the author registers at first
                        // appearance) and the runs inside flow with
                        // the mark; the End arm pops the stack. The
                        // causa-18 honest reasons are discharged -
                        // the marks are rendered downstream.
                        "w:del" | "w:ins" | "w:moveFrom" | "w:moveTo" => {
                            let kind = match element.name().as_ref() {
                                "w:del" => RevisionKind::Delete,
                                "w:ins" => RevisionKind::Insert,
                                "w:moveFrom" => RevisionKind::MoveFrom,
                                _ => RevisionKind::MoveTo,
                            };
                            let author =
                                scanner.attribute(&element, "w:author")?.unwrap_or_default();
                            let index = context.revision_author_index(&author);
                            context.push_revision(Revision {
                                kind,
                                author: index,
                            });
                            changed = true;
                        }
                        // DOCX-NEW causa 19 (L-MOVES): the move range
                        // markers are benign fences around the moved
                        // fragment.
                        "w:moveFromRangeStart"
                        | "w:moveFromRangeEnd"
                        | "w:moveToRangeStart"
                        | "w:moveToRangeEnd" => {
                            context.note_skipped(element.name().as_ref());
                            scanner.skip_subtree()?;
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
                            let hyperlink =
                                parse_hyperlink(scanner, context, &element, true, &mut fields)?;
                            attach(&mut paragraph, RunContent::Hyperlink(hyperlink));
                        }
                        "w:fldSimple" => {
                            if context.is_part() {
                                if let Some(field) =
                                    parse_fld_simple(scanner, context, &element, true)?
                                {
                                    attach(&mut paragraph, RunContent::Field(field));
                                }
                            } else {
                                parse_fld_simple_body(
                                    scanner,
                                    context,
                                    true,
                                    &mut paragraph,
                                    &mut fields,
                                )?;
                            }
                        }
                        // T27a: a self-closing zone is an empty zone;
                        // a self-closing wrapper carries nothing.
                        "m:oMath" => {
                            attach(&mut paragraph, RunContent::Math(MathZone::default()));
                        }
                        // DOCX-NEW causa 18: a self-closing smartTag
                        // carries nothing (L-SMARTTAG).
                        "w:smartTag" => context.note_skipped("w:smartTag"),
                        // DOCX-NEW causa 19: a self-closing revision
                        // wrapper carries nothing (counted, never
                        // silent).
                        "w:del" | "w:ins" | "w:moveFrom" | "w:moveTo" => {
                            context.note_skipped(element.name().as_ref());
                        }
                        // Causa 19 (L-MOVES): the range markers are
                        // self-closing fences - benign.
                        "w:moveFromRangeStart"
                        | "w:moveFromRangeEnd"
                        | "w:moveToRangeStart"
                        | "w:moveToRangeEnd" => {
                            context.note_skipped(element.name().as_ref());
                        }
                        name if is_allowlisted(name) => context.note_skipped(name),
                        _ => {
                            context.note_unsupported(feature_other(element.name().as_ref()));
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "w:p" => break,
                // Causa 19: the tracked-change wrappers close here -
                // the revision stack pops.
                Event::End(element)
                    if matches!(
                        element.name().as_ref(),
                        "w:del" | "w:ins" | "w:moveFrom" | "w:moveTo"
                    ) =>
                {
                    context.pop_revision();
                }
                Event::Eof => return Err(scanner.xml_error()),
                // Whitespace and comments between run-level
                // elements.
                _ => {}
            }
        }
    }

    // Causa 19 (L-CHANGE-BAR): the paragraph carries a tracked
    // change - the bar flag rises for run-level revisions, moved
    // fragments and pilcrow changes alike.
    paragraph.mark_revision = changed;
    // Causa C2 (law L-C2): the headings a TOC field of this paragraph
    // names.
    context.toc_headings.extend(fields.take_toc_headings());
    context.toc_open = fields.inside_toc();
    // L-SDTEMPTY (R-02, `sonda482.py`): the end of a content control above
    // leaves an empty paragraph empty.
    let closes_control = |run: &Run| {
        !run.content.is_empty()
            && run
                .content
                .iter()
                .all(|content| matches!(content, RunContent::SdtEdge { open: false }))
    };
    if paragraph.runs.iter().all(closes_control) {
        paragraph.runs.clear();
    }
    // L-STYLEHIDDEN (R-48): a paragraph hidden by its style that shows no
    // text is empty and hidden. With visible text its mark stays.
    if context.paragraph_hidden
        && mark_vanish.is_none()
        && paragraph
            .runs
            .iter()
            .all(|run| run.hidden && run.content.is_empty())
    {
        paragraph.runs.clear();
        paragraph.mark.get_or_insert_with(Run::default).hidden = true;
    }
    context.paragraph_hidden = outer_hidden;
    context.space_after_tw = outer_space_tw;
    Ok((paragraph, section_props))
}

/// The space after the paragraph an inline VML picture repeats below
/// itself (L-VMLAFTER): the declared number, not the automatic one.
fn declared_space_after_tw(props: &ParagraphProps) -> i32 {
    match (props.after_autospacing, props.spacing_after) {
        (Some(true), _) | (_, None) => 0,
        (_, Some(space)) => space.get().max(0),
    }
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

/// Parse the `w:pPr` of a paragraph (R-01 par. 4.5): style, tab
/// stops, the embedded section break and the direct paragraph
/// formatting, verbatim. What the vocabulary does not carry is
/// counted, never silent (R-01 D9); the unknown becomes
/// `Feature::Other`. The style cascade belongs to `docx-styles`
/// (I-03).
fn parse_ppr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
) -> Result<ParagraphProperties, ModelError> {
    let mut props = ParagraphProperties {
        style_id: None,
        tabs: Vec::new(),
        section: None,
        props: ParagraphProps::default(),
        mark: None,
        mark_vanish: None,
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
                        scanner.skip_content(empty)?;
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
                    "w:jc" => {
                        props.props.alignment =
                            match scanner.attribute(&element, "w:val")?.as_deref() {
                                Some("left") | Some("start") => Some(Alignment::Left),
                                Some("center") => Some(Alignment::Center),
                                Some("right") | Some("end") => Some(Alignment::Right),
                                Some("both") => Some(Alignment::Justify),
                                Some("distribute") => Some(Alignment::Distribute),
                                // Other ST values stay undeclared:
                                // counted, never silent (R-01 D9).
                                _ => {
                                    context.note_skipped("w:jc");
                                    None
                                }
                            };
                        scanner.skip_content(empty)?;
                    }
                    "w:spacing" => {
                        props.props.spacing_before =
                            scanner.attribute_twips(&element, "w:before")?;
                        props.props.spacing_after = scanner.attribute_twips(&element, "w:after")?;
                        // ERRATA L-LISTSPACING (batch 10): the
                        // autospacing attributes ride the same
                        // element - presence is the payload, the
                        // value is carried for the record.
                        props.props.before_autospacing =
                            on_off_attribute(scanner, &element, "w:beforeAutospacing")?;
                        props.props.after_autospacing =
                            on_off_attribute(scanner, &element, "w:afterAutospacing")?;
                        props.props.before_declared_directly = props.props.spacing_before.is_some()
                            && props.props.before_autospacing.is_none();
                        if let Some(line) = scanner.attribute_twips(&element, "w:line")? {
                            props.props.line_spacing =
                                match scanner.attribute(&element, "w:lineRule")?.as_deref() {
                                    Some("exact") => Some(LineSpacing::Exact(line)),
                                    Some("atLeast") => Some(LineSpacing::AtLeast(line)),
                                    // "auto" is the WordprocessingML default.
                                    None | Some("auto") => {
                                        Some(LineSpacing::Multiple(line.get() as f32 / 240.0))
                                    }
                                    _ => {
                                        context.note_skipped("w:spacing");
                                        None
                                    }
                                };
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:ind" => {
                        // DOCX-NEW causa 7 (law L-UMASURE): the
                        // strict-OOXML flavor spells the indents
                        // `w:start`/`w:end` - the synonyms of
                        // `w:left`/`w:right`. The transitional
                        // attribute wins when both appear.
                        let left = match scanner.attribute_twips(&element, "w:left")? {
                            Some(left) => Some(left),
                            None => scanner.attribute_twips(&element, "w:start")?,
                        };
                        let right = match scanner.attribute_twips(&element, "w:right")? {
                            Some(right) => Some(right),
                            None => scanner.attribute_twips(&element, "w:end")?,
                        };
                        let indent = Indent {
                            left,
                            right,
                            first_line: scanner.attribute_twips(&element, "w:firstLine")?,
                            hanging: scanner.attribute_twips(&element, "w:hanging")?,
                        };
                        if indent != Indent::default() {
                            props.props.indent = Some(indent);
                        }
                        // L-INDCHARS: a broken value counts as absent.
                        let chars = |name: &str| -> Result<Option<i32>, ModelError> {
                            Ok(scanner
                                .attribute(&element, name)?
                                .and_then(|raw| raw.parse::<i16>().ok())
                                .map(i32::from))
                        };
                        props.props.indent_chars = crate::IndentChars {
                            left: chars("w:leftChars")?,
                            first_line: chars("w:firstLineChars")?,
                            hanging: chars("w:hangingChars")?,
                        };
                        scanner.skip_content(empty)?;
                    }
                    "w:suppressAutoHyphens" => {
                        props.props.suppress_auto_hyphens = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:snapToGrid" => {
                        props.props.snap_to_grid = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:contextualSpacing" => {
                        props.props.contextual_spacing = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:pageBreakBefore" => {
                        props.props.page_break_before = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:keepNext" => {
                        props.props.keep_with_next = on_off(scanner, &element)?;
                        scanner.skip_content(empty)?;
                    }
                    "w:keepLines" => {
                        props.props.keep_lines = on_off(scanner, &element)?;
                        scanner.skip_content(empty)?;
                    }
                    "w:framePr" => {
                        props.props.frame = parse_frame_pr(scanner, &element)?;
                        scanner.skip_content(empty)?;
                    }
                    "w:widowControl" => {
                        props.props.widow_control = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:numPr" => {
                        props.props.numbering = parse_numpr(scanner, context, empty)?;
                    }
                    "w:pBdr" => {
                        let sides = parse_pbdr(scanner, context, empty)?;
                        props.props.border_bottom = sides.bottom;
                        props.props.border_top = sides.top;
                        props.props.border_left = sides.left.map(Box::new);
                        props.props.border_right = sides.right.map(Box::new);
                        props.props.border_between = sides.between;
                    }
                    // L-PARASHD (R-26): the fill of the paragraph, one
                    // colour for the whole pattern like a run's.
                    "w:shd" => {
                        let val = scanner.attribute(&element, "w:val")?;
                        let ink = scanner.attribute(&element, "w:color")?;
                        let paper = scanner.attribute(&element, "w:fill")?;
                        // A `nil` pattern declares nothing.
                        if val.as_deref() != Some("nil") {
                            let color =
                                run_shading(val.as_deref(), ink.as_deref(), paper.as_deref());
                            props.props.shading =
                                Some(color.map_or(ParagraphFill::Clear, ParagraphFill::Solid));
                        }
                        scanner.skip_content(empty)?;
                    }
                    // I-02 amendment (T28m, law M1): the
                    // paragraph-mark rPr parses with the run parser
                    // into the paragraph's mark run - the metrics of
                    // an empty paragraph's line. The R-01 D10
                    // deferral is closed (the `w:keepLines` T11b
                    // precedent). An EMPTY `<w:rPr/>` element
                    // declares nothing.
                    "w:rPr" => {
                        if empty {
                            scanner.skip_content(empty)?;
                        } else {
                            let mut mark = Run::default();
                            super::run::parse_rpr(scanner, context, &mut mark, empty)?;
                            // Causa 19 (L-CHANGE-BAR): a pilcrow
                            // del/ins met inside the mark rPr raises
                            // the bar flag (read-and-reset; a run rPr
                            // never carries them, CT_RPr has no such
                            // child).
                            props.props.mark_revision = context.take_revision_mark_in_rpr();
                            props.mark_vanish = context.declared_vanish;
                            props.mark = Some(mark);
                        }
                    }
                    name if is_allowlisted(name) => {
                        context.note_skipped(name);
                        scanner.skip_content(empty)?;
                    }
                    name if is_ppr_unrepresented(name) => {
                        context.note_skipped(name);
                        scanner.skip_content(empty)?;
                    }
                    _ => {
                        context.note_unsupported(feature_other(element.name().as_ref()));
                        scanner.skip_content(empty)?;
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

/// What one `w:pPr` contributes to its paragraph.
struct ParagraphProperties {
    style_id: Option<String>,
    tabs: Vec<TabStop>,
    section: Option<SectionProps>,
    props: ParagraphProps,
    /// The paragraph-mark run (T28m law M1): `w:pPr/w:rPr` parsed
    /// with the run parser.
    mark: Option<Run>,
    /// The `w:vanish` that mark declares itself.
    mark_vanish: Option<bool>,
}

/// Parse `w:pBdr` (I-02 amendment, 11 Nov 2026): only the bottom
/// side is modeled - it feeds the paragraph-boundary step (R-04
/// section 4.1 errata). The other sides are counted under their
/// qualified names, never silent (R-01 D9); anything unknown
/// inside the subtree becomes `Feature::Other`.
/// `w:framePr` attributes (I-02 amendment L-DIAG-210). Every attribute
/// is optional: an absent one is inherited from the style chain.
fn parse_frame_pr(
    scanner: &mut Scanner<'_>,
    element: &BytesStart<'_>,
) -> Result<Option<FrameProps>, ModelError> {
    let frame = FrameProps {
        width: scanner.attribute_twips(element, "w:w")?,
        height: scanner.attribute_twips(element, "w:h")?,
        x: scanner.attribute_twips(element, "w:x")?,
        y: scanner.attribute_twips(element, "w:y")?,
        h_anchor: scanner.attribute(element, "w:hAnchor")?,
        v_anchor: scanner.attribute(element, "w:vAnchor")?,
        wrap: scanner.attribute(element, "w:wrap")?,
        x_align: scanner.attribute(element, "w:xAlign")?,
        y_align: scanner.attribute(element, "w:yAlign")?,
        height_rule: scanner.attribute(element, "w:hRule")?,
        h_space: scanner.attribute_twips(element, "w:hSpace")?,
        v_space: scanner.attribute_twips(element, "w:vSpace")?,
        drop_cap: scanner.attribute(element, "w:dropCap")?,
        lines: scanner
            .attribute(element, "w:lines")?
            .and_then(|raw| raw.parse().ok()),
    };
    Ok(Some(frame))
}

struct PbdrSides {
    bottom: Option<BorderBottom>,
    top: Option<BorderBottom>,
    left: Option<BorderBottom>,
    right: Option<BorderBottom>,
    between: bool,
}

fn parse_pbdr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<PbdrSides, ModelError> {
    let mut bottom = None;
    let mut top = None;
    let mut left = None;
    let mut right = None;
    let mut between = false;
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "w:bottom" => {
                            bottom = parse_border_bottom(scanner, &element, context)?;
                            // A side without `w:val` cannot say what
                            // it is: counted, never silent (R-01
                            // D9). A `nil` bottom is a value and
                            // stays parsed.
                            if bottom.is_none() {
                                context.note_skipped("w:pBdr/w:bottom");
                            }
                            scanner.skip_content(empty)?;
                        }
                        "w:top" => {
                            top = parse_border_bottom(scanner, &element, context)?;
                            if top.is_none() {
                                context.note_skipped("w:pBdr/w:top");
                            }
                            scanner.skip_content(empty)?;
                        }
                        "w:left" => {
                            left = parse_border_bottom(scanner, &element, context)?;
                            if left.is_none() {
                                context.note_skipped("w:pBdr/w:left");
                            }
                            scanner.skip_content(empty)?;
                        }
                        "w:right" => {
                            right = parse_border_bottom(scanner, &element, context)?;
                            if right.is_none() {
                                context.note_skipped("w:pBdr/w:right");
                            }
                            scanner.skip_content(empty)?;
                        }
                        "w:between" => {
                            between = true;
                            context.note_skipped("w:pBdr/w:between");
                            scanner.skip_content(empty)?;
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
                }
                Event::End(element) if element.name().as_ref() == "w:pBdr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(PbdrSides {
        bottom,
        top,
        left,
        right,
        between,
    })
}

/// Parse one `w:bottom` side (I-02 amendment): `w:val` (style),
/// `w:sz` (eighths of a point), `w:space` (points) and `w:color`
/// (the run-color law D7, amendment 12 Nov 2026: `w:val` wins;
/// `auto` and a bare `w:themeColor` leave the color undeclared -
/// counted, never silent). Without `w:val` there is no border to
/// model: the side is counted, never silent.
fn parse_border_bottom(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    context: &mut ParseContext,
) -> Result<Option<BorderBottom>, ModelError> {
    let Some(value) = scanner.attribute(element, "w:val")? else {
        return Ok(None);
    };
    // "nil" and "none" are the explicit no-border of ST_Border;
    // anything unknown is preserved raw (the BorderStyle
    // contract).
    let style = match value.as_str() {
        "nil" | "none" => BorderStyle::Nil,
        "single" => BorderStyle::Single,
        "double" => BorderStyle::Double,
        "dashed" => BorderStyle::Dashed,
        "dotted" => BorderStyle::Dotted,
        other => BorderStyle::Other(other.to_owned()),
    };
    let width_eighths = scanner
        .attribute_u32(element, "w:sz")?
        .map(|sz| sz.min(u8::MAX as u32) as u8)
        .unwrap_or(0);
    let space_pt = scanner
        .attribute_u32(element, "w:space")?
        .map(|space| space.min(u8::MAX as u32) as u8)
        .unwrap_or(0);
    // The run-color law D7, mirrored on the attribute form: an
    // explicit non-`auto` `w:color` wins over the `w:themeColor`
    // sitting next to it; `auto`, an unparsable value or a bare
    // themeColor leave the color undeclared - counted, never
    // silent. No color attribute at all is simply the Word
    // default: nothing to count.
    let color = match scanner.attribute(element, "w:color")? {
        Some(value) if value != "auto" => match rgb(&value) {
            Some(color) => Some(color),
            None => {
                context.note_skipped("w:pBdr/w:bottom/w:color");
                None
            }
        },
        Some(_) => {
            context.note_skipped("w:pBdr/w:bottom/w:color");
            None
        }
        None => {
            if scanner.attribute(element, "w:themeColor")?.is_some() {
                context.note_skipped("w:pBdr/w:bottom/w:color");
            }
            None
        }
    };
    Ok(Some(BorderBottom {
        style,
        width_eighths,
        space_pt,
        color,
    }))
}

/// Parse `w:numPr` (I-02 decision 9): the numbering reference of a
/// list paragraph. Without `w:numId` there is no numbering at all
/// (R-01 par. 5: the Subtitle style of the python-docx template
/// carries such a numPr and LibreOffice renders no marker).
fn parse_numpr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<Option<NumberingRef>, ModelError> {
    let mut numbering = None;
    if !empty {
        let mut num_id = None;
        let mut level = 0u32;
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "w:ilvl" => {
                            level = scanner.attribute_u32(&element, "w:val")?.unwrap_or(0);
                            scanner.skip_content(empty)?;
                        }
                        "w:numId" => {
                            num_id = scanner.attribute_u32(&element, "w:val")?;
                            scanner.skip_content(empty)?;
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
                }
                Event::End(element) if element.name().as_ref() == "w:numPr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
        if let Some(num_id) = num_id {
            numbering = Some(NumberingRef { num_id, level });
        }
    }
    Ok(numbering)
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
                    // C3c (law L-STYLETABS): "clear" removes an
                    // inherited stop - the declaration flows so
                    // the cascade merge can consume it (a direct
                    // clear removes the style stop at its
                    // position; the LO `clear-removes` probe).
                    tabs.push(TabStop {
                        position: scanner
                            .attribute_twips(&element, "w:pos")?
                            .unwrap_or_default(),
                        alignment: match value.as_deref() {
                            Some("clear") => TabAlignment::Clear,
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
                    scanner.skip_content(empty)?;
                } else {
                    context.note_unsupported(feature_other(element.name().as_ref()));
                    scanner.skip_content(empty)?;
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
    fields: &mut FieldState,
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

    let in_toc = !external && fields.inside_toc() && anchor.is_some() && id.is_none();
    let mut hyperlink = Hyperlink {
        target,
        external,
        in_toc,
        runs: Vec::new(),
    };
    if !empty {
        loop {
            let event = scanner.next()?;
            match event {
                Event::Start(element) => {
                    context.count_rsid_attributes(&element);
                    if element.name().as_ref() == "w:r" {
                        hyperlink.runs.push(parse_run(scanner, context, fields)?);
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

/// Parse one `w:fldSimple` of a body paragraph (T22c, law C2): the
/// child runs are the field's cached result and enter the paragraph
/// as ordinary runs - their properties and `xml:space` preserved,
/// the enclosing field law deciding whether the text is visible
/// (`FieldState`). A simple field without child runs carries no
/// cached result: the honest `Feature::Field` stands. The parts keep
/// the T20b law ([`parse_fld_simple`]): honest reason, content
/// skipped.
fn parse_fld_simple_body(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    paragraph: &mut Paragraph,
    fields: &mut FieldState,
) -> Result<(), ModelError> {
    let runs_before = paragraph.runs.len();
    if !empty {
        loop {
            let event = scanner.next()?;
            match event {
                Event::Start(element) => {
                    context.count_rsid_attributes(&element);
                    if element.name().as_ref() == "w:r" {
                        paragraph.runs.push(parse_run(scanner, context, fields)?);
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
                        paragraph.runs.push(Run::default());
                    } else if is_allowlisted(element.name().as_ref()) {
                        context.note_skipped(element.name().as_ref());
                    } else {
                        context.note_unsupported(feature_other(element.name().as_ref()));
                    }
                }
                Event::End(element) if element.name().as_ref() == "w:fldSimple" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    if paragraph.runs.len() == runs_before {
        context.note_unsupported(Feature::Field);
    }
    Ok(())
}

/// Parse one `m:oMathPara` (R-16 L9): the wrapper is transparent in
/// the TREE - every `m:oMath` child is its own zone on the host
/// paragraph. DOCX-NEW causa 17 (law L-DISPLAYJC, the errata of the
/// R-16 lacuna 5.5): the wrapper marks its zones DISPLAY with the
/// wrapper's justification - the `m:oMathParaPr/m:jc` value
/// (left/right; center and centerGroup both center), the ECMA
/// DEFAULT center when nothing is declared (the L6-79 golden
/// centers every display formula with no jc anywhere; the papers
/// declare center on all 363 zones).
fn parse_omath_para(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    paragraph: &mut Paragraph,
) -> Result<(), ModelError> {
    let mut zones: Vec<MathZone> = Vec::new();
    let mut jc: Option<Alignment> = None;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    "m:oMath" => {
                        let zone = parse_math_zone(scanner, context, empty)?;
                        zones.push(zone);
                    }
                    "m:oMathParaPr" => {
                        context.note_skipped("m:oMathParaPr");
                        if !empty {
                            loop {
                                let event = scanner.next()?;
                                let empty = matches!(event, Event::Empty(_));
                                match event {
                                    Event::Start(element) | Event::Empty(element) => {
                                        context.count_rsid_attributes(&element);
                                        match element.name().as_ref() {
                                            "m:jc" => {
                                                let value = scanner
                                                    .attribute(&element, "m:val")?
                                                    .unwrap_or_default();
                                                jc = Some(match value.as_str() {
                                                    "left" => Alignment::Left,
                                                    "right" => Alignment::Right,
                                                    // center, centerGroup and anything
                                                    // unknown: the default.
                                                    _ => Alignment::Center,
                                                });
                                                if !empty {
                                                    scanner.skip_content(false)?;
                                                }
                                            }
                                            name if is_allowlisted(name) => {
                                                context.note_skipped(name);
                                                scanner.skip_content(empty)?;
                                            }
                                            _ => {
                                                scanner.skip_content(empty)?;
                                            }
                                        }
                                    }
                                    Event::End(element)
                                        if element.name().as_ref() == "m:oMathParaPr" =>
                                    {
                                        break;
                                    }
                                    Event::Eof => return Err(scanner.xml_error()),
                                    _ => {}
                                }
                            }
                        }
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
            }
            Event::End(element) if element.name().as_ref() == "m:oMathPara" => break,
            Event::Eof => return Err(scanner.xml_error()),
            // Whitespace between the zones.
            _ => {}
        }
    }
    // L-DISPLAYJC: the ECMA default of the wrapper's justification.
    let jc = jc.unwrap_or(Alignment::Center);
    for mut zone in zones {
        zone.display_jc = Some(jc);
        attach(paragraph, RunContent::Math(zone));
    }
    Ok(())
}

/// Parse one `w:fldSimple` of a part (R-13 par. 5, DOCX-NEW causa 16
/// law L-PARTFLDSIMPLE): a **PAGE or NUMPAGES** instruction - the two
/// `FieldValues` channels - becomes the per-page PLACEHOLDER
/// (`RunContent::Field`): the cached result (the child runs) is
/// skipped, the engine resolves the live value per page (the stale
/// cache never renders). Any other instruction keeps the T20b
/// frontier: the honest `Feature::Field` stands and no placeholder
/// attaches (the live evaluation of STYLEREF and friends is out of
/// perimeter).
fn parse_fld_simple(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    empty: bool,
) -> Result<Option<FieldRef>, ModelError> {
    let instruction = scanner.attribute(element, "w:instr")?.unwrap_or_default();
    scanner.skip_content(empty)?;
    let token = instruction.split_whitespace().next().unwrap_or("");
    if token.eq_ignore_ascii_case("page") || token.eq_ignore_ascii_case("numpages") {
        Ok(Some(FieldRef { instruction }))
    } else {
        context.note_unsupported(Feature::Field);
        Ok(None)
    }
}
