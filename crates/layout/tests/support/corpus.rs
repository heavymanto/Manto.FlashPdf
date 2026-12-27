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

//! Bench-side composition for the page-count gate (T11, I-06
//! "Verifica"): the production slice that turns a corpus document
//! into a `layout::Document` - section frames (R-12 D1), paragraph
//! flows with style-resolved properties (R-04) and broken lines
//! (I-05: the same resolved-run walk and the same breaking thread
//! as the T10 gates, single-sourced below). The gate
//! (`corpus_pages.rs`) includes this file with `#[path]`, so the
//! test binary compiles it on its own and the L1 fast lane never
//! pulls the OOXML side.
//!
//! Nothing here is frozen: properties, faces and widths resolve
//! from the documents on every run. The frozen parts of the gate
//! live elsewhere (the golden artifact, the expected fixture), per
//! Sacra 5.
//!
//! Declared simplifications of the composition, all recorded in the
//! T11 report: tables compose and paginate since T17d (the mirror
//! of the engine `compose_table`, hardcoded 108/216 cell boxes);
//! `w:keepLines` feeds from the resolved properties since T11b;
//! `w:pageBreakBefore` is parsed but not
//! consumed; the first line of a paragraph owns its thread box
//! since T18a (the mirror of the engine walk, numbering
//! discriminator included); inside a segment a tab or a hard line
//! break mirrors as one space (the R-13 channel lacuna of T10);
//! `w:br type=page` splits the paragraph into segments (R-12 D8).

use docx_model::{
    Block, BreakKind, Document, LineSpacing, Paragraph, ParagraphProps, Run, RunContent, Section,
    Table, TableCell, VMerge,
};
use docx_styles::Styles;
use fonts::FontFace;
use layout::{
    CellParagraphFlow, Document as LayoutDocument, FlowBlock, LineFlow, Notes, ParagraphFlow,
    SectionFrame, TableCellFlow, TableFlow, TableRowFlow,
};
use shaping::{LineMetrics, LineRule, ShapeRun, Shaper};

// The T10 bench support: the corpus root, the face loading, the
// breaking thread and the channel cleanup - the composition laws
// that must stay identical to the line gates. Partially used here
// (the paragraph walk and the segment split are layout's own), so
// the unused helpers are allowed to rest in this binary.
#[path = "../../../shaping/tests/support/corpus.rs"]
#[allow(dead_code)]
mod t10;

pub use t10::{corpus_root, store_face};

/// The composed corpus document (I-06) plus the report-side line
/// texts: the layout input carries no text by contract, but the L3
/// report and the adjudication probes need to know which text sits
/// on which page. `line_texts[paragraph][line]` is the
/// channel-cleaned `Line::text` (R-13 par. 4.1 tolerance, the same
/// cleanup the golden side applies), `(pilcrow)` for synthesized
/// lines.
pub struct Composed {
    pub document: LayoutDocument,
    pub line_texts: Vec<Vec<String>>,
}

/// Compose one corpus document into the layout input (I-06): every
/// section as a frame (R-12 D1: the text area is the page minus the
/// margins, headers and footers live in the margin), every
/// top-level paragraph with its resolved properties (R-04) and its
/// broken lines (I-05), and the tables as flow blocks (T17d, the
/// mirror of the engine `compose_table`). Panics only on
/// composition defects (missing family or size, shape failure),
/// never on document content: the bench corpus satisfies the
/// docDefaults guarantees (T09 L3).
pub fn compose_document(
    label: &str,
    document: &Document,
    styles: &Styles,
    shaper: &Shaper,
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
) -> Composed {
    let sections: Vec<SectionFrame> = document
        .sections
        .iter()
        .map(|section| {
            let page = &section.page;
            // T22a: the column geometry of the production law -
            // per-column width, count and gap from `w:cols`.
            let (column_count, column_gap_tw) = match section.columns {
                docx_model::ColumnLayout::Single => (1u32, 0i32),
                docx_model::ColumnLayout::Multiple { count, space_tw } => (count, space_tw.get()),
            };
            let filo = page.width.get() - page.margins.left.get() - page.margins.right.get();
            SectionFrame {
                text_top_tw: page.margins.top.get(),
                text_bottom_tw: page.height.get() - page.margins.bottom.get(),
                text_left_tw: page.margins.left.get(),
                column_width_tw: if column_count > 1 {
                    (filo - (column_count as i32 - 1) * column_gap_tw) / column_count as i32
                } else {
                    filo
                },
                column_count,
                column_gap_tw,
                column_widths_tw: Vec::new(),
                column_gaps_tw: Vec::new(),
                // L-GRIDLAW: the section grid pitch joined the frame -
                // the corpus support mirrors the parsed section value
                // (None = no active grid, the T14 inert behaviour).
                grid_line_pitch_tw: section.grid_line_pitch.map(|p| p as i32),
                header_extent_bottom_tw: None,
                footer_extent_top_tw: None,
                title_page: false,
                hf_variants: Default::default(),
                // T28x-a: the section break kind joined the frame -
                // the corpus support builds one frame per section
                // with the section's own kind (the merge law reads
                // it elsewhere; the support mirror carries it).
                break_kind: section.break_kind,
            }
        })
        .collect();

    let mut paragraphs = Vec::new();
    let mut line_texts: Vec<Vec<String>> = Vec::new();
    let mut tables: Vec<TableFlow> = Vec::new();
    // The document flow (I-06 amendment, T17d): one block per
    // paragraph and per composed table, in walk order.
    let mut blocks: Vec<FlowBlock> = Vec::new();
    // Style-key interning, mirrored from the production walk (T16a).
    let mut style_keys: std::collections::HashMap<Option<String>, u32> =
        std::collections::HashMap::new();
    for (section_index, section) in document.sections.iter().enumerate() {
        for block in &section.body {
            let paragraph = match block {
                Block::Paragraph(paragraph) => paragraph,
                Block::Table(docx_table) => {
                    // T17d bench mirror: the composed tables
                    // interleave into the pagination.
                    if let Some(flow) =
                        compose_table(label, docx_table, section_index, styles, shaper, face_for)
                    {
                        blocks.push(FlowBlock::Table(tables.len()));
                        tables.push(flow);
                    }
                    continue;
                }
                _ => continue,
            };
            let resolved = styles.resolve_paragraph(paragraph);
            let width_pt = t10::thread_width(section, styles, paragraph);
            let box_left_tw = resolved
                .indent
                .and_then(|indent| indent.left)
                .map(|left| left.get())
                .unwrap_or(0);
            let box_width_tw = thread_width_tw(section, &resolved);
            // T18a mirror: the first line's own thread (R-05 par.
            // 4.3) - the production walk gates it on the numbering
            // discriminator (an effective numbering owns its first
            // line, the level `hanging` is the marker zone of the
            // T16 law L1).
            let first_thread = t10::first_line_thread(section, styles, paragraph);

            let mut segment_list = segments(paragraph);
            // R-12 D8: a paragraph ending with a page break closes
            // the page after its last line - the trailing empty unit
            // the page break opens would place a phantom line on the
            // next page, so it is dropped (the close already sits on
            // the unit before it). A trailing unit a hard LINE break
            // opens is NOT dropped: the reference renders the empty
            // closing line (T18b).
            if segment_list.len() > 1
                && segment_list
                    .last()
                    .is_some_and(|segment| segment.chunks.is_empty() && segment.after_page_break)
            {
                segment_list.pop();
            }

            let mut lines: Vec<LineFlow> = Vec::new();
            let mut texts: Vec<String> = Vec::new();
            for (number, segment) in segment_list.iter().enumerate() {
                let shaped = segment_lines(
                    label,
                    styles,
                    shaper,
                    paragraph,
                    &segment.chunks,
                    face_for,
                    BreakWidths {
                        width_pt,
                        // T18a: only the FIRST segment's first line
                        // breaks against the first-line thread.
                        first_width_pt: if number == 0 {
                            first_thread.map(|thread| thread.2)
                        } else {
                            None
                        },
                    },
                );
                let mut unit: Vec<LineFlow> = shaped
                    .iter()
                    .enumerate()
                    .map(|(line_index, line)| {
                        // T18a mirror: the first line of the first
                        // segment owns the first-line box.
                        let (left, width) = match (number == 0 && line_index == 0, first_thread) {
                            (true, Some((left, width, _))) => (left, width),
                            _ => (box_left_tw, box_width_tw),
                        };
                        LineFlow {
                            metrics: line.metrics,
                            box_left_tw: left,
                            box_width_tw: width,
                            page_break_after: false,
                            column_break_after: false,
                            image_height_tw: None,
                        }
                    })
                    .collect();
                let mut unit_texts: Vec<String> = shaped
                    .iter()
                    .map(|line| t10::channel_clean(&line.text))
                    .collect();
                if unit.is_empty() {
                    // R-04 D3: an empty paragraph (or an empty unit
                    // between two breaks, T18b) takes one pilcrow
                    // step at the paragraph's default metrics.
                    unit.push(LineFlow {
                        metrics: pilcrow_metrics(
                            label, styles, shaper, paragraph, face_for, width_pt,
                        ),
                        box_left_tw,
                        box_width_tw,
                        page_break_after: false,
                        column_break_after: false,
                        image_height_tw: None,
                    });
                    unit_texts.push("(pilcrow)".to_string());
                }
                if segment.closes_page
                    && let Some(last) = unit.last_mut()
                {
                    last.page_break_after = true;
                }
                lines.extend(unit);
                texts.extend(unit_texts);
            }

            let style_key = match &paragraph.style_id {
                None => None,
                Some(id) => {
                    let next = style_keys.len() as u32;
                    Some(*style_keys.entry(Some(id.clone())).or_insert(next))
                }
            };
            blocks.push(FlowBlock::Paragraph(paragraphs.len()));
            paragraphs.push(ParagraphFlow {
                sides: Default::default(),
                after_autospacing: None,
                before_autospacing: None,
                section: section_index,
                spacing_before_tw: resolved.spacing_before.map(|t| t.get()).unwrap_or(0),
                spacing_after_tw: resolved.spacing_after.map(|t| t.get()).unwrap_or(0),
                line_rule: line_rule(resolved.line_spacing),
                keep_with_next: resolved.keep_with_next,
                keep_lines: resolved.keep_lines,
                contextual_spacing: resolved.contextual_spacing.unwrap_or(false),
                style_key,
                num_id: styles.effective_num_id(&resolved),
                widow_control: resolved.widow_control.unwrap_or(true), // R-12 D5 default on
                out_of_flow: false,
                frame_at: None,
                border_bottom: resolved.border_bottom.clone(),
                border_top: resolved.border_top.clone(),
                mark_revision: false,
                lines,
                page_break_before: false,
                begins_with_page_break: false,
            });
            line_texts.push(texts);
        }
    }
    Composed {
        document: LayoutDocument {
            sections,
            notes: Notes::none(paragraphs.len()),
            paragraphs,
            tables,
            blocks,
            anchored_images: Vec::new(),
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            float_push: Vec::new(),
            mark_only: Vec::new(),
            empty_box_hosts: Vec::new(),
            line_drops: Vec::new(),
            spacing_sum: false,
            web_view: false,
            vml_lines: Vec::new(),
        },
        line_texts,
    }
}

/// `round_twips` (R-02 par. 4.3, R-06): nearest twip, half away from
/// zero. Declared duplication of `layout`/`shaping`/the engine - the
/// crates pin the rule independently (the T11a precedent).
fn round_twips(points: f64) -> i32 {
    (points * 20.0).round() as i32
}

/// Composes one table into the paginator's flow input (T17d bench
/// mirror of the engine `compose_table`/`table_flow`, without the
/// render font isolation - the bench composition tracks no fonts):
/// the border thickness the vertical laws read, the left offset of
/// the border edge (law L1: `tblInd` minus the 108 tw cell margin)
/// and the cell paragraphs shaped on the hardcoded 108/216 cell
/// boxes. `None` when the table carries no grid. Nested tables and
/// non-paragraph blocks inside cells compose nothing (the T17c
/// perimeter).
fn compose_table(
    label: &str,
    table: &Table,
    section: usize,
    styles: &Styles,
    shaper: &Shaper,
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
) -> Option<TableFlow> {
    if table.grid.is_empty() {
        return None;
    }
    let resolution = styles.resolve_table(table);
    // T28j laws L2/L3 (the production mirror): the rows' top
    // filetto from `insideH`, row 0's from `top`, the bottom band
    // from `bottom`.
    let side_tw = |border: &Option<docx_model::Border>| -> i32 {
        match border {
            Some(border) if border.style != docx_model::BorderStyle::Nil => {
                round_twips(border.size_eighths as f64 / 8.0)
            }
            _ => 0,
        }
    };
    let border_bottom_tw = side_tw(&resolution.borders.bottom);
    // T28j law L5: the resolved cell margins (the corpus chain
    // carries 0/108/0/108 - the values the hardcoded boxes had).
    let margins = resolution.cell_margins;
    let mut rows = Vec::with_capacity(table.rows.len());
    for (ri, row) in table.rows.iter().enumerate() {
        let mut cells = Vec::with_capacity(row.cells.len());
        let mut column = 0usize;
        for cell in &row.cells {
            let start = column.min(table.grid.len());
            let end = (start + cell.grid_span.max(1) as usize).min(table.grid.len());
            let start_tw: i32 = table.grid[..start].iter().map(|tw| tw.get()).sum();
            let width_tw: i32 = table.grid[start..end].iter().map(|tw| tw.get()).sum();
            // Law L5: a `vMerge` continue cell carries no
            // paragraphs - the merged region belongs to its restart
            // row.
            let paragraphs = if cell.v_merge == VMerge::Continue {
                Vec::new()
            } else {
                compose_cell_paragraphs(
                    &CellContext {
                        label,
                        table,
                        styles,
                        shaper,
                    },
                    cell,
                    face_for,
                    start_tw,
                    width_tw,
                    margins,
                )
            };
            cells.push(TableCellFlow {
                paragraphs,
                blocks: Vec::new(),
                // T28f: the vertical alignment travels from the
                // model (zero instances in the frozen corpus - the
                // census; the mirror stays faithful).
                v_align: cell.v_align,
                // C3c (L-VMERGE): the region-host flag - the mirror
                // builds plain cells, never hosts.
                vmerge_host: false,
                vmerge_rows: 0,
                blank: false,
                opens_blank: false,
            });
            column = end;
        }
        rows.push(TableRowFlow {
            cells,
            // T28c: the declared row height and the header flag
            // travel from the model (zero instances in the frozen
            // corpus - the census; the mirror stays faithful).
            tr_height: row.tr_height,
            tbl_header: row.tbl_header,
            cant_split: row.cant_split,
            keep_with_next: false,
            // T28k laws L3/L4/L6: the per-row aggregates. The
            // mirror resolves the TABLE side only - the frozen
            // corpus carries no `w:tcBorders` (the census), so the
            // cell overlay is identity there.
            border_top_tw: side_tw(if ri == 0 {
                &resolution.borders.top
            } else {
                &resolution.borders.inside_h
            }),
            // G3 (law L-ENTRY-BT-BIS): the CELLS' conflict max - the
            // mirror resolves the TABLE side only (the frozen
            // corpus carries no `w:tcBorders`, the census), so the
            // per-column inheritance IS the seed-less max: cells ==
            // the boundary aggregate there.
            cells_top_tw: side_tw(if ri == 0 {
                &resolution.borders.top
            } else {
                &resolution.borders.inside_h
            }),
            // L-EMPTYROW-H: the OWN top - the mirror resolves the
            // table side only (the frozen corpus carries no
            // `w:tcBorders` and no above-conflict divergence: own
            // == boundary there, the census).
            own_border_top_tw: side_tw(if ri == 0 {
                &resolution.borders.top
            } else {
                &resolution.borders.inside_h
            }),
            // G3 (law L-ENTRY-BT-BIS, second seat): the cells' OWN
            // top max, seed-less - the mirror resolves the TABLE
            // side only (the frozen corpus carries no `w:tcBorders`,
            // the census), so the per-column inheritance IS the
            // seed-less max: cells-own == the seeded own there.
            cells_own_top_tw: side_tw(if ri == 0 {
                &resolution.borders.top
            } else {
                &resolution.borders.inside_h
            }),
            // T28s-bis stadio 2b: the row's effective bottom band.
            // The mirror resolves the TABLE side only - the frozen
            // corpus carries no `w:tcBorders` (the census), so the
            // cell overlay is identity there.
            border_bottom_tw: side_tw(if ri + 1 == table.rows.len() {
                &resolution.borders.bottom
            } else {
                &resolution.borders.inside_h
            }),
            // G3 (law L-FLOAT-Y-ENTRY): the CELLS-only bottom max.
            // The mirror resolves the table side only - the frozen
            // corpus carries no `w:tcBorders` (the census), so the
            // cells' effective bottoms ARE the inherited side
            // (identity there). Inert on the corpus gates either
            // way: the certified corpus carries no top-level float.
            cells_bottom_tw: side_tw(if ri + 1 == table.rows.len() {
                &resolution.borders.bottom
            } else {
                &resolution.borders.inside_h
            }),
            margin_top_tw: row
                .cells
                .iter()
                .filter_map(|cell| cell.cell_margins.top)
                .map(|tw| tw.get())
                .chain(std::iter::once(margins.top.get()))
                .max()
                .unwrap_or(0),
            margin_bottom_tw: row
                .cells
                .iter()
                .filter_map(|cell| cell.cell_margins.bottom)
                .map(|tw| tw.get())
                .chain(std::iter::once(margins.bottom.get()))
                .max()
                .unwrap_or(0),
            // LARGE (law L-SPLIT-CONT): the empty-cell exception.
            // The mirror resolves the identity: the frozen corpus
            // carries no text-less cell (the census; the corpus
            // tables all carry text in every cell), so `false` is
            // faithful there - the same convention as the T28k
            // cell overlay.
            has_empty_cell: false,
            anchor_footprint_tw: None,
        });
    }
    // T28k law L7: the border edge at `tblInd` minus the FIRST
    // cell's left margin.
    let first_left = table
        .rows
        .first()
        .and_then(|row| row.cells.first())
        .and_then(|cell| cell.cell_margins.left)
        .unwrap_or(margins.left)
        .get();
    Some(TableFlow {
        floating_y_tw: None,
        top_float: None,
        section,
        border_bottom_tw,
        left_offset_tw: resolution.indent.map(|tw| tw.get()).unwrap_or(0) - first_left,
        // L-EXIT-bis: the document-default single (the corpus
        // resolves Calibri 11 -> 2355/2048 em -> 253 tw), the same
        // S the production cascade feeds. Inert on this corpus:
        // every corpus cell resolves auto <= 240, so the exit
        // lead is 0 whatever S reads (census 0/128).
        grid: table.grid.iter().map(|tw| tw.get()).collect(),
        entry_bt_tw: (rows).first().map(|r| r.border_top_tw).unwrap_or(0),
        rows,
        nested: None,
    })
}

/// The bench services a cell composition needs (the mirror of the
/// engine `CellContext`, minus the font isolation - the bench
/// composition tracks no fonts).
struct CellContext<'a> {
    label: &'a str,
    table: &'a Table,
    styles: &'a Styles,
    shaper: &'a Shaper,
}

/// Composes the paragraphs of one cell on the cell box (T17c law
/// L1, T28j law L5: `left = column start + cellMar_left`, `width =
/// column - cellMar_left - cellMar_right`): each resolves on the
/// L7 underlay (`resolve_cell_paragraph`) and shapes through the
/// same segment walk the body text uses.
fn compose_cell_paragraphs(
    ctx: &CellContext<'_>,
    cell: &TableCell,
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
    start_tw: i32,
    width_tw: i32,
    margins: docx_styles::CellMargins,
) -> Vec<CellParagraphFlow> {
    let box_left_tw = start_tw + margins.left.get();
    let box_width_tw = (width_tw - margins.left.get() - margins.right.get()).max(0);
    let width_pt = box_width_tw as f64 / 20.0;
    let mut out = Vec::new();
    for block in &cell.content {
        let Block::Paragraph(paragraph) = block else {
            // A nested table inside a cell composes nothing (the
            // T17c perimeter).
            continue;
        };
        let resolved = ctx.styles.resolve_cell_paragraph(ctx.table, paragraph);
        let mut lines: Vec<LineFlow> = Vec::new();
        for segment in segments(paragraph) {
            // Cells do not apply first-line geometry (I-08 amendment
            // T18a point 4: the corpus vocabulary carries no `w:ind`
            // inside a cell) and a break never closes the page
            // (T17d declared gap): only the chunk list matters.
            let shaped = segment_lines(
                ctx.label,
                ctx.styles,
                ctx.shaper,
                paragraph,
                &segment.chunks,
                face_for,
                BreakWidths {
                    width_pt,
                    first_width_pt: None,
                },
            );
            let mut unit: Vec<LineFlow> = shaped
                .iter()
                .map(|line| LineFlow {
                    metrics: line.metrics,
                    box_left_tw,
                    box_width_tw,
                    page_break_after: false,
                    column_break_after: false,
                    image_height_tw: None,
                })
                .collect();
            if unit.is_empty() {
                // R-04 D3: an empty cell paragraph takes one pilcrow
                // step at the paragraph's default metrics.
                unit.push(LineFlow {
                    metrics: pilcrow_metrics(
                        ctx.label, ctx.styles, ctx.shaper, paragraph, face_for, width_pt,
                    ),
                    box_left_tw,
                    box_width_tw,
                    page_break_after: false,
                    column_break_after: false,
                    image_height_tw: None,
                });
            }
            lines.extend(unit);
        }
        out.push(CellParagraphFlow {
            lead_single_tw: 253,
            note_flows: Vec::new(),
            ink_exceed_tw: 0,
            widow_control: true,
            line_rule: line_rule(resolved.line_spacing),
            spacing_before_tw: resolved.spacing_before.map(|tw| tw.get()).unwrap_or(0),
            spacing_after_tw: resolved.spacing_after.map(|tw| tw.get()).unwrap_or(0),
            border_bottom: resolved.border_bottom.clone(),
            // G3 (law L-CONTEXT-CELL, 14 dic): the cell twin of
            // T16a - the contextual flag and the style id the
            // boundary predicate reads (same-style + flag).
            contextual_spacing: resolved.contextual_spacing.unwrap_or(false),
            style_id: paragraph.style_id.clone(),
            lines,
        });
    }
    out
}

/// The breaking thread of a paragraph in twips (R-05): the same
/// quantity `thread_width` measures in points - the column minus
/// the resolved side indents - computed on the integer twips so the
/// line box carries no rounding. First-line and hanging indents are
/// not part of the thread (the T10 lacuna).
fn thread_width_tw(section: &Section, resolved: &ParagraphProps) -> i32 {
    let mut width = section.page.width.get()
        - section.page.margins.left.get()
        - section.page.margins.right.get();
    if let Some(indent) = resolved.indent {
        if let Some(left) = indent.left {
            width -= left.get();
        }
        if let Some(right) = indent.right {
            width -= right.get();
        }
    }
    width
}

/// The line-spacing rule of a paragraph (R-02): the resolved I-02
/// spacing mapped onto the I-05 rule. `Multiple` is the auto rule -
/// the 240ths line of the XML comes back as a ratio and returns to
/// the 240th multiple here; absence is single spacing.
fn line_rule(spacing: Option<LineSpacing>) -> LineRule {
    match spacing {
        Some(LineSpacing::Multiple(ratio)) => LineRule::Auto {
            line: (ratio as f64 * 240.0).round() as i32,
        },
        Some(LineSpacing::AtLeast(twips)) => LineRule::AtLeast { twips: twips.get() },
        Some(LineSpacing::Exact(twips)) => LineRule::Exact { twips: twips.get() },
        None => LineRule::Auto { line: 240 },
    }
}

/// One text chunk of a segment: the run it comes from (for the
/// style resolution) and its visible text.
struct Chunk<'a> {
    run: &'a Run,
    text: String,
}

/// One breaking unit of a paragraph (T18b mirror of the production
/// `segments`): the chunks shaped and broken together. A unit ends
/// at a hard page break (`closes_page`, R-12 D8) or at a hard line
/// break (T18b: the line just closes); within a unit a tab or a
/// column break mirrors as one space (the R-13 channel lacuna of
/// T10). Hyperlink runs walk like top-level runs (R-13 par. 5). The
/// first unit is always present, possibly empty.
struct Segment<'a> {
    chunks: Vec<Chunk<'a>>,
    /// The unit's last line closes the page after it (a hard page
    /// break ends the unit).
    closes_page: bool,
    /// A hard page break opened this unit: a trailing such unit is
    /// dropped (the phantom-line law of R-12 D8), while a trailing
    /// unit a line break opened renders its empty closing line.
    after_page_break: bool,
}

impl<'a> Segment<'a> {
    fn new(after_page_break: bool) -> Self {
        Segment {
            chunks: Vec::new(),
            closes_page: false,
            after_page_break,
        }
    }
}

/// The paragraph split into breaking units (R-12 D8, T18b): a hard
/// page break closes the page after the unit it ends and opens a new
/// unit on the next page; a hard line break (`w:br` without a type,
/// textWrapping) just closes the line and opens the next unit at the
/// thread box; a tab or a column break mirrors as one space. The
/// first unit is always present, possibly empty.
fn segments(paragraph: &Paragraph) -> Vec<Segment<'_>> {
    fn walk<'a>(run: &'a Run, out: &mut Vec<Segment<'a>>) {
        for content in &run.content {
            match content {
                RunContent::Text(value) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .chunks
                        .push(Chunk {
                            run,
                            text: value.clone(),
                        });
                }
                RunContent::Break(BreakKind::Page) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .closes_page = true;
                    out.push(Segment::new(true));
                }
                // T18b: a textWrapping break closes the line - the
                // next unit breaks and boxes at the thread (the
                // first-line box belongs to the paragraph's first
                // line only, T18a).
                RunContent::Break(BreakKind::Line) => out.push(Segment::new(false)),
                RunContent::Tab | RunContent::Break(_) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .chunks
                        .push(Chunk {
                            run,
                            text: " ".to_string(),
                        });
                }
                RunContent::Hyperlink(hyperlink) => {
                    for nested in &hyperlink.runs {
                        walk(nested, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = vec![Segment::new(false)];
    for run in &paragraph.runs {
        walk(run, &mut out);
    }
    out
}

/// The breaking widths of one segment (T18a): the thread width and,
/// for the paragraph's FIRST segment, the first line's own width
/// (R-05 par. 4.3); `None` keeps the plain thread.
struct BreakWidths {
    width_pt: f64,
    first_width_pt: Option<f64>,
}

/// Shape and break one segment to the paragraph's thread (I-05):
/// the same resolved-run walk as the T10 gates, so the lines here
/// are the lines the L3 line gate froze. An empty result means the
/// segment carries no visible glyph.
fn segment_lines(
    label: &str,
    styles: &Styles,
    shaper: &Shaper,
    paragraph: &Paragraph,
    chunks: &[Chunk<'_>],
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
    widths: BreakWidths,
) -> Vec<shaping::Line> {
    let mut runs = Vec::new();
    for chunk in chunks {
        if chunk.text.is_empty() {
            continue;
        }
        let props = styles.resolve_run(paragraph, chunk.run);
        let family = props.font_family.as_deref().unwrap_or_else(|| {
            panic!("{label}: resolved run without a family (docDefaults, R-01)")
        });
        let size_pt = props
            .font_size
            .unwrap_or_else(|| panic!("{label}: resolved run without a size (docDefaults, R-01)"))
            .to_points();
        runs.push(ShapeRun {
            text: chunk.text.clone(),
            face: face_for(
                family,
                props.bold.unwrap_or(false),
                props.italic.unwrap_or(false),
            ),
            size_pt,
            // T12e GREEN: mirrors the production walk (engine::
            // compose) - the resolved kern/tracking reach the shaper.
            kern: props.kern.is_some_and(|value| value > 0),
            tracking_pt: props.tracking.map_or(0.0, |value| value as f64 / 20.0),
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        });
    }
    if runs.is_empty() {
        return Vec::new();
    }
    let shaped = shaper
        .shape(&runs)
        .unwrap_or_else(|err| panic!("{label}: shape failed: {err}"));
    match widths.first_width_pt {
        Some(first_width) => shaped.break_lines_with(first_width, widths.width_pt),
        None => shaped.break_lines(widths.width_pt),
    }
}

/// The vertical metrics of an empty paragraph's single line (R-04
/// D3: an empty paragraph takes one pilcrow step): the paragraph's
/// default run - `Run::default()` resolved through the style
/// cascade - shaped on a probe glyph.
fn pilcrow_metrics(
    label: &str,
    styles: &Styles,
    shaper: &Shaper,
    paragraph: &Paragraph,
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
    width_pt: f64,
) -> LineMetrics {
    let props = styles.resolve_run(paragraph, &Run::default());
    let family = props
        .font_family
        .as_deref()
        .unwrap_or_else(|| panic!("{label}: resolved run without a family (docDefaults, R-01)"));
    let size_pt = props
        .font_size
        .unwrap_or_else(|| panic!("{label}: resolved run without a size (docDefaults, R-01)"))
        .to_points();
    let shaped = shaper
        .shape(&[ShapeRun {
            text: "x".to_string(),
            face: face_for(
                family,
                props.bold.unwrap_or(false),
                props.italic.unwrap_or(false),
            ),
            size_pt,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])
        .unwrap_or_else(|err| panic!("{label}: pilcrow shape failed: {err}"));
    shaped
        .break_lines(width_pt)
        .into_iter()
        .next()
        .expect("the probe glyph produces one line")
        .metrics
}
