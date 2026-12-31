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

//! L-TABWALK (R-05, `TMP\handover\mossi.py` over the two corpora): the
//! text of a line with tabs walks like any other: two twips right of its
//! origin, on the integer pen. Only the dots of a leader keep the pitch
//! that fills their room.

use docx_model::Alignment;
use engine::align::{ComposedLine, LineAnchor, LineGlyph, LineRun, place_line};
use pdf_out::{Color, PlacedRun};

fn run() -> LineRun {
    LineRun {
        font: 0,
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

fn glyph(run: usize, advance_pt: f64) -> LineGlyph {
    LineGlyph {
        id: 40,
        advance_pt,
        run,
        stretchable: false,
        advance_units: 107,
        x_offset_pt: 0.0,
        gap_tw: 0,
        east_asian: false,
    }
}

fn line(glyphs: Vec<LineGlyph>, runs: usize, anchors: Vec<LineAnchor>) -> ComposedLine {
    ComposedLine {
        centre_pt: None,
        alignment: Alignment::Left,
        last_line: true,
        compressed: false,
        marker: None,
        anchors,
        runs: vec![run(); runs],
        width_pt: glyphs.iter().map(|glyph| glyph.advance_pt).sum(),
        glyphs,
        actual: Vec::new(),
        uses: Vec::new(),
        images: Vec::new(),
        math: Vec::new(),
        checkboxes: Vec::new(),
    }
}

fn advances(placed: &PlacedRun) -> Vec<f64> {
    placed.glyphs.iter().map(|glyph| glyph.advance_pt).collect()
}

/// The natural width of the test glyph at 11 pt.
const NATURAL: f64 = 0.107 * 11.0;

#[test]
fn the_text_after_a_tab_walks_like_any_other() {
    let word = |run| (0..5).map(move |_| glyph(run, NATURAL));
    let plain = place_line(&line(word(0).collect(), 1, Vec::new()), 1440, 7200);
    let anchor = LineAnchor {
        glyph_index: 5,
        x_offset_tw: 2000,
    };
    let glyphs = word(0).chain(word(1)).collect();
    let tabbed = place_line(&line(glyphs, 2, vec![anchor]), 1440, 7200);
    let origins: Vec<i32> = tabbed.iter().map(|run| run.x_tw.get()).collect();
    assert_eq!(origins, [1442, 3442]);
    for run in &tabbed {
        assert_eq!(advances(run), advances(&plain[0]));
    }
}

#[test]
fn the_dots_of_a_leader_keep_their_pitch() {
    let anchor = LineAnchor {
        glyph_index: 0,
        x_offset_tw: 998,
    };
    let dots = (0..4).map(|_| glyph(0, 1.25)).collect();
    let placed = place_line(&line(dots, 1, vec![anchor]), 1440, 7200);
    assert_eq!(placed[0].x_tw.get(), 2440);
    assert_eq!(advances(&placed[0]), [1.25; 4]);
}
