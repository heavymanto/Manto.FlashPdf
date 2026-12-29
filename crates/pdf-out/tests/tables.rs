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

//! L1 tests of the table rendering of the emission (task T17e,
//! campaign "50 uguali", I-07 amendment - ratifica differita alla
//! revisione di campagna): the cell fills paint before the text
//! objects (a fill never covers text), the strokes paint after the
//! pBdr rules, and every stroke follows the underline path law -
//! width in pt, floor-safe color channel of T12b, `None` = black.
//!
//! The fixture numbers are the T17d pagination laws on the probe
//! geometry: a one-row table of one 4000 tw column anchored at
//! L = 612 (text left 720, tblInd 0 minus the 108 tw cell margin),
//! boundary b0 = 1173, content bottom e0 = 1403, border bt = 10
//! (single sz=4), hb = 5. A4: 841.9 pt tall.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFill, RenderFont, RenderLine,
    RenderPage, RenderRule, RenderTable, RenderTableStroke, RenderTableVertical, render,
};

use support::{FaceSpec, face_bytes, fills, glyph_id, strokes, to_unicode, widths};

/// The probe face: 'H' advances 330 units at 1000 units per em.
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// The corpus shd color: F2DCDB (the census fill of the campaign).
fn shd_color() -> Color {
    Color {
        r: f64::from(0xF2) / 255.0,
        g: f64::from(0xDC) / 255.0,
        b: f64::from(0xDB) / 255.0,
    }
}

/// The one-row, one-column table of the T17d laws: top and closing
/// horizontals, two outer verticals, one shd fill.
fn one_row_table() -> RenderTable {
    RenderTable {
        fills: vec![RenderFill {
            x0_tw: Twips::new(612),
            y0_tw: Twips::new(1173),
            x1_tw: Twips::new(4612),
            y1_tw: Twips::new(1403),
            color: shd_color(),
        }],
        horizontals: vec![
            RenderTableStroke {
                x0_tw: Twips::new(607),
                x1_tw: Twips::new(4617),
                top_tw: Twips::new(1173),
                thickness_tw: Twips::new(10),
                color: None,
            },
            RenderTableStroke {
                x0_tw: Twips::new(607),
                x1_tw: Twips::new(4617),
                top_tw: Twips::new(1403),
                thickness_tw: Twips::new(10),
                color: None,
            },
        ],
        verticals: vec![
            RenderTableVertical {
                x_tw: Twips::new(612),
                y0_tw: Twips::new(1173),
                y1_tw: Twips::new(1413),
                thickness_tw: Twips::new(10),
                color: None,
            },
            RenderTableVertical {
                x_tw: Twips::new(4612),
                y0_tw: Twips::new(1173),
                y1_tw: Twips::new(1413),
                thickness_tw: Twips::new(10),
                color: None,
            },
        ],
    }
}

/// One A4 page with a single 'H' line and the given tables (and
/// optional rules, for the paint-order law).
fn document(tables: Vec<RenderTable>, rules: Vec<RenderRule>) -> RenderDocument {
    let spec = face();
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: vec![RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
                baseline_tw: Twips::new(896),
                images: Vec::new(),
                runs: vec![PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(720),
                    color: Color::default(),
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs: vec![PlacedGlyph {
                        id: glyph_id(&spec, 'H'),
                        advance_pt: 3.63,
                        x_offset_pt: 0.0,
                    }],

                    spans: Vec::new(),
                    revision: None,
                    text_scale: 1.0,
                }],
                checkboxes: Vec::new(),
            }],
            rules,
            tables,
        }],
        images: Vec::new(),
        fonts: vec![RenderFont {
            name: "ProbeFace".to_string(),
            bytes: face_bytes(&spec),
            face_index: 0,
            units_per_em: spec.units_per_em,
            underline: pdf_out::PostUnderline {
                position_units: spec.post.0,
                thickness_units: spec.post.1,
            },
            win: pdf_out::WinBox {
                ascent_units: spec.win.0,
                descent_units: spec.win.1,
            },
            to_unicode: to_unicode(&spec),
            widths: widths(&spec),
            synthetic: Default::default(),
        }],
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

/// Renders and returns the single content stream.
fn content(document: &RenderDocument) -> Vec<u8> {
    let bytes = render(document).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);
    let mut streams = emitted.content_streams();
    assert_eq!(streams.len(), 1, "one page, one content stream");
    streams.remove(0)
}

/// The consumer law of T12b for one component: a floor and a
/// nearest consumer must read the source byte back.
fn assert_component(channel: &str, emitted: f64, byte: u8) {
    let scaled = emitted * 255.0;
    assert_eq!(
        scaled.floor(),
        f64::from(byte),
        "channel {channel}: a floor consumer reads {} from {emitted}, expected byte {byte}",
        scaled.floor()
    );
    assert_eq!(
        scaled.round(),
        f64::from(byte),
        "channel {channel}: a nearest consumer reads {} from {emitted}, expected byte {byte}",
        scaled.round()
    );
}

#[test]
fn fills_paint_before_the_text() {
    // The fill is a path operator: it can never sit between BT and
    // ET, and the law places it before the text objects so a fill
    // never covers the text. The `re` operator must precede `BT`.
    let stream = content(&document(vec![one_row_table()], vec![]));
    let re_at = stream
        .windows(3)
        .position(|w| w == b" re")
        .expect("the fill draws one rectangle");
    let bt_at = stream
        .windows(2)
        .position(|w| w == b"BT")
        .expect("the page carries text");
    assert!(
        re_at < bt_at,
        "the fill precedes the text (re at {re_at}, BT at {bt_at})"
    );
}

#[test]
fn fill_rect_is_exact_and_color_floor_safe() {
    // The fill rect: x = 612/20 = 30.6, bottom-left y with the T22h
    // residue trunc3(841.889763 - 1403/20) = 771.739, width
    // 4000/20 = 200, height 230/20 = 11.5. The reference shrinks
    // right/bottom by 1 tw: we emit exact (declared lacuna). The
    // color runs the floor-exact law of T12b.
    let stream = content(&document(vec![one_row_table()], vec![]));
    let fills = fills(&stream);
    assert_eq!(fills.len(), 1, "one shd fill");
    let fill = &fills[0];
    assert_eq!(fill.x, 30.6);
    assert_eq!(fill.y, 771.739);
    assert_eq!(fill.width, 200.0);
    assert_eq!(fill.height, 11.5);
    assert_component("r", fill.color.0, 0xF2);
    assert_component("g", fill.color.1, 0xDC);
    assert_component("b", fill.color.2, 0xDB);
}

#[test]
fn strokes_follow_the_law_paths() {
    // Two horizontals (centerline at top + t/2 flipped, with the
    // T22h residue: trunc3(841.889763 - 58.9) = 782.989 and
    // trunc3(841.889763 - 70.4) = 771.489) then two verticals
    // (endpoints trunc3(841.889763 - 58.65) = 783.239 down to
    // trunc3(841.889763 - 70.65) = 771.239), width 10/20 = 0.5 pt
    // each.
    let stream = content(&document(vec![one_row_table()], vec![]));
    let strokes = strokes(&stream);
    assert_eq!(strokes.len(), 4, "2 horizontals + 2 verticals");
    assert_eq!(strokes[0].width, 0.5);
    assert_eq!(strokes[0].points, vec![(30.35, 782.989), (230.85, 782.989)]);
    assert_eq!(strokes[1].width, 0.5);
    assert_eq!(strokes[1].points, vec![(30.35, 771.489), (230.85, 771.489)]);
    assert_eq!(strokes[2].width, 0.5);
    assert_eq!(strokes[2].points, vec![(30.6, 783.239), (30.6, 771.239)]);
    assert_eq!(strokes[3].width, 0.5);
    assert_eq!(strokes[3].points, vec![(230.6, 783.239), (230.6, 771.239)]);
}

#[test]
fn colorless_table_strokes_draw_black() {
    // The Word default of a colorless border is black - the same
    // default as the rules and the text fill.
    let mut table = one_row_table();
    table.fills.clear();
    let stream = content(&document(vec![table], vec![]));
    let strokes = strokes(&stream);
    assert_eq!(strokes.len(), 4);
    for stroke in &strokes {
        assert_component("r", stroke.color.0, 0x00);
        assert_component("g", stroke.color.1, 0x00);
        assert_component("b", stroke.color.2, 0x00);
    }
}

#[test]
fn zero_thickness_table_draws_no_strokes() {
    // bt = 0 (a borderless table): no strokes at all - but the
    // fills and the text still render.
    let mut table = one_row_table();
    for horizontal in &mut table.horizontals {
        horizontal.thickness_tw = Twips::new(0);
    }
    for vertical in &mut table.verticals {
        vertical.thickness_tw = Twips::new(0);
    }
    let stream = content(&document(vec![table], vec![]));
    assert!(
        strokes(&stream).is_empty(),
        "a borderless table draws no strokes"
    );
    assert_eq!(fills(&stream).len(), 1, "the fill survives bt = 0");
    assert!(
        stream.windows(2).any(|w| w == b"BT"),
        "the text survives bt = 0"
    );
}

#[test]
fn table_strokes_follow_the_pbdr_rules() {
    // Paint order: underline strokes, pBdr rules, then the table
    // strokes (horizontals before verticals, in declaration order).
    let rule = RenderRule {
        x0_tw: Twips::new(720),
        x1_tw: Twips::new(11186),
        top_tw: Twips::new(1020),
        thickness_tw: Twips::new(20),
        color: None,
    };
    let stream = content(&document(vec![one_row_table()], vec![rule]));
    let strokes = strokes(&stream);
    assert_eq!(strokes.len(), 5, "1 rule + 2 horizontals + 2 verticals");
    // The rule: width 1 pt at trunc3(841.889763 - 51.5) = 790.389.
    assert_eq!(strokes[0].width, 1.0);
    assert_eq!(strokes[0].points, vec![(36.0, 790.389), (559.3, 790.389)]);
    assert_eq!(strokes[1].points, vec![(30.35, 782.989), (230.85, 782.989)]);
}
