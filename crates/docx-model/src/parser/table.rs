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
//! outside the measured subset (autofit, missing grid, direct
//! tblInd/tblCellMar/tblBorders, the unmodeled `w:trPr` children
//! like cantSplit, cell properties like
//! vAlign/tcBorders, nesting, a sectPr inside a cell): the
//! structure is still parsed - the note marks the fallback, it
//! never drops content. Since T28c the measured row properties
//! (`w:trHeight`, `w:tblHeader`) are in the vocabulary.

use quick_xml::events::{BytesStart, Event};

use mantoconvert_units::Twips;

use crate::error::ModelError;
use crate::table::{HeightRule, Table, TableCell, TableRow, TableWidth, TrHeight, VMerge};
use crate::unsupported::Feature;

use super::paragraph::parse_paragraph;
use super::run::rgb;
use super::{ParseContext, Scanner, feature_other, is_allowlisted, on_off};

/// Parse a `w:tbl` whose start tag was just read into the typed
/// table structure. The caller owns the resulting `Block::Table`.
pub(crate) fn parse_table(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<Table, ModelError> {
    let mut table = Table::default();
    // The fixed-layout flag: the census has `tblLayout=fixed` on
    // all 98 tables; without it the layout is content-driven (the
    // ECMA default) and outside the subset.
    let mut fixed_layout = false;

    if !empty {
        loop {
            let event = scanner.next()?;
            let element_empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "w:tblPr" => {
                            parse_tblpr(
                                scanner,
                                context,
                                element_empty,
                                &mut table,
                                &mut fixed_layout,
                            )?;
                        }
                        "w:tblGrid" => {
                            parse_tblgrid(scanner, context, element_empty, &mut table)?;
                        }
                        "w:tr" => {
                            let row = parse_tr(scanner, context, element_empty)?;
                            table.rows.push(row);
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

    // The vocabulary gate: without a declared grid there is no
    // geometry (law L1: the column boundaries are the grid cumsum),
    // and without an explicit fixed layout the table is autofit.
    if !fixed_layout {
        context.note_unsupported(Feature::Table);
    }
    if table.grid.is_empty() {
        context.note_unsupported(Feature::Table);
    }
    Ok(table)
}

/// The `w:tblPr` children: style reference, width, layout flag.
/// Everything else is outside the measured subset and notes
/// `Feature::Table` (the direct tblInd/tblCellMar/tblBorders of
/// real documents live in the style chain, T17b).
fn parse_tblpr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    table: &mut Table,
    fixed_layout: &mut bool,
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
                            table.props.width = parse_width(scanner, context, &child)?;
                        }
                        "w:tblLayout" => {
                            if scanner.attribute(&child, "w:type")?.as_deref() == Some("fixed") {
                                *fixed_layout = true;
                            }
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

/// A `w:tblW`/`w:tcW` value: auto (or missing type), dxa or a
/// percentage (outside the subset: noted, carried as auto).
fn parse_width(
    scanner: &Scanner<'_>,
    context: &mut ParseContext,
    element: &BytesStart<'_>,
) -> Result<TableWidth, ModelError> {
    let kind = scanner.attribute(element, "w:type")?;
    match kind.as_deref() {
        Some("dxa") => {
            let value = scanner.attribute_twips(element, "w:w")?;
            Ok(TableWidth::Fixed(value.unwrap_or_default()))
        }
        Some("pct") => {
            context.note_unsupported(Feature::Table);
            Ok(TableWidth::Auto)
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
) -> Result<TableRow, ModelError> {
    let mut row = TableRow::default();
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
                        parse_trpr(scanner, context, element_empty, &mut row)?;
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
    Ok(row)
}

/// One `w:trPr` (T28c): the measured children fill the row, every
/// other child (cantSplit, hidden, ...) keeps the honest
/// `Feature::Table` reason - the note marks the fallback, it never
/// drops the row.
fn parse_trpr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    row: &mut TableRow,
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
    let mut cell = TableCell {
        grid_span: 1,
        v_merge: VMerge::None,
        shd: None,
        width: TableWidth::Auto,
        content: Vec::new(),
    };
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
/// vertical merge and shading. Everything else notes
/// `Feature::Table`.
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
                            cell.width = parse_width(scanner, context, &child)?;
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
                        "w:shd" => {
                            // `clear` + a hex fill is the measured
                            // shading (law L6); the val default is
                            // clear, `auto` or a missing fill is no
                            // shading, anything else is outside the
                            // subset.
                            let val = scanner
                                .attribute(&child, "w:val")?
                                .unwrap_or_else(|| "clear".to_owned());
                            if val != "clear" {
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
                        // vAlign, tcBorders, tcMar, textDirection...:
                        // outside the measured vocabulary.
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
