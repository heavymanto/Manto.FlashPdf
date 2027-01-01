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

//! The `w:r` parser: direct character formatting (R-01 par. 4.5)
//! and run content (text, tabs, breaks, footnote references,
//! complex fields) with in-field text suppression (R-13 par. 5).

use quick_xml::events::{BytesStart, Event};

use super::ink::Ink;
use super::theme_ink::ThemeInk;
use crate::error::ModelError;
use crate::image::{Dimensions, ImageRef, SrcRect};
use crate::run::{
    BreakKind, CheckBox, Color, Connector, FieldRef, FontHint, FootnoteId, LineEnd, LineEndShape,
    LineEndSize, PositionalTab, PtabAlignment, PtabRelative, Run, RunContent, RunProps, Shadow,
    TextWarp, Textbox, TextboxPosition, TextboxRelative, ThemeFontKind, UnderlineStyle, VertAlign,
    VmlFreeform, VmlGroupTransform, VmlLine, VmlStroke, WpgLine,
};
use crate::{
    Alignment, AnchorAxis, AnchorPosition, AnchorWrap, Feature, LineCap, LineDash, Paragraph,
    ParagraphProps, RelativeFrom, WrapKind, image::PosOrAlign,
};
use mantoconvert_units::{Emu, HalfPoints};

use super::paragraph::parse_paragraph;
use super::table;
use super::{ParseContext, Scanner, feature_other, is_allowlisted, is_rpr_unrepresented, on_off};

/// The complex-field state shared by every run of one paragraph
/// (R-13 par. 5; T20b, T22c): one entry per open field - `fldChar
/// begin` opens it, `fldChar end` closes it - carrying whether the
/// field has seen its `fldChar separate` and whether its cached
/// region carried visible content. The body law (T22c, law C1): the
/// runs between `separate` and `end` are the field's cached result
/// and flow as text, the instruction region never does; a field
/// that closes without a cached result keeps the honest
/// `Feature::Field`. The parts keep the T20b law: while a field is
/// open no text flows, the instruction accumulates from the
/// `w:instrText` runs, and a field that closes at depth zero is
/// classified - PAGE/NUMPAGES become a placeholder the engine
/// evaluates per page, anything else shows its saved result; a
/// `w:fldSimple` does the same (law L-PARTCACHE, R-13).
pub(crate) struct FieldState {
    /// The open fields, innermost last.
    open: Vec<OpenField>,
    /// The instruction of the open field, for the part
    /// classification of [`is_evaluable`] and the TOC detection of
    /// [`toc_headings`] (causa C2).
    instruction: String,
    /// The headings the TOC fields that saw their `separate` in this
    /// paragraph name (causa C2, law L-C2).
    toc_headings: Vec<String>,
    /// Law L-TOCLINK: a TOC field is open (across paragraphs, seeded
    /// from the context).
    toc_open: bool,
}

/// One open field (T22c, law C1): whether its `fldChar separate`
/// arrived, and whether the runs after it carried any visible
/// content (the cached result).
struct OpenField {
    separated: bool,
    produced: bool,
    /// T28x-c: whether the accumulating instruction classifies the
    /// field as evaluable (PAGE/NUMPAGES) - decided when the
    /// `separate` arrives, from the instruction accumulated so far.
    /// An evaluable part field suppresses its cached result (the
    /// engine's fresh value replaces it); a non-evaluable one flows
    /// the cache like the T22c body law.
    evaluable: bool,
    /// G3 (law L-FORMCHECK): the field's begin carried a `w:ffData`
    /// with a `w:checkBox` - the checked state, materialized as
    /// `RunContent::CheckBox` on the run that closes the field (the
    /// control-font owner, sonda 3). `None` on every ordinary field.
    checkbox: Option<bool>,
    /// Law L-TOCLINK: the instruction of this field starts with TOC.
    /// Decided at the `separate`, from the instruction accumulated so
    /// far, like `evaluable`.
    toc: bool,
    /// Law L-FIELDFORMAT: the style and the properties the evaluated
    /// value wears - the first instruction run's, completed by those of
    /// the separator (of the end without one).
    format: Option<FieldFormat>,
}

/// The style and the direct properties of a run.
type FieldFormat = (Option<String>, crate::run::RunProps);

/// `format` completed by what `run` declares.
fn completed_format(format: Option<FieldFormat>, run: &Run) -> FieldFormat {
    let (style, props) = format.unwrap_or_default();
    (
        style.or_else(|| run.style_id.clone()),
        props.completed_by(run.props.clone()),
    )
}

impl FieldState {
    pub(crate) fn new() -> Self {
        Self {
            open: Vec::new(),
            instruction: String::new(),
            toc_headings: Vec::new(),
            toc_open: false,
        }
    }

    /// The flow law (T22c law C1 for the body; T28x-c for the
    /// parts): text flows when every open field has seen its
    /// `separate` - the instruction region of an outer field hides
    /// the cached result of a nested one. In a part, the cached
    /// result of an EVALUABLE field (PAGE/NUMPAGES, decided at the
    /// `separate`) stays suppressed too: the engine's fresh
    /// per-page value replaces it, while everything else flows the
    /// cache (measured on the LO golden master - a lying
    /// SECTIONPAGES cache of "9" renders 9 on every page).
    fn text_flows(&self, context: &ParseContext) -> bool {
        if context.is_part() {
            self.open
                .iter()
                .all(|field| field.separated && !field.evaluable)
        } else {
            self.open
                .iter()
                .all(|field| field.separated && !field.evaluable)
        }
    }

    /// One visible run content was pushed: it belongs to the cached
    /// region of every open field.
    fn mark_produced(&mut self) {
        for field in &mut self.open {
            field.produced = true;
        }
    }

    /// The headings the TOC fields of this paragraph name (law L-C2).
    pub(crate) fn take_toc_headings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.toc_headings)
    }

    /// Whether a TOC field is open right now (law L-TOCLINK): the
    /// instruction of the open field stays in `instruction` from its
    /// `begin` until it closes.
    pub(crate) fn inside_toc(&self) -> bool {
        self.toc_open || self.open.iter().any(|open| open.toc)
    }

    /// Seeds the state from the document-level TOC flag, so a TOC
    /// result that spans paragraphs keeps its link marks (law
    /// L-TOCLINK).
    pub(crate) fn carry_toc(&mut self, toc_open: bool) {
        self.toc_open = toc_open;
    }
}

/// Whether a completed field instruction is evaluable in a part
/// (T20b, law L6): the first whitespace token, case-insensitive,
/// is PAGE, NUMPAGES, FILENAME or STYLEREF. An empty instruction is not evaluable (an
/// unclosed or instruction-less field keeps the honest reason).
pub(crate) fn is_evaluable(instruction: &str) -> bool {
    instruction.split_whitespace().next().is_some_and(|token| {
        token.eq_ignore_ascii_case("page")
            || token.eq_ignore_ascii_case("numpages")
            || token.eq_ignore_ascii_case("filename")
            || token.eq_ignore_ascii_case("styleref")
    })
}

/// Whether a completed field instruction is the FILENAME field
/// (LO law: the source file name, verbatim). Evaluated in parts and
/// in the body alike.
fn is_filename(instruction: &str) -> bool {
    instruction
        .split_whitespace()
        .next()
        .is_some_and(|token| token.eq_ignore_ascii_case("filename"))
}

/// Whether the instruction's first token is `TOC` (law L-TOCLINK): any
/// TOC field, whatever its switches.
fn starts_with_toc(instruction: &str) -> bool {
    instruction
        .split_whitespace()
        .next()
        .is_some_and(|token| token.eq_ignore_ascii_case("toc"))
}

/// The style ids of the headings the `\t "Heading 1,1,..."` switch of a
/// TOC field names (causa C2, law L-C2, R-04). Only that switch, and only
/// the built-in headings, make LibreOffice resolve the direct `w:spacing`
/// from the style (`sonda474.py`, `sonda475.py`); a comma or a semicolon
/// divides the names from their levels.
fn toc_headings(instruction: &str) -> Vec<String> {
    if !starts_with_toc(instruction) {
        return Vec::new();
    }
    let argument = ["\\t", "\\T"]
        .iter()
        .find_map(|switch| instruction.split_once(switch))
        .map_or("", |(_, rest)| rest.trim_start().trim_start_matches('"'));
    argument
        .split('"')
        .next()
        .unwrap_or_default()
        .split([',', ';'])
        .filter_map(|name| {
            let name = name.trim().to_ascii_lowercase();
            let number: u8 = name.strip_prefix("heading ")?.parse().ok()?;
            (1..=9)
                .contains(&number)
                .then(|| format!("Heading{number}"))
        })
        .collect()
}

/// Whether one visible run content may render (T22c body, T28x-c
/// parts): a part hides everything inside an open evaluable field
/// (T20b - the cached value is replaced by the evaluated
/// placeholder) and flows the cached region of every fully
/// separated non-evaluable one; the body flows the cached region of
/// every fully separated field (law C1).
fn content_flows(fields: &FieldState, context: &ParseContext) -> bool {
    fields.text_flows(context)
}

/// Parse one `w:r` whose `Start` was just read.
///
/// `fields` is the complex-field state of the enclosing paragraph
/// (see [`FieldState`]).
pub(crate) fn parse_run(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    fields: &mut FieldState,
) -> Result<Run, ModelError> {
    // DOCX-NEW causa 19: a run parsed inside a tracked-change
    // wrapper carries its revision (the marks render from it).
    let revision = context.current_revision();
    let mut run = Run {
        revision,
        ..Run::default()
    };
    // The format of the field this run closes (law L-FIELDFORMAT).
    let mut field_format = None;
    let mut declared_vanish = None;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    // Run properties (style, formatting): T08.
                    "w:rPr" => {
                        parse_rpr(scanner, context, &mut run, empty)?;
                        declared_vanish = context.declared_vanish;
                    }
                    // DOCX-NEW causa 18 (L-DELTEXT): inside a tracked
                    // deletion the standard carries the text in
                    // `w:delText`; LibreOffice renders it (the L4-70
                    // strip probe leaves 16.7% of the rows behind),
                    // so it flows exactly like `w:t`.
                    "w:t" | "w:delText" => {
                        if !empty {
                            let preserved = scanner.preserves_blanks();
                            let text = collect_text(scanner, element.name().as_ref())?;
                            if content_flows(fields, context) {
                                fields.mark_produced();
                                push_text(&mut run.content, &text, preserved);
                            }
                        }
                    }
                    "w:tab" => {
                        if content_flows(fields, context) {
                            fields.mark_produced();
                            run.content.push(RunContent::Tab);
                        }
                        scanner.skip_content(empty)?;
                    }
                    // G3 (lotto 19, law L-NOBREAKHYPHEN): the element
                    // renders a plain '-' - never a division point.
                    // The break suppression is the walk's half of the
                    // law (the chunk flag the shaper reads).
                    "w:noBreakHyphen" => {
                        if content_flows(fields, context) {
                            fields.mark_produced();
                            run.content.push(RunContent::NoBreakHyphen);
                        }
                        scanner.skip_content(empty)?;
                    }
                    // L-SOFTHYPHEN (R-47): the character of the same name.
                    "w:softHyphen" => {
                        if content_flows(fields, context) {
                            fields.mark_produced();
                            push_text(&mut run.content, "\u{ad}", true);
                        }
                        scanner.skip_content(empty)?;
                    }
                    // G3 (law L-SDT-ROOM): the boundary marker the
                    // sdt strip injects (see [`RunContent::SdtEdge`]).
                    // Structural, never gated on the field state - a
                    // marker inside a closed field still marks the
                    // edge.
                    "w:sdtEdge" => {
                        let open = matches!(
                            scanner.attribute(&element, "w:val")?.as_deref(),
                            Some("start")
                        );
                        run.content.push(RunContent::SdtEdge { open });
                        scanner.skip_content(empty)?;
                    }
                    "w:br" => {
                        if content_flows(fields, context) {
                            fields.mark_produced();
                            run.content
                                .push(RunContent::Break(break_kind(scanner, &element)?));
                        }
                        scanner.skip_content(empty)?;
                    }
                    // R-13 par. 5: `w:cr` behaves like a line
                    // break.
                    "w:cr" => {
                        if content_flows(fields, context) {
                            fields.mark_produced();
                            run.content.push(RunContent::Break(BreakKind::Line));
                        }
                        scanner.skip_content(empty)?;
                    }
                    // T21a (I-02 amendment, docGrid/VertAlign
                    // pattern): the references are model vocabulary;
                    // the honest reason lives in the engine walk
                    // until T21b renders the note areas.
                    "w:footnoteReference" => {
                        let id = scanner.attribute_u32(&element, "w:id")?.unwrap_or_default();
                        let custom = scanner.attribute(&element, "w:customMarkFollows")?;
                        run.custom_note_mark |= vml_on_off(custom.as_deref(), false);
                        run.content.push(RunContent::FootnoteRef(FootnoteId(id)));
                        scanner.skip_content(empty)?;
                    }
                    "w:endnoteReference" => {
                        let id = scanner.attribute_u32(&element, "w:id")?.unwrap_or_default();
                        let custom = scanner.attribute(&element, "w:customMarkFollows")?;
                        run.custom_note_mark |= vml_on_off(custom.as_deref(), false);
                        run.content.push(RunContent::EndnoteRef(FootnoteId(id)));
                        scanner.skip_content(empty)?;
                    }
                    // DOCX-NEW causa 8 (law L-NOTEREF-BENIGN): the
                    // auto-number markers INSIDE the note parts -
                    // the number renders through the T21b synthetic
                    // mark, the element is inert (counted, never a
                    // reason).
                    "w:footnoteRef" | "w:endnoteRef" => {
                        context.note_skipped(element.name().as_ref());
                        scanner.skip_content(empty)?;
                    }
                    "w:fldChar" => {
                        let mut consumed = false;
                        match scanner.attribute(&element, "w:fldCharType")?.as_deref() {
                            Some("begin") => {
                                if fields.open.is_empty() {
                                    fields.instruction.clear();
                                }
                                // G3 (law L-FORMCHECK): the begin's
                                // `w:ffData` subtree carries the form
                                // field description - the walk consumes
                                // it here (the generic skip below never
                                // sees it).
                                let checkbox = if empty {
                                    None
                                } else {
                                    consumed = true;
                                    parse_ff_data(scanner)?
                                };
                                fields.open.push(OpenField {
                                    separated: false,
                                    produced: false,
                                    evaluable: false,
                                    checkbox,
                                    toc: false,
                                    format: None,
                                });
                            }
                            Some("end") => {
                                // T22c (law C1) + T28x-c (the part
                                // cache law): in the body, and in a
                                // part for a field whose cached
                                // result has already flowed, the
                                // honest reason stands only when the
                                // cached result is missing. A part
                                // still classifies evaluable
                                // instructions at depth zero -
                                // PAGE/NUMPAGES become a placeholder
                                // the engine evaluates per page -
                                // and the placeholder lands in this
                                // run, the one that carries the
                                // closing `fldChar end`.
                                if let Some(field) = fields.open.pop() {
                                    field_format = Some(if field.separated {
                                        field.format.clone().unwrap_or_default()
                                    } else {
                                        completed_format(field.format.clone(), &run)
                                    });
                                    // G3 (law L-FORMCHECK): a checkbox
                                    // field renders - the atom lands on
                                    // THIS run (the one LibreOffice
                                    // resolves the control font from,
                                    // sonda 3) and the honest
                                    // `Feature::Field` of an uncached
                                    // field is discharged.
                                    if let Some(checked) = field.checkbox {
                                        if context.is_part() && fields.open.is_empty() {
                                            fields.instruction.clear();
                                        }
                                        run.content
                                            .push(RunContent::CheckBox(CheckBox { checked }));
                                    } else if context.is_part() {
                                        if fields.open.is_empty() {
                                            let instruction = fields.instruction.trim().to_owned();
                                            if is_evaluable(&instruction) {
                                                run.content.push(RunContent::Field(FieldRef {
                                                    instruction,
                                                }));
                                            } else if !field.separated || !field.produced {
                                                context.note_unsupported(Feature::Field);
                                            }
                                            fields.instruction.clear();
                                        }
                                    } else if field.evaluable && fields.open.is_empty() {
                                        run.content.push(RunContent::Field(FieldRef {
                                            instruction: fields.instruction.trim().to_owned(),
                                        }));
                                        fields.instruction.clear();
                                    } else if !field.separated || !field.produced {
                                        context.note_unsupported(Feature::Field);
                                    }
                                }
                            }
                            // "separate": the cached result starts
                            // here (T22c, law C1); in a part this is
                            // also where the field's evaluability is
                            // decided (T28x-c) - the instruction's
                            // first token has arrived by now, and it
                            // decides whether the cache flows or the
                            // fresh value replaces it.
                            Some("separate") => {
                                if let Some(field) = fields.open.last_mut() {
                                    field.separated = true;
                                    field.format =
                                        Some(completed_format(field.format.take(), &run));
                                    field.toc = starts_with_toc(fields.instruction.trim());
                                    if context.is_part() {
                                        field.evaluable = is_evaluable(fields.instruction.trim());
                                    } else {
                                        field.evaluable = is_filename(fields.instruction.trim());
                                    }
                                    // Causa C2 (law L-C2): the headings
                                    // the field names.
                                    let named = toc_headings(fields.instruction.trim());
                                    fields.toc_headings.extend(named);
                                    fields.toc_open = field.toc || fields.toc_open;
                                }
                            }
                            // Other markers are markers only.
                            _ => {}
                        }
                        // L-FORMCHECK: the begin arm already consumed
                        // its `w:ffData` subtree.
                        if !consumed {
                            scanner.skip_content(empty)?;
                        }
                    }
                    "w:instrText" => {
                        // Field instruction: never visible in either
                        // mode. It accumulates for the `end`
                        // classification (T20b) and the TOC detection
                        // of causa C2 (the body too - the flag needs
                        // the instruction at the `separate`); the
                        // body render discards it (R-13 par. 5). A
                        // stray instruction outside any field still
                        // reports the feature.
                        if fields.open.is_empty() {
                            context.note_unsupported(Feature::Field);
                        }
                        if !empty {
                            let text = collect_text(scanner, "w:instrText")?;
                            if !fields.open.is_empty() {
                                fields.instruction.push_str(&text);
                            }
                            if let Some(field) = fields.open.last_mut() {
                                field
                                    .format
                                    .get_or_insert_with(|| completed_format(None, &run));
                            }
                        }
                    }
                    // T19 (I-02 amendment, campaign «50 uguali»
                    // cause C4): the drawing law 5.1 - an inline
                    // drawing becomes an image reference.
                    "w:drawing" => {
                        parse_drawing(scanner, context, empty, &mut run)?;
                    }
                    // T22e: VML textbox (w:pict with v:shape + v:textbox)
                    "w:pict" => {
                        parse_pict(scanner, context, empty, &mut run, false, false, false)?;
                    }
                    // DOCX-NEW L-DIAG-163: an OLE object carries its
                    // preview as a `v:shape` + `v:imagedata` (the
                    // golden master draws the preview at the shape
                    // size). The shape parses with the VML image law
                    // of `w:pict`; the `o:OLEObject` and the shapetype
                    // stay inert.
                    "w:object" => {
                        parse_pict(scanner, context, empty, &mut run, false, false, false)?;
                    }
                    // DOCX-NEW causa 3c (law L-HFTXBX): the wrapper
                    // offers the same shape twice - the DrawingML
                    // choice LibreOffice renders and the VML
                    // fallback of the T22f vocabulary. The two carry
                    // the same geometry on every measured document
                    // (the L5-74 probe: 122,25/-16,55 pt on both
                    // sides), so the fallback's pict parses with the
                    // body's own law and the choice skips whole.
                    "mc:AlternateContent" => {
                        parse_alternate_content(scanner, context, empty, &mut run)?;
                    }
                    // DOCX-NEW causa 3a (law L-PTAB): the positional
                    // tab enters the vocabulary for the measured
                    // shape only - `relativeTo=margin` with a `center`
                    // or `right` alignment. Every other attribute
                    // value keeps the honest generic reason.
                    "w:ptab" => {
                        if content_flows(fields, context) {
                            fields.mark_produced();
                            let alignment = scanner.attribute(&element, "w:alignment")?;
                            let relative = scanner.attribute(&element, "w:relativeTo")?;
                            match (alignment.as_deref(), relative.as_deref()) {
                                (Some("center"), Some("margin")) => {
                                    run.content.push(RunContent::PositionalTab(PositionalTab {
                                        alignment: PtabAlignment::Center,
                                        relative_to: PtabRelative::Margin,
                                    }));
                                }
                                (Some("right"), Some("margin")) => {
                                    run.content.push(RunContent::PositionalTab(PositionalTab {
                                        alignment: PtabAlignment::Right,
                                        relative_to: PtabRelative::Margin,
                                    }));
                                }
                                _ => {
                                    context.note_unsupported(feature_other("w:ptab"));
                                }
                            }
                        }
                        scanner.skip_content(empty)?;
                    }
                    // DOCX-NEW causa 8 (law L-SYM): the symbol
                    // character enters the vocabulary - the hex
                    // `w:char` renders verbatim as one Unicode
                    // codepoint in the declared `w:font` family
                    // (the golden master law, measured on L3-112 /
                    // L5-128). A malformed element keeps the honest
                    // generic reason.
                    "w:sym" => {
                        if content_flows(fields, context) {
                            fields.mark_produced();
                            let family = scanner.attribute(&element, "w:font")?;
                            let codepoint = scanner
                                .attribute(&element, "w:char")?
                                .as_deref()
                                .and_then(|value| u32::from_str_radix(value.trim(), 16).ok());
                            match (family, codepoint) {
                                (Some(family), Some(codepoint)) if !family.is_empty() => {
                                    run.content.push(RunContent::Symbol { family, codepoint });
                                }
                                _ => {
                                    context.note_unsupported(feature_other("w:sym"));
                                }
                            }
                        }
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
            Event::End(element) if element.name().as_ref() == "w:r" => break,
            Event::Eof => return Err(scanner.xml_error()),
            // Whitespace and comments between run children.
            _ => {}
        }
    }
    // L-STYLEHIDDEN (R-48): the styles hide a run that says nothing.
    run.hidden = declared_vanish.unwrap_or_else(|| {
        context
            .hidden_styles
            .hides_run(run.style_id.as_deref(), context.paragraph_hidden)
    });
    if let Some((style_id, props)) = field_format
        && matches!(run.content[..], [RunContent::Field(_)])
    {
        run.style_id = style_id;
        run.props = props;
    }
    if run.hidden {
        run.content.clear();
    }
    if !run.content.is_empty() {
        let ends_in_text = matches!(run.content.last(), Some(RunContent::Text(_)));
        run.opens_portion = scanner.opens_portion(ends_in_text);
    }
    Ok(run)
}

/// What one `wp:inline` carries (T19 law 5.1): the declared extent
/// and the blip relationship id, both optional until the law
/// decides.
struct InlineDrawing {
    extent: Option<Dimensions>,
    embed: Option<String>,
    /// T31q-A2: the `wp:inline` wrap distances (EMU) - `None` when
    /// the attribute is absent (the composition default is 9 pt).
    dist_left: Option<i64>,
    dist_right: Option<i64>,
    /// L-SRCRECT (G3, law 4): the `a:srcRect` crop of the blip.
    src_rect: Option<SrcRect>,
}

/// Parse one `w:drawing` (T19 law 5.1, I-02 amendment): an inline
/// drawing becomes `RunContent::Image` - the part resolved through
/// the document relationships (`a:blip r:embed`, the hyperlink
/// mechanics), the dimensions from `wp:extent` verbatim. An
/// anchored drawing with `wrapNone` becomes `RunContent::Image`
/// with `WrapKind::Floating` carrying the position data (T22d).
/// Other wrap types report `Feature::AnchoredImage` and contribute
/// nothing. A drawing that produces no image (dangling embed,
/// missing extent, neither inline nor anchor) keeps the honest
/// generic reason.
fn parse_drawing(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    run: &mut Run,
) -> Result<(), ModelError> {
    if empty {
        context.note_unsupported(feature_other("w:drawing"));
        return Ok(());
    }
    let depth = scanner.depth;
    let mut inline = InlineDrawing {
        extent: None,
        embed: None,
        dist_left: None,
        dist_right: None,
        src_rect: None,
    };
    let mut seen_inline = false;
    let mut anchor = AnchorDrawing {
        extent: None,
        embed: None,
        horizontal: AnchorAxis::default(),
        vertical: AnchorAxis::default(),
        behind_doc: false,
        allow_overlap: false,
        wrap: AnchorWrap::default(),
        dist_top: None,
        dist_bottom: None,
        dist_left: None,
        dist_right: None,
        src_rect: None,
    };
    let mut seen_anchor = false;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match element.name().as_ref() {
                    "wp:inline" => {
                        if seen_inline {
                            // A second inline: degenerate, counted.
                            context.note_skipped("wp:inline");
                            walk_counting(scanner, context, empty)?;
                        } else {
                            seen_inline = true;
                            // T31q-A2: the wrap distances - explicit
                            // values parse verbatim, the absent
                            // attribute stays `None` (the
                            // composition default is 9 pt).
                            if let Some(v) = scanner.attribute(&element, "distL")? {
                                inline.dist_left = v.parse::<i64>().ok();
                            }
                            if let Some(v) = scanner.attribute(&element, "distR")? {
                                inline.dist_right = v.parse::<i64>().ok();
                            }
                            collect_inline(scanner, context, empty, &mut inline)?;
                        }
                    }
                    "wp:anchor" => {
                        if seen_anchor {
                            // A second anchor: degenerate, counted.
                            context.note_skipped("wp:anchor");
                            walk_counting(scanner, context, empty)?;
                        } else {
                            seen_anchor = true;
                            // Parse anchor attributes using scanner.attribute
                            if let Some(v) = scanner.attribute(&element, "behindDoc")? {
                                anchor.behind_doc = v.parse::<i32>().unwrap_or(0) != 0;
                            }
                            if let Some(v) = scanner.attribute(&element, "allowOverlap")? {
                                anchor.allow_overlap = v.parse::<i32>().unwrap_or(0) != 0;
                            }
                            // N2-1 law L-W1: the four wrap distances
                            // live on wp:anchor (EMU verbatim, absent
                            // = 0 - the ECMA default).
                            if let Some(v) = scanner.attribute(&element, "distT")? {
                                anchor.dist_top = v.parse::<i64>().ok();
                            }
                            if let Some(v) = scanner.attribute(&element, "distB")? {
                                anchor.dist_bottom = v.parse::<i64>().ok();
                            }
                            if let Some(v) = scanner.attribute(&element, "distL")? {
                                anchor.dist_left = v.parse::<i64>().ok();
                            }
                            if let Some(v) = scanner.attribute(&element, "distR")? {
                                anchor.dist_right = v.parse::<i64>().ok();
                            }
                            collect_anchor(scanner, context, empty, &mut anchor)?;
                        }
                    }
                    name => {
                        context.note_skipped(name);
                        scanner.skip_content(empty)?;
                    }
                }
            }
            // The closing tag of `w:drawing` itself: a child pair
            // that opens and closes returns to the entry depth, so
            // the test is strict (the `skip_subtree` law).
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    if seen_anchor {
        // DOCX-NEW causa 5 (law L-HFANCHOR): the wrap is data - an
        // anchor with ANY wrap parses as a Floating image carrying
        // its AnchorWrap. The consumers decide: the body keeps the
        // T22d wrapNone-only law (an honest AnchoredImage reason at
        // compose), a part renders any wrap as floating.
        {
            let (extent, embed) = match (anchor.extent, anchor.embed) {
                (Some(extent), Some(embed)) => (extent, embed),
                _ => {
                    context.note_unsupported(feature_other("w:drawing"));
                    return Ok(());
                }
            };
            let Some(relationship) = context.relationship(&embed) else {
                context.note_unsupported(feature_other("w:drawing"));
                return Ok(());
            };
            let position = AnchorPosition {
                horizontal: anchor.horizontal,
                vertical: anchor.vertical,
                extent_cx: extent.width.get(),
                extent_cy: extent.height.get(),
                behind_doc: anchor.behind_doc,
                allow_overlap: anchor.allow_overlap,
                wrap: anchor.wrap,
                // N2-1 law L-W1: EMU verbatim, absent = 0.
                dist_top: Emu::new(anchor.dist_top.unwrap_or(0)),
                dist_bottom: Emu::new(anchor.dist_bottom.unwrap_or(0)),
                dist_left: Emu::new(anchor.dist_left.unwrap_or(0)),
                dist_right: Emu::new(anchor.dist_right.unwrap_or(0)),
                // L-SRCRECT (G3, law 4): the crop rides the position
                // data - the layout passes it through untouched.
                src_rect: anchor.src_rect,
            };
            run.content.push(RunContent::Image(ImageRef {
                part: relationship.target.clone(),
                dimensions: extent,
                wrap: WrapKind::Floating(position),
                // T31q-A2: unused for the absolute positioning (the
                // anchor's own offsets place the image); the fields
                // carry the default.
                dist_left: Emu::new(114_300),
                dist_right: Emu::new(114_300),
                src_rect: None,
                group_member: false,
            }));
            return Ok(());
        }
    }
    let (extent, embed) = match (seen_inline, inline.extent, inline.embed) {
        // Something is missing: the drawing produces nothing and
        // the generic reason stays.
        (false, _, _) | (true, None, _) | (true, _, None) => {
            context.note_unsupported(feature_other("w:drawing"));
            return Ok(());
        }
        (true, Some(extent), Some(embed)) => (extent, embed),
    };
    let Some(relationship) = context.relationship(&embed) else {
        // Dangling r:embed: no part to reference.
        context.note_unsupported(feature_other("w:drawing"));
        return Ok(());
    };
    run.content.push(RunContent::Image(ImageRef {
        part: relationship.target.clone(),
        dimensions: extent,
        wrap: WrapKind::Inline,
        // T31q-A2: the absent attribute carries the reference's
        // default - 114300 EMU (9 pt) per side.
        dist_left: Emu::new(inline.dist_left.unwrap_or(114_300)),
        dist_right: Emu::new(inline.dist_right.unwrap_or(114_300)),
        // L-SRCRECT (G3, law 4): the inline channel carries the
        // crop on the reference itself.
        src_rect: inline.src_rect,
        group_member: false,
    }));
    Ok(())
}

/// Walk one `wp:inline` whose `Start` was just read: `wp:extent`
/// and `a:blip` are consumed wherever they sit, every other
/// element of the subtree is counted, never silent. The walk is
/// flat (no subtree skipping) because the blip is nested inside
/// `a:graphic`.
fn collect_inline(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    inline: &mut InlineDrawing,
) -> Result<(), ModelError> {
    if empty {
        return Ok(());
    }
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match element.name().as_ref() {
                    "wp:extent" => {
                        if inline.extent.is_none() {
                            inline.extent = extent_of(scanner, &element)?;
                        }
                        scanner.skip_content(empty)?;
                    }
                    // Law L-CHART: a chart references its part the way
                    // a picture references its blip.
                    "c:chart" => {
                        if inline.embed.is_none() {
                            inline.embed = scanner.attribute(&element, "r:id")?;
                        }
                        scanner.skip_content(empty)?;
                    }
                    "a:blip" => {
                        if inline.embed.is_none() {
                            inline.embed = scanner.attribute(&element, "r:embed")?;
                        }
                        scanner.skip_content(empty)?;
                    }
                    // L-SRCRECT (G3, law 4): the crop of the blip -
                    // a sibling of `a:blip` inside `pic:blipFill`.
                    "a:srcRect" => {
                        if inline.src_rect.is_none() {
                            inline.src_rect = Some(parse_src_rect(scanner, &element));
                        }
                        scanner.skip_content(empty)?;
                    }
                    // Counted and walked into: the descendants count
                    // too, and a nested blip must stay reachable.
                    name => {
                        context.note_skipped(name);
                        let _ = empty;
                    }
                }
            }
            // The closing tag of `wp:inline` itself: a child pair
            // that opens and closes (the corpus `wp:cNvGraphicFramePr`)
            // returns to the entry depth, so the test is strict -
            // `<=` would stop the walk before the blip.
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(())
}

/// What one `wp:anchor` carries (T22d law + N2-1 L-W1): the
/// position axes (H/V), the extent, the flags, and the four wrap
/// distances.
struct AnchorDrawing {
    extent: Option<Dimensions>,
    embed: Option<String>,
    horizontal: AnchorAxis,
    vertical: AnchorAxis,
    behind_doc: bool,
    allow_overlap: bool,
    wrap: AnchorWrap,
    dist_top: Option<i64>,
    dist_bottom: Option<i64>,
    dist_left: Option<i64>,
    dist_right: Option<i64>,
    /// L-SRCRECT (G3, law 4): the `a:srcRect` crop of the blip.
    src_rect: Option<SrcRect>,
}

/// Walk one `wp:anchor` whose `Start` was just read: collects the
/// position axes, extent, blip, wrap type, and flags. Elements not
/// consumed by the law are counted, never silent.
fn collect_anchor(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    anchor: &mut AnchorDrawing,
) -> Result<(), ModelError> {
    if empty {
        return Ok(());
    }
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                let element_name = element.name();
                let name = element_name.as_ref();
                match name {
                    "wp:positionH" => {
                        anchor.horizontal = parse_position_axis(scanner, context, empty, element)?;
                    }
                    "wp:positionV" => {
                        anchor.vertical = parse_position_axis(scanner, context, empty, element)?;
                    }
                    "wp:extent" => {
                        if anchor.extent.is_none() {
                            anchor.extent = extent_of(scanner, element)?;
                        }
                        scanner.skip_content(empty)?;
                    }
                    "c:chart" => {
                        if anchor.embed.is_none() {
                            anchor.embed = scanner.attribute(element, "r:id")?;
                        }
                        scanner.skip_content(empty)?;
                    }
                    "a:blip" => {
                        if anchor.embed.is_none() {
                            anchor.embed = scanner.attribute(element, "r:embed")?;
                        }
                        scanner.skip_content(empty)?;
                    }
                    "wp:wrapNone" => {
                        anchor.wrap = AnchorWrap::None;
                        scanner.skip_content(empty)?;
                    }
                    // DOCX-NEW causa 5 (law L-HFANCHOR) + N2-1 laws
                    // L-W4/L-W5: the wrap type is DATA. Square and
                    // the tight-with-polygon parse as their typed
                    // variants, topAndBottom as the barrier, a rare
                    // wrapText and the through stay the honest
                    // Other carrying the raw name.
                    "wp:wrapSquare" => {
                        anchor.wrap =
                            wrap_side_kind(scanner, context, empty, element, "wp:wrapSquare")?;
                    }
                    "wp:wrapTight" => {
                        anchor.wrap = wrap_tight(scanner, context, empty, element)?;
                    }
                    "wp:wrapTopAndBottom" => {
                        anchor.wrap = AnchorWrap::TopAndBottom;
                        scanner.skip_content(empty)?;
                    }
                    // L-WRAPTHROUGH (R-29): with its polygon it wraps
                    // like a tight one.
                    "wp:wrapThrough" => {
                        let other = AnchorWrap::Other(name.to_string());
                        anchor.wrap = match wrap_tight(scanner, context, empty, element)? {
                            tight @ AnchorWrap::Tight { polygon: true } => tight,
                            _ => other,
                        };
                    }
                    // L-SRCRECT (G3, law 4): the crop of the blip -
                    // a sibling of `a:blip` inside `pic:blipFill`.
                    "a:srcRect" => {
                        if anchor.src_rect.is_none() {
                            anchor.src_rect = Some(parse_src_rect(scanner, element));
                        }
                        scanner.skip_content(empty)?;
                    }
                    name => {
                        context.note_skipped(name);
                        // Don't skip subtree - continue to find blip inside a:graphic
                    }
                }
            }
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(())
}

/// The side-wrap kind of `wp:wrapSquare` (N2-1 law L-W4): the
/// censured `wrapText="bothSides"` parses as the typed Square; a
/// rare wrapText value (largest, 1 instance) stays the honest
/// Other carrying the raw name.
fn wrap_side_kind(
    scanner: &mut Scanner<'_>,
    _context: &mut ParseContext,
    empty: bool,
    element: &BytesStart<'_>,
    name: &str,
) -> Result<AnchorWrap, ModelError> {
    let wrap_text = scanner.attribute(element, "wrapText")?;
    let kind = match wrap_text.as_deref() {
        Some("bothSides") | None => AnchorWrap::Square,
        Some(_) => AnchorWrap::Other(name.to_string()),
    };
    scanner.skip_content(empty)?;
    Ok(kind)
}

/// The tight wrap (N2-1 law L-W4): a `wp:wrapPolygon` child engages
/// the wrap on the image rect (the full-rect polygon behaves like
/// square - the measured sample); without the polygon LibreOffice
/// never engages the wrap (the probe S3 text runs through the
/// image), so the flag carries the distinction. A rare wrapText
/// value stays the honest Other.
fn wrap_tight(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    element: &BytesStart<'_>,
) -> Result<AnchorWrap, ModelError> {
    let wrap_text = scanner.attribute(element, "wrapText")?;
    let other = || AnchorWrap::Other("wp:wrapTight".to_string());
    if empty {
        return Ok(match wrap_text.as_deref() {
            Some("bothSides") | None => AnchorWrap::Tight { polygon: false },
            Some(_) => other(),
        });
    }
    let depth = scanner.depth;
    let mut polygon = false;
    loop {
        let event = scanner.next()?;
        let empty_inner = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref inner) | Event::Empty(ref inner) => {
                match inner.name().as_ref() {
                    "wp:wrapPolygon" => {
                        polygon = true;
                        // The polygon geometry is out of scope (the
                        // bbox is the image rect, declared law) -
                        // the subtree is consumed whole.
                        scanner.skip_content(empty_inner)?;
                    }
                    child => {
                        context.note_skipped(child);
                        scanner.skip_content(empty_inner)?;
                    }
                }
            }
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(match wrap_text.as_deref() {
        Some("bothSides") | None => AnchorWrap::Tight { polygon },
        Some(_) => other(),
    })
}

/// Parse one position axis (H or V): relativeFrom + posOffset or align.
fn parse_position_axis(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    element: &BytesStart<'_>,
) -> Result<AnchorAxis, ModelError> {
    let relative_from = scanner
        .attribute(element, "relativeFrom")?
        .and_then(|v| match v.as_str() {
            "column" => Some(RelativeFrom::Column),
            "page" => Some(RelativeFrom::Page),
            "margin" => Some(RelativeFrom::Margin),
            "paragraph" => Some(RelativeFrom::Paragraph),
            _ => None,
        })
        .unwrap_or(RelativeFrom::Column);
    let depth = scanner.depth;
    let mut pos_or_align = PosOrAlign::Offset(0);
    if !empty {
        loop {
            let event = scanner.next()?;
            match event {
                Event::Start(ref el) | Event::Empty(ref el) => {
                    match el.name().as_ref() {
                        "wp:posOffset" => {
                            let val = collect_simple_text(scanner, el)?;
                            // EMU -> twips (1 twip = 635 EMU)
                            pos_or_align = PosOrAlign::Offset((val / 635) as i32);
                        }
                        "wp:align" => {
                            let val = collect_simple_text_str(scanner, el)?;
                            pos_or_align = PosOrAlign::Align(val);
                        }
                        _ => {
                            context.note_skipped(el.name().as_ref());
                            scanner.skip_content(matches!(event, Event::Empty(_)))?;
                        }
                    }
                }
                Event::End(_) if scanner.depth < depth => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(AnchorAxis {
        relative_from,
        pos_or_align,
    })
}

/// Collect text content from a simple element (no mixed content),
/// stopping at its closing tag. Used for wp:posOffset.
fn collect_simple_text(
    scanner: &mut Scanner<'_>,
    element: &BytesStart<'_>,
) -> Result<i64, ModelError> {
    let name = element.name();
    let closing = name.as_ref();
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
            Event::End(e) if e.name().as_ref() == closing => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(text.trim().parse::<i64>().unwrap_or(0))
}

/// Collect text content from a simple element as String. Used for wp:align.
fn collect_simple_text_str(
    scanner: &mut Scanner<'_>,
    element: &BytesStart<'_>,
) -> Result<String, ModelError> {
    let name = element.name();
    let closing = name.as_ref();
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
            Event::End(e) if e.name().as_ref() == closing => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(text.trim().to_string())
}

/// Walk a subtree whose `Start` was just read, counting every
/// element (the anchored drawing and the degenerate second inline:
/// nothing is consumed there).
fn walk_counting(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<(), ModelError> {
    if empty {
        return Ok(());
    }
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.note_skipped(element.name().as_ref());
            }
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(())
}

/// The `wp:extent` cx/cy pair, EMU verbatim (both must parse).
fn extent_of(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
) -> Result<Option<Dimensions>, ModelError> {
    let emu = |key: &str| -> Result<Option<Emu>, ModelError> {
        Ok(scanner
            .attribute(element, key)?
            .and_then(|value| value.parse::<i64>().ok())
            .map(Emu::new))
    };
    Ok(match (emu("cx")?, emu("cy")?) {
        (Some(width), Some(height)) => Some(Dimensions { width, height }),
        _ => None,
    })
}

/// Parse the `w:rPr` of a run (R-01 par. 4.5): direct character
/// formatting, verbatim - the style cascade belongs to
/// `docx-styles` (I-03). What the vocabulary does not carry is
/// counted, never silent (R-01 D6/D9); the theme reference of the
/// ascii slot crosses the parser as `font_theme` (R-01 par. 4.4).
/// The paragraph-mark rPr reuses this parser (T28m law M1).
pub(crate) fn parse_rpr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    run: &mut Run,
    empty: bool,
) -> Result<(), ModelError> {
    context.declared_vanish = None;
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    "w:rStyle" => {
                        run.style_id = scanner.attribute(&element, "w:val")?;
                        scanner.skip_content(empty)?;
                    }
                    "w:b" => {
                        run.props.bold = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    // L-FIX-210 (law L-HIDDEN): a run whose own rPr
                    // carries `w:vanish` is hidden text - LibreOffice
                    // does not print it (golden L5-210 `Betreff:`).
                    "w:vanish" => {
                        run.hidden = on_off(scanner, &element)?;
                        context.declared_vanish = Some(run.hidden);
                        scanner.skip_content(empty)?;
                    }
                    "w:specVanish" => {
                        run.run_in = on_off(scanner, &element)?;
                        scanner.skip_content(empty)?;
                    }
                    "w:i" => {
                        run.props.italic = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    // DOCX-NEW causa 8 (law L-CAPS): the run text
                    // uppercases at composition.
                    "w:caps" => {
                        run.props.caps = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    // DOCX-NEW causa 10 (law L-SMALLCAPS): the run
                    // text uppercases with the originally-lowercase
                    // letters at 0.8x the size.
                    "w:smallCaps" => {
                        run.props.small_caps = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:u" => {
                        match scanner.attribute(&element, "w:val")?.as_deref() {
                            Some("single") => run.props.underline = Some(UnderlineStyle::Single),
                            Some("double") => run.props.underline = Some(UnderlineStyle::Double),
                            Some("dotted") => run.props.underline = Some(UnderlineStyle::Dotted),
                            Some("dashed") => run.props.underline = Some(UnderlineStyle::Dashed),
                            Some("wavy") => run.props.underline = Some(UnderlineStyle::Wavy),
                            // R-01 D8: declared off, not undeclared.
                            Some("none") => run.props.underline = Some(UnderlineStyle::None),
                            // Other ST values stay undeclared:
                            // counted, never silent (R-01 D9).
                            _ => context.note_skipped("w:u"),
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:sz" => {
                        run.props.font_size = scanner
                            .attribute_u32(&element, "w:val")?
                            .map(HalfPoints::new);
                        scanner.skip_content(empty)?;
                    }
                    // G3 SCRIPT-COMPLESSI (law L-SIZCS): the
                    // complex-script size - the CTL segment of the
                    // run shapes at this size when declared.
                    "w:szCs" => {
                        run.props.font_size_cs = scanner
                            .attribute_u32(&element, "w:val")?
                            .map(HalfPoints::new);
                        scanner.skip_content(empty)?;
                    }
                    // G3 SCRIPT-COMPLESSI (law L-SIZCS): the
                    // complex-script bold and italic - `w:b` alone
                    // never bolds the CTL text (the `lo-ctl` matrix
                    // case 04), `w:bCs`/`w:iCs` do.
                    "w:bCs" => {
                        run.props.bold_cs = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:iCs" => {
                        run.props.italic_cs = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:rFonts" => {
                        // R-01 par. 4.4/D5, L-ASCIITHEME: the theme
                        // reference wins over the explicit name; the
                        // other slots are not carried by the
                        // vocabulary (shaping, T10) - EXCEPT the
                        // per-script slots of L-SCRIPTSLOT: `w:cs`
                        // and `w:eastAsia` ride their own fields
                        // (explicit names only), and `w:hint` decides
                        // the whitespace's slot.
                        run.props.font_theme = scanner
                            .attribute(&element, "w:asciiTheme")?
                            .as_deref()
                            .and_then(theme_font_kind);
                        if run.props.font_theme.is_none()
                            && let Some(font) = scanner.attribute(&element, "w:ascii")?
                        {
                            run.props.font_family = Some(font);
                        }
                        if let Some(cs) = scanner.attribute(&element, "w:cs")?
                            && !cs.is_empty()
                        {
                            run.props.font_family_cs = Some(cs);
                        }
                        if let Some(east_asia) = scanner.attribute(&element, "w:eastAsia")?
                            && !east_asia.is_empty()
                        {
                            run.props.font_family_east_asia = Some(east_asia);
                        }
                        run.props.font_theme_east_asia = scanner
                            .attribute(&element, "w:eastAsiaTheme")?
                            .as_deref()
                            .and_then(theme_font_kind);
                        run.props.font_hint = scanner
                            .attribute(&element, "w:hint")?
                            .as_deref()
                            .and_then(|hint| match hint {
                                "default" => Some(FontHint::Default),
                                "eastAsia" => Some(FontHint::EastAsia),
                                "cs" => Some(FontHint::Cs),
                                _ => None,
                            });
                        scanner.skip_content(empty)?;
                    }
                    "w:color" => {
                        // R-01 par. 4.5/D7: `w:val` wins; `auto` or a
                        // bare themeColor leaves the color
                        // undeclared - counted, never silent.
                        match scanner.attribute(&element, "w:val")? {
                            Some(value) if value != "auto" => match rgb(&value) {
                                Some(color) => run.props.color = Some(color),
                                None => context.note_skipped("w:color"),
                            },
                            Some(_) => run.props.color_auto = true,
                            None => context.note_skipped("w:color"),
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:highlight" => {
                        match scanner.attribute(&element, "w:val")?.as_deref() {
                            Some("none") => {}
                            Some(name) => match highlight_rgb(name) {
                                Some(color) => run.props.highlight = Some(color),
                                None => context.note_skipped("w:highlight"),
                            },
                            None => {}
                        }
                        scanner.skip_content(empty)?;
                    }
                    // R-35 (law L-RUNSHD): the fill of a run paints like
                    // its highlight, which wins when both are there.
                    "w:shd" => {
                        let val = scanner.attribute(&element, "w:val")?;
                        let ink = scanner.attribute(&element, "w:color")?;
                        let paper = scanner.attribute(&element, "w:fill")?;
                        if run.props.highlight.is_none() {
                            run.props.highlight =
                                run_shading(val.as_deref(), ink.as_deref(), paper.as_deref());
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:position" => {
                        let val = scanner.attribute(&element, "w:val")?;
                        match val.as_deref().map(|raw| raw.trim().parse::<i16>()) {
                            Some(Ok(steps)) => run.props.position = Some(i32::from(steps)),
                            _ => context.note_skipped("w:position"),
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:vertAlign" => {
                        match scanner.attribute(&element, "w:val")?.as_deref() {
                            Some("superscript") => {
                                run.props.vert_align = Some(VertAlign::Superscript)
                            }
                            Some("subscript") => run.props.vert_align = Some(VertAlign::Subscript),
                            // The ST default: nothing to declare.
                            Some("baseline") => {}
                            _ => context.note_skipped("w:vertAlign"),
                        }
                        scanner.skip_content(empty)?;
                    }
                    // T12e (I-02 amendment, 13 Nov 2026): character
                    // tracking in twentieths of a point, raw value
                    // (T1: the per-glyph law is val/20 pt, applied
                    // in shaping).
                    "w:spacing" => {
                        if let Some(value) = scanner.attribute_twips(&element, "w:val")? {
                            run.props.tracking = Some(value.get());
                        }
                        scanner.skip_content(empty)?;
                    }
                    // G3 (law L-WSCALE): the `w:w` text scale, an
                    // integer percent (ST_TextScale) that scales the
                    // horizontal advances only.
                    "w:w" => {
                        if let Some(raw) = scanner.attribute(&element, "w:val")?
                            && let Ok(percent) = raw.trim().parse::<u32>()
                        {
                            run.props.text_scale = Some(percent);
                        }
                        scanner.skip_content(empty)?;
                    }
                    // The other languages of the element stay out of the
                    // vocabulary, so it still counts as skipped.
                    "w:lang" => {
                        run.props.language = scanner.attribute(&element, "w:val")?;
                        context.note_skipped("w:lang");
                        scanner.skip_content(empty)?;
                    }
                    // T12e (I-02 amendment, 13 Nov 2026): pair
                    // kerning. The raw value survives so an explicit
                    // zero can override a style declaration; the
                    // consumption is boolean on val > 0 (K1, the
                    // golden master ignores the ECMA threshold).
                    "w:kern" => {
                        if let Some(value) = scanner.attribute_twips(&element, "w:val")? {
                            run.props.kern = Some(value.get());
                        }
                        scanner.skip_content(empty)?;
                    }
                    // DOCX-NEW causa 19 (L-CHANGE-BAR): a del/ins
                    // inside an rPr is the paragraph-MARK change (the
                    // pilcrow) - the parser raises the bar flag
                    // through the context; the run rPr never carries
                    // them (CT_RPr has no such child), so the signal
                    // can only come from `w:pPr/w:rPr`. Still counted
                    // as benign, never silent.
                    "w:del" | "w:ins" => {
                        context.note_revision_mark_in_rpr();
                        context.note_skipped(element.name().as_ref());
                        scanner.skip_content(empty)?;
                    }
                    // L-DIAG-203: a run border whose style is `none`
                    // or `nil` draws nothing - the A/B on L4-114 is
                    // byte-identical with the element stripped. Any
                    // drawn style keeps the honest reason.
                    "w:bdr" => {
                        let style = scanner.attribute(&element, "w:val")?;
                        if matches!(style.as_deref(), Some("none") | Some("nil")) {
                            context.note_skipped("w:bdr");
                        } else {
                            context.note_unsupported(feature_other("w:bdr"));
                        }
                        scanner.skip_content(empty)?;
                    }
                    name if is_allowlisted(name) => {
                        context.note_skipped(name);
                        scanner.skip_content(empty)?;
                    }
                    name if is_rpr_unrepresented(name) => {
                        // The run `w:spacing` is character spacing;
                        // qualified so it cannot be confused with
                        // the parsed paragraph `w:spacing`.
                        context.note_skipped(if name == "w:spacing" {
                            "w:rPr/w:spacing"
                        } else {
                            name
                        });
                        scanner.skip_content(empty)?;
                    }
                    _ => {
                        context.note_unsupported(feature_other(element.name().as_ref()));
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == "w:rPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(())
}

/// One ST_ThemeFont value (R-01 par. 4.4); anything else leaves
/// the slot undeclared.
fn theme_font_kind(name: &str) -> Option<ThemeFontKind> {
    match name {
        "majorAscii" => Some(ThemeFontKind::MajorAscii),
        "majorHAnsi" => Some(ThemeFontKind::MajorHAnsi),
        "majorEastAsia" => Some(ThemeFontKind::MajorEastAsia),
        "majorBidi" => Some(ThemeFontKind::MajorBidi),
        "minorAscii" => Some(ThemeFontKind::MinorAscii),
        "minorHAnsi" => Some(ThemeFontKind::MinorHAnsi),
        "minorEastAsia" => Some(ThemeFontKind::MinorEastAsia),
        "minorBidi" => Some(ThemeFontKind::MinorBidi),
        _ => None,
    }
}

/// One `RRGGBB` value (R-01 par. 4.5); anything else is not a
/// color the model can carry. Shared with the paragraph parser
/// (the pBdr color, I-02 amendment 12 Nov 2026).
pub(crate) fn rgb(value: &str) -> Option<Color> {
    let byte = |range: std::ops::Range<usize>| u8::from_str_radix(value.get(range)?, 16).ok();
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(Color {
        r: byte(0..2)?,
        g: byte(2..4)?,
        b: byte(4..6)?,
    })
}

/// Whether a `wps:bodyPr` holds `a:spAutoFit`, and the preset that bends
/// its text; its content is consumed.
fn body_children(
    scanner: &mut Scanner<'_>,
    empty: bool,
) -> Result<(bool, Option<TextWarp>), ModelError> {
    let (mut fits, mut warp) = (false, None);
    if empty {
        return Ok((fits, warp));
    }
    loop {
        let event = scanner.next()?;
        let child_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(child) | Event::Empty(child) => {
                fits |= child.name().as_ref() == "a:spAutoFit";
                if child.name().as_ref() == "a:prstTxWarp" {
                    warp = text_warp(scanner, &child, child_empty)?;
                } else {
                    scanner.skip_content(child_empty)?;
                }
            }
            Event::End(_) => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok((fits, warp))
}

/// Reads one `a:prstTxWarp` and consumes its content (L-WORDART).
fn text_warp(
    scanner: &mut Scanner<'_>,
    element: &BytesStart<'_>,
    empty: bool,
) -> Result<Option<TextWarp>, ModelError> {
    let preset = scanner.attribute(element, "prst")?.unwrap_or_default();
    let mut adjust = None;
    let depth = scanner.depth;
    if !empty {
        loop {
            match scanner.next()? {
                Event::Start(ref guide) | Event::Empty(ref guide)
                    if guide.name().as_ref() == "a:gd" =>
                {
                    let name = scanner.attribute(guide, "name")?;
                    if matches!(name.as_deref(), Some("adj" | "adj1")) {
                        adjust = scanner
                            .attribute(guide, "fmla")?
                            .and_then(|formula| formula.strip_prefix("val ")?.trim().parse().ok());
                    }
                }
                Event::End(_) if scanner.depth < depth => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    let bends = !preset.is_empty() && preset != "textNoShape";
    Ok(bends.then_some(TextWarp { preset, adjust }))
}

/// The uniform color a run shading paints (R-35, law L-RUNSHD); `None`
/// for a plain `auto`.
pub(super) fn run_shading(
    val: Option<&str>,
    ink: Option<&str>,
    paper: Option<&str>,
) -> Option<Color> {
    let ink = ink.and_then(rgb).unwrap_or(Color { r: 0, g: 0, b: 0 });
    let paper = paper.and_then(rgb);
    match val {
        Some("solid") => Some(ink),
        Some(pattern) if let Some(permille) = super::table::pattern_permille(pattern) => {
            let white = Color {
                r: 255,
                g: 255,
                b: 255,
            };
            Some(super::table::blend(ink, paper.unwrap_or(white), permille))
        }
        _ => paper,
    }
}

/// The fixed Word palette behind ST_HighlightColor names (R-01
/// par. 4.5; the corpus exercises "yellow" in f-03).
fn highlight_rgb(name: &str) -> Option<Color> {
    let (r, g, b) = match name {
        "black" => (0x00, 0x00, 0x00),
        "blue" => (0x00, 0x00, 0xFF),
        "cyan" => (0x00, 0xFF, 0xFF),
        "green" => (0x00, 0xFF, 0x00),
        "magenta" => (0xFF, 0x00, 0xFF),
        "red" => (0xFF, 0x00, 0x00),
        "yellow" => (0xFF, 0xFF, 0x00),
        "white" => (0xFF, 0xFF, 0xFF),
        "darkBlue" => (0x00, 0x00, 0x80),
        "darkCyan" => (0x00, 0x80, 0x80),
        "darkGreen" => (0x00, 0x80, 0x00),
        "darkMagenta" => (0x80, 0x00, 0x80),
        "darkRed" => (0x80, 0x00, 0x00),
        "darkYellow" => (0x80, 0x80, 0x00),
        "darkGray" => (0x80, 0x80, 0x80),
        "lightGray" => (0xC0, 0xC0, 0xC0),
        _ => return None,
    };
    Some(Color { r, g, b })
}

/// The `w:br` type: absent and "textWrapping" are line breaks
/// (I-02 minor enum, decision 6).
fn break_kind(scanner: &Scanner<'_>, element: &BytesStart<'_>) -> Result<BreakKind, ModelError> {
    Ok(match scanner.attribute(element, "w:type")?.as_deref() {
        Some("page") => BreakKind::Page,
        Some("column") => BreakKind::Column,
        _ if scanner.attribute(element, "w:clear")?.as_deref() == Some("all") => {
            BreakKind::LineClear
        }
        _ => BreakKind::Line,
    })
}

/// The `w:ffData` subtree of a `w:fldChar begin` (G3, law
/// L-FORMCHECK, `TMP\g3\formcheck\verbale.md`): the `w:checkBox`
/// state feeds the field's checkbox; everything else the subtree
/// carries (`w:name`, `w:enabled`, `w:calcOnExit`, `w:textInput`,
/// `w:ddList`, the checkbox `w:size`) is inert exactly as the silent
/// subtree skip always was - the non-checkbox form fields keep the
/// honest `Feature::Field` of an uncached field at the `end`. Consumes
/// up to the closing `</w:fldChar>` and returns the checked state when
/// a `w:checkBox` was present.
fn parse_ff_data(scanner: &mut Scanner<'_>) -> Result<Option<bool>, ModelError> {
    let depth = scanner.depth;
    let mut checkbox: Option<bool> = None;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match element.name().as_ref() {
                    "w:checkBox" => {
                        checkbox = Some(parse_check_box(scanner, empty)?);
                    }
                    // The wrapper: its children are read by this loop
                    // (the checkbox sits inside `w:ffData`).
                    "w:ffData" => {}
                    _ => scanner.skip_content(empty)?,
                }
            }
            Event::End(_) if scanner.depth < depth => return Ok(checkbox),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// The `w:checkBox` of an `w:ffData` (G3, law L-FORMCHECK): the
/// checked state reads `w:checked`, falling back to `w:default`
/// (ST_OnOff both, the `on_off` law). The `w:size`/`w:sizeAuto`
/// children are inert in the reference (sonda 2: the square never
/// moves at val 14/28) and stay skipped.
fn parse_check_box(scanner: &mut Scanner<'_>, empty: bool) -> Result<bool, ModelError> {
    let mut checked: Option<bool> = None;
    let mut default = false;
    if !empty {
        let depth = scanner.depth;
        loop {
            let event = scanner.next()?;
            let child_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    match child.name().as_ref() {
                        "w:default" => default = on_off(scanner, &child)?,
                        "w:checked" => checked = Some(on_off(scanner, &child)?),
                        _ => {}
                    }
                    scanner.skip_content(child_empty)?;
                }
                Event::End(_) if scanner.depth < depth => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(checked.unwrap_or(default))
}

/// Parse a `w:pict` (VML textbox) - T22e.
/// Extracts the VML shape (position, size, fill, stroke) and the
/// textbox content (`w:txbxContent` paragraphs).
/// G3 (law L-VMLRECT, verbale `TMP/g3/diag-tbl/verbale.md` B1): the
/// typed shapes `v:rect`/`v:roundrect` carry textboxes exactly like
/// the `v:shape` of T22f (the L5-204 PRISMA diagram lost its whole
/// text), and a `v:group` nests its members - each member textbox
/// parses with its own geometry, transformed from the group
/// coordinate space into the anchor space (the L5-187 carrier). The
/// frame machine keeps one accumulator per open shape (the flat
/// loop merged every textbox of a group into one degenerate box).
fn parse_pict(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    run: &mut Run,
    suppress_images: bool,
    // G3 (lotto 33, law L-AC-CHOICE-WRAP): the pict renders as the
    // Fallback of an AlternateContent whose Choice carries an
    // anchored wps shape - the Choice owns the wrap decision (the
    // M1/M2 mutations of `TMP\g3\wt-wrap229232\verbale.md` §3), so
    // the VML wrap vocabulary of this pict is DEAD MARKUP: the
    // style keyword and the `w10:wrap` element may parse (the
    // laws stay armed on the pure picts) but never arm the output.
    dead_wrap: bool,
    // Law L-PICT-CHOICE: a bare frame of this pict is dead markup
    // (see the call sites for the L-CHOICE-BOX exception).
    dead_frame: bool,
) -> Result<(), ModelError> {
    if empty {
        context.note_unsupported(feature_other("w:pict"));
        return Ok(());
    }
    let depth = scanner.depth;
    let mut frames: Vec<VmlFrame> = Vec::new();
    let mut emitted = false;
    // The law's strip window: the run contents this pict pushes.
    let content_start = run.content.len();
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                if element.name().as_ref() == "v:fill"
                    && let Some(raw) = scanner.attribute(element, "opacity")?
                    && let Some(VmlFrame::Shape(shape)) = frames.last_mut()
                    && let Some(art) = &mut shape.word_art
                {
                    art.fill = art.fill.map(|ink| over_paper(ink, vml_fraction(&raw)));
                }
                match element.name().as_ref() {
                    "v:shape" | "v:rect" | "v:roundrect" => {
                        // G3 (lotto 30, law L-VMFREEFORM): a shape
                        // carrying a `path` attribute is a PAINTED
                        // freeform - polygon ink with no textbox and
                        // no `v:imagedata` (zero coexistence in the
                        // whole park, the census). The dedicated
                        // branch parses the paint and consumes the
                        // subtree; the textbox shapes keep their own
                        // frame below.
                        // L-VMLGROUPINK: a bare rect of a group is ink
                        // too, on the same channel as its siblings.
                        let bare_member = element_empty
                            && element.name().as_ref() == "v:rect"
                            && matches!(frames.last(), Some(VmlFrame::Group(_)));
                        let raw_path = match scanner.attribute(element, "path")? {
                            None if bare_member => Some(UNIT_RECT.to_string()),
                            path => path,
                        };
                        if let Some(raw_path) = raw_path {
                            if let Some(freeform) = parse_painted_shape(
                                scanner,
                                context,
                                element,
                                &raw_path,
                                &frames,
                                element_empty,
                            )? {
                                run.content.push(RunContent::VmlFreeform(freeform));
                                emitted = true;
                            }
                        } else if !element_empty {
                            // The typed textbox shapes (T22f for
                            // `v:shape`, L-VMLRECT for the rect family).
                            // The subtree stays live: the textbox content
                            // is inside.
                            let shape = open_shape_frame(scanner, element, &frames, dead_wrap)?;
                            frames.push(VmlFrame::Shape(Box::new(shape)));
                        } else {
                            // L-PICT round 6 (law L-PICT-FRAME): a
                            // self-closing typed frame is a bare
                            // outline when it paints.
                            // L-PICT round 8 (law L-PICT-CHOICE): inside
                            // a fallback whose Choice owns the paint the
                            // bare frame is the VML twin - dead markup.
                            let top_level = frames.is_empty();
                            let shape = open_shape_frame(scanner, element, &frames, dead_wrap)?;
                            if !dead_frame {
                                emitted |=
                                    finish_shape(shape, run, context, suppress_images, top_level);
                            }
                        }
                    }
                    // G3 (law L-VMLRECT): the group nests its members
                    // - the subtree stays live, the members open their
                    // own frames inside the group's coordinate space.
                    "v:group" => {
                        if !element_empty {
                            let group = open_group_frame(scanner, element, &frames)?;
                            frames.push(VmlFrame::Group(group));
                        }
                    }
                    // G3 (law L-VLINE-WRAP, lotto 25, verbale
                    // `TMP\g3\wt-vline-anchor\verbale.md`): the
                    // `v:line` half of the topAndBottom barrier -
                    // the declared lacuna 1 of the L-TXBX-FOOTPRINT
                    // delivery (lotto 18). The law: a HORIZONTAL,
                    // paragraph-relative, stroked `v:line` carrying
                    // `w10:wrap type="topAndBottom"` is a barrier
                    // whose region is the STROKE BOX
                    // `[host_top + y - w/2, host_top + y + w/2]`
                    // (the wrap distances 0 on every censused
                    // instance). The parse keeps the measured
                    // perimeter honest: a diagonal line (from-y !=
                    // to-y), a non-paragraph vertical origin, an
                    // unstroked or weightless shape stays skipped
                    // (the generic `w:pict` reason fires - the
                    // emitted flag stays down); the stroke itself
                    // never renders in either case (the wt-txbxfp
                    // lacuna 5 - lot 28: the modeled line keeps the
                    // census signal in the benign skipped channel,
                    // the honest fallback reason is discharged).
                    "v:line" if matches!(frames.last(), Some(VmlFrame::Group(_))) => {
                        if let Some(line) = parse_group_line(scanner, element, &frames)? {
                            run.content.push(RunContent::VmlFreeform(line));
                            emitted = true;
                        }
                        context.note_skipped("v:line");
                        scanner.skip_content(element_empty)?;
                    }
                    "v:line" => {
                        let mut position = TextboxPosition::default();
                        if let Some(style) = scanner.attribute(element, "style")? {
                            parse_vml_style(&style, &mut position);
                        }
                        let from = scanner.attribute(element, "from")?;
                        let to = scanner.attribute(element, "to")?;
                        let stroked =
                            vml_on_off(scanner.attribute(element, "stroked")?.as_deref(), true);
                        let weight = scanner
                            .attribute(element, "strokeweight")?
                            .map(|ref w| parse_vml_measure(w))
                            .unwrap_or(0);
                        let measurable = stroked
                            && weight > 0
                            && position.v_relative == TextboxRelative::Text
                            && vml_coord_y(from.as_deref())
                                .zip(vml_coord_y(to.as_deref()))
                                .is_some_and(|(y0, y1)| y0 == y1);
                        let mut wrap = false;
                        if !element_empty {
                            // The subtree stays live: the `w10:wrap`
                            // child arms the barrier (the element
                            // WINS over the style keyword, the W1
                            // probe of the textbox twin).
                            let line_depth = scanner.depth;
                            loop {
                                let event = scanner.next()?;
                                match event {
                                    Event::Start(ref child) | Event::Empty(ref child) => {
                                        let child_empty = matches!(event, Event::Empty(_));
                                        if child.name().as_ref() == "w10:wrap" {
                                            let wrap_type = scanner.attribute(child, "type")?;
                                            if wrap_type.as_deref() == Some("topAndBottom") {
                                                wrap = true;
                                            } else {
                                                context.note_skipped("w10:wrap");
                                            }
                                        } else {
                                            context.note_skipped(child.name().as_ref());
                                        }
                                        scanner.skip_content(child_empty)?;
                                    }
                                    Event::End(_) if scanner.depth < line_depth => {
                                        break;
                                    }
                                    Event::Eof => return Err(scanner.xml_error()),
                                    _ => {}
                                }
                            }
                        }
                        if measurable {
                            let y = vml_coord_y(from.as_deref())
                                .zip(vml_coord_y(to.as_deref()))
                                .expect("the measurable check read both")
                                .0;
                            run.content.push(RunContent::VmlLine(VmlLine {
                                region_top_tw: y - weight / 2,
                                region_height_tw: weight,
                                wrap,
                            }));
                            emitted = true;
                        }
                        if stroked && !wrap && !dead_wrap {
                            let stroke = scanner
                                .attribute(element, "strokecolor")?
                                .and_then(|c| parse_vml_color(&c));
                            run.content.push(RunContent::VmlStroke(VmlStroke {
                                stroke,
                                weight_tw: weight,
                                from_x_tw: vml_coord_x(from.as_deref()).unwrap_or(0),
                                to_x_tw: vml_coord_x(to.as_deref()).unwrap_or(0),
                                from_y_tw: vml_coord_y(from.as_deref()).unwrap_or(0),
                                position: position.clone(),
                            }));
                            emitted = true;
                        }
                        // The stroke never renders (the wt-txbxfp
                        // lacuna 5). Lot 28 (h24 brief): the
                        // MODELED line discharges the honest
                        // reason (L5-200 was class F at 100% rows
                        // solely for this signal - the barrier owns
                        // the flow, the census signal keeps the
                        // unrendered stroke in the benign skipped
                        // channel, modeled or not).
                        context.note_skipped("v:line");
                    }
                    "v:textbox" => {
                        // The text insets (T22f second cycle): the
                        // wrap width and the line origins live
                        // inside them.
                        let inset = scanner.attribute(element, "inset")?;
                        if let (Some(raw), Some(VmlFrame::Shape(shape))) =
                            (inset, frames.last_mut())
                        {
                            parse_vml_inset(&raw, &mut shape.position);
                        }
                        if let Some(VmlFrame::Shape(shape)) = frames.last_mut() {
                            shape.position.fits_text = scanner
                                .attribute(element, "style")?
                                .is_some_and(|style| style.contains("mso-fit-shape-to-text:t"));
                        }
                        // The subtree stays live (T22f): the
                        // `w:txbxContent` is inside.
                    }
                    // DOCX-NEW causa 3d (law L-HFPICT): the image
                    // data of an image shape - the r:id resolves at
                    // the frame's close (the style carries the
                    // dimensions).
                    // L-VML-FILL: a text-path (the header watermark) is
                    // not a box; its fill never paints (the frame is
                    // marked and the subtree is consumed as before).
                    "v:textpath" => {
                        let string = scanner.attribute(element, "string")?;
                        let style = scanner.attribute(element, "style")?;
                        let trim = scanner.attribute(element, "trim")?;
                        if let Some(VmlFrame::Shape(shape)) = frames.last_mut() {
                            shape.text_path = true;
                            if let (Some(art), Some(text)) = (&mut shape.word_art, string) {
                                art.position.fits_text = !vml_on_off(trim.as_deref(), false);
                                art.paragraphs =
                                    word_art_lines(&text, &style.unwrap_or_default(), art.fill);
                            }
                        }
                        scanner.skip_content(element_empty)?;
                    }
                    "v:imagedata" => {
                        if let Some(rid) = scanner.attribute(element, "r:id")?
                            && let Some(VmlFrame::Shape(shape)) = frames.last_mut()
                        {
                            shape.image_rid = Some(rid);
                        }
                        // The element is empty or carries only
                        // metadata: the subtree stays live.
                    }
                    "w:txbxContent" => {
                        // The content blocks (T22f for the
                        // paragraphs; G3 law L-TXBX-TBL for the
                        // tables): the bespoke parser dropped every
                        // direct prop (pPr/rPr), the tables never
                        // parsed at all.
                        parse_txbx_content(scanner, context, &mut frames)?;
                    }
                    // G3 (law L-TXBX-FOOTPRINT, lotto 18, verbale
                    // `TMP\g3\wt-txbxfp\verbale-passo0.md`): the VML
                    // wrap element. Only `topAndBottom` parses - the
                    // element WINS over the style's `mso-wrap-style`
                    // keyword (the W1 probe: a square style under a
                    // topAndBottom element renders the barrier) and
                    // feeds the N2-1 barrier machine through the
                    // shape's position, the L-WPS3 twin (the VML
                    // half was the missing leg - the L5-200 overlap).
                    // Every other type stays skipped: the square
                    // side-wrap is the IMGWRAP family's territory
                    // (the declared boundary) and the VML wrap
                    // distances are 0 on every censused instance
                    // (the D1 law measured, parse deferred).
                    "w10:wrap" => {
                        let wrap_type = scanner.attribute(element, "type")?;
                        if wrap_type.as_deref() == Some("topAndBottom")
                            && let Some(VmlFrame::Shape(shape)) = frames.last_mut()
                        {
                            shape.position.wrap = AnchorWrap::TopAndBottom;
                        } else {
                            context.note_skipped("w10:wrap");
                        }
                        scanner.skip_content(element_empty)?;
                    }
                    name => {
                        context.note_skipped(name);
                        scanner.skip_content(element_empty)?;
                    }
                }
            }
            Event::End(_) => {
                // Close the frames the End escapes (an End closes at
                // most one element, the loop is defensive); a closed
                // shape frame emits its textbox or its image.
                while let Some(frame) = frames.last() {
                    let content_depth = match frame {
                        VmlFrame::Group(group) => group.content_depth,
                        VmlFrame::Shape(shape) => shape.content_depth,
                    };
                    if scanner.depth < content_depth {
                        match frames.pop() {
                            Some(VmlFrame::Shape(shape)) => {
                                let top_level = frames.is_empty();
                                emitted |=
                                    finish_shape(*shape, run, context, suppress_images, top_level);
                            }
                            // A closed group emits nothing of its own.
                            Some(VmlFrame::Group(_)) => {}
                            None => break,
                        }
                    } else {
                        break;
                    }
                }
                if scanner.depth < depth {
                    break;
                }
            }
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }

    // The pict-level honest reason: nothing the vocabulary models
    // emitted (a bare graphic, an unknown shape).
    if !emitted {
        context.note_unsupported(feature_other("w:pict"));
    }
    // G3 (lotto 33, law L-AC-CHOICE-WRAP): the dead-markup strip -
    // a fallback pict rendering under a wps-anchored Choice never
    // arms the wrap, whatever declared it (the style keyword, the
    // typed element, the v:line barrier twin). The strip is a pure
    // data pass over THIS pict's run contents: the pure picts never
    // enter here (dead_wrap false), so the VML wrap laws of the
    // WRAP-BOTHSIDES chain stay whole on their own carriers.
    if dead_wrap {
        for content in &mut run.content[content_start..] {
            match content {
                RunContent::Textbox(textbox) => textbox.position.wrap = AnchorWrap::None,
                RunContent::VmlLine(line) => line.wrap = false,
                _ => {}
            }
        }
    }
    Ok(())
}

/// One open element of the `w:pict` frame machine (L-VMLRECT): a
/// `v:group` (the member coordinate space) or a typed shape (the
/// textbox accumulator).
enum VmlFrame {
    Group(GroupFrame),
    Shape(Box<ShapeFrame>),
}

/// Parse one painted freeform shape (G3, lotto 30, law
/// L-VMFREEFORM, verbale `TMP\g3\wt-checkbox-group\verbale.md` §2):
/// the `path` grammar, the paint declarations and the coordinate
/// window, with the group transform riding along for a member.
/// Returns `None` when the shape stays outside the vocabulary - no
/// drawable point, no ink at all (`filled="f"` and `stroked="f"`),
/// or a declared color the parser cannot read (the L5-230 theme
/// syntax: dropping just one channel of a shape the reference draws
/// whole would be unfaithful) - the pict-level honest reason stays.
/// The subtree (the benign `v:fill`/`v:stroke`/`v:path`/`w10:wrap`
/// children, zero-ink in the census) is consumed here.
fn parse_painted_shape(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    raw_path: &str,
    frames: &[VmlFrame],
    element_empty: bool,
) -> Result<Option<VmlFreeform>, ModelError> {
    let style = scanner.attribute(element, "style")?;
    let mut position = TextboxPosition::default();
    let mut group: Option<VmlGroupTransform> = None;
    let (mut raw_left_pt, mut raw_top_pt, mut raw_anchor) = (0.0f64, 0.0f64, false);
    match frames.last() {
        None => {
            if let Some(style) = &style {
                parse_vml_style(style, &mut position);
                if let (Some(left), Some(top)) = (
                    vml_style_pt(style, "margin-left"),
                    vml_style_pt(style, "margin-top"),
                ) {
                    raw_left_pt = left;
                    raw_top_pt = top;
                    raw_anchor = true;
                }
                // The measured `paragraph` keyword law: the text
                // area top, not the line-box top (see
                // `vml_painted_v_relative`).
                if let Some(v_relative) = vml_painted_v_relative(style) {
                    position.v_relative = v_relative;
                }
            }
        }
        Some(VmlFrame::Group(g)) => {
            // The member keeps its RAW geometry (group-local units)
            // and inherits the group's relative origins and z-index;
            // the transform rides along for the engine walk.
            if let Some(style) = &style {
                parse_vml_member_style(style, &mut position);
            }
            position.h_relative = g.h_relative;
            position.v_relative = g.v_relative;
            position.z_index = g.z_index;
            // The measured `paragraph` keyword law of the painted
            // chain (the group's own style carries it).
            if let Some(v_relative) = g.painted_v_relative {
                position.v_relative = v_relative;
            }
            group = Some(g.transform());
        }
        // A painted shape nested inside another shape is outside the
        // measured vocabulary: the honest pict reason stays.
        Some(VmlFrame::Shape(_)) => return Ok(None),
    }
    // The mm100-round-trip anchor of a top-level shape (the same
    // measured law as the member chain above).
    if raw_anchor {
        position.left_tw = vml_anchor_tw(raw_left_pt);
        position.top_tw = vml_anchor_tw(raw_top_pt);
    }
    // The path grammar.
    let (subpaths, subpaths_closed, has_e) = parse_vml_path(raw_path);
    if subpaths.is_empty() {
        return Ok(None);
    }
    // The coordinate window (the VML defaults 0,0 and 1000x1000).
    let mut coord_origin = (0.0f64, 0.0f64);
    let mut coord_size = (1000.0f64, 1000.0f64);
    if let Some(raw) = scanner.attribute(element, "coordorigin")?
        && let Some((x, y)) = vml_pair(&raw)
    {
        coord_origin = (x, y);
    }
    if let Some(raw) = scanner.attribute(element, "coordsize")?
        && let Some((x, y)) = vml_pair(&raw)
    {
        if x > 0.0 {
            coord_size.0 = x;
        }
        if y > 0.0 {
            coord_size.1 = y;
        }
    }
    // The paint: `filled`/`stroked` default TRUE (the 198 L5-227
    // shapes rely on the stroke default, the census); the default
    // fillcolor is WHITE (probe B) and the default strokecolor BLACK;
    // a DECLARED color must parse or the shape stays out.
    let filled = vml_on_off(scanner.attribute(element, "filled")?.as_deref(), true);
    let stroked = vml_on_off(scanner.attribute(element, "stroked")?.as_deref(), true);
    let raw_fillcolor = scanner.attribute(element, "fillcolor")?;
    let raw_strokecolor = scanner.attribute(element, "strokecolor")?;
    let fillcolor = raw_fillcolor.as_deref().and_then(parse_vml_paint_color);
    let strokecolor = raw_strokecolor.as_deref().and_then(parse_vml_paint_color);
    if raw_fillcolor.is_some() && fillcolor.is_none() {
        return Ok(None);
    }
    if raw_strokecolor.is_some() && strokecolor.is_none() {
        return Ok(None);
    }
    // The fill-drop predicate (the member-5 matrix): a FILLED shape
    // with >=2 subpaths loses its fill when the LAST subpath is not
    // closed with `x` or the trailing `e` is missing; the strokes
    // always survive. A single-subpath fill closes implicitly.
    let fill = if filled {
        let mut fill: Option<Color> = Some(fillcolor.unwrap_or(Color {
            r: 255,
            g: 255,
            b: 255,
        }));
        if subpaths.len() >= 2 && !(subpaths_closed.last() == Some(&true) && has_e) {
            fill = None;
        }
        fill
    } else {
        None
    };
    let stroke = if stroked {
        strokecolor.or(Some(Color { r: 0, g: 0, b: 0 }))
    } else {
        None
    };
    // A shape that declares no paint at all is outside the measured
    // vocabulary (zero instances in the census) - the honest pict
    // reason stays. A fill-DROPPED shape keeps emitting (its empty
    // paint is the faithful rendering: the reference draws nothing
    // there either, the strokes survive on their own).
    if !filled && !stroked {
        return Ok(None);
    }
    // The quantized strokeweight (probe A); the absent weight keeps
    // the VML default 0.25 pt (zero instances in the census, a
    // declared approximation).
    let stroke_width_tw = scanner
        .attribute(element, "strokeweight")?
        .as_deref()
        .map(quantize_vml_weight)
        .unwrap_or(5);
    // The subtree: the benign children (v:fill, v:stroke, v:path,
    // w10:wrap - the anchorx/anchory variants of the census, a
    // declared lacuna) skip whole.
    if !element_empty {
        let depth = scanner.depth;
        loop {
            let event = scanner.next()?;
            let child_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(ref child) | Event::Empty(ref child) => {
                    context.note_skipped(child.name().as_ref());
                    scanner.skip_content(child_empty)?;
                }
                Event::End(_) if scanner.depth < depth => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(Some(VmlFreeform {
        subpaths,
        subpaths_closed,
        fill,
        stroke,
        stroke_width_tw,
        coord_origin,
        coord_size,
        position,
        group,
    }))
}

/// The parsed VML path (G3, lotto 30, law L-VMFREEFORM): the
/// subpaths with their closed flags, and whether the trailing `e`
/// ended the path (the fill-drop predicate reads it).
type ParsedVmlPath = (Vec<Vec<(f64, f64)>>, Vec<bool>, bool);

/// The VML path grammar (G3, lotto 30, law L-VMFREEFORM): `m`
/// moveto (absolute, a pair per subpath start), `l` lineto
/// (absolute, multiple pairs), `r` lineto RELATIVE (delta from the
/// current point - the v-rline probe: m920,380 l944,380 r20,20
/// lands on (964,400)), `x` close subpath, `e` end. An empty
/// numeric component reads 0 (the v-empty probe: l944,,40,44 pairs
/// as (944,0),(40,44)); commands after the trailing `e` are
/// ignored.
fn parse_vml_path(raw: &str) -> ParsedVmlPath {
    let mut subpaths: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut closed: Vec<bool> = Vec::new();
    let mut current: Option<usize> = None;
    let mut current_closed = false;
    let mut has_e = false;
    let mut pos = (0.0f64, 0.0f64);
    // The tokenizer: letters are commands, everything after a
    // command until the next letter is its operand list (comma
    // separated numbers, no whitespace in the wild).
    let mut command = ' ';
    let mut operands = String::new();
    let numbers = |operands: &str| -> Vec<f64> {
        operands
            .split(',')
            .map(|token| token.trim().parse::<f64>().unwrap_or(0.0))
            .collect()
    };
    let apply = |command: char,
                 operands: &str,
                 subpaths: &mut Vec<Vec<(f64, f64)>>,
                 closed: &mut Vec<bool>,
                 current: &mut Option<usize>,
                 current_closed: &mut bool,
                 pos: &mut (f64, f64)| {
        match command {
            'm' => {
                let values = numbers(operands);
                for pair in values.chunks(2) {
                    if pair.len() < 2 {
                        break;
                    }
                    let point = (pair[0], pair[1]);
                    subpaths.push(vec![point]);
                    closed.push(false);
                    *current = Some(subpaths.len() - 1);
                    *current_closed = false;
                    *pos = point;
                }
            }
            'l' | 'r' => {
                let values = numbers(operands);
                for pair in values.chunks(2) {
                    if pair.len() < 2 {
                        break;
                    }
                    let point = if command == 'r' {
                        (pos.0 + pair[0], pos.1 + pair[1])
                    } else {
                        (pair[0], pair[1])
                    };
                    // A drawing command after an `x` opens a fresh
                    // subpath at the current point (unmeasured, zero
                    // instances in the census - every subpath opens
                    // with its own `m`).
                    if *current_closed {
                        subpaths.push(vec![point]);
                        closed.push(false);
                        *current = Some(subpaths.len() - 1);
                        *current_closed = false;
                    } else if let Some(index) = *current {
                        subpaths[index].push(point);
                    } else {
                        subpaths.push(vec![point]);
                        closed.push(false);
                        *current = Some(subpaths.len() - 1);
                    }
                    *pos = point;
                }
            }
            'x' => {
                if let Some(index) = *current {
                    closed[index] = true;
                }
                *current_closed = true;
            }
            'e' => {}
            _ => {}
        }
    };
    for ch in raw.chars() {
        if ch.is_ascii_alphabetic() {
            apply(
                command,
                &operands,
                &mut subpaths,
                &mut closed,
                &mut current,
                &mut current_closed,
                &mut pos,
            );
            command = ch;
            operands.clear();
            // The trailing `e` ends the path: everything after it is
            // ignored.
            if ch == 'e' {
                has_e = true;
                break;
            }
        } else {
            operands.push(ch);
        }
    }
    if command != 'e' {
        apply(
            command,
            &operands,
            &mut subpaths,
            &mut closed,
            &mut current,
            &mut current_closed,
            &mut pos,
        );
    }
    (subpaths, closed, has_e)
}

/// The strokeweight quantization (G3, lotto 30, probe A - seven
/// points exact): the declared weight rounds to 1/100 mm, then to
/// twips (.57pt -> 20 -> 11 tw = 0.55 pt; .673pt -> 24 -> 14 tw =
/// 0.70 pt, the golden's `q 0.7 w`; 1.0947mm -> 109 -> 62 tw).
/// A bare number reads as pt; an unparsable value is 0.
fn quantize_vml_weight(raw: &str) -> i32 {
    let trimmed = raw.trim();
    let (value, pt) = if let Some(v) = trimmed.strip_suffix("pt") {
        (v.trim().parse::<f64>().unwrap_or(0.0), true)
    } else if let Some(v) = trimmed.strip_suffix("mm") {
        (v.trim().parse::<f64>().unwrap_or(0.0), false)
    } else {
        (trimmed.parse::<f64>().unwrap_or(0.0), true)
    };
    let mm100 = if pt {
        (value * 2540.0 / 72.0).round()
    } else {
        (value * 100.0).round()
    };
    (mm100 * 1440.0 / 2540.0).round() as i32
}

/// The anchor-offset quantization of the painted shapes (G3, lotto
/// 30, measured on the L5-200 golden): the style's margin-left /
/// margin-top pass through LibreOffice's 1/100 mm round-trip before
/// the twip rounding - the banner at 479.381012 pt lands at 9587 tw
/// (plain rounding would say 9588), the group at 28.346901 pt at
/// 567 tw. Both verified to the twip.
fn vml_anchor_tw(pt: f64) -> i32 {
    let mm100 = (pt * 2540.0 / 72.0).round();
    (mm100 * 72.0 / 2540.0 * 20.0).round() as i32
}

/// One raw pt value of a VML style (`margin-left:28.35pt`), `None`
/// when the key is absent or carries no pt suffix.
fn vml_style_pt(style: &str, key: &str) -> Option<f64> {
    for part in style.split(';') {
        let part = part.trim();
        if let Some((k, value)) = part.split_once(':')
            && k.trim() == key
        {
            return value.trim().strip_suffix("pt")?.trim().parse::<f64>().ok();
        }
    }
    None
}

/// The VML on/off attributes (`filled`, `stroked`): absent is the
/// VML default (true - the 198 stroke-only L5-227 shapes rely on
/// it), `t`/`true`/`1` on, `f`/`false`/`0` off.
fn vml_on_off(raw: Option<&str>, default: bool) -> bool {
    match raw {
        Some(value) => matches!(value.trim(), "t" | "true" | "1"),
        None => default,
    }
}

/// A paint color of the freeform vocabulary (G3, lotto 30): the
/// `#RRGGBB` form plus the HTML keyword table the park carries
/// (`white` x17, `black` x4 - the standard CSS mapping, a declared
/// unmeasured extension); the theme syntax (`#0a121c [484]`) and
/// every other shape stay unparseable (the caller keeps the shape
/// out, honest).
fn parse_vml_paint_color(s: &str) -> Option<Color> {
    let s = s.trim();
    if let Some(color) = parse_vml_color(s) {
        return Some(color);
    }
    let keyword = s.split_once(' ').map_or(s, |(name, _)| name);
    match keyword {
        "black" => Some(Color { r: 0, g: 0, b: 0 }),
        "white" => Some(Color {
            r: 255,
            g: 255,
            b: 255,
        }),
        _ => None,
    }
}

/// A `v:group` frame (G3, law L-VMLRECT): the group's absolute
/// anchor box and the member coordinate transform - the group-local
/// units (the `coordsize` space) scale into anchor twips. The
/// members inherit the group's relative origins and z-index (they
/// carry none of their own).
struct GroupFrame {
    content_depth: usize,
    left_tw: i32,
    top_tw: i32,
    scale_x: f64,
    scale_y: f64,
    h_relative: TextboxRelative,
    v_relative: TextboxRelative,
    z_index: i32,
    /// G3 (lotto 30, law L-VMFREEFORM): the group's `coordorigin` -
    /// the painted members read it (the L5-200 group's window opens
    /// at (567,68), the member boxes are expressed in THAT space).
    origin_x: f64,
    origin_y: f64,
    /// The group's RAW anchor offsets in pt (the style strings) -
    /// the painted-member chain quantizes them through the mm100
    /// round-trip, unlike the plain twip rounding the textbox
    /// members keep (both measured, see `vml_anchor_tw`).
    raw_left_pt: f64,
    raw_top_pt: f64,
    /// Whether the raw offsets were read at all (a style without
    /// `margin-left`/`margin-top` falls back to the plain values).
    raw_anchor: bool,
    /// G3 (lotto 30, law L-VMFREEFORM): the painted members'
    /// vertical relative when the group's style carries the literal
    /// `paragraph` keyword - LibreOffice anchors THAT at the text
    /// area top (the L5-200 golden: 549 = text_top 480 + 69), not
    /// at the host paragraph's line-box top (568 = 480 + before
    /// 88). The textbox members keep the shared law untouched.
    painted_v_relative: Option<TextboxRelative>,
}

impl GroupFrame {
    /// The transform its painted members carry.
    fn transform(&self) -> VmlGroupTransform {
        VmlGroupTransform {
            // The mm100-round-trip anchor of the measured golden
            // (the banner twin: 479.381012 pt -> 9587 tw, the
            // group at 28.346901 pt -> 567 tw); a style without
            // readable pt offsets falls back to the plain twips.
            left_tw: if self.raw_anchor {
                vml_anchor_tw(self.raw_left_pt)
            } else {
                self.left_tw
            },
            top_tw: if self.raw_anchor {
                vml_anchor_tw(self.raw_top_pt)
            } else {
                self.top_tw
            },
            origin_x: self.origin_x,
            origin_y: self.origin_y,
            scale_x: self.scale_x,
            scale_y: self.scale_y,
        }
    }
}

/// The outline of a bare `v:rect`, on the default 1000x1000 window.
const UNIT_RECT: &str = "m0,0l1000,0,1000,1000,0,1000xe";

/// A `v:line` of a group (L-VMLGROUPINK, R-17): `from` and `to` are
/// points of the group window. A line without length or without a
/// stroke paints nothing.
fn parse_group_line(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    frames: &[VmlFrame],
) -> Result<Option<VmlFreeform>, ModelError> {
    let Some(VmlFrame::Group(group)) = frames.last() else {
        return Ok(None);
    };
    let point = |raw: Option<String>| raw.as_deref().and_then(vml_pair);
    let (Some(from), Some(to)) = (
        point(scanner.attribute(element, "from")?),
        point(scanner.attribute(element, "to")?),
    ) else {
        return Ok(None);
    };
    if from == to || !vml_on_off(scanner.attribute(element, "stroked")?.as_deref(), true) {
        return Ok(None);
    }
    let stroke = match scanner.attribute(element, "strokecolor")? {
        Some(raw) => match parse_vml_paint_color(&raw) {
            Some(color) => color,
            None => return Ok(None),
        },
        None => Color { r: 0, g: 0, b: 0 },
    };
    let (left, top) = (from.0.min(to.0), from.1.min(to.1));
    // The two points on the default 1000x1000 window of the box.
    let local = |(x, y): (f64, f64)| {
        (
            if x > left { 1000.0 } else { 0.0 },
            if y > top { 1000.0 } else { 0.0 },
        )
    };
    let position = TextboxPosition {
        left_tw: left.round() as i32,
        top_tw: top.round() as i32,
        width_tw: (from.0 - to.0).abs().round() as i32,
        height_tw: (from.1 - to.1).abs().round() as i32,
        h_relative: group.h_relative,
        v_relative: group.painted_v_relative.unwrap_or(group.v_relative),
        z_index: group.z_index,
        ..Default::default()
    };
    Ok(Some(VmlFreeform {
        subpaths: vec![vec![local(from), local(to)]],
        subpaths_closed: vec![false],
        fill: None,
        stroke: Some(stroke),
        stroke_width_tw: scanner
            .attribute(element, "strokeweight")?
            .as_deref()
            .map_or(5, quantize_vml_weight),
        coord_origin: (0.0, 0.0),
        coord_size: (1000.0, 1000.0),
        position,
        group: Some(group.transform()),
    }))
}

/// One typed shape frame (`v:shape`, `v:rect`, `v:roundrect`): the
/// textbox content and the shape's own paint accumulate here until
/// the closing tag emits it.
struct ShapeFrame {
    content_depth: usize,
    position: TextboxPosition,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width_tw: i32,
    blocks: Vec<crate::document::Block>,
    paragraphs: Vec<Paragraph>,
    image_rid: Option<String>,
    text_path: bool,
    /// Whether it stands in the line of its paragraph.
    in_line: bool,
    /// The WordArt a floating shape turns into with a `v:textpath`.
    word_art: Option<Box<Textbox>>,
}

/// Open one typed shape frame (L-VMLRECT): a top-level shape carries
/// its own anchor style (the T22f law, verbatim); a group member
/// reads the member keys (`left`/`top`, group-local units),
/// transforms into the anchor space and inherits the group's
/// relative origins.
fn open_shape_frame(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    frames: &[VmlFrame],
    twin: bool,
) -> Result<ShapeFrame, ModelError> {
    // The Word defaults for the text insets (0.1in left and right,
    // 0.05in top and bottom): the `v:textbox/@inset` overrides.
    let mut position = TextboxPosition {
        inset_left_tw: 144,
        inset_top_tw: 72,
        inset_right_tw: 144,
        inset_bottom_tw: 72,
        ..Default::default()
    };
    let style = scanner.attribute(element, "style")?;
    match frames.last() {
        None => {
            if let Some(style) = &style {
                parse_vml_style(style, &mut position);
            }
            position.horizontal_rule = position.width_tw == 0
                && vml_on_off(scanner.attribute(element, "o:hr")?.as_deref(), false);
        }
        Some(VmlFrame::Group(group)) => {
            if let Some(style) = &style {
                parse_vml_member_style(style, &mut position);
            }
            position.h_relative = group.h_relative;
            position.v_relative = group.v_relative;
            position.z_index = group.z_index;
            transform_member(&mut position, group);
        }
        // A shape nested inside another shape is outside the
        // measured vocabulary: the frame stays transparent (the
        // outer shape owns the anchor).
        Some(VmlFrame::Shape(_)) => {}
    }
    // L-VMLINLINE (R-43): a shape that names no `position` is a character
    // of its line; the twin of a Choice has its place from there.
    let in_line = !twin
        && frames.is_empty()
        && style.as_ref().is_some_and(|style| {
            let mut names = style.split(';').filter_map(|part| part.split_once(':'));
            names.all(|(name, at)| name.trim() != "position" || at.trim() == "static")
        });
    let word_art = match &style {
        Some(style) if frames.is_empty() => word_art_box(scanner, element, style, &position)?,
        _ => None,
    };
    let mut fill: Option<Color> = None;
    let mut stroke: Option<Color> = None;
    let mut stroke_width_tw = 0;
    if vml_on_off(scanner.attribute(element, "filled")?.as_deref(), true)
        && let Some(c) = scanner
            .attribute(element, "fillcolor")?
            .and_then(|ref f| parse_vml_paint_color(f))
    {
        fill = Some(c);
    }
    if scanner
        .attribute(element, "stroked")?
        .is_none_or(|s| s == "t" || s == "true")
    {
        if let Some(c) = scanner
            .attribute(element, "strokecolor")?
            .and_then(|ref s| parse_vml_paint_color(s))
        {
            stroke = Some(c);
        }
        if let Some(strokeweight) = scanner.attribute(element, "strokeweight")? {
            stroke_width_tw = parse_vml_measure(&strokeweight);
        }
    }
    Ok(ShapeFrame {
        content_depth: scanner.depth,
        position,
        fill,
        stroke,
        stroke_width_tw,
        blocks: Vec::new(),
        paragraphs: Vec::new(),
        image_rid: None,
        text_path: false,
        in_line,
        word_art,
    })
}

/// The box of the WordArt a floating shape may hold (L-WORDART): the axes
/// and the turn come from its style, the paint defaults are those of VML,
/// white with a black line.
fn word_art_box(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    style: &str,
    position: &TextboxPosition,
) -> Result<Option<Box<Textbox>>, ModelError> {
    let value = |key: &str| {
        let mut pairs = style.split(';').filter_map(|part| part.split_once(':'));
        pairs
            .find(|(name, _)| name.trim() == key)
            .map(|(_, value)| value.trim())
    };
    if value("position") != Some("absolute") {
        return Ok(None);
    }
    let mut position = position.clone();
    position.v_align = value("mso-position-vertical")
        .filter(|keyword| matches!(*keyword, "top" | "center" | "bottom"))
        .map(str::to_string);
    position.rotation_60000 = value("rotation").map_or(0, vml_turn);
    position.outside_cell = !vml_on_off(
        scanner.attribute(element, "o:allowincell")?.as_deref(),
        true,
    );
    position.text_warp = Some(TextWarp {
        preset: "textPlain".to_string(),
        adjust: None,
    });
    let paint = |on: &str, color: &str, default: Color| -> Result<Option<Color>, ModelError> {
        if !vml_on_off(scanner.attribute(element, on)?.as_deref(), true) {
            return Ok(None);
        }
        let declared = scanner.attribute(element, color)?;
        Ok(Some(
            declared.and_then(|raw| named_ink(&raw)).unwrap_or(default),
        ))
    };
    let (white, black) = (
        Color {
            r: 255,
            g: 255,
            b: 255,
        },
        Color { r: 0, g: 0, b: 0 },
    );
    let weight = scanner.attribute(element, "strokeweight")?;
    Ok(Some(Box::new(Textbox {
        paragraphs: Vec::new(),
        blocks: Vec::new(),
        position,
        fill: paint("filled", "fillcolor", white)?,
        stroke: paint("stroked", "strokecolor", black)?,
        stroke_width_tw: weight.map_or(15, |raw| parse_vml_measure(&raw)),
        prst_geom: None,
    })))
}

/// A VML `rotation`, degrees or 65,536ths of one (`fd`), in 60,000ths.
fn vml_turn(raw: &str) -> i64 {
    let (number, unit) = match raw.strip_suffix("fd") {
        Some(number) => (number, 60_000.0 / 65_536.0),
        None => (raw, 60_000.0),
    };
    let turn = number.trim().parse::<f64>().unwrap_or(0.0) * unit;
    if turn.is_finite() {
        turn.round() as i64
    } else {
        0
    }
}

/// A VML fraction: a number, a percentage or 65,536ths (`f`).
fn vml_fraction(raw: &str) -> f64 {
    let raw = raw.trim();
    let (number, unit) = match (raw.strip_suffix('f'), raw.strip_suffix('%')) {
        (Some(number), _) => (number, 65_536.0),
        (_, Some(number)) => (number, 100.0),
        _ => (raw, 1.0),
    };
    let share = number.trim().parse::<f64>().unwrap_or(unit) / unit;
    if share.is_finite() {
        share.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// What a translucent ink leaves on white paper (L-WORDART).
fn over_paper(ink: Color, opacity: f64) -> Color {
    let mix = |channel: u8| (255.0 - opacity * (255.0 - f64::from(channel))).round() as u8;
    Color {
        r: mix(ink.r),
        g: mix(ink.g),
        b: mix(ink.b),
    }
}

/// A paint color with the names of HTML 4 (L-WORDART).
fn named_ink(raw: &str) -> Option<Color> {
    let name = raw.split_whitespace().next()?;
    let (r, g, b) = match name.to_ascii_lowercase().as_str() {
        "silver" => (192, 192, 192),
        "gray" => (128, 128, 128),
        "red" => (255, 0, 0),
        "maroon" => (128, 0, 0),
        "yellow" => (255, 255, 0),
        "olive" => (128, 128, 0),
        "lime" => (0, 255, 0),
        "green" => (0, 128, 0),
        "aqua" => (0, 255, 255),
        "teal" => (0, 128, 128),
        "blue" => (0, 0, 255),
        "navy" => (0, 0, 128),
        "fuchsia" => (255, 0, 255),
        "purple" => (128, 0, 128),
        _ => return parse_vml_paint_color(raw),
    };
    Some(Color { r, g, b })
}

/// The lines of a `v:textpath/@string`, in the font its style names.
fn word_art_lines(text: &str, style: &str, fill: Option<Color>) -> Vec<Paragraph> {
    let mut props = RunProps {
        bold: Some(false),
        italic: Some(false),
        // The size only sets the pitch of the lines: the box rules.
        font_size: Some(HalfPoints::new(72)),
        color: fill,
        ..RunProps::default()
    };
    for (key, value) in style.split(';').filter_map(|part| part.split_once(':')) {
        let value = value.trim();
        match key.trim() {
            "font-family" => {
                props.font_family = Some(value.trim_matches(['"', '\'']).to_string());
            }
            "font-style" => props.italic = Some(value == "italic"),
            "font-weight" => props.bold = Some(value == "bold"),
            _ => {}
        }
    }
    let lines = text.trim_matches(['\r', '\n']).split('\n');
    lines
        .map(|line| Paragraph {
            props: ParagraphProps {
                alignment: Some(Alignment::Center),
                ..ParagraphProps::default()
            },
            runs: vec![Run {
                props: props.clone(),
                content: vec![RunContent::Text(line.trim_end_matches('\r').to_string())],
                ..Run::default()
            }],
            ..Paragraph::default()
        })
        .collect()
}

/// Open one `v:group` frame (L-VMLRECT): the group's own style is
/// the anchor geometry (a top-level group) or a member geometry
/// transformed by the enclosing group (a nested one); the
/// `coordsize` fixes the member coordinate space (the VML default
/// is 1000x1000).
fn open_group_frame(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    frames: &[VmlFrame],
) -> Result<GroupFrame, ModelError> {
    let mut position = TextboxPosition::default();
    let style = scanner.attribute(element, "style")?;
    match frames.last() {
        None => {
            if let Some(style) = &style {
                parse_vml_style(style, &mut position);
            }
        }
        Some(VmlFrame::Group(parent)) => {
            if let Some(style) = &style {
                parse_vml_member_style(style, &mut position);
            }
            transform_member(&mut position, parent);
            // L-VMLNEST: a nested group reads the page through its
            // parent, which carries the anchor of the whole drawing.
            position.h_relative = parent.h_relative;
            position.v_relative = parent.v_relative;
            position.z_index = parent.z_index;
        }
        Some(VmlFrame::Shape(_)) => {}
    }
    let (mut coord_x, mut coord_y) = (1000.0f64, 1000.0f64);
    if let Some(raw) = scanner.attribute(element, "coordsize")?
        && let Some((x, y)) = vml_pair(&raw)
    {
        if x > 0.0 {
            coord_x = x;
        }
        if y > 0.0 {
            coord_y = y;
        }
    }
    // G3 (lotto 30, law L-VMFREEFORM): the group's coordinate window
    // origin (the VML default 0,0) and the RAW anchor offsets - the
    // painted members read both.
    let (mut origin_x, mut origin_y) = (0.0f64, 0.0f64);
    if let Some(raw) = scanner.attribute(element, "coordorigin")?
        && let Some((x, y)) = vml_pair(&raw)
    {
        origin_x = x;
        origin_y = y;
    }
    let (raw_left_pt, raw_top_pt, raw_anchor) = match &style {
        Some(style) => match (
            vml_style_pt(style, "margin-left"),
            vml_style_pt(style, "margin-top"),
        ) {
            (Some(left), Some(top)) => (left, top, true),
            _ => (0.0, 0.0, false),
        },
        None => (0.0, 0.0, false),
    };
    Ok(GroupFrame {
        content_depth: scanner.depth,
        left_tw: position.left_tw,
        top_tw: position.top_tw,
        scale_x: position.width_tw as f64 / coord_x,
        scale_y: position.height_tw as f64 / coord_y,
        h_relative: position.h_relative,
        v_relative: position.v_relative,
        z_index: position.z_index,
        origin_x,
        origin_y,
        raw_left_pt,
        raw_top_pt,
        raw_anchor,
        painted_v_relative: match frames.last() {
            Some(VmlFrame::Group(parent)) => parent.painted_v_relative,
            _ => style.as_deref().and_then(vml_painted_v_relative),
        },
    })
}

/// The painted shapes' vertical relative of one VML style (G3,
/// lotto 30, law L-VMFREEFORM): the literal `paragraph` keyword of
/// `mso-position-vertical-relative` - not a classic VML value, the
/// Word of these carriers writes it - anchors at the TEXT AREA TOP
/// in LibreOffice (the measured L5-200 golden: the banner at
/// 549 = text_top 480 + offset 69, while the host paragraph's
/// line-box top sits at 568 = 480 + before 88). Returns the margin
/// relative for that keyword, `None` for everything else (the
/// valid `text` keyword keeps the textbox twin's law - unmeasured
/// on the freeform carriers, the L5-187 single shape is a
/// degenerate two-point path).
fn vml_painted_v_relative(style: &str) -> Option<TextboxRelative> {
    for part in style.split(';') {
        if let Some((key, value)) = part.trim().split_once(':')
            && key.trim() == "mso-position-vertical-relative"
            && value.trim() == "paragraph"
        {
            return Some(TextboxRelative::Margin);
        }
    }
    None
}

/// The member geometry transform (L-VMLRECT): the group-local units
/// scale into anchor twips - `abs = anchor + (local - origin) x scale`.
/// A pt-suffixed member value (zero instances in the census) is a
/// declared approximation: it converts to twips and scales like a
/// local unit.
fn transform_member(position: &mut TextboxPosition, group: &GroupFrame) {
    let left = (f64::from(position.left_tw) - group.origin_x) * group.scale_x;
    let top = (f64::from(position.top_tw) - group.origin_y) * group.scale_y;
    position.left_tw = group.left_tw.saturating_add(left.round() as i32);
    position.top_tw = group.top_tw.saturating_add(top.round() as i32);
    position.width_tw = (position.width_tw as f64 * group.scale_x).round() as i32;
    position.height_tw = (position.height_tw as f64 * group.scale_y).round() as i32;
}

/// The `w:txbxContent` of the innermost shape frame (T22f for the
/// paragraphs; G3 law L-TXBX-TBL for the tables): the paragraphs
/// parse exactly like the body ones, a `w:tbl` with the body's table
/// walker into the `blocks` composition view (the
/// `HeaderFooterPart` precedent).
fn parse_txbx_content(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    frames: &mut [VmlFrame],
) -> Result<(), ModelError> {
    let content_depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element)
                if element.name().as_ref() == "w:p" =>
            {
                let (paragraph, _) = parse_paragraph(scanner, context, element_empty)?;
                // The two views carry the same paragraph (the report
                // view reads it, the composition view places it).
                if let Some(VmlFrame::Shape(shape)) = frames.last_mut() {
                    shape.paragraphs.push(paragraph.clone());
                    shape
                        .blocks
                        .push(crate::document::Block::Paragraph(paragraph));
                }
            }
            // G3 (law L-TXBX-TBL): the table walker of the body,
            // reused verbatim - the honest `Feature::Table` reasons
            // of the walker (missing grid, autofit) stay its own.
            Event::Start(ref element) | Event::Empty(ref element)
                if element.name().as_ref() == "w:tbl" =>
            {
                let table = table::parse_table(scanner, context, element_empty)?;
                if let Some(VmlFrame::Shape(shape)) = frames.last_mut() {
                    shape.blocks.push(crate::document::Block::Table(table));
                }
            }
            Event::End(_) if scanner.depth < content_depth => break,
            Event::Start(ref element) => {
                context.note_skipped(element.name().as_ref());
                scanner.skip_content(false)?;
            }
            Event::Empty(ref element) => {
                context.note_skipped(element.name().as_ref());
            }
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(())
}

/// Emit one closed shape frame (L-VMLRECT): a shape with textbox
/// content is a `RunContent::Textbox` (the T22f law, now for every
/// typed shape and every group member); a shape without textbox
/// content but with a resolvable `v:imagedata` and style dimensions
/// is an inline image (the L-HFPICT law - the same law the inline
/// `wp:drawing` follows, T19/T28d HF-L4). Returns whether anything
/// emitted: the pict-level honest reason reads it. G3 (law
/// L-GROUP-IMG): `suppress_images` darkens the image branch - the
/// fallback of a group couple keeps serving its textboxes (the
/// causa-3c twin geometry) while its `v:imagedata` members render
/// nothing (LibreOffice renders only the Choice's pic).
fn finish_shape(
    mut shape: ShapeFrame,
    run: &mut Run,
    context: &ParseContext,
    suppress_images: bool,
    top_level: bool,
) -> bool {
    if shape.text_path
        && let Some(art) = shape.word_art
        && !art.paragraphs.is_empty()
    {
        run.content.push(RunContent::WordArt(art));
        return true;
    }
    let has_text = !shape.blocks.is_empty() || !shape.paragraphs.is_empty();
    if shape.in_line
        && has_text
        && !shape.text_path
        && shape.position.width_tw > 0
        && shape.position.height_tw > 0
    {
        // It keeps 9 pt on each side, like a VML picture.
        let (side, none) = (Emu::new(114_300), Emu::new(0));
        shape.position.inline = true;
        shape.position.effect_extent = [side, none, side, none];
    }
    // L-PICT round 6 (law L-PICT-FRAME): a plain frame (no content,
    // painted) is an outline - the golden draws it as a path. L-VML-FILL:
    // a top-level filled frame paints its box even without a stroke (the
    // barra gialla); a group member keeps its pinned silence.
    if !shape.blocks.is_empty()
        || !shape.paragraphs.is_empty()
        || shape.stroke.is_some()
        || (top_level && shape.fill.is_some() && !shape.text_path)
    {
        run.content.push(RunContent::Textbox(Textbox {
            paragraphs: shape.paragraphs,
            blocks: shape.blocks,
            position: shape.position,
            fill: shape.fill,
            stroke: shape.stroke,
            stroke_width_tw: shape.stroke_width_tw,
            prst_geom: None,
        }));
        return true;
    }
    if suppress_images {
        return false;
    }
    if let Some(rid) = shape.image_rid
        && shape.position.width_tw > 0
        && shape.position.height_tw > 0
        && let Some(relationship) = context.relationship(&rid)
    {
        // L-VMLAFTER (R-30): the picture stands on the `w:after` its
        // paragraph declares; a member of a group does not. The box grows
        // downwards and the negative crop keeps the picture at its top.
        let space_tw = if top_level { context.space_after_tw } else { 0 };
        let height_tw = i64::from(shape.position.height_tw);
        let below = i64::from(space_tw) * 100_000 / height_tw;
        run.content.push(RunContent::Image(ImageRef {
            part: relationship.target.clone(),
            dimensions: Dimensions {
                width: Emu::new(i64::from(shape.position.width_tw) * 635),
                height: Emu::new((height_tw + i64::from(space_tw)) * 635),
            },
            wrap: WrapKind::Inline,
            // VML carries no wrap distances: the reference default
            // (114300 EMU = 9 pt per side, the T31q-A2 law).
            dist_left: Emu::new(114_300),
            dist_right: Emu::new(114_300),
            // VML `v:imagedata` has no srcRect vocabulary (its own
            // crop attribute stays out of perimeter, zero measured
            // instances on the carriers).
            src_rect: (space_tw > 0).then(|| SrcRect {
                bottom: i32::try_from(-below).unwrap_or(i32::MIN / 2),
                ..SrcRect::default()
            }),
            group_member: !top_level,
        }));
        return true;
    }
    false
}

/// The DrawingML half of one `mc:AlternateContent` (N2-5, law
/// L-WPS1, `TMP\docx-new2\verbale-n2-5.md`): the `wps` choice
/// modern Word writes for its textboxes. The anchor geometry maps
/// straight - `wp:extent` and `wp:posOffset` are EMU (twips = EMU /
/// 635), `relativeFrom` picks the origin (paragraph anchors the
/// text origin) - and the `w:txbxContent` paragraphs parse exactly
/// like the VML ones (T22f). Stage B (law L-WPS3): the wrap
/// element and the `wp:anchor` distances parse as DATA - the image
/// law L-HFANCHOR mirror, the consumers decide.
struct WpsChoice {
    position: TextboxPosition,
    paragraphs: Vec<Paragraph>,
    /// The content blocks in document order (G3, law L-TXBX-TBL):
    /// paragraphs and tables, the VML half's mirror.
    blocks: Vec<crate::document::Block>,
    /// The `wps:spPr` background fill (G3, lotto 32, law INLINE-WPS):
    /// the `a:solidFill` color of the inline shape - `None` when
    /// absent or `a:noFill`. Wired for the inline shapes only (the
    /// anchored twin keeps its pre-law shape, the measured law's
    /// scope).
    fill: Option<Color>,
    /// The `a:ln` stroke color of the inline shape (`None` without an
    /// `a:ln` or without a readable color).
    stroke: Option<Color>,
    /// The `a:ln/@w` stroke width in twips (EMU / 635).
    stroke_width_tw: i32,
    /// The `a:prstGeom/@prst` preset (G3 lotto 33, law
    /// L-ANCSHAPE-CELL): `None` when absent.
    prst_geom: Option<String>,
    /// The `a:gd name="adj"` of a roundRect preset (L-ROUNDRECT-INSET).
    round_adj: Option<u32>,
    /// The `a:headEnd` and the `a:tailEnd` of the line (L-LINEEND).
    line_start: Option<LineEnd>,
    line_end: Option<LineEnd>,
    /// The outline of a textless, unrotated block arrow that floats
    /// free of the text (L-BLOCKARROW).
    block_arrow: Option<Vec<(f64, f64)>>,
    /// The `a:xfrm/@flipH` and `@flipV` of the shape.
    flip_h: bool,
    flip_v: bool,
    /// Whether the `a:ln` colour was explicit (a parsed
    /// `a:solidFill`) or the black Word default (G3 law
    /// L-CONNECTOR-INK: under an lnRef the default defers to the
    /// theme reference).
    stroke_explicit: bool,
    /// The `wps:style/a:lnRef/a:schemeClr/@val` scheme name (G3 law
    /// L-CONNECTOR-INK): `None` without the style block or the
    /// reference (the explicit `a:ln` paint keeps winning).
    style_scheme: Option<String>,
    /// The `wps:style/a:lnRef/@idx` (L-LINEEND).
    style_line: Option<u32>,
    /// The `wps:style/a:effectRef/@idx` and the shape's own shadow
    /// (L-SHADOW).
    style_effect: Option<u32>,
    shadow: Option<Shadow>,
    /// The fill is a gradient, a pattern or a picture, which do not draw.
    fill_unread: bool,
    /// Whether the Choice can SERVE a shape alone (G3 lotto 33): the
    /// historical condition - a txbxContent, a wrap or the inline
    /// form. The Choice data now collects REGARDLESS (a painted
    /// shape with no textbox still stamps its paint and preset on
    /// the winning fallback twin - the L5-230 arrows keep their
    /// typed reason), but only a served choice becomes a Textbox on
    /// the no-fallback path.
    served: bool,
    /// A `wpg:wgp` in the line: the choice only keeps its room.
    inline_group: bool,
}

/// The outline of a block arrow in its box (L-BLOCKARROW, R-29): the
/// shaft is `adj1` of the box across the arrow, the head `adj2` of the
/// short side along it. `None` for any other preset.
fn block_arrow(
    preset: &str,
    [shaft, head]: [f64; 2],
    (width, height): (f64, f64),
    (flip_h, flip_v): (bool, bool),
) -> Option<Vec<(f64, f64)>> {
    let (upright, backward, heads) = match preset {
        "downArrow" => (true, false, 1.0),
        "upArrow" => (true, true, 1.0),
        "rightArrow" => (false, false, 1.0),
        "leftArrow" => (false, true, 1.0),
        "upDownArrow" => (true, false, 2.0),
        "leftRightArrow" => (false, false, 2.0),
        _ => return None,
    };
    let (across, along) = if upright {
        (width, height)
    } else {
        (height, width)
    };
    let edge = across * (1.0 - shaft.clamp(0.0, 100_000.0) / 100_000.0) / 2.0;
    let head = (width.min(height) * head / 100_000.0).clamp(0.0, along / heads);
    let neck = along - head;
    let tail = if heads > 1.0 { head } else { 0.0 };
    let mut outline = vec![
        (0.0, neck),
        (edge, neck),
        (edge, tail),
        (across - edge, tail),
        (across - edge, neck),
        (across, neck),
        (across / 2.0, along),
    ];
    if heads > 1.0 {
        outline.splice(3..3, [(0.0, head), (across / 2.0, 0.0), (across, head)]);
    }
    let place = |(side, ahead): (f64, f64)| {
        let ahead = if backward { along - ahead } else { ahead };
        let (x, y) = if upright {
            (side, ahead)
        } else {
            (ahead, side)
        };
        (
            if flip_h { width - x } else { x },
            if flip_v { height - y } else { y },
        )
    };
    Some(outline.into_iter().map(place).collect())
}

/// The `a:ln/@cap` of a dashed line (law L-DASH, R-29).
pub(super) fn line_cap(raw: Option<&str>) -> LineCap {
    match raw {
        Some("rnd") => LineCap::Round,
        Some("sq") => LineCap::Square,
        _ => LineCap::Flat,
    }
}

/// The pattern of an `a:custDash` (law L-DASH, R-29).
fn parse_custom_dash(
    scanner: &mut Scanner<'_>,
    empty: bool,
    cap: LineCap,
) -> Result<Option<LineDash>, ModelError> {
    let mut pairs = Vec::new();
    if empty {
        return Ok(None);
    }
    let depth = scanner.depth;
    loop {
        match scanner.next()? {
            Event::Start(ref element) | Event::Empty(ref element)
                if element.name().as_ref() == "a:ds" =>
            {
                let ink = scanner.attribute_u32(element, "d")?.unwrap_or(0);
                pairs.push((ink, scanner.attribute_u32(element, "sp")?.unwrap_or(0)));
            }
            Event::End(_) if scanner.depth < depth => return Ok(LineDash::custom(&pairs, cap)),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `a:headEnd` or `a:tailEnd` (L-LINEEND). `none` and the open
/// `arrow`, which no document of the corpus carries, answer `None`.
fn read_line_end(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
) -> Result<Option<LineEnd>, ModelError> {
    let shape = match scanner.attribute(element, "type")?.as_deref() {
        Some("triangle") => LineEndShape::Triangle,
        Some("stealth") => LineEndShape::Stealth,
        Some("diamond") => LineEndShape::Diamond,
        Some("oval") => LineEndShape::Oval,
        _ => return Ok(None),
    };
    let size = |name: &str| -> Result<LineEndSize, ModelError> {
        Ok(match scanner.attribute(element, name)?.as_deref() {
            Some("sm") => LineEndSize::Small,
            Some("lg") => LineEndSize::Large,
            _ => LineEndSize::Medium,
        })
    };
    Ok(Some(LineEnd {
        shape,
        width: size("w")?,
        length: size("len")?,
    }))
}

/// Read the text content of one element (the `wp:posOffset` body).
fn wps_element_text(scanner: &mut Scanner<'_>, closing: &str) -> Result<String, ModelError> {
    let mut text = String::new();
    loop {
        let event = scanner.next()?;
        match event {
            Event::Text(content) => {
                text.push_str(&content.xml_content(scanner.xml_version()));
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

/// Parse the content of one `mc:Choice` (already opened): the
/// anchor events keep coming and the notable names are matched at
/// any depth - the closing tags of the wrappers fall through.
/// G3 (law L-GROUP-IMG): the `wpg` group choice feeds a second
/// collector - the pics nested in `wpg:wgp` become anchored images
/// carrying the group transform (they travel in `group_images`,
/// the textbox accumulator stays the wps law's own).
/// G3 (lotto 26, law L-INK-DRAWING, verbale
/// `TMP\g3\wt-inkdrawing\`): a Choice whose graphicData is the
/// wordprocessingInk content part flags `ink` - the caller skips
/// the wrapper's VML fallback (dead markup: the reference renders
/// the Choice's ink strokes, a tiny anchored figure with ZERO flow
/// consumption at any extent - the probes A/C measured dy +0.00 -
/// while our old fallback path parsed the `v:imagedata` EMF twin
/// as an INLINE image whose failed interning consumed a phantom
/// pilcrow line, +14.85 pt on the L4-124 carrier).
fn parse_wps_choice(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    choice: &mut Option<WpsChoice>,
    group_images: &mut Vec<ImageRef>,
    group_textboxes: &mut Vec<Textbox>,
    group_lines: &mut Vec<WpgLine>,
    ink: &mut bool,
) -> Result<(), ModelError> {
    let depth = scanner.depth;
    let mut position = TextboxPosition {
        inset_left_tw: 144,
        inset_top_tw: 72,
        inset_right_tw: 144,
        inset_bottom_tw: 72,
        ..Default::default()
    };
    let mut paragraphs: Vec<Paragraph> = Vec::new();
    // G3 (law L-TXBX-TBL): the blocks composition view, the VML
    // half's mirror.
    let mut blocks: Vec<crate::document::Block> = Vec::new();
    let mut wrap = AnchorWrap::None;
    let mut seen_shape = false;
    // G3 (law L-GROUP-IMG): the anchor data the group transform
    // needs - the RAW posOffset EMU per axis (the textbox
    // accumulator truncates to twips, the transform computes in
    // EMU), the raw `relativeFrom` keywords (the image channel's
    // own `Column` origin would not survive the textbox enum), and
    // the anchor flags the image channel reads.
    let mut group_anchor = GroupAnchor::default();
    let mut in_anchor = false;
    // G3 (lotto 32, law INLINE-WPS): the `wp:inline` wrapper was seen
    // - the shape is an as-character object. The flag gates every
    // new parse branch below so the ANCHORED choice path stays
    // byte-identical (the park carries 3022 anchored choices whose
    // bodyPr insets and spPr paint never fed the vocabulary).
    let mut saw_wp_inline = false;
    let mut inline_group = false;
    // The wordprocessingShape payload was seen (an AC-wrapped inline
    // IMAGE carries `wp:inline` without `wps:wsp` - the fallback twin
    // must keep winning there).
    let mut saw_wps_shape = false;
    // The `wps:spPr` paint of the shape (G3, lotto 32): the fill, the
    // stroke color and the stroke width.
    let mut fill: Option<Color> = None;
    let mut stroke: Option<Color> = None;
    let mut stroke_width_tw: i32 = 0;
    // The `a:prstGeom/@prst` of the shape (G3 lotto 33).
    let mut prst_geom: Option<String> = None;
    let mut round_adj: Option<u32> = None;
    // The `adj1` and `adj2` guides of a block arrow (L-BLOCKARROW).
    let mut arrow_adj = [50_000.0; 2];
    // The `a:ln/a:tailEnd` triangle of the shape (L-CONNECTOR-MAP2).
    let mut line_start: Option<LineEnd> = None;
    let mut line_end: Option<LineEnd> = None;
    let mut line_dash: Option<LineDash> = None;
    let mut flip_h = false;
    let mut flip_v = false;
    let mut style_line: Option<u32> = None;
    let mut style_effect: Option<u32> = None;
    let mut shadow: Option<Shadow> = None;
    // Whether the `a:ln` colour was EXPLICIT (a parsed `a:solidFill`
    // child) or the black Word default the bare element carries (G3
    // law L-CONNECTOR-INK: under an lnRef the default never reaches
    // the vocabulary - the theme reference owns the paint).
    let mut stroke_explicit = false;
    // L-THEMEINK (R-29): what the `wps:spPr` says of the fill and of the
    // line, and what the `wps:style` refers to.
    let mut fill_declared = false;
    let mut fill_unread = false;
    let mut stroke_removed = false;
    let mut line_color: Option<Color> = None;
    let mut style_fill: Option<(u32, Color)> = None;
    // The `wps:style/a:lnRef/a:schemeClr/@val` scheme name (G3 law
    // L-CONNECTOR-INK): the theme reference the bare `a:ln` hangs
    // its paint on.
    let mut style_scheme: Option<String> = None;
    // The `a:xfrm/@rot` of the shape, verbatim.
    let mut rotation_60000: i64 = 0;
    // Which position axis the next `wp:posOffset` belongs to (false
    // = H, true = V): the position element sets it, the offset
    // consumes it.
    let mut axis: Option<bool> = None;
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                match element.name().as_ref() {
                    "wp:extent" => {
                        let cx: i64 = scanner
                            .attribute(element, "cx")?
                            .and_then(|raw| raw.parse().ok())
                            .unwrap_or(0);
                        let cy: i64 = scanner
                            .attribute(element, "cy")?
                            .and_then(|raw| raw.parse().ok())
                            .unwrap_or(0);
                        position.width_tw = (cx / 635) as i32;
                        position.height_tw = (cy / 635) as i32;
                        scanner.skip_content(element_empty)?;
                    }
                    "wp:positionH" => {
                        let raw = scanner.attribute(element, "relativeFrom")?;
                        position.h_relative = wps_relative(&raw);
                        group_anchor.relative_h = raw;
                        axis = Some(false);
                        // The posOffset child flows as its own event.
                        if element_empty {
                            axis = None;
                        }
                    }
                    "wp:positionV" => {
                        let raw = scanner.attribute(element, "relativeFrom")?;
                        position.v_relative = wps_relative(&raw);
                        group_anchor.relative_v = raw;
                        axis = Some(true);
                        if element_empty {
                            axis = None;
                        }
                    }
                    "wp:posOffset" => {
                        let text = wps_element_text(scanner, "wp:posOffset")?;
                        let emu: i64 = text.trim().parse().unwrap_or(0);
                        if axis == Some(true) {
                            position.top_tw = (emu / 635) as i32;
                            group_anchor.offset_v = emu;
                        } else {
                            position.left_tw = (emu / 635) as i32;
                            group_anchor.offset_h = emu;
                        }
                        axis = None;
                    }
                    "wp:align" => {
                        // The axis alternative to posOffset: the
                        // alignment keyword (left/center/right/...),
                        // consumed by the axis the last position
                        // element opened.
                        let text = wps_element_text(scanner, "wp:align")?;
                        let keyword = text.trim().to_string();
                        if axis == Some(true) {
                            position.v_align = Some(keyword);
                        } else {
                            position.h_align = Some(keyword);
                        }
                        axis = None;
                    }
                    "wp:wrapSquare" => {
                        // The image law twin (L-W1): bothSides or
                        // absent is the square; any other wrapText
                        // stays outside the vocabulary.
                        wrap = match scanner.attribute(element, "wrapText")?.as_deref() {
                            Some("bothSides") | None => AnchorWrap::Square,
                            Some(_) => AnchorWrap::Other("wp:wrapSquare".to_string()),
                        };
                        scanner.skip_content(element_empty)?;
                    }
                    "wp:wrapTopAndBottom" => {
                        wrap = AnchorWrap::TopAndBottom;
                        scanner.skip_content(element_empty)?;
                    }
                    "wp:wrapTight" => {
                        // The polygon child (if any) flows as its
                        // own event below and upgrades the wrap -
                        // the tight itself stays transparent.
                        wrap = AnchorWrap::Tight { polygon: false };
                    }
                    "wp:wrapPolygon" => {
                        if wrap == (AnchorWrap::Tight { polygon: false }) {
                            wrap = AnchorWrap::Tight { polygon: true };
                        }
                        scanner.skip_content(element_empty)?;
                    }
                    "wp:wrapThrough" => {
                        wrap = AnchorWrap::Other("wp:wrapThrough".to_string());
                        scanner.skip_content(element_empty)?;
                    }
                    "wp:wrapNone" => {
                        scanner.skip_content(element_empty)?;
                    }
                    "wp:effectExtent" => {
                        // L-BOXEFFECT (R-29): absent or broken = 0.
                        for (side, name) in ["l", "t", "r", "b"].into_iter().enumerate() {
                            position.effect_extent[side] = Emu::new(
                                scanner
                                    .attribute(element, name)?
                                    .and_then(|raw| raw.parse::<i32>().ok())
                                    .map_or(0, i64::from),
                            );
                        }
                        scanner.skip_content(element_empty)?;
                    }
                    "wp:docPr" => scanner.skip_content(element_empty)?,
                    // The wrapper elements stay transparent: their
                    // children (the anchor, the shape) flow as their
                    // own events.
                    "w:drawing" | "wps:wsp" | "wps:txbx" => {}
                    // G3 (law L-GROUP-IMG): the graphic wrapper is
                    // transparent so its `a:graphicData` reaches the
                    // dispatch below - a non-wpg graphicData keeps
                    // the generic skip (the wps shapes inside stay
                    // swallowed whole, the measured law).
                    "a:graphic" => {}
                    "a:graphicData" => {
                        let uri = scanner.attribute(element, "uri")?;
                        inline_group |= saw_wp_inline
                            && uri.as_deref()
                                == Some(
                                    "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup",
                                );
                        if !element_empty
                            && in_anchor
                            && uri.as_deref()
                                == Some(
                                    "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup",
                                )
                        {
                            collect_wpg_group(
                                scanner,
                                context,
                                group_images,
                                group_textboxes,
                                group_lines,
                                &group_anchor,
                            )?;
                        } else if uri.as_deref()
                            == Some(
                                "http://schemas.microsoft.com/office/word/2010/wordprocessingInk",
                            )
                        {
                            // G3 (lotto 26, law L-INK-DRAWING): the
                            // ink annotation's content part - the
                            // flag rides to the wrapper, which skips
                            // the dead VML fallback and keeps the
                            // honest reason (the strokes are not in
                            // the vocabulary).
                            *ink = true;
                            scanner.skip_content(element_empty)?;
                        } else if uri.as_deref()
                            == Some(
                                "http://schemas.microsoft.com/office/word/2010/wordprocessingShape",
                            )
                        {
                            // G3 (lotto 32, law INLINE-WPS): the
                            // wordprocessingShape payload marks the
                            // wps shape - with `wp:inline` above it
                            // the choice serves the inline line-box
                            // (an AC-wrapped inline IMAGE carries no
                            // wps and keeps the fallback law).
                            saw_wps_shape = true;
                            // L-WPSTXBX (G3): the wordprocessingShape
                            // payload stays TRANSPARENT - the real
                            // Word structure wraps the `wps:wsp` in
                            // `a:graphic`/`a:graphicData`, and the
                            // generic skip swallowed the whole shape
                            // with its `w:txbxContent` (the IHM OGL
                            // box: a wrapping Choice wins over the
                            // fallback and served ZERO paragraphs).
                            // The children flow as their own events;
                            // an empty element carries none.
                        } else {
                            context.note_skipped("a:graphicData");
                            scanner.skip_content(element_empty)?;
                        }
                    }
                    "wp:anchor" => {
                        // N2-1 law L-W1: the four wrap distances,
                        // EMU verbatim (absent = 0, the ECMA
                        // default). The anchor stays transparent -
                        // its children flow as their own events.
                        position.outside_cell = !vml_on_off(
                            scanner.attribute(element, "layoutInCell")?.as_deref(),
                            true,
                        );
                        // L-ZORDER (R-17): the stacking height, below
                        // zero when the shape lies behind the text.
                        let height = scanner
                            .attribute(element, "relativeHeight")?
                            .and_then(|raw| raw.parse::<u32>().ok())
                            .map_or(0, |raw| i32::try_from(raw).unwrap_or(i32::MAX));
                        let behind = scanner
                            .attribute(element, "behindDoc")?
                            .is_some_and(|raw| raw == "1" || raw == "true");
                        position.z_index = if behind {
                            (height - i32::MAX).min(-1)
                        } else {
                            height
                        };
                        position.dist_top = Emu::new(
                            scanner
                                .attribute(element, "distT")?
                                .and_then(|raw| raw.parse().ok())
                                .unwrap_or(0),
                        );
                        position.dist_bottom = Emu::new(
                            scanner
                                .attribute(element, "distB")?
                                .and_then(|raw| raw.parse().ok())
                                .unwrap_or(0),
                        );
                        position.dist_left = Emu::new(
                            scanner
                                .attribute(element, "distL")?
                                .and_then(|raw| raw.parse().ok())
                                .unwrap_or(0),
                        );
                        position.dist_right = Emu::new(
                            scanner
                                .attribute(element, "distR")?
                                .and_then(|raw| raw.parse().ok())
                                .unwrap_or(0),
                        );
                        group_anchor.dist_top = position.dist_top;
                        group_anchor.dist_bottom = position.dist_bottom;
                        group_anchor.dist_left = position.dist_left;
                        group_anchor.dist_right = position.dist_right;
                        // G3 (law L-GROUP-IMG): the flags the image
                        // channel reads on every `wp:anchor`.
                        if let Some(v) = scanner.attribute(element, "behindDoc")? {
                            group_anchor.behind_doc = v.parse::<i32>().unwrap_or(0) != 0;
                        }
                        if let Some(v) = scanner.attribute(element, "allowOverlap")? {
                            group_anchor.allow_overlap = v.parse::<i32>().unwrap_or(0) != 0;
                        }
                        in_anchor = true;
                    }
                    // G3 (lotto 32, law INLINE-WPS): the inline
                    // wrapper - the shape is an as-character object
                    // (the Tekstvak 1 family: 18 instances on 10 G3
                    // carriers, every one with a VML fallback twin).
                    // The wrapper stays transparent: its children
                    // (the extent, the shape) flow as their own
                    // events. It PRECEDES the shape by schema, so the
                    // flag arms the bodyPr/spPr branches below.
                    "wp:inline" => {
                        saw_wp_inline = true;
                    }
                    // G3 (lotto 32, law INLINE-WPS): the content
                    // insets of the inline shape - EMU verbatim, the
                    // Word defaults (144/72 tw) when the attribute is
                    // absent. The ANCHORED choice keeps today's
                    // default-inset shape (the branch falls through
                    // to the generic skip): the park's 3022 anchored
                    // choices never fed their bodyPr to the
                    // vocabulary and their carriers are not this
                    // law's scope.
                    "wps:bodyPr" if saw_wp_inline => {
                        if let Some(raw) = scanner.attribute(element, "lIns")? {
                            position.inset_left_tw =
                                (raw.parse::<i64>().unwrap_or(91_440) / 635) as i32;
                        }
                        if let Some(raw) = scanner.attribute(element, "tIns")? {
                            position.inset_top_tw =
                                (raw.parse::<i64>().unwrap_or(45_720) / 635) as i32;
                        }
                        if let Some(raw) = scanner.attribute(element, "rIns")? {
                            position.inset_right_tw =
                                (raw.parse::<i64>().unwrap_or(91_440) / 635) as i32;
                        }
                        if let Some(raw) = scanner.attribute(element, "bIns")? {
                            position.inset_bottom_tw =
                                (raw.parse::<i64>().unwrap_or(45_720) / 635) as i32;
                        }
                        // L-BOXANCHOR: a box that fits its text has no
                        // room to share out.
                        let anchor = scanner.attribute(element, "anchor")?;
                        let (fits_text, _) = body_children(scanner, element_empty)?;
                        if !fits_text {
                            position.text_bottom_anchored = anchor.as_deref() == Some("b");
                            position.text_middle_anchored = anchor.as_deref() == Some("ctr");
                        }
                    }
                    // L-WPS-BOTTOM: the ANCHORED shape's bodyPr keeps its
                    // vertical insets and the bottom anchor (`anchor="b"`);
                    // the horizontal insets and the rest stay on today's
                    // default-inset shape.
                    "wps:bodyPr" if saw_wps_shape => {
                        if let Some(raw) = scanner.attribute(element, "lIns")? {
                            let twips = (raw.parse::<i64>().unwrap_or(91_440) / 635) as i32;
                            position.inset_left_tw = twips;
                            position.inset_left_declared = Some(twips);
                        }
                        if let Some(raw) = scanner.attribute(element, "rIns")? {
                            let twips = (raw.parse::<i64>().unwrap_or(91_440) / 635) as i32;
                            position.inset_right_tw = twips;
                            position.inset_right_declared = Some(twips);
                        }
                        if let Some(raw) = scanner.attribute(element, "tIns")? {
                            position.inset_top_tw =
                                (raw.parse::<i64>().unwrap_or(45_720) / 635) as i32;
                        }
                        if let Some(raw) = scanner.attribute(element, "bIns")? {
                            position.inset_bottom_tw =
                                (raw.parse::<i64>().unwrap_or(45_720) / 635) as i32;
                        }
                        let anchor = scanner.attribute(element, "anchor")?;
                        // L-BOXANCHOR: a box that fits its text has no
                        // room to share out.
                        position.no_wrap =
                            scanner.attribute(element, "wrap")?.as_deref() == Some("none");
                        (position.fits_text, position.text_warp) =
                            body_children(scanner, element_empty)?;
                        if !position.fits_text {
                            position.text_bottom_anchored = anchor.as_deref() == Some("b");
                            position.text_middle_anchored = anchor.as_deref() == Some("ctr");
                        }
                    }
                    // G3 (lotto 32, law INLINE-WPS; lotto 33, law
                    // L-ANCSHAPE-CELL extends it past the inline
                    // twin): the shape properties parse for EVERY
                    // wps choice - the rotation (`a:xfrm/@rot`
                    // verbatim, consumed by the inline line-box
                    // only), the background fill, the border stroke
                    // and the preset geometry. The ANCHORED
                    // choices' paint stays inert on the no-fallback
                    // path (the pre-law scope of INLINE-WPS) but
                    // feeds the wrapper's paint stamp when the VML
                    // fallback wins (the L5-199 carriers: the
                    // fallback twin carries NO paint while the
                    // golden draws the Choice's white fill and 0.75
                    // pt stroke - the twin is a stale geometry copy,
                    // the Choice owns the paint).
                    "wps:spPr" => {
                        if element_empty {
                            continue;
                        }
                        let sp_depth = scanner.depth;
                        loop {
                            let event = scanner.next()?;
                            let inner_empty = matches!(event, Event::Empty(_));
                            match event {
                                Event::Start(ref element) | Event::Empty(ref element) => {
                                    match element.name().as_ref() {
                                        "a:xfrm" => {
                                            if let Some(raw) = scanner.attribute(element, "rot")? {
                                                rotation_60000 = raw.parse::<i64>().unwrap_or(0);
                                            }
                                            let on = |raw: Option<String>| {
                                                matches!(raw.as_deref(), Some("1" | "true"))
                                            };
                                            flip_h = on(scanner.attribute(element, "flipH")?);
                                            flip_v = on(scanner.attribute(element, "flipV")?);
                                        }
                                        // G3 (lotto 33, law L-ANCSHAPE-CELL):
                                        // the preset geometry, verbatim
                                        // (`rect` places in-cell, every
                                        // other preset keeps the honest
                                        // reason - the L5-230 arrows).
                                        "a:prstGeom" => {
                                            prst_geom = scanner.attribute(element, "prst")?;
                                        }
                                        // The guide list stays transparent: its
                                        // `a:gd` children carry the corner adj.
                                        "a:avLst" => {}
                                        "a:gd" => {
                                            let guide = scanner
                                                .attribute(element, "fmla")?
                                                .as_deref()
                                                .and_then(|f| f.strip_prefix("val "))
                                                .and_then(|v| v.trim().parse::<u32>().ok());
                                            match scanner.attribute(element, "name")?.as_deref() {
                                                Some("adj") => round_adj = guide,
                                                Some("adj1") => {
                                                    arrow_adj[0] =
                                                        guide.map_or(50_000.0, f64::from);
                                                }
                                                Some("adj2") => {
                                                    arrow_adj[1] =
                                                        guide.map_or(50_000.0, f64::from);
                                                }
                                                _ => {}
                                            }
                                        }
                                        // The shape fill: `lt1` is
                                        // white (the Tekstvak
                                        // family), `srgbClr` the hex
                                        // form; every other color
                                        // vocabulary stays
                                        // un-painted (a declared
                                        // approximation, zero
                                        // instances in the census).
                                        "a:solidFill" => {
                                            fill_declared = true;
                                            fill = parse_wps_solid_fill(
                                                scanner,
                                                &context.theme,
                                                inner_empty,
                                            )?;
                                        }
                                        "a:gradFill" | "a:pattFill" | "a:blipFill" => {
                                            fill_declared = true;
                                            fill_unread = true;
                                            context.note_skipped(element.name().as_ref());
                                            scanner.skip_content(inner_empty)?;
                                        }
                                        "a:noFill" => {
                                            fill_declared = true;
                                            fill = None;
                                            scanner.skip_content(inner_empty)?;
                                        }
                                        // The border: `@w` is the
                                        // EMU width, the child fill
                                        // its color (black without
                                        // one - the Word default
                                        // the golden Tekstvak
                                        // draws).
                                        "a:ln" => {
                                            stroke_width_tw = scanner
                                                .attribute(element, "w")?
                                                .and_then(|raw| raw.parse::<i64>().ok())
                                                .map(|emu| (emu / 635) as i32)
                                                .unwrap_or(0);
                                            let cap = line_cap(
                                                scanner.attribute(element, "cap")?.as_deref(),
                                            );
                                            stroke = Some(Color { r: 0, g: 0, b: 0 });
                                            if !inner_empty {
                                                let ln_depth = scanner.depth;
                                                loop {
                                                    let event = scanner.next()?;
                                                    let ln_empty = matches!(event, Event::Empty(_));
                                                    match event {
                                                        Event::Start(ref element)
                                                        | Event::Empty(ref element) => {
                                                            match element.name().as_ref() {
                                                                "a:solidFill" => {
                                                                    if let Some(color) =
                                                                        parse_wps_solid_fill(
                                                                            scanner,
                                                                            &context.theme,
                                                                            ln_empty,
                                                                        )?
                                                                    {
                                                                        stroke = Some(color);
                                                                        stroke_explicit = true;
                                                                    }
                                                                }
                                                                // An explicit
                                                                // `a:noFill` kills the
                                                                // border (the L5-177
                                                                // carriers: the golden
                                                                // draws no stroke, the
                                                                // black default would
                                                                // paint phantom rects).
                                                                "a:noFill" => {
                                                                    stroke = None;
                                                                    stroke_removed = true;
                                                                    scanner
                                                                        .skip_content(ln_empty)?;
                                                                }
                                                                "a:prstDash" => {
                                                                    line_dash = scanner
                                                                        .attribute(element, "val")?
                                                                        .and_then(|name| {
                                                                            LineDash::preset(
                                                                                &name, cap,
                                                                            )
                                                                        });
                                                                    scanner
                                                                        .skip_content(ln_empty)?;
                                                                }
                                                                "a:custDash" => {
                                                                    line_dash = parse_custom_dash(
                                                                        scanner, ln_empty, cap,
                                                                    )?;
                                                                }
                                                                "a:headEnd" => {
                                                                    line_start = read_line_end(
                                                                        scanner, element,
                                                                    )?;
                                                                    scanner
                                                                        .skip_content(ln_empty)?;
                                                                }
                                                                "a:tailEnd" => {
                                                                    line_end = read_line_end(
                                                                        scanner, element,
                                                                    )?;
                                                                    scanner
                                                                        .skip_content(ln_empty)?;
                                                                }
                                                                name => {
                                                                    context.note_skipped(name);
                                                                    scanner
                                                                        .skip_content(ln_empty)?;
                                                                }
                                                            }
                                                        }
                                                        Event::End(_)
                                                            if scanner.depth < ln_depth =>
                                                        {
                                                            break;
                                                        }
                                                        Event::Eof => {
                                                            return Err(scanner.xml_error());
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                        "a:effectLst" => {
                                            shadow = parse_outer_shadow(scanner, inner_empty)?;
                                            if shadow.is_none() && !inner_empty {
                                                context.note_skipped("a:effectLst");
                                            }
                                        }
                                        name => {
                                            context.note_skipped(name);
                                            scanner.skip_content(inner_empty)?;
                                        }
                                    }
                                }
                                Event::End(_) if scanner.depth < sp_depth => break,
                                Event::Eof => return Err(scanner.xml_error()),
                                _ => {}
                            }
                        }
                    }
                    // G3 (law L-CONNECTOR-INK): the `wps:style` theme
                    // references - the paint source of the REAL
                    // connectors' BARE `a:ln` (10/10 of L5-201: lnRef
                    // idx="2" schemeClr="accent1", the theme's
                    // accent1). Only the scheme NAME of the line
                    // reference is captured - the theme resolves the
                    // name downstream; the fill/effect/font references
                    // walk through untouched.
                    "wps:style" => {
                        if !element_empty {
                            let style_depth = scanner.depth;
                            loop {
                                let event = scanner.next()?;
                                let ref_empty = matches!(event, Event::Empty(_));
                                match event {
                                    Event::Start(ref element) | Event::Empty(ref element) => {
                                        if element.name().as_ref() == "a:lnRef" && !ref_empty {
                                            style_line = scanner
                                                .attribute(element, "idx")?
                                                .and_then(|idx| idx.trim().parse().ok());
                                            let (name, color) =
                                                parse_style_color(scanner, &context.theme)?;
                                            style_scheme = name;
                                            line_color = color;
                                        } else if element.name().as_ref() == "a:fillRef"
                                            && !ref_empty
                                        {
                                            let index = scanner
                                                .attribute(element, "idx")?
                                                .and_then(|idx| idx.trim().parse().ok());
                                            let (_, color) =
                                                parse_style_color(scanner, &context.theme)?;
                                            style_fill = index.zip(color);
                                        } else {
                                            if element.name().as_ref() == "a:effectRef" {
                                                style_effect = scanner
                                                    .attribute(element, "idx")?
                                                    .and_then(|idx| idx.trim().parse().ok());
                                            }
                                            scanner.skip_content(ref_empty)?;
                                        }
                                    }
                                    Event::End(_) if scanner.depth < style_depth => break,
                                    Event::Eof => return Err(scanner.xml_error()),
                                    _ => {}
                                }
                            }
                        }
                    }
                    "w:txbxContent" => {
                        // The content paragraphs parse exactly like
                        // the VML ones (T22f): the bespoke parser
                        // dropped every direct prop.
                        let content_depth = scanner.depth;
                        loop {
                            let event = scanner.next()?;
                            let element_empty = matches!(event, Event::Empty(_));
                            match event {
                                Event::Start(ref element) | Event::Empty(ref element)
                                    if element.name().as_ref() == "w:p" =>
                                {
                                    let (paragraph, _) =
                                        parse_paragraph(scanner, context, element_empty)?;
                                    paragraphs.push(paragraph.clone());
                                    blocks.push(crate::document::Block::Paragraph(paragraph));
                                }
                                // G3 (law L-TXBX-TBL): the table walker
                                // of the body, the VML half's mirror.
                                Event::Start(ref element) | Event::Empty(ref element)
                                    if element.name().as_ref() == "w:tbl" =>
                                {
                                    let table =
                                        table::parse_table(scanner, context, element_empty)?;
                                    blocks.push(crate::document::Block::Table(table));
                                }
                                Event::End(_) if scanner.depth < content_depth => break,
                                Event::Start(ref element) => {
                                    context.note_skipped(element.name().as_ref());
                                    scanner.skip_content(false)?;
                                }
                                Event::Empty(ref element) => {
                                    context.note_skipped(element.name().as_ref());
                                }
                                Event::Eof => return Err(scanner.xml_error()),
                                _ => {}
                            }
                        }
                        seen_shape = true;
                    }
                    name => {
                        context.note_skipped(name);
                        scanner.skip_content(element_empty)?;
                    }
                }
            }
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    // A choice with a txbxContent or a wrap (the L5-104 barrier
    // shape carries no text at all) serves the shape. G3 (lotto 32,
    // law INLINE-WPS): an INLINE wps shape serves even EMPTY - the
    // 9 decorative carriers of the census (L5-177 x6, L5-227 x2,
    // L5-187) consume flow through the shape line with no text at
    // all.
    let inline_shape = saw_wp_inline && saw_wps_shape;
    // G3 (lotto 33, law L-ANCSHAPE-CELL): the Choice data
    // collects REGARDLESS of the serving condition - a painted
    // shape with no textbox still owns its paint and preset
    // (the stamp on the winning fallback twin), and a non-rect
    // preset keeps its typed reason even unserved. Only the
    // no-fallback path reads `served`.
    // L-THEMEINK (R-29): the style gives what the shape does not say. An
    // index of 0 gives nothing.
    if let (false, Some((index @ 1.., color))) = (fill_declared, style_fill) {
        fill = context.theme.fill(index, color);
        fill_unread = fill.is_none();
    }
    if let (false, Some(index @ 1..), Some(color)) = (stroke_removed, style_line, line_color)
        && let Some((ink, width_tw, dash)) = context.theme.line(index, color)
    {
        if let (false, Some(ink)) = (stroke_explicit, ink) {
            stroke = Some(ink);
            stroke_explicit = true;
        }
        if stroke_width_tw == 0 {
            stroke_width_tw = width_tw;
        }
        line_dash = line_dash.or_else(|| dash.cloned());
    }
    position.inline = inline_shape;
    position.rotation_60000 = rotation_60000;
    position.line_dash = line_dash.map(Box::new);
    let served = seen_shape
        || wrap != AnchorWrap::None
        || inline_shape
        || matches!(prst_geom.as_deref(), Some("straightConnector1" | "line"))
        // A box with ink and no text stands over or under the text.
        || (matches!(prst_geom.as_deref(), Some("rect" | "roundRect"))
            && (fill.is_some() || (stroke_explicit && stroke_width_tw > 0)));
    position.wrap = wrap;
    // L-ROUNDBOX: only these presets have the round outline.
    let round_adj = match prst_geom.as_deref() {
        Some("roundRect") => Some(round_adj.unwrap_or(16_667)),
        Some("flowChartAlternateProcess") => Some(16_667),
        _ => None,
    };
    let free = !inline_shape && position.wrap == AnchorWrap::None && rotation_60000 == 0;
    let block_arrow = prst_geom
        .as_deref()
        .filter(|_| free && paragraphs.is_empty() && blocks.is_empty())
        .and_then(|preset| {
            let size = (f64::from(position.width_tw), f64::from(position.height_tw));
            block_arrow(preset, arrow_adj, size, (flip_h, flip_v))
        });
    let served = served || block_arrow.is_some();
    *choice = Some(WpsChoice {
        position,
        block_arrow,
        fill_unread,
        paragraphs,
        blocks,
        fill,
        stroke,
        stroke_width_tw,
        prst_geom,
        round_adj,
        line_start,
        line_end,
        flip_h,
        flip_v,
        stroke_explicit,
        style_scheme,
        style_line,
        style_effect,
        shadow,
        served,
        inline_group,
    });
    Ok(())
}

/// The color of an `a:lnRef` or `a:fillRef`, with its name in the scheme.
fn parse_style_color(
    scanner: &mut Scanner<'_>,
    theme: &ThemeInk,
) -> Result<(Option<String>, Option<Color>), ModelError> {
    let depth = scanner.depth;
    let (mut scheme, mut color) = (None, None);
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                let base = match element.name().as_ref() {
                    "a:schemeClr" => {
                        scheme = scanner.attribute(element, "val")?;
                        scheme.as_deref().and_then(|name| theme.color(name))
                    }
                    "a:srgbClr" => scanner
                        .attribute(element, "val")?
                        .and_then(|raw| parse_vml_color(&format!("#{raw}"))),
                    _ => None,
                };
                match base {
                    Some(base) => color = parse_ink(scanner, empty, base)?,
                    None => scanner.skip_content(empty)?,
                }
            }
            Event::End(_) if scanner.depth < depth => return Ok((scheme, color)),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// The fill color of one `a:solidFill` (G3, lotto 32, law INLINE-WPS):
/// the colors of the theme (law L-THEMEINK) and the hex forms
/// (`a:srgbClr/@val`, `a:sysClr/@lastClr`), each with its modifiers
/// (law L-INKMOD); every other color
/// vocabulary reads `None` (un-painted, a declared approximation).
fn parse_wps_solid_fill(
    scanner: &mut Scanner<'_>,
    theme: &ThemeInk,
    element_empty: bool,
) -> Result<Option<Color>, ModelError> {
    if element_empty {
        return Ok(None);
    }
    let depth = scanner.depth;
    let mut color = None;
    loop {
        let event = scanner.next()?;
        let inner_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                match element.name().as_ref() {
                    "a:schemeClr" => {
                        let name = scanner.attribute(element, "val")?;
                        match name.and_then(|name| theme.color(&name)) {
                            Some(base) => color = parse_ink(scanner, inner_empty, base)?,
                            None => scanner.skip_content(inner_empty)?,
                        }
                    }
                    name @ ("a:srgbClr" | "a:sysClr") => {
                        let value = if name == "a:sysClr" { "lastClr" } else { "val" };
                        let base = scanner
                            .attribute(element, value)?
                            .and_then(|raw| parse_vml_color(&format!("#{raw}")));
                        match base {
                            Some(base) => color = parse_ink(scanner, inner_empty, base)?,
                            None => scanner.skip_content(inner_empty)?,
                        }
                    }
                    _ => {
                        scanner.skip_content(inner_empty)?;
                    }
                }
            }
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(color)
}

/// `base` after its modifier children, in document order (law
/// L-INKMOD, R-29); `None` when an `a:alpha` of 0 hides it.
fn parse_ink(
    scanner: &mut Scanner<'_>,
    element_empty: bool,
    base: Color,
) -> Result<Option<Color>, ModelError> {
    let mut ink = Ink::new(base);
    let mut hidden = false;
    if !element_empty {
        let depth = scanner.depth;
        loop {
            let event = scanner.next()?;
            let inner_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(ref element) | Event::Empty(ref element) => {
                    let value = scanner
                        .attribute(element, "val")?
                        .and_then(|raw| raw.parse::<i32>().ok());
                    if let Some(value) = value {
                        hidden |= value == 0 && element.name().as_ref() == "a:alpha";
                        ink.modify(element.name().as_ref(), f64::from(value) / 100_000.0);
                    }
                    scanner.skip_content(inner_empty)?;
                }
                Event::End(_) if scanner.depth < depth => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((!hidden).then(|| ink.color()))
}

/// The `relativeFrom` origin of a DrawingML anchor axis (N2-5):
/// `paragraph` anchors the text origin (the VML `Text`), the others
/// map by name.
fn wps_relative(raw: &Option<String>) -> TextboxRelative {
    match raw.as_deref() {
        Some("margin") => TextboxRelative::Margin,
        Some("page") => TextboxRelative::Page,
        Some("line") => TextboxRelative::Line,
        _ => TextboxRelative::Text,
    }
}

/// The anchor context the group transform reads (G3, law
/// L-GROUP-IMG): the RAW per-axis data of the `wp:anchor` carrying
/// the group - offsets stay EMU (the transform computes before any
/// twip truncation), the origins keep the image channel's own
/// `Column` keyword the textbox enum cannot carry.
#[derive(Default)]
struct GroupAnchor {
    offset_h: i64,
    offset_v: i64,
    relative_h: Option<String>,
    relative_v: Option<String>,
    behind_doc: bool,
    allow_overlap: bool,
    dist_top: Emu,
    dist_bottom: Emu,
    dist_left: Emu,
    dist_right: Emu,
}

/// One `pic:pic` of a `wpg:wgp` group, raw (G3, law L-GROUP-IMG):
/// the child-space offset/extent and the blip relationship.
#[derive(Default)]
struct GroupPic {
    off_x: i64,
    off_y: i64,
    ext_x: i64,
    ext_y: i64,
    embed: Option<String>,
    src_rect: Option<SrcRect>,
}

/// The group transform (G3, law L-GROUP-IMG, the verbale's LEGGE 3
/// algebra measured closed to a tenth of a point on the L5-187
/// carrier): `pos_assoluta = pos_ancora + (pic_off - chOff) x
/// (group_ext / chExt)`, `size = pic_ext x (group_ext / chExt)`.
/// The group `a:off` is additive (every censured group carries
/// (0,0), the general DrawingML law keeps it). A degenerate chExt
/// (zero or negative on either axis) keeps the honest reason.
fn collect_wpg_group(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    group_images: &mut Vec<ImageRef>,
    group_textboxes_out: &mut Vec<Textbox>,
    group_lines_out: &mut Vec<WpgLine>,
    anchor: &GroupAnchor,
) -> Result<(), ModelError> {
    let depth = scanner.depth;
    // The group xfrm, raw EMU / child units.
    let mut g_off = (0i64, 0i64);
    let mut g_ext = (0i64, 0i64);
    let mut g_ch_off = (0i64, 0i64);
    let mut g_ch_ext = (0i64, 0i64);
    // The open NESTED `wpg:grpSp` groups (L-WPG-LINES): their props
    // are dead for the transform - the census found only identity
    // nested groups (48/48 on L5-227) - so the stack only guards the
    // `wpg:grpSpPr` arm below.
    let mut nested_groups: Vec<usize> = Vec::new();
    let mut pics: Vec<GroupPic> = Vec::new();
    let mut group_textboxes: Vec<GroupTextbox> = Vec::new();
    let mut group_lines: Vec<GroupLine> = Vec::new();
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                match element.name().as_ref() {
                    // The group itself stays transparent - its members
                    // (the props, the pics, the shapes) flow as their
                    // own events; the non-visual props carry nothing.
                    // G3 (law L-WPG-LINES): a NESTED `wpg:grpSp` walks
                    // through the same way - the census (L5-227): 48/48
                    // nested groups carry an IDENTITY transform
                    // (ext == chExt, off == chOff), so their members
                    // live in the parent child space as-is. The nested
                    // group's own `wpg:grpSpPr` never reaches the
                    // transform below (the identity values would
                    // overwrite the top group's EMU scale).
                    "wpg:wgp" => {}
                    "wpg:grpSp" => {
                        if !element_empty {
                            nested_groups.push(scanner.depth);
                        }
                    }
                    "wpg:cNvGrpSpPr" => {
                        scanner.skip_content(element_empty)?;
                    }
                    "wpg:grpSpPr" => {
                        if !nested_groups.is_empty() {
                            // The nested group's props: dead for the
                            // transform (identity, the census) - counted,
                            // never silent.
                            context.note_skipped("wpg:grpSpPr");
                            scanner.skip_content(element_empty)?;
                        } else if !element_empty {
                            let inner = scanner.depth;
                            loop {
                                let event = scanner.next()?;
                                let empty = matches!(event, Event::Empty(_));
                                match event {
                                    Event::Start(ref el) | Event::Empty(ref el) => {
                                        match el.name().as_ref() {
                                            "a:xfrm" => {}
                                            "a:off" => {
                                                g_off = (
                                                    int_attr(scanner, el, "x"),
                                                    int_attr(scanner, el, "y"),
                                                );
                                                scanner.skip_content(empty)?;
                                            }
                                            "a:ext" => {
                                                g_ext = (
                                                    int_attr(scanner, el, "cx"),
                                                    int_attr(scanner, el, "cy"),
                                                );
                                                scanner.skip_content(empty)?;
                                            }
                                            "a:chOff" => {
                                                g_ch_off = (
                                                    int_attr(scanner, el, "x"),
                                                    int_attr(scanner, el, "y"),
                                                );
                                                scanner.skip_content(empty)?;
                                            }
                                            "a:chExt" => {
                                                g_ch_ext = (
                                                    int_attr(scanner, el, "cx"),
                                                    int_attr(scanner, el, "cy"),
                                                );
                                                scanner.skip_content(empty)?;
                                            }
                                            name => {
                                                context.note_skipped(name);
                                                scanner.skip_content(empty)?;
                                            }
                                        }
                                    }
                                    Event::End(_) if scanner.depth < inner => break,
                                    Event::Eof => return Err(scanner.xml_error()),
                                    _ => {}
                                }
                            }
                        }
                    }
                    "pic:pic" => {
                        if !element_empty {
                            let mut pic = GroupPic::default();
                            let inner = scanner.depth;
                            loop {
                                let event = scanner.next()?;
                                let empty = matches!(event, Event::Empty(_));
                                match event {
                                    Event::Start(ref el) | Event::Empty(ref el) => {
                                        match el.name().as_ref() {
                                            // The blip lives inside
                                            // `pic:blipFill`, the geometry
                                            // inside `pic:spPr/a:xfrm` -
                                            // the containers stay
                                            // transparent so the flat
                                            // match reaches them.
                                            "pic:blipFill" | "pic:spPr" | "a:xfrm"
                                            | "a:stretch" => {}
                                            "a:blip" => {
                                                if pic.embed.is_none() {
                                                    pic.embed = scanner.attribute(el, "r:embed")?;
                                                }
                                                scanner.skip_content(empty)?;
                                            }
                                            "a:srcRect" => {
                                                pic.src_rect = Some(parse_src_rect(scanner, el));
                                                scanner.skip_content(empty)?;
                                            }
                                            // The only xfrm of a pic lives in
                                            // `pic:spPr` - the flat match is
                                            // the measured shape.
                                            "a:off" => {
                                                pic.off_x = int_attr(scanner, el, "x");
                                                pic.off_y = int_attr(scanner, el, "y");
                                                scanner.skip_content(empty)?;
                                            }
                                            "a:ext" => {
                                                pic.ext_x = int_attr(scanner, el, "cx");
                                                pic.ext_y = int_attr(scanner, el, "cy");
                                                scanner.skip_content(empty)?;
                                            }
                                            name => {
                                                context.note_skipped(name);
                                                scanner.skip_content(empty)?;
                                            }
                                        }
                                    }
                                    Event::End(_) if scanner.depth < inner => break,
                                    Event::Eof => return Err(scanner.xml_error()),
                                    _ => {}
                                }
                            }
                            pics.push(pic);
                        }
                    }
                    // The wps shapes of the group (and any nested
                    // group) stay outside the vocabulary - swallowed
                    // whole and counted. A shape carrying text is an
                    // honest reason: its content is not composed.
                    "wps:wsp" => {
                        if !element_empty {
                            let inner = scanner.depth;
                            let mut frames = vec![VmlFrame::Shape(Box::new(ShapeFrame {
                                content_depth: 0,
                                position: TextboxPosition::default(),
                                fill: None,
                                stroke: None,
                                stroke_width_tw: 0,
                                blocks: Vec::new(),
                                paragraphs: Vec::new(),
                                image_rid: None,
                                text_path: false,
                                in_line: false,
                                word_art: None,
                            }))];
                            let mut child = (0i64, 0i64, 0i64, 0i64);
                            let mut has_text = false;
                            let mut subpaths: Vec<Vec<(i64, i64)>> = Vec::new();
                            let mut current: Option<Vec<(i64, i64)>> = None;
                            let mut path_w = 0i64;
                            let mut path_h = 0i64;
                            let mut stroke_hex: Option<String> = None;
                            let mut stroke_w = 0i64;
                            let mut line_off = false;
                            let mut in_ln = false;
                            loop {
                                let event = scanner.next()?;
                                let empty = matches!(event, Event::Empty(_));
                                match event {
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "a:off" =>
                                    {
                                        child.0 = int_attr(scanner, el, "x");
                                        child.1 = int_attr(scanner, el, "y");
                                        scanner.skip_content(empty)?;
                                    }
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "a:path" =>
                                    {
                                        path_w = int_attr(scanner, el, "w");
                                        path_h = int_attr(scanner, el, "h");
                                    }
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "a:moveTo" =>
                                    {
                                        if let Some(done) = current.take() {
                                            subpaths.push(done);
                                        }
                                        current = Some(Vec::new());
                                    }
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "a:lnTo" => {}
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "a:pt" =>
                                    {
                                        let point = (
                                            int_attr(scanner, el, "x"),
                                            int_attr(scanner, el, "y"),
                                        );
                                        if let Some(points) = current.as_mut() {
                                            points.push(point);
                                        }
                                    }
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "a:ln" =>
                                    {
                                        stroke_w = int_attr(scanner, el, "w");
                                        in_ln = !empty;
                                    }
                                    // L-VMLGROUPINK: the extensions keep
                                    // the paint Word has switched off.
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "a:extLst" =>
                                    {
                                        scanner.skip_content(empty)?;
                                    }
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if in_ln && el.name().as_ref() == "a:noFill" =>
                                    {
                                        line_off = true;
                                    }
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if in_ln && el.name().as_ref() == "a:srgbClr" =>
                                    {
                                        stroke_hex = scanner.attribute(el, "val")?;
                                        let base = stroke_hex
                                            .as_deref()
                                            .and_then(|raw| parse_vml_color(&format!("#{raw}")));
                                        if let Some(base) = base {
                                            let Color { r, g, b } =
                                                parse_ink(scanner, empty, base)?.unwrap_or(base);
                                            stroke_hex = Some(format!("{r:02X}{g:02X}{b:02X}"));
                                        }
                                    }
                                    Event::End(ref el) if el.name().as_ref() == "a:ln" => {
                                        in_ln = false;
                                    }
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "a:ext" =>
                                    {
                                        // The xfrm extent carries `cx`/`cy`;
                                        // an `a:extLst` EXTENSION element is
                                        // also spelled `a:ext` - it carries a
                                        // `uri` and arrives AFTER the xfrm
                                        // (the L5-227 members: the hiddenFill
                                        // extension). Reading it as an extent
                                        // zeroes the member's box (the guard
                                        // then drops every line): only an
                                        // element carrying the extent
                                        // attributes updates the box.
                                        let cx = int_attr(scanner, el, "cx");
                                        let cy = int_attr(scanner, el, "cy");
                                        if cx > 0 || cy > 0 {
                                            child.2 = cx;
                                            child.3 = cy;
                                        }
                                        scanner.skip_content(empty)?;
                                    }
                                    // L-GROUPTWIN (R-29): the insets and
                                    // the anchor of the text, as for a
                                    // box of its own.
                                    Event::Start(ref el) | Event::Empty(ref el)
                                        if el.name().as_ref() == "wps:bodyPr" =>
                                    {
                                        let inset = |name: &str, default: i64| {
                                            let raw = scanner.attribute(el, name)?;
                                            let emu = raw.and_then(|raw| raw.parse().ok());
                                            Ok::<_, ModelError>(
                                                (emu.unwrap_or(default) / 635) as i32,
                                            )
                                        };
                                        let sides =
                                            [inset("lIns", 91_440)?, inset("rIns", 91_440)?];
                                        let ends = [inset("tIns", 45_720)?, inset("bIns", 45_720)?];
                                        let anchor = scanner.attribute(el, "anchor")?;
                                        let (fits, _) = body_children(scanner, empty)?;
                                        if let Some(VmlFrame::Shape(shape)) = frames.first_mut() {
                                            let position = &mut shape.position;
                                            [position.inset_left_tw, position.inset_right_tw] =
                                                sides;
                                            [position.inset_top_tw, position.inset_bottom_tw] =
                                                ends;
                                            position.fits_text = fits;
                                            position.text_bottom_anchored =
                                                !fits && anchor.as_deref() == Some("b");
                                            position.text_middle_anchored =
                                                !fits && anchor.as_deref() == Some("ctr");
                                        }
                                    }
                                    Event::Start(ref el)
                                        if el.name().as_ref() == "w:txbxContent" =>
                                    {
                                        has_text = true;
                                        parse_txbx_content(scanner, context, &mut frames)?;
                                    }
                                    Event::End(ref el) if el.name().as_ref() == "a:ln" => {
                                        in_ln = false;
                                    }
                                    Event::End(_) if scanner.depth < inner => break,
                                    Event::Eof => return Err(scanner.xml_error()),
                                    _ => {}
                                }
                            }
                            if let Some(done) = current.take() {
                                subpaths.push(done);
                            }
                            if !has_text
                                && !line_off
                                && subpaths.iter().any(|path| !path.is_empty())
                            {
                                group_lines.push(GroupLine {
                                    child_off: (child.0, child.1),
                                    child_ext: (child.2, child.3),
                                    path_w,
                                    path_h,
                                    subpaths,
                                    stroke_hex,
                                    stroke_w,
                                });
                            } else if has_text && let Some(VmlFrame::Shape(shape)) = frames.pop() {
                                group_textboxes.push(GroupTextbox {
                                    shape: *shape,
                                    child_off: (child.0, child.1),
                                    child_ext: (child.2, child.3),
                                });
                            }
                        }
                        context.note_skipped("wps:wsp");
                    }
                    name => {
                        context.note_skipped(name);
                        scanner.skip_content(element_empty)?;
                    }
                }
            }
            Event::End(ref el) if el.name().as_ref() == "wpg:grpSp" => {
                nested_groups.pop();
            }
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    // The transform. A degenerate child space (zero or negative
    // chExt) has no scale: the honest reason, no image.
    if g_ch_ext.0 <= 0 || g_ch_ext.1 <= 0 {
        context.note_unsupported(feature_other("wpg:wgp"));
        return Ok(());
    }
    let scale_x = g_ext.0 as f64 / g_ch_ext.0 as f64;
    let scale_y = g_ext.1 as f64 / g_ch_ext.1 as f64;
    for pic in pics {
        let Some(embed) = pic.embed else {
            context.note_unsupported(feature_other("wpg:wgp"));
            continue;
        };
        let Some(relationship) = context.relationship(&embed) else {
            // Dangling r:embed: no part to reference (the
            // `w:drawing` law's own honest reason).
            context.note_unsupported(feature_other("w:drawing"));
            continue;
        };
        let abs_x =
            anchor.offset_h as f64 + g_off.0 as f64 + (pic.off_x - g_ch_off.0) as f64 * scale_x;
        let abs_y =
            anchor.offset_v as f64 + g_off.1 as f64 + (pic.off_y - g_ch_off.1) as f64 * scale_y;
        let width = (pic.ext_x as f64 * scale_x).round() as i64;
        let height = (pic.ext_y as f64 * scale_y).round() as i64;
        group_images.push(ImageRef {
            part: relationship.target.clone(),
            dimensions: Dimensions {
                width: Emu::new(width),
                height: Emu::new(height),
            },
            wrap: WrapKind::Floating(AnchorPosition {
                horizontal: AnchorAxis {
                    relative_from: image_relative(anchor.relative_h.as_deref()),
                    pos_or_align: PosOrAlign::Offset((abs_x / 635.0) as i32),
                },
                vertical: AnchorAxis {
                    relative_from: image_relative(anchor.relative_v.as_deref()),
                    pos_or_align: PosOrAlign::Offset((abs_y / 635.0) as i32),
                },
                extent_cx: width,
                extent_cy: height,
                behind_doc: anchor.behind_doc,
                allow_overlap: anchor.allow_overlap,
                // The group's own wrap stays with the Choice's
                // textbox channel (the N2-1 stage B law for the
                // wrap-carrying choices): the pics render, the flow
                // belongs to the shape.
                wrap: AnchorWrap::None,
                dist_top: anchor.dist_top,
                dist_bottom: anchor.dist_bottom,
                dist_left: anchor.dist_left,
                dist_right: anchor.dist_right,
                src_rect: pic.src_rect,
            }),
            // The anchor's own offsets place the image: the fields
            // carry the reference default (the T31q-A2 law).
            dist_left: Emu::new(114_300),
            dist_right: Emu::new(114_300),
            src_rect: None,
            group_member: false,
        });
    }
    for group in group_lines.drain(..) {
        if group.child_ext.0 <= 0 || group.child_ext.1 <= 0 || group.path_w <= 0 {
            context.note_unsupported(feature_other("wpg:wgp line"));
            continue;
        }
        let origin_x = anchor.offset_h as f64
            + g_off.0 as f64
            + (group.child_off.0 - g_ch_off.0) as f64 * scale_x;
        let origin_y = anchor.offset_v as f64
            + g_off.1 as f64
            + (group.child_off.1 - g_ch_off.1) as f64 * scale_y;
        let unit_x = group.child_ext.0 as f64 * scale_x / group.path_w as f64 / 635.0;
        // The path's Y space: `a:path/@h` when declared, else the
        // member's own extent (the carrier shape - Word omits `h` on
        // the horizontal rules and the path space mirrors the extent;
        // every measured point carries y = 0, a declared approximation
        // for the y != 0 shapes).
        let path_h = if group.path_h > 0 {
            group.path_h
        } else {
            group.child_ext.1
        };
        let unit_y = group.child_ext.1 as f64 * scale_y / path_h as f64 / 635.0;
        let subpaths = group
            .subpaths
            .iter()
            .map(|subpath| {
                subpath
                    .iter()
                    .map(|&(x, y)| {
                        (
                            (x as f64 * unit_x).round() as i32,
                            (y as f64 * unit_y).round() as i32,
                        )
                    })
                    .collect()
            })
            .collect();
        let position = TextboxPosition {
            left_tw: (origin_x / 635.0).round() as i32,
            top_tw: (origin_y / 635.0).round() as i32,
            width_tw: (group.child_ext.0 as f64 * scale_x / 635.0).round() as i32,
            height_tw: (group.child_ext.1 as f64 * scale_y / 635.0).round() as i32,
            h_relative: wps_relative(&anchor.relative_h),
            v_relative: wps_relative(&anchor.relative_v),
            ..TextboxPosition::default()
        };
        group_lines_out.push(WpgLine {
            position,
            subpaths,
            stroke_hex: group.stroke_hex,
            stroke_width_tw: (group.stroke_w as f64 / 635.0).round() as i32,
        });
    }
    for group in group_textboxes.drain(..) {
        if group.child_ext.0 <= 0 || group.child_ext.1 <= 0 {
            context.note_unsupported(feature_other("wpg:wgp textbox"));
            continue;
        }
        let abs_x = anchor.offset_h as f64
            + g_off.0 as f64
            + (group.child_off.0 - g_ch_off.0) as f64 * scale_x;
        let abs_y = anchor.offset_v as f64
            + g_off.1 as f64
            + (group.child_off.1 - g_ch_off.1) as f64 * scale_y;
        let width = group.child_ext.0 as f64 * scale_x;
        let height = group.child_ext.1 as f64 * scale_y;
        let mut position = group.shape.position;
        position.left_tw = (abs_x / 635.0).round() as i32;
        position.top_tw = (abs_y / 635.0).round() as i32;
        position.width_tw = (width / 635.0).round() as i32;
        position.height_tw = (height / 635.0).round() as i32;
        position.h_relative = wps_relative(&anchor.relative_h);
        position.v_relative = wps_relative(&anchor.relative_v);
        group_textboxes_out.push(Textbox {
            paragraphs: group.shape.paragraphs,
            blocks: group.shape.blocks,
            position,
            fill: None,
            stroke: None,
            stroke_width_tw: 0,
            prst_geom: None,
        });
    }
    Ok(())
}

/// The VML twins of the text boxes of a group, read after `before`, carry the
/// same text (L-GROUPTWIN, R-29): they only leave their paint, box by box.
fn drop_group_twins(run: &mut Run, before: usize, boxes: &mut [Textbox]) {
    if boxes.is_empty() {
        return;
    }
    let read = run.content.split_off(before);
    let mut paints = Vec::new();
    for content in read {
        match content {
            RunContent::Textbox(twin)
                if !(twin.paragraphs.is_empty() && twin.blocks.is_empty()) =>
            {
                paints.push((twin.fill, twin.stroke, twin.stroke_width_tw));
            }
            other => run.content.push(other),
        }
    }
    if paints.len() == boxes.len() {
        for (textbox, paint) in boxes.iter_mut().zip(paints) {
            (textbox.fill, textbox.stroke, textbox.stroke_width_tw) = paint;
        }
    }
}

/// One wps text box of a group, its child geometry in raw child units.
struct GroupTextbox {
    shape: ShapeFrame,
    child_off: (i64, i64),
    child_ext: (i64, i64),
}

/// One textless line member of a group (L-WPG-LINES): the path points
/// in path units (`a:path/@w`), the child geometry in child units.
struct GroupLine {
    child_off: (i64, i64),
    child_ext: (i64, i64),
    path_w: i64,
    path_h: i64,
    subpaths: Vec<Vec<(i64, i64)>>,
    stroke_hex: Option<String>,
    stroke_w: i64,
}

/// One integer attribute of an element, absent or malformed = 0.
fn int_attr(scanner: &Scanner<'_>, element: &BytesStart<'_>, name: &str) -> i64 {
    scanner
        .attribute(element, name)
        .ok()
        .flatten()
        .and_then(|raw| raw.trim().parse().ok())
        .unwrap_or(0)
}

/// The `a:srcRect` crop of one blip (L-SRCRECT, G3 law 4 of
/// `TMP\g3\diag-c2\verbale.md`): the four per-side fractions in
/// ST_Percentage units (100000 = the whole side), signed (the park
/// carries `-1` dust), absent = 0. The first srcRect of the drawing
/// walk wins - the pic's own crop.
fn parse_src_rect(scanner: &Scanner<'_>, element: &BytesStart<'_>) -> SrcRect {
    SrcRect {
        top: int_attr(scanner, element, "t") as i32,
        right: int_attr(scanner, element, "r") as i32,
        bottom: int_attr(scanner, element, "b") as i32,
        left: int_attr(scanner, element, "l") as i32,
    }
}

/// The `relativeFrom` keyword of an image anchor axis (the
/// `parse_position_axis` table, verbatim): the group transform maps
/// the raw keyword straight - `column` survives, the unknown
/// keyword falls back to the ECMA default.
fn image_relative(raw: Option<&str>) -> RelativeFrom {
    match raw {
        Some("column") => RelativeFrom::Column,
        Some("page") => RelativeFrom::Page,
        Some("margin") => RelativeFrom::Margin,
        Some("paragraph") => RelativeFrom::Paragraph,
        _ => RelativeFrom::Column,
    }
}

/// Parse an `mc:AlternateContent` (DOCX-NEW causa 3c, law L-HFTXBX):
/// the fallback's VML `w:pict` is the measured vocabulary (T22f) -
/// the DrawingML choice skips whole (its geometry equals the
/// fallback's on every measured document). A wrapper with no usable
/// fallback pict keeps the honest generic reason.
/// N2-5 (law L-WPS1): a wrapper with NO fallback reads the DrawingML
/// half - the wps choice parses as a textbox with the anchor
/// geometry; the fallback still wins when it exists.
/// G3 (lotto 26, law L-INK-DRAWING): a wrapper whose Choice carries
/// a wordprocessingInk content part (the Word ink annotation) skips
/// BOTH halves - the reference renders the Choice's strokes as a
/// flow-inert anchored figure and never the fallback's EMF twin -
/// keeping the honest `wordprocessingInk` reason.
fn parse_alternate_content(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    run: &mut Run,
) -> Result<(), ModelError> {
    if empty {
        context.note_unsupported(feature_other("mc:AlternateContent"));
        return Ok(());
    }
    let depth = scanner.depth;
    let mut found_pict = false;
    // N2-5 (law L-WPS1): the DrawingML half collects here when the
    // wrapper carries no fallback pict.
    let mut choice: Option<WpsChoice> = None;
    // G3 (law L-GROUP-IMG): the pics of a `wpg` group choice
    // collect here - they win over the fallback's `v:imagedata`
    // twins (LibreOffice renders only the Choice half).
    let mut group_images: Vec<ImageRef> = Vec::new();
    let mut group_textboxes: Vec<Textbox> = Vec::new();
    let mut group_lines: Vec<WpgLine> = Vec::new();
    // G3 (lotto 26, law L-INK-DRAWING): the Choice carries a
    // wordprocessingInk content part - the wrapper skips its VML
    // fallback (dead markup for the reference) and keeps the honest
    // ink reason (the strokes are not in the vocabulary).
    let mut ink_wrapper = false;
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                match element.name().as_ref() {
                    // The DrawingML half: the wps vocabulary when no
                    // fallback pict exists, skipped whole otherwise
                    // (the fallback wins, the causa-3c law).
                    "mc:Choice" => {
                        if element_empty {
                            scanner.skip_content(true)?;
                        } else {
                            parse_wps_choice(
                                scanner,
                                context,
                                &mut choice,
                                &mut group_images,
                                &mut group_textboxes,
                                &mut group_lines,
                                &mut ink_wrapper,
                            )?;
                        }
                    }
                    // The VML half: transparent - the `w:pict` inside
                    // hits the pict law below.
                    "mc:Fallback" => {}
                    "w:pict" => {
                        // G3 (lotto 26, law L-INK-DRAWING): the ink
                        // wrapper's fallback is DEAD MARKUP for the
                        // reference - LibreOffice renders the
                        // Choice's ink strokes (a tiny anchored
                        // figure, zero flow at any extent) and never
                        // the `v:imagedata` EMF twin, so the whole
                        // pict skips (parsing it would emit the
                        // inline image whose failed interning
                        // consumed the phantom pilcrow line).
                        // N2-5 stage B (errata of the causa-3c law):
                        // a Choice carrying a wrap WINS over the
                        // fallback - the VML vocabulary cannot express
                        // the wrap and LibreOffice renders the Choice
                        // half (the S1/S2 probes); the fallback keeps
                        // winning for the wrap-less shapes (the
                        // measured law - the two halves carry the same
                        // geometry on every measured document). The
                        // Choice precedes the Fallback by schema, so
                        // the wrap is known here.
                        // G3 (law L-GROUP-IMG): a Choice carrying
                        // group pics wins over the fallback's IMAGES
                        // - the fallback still parses (its textboxes
                        // keep the causa-3c twin geometry) but its
                        // `v:imagedata` members render nothing (LO
                        // renders exactly the Choice's pic: L5-170,
                        // 17 couples, 19 usi).
                        if ink_wrapper
                            || choice
                                .as_ref()
                                .is_some_and(|c| c.position.wrap != AnchorWrap::None)
                            // G3 (lotto 33, law INLINE-WPS - the
                            // errata of the causa-3c law): an INLINE
                            // wps choice WINS over the fallback -
                            // LibreOffice renders the Choice half
                            // (the CTRL of method: the fixture's
                            // Choice extent beats the stale fallback
                            // twin and the rendered rect follows the
                            // Choice) and both halves carry the same
                            // text, so parsing the pict would render
                            // it twice. The VML twin is dead markup
                            // for the reference; the ANCHORED choice
                            // keeps the measured causa-3c law (the
                            // fallback wins there - only a wrap or
                            // the group pics flip it).
                            || choice
                                .as_ref()
                                .is_some_and(|c| c.position.inline || c.block_arrow.is_some())
                            // G3 (law L-CONNECTOR-AC): a Choice
                            // carrying a TEXTLESS straight connector
                            // wins over the fallback - the golden's
                            // ink sits at the Choice's XML positions
                            // (the cross-correlation probe, 8/8
                            // carriers of L5-201) and the twin is a
                            // stale geometry copy whose theme-suffixed
                            // strokecolor draws nothing. The connector
                            // primitive (L-CONNECTOR-MAP2) serves the
                            // Choice; a connector WITH text keeps the
                            // causa-3c law (the fallback twin wins).
                            || choice.as_ref().is_some_and(|c| {
                                matches!(
                                    c.prst_geom.as_deref(),
                                    Some("straightConnector1" | "line")
                                ) && c.paragraphs.is_empty()
                                    && c.blocks.is_empty()
                            })
                        {
                            scanner.skip_content(element_empty)?;
                        } else if !group_images.is_empty() {
                            let before = run.content.len();
                            parse_pict(
                                scanner,
                                context,
                                element_empty,
                                run,
                                true,
                                choice.is_some(),
                                choice.is_some(),
                            )?;
                            found_pict = true;
                            drop_group_twins(run, before, &mut group_textboxes);
                        } else {
                            // G3 (lotto 33, law L-AC-CHOICE-WRAP):
                            // the Choice owns the wrap decision - a
                            // wps-anchored Choice reading wrapNone
                            // makes this fallback's VML wrap
                            // declarations dead markup (the M1/M2
                            // mutations); the pict itself still
                            // renders (the causa-3c geometry law).
                            // Law L-CHOICE-BOX: a textless `rect`
                            // Choice has no primitive of its own; the
                            // golden draws it at the twin's geometry,
                            // so the bare twin serves the box. Other
                            // presets would get a wrong outline.
                            let dead_frame = choice.as_ref().is_some_and(|c| {
                                c.prst_geom.as_deref() != Some("rect")
                                    || !c.paragraphs.is_empty()
                                    || !c.blocks.is_empty()
                            });
                            let before = run.content.len();
                            parse_pict(
                                scanner,
                                context,
                                element_empty,
                                run,
                                false,
                                choice.is_some(),
                                dead_frame,
                            )?;
                            found_pict = true;
                            drop_group_twins(run, before, &mut group_textboxes);
                            // Second errata: a twin without ink of its
                            // own leaves the outline to the Choice.
                            if let Some(wps) = &choice
                                && !dead_frame
                                && run.content.len() == before
                                && wps.stroke.is_some()
                                && wps.stroke_width_tw > 0
                            {
                                run.content.push(RunContent::Textbox(Textbox {
                                    paragraphs: Vec::new(),
                                    blocks: Vec::new(),
                                    position: wps.position.clone(),
                                    fill: None,
                                    stroke: wps.stroke,
                                    stroke_width_tw: wps.stroke_width_tw,
                                    prst_geom: wps.prst_geom.clone(),
                                }));
                            }
                        }
                    }
                    name => {
                        context.note_skipped(name);
                        scanner.skip_content(element_empty)?;
                    }
                }
            }
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    // G3 (law L-GROUP-IMG): the Choice's group pics join the run
    // content as anchored images - the transform already folded the
    // group geometry into each position.
    // G3 (law L-WPG-LINES): a group that renders its LINE members is
    // rendered too - the honest reason belongs to a group nothing
    // of which reached the content.
    // L-SHAPELINE (R-43): a group in the line takes its room there, whatever
    // of it is drawn.
    let group_seat = choice
        .as_ref()
        .filter(|wps| wps.inline_group)
        .map(|wps| Textbox {
            paragraphs: Vec::new(),
            blocks: Vec::new(),
            position: TextboxPosition {
                inline: true,
                width_tw: wps.position.width_tw,
                height_tw: wps.position.height_tw,
                effect_extent: wps.position.effect_extent,
                ..TextboxPosition::default()
            },
            fill: None,
            stroke: None,
            stroke_width_tw: 0,
            prst_geom: None,
        });
    let rendered_group_images =
        !group_images.is_empty() || !group_textboxes.is_empty() || !group_lines.is_empty();
    for image in group_images {
        run.content.push(RunContent::Image(image));
    }
    for textbox in group_textboxes {
        run.content.push(RunContent::Textbox(textbox));
    }
    for line in group_lines {
        run.content.push(RunContent::WpgLine(line));
    }
    // G3 (lotto 33, law L-ANCSHAPE-CELL): the PAINT STAMP - when the
    // VML fallback won but the Choice carries a paint the twin
    // cannot express, the Choice's paint owns the textbox. The
    // measured carriers (the L5-199 certificate shapes and the
    // Evidence signature boxes): the fallback `v:shape` carries NO
    // fillcolor/stroked while the golden draws the Choice's white
    // `f*` fill and its 0.75 pt `S` stroke - the twin is a stale
    // GEOMETRY copy, LibreOffice renders the Choice half's paint.
    // The preset stamps ALWAYS (a non-rect preset keeps its typed
    // reason even on an unserved Choice - the L5-230 arrows carry
    // no txbxContent at all); the paint only on a real one (a fill,
    // or a stroke of positive width): the five paper carriers' bare
    // `a:ln` (no `w`, no solidFill) draws nothing and keeps the
    // fallback twin's own unpainted rendering byte-identical.
    if found_pict
        && let Some(wps) = &choice
        && let Some(RunContent::Textbox(textbox)) = run
            .content
            .iter_mut()
            .rev()
            .find(|content| matches!(content, RunContent::Textbox(_)))
    {
        textbox.prst_geom = wps.prst_geom.clone();
        textbox.position.round_adj = wps.round_adj;
        // L-WPS-BOTTOM: the anchored wps bodyPr's text-stack law rides
        // onto the VML twin's box (the same carrier the prst_geom copy
        // uses) - the VML fallback owns the text, the wps owns the anchor.
        if !wps.position.text_bottom_anchored {
            textbox.position.inset_top_tw = wps.position.inset_top_tw;
        }
        if wps.position.text_bottom_anchored {
            textbox.position.text_bottom_anchored = true;
            textbox.position.inset_top_tw = wps.position.inset_top_tw;
            textbox.position.inset_bottom_tw = wps.position.inset_bottom_tw;
        }
        textbox.position.fits_text |= wps.position.fits_text;
        textbox.position.no_wrap |= wps.position.no_wrap;
        textbox.position.text_warp = wps.position.text_warp.clone();
        textbox.position.outside_cell = wps.position.outside_cell;
        textbox.position.effect_extent = wps.position.effect_extent;
        // L-DASH: the twin names its dashes in another way.
        textbox.position.line_dash = wps.position.line_dash.clone();
        // L-BOXALIGN (R-29): the Choice owns the alignments; the style of
        // the twin names the horizontal ones alone.
        let seat = &wps.position;
        let on_page =
            |relative| matches!(relative, TextboxRelative::Page | TextboxRelative::Margin);
        if !seat.inline && seat.h_align.is_some() && on_page(seat.h_relative) {
            textbox.position.h_align = seat.h_align.clone();
            textbox.position.h_relative = seat.h_relative;
        }
        if !seat.inline && seat.v_align.is_some() && on_page(seat.v_relative) {
            textbox.position.v_align = seat.v_align.clone();
            textbox.position.v_relative = seat.v_relative;
        }
        // L-BOXTURN (R-17): the Choice owns the turn; the `rotation` of
        // the VML style alone turns nothing.
        if !wps.position.inline {
            textbox.position.rotation_60000 = wps.position.rotation_60000;
        }
        if wps.position.text_middle_anchored {
            textbox.position.text_middle_anchored = true;
            textbox.position.inset_bottom_tw = wps.position.inset_bottom_tw;
        }
        if let Some(left) = wps.position.inset_left_declared {
            textbox.position.inset_left_tw = left;
            textbox.position.inset_left_declared = Some(left);
        }
        if let Some(right) = wps.position.inset_right_declared {
            textbox.position.inset_right_tw = right;
            textbox.position.inset_right_declared = Some(right);
        }
        // L-CHOICE-BOX: a bare twin keeps its own ink when the one of the
        // Choice does not draw (L-THEMEINK, R-29).
        let bare_twin = textbox.paragraphs.is_empty() && textbox.blocks.is_empty();
        if !(bare_twin && wps.fill_unread)
            && (wps.fill.is_some() || (wps.stroke.is_some() && wps.stroke_width_tw > 0))
        {
            textbox.fill = wps.fill;
            textbox.stroke = wps.stroke;
            textbox.stroke_width_tw = wps.stroke_width_tw;
        }
    }
    if !found_pict {
        if ink_wrapper {
            // G3 (lotto 26, law L-INK-DRAWING): the ink annotation
            // renders no content (the strokes are not in the
            // vocabulary, the EMF fallback is dead markup) and
            // consumes no line - the honest reason names the
            // vocabulary, the same fallback decision the old EMF
            // channel rejection produced with a misleading name.
            context.note_unsupported(feature_other("wordprocessingInk"));
        } else if let Some(wps) = choice
            && wps.served
        {
            // N2-5 (law L-WPS1): without a fallback pict the DrawingML
            // half serves the shape - the geometry, the text and the
            // wrap parse (the wrap as data, law L-WPS3 - the engine
            // owns the honest reasons for the wraps it cannot serve).
            // G3 (lotto 32, law INLINE-WPS): the `wps:spPr` paint
            // serves the INLINE box (the golden Tekstvak: the white
            // `lt1` fill `f*` + the 0.5 pt black stroke `S`) and the
            // anchored one (law L-ANCBOX, R-29).
            // G3 (lotto 33): an UNSERVED choice (no txbx, no wrap,
            // not inline - the L5-230 arrows) keeps the honest
            // generic reason on this path; its data still fed the
            // stamp above when a fallback twin won.
            let straight = matches!(
                wps.prst_geom.as_deref(),
                Some("straightConnector1" | "line")
            );
            if let Some(outline) = wps.block_arrow {
                // The painted freeform channel serves the outline, its
                // coordinate window being the box itself.
                let size = |twips: i32| f64::from(twips.max(1));
                run.content.push(RunContent::VmlFreeform(VmlFreeform {
                    subpaths: vec![outline],
                    subpaths_closed: vec![true],
                    fill: wps.fill,
                    stroke: wps.stroke,
                    stroke_width_tw: wps.stroke_width_tw,
                    coord_origin: (0.0, 0.0),
                    coord_size: (size(wps.position.width_tw), size(wps.position.height_tw)),
                    position: wps.position,
                    group: None,
                }));
            } else if straight && wps.paragraphs.is_empty() && wps.blocks.is_empty() {
                run.content.push(RunContent::Connector(Connector {
                    position: wps.position,
                    // G3 (law L-CONNECTOR-INK): under an lnRef the
                    // bare `a:ln`'s black default never reaches the
                    // vocabulary - the theme reference owns the paint
                    // (the explicit `a:solidFill` keeps winning).
                    stroke_hex: if wps.style_scheme.is_some() && !wps.stroke_explicit {
                        None
                    } else {
                        wps.stroke
                            .map(|color| format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b))
                    },
                    stroke_width_tw: wps.stroke_width_tw,
                    head_triangle: wps
                        .line_end
                        .is_some_and(|end| end.shape == LineEndShape::Triangle),
                    style_scheme: wps.style_scheme,
                    style_line: wps.style_line,
                    flip_h: wps.flip_h,
                    flip_v: wps.flip_v,
                    start: wps.line_start,
                    end: wps.line_end,
                    shadow: wps.shadow,
                    style_effect: wps.style_effect,
                }));
            } else {
                run.content.push(RunContent::Textbox(Textbox {
                    paragraphs: wps.paragraphs,
                    blocks: wps.blocks,
                    position: TextboxPosition {
                        round_adj: wps.round_adj,
                        ..wps.position
                    },
                    fill: wps.fill,
                    stroke: wps.stroke,
                    stroke_width_tw: wps.stroke_width_tw,
                    prst_geom: wps.prst_geom,
                }));
            }
        } else if !rendered_group_images {
            // The honest generic reason only when nothing rendered:
            // the group's pics already joined the content.
            context.note_unsupported(feature_other("mc:AlternateContent"));
        }
    }
    // The picture of a VML twin stands in the line already.
    let holds_line = run.content.iter().any(|content| {
        matches!(content, RunContent::Image(image)
            if image.group_member && image.wrap == WrapKind::Inline)
    });
    if let Some(seat) = group_seat
        && !holds_line
    {
        run.content.push(RunContent::Textbox(seat));
    }
    Ok(())
}

/// Parse the style of a `v:group` member (G3, law L-VMLRECT): the
/// member keys `left`/`top` (the `margin-left` spelling maps the
/// same) and `width`/`height`. A unitless value stays RAW - it lives
/// in the parent group's coordinate space, the caller's transform
/// scales it; a pt/px value converts to twips (zero instances in the
/// census, a declared approximation the transform then scales like a
/// local unit).
fn parse_vml_member_style(style: &str, position: &mut TextboxPosition) {
    for part in style.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((key, value)) = part.split_once(':') {
            let key = key.trim();
            let value = value.trim();
            match key {
                "left" | "margin-left" => position.left_tw = parse_vml_member_measure(value),
                "top" | "margin-top" => position.top_tw = parse_vml_member_measure(value),
                "width" => position.width_tw = parse_vml_member_measure(value),
                "height" => position.height_tw = parse_vml_member_measure(value),
                _ => {}
            }
        }
    }
}

/// One member style measure (L-VMLRECT): a unitless number is a RAW
/// group-local unit (never the EMU reading of the top-level
/// measures); pt/px convert to twips.
fn parse_vml_member_measure(s: &str) -> i32 {
    let s = s.trim();
    if let Some(v) = s.strip_suffix("pt") {
        let val = v.trim().parse::<f64>().unwrap_or(0.0);
        (val * 20.0).round() as i32
    } else if let Some(v) = s.strip_suffix("px") {
        let val = v.trim().parse::<f64>().unwrap_or(0.0);
        (val * 20.0 / 1.333).round() as i32
    } else {
        s.parse::<i32>().unwrap_or(0)
    }
}

/// Parse VML style string (e.g., "position:absolute;margin-left:0;margin-top:0;width:200pt;height:66pt;...")
fn parse_vml_style(style: &str, position: &mut TextboxPosition) {
    for part in style.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((key, value)) = part.split_once(':') {
            let key = key.trim();
            let value = value.trim();
            match key {
                "position" => { /* always absolute for MVP */ }
                "margin-left" => position.left_tw = parse_vml_measure(value),
                "margin-top" => position.top_tw = parse_vml_measure(value),
                "width" => position.width_tw = parse_vml_measure(value),
                "height" => position.height_tw = parse_vml_measure(value),
                "mso-position-horizontal-relative" => {
                    position.h_relative = match value.trim() {
                        "text" => TextboxRelative::Text,
                        "margin" => TextboxRelative::Margin,
                        "page" => TextboxRelative::Page,
                        _ => TextboxRelative::Text,
                    };
                }
                // L-WPSTXBX (G3, `TMP/g3/wpstxbx/`): the alignment
                // keyword - the shape aligns inside the
                // `mso-position-horizontal-relative` box and the
                // stale `margin-left` Word still writes dies (the
                // IHM trio carries margin-left:397.5pt next to a
                // right alignment, the offset reading loses the
                // whole textbox). The keyword parses as the
                // `h_align` data the layout resolves
                // (`resolve_horizontal`, the DrawingML `wp:align`
                // twin of the L-WPS3 law); `absolute` and the
                // unknown keywords keep the T22f offset law.
                "mso-position-horizontal" => match value.trim() {
                    "left" | "center" | "right" => {
                        position.h_align = Some(value.trim().to_string());
                    }
                    _ => {}
                },
                "mso-position-vertical-relative" => {
                    position.v_relative = match value.trim() {
                        "text" => TextboxRelative::Text,
                        "margin" => TextboxRelative::Margin,
                        "page" => TextboxRelative::Page,
                        "line" => TextboxRelative::Line,
                        _ => TextboxRelative::Text,
                    };
                }
                "z-index" => {
                    position.z_index = value.parse().unwrap_or(0);
                }
                _ => {}
            }
        }
    }
}

/// The y of a VML coordinate pair ("72pt,20pt"), `None` when the
/// raw value is absent or carries no comma (G3, law L-VLINE-WRAP).
fn vml_coord_y(raw: Option<&str>) -> Option<i32> {
    let (_, y) = raw?.trim().split_once(',')?;
    Some(parse_vml_measure(y))
}

/// A `coordorigin` or `coordsize` pair: an omitted number is 0
/// (`",283"`, L-VMLNEST), an unreadable one voids the pair.
fn vml_pair(raw: &str) -> Option<(f64, f64)> {
    let number = |part: &str| match part.trim() {
        "" => Some(0.0),
        part => part.parse::<f64>().ok(),
    };
    let (x, y) = raw.split_once(',').unwrap_or((raw, ""));
    let y = y.split_once(',').map_or(y, |(y, _)| y);
    Some((number(x)?, number(y)?))
}

/// The x of a VML coordinate pair ("72pt,20pt"), `None` when absent.
fn vml_coord_x(raw: Option<&str>) -> Option<i32> {
    let (x, _) = raw?.trim().split_once(',')?;
    Some(parse_vml_measure(x))
}

/// Parse VML color string (e.g., "#F2F2F2" or "red")
pub(super) fn parse_vml_color(s: &str) -> Option<Color> {
    let s = s.trim();
    let s = s.split_once(' ').map_or(s, |(hex, _)| hex);
    if s.starts_with('#') && s.len() == 4 {
        let digit = |i: usize| u8::from_str_radix(&s[i..i + 1], 16).ok().map(|d| d * 17);
        Some(Color {
            r: digit(1)?,
            g: digit(2)?,
            b: digit(3)?,
        })
    } else if s.starts_with('#') && s.len() == 7 {
        let r = u8::from_str_radix(&s[1..3], 16).ok()?;
        let g = u8::from_str_radix(&s[3..5], 16).ok()?;
        let b = u8::from_str_radix(&s[5..7], 16).ok()?;
        Some(Color { r, g, b })
    } else {
        None
    }
}

/// Parse VML measure string (e.g., "200pt", "1pt", "21600")
fn parse_vml_measure(s: &str) -> i32 {
    let s = s.trim();
    if let Some(v) = s.strip_suffix("pt") {
        let val = v.trim().parse::<f64>().unwrap_or(0.0);
        (val * 20.0).round() as i32
    } else if let Some(v) = s.strip_suffix("px") {
        let val = v.trim().parse::<f64>().unwrap_or(0.0);
        (val * 20.0 / 1.333).round() as i32
    } else if let Some(v) = s.strip_suffix("mm") {
        let val = v.trim().parse::<f64>().unwrap_or(0.0);
        (val * 1440.0 / 25.4).round() as i32
    } else if let Some(v) = s.strip_suffix("in") {
        let val = v.trim().parse::<f64>().unwrap_or(0.0);
        (val * 1440.0).round() as i32
    } else {
        let val = s.parse::<i64>().unwrap_or(0);
        (val / 635) as i32
    }
}

/// Parse the `v:textbox/@inset` value (T22f second cycle): one, two
/// or four comma-separated VML measures. Four map to left, top,
/// right, bottom (the form Word writes); two read vertical then
/// horizontal (the CSS shorthand); one fills all four sides. The
/// "none" value zeroes the insets; any other shape (three values,
/// empty tokens) keeps the Word defaults set by the caller.
fn parse_vml_inset(raw: &str, position: &mut TextboxPosition) {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        position.inset_left_tw = 0;
        position.inset_top_tw = 0;
        position.inset_right_tw = 0;
        position.inset_bottom_tw = 0;
        return;
    }
    let values: Vec<i32> = trimmed
        .split(',')
        .filter_map(|token| {
            let token = token.trim();
            (!token.is_empty()).then(|| parse_vml_measure(token))
        })
        .collect();
    match values.as_slice() {
        [all] => {
            position.inset_left_tw = *all;
            position.inset_top_tw = *all;
            position.inset_right_tw = *all;
            position.inset_bottom_tw = *all;
        }
        [vertical, horizontal] => {
            position.inset_top_tw = *vertical;
            position.inset_bottom_tw = *vertical;
            position.inset_left_tw = *horizontal;
            position.inset_right_tw = *horizontal;
        }
        [left, top, right, bottom] => {
            position.inset_left_tw = *left;
            position.inset_top_tw = *top;
            position.inset_right_tw = *right;
            position.inset_bottom_tw = *bottom;
        }
        _ => {}
    }
}

/// The character data of a text element (`w:t` or `w:instrText`),
/// entities unescaped and EOLs normalized per the XML version.
/// Nothing is trimmed here: for a run text see [`push_text`].
pub(crate) fn collect_text(scanner: &mut Scanner<'_>, closing: &str) -> Result<String, ModelError> {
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

/// L-XMLSPACE (R-13): the text of a `w:t`. Unless `xml:space` preserves
/// them, the blanks at its ends do not count and the ones inside are
/// spaces; preserved, a tab character is a tab and a line end a space.
fn push_text(content: &mut Vec<RunContent>, text: &str, preserved: bool) {
    const BLANKS: [char; 4] = [' ', '\t', '\n', '\r'];
    if !preserved {
        let inner = text.trim_matches(BLANKS);
        content.push(RunContent::Text(inner.replace(['\t', '\n', '\r'], " ")));
        return;
    }
    for (index, piece) in text.split('\t').enumerate() {
        if index > 0 {
            content.push(RunContent::Tab);
        }
        if !piece.is_empty() || text.is_empty() {
            content.push(RunContent::Text(piece.replace(['\n', '\r'], " ")));
        }
    }
}

/// The outer shadow of an `a:effectLst`, when its color is a plain
/// `a:srgbClr` (L-SHADOW).
fn parse_outer_shadow(
    scanner: &mut Scanner<'_>,
    element_empty: bool,
) -> Result<Option<Shadow>, ModelError> {
    if element_empty {
        return Ok(None);
    }
    let depth = scanner.depth;
    let mut seen: Option<Shadow> = None;
    let mut colored = false;
    loop {
        let event = scanner.next()?;
        let inner_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                match element.name().as_ref() {
                    "a:outerShdw" => {
                        let number = |raw: Option<String>| -> i64 {
                            raw.and_then(|raw| raw.trim().parse().ok()).unwrap_or(0)
                        };
                        seen = Some(Shadow {
                            blur_emu: number(scanner.attribute(element, "blurRad")?).max(0),
                            distance_emu: number(scanner.attribute(element, "dist")?).max(0),
                            direction_60000: i32::try_from(number(
                                scanner.attribute(element, "dir")?,
                            ))
                            .unwrap_or(0),
                            color: Color { r: 0, g: 0, b: 0 },
                            alpha_1000: 100_000,
                        });
                    }
                    "a:srgbClr" => {
                        let raw = scanner.attribute(element, "val")?;
                        let color = raw.and_then(|raw| parse_vml_color(&format!("#{raw}")));
                        if let (Some(shadow), Some(color)) = (seen.as_mut(), color) {
                            shadow.color = color;
                            colored = true;
                        }
                    }
                    "a:alpha" => {
                        let raw = scanner.attribute(element, "val")?;
                        let value = raw.and_then(|raw| raw.trim().parse().ok());
                        if let (Some(shadow), Some(value)) = (seen.as_mut(), value) {
                            shadow.alpha_1000 = value;
                        }
                    }
                    _ => scanner.skip_content(inner_empty)?,
                }
            }
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(seen.filter(|_| colored))
}
