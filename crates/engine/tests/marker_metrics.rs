// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the marker-metrics law (task T28v, campaign DOCK-ADV,
//! I-08 amendment - ratifica differita alla revisione di serie).
//!
//! Law (measured black-box on the golden master, ATT2 p1 bullet
//! block, `TMP\t28\t28u\att2-baselines.txt` + `symbol-metrics.txt`):
//! the numbering marker is a real run on the line it leads, so its
//! face's metrics join the R-02 line metrics - the line's ascent and
//! descent are the max over the runs INCLUDING the marker. The ATT2
//! bullet `\uf0b7` (Symbol 9 pt: A=181.0, D=39.6 tw) makes every
//! mark line +12/+2 tw over the Arial text (boundaries 263/265 vs
//! our 251, cumulative +44 tw by the third bullet).
//!
//! The corpus decimal markers shape on the default face (the
//! pilcrow pattern): identical metrics, the merge is a no-op there.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The tall marker face: hhea 1000/-300 (the probe is 800/-200), so
/// at 11 pt A = 220 tw and D = 66 tw against the text's 176/44.
fn tall_face() -> FaceSpec {
    let mut face = FaceSpec {
        family: "TallMarker".to_string(),
        ..FaceSpec::probe()
    };
    face = face.with_glyph('\u{2022}', 400);
    face.hhea = (1000, -300, 0);
    face
}

/// The probe face plus the bullet glyph (the no-rPr level shapes
/// its marker on the default face - the pilcrow pattern).
fn probe_face() -> FaceSpec {
    FaceSpec::probe().with_glyph('\u{2022}', 400)
}

fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="5">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="•"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"<w:rPr><w:rFonts w:ascii="TallMarker" w:hAnsi="TallMarker"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="6">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="•"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="15"><w:abstractNumId w:val="5"/></w:num>"#,
            r#"<w:num w:numId="16"><w:abstractNumId w:val="6"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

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

fn bullet(num_id: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        num_id, text,
    )
}

fn compose(dir: &TempDir, body: String) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&probe_face()));
    dir.write("TallMarker.ttf", &ttf(&tall_face()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_styles(&styles())
                .with_numbering(&numbering()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn the_tall_marker_joins_the_first_line_metrics() {
    // Page-top anchor: text_top 720 + the MERGED ascent (the tall
    // marker's 220, not the text's 176) -> baseline 940.
    let dir = TempDir::new("marker-metrics-anchor");
    let composed = compose(&dir, bullet(15, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(
        line.baseline_tw.get(),
        940,
        "the marker run's ascent joins the line metrics"
    );
}

#[test]
fn the_tall_marker_deepens_the_bullet_boundary() {
    // Two tall-marker bullets: the boundary reads the departing
    // line's merged descent (66) and the arriving line's merged
    // ascent (220): 940 + 66 + 220 = 1226 (the ATT2 +44 tw shape).
    let dir = TempDir::new("marker-metrics-boundary");
    let composed = compose(&dir, bullet(15, "Alpha") + &bullet(15, "Beta"));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].baseline_tw.get(), 940);
    assert_eq!(
        lines[1].baseline_tw.get(),
        1226,
        "the boundary carries the merged metrics of both lines"
    );
}

#[test]
fn a_marker_on_the_default_face_changes_nothing() {
    // The pilcrow pattern (no level rPr): the marker shapes on the
    // probe face, identical metrics - the merge is a no-op (the
    // corpus decimal markers, the byte-identity witness).
    let dir = TempDir::new("marker-metrics-noop");
    let composed = compose(&dir, bullet(16, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(
        line.baseline_tw.get(),
        896,
        "identical marker metrics leave the line alone"
    );
}
