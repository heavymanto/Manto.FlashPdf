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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-LEADGAP (G3 campaign, law of `TMP\g3\diag-wrap\verbale.md` group 3):
//! the dot-leader fill of the right tab stop leaves a LAST-DOT-TO-POST
//! gap that LibreOffice keeps up to ~1.6 pt while the T25 round fill
//! closed it to ~0.1 pt - when the LO gap passes ~1 pt pdftotext emits
//! a space in the golden and not in ours, so every TOC line counts as
//! divergent in the righe channel (32 docs, 1-17 lines each).
//!
//! The refined law (black-box, ~2700 leader lines measured across ten
//! faces - Calibri/Carlito/Arial/Times/Cambria/Gill/Verdana/Tahoma/
//! Gentium/Castelar - probes `TMP\g3\leadgap\`; no LibreOffice source
//! read): LibreOffice fills the pen-to-post span with the leader at
//!
//! ```text
//! pitch = W_int + s        W_int = floor(natural '.' advance, per-mille)
//! s     = ceil(d - 0.578) - (d > 0.578 ? 1 : 0)
//! d     = (post_start - pen) * 1000 / (size * n) - W_int
//! ```
//!
//! The per-mille offset 0.578 (pinned to three decimals, the Calibri
//! 750-row sweep fits [0.577, 0.578)) makes the last-dot-to-post gap
//! per dot land in (0.578 - 1, 0.578 + 1] per-mille: a two-wide
//! plateau where the kern stays 0 (the dots keep the natural floored
//! pitch), compression below it (Calibri TOCs measure s = -1/-2) and
//! stretch above it (the G3 TOC fonts). The unified law reproduces:
//!
//! - L4-137 «1. Screening manual...2» (Times bold 12 pt, n = 110, gap
//!   pen-to-post 6658 tw): LO draws 251 pm dots (3.012 pt) leaving a
//!   31.6 tw (1.58 pt) gap; the T25 round fill drew 252 pm (0.26 tw
//!   short of the post);
//! - the L5-208 TOC rows in the plateau (Arial 11 pt shapes): LO keeps
//!   the natural pitch where round stretched one per-mille past it.
//!
//! T25 errata (this RED rewrites the stale pins, the T22c pattern):
//! the four fill assertions of `tab_stops.rs` pinned the round law
//! transposed from the Calibri sweep onto n = 5 boundary fixtures;
//! the measured law gives 252/252/253 pm there (the plateau keeps the
//! floored natural) and 400 pm on the second face. The count law
//! (delta-2 acceptance), the stop law and the anchors are untouched.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// Page width for the wide L4-137 replica (margins stay 720).
const PAGE_W: i32 = 10000;

const RPR12: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr>"#
);

const RPR11: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="ProbeFrac" w:hAnsi="ProbeFrac"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

fn text_run(rpr: &str, text: &str) -> String {
    format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn tab_run(rpr: &str) -> String {
    format!(r#"<w:r>{rpr}<w:tab/></w:r>"#)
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

/// The Times-like fixture face: '.' advances 250 units = 250.0 pm
/// (Times New Roman's exact dot advance), letters 500 units.
fn times_dot_face() -> FaceSpec {
    FaceSpec::probe().with_glyph('.', 250)
}

/// The fractional-pitch face of the T25 boundary fixtures ('.' 252
/// units = 252.0 pm, 55.44 tw at 11 pt).
fn frac_face() -> FaceSpec {
    let mut spec = FaceSpec::probe().with_glyph('.', 252);
    spec.family = "ProbeFrac".to_string();
    spec
}

/// 'aaaa' TAB 'bbbb' with a right/dot stop, on a page of `page_w` tw.
fn leader_line(
    dir: &TempDir,
    page_w: i32,
    pos: i32,
    rpr: &str,
    face_file: &str,
    face: FaceSpec,
) -> Vec<pdf_out::PlacedRun> {
    dir.write(face_file, &ttf(&face));
    let tabs = format!(r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="{pos}"/></w:tabs>"#);
    let body = format!(
        r#"<w:p><w:pPr>{tabs}</w:pPr>{}{}{}</w:p>"#,
        text_run(rpr, "aaaa"),
        tab_run(rpr),
        text_run(rpr, "bbbb")
    );
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    spec.page = (page_w, 16838);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(composed.document.pages.len(), 1);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "the fixture stays on one line");
    lines[0].runs.clone()
}

/// The leader-run gap to the post anchor, in twips: the post anchor
/// minus the leader end (pen + n * fill).
fn gap_tw(runs: &[pdf_out::PlacedRun]) -> f64 {
    let leader = &runs[1];
    let post = &runs[2];
    let width_pt: f64 = leader.glyphs.iter().map(|g| g.advance_pt).sum();
    // The text starts 2 tw right of the anchor of the post, the dots do not
    // (L-TABWALK, R-05): the gap is the one before those 2 tw.
    f64::from(post.x_tw.get() - 2) - (f64::from(leader.x_tw.get()) + width_pt * 20.0)
}

#[test]
fn leader_fill_leaves_the_lo_gap_on_the_toc_pitch() {
    // The L4-137 replica (verbale group 3): Times-bold-like 12 pt dots
    // (natural 250.0 pm), pre ink 480 tw (pen 1200), post 'bbbb' 480 tw,
    // stop at 8338 -> post anchor 7858, pen-to-post span W = 6658 tw ->
    // n = (6658 - 2) div 60 = 110 dots
    // (the same count LO draws). The law: x = 6658 * 50 / 1320 =
    // 252.197 pm, d = 2.197, u = 1.619 > 0 -> s = ceil(1.619) - 1 = 1 ->
    // pitch 251 pm (3.012 pt), leaving a 6658 - 110 * 60.24 = 31.6 tw
    // (1.58 pt) gap - LO's measured 1.59 pt gap with the SAME dot count
    // and the same final x. The T25 round fill drew 252 pm dots ending
    // 5.2 tw short of the post (the 0.13 pt gap of the diagnosis).
    let dir = TempDir::new("leadgap-toc");
    let runs = leader_line(&dir, PAGE_W, 7618, RPR12, "Probe.ttf", times_dot_face());
    assert_eq!(runs.len(), 3, "pre, leader and post are three runs");
    assert_eq!(runs[1].x_tw.get(), 1200, "the leader starts at the pen");
    assert_eq!(runs[1].glyphs.len(), 110, "the count law is unchanged");
    assert!(
        runs[1]
            .glyphs
            .iter()
            .all(|g| (g.advance_pt - 251.0 * 12.0 / 1000.0).abs() < 1e-9),
        "every dot advances the 251 per-mille LO pitch"
    );
    let gap = gap_tw(&runs);
    assert!(
        (gap - 31.6).abs() < 0.05,
        "the last dot keeps LO's 31.6 tw gap to the number (got {gap})"
    );
    assert!(
        (0.0..=32.0).contains(&gap),
        "the gap stays in LO's [0, 1.61] pt window"
    );
    assert_eq!(runs[2].x_tw.get(), 7860, "the post anchor is unchanged");
}

#[test]
fn leader_fill_compresses_below_the_plateau() {
    // The compression regime (the Calibri TOC shape): 11 pt ProbeFrac
    // dots, W = 2096 tw -> n = (2094) div 55 = 38 dots. The law:
    // x = 2096 * 50 / 418 = 250.72 pm, d = -1.28, u = -1.86 <= 0 ->
    // s = ceil(-1.86) = -1: the dots compress to 251 pm, ending 2.36 tw
    // PAST the post anchor - LibreOffice's measured Calibri behavior
    // (the sweep rows with s = -1/-2, which the T25 round law only
    // approximated: it drew 250 pm here, its round quantization).
    let dir = TempDir::new("leadgap-compress");
    let runs = leader_line(&dir, 5000, 2976, RPR11, "ProbeFrac.ttf", frac_face());
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].glyphs.len(), 38, "the count law is unchanged");
    assert!(
        runs[1]
            .glyphs
            .iter()
            .all(|g| (g.advance_pt - 251.0 * 11.0 / 1000.0).abs() < 1e-9),
        "the compression pitch is 251 per-mille (got {:?}, pen {:?}, post {:?}, n {})",
        runs[1].glyphs.first().map(|g| g.advance_pt),
        runs[1].x_tw.get(),
        runs[2].x_tw.get(),
        runs[1].glyphs.len()
    );
    let gap = gap_tw(&runs);
    assert!(
        (gap - -2.36).abs() < 0.05,
        "the compressed leader ends 2.36 tw past the post anchor (got {gap})"
    );
}

#[test]
fn leader_fill_keeps_the_natural_pitch_in_the_plateau() {
    // The L5-208 plateau replica: 11 pt ProbeFrac dots (natural 252 pm,
    // g = 55), W = 2116 tw -> n = (2114) div 55 = 38 dots. The law:
    // x = 2116 * 50 / 418 = 253.11 pm, d = 1.11, u = 0.53 in the
    // two-wide plateau -> s = 0: the dots keep the natural 252 pm pitch
    // (LO's measured behavior on the Arial TOC rows whose d lands in
    // (0.578, 1.578] - e.g. the L5-208 row at pen 210.50 draws /W dots
    // with no kern). The gap: 2116 - 38 * 254.24... 38 * 252 * 11 / 50
    // = 2106.72 -> 9.28 tw (0.46 pt), inside LO's [0, 1.61] pt window.
    // The T25 round fill stretched to 253 pm here (the +1 per-mille
    // error of its 18 pt sweep rows, now explained).
    let dir = TempDir::new("leadgap-plateau");
    let runs = leader_line(&dir, 5000, 2996, RPR11, "ProbeFrac.ttf", frac_face());
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].glyphs.len(), 38, "the count law is unchanged");
    assert!(
        runs[1]
            .glyphs
            .iter()
            .all(|g| (g.advance_pt - 252.0 * 11.0 / 1000.0).abs() < 1e-9),
        "the plateau keeps the natural 252 per-mille pitch"
    );
    let gap = gap_tw(&runs);
    assert!(
        (gap - 9.28).abs() < 0.05,
        "the plateau gap is 9.28 tw (got {gap})"
    );
    assert!(
        (0.0..=32.2).contains(&gap),
        "the gap stays in LO's [0, 1.61] pt window"
    );
}
