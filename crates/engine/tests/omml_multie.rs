// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the multi-`m:e` delimiter law L-DMULTIE (G3 math
//! laws, verbale `TMP\g3\diag-math\verbale.md` legge 2): an `m:d`
//! with N `m:e` siblings - the pandoc conditional-probability shapes
//! ("Pr(0|0, s)", 39 zones on L6-239, the only carrier of the park) -
//! renders begChr + e1 + sepChr + ... + eN + endChr, every element
//! composing in order with the separator between consecutive ones.
//! The separator follows the SAME cover/rect law as the delimiters
//! (T31d + T31q-C), grown against the union of the elements' rooms.
//!
//! The LO probe (`TMP\g3\diag-math\probes\`, analyze-probes.txt
//! p2-multie): 2 flat e -> "(0|0, s)" with the pipe grown like the
//! parens; 3 e -> "(1|2|3)" with TWO separators; an explicit
//! `m:sepChr m:val=","` -> "(a,b)". The old engine kept only the
//! LAST element ("(0, s)" / "(3)").
//!
//! Declared approximation (the T29 precedent): the pipe's intrinsic
//! glyph box is ~1.2 pt taller than the paren's at the same cover in
//! the LO quantized ladder; this law grows the separator through the
//! same cover arithmetic, so the hermetic fixture gives it the
//! paren's own ink box and the heights coincide.
//!
//! Since L-MATHOBJECT (R-16) the pens read the glyph boxes - here the
//! advance, 120 tw for an ink of [15, 105] - and not the bare ink: the
//! pinned values follow the boxes, the worked sums in the comments below
//! still show the ink.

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

/// The regular math face of the omml suites PLUS the separator
/// glyphs the law reads: '|' (the ECMA default, the same ink box as
/// the parentheses so the cover arithmetic is comparable) and ','
/// (the explicit probe override). A LOCAL face - the shared
/// `math_regular()` must not gain glyphs (the sorted-codepoint ids
/// of the integral and the sum would shift under the nary pins).
fn math_regular_sep() -> FaceSpec {
    FaceSpec::math_regular()
        .with_glyph('|', 512)
        .with_ink('|', 128, 384, -512, 1792)
        .with_glyph(',', 512)
        .with_ink(',', 128, 384, -256, 640)
}

/// Composes a document with the given extra body XML and the math
/// faces next to the paragraph's Probe face.
fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&math_regular_sep()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The one math line of the composed page, with its single zone.
fn zone(composed: &engine::Composed) -> &pdf_out::RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    let line = &page.lines[0];
    assert_eq!(line.math.len(), 1, "one zone per line");
    &line.math[0]
}

/// The atom texts of the zone, in document order.
#[track_caller]
fn texts(math: &pdf_out::RenderMath) -> String {
    math.atoms.iter().map(|atom| atom.text).collect()
}

/// One `m:e` element wrapping a single text run.
#[track_caller]
fn e(text: &str) -> String {
    format!("<m:e><m:r><m:t>{text}</m:t></m:r></m:e>")
}

#[test]
fn two_elements_render_with_the_grown_separator() {
    // The p2-multie shape: "(a|b)" - beg, e1, the GROWN pipe, e2,
    // end. The cover reads the union of the two elements' rooms
    // (both flat single-letter rows, so the union equals the single
    // room of the control below: up 10.693359375, down 2.595703125)
    // -> rect [11.3578, 3.2602] -> cover [9.5578, 1.4602] -> target
    // 13.4179 pt over the 1.125 em paren ink -> y size 11.95 pt,
    // the same scale as every delimiter of the zone.
    let dir = TempDir::new("multie-two");
    let body = format!(
        "<w:p><m:oMath><m:d>{}{}</m:d></m:oMath></w:p>",
        e("a"),
        e("b")
    );
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(texts(math), "(a|b)", "every element and the separator");
    assert_eq!(math.atoms.len(), 5, "beg, e1, sep, e2, end");
    // The pens (twips from the zone ink origin, the omml_box
    // convention): the beg at 0 ink-normalized, `a` at the brace ink
    // end 45 + G 50 - lsb 15 = 80, the pipe at the `a` ink end 105 +
    // 50 - 15 = 220, `b` at the pipe ink end 265 + 50 - 15 = 300,
    // the closing paren at the `b` ink end 405 + 50 - 15 = 440.
    let pens: Vec<i32> = math.atoms.iter().map(|atom| atom.x_tw.get()).collect();
    assert_eq!(pens, vec![718, 800, 942, 1024, 1166], "the pen walk");
    // The separator is GROWN like the delimiters: the same y scale
    // and the same cover-centered baseline as the parentheses (the
    // fixture gives the pipe the paren's ink box; the ~1.2 pt LO
    // intrinsic difference is a declared approximation).
    for index in [0, 2, 4] {
        assert_eq!(
            math.atoms[index].y_size_pt, 11.95,
            "the grown glyph {index}"
        );
        assert!(
            (math.atoms[index].baseline_pt - (-0.314453125)).abs() < 1e-9,
            "the cover-centered baseline of glyph {index}: {}",
            math.atoms[index].baseline_pt
        );
    }
    // The letters stay plain on the main baseline.
    assert_eq!(math.atoms[1].y_size_pt, 12.0, "the element letters");
    assert!(
        (math.atoms[1].baseline_pt).abs() < 1e-9,
        "the main baseline"
    );
}

#[test]
fn the_single_element_shape_is_unchanged() {
    // The byte-identity guard: one `m:e` (every document of the old
    // perimeter) keeps the exact T29 arithmetic - the same cover,
    // the same pens as the multi-e zone minus the separator steps.
    let dir = TempDir::new("multie-single");
    let body = format!("<w:p><m:oMath><m:d>{}</m:d></m:oMath></w:p>", e("a"));
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(texts(math), "(a)", "the single-element shape");
    let pens: Vec<i32> = math.atoms.iter().map(|atom| atom.x_tw.get()).collect();
    // beg 0, `a` at 80, the closing paren at the `a` ink end 105 +
    // 50 - 15 = 220.
    assert_eq!(pens, vec![718, 800, 942], "the T29 pen walk");
    assert_eq!(math.atoms[0].y_size_pt, 11.95, "the same cover target");
}

#[test]
fn three_elements_carry_two_separators() {
    // The p2-multie 3-e probe: LO renders "(1|2|3)" - one separator
    // per junction, never one for the whole group.
    let dir = TempDir::new("multie-three");
    let body = format!(
        "<w:p><m:oMath><m:d>{}{}{}</m:d></m:oMath></w:p>",
        e("a"),
        e("b"),
        e("c")
    );
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(texts(math), "(a|b|c)", "two separators");
    assert_eq!(math.atoms.len(), 7, "beg, 3 elements, 2 seps, end");
    let pens: Vec<i32> = math.atoms.iter().map(|atom| atom.x_tw.get()).collect();
    // The second separator at the `b` ink end 405 + 50 - 15 = 440,
    // `c` at 485 + 50 - 15 = 520, the end at 625 + 50 - 15 = 660.
    assert_eq!(pens, vec![718, 800, 942, 1024, 1166, 1248, 1390]);
}

#[test]
fn the_explicit_sepchr_is_honored() {
    // The explicit override of the probe: `m:sepChr m:val=","`
    // renders "(a,b)" - the comma placed by the same delimiter law
    // (grown against the same cover, its own ink box).
    let dir = TempDir::new("multie-sepchr");
    let body = format!(
        concat!(
            r#"<w:p><m:oMath><m:d><m:dPr><m:sepChr m:val=","/></m:dPr>"#,
            r#"{}{}</m:d></m:oMath></w:p>"#,
        ),
        e("a"),
        e("b")
    );
    let composed = compose(&dir, &body);
    let math = zone(&composed);
    assert_eq!(texts(math), "(a,b)", "the explicit separator");
    // The comma's own ink box ([-256, 640], height 0.4375 em): the
    // same 13.4179 pt target -> y size round(613.4)/20 = 30.65 pt,
    // baseline = 0.09375 em x 30.65 - 4.0488 = -1.1753 pt.
    assert_eq!(math.atoms[2].y_size_pt, 30.65, "the comma's own box");
    assert!(
        (math.atoms[2].baseline_pt - (-1.175390625)).abs() < 1e-9,
        "the comma's cover-centered baseline: {}",
        math.atoms[2].baseline_pt
    );
    // The pen walk keeps the paren-shaped x ink (the fixture's comma
    // shares the paren's x box): the same pens as the pipe zone.
    let pens: Vec<i32> = math.atoms.iter().map(|atom| atom.x_tw.get()).collect();
    assert_eq!(pens, vec![718, 800, 942, 1024, 1166]);
}
