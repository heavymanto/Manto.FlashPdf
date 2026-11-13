// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 end-to-end tests of the run tracking and kerning (task T12e,
//! I-02/I-03/I-05 amendments ratified 13 Nov 2026): the resolved run
//! properties reach the shaper through `engine::compose` - a direct
//! or style-declared `w:rPr/w:spacing` tracks every glyph advance,
//! a `w:kern` with val > 0 switches the pair kerning on (K1:
//! boolean, val=0 and absent stay off), and the two add up (K5).
//!
//! The kern fixture is the "ProbeKerned" twin of the probe face:
//! same glyphs plus one legacy kern pair (A, V) = -80 font units
//! (the format rustybuzz honors, verified on the T12e scratch
//! probe). At 11 pt: letters 5.5 pt, space 2.75 pt, the pair value
//! 0.88 pt.
//!
//! RED stage: runtime. The parser/cascade/model do not carry the
//! properties yet, so every tracked or kerned expectation fails on
//! the natural advances.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf, write_probe_font};

const LETTER_PT: f64 = 5.5;
const SPACE_PT: f64 = 2.75;
const KERN_PAIR_PT: f64 = 0.88;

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

fn spec_with_body(body: &str) -> DocxSpec {
    DocxSpec::a4(&[]).with_extra_body(body)
}

#[test]
fn direct_spacing_tracks_every_glyph() {
    // w:spacing val=10 -> 0.5 pt per glyph, spaces included (T1/T2).
    let dir = TempDir::new("t12e-direct-spacing");
    write_probe_font(&dir);
    let advances = first_run_advances(
        &dir,
        &spec_with_body(&paragraph("Probe", r#"<w:spacing w:val="10"/>"#, "A B")),
    );
    assert_eq!(advances.len(), 3, "three glyphs: A, space, B");
    assert!(
        (advances[0] - (LETTER_PT + 0.5)).abs() < 1e-9,
        "A: {}",
        advances[0]
    );
    assert!(
        (advances[1] - (SPACE_PT + 0.5)).abs() < 1e-9,
        "space takes the tracking too: {}",
        advances[1]
    );
    assert!(
        (advances[2] - (LETTER_PT + 0.5)).abs() < 1e-9,
        "B: {}",
        advances[2]
    );
}

#[test]
fn direct_kern_switches_the_pair_on() {
    // K1: val=28 > 0 = on, the whole pair value on the left glyph.
    let dir = kerned_dir("t12e-direct-kern");
    let advances = first_run_advances(
        &dir,
        &spec_with_body(&paragraph("ProbeKerned", r#"<w:kern w:val="28"/>"#, "AV")),
    );
    assert_eq!(advances.len(), 2);
    assert!(
        (advances[0] - (LETTER_PT - KERN_PAIR_PT)).abs() < 1e-9,
        "A with the pair on: {}",
        advances[0]
    );
    assert!(
        (advances[1] - LETTER_PT).abs() < 1e-9,
        "V after the pair: {}",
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
    // arrive at the shaper (K5: kern + tracking add up).
    let dir = kerned_dir("t12e-style-cascade");
    let advances = first_run_advances(
        &dir,
        &spec_with_body(&titled_paragraph("AV")).with_styles(&title_styles()),
    );
    assert_eq!(advances.len(), 2);
    assert!(
        (advances[0] - (LETTER_PT - KERN_PAIR_PT + 0.5)).abs() < 1e-9,
        "A with the style kern + tracking: {}",
        advances[0]
    );
    assert!(
        (advances[1] - (LETTER_PT + 0.5)).abs() < 1e-9,
        "V with the style tracking: {}",
        advances[1]
    );
}
