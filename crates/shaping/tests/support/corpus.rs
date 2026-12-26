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

//! Bench-side corpus helpers for the golden line gates (T10, I-05
//! "Verifica"): the production slice that turns a corpus document
//! into shaper input plus the breaking thread, shared by the L2
//! sample gate (`golden_lines.rs`) and the L3 corpus gate
//! (`corpus_lines.rs`). Each gate includes it with `#[path]`, so
//! every test binary compiles it on its own and the L1 fast lane
//! never pulls the OOXML side.
//!
//! Nothing here is frozen: faces, sizes and widths resolve from the
//! documents on every run. The frozen parts of the gates live
//! elsewhere (the L2 fixture, the L3 golden artifact), per Sacra 5.

use std::path::{Path, PathBuf};

use docx_model::{Block, BreakKind, ColumnLayout, Document, Paragraph, Run, RunContent, Section};
use docx_styles::Styles;
use fonts::{FontFace, FontStore, FontStyle};
use shaping::ShapeRun;

/// The testbench corpus: `<repo>/../../../testbench/corpus`.
pub fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/corpus")
        .canonicalize()
        .expect("testbench corpus not found: expected the repo-inside-root layout")
}

/// The top-level body paragraphs of the document in document order,
/// each with the section it belongs to (tables excluded): the same
/// walk the golden side freezes paragraph indices over. The
/// paragraph that carries a section break closes its section and
/// belongs to it (`w:sectPr` inside `w:pPr`, OOXML; the parser
/// agrees), so the indices are stable across sections.
pub fn body_pairs(document: &Document) -> Vec<(&Section, &Paragraph)> {
    let mut out = Vec::new();
    for section in &document.sections {
        for block in &section.body {
            if let Block::Paragraph(paragraph) = block {
                out.push((section, paragraph));
            }
        }
    }
    out
}

/// The wrap width of a section's body threads (twips): the filo for
/// a single column, the per-column box `(filo - (N-1)*gap)/N` for a
/// multi-column section (T22a law L1 - the mirror of
/// `engine::compose`, integer division, a non-dividing filo floors).
fn wrap_width_tw(section: &Section) -> i32 {
    let page = &section.page;
    let filo = page.width.get() - page.margins.left.get() - page.margins.right.get();
    match section.columns {
        ColumnLayout::Single => filo,
        ColumnLayout::Multiple { count, space_tw } => {
            (filo - (count as i32 - 1) * space_tw.get()) / count as i32
        }
    }
}

/// The breaking thread of a paragraph (pt): the wrap width of the
/// section (per-column for a multi-column section, T22a) minus the
/// resolved left and right indents (R-05 is not frozen here: it is
/// resolved from the document every run). Single columns keep the
/// exact pre-T22a point arithmetic - the mirror of `engine::compose`
/// (`wrap_widths`), so the byte-identity of the single-column corpus
/// holds on both sides.
pub fn thread_width(section: &Section, styles: &Styles, paragraph: &Paragraph) -> f64 {
    let mut width = match section.columns {
        ColumnLayout::Single => {
            section.page.width.to_points()
                - section.page.margins.left.to_points()
                - section.page.margins.right.to_points()
        }
        ColumnLayout::Multiple { .. } => wrap_width_tw(section) as f64 / 20.0,
    };
    if let Some(indent) = styles.resolve_paragraph(paragraph).indent {
        if let Some(left) = indent.left {
            width -= left.to_points();
        }
        if let Some(right) = indent.right {
            width -= right.to_points();
        }
    }
    width
}

/// The first line's own thread (T18a, R-05 par. 4.3): `(left_tw,
/// width_tw, width_pt)` or `None` when the resolved indent carries
/// neither `firstLine` nor `hanging`, or when the numbering is
/// effective - a numId defined in numbering.xml (bullets included)
/// owns its first line, the level `hanging` is the marker zone of
/// the T16 law L1 (the same discriminator as the production walk,
/// I-08 amendment). `firstLine` wins over `hanging` (R-05 D3); the
/// width derives from the clamped twips so the breaker, the layout
/// box and the `w:jc` placement read the very same box.
// The L2 golden gate breaks with the plain thread (its slice
// carries no first-line geometry): per-binary analysis, shared
// support.
#[allow(dead_code)]
pub fn first_line_thread(
    section: &Section,
    styles: &Styles,
    paragraph: &Paragraph,
) -> Option<(i32, i32, f64)> {
    let resolved = styles.resolve_paragraph(paragraph);
    if resolved
        .numbering
        .filter(|numbering| numbering.num_id != 0)
        .and_then(|numbering| styles.numbering_instance(numbering.num_id))
        .is_some()
    {
        return None;
    }
    let indent = resolved.indent?;
    let shift_tw = match (indent.first_line, indent.hanging) {
        (Some(first_line), _) => first_line.get(),
        (None, Some(hanging)) => -hanging.get(),
        (None, None) => 0,
    };
    if shift_tw == 0 {
        return None;
    }
    let mut width_tw = wrap_width_tw(section);
    if let Some(indent) = resolved.indent {
        if let Some(left) = indent.left {
            width_tw -= left.get();
        }
        if let Some(right) = indent.right {
            width_tw -= right.get();
        }
    }
    let box_width_tw = (width_tw - shift_tw).max(0);
    let left_tw = indent.left.map(|left| left.get()).unwrap_or(0) + shift_tw;
    Some((left_tw, box_width_tw, box_width_tw as f64 / 20.0))
}

/// The text chunks of a paragraph in document order, hyperlink runs
/// included (their text is visible in the reference, R-13 par. 5;
/// they are resolved with the same `resolve_run` call, I-03). Tabs
/// and breaks become one space, mirroring the R-13 extract.
// The L3 corpus gate breaks unit by unit (T18b): per-binary
// analysis, shared support.
#[allow(dead_code)]
pub fn text_chunks(paragraph: &Paragraph) -> Vec<(&Run, String)> {
    fn walk<'a>(run: &'a Run, out: &mut Vec<(&'a Run, String)>) {
        for content in &run.content {
            match content {
                RunContent::Text(value) => out.push((run, value.clone())),
                RunContent::Hyperlink(hyperlink) => {
                    for nested in &hyperlink.runs {
                        walk(nested, out);
                    }
                }
                RunContent::Tab | RunContent::Break(_) => out.push((run, " ".to_string())),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for run in &paragraph.runs {
        walk(run, &mut out);
    }
    out
}

/// The hard-line-break units of a paragraph (T18b mirror of the
/// production `segments`): a `w:br` textWrapping closes the line and
/// opens the next unit; tabs and page/column breaks keep the T10
/// space mirror (the page split is the paginator's, not the
/// breaker's - the frozen br-page class measures this slice).
// The L2 golden gate breaks the whole paragraph (its slice carries
// no hard line break): per-binary analysis, shared support.
#[allow(dead_code)]
pub fn text_units(paragraph: &Paragraph) -> Vec<Vec<(&Run, String)>> {
    fn walk<'a>(run: &'a Run, out: &mut Vec<Vec<(&'a Run, String)>>) {
        for content in &run.content {
            match content {
                RunContent::Text(value) => out
                    .last_mut()
                    .expect("the first unit opens the list")
                    .push((run, value.clone())),
                RunContent::Break(BreakKind::Line) => out.push(Vec::new()),
                RunContent::Tab | RunContent::Break(_) => out
                    .last_mut()
                    .expect("the first unit opens the list")
                    .push((run, " ".to_string())),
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

/// The resolved ShapeRun list of a chunk list: every chunk keeps its
/// resolved face and size, so mixed-font paragraphs shape with their
/// real advances. The face resolver is the caller's: the L2 gate
/// resolves through the store on every chunk, the L3 gate memoizes
/// the loaded faces (the corpus repeats a handful of families over
/// thousands of paragraphs). Shared by `shape_runs_with` (the whole
/// paragraph, L2 golden gate) and `shape_units_with` (per hard line
/// break, L3 corpus gate, T18b).
fn shape_chunk_list(
    styles: &Styles,
    paragraph: &Paragraph,
    chunks: &[(&Run, String)],
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
) -> Vec<ShapeRun> {
    let mut runs = Vec::new();
    for (run, text) in chunks {
        if text.is_empty() {
            continue;
        }
        let props = styles.resolve_run(paragraph, run);
        let family = props
            .font_family
            .as_deref()
            .expect("resolved run must carry a family (docDefaults, R-01)");
        let size_pt = props
            .font_size
            .expect("resolved run must carry a size (docDefaults, R-01)")
            .to_points();
        let bold = props.bold.unwrap_or(false);
        let italic = props.italic.unwrap_or(false);
        runs.push(ShapeRun {
            text: text.clone(),
            face: face_for(family, bold, italic),
            size_pt,
            // T12e GREEN: the gate slice mirrors the production walk
            // (`engine::compose`) - the resolved kern/tracking reach
            // the shaper here too, or the gate would measure a stale
            // slice while the raster gate measures the new one.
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
    runs
}

/// The resolved runs of a whole paragraph, ready for the shaper
/// (tabs and breaks mirrored as one space, the T10 slice).
// The L3 corpus gate breaks unit by unit (T18b): per-binary
// analysis, shared support.
#[allow(dead_code)]
pub fn shape_runs_with(
    styles: &Styles,
    paragraph: &Paragraph,
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
) -> Vec<ShapeRun> {
    shape_chunk_list(styles, paragraph, &text_chunks(paragraph), face_for)
}

/// The resolved runs of every hard-line-break unit of a paragraph
/// (T18b mirror of the production `segments`): unit 0 breaks against
/// the first-line thread when the paragraph owns one, the units a
/// `w:br` opens break against the plain thread (the first-line box
/// belongs to the paragraph's first line only, T18a). An empty unit
/// shapes to no runs: the caller places the empty closing line.
// The L2 golden gate breaks the whole paragraph (its slice carries
// no hard line break): per-binary analysis, shared support.
#[allow(dead_code)]
pub fn shape_units_with(
    styles: &Styles,
    paragraph: &Paragraph,
    face_for: &mut impl FnMut(&str, bool, bool) -> FontFace,
) -> Vec<Vec<ShapeRun>> {
    let units = text_units(paragraph);
    let mut out = Vec::with_capacity(units.len());
    for chunks in units {
        out.push(shape_chunk_list(styles, paragraph, &chunks, face_for));
    }
    out
}

/// The plain face resolver: select and load through the store, no
/// memoization.
pub fn store_face(store: &FontStore, family: &str, bold: bool, italic: bool) -> FontFace {
    let selected = store.select(family, FontStyle { bold, italic });
    store
        .load(&selected)
        .expect("the selected face must load (bench fonts are installed)")
}

/// The golden-side channel tolerance (R-13 par. 4.1), mirrored from
/// `testbench/tools/golden_lines_l3.py`: whitespace runs collapse to
/// one space, the ends trim, a space before punctuation goes -
/// `pdftotext -layout` measures words, not spacing. Applied to
/// `Line::text` before the L3 comparison so both sides carry the
/// same cleanup; the break positions are unaffected (they are the
/// line sequence itself).
// The L2 gate does not compare through the channel: per-binary
// analysis, shared support.
#[allow(dead_code)]
pub fn channel_clean(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut pending_space = false;
    for character in text.chars() {
        if character.is_whitespace() {
            pending_space = true;
        } else {
            if pending_space && !collapsed.is_empty() {
                collapsed.push(' ');
            }
            pending_space = false;
            collapsed.push(character);
        }
    }
    let mut out = String::with_capacity(collapsed.len());
    let mut previous_space = false;
    for character in collapsed.chars() {
        if previous_space && matches!(character, '.' | ';' | ',' | ':' | '!' | '?') {
            // The space before the punctuation is dropped.
        } else {
            out.push(character);
        }
        previous_space = character == ' ';
    }
    out
}
