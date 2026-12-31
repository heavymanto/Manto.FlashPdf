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

//! The `word/styles.xml` parser (I-03): document defaults and style
//! definitions, kept raw and faithful. Value semantics are R-01
//! par. 4.5 (shared with the I-02 parser); what the vocabulary does
//! not carry is counted per declaration (R-01 D6/D9), never silent.
//! `w:latentStyles` is ignored entirely (R-01 par. 4.3).

use quick_xml::events::{BytesStart, Event};

use crate::cascade::{CascadeParagraph, CascadeRun, CascadeTable, FontSlots, SlotRef};
use crate::error::StylesError;
use crate::report::{Property, StyleType};
use crate::xml::{
    Scanner, attribute, attribute_i32, attribute_twips, attribute_u32, on_off, on_off_attribute,
};
use docx_model::{
    Alignment, Border, BorderBottom, BorderStyle, Color, LineSpacing, ParagraphFill, TabAlignment,
    TabLeader, TabStop, ThemeFontKind, UnderlineStyle, VertAlign,
};
use mantoconvert_units::{HalfPoints, Twips};

/// What one declaration block (`w:docDefaults`, or the `w:pPr` +
/// `w:rPr` of one style) contributes, plus its transparency data.
#[derive(Debug, Clone, Default)]
pub(crate) struct Declaration {
    pub paragraph: CascadeParagraph,
    pub run: CascadeRun,
    /// The `w:tblPr` of a table style (T17b): empty for the other
    /// style types and the docDefaults.
    pub table: CascadeTable,
    /// The raw `w:rFonts` slots of the `w:rPr`, for the theme and
    /// divergence notes (D5).
    pub fonts: Option<FontSlots>,
    /// `w:u w:val="none"` somewhere in the rPr (D8).
    pub underline_none: bool,
    /// A `w:color` with only `w:themeColor` (D7).
    pub color_theme_without_val: bool,
    /// A pBdr bottom color with only `w:themeColor` (I-02
    /// amendment 12 Nov 2026, D7 mirrored on the border).
    pub border_color_theme_without_val: bool,
    /// Declarations the vocabulary does not carry, counted (D9).
    pub dropped: Vec<(Property, usize)>,
}

/// One `w:style` as written, in document order.
#[derive(Debug, Clone)]
pub(crate) struct RawStyle {
    pub id: String,
    pub style_type: StyleType,
    pub is_default: bool,
    pub based_on: Option<String>,
    pub link: Option<String>,
    /// The display name (`w:name`): metadata for the cascade, read
    /// by the exact-name laws (G3 L-HLSZ: the "Hyperlink" character
    /// style reserves its size slot).
    pub name: Option<String>,
    pub declaration: Declaration,
}

/// The parsed `word/styles.xml`.
#[derive(Debug, Clone, Default)]
pub(crate) struct StylesPart {
    pub defaults: Declaration,
    /// `w:rPrDefault` is there, even empty (law L-NODEFAULTS).
    pub has_run_defaults: bool,
    pub styles: Vec<RawStyle>,
}

impl Declaration {
    /// L-NODEFAULTS (R-04): the run defaults of a styles part that writes
    /// no `w:rPrDefault`, not even an empty one.
    pub fn undeclared_run(&mut self) {
        self.run.ascii = Some(SlotRef::Explicit("Calibri".to_string()));
        self.run.font_size = Some(HalfPoints::new(22));
    }
}

/// Parse the whole part.
pub(crate) fn parse(xml: &str, part: &str) -> Result<StylesPart, StylesError> {
    let mut scanner = Scanner::new(xml, part);
    let mut parsed = StylesPart::default();
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match element.name().as_ref() {
                    "w:docDefaults" => {
                        if !empty {
                            parse_doc_defaults(&mut scanner, &mut parsed)?;
                        }
                    }
                    "w:latentStyles" => {
                        // Gallery suggestions for the UI, 137 in the
                        // python-docx template, 367 in the Word
                        // dialect: no resolution meaning (R-01
                        // par. 4.3).
                        scanner.skip_content(empty)?;
                    }
                    "w:style" => {
                        if let Some(style) = parse_style(&mut scanner, &element, empty)? {
                            parsed.styles.push(style);
                        }
                    }
                    // The root `w:styles` and anything unknown:
                    // walked through, never skipped - the style
                    // definitions sit nested inside it, and a
                    // dialect may wrap them in more structure.
                    _ => {}
                }
            }
            Event::Eof => return Ok(parsed),
            _ => {}
        }
    }
}

/// `w:docDefaults`: the `w:rPrDefault`/`w:pPrDefault` children feed
/// one declaration. Anything else is skipped.
fn parse_doc_defaults(
    scanner: &mut Scanner<'_>,
    parsed: &mut StylesPart,
) -> Result<(), StylesError> {
    let defaults = &mut parsed.defaults;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => match element.name().as_ref() {
                "w:rPrDefault" => {
                    parsed.has_run_defaults = true;
                    if !empty {
                        parse_default_child(scanner, "w:rPrDefault", defaults, true)?;
                    }
                }
                "w:pPrDefault" => {
                    if !empty {
                        parse_default_child(scanner, "w:pPrDefault", defaults, false)?;
                    }
                }
                _ => scanner.skip_content(empty)?,
            },
            Event::End(element) if element.name().as_ref() == "w:docDefaults" => {
                return Ok(());
            }
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:rPrDefault`/`w:pPrDefault`: its `w:rPr`/`w:pPr` child
/// feeds the matching side of the declaration.
fn parse_default_child(
    scanner: &mut Scanner<'_>,
    parent: &str,
    defaults: &mut Declaration,
    run_side: bool,
) -> Result<(), StylesError> {
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match (run_side, element.name().as_ref()) {
                    (true, "w:rPr") => {
                        parse_rpr(scanner, defaults, empty)?;
                    }
                    (false, "w:pPr") => {
                        parse_ppr(
                            scanner,
                            &mut defaults.paragraph,
                            &mut defaults.dropped,
                            &mut defaults.border_color_theme_without_val,
                            empty,
                        )?;
                    }
                    _ => scanner.skip_content(empty)?,
                }
            }
            Event::End(element) if element.name().as_ref() == parent => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:style`. A style without `w:styleId` is broken beyond use:
/// skipped, not an error (the resolution never sees it).
fn parse_style(
    scanner: &mut Scanner<'_>,
    element: &BytesStart<'_>,
    empty: bool,
) -> Result<Option<RawStyle>, StylesError> {
    let id = match attribute(scanner, element, "w:styleId")? {
        Some(id) if !id.is_empty() => id,
        _ => {
            scanner.skip_content(empty)?;
            return Ok(None);
        }
    };
    let style_type = match attribute(scanner, element, "w:type")?.as_deref() {
        Some("character") => StyleType::Character,
        Some("table") => StyleType::Table,
        Some("numbering") => StyleType::Numbering,
        // The OOXML default when `w:type` is absent.
        _ => StyleType::Paragraph,
    };
    let is_default = matches!(
        attribute(scanner, element, "w:default")?.as_deref(),
        Some("true") | Some("1") | Some("on")
    );
    let mut style = RawStyle {
        id,
        style_type,
        is_default,
        based_on: None,
        link: None,
        name: None,
        declaration: Declaration::default(),
    };
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    match child.name().as_ref() {
                        "w:basedOn" => {
                            style.based_on = attribute(scanner, &child, "w:val")?;
                            scanner.skip_content(empty)?;
                        }
                        "w:link" => {
                            style.link = attribute(scanner, &child, "w:val")?;
                            scanner.skip_content(empty)?;
                        }
                        "w:pPr" => {
                            parse_ppr(
                                scanner,
                                &mut style.declaration.paragraph,
                                &mut style.declaration.dropped,
                                &mut style.declaration.border_color_theme_without_val,
                                empty,
                            )?;
                        }
                        "w:rPr" => {
                            parse_rpr(scanner, &mut style.declaration, empty)?;
                        }
                        "w:tblPr" => {
                            parse_tblpr(scanner, &mut style.declaration, empty)?;
                        }
                        // DOCX-NEW2 causa C5a/C5b/C5c (laws
                        // L-BAND1..3, L-BT-SUPPRESS): the
                        // conditional formats of a table style -
                        // the `w:shd` fill, the `w:rPr` props and
                        // the `w:tcBorders/w:insideH` each
                        // `w:tblStylePr` condition declares.
                        "w:tblStylePr" => {
                            parse_tblstylepr(
                                scanner,
                                &mut style.declaration.table.conditional,
                                &child,
                                empty,
                                &mut style.declaration.dropped,
                            )?;
                        }
                        // C5c (law L-BT-SUPPRESS): the STYLE-LEVEL
                        // `w:tcPr` - its `w:tcBorders/w:insideH`
                        // replaces the `w:tblPr`'s for the whole
                        // table (`nil` suppresses; the LightGrid
                        // shape). Only the insideH side is in the
                        // measured vocabulary; anything else the
                        // block carries is counted, never silent.
                        "w:tcPr" => {
                            parse_style_tcpr(
                                scanner,
                                &mut style.declaration.table,
                                &mut style.declaration.dropped,
                                empty,
                            )?;
                        }
                        // G3 (law L-HLSZ): the style's display name
                        // - the exact-name "Hyperlink" character
                        // style reserves its size slot over the
                        // direct `w:sz` (the measured LibreOffice
                        // behaviour, the privacy-notice URLs).
                        "w:name" => {
                            style.name = attribute(scanner, &child, "w:val")?;
                            scanner.skip_content(empty)?;
                        }
                        // Aliases, next, uiPriority, qFormat, rsid
                        // and the conditional formats
                        // (`w:tblStylePr`, inert for the measured
                        // vocabulary): metadata or other style
                        // types' machinery, not cascade declarations.
                        _ => scanner.skip_content(empty)?,
                    }
                }
                Event::End(child) if child.name().as_ref() == "w:style" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(Some(style))
}

/// One `w:pPr` (R-01 par. 4.5): paragraph declarations, verbatim.
fn parse_ppr(
    scanner: &mut Scanner<'_>,
    paragraph: &mut CascadeParagraph,
    dropped: &mut Vec<(Property, usize)>,
    border_color_theme_without_val: &mut bool,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match element.name().as_ref() {
                    "w:spacing" => {
                        paragraph.spacing_before = attribute_twips(scanner, &element, "w:before")?;
                        paragraph.spacing_after = attribute_twips(scanner, &element, "w:after")?;
                        // ERRATA L-LISTSPACING (batch 10): the
                        // autospacing attributes ride the same
                        // element - presence is the payload, the
                        // value is carried for the record.
                        paragraph.before_autospacing =
                            on_off_attribute(scanner, &element, "w:beforeAutospacing")?;
                        paragraph.after_autospacing =
                            on_off_attribute(scanner, &element, "w:afterAutospacing")?;
                        if let Some(line) = attribute_twips(scanner, &element, "w:line")? {
                            paragraph.line_spacing =
                                match attribute(scanner, &element, "w:lineRule")?.as_deref() {
                                    Some("exact") => Some(LineSpacing::Exact(line)),
                                    Some("atLeast") => Some(LineSpacing::AtLeast(line)),
                                    None | Some("auto") => {
                                        Some(LineSpacing::Multiple(line.get() as f32 / 240.0))
                                    }
                                    _ => {
                                        drop_one(dropped, Property::Other("w:spacing".to_owned()));
                                        None
                                    }
                                };
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:ind" => {
                        // Causa 7 (law L-UMASURE): the strict
                        // `w:start`/`w:end` synonyms read here too -
                        // the transitional attribute wins.
                        let left = match attribute_twips(scanner, &element, "w:left")? {
                            Some(left) => Some(left),
                            None => attribute_twips(scanner, &element, "w:start")?,
                        };
                        let right = match attribute_twips(scanner, &element, "w:right")? {
                            Some(right) => Some(right),
                            None => attribute_twips(scanner, &element, "w:end")?,
                        };
                        let indent = docx_model::Indent {
                            left,
                            right,
                            first_line: attribute_twips(scanner, &element, "w:firstLine")?,
                            hanging: attribute_twips(scanner, &element, "w:hanging")?,
                        };
                        if indent != docx_model::Indent::default() {
                            paragraph.indent = Some(indent);
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:jc" => {
                        paragraph.alignment =
                            match attribute(scanner, &element, "w:val")?.as_deref() {
                                Some("left") | Some("start") => Some(Alignment::Left),
                                Some("center") => Some(Alignment::Center),
                                Some("right") | Some("end") => Some(Alignment::Right),
                                Some("both") => Some(Alignment::Justify),
                                Some("distribute") => Some(Alignment::Distribute),
                                _ => {
                                    drop_one(dropped, Property::Other("w:jc".to_owned()));
                                    None
                                }
                            };
                        scanner.skip_content(empty)?;
                    }
                    "w:suppressAutoHyphens" => {
                        paragraph.suppress_auto_hyphens = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:snapToGrid" => {
                        paragraph.snap_to_grid = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:contextualSpacing" => {
                        paragraph.contextual_spacing = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:pageBreakBefore" => {
                        paragraph.page_break_before = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:keepNext" => {
                        paragraph.keep_with_next = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:widowControl" => {
                        paragraph.widow_control = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:numPr" => {
                        paragraph.numbering = parse_numpr(scanner, empty)?;
                    }
                    "w:pBdr" => {
                        parse_pbdr(
                            scanner,
                            paragraph,
                            dropped,
                            border_color_theme_without_val,
                            empty,
                        )?;
                    }
                    // L-PARASHD (R-26): the fill of the paragraph.
                    "w:shd" => {
                        paragraph.shading = Some(
                            attribute(scanner, &element, "w:fill")?
                                .as_deref()
                                .and_then(rgb)
                                .map_or(ParagraphFill::Clear, ParagraphFill::Solid),
                        );
                        scanner.skip_content(empty)?;
                    }
                    "w:outlineLvl" => {
                        // T31s: the outline level joins the cascade -
                        // the chapter classification the note-numbering
                        // restart reads (I-03 amendment).
                        let level = attribute(scanner, &element, "w:val")?
                            .and_then(|value| value.parse::<u32>().ok())
                            .unwrap_or(0);
                        paragraph.outline_lvl = Some(u8::try_from(level).unwrap_or(u8::MAX));
                        scanner.skip_content(empty)?;
                    }
                    "w:keepLines" => {
                        paragraph.keep_lines = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:framePr" => {
                        paragraph.frame = Some(docx_model::FrameProps {
                            width: attribute_twips(scanner, &element, "w:w")?,
                            height: attribute_twips(scanner, &element, "w:h")?,
                            x: attribute_twips(scanner, &element, "w:x")?,
                            y: attribute_twips(scanner, &element, "w:y")?,
                            h_anchor: attribute(scanner, &element, "w:hAnchor")?,
                            v_anchor: attribute(scanner, &element, "w:vAnchor")?,
                            wrap: attribute(scanner, &element, "w:wrap")?,
                            x_align: attribute(scanner, &element, "w:xAlign")?,
                            y_align: attribute(scanner, &element, "w:yAlign")?,
                            height_rule: attribute(scanner, &element, "w:hRule")?,
                            h_space: attribute_twips(scanner, &element, "w:hSpace")?,
                            v_space: attribute_twips(scanner, &element, "w:vSpace")?,
                            drop_cap: attribute(scanner, &element, "w:dropCap")?,
                            lines: attribute(scanner, &element, "w:lines")?
                                .and_then(|raw| raw.parse().ok()),
                        });
                        scanner.skip_content(empty)?;
                    }
                    "w:tabs" => {
                        // C3c (G3, law L-STYLETABS): the style
                        // stops join the cascade - merged by
                        // position with the more direct
                        // declarations (the L4-149 TOC entries
                        // carry their stops in the toc styles).
                        parse_style_tabs(scanner, paragraph, empty)?;
                    }
                    name => {
                        drop_one(dropped, Property::Other(name.to_owned()));
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == "w:pPr" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// `w:pBdr` inside a style (I-02 amendment, 11 Nov 2026): only the
/// bottom side is modeled - it feeds the paragraph-boundary step
/// (R-04 section 4.1 errata; in the corpus it lives in the Title
/// and IntenseQuote styles, never in a direct pPr). The other
/// sides are counted as dropped, never silent (R-01 D9).
fn parse_pbdr(
    scanner: &mut Scanner<'_>,
    paragraph: &mut CascadeParagraph,
    dropped: &mut Vec<(Property, usize)>,
    border_color_theme_without_val: &mut bool,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => match element.name().as_ref() {
                "w:bottom" => {
                    if let Some(border) = parse_border_bottom(
                        scanner,
                        &element,
                        dropped,
                        border_color_theme_without_val,
                    )? {
                        paragraph.border_bottom = Some(border);
                    } else {
                        // Without `w:val` there is no border to
                        // model: counted, never silent.
                        drop_one(dropped, Property::ParagraphBorder);
                    }
                    scanner.skip_content(empty)?;
                }
                "w:top" => {
                    if let Some(border) = parse_border_bottom(
                        scanner,
                        &element,
                        dropped,
                        border_color_theme_without_val,
                    )? {
                        paragraph.border_top = Some(border);
                    } else {
                        drop_one(dropped, Property::ParagraphBorder);
                    }
                    scanner.skip_content(empty)?;
                }
                "w:left" => {
                    if let Some(border) = parse_border_bottom(
                        scanner,
                        &element,
                        dropped,
                        border_color_theme_without_val,
                    )? {
                        paragraph.border_left = Some(Box::new(border));
                    } else {
                        drop_one(dropped, Property::ParagraphBorder);
                    }
                    scanner.skip_content(empty)?;
                }
                "w:right" => {
                    if let Some(border) = parse_border_bottom(
                        scanner,
                        &element,
                        dropped,
                        border_color_theme_without_val,
                    )? {
                        paragraph.border_right = Some(Box::new(border));
                    } else {
                        drop_one(dropped, Property::ParagraphBorder);
                    }
                    scanner.skip_content(empty)?;
                }
                "w:between" => {
                    paragraph.border_between = true;
                    drop_one(dropped, Property::ParagraphBorder);
                    scanner.skip_content(empty)?;
                }
                name => {
                    drop_one(dropped, Property::Other(name.to_owned()));
                    scanner.skip_content(empty)?;
                }
            },
            Event::End(element) if element.name().as_ref() == "w:pBdr" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:bottom` side of a `w:pBdr` (I-02 amendment): `w:val`
/// (style), `w:sz` (eighths of a point), `w:space` (points) and
/// `w:color` (amendment 12 Nov 2026: the run-color law D7 mirrored
/// on the border - `w:val` wins; an unparsable value is dropped,
/// a bare themeColor is noted), matching the I-02 parser semantics
/// one to one.
fn parse_border_bottom(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    dropped: &mut Vec<(Property, usize)>,
    border_color_theme_without_val: &mut bool,
) -> Result<Option<BorderBottom>, StylesError> {
    let Some(value) = attribute(scanner, element, "w:val")? else {
        return Ok(None);
    };
    let style = match value.as_str() {
        "nil" | "none" => BorderStyle::Nil,
        "single" => BorderStyle::Single,
        "double" => BorderStyle::Double,
        "dashed" => BorderStyle::Dashed,
        "dotted" => BorderStyle::Dotted,
        other => BorderStyle::Other(other.to_owned()),
    };
    let width_eighths = attribute_u32(scanner, element, "w:sz")?
        .map(|sz| sz.min(u8::MAX as u32) as u8)
        .unwrap_or(0);
    let space_pt = attribute_u32(scanner, element, "w:space")?
        .map(|space| space.min(u8::MAX as u32) as u8)
        .unwrap_or(0);
    // D7 mirrored: an explicit non-`auto` `w:color` wins over the
    // `w:themeColor` next to it; anything else declared leaves the
    // color undeclared - dropped or noted, never silent.
    let color = match attribute(scanner, element, "w:color")? {
        Some(value) if value != "auto" => match rgb(&value) {
            Some(color) => Some(color),
            None => {
                drop_one(
                    dropped,
                    Property::Other("w:pBdr/w:bottom/w:color".to_owned()),
                );
                None
            }
        },
        _ => {
            if attribute(scanner, element, "w:themeColor")?.is_some() {
                *border_color_theme_without_val = true;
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

/// One `w:tblStylePr` of a table style (DOCX-NEW2 causa C5a, I-03
/// amendment): the condition's cell fill (`w:tcPr/w:shd`) joins the
/// cascade - `w:tblLook` selects which conditions apply. The
/// borders and run properties the block may also carry are C5b/C5c
/// territory (counted as dropped, never silent). An unknown
/// `w:type` is dropped the same way.
fn parse_tblstylepr(
    scanner: &mut Scanner<'_>,
    conditional: &mut crate::resolver::TableConditional,
    element: &quick_xml::events::BytesStart<'_>,
    empty: bool,
    dropped: &mut Vec<(Property, usize)>,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    let kind = attribute(scanner, element, "w:type")?;
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => match element.name().as_ref() {
                "w:tcPr" => {
                    parse_cond_tcpr(
                        scanner,
                        conditional,
                        kind.as_deref(),
                        element_empty,
                        dropped,
                    )?;
                }
                // C5b: the condition's run properties (bold, color)
                // underlay the cell runs of the rows/columns the
                // look selects.
                "w:rPr" => {
                    parse_cond_rpr(scanner, conditional, kind.as_deref(), element_empty)?;
                }
                // G3 (law L-TBLHEADER-STYLE, verbale
                // `TMP\g3\wt-wrapcella\verbale.md` RED-2): the
                // condition's row properties - `w:tblHeader` of
                // the firstRow condition flags row 0 of every
                // table the look selects (the T28c repetition
                // machine). Parsed for every condition; consumed
                // from firstRow only.
                "w:trPr" => {
                    parse_cond_trpr(scanner, conditional, kind.as_deref(), element_empty)?;
                }
                "w:pPr" => {
                    parse_cond_ppr(scanner, conditional, kind.as_deref(), element_empty)?;
                }
                _ => scanner.skip_content(element_empty)?,
            },
            Event::End(element) if element.name().as_ref() == "w:tblStylePr" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// The style-level `w:tcPr` of a table style (C5c, law
/// L-BT-SUPPRESS): its `w:tcBorders/w:insideH` REPLACES the
/// `w:tblPr`'s insideH for the whole table - the LightGrid shape
/// declares `nil` here, suppressing every inner filetto.
fn parse_style_tcpr(
    scanner: &mut Scanner<'_>,
    table: &mut CascadeTable,
    dropped: &mut Vec<(Property, usize)>,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                if element.name().as_ref() == "w:tcBorders" {
                    if !element_empty {
                        loop {
                            let ev = scanner.next()?;
                            let sub_empty = matches!(ev, Event::Empty(_));
                            match ev {
                                Event::Start(sub) | Event::Empty(sub) => {
                                    if sub.name().as_ref() == "w:insideH" {
                                        table.borders.inside_h =
                                            parse_table_border(scanner, &sub, dropped)?;
                                    }
                                    scanner.skip_content(sub_empty)?;
                                }
                                Event::End(sub) if sub.name().as_ref() == "w:tcBorders" => {
                                    break;
                                }
                                Event::Eof => return Err(scanner.xml_error()),
                                _ => {}
                            }
                        }
                    }
                } else {
                    drop_one(dropped, Property::Other("w:tcPr".to_owned()));
                    scanner.skip_content(element_empty)?;
                }
            }
            Event::End(element) if element.name().as_ref() == "w:tcPr" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// The `w:trPr` of one conditional block (G3 lotto 33, law
/// L-TBLHEADER-STYLE): `w:tblHeader` - an ST_OnOff value, so an
/// explicit `w:val="0"` is `Some(false)` (the PBB precedent).
/// Everything else the block may carry is skipped.
fn parse_cond_trpr(
    scanner: &mut Scanner<'_>,
    conditional: &mut crate::resolver::TableConditional,
    kind: Option<&str>,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    let mut tbl_header = None;
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                if element.name().as_ref() == "w:tblHeader" {
                    tbl_header = Some(on_off(scanner, &element)?);
                }
                scanner.skip_content(element_empty)?;
            }
            Event::End(element) if element.name().as_ref() == "w:trPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    if let (Some(kind), Some(flag)) = (kind, tbl_header) {
        let slot = match kind {
            "firstRow" => &mut conditional.first_row,
            "lastRow" => &mut conditional.last_row,
            "firstCol" => &mut conditional.first_col,
            "lastCol" => &mut conditional.last_col,
            "band1Horz" => &mut conditional.band1_horz,
            "band2Horz" => &mut conditional.band2_horz,
            "band1Vert" => &mut conditional.band1_vert,
            "band2Vert" => &mut conditional.band2_vert,
            _ => return Ok(()),
        };
        slot.tbl_header = Some(flag);
    }
    Ok(())
}

/// The `w:pPr` of one conditional block (law L-CONDKEEP):
/// `w:keepNext`, an ST_OnOff value. Everything else is skipped.
fn parse_cond_ppr(
    scanner: &mut Scanner<'_>,
    conditional: &mut crate::resolver::TableConditional,
    kind: Option<&str>,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    let mut keep_next = None;
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                if element.name().as_ref() == "w:keepNext" {
                    keep_next = Some(on_off(scanner, &element)?);
                }
                scanner.skip_content(element_empty)?;
            }
            Event::End(element) if element.name().as_ref() == "w:pPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    let slot = match kind {
        Some("firstRow") => &mut conditional.first_row,
        Some("lastRow") => &mut conditional.last_row,
        Some("firstCol") => &mut conditional.first_col,
        Some("lastCol") => &mut conditional.last_col,
        Some("band1Horz") => &mut conditional.band1_horz,
        Some("band2Horz") => &mut conditional.band2_horz,
        Some("band1Vert") => &mut conditional.band1_vert,
        Some("band2Vert") => &mut conditional.band2_vert,
        _ => return Ok(()),
    };
    slot.keep_next = keep_next.or(slot.keep_next);
    Ok(())
}

/// The `w:rPr` of one conditional block (C5b, L-CONDORDER): bold,
/// italic, caps and color.
fn parse_cond_rpr(
    scanner: &mut Scanner<'_>,
    conditional: &mut crate::resolver::TableConditional,
    kind: Option<&str>,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    let mut bold = None;
    let mut italic = None;
    let mut caps = None;
    let mut color = None;
    let mut font_size = None;
    let mut ascii = None;
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => match element.name().as_ref() {
                "w:b" => {
                    let on = on_off(scanner, &element)?;
                    bold = Some(on);
                    scanner.skip_content(element_empty)?;
                }
                "w:i" => {
                    italic = Some(on_off(scanner, &element)?);
                    scanner.skip_content(element_empty)?;
                }
                "w:caps" => {
                    caps = Some(on_off(scanner, &element)?);
                    scanner.skip_content(element_empty)?;
                }
                "w:sz" => {
                    font_size = attribute_u32(scanner, &element, "w:val")?.map(HalfPoints::new);
                    scanner.skip_content(element_empty)?;
                }
                "w:rFonts" => {
                    ascii = parse_rfonts(scanner, &element)?.ascii;
                    scanner.skip_content(element_empty)?;
                }
                "w:color" => {
                    let val = attribute(scanner, &element, "w:val")?;
                    color = val.as_deref().and_then(rgb);
                    scanner.skip_content(element_empty)?;
                }
                _ => scanner.skip_content(element_empty)?,
            },
            Event::End(element) if element.name().as_ref() == "w:rPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    if let Some(kind) = kind {
        let slot = match kind {
            "firstRow" => &mut conditional.first_row,
            "lastRow" => &mut conditional.last_row,
            "firstCol" => &mut conditional.first_col,
            "lastCol" => &mut conditional.last_col,
            "band1Horz" => &mut conditional.band1_horz,
            "band2Horz" => &mut conditional.band2_horz,
            "band1Vert" => &mut conditional.band1_vert,
            "band2Vert" => &mut conditional.band2_vert,
            _ => return Ok(()),
        };
        if bold.is_some() {
            slot.bold = bold;
        }
        slot.italic = italic.or(slot.italic);
        slot.caps = caps.or(slot.caps);
        slot.font_size = font_size.or(slot.font_size);
        slot.ascii = ascii.or(slot.ascii.take());
        if color.is_some() {
            slot.color = color;
        }
    }
    Ok(())
}

/// The `w:tcPr` of one conditional block (C5a/C5c): the `w:shd`
/// fill and the `w:tcBorders/w:insideH` (law L-BT-SUPPRESS).
fn parse_cond_tcpr(
    scanner: &mut Scanner<'_>,
    conditional: &mut crate::resolver::TableConditional,
    kind: Option<&str>,
    empty: bool,
    dropped: &mut Vec<(Property, usize)>,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match element.name().as_ref() {
                    "w:shd" => {
                        let fill = attribute(scanner, &element, "w:fill")?;
                        let color = fill.as_deref().and_then(rgb);
                        if let (Some(kind), Some(color)) = (kind, color) {
                            let slot = match kind {
                                "firstRow" => &mut conditional.first_row,
                                "lastRow" => &mut conditional.last_row,
                                "firstCol" => &mut conditional.first_col,
                                "lastCol" => &mut conditional.last_col,
                                "band1Horz" => &mut conditional.band1_horz,
                                "band2Horz" => &mut conditional.band2_horz,
                                "band1Vert" => &mut conditional.band1_vert,
                                "band2Vert" => &mut conditional.band2_vert,
                                _ => {
                                    scanner.skip_content(element_empty)?;
                                    continue;
                                }
                            };
                            slot.shd = Some(color);
                        }
                        scanner.skip_content(element_empty)?;
                    }
                    // C5c (law L-BT-SUPPRESS): the condition's inner
                    // filetto - a declared `nil` suppresses it - and
                    // C5c-bis its own bottom (the departing row's
                    // boundary filetto).
                    "w:tcBorders" => {
                        let mut inside_h = None;
                        let mut bottom = None;
                        if !element_empty {
                            loop {
                                let ev = scanner.next()?;
                                let sub_empty = matches!(ev, Event::Empty(_));
                                match ev {
                                    Event::Start(sub) | Event::Empty(sub) => {
                                        match sub.name().as_ref() {
                                            "w:insideH" => {
                                                inside_h =
                                                    parse_table_border(scanner, &sub, dropped)?;
                                            }
                                            "w:bottom" => {
                                                bottom =
                                                    parse_table_border(scanner, &sub, dropped)?;
                                            }
                                            _ => {}
                                        }
                                        scanner.skip_content(sub_empty)?;
                                    }
                                    Event::End(sub) if sub.name().as_ref() == "w:tcBorders" => {
                                        break;
                                    }
                                    Event::Eof => return Err(scanner.xml_error()),
                                    _ => {}
                                }
                            }
                        }
                        if let Some(kind) = kind {
                            let slot: Option<&mut crate::resolver::TableCondProps> = match kind {
                                "firstRow" => Some(&mut conditional.first_row),
                                "lastRow" => Some(&mut conditional.last_row),
                                "firstCol" => Some(&mut conditional.first_col),
                                "lastCol" => Some(&mut conditional.last_col),
                                "band1Horz" => Some(&mut conditional.band1_horz),
                                "band2Horz" => Some(&mut conditional.band2_horz),
                                "band1Vert" => Some(&mut conditional.band1_vert),
                                "band2Vert" => Some(&mut conditional.band2_vert),
                                _ => None,
                            };
                            if let Some(slot) = slot {
                                if inside_h.is_some() {
                                    slot.inside_h = inside_h;
                                }
                                if bottom.is_some() {
                                    slot.bottom = bottom;
                                }
                            }
                        }
                    }
                    _ => scanner.skip_content(element_empty)?,
                }
            }
            Event::End(element) if element.name().as_ref() == "w:tcPr" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:tblPr` inside a table style (T17b, I-03 amendment): the
/// borders, cell margins and table indent are chain declarations;
/// everything else (band sizes, layout, positioning) is counted,
/// never silent.
fn parse_tblpr(
    scanner: &mut Scanner<'_>,
    declaration: &mut Declaration,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => match element.name().as_ref() {
                "w:tblBorders" => {
                    parse_tblborders(
                        scanner,
                        &mut declaration.table,
                        &mut declaration.dropped,
                        element_empty,
                    )?;
                }
                "w:tblCellMar" => {
                    parse_cellmar(
                        scanner,
                        &mut declaration.table,
                        &mut declaration.dropped,
                        element_empty,
                    )?;
                }
                "w:tblInd" => {
                    declaration.table.indent =
                        parse_dxa(scanner, &element, &mut declaration.dropped, "w:tblInd")?;
                    scanner.skip_content(element_empty)?;
                }
                _ => {
                    drop_one(
                        &mut declaration.dropped,
                        Property::Other("w:tblPr".to_owned()),
                    );
                    scanner.skip_content(element_empty)?;
                }
            },
            Event::End(element) if element.name().as_ref() == "w:tblPr" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:tblBorders` (T17b): the six sides, each optional.
fn parse_tblborders(
    scanner: &mut Scanner<'_>,
    table: &mut CascadeTable,
    dropped: &mut Vec<(Property, usize)>,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                let side = parse_table_border(scanner, &element, dropped)?;
                match element.name().as_ref() {
                    "w:top" => table.borders.top = side,
                    "w:left" => table.borders.left = side,
                    "w:bottom" => table.borders.bottom = side,
                    "w:right" => table.borders.right = side,
                    "w:insideH" => table.borders.inside_h = side,
                    "w:insideV" => table.borders.inside_v = side,
                    _ => {
                        drop_one(dropped, Property::Other("w:tblBorders".to_owned()));
                    }
                }
                scanner.skip_content(element_empty)?;
            }
            Event::End(element) if element.name().as_ref() == "w:tblBorders" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One side of a `w:tblBorders` (T17b): the style value, size and
/// color carry (the measured vocabulary is `single` sz=4
/// color=auto, law L5); a nonzero `w:space` (gap 6) and a bare
/// `w:themeColor` (D7 mirrored) are counted. A side without
/// `w:val` declares nothing. The ECMA default of a missing `w:sz`
/// is 4 eighths (0.5pt).
fn parse_table_border(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    dropped: &mut Vec<(Property, usize)>,
) -> Result<Option<Border>, StylesError> {
    let Some(value) = attribute(scanner, element, "w:val")? else {
        return Ok(None);
    };
    let style = match value.as_str() {
        "nil" | "none" => BorderStyle::Nil,
        "single" => BorderStyle::Single,
        "double" => BorderStyle::Double,
        "dashed" => BorderStyle::Dashed,
        "dotted" => BorderStyle::Dotted,
        other => BorderStyle::Other(other.to_owned()),
    };
    let size_eighths = attribute_u32(scanner, element, "w:sz")?.unwrap_or(4);
    // D7 mirrored: an explicit non-`auto` `w:color` wins; a bare
    // themeColor is counted, the color stays undeclared.
    let color = match attribute(scanner, element, "w:color")? {
        Some(value) if value != "auto" => match rgb(&value) {
            Some(color) => Some(color),
            None => {
                drop_one(dropped, Property::Other("w:tblBorders".to_owned()));
                None
            }
        },
        _ => {
            if attribute(scanner, element, "w:themeColor")?.is_some() {
                drop_one(dropped, Property::Other("w:tblBorders".to_owned()));
            }
            None
        }
    };
    // Gap 6: the measured vocabulary carries `w:space` = 0 only;
    // a real offset is counted and the side stays (the size and
    // color are real).
    if attribute_u32(scanner, element, "w:space")?.unwrap_or(0) != 0 {
        drop_one(dropped, Property::Other("w:tblBorders".to_owned()));
    }
    Ok(Some(Border {
        style,
        size_eighths,
        color,
    }))
}

/// One `w:tblCellMar` (T17b): the four sides, each optional.
fn parse_cellmar(
    scanner: &mut Scanner<'_>,
    table: &mut CascadeTable,
    dropped: &mut Vec<(Property, usize)>,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                let margin = parse_dxa(scanner, &element, dropped, "w:tblCellMar")?;
                // Causa 7 (law L-UMASURE): the strict flavor spells
                // the sides `w:start`/`w:end`.
                match element.name().as_ref() {
                    "w:top" => table.margin_top = margin,
                    "w:left" | "w:start" => table.margin_left = margin,
                    "w:bottom" => table.margin_bottom = margin,
                    "w:right" | "w:end" => table.margin_right = margin,
                    _ => {
                        drop_one(dropped, Property::Other("w:tblCellMar".to_owned()));
                    }
                }
                scanner.skip_content(element_empty)?;
            }
            Event::End(element) if element.name().as_ref() == "w:tblCellMar" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:tblInd` or cell-margin side: a dxa (or untyped, the
/// ECMA default) width carries; a percentage is counted. A side
/// without `w:w` declares nothing.
fn parse_dxa(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    dropped: &mut Vec<(Property, usize)>,
    name: &str,
) -> Result<Option<Twips>, StylesError> {
    match attribute(scanner, element, "w:type")?.as_deref() {
        Some("pct") => {
            drop_one(dropped, Property::Other(name.to_owned()));
            Ok(None)
        }
        // Causa 7 (law L-UMASURE): the dxa value accepts the
        // universal-measure suffixes (the strict styles write
        // `w:w="5.40pt"`).
        _ => Ok(attribute_twips(scanner, element, "w:w")?),
    }
}

/// `w:numPr` inside a style (R-01 par. 5, amended by L-NUMPARTIAL):
/// the numbering reference of a list style, per component - a
/// style may declare only `w:ilvl` or only `w:numId`, and the
/// missing component merges in from the basedOn chain. A chain
/// that never declares a `w:numId` is no numbering at all (the
/// Subtitle style of the corpus template carries such a
/// numPr and nothing renders).
fn parse_numpr(
    scanner: &mut Scanner<'_>,
    empty: bool,
) -> Result<Option<crate::cascade::CascadeNumbering>, StylesError> {
    let mut numbering = None;
    if !empty {
        let mut num_id = None;
        let mut level = None;
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => match element.name().as_ref() {
                    "w:ilvl" => {
                        level = attribute_u32(scanner, &element, "w:val")?;
                        scanner.skip_content(empty)?;
                    }
                    "w:numId" => {
                        num_id = attribute_u32(scanner, &element, "w:val")?;
                        scanner.skip_content(empty)?;
                    }
                    _ => scanner.skip_content(empty)?,
                },
                Event::End(element) if element.name().as_ref() == "w:numPr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
        numbering = Some(crate::cascade::CascadeNumbering { num_id, level });
    }
    Ok(numbering)
}

/// One `w:rPr` (R-01 par. 4.5): character declarations, verbatim.
fn parse_rpr(
    scanner: &mut Scanner<'_>,
    declaration: &mut Declaration,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    let run = &mut declaration.run;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match element.name().as_ref() {
                    "w:rFonts" => {
                        let slots = parse_rfonts(scanner, &element)?;
                        run.ascii = slots.ascii.clone();
                        // G3 SCRIPT-COMPLESSI (law L-SCRIPTSLOT): the
                        // per-script slots cascade like the ascii one.
                        run.cs = slots.cs.clone();
                        run.east_asia = slots.east_asia.clone();
                        run.font_hint = attribute(scanner, &element, "w:hint")?
                            .as_deref()
                            .and_then(|hint| match hint {
                                "default" => Some(docx_model::FontHint::Default),
                                "eastAsia" => Some(docx_model::FontHint::EastAsia),
                                "cs" => Some(docx_model::FontHint::Cs),
                                _ => None,
                            });
                        declaration.fonts = Some(slots);
                        scanner.skip_content(empty)?;
                    }
                    "w:b" => {
                        run.bold = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    // DOCX-NEW causa 8 (law L-CAPS).
                    "w:caps" => {
                        run.caps = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    // DOCX-NEW causa 10 (law L-SMALLCAPS).
                    "w:smallCaps" => {
                        run.small_caps = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:i" => {
                        run.italic = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:u" => {
                        match attribute(scanner, &element, "w:val")?.as_deref() {
                            Some("single") => run.underline = Some(UnderlineStyle::Single),
                            Some("double") => run.underline = Some(UnderlineStyle::Double),
                            Some("dotted") => run.underline = Some(UnderlineStyle::Dotted),
                            Some("dashed") => run.underline = Some(UnderlineStyle::Dashed),
                            Some("wavy") => run.underline = Some(UnderlineStyle::Wavy),
                            // D8: declared off, noted at the style
                            // level.
                            Some("none") => {
                                run.underline = Some(UnderlineStyle::None);
                                declaration.underline_none = true;
                            }
                            _ => drop_one(
                                &mut declaration.dropped,
                                Property::Other("w:u".to_owned()),
                            ),
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:sz" => {
                        run.font_size =
                            attribute_u32(scanner, &element, "w:val")?.map(HalfPoints::new);
                        scanner.skip_content(empty)?;
                    }
                    // G3 SCRIPT-COMPLESSI (law L-SIZCS): the
                    // complex-script twins cascade like their plain
                    // siblings.
                    "w:szCs" => {
                        run.font_size_cs =
                            attribute_u32(scanner, &element, "w:val")?.map(HalfPoints::new);
                        scanner.skip_content(empty)?;
                    }
                    "w:bCs" => {
                        run.bold_cs = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:iCs" => {
                        run.italic_cs = Some(on_off(scanner, &element)?);
                        scanner.skip_content(empty)?;
                    }
                    "w:color" => {
                        // D7: `w:val` wins; themeColor without val
                        // leaves the color undeclared and noted.
                        match attribute(scanner, &element, "w:val")? {
                            Some(value) if value != "auto" => match rgb(&value) {
                                Some(color) => run.color = Some(color),
                                None => drop_one(
                                    &mut declaration.dropped,
                                    Property::Other("w:color".to_owned()),
                                ),
                            },
                            _ => {
                                if attribute(scanner, &element, "w:themeColor")?.is_some() {
                                    declaration.color_theme_without_val = true;
                                } else {
                                    run.color_auto = true;
                                }
                            }
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:highlight" => {
                        if let Some(name) = attribute(scanner, &element, "w:val")?.as_deref() {
                            match highlight_rgb(name) {
                                Some(color) => run.highlight = Some(color),
                                None => drop_one(
                                    &mut declaration.dropped,
                                    Property::Other("w:highlight".to_owned()),
                                ),
                            }
                        }
                        scanner.skip_content(empty)?;
                    }
                    // R-35 (law L-RUNSHD): the fill of a run paints like
                    // its highlight, which wins when both are there.
                    "w:shd" => {
                        if run.highlight.is_none() {
                            run.highlight = attribute(scanner, &element, "w:fill")?
                                .as_deref()
                                .and_then(rgb);
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:position" => {
                        let val = attribute(scanner, &element, "w:val")?;
                        match val.as_deref().map(|raw| raw.trim().parse::<i16>()) {
                            Some(Ok(steps)) => run.position = Some(i32::from(steps)),
                            _ => drop_one(
                                &mut declaration.dropped,
                                Property::Other("w:position".to_owned()),
                            ),
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:vertAlign" => {
                        match attribute(scanner, &element, "w:val")?.as_deref() {
                            Some("superscript") => run.vert_align = Some(VertAlign::Superscript),
                            Some("subscript") => run.vert_align = Some(VertAlign::Subscript),
                            Some("baseline") => {}
                            _ => drop_one(
                                &mut declaration.dropped,
                                Property::Other("w:vertAlign".to_owned()),
                            ),
                        }
                        scanner.skip_content(empty)?;
                    }
                    // Complex-script variants (D6): the
                    // `w:bCs`/`w:iCs`/`w:szCs` twins left this drop
                    // arm for the cascade (G3 law L-SIZCS); the
                    // remaining complex-script elements (`w:rtl`,
                    // `w:cs`) fall to the catch-all below.
                    // T12e (I-03 amendment, 13 Nov 2026): the run
                    // `w:spacing` is character tracking, not line
                    // spacing - parsed into the cascade like the
                    // other run properties.
                    "w:spacing" => {
                        if let Some(value) = attribute_i32(scanner, &element, "w:val")? {
                            run.tracking = Some(value);
                        }
                        scanner.skip_content(empty)?;
                    }
                    // T12e: pair kerning, raw value (the consumption
                    // is boolean on val > 0, K1).
                    "w:kern" => {
                        if let Some(value) = attribute_i32(scanner, &element, "w:val")? {
                            run.kern = Some(value);
                        }
                        scanner.skip_content(empty)?;
                    }
                    // G3 (law L-WSCALE): the `w:w` text scale, an
                    // integer percent - the cascade overlays it like
                    // the other run properties. (Collapsed form: the
                    // L-ATSPLIT worktree's clippy gate runs over this
                    // dependency - a mechanical lint fix, no law
                    // change.)
                    "w:w" => {
                        if let Some(raw) = attribute(scanner, &element, "w:val")?
                            && let Ok(percent) = raw.trim().parse::<u32>()
                        {
                            run.text_scale = Some(percent);
                        }
                        scanner.skip_content(empty)?;
                    }
                    "w:lang" => {
                        run.language = attribute(scanner, &element, "w:val")?;
                        drop_one(&mut declaration.dropped, Property::Language);
                        scanner.skip_content(empty)?;
                    }
                    name => {
                        drop_one(&mut declaration.dropped, Property::Other(name.to_owned()));
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == "w:rPr" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// The four `w:rFonts` slots (R-01 par. 4.4): the theme reference wins
/// over the explicit name of the same slot (L-ASCIITHEME); `w:cs` still
/// puts the name first, unmeasured.
fn parse_rfonts(scanner: &Scanner<'_>, element: &BytesStart<'_>) -> Result<FontSlots, StylesError> {
    let name = |name: &str| -> Result<Option<SlotRef>, StylesError> {
        Ok(attribute(scanner, element, name)?.map(SlotRef::Explicit))
    };
    let theme = |name: &str| -> Result<Option<SlotRef>, StylesError> {
        Ok(attribute(scanner, element, name)?
            .as_deref()
            .and_then(theme_font_kind)
            .map(SlotRef::Theme))
    };
    // L-EATHEME: in the eastAsia slot the theme reference wins, and the
    // explicit name holds when the theme resolves nothing.
    let explicit = attribute(scanner, element, "w:eastAsia")?;
    let reference = attribute(scanner, element, "w:eastAsiaTheme")?
        .as_deref()
        .and_then(theme_font_kind);
    let east_asia = SlotRef::theme_first(reference, explicit);
    Ok(FontSlots {
        ascii: theme("w:asciiTheme")?.or(name("w:ascii")?),
        h_ansi: theme("w:hAnsiTheme")?.or(name("w:hAnsi")?),
        east_asia,
        cs: name("w:cs")?.or(theme("w:cstheme")?),
    })
}

/// One ST_ThemeFont value (R-01 par. 4.4).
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

/// One `RRGGBB` value (R-01 par. 4.5).
fn rgb(value: &str) -> Option<Color> {
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |range: std::ops::Range<usize>| u8::from_str_radix(value.get(range)?, 16).ok();
    Some(Color {
        r: byte(0..2)?,
        g: byte(2..4)?,
        b: byte(4..6)?,
    })
}

/// The fixed Word palette behind ST_HighlightColor names (R-01
/// par. 4.5). A format constant, duplicated from the I-02 parser:
/// the two crates share the semantics, not the code.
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

/// Count one dropped declaration (R-01 D9).
fn drop_one(dropped: &mut Vec<(Property, usize)>, property: Property) {
    if let Some(found) = dropped.iter_mut().find(|(found, _)| *found == property) {
        found.1 += 1;
    } else {
        dropped.push((property, 1));
    }
}

/// w:tabs inside a style (C3c, G3, law L-STYLETABS): the stops
/// feed the cascade's merge-by-position vocabulary - the direct
/// declaration wins at the same position, clear removes the
/// inherited stop. Mirrors the I-02 direct parser (the leader and
/// alignment vocabulary are the same).
fn parse_style_tabs(
    scanner: &mut Scanner<'_>,
    paragraph: &mut CascadeParagraph,
    empty: bool,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let tab_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                if element.name().as_ref() == "w:tab" {
                    let position = attribute(scanner, &element, "w:pos")?
                        .and_then(|value| value.parse::<i32>().ok())
                        .map(Twips::new)
                        .unwrap_or_default();
                    let alignment = match attribute(scanner, &element, "w:val")?.as_deref() {
                        Some("clear") => TabAlignment::Clear,
                        Some("center") => TabAlignment::Center,
                        Some("right") => TabAlignment::Right,
                        Some("decimal") => TabAlignment::Decimal,
                        Some("bar") => TabAlignment::Bar,
                        _ => TabAlignment::Left,
                    };
                    let leader = match attribute(scanner, &element, "w:leader")?.as_deref() {
                        Some("dot") => Some(TabLeader::Dots),
                        Some("hyphen") => Some(TabLeader::Hyphens),
                        Some("underscore") => Some(TabLeader::Underscore),
                        _ => None,
                    };
                    paragraph.tabs.push(TabStop {
                        position,
                        alignment,
                        leader,
                    });
                    scanner.skip_content(tab_empty)?;
                } else {
                    scanner.skip_content(tab_empty)?;
                }
            }
            Event::End(element) if element.name().as_ref() == "w:tabs" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}
