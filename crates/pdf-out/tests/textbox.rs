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

//! L1 tests of the VML textbox text emission (task T22f, verbale
//! `TMP/t22/fix3/verbale-t22f-passo0.md`): the text lines of a
//! `RenderTextbox` must reach the content stream like the page text
//! does - one absolute `Tm` per glyph, the cid from the subset
//! remapper - inside the box transform, in box space (origin =
//! bottom-left, y-up): `y = box_height - baseline`. The defect under
//! RED: the emission is a stub (the buffer is never attached, the
//! cids are a `0` placeholder), so no textbox glyph ever lands in
//! the PDF.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    RenderTextbox, render,
};

use support::{Emitted, FaceSpec, face_bytes, glyph_id, strokes, text_shows, to_unicode, widths};

/// The box face: 'H' advances 330 units at 1000 units per em.
fn box_face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// A one-page A4 document with one sanity line on the page and one
/// textbox (200x66 pt at page (144, 480) pt, fill #f2f2f2, no
/// stroke) carrying one line at baseline 300 tw (top-down from the
/// box top), one run at 12 pt from the box left, two glyphs.
fn textbox_document() -> RenderDocument {
    let spec = box_face();
    let id = glyph_id(&spec, 'H');
    RenderDocument {
        pages: vec![RenderPage {
            // The sanity line: one glyph on the page, at baseline
            // 1500 tw - pass 1 and the subsetter see the face
            // exactly like in production.
            lines: vec![RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
                baseline_tw: Twips::new(1500),
                images: Vec::new(),
                runs: vec![PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(1440),
                    color: Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                    },
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs: vec![PlacedGlyph {
                        id,
                        advance_pt: 3.63,
                        x_offset_pt: 0.0,
                    }],

                    spans: Vec::new(),
                    revision: None,
                    text_scale: 1.0,
                }],
                checkboxes: Vec::new(),
            }],
            freeforms: Vec::new(),
            textboxes: vec![RenderTextbox {
                x_tw: Twips::new(2880),
                y_tw: Twips::new(9600),
                width_tw: Twips::new(4000),
                height_tw: Twips::new(1320),
                fill: Some(Color {
                    r: 242.0 / 255.0,
                    g: 242.0 / 255.0,
                    b: 242.0 / 255.0,
                }),
                stroke: None,
                stroke_width_tw: Twips::new(0),
                dash: None,
                corner_radius_tw: Twips::new(0),
                lines: vec![RenderLine {
                    rotated: false,
                    downward: false,
                    math: Vec::new(),
                    // Relative to the box top (the RenderTextbox
                    // contract): 300 tw = 15 pt down from the top.
                    baseline_tw: Twips::new(300),
                    images: Vec::new(),
                    runs: vec![PlacedRun {
                        font: 0,
                        size_pt: 11.0,
                        // Relative to the box left: 240 tw = 12 pt.
                        x_tw: Twips::new(240),
                        color: Color {
                            r: 127.0 / 255.0,
                            g: 63.0 / 255.0,
                            b: 0.0,
                        },
                        underline: false,
                        highlight: None,
                        baseline_offset_tw: Twips::new(0),
                        glyphs: vec![
                            PlacedGlyph {
                                id,
                                advance_pt: 3.63,
                                x_offset_pt: 0.0,
                            },
                            PlacedGlyph {
                                id,
                                advance_pt: 3.3,
                                x_offset_pt: 0.0,
                            },
                        ],

                        spans: Vec::new(),
                        revision: None,
                        text_scale: 1.0,
                    }],
                    checkboxes: Vec::new(),
                }],
            }],
            anchored_images: Vec::new(),
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            rules: Vec::new(),
            tables: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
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
        metadata: pdf_out::Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

/// Every text-show of the content streams, in file order.
fn all_shows(document: &RenderDocument) -> Vec<support::TextShow> {
    let bytes = render(document).expect("render must succeed");
    let emitted = Emitted::new(bytes);
    let mut shows = Vec::new();
    for stream in emitted.content_streams() {
        shows.extend(text_shows(&stream));
    }
    shows
}

#[test]
fn the_textbox_text_is_emitted_in_box_space() {
    let shows = all_shows(&textbox_document());

    // The page sanity line is emitted (pass 1 validated the face).
    assert_eq!(shows.len(), 3, "two textbox glyphs plus the page glyph");

    // The box line baseline: h - baseline = 66 - 15 = 51 pt in box
    // space (the `cm` transform of the box is not visible to the
    // stream reader, so the Tm y is the box-space value).
    let box_shows: Vec<_> = shows
        .iter()
        .filter(|show| (show.y - 51.0).abs() < 0.01)
        .collect();
    assert_eq!(
        box_shows.len(),
        2,
        "both textbox glyphs sit at the box baseline, got {shows:?}"
    );

    // x from the run origin, cumulative over the advances.
    assert!((box_shows[0].x - 12.0).abs() < 0.01, "first glyph x");
    assert!(
        (box_shows[1].x - (12.0 + 3.63)).abs() < 0.01,
        "second glyph x at the cumulative advance, got {}",
        box_shows[1].x
    );

    // The run body and the fill color reach the operators.
    assert!((box_shows[0].size - 11.0).abs() < 0.01);
    for (index, show) in box_shows.iter().enumerate() {
        let scaled = [
            show.fill.0 * 255.0,
            show.fill.1 * 255.0,
            show.fill.2 * 255.0,
        ];
        let expected = [127.0, 63.0, 0.0];
        for (channel, (&got, &want)) in scaled.iter().zip(expected.iter()).enumerate() {
            assert!(
                (got.floor() - want).abs() < 0.5 && (got.round() - want).abs() < 0.5,
                "glyph {index}: fill channel {channel} reads {got}, expected byte {want}"
            );
        }
    }

    // The cids come from the subset remapper, not the `0`
    // placeholder: two bytes, non-zero, the same glyph twice.
    assert_eq!(box_shows[0].hex.len(), 4, "one 2-byte cid per show");
    assert_eq!(box_shows[0].hex, box_shows[1].hex, "same glyph, same cid");
    assert_ne!(box_shows[0].hex, "0000", "the cid is the remapped one");
}

#[test]
fn an_underlined_run_draws_its_stroke_in_box_space() {
    // L-BOXUNDER (R-29): the page's own underline law, on the box
    // baseline (51 pt), over the run from 12 pt to 12 + 3.63 + 3.3.
    let mut document = textbox_document();
    document.pages[0].textboxes[0].lines[0].runs[0].underline = true;
    let geometry = pdf_out::underline_geometry(&document.fonts[0], 11.0);
    let emitted = Emitted::new(render(&document).expect("render must succeed"));
    let drawn: Vec<_> = emitted
        .content_streams()
        .iter()
        .flat_map(|stream| strokes(stream))
        .collect();
    assert_eq!(drawn.len(), 1, "one underlined run, one stroke");
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{a} against {b}");
    near(drawn[0].width, geometry.thickness_pt);
    near(drawn[0].points[0].0, 12.0);
    near(drawn[0].points[1].0, 18.93);
    near(drawn[0].points[0].1, 51.0 + geometry.offset_pt);
    near(drawn[0].points[1].1, 51.0 + geometry.offset_pt);
}

#[test]
fn a_round_box_draws_four_arcs_and_no_rect() {
    // L-ROUNDBOX (R-29): fill and stroke follow the same round path.
    let mut document = textbox_document();
    let textbox = &mut document.pages[0].textboxes[0];
    textbox.stroke = textbox.fill;
    textbox.stroke_width_tw = Twips::new(20);
    textbox.corner_radius_tw = Twips::new(200);
    let emitted = Emitted::new(render(&document).expect("render must succeed"));
    let streams = emitted.content_streams();
    let content: String = streams
        .iter()
        .map(|stream| String::from_utf8_lossy(stream).into_owned())
        .collect();
    let arcs = content.lines().filter(|line| line.ends_with(" c")).count();
    assert_eq!(arcs, 8, "four corners filled, four stroked");
    assert!(!content.contains("200 66 re"), "no square corner is left");
    // The box is 200 x 66 pt, the radius 10 pt.
    assert!(content.contains("\n10 66 l"), "{content}");
}
