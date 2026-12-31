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

//! L1 tests of the label race (T22g fix4, ratifica differita): the
//! LO emission law of the naked-glyph re-anchors, the second half of
//! the T22g placement law.
//!
//! Black-box evidence (no LO source read):
//!
//! - `TMP\t22\fix3\order.txt`: the subset code assignment follows
//!   the painting order - the label of a glyph (what its ToUnicode
//!   entry says) is the text of its FIRST use in paint order, per
//!   face. In tec-05/tec-08 the footer ("Unità di...") paints before
//!   the body on the SAME face, so the base glyph of the à cluster
//!   gets label 'à' and the 275 naked body 'a's all mismatch;
//!   com-10's body starts "Via dei..." (naked 'a' first), so its
//!   naked uses match and only the clusters span;
//! - `TMP\t22\fix3\footer_ops.txt`: the label-matching cluster still
//!   spans (the fix3 group law is unconditional) and every NAKED use
//!   with text != label gets `/Span ActualText` plus a double
//!   re-anchor - the span closes before it and after it, the
//!   following text re-anchoring at the floor of the layout pen;
//! - `TMP\t22\fix3\stream_order5.txt`: the painting order inside a
//!   page is header, then footer, then body - the walk that feeds
//!   the race;
//! - `TMP\t22\fix3\ourline3.txt`: the regression quantification -
//!   without the naked re-anchor our pen drifts from LO's by steps
//!   of -0.111 pt per span, up to -0.687 pt at line end (tec-05).
//!
//! Laws under test:
//!
//! - `LabelRace` keys (render font index, glyph id) -> the text of
//!   the first use seen (first-wins, never re-noted);
//! - `refine` walks a line's uses in order, notes the first uses and
//!   returns the glyph indices of the NAKED uses whose text differs
//!   from the label - the re-anchor set. Group uses (a decomposition
//!   base) note their cluster but never enter the set: their
//!   re-anchor is structural (fix3 spans every group), and the first
//!   use never re-anchors;
//! - `place_line_reanchors(line, box, extra)` places the line with
//!   the extra re-anchor set: a set member that is not a cluster
//!   base closes the open span before it and after it (a single-
//!   glyph placed run), the following glyph re-anchoring at
//!   `run_origin + floor(pen) + stretch` - the same anchor the mark
//!   closures use, on the CONTINUING pen (the carry never restarts
//!   inside a run);
//! - `place_line` is `place_line_reanchors` with the empty set: the
//!   T22g fix3 output stays identical (compat pin).
//!
//! RED stage: compile-time (`LineUse`, `ComposedLine::uses`,
//! `place_line_reanchors`, `engine::labels::LabelRace`).

use docx_model::Alignment;
use engine::align::{
    ComposedLine, LineActualSpan, LineGlyph, LineRun, LineUse, place_line, place_line_reanchors,
};
use engine::labels::LabelRace;
use mantoconvert_units::Twips;
use pdf_out::{Color, PlacedRun};

/// One inch of left edge, 7200 tw of thread (the verbale fixtures).
const BOX_LEFT: i32 = 1440;
const BOX_WIDTH: i32 = 7200;

/// A plain black run at 11 pt on font `font`, 1000 units per em, no
/// tracking.
fn run(font: usize) -> LineRun {
    LineRun {
        font,
        size_pt: 11.0,
        color: Color::default(),
        underline: false,
        highlight: None,
        baseline_offset_tw: 0,
        units_per_em: 1000,
        tracking_tw: 0,
        revision: None,
        scale: 1.0,
        zero_ink: false,
        glyph_scale: 1.0,
    }
}

/// A word glyph of `units` font units on run 0.
fn glyph(id: u16, units: i32) -> LineGlyph {
    LineGlyph {
        id,
        advance_pt: units as f64 / 1000.0 * 11.0,
        run: 0,
        stretchable: false,
        advance_units: units,
        x_offset_pt: 0.0,
        gap_tw: 0,
        east_asian: false,
    }
}

/// A zero-advance combining mark drawn at the pen plus `x_offset_pt`.
fn mark(id: u16, x_offset_pt: f64) -> LineGlyph {
    LineGlyph {
        id,
        advance_pt: 0.0,
        run: 0,
        stretchable: false,
        advance_units: 0,
        x_offset_pt,
        gap_tw: 0,
        east_asian: false,
    }
}

/// The line under test: one run of font 0, left aligned, closing its
/// paragraph (no justify stretch - the placement law under test is
/// the re-anchor, not the e-rule).
fn line_with(
    glyphs: Vec<LineGlyph>,
    actual: Vec<LineActualSpan>,
    uses: Vec<LineUse>,
    width_pt: f64,
) -> ComposedLine {
    ComposedLine {
        centre_pt: None,
        alignment: Alignment::Left,
        last_line: true,
        compressed: false,
        marker: None,
        anchors: Vec::new(),
        runs: vec![run(0)],
        glyphs,
        actual,
        uses,
        images: Vec::new(),
        math: Vec::new(),
        checkboxes: Vec::new(),
        width_pt,
    }
}

/// One expected glyph: `(id, advance_pt, x_offset_pt)`.
type ExpectedGlyph = (u16, f64, f64);

/// One expected placed run: `(origin_tw, glyphs)`.
type ExpectedRun = (i32, &'static [ExpectedGlyph]);

/// Asserts the placed runs against `(origin_tw, [(id, advance_pt,
/// x_offset_pt), ...])` - tolerances at 1e-9 (the expected values
/// are short decimals).
fn assert_runs(placed: &[PlacedRun], expected: &[ExpectedRun]) {
    assert_eq!(
        placed.len(),
        expected.len(),
        "placed run count, got {:?}",
        placed
            .iter()
            .map(|run| (run.x_tw.get(), run.glyphs.len()))
            .collect::<Vec<_>>()
    );
    for (placed, (origin, glyphs)) in placed.iter().zip(expected) {
        assert_eq!(
            placed.x_tw,
            Twips::new(*origin),
            "origin of the run starting with glyph {}",
            glyphs.first().map(|(id, _, _)| *id).unwrap_or(0)
        );
        assert_eq!(
            placed.glyphs.len(),
            glyphs.len(),
            "glyph count of the run at {origin}"
        );
        for (glyph, (id, advance, x_offset)) in placed.glyphs.iter().zip(glyphs.iter()) {
            assert_eq!(glyph.id, *id, "glyph id in the run at {origin}");
            assert!(
                (glyph.advance_pt - advance).abs() < 1e-9,
                "advance of glyph {id} in the run at {origin}: got {}, want {advance}",
                glyph.advance_pt
            );
            assert!(
                (glyph.x_offset_pt - x_offset).abs() < 1e-9,
                "x offset of glyph {id} in the run at {origin}: got {}, want {x_offset}",
                glyph.x_offset_pt
            );
        }
    }
}

#[test]
fn first_uses_note_the_labels_and_never_reanchor() {
    // The footer of tec-05 (footer_ops.txt): the face's first uses
    // are the 'à' decomposition cluster and plain letters - every
    // label notes, nothing mismatches, no re-anchor.
    let glyphs = vec![glyph(40, 107), mark(41, 0.05), glyph(42, 107)];
    let footer = line_with(
        glyphs,
        vec![LineActualSpan {
            start: 0,
            end: 2,
            text: "à".to_string(),
        }],
        vec![
            LineUse {
                index: 0,
                text: "à".to_string(),
            },
            LineUse {
                index: 2,
                text: "b".to_string(),
            },
        ],
        2.0 * 107.0 / 1000.0 * 11.0,
    );
    let mut race = LabelRace::new();
    assert_eq!(race.refine(&footer, |font| font), Vec::<usize>::new());
}

#[test]
fn naked_uses_mismatching_the_label_reanchor() {
    // The body of tec-05 (order.txt): the same base glyph (id 40)
    // first met as the 'à' cluster of the footer, now naked as 'a' -
    // the use mismatches and re-anchors (the 275 spans of the
    // census). The matching 'b' does not.
    let glyphs = vec![glyph(40, 107), glyph(42, 107)];
    let body = line_with(
        glyphs,
        Vec::new(),
        vec![
            LineUse {
                index: 0,
                text: "a".to_string(),
            },
            LineUse {
                index: 1,
                text: "b".to_string(),
            },
        ],
        2.0 * 107.0 / 1000.0 * 11.0,
    );
    let mut race = LabelRace::new();
    race.note(0, 40, "à");
    race.note(0, 42, "b");
    assert_eq!(race.refine(&body, |font| font), vec![0]);
}

#[test]
fn the_label_race_is_first_win() {
    // A mismatching use never re-notes its label: the second body
    // line still mismatches against 'à' (first-wins persists across
    // the whole document walk). And when the naked 'a' comes FIRST
    // (com-10: "Via dei..."), it defines the label and never
    // re-anchors - on any later line.
    let glyphs = vec![glyph(40, 107), glyph(42, 107)];
    let body = line_with(
        glyphs,
        Vec::new(),
        vec![
            LineUse {
                index: 0,
                text: "a".to_string(),
            },
            LineUse {
                index: 1,
                text: "b".to_string(),
            },
        ],
        2.0 * 107.0 / 1000.0 * 11.0,
    );
    let mut poisoned = LabelRace::new();
    poisoned.note(0, 40, "à");
    assert_eq!(poisoned.refine(&body, |font| font), vec![0]);
    assert_eq!(poisoned.refine(&body, |font| font), vec![0]);

    let mut fresh = LabelRace::new();
    assert_eq!(fresh.refine(&body, |font| font), Vec::<usize>::new());
    assert_eq!(fresh.refine(&body, |font| font), Vec::<usize>::new());
}

#[test]
fn group_uses_never_enter_the_reanchor_set() {
    // com-10 mirrored (order.txt): the face's first use is the
    // naked 'a', the later 'à' cluster mismatches - but a group's
    // re-anchor is structural (fix3 spans every decomposition group,
    // label-match or not: footer_ops.txt), so it never joins the
    // set. Its cluster still notes when it is the first use.
    let glyphs = vec![glyph(40, 107), mark(41, 0.05)];
    let line = line_with(
        glyphs,
        vec![LineActualSpan {
            start: 0,
            end: 2,
            text: "à".to_string(),
        }],
        vec![LineUse {
            index: 0,
            text: "à".to_string(),
        }],
        107.0 / 1000.0 * 11.0,
    );
    let mut race = LabelRace::new();
    race.note(0, 40, "a");
    assert_eq!(race.refine(&line, |font| font), Vec::<usize>::new());
}

#[test]
fn the_race_keys_the_render_font() {
    // The T17e table-cell remap: the line's run carries the
    // cell-side font index 3 while the race keys the MERGED render
    // table - the `font_of` closure resolves the two spaces.
    let glyphs = vec![glyph(5, 107)];
    let mut line = line_with(
        glyphs,
        Vec::new(),
        vec![LineUse {
            index: 0,
            text: "a".to_string(),
        }],
        107.0 / 1000.0 * 11.0,
    );
    line.runs = vec![run(3)];
    let mut race = LabelRace::new();
    race.note(7, 5, "à");
    // Through the remap the use keys (7, 5): mismatch.
    assert_eq!(race.refine(&line, |_| 7), vec![0]);
    // The identity closure keys (3, 5), still unnoted: the first
    // use notes and never re-anchors.
    assert_eq!(race.refine(&line, |font| font), Vec::<usize>::new());
}

#[test]
fn a_naked_reanchor_splits_the_run_before_and_after() {
    // ENG-1 numbers (five 107-unit letters at 11 pt, contrib 23.54
    // tw, integer steps 23/24/23/24/23): the mismatch on glyph 3
    // closes the span before it - the single-glyph run opens at
    // 1442 + floor(70.62) = 1512 - and after it, the following
    // glyph re-anchoring at 1442 + floor(94.16) = 1536. The double
    // re-anchor of the LO naked span; the advances keep the
    // per-mille law of the CONTINUING pen.
    let glyphs: Vec<LineGlyph> = (0..5).map(|_| glyph(40, 107)).collect();
    let width = 5.0 * 107.0 / 1000.0 * 11.0;
    let placed = place_line_reanchors(
        &line_with(glyphs, Vec::new(), Vec::new(), width),
        BOX_LEFT,
        BOX_WIDTH,
        &[3],
    );
    assert_runs(
        &placed,
        &[
            (
                1442,
                &[(40, 1.155, 0.0), (40, 1.188, 0.0), (40, 1.155, 0.0)],
            ),
            (1512, &[(40, 1.188, 0.0)]),
            (1536, &[(40, 1.155, 0.0)]),
        ],
    );
}

#[test]
fn a_reanchor_on_the_first_glyph_opens_at_the_pen_floor() {
    // The mismatch on glyph 0: the single-glyph run sits at the
    // line origin 1442 and the rest of the line re-anchors at
    // 1442 + floor(23.54) = 1465, the carry continuing unbroken.
    let glyphs: Vec<LineGlyph> = (0..5).map(|_| glyph(40, 107)).collect();
    let width = 5.0 * 107.0 / 1000.0 * 11.0;
    let placed = place_line_reanchors(
        &line_with(glyphs, Vec::new(), Vec::new(), width),
        BOX_LEFT,
        BOX_WIDTH,
        &[0],
    );
    assert_runs(
        &placed,
        &[
            (1442, &[(40, 1.155, 0.0)]),
            (
                1465,
                &[
                    (40, 1.188, 0.0),
                    (40, 1.155, 0.0),
                    (40, 1.188, 0.0),
                    (40, 1.155, 0.0),
                ],
            ),
        ],
    );
}

#[test]
fn consecutive_reanchors_anchor_each_at_the_pen_floor() {
    // Two consecutive mismatches (glyphs 1 and 2): each single-glyph
    // run opens at the floor of its pen - 1465, 1489 - and the tail
    // re-anchors at 1512. The 11-span body lines of tec-05
    // (ourline3.txt) are exactly this, repeated.
    let glyphs: Vec<LineGlyph> = (0..5).map(|_| glyph(40, 107)).collect();
    let width = 5.0 * 107.0 / 1000.0 * 11.0;
    let placed = place_line_reanchors(
        &line_with(glyphs, Vec::new(), Vec::new(), width),
        BOX_LEFT,
        BOX_WIDTH,
        &[1, 2],
    );
    assert_runs(
        &placed,
        &[
            (1442, &[(40, 1.155, 0.0)]),
            (1465, &[(40, 1.188, 0.0)]),
            (1489, &[(40, 1.155, 0.0)]),
            (1512, &[(40, 1.188, 0.0), (40, 1.155, 0.0)]),
        ],
    );
}

#[test]
fn the_group_reanchor_stays_structural_next_to_the_naked_one() {
    // A decomposition group (base 40 + mark 41, the fix3 structural
    // law) followed by a naked mismatch on glyph 3: the group keeps
    // its own closure - the span before the base at 1465, the mark
    // closing it - and the naked use adds its double re-anchor on
    // top (1489, then 1512). The base emits its plain W advance
    // (1.177 pt), the naked glyphs keep the per-mille law.
    let glyphs = vec![
        glyph(40, 107),
        glyph(40, 107),
        mark(41, 0.05),
        glyph(40, 107),
        glyph(40, 107),
    ];
    let width = 4.0 * 107.0 / 1000.0 * 11.0;
    let placed = place_line_reanchors(
        &line_with(
            glyphs,
            vec![LineActualSpan {
                start: 1,
                end: 3,
                text: "à".to_string(),
            }],
            Vec::new(),
            width,
        ),
        BOX_LEFT,
        BOX_WIDTH,
        &[3],
    );
    assert_runs(
        &placed,
        &[
            (1442, &[(40, 1.155, 0.0)]),
            (1465, &[(40, 1.177, 0.0), (41, 0.0, 0.05)]),
            (1489, &[(40, 1.155, 0.0)]),
            (1512, &[(40, 1.188, 0.0)]),
        ],
    );
}

#[test]
fn place_line_keeps_the_empty_set_compatibility() {
    // place_line is place_line_reanchors with the empty set: the
    // T22g fix3 law (and every lo_law expectation, and the corpus
    // gates) stays byte-identical when no use mismatches.
    let glyphs: Vec<LineGlyph> = (0..5).map(|_| glyph(40, 107)).collect();
    let width = 5.0 * 107.0 / 1000.0 * 11.0;
    let line = line_with(glyphs, Vec::new(), Vec::new(), width);
    let a = place_line(&line, BOX_LEFT, BOX_WIDTH);
    let b = place_line_reanchors(&line, BOX_LEFT, BOX_WIDTH, &[]);
    let expected: &[ExpectedRun] = &[(
        1442,
        &[
            (40, 1.155, 0.0),
            (40, 1.188, 0.0),
            (40, 1.155, 0.0),
            (40, 1.188, 0.0),
            (40, 1.155, 0.0),
        ],
    )];
    assert_runs(&a, expected);
    assert_runs(&b, expected);
}

/// One naked glyph, the group `members` and one more naked glyph.
fn placed_group(members: Vec<LineGlyph>, extra: &[usize]) -> Vec<PlacedRun> {
    let end = 1 + members.len();
    let mut glyphs = vec![glyph(40, 107)];
    glyphs.extend(members);
    glyphs.push(glyph(40, 107));
    let actual = vec![LineActualSpan {
        start: 1,
        end,
        text: "\u{930}\u{94D}\u{92F}\u{93E}".to_string(),
    }];
    place_line_reanchors(
        &line_with(glyphs, actual, Vec::new(), 10.0),
        BOX_LEFT,
        BOX_WIDTH,
        extra,
    )
}

#[test]
fn a_cluster_of_three_glyphs_stays_in_one_run() {
    // L-GROUPANCHOR (R-46, L5-213): base, vowel sign and mark of one
    // cluster. The run opens at the base, not at the glyph before the
    // mark, so the whole cluster keeps its text.
    let placed = placed_group(vec![glyph(50, 107), glyph(51, 107), mark(52, 0.05)], &[]);
    let ids: Vec<Vec<u16>> = placed
        .iter()
        .map(|run| run.glyphs.iter().map(|g| g.id).collect())
        .collect();
    assert_eq!(ids, [vec![40], vec![50, 51, 52], vec![40]]);
    assert_eq!(placed[1].x_tw, Twips::new(1465));
    assert_eq!(placed[1].spans.len(), 1);
    assert_eq!((placed[1].spans[0].start, placed[1].spans[0].end), (0, 3));
}

#[test]
fn a_cluster_without_marks_is_anchored_too() {
    // Two spacing glyphs, the first one also a mismatching use.
    for extra in [&[][..], &[1][..]] {
        let placed = placed_group(vec![glyph(50, 107), glyph(51, 107)], extra);
        let counts: Vec<usize> = placed.iter().map(|run| run.glyphs.len()).collect();
        assert_eq!(counts, [1, 2, 1]);
        assert_eq!(placed[1].spans.len(), 1);
    }
}

#[test]
fn a_naked_reanchor_extracts_its_own_text() {
    // L-SHAREDGLYPH: a font may draw two characters with one glyph (the
    // capital and the small letter of Algerian). The ToUnicode entry
    // says the first; the other use carries its text in a span.
    let glyphs: Vec<LineGlyph> = (0..3).map(|_| glyph(40, 107)).collect();
    let used = |(index, text): (usize, &str)| LineUse {
        index,
        text: text.to_string(),
    };
    let uses = [(0, "A"), (1, "a"), (2, "A")].map(used).to_vec();
    let mut line = line_with(glyphs, Vec::new(), uses, 3.0 * 107.0 / 1000.0 * 11.0);
    let texts = |line: &ComposedLine| -> Vec<String> {
        let extra = LabelRace::new().refine(line, |font| font);
        place_line_reanchors(line, BOX_LEFT, BOX_WIDTH, &extra)
            .iter()
            .flat_map(|run| &run.spans)
            .map(|span| format!("{}..{} {}", span.start, span.end, span.text))
            .collect()
    };
    assert_eq!(texts(&line), ["0..1 a"]);
    // A character without ink or width leaves no text of its own.
    line.uses[1].text = "\u{200b}".to_string();
    assert!(texts(&line).is_empty());
    line.uses[1].text = "a".to_string();
    // A line with a tab parts at the same place (L-TABWALK).
    line.anchors = vec![engine::align::LineAnchor {
        glyph_index: 0,
        x_offset_tw: 0,
    }];
    assert_eq!(texts(&line), ["0..1 a"]);
}
