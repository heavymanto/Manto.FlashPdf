// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The `w:r` parser: direct character formatting (R-01 par. 4.5)
//! and run content (text, tabs, breaks, footnote references,
//! complex fields) with in-field text suppression (R-13 par. 5).

use quick_xml::events::{BytesStart, Event};

use crate::error::ModelError;
use crate::run::{
    BreakKind, Color, FieldRef, FootnoteId, Run, RunContent, ThemeFontKind, UnderlineStyle,
    VertAlign,
};
use crate::unsupported::Feature;
use mantoconvert_units::HalfPoints;

use super::{ParseContext, Scanner, feature_other, is_allowlisted, is_rpr_unrepresented, on_off};

use crate::image::{Dimensions, ImageRef, WrapKind};
use mantoconvert_units::Emu;

/// The complex-field state shared by every run of one paragraph
/// (R-13 par. 5; T20b): the open-field depth - `fldChar begin`
/// opens a field, `fldChar end` closes it, and while it is open no
/// text flows (LibreOffice renders the field *result*) - plus the
/// instruction accumulated from the `w:instrText` runs of the
/// innermost open field. The accumulation only matters inside a
/// header/footer part (law L6): there a field that closes at depth
/// zero is classified by its instruction, and PAGE/NUMPAGES become
/// a placeholder the engine evaluates per page. In the body the
/// state stays depth-only - body fields report `Feature::Field`
/// and render nothing (the T20b perimeter).
pub(crate) struct FieldState {
    pub(crate) depth: usize,
    instruction: String,
}

impl FieldState {
    pub(crate) fn new() -> Self {
        Self {
            depth: 0,
            instruction: String::new(),
        }
    }
}

/// Whether a completed field instruction is evaluable in a part
/// (T20b, law L6): the first whitespace token, case-insensitive,
/// is PAGE or NUMPAGES. An empty instruction is not evaluable (an
/// unclosed or instruction-less field keeps the honest reason).
fn is_evaluable(instruction: &str) -> bool {
    instruction.split_whitespace().next().is_some_and(|token| {
        token.eq_ignore_ascii_case("page") || token.eq_ignore_ascii_case("numpages")
    })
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
                        parse_rpr(scanner, context, &mut run, empty)?;
                    }
                    "w:t" => {
                        if !empty {
                            let text = collect_text(scanner, "w:t")?;
                            if fields.depth == 0 {
                                run.content.push(RunContent::Text(text));
                            }
                        }
                    }
                    "w:tab" => {
                        if fields.depth == 0 {
                            run.content.push(RunContent::Tab);
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:br" => {
                        if fields.depth == 0 {
                            run.content
                                .push(RunContent::Break(break_kind(scanner, &element)?));
                        }
                        scanner.skip_content(empty)?;
                    }
                    // R-13 par. 5: `w:cr` behaves like a line
                    // break.
                    "w:cr" => {
                        if fields.depth == 0 {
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
                        run.content.push(RunContent::FootnoteRef(FootnoteId(id)));
                        scanner.skip_content(empty)?;
                    }
                    "w:endnoteReference" => {
                        let id = scanner.attribute_u32(&element, "w:id")?.unwrap_or_default();
                        run.content.push(RunContent::EndnoteRef(FootnoteId(id)));
                        scanner.skip_content(empty)?;
                    }
                    "w:fldChar" => {
                        match scanner.attribute(&element, "w:fldCharType")?.as_deref() {
                            Some("begin") => {
                                if fields.depth == 0 {
                                    // The body keeps the honest
                                    // reason at the opening tag (the
                                    // instruction is never read
                                    // there); a part defers the
                                    // classification to `end`, when
                                    // the instruction is complete.
                                    if !context.is_part() {
                                        context.note_unsupported(Feature::Field);
                                    }
                                    fields.instruction.clear();
                                }
                                fields.depth += 1;
                            }
                            Some("end") => {
                                fields.depth = fields.depth.saturating_sub(1);
                                // T20b (law L6): inside a part, a
                                // field that closes at depth zero is
                                // classified by its instruction -
                                // PAGE/NUMPAGES become a placeholder
                                // the engine evaluates per page,
                                // anything else keeps the honest
                                // reason. The placeholder lands in
                                // this run - the one that carries
                                // the closing `fldChar end`.
                                if context.is_part() && fields.depth == 0 {
                                    let instruction = fields.instruction.trim().to_owned();
                                    if is_evaluable(&instruction) {
                                        run.content
                                            .push(RunContent::Field(FieldRef { instruction }));
                                    } else {
                                        context.note_unsupported(Feature::Field);
                                    }
                                    fields.instruction.clear();
                                }
                            }
                            // "separate" and friends: markers only.
                            _ => {}
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:instrText" => {
                        // Field instruction: consumed and discarded
                        // in the body (R-13 par. 5), accumulated in
                        // a part for the `end` classification (T20b).
                        // A stray instruction outside any field
                        // still reports the feature.
                        if fields.depth == 0 {
                            context.note_unsupported(Feature::Field);
                        }
                        if !empty {
                            let text = collect_text(scanner, "w:instrText")?;
                            if context.is_part() && fields.depth > 0 {
                                fields.instruction.push_str(&text);
                            }
                        }
                    }
                    // T19 (I-02 amendment, campaign «50 uguali»
                    // cause C4): the drawing law 5.1 - an inline
                    // drawing becomes an image reference.
                    "w:drawing" => {
                        parse_drawing(scanner, context, empty, &mut run)?;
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
    Ok(run)
}

/// What one `wp:inline` carries (T19 law 5.1): the declared extent
/// and the blip relationship id, both optional until the law
/// decides.
struct InlineDrawing {
    extent: Option<Dimensions>,
    embed: Option<String>,
}

/// Parse one `w:drawing` (T19 law 5.1, I-02 amendment): an inline
/// drawing becomes `RunContent::Image` - the part resolved through
/// the document relationships (`a:blip r:embed`, the hyperlink
/// mechanics), the dimensions from `wp:extent` verbatim. An
/// anchored drawing reports `Feature::AnchoredImage` and
/// contributes nothing. A drawing that produces no image (dangling
/// embed, missing extent, neither inline nor anchor) keeps the
/// honest generic reason.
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
    };
    let mut seen_inline = false;
    let mut anchored = false;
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
                            collect_inline(scanner, context, empty, &mut inline)?;
                        }
                    }
                    "wp:anchor" => {
                        anchored = true;
                        walk_counting(scanner, context, empty)?;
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
    if anchored {
        context.note_unsupported(Feature::AnchoredImage);
        return Ok(());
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
                    "a:blip" => {
                        if inline.embed.is_none() {
                            inline.embed = scanner.attribute(&element, "r:embed")?;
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
fn parse_rpr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    run: &mut Run,
    empty: bool,
) -> Result<(), ModelError> {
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
                    "w:i" => {
                        run.props.italic = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:u" => {
                        match scanner.attribute(&element, "w:val")?.as_deref() {
                            Some("single") => run.props.underline = Some(UnderlineStyle::Single),
                            Some("double") => run.props.underline = Some(UnderlineStyle::Double),
                            Some("dotted") => run.props.underline = Some(UnderlineStyle::Dotted),
                            Some("dashed") => run.props.underline = Some(UnderlineStyle::Dashed),
                            Some("wavy") => run.props.underline = Some(UnderlineStyle::Wavy),
                            // R-01 D8: "none" conflates with "not
                            // declared" (the vocabulary has no off
                            // variant) - deliberately not counted.
                            Some("none") => {}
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
                    "w:rFonts" => {
                        // R-01 par. 4.4/D1/D5: the explicit ascii
                        // slot wins over the theme reference; the
                        // other slots are not carried by the
                        // vocabulary (shaping, T10).
                        match scanner.attribute(&element, "w:ascii")? {
                            Some(font) => run.props.font_family = Some(font),
                            None => {
                                run.props.font_theme = scanner
                                    .attribute(&element, "w:asciiTheme")?
                                    .as_deref()
                                    .and_then(theme_font_kind)
                            }
                        }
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
                            _ => context.note_skipped("w:color"),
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
