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

//! L1 tests of the border-rule strokes of the emission (task T12c,
//! I-07 amendment ratified 12 Nov 2026): every `RenderRule` draws
//! exactly one horizontal stroke after the text objects - the same
//! path the underline law uses (I-07 Q6) - with the floor-safe
//! color channel of T12b. The reference draws the rule twice
//! identically (an export quirk with no visual effect): one stroke
//! is the ratified equivalent.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    RenderRule, render,
};

use support::{FaceSpec, face_bytes, glyph_id, strokes, to_unicode, widths};

/// The probe face: 'H' advances 330 units at 1000 units per em.
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// One A4 page with a single 'H' line and the given rules.
fn document(rules: Vec<RenderRule>) -> RenderDocument {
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
            tables: Vec::new(),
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

/// The corpus Title rule: single/8/4 in accent blue, under a
/// baseline of 896 with D_eff 44 - top edge 896 + 44 + 80 = 1020
/// twips (51.0 pt from the page top), thickness 1 pt, column
/// 720..11186 twips (A4, 720 margins).
fn title_rule(color: Option<Color>) -> RenderRule {
    RenderRule {
        x0_tw: Twips::new(720),
        x1_tw: Twips::new(11186),
        top_tw: Twips::new(1020),
        thickness_tw: Twips::new(20),
        color,
    }
}

fn accent() -> Option<Color> {
    Some(Color {
        r: f64::from(0x4F) / 255.0,
        g: f64::from(0x81) / 255.0,
        b: f64::from(0xBD) / 255.0,
    })
}

/// The strokes of the single content stream, in emission order.
fn page_strokes(document: &RenderDocument) -> Vec<support::Stroke> {
    let bytes = render(document).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);
    emitted
        .content_streams()
        .iter()
        .flat_map(|stream| strokes(stream))
        .collect()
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
fn one_rule_draws_one_horizontal_stroke() {
    // The ratified geometry: line width = thickness (1 pt), the
    // centerline at top edge + thickness/2 in document coordinates
    // (from the page top), flipped at emission with the T22h
    // residue: trunc3(841.889763 - 51.5) = 790.389.
    let strokes = page_strokes(&document(vec![title_rule(accent())]));
    assert_eq!(strokes.len(), 1, "exactly one stroke per rule");
    let stroke = &strokes[0];
    assert_eq!(stroke.width, 1.0);
    assert_eq!(
        stroke.points,
        vec![(36.0, 790.389), (559.3, 790.389)],
        "the stroke spans the rule extents at the centerline"
    );
    assert_component("r", stroke.color.0, 0x4F);
    assert_component("g", stroke.color.1, 0x81);
    assert_component("b", stroke.color.2, 0xBD);
}

#[test]
fn rule_without_color_strokes_black() {
    // The Word default of a colorless border is black - the same
    // default as the text fill.
    let strokes = page_strokes(&document(vec![title_rule(None)]));
    assert_eq!(strokes.len(), 1);
    assert_component("r", strokes[0].color.0, 0x00);
    assert_component("g", strokes[0].color.1, 0x00);
    assert_component("b", strokes[0].color.2, 0x00);
}

#[test]
fn rules_draw_in_order_after_the_text() {
    // Two rules: two strokes, in the order the page declares them,
    // painted after the text objects (path operators never sit
    // between BT and ET).
    let mut doc = document(vec![title_rule(accent())]);
    doc.pages[0].rules.push(RenderRule {
        x0_tw: Twips::new(720),
        x1_tw: Twips::new(11186),
        top_tw: Twips::new(1820),
        thickness_tw: Twips::new(10),
        color: None,
    });
    let strokes = page_strokes(&doc);
    assert_eq!(strokes.len(), 2);
    assert_eq!(strokes[0].width, 1.0);
    assert_eq!(strokes[1].width, 0.5);
}

#[test]
fn a_page_without_rules_draws_no_strokes() {
    let strokes = page_strokes(&document(vec![]));
    assert!(
        strokes.is_empty(),
        "no rules and no underlines: no strokes, got {strokes:?}"
    );
}
