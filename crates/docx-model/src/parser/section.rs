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

//! The `w:sectPr` parser: page size, margins, header/footer
//! references and column layout.

use quick_xml::events::{BytesStart, Event};

use crate::document::{
    ColumnLayout, FootnoteNumRestart, HeadersFooters, LineNumberRestart, LineNumbering, Margins,
    Orientation, PageBorderSide, PageBorders, PageNumFmt, PageSetup, SectionBreakKind,
};
use crate::error::ModelError;
use mantoconvert_units::Twips;

use super::run::rgb;
use super::{ParseContext, Scanner, feature_other, is_allowlisted, on_off, on_off_attribute};

/// The section-level properties carried by one `w:sectPr`.
/// `Default` is what a document without `sectPr` gets (I-02: the
/// model represents what the document declares): the ECMA-376
/// fallback page - Letter, all text margins 1440 twips (T28x laws
/// L2/L3, measured on the LO golden master). Built by hand because
/// `PageSetup` (vocabulary, T06) does not implement `Default`.
pub(crate) struct SectionProps {
    pub(crate) page: PageSetup,
    pub(crate) headers_footers: HeadersFooters,
    pub(crate) columns: ColumnLayout,
    /// `w:titlePg` (T20a, law L2).
    pub(crate) title_page: bool,
    /// R-15: a `w:cols` was already read in this sectPr - the
    /// first wins, the duplicates are ignored.
    pub(crate) seen_cols: bool,
    /// T28x L1: this sectPr carries a `w:pgSz` (merge presence).
    pub(crate) has_pgsz: bool,
    /// T28x L1: this sectPr carries a `w:pgMar` (merge presence).
    pub(crate) has_pgmar: bool,
    /// T31s: `w:footnotePr/w:numRestart` - `None` until declared
    /// (the merge keeps the earlier value when a later sectPr
    /// carries none).
    pub(crate) footnote_num_restart: Option<FootnoteNumRestart>,
    /// N2-3 (L-PN1): `w:pgNumType/@w:start`, `None` until declared.
    pub(crate) page_num_start: Option<u32>,
    /// N2-3 (L-PN2): `w:pgNumType/@w:fmt`, `None` until declared.
    pub(crate) page_num_fmt: Option<PageNumFmt>,
    /// N2-4 (L-WT1): `w:sectPr/w:type`, `None` until declared.
    pub(crate) break_kind: Option<SectionBreakKind>,
    /// C3a (law L-LN): `w:lnNumType`, `None` until declared (the
    /// merge keeps the earlier value when a later sectPr carries
    /// none).
    pub(crate) line_numbering: Option<LineNumbering>,
    /// h24 (law L-PGBORDERS): `w:pgBorders`, `None` until
    /// declared (the merge follows the last-carrier-wins law).
    pub(crate) page_borders: Option<PageBorders>,
    /// L-COLW: the per-column widths of the first `w:cols` (empty
    /// for the equal grid); they travel with `columns`.
    pub(crate) column_widths: Vec<Twips>,
    pub(crate) column_spaces: Vec<Twips>,
    /// L-GRIDLAW: `w:docGrid/@w:linePitch` of an active `lines` grid,
    /// in twips; `None` for every other section.
    pub(crate) grid_line_pitch: Option<u32>,
    pub(crate) grid_char_space: Option<i32>,
    /// L-TBRLPAGE: `w:textDirection`, `None` until declared.
    pub(crate) text_direction: Option<crate::TextDirection>,
}

/// The fallback text margin of a missing `w:pgMar` attribute
/// (T28x law L3: LO defaults every missing side to 1440 twips,
/// including left/right - not the ECMA 1800).
const DEFAULT_MARGIN: Twips = Twips::new(1440);

impl Default for SectionProps {
    fn default() -> Self {
        Self {
            page: PageSetup {
                width: Twips::default(),
                height: Twips::default(),
                orientation: Orientation::default(),
                margins: Margins {
                    top: DEFAULT_MARGIN,
                    right: DEFAULT_MARGIN,
                    bottom: DEFAULT_MARGIN,
                    left: DEFAULT_MARGIN,
                    header: Twips::default(),
                    footer: Twips::default(),
                    gutter: Twips::default(),
                },
            },
            headers_footers: HeadersFooters::default(),
            columns: ColumnLayout::default(),
            title_page: false,
            seen_cols: false,
            has_pgsz: false,
            has_pgmar: false,
            footnote_num_restart: None,
            page_num_start: None,
            page_num_fmt: None,
            break_kind: None,
            line_numbering: None,
            page_borders: None,
            column_widths: Vec::new(),
            column_spaces: Vec::new(),
            grid_line_pitch: None,
            grid_char_space: None,
            text_direction: None,
        }
    }
}

impl SectionProps {
    /// T28x law L1: merge a later top-level `w:sectPr` into this
    /// one - per element, the last carrier wins; elements the later
    /// sectPr does not carry keep the earlier value.
    pub(crate) fn merge_later(&mut self, later: SectionProps) {
        if later.has_pgsz {
            self.page.width = later.page.width;
            self.page.height = later.page.height;
            self.page.orientation = later.page.orientation;
            self.has_pgsz = true;
        }
        if later.has_pgmar {
            self.page.margins = later.page.margins;
            self.has_pgmar = true;
        }
        merge_slot(
            &mut self.headers_footers.default_header,
            later.headers_footers.default_header,
        );
        merge_slot(
            &mut self.headers_footers.default_footer,
            later.headers_footers.default_footer,
        );
        merge_slot(
            &mut self.headers_footers.even_header,
            later.headers_footers.even_header,
        );
        merge_slot(
            &mut self.headers_footers.even_footer,
            later.headers_footers.even_footer,
        );
        merge_slot(
            &mut self.headers_footers.first_header,
            later.headers_footers.first_header,
        );
        merge_slot(
            &mut self.headers_footers.first_footer,
            later.headers_footers.first_footer,
        );
        if later.seen_cols {
            self.columns = later.columns;
            self.seen_cols = true;
        }
        self.title_page |= later.title_page;
        if !later.column_widths.is_empty() {
            self.column_widths = later.column_widths.clone();
            self.column_spaces = later.column_spaces.clone();
        }
        if later.footnote_num_restart.is_some() {
            self.footnote_num_restart = later.footnote_num_restart;
        }
        // N2-3: the page-numbering declarations follow the same
        // last-carrier-wins law.
        if later.page_num_start.is_some() {
            self.page_num_start = later.page_num_start;
        }
        if later.page_num_fmt.is_some() {
            self.page_num_fmt = later.page_num_fmt;
        }
        // N2-4: the break kind too.
        if later.break_kind.is_some() {
            self.break_kind = later.break_kind;
        }
        // L-GRIDLAW: the grid pitch follows the same law.
        if later.grid_line_pitch.is_some() {
            self.grid_line_pitch = later.grid_line_pitch;
            self.grid_char_space = later.grid_char_space;
        }
        if later.text_direction.is_some() {
            self.text_direction = later.text_direction;
        }
        // C3a: the line numbering follows the same
        // last-carrier-wins law.
        if later.line_numbering.is_some() {
            self.line_numbering = later.line_numbering;
        }
        // h24: the page borders follow the same law.
        if later.page_borders.is_some() {
            self.page_borders = later.page_borders;
        }
    }

    /// T28x law L2: a section whose (merged) sectPr carries no
    /// `w:pgSz` gets the fallback page - Letter 12240x15840
    /// portrait. No inheritance across sections (probe P3: the
    /// page after an A4 section without pgSz is Letter).
    pub(crate) fn effective(mut self) -> Self {
        if !self.has_pgsz {
            self.page.width = Twips::new(12240);
            self.page.height = Twips::new(15840);
            self.page.orientation = Orientation::Portrait;
        }
        self
    }
}

fn merge_slot(slot: &mut Option<String>, later: Option<String>) {
    if later.is_some() {
        *slot = later;
    }
}

/// Parse one `w:sectPr` whose `Start` was just read. Child order
/// does not matter: `pgSz` and `pgMar` write disjoint fields.
pub(crate) fn parse_section(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
) -> Result<SectionProps, ModelError> {
    let mut props = SectionProps::default();
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                handle_section_element(scanner, context, &element, &mut props, empty)?;
            }
            Event::End(element) if element.name().as_ref() == "w:sectPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(props)
}

fn handle_section_element(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    props: &mut SectionProps,
    empty: bool,
) -> Result<(), ModelError> {
    match element.name().as_ref() {
        "w:pgSz" => {
            props.page.width = scanner.attribute_twips(element, "w:w")?.unwrap_or_default();
            props.page.height = scanner.attribute_twips(element, "w:h")?.unwrap_or_default();
            props.page.orientation = match scanner.attribute(element, "w:orient")?.as_deref() {
                // Width and height are already swapped in the
                // attribute values (I-02 PageSetup contract).
                Some("landscape") => Orientation::Landscape,
                _ => Orientation::Portrait,
            };
            props.has_pgsz = true;
            scanner.skip_content(empty)?;
        }
        "w:pgMar" => {
            // T28x law L3: a missing text-side attribute defaults
            // to 1440 twips (measured on the LO golden master; the
            // header/footer/gutter defaults are unmeasured and
            // stay at zero - declared lacuna).
            let gutter = scanner
                .attribute_twips(element, "w:gutter")?
                .unwrap_or_default();
            props.page.margins = Margins {
                top: scanner
                    .attribute_twips(element, "w:top")?
                    .unwrap_or(DEFAULT_MARGIN),
                right: scanner
                    .attribute_twips(element, "w:right")?
                    .unwrap_or(DEFAULT_MARGIN),
                bottom: scanner
                    .attribute_twips(element, "w:bottom")?
                    .unwrap_or(DEFAULT_MARGIN),
                left: Twips::new(
                    scanner
                        .attribute_twips(element, "w:left")?
                        .unwrap_or(DEFAULT_MARGIN)
                        .get()
                        + gutter.get(),
                ),
                header: scanner
                    .attribute_twips(element, "w:header")?
                    .unwrap_or_default(),
                footer: scanner
                    .attribute_twips(element, "w:footer")?
                    .unwrap_or_default(),
                gutter,
            };
            props.has_pgmar = true;
            scanner.skip_content(empty)?;
        }
        "w:headerReference" | "w:footerReference" => {
            parse_header_footer_reference(scanner, context, element, props)?;
            scanner.skip_content(empty)?;
        }
        "w:cols" => {
            // R-15 (ratified 10 Nov 2026): when one sectPr carries
            // more than one `w:cols`, the first wins and the rest
            // are ignored - the shape of the synthetic corpus twins,
            // where the golden master honors the first element only.
            if props.seen_cols {
                scanner.skip_content(empty)?;
                return Ok(());
            }
            props.seen_cols = true;
            let count = scanner.attribute_u32(element, "w:num")?.unwrap_or(1);
            // T22a: the gap is part of the model (law L1). The
            // ECMA-376 default is 720 twips (0.5").
            let space_tw = scanner
                .attribute_twips(element, "w:space")?
                .unwrap_or(Twips::new(720));
            // The explicit unequal grid (`w:col` children with
            // per-column widths) is not modeled: the honest reason
            // survives so the engine can decide the fallback. The
            // equal grid is benign - no reason stands.
            let mut explicit_cols = false;
            let mut widths: Vec<Twips> = Vec::new();
            let mut spaces: Vec<Twips> = Vec::new();
            if !empty {
                let depth = scanner.depth;
                loop {
                    match scanner.next()? {
                        Event::Start(child) | Event::Empty(child) => {
                            if child.name().as_ref() == "w:col" {
                                explicit_cols = true;
                                if let Some(width) = scanner.attribute_twips(&child, "w:w")? {
                                    widths.push(width);
                                }
                                spaces.push(
                                    scanner
                                        .attribute_twips(&child, "w:space")?
                                        .unwrap_or(space_tw),
                                );
                            }
                        }
                        Event::End(_) if scanner.depth < depth => break,
                        Event::Eof => return Err(scanner.xml_error()),
                        _ => {}
                    }
                }
            }
            if count > 1 {
                props.columns = ColumnLayout::Multiple { count, space_tw };
                if explicit_cols {
                    props.column_widths = widths;
                    props.column_spaces = spaces;
                }
            } else {
                props.columns = ColumnLayout::Single;
            }
        }
        "w:titlePg" => {
            // T20a, law L2: the flag suppresses the default
            // header/footer on the section's first page - a modeled
            // flag, never an unsupported element.
            props.title_page = on_off(scanner, element)?;
            scanner.skip_content(empty)?;
        }
        "w:footnotePr" => {
            // T31s (I-02 amendment): `w:numRestart` - how the note
            // numbering restarts. The measured law (07725): LO maps
            // eachSect to a per-Heading-1-chapter restart. The
            // other footnotePr children stay skipped-and-counted.
            if !empty {
                let depth = scanner.depth;
                loop {
                    match scanner.next()? {
                        Event::Start(child) | Event::Empty(child) => {
                            if child.name().as_ref() == "w:numRestart" {
                                props.footnote_num_restart =
                                    match scanner.attribute(&child, "w:val")?.as_deref() {
                                        Some("eachSect") => Some(FootnoteNumRestart::EachSection),
                                        Some("eachPage") => Some(FootnoteNumRestart::EachPage),
                                        _ => Some(FootnoteNumRestart::Continuous),
                                    };
                            }
                        }
                        Event::End(_) if scanner.depth < depth => break,
                        Event::Eof => return Err(scanner.xml_error()),
                        _ => {}
                    }
                }
            }
        }
        "w:docGrid" => {
            // I-02 amendment (11 Nov 2026, T14 passo 0 Q8a): the
            // inert form - no `w:type`, or `w:type="default"` - is
            // the boilerplate Word writes in every sectPr
            // (ECMA-376: no active grid) and is skipped and counted
            // like the other benign elements; an active grid
            // (`lines`, `linesAndChars`, `snapToChars`) changes the
            // layout and stays unsupported. The first allowlist
            // entry conditioned on attributes.
            // L-GRIDLAW (T-GRID, `TMP\gridlaw\verbale.md`): a
            // `lines` grid snaps every body line to whole cells of
            // `linePitch` twips - the pitch enters the section. The
            // forms with characters hold the lines alike (R-37,
            // `sonda633.py`). `linesAndChars` widens the East Asian
            // characters too; `snapToChars` seats them in cells, which
            // keeps the honest reason.
            let kind = scanner.attribute(element, "w:type")?;
            let inert = kind.as_deref().is_none_or(|value| value == "default");
            if inert {
                context.note_skipped("w:docGrid");
            } else {
                let kind = kind.as_deref();
                if matches!(kind, Some("lines" | "linesAndChars" | "snapToChars")) {
                    props.grid_line_pitch = scanner
                        .attribute_u32(element, "w:linePitch")?
                        .filter(|&p| p > 0);
                }
                if kind == Some("linesAndChars") {
                    props.grid_char_space = scanner
                        .attribute(element, "w:charSpace")?
                        .and_then(|value| value.trim().parse().ok());
                }
                if matches!(kind, Some("lines" | "linesAndChars")) {
                    context.note_skipped("w:docGrid");
                } else {
                    context.note_unsupported(feature_other("w:docGrid"));
                }
            }
            scanner.skip_content(empty)?;
        }
        "w:formProt" => {
            // L-DIAG-203: the inert form `w:val="0"` (or with no
            // value) is no form protection - the corpus carries
            // nothing else, and the A/B on L4-114 renders the PDF
            // byte-identical with and without it. A live protection
            // changes the page and keeps the honest reason.
            if on_off(scanner, element)? {
                context.note_unsupported(feature_other("w:formProt"));
            } else {
                context.note_skipped("w:formProt");
            }
            scanner.skip_content(empty)?;
        }
        "w:pgNumType" => {
            // N2-3 (laws L-PN1..L-PN4, `TMP\docx-new2\
            // verbale-n2-3.md`): the page-numbering restart and
            // shape. An attributeless element is inert (L-PN4) -
            // benign, skipped and counted. A declared `w:fmt` the
            // render does not know stays `Feature::Other` forever.
            // A parseable declaration enters the vocabulary with NO
            // reason: the page evaluation (stage B, engine) serves
            // it - the reason moved with the service, the T21a
            // pattern.
            let start = scanner.attribute_u32(element, "w:start")?;
            let fmt = match scanner.attribute(element, "w:fmt")? {
                Some(token) => match PageNumFmt::parse(&token) {
                    Some(fmt) => Some(fmt),
                    None => {
                        context.note_unsupported(feature_other("w:pgNumType"));
                        scanner.skip_content(empty)?;
                        return Ok(());
                    }
                },
                None => None,
            };
            if start.is_none() && fmt.is_none() {
                // L-PN4 pure: nothing to honor.
                context.note_skipped("w:pgNumType");
            } else {
                if let Some(start) = start {
                    props.page_num_start = Some(start);
                }
                if let Some(fmt) = fmt {
                    props.page_num_fmt = Some(fmt);
                }
            }
            scanner.skip_content(empty)?;
        }
        "w:type" => {
            // N2-4 (laws L-WT1..L-WT6, `TMP\docx-new2\
            // verbale-n2-4.md`): the section-break kind. The
            // modeled vocabulary is `continuous` (the flow stays
            // on the page) and the next-page family - the ECMA
            // default and the golden master's `oddPage` (L-WT6: no
            // canonical skip measured) - which is inert (benign,
            // skipped and counted). `evenPage` and anything else
            // have no measurement: the honest reason survives.
            if let Some(token) = scanner.attribute(element, "w:val")? {
                match SectionBreakKind::parse(&token) {
                    Some(kind) => {
                        props.break_kind = Some(kind);
                        if kind == SectionBreakKind::NextPage {
                            // The explicit default is inert.
                            context.note_skipped("w:type");
                        }
                    }
                    None => {
                        context.note_unsupported(feature_other("w:type"));
                    }
                }
            } else {
                // A bare `w:type` is the default.
                context.note_skipped("w:type");
            }
            scanner.skip_content(empty)?;
        }
        "w:lnNumType" => {
            // C3a (G3, law L-LN, measured on the golden masters of
            // the 13 carrier documents): the declaration turns the
            // line numbering on - the element is never inert, a
            // bare one numbers every line at the default gap. The
            // vocabulary serves countBy/restart/distance; an
            // unmeasured restart (`newSection`) keeps the honest
            // reason and the section stays unnumbered.
            let count_by = scanner.attribute_u32(element, "w:countBy")?.unwrap_or(1);
            // LNNUM-DRIFT errata of L-LN4: the default distance is
            // 283tw (0.5cm quantized to the twip), measured exactly
            // on both real carriers and confirmed by the LO distance
            // matrix (0/360/720 all exact) - see
            // `TMP\g3\lnnumdrift\verbale-passo0.md` section 2.
            let distance_tw = scanner
                .attribute_twips(element, "w:distance")?
                .unwrap_or(Twips::new(283));
            let restart = match scanner.attribute(element, "w:restart")?.as_deref() {
                None | Some("continuous") => Some(LineNumberRestart::Continuous),
                Some("newPage") => Some(LineNumberRestart::NewPage),
                _ => None,
            };
            match restart {
                Some(restart) => {
                    props.line_numbering = Some(LineNumbering {
                        count_by,
                        restart,
                        distance_tw,
                    });
                }
                None => {
                    context.note_unsupported(feature_other("w:lnNumType"));
                }
            }
            scanner.skip_content(empty)?;
        }
        "w:textDirection" if scanner.attribute(element, "w:val")?.as_deref() == Some("tbRl") => {
            // L-TBRLPAGE (R-18): the engine turns the page or says why not.
            props.text_direction = Some(crate::TextDirection::TopToBottom);
            scanner.skip_content(empty)?;
        }
        "w:pgBorders" => {
            // h24 (law L-PGBORDERS): the decorative page frame.
            // The measured vocabulary is the four `single` sides
            // with their thickness, offset, color and shadow; any
            // other non-nil style keeps the honest reason.
            props.page_borders = parse_pg_borders(scanner, context, element, empty)?;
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

/// Parse one `w:pgBorders` (h24, law L-PGBORDERS): the offset
/// base (`w:offsetFrom`, ECMA default `text`) and the four
/// sides. A side without `w:val` is counted, never silent (the
/// pBdr law D9); `nil`/`none` is an absent side; only `single`
/// is modeled - any other style keeps the WHOLE element out of
/// the vocabulary with the honest `Feature::Other` reason. An
/// element with no live side declares no frame (no reason).
fn parse_pg_borders(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    empty: bool,
) -> Result<Option<PageBorders>, ModelError> {
    let from_text = scanner.attribute(element, "w:offsetFrom")?.as_deref() != Some("page");
    let mut top = None;
    let mut left = None;
    let mut bottom = None;
    let mut right = None;
    let mut honest = false;
    if !empty {
        let depth = scanner.depth;
        loop {
            let event = scanner.next()?;
            let child_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    context.count_rsid_attributes(&child);
                    let slot = match child.name().as_ref() {
                        "w:top" => &mut top,
                        "w:left" => &mut left,
                        "w:bottom" => &mut bottom,
                        "w:right" => &mut right,
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_content(child_empty)?;
                            continue;
                        }
                        _ => {
                            context.note_unsupported(feature_other(child.name().as_ref()));
                            scanner.skip_content(child_empty)?;
                            continue;
                        }
                    };
                    match parse_pg_side(scanner, &child, context)? {
                        PgSide::Absent => {}
                        PgSide::Nil => *slot = None,
                        PgSide::Single(side) => *slot = Some(side),
                        PgSide::UnmeasuredStyle => honest = true,
                    }
                    scanner.skip_content(child_empty)?;
                }
                Event::End(_) if scanner.depth < depth => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    if honest {
        context.note_unsupported(feature_other("w:pgBorders"));
        return Ok(None);
    }
    if top.is_none() && left.is_none() && bottom.is_none() && right.is_none() {
        return Ok(None);
    }
    Ok(Some(PageBorders {
        from_text,
        top,
        left,
        bottom,
        right,
    }))
}

/// The parse outcome of one `w:pgBorders` side.
enum PgSide {
    /// No `w:val`: nothing to model, counted never silent.
    Absent,
    /// `nil`/`none`: the explicit no-border.
    Nil,
    /// `single`: the modeled stroke.
    Single(PageBorderSide),
    /// Any other style: only `single` is measured.
    UnmeasuredStyle,
}

/// Parse one side element of `w:pgBorders`: the `single` stroke
/// with `w:sz` (eighths of a point), `w:space` (points), the
/// color under the run-color law D7 (mirrored from the pBdr
/// `w:bottom`) and the `w:shadow` flag.
fn parse_pg_side(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    context: &mut ParseContext,
) -> Result<PgSide, ModelError> {
    let Some(value) = scanner.attribute(element, "w:val")? else {
        let name = element.name();
        let name = name.as_ref();
        context.note_skipped(&format!("w:pgBorders/{name}"));
        return Ok(PgSide::Absent);
    };
    match value.as_str() {
        "nil" | "none" => return Ok(PgSide::Nil),
        "single" => {}
        _ => return Ok(PgSide::UnmeasuredStyle),
    }
    let width_eighths = scanner
        .attribute_u32(element, "w:sz")?
        .map(|sz| sz.min(u8::MAX as u32) as u8)
        .unwrap_or(0);
    let space_pt = scanner
        .attribute_u32(element, "w:space")?
        .map(|space| space.min(u8::MAX as u32) as u8)
        .unwrap_or(0);
    // The run-color law D7 on the attribute form (the pBdr
    // mirror): an explicit non-`auto` `w:color` wins, `auto` and
    // an unparsable value leave it undeclared - counted, never
    // silent.
    let color = match scanner.attribute(element, "w:color")? {
        Some(value) if value != "auto" => match rgb(&value) {
            Some(color) => Some(color),
            None => {
                context.note_skipped("w:pgBorders/w:color");
                None
            }
        },
        Some(_) => {
            context.note_skipped("w:pgBorders/w:color");
            None
        }
        None => {
            if scanner.attribute(element, "w:themeColor")?.is_some() {
                context.note_skipped("w:pgBorders/w:color");
            }
            None
        }
    };
    let shadow = on_off_attribute(scanner, element, "w:shadow")?.unwrap_or(false);
    Ok(PgSide::Single(PageBorderSide {
        width_eighths,
        space_pt,
        color,
        shadow,
    }))
}

/// Resolve one `w:headerReference` or `w:footerReference` to the
/// canonical part name via the document relationships (I-01). The
/// part content itself is parsed with R-09, post-MVP.
fn parse_header_footer_reference(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    props: &mut SectionProps,
) -> Result<(), ModelError> {
    let Some(id) = scanner.attribute(element, "r:id")? else {
        return Ok(());
    };
    let Some(relationship) = context.relationship(&id) else {
        // Dangling r:id: nothing to reference (documented gap in
        // the T07 report).
        return Ok(());
    };
    let target = relationship.target.clone();
    let kind = scanner.attribute(element, "w:type")?;
    let is_header = element.name().as_ref() == "w:headerReference";
    let headers = &mut props.headers_footers;
    match (is_header, kind.as_deref()) {
        (true, Some("even")) => headers.even_header = Some(target),
        (true, Some("first")) => headers.first_header = Some(target),
        (true, _) => headers.default_header = Some(target),
        (false, Some("even")) => headers.even_footer = Some(target),
        (false, Some("first")) => headers.first_footer = Some(target),
        (false, _) => headers.default_footer = Some(target),
    }
    Ok(())
}
