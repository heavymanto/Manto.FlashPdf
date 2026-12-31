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

//! L1 tests of the right tab stop with a dot leader (task T18c,
//! campaign «50 uguali», cause C3 of the T18 passo-0 diagnosis - the
//! signature lines of the letters and the price lists). The law
//! (black-box evidence in `TMP\t18\t18c\passo0\`, verbale
//! `verbale-passo0.md`; no LibreOffice source read):
//!
//! - the stop x is the LEFT PAGE MARGIN of the paragraph's own
//!   section plus `w:pos` - a paragraph indent does NOT shift it
//!   (probe-indent p1) and a mid-document section break switches to
//!   the new margin (leg-08 carries two sections; controlled replica
//!   in probe-indent);
//! - the post text is right-aligned with its right edge at the stop;
//! - the leader is a run of real '.' glyphs in the TAB RUN's
//!   resolved font (probe-tabs p2: a Cambria 14 bold tab run draws
//!   Cambria 14 bold dots), drawn from the pen (the pre-text ink
//!   end, trailing space included) forward. Two T25 laws govern it
//!   (probe-leader-grid / probe-leader-signs): the COUNT
//!   `n = (W - 2) div g` with g the natural pitch floored to whole
//!   twips, and the FILL pitch - every dot advances an integer
//!   per-mille of the run size, `pitch = W_int + s` with
//!   `W_int = floor(natural '.' advance in per-mille)`,
//!   `s = ceil(d - 0.578) - (d > 0.578)` and
//!   `d = W * 1000 / (size * n) - W_int` (L-LEADGAP, G3: the
//!   per-mille offset leaves LibreOffice's last-dot-to-post gap of
//!   up to ~1.6 pt - a two-per-mille plateau keeps the floored
//!   natural pitch, compression below it, stretch above; the T25
//!   round fill closed the gap to ~0.1 pt and diverged every TOC
//!   line in the pdftotext channel);
//! - when the pen passes post_start the tab degenerates to a ZERO
//!   advance: no leader, the post text flows glued right after the
//!   pre ink and may overflow past the stop (probe-wrap ladder);
//! - a wrapped pre places the leader and the post on its LAST line,
//!   the post still right-aligned at the stop (probe-wrap y=87);
//! - each tab of a paragraph right-aligns at the next stop to the
//!   right of the pen (probe-tabs p6: two stops).
//!
//! Declared lacunae (zero instances in corpus and campaign, census
//! `census-tabs.txt` / `census-tab-ind.txt`): default stops without
//! `w:tabs`, stops of a style, non-right alignments (control test
//! below keeps the T10 space mirror), leaders other than dots,
//! hanging-indent implicit stop, `w:jc` other than left on a tab
//! paragraph, tabs inside table cells, a post text that would itself
//! wrap, an empty pre (a tab at line start).
//!
//! Fixture arithmetic (same as the T18a/T18b suites): page width
//! 5000 tw, margins 720 -> the column is 3560 tw = 178.0 pt at
//! x 720. The probe face advances 5.5 pt per letter and 2.75 pt per
//! space and per '.' at 11 pt, so 'aaaa' and 'bbbb' measure 22.0 pt
//! (440 tw). A right/dot stop at `w:pos="3000"` sits 150 pt from the
//! margin: stop x 3720, post_start 128.0 pt, pen 22.0 pt ->
//! floor(106 / 2.75) = 38 dots. The second fixture face "ProbeDot"
//! advances '.' 4.4 pt -> floor(106 / 4.4) = 24 dots.
//!
//! The T25 boundary faces "ProbeFrac" ('.' 2.772 pt = 55.44 tw ->
//! g 55) and "ProbeFrac2" ('.' 3.19 pt = 63.8 tw -> g 63) exist
//! because a whole-twip pitch cannot discriminate the leader stop
//! law's margin: with W = pos - 880 tw, a stop at pos 1157 gives
//! W = 277 = 5*55 + 2, where LibreOffice draws the fifth dot and a
//! float floor against the exact pitch drops it.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// Page width chosen for small arithmetic (margins stay 720).
const PAGE_W: i32 = 5000;

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// Run properties pointing at the second fixture face.
const RPR_DOT: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="ProbeDot" w:hAnsi="ProbeDot"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// One right/dot stop at 3000 tw (the corpus shape: com/leg 6912,
/// mkt 8352, tec 8640 are the same law at other positions).
const TABS_3000: &str = r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="3000"/></w:tabs>"#;

/// One LEFT stop at 3000 tw (T28x-e, the letters' Oggetto shape:
/// `w:tab w:val="left" w:pos="1080"` with a hanging indent - the
/// census finds tab-runs with left stops on 014036635 only).
const TABS_LEFT_3000: &str = r#"<w:tabs><w:tab w:val="left" w:pos="3000"/></w:tabs>"#;

/// `n` six-letter words separated by single spaces (33k + 2.75(k-1)
/// pt: 5 words = 176.0, 6 = 211.75 - only five fit the 178 pt
/// column).
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

fn text_run(rpr: &str, text: &str) -> String {
    format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn tab_run(rpr: &str) -> String {
    format!(r#"<w:r>{rpr}<w:tab/></w:r>"#)
}

fn para(ppr: &str, runs: &str) -> String {
    format!(r#"<w:p><w:pPr>{ppr}</w:pPr>{runs}</w:p>"#)
}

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

/// The probe face with the leader glyph mapped (letters 5.5 pt, '.'
/// and space 2.75 pt at 11 pt).
fn probe_face() -> FaceSpec {
    FaceSpec::probe().with_glyph('.', 250)
}

/// The second fixture face: same metrics, '.' advancing 4.4 pt.
fn dot_face() -> FaceSpec {
    let mut spec = FaceSpec::probe().with_glyph('.', 400);
    spec.family = "ProbeDot".to_string();
    spec
}

/// Run properties pointing at the T25 fractional-pitch face.
const RPR_FRAC: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="ProbeFrac" w:hAnsi="ProbeFrac"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// Run properties pointing at the second T25 fractional face.
const RPR_FRAC2: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="ProbeFrac2" w:hAnsi="ProbeFrac2"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The T25 fractional-pitch face: '.' advances 252 units = 2.772 pt =
/// 55.44 tw at 11 pt, so the floored pitch g = 55 while the float
/// pitch stays 55.44 - the boundary cases of the stop law only
/// discriminate with a pitch that is not a whole number of twips.
fn frac_face() -> FaceSpec {
    let mut spec = FaceSpec::probe().with_glyph('.', 252);
    spec.family = "ProbeFrac".to_string();
    spec
}

/// The second T25 fractional face: '.' advances 290 units = 3.19 pt =
/// 63.8 tw -> g = 63 (a rounded pitch would give 64: this face pins
/// the floor).
fn frac2_face() -> FaceSpec {
    let mut spec = FaceSpec::probe().with_glyph('.', 290);
    spec.family = "ProbeFrac2".to_string();
    spec
}

/// Composes `body` (raw paragraph XML) on the narrow fixture page.
/// `extra_fonts` are written next to the probe face (the leader-face
/// law needs a second family).
fn compose(dir: &TempDir, body: &str, extra_fonts: &[(&str, FaceSpec)]) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&probe_face()));
    for (name, spec) in extra_fonts {
        dir.write(name, &ttf(spec));
    }
    let mut spec = DocxSpec::a4(&[])
        .with_half_inch_tabs()
        .with_extra_body(body)
        .with_styles(&styles());
    spec.page = (PAGE_W, 16838);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// Sum of the glyph advances of a placed run, in pt.
fn advance_sum(run: &pdf_out::PlacedRun) -> f64 {
    run.glyphs.iter().map(|glyph| glyph.advance_pt).sum()
}

/// The plain fixture: 'aaaa' TAB 'bbbb' with a right/dot stop at
/// 3000. Returns the placed runs of its single line.
fn plain_line(dir: &TempDir, ppr: &str, tab_rpr: &str) -> Vec<pdf_out::PlacedRun> {
    let body = para(
        ppr,
        &format!(
            "{}{}{}",
            text_run(RPR, "aaaa"),
            tab_run(tab_rpr),
            text_run(RPR, "bbbb")
        ),
    );
    let composed = compose(dir, &body, &[]);
    assert_eq!(composed.document.pages.len(), 1);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "the plain fixture stays on one line");
    lines[0].runs.clone()
}

#[test]
fn left_tab_places_post_at_the_stop() {
    // T28x-e (the letters' Oggetto shape, 014036635): a LEFT stop
    // advances the pen to the stop - the post BEGINS there, measured
    // from the text margin like the right stops. The pre ink is
    // 22 pt (pen at 720 + 440 = 1160), the stop sits at 720 + 3000 =
    // 3720: the post starts at 3720 with no leader ink (the letters'
    // tab declares none).
    let dir = TempDir::new("tab-left");
    let runs = plain_line(&dir, TABS_LEFT_3000, RPR);
    assert_eq!(runs.len(), 2, "pre and post, no leader");
    assert_eq!(runs[0].x_tw.get(), 722, "the pre text starts at the column");
    assert_eq!(runs[0].glyphs.len(), 4);
    assert_eq!(
        runs[1].x_tw.get(),
        3722,
        "the post begins at the stop (measured from the text margin)"
    );
    assert_eq!(runs[1].glyphs.len(), 4);
    assert!(
        (runs[1].x_tw.get() as f64 + advance_sum(&runs[1]) * 20.0) as i32 > 3720,
        "the post extends right from the stop"
    );
}

#[test]
fn right_dot_tab_places_post_at_the_stop() {
    // The core law: pre ink 22 pt from the column, 38 leader dots at
    // 2.75 pt from the pen, post right-aligned with its right edge
    // at the stop (720 + 3000 = 3720: x 3280 + 440 of ink).
    let dir = TempDir::new("tab-core");
    let runs = plain_line(&dir, TABS_3000, RPR);
    assert_eq!(runs.len(), 3, "pre, leader and post are three runs");
    assert_eq!(runs[0].x_tw.get(), 722, "the pre text starts at the column");
    assert_eq!(runs[0].glyphs.len(), 4);
    assert_eq!(
        runs[1].x_tw.get(),
        1160,
        "the leader starts at the pen (720 + 440)"
    );
    assert_eq!(runs[1].glyphs.len(), 38, "floor((128 - 22) / 2.75) dots");
    assert!(
        runs[1]
            .glyphs
            .iter()
            .all(|g| (g.advance_pt - 253.0 * 11.0 / 1000.0).abs() < 1e-9),
        "the dots fill the span: x = 2120 * 50 / (11 * 38) = 253.59, d = 3.59 -> s = 2 -> 253 per-mille"
    );
    assert_eq!(runs[2].x_tw.get(), 3282, "the post starts at stop - width");
    assert_eq!(runs[2].glyphs.len(), 4);
    assert_eq!(
        (runs[2].x_tw.get() as f64 + advance_sum(&runs[2]) * 20.0) as i32,
        3722,
        "the post right edge sits at the stop"
    );
}

#[test]
fn stop_origin_is_the_margin_not_the_indent() {
    // A left indent moves the thread box (x 1287) but NOT the stop:
    // the post still right-aligns at 3720. post_start becomes
    // 121.65 - 22 = 99.65 pt from the box -> 28 dots.
    let dir = TempDir::new("tab-indent");
    let runs = plain_line(&dir, &format!(r#"{TABS_3000}<w:ind w:left="567"/>"#), RPR);
    assert_eq!(runs.len(), 3);
    assert_eq!(
        runs[0].x_tw.get(),
        1289,
        "the pre text starts at the indent"
    );
    assert_eq!(runs[1].x_tw.get(), 1727, "the leader starts at the pen");
    assert_eq!(runs[1].glyphs.len(), 28, "floor((99.65 - 22) / 2.75) dots");
    assert_eq!(
        runs[2].x_tw.get(),
        3282,
        "the stop stays at the margin: 720 + 3000 - 440"
    );
}

#[test]
fn each_section_stops_at_its_own_margin() {
    // The leg-08 shape: a mid-document section break (nextPage) and
    // a tab paragraph on each side. Section 1 carries pgMar left
    // 1000 -> its stop is 4000; section 2 (the final sectPr, 720)
    // -> 3720.
    let dir = TempDir::new("tab-sections");
    let sect1 = concat!(
        r#"<w:sectPr><w:pgSz w:w="5000" w:h="16838"/>"#,
        r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="1000" "#,
        r#"w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#
    );
    let runs_a = format!(
        "{}{}{}",
        text_run(RPR, "aaaa"),
        tab_run(RPR),
        text_run(RPR, "bbbb")
    );
    let runs_b = runs_a.clone();
    let body = format!(
        "{}{}",
        para(&format!("{TABS_3000}{sect1}"), &runs_a),
        para(TABS_3000, &runs_b),
    );
    let composed = compose(&dir, &body, &[]);
    assert_eq!(
        composed.document.pages.len(),
        2,
        "the section break opens the next page (nextPage default)"
    );
    let first = &composed.document.pages[0].lines[0].runs;
    assert_eq!(
        first[0].x_tw.get(),
        1002,
        "section 1 body starts at its margin"
    );
    assert_eq!(
        first[2].x_tw.get(),
        3562,
        "section 1 stop: 1000 + 3000 - 440"
    );
    let second = &composed.document.pages[1].lines[0].runs;
    assert_eq!(
        second[0].x_tw.get(),
        722,
        "section 2 body starts at its margin"
    );
    assert_eq!(
        second[2].x_tw.get(),
        3282,
        "section 2 stop: 720 + 3000 - 440"
    );
}

#[test]
fn leader_pitch_follows_the_tab_run_face() {
    // The tab run carries the second fixture face: the leader dots
    // advance its '.' (4.4 pt), so the count drops to
    // floor(106 / 4.4) = 24.
    let dir = TempDir::new("tab-face");
    let body = para(
        TABS_3000,
        &format!(
            "{}{}{}",
            text_run(RPR, "aaaa"),
            tab_run(RPR_DOT),
            text_run(RPR, "bbbb")
        ),
    );
    let composed = compose(&dir, &body, &[("ProbeDot.ttf", dot_face())]);
    let runs = &composed.document.pages[0].lines[0].runs;
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].glyphs.len(), 24, "floor((128 - 22) / 4.4) dots");
    // L-LEADGAP re-pin: x = 2120 * 50 / (11 * 24) = 401.52 pm, d =
    // 1.52 -> u = 0.94 inside the plateau -> s = 0: the dots keep
    // the natural 400 pm pitch of the face (the old 401 pin assumed
    // the round quantization).
    assert!(
        runs[1]
            .glyphs
            .iter()
            .all(|g| (g.advance_pt - 400.0 * 11.0 / 1000.0).abs() < 1e-9),
        "the plateau keeps the natural 400 per-mille pitch"
    );
    assert_eq!(runs[2].x_tw.get(), 3282, "the post anchor is unchanged");
}

#[test]
fn pen_past_post_start_glues_post_with_zero_advance() {
    // 30 letters measure 165 pt, past post_start (128 pt): the tab
    // degenerates - no leader, no jump, the post flows glued right
    // after the pre ink (probe-wrap ladder: the post follows the
    // pen, overflowing past the stop).
    let dir = TempDir::new("tab-degenerate");
    let body = para(
        TABS_3000,
        &format!(
            "{}{}{}",
            text_run(RPR, &"a".repeat(30)),
            tab_run(RPR),
            text_run(RPR, "bbbb")
        ),
    );
    let composed = compose(&dir, &body, &[]);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "165 pt of pre still fits the column");
    let runs = &lines[0].runs;
    assert_eq!(runs.len(), 2, "no leader run in the degenerate case");
    assert_eq!(runs[0].glyphs.len(), 30);
    assert_eq!(
        runs[1].x_tw.get(),
        4022,
        "the post is glued at the pen (720 + 3300), zero advance"
    );
    assert_eq!(runs[1].glyphs.len(), 4);
}

#[test]
fn right_stop_without_leader_aligns_without_dots() {
    // The same law minus the leader: right-aligned post, no dot run
    // (zero corpus instances of a bare right stop; the law subsumes
    // it - only the leader differs).
    let dir = TempDir::new("tab-noleader");
    let runs = plain_line(
        &dir,
        r#"<w:tabs><w:tab w:val="right" w:pos="3000"/></w:tabs>"#,
        RPR,
    );
    assert_eq!(runs.len(), 2, "no leader run without a leader");
    assert_eq!(runs[1].x_tw.get(), 3282, "the post still right-aligns");
    assert_eq!(runs[0].glyphs.len() + runs[1].glyphs.len(), 8);
}

#[test]
fn a_right_stop_counts_the_spacing_of_the_last_letter() {
    // R-03 L-SPACINGEND, `sonda640.py`: four letters with 20 twips each
    // start 80 twips before the ones without.
    let dir = TempDir::new("tab-spaced");
    let tabs = r#"<w:tabs><w:tab w:val="right" w:pos="3000"/></w:tabs>"#;
    let start = |rpr: &str| {
        let runs = text_run("", "aaaa") + &tab_run("") + &text_run(rpr, "bbbb");
        let composed = compose(&dir, &para(tabs, &runs), &[]);
        let line = &composed.document.pages[0].lines[0];
        line.runs.last().expect("the text at the stop").x_tw.get()
    };
    assert_eq!(
        start("") - start(r#"<w:rPr><w:spacing w:val="20"/></w:rPr>"#),
        80
    );
}

#[test]
fn each_tab_right_aligns_at_the_next_stop() {
    // 'a' TAB 'bb' TAB 'cccc' with stops at 2000 and 3000: the first
    // post right-aligns at 2720 (x 2500), the pen resumes at the
    // stop, the second tab takes the next stop to the right (3720,
    // x 3280). Leaders: floor((89 - 5.5) / 2.75) = 30 and
    // floor((128 - 100) / 2.75) = 10.
    let dir = TempDir::new("tab-twostops");
    let stops = concat!(
        r#"<w:tabs>"#,
        r#"<w:tab w:val="right" w:leader="dot" w:pos="2000"/>"#,
        r#"<w:tab w:val="right" w:leader="dot" w:pos="3000"/>"#,
        r#"</w:tabs>"#
    );
    let body = para(
        stops,
        &format!(
            "{}{}{}{}{}",
            text_run(RPR, "a"),
            tab_run(RPR),
            text_run(RPR, "bb"),
            tab_run(RPR),
            text_run(RPR, "cccc")
        ),
    );
    let composed = compose(&dir, &body, &[]);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1);
    let runs = &lines[0].runs;
    assert_eq!(runs.len(), 5, "pre, leader, post, leader, post");
    let expected = [
        (722, 1),   // 'a'
        (830, 30),  // leader 1 from the pen
        (2502, 2),  // 'bb' right-aligned at 2720
        (2720, 10), // leader 2 from the first stop
        (3282, 4),  // 'cccc' right-aligned at 3720
    ];
    for (run, (x, glyphs)) in runs.iter().zip(expected) {
        assert_eq!(run.x_tw.get(), x);
        assert_eq!(run.glyphs.len(), glyphs);
    }
}

#[test]
fn wrapped_pre_places_the_tab_on_the_last_line() {
    // Six words wrap 5 + 1: the leader and the post land on the LAST
    // pre line (the pen is its ink end, 33 pt), the post still
    // right-aligned at the stop - floor((128 - 33) / 2.75) = 34 dots.
    let dir = TempDir::new("tab-wrap");
    let body = para(
        TABS_3000,
        &format!(
            "{}{}{}",
            text_run(RPR, &words(6)),
            tab_run(RPR),
            text_run(RPR, "bbbb")
        ),
    );
    let composed = compose(&dir, &body, &[]);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2, "the pre wraps 5 + 1 words");
    assert_eq!(lines[0].runs.len(), 1);
    assert_eq!(lines[0].runs[0].glyphs.len(), 34, "5 words + 4 spaces");
    let runs = &lines[1].runs;
    assert_eq!(runs.len(), 3);
    assert_eq!(
        runs[0].x_tw.get(),
        722,
        "the wrapped line resumes the thread"
    );
    assert_eq!(runs[0].glyphs.len(), 6, "one word");
    assert_eq!(runs[1].glyphs.len(), 34, "floor((128 - 33) / 2.75) dots");
    assert_eq!(runs[2].x_tw.get(), 3282, "the post anchor is the same stop");
}

/// The page x of every placed run that is not a blank, line by line.
/// Every text starts two twips right of its origin (L-TABWALK).
const ORIGIN_TW: i32 = 2;

fn centred(ppr: &str, texts: &[&str]) -> Vec<Vec<i32>> {
    let dir = TempDir::new("tab-center");
    let runs: Vec<String> = texts.iter().map(|text| text_run(RPR, text)).collect();
    let stops = r#"<w:tabs><w:tab w:val="center" w:pos="2000"/><w:tab w:val="right" w:pos="3400"/></w:tabs>"#;
    let body = para(&format!("{stops}{ppr}"), &runs.join(&tab_run(RPR)));
    let composed = compose(&dir, &body, &[]);
    let lines = &composed.document.pages[0].lines;
    let ink = |run: &&pdf_out::PlacedRun| !run.glyphs.is_empty();
    let place = |line: &pdf_out::RenderLine| {
        line.runs
            .iter()
            .filter(ink)
            .map(|run| run.x_tw.get() - ORIGIN_TW)
            .collect()
    };
    lines.iter().map(place).collect()
}

#[test]
fn a_center_tab_centres_its_text_on_the_stop() {
    // L-CENTERTAB (R-05): 110 tw a letter, the column at 720.
    assert_eq!(centred("", &["aa", "bbbb"]), [[720, 720 + 2000 - 220]]);
    let right = 720 + 3400 - 220;
    assert_eq!(centred("", &["aa", "bbbb", "cc"]), [[720, 2500, right]]);
    // The alignment of the paragraph then moves the line whole.
    let half = (PAGE_W - 2 * 720 - 3400) / 2;
    let moved = centred(r#"<w:jc w:val="center"/>"#, &["aa", "bbbb", "cc"]);
    let shift = moved[0][0] - 720;
    assert_eq!(moved, [[720 + shift, 2500 + shift, right + shift]]);
    // The line rounds its width up by some twips.
    assert!((half - 8..=half).contains(&shift), "{shift} for {half}");
}

#[test]
fn a_center_tab_gives_way_to_the_text_before_it() {
    let pre = "aaaaaaaaaaaaaa";
    let glued = 720 + 14 * 110;
    assert_eq!(centred("", &[pre, "bbbbbbbbbb"]), [[720, glued]]);
    // The next tab starts from the end of that text.
    let right = 720 + 3400 - 220;
    assert_eq!(
        centred("", &[pre, "bbbbbbbbbb", "cc"]),
        [[720, glued, right]]
    );
}

#[test]
fn a_text_wider_than_the_line_wraps_behind_a_center_tab() {
    let lines = centred("", &["", &["bbbbb"; 9].join(" ")]);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!((720..723).contains(&lines[1][0]), "{lines:?}");
}

#[test]
fn tab_without_stops_reads_the_default_grid() {
    // T30e supersedes the T10 space mirror: a tab run without any
    // declared stop reads the DEFAULT grid - a left stop every 720
    // tw from the text-column left (the letter 013749590's
    // signature law). The pre ink is 440 tw (pen 1162 absolute);
    // the next grid stop is the margin 720 + 720 = 1440, where the
    // post begins.
    let dir = TempDir::new("tab-nostops");
    let runs = plain_line(&dir, "", RPR);
    assert_eq!(runs.len(), 2, "pre, post (the tab consumes no run)");
    assert_eq!(
        runs[1].x_tw.get(),
        1442,
        "the post begins at the first default stop"
    );
}

/// One T25 boundary fixture: 'aaaa' TAB 'bbbb' with the tab run on
/// `tab_rpr` and a single right/dot stop at `pos` tw. The pre ink is
/// 440 tw (pen 1160), the post ink 440 tw, so the stop-law input is
/// W = pos - 880 tw.
fn boundary_line(
    dir: &TempDir,
    pos: i32,
    tab_rpr: &str,
    extra: &[(&str, FaceSpec)],
) -> Vec<pdf_out::PlacedRun> {
    let tabs = format!(r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="{pos}"/></w:tabs>"#);
    let body = para(
        &tabs,
        &format!(
            "{}{}{}",
            text_run(RPR, "aaaa"),
            tab_run(tab_rpr),
            text_run(RPR, "bbbb")
        ),
    );
    let composed = compose(dir, &body, extra);
    assert_eq!(composed.document.pages.len(), 1);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "the boundary fixture stays on one line");
    lines[0].runs.clone()
}

#[test]
fn leader_accepts_the_dot_at_delta_two() {
    // T25 law (probe-leader-round): LibreOffice accepts the k-th dot
    // iff k*g <= W - 2, integer products of the floored pitch g.
    // ProbeFrac: g = 55, W = 1157 - 880 = 277 = 5*55 + 2 -> five
    // dots. The float law floor(13.85 / 2.772) = 4 drops the dot LO
    // draws (the sweep's systematic under-fill).
    let dir = TempDir::new("tab-delta2");
    let runs = boundary_line(&dir, 1157, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3, "pre, leader and post are three runs");
    assert_eq!(runs[1].x_tw.get(), 1160, "the leader starts at the pen");
    assert_eq!(
        runs[1].glyphs.len(),
        5,
        "delta = 2: (277 - 2) div 55 = 5 dots"
    );
    assert_eq!(
        runs[2].x_tw.get(),
        1439,
        "the post anchors at stop - width (720 + 1157 - 440)"
    );
}

#[test]
fn leader_accepts_delta_two_at_a_larger_count() {
    // The same acceptance one octave up: W = 1212 - 880 = 332 =
    // 6*55 + 2 -> six dots (float law: floor(16.6 / 2.772) = 5).
    let dir = TempDir::new("tab-delta2b");
    let runs = boundary_line(&dir, 1212, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(
        runs[1].glyphs.len(),
        6,
        "delta = 2: (332 - 2) div 55 = 6 dots"
    );
}

#[test]
fn leader_rejects_the_dot_at_delta_one() {
    // W = 1156 - 880 = 276 = 5*55 + 1: the two-twip margin eats the
    // fifth dot - four dots (both laws agree; this pins the margin).
    let dir = TempDir::new("tab-delta1");
    let runs = boundary_line(&dir, 1156, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(
        runs[1].glyphs.len(),
        4,
        "delta = 1: (276 - 2) div 55 = 4 dots"
    );
}

#[test]
fn leader_rejects_the_dot_at_delta_zero() {
    // W = 1155 - 880 = 275 = 5*55 + 0: a dot landing exactly on the
    // post start is refused - four dots (probe-leader-round: the
    // delta-0 rows of the sweep stay rejected).
    let dir = TempDir::new("tab-delta0");
    let runs = boundary_line(&dir, 1155, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(
        runs[1].glyphs.len(),
        4,
        "delta = 0: (275 - 2) div 55 = 4 dots"
    );
}

#[test]
fn leader_keeps_the_count_at_a_deep_remainder() {
    // W = 1200 - 880 = 320 = 5*55 + 45: far from the boundary, both
    // laws give five dots (the mid-range pin).
    let dir = TempDir::new("tab-mid");
    let runs = boundary_line(&dir, 1200, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].glyphs.len(), 5, "(320 - 2) div 55 = 5 dots");
}

#[test]
fn leader_count_floors_the_pitch() {
    // ProbeFrac2: '.' 3.19 pt = 63.8 tw -> g = 63 (rounding would
    // give 64). W = 1134 - 880 = 254 = 4*63 + 2 -> four dots; the
    // float law floor(12.7 / 3.19) = 3, a rounded g would give 3.
    let dir = TempDir::new("tab-floorg");
    let runs = boundary_line(&dir, 1134, RPR_FRAC2, &[("ProbeFrac2.ttf", frac2_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(
        runs[1].glyphs.len(),
        4,
        "delta = 2 at g = 63: (254 - 2) div 63 = 4 dots"
    );
}

#[test]
fn leader_below_the_margin_draws_nothing() {
    // W = 882 - 880 = 2: the margin consumes the whole span - no
    // leader run, the post still right-aligns at its stop.
    let dir = TempDir::new("tab-tinyw");
    let runs = boundary_line(&dir, 882, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 2, "no leader run below the two-twip margin");
    assert_eq!(runs[1].x_tw.get(), 1164, "the post anchors at stop - width");
}

// ---------------------------------------------------------------------------
// T25 fill law: the PITCH of the placed dots (sondas 10y/10z/10z2,
// `probe-leader-grid.txt` / `probe-leader-signs.txt`). LibreOffice
// does not draw the leader at the glyph's natural advance: it fills
// the pen-to-post span with the count the stop law chose, quantized
// to whole per-mille of the run size -
// `pitch_pm = round((W - 2) * 50 / (size * n))`, every dot advancing
// `pitch_pm * size / 1000` pt. The same two-twip margin of the count
// law: one span, two laws. It compresses below the natural advance
// (250 pm against Calibri's 252.44) and stretches above it (the 18
// pt sweep rows reach 253); the residual +-1 pm scatter on ~8% of
// the sweep rows (LibreOffice's internal rounding) is a declared
// lacuna - the sign is safe (never short of LO's pitch) and the
// leader end stays inside the margin. Validated for n in [48, 147];
// smaller counts have zero instances in corpus and campaign.
// ---------------------------------------------------------------------------

/// Asserts every dot of the leader run advances `pm` per-mille of
/// the 11 pt run size.
fn assert_fill_pitch(runs: &[pdf_out::PlacedRun], pm: f64) {
    let expected = pm * 11.0 / 1000.0;
    assert!(
        runs[1]
            .glyphs
            .iter()
            .all(|g| (g.advance_pt - expected).abs() < 1e-9),
        "every dot advances the {pm} per-mille fill pitch"
    );
}

#[test]
fn leader_fills_at_the_compressed_pitch() {
    // L-LEADGAP re-pin (the T22c pattern): W = 277 tw, n = 5, x =
    // 277 * 50 / 55 = 251.82 pm, d = -0.18 -> u = -0.76 inside the
    // two-per-mille plateau -> s = 0: the dots keep the natural
    // 252 pm pitch. The old 250 pin transposed a Calibri sweep row
    // onto this n = 5 fixture; the measured law does not compress
    // here (compression needs d <= -0.42, unreachable at n = 5 with
    // this face - leader_gap.rs pins the real compression regime).
    let dir = TempDir::new("tab-fill-250");
    let runs = boundary_line(&dir, 1157, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].glyphs.len(), 5);
    assert_fill_pitch(&runs, 252.0);
}

#[test]
fn leader_fills_at_the_rounded_up_pitch() {
    // L-LEADGAP re-pin: W = 278, n = 5, x = 252.73 pm, d = 0.73 ->
    // u = 0.15 inside the plateau -> s = 0: the natural 252 pm pitch
    // again (the old 251 pin assumed the round quantization).
    let dir = TempDir::new("tab-fill-251");
    let runs = boundary_line(&dir, 1158, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].glyphs.len(), 5);
    assert_fill_pitch(&runs, 252.0);
}

#[test]
fn leader_fill_can_equal_the_natural_pitch() {
    // L-LEADGAP re-pin: W = 279, n = 5, x = 253.64 pm, d = 1.64 ->
    // u = 1.06 past the plateau -> s = ceil(1.06) - 1 = 1: the fill
    // stretches one per-mille to 253 (the old 252 pin was the round
    // law's natural-equality coincidence).
    let dir = TempDir::new("tab-fill-252");
    let runs = boundary_line(&dir, 1159, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].glyphs.len(), 5);
    assert_fill_pitch(&runs, 253.0);
}

#[test]
fn leader_stretches_past_the_natural_pitch() {
    // W = 281, n = 5: x = 255.45 pm, d = 3.45 -> u = 2.88 ->
    // s = ceil(2.88) - 1 = 2 -> 254 pm -> 2.794 pt, ABOVE the
    // natural 252 pm - the fill stretches when the count law leaves
    // a deep remainder (the value is unchanged by the L-LEADGAP
    // re-pin).
    let dir = TempDir::new("tab-fill-254");
    let runs = boundary_line(&dir, 1161, RPR_FRAC, &[("ProbeFrac.ttf", frac_face())]);
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].glyphs.len(), 5);
    assert_fill_pitch(&runs, 254.0);
}

/// L-NEGGRID (R-24): the default stops go on left of the margin, and the
/// text of a hanging paragraph starts at its indent also when that is zero
/// or negative. LibreOffice probe `sonda666.py`.
#[test]
fn the_default_stops_go_on_left_of_the_margin() {
    let post = |ind: &str| {
        let dir = TempDir::new("tab-negative");
        let runs = plain_line(&dir, ind, "");
        runs.last().expect("the post text").x_tw.get() - 720 - ORIGIN_TW
    };
    assert_eq!(post(r#"<w:ind w:left="-600"/>"#), 0);
    assert_eq!(post(r#"<w:ind w:left="0" w:hanging="600"/>"#), 0);
    assert_eq!(post(r#"<w:ind w:left="-100" w:hanging="600"/>"#), -100);
    assert_eq!(post(r#"<w:ind w:left="-100"/>"#), 720);
}
