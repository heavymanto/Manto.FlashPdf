// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the revision-mark rendering (DOCX-NEW causa 19,
//! REVISIONI-MARCHE). The measured laws (`verbale-c19-passo0.md`,
//! plus the golden check `probe_c19_6.py`):
//!
//! - the mark WIDTH follows the T12 post law of the run's face
//!   (ceil0.1(thick * size / upem)) - the golden L4-70 renders
//!   Calibri->Carlito at 11 pt with w 0.8, exactly the law;
//! - the underline offset follows the T12 post law as well (the
//!   frozen Calibri row of `underline.rs` IS the revision
//!   underline: 0.8 / -1.7 at 11 pt);
//! - the strike offset is the measured Carlito table (1.7 / 2.3 /
//!   4.8 / 7.8 / 13.9 at 8 / 11 / 22 / 36 / 64 pt - linear
//!   interpolation, declared approximation: no closed form found);
//! - the moved fragments draw DOUBLE lines at 0.5 pt (11 pt
//!   constants: +2.9/+1.4 above, -1.1/-2.6 below) - only L5-75
//!   carries moves;
//! - the change bar is a 0.1 pt black vertical stroke.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderChangeBar, RenderDocument, RenderFont,
    RenderLine, RenderPage, RevisionMark, RevisionMarkKind, render,
};

use support::{FaceSpec, face_bytes, glyph_id, strokes, to_unicode, widths};

/// The Carlito-law face (post -232 / 134, upem 2048): the golden
/// L4-70 marks measured on it (w 0.8, strike +2.3 at 11 pt).
fn carlito_font() -> (RenderFont, FaceSpec) {
    let spec = FaceSpec::new()
        .with_units_per_em(2048)
        .with_post(-232, 134)
        .with_glyph('H', 676);
    let font = RenderFont {
        name: "CarlitoLaw".to_string(),
        bytes: face_bytes(&spec),
        face_index: 0,
        units_per_em: spec.units_per_em,
        underline: pdf_out::PostUnderline {
            position_units: -232,
            thickness_units: 134,
        },
        win: pdf_out::WinBox {
            ascent_units: spec.win.0,
            descent_units: spec.win.1,
        },
        to_unicode: to_unicode(&spec),
        widths: widths(&spec),
        synthetic: Default::default(),
    };
    (font, spec)
}

fn revision_document(kind: RevisionMarkKind) -> RenderDocument {
    let (font, spec) = carlito_font();
    RenderDocument {
        pages: vec![RenderPage {
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: vec![RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
                baseline_tw: Twips::new(2000),
                images: Vec::new(),
                runs: vec![PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(1440),
                    color: Color {
                        r: 198.0 / 255.0,
                        g: 146.0 / 255.0,
                        b: 0.0,
                    },
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    revision: Some(RevisionMark {
                        kind,
                        color: Color {
                            r: 198.0 / 255.0,
                            g: 146.0 / 255.0,
                            b: 0.0,
                        },
                    }),
                    glyphs: vec![PlacedGlyph {
                        id: glyph_id(&spec, 'H'),
                        advance_pt: 3.63,
                        x_offset_pt: 0.0,
                    }],
                    spans: Vec::new(),
                    text_scale: 1.0,
                }],
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
            anchored_images: Vec::new(),
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
        }],
        images: Vec::new(),
        fonts: vec![font],
        metadata: Metadata::default(),
    }
}

fn emitted_strokes(document: &RenderDocument) -> Vec<support::Stroke> {
    let bytes = render(document).expect("render must succeed");
    let mut all = Vec::new();
    for stream in support::Emitted::new(bytes).content_streams() {
        all.extend(strokes(&stream));
    }
    all
}

#[test]
fn deleted_run_strikes_above_the_baseline() {
    // L-DEL-MARK on the golden face: w 0.8 (the T12 post law of
    // Carlito at 11 pt) and the strike at +2.3 pt above the
    // baseline, in the author color.
    let document = revision_document(RevisionMarkKind::Strike);
    let strokes = emitted_strokes(&document);
    assert_eq!(strokes.len(), 1, "one strike line: {strokes:?}");
    let strike = &strokes[0];
    assert!((strike.width - 0.8).abs() < 1e-9, "width {}", strike.width);
    assert_eq!(strike.points.len(), 2);
    let (x1, y1) = strike.points[0];
    let (x2, y2) = strike.points[1];
    // Baseline 100 pt from the top of the 16838-twip page; the
    // stream is y-up: 841.89 - 100 = 741.89.
    assert!((y1 - (741.89 + 2.3)).abs() < 0.11, "strike y {y1}");
    assert!((y2 - y1).abs() < 1e-9, "the strike is horizontal");
    assert!((x2 - x1 - 3.63).abs() < 0.01, "span {}", x2 - x1);
    assert!(
        (strike.color.0 - 198.0 / 255.0).abs() < 2e-3,
        "color {:?}",
        strike.color
    );
}

#[test]
fn inserted_run_underlines_below_the_baseline() {
    // L-INS-MARK: the T12 post law offset of Carlito at 11 pt is
    // -1.7 (the frozen row of underline.rs).
    let document = revision_document(RevisionMarkKind::Underline);
    let strokes = emitted_strokes(&document);
    assert_eq!(strokes.len(), 1);
    let (_, y1) = strokes[0].points[0];
    assert!((y1 - (741.89 - 1.7)).abs() < 0.11, "underline y {y1}");
    assert!((strokes[0].width - 0.8).abs() < 1e-9);
}

#[test]
fn moved_fragments_draw_double_lines() {
    // L-MOVES at 11 pt: 0.5 pt double strokes - above (+2.9, +1.4)
    // for the source, below (-1.1, -2.6) for the destination.
    let source = emitted_strokes(&revision_document(RevisionMarkKind::DoubleStrike));
    assert_eq!(source.len(), 2, "double strike: {source:?}");
    let ys: Vec<f64> = source.iter().map(|s| s.points[0].1).collect();
    assert!((ys[0] - (741.89 + 2.9)).abs() < 0.11, "first {ys:?}");
    assert!((ys[1] - (741.89 + 1.4)).abs() < 0.11, "second {ys:?}");
    for stroke in &source {
        assert!((stroke.width - 0.5).abs() < 1e-9, "width {}", stroke.width);
    }
    let dest = emitted_strokes(&revision_document(RevisionMarkKind::DoubleUnderline));
    assert_eq!(dest.len(), 2);
    let ys: Vec<f64> = dest.iter().map(|s| s.points[0].1).collect();
    assert!((ys[0] - (741.89 - 1.1)).abs() < 0.11, "first {ys:?}");
    assert!((ys[1] - (741.89 - 2.6)).abs() < 0.11, "second {ys:?}");
}

#[test]
fn the_change_bar_renders_a_thin_vertical_stroke() {
    // L-CHANGE-BAR: 0.1 pt black vertical, from the paragraph top to
    // its last line bottom.
    let mut document = revision_document(RevisionMarkKind::Strike);
    document.pages[0].change_bars = vec![RenderChangeBar {
        x_tw: Twips::new(1298),
        top_tw: Twips::new(1800),
        bottom_tw: Twips::new(2200),
    }];
    let strokes = emitted_strokes(&document);
    let bar = strokes
        .iter()
        .find(|s| s.points.len() == 2 && (s.points[0].0 - s.points[1].0).abs() < 1e-9)
        .expect("a vertical stroke exists");
    assert!((bar.width - 0.1).abs() < 1e-9, "width {}", bar.width);
    assert!(bar.color == (0.0, 0.0, 0.0), "black: {:?}", bar.color);
    // x 1298 tw = 64.9 pt; top 1800 tw = 90 pt from the top ->
    // y-up 751.89; bottom 2200 tw = 110 pt -> 731.89.
    assert!(
        (bar.points[0].0 - 64.9).abs() < 0.05,
        "x {}",
        bar.points[0].0
    );
    let ys: Vec<f64> = bar.points.iter().map(|p| p.1).collect();
    assert!(
        (ys.iter().any(|y| (*y - 751.89).abs() < 0.11)
            && ys.iter().any(|y| (*y - 731.89).abs() < 0.11)),
        "bar y {ys:?}"
    );
}
