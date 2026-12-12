// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3 only, as published
// by the Free Software Foundation. See the GNU Affero General Public
// License for more details. You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the painted freeform emission (lotto 30, law
//! L-VMFREEFORM, the measured LibreOffice form - the L5-200 golden
//! content stream): the fill is ONE `f*` even-odd statement per shape
//! with every subpath concatenated (`m`/`l` points, `h` closepath);
//! the stroke is ONE `S` per subpath, each wrapped in its own
//! `q <w> w 0 J 1 j` state (butt cap, round join), the width the
//! quantized strokeweight; the colors ride the floor-safe channel of
//! T12b; the x operands are twip-exact, the y goes through the T22h
//! page law. Ratifica differita (pattern campagna).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, RenderDocument, RenderFont, RenderFreeform, RenderPage, render,
};

use support::{FaceSpec, face_bytes, glyph_id, to_unicode, widths};

/// The probe face: 'H' advances 330 units at 1000 units per em.
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// One A4 page carrying the given freeform (and one text line so the
/// emission order - the freeform paints after the text - is real).
fn document(freeform: RenderFreeform) -> RenderDocument {
    let spec = face();
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            freeforms: vec![freeform],
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: vec![pdf_out::RenderLine {
                rotated: false,
                math: Vec::new(),
                checkboxes: Vec::new(),
                images: Vec::new(),
                baseline_tw: Twips::new(896),
                runs: vec![pdf_out::PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(722),
                    color: Color::default(),
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs: vec![pdf_out::PlacedGlyph {
                        id: glyph_id(&spec, 'H'),
                        advance_pt: 3.63,
                        x_offset_pt: 0.0,
                    }],
                    spans: Vec::new(),
                    revision: None,
                }],
            }],
            rules: Vec::new(),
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
        }],
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

/// The L5-200 banner shape, one closed subpath of five points: the
/// box at (567, 1134) tw, 1760x709, filled #0072bc, stroked black at
/// the quantized .57pt (11 tw = 0.55 pt).
fn banner() -> RenderFreeform {
    RenderFreeform {
        x_tw: Twips::new(567),
        y_tw: Twips::new(1134),
        width_tw: Twips::new(1760),
        height_tw: Twips::new(709),
        subpaths: vec![vec![
            (Twips::new(1759), Twips::new(0)),
            (Twips::new(0), Twips::new(0)),
            (Twips::new(0), Twips::new(709)),
            (Twips::new(1759), Twips::new(709)),
            (Twips::new(1759), Twips::new(0)),
        ]],
        subpaths_closed: vec![true],
        fill: Some(Color {
            r: 0.0,
            g: f64::from(0x72) / 255.0,
            b: f64::from(0xbc) / 255.0,
        }),
        stroke: Some(Color::default()),
        stroke_width_tw: Twips::new(11),
        behind_text: false,
    }
}

/// The single content stream of the emitted document, as text.
fn stream(document: &RenderDocument) -> String {
    let bytes = render(document).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);
    let streams = emitted.content_streams();
    assert_eq!(streams.len(), 1, "one page, one stream");
    String::from_utf8_lossy(&streams[0]).into_owned()
}

/// The consumer law for one component (T12b): parsed from the
/// emitted decimal, multiplied by 255, both a floor and a nearest
/// consumer must read the source byte back.
fn assert_component(channel: &str, emitted: f64, byte: u8) {
    let scaled = emitted * 255.0;
    let expected = f64::from(byte);
    assert_eq!(
        scaled.floor(),
        expected,
        "channel {channel}: a floor consumer reads {} from {emitted}, expected byte {byte}",
        scaled.floor()
    );
    assert_eq!(
        scaled.round(),
        expected,
        "channel {channel}: a nearest consumer reads {} from {emitted}, expected byte {byte}",
        scaled.round()
    );
}

#[test]
fn the_fill_is_one_even_odd_statement_with_every_subpath() {
    // The measured form: `rg` first, then every subpath concatenated
    // (m ... l ... h each), then ONE `f*` - the banner's holes are
    // even-odd subpaths of the same statement.
    let text = stream(&document(banner()));
    assert_eq!(
        text.matches("f*").count(),
        1,
        "one fill statement per shape"
    );
    // Five points, one closepath, before the f*.
    let before_fill = text.split("f*").next().expect("the f* exists");
    assert_eq!(before_fill.matches(" m\n").count(), 1, "one moveto");
    assert_eq!(
        before_fill.matches(" l").count(),
        4,
        "four lineto operands groups"
    );
    assert!(before_fill.contains("h\nf*") || before_fill.contains("h\nf*\n"),
        "the subpath closes with h right before the fill");
    // The first point, twip-exact x and the T22h y law:
    // (567+1759)/20 = 116.3; y_up = trunc3(841.9 - 56.7 - 0.0102...) = 785.189.
    assert!(
        text.contains("116.3 785.189 m"),
        "the first point emits twip-exact x and the ylaw y: {}",
        &text[text.find(" m\n").map(|i| i.saturating_sub(60)).unwrap_or(0)..][..80]
    );
}

#[test]
fn the_fill_color_rides_the_floor_safe_channel() {
    let text = stream(&document(banner()));
    let rg = text
        .split(" rg")
        .next()
        .expect("the fill rg exists")
        .rsplit('\n')
        .next()
        .expect("the rg operands");
    let parts: Vec<f64> = rg
        .split_whitespace()
        .filter_map(|token| token.parse().ok())
        .collect();
    assert_eq!(parts.len(), 3, "the rg operands: {rg}");
    assert_component("r", parts[0], 0x00);
    assert_component("g", parts[1], 0x72);
    assert_component("b", parts[2], 0xbc);
}

#[test]
fn the_stroke_is_one_statement_per_subpath_in_its_own_state() {
    // The measured form: `RG` first, then one `q <w> w 0 J 1 j ...
    // h S Q` per subpath - the golden's member-1 twin (2 subpaths ->
    // 2 S), the width the quantized strokeweight (11 tw = 0.55 pt).
    let text = stream(&document(banner()));
    assert_eq!(text.matches(" S").count(), 1, "one S per subpath");
    assert!(
        text.contains("q 0.55 w 0 J 1 j"),
        "the stroke state carries the quantized width and the cap/join law"
    );
    // The stroke statement closes with h before S.
    let tail = &text[text.find(" S").expect("the S exists").saturating_sub(40)..];
    assert!(
        tail.starts_with("h") || tail.starts_with("h\n") || tail.contains("h\nS"),
        "the closepath precedes the S"
    );
}

#[test]
fn multi_subpath_shapes_stroke_once_per_subpath() {
    // The golden's member 1 (two subpaths -> two S statements): each
    // subpath carries its own q/Q state.
    let mut shape = banner();
    shape.subpaths = vec![
        vec![(Twips::new(0), Twips::new(0)), (Twips::new(100), Twips::new(0))],
        vec![(Twips::new(0), Twips::new(50)), (Twips::new(100), Twips::new(50))],
    ];
    shape.subpaths_closed = vec![true, false];
    shape.fill = None;
    let text = stream(&document(shape));
    assert_eq!(text.matches("f*").count(), 0, "no fill to paint");
    assert_eq!(text.matches(" S").count(), 2, "two S statements");
    assert_eq!(
        text.matches("q 0.55 w 0 J 1 j").count(),
        2,
        "one state per subpath"
    );
    // An open subpath still strokes with `h` (the measured law: the
    // closepath rides every S).
    assert_eq!(text.matches("h\nS").count(), 2, "every S closes its path");
}
