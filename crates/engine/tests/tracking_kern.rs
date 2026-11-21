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

//! L1 end-to-end tests of the run tracking and kerning (task T12e,
//! I-02/I-03/I-05 amendments ratified 13 Nov 2026; regenerated at
//! T22g on the LO emission law, fixture-corrected at T22g fix3):
//! the resolved run properties reach the shaper and the placement
//! law through `engine::compose` - a direct or style-declared
//! `w:rPr/w:spacing` shifts the integer pen of every glyph (the
//! space included) and the fix3 tracked emission puts the
//! adjustment on every glyph too (ENG-8/ENG-15: `D = W + r - 1`
//! when `r >= 1`), and a `w:kern` with val > 0 switches the
//! pair kerning on (K1: boolean, val=0 and absent stay off).
//!
//! The kern fixture is the "ProbeKerned" twin of the probe face:
//! same glyphs plus one legacy kern pair (A, V) = -80 font units
//! (the format rustybuzz honors, verified on the T12e scratch
//! probe). At 11 pt: letters 5.5 pt, space 2.75 pt, the pair value
//! 0.88 pt. T22g: the emission consumes the RAW shaper positions,
//! where the pair sits split half and half (A and V both advance
//! 460 units) - the classic whole-value fold stays in the shaper
//! advance only (declared lacuna: split vs classic differ by less
//! than 1 per mille).
//!
//! RED stage: runtime. The parser/cascade/model do not carry the
//! properties yet, so every tracked or kerned expectation fails on
//! the natural advances.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf, write_probe_font};

const LETTER_PT: f64 = 5.5;

/// A fixture directory with the plain probe font and its kerned
/// twin "ProbeKerned" (pair (A, V) = -80 font units).
fn kerned_dir(tag: &str) -> TempDir {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let kerned = FaceSpec {
        family: "ProbeKerned".to_string(),
        ..FaceSpec::probe()
    }
    .with_kern_pair('A', 'V', -80);
    dir.write("ProbeKerned.ttf", &ttf(&kerned));
    dir
}

/// One paragraph with the given rPr inner XML and text.
fn paragraph(family: &str, rpr_extra: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}"/><w:sz w:val="22"/><w:szCs w:val="22"/>{rpr_extra}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

/// One paragraph of two runs on the same face: the first carries
/// `rpr_extra`, the second is plain - the rPr split keeps them
/// separate runs through the walk.
fn two_run_paragraph(family: &str, rpr_extra: &str, first: &str, second: &str) -> String {
    format!(
        concat!(
            r#"<w:p>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>{rpr_extra}</w:rPr>"#,
            r#"<w:t xml:space="preserve">{first}</w:t></w:r>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{second}</w:t></w:r>"#,
            r#"</w:p>"#,
        ),
        family = family,
        rpr_extra = rpr_extra,
        first = first,
        second = second,
    )
}

/// One paragraph styled `Title`, run without direct rPr.
fn titled_paragraph(text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

/// The Title style of the cascade fixture: the corpus shape (kern
/// 28 + tracking 5), here in twentieths that make the arithmetic
/// clean - kern 28 = on, spacing 10 = 0.5 pt - on the kerned twin
/// face.
fn title_styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Title">"#,
            r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:rPr><w:rFonts w:ascii="ProbeKerned" w:hAnsi="ProbeKerned"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"<w:spacing w:val="10"/><w:kern w:val="28"/></w:rPr>"#,
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The advances of the first line's first run, composing `spec`.
fn first_run_advances(dir: &TempDir, spec: &DocxSpec) -> Vec<f64> {
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let options = EngineOptions {
        fonts: font_config(dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    page.lines[0].runs[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.advance_pt)
        .collect()
}

/// The placed runs of the first line: each run's origin and glyph
/// advances, composing `spec`.
fn first_line_runs(dir: &TempDir, spec: &DocxSpec) -> Vec<(i32, Vec<f64>)> {
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let options = EngineOptions {
        fonts: font_config(dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0].lines[0]
        .runs
        .iter()
        .map(|run| {
            (
                run.x_tw.get(),
                run.glyphs.iter().map(|glyph| glyph.advance_pt).collect(),
            )
        })
        .collect()
}

fn spec_with_body(body: &str) -> DocxSpec {
    DocxSpec::a4(&[]).with_extra_body(body)
}

#[test]
fn direct_spacing_tracks_every_glyph() {
    // w:spacing val=10 -> 10 tw on the pen of every glyph, the
    // space included (T1/T2). T22g fix3: the tracked emission puts
    // the adjustment on every glyph (ENG-8) - contrib = 120 tw,
    // x = 50*120/11 - 500 = 45.45 -> adj 44 -> D = 544 (letters)
    // and D = 294 (space). The walk is unchanged: "A B" walks
    // 120 + 65 + 120 = 305 tw (natural 275 plus 3 x 10 tracking),
    // so the plain run after it telescopes to 722 + 305 = 1027.
    let dir = TempDir::new("t12e-direct-spacing");
    write_probe_font(&dir);
    let runs = first_line_runs(
        &dir,
        &spec_with_body(&two_run_paragraph(
            "Probe",
            r#"<w:spacing w:val="10"/>"#,
            "A B",
            "C",
        )),
    );
    assert_eq!(runs.len(), 2, "the rPr split keeps two runs");
    assert_eq!(runs[0].1.len(), 3, "three glyphs: A, space, B");
    assert!((runs[0].1[0] - 5.984).abs() < 1e-9, "A: {}", runs[0].1[0]);
    assert!(
        (runs[0].1[1] - 3.234).abs() < 1e-9,
        "space takes the tracking on the pen and in the emission: {}",
        runs[0].1[1]
    );
    assert!((runs[0].1[2] - 5.984).abs() < 1e-9, "B: {}", runs[0].1[2]);
    assert_eq!(
        runs[1].0, 1027,
        "the pen carries the tracking of every glyph, the space included"
    );
}

#[test]
fn direct_kern_switches_the_pair_on() {
    // K1: val=28 > 0 = on. T22g: the emission consumes the RAW
    // shaper positions, where the legacy pair sits split half and
    // half - A and V both advance 460 units, the pen walks 101.2 tw
    // per glyph and the per-mille law emits D = 459 twice (the
    // classic whole-value fold stays in the shaper advance; the
    // split-vs-classic difference is the declared T22g lacuna).
    let dir = kerned_dir("t12e-direct-kern");
    let advances = first_run_advances(
        &dir,
        &spec_with_body(&paragraph("ProbeKerned", r#"<w:kern w:val="28"/>"#, "AV")),
    );
    assert_eq!(advances.len(), 2);
    assert!(
        (advances[0] - 5.049).abs() < 1e-9,
        "A with the pair on: {}",
        advances[0]
    );
    assert!(
        (advances[1] - 5.049).abs() < 1e-9,
        "V with the pair on: {}",
        advances[1]
    );
}

#[test]
fn explicit_kern_zero_switches_the_pair_off() {
    // K1: val=0 is a value, not an absence - kerning off.
    let dir = kerned_dir("t12e-kern-zero");
    let advances = first_run_advances(
        &dir,
        &spec_with_body(&paragraph("ProbeKerned", r#"<w:kern w:val="0"/>"#, "AV")),
    );
    assert_eq!(advances.len(), 2);
    assert!(
        (advances[0] - LETTER_PT).abs() < 1e-9,
        "A with kern off: {}",
        advances[0]
    );
    assert!(
        (advances[1] - LETTER_PT).abs() < 1e-9,
        "V with kern off: {}",
        advances[1]
    );
}

#[test]
fn absent_kern_stays_off() {
    // The T10 policy where the run does not ask for kerning.
    let dir = kerned_dir("t12e-kern-absent");
    let advances = first_run_advances(&dir, &spec_with_body(&paragraph("ProbeKerned", "", "AV")));
    assert_eq!(advances.len(), 2);
    assert!(
        (advances[0] - LETTER_PT).abs() < 1e-9,
        "A without w:kern: {}",
        advances[0]
    );
    assert!(
        (advances[1] - LETTER_PT).abs() < 1e-9,
        "V without w:kern: {}",
        advances[1]
    );
}

#[test]
fn style_declared_tracking_and_kern_reach_the_shaper() {
    // The corpus shape end to end: the Title style declares both,
    // the run carries no direct rPr - the resolved properties must
    // reach the placement (K5: the kern split and the tracking add
    // on the pen). T22g fix3: raw 460 units plus 10 tw of tracking
    // = 111.2 tw of contrib per glyph, x = 50*111/11 - 460 = 44.55
    // -> adj 44 -> D = 504 -> 5.544 pt each (the emission carries
    // the tracking, ENG-15).
    let dir = kerned_dir("t12e-style-cascade");
    let advances = first_run_advances(
        &dir,
        &spec_with_body(&titled_paragraph("AV")).with_styles(&title_styles()),
    );
    assert_eq!(advances.len(), 2);
    assert!(
        (advances[0] - 5.544).abs() < 1e-9,
        "A with the style kern + tracking: {}",
        advances[0]
    );
    assert!(
        (advances[1] - 5.544).abs() < 1e-9,
        "V with the style kern + tracking: {}",
        advances[1]
    );
}
