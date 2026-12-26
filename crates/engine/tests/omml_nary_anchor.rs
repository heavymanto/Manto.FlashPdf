// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or
// modify it under the terms of the GNU Affero General Public
// License, version 3, as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the n-ary anchor (T31q-C part 3, the sonda
//! `TMP\t31\t31q-c\part3\nary_row_probe.py` + `nary_int_probe.py`):
//! LibreOffice renders the operator from the FALLBACK CHAIN face
//! (OpenSymbol for the big operators - the file identical to our
//! bundle, sha f543e6e2), centers the operator's INK on the row's
//! flat-room center, and attaches the limits with a fixed 0.9 pt
//! gap beyond their flat rooms:
//!
//! ```text
//! op_baseline  = ink_center - flat_center      (down-positive)
//! sup_baseline = op + ink_y1 x nary - descent x script - 0.9
//! sub_baseline = op - ink_y0 x nary + bare     x script + 0.9
//! ```
//!
//! Measured on the golden's own Tm and on the probe fixtures:
//! both SUM and INT land the operator exactly 1.60 pt below the
//! row main (the floor-to-twip of the centering law), the sup
//! +15.45/+16.30 and the sub -9.05/-9.85 from the operator - the
//! gaps beyond the rooms are 0.92/0.88 (SUM) and 0.93/0.91 (INT),
//! a constant 18 tw. The current code renders the operator from
//! the REGULAR Liberation face (bypassing the T30b/T31b chain),
//! parks it ON the row main, and attaches the limits room-to-ink
//! without the gap - the cases-zone arrival error (-0.95, the
//! sSup room 19.43 against LO's 20.27) is exactly this stack.
//!
//! The fixture: the full nary shape (sub `k`, sup `N`, base `x`) -
//! the lesson of the sonda: LibreOffice's OMML import is
//! positional on single-limit naries (k lands ABOVE, the base and
//! the following row drop, gray placeholders appear), so the
//! variants must always carry the complete sub+sup+e shape.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The probe OpenSymbol face with the big operators: the SUM ink
/// [128, 896] x [-256, 1536] (top 0.75 em, bottom -0.125 em,
/// center 0.3125 em - multiples of 128 so the em x size lands on
/// whole twips at 17.5 and 7.2 pt), mirroring the real face's
/// shape ([−0.1001, 0.7412] em) with hand-computable corners.
fn open_symbol() -> FaceSpec {
    FaceSpec {
        family: "OpenSymbol".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 2048,
        hhea: (1825, -443, 0),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        // The real face: nameID 6 "OpenSymbol" (no -Regular suffix).
        postscript_name: Some("OpenSymbol".to_string()),
    }
    .with_glyph('\u{2211}', 1024) // SUM
    .with_ink('\u{2211}', 128, 896, -256, 1536)
}

/// The full-shape nary: sub `c`, sup `a`, base `x` (the letters the
/// probe italic face maps).
const ZONE_NARY: &str = concat!(
    r#"<m:oMath><m:nary><m:naryPr>"#,
    r#"<m:chr m:val="&#8721;"/></m:naryPr>"#,
    r#"<m:sub><m:r><m:t>c</m:t></m:r></m:sub>"#,
    r#"<m:sup><m:r><m:t>a</m:t></m:r></m:sup>"#,
    r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
    r#"</m:nary></m:oMath>"#,
);

fn compose(dir: &TempDir, zone: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    dir.write("OpenSymbol.ttf", &ttf(&open_symbol()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&format!("<w:p>{zone}</w:p>"))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The zone of the single line of the single page.
fn zone(composed: &engine::Composed) -> &pdf_out::RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    assert_eq!(page.lines[0].math.len(), 1, "one zone per line");
    &page.lines[0].math[0]
}

#[track_caller]
fn atom(math: &pdf_out::RenderMath, text: char) -> &pdf_out::RenderMathAtom {
    math.atoms
        .iter()
        .find(|atom| atom.text == text)
        .unwrap_or_else(|| panic!("the {text} atom"))
}

/// The operator renders from the fallback chain face: the SUM is
/// off the L1 map, so it comes from OpenSymbol - LibreOffice's own
/// carrier (the file identical to our pinned bundle). The current
/// code reads `faces.regular` directly and renders Liberation
/// Serif.
#[test]
fn the_operator_renders_from_the_symbol_face() {
    let dir = TempDir::new("nary-face");
    let composed = compose(&dir, ZONE_NARY);
    let math = zone(&composed);
    let op = atom(math, '\u{2211}');
    assert_eq!(
        composed.document.fonts[op.font].name, "OpenSymbol",
        "the big operator comes from the fallback chain"
    );
    assert_eq!(op.size_pt, 17.5, "the operator at the nary scale");
}

/// The operator's ink centers on the row's flat-room center:
/// ink_center = 0.3125 em x 17.5 = 5.46875, flat_center =
/// (10.693359375 - 2.595703125) / 2 = 4.048828125, so the operator
/// baseline sits 1.419921875 BELOW the row main (the measured 1.60
/// on the real faces - the floor-to-twip of the same law).
#[test]
fn the_operator_centers_its_ink_on_the_flat_center() {
    let dir = TempDir::new("nary-center");
    let composed = compose(&dir, ZONE_NARY);
    let math = zone(&composed);
    assert!(
        (atom(math, '\u{2211}').baseline_pt - 1.419921875).abs() < 1e-9,
        "the operator sinks to center its ink: {}",
        atom(math, '\u{2211}').baseline_pt
    );
}

/// The sup attaches with the fixed 0.9 pt gap beyond its descent
/// room: 1.419921875 - 0.75 x 17.5 - 0.21630859375 x 7.2 - 0.9 =
/// -14.1625 (13.85 above the main on the real faces, measured
/// -13.85).
#[test]
fn the_sup_attaches_with_the_limit_gap() {
    let dir = TempDir::new("nary-sup");
    let composed = compose(&dir, ZONE_NARY);
    let math = zone(&composed);
    assert!(
        (atom(math, 'a').baseline_pt - (-14.1625)).abs() < 1e-9,
        "the sup above the operator ink plus the gap: {}",
        atom(math, 'a').baseline_pt
    );
}

/// The sub attaches with the fixed 0.9 pt gap beyond its bare
/// room: 1.419921875 + 0.125 x 17.5 + 0.89111328125 x 7.2 + 0.9 =
/// 10.9234375 (10.65 below the main on the real faces, measured
/// +10.65).
#[test]
fn the_sub_attaches_with_the_limit_gap() {
    let dir = TempDir::new("nary-sub");
    let composed = compose(&dir, ZONE_NARY);
    let math = zone(&composed);
    assert!(
        (atom(math, 'c').baseline_pt - 10.9234375).abs() < 1e-9,
        "the sub below the operator ink plus the gap: {}",
        atom(math, 'c').baseline_pt
    );
}
