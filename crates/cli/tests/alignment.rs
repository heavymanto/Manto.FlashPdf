// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of the `w:jc` placement law (task T12, CLI composition):
//! the final origin and advances of a line's glyphs inside its R-05
//! box. The law is pure math over the box, the line width and the
//! glyph advances - the inputs are synthetic, no DOCX in sight
//! (justify = every space stretched equally, the last line of the
//! paragraph exempt, per the ratified T12 scope).
//!
//! RED stage: compile-time (the `cli::align` module does not exist
//! yet).

use cli::align::{ComposedLine, LineGlyph, LineRun, place_line};
use docx_model::Alignment;
use mantoconvert_units::Twips;
use pdf_out::Color;

/// A plain black run at 11 pt on font 0.
fn run(font: usize) -> LineRun {
    LineRun {
        font,
        size_pt: 11.0,
        color: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
        underline: false,
        baseline_offset_tw: 0,
    }
}

/// A word glyph.
fn glyph(run: usize, advance: f64) -> LineGlyph {
    LineGlyph {
        id: 40,
        advance_pt: advance,
        run,
        stretchable: false,
    }
}

/// A stretchable space glyph.
fn space(run: usize, advance: f64) -> LineGlyph {
    LineGlyph {
        id: 3,
        advance_pt: advance,
        run,
        stretchable: true,
    }
}

/// The line under test: one run, `glyphs` in order.
fn simple_line(
    alignment: Alignment,
    last_line: bool,
    glyphs: Vec<LineGlyph>,
    width_pt: f64,
) -> ComposedLine {
    ComposedLine {
        alignment,
        last_line,
        marker: None,
        anchors: Vec::new(),
        runs: vec![run(0)],
        glyphs,
        images: Vec::new(),
        width_pt,
    }
}

/// 7200 tw = 360 pt of thread, left edge at 1440 tw (one inch).
const BOX_LEFT: i32 = 1440;
const BOX_WIDTH: i32 = 7200;

#[test]
fn left_lines_start_at_the_box_left() {
    let line = simple_line(Alignment::Left, false, vec![glyph(0, 20.0); 5], 100.0);
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(placed.len(), 1, "one run of glyphs places one run");
    assert_eq!(
        placed[0].x_tw,
        Twips::new(1440),
        "left lines start at the box left"
    );
    for (index, glyph) in placed[0].glyphs.iter().enumerate() {
        assert_eq!(glyph.advance_pt, 20.0, "glyph {index} keeps its advance");
    }
}

#[test]
fn centered_lines_split_the_slack() {
    // Slack = 360 - 100 = 260 pt; half of it = 130 pt = 2600 tw.
    let line = simple_line(Alignment::Center, false, vec![glyph(0, 20.0); 5], 100.0);
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(
        placed[0].x_tw,
        Twips::new(1440 + 2600),
        "center splits the slack in half"
    );
}

#[test]
fn right_lines_take_the_full_slack() {
    // 260 pt of slack = 5200 tw.
    let line = simple_line(Alignment::Right, false, vec![glyph(0, 20.0); 5], 100.0);
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(
        placed[0].x_tw,
        Twips::new(1440 + 5200),
        "right lines take the whole slack"
    );
}

#[test]
fn justified_lines_stretch_every_space_equally() {
    // 30 + 10 + 30 + 10 + 30 = 110 pt; extra = 250 pt over two spaces.
    let glyphs = vec![
        glyph(0, 30.0),
        space(0, 10.0),
        glyph(0, 30.0),
        space(0, 10.0),
        glyph(0, 30.0),
    ];
    let line = simple_line(Alignment::Justify, false, glyphs, 110.0);
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(
        placed[0].x_tw,
        Twips::new(1440),
        "a stretched line starts at the box left"
    );
    let advances: Vec<f64> = placed[0].glyphs.iter().map(|g| g.advance_pt).collect();
    assert_eq!(
        advances,
        vec![30.0, 135.0, 30.0, 135.0, 30.0],
        "the extra 250 pt splits over the two spaces"
    );
}

#[test]
fn the_last_line_of_a_justified_paragraph_is_not_stretched() {
    let glyphs = vec![glyph(0, 30.0), space(0, 10.0), glyph(0, 30.0)];
    let line = simple_line(Alignment::Justify, true, glyphs, 70.0);
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(placed[0].x_tw, Twips::new(1440));
    let advances: Vec<f64> = placed[0].glyphs.iter().map(|g| g.advance_pt).collect();
    assert_eq!(
        advances,
        vec![30.0, 10.0, 30.0],
        "the last line keeps its natural advances"
    );
}

#[test]
fn a_justified_line_without_spaces_stays_natural() {
    let line = simple_line(Alignment::Justify, false, vec![glyph(0, 20.0); 5], 100.0);
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(placed[0].x_tw, Twips::new(1440));
    for glyph in &placed[0].glyphs {
        assert_eq!(glyph.advance_pt, 20.0);
    }
}

#[test]
fn glyphs_group_into_runs_by_contiguous_span() {
    // Run 0 carries two glyphs, run 1 three: two placed runs, the
    // second starting after the first's advances (2 x 20 pt = 800 tw).
    let glyphs = vec![
        glyph(0, 20.0),
        glyph(0, 20.0),
        glyph(1, 20.0),
        glyph(1, 20.0),
        glyph(1, 20.0),
    ];
    let mut line = simple_line(Alignment::Left, false, glyphs, 100.0);
    line.runs = vec![run(0), run(1)];
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(placed.len(), 2, "two contiguous run spans place two runs");
    assert_eq!(placed[0].font, 0);
    assert_eq!(placed[0].glyphs.len(), 2);
    assert_eq!(placed[1].font, 1);
    assert_eq!(placed[1].glyphs.len(), 3);
    assert_eq!(
        placed[1].x_tw,
        Twips::new(1440 + 800),
        "the second run starts after the first's advances"
    );
}

#[test]
fn the_run_style_travels_to_the_placed_run() {
    let mut line = simple_line(Alignment::Left, false, vec![glyph(0, 20.0)], 20.0);
    line.runs = vec![LineRun {
        font: 2,
        size_pt: 26.0,
        color: Color {
            r: 1.0,
            g: 0.5,
            b: 0.0,
        },
        underline: true,
        baseline_offset_tw: 0,
    }];
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(placed[0].font, 2);
    assert_eq!(placed[0].size_pt, 26.0);
    assert!(placed[0].underline, "the underline flag travels");
    assert_eq!(placed[0].color.g, 0.5, "the fill color travels");
}

#[test]
fn an_empty_line_places_nothing() {
    let line = simple_line(Alignment::Left, true, Vec::new(), 0.0);
    assert!(
        place_line(&line, BOX_LEFT, BOX_WIDTH).is_empty(),
        "a pilcrow line places no runs"
    );
}
