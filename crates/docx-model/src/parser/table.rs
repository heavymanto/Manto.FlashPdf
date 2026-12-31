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

//! The `w:tbl` subtree parser (task T17a, interface I-02
//! amendment): the measured table vocabulary of the campaign
//! "50 uguali" (T17 passo 0 census) enters the model - grid,
//! rows, cells with span/vMerge/shd/tcW and cell paragraphs
//! reusing the paragraph parser.
//!
//! The vocabulary gate keeps `Feature::Table` for everything
//! outside the measured subset (autofit, missing grid, the
//! unmodeled `w:trPr` children like hidden, cell properties
//! like vAlign/tcBorders, nesting, a sectPr inside a cell): the
//! structure is still parsed - the note marks the fallback, it
//! never drops content. Since T28c the measured row properties
//! (`w:trHeight`, `w:tblHeader`) are in the vocabulary, and since
//! L-ATSPLIT so is `w:cantSplit`; since T28j
//! so are the direct table properties (`w:tblBorders`, `w:tblInd`,
//! `w:tblCellMar`; `w:tblCaption` is benign).

use quick_xml::events::{BytesStart, Event};

use mantoconvert_units::Twips;

use crate::error::ModelError;
use crate::run::Color;
use crate::table::{
    Border, BorderStyle, CellBorderDecls, CellMarginDecls, FloatSide, FloatingTableProps,
    HeightRule, HorzAnchor, Table, TableAlignment, TableBorders, TableCell, TableLook, TableRow,
    TableWidth, TextDirection, TrHeight, VAlign, VMerge, VertAnchor,
};
use crate::unsupported::Feature;

use super::paragraph::parse_paragraph;
use super::run::rgb;
use super::{ParseContext, Scanner, feature_other, is_allowlisted, on_off};

/// Parse a `w:tbl` whose start tag was just read into the typed
/// table structure. The caller owns the resulting `Block::Table`.
/// The wrapper tracks the nesting depth (T28n): the pct width law
/// is top-level only.
pub(crate) fn parse_table(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<Table, ModelError> {
    context.table_depth += 1;
    let result = parse_table_inner(scanner, context, empty);
    context.table_depth -= 1;
    result
}

fn parse_table_inner(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<Table, ModelError> {
    let mut table = Table::default();
    let mut short = Vec::new();
    // The fixed-layout flag: the census has `tblLayout=fixed` on
    // all 98 tables; without it the layout is content-driven (the
    // ECMA default) and outside the subset.

    if !empty {
        loop {
            let event = scanner.next()?;
            let element_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "w:tblPr" => {
                            parse_tblpr(scanner, context, element_empty, &mut table)?;
                        }
                        "w:tblGrid" => {
                            parse_tblgrid(scanner, context, element_empty, &mut table)?;
                        }
                        "w:tr" => {
                            let (row, left_out) = parse_tr(scanner, context, element_empty)?;
                            table.rows.push(row);
                            short.push(left_out);
                        }
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_content(element_empty)?;
                        }
                        name => {
                            context.note_unsupported(feature_other(name));
                            scanner.skip_content(element_empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "w:tbl" => break,
                Event::Eof => return Err(scanner.xml_error()),
                // Whitespace and comments between rows.
                _ => {}
            }
        }
    }

    // L-ROWJC (R-19): without an alignment of its own the table takes that
    // of the last row that declares one.
    let of_rows = short.iter().rev().find_map(|row| row.alignment);
    match table.props.alignment {
        Some(_) if of_rows.is_some() => context.note_skipped("w:trPr/w:jc"),
        Some(_) => {}
        None => table.props.alignment = of_rows,
    }

    for (row, left_out) in table.rows.iter_mut().zip(short) {
        fill_short_row(row, left_out, table.grid.len());
    }

    // The vocabulary gate: without a declared grid there is no
    // geometry (law L1: the column boundaries are the grid cumsum).
    // DOCX-NEW causa 11 (law L-AUTOFIT-GRID): a non-fixed layout no
    // longer keeps the reason - an autofit table WITH a declared
    // grid renders on the grid (measured on the L2-23 golden: the
    // cell marker sits exactly at the declared boundary). The
    // content-driven algorithm of a gridless autofit stays out of
    // the perimeter (the empty-grid reason below owns it).
    if table.grid.is_empty() {
        context.note_unsupported(Feature::Table);
    }
    Ok(table)
}

/// L-SHORTROW (R-19): a row covers the whole grid. The columns it declares
/// as left out become absent cells; a row that is short without saying so
/// widens its last cell.
fn fill_short_row(row: &mut TableRow, left_out: LeftOut, columns: usize) {
    let covered = row.cells.iter().fold(0usize, |sum, cell| {
        sum.saturating_add(cell.grid_span.max(1) as usize)
    });
    let room = columns.saturating_sub(covered);
    let before = (left_out.before as usize).min(room);
    let after = room - before;
    let absent = |span: usize| TableCell {
        grid_span: span as u32,
        shd_declared: true,
        absent: true,
        ..empty_cell()
    };
    if after > 0 {
        if left_out.after > 0 {
            row.cells.push(absent(after));
        } else if let Some(last) = row.cells.last_mut() {
            last.grid_span = last.grid_span.max(1) + after as u32;
        }
    }
    if before > 0 && !row.cells.is_empty() {
        row.cells.insert(0, absent(before));
    }
}

/// The grid columns a row declares as left out at its two ends, and the
/// alignment it declares for its table.
#[derive(Default)]
struct LeftOut {
    before: u32,
    after: u32,
    alignment: Option<TableAlignment>,
}

/// The alignment a `w:jc` names, `None` for an unknown one.
fn table_alignment(value: &str) -> Option<TableAlignment> {
    match value {
        "left" | "start" => Some(TableAlignment::Left),
        "center" => Some(TableAlignment::Center),
        "right" | "end" => Some(TableAlignment::Right),
        _ => None,
    }
}

/// A cell that declares nothing.
fn empty_cell() -> TableCell {
    TableCell {
        grid_span: 1,
        v_merge: VMerge::None,
        shd: None,
        solid_shd: None,
        shd_declared: false,
        width: TableWidth::Auto,
        borders: CellBorderDecls::default(),
        cell_margins: CellMarginDecls::default(),
        v_align: VAlign::Top,
        text_direction: None,
        absent: false,
        content: Vec::new(),
    }
}

/// The `w:tblPr` children: style reference, width, layout flag
/// and - since T28j - the direct borders, indent and cell margins
/// of the DOCK-ADV documents. Everything else is outside the
/// measured subset and notes `Feature::Table`.
fn parse_tblpr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    table: &mut Table,
) -> Result<(), ModelError> {
    if !empty {
        loop {
            let event = scanner.next()?;
            let element_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    match child.name().as_ref() {
                        "w:tblStyle" => {
                            table.style_id = scanner.attribute(&child, "w:val")?;
                        }
                        "w:tblW" => {
                            table.props.width = parse_width(scanner, context, &child, true)?;
                        }
                        "w:tblLayout" => {
                            // DOCX-NEW causa 11 (L-AUTOFIT-GRID): the
                            // layout flag is gone - a non-fixed layout
                            // with a grid renders on the grid.
                            scanner.skip_content(element_empty)?;
                        }
                        // DOCX-NEW causa 12 (law L-TBLJC): the table
                        // alignment parses into the vocabulary -
                        // `start` reads as left and `end` as right
                        // (measured on the L2-18 golden: start at
                        // 77.75 like left, end at 241.35 like
                        // right); an unknown value keeps the honest
                        // `Feature::Table` reason.
                        "w:jc" => {
                            let value = scanner.attribute(&child, "w:val")?;
                            table.props.alignment = value.as_deref().and_then(table_alignment);
                            if table.props.alignment.is_none() {
                                context.note_unsupported(Feature::Table);
                            }
                        }
                        // T28j law L1: the direct border sides fill
                        // the props verbatim; the resolver fuses
                        // them over the style chain, per side, `none`
                        // included.
                        "w:tblBorders" => {
                            parse_tblborders(
                                scanner,
                                context,
                                element_empty,
                                &mut table.props.borders,
                            )?;
                        }
                        // T28j law L4: the direct indent, dxa.
                        "w:tblInd" => {
                            table.props.indent = parse_dxa_value(scanner, context, &child)?;
                        }
                        // T28j law L5: the direct cell margins, per
                        // side.
                        "w:tblCellMar" => {
                            parse_tblcellmar(
                                scanner,
                                context,
                                element_empty,
                                &mut table.props.cell_margins,
                            )?;
                        }
                        // T28h law L1 / G3 L-PGFLOAT: the floating
                        // placement. The measured vocabulary parses
                        // (the page anchors at the body top level);
                        // anything else (an active textWrapping, a
                        // nested or `tblpXSpec`-qualified page
                        // anchor) keeps the honest Feature::Table
                        // reason.
                        "w:tblpPr" => {
                            parse_tblppr(scanner, context, &child, table)?;
                        }
                        // DOCX-NEW2 causa C5a (laws L-BAND1..3): the
                        // conditional-format selection flags. The
                        // element parses wholesale - every flag
                        // absent from a PRESENT element reads as
                        // off, and the bands stay enabled unless
                        // `w:noHBand`/`w:noVBand` say otherwise
                        // (Word's default for a present look).
                        "w:tblLook" => {
                            let flag = |name: &str| -> Result<bool, ModelError> {
                                Ok(matches!(
                                    scanner.attribute(&child, name)?.as_deref(),
                                    Some("1") | Some("true") | Some("on")
                                ))
                            };
                            table.props.look = TableLook {
                                first_row: flag("w:firstRow")?,
                                last_row: flag("w:lastRow")?,
                                first_col: flag("w:firstColumn")?,
                                last_col: flag("w:lastColumn")?,
                                no_h_band: flag("w:noHBand")?,
                                no_v_band: flag("w:noVBand")?,
                            };
                            scanner.skip_content(element_empty)?;
                        }
                        // L-TBLPR-SHD (G3 lotto 33, MICRO-L5-199):
                        // the table-level shading is INERT in the
                        // measured reference - the LO probe
                        // (`TMP/g3/wt-micro199/p0/lo-shd2`, cases
                        // A/B/C) and the L5-199 golden agree: with a
                        // conditional style the bands paint alone,
                        // with a plain style or no style nothing
                        // paints, and the certificate's FFE0A3
                        // appears nowhere in the 73-page golden. The
                        // `clear` form joins the benign vocabulary
                        // (the `w:docGrid` precedent of T14: skip +
                        // count, never a reason); every other
                        // `w:val` stays honest.
                        "w:shd" => {
                            let val = scanner.attribute(&child, "w:val")?;
                            if val.as_deref() == Some("clear") || val.is_none() {
                                context.note_skipped("w:shd");
                            } else {
                                context.note_unsupported(Feature::Table);
                            }
                            scanner.skip_content(element_empty)?;
                        }
                        // L4-104 (verbatim black-box): every floating
                        // table carries `w:tblOverlap w:val="never"`,
                        // the ECMA default for a floating table, a
                        // no-op in the reference. `overlap` stays
                        // honest (unmeasured).
                        "w:tblOverlap" => {
                            let val = scanner.attribute(&child, "w:val")?;
                            if val.as_deref() == Some("never") {
                                context.note_skipped("w:tblOverlap");
                            } else {
                                context.note_unsupported(Feature::Table);
                            }
                            scanner.skip_content(element_empty)?;
                        }
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_content(element_empty)?;
                        }
                        // Any other table property is outside the
                        // measured vocabulary.
                        _ => {
                            context.note_unsupported(Feature::Table);
                            scanner.skip_content(element_empty)?;
                        }
                    }
                }
                Event::End(end) if end.name().as_ref() == "w:tblPr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(())
}

/// One `w:tblpPr` (T28h law L1, T28x-f): the measured vocabulary of
/// the floating tables parses into `TableProps.floating`;
/// everything outside (an active `w:textWrapping`) keeps the honest
/// `Feature::Table` reason and leaves the table in flow. T28x-f: an
/// explicit `w:tblpX` joins the vocabulary - the TOP-LEVEL law
/// shifts the border left by it (the letter 013749590 probe: tblpX
/// -176/0/+300 move the border linearly); the NESTED law keeps
/// ignoring it (the T28h clamp reads the host cell box, zero
/// nested tblpX instances in the park). G3 (law L-PGFLOAT): the
/// PAGE anchors join the vocabulary at the BODY TOP LEVEL - the
/// page-edge X origin (with a numeric `tblpX`) and the page-top Y
/// anchor; nested, part and `tblpXSpec`-qualified page anchors
/// keep the honest reason.
fn parse_tblppr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    table: &mut Table,
) -> Result<(), ModelError> {
    let tblp_x = scanner.attribute_twips(element, "w:tblpX")?;
    // G3 (law L-PGFLOAT): the page anchors are vocabulary at the
    // BODY TOP LEVEL only - the measured laws read the page origin
    // of a table the paginator places itself. A page anchor NESTED
    // in a cell (the T28h law measured text/paragraph/margin) or in
    // a header/footer part keeps the honest reason. A page-anchored
    // table inside a TEXTBOX parses with the same body context
    // (`table_depth` 1 there too) and keeps the box's in-flow
    // placement - zero instances in the park, a declared
    // approximation.
    let body_top = !context.is_part() && context.table_depth == 1;
    let vert = match scanner.attribute(element, "w:vertAnchor")?.as_deref() {
        Some("text") => Some(VertAnchor::Text),
        Some("paragraph") => Some(VertAnchor::Paragraph),
        Some("margin") => Some(VertAnchor::Margin),
        // G3 (law L-PGFLOAT): the page-top Y anchor.
        Some("page") if body_top => Some(VertAnchor::Page),
        _ => None,
    };
    let horz_attribute = scanner.attribute(element, "w:horzAnchor")?;
    let horz = match horz_attribute.as_deref() {
        Some("margin") => Some(HorzAnchor::Margin),
        // G3 (law L-PGFLOAT): the page-edge X origin - a numeric
        // `tblpX` only (the `tblpXSpec` qualification of the L4-142
        // carrier stays honest).
        Some("page") if body_top && tblp_x.is_some() => Some(HorzAnchor::Page),
        _ => None,
    };
    let wrapping = scanner
        .attribute(element, "w:textWrapping")?
        .is_some_and(|w| w != "none");
    if wrapping {
        context.note_unsupported(Feature::Table);
        return Ok(());
    }
    // DOCX-NEW causa 16 (law L-PARTTBLFLOAT, errata of the
    // L-TBLPPR-NOHORZ reading): a `w:tblpPr` whose `w:horzAnchor` is
    // ABSENT (the ECMA default anchors the column) splits by
    // context. In a header/footer PART a `vertAnchor="text"` table
    // FLOATS out of the part's text stack with the anchor-text X
    // base (measured black-box on the L3-27 golden, probes
    // `probe_c16_law*.py`: top = the anchor paragraph's line top +
    // tblpY - v7/v11, the rows grow below an immovable top; border =
    // anchor text left - first cellMar + tblpX - v13 linear; without
    // an anchor paragraph LO renders nothing - v4). The L4-95 header
    // carries the same shape (tblpY -27). Everything else stays IN
    // FLOW, no reason (the body keeps the causa-16 law: the v14
    // probe renders the in-flow border at the filo, tblpY plays no
    // role, zero corpus instances; a part `vertAnchor` other than
    // "text" is an unmeasured lacuna). A page-anchored PART table
    // (L-PGFLOAT gates the vocabulary to the body top level) and
    // any other unknown `horzAnchor` value keep the honest reason.
    if horz_attribute.is_none() {
        let tblp_y_negative = scanner
            .attribute_twips(element, "w:tblpY")?
            .is_some_and(|y| y.get() < 0);
        if context.is_part() && vert == Some(VertAnchor::Text) {
            table.props.floating = Some(FloatingTableProps {
                vert_anchor: VertAnchor::Text,
                horz_anchor: HorzAnchor::AnchorText,
                tblp_x,
                tblp_x_spec_center: false,
                tblp_x_spec_side: None,
                tblp_y: scanner
                    .attribute_twips(element, "w:tblpY")?
                    .unwrap_or_default(),
                left_from_text: scanner.attribute_twips(element, "w:leftFromText")?,
                right_from_text: scanner.attribute_twips(element, "w:rightFromText")?,
                bottom_from_text: scanner.attribute_twips(element, "w:bottomFromText")?,
                horz_anchor_absent: false,
            });
        } else if !context.is_part()
            && body_top
            && vert == Some(VertAnchor::Text)
            && tblp_y_negative
        {
            table.props.floating = Some(FloatingTableProps {
                vert_anchor: VertAnchor::Text,
                horz_anchor: HorzAnchor::Margin,
                tblp_x,
                tblp_x_spec_center: false,
                tblp_x_spec_side: None,
                tblp_y: scanner
                    .attribute_twips(element, "w:tblpY")?
                    .unwrap_or_default(),
                left_from_text: scanner.attribute_twips(element, "w:leftFromText")?,
                right_from_text: scanner.attribute_twips(element, "w:rightFromText")?,
                bottom_from_text: scanner.attribute_twips(element, "w:bottomFromText")?,
                horz_anchor_absent: true,
            });
        } else if body_top && vert == Some(VertAnchor::Text) {
            // Law L-FLOATBESIDE: the engine floats it when the text
            // has room beside it and keeps it in flow otherwise.
            table.props.floating = Some(FloatingTableProps {
                vert_anchor: VertAnchor::Text,
                horz_anchor: HorzAnchor::AnchorText,
                tblp_x,
                tblp_x_spec_center: false,
                tblp_x_spec_side: None,
                tblp_y: scanner
                    .attribute_twips(element, "w:tblpY")?
                    .unwrap_or_default(),
                left_from_text: scanner.attribute_twips(element, "w:leftFromText")?,
                right_from_text: scanner.attribute_twips(element, "w:rightFromText")?,
                bottom_from_text: scanner.attribute_twips(element, "w:bottomFromText")?,
                horz_anchor_absent: true,
            });
        }
        return Ok(());
    }
    if vert.is_none() || horz.is_none() {
        context.note_unsupported(Feature::Table);
        return Ok(());
    }
    // L-TBLPXSPEC: `w:tblpXSpec="center"` (margin-anchored, body top
    // level, no `w:tblpX`) centres on the text column.
    let spec = scanner
        .attribute(element, "w:tblpXSpec")?
        .filter(|_| body_top && horz == Some(HorzAnchor::Margin));
    let tblp_x_spec_center = tblp_x.is_none() && spec.as_deref() == Some("center");
    // L-FLOATSIDE: `inside` and `outside` are not measured on both pages.
    let tblp_x_spec_side = match spec.as_deref() {
        Some("left") => Some(FloatSide::Left),
        Some("right") => Some(FloatSide::Right),
        _ => None,
    };
    table.props.floating = Some(FloatingTableProps {
        vert_anchor: vert.expect("checked above"),
        horz_anchor: horz.expect("checked above"),
        tblp_x,
        tblp_x_spec_center,
        tblp_x_spec_side,
        tblp_y: scanner
            .attribute_twips(element, "w:tblpY")?
            .unwrap_or_default(),
        left_from_text: scanner.attribute_twips(element, "w:leftFromText")?,
        right_from_text: scanner.attribute_twips(element, "w:rightFromText")?,
        bottom_from_text: scanner.attribute_twips(element, "w:bottomFromText")?,
        horz_anchor_absent: false,
    });
    Ok(())
}

/// One `w:tblBorders` (T28j): the six sides, each optional. The
/// parse laws mirror the style-side parser of T17b
/// (`docx-styles`, `parse_tblborders`) so a direct declaration and
/// a style declaration of the same XML carry the same value.
fn parse_tblborders(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    borders: &mut TableBorders,
) -> Result<(), ModelError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(child) | Event::Empty(child) => {
                let side = parse_table_border(scanner, context, &child)?;
                match child.name().as_ref() {
                    "w:top" => borders.top = side,
                    "w:left" => borders.left = side,
                    "w:bottom" => borders.bottom = side,
                    "w:right" => borders.right = side,
                    "w:insideH" => borders.inside_h = side,
                    "w:insideV" => borders.inside_v = side,
                    _ => {
                        context.note_unsupported(Feature::Table);
                    }
                }
                scanner.skip_content(element_empty)?;
            }
            Event::End(end) if end.name().as_ref() == "w:tblBorders" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One side of a `w:tblBorders` (T28j): the style value, size and
/// color carry (the T17b law mirrored); a nonzero `w:space` (gap
/// 6) and a bare `w:themeColor` (D7 mirrored) note the honest
/// `Feature::Table`. A side without `w:val` declares nothing. The
/// ECMA default of a missing `w:sz` is 4 eighths (0.5pt).
fn parse_table_border(
    scanner: &Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
) -> Result<Option<Border>, ModelError> {
    let Some(value) = scanner.attribute(element, "w:val")? else {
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
    let size_eighths = scanner.attribute_u32(element, "w:sz")?.unwrap_or(4);
    // D7 mirrored: an explicit non-`auto` `w:color` wins; a bare
    // themeColor notes, the color stays undeclared.
    let color = match scanner.attribute(element, "w:color")? {
        Some(value) if value != "auto" => match rgb(&value) {
            Some(color) => Some(color),
            None => {
                context.note_unsupported(Feature::Table);
                None
            }
        },
        _ => {
            if scanner.attribute(element, "w:themeColor")?.is_some() {
                context.note_unsupported(Feature::Table);
            }
            None
        }
    };
    // Gap 6: the measured vocabulary carries `w:space` = 0 only.
    if scanner.attribute_u32(element, "w:space")?.unwrap_or(0) != 0 {
        context.note_unsupported(Feature::Table);
    }
    Ok(Some(Border {
        style,
        size_eighths,
        color,
    }))
}

/// One `w:tblCellMar` (T28j): the four sides, each optional.
fn parse_tblcellmar(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    margins: &mut CellMarginDecls,
) -> Result<(), ModelError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(child) | Event::Empty(child) => {
                let margin = parse_dxa_value(scanner, context, &child)?;
                match child.name().as_ref() {
                    "w:top" => margins.top = margin,
                    "w:left" => margins.left = margin,
                    "w:bottom" => margins.bottom = margin,
                    "w:right" => margins.right = margin,
                    _ => {
                        context.note_unsupported(Feature::Table);
                    }
                }
                scanner.skip_content(element_empty)?;
            }
            Event::End(end) if end.name().as_ref() == "w:tblCellMar" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:tblInd` or cell-margin side: a dxa (or untyped, the
/// ECMA default) width carries; a percentage notes the honest
/// `Feature::Table` and declares nothing. A side without `w:w`
/// declares nothing.
fn parse_dxa_value(
    scanner: &Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
) -> Result<Option<mantoconvert_units::Twips>, ModelError> {
    match scanner.attribute(element, "w:type")?.as_deref() {
        Some("pct") => {
            context.note_unsupported(Feature::Table);
            Ok(None)
        }
        _ => Ok(scanner.attribute_twips(element, "w:w")?),
    }
}

/// A `w:tblW`/`w:tcW` value: auto (or missing type), dxa, or a
/// percentage (T28n: vocabulary - the raw 50ths value crosses
/// verbatim, the quantization belongs to the engine geometry). A
/// percentage `w:tblW` on a NESTED table keeps the honest
/// `Feature::Table` (the measured law W1-W3 is top-level); a
/// percentage `w:tcW` is inert under fixed layout (law W4) and
/// never notes. A value-less percentage declares nothing.
fn parse_width(
    scanner: &Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
    table_level: bool,
) -> Result<TableWidth, ModelError> {
    let kind = scanner.attribute(element, "w:type")?;
    match kind.as_deref() {
        Some("dxa") => {
            let value = scanner.attribute_twips(element, "w:w")?;
            Ok(TableWidth::Fixed(value.unwrap_or_default()))
        }
        Some("pct") => {
            if table_level && context.table_depth > 1 {
                context.note_unsupported(Feature::Table);
            }
            Ok(scanner
                .attribute_u32(element, "w:w")?
                .map_or(TableWidth::Auto, TableWidth::Percent))
        }
        _ => Ok(TableWidth::Auto),
    }
}

/// The `w:tblGrid`: one declared width per grid column, verbatim
/// (law L1 - the sum is never assumed to be the text width).
fn parse_tblgrid(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    table: &mut Table,
) -> Result<(), ModelError> {
    if !empty {
        loop {
            let event = scanner.next()?;
            let element_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    match child.name().as_ref() {
                        "w:gridCol" => {
                            match scanner.attribute_twips(&child, "w:w")? {
                                Some(width) => table.grid.push(width),
                                // A column without a declared width
                                // has no geometry: honest fallback.
                                None => {
                                    context.note_unsupported(Feature::Table);
                                    table.grid.push(Default::default());
                                }
                            }
                        }
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_content(element_empty)?;
                        }
                        _ => {
                            context.note_unsupported(Feature::Table);
                            scanner.skip_content(element_empty)?;
                        }
                    }
                }
                Event::End(end) if end.name().as_ref() == "w:tblGrid" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(())
}

/// One `w:tr`: its cells, in order. The `w:trPr` children of the
/// measured vocabulary (T28c, I-02 amendment) enter the row:
/// `w:trHeight` (laws L1-L4/L7) and `w:tblHeader` (laws L5/L6).
fn parse_tr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<(TableRow, LeftOut), ModelError> {
    let mut row = TableRow::default();
    let mut left_out = LeftOut::default();
    let mut exceptions = RowExceptions::default();
    if !empty {
        loop {
            let event = scanner.next()?;
            let element_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => match child.name().as_ref() {
                    "w:tc" => {
                        let cell = parse_tc(scanner, context, element_empty)?;
                        row.cells.push(cell);
                    }
                    "w:trPr" => {
                        parse_trpr(scanner, context, element_empty, &mut row, &mut left_out)?;
                    }
                    "w:tblPrEx" if !element_empty => {
                        exceptions = parse_tblprex(scanner, context)?;
                    }
                    name if is_allowlisted(name) => {
                        context.note_skipped(name);
                        scanner.skip_content(element_empty)?;
                    }
                    name => {
                        context.note_unsupported(feature_other(name));
                        scanner.skip_content(element_empty)?;
                    }
                },
                Event::End(end) if end.name().as_ref() == "w:tr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    for cell in &mut row.cells {
        exceptions.settle(cell);
    }
    Ok((row, left_out))
}

/// The table properties one row redefines (law L-ROWEXCEPT, R-19).
#[derive(Default)]
struct RowExceptions {
    borders: TableBorders,
    cell_margins: CellMarginDecls,
}

impl RowExceptions {
    /// Every cell of the row takes the four outer sides, whatever its
    /// column, and the margins; what the cell declares wins. The inside
    /// borders of the exceptions draw nothing (measured).
    fn settle(&self, cell: &mut TableCell) {
        for (own, side) in [
            (&mut cell.borders.top, &self.borders.top),
            (&mut cell.borders.left, &self.borders.left),
            (&mut cell.borders.bottom, &self.borders.bottom),
            (&mut cell.borders.right, &self.borders.right),
        ] {
            if own.is_none() {
                own.clone_from(side);
            }
        }
        let (own, row) = (&mut cell.cell_margins, &self.cell_margins);
        own.top = own.top.or(row.top);
        own.left = own.left.or(row.left);
        own.bottom = own.bottom.or(row.bottom);
        own.right = own.right.or(row.right);
    }
}

/// One `w:tblPrEx`: the borders and the cell margins. The width, the
/// alignment and the indent of a single row change nothing (measured).
fn parse_tblprex(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
) -> Result<RowExceptions, ModelError> {
    let mut exceptions = RowExceptions::default();
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(child) | Event::Empty(child) => match child.name().as_ref() {
                "w:tblBorders" => {
                    parse_tblborders(scanner, context, empty, &mut exceptions.borders)?;
                }
                "w:tblCellMar" => {
                    parse_tblcellmar(scanner, context, empty, &mut exceptions.cell_margins)?;
                }
                "w:tblW" | "w:jc" | "w:tblInd" | "w:tblLayout" => scanner.skip_content(empty)?,
                _ => {
                    context.note_unsupported(Feature::Table);
                    scanner.skip_content(empty)?;
                }
            },
            Event::End(end) if end.name().as_ref() == "w:tblPrEx" => return Ok(exceptions),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:trPr` (T28c): the measured children fill the row, every
/// other child (hidden, ...) keeps the honest
/// `Feature::Table` reason - the note marks the fallback, it never
/// drops the row.
fn parse_trpr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    row: &mut TableRow,
    left_out: &mut LeftOut,
) -> Result<(), ModelError> {
    if !empty {
        loop {
            let event = scanner.next()?;
            let element_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    match child.name().as_ref() {
                        "w:trHeight" => {
                            // The value saturates at the i32 bounds
                            // (the sz/space precedent: an absurd
                            // declaration is clamped, never a parse
                            // error). A missing `w:val` is a zero
                            // declaration - inert for atLeast (law
                            // L2), typed for exact.
                            let val = match scanner.attribute(&child, "w:val")? {
                                Some(value) => value
                                    .parse::<i64>()
                                    .map(|n| n.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
                                    .map_err(|_| scanner.xml_error())?,
                                None => 0,
                            };
                            // Law L7: an absent `w:hRule` is
                            // atLeast (the ECMA-376 default).
                            let rule = match scanner.attribute(&child, "w:hRule")?.as_deref() {
                                None | Some("atLeast") => HeightRule::AtLeast,
                                Some("exact") => HeightRule::Exact,
                                Some("auto") => HeightRule::Auto,
                                Some(_) => {
                                    // An unknown rule is unmodeled
                                    // behavior: honest reason, the
                                    // height stays undeclared.
                                    context.note_unsupported(Feature::Table);
                                    scanner.skip_content(element_empty)?;
                                    continue;
                                }
                            };
                            row.tr_height = Some(TrHeight {
                                val: Twips::new(val),
                                rule,
                            });
                            scanner.skip_content(element_empty)?;
                        }
                        "w:tblHeader" => {
                            // ST_OnOff (R-01 par. 4.5): a bare
                            // element means on, `w:val="0"` is an
                            // explicit off.
                            row.tbl_header = on_off(scanner, &child)?;
                            scanner.skip_content(element_empty)?;
                        }
                        // L-SHORTROW (R-19): the columns left out; their
                        // width is the one of the grid.
                        name @ ("w:gridBefore" | "w:gridAfter") => {
                            let count = scanner.attribute(&child, "w:val")?;
                            let count = count.and_then(|n| n.parse().ok()).unwrap_or(0);
                            if name == "w:gridBefore" {
                                left_out.before = count;
                            } else {
                                left_out.after = count;
                            }
                            scanner.skip_content(element_empty)?;
                        }
                        "w:wBefore" | "w:wAfter" => scanner.skip_content(element_empty)?,
                        // L-ATSPLIT (G3, verbale section A, probe
                        // m4cantsp): the atomicity co-requirement -
                        // a carrying row moves whole to the next
                        // page. The tblHeader ST_OnOff precedent.
                        "w:cantSplit" => {
                            row.cant_split = on_off(scanner, &child)?;
                            scanner.skip_content(element_empty)?;
                        }
                        // L-ROWJC (R-19): it speaks for the table.
                        "w:jc" => {
                            let value = scanner.attribute(&child, "w:val")?;
                            left_out.alignment = value.as_deref().and_then(table_alignment);
                            if left_out.alignment.is_none() {
                                context.note_skipped("w:trPr/w:jc");
                            }
                            scanner.skip_content(element_empty)?;
                        }
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_content(element_empty)?;
                        }
                        _ => {
                            context.note_unsupported(Feature::Table);
                            scanner.skip_content(element_empty)?;
                        }
                    }
                }
                Event::End(end) if end.name().as_ref() == "w:trPr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(())
}

/// One `w:tc`: its properties and its content - paragraphs reusing
/// the paragraph parser, nested tables parsed and reported.
fn parse_tc(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<TableCell, ModelError> {
    let mut cell = empty_cell();
    if !empty {
        loop {
            let event = scanner.next()?;
            let element_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    match child.name().as_ref() {
                        "w:tcPr" => {
                            parse_tcpr(scanner, context, element_empty, &mut cell)?;
                        }
                        "w:p" => {
                            let (paragraph, section_props) =
                                parse_paragraph(scanner, context, element_empty)?;
                            // A section break inside a cell is legal
                            // OOXML and outside the subset: noted,
                            // the body section it would close is
                            // not closed.
                            if section_props.is_some() {
                                context.note_unsupported(Feature::Table);
                            }
                            cell.content
                                .push(crate::document::Block::Paragraph(paragraph));
                        }
                        "w:tbl" => {
                            // T22b: nesting is inside the perimeter -
                            // parsed, no reason stands for a
                            // well-formed nested table. The
                            // grid-less and autofit notes stay with
                            // `parse_table` (the shape laws).
                            let nested = parse_table(scanner, context, element_empty)?;
                            cell.content.push(crate::document::Block::Table(nested));
                        }
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_content(element_empty)?;
                        }
                        name => {
                            context.note_unsupported(feature_other(name));
                            scanner.skip_content(element_empty)?;
                        }
                    }
                }
                Event::End(end) if end.name().as_ref() == "w:tc" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(cell)
}

/// The `w:tcPr` children in the measured vocabulary: width, span,
/// vertical merge, shading and - since T28k - the cell-level
/// borders and margins. Everything else notes `Feature::Table`.
fn parse_tcpr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    cell: &mut TableCell,
) -> Result<(), ModelError> {
    if !empty {
        loop {
            let event = scanner.next()?;
            let element_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(child) | Event::Empty(child) => {
                    match child.name().as_ref() {
                        "w:tcW" => {
                            cell.width = parse_width(scanner, context, &child, false)?;
                        }
                        "w:gridSpan" => {
                            if let Some(span) = scanner.attribute_u32(&child, "w:val")? {
                                cell.grid_span = span;
                            }
                        }
                        "w:vMerge" => {
                            // ECMA-376: a bare `w:vMerge` continues
                            // the merge of the cell above.
                            cell.v_merge = match scanner.attribute(&child, "w:val")?.as_deref() {
                                Some("restart") => VMerge::Restart,
                                _ => VMerge::Continue,
                            };
                        }
                        // T28k law L1: the cell-level border sides
                        // fill the cell verbatim; the engine fuses
                        // them with the table sides per position.
                        "w:tcBorders" => {
                            parse_tcborders(scanner, context, element_empty, &mut cell.borders)?;
                        }
                        // T28k law L5: the cell-level margins, per
                        // side.
                        "w:tcMar" => {
                            parse_tcmar(scanner, context, element_empty, &mut cell.cell_margins)?;
                        }
                        "w:shd" => {
                            // `clear` + a hex fill is the measured
                            // shading (law L6); the val default is
                            // clear, `auto` or a missing fill is no
                            // shading. G3 (law L-SOLIDSHD): `solid`
                            // paints the whole cell box with the
                            // `w:color` color (auto or missing =
                            // black, resolved here) - the `w:fill`
                            // attribute does not participate (the
                            // L2-025 black title band). G3 (law
                            // L-SHD-SET, matrix T18): ANY explicit
                            // `w:shd` declares the cell's own
                            // background - even clear/auto - and
                            // suppresses every conditional fill.
                            cell.shd_declared = true;
                            let val = scanner
                                .attribute(&child, "w:val")?
                                .unwrap_or_else(|| "clear".to_owned());
                            if val == "solid" {
                                let color = scanner.attribute(&child, "w:color")?;
                                cell.solid_shd = Some(match color.as_deref() {
                                    Some(hex) if hex != "auto" => {
                                        rgb(hex).unwrap_or(Color { r: 0, g: 0, b: 0 })
                                    }
                                    _ => Color { r: 0, g: 0, b: 0 },
                                });
                            } else if let Some(permille) = pattern_permille(&val) {
                                let color = scanner.attribute(&child, "w:color")?;
                                let fill = scanner.attribute(&child, "w:fill")?;
                                cell.shd = Some(blend(
                                    color.as_deref().and_then(rgb).unwrap_or(Color {
                                        r: 0,
                                        g: 0,
                                        b: 0,
                                    }),
                                    fill.as_deref().and_then(rgb).unwrap_or(Color {
                                        r: 255,
                                        g: 255,
                                        b: 255,
                                    }),
                                    permille,
                                ));
                            } else if val != "clear" {
                                context.note_unsupported(Feature::Table);
                            } else if let Some(fill) = scanner.attribute(&child, "w:fill")?
                                && fill != "auto"
                            {
                                cell.shd = rgb(&fill);
                                if cell.shd.is_none() {
                                    context.note_unsupported(Feature::Table);
                                }
                            }
                        }
                        name if is_allowlisted(name) => {
                            context.note_skipped(name);
                            scanner.skip_content(element_empty)?;
                        }
                        // T28f law VF4: the cell's vertical
                        // alignment enters the vocabulary - `top`
                        // is the default no-op, an unknown value
                        // keeps the honest reason and reads Top.
                        // C3c (G3, law L-BTLR): the text direction
                        // joins it - `btLr` is the measured rotated
                        // flow, `lrTb` the plain default, anything
                        // else keeps the honest `Feature::Table`.
                        "w:textDirection" => {
                            cell.text_direction =
                                match scanner.attribute(&child, "w:val")?.as_deref() {
                                    Some("btLr") => Some(TextDirection::BottomToTop),
                                    Some("tbRl") => Some(TextDirection::TopToBottom),
                                    Some("lrTb") => None,
                                    _ => {
                                        context.note_unsupported(Feature::Table);
                                        None
                                    }
                                };
                            scanner.skip_content(element_empty)?;
                        }
                        "w:vAlign" => {
                            cell.v_align = match scanner.attribute(&child, "w:val")?.as_deref() {
                                Some("center") => VAlign::Center,
                                Some("bottom") => VAlign::Bottom,
                                Some("top") => VAlign::Top,
                                _ => {
                                    context.note_unsupported(Feature::Table);
                                    VAlign::Top
                                }
                            };
                        }
                        // DOCX-NEW causa 12 (L-TBLJC-BENIGN): the
                        // no-wrap and hide-mark cell declarations
                        // are INERT on the measured carrier (the
                        // A/B probe on L4-92: removing the 25
                        // instances changes nothing) - skipped
                        // transparency, never a reason.
                        "w:noWrap" | "w:hideMark" => {
                            context.note_skipped(child.name().as_ref());
                            scanner.skip_content(element_empty)?;
                        }
                        // vAlign, textDirection...: outside the
                        // measured vocabulary (T28k: tcBorders and
                        // tcMar moved in, the diagonal/inside sides
                        // of tcBorders stay out; T28f: vAlign moved
                        // in).
                        _ => {
                            context.note_unsupported(Feature::Table);
                            scanner.skip_content(element_empty)?;
                        }
                    }
                }
                Event::End(end) if end.name().as_ref() == "w:tcPr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(())
}

/// One `w:tcBorders` (T28k): the four orthogonal sides, each
/// optional. The side parse reuses the T28j table-border law
/// (`parse_table_border`); the `insideH`/`insideV`/diagonal sides
/// are outside the measured vocabulary (census: zero instances)
/// and keep the honest reason.
fn parse_tcborders(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    borders: &mut CellBorderDecls,
) -> Result<(), ModelError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(child) | Event::Empty(child) => {
                let side = parse_table_border(scanner, context, &child)?;
                match child.name().as_ref() {
                    "w:top" => borders.top = side,
                    "w:left" => borders.left = side,
                    "w:bottom" => borders.bottom = side,
                    "w:right" => borders.right = side,
                    _ => {
                        context.note_unsupported(Feature::Table);
                    }
                }
                scanner.skip_content(element_empty)?;
            }
            Event::End(end) if end.name().as_ref() == "w:tcBorders" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// One `w:tcMar` (T28k): the four sides, each optional, dxa (the
/// `parse_dxa_value` law of the table margins).
fn parse_tcmar(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    margins: &mut CellMarginDecls,
) -> Result<(), ModelError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let element_empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(child) | Event::Empty(child) => {
                let margin = parse_dxa_value(scanner, context, &child)?;
                match child.name().as_ref() {
                    "w:top" => margins.top = margin,
                    "w:left" => margins.left = margin,
                    "w:bottom" => margins.bottom = margin,
                    "w:right" => margins.right = margin,
                    _ => {
                        context.note_unsupported(Feature::Table);
                    }
                }
                scanner.skip_content(element_empty)?;
            }
            Event::End(end) if end.name().as_ref() == "w:tcMar" => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
}

/// The ink of a shading pattern in thousandths (law L-SHDPCT, R-35):
/// `None` for the values that are no pattern.
pub(crate) fn pattern_permille(val: &str) -> Option<u32> {
    if val.ends_with("Stripe") || val.ends_with("Cross") {
        return Some(333);
    }
    let percent: u32 = val.strip_prefix("pct")?.parse().ok()?;
    match percent {
        12 | 37 | 62 | 87 => Some(percent * 10 + 5),
        0..=100 => Some(percent * 10),
        _ => None,
    }
}

/// `ink` over `paper`, each channel rounded down.
pub(crate) fn blend(ink: Color, paper: Color, permille: u32) -> Color {
    let channel = |ink: u8, paper: u8| {
        let sum = u32::from(ink) * permille + u32::from(paper) * (1000 - permille);
        u8::try_from(sum / 1000).unwrap_or(u8::MAX)
    };
    Color {
        r: channel(ink.r, paper.r),
        g: channel(ink.g, paper.g),
        b: channel(ink.b, paper.b),
    }
}
