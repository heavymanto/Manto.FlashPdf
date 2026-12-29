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

//! L1 tests of the LO y-emission law (task T22h, I-07 amendment,
//! ratifica differita): the page box and every y coordinate of the
//! content stream follow LibreOffice's emission chain.
//!
//! Law (verbale `TMP\t22\22h\passo0\verbale-passo0.md`, black-box on
//! the frozen reference PDFs):
//!
//! - the MediaBox dimensions go through the mm100 round-trip:
//!   `pt -> round(1/100 mm) -> pt` (11906 tw -> 595.3 pt -> 21001
//!   mm100 -> 595.303937...; 16838 tw -> 841.9 pt -> 29700 mm100 ->
//!   841.889763...), so the page height carries the systematic
//!   residue `r = H_full - H_pt` (+0.0039 landscape, -0.0102
//!   portrait on A4);
//! - every y operand (text `Tm`, underline and rule strokes, cell
//!   fill rects, image and textbox transforms) is
//!   `trunc3(y + r)`: three decimals by truncation, which for a
//!   page-space y means `trunc3(H_full - y_top)`;
//! - x operands stay twip-exact (1-2 decimals): LO emits them the
//!   same way and no horizontal residue exists.
//!
//! The device-space consequence (the campaign diagnosis): a baseline
//! that is a multiple of 72 twips lands exactly on a 100-dpi pixel
//! boundary; the trunc3 residue pushes the ink ~0.0009 pt below the
//! twip-exact value, on the same side of the boundary as the
//! reference (com-10 p5 +0.029 SSIM, campaign 47/50 -> 48/50 in the
//! pypdf simulation `TMP\t22\residui-diag\campaign-ypatch.txt`).
//!
//! RED stage: runtime (the current emission is twip-exact 2-decimal).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFill, RenderFont, RenderLine,
    RenderPage, RenderRule, RenderTable, render,
};

use support::{FaceSpec, face_bytes, fills, glyph_id, strokes, text_shows, to_unicode, widths};

/// The fixture face: 'H' advances 511 units.
fn probe_face() -> FaceSpec {
    FaceSpec::new()
        .with_units_per_em(1000)
        .with_glyph('H', 511)
        // post (-100, 100): thickness 1.1, offset -1.7 at 11 pt - the
        // values the underline expectations are computed from.
        .with_post(-100, 100)
}

fn probe_font(spec: &FaceSpec) -> RenderFont {
    RenderFont {
        name: "ProbeFace".to_string(),
        bytes: face_bytes(spec),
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
        to_unicode: to_unicode(spec),
        widths: widths(spec),
        synthetic: Default::default(),
    }
}

fn probe_metadata() -> Metadata {
    Metadata {
        title: None,
        author: None,
        subject: None,
        producer: "MantoFlashPdf test".to_string(),
    }
}

/// One run with a single 'H' glyph at the given origin.
fn simple_run(spec: &FaceSpec, x_tw: i32, underline: bool) -> PlacedRun {
    PlacedRun {
        font: 0,
        size_pt: 11.0,
        x_tw: Twips::new(x_tw),
        color: Color::default(),
        underline,
        highlight: None,
        baseline_offset_tw: Twips::new(0),
        glyphs: vec![PlacedGlyph {
            id: glyph_id(spec, 'H'),
            advance_pt: 5.621,
            x_offset_pt: 0.0,
        }],
        spans: Vec::new(),
        revision: None,
        text_scale: 1.0,
    }
}

/// A4 portrait, one line at baseline 2000 tw (100 pt from the top).
fn portrait_document(underline: bool) -> RenderDocument {
    let spec = probe_face();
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
                baseline_tw: Twips::new(2000),
                images: Vec::new(),
                runs: vec![simple_run(&spec, 1442, underline)],
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![probe_font(&spec)],
        metadata: probe_metadata(),
    }
}

/// A4 landscape, one line at baseline 7416 tw (370.8 pt from the
/// top) - a multiple of 72 twips, the pixel-boundary case of the
/// campaign diagnosis.
fn landscape_document() -> RenderDocument {
    let spec = probe_face();
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            width_tw: Twips::new(16838),
            height_tw: Twips::new(11906),
            lines: vec![RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
                baseline_tw: Twips::new(7416),
                images: Vec::new(),
                runs: vec![simple_run(&spec, 1136, false)],
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![probe_font(&spec)],
        metadata: probe_metadata(),
    }
}

/// The mm100 round-trip of a twip length, as f64.
fn mm100_roundtrip(tw: i32) -> f64 {
    let pt = f64::from(tw) / 20.0;
    (pt * 635.0 / 18.0).round() * 18.0 / 635.0
}

/// trunc3: three decimals by truncation (the LO emission).
fn trunc3(v: f64) -> f64 {
    (v * 1000.0).floor() / 1000.0
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn content_of(document: &RenderDocument) -> Vec<u8> {
    let bytes = render(document).expect("the fixture renders");
    support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone()
}

#[test]
fn mediabox_goes_through_the_mm100_roundtrip() {
    // 11906 tw -> 595.3 pt -> 21001 mm100 -> 595.303937...;
    // 16838 tw -> 841.9 pt -> 29700 mm100 -> 841.889763...
    let bytes = render(&portrait_document(false)).expect("the fixture renders");
    let media_box = support::Emitted::new(bytes).numbers_after(b"/MediaBox", 4);
    assert_eq!(media_box.len(), 4, "the MediaBox must have four values");
    let full_w = mm100_roundtrip(11906);
    let full_h = mm100_roundtrip(16838);
    assert!(
        (media_box[2] - full_w).abs() < 1e-3,
        "width carries the mm100 residue, got {} want {full_w}",
        media_box[2]
    );
    assert!(
        (media_box[3] - full_h).abs() < 1e-3,
        "height carries the mm100 residue, got {} want {full_h}",
        media_box[3]
    );
    assert!(
        (media_box[2] - 595.3).abs() > 1e-3 && (media_box[3] - 841.9).abs() > 1e-3,
        "the law is not the identity: got {:?}",
        media_box
    );
}

#[test]
fn text_y_is_trunc3_of_the_full_height_minus_the_baseline() {
    // Portrait: y = trunc3(841.889763... - 100.0) = 741.889; the x
    // stays twip-exact (1442 tw = 72.1).
    let content = content_of(&portrait_document(false));
    let shows = text_shows(&content);
    assert_eq!(shows.len(), 1);
    assert!(
        approx(shows[0].y, trunc3(mm100_roundtrip(16838) - 100.0)),
        "the y carries the trunc3 residue, got {}",
        shows[0].y
    );
    assert!(
        approx(shows[0].y, 741.889),
        "portrait y = trunc3(841.889763 - 100), got {}",
        shows[0].y
    );
    assert!(
        approx(shows[0].x, 72.1),
        "the x stays twip-exact, got {}",
        shows[0].x
    );
}

#[test]
fn text_y_on_a_pixel_boundary_lands_like_the_reference() {
    // Landscape, baseline 7416 tw = 370.8 pt: a multiple of 72 twips
    // whose device y at 100 dpi is exactly 515.0 px - the flip case
    // of the campaign diagnosis. y = trunc3(595.303937... - 370.8)
    // = 224.503.
    let content = content_of(&landscape_document());
    let shows = text_shows(&content);
    assert_eq!(shows.len(), 1);
    assert!(
        approx(shows[0].y, 224.503),
        "landscape y = trunc3(595.303937 - 370.8), got {}",
        shows[0].y
    );
}

#[test]
fn underline_stroke_y_follows_the_same_law() {
    // post (position -100, thickness 100) at 11 pt on upem 1000:
    // thickness 1.1, offset -1.7. The stroke y is
    // trunc3(741.889763... - 1.7) = 740.189 and the stroke width
    // keeps the underline law's 0.1 granularity.
    let content = content_of(&portrait_document(true));
    let painted = strokes(&content);
    assert_eq!(painted.len(), 1, "one underline stroke");
    assert!(
        approx(painted[0].points[0].1, 740.189),
        "underline y = trunc3(741.889763 - 1.7), got {}",
        painted[0].points[0].1
    );
    assert!(
        approx(painted[0].points[0].1, painted[0].points[1].1),
        "the underline is horizontal"
    );
    assert!(
        approx(painted[0].width, 1.1),
        "the thickness keeps the underline law, got {}",
        painted[0].width
    );
}

#[test]
fn pbdr_rule_y_follows_the_same_law() {
    // Rule at top 2000 tw, thickness 8 tw: centerline at
    // 100 + 0.2 pt from the top, y = trunc3(841.889763... - 100.2)
    // = 741.689; the x endpoints stay twip-exact.
    let mut document = portrait_document(false);
    document.pages[0].rules = vec![RenderRule {
        x0_tw: Twips::new(1134),
        x1_tw: Twips::new(9072),
        top_tw: Twips::new(2000),
        thickness_tw: Twips::new(8),
        color: None,
    }];
    let content = content_of(&document);
    let painted = strokes(&content);
    assert_eq!(painted.len(), 1, "one rule stroke");
    assert!(
        approx(painted[0].points[0].1, 741.689),
        "rule y = trunc3(841.889763 - 100.2), got {}",
        painted[0].points[0].1
    );
    assert!(
        approx(painted[0].points[0].0, 56.7) && approx(painted[0].points[1].0, 453.6),
        "rule x endpoints stay twip-exact, got {:?}",
        painted[0].points
    );
}

#[test]
fn table_fill_y_follows_the_same_law() {
    // Fill from y0 1600 to y1 2000 tw: rect y = trunc3(841.889763...
    // - 100.0) = 741.889, the rect height stays the exact 20 pt.
    let mut document = portrait_document(false);
    document.pages[0].tables = vec![RenderTable {
        fills: vec![RenderFill {
            x0_tw: Twips::new(1134),
            y0_tw: Twips::new(1600),
            x1_tw: Twips::new(9134),
            y1_tw: Twips::new(2000),
            color: Color::default(),
        }],
        horizontals: Vec::new(),
        verticals: Vec::new(),
    }];
    let content = content_of(&document);
    let rects = fills(&content);
    assert_eq!(rects.len(), 1, "one cell fill");
    assert!(
        approx(rects[0].y, 741.889),
        "fill y = trunc3(841.889763 - 100), got {}",
        rects[0].y
    );
    assert!(
        approx(rects[0].height, 20.0),
        "the fill height stays exact, got {}",
        rects[0].height
    );
}
