// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not,
// see <https://www.gnu.org/licenses/>.

//! L1 end-to-end tests of the complex-script size laws (G3 series
//! SCRIPT-COMPLESSI, law L-SIZCS, `TMP\g3\wt-scriptcomp\verbale.md`
//! §2.3b + the implementation probes `TMP\g3\wt-scriptcomp-impl\`):
//! the CTL text of a run (Arabic, Hebrew, Thai, Devanagari...) shapes
//! at `w:szCs` and bolds/italicizes at `w:bCs`/`w:iCs` - NOT at
//! `w:sz`/`w:b`/`w:i`. The Latin text of the SAME run keeps the
//! plain properties: the run splits into script segments, the
//! whitespace attaching to the preceding strong segment (the LO
//! probe `lo-ctl3` case 01: 'شكوى (IAA) اختبار' at sz=36/szCs=28
//! renders the Arabic and BOTH its spaces at 14 pt and '(IAA) ' at
//! 18 pt - the neutral attaches to the previous strong class, the
//! ASCII punctuation is Latin).
//!
//! The L5-174 title carries `w:sz="340"` (170 pt) with
//! `w:szCs="96"` (48 pt): LibreOffice renders 48 pt (one line,
//! 355.7 pt wide) while we render 170 pt (two lines, the 8-vs-7
//! page drift of the whole document).
//!
//! RED stage: runtime - `w:szCs`/`w:bCs`/`w:iCs` sit in the
//! RPR_UNREPRESENTED list today (skipped and counted, never a
//! reason), so the CTL text comes out at `w:sz` and plain.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The CTL characters of the fixture (Arabic): advance 500 units at
/// the regular face, 600 at the bold one, so every law observes the
/// chosen face and size through the glyph advances.
const ARABIC: [char; 3] = ['ش', 'ك', 'ا'];

/// The probe regular face: Latin letters and punctuation at 500
/// units, the space at 250, the Arabic probes at 500.
fn probe_face() -> FaceSpec {
    let mut spec = FaceSpec::probe();
    for c in ARABIC {
        spec = spec.with_glyph(c, 500);
    }
    spec.with_glyph('(', 500).with_glyph(')', 500)
}

/// The probe bold face: the Arabic probes and the parens at 600
/// units, the letters at 550 (the advance is the observable of the
/// face the segment selected - a Latin bold at 9.9 pt is distinct
/// from the regular 9.0).
fn probe_bold_face() -> FaceSpec {
    let mut spec = FaceSpec {
        family: "Probe".to_string(),
        subfamily: "Bold".to_string(),
        ..FaceSpec::probe()
    };
    for c in ARABIC {
        spec = spec.with_glyph(c, 600);
    }
    spec.with_glyph('(', 600)
        .with_glyph(')', 600)
        .with_glyph('a', 550)
}

fn write_faces(dir: &TempDir) {
    dir.write("Probe.ttf", &ttf(&probe_face()));
    dir.write("ProbeBold.ttf", &ttf(&probe_bold_face()));
}

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            // No `w:szCs` in the defaults: the pin below exercises
            // the run-`w:sz` fallback of the CTL size law.
            r#"<w:sz w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One paragraph with a single run at `w:sz`/`w:szCs` (half points)
/// plus the extra rPr elements under test.
fn paragraph(rpr_extra: &str, sz: u32, sz_cs: u32, text: &str) -> String {
    let sz_cs = if sz_cs == 0 {
        String::new()
    } else {
        format!(r#"<w:szCs w:val="{}"/>"#, sz_cs)
    };
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe" w:cs="Probe"/>"#,
            r#"<w:sz w:val="{}"/>{}{}</w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        sz, sz_cs, rpr_extra, text
    )
}

fn compose_body(dir: &TempDir, body: &str) -> engine::Composed {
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

/// The glyph advances of the first line, flattened across the runs
/// (the split law observes itself through the sequence).
fn advances(composed: &engine::Composed) -> Vec<f64> {
    composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| line.runs.iter())
        .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.advance_pt))
        .collect()
}

#[test]
fn ctl_run_shapes_at_szcs() {
    // The falsifier (the L5-174 title on clean numbers): sz=36/szCs=28
    // - the Arabic text shapes at 14 pt (500 units -> 7.0 pt per
    // glyph), never at the 18 pt of `w:sz`. Today szCs is skipped and
    // every advance comes out 9.0.
    let dir = TempDir::new("l-sizcs-ctl");
    write_faces(&dir);
    let composed = compose_body(&dir, &paragraph("", 36, 28, "شكا"));
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the complex-script size is a modeled property, never a reason"
    );
    assert_eq!(advances(&composed), vec![7.0, 7.0, 7.0]);
}

#[test]
fn szcs_missing_falls_back_to_sz() {
    // The pin: without `w:szCs` the CTL text keeps `w:sz` (the
    // L5-180 document - sz==szCs everywhere - must not move).
    let dir = TempDir::new("l-sizcs-fallback");
    write_faces(&dir);
    let composed = compose_body(&dir, &paragraph("", 36, 0, "شكا"));
    assert_eq!(advances(&composed), vec![9.0, 9.0, 9.0]);
}

#[test]
fn latin_segment_keeps_sz_in_a_mixed_run() {
    // The split law (`lo-ctl3` case 01): 'a' is Latin - 18 pt, 9.0 -
    // while the Arabic of the SAME run takes szCs - 14 pt, 7.0.
    let dir = TempDir::new("l-sizcs-mixed");
    write_faces(&dir);
    let composed = compose_body(&dir, &paragraph("", 36, 28, "aش"));
    assert_eq!(advances(&composed), vec![9.0, 7.0]);
}

#[test]
fn space_joins_the_previous_ctl_segment() {
    // The neutral rule (the measured probe): the whitespace between
    // two Arabic words belongs to the CTL segment - 250 units at
    // 14 pt = 3.5, never the 4.5 of the 18 pt Latin size.
    let dir = TempDir::new("l-sizcs-space");
    write_faces(&dir);
    let composed = compose_body(&dir, &paragraph("", 36, 28, "ش ا"));
    assert_eq!(advances(&composed), vec![7.0, 3.5, 7.0]);
}

#[test]
fn latin_punctuation_stays_latin() {
    // The measured probe: the parens of '(IAA)' are LATIN class even
    // inside an Arabic run - 18 pt (9.0) at sz, while the Arabic
    // either side takes szCs.
    let dir = TempDir::new("l-sizcs-punct");
    write_faces(&dir);
    let composed = compose_body(&dir, &paragraph("", 36, 28, "ش(ا"));
    assert_eq!(advances(&composed), vec![7.0, 9.0, 7.0]);
}

#[test]
fn bcs_bolds_the_ctl_segment_only() {
    // The measured matrix (`lo-ctl` case 04): `w:b` alone never bolds
    // the CTL text, `w:bCs` does - and only the CTL segment of a
    // mixed run. 'a' stays regular at 18 pt (9.0), the Arabic takes
    // the bold face at szCs (600 units at 14 pt = 8.4).
    let dir = TempDir::new("l-sizcs-bcs");
    write_faces(&dir);
    let composed = compose_body(&dir, &paragraph("<w:bCs/>", 36, 28, "aش"));
    assert_eq!(advances(&composed), vec![9.0, 8.4]);
}

#[test]
fn b_alone_keeps_the_ctl_segment_plain() {
    // The pin of the matrix case 04: `w:b` without `w:bCs` leaves the
    // CTL text regular - the Arabic keeps the 500-unit face at szCs
    // (7.0) even though the Latin 'a' takes the bold one (550 units
    // at 18 pt = 9.9).
    let dir = TempDir::new("l-sizcs-b-only");
    write_faces(&dir);
    let composed = compose_body(&dir, &paragraph("<w:b/>", 36, 28, "aش"));
    assert_eq!(advances(&composed), vec![9.9, 7.0]);
}
