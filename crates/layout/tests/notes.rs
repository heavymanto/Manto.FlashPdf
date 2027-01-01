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

//! L1 suite of the note areas (task T21b, I-06 amendment, laws
//! L1-L7 of the T21 passo-0 verbale, `TMP\t21\passo0`): hermetic
//! fixtures - hand-computed baselines on the paginate.rs frame, no
//! faces, no corpus, no I/O. Fast lane.
//!
//! The frame of every test: text area from y=1000 to y=5000 twips,
//! column from x=1000. Body and note lines share the metrics A=200,
//! D=100, single=300 twips: the first baseline of a plain paragraph
//! is 1000 + 200 = 1200, every further single line steps
//! round(D + A) = 300, and a boundary without spacing steps 300 too.
//!
//! Laws under test:
//! - L1: a footnote renders on the page where its reference lands;
//! - L2: the footnote stack is bottom-anchored - the last line's
//!   content bottom sits on the effective area bottom (5000);
//! - L3/L4: the separator is a black band starting 2 tw left of the
//!   column, 2880 tw (144 pt) long, 10 tw (0.5 pt) thick, its top
//!   104 tw above the first note line top;
//! - L5: the body rhythm (R-04) holds inside the note area;
//! - L7: the endnote area follows the last body line in flow - the
//!   first endnote line top sits one line of the default style (255)
//!   below the body content bottom;
//! - lacuna 1 of the verbale (never exercised by the corpus): the
//!   note area pulls the body fit floor up to its separator top.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LayoutError, LineFlow, LineNoteRef, NoteFlow, Notes,
    Page, PageRule, ParagraphFlow, SectionFrame, TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The standard frame: text top 1000, bottom 5000, column from
/// x=1000, 6000 twips wide.
fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 6000,
        column_count: 1,
        column_gap_tw: 0,
        column_widths_tw: Vec::new(),
        column_gaps_tw: Vec::new(),
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

/// The body and note line metrics: A=200, D=100, single=300 twips.
fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
}

/// Single spacing (240 = 1.0 line).
fn single() -> LineRule {
    LineRule::Auto { line: 240 }
}

/// A line of the standard column (box at the column origin).
fn line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 0,
        box_width_tw: 6000,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn lines(count: usize) -> Vec<LineFlow> {
    (0..count).map(|_| line()).collect()
}

/// A plain paragraph of section 0: no spacing, single rule, widow
/// control on (the paginate.rs fixture).
fn para(lines: Vec<LineFlow>) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: single(),
        keep_with_next: false,
        keep_lines: false,
        contextual_spacing: false,
        num_id: None,
        style_key: None,
        widow_control: true,
        border_bottom: None,
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        lines,
        page_break_before: false,
        begins_with_page_break: false,
    }
}

/// The same paragraph with the widow control off - the note tests
/// need clean geometric splits, no retreats.
fn para_widow_off(lines: Vec<LineFlow>) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        widow_control: false,
        ..para(lines)
    }
}

/// A note paragraph of section 0: the same plain shape with a
/// configurable `after` (the between-notes spacing of law L5).
fn note_para(lines: Vec<LineFlow>, after_tw: i32) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        spacing_after_tw: after_tw,
        ..para(lines)
    }
}

/// One note flow owning the given paragraphs (indices into the
/// document's paragraph vector).
fn flow(paragraphs: &[usize]) -> NoteFlow {
    NoteFlow {
        paragraphs: paragraphs.to_vec(),
    }
}

/// A line-level footnote reference: the body line that carries it
/// and the footnote flow it brings.
fn reference(paragraph: usize, line: usize, footnote: usize) -> LineNoteRef {
    LineNoteRef {
        paragraph,
        line,
        footnote,
    }
}

/// A one-section document whose note paragraphs live at the tail
/// of the paragraph vector (never in `blocks`: the empty-blocks
/// fallback must read the body only).
fn note_document(
    body: Vec<ParagraphFlow>,
    tail: Vec<ParagraphFlow>,
    footnotes: Vec<NoteFlow>,
    endnotes: Vec<NoteFlow>,
    refs: Vec<LineNoteRef>,
) -> Document {
    let start = body.len();
    let mut paragraphs = body;
    paragraphs.extend(tail);
    Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes {
            start,
            footnotes,
            endnotes,
            refs,
            separator_tw: 255,
        },
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn err(doc: &Document) -> LayoutError {
    paginate(doc).expect_err("the document must not paginate")
}

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|placed| placed.baseline_tw).collect()
}

/// The (paragraph, line, baseline) triples of a page's footnote
/// lines, top to bottom.
fn footnote_triples(page: &Page) -> Vec<(usize, usize, i32)> {
    page.footnotes
        .iter()
        .map(|placed| (placed.paragraph, placed.line, placed.baseline_tw))
        .collect()
}

/// The (paragraph, line, baseline) triples of a page's endnote
/// lines, top to bottom.
fn endnote_triples(page: &Page) -> Vec<(usize, usize, i32)> {
    page.endnotes
        .iter()
        .map(|placed| (placed.paragraph, placed.line, placed.baseline_tw))
        .collect()
}

/// The expected separator: a black band from text_left - 2 = 998,
/// 2880 tw long (x1 = 3878), 10 tw thick, `top` tw from the page
/// top (laws L3/L4).
fn separator(top: i32) -> PageRule {
    PageRule {
        x0_tw: 998,
        x1_tw: 3878,
        top_tw: top,
        thickness_tw: 10,
        color: None,
    }
}

// --- L2/L3/L4: the bottom anchor and the separator -------------------------

#[test]
fn the_note_floor_leaves_the_separator_line_under_the_text() {
    // L-SEPLINE (R-27, `sonda347.py`): the bottom of a line stays one
    // separator line above the first note. The host walks baselines
    // 1350..4650; the eleventh line ends at 4450, the note box starts at
    // 4700.
    for (separator_tw, placed) in [(250, 11), (251, 10)] {
        let mut host = para_widow_off(lines(12));
        host.spacing_before_tw = 150;
        let mut doc = note_document(
            vec![host],
            vec![note_para(lines(1), 0)],
            vec![flow(&[1])],
            Vec::new(),
            vec![reference(0, 0, 0)],
        );
        doc.notes.separator_tw = separator_tw;
        let pages = run(&doc);
        assert_eq!(pages.len(), 2);
        assert_eq!(baselines(&pages[0]).len(), placed);
        assert_eq!(footnote_triples(&pages[0]), vec![(1, 0, 4900)]);
    }
}

/// Twelve lines ending at 1300 + 300 i; the line `at` refers to the notes,
/// whose lines are 300 tw high above 5000.
fn noted(at: usize, notes: &[usize]) -> Vec<Page> {
    let count = notes.len();
    run(&note_document(
        vec![para_widow_off(lines(12))],
        notes.iter().map(|&n| note_para(lines(n), 0)).collect(),
        (1..=count).map(|paragraph| flow(&[paragraph])).collect(),
        Vec::new(),
        (0..count).map(|note| reference(0, at, note)).collect(),
    ))
}

#[test]
fn a_note_without_room_goes_on_at_the_next_page() {
    // L-NOTESPLIT (R-27, `sonda341.py`): the tenth line ends at 4000, the
    // floor is 4145 over two lines of the note and 3845 over three.
    let pages = noted(9, &[3]);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]).len(), 10);
    assert_eq!(
        footnote_triples(&pages[0]),
        vec![(1, 0, 4600), (1, 1, 4900)]
    );
    assert_eq!(baselines(&pages[1]).len(), 2);
    assert_eq!(footnote_triples(&pages[1]), vec![(1, 2, 4900)]);
    assert_eq!(pages[1].footnote_separators, vec![separator(4596)]);
}

#[test]
fn a_line_without_room_for_one_line_of_its_note_moves() {
    // The last line ends at 4600, over the 4445 of one note line. The lines
    // before it do not wait for the note.
    let pages = noted(11, &[3]);
    assert_eq!(baselines(&pages[0]).len(), 11);
    assert!(pages[0].footnotes.is_empty());
    assert_eq!(baselines(&pages[1]), vec![1200]);
    assert_eq!(footnote_triples(&pages[1]).len(), 3);
}

#[test]
fn only_the_last_note_of_a_line_is_cut() {
    // L-NOTESPLIT (`sonda344.py`): two lines of note fit under the tenth
    // line, a whole one and the first of the next.
    let pages = noted(9, &[1, 3]);
    assert_eq!(baselines(&pages[0]).len(), 10);
    assert_eq!(
        footnote_triples(&pages[0]),
        vec![(1, 0, 4600), (2, 0, 4900)]
    );
    assert_eq!(footnote_triples(&pages[1]).len(), 2);
    // A first note that does not fit whole moves the line.
    let pages = noted(9, &[3, 1]);
    assert_eq!(baselines(&pages[0]).len(), 9);
    assert!(pages[0].footnotes.is_empty());
    assert_eq!(footnote_triples(&pages[1]).len(), 4);
}

#[test]
fn footnote_area_is_bottom_anchored_with_separator() {
    // One body line (baseline 1200) carrying one reference to a
    // single-line footnote. The stack laid from a virtual top of 0
    // reads baseline 200, content bottom 300; the anchor shift is
    // 5000 - 300 = 4700, so the note baseline is 4900 and its top
    // 4700 (L2: 4900 + D 100 = 5000, the area bottom). The
    // separator tops 104 tw above the first line top: 4700 - 104
    // = 4596 (L4), from x 998 to 3878 (L3).
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1])],
        Vec::new(),
        vec![reference(0, 0, 0)],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    // The empty-blocks fallback reads the body only: the note
    // paragraph never places as body content.
    assert_eq!(baselines(&pages[0]), vec![1200]);
    assert_eq!(footnote_triples(&pages[0]), vec![(1, 0, 4900)]);
    let note = &pages[0].footnotes[0];
    assert_eq!(note.box_tw.x0_tw, 1000);
    assert_eq!(note.box_tw.y0_tw, 4700);
    assert_eq!(note.box_tw.height_tw, 300);
    assert_eq!(pages[0].footnote_separators, vec![separator(4596)]);
    assert!(pages[0].endnotes.is_empty());
    assert_eq!(pages[0].endnote_separator, None);
}

#[test]
fn footnote_stack_follows_the_body_rhythm() {
    // Two references (one per body paragraph), two footnotes: the
    // first note has two lines, the second one. L5 inside the
    // area: the stack from a virtual top of 0 reads 200, then 500
    // (intra-paragraph step 300), then 1000 (boundary 300 + the
    // first note's `after` 200); content bottom 1100, anchor shift
    // 5000 - 1100 = 3900 -> baselines 4100, 4400, 4900. The
    // separator tops 3900 - 104 = 3796.
    let doc = note_document(
        vec![para(lines(1)), para(lines(1))],
        vec![note_para(lines(2), 200), note_para(lines(1), 0)],
        vec![flow(&[2]), flow(&[3])],
        Vec::new(),
        vec![reference(0, 0, 0), reference(1, 0, 1)],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
    assert_eq!(
        footnote_triples(&pages[0]),
        vec![(2, 0, 4100), (2, 1, 4400), (3, 0, 4900)]
    );
    assert_eq!(pages[0].footnote_separators, vec![separator(3796)]);
}

// --- L1: the page of the reference -----------------------------------------

#[test]
fn footnote_lands_on_the_reference_page() {
    // A 14-line body paragraph (widow control off): 13 lines fit
    // page 1 (baselines 1200..4800), line 13 moves to page 2. The
    // reference sits on line 13, so the note renders on page 2
    // (L1) and page 1 carries no note area at all.
    let doc = note_document(
        vec![para_widow_off(lines(14))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1])],
        Vec::new(),
        vec![reference(0, 13, 0)],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]).len(), 13);
    assert_eq!(baselines(&pages[0])[12], 4800);
    assert!(pages[0].footnotes.is_empty());
    assert_eq!(pages[0].footnote_separators, Vec::new());
    assert_eq!(baselines(&pages[1]), vec![1200]);
    assert_eq!(footnote_triples(&pages[1]), vec![(1, 0, 4900)]);
    assert_eq!(pages[1].footnote_separators, vec![separator(4596)]);
}

// --- lacuna 1: the dynamic floor -------------------------------------------

#[test]
fn note_area_pulls_the_body_fit_floor_up() {
    // A 12-line body paragraph whose FIRST line carries the
    // reference: the single-line note reserves the area from the
    // separator top 4596 down, so a body line fits only while
    // baseline + 100 <= 4596 - baselines 1200..4200, 11 lines.
    // Line 11 (baseline 4500, bottom 4600) would fit the raw area
    // (5000) but not the floor: it moves to page 2, which carries
    // no reference and therefore no note area.
    let doc = note_document(
        vec![para_widow_off(lines(12))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1])],
        Vec::new(),
        vec![reference(0, 0, 0)],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]).len(), 11);
    assert_eq!(baselines(&pages[0])[10], 4200);
    assert_eq!(footnote_triples(&pages[0]), vec![(1, 0, 4900)]);
    assert_eq!(pages[0].footnote_separators, vec![separator(4596)]);
    assert_eq!(baselines(&pages[1]), vec![1200]);
    assert!(pages[1].footnotes.is_empty());
    assert_eq!(pages[1].footnote_separators, Vec::new());
}

#[test]
fn body_floor_lifts_one_note_ascent_above_the_separator() {
    // T21c law (leg-10 p6 diagnosis, `TMP\t22\fix3`), RE-PINNED by
    // the T31k stage 2a errata: the separator is itself a line of
    // the note font - its line box lifts the body fit floor one
    // note ascent above the rule (4596 - A 200 = 4396). The floor
    // value survives; the FIT FORM does not: the T31k law
    // L-NOTEFLOOR reads the BASELINE against the floor (the real
    // 07725 p3 evidence - LO places the line whose bottom crosses
    // the floor while its baseline stays under it; the bottom-form
    // reading of this very fixture was the quantization of the
    // leg-10 case, not the law).
    //
    // Discriminator: the host paragraph carries before = 100, so
    // its baselines run 1300 + 300k. The eleventh line (baseline
    // 4300, bottom 4400) crosses the floor with its BOTTOM but not
    // with its baseline: it PLACES. The twelfth (4600) fails both.
    let mut host = para_widow_off(lines(12));
    host.spacing_before_tw = 100;
    let doc = note_document(
        vec![host],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1])],
        Vec::new(),
        vec![reference(0, 0, 0)],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    // Page 1: baselines 1300 (before applies at document start)
    // through 4300 - the eleventh line's baseline fits the floor
    // 4396 even though its bottom (4400) crosses it.
    assert_eq!(
        baselines(&pages[0]),
        vec![
            1300, 1600, 1900, 2200, 2500, 2800, 3100, 3400, 3700, 4000, 4300
        ]
    );
    // The note area itself is unchanged: bottom-anchored, separator
    // at 4596 (the law lifts the floor, never the separator).
    assert_eq!(footnote_triples(&pages[0]), vec![(1, 0, 4900)]);
    assert_eq!(pages[0].footnote_separators, vec![separator(4596)]);
    // Page 2: the moved line, fresh-page anchor (the before is
    // suppressed at page start), no note area.
    assert_eq!(baselines(&pages[1]), vec![1200]);
    assert!(pages[1].footnotes.is_empty());
    assert_eq!(pages[1].footnote_separators, Vec::new());
}

#[test]
fn body_fit_is_unchanged_without_references() {
    // The control of the floor test: the same 12-line paragraph
    // with a note flow that no reference brings - no note area,
    // no floor, all 12 lines on one page (baselines 1200..4500).
    let doc = note_document(
        vec![para_widow_off(lines(12))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1])],
        Vec::new(),
        Vec::new(),
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]).len(), 12);
    assert_eq!(baselines(&pages[0])[11], 4500);
    assert!(pages[0].footnotes.is_empty());
    assert_eq!(pages[0].footnote_separators, Vec::new());
}

#[test]
fn table_placement_respects_the_note_floor() {
    // The floor also binds the table rows (lacuna 1): a body line
    // with a reference followed by a table of single-line rows.
    // T21c: the floor is one separator ascent below the separator
    // top - T31m (law L-SEPASCENT): 4596 - 178 = 4418 (the T21c
    // reading of a note ascent - 4396 - was the quantization of
    // the leg-10 case; re-pinned with errata). The table opens at
    // the body content bottom 1300 (b0), its first cell line at
    // 1300 + 10 + 200 = 1510, every row 310 tall. Row k's line
    // bottom is 1610 + 310k: rows 0..9 fit (row 9 bottom 4400 <=
    // 4418), row 10 (bottom 4710) crosses the separator line box
    // and re-opens on page 2 at the page top.
    let doc = Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes {
            start: 1,
            footnotes: vec![flow(&[1])],
            endnotes: Vec::new(),
            refs: vec![reference(0, 0, 0)],
            separator_tw: 255,
        },
        paragraphs: vec![para(lines(1)), note_para(lines(1), 0)],
        tables: vec![table(11)],
        blocks: vec![FlowBlock::Paragraph(0), FlowBlock::Table(0)],
    };
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1200]);
    assert_eq!(pages[0].tables.len(), 1);
    assert_eq!(pages[0].tables[0].rows.len(), 10);
    assert_eq!(pages[0].tables[0].rows[0].top_tw, 1300);
    assert_eq!(pages[0].tables[0].rows[0].height_tw, 310);
    assert_eq!(footnote_triples(&pages[0]), vec![(1, 0, 4900)]);
    assert_eq!(pages[0].footnote_separators, vec![separator(4596)]);
    // Page 2: the re-opened row at the page top, no note area
    // (the reference line stayed on page 1).
    assert!(pages[1].lines.is_empty());
    assert_eq!(pages[1].tables.len(), 1);
    let row = &pages[1].tables[0].rows[0];
    assert_eq!(row.row, 10);
    assert_eq!(row.top_tw, 1000);
    assert!(row.continuation);
    assert_eq!(row.lines[0].baseline_tw, 1210);
    assert!(pages[1].footnotes.is_empty());
    assert_eq!(pages[1].footnote_separators, Vec::new());
}

/// The table fixture of the tables.rs suite: border 10 tw, left
/// offset -108, `count` single-line rows in one column.
fn table(count: usize) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![3000, 3000],
        // L-ENTRY-BT flip: every generated row carries bt 10 (the
        // `rows` expr is a closure collection, so the derived form
        // cannot clone it).
        entry_bt_tw: 10,
        rows: (0..count)
            .map(|_| TableRowFlow {
                cells: vec![TableCellFlow {
                    paragraphs: vec![CellParagraphFlow {
                        lead_single_tw: 240,
                        contextual_spacing: false,
                        style_id: None,
                        note_flows: Vec::new(),
                        ink_exceed_tw: 0,
                        widow_control: true,
                        line_rule: single(),
                        spacing_before_tw: 0,
                        spacing_after_tw: 0,
                        border_bottom: None,
                        lines: cell_lines(1),
                    }],
                    blocks: Vec::new(),
                    v_align: VAlign::Top,
                    vmerge_host: false,
                    vmerge_rows: 0,
                    blank: false,
                    opens_blank: false,
                }],
                tr_height: None,
                tbl_header: false,
                cant_split: false,
                keep_with_next: false,
                border_top_tw: 10,
                cells_top_tw: 10,
                own_border_top_tw: 10,
                cells_own_top_tw: 10,
                border_bottom_tw: 10,
                cells_bottom_tw: 10,
                margin_top_tw: 0,
                margin_bottom_tw: 0,
                has_empty_cell: false,
                anchor_footprint_tw: None,
            })
            .collect(),
        nested: None,
    }
}

/// One cell line of column 0 (the tables.rs fixture: 108 tw inside
/// the column start, 216 narrower than the column).
fn cell_lines(count: usize) -> Vec<LineFlow> {
    (0..count)
        .map(|_| LineFlow {
            metrics: body(),
            box_left_tw: 108,
            box_width_tw: 2784,
            page_break_after: false,
            column_break_after: false,
            image_height_tw: None,
        })
        .collect()
}

// --- L7: the endnote area ---------------------------------------------------

#[test]
fn endnote_area_flows_after_the_body() {
    // One body line (baseline 1200, content bottom 1300) and a
    // two-line endnote flow. L7: the first endnote line top sits
    // one line of the default style (255) below the body content bottom -
    // 1300 + 255 = 1555, baseline 1755 - and the second line steps
    // 300 to 2055. The separator tops 1555 - 104 = 1451.
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(2), 0)],
        Vec::new(),
        vec![flow(&[1])],
        Vec::new(),
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1200]);
    assert_eq!(endnote_triples(&pages[0]), vec![(1, 0, 1755), (1, 1, 2055)]);
    let note = &pages[0].endnotes[0];
    assert_eq!(note.box_tw.x0_tw, 1000);
    assert_eq!(note.box_tw.y0_tw, 1555);
    assert_eq!(pages[0].endnote_separator, Some(separator(1451)));
    assert!(pages[0].footnotes.is_empty());
    assert_eq!(pages[0].footnote_separators, Vec::new());
}

#[test]
fn endnote_area_overflows_to_the_next_page() {
    // A 12-line endnote flow: the first 11 lines fit page 1
    // (baselines 1755..4755, bottom 4855), line 11 (baseline 5055)
    // does not and restarts on page 2 at the page-top anchor 1200.
    // Only the page where the area opens carries the separator.
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(12), 0)],
        Vec::new(),
        vec![flow(&[1])],
        Vec::new(),
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(endnote_triples(&pages[0]).len(), 11);
    assert_eq!(endnote_triples(&pages[0])[10], (1, 10, 4755));
    assert_eq!(pages[0].endnote_separator, Some(separator(1451)));
    assert!(pages[1].lines.is_empty());
    assert_eq!(endnote_triples(&pages[1]), vec![(1, 11, 1200)]);
    assert_eq!(pages[1].endnote_separator, None);
}

#[test]
fn footnote_and_endnote_areas_coexist() {
    // One body line carrying a footnote reference, one endnote
    // flow: both areas land on the same page, each with its own
    // separator - the footnote stack bottom-anchored (4900), the
    // endnote area in flow (1755).
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(1), 0), note_para(lines(1), 0)],
        vec![flow(&[1])],
        vec![flow(&[2])],
        vec![reference(0, 0, 0)],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(footnote_triples(&pages[0]), vec![(1, 0, 4900)]);
    assert_eq!(pages[0].footnote_separators, vec![separator(4596)]);
    assert_eq!(endnote_triples(&pages[0]), vec![(2, 0, 1755)]);
    assert_eq!(pages[0].endnote_separator, Some(separator(1451)));
}

#[test]
fn the_endnotes_start_one_default_line_below_the_body() {
    // L-SEPLINE (R-27, `sonda348.py`, `sonda699.py`): the room above the
    // endnotes is the line of the separator, whatever their first line.
    for separator_tw in [115, 255, 368] {
        for height_pt in [0.0, 40.0] {
            let mut tall = lines(1);
            tall[0].metrics.ascent_pt += height_pt;
            let mut doc = note_document(
                vec![para(lines(1))],
                vec![note_para(tall, 0)],
                Vec::new(),
                vec![flow(&[1])],
                Vec::new(),
            );
            doc.notes.separator_tw = separator_tw;
            let pages = run(&doc);
            let note = &pages[0].endnotes[0];
            assert_eq!(note.box_tw.y0_tw, 1300 + separator_tw, "{height_pt}");
        }
    }
}

#[test]
fn the_room_under_a_last_image_does_not_push_the_endnotes() {
    // L-SEPLINE (R-27, `sonda700.py`): the multiple of a line of images
    // leaves its room below them, and the separator does not count it. A
    // short image keeps the line of its style, 200 here.
    for (height_tw, descent_tw, below_tw) in [(800, 100, 0), (160, 140, 40)] {
        let mut body = para(lines(1));
        body.line_rule = shaping::LineRule::Auto { line: 360 };
        body.lines[0].image_height_tw = Some(height_tw);
        body.lines[0].metrics = LineMetrics {
            ascent_pt: f64::from(height_tw) / 20.0,
            ambient_ascent_pt: 0.0,
            descent_pt: f64::from(descent_tw) / 20.0,
            single_tw: 0,
            blank_single_tw: 0,
        };
        let doc = note_document(
            vec![body],
            vec![note_para(lines(1), 0)],
            Vec::new(),
            vec![flow(&[1])],
            Vec::new(),
        );
        let page = &run(&doc)[0];
        let bottom_tw = page.lines[0].baseline_tw + below_tw;
        assert_eq!(page.endnotes[0].box_tw.y0_tw, bottom_tw + 255);
    }
}

// --- the reference set ------------------------------------------------------

#[test]
fn two_references_to_one_footnote_render_once() {
    // Two references to the same footnote on the same line: the
    // note renders once (the flow set deduplicates).
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1])],
        Vec::new(),
        vec![reference(0, 0, 0), reference(0, 0, 0)],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(footnote_triples(&pages[0]), vec![(1, 0, 4900)]);
}

#[test]
fn two_notes_on_one_line_both_render() {
    // Two references to two footnotes on the same line: both
    // render, in reference order. The stack from a virtual top of
    // 0 reads 200 and 500 (boundary 300, no spacing), content
    // bottom 600, shift 4400 -> baselines 4600 and 4900.
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(1), 0), note_para(lines(1), 0)],
        vec![flow(&[1]), flow(&[2])],
        Vec::new(),
        vec![reference(0, 0, 0), reference(0, 0, 1)],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(
        footnote_triples(&pages[0]),
        vec![(1, 0, 4600), (2, 0, 4900)]
    );
}

// --- the validation exemptions and errors -----------------------------------

#[test]
fn note_paragraphs_are_exempt_from_block_references() {
    // With explicit blocks the body paragraph is referenced and
    // the note paragraph is not - the tail is exempt from the
    // "referenced by no block" check (I-06 amendment).
    let doc = Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes {
            start: 1,
            footnotes: vec![flow(&[1])],
            endnotes: Vec::new(),
            refs: vec![reference(0, 0, 0)],
            separator_tw: 255,
        },
        paragraphs: vec![para(lines(1)), note_para(lines(1), 0)],
        tables: Vec::new(),
        blocks: vec![FlowBlock::Paragraph(0)],
    };
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(footnote_triples(&pages[0]), vec![(1, 0, 4900)]);
}

#[test]
fn a_block_referencing_a_note_paragraph_is_rejected() {
    let doc = Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes {
            start: 1,
            footnotes: vec![flow(&[1])],
            endnotes: Vec::new(),
            refs: Vec::new(),
            separator_tw: 255,
        },
        paragraphs: vec![para(lines(1)), note_para(lines(1), 0)],
        tables: Vec::new(),
        blocks: vec![FlowBlock::Paragraph(0), FlowBlock::Paragraph(1)],
    };
    assert!(matches!(err(&doc), LayoutError::InvalidDocument(_)));
}

#[test]
fn reference_to_a_missing_footnote_is_rejected() {
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1])],
        Vec::new(),
        vec![reference(0, 0, 3)],
    );
    assert!(matches!(err(&doc), LayoutError::InvalidDocument(_)));
}

#[test]
fn note_flow_outside_the_tail_is_rejected() {
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[0])],
        Vec::new(),
        Vec::new(),
    );
    assert!(matches!(err(&doc), LayoutError::InvalidDocument(_)));
}

#[test]
fn reference_into_the_tail_is_rejected() {
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1])],
        Vec::new(),
        vec![reference(1, 0, 0)],
    );
    assert!(matches!(err(&doc), LayoutError::InvalidDocument(_)));
}

#[test]
fn duplicate_note_paragraph_is_rejected() {
    let doc = note_document(
        vec![para(lines(1))],
        vec![note_para(lines(1), 0)],
        vec![flow(&[1]), flow(&[1])],
        Vec::new(),
        Vec::new(),
    );
    assert!(matches!(err(&doc), LayoutError::InvalidDocument(_)));
}

#[test]
fn note_start_beyond_the_paragraphs_is_rejected() {
    let doc = Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes {
            start: 5,
            footnotes: Vec::new(),
            endnotes: Vec::new(),
            refs: Vec::new(),
            separator_tw: 255,
        },
        paragraphs: vec![para(lines(1)), note_para(lines(1), 0)],
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    assert!(matches!(err(&doc), LayoutError::InvalidDocument(_)));
}
