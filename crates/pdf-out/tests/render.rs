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

//! L1 tests of the render contract (task T12, interface I-07):
//! pure emission, binary determinism, glyph placement from the
//! twips geometry, the R-06 number law on the emitted bytes.
//!
//! RED stage: compile-time. The `pdf_out` contract types do not
//! exist yet (E0432/E0425).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PdfOutError, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine,
    RenderPage, render,
};

use support::{FaceSpec, count_decimals_and_check_law, face_bytes, text_shows, to_unicode, widths};

/// The face of the placement fixtures: 'H' advances 330 units,
/// 'i' 220, at 1000 units per em.
fn placement_face() -> FaceSpec {
    FaceSpec::new()
        .with_units_per_em(1000)
        .with_glyph('H', 330)
        .with_glyph('i', 220)
}

/// A one-page A4 document with one run of the two fixture glyphs at
/// size 11, x = 1440 twips (72 pt), baseline = 2000 twips (100 pt).
fn one_run_document(underline: bool, color: Color) -> RenderDocument {
    let spec = placement_face();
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
                runs: vec![PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(1440),
                    color,
                    underline,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs: vec![
                        PlacedGlyph {
                            id: support::glyph_id(&spec, 'H'),
                            advance_pt: 3.63,
                            x_offset_pt: 0.0,
                        },
                        PlacedGlyph {
                            id: support::glyph_id(&spec, 'i'),
                            advance_pt: 2.42,
                            x_offset_pt: 0.0,
                        },
                    ],

                    spans: Vec::new(),
                    revision: None,
                    text_scale: 1.0,
                }],
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![probe_font(&spec, "ProbeFace")],
        metadata: probe_metadata(),
    }
}

fn probe_font(spec: &FaceSpec, name: &str) -> RenderFont {
    RenderFont {
        name: name.to_string(),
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

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn an_empty_document_renders_a_zero_page_pdf() {
    let doc = RenderDocument {
        pages: Vec::new(),
        images: Vec::new(),
        fonts: Vec::new(),
        metadata: probe_metadata(),
    };
    let bytes = render(&doc).expect("an empty document is not an error");
    assert!(bytes.starts_with(b"%PDF-"), "must start with the header");
    assert!(bytes.ends_with(b"%%EOF"), "must end with the EOF marker");
    let counts = support::Emitted::new(bytes).numbers_after(b"/Count", 1);
    assert!(
        counts.first().is_some_and(|count| *count == 0.0),
        "the page tree must count zero pages, got {counts:?}"
    );
}

#[test]
fn render_is_binary_deterministic() {
    let doc = one_run_document(
        false,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
    );
    let first = render(&doc).expect("render must succeed");
    let second = render(&doc).expect("render must succeed");
    assert_eq!(
        first, second,
        "the same document must render to the same bytes, twice"
    );
}

#[test]
fn glyphs_are_placed_at_the_twips_geometry() {
    // A4: 11906 x 16838 twips. T22h: the MediaBox goes through the
    // mm100 round-trip (595.3039 / 841.8898) and every y carries
    // the trunc3 residue - baseline 100 pt from the top ->
    // trunc3(841.889763 - 100) = 741.889. The second glyph starts
    // after the first advance: 72 + 3.63 = 75.63.
    let doc = one_run_document(
        false,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
    );
    let bytes = render(&doc).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);

    let counts = emitted.numbers_after(b"/Count", 1);
    assert_eq!(counts.first(), Some(&1.0), "one page");

    let media_box = emitted.numbers_after(b"/MediaBox", 4);
    assert_eq!(media_box.len(), 4, "the MediaBox must have four values");
    assert!(approx(media_box[0], 0.0));
    assert!(approx(media_box[1], 0.0));
    assert!(approx(media_box[2], 595.3039), "mm100 round-trip width");
    assert!(approx(media_box[3], 841.8898), "mm100 round-trip height");

    let content = emitted
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    let shows = text_shows(&content);
    assert_eq!(shows.len(), 2, "two glyphs shown, got {shows:?}");
    assert_eq!(shows[0].hex, "0001", "the first glyph id, big endian");
    assert!(approx(shows[0].x, 72.0), "x = 1440 twips = 72 pt");
    assert!(
        approx(shows[0].y, 741.889),
        "baseline mirrored with the residue: trunc3(841.889763 - 100)"
    );
    assert!(approx(shows[0].size, 11.0));
    assert_eq!(shows[1].hex, "0002");
    assert!(approx(shows[1].x, 75.63), "72 + the first advance 3.63");
    assert!(approx(shows[1].y, 741.889));
}

#[test]
fn the_run_color_sets_the_fill_color() {
    let doc = one_run_document(
        false,
        Color {
            r: 0.25,
            g: 0.5,
            b: 0.75,
        },
    );
    let bytes = render(&doc).expect("render must succeed");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    let shows = text_shows(&content);
    assert!(
        shows.iter().all(|show| {
            approx(show.fill.0, 0.25) && approx(show.fill.1, 0.5) && approx(show.fill.2, 0.75)
        }),
        "every show must carry the run fill color, got {shows:?}"
    );
}

#[test]
fn no_emitted_number_exceeds_four_decimals() {
    // R-06: the emission rounds to 4 decimals, half away from zero.
    // The document carries decimals on purpose (advances, MediaBox)
    // so the scan cannot pass vacuously.
    let doc = one_run_document(
        false,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
    );
    let bytes = render(&doc).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);
    // C3c (the content compression): the scan reads the inflated
    // payloads - the raw file carries them deflated.
    let readable = emitted.readable_bytes();
    let seen = count_decimals_and_check_law(&readable, &[]);
    assert!(
        seen >= 5,
        "the scan must have seen real decimals, saw {seen} (vacuous pass?)"
    );
}

#[test]
fn a_run_referencing_a_missing_font_is_a_typed_error() {
    let mut doc = one_run_document(
        false,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
    );
    doc.fonts.clear();
    let error = render(&doc).expect_err("a run without its font is incoherent");
    assert!(
        matches!(error, PdfOutError::InvalidDocument(_)),
        "unexpected error: {error:?}"
    );
}
