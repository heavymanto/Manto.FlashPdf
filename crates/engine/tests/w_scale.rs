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

//! L1 end-to-end tests of the horizontal character scale (G3
//! campaign, law L-WSCALE, `TMP\g3\diag-wrap\verbale.md` legge 2):
//! the run property `w:w` (ST_TextScale, integer percent) scales
//! ONLY the horizontal glyph advances by N/100 - spaces included -
//! while ascent and descent stay untouched. We ignore the property
//! today, so every line with scaled runs measures wrong (L4-091,
//! `w:w=90` on 51 runs: "Name of court" ArialMT 12 pt - LibreOffice
//! renders it 67.8 pt wide = 75.3 x 0.9, we render the full 75.3;
//! the size LibreOffice reports is 12 x sqrt(0.9) = 11.4 pt, the
//! geometric mean of the sx=0.9/sy=1 text matrix). The W1 probe
//! (`w:w` 90 -> 50) scales linearly: 37.6 = 75.3 x 0.4995; W3
//! (150): 14.70 = 12 x sqrt(1.5); W2 (removed): 12.0 exact.
//!
//! Fixture arithmetic (the probe face): letters advance 5.5 pt and
//! the space 2.75 pt at 11 pt, so `w:w=50` must halve every advance
//! to 2.75 / 1.375 pt - the W1 law on clean numbers. The pitch pin:
//! two hard-broken lines of the same scaled runs keep the natural
//! baseline distance (R-02 reads the unscaled hhea).
//!
//! RED stage: runtime - `w:w` sits in the RPR_UNREPRESENTED list
//! today (skipped and counted, never a reason), so the advances
//! come out natural and the falsifying expectation fails.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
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

/// One paragraph with a single run: the probe face at 11 pt plus
/// `rpr_extra` (the `w:w` element under test).
fn paragraph(rpr_extra: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>{}</w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        rpr_extra, text
    )
}

/// One paragraph of three runs - "aa", a hard break, "bb" - every
/// run carrying `rpr_extra` (the scaled twin of the pitch pin).
fn broken_paragraph(rpr_extra: &str) -> String {
    format!(
        concat!(
            r#"<w:p>"#,
            r#"<w:r>{}{}<w:t xml:space="preserve">aa</w:t></w:r>"#,
            r#"<w:r>{}{}<w:br/></w:r>"#,
            r#"<w:r>{}{}<w:t xml:space="preserve">bb</w:t></w:r>"#,
            r#"</w:p>"#,
        ),
        RPR, rpr_extra, RPR, rpr_extra, RPR, rpr_extra
    )
}

/// Composes `body` (raw paragraph XML) on the A4 fixture page.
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

#[test]
fn fifty_percent_scale_halves_the_glyph_advances() {
    // The falsifier (the W1 probe on clean numbers): `w:w w:val="50"`
    // scales every horizontal advance by 50/100 - the letters of
    // "Name of court" drop from 5.5 to 2.75 pt and the spaces from
    // 2.75 to 1.375 pt, the L4-091 law (LO 67.8 = 75.3 x 0.9 at
    // w:w=90, linear at every probed value). Today the property is
    // skipped and every advance comes out natural.
    let dir = TempDir::new("l-wscale-50");
    write_probe_font(&dir);
    let text = "Name of court";
    let composed = compose_body(&dir, &paragraph(r#"<w:w w:val="50"/>"#, text));
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the scale is a modeled property, never a reason"
    );
    let advances: Vec<f64> = composed.document.pages[0].lines[0]
        .runs
        .first()
        .expect("the first line places a run")
        .glyphs
        .iter()
        .map(|glyph| glyph.advance_pt)
        .collect();
    assert_eq!(
        advances.len(),
        text.chars().count(),
        "one advance per character, the space included"
    );
    for (character, advance) in text.chars().zip(&advances) {
        let expected = if character == ' ' { 1.375 } else { 2.75 };
        assert!(
            (advance - expected).abs() < 1e-9,
            "{character}: {advance} (expected {expected})"
        );
    }
}

#[test]
fn horizontal_scale_leaves_the_line_pitch_alone() {
    // The pitch pin (the verbale's R-02 half): `w:w` scales ONLY the
    // horizontal advances - the line metrics read the unscaled hhea,
    // so the hard-broken second line keeps the natural baseline
    // distance (LibreOffice's line pitch is unchanged at w:w=90/50/
    // 150; only the reported size moves, 12 x sqrt(N/100)). The pin
    // compares the scaled document against its unscaled twin.
    let dir = TempDir::new("l-wscale-pitch");
    write_probe_font(&dir);
    let scaled = compose_body(&dir, &broken_paragraph(r#"<w:w w:val="50"/>"#));
    let natural = compose_body(&dir, &broken_paragraph(""));
    let baselines = |composed: &engine::Composed| -> Vec<i32> {
        composed.document.pages[0]
            .lines
            .iter()
            .map(|line| line.baseline_tw.get())
            .collect()
    };
    assert_eq!(
        baselines(&scaled).len(),
        2,
        "the hard break makes two lines"
    );
    assert_eq!(
        baselines(&scaled),
        baselines(&natural),
        "the scale never touches the vertical metrics (R-02 reads the unscaled hhea)"
    );
}

#[test]
fn the_scale_rides_the_average_width_in_twips() {
    // L-WAVG (R-24): at 11.5 pt the probe's average width is 115 tw;
    // half of it is 57 whole twips, over the exact width.
    let dir = TempDir::new("l-wavg");
    write_probe_font(&dir);
    let size = r#"<w:sz w:val="23"/>"#;
    let width = |extra: &str| -> f64 {
        let composed = compose_body(&dir, &paragraph(&format!("{size}{extra}"), "Name of court"));
        let run = &composed.document.pages[0].lines[0].runs[0];
        run.glyphs.iter().map(|glyph| glyph.advance_pt).sum()
    };
    let factor = width(r#"<w:w w:val="50"/>"#) / width("");
    assert!((factor - 57.0 / 115.0).abs() < 1e-9, "{factor}");
}

#[test]
fn the_tracking_stays_out_of_the_scale() {
    // L-WTRACK (R-24, `sonda223.py`): 1 pt of `w:spacing` adds 1 pt per
    // glyph at any `w:w`, on the glyphs and on the run after them.
    let dir = TempDir::new("l-wtrack");
    write_probe_font(&dir);
    let scaled = r#"<w:spacing w:val="20"/><w:w w:val="50"/>"#;
    let body = paragraph(scaled, "aaaa").replace(
        "</w:p>",
        r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/></w:rPr><w:t>b</w:t></w:r></w:p>"#,
    );
    let composed = compose_body(&dir, &body);
    let runs = &composed.document.pages[0].lines[0].runs;
    for glyph in &runs[0].glyphs {
        assert!(
            (glyph.advance_pt - 3.75).abs() < 0.02,
            "{}",
            glyph.advance_pt
        );
    }
    assert_eq!(runs[1].x_tw.get() - runs[0].x_tw.get(), 4 * 75);
}

#[test]
fn a_justified_scaled_line_reaches_the_margin() {
    // L-WTRACK: the justified stretch is made of real twips, after the
    // scale: every full line ends where the unscaled ones do.
    let dir = TempDir::new("l-wjustify");
    write_probe_font(&dir);
    let end = |extra: &str| -> f64 {
        let text = ["parola"; 60].join(" ");
        let body = paragraph(extra, &text).replacen(
            "<w:p>",
            r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
            1,
        );
        let composed = compose_body(&dir, &body);
        let lines = &composed.document.pages[0].lines;
        assert!(lines.len() > 1);
        let run = lines[0].runs.last().expect("a full line places a run");
        run.x_tw.to_points() + run.glyphs.iter().map(|glyph| glyph.advance_pt).sum::<f64>()
    };
    let natural = end("");
    for percent in [80, 120] {
        let scaled = end(&format!(r#"<w:w w:val="{percent}"/>"#));
        assert!(
            (scaled - natural).abs() < 0.5,
            "{percent}: {scaled} {natural}"
        );
    }
}

#[test]
fn the_glyphs_stretch_over_the_even_average_width() {
    // L-WSTRETCH (R-24, 490 cases of `sonda225.py`): at 11.5 pt the
    // probe's average width is 115 tw, its even twin 116.
    let dir = TempDir::new("l-wstretch");
    write_probe_font(&dir);
    let stretch = |extra: &str| -> Vec<f64> {
        let body = paragraph(&format!(r#"<w:sz w:val="23"/>{extra}"#), "aa");
        let composed = compose_body(&dir, &body);
        let runs = &composed.document.pages[0].lines[0].runs;
        runs.iter().map(|run| run.text_scale).collect()
    };
    assert_eq!(stretch(""), [1.0]);
    assert_eq!(stretch(r#"<w:w w:val="50"/>"#), [57.0 / 116.0]);
}
