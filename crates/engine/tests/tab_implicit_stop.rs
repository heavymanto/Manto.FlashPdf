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

//! L-TAB-BEHIND (G3 campaign, lotto 23, law of `TMP\g3\diag-c11\verbale.md`
//! §1 with the passo-0 errata): the tab whose nearest stop sits at the
//! paragraph's own left indent - the IMPLICIT stop of a hanging indent.
//! The verbale read the L1-008 signature ('Part 2 -Runoff', the lost
//! space after the en-dash) as a stop behind the pen collapsing to
//! zero; the black-box probes (`TMP\g3\tabbehind\probe1..3.py`, LO
//! 26.8.3.1 headless, no source read) falsified that reading and
//! measured the real law on the golden carriers:
//!
//! - L1-008: LibreOffice places 'Sediment' at margin + 851 tw - the
//!   `w:ind left` of the hanging - while we took the default-grid
//!   stop 720 ('Sediment' at 106.85 pt vs the golden 113.50);
//! - L6-233 TOC1: the golden title starts at 288 tw (the TOC1
//!   `w:ind left`), we jumped to the right leader stop and filled
//!   dots ('1.....USING' vs '1. USING');
//! - L6-233 TOC2: the golden 'Goal' sits at 864 tw (the TOC2 left),
//!   we took the declared left stop 1584.
//!
//! The measured law (probe matrix, all x in tw from the margin):
//!
//! - a paragraph with `w:ind left = L` carries an IMPLICIT left stop
//!   AT `L` - left semantics, no leader, the post begins there;
//! - the tab targets the NEAREST stop ahead of the pen among the
//!   declared stops and the implicit one (probe1: a declared stop at
//!   1000/1500 below `L` wins, `L` wins over a declared 2500);
//! - the implicit stop MASKS the default grid below itself: with no
//!   declared stops a pen at 504 tw goes to `L` 2000, never to the
//!   grid 709 (probe1 Xa);
//! - a pen past `L` falls through to the grid (the next default
//!   multiple, probe1 Xd/Xe, probe3 Za/Zd - never a zero collapse,
//!   never a one-space advance: the control with a literal space
//!   lands 2.49 pt past the pen, the grid lands 700 tw past it);
//! - the implicit stop PREEMPTS a fitting right leader stop (the
//!   TOC1 shape, probe1 r-Naa: the title begins at `L` with no dots)
//!   and SERVES when the right post would not fit before its stop
//!   (probe2 r4: the wide post begins at `L`, we glued it at the pen
//!   with zero advance - the L6-233 '4.FORMATTING' face).
//!
//! This closes the declared lacuna "hanging-indent implicit stop" of
//! `tab_stops.rs` (zero instances in corpus and campaign at the
//! time; the G3 park carries the TOC families). The numbered-marker
//! tab of L-NUMTAB keeps its own machine (the marker pen, not a
//! literal `w:tab` run).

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

fn text_run(text: &str) -> String {
    format!(r#"<w:r>{RPR}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn tab_run() -> &'static str {
    r#"<w:r><w:tab/></w:r>"#
}

fn para(ppr: &str, runs: &str) -> String {
    format!(r#"<w:p><w:pPr>{ppr}</w:pPr>{runs}</w:p>"#)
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

/// The probe face: letters advance 5.5 pt (110 tw), the dot and the
/// space 2.75 pt (55 tw) at 11 pt.
fn probe_face() -> FaceSpec {
    FaceSpec::probe().with_glyph('.', 250)
}

/// Composes `body` (raw paragraph XML) and returns the placed runs of
/// the single line of the tab paragraph (the body seed 'Body text'
/// opens page 1, the fixture paragraph follows).
fn line_runs(dir: &TempDir, ppr: &str, runs: &str) -> Vec<pdf_out::PlacedRun> {
    dir.write("Probe.ttf", &ttf(&probe_face()));
    let mut spec = DocxSpec::a4(&[])
        .with_half_inch_tabs()
        .with_extra_body(&para(ppr, runs))
        .with_styles(&styles());
    spec.page = (PAGE_W, 16838);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(composed.document.pages.len(), 1);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "the tab paragraph stays on one line");
    lines[0].runs.clone()
}

/// 'aa' pre: the pen sits at 220 tw from the column (two letters at
/// 110 tw), inside the hanging zone of every fixture below.
#[test]
fn the_hanging_indent_holds_an_implicit_left_stop() {
    // Probe1 Xa (the L1-008 carrier shape): ind left=2000
    // hanging=2000, pen 220 - the post begins at the implicit stop
    // 2000, NOT at the default-grid 720 the prior state took.
    let dir = TempDir::new("tab-implicit");
    let runs = line_runs(
        &dir,
        r#"<w:ind w:left="2000" w:hanging="2000"/>"#,
        &format!("{}{}{}", text_run("aa"), tab_run(), text_run("bb")),
    );
    assert_eq!(runs.len(), 2, "pre and post, no leader");
    assert_eq!(runs[0].x_tw.get(), 722, "the pre starts at the column");
    assert_eq!(
        runs[1].x_tw.get(),
        722 + 2000,
        "the post begins at the implicit stop (the w:ind left)"
    );
}

#[test]
fn a_pen_past_the_implicit_stop_falls_to_the_default_grid() {
    // Probe1 Xd/Xe + probe3 Zd (pin of the fall-through): ind
    // left=600 hanging=600, ten letters put the pen at 1100 - past
    // the implicit stop, so the DEFAULT grid serves: the next 720
    // multiple past the pen, 1440.
    let dir = TempDir::new("tab-implicit-grid");
    let runs = line_runs(
        &dir,
        r#"<w:ind w:left="600" w:hanging="600"/>"#,
        &format!("{}{}{}", text_run("aaaaaaaaaa"), tab_run(), text_run("bb")),
    );
    assert_eq!(runs.len(), 2, "pre and post, no leader");
    assert_eq!(
        runs[1].x_tw.get(),
        722 + 1440,
        "the post begins at the next default-grid stop past the pen"
    );
}

#[test]
fn the_implicit_stop_beats_a_far_declared_left_stop() {
    // Probe1 Xi (the L6-233 TOC2 carrier shape): ind left=1000
    // hanging=1000 with a declared left stop at 2000, pen 220 - the
    // implicit 1000 is the nearer candidate, the declared 2000 only
    // serves a pen past the implicit one.
    let dir = TempDir::new("tab-implicit-decl");
    let runs = line_runs(
        &dir,
        concat!(
            r#"<w:tabs><w:tab w:val="left" w:pos="2000"/></w:tabs>"#,
            r#"<w:ind w:left="1000" w:hanging="1000"/>"#,
        ),
        &format!("{}{}{}", text_run("aa"), tab_run(), text_run("bb")),
    );
    assert_eq!(runs.len(), 2, "pre and post, no leader");
    assert_eq!(
        runs[1].x_tw.get(),
        722 + 1000,
        "the implicit stop is the nearer candidate"
    );
}

#[test]
fn a_declared_left_stop_below_the_implicit_one_wins() {
    // Probe1 Xg/Xh (pin of the nearest-candidate rule): a declared
    // left stop at 1000 below the implicit 2000 serves the pen 220
    // first - the declared stops keep their ordinary precedence.
    let dir = TempDir::new("tab-implicit-below");
    let runs = line_runs(
        &dir,
        concat!(
            r#"<w:tabs><w:tab w:val="left" w:pos="1000"/></w:tabs>"#,
            r#"<w:ind w:left="2000" w:hanging="2000"/>"#,
        ),
        &format!("{}{}{}", text_run("aa"), tab_run(), text_run("bb")),
    );
    assert_eq!(runs.len(), 2, "pre and post, no leader");
    assert_eq!(
        runs[1].x_tw.get(),
        722 + 1000,
        "the declared stop below the implicit one is nearer and wins"
    );
}

#[test]
fn the_implicit_stop_preempts_a_fitting_right_leader_stop() {
    // Probe1 r-Naa (the L6-233 TOC1 carrier shape): a right dot stop
    // at 3000 whose post would fit, but the implicit 500 is ahead of
    // the pen - the post begins at the implicit stop and NO leader
    // ink is drawn (the golden '1. USING', never '1....USING').
    let dir = TempDir::new("tab-implicit-toc");
    let runs = line_runs(
        &dir,
        concat!(
            r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="3000"/></w:tabs>"#,
            r#"<w:ind w:left="500" w:hanging="500"/>"#,
        ),
        &format!("{}{}{}", text_run("aa"), tab_run(), text_run("bbbb")),
    );
    assert_eq!(runs.len(), 2, "pre and post, no leader run");
    assert_eq!(
        runs[1].x_tw.get(),
        722 + 500,
        "the post begins at the implicit stop, the right leader never fires"
    );
}

#[test]
fn the_implicit_stop_serves_when_the_right_post_would_not_fit() {
    // Probe2 r4 (the L6-233 '4.FORMATTING' face): a right stop at
    // 2000 whose post (17 letters, 1870 tw) would start at 130 -
    // behind the pen 220 - so the aligned placement degenerates; the
    // implicit 800 is ahead and serves. The prior state glued the
    // post at the pen with zero advance.
    let dir = TempDir::new("tab-implicit-nofit");
    let runs = line_runs(
        &dir,
        concat!(
            r#"<w:tabs><w:tab w:val="right" w:pos="2000"/></w:tabs>"#,
            r#"<w:ind w:left="800" w:hanging="800"/>"#,
        ),
        &format!(
            "{}{}{}",
            text_run("aa"),
            tab_run(),
            text_run("bbbbbbbbbbbbbbbbb")
        ),
    );
    assert_eq!(runs.len(), 2, "pre and post, no leader run");
    assert_eq!(
        runs[1].x_tw.get(),
        722 + 800,
        "the post begins at the implicit stop when the right placement degenerates"
    );
}

#[test]
fn a_declared_left_stop_serves_a_pen_past_the_implicit_one() {
    // Probe1 Xj (pin of the past-implicit reading): ind left=600,
    // ten letters put the pen at 1100 past the implicit stop - the
    // declared left stop at 2000 serves.
    let dir = TempDir::new("tab-implicit-past");
    let runs = line_runs(
        &dir,
        concat!(
            r#"<w:tabs><w:tab w:val="left" w:pos="2000"/></w:tabs>"#,
            r#"<w:ind w:left="600" w:hanging="600"/>"#,
        ),
        &format!("{}{}{}", text_run("aaaaaaaaaa"), tab_run(), text_run("bb")),
    );
    assert_eq!(runs.len(), 2, "pre and post, no leader");
    assert_eq!(
        runs[1].x_tw.get(),
        722 + 2000,
        "the declared stop serves the pen past the implicit one"
    );
}

#[test]
fn hyperlink_wrapped_tabs_read_the_implicit_stop() {
    // The L6-233 carrier differential (`repro_l6233.py` v2 vs v4):
    // the real TOC entries wrap number+tab+title in one
    // `w:hyperlink`, and the paragraph-level tab scan that only
    // reads top-level content leaves the paragraph without its
    // stops - the same ¶ fires the implicit stop with bare runs and
    // keeps the old leader jump with hyperlink-wrapped ones. The
    // implicit stop must see the nested tab (the TOC1 shape: ind
    // left=500 hanging=500, a right dot stop at 3000 that would
    // fit, pen 220 - the post begins at the implicit 500 with no
    // leader).
    let dir = TempDir::new("tab-implicit-hyper");
    let inner = format!("{}{}{}", text_run("aa"), tab_run(), text_run("bbbb"));
    let runs = line_runs(
        &dir,
        concat!(
            r#"<w:tabs><w:tab w:val="right" w:leader="dot" w:pos="3000"/></w:tabs>"#,
            r#"<w:ind w:left="500" w:hanging="500"/>"#,
        ),
        &format!(r#"<w:hyperlink w:anchor="toc" w:history="1">{inner}</w:hyperlink>"#),
    );
    assert_eq!(runs.len(), 2, "pre and post, no leader run");
    assert_eq!(
        runs[1].x_tw.get(),
        722 + 500,
        "the hyperlink-wrapped tab reads the implicit stop like a bare one"
    );
}

#[test]
fn a_leading_tab_in_a_hanging_paragraph_serves_the_implicit_stop_first() {
    // L-TAB-HANGING (FAM17X difetto 1, the L5-181 portuguese ¶ "Em
    // relação a reembolsos": tab first, hanging 284, left 1418, a
    // declared left stop at 2552): the pen starts at `left - hanging`
    // 1134, and the implicit stop at `left` 1418 is the nearer
    // candidate - LibreOffice's x 106.45 pt, not the declared 2552.
    let dir = TempDir::new("tab-implicit-leading");
    let runs = line_runs(
        &dir,
        concat!(
            r#"<w:tabs><w:tab w:val="left" w:pos="2552"/></w:tabs>"#,
            r#"<w:ind w:left="1418" w:hanging="284"/>"#,
        ),
        &format!("{}{}", tab_run(), text_run("bb")),
    );
    assert_eq!(runs.len(), 1, "the post only, no leader");
    assert_eq!(
        runs[0].x_tw.get(),
        722 + 1418,
        "the leading tab serves the implicit stop at left, not the declared 2552"
    );
}
