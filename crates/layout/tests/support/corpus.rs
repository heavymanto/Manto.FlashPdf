// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
//! `w:keepLines` is not in the I-02 vocabulary yet (fed `false`,
//! micro-task T11b); `w:pageBreakBefore` is parsed but not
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
    CellParagraphFlow, Document as LayoutDocument, FlowBlock, LineFlow, ParagraphFlow,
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
            SectionFrame {
                text_top_tw: page.margins.top.get(),
                text_bottom_tw: page.height.get() - page.margins.bottom.get(),
                text_left_tw: page.margins.left.get(),
                column_width_tw: page.width.get()
                    - page.margins.left.get()
                    - page.margins.right.get(),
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
            // A paragraph ENDING with a page break closes the page
            // after its last line: the trailing empty segment would
            // place a phantom line on the next page, so it is
            // dropped and its break transfers to the last real
            // segment (R-12 D8).
            let mut break_at_end = false;
            if segment_list.len() > 1
                && segment_list
                    .last()
                    .is_some_and(|segment| segment.is_empty())
            {
                segment_list.pop();
                break_at_end = true;
            }
            let segment_count = segment_list.len();

            let mut lines: Vec<LineFlow> = Vec::new();
            let mut texts: Vec<String> = Vec::new();
            for (number, chunks) in segment_list.iter().enumerate() {
                // Every segment but the last closes the page after
                // its last line; with a trailing break the last one
                // does too.
                let closes_page = break_at_end || number + 1 < segment_count;
                let shaped = segment_lines(
                    label,
                    styles,
                    shaper,
                    paragraph,
                    chunks,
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
                let mut segment: Vec<LineFlow> = shaped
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
                        }
                    })
                    .collect();
                let mut segment_texts: Vec<String> = shaped
                    .iter()
                    .map(|line| t10::channel_clean(&line.text))
                    .collect();
                if segment.is_empty() {
                    // R-04 D3: an empty paragraph (or an empty
                    // segment between two page breaks) takes one
                    // pilcrow step at the paragraph's default
                    // metrics.
                    segment.push(LineFlow {
                        metrics: pilcrow_metrics(
                            label, styles, shaper, paragraph, face_for, width_pt,
                        ),
                        box_left_tw,
                        box_width_tw,
                        page_break_after: false,
                    });
                    segment_texts.push("(pilcrow)".to_string());
                }
                if closes_page && let Some(last) = segment.last_mut() {
                    last.page_break_after = true;
                }
                lines.extend(segment);
                texts.extend(segment_texts);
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
                section: section_index,
                spacing_before_tw: resolved.spacing_before.map(|t| t.get()).unwrap_or(0),
                spacing_after_tw: resolved.spacing_after.map(|t| t.get()).unwrap_or(0),
                line_rule: line_rule(resolved.line_spacing),
                keep_with_next: resolved.keep_with_next,
                keep_lines: false, // w:keepLines is not in I-02 yet (T11b)
                contextual_spacing: resolved.contextual_spacing,
                style_key,
                widow_control: resolved.widow_control.unwrap_or(true), // R-12 D5 default on
                border_bottom: resolved.border_bottom.clone(),
                lines,
            });
            line_texts.push(texts);
        }
    }
    Composed {
        document: LayoutDocument {
            sections,
            paragraphs,
            tables,
            blocks,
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
    let border_tw = match &resolution.borders.top {
        Some(border) if border.style != docx_model::BorderStyle::Nil => {
            round_twips(border.size_eighths as f64 / 8.0)
        }
        _ => 0,
    };
    let mut rows = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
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
                )
            };
            cells.push(TableCellFlow { paragraphs });
            column = end;
        }
        rows.push(TableRowFlow { cells });
    }
    Some(TableFlow {
        section,
        border_tw,
        left_offset_tw: resolution.indent.map(|tw| tw.get()).unwrap_or(0) - 108,
        grid: table.grid.iter().map(|tw| tw.get()).collect(),
        rows,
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
/// L1: `left = column start + 108`, `width = column - 216`): each
/// resolves on the L7 underlay (`resolve_cell_paragraph`) and shapes
/// through the same segment walk the body text uses.
fn compose_cell_paragraphs(
    ctx: &CellContext<'_>,
    cell: &TableCell,
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
    start_tw: i32,
    width_tw: i32,
) -> Vec<CellParagraphFlow> {
    let box_left_tw = start_tw + 108;
    let box_width_tw = (width_tw - 216).max(0);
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
        for chunks in segments(paragraph) {
            // Cells do not apply first-line geometry (I-08 amendment
            // T18a point 4: the corpus vocabulary carries no `w:ind`
            // inside a cell).
            let shaped = segment_lines(
                ctx.label,
                ctx.styles,
                ctx.shaper,
                paragraph,
                &chunks,
                face_for,
                BreakWidths {
                    width_pt,
                    first_width_pt: None,
                },
            );
            let mut segment: Vec<LineFlow> = shaped
                .iter()
                .map(|line| LineFlow {
                    metrics: line.metrics,
                    box_left_tw,
                    box_width_tw,
                    page_break_after: false,
                })
                .collect();
            if segment.is_empty() {
                // R-04 D3: an empty cell paragraph takes one pilcrow
                // step at the paragraph's default metrics.
                segment.push(LineFlow {
                    metrics: pilcrow_metrics(
                        ctx.label, ctx.styles, ctx.shaper, paragraph, face_for, width_pt,
                    ),
                    box_left_tw,
                    box_width_tw,
                    page_break_after: false,
                });
            }
            lines.extend(segment);
        }
        out.push(CellParagraphFlow {
            line_rule: line_rule(resolved.line_spacing),
            spacing_before_tw: resolved.spacing_before.map(|tw| tw.get()).unwrap_or(0),
            spacing_after_tw: resolved.spacing_after.map(|tw| tw.get()).unwrap_or(0),
            border_bottom: resolved.border_bottom.clone(),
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

/// The paragraph text split at explicit page breaks (R-12 D8):
/// within a segment a tab or a hard line/column break mirrors as
/// one space (the R-13 channel lacuna of T10); the page break
/// itself is the segment boundary and contributes no text.
/// Hyperlink runs walk like top-level runs (R-13 par. 5). The
/// first segment is always present, possibly empty.
fn segments(paragraph: &Paragraph) -> Vec<Vec<Chunk<'_>>> {
    fn walk<'a>(run: &'a Run, out: &mut Vec<Vec<Chunk<'a>>>) {
        for content in &run.content {
            match content {
                RunContent::Text(value) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .push(Chunk {
                            run,
                            text: value.clone(),
                        });
                }
                RunContent::Break(BreakKind::Page) => out.push(Vec::new()),
                RunContent::Tab | RunContent::Break(_) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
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
    let mut out = vec![Vec::new()];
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
        }])
        .unwrap_or_else(|err| panic!("{label}: pilcrow shape failed: {err}"));
    shaped
        .break_lines(width_pt)
        .into_iter()
        .next()
        .expect("the probe glyph produces one line")
        .metrics
}
