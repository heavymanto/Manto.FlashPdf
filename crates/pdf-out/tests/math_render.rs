// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the math zone emission (task T27c, rule R-16,
//! ratifica differita alla revisione di serie T27): the composed
//! atoms of `RenderLine.math` draw like body glyphs - one
//! `Tf`/`Tm`/show per atom through the subset cid - and every
//! fraction bar draws as a black `f*` filled rectangle, the golden
//! master's own channel (`TMP\t27\passo0\sci10-golden-stream-report.txt`:
//! `re ... w=39.550 h=0.598 op=f*`).
//!
//! Laws under test:
//!
//! - R-16 L11, the implementation side: size 12.00 exact (0.60x for
//!   scripts), hscale 1 - the identity Tm of the body dialect - and
//!   one show per atom on its own baseline. The `baseline_pt` of an
//!   atom is down-positive from the line baseline, so the page-space
//!   y is `height - baseline - baseline_pt` through the T22h y law
//!   (the same operand law as the vertAlign runs of T12d);
//! - the ink is black (R-16 does not model math color and the only
//!   carrier's ink is black - declared lacuna, like the pBdr filetto
//!   default of T12c);
//! - pass 1 validates the math atoms like the body runs (the T22f
//!   textbox pattern): every atom glyph must carry its ToUnicode
//!   entry and /W width, and enters the subset;
//! - the unmapped characters emit nothing (composition notes, not
//!   ink - the transparency list of the composer).
//!
//! RED stage: runtime - at T27b the renderer ignores `line.math`
//! (composition-only), so no atom shows and no bar fills.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Metadata, PdfOutError, RenderDocument, RenderFont, RenderLine, RenderMath, RenderMathAtom,
    RenderMathBar, RenderPage, render,
};

use support::{FaceSpec, face_bytes, fills, glyph_id, text_shows, to_unicode, widths};

/// The fixture face: '2' and 'x' advance 500 units (the mapped ids
/// are 1 and 2 - the codepoint order law of the support).
fn math_face() -> FaceSpec {
    FaceSpec::new()
        .with_units_per_em(1000)
        .with_glyph('2', 500)
        .with_glyph('x', 500)
}

fn math_font(spec: &FaceSpec) -> RenderFont {
    RenderFont {
        name: "MathFace".to_string(),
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

/// One A4 page, one line at baseline 2000 tw carrying only math.
fn math_document(fonts: Vec<RenderFont>, math: RenderMath) -> RenderDocument {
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
                math: vec![math],
                baseline_tw: Twips::new(2000),
                images: Vec::new(),
                runs: Vec::new(),
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts,
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

/// One atom of the fixture face.
fn atom(spec: &FaceSpec, text: char, size_pt: f64, x_tw: i32, baseline_pt: f64) -> RenderMathAtom {
    RenderMathAtom {
        font: 0,
        size_pt,
        y_size_pt: size_pt,
        x_size_pt: size_pt,
        glyph: glyph_id(spec, text),
        text,
        x_tw: Twips::new(x_tw),
        baseline_pt,
        slanted: false,
    }
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn math_atoms_emit_one_show_per_atom() {
    // The 'x' sits on the line baseline (2000 tw = 100 pt, y 741.889
    // after the T22h residue); the script '2' at 7.2 pt rides 6 pt
    // above it (747.889). The subset ids follow the codepoint order:
    // '2' -> cid 1, 'x' -> cid 2.
    let spec = math_face();
    let doc = math_document(
        vec![math_font(&spec)],
        RenderMath {
            atoms: vec![
                atom(&spec, 'x', 12.0, 1442, 0.0),
                atom(&spec, '2', 7.2, 2000, -6.0),
            ],
            bars: Vec::new(),
            unmapped: Vec::new(),
            graft: None,
            width_tw: Twips::new(1000),
        },
    );
    let bytes = render(&doc).expect("the fixture renders");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    let shows = text_shows(&content);
    assert_eq!(shows.len(), 2, "one show per atom, got {shows:?}");
    assert!(
        approx(shows[0].x, 72.1),
        "the atom starts at its pen, got {}",
        shows[0].x
    );
    assert!(
        approx(shows[0].y, 741.889),
        "the atom sits on the line baseline (T22h trunc3 residue), got {}",
        shows[0].y
    );
    assert!(
        approx(shows[0].size, 12.0),
        "the math size is 12.00 exact, got {}",
        shows[0].size
    );
    assert_eq!(
        shows[0].fill,
        (0.0, 0.0, 0.0),
        "the math ink is black, got {:?}",
        shows[0].fill
    );
    assert_eq!(
        shows[0].hex, "0002",
        "the atom shows its subset cid, got {}",
        shows[0].hex
    );
    assert!(
        approx(shows[1].x, 100.0),
        "the script atom starts at its own pen, got {}",
        shows[1].x
    );
    assert!(
        approx(shows[1].y, 747.889),
        "the script atom rides above the line baseline, got {}",
        shows[1].y
    );
    assert!(
        approx(shows[1].size, 7.2),
        "the script size is the composed 0.60x, got {}",
        shows[1].size
    );
    assert_eq!(
        shows[1].hex, "0001",
        "the script atom shows its subset cid, got {}",
        shows[1].hex
    );
}

#[test]
fn the_fraction_bar_emits_a_black_filled_rectangle() {
    // R-16 L3 at 12 pt: the bar bottom sits 0.2533 em above the main
    // baseline, thickness 0.05 em - here top -3.638 pt, 0.6 pt thick,
    // from 72.1 to 122.1. The rect's bottom-left y:
    // 841.9 - 100 + 3.638 - 0.6 = 744.938 -> trunc3(+residue) 744.927.
    let spec = math_face();
    let doc = math_document(
        vec![math_font(&spec)],
        RenderMath {
            atoms: vec![atom(&spec, 'x', 12.0, 1442, 0.0)],
            bars: vec![RenderMathBar {
                x0_tw: Twips::new(1442),
                x1_tw: Twips::new(2442),
                top_pt: -3.638,
                thickness_pt: 0.6,
            }],
            unmapped: Vec::new(),
            graft: None,
            width_tw: Twips::new(1000),
        },
    );
    let bytes = render(&doc).expect("the fixture renders");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    let rects = fills(&content);
    assert_eq!(rects.len(), 1, "one filled rect per bar, got {rects:?}");
    assert!(
        approx(rects[0].x, 72.1),
        "the bar starts at the atom pen, got {}",
        rects[0].x
    );
    assert!(
        approx(rects[0].y, 744.927),
        "the bar bottom sits under the num baseline (T22h), got {}",
        rects[0].y
    );
    assert!(
        approx(rects[0].width, 50.0),
        "the bar spans x0..x1, got {}",
        rects[0].width
    );
    assert!(
        approx(rects[0].height, 0.6),
        "the bar is 0.05 em thick at 12 pt, got {}",
        rects[0].height
    );
    assert_eq!(
        rects[0].color,
        (0.0, 0.0, 0.0),
        "the bar ink is black, got {:?}",
        rects[0].color
    );
}

#[test]
fn unmapped_characters_emit_nothing() {
    // The unmapped list is composition transparency (the OpenSymbol
    // parentheses of R-16 L1 and everything off the measured map):
    // no ink, no subset entry, no failure.
    let spec = math_face();
    let doc = math_document(
        vec![math_font(&spec)],
        RenderMath {
            atoms: Vec::new(),
            bars: Vec::new(),
            unmapped: vec!['(', '\\'],
            graft: None,
            width_tw: Twips::new(0),
        },
    );
    let bytes = render(&doc).expect("the fixture renders");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    assert!(
        text_shows(&content).is_empty(),
        "an empty atom list shows nothing"
    );
    assert!(fills(&content).is_empty(), "no bar, no fill");
}

#[test]
fn a_math_atom_without_tounicode_renders_with_the_replacement() {
    // C1 (G3, L5-213): the law CHANGED - the spanless orphan (the
    // math twin) fills with U+FFFD instead of failing the render.
    let spec = math_face();
    let mut font = math_font(&spec);
    font.to_unicode.remove(&glyph_id(&spec, 'x'));
    let doc = math_document(
        vec![font],
        RenderMath {
            atoms: vec![atom(&spec, 'x', 12.0, 1442, 0.0)],
            bars: Vec::new(),
            unmapped: Vec::new(),
            graft: None,
            width_tw: Twips::new(500),
        },
    );
    let bytes = render(&doc).expect("the orphan atom renders with U+FFFD");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.to_lowercase().contains("fffd"),
        "the ToUnicode CMap maps the orphan atom to U+FFFD"
    );
}

#[test]
fn a_math_atom_without_width_fails_pass_1() {
    let spec = math_face();
    let mut font = math_font(&spec);
    font.widths.remove(&glyph_id(&spec, 'x'));
    let doc = math_document(
        vec![font],
        RenderMath {
            atoms: vec![atom(&spec, 'x', 12.0, 1442, 0.0)],
            bars: Vec::new(),
            unmapped: Vec::new(),
            graft: None,
            width_tw: Twips::new(500),
        },
    );
    let error = render(&doc).expect_err("an atom without a width is incoherent");
    let PdfOutError::InvalidDocument(message) = &error else {
        panic!("unexpected error: {error:?}");
    };
    assert!(
        message.contains("math") && message.contains("/W"),
        "the message names the math path and the cause: {message}"
    );
}
