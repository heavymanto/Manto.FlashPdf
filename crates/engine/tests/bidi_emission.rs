// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not,
// see <https://www.gnu.org/licenses/>.

//! L1 end-to-end tests of the bidi line assembly (G3 series
//! SCRIPT-COMPLESSI, law L-BIDI, verbale
//! `TMP\g3\wt-scriptcomp\verbale.md` §2.3a): the glyphs of an RTL
//! run already come out of the shaper in VISUAL order (the C2
//! stability law - rustybuzz reverses the RTL buffer), so the
//! within-run ink is correct today. What the reference renders and
//! we mirror is the LINE level:
//!
//! * an RTL-BASE line (its first strong character is RTL - the
//!   `w:bidi` paragraphs of L5-174/176/180) lays its blocks
//!   RIGHT-TO-LEFT: the logically first block sits RIGHTMOST, the
//!   golden's `pdftotext -bbox` shows the last logical word
//!   leftmost (`إصدار مارس 2025` renders as [2025][مارس][إصدار]);
//! * a Latin segment of an RTL-base line keeps its internal LTR
//!   order and goes LEFT of the Arabic ('(IAA)' sits left of the
//!   title words);
//! * the parentheses of a Latin block between RTL blocks MIRROR
//!   (the verbale's mixed-run probe: the golden renders '(IAA)' as
//!   ') IAA (' in visual order);
//! * a Latin-base line never reorders (the certificate immunity:
//!   the fast path leaves every all-Latin line untouched).
//!
//! RED stage: runtime - the runs of a line are placed in document
//! order today, so an RTL paragraph renders its words left-to-right
//! (the mirrored layout the verbale's probe2 measured).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The Arabic probes (the L5-174 title's letters).
const ARABIC: [char; 3] = ['ش', 'ك', 'ا'];

fn probe_face() -> FaceSpec {
    let mut spec = FaceSpec::probe();
    for c in ARABIC {
        spec = spec.with_glyph(c, 500);
    }
    spec.with_glyph('(', 500).with_glyph(')', 500)
}

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe" w:cs="Probe"/>"#,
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

fn run(rpr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe" w:cs="Probe"/>{}"#,
            r#"</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
        ),
        rpr, text
    )
}

/// A bidi paragraph (`<w:bidi/>`) with the given runs.
fn bidi_paragraph(runs: &str) -> String {
    format!(r#"<w:p><w:pPr><w:bidi/></w:pPr>{runs}</w:p>"#)
}

/// A plain LTR paragraph with the given runs.
fn ltr_paragraph(runs: &str) -> String {
    format!(r#"<w:p>{runs}</w:p>"#)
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

/// The glyph ids of the first line's placed runs, flattened (the
/// emission order - the observable of the bidi law).
fn placed_ids(composed: &engine::Composed) -> Vec<u16> {
    composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| line.runs.iter())
        .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.id))
        .collect()
}

fn spec() -> FaceSpec {
    probe_face()
}

#[test]
fn rtl_run_keeps_its_visual_glyph_order() {
    // The pin (the C2 stability law): the shaper already returns an
    // RTL run in visual order - the logically LAST character is the
    // leftmost glyph. 'شكا' places as [ا][ك][ش] whatever the line
    // does around it.
    let dir = TempDir::new("l-bidi-visual-run");
    dir.write("Probe.ttf", &ttf(&spec()));
    let composed = compose_body(
        &dir,
        &bidi_paragraph(&run("", "شكا")),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the bidi assembly is a modeled law, never a reason"
    );
    let ids = placed_ids(&composed);
    assert_eq!(
        ids,
        vec![
            glyph_id(&spec(), 'ا').unwrap(),
            glyph_id(&spec(), 'ك').unwrap(),
            glyph_id(&spec(), 'ش').unwrap(),
        ],
        "the within-run order is the visual one (the pin of C2)"
    );
}

#[test]
fn rtl_base_line_lays_its_blocks_right_to_left() {
    // The falsifier: two Arabic runs 'ش' 'ك' of one bidi paragraph -
    // the logically FIRST block ('ش') sits RIGHTMOST, so the placed
    // sequence (left to right) reads 'ك' then 'ش'. Today the runs
    // place in document order: 'ش' first.
    let dir = TempDir::new("l-bidi-blocks");
    dir.write("Probe.ttf", &ttf(&spec()));
    let composed = compose_body(
        &dir,
        &bidi_paragraph(&format!("{}{}", run("", "ش"), run("", "ك"))),
    );
    assert_eq!(
        placed_ids(&composed),
        vec![
            glyph_id(&spec(), 'ك').unwrap(),
            glyph_id(&spec(), 'ش').unwrap(),
        ],
        "the logically first block sits rightmost (the RTL base line)"
    );
}

#[test]
fn latin_block_goes_left_of_the_arabic() {
    // The mixed line (the verbale's '(IAA)' probe): the Latin block
    // of an RTL-base line sits LEFT of the Arabic - the placed
    // sequence reads 'a' then 'ش'. Today 'ش' places first.
    let dir = TempDir::new("l-bidi-latin-left");
    dir.write("Probe.ttf", &ttf(&spec()));
    let composed = compose_body(
        &dir,
        &bidi_paragraph(&format!("{}{}", run("", "ش"), run("", "a"))),
    );
    assert_eq!(
        placed_ids(&composed),
        vec![
            glyph_id(&spec(), 'a').unwrap(),
            glyph_id(&spec(), 'ش').unwrap(),
        ],
        "the Latin segment goes left of the Arabic"
    );
}

#[test]
fn parens_mirror_in_the_rtl_context() {
    // The measured golden: '(IAA)' inside an RTL paragraph renders
    // ') IAA (' - the paren GLYPHS swap. The placed sequence of
    // 'ش(a)' (one run, split into the Arabic and Latin segments)
    // reads ')' 'a' '(' 'ش': the Latin block left of the Arabic,
    // its parens mirrored.
    let dir = TempDir::new("l-bidi-parens");
    dir.write("Probe.ttf", &ttf(&spec()));
    let composed = compose_body(
        &dir,
        &bidi_paragraph(&run("", "ش(a)")),
    );
    assert_eq!(
        placed_ids(&composed),
        vec![
            glyph_id(&spec(), ')').unwrap(),
            glyph_id(&spec(), 'a').unwrap(),
            glyph_id(&spec(), '(').unwrap(),
            glyph_id(&spec(), 'ش').unwrap(),
        ],
        "the parens of the Latin block mirror in the RTL context"
    );
}

#[test]
fn latin_line_never_reorders() {
    // The certificate immunity pin: an all-Latin line places its
    // runs in document order, whatever else the law does.
    let dir = TempDir::new("l-bidi-latin-pin");
    dir.write("Probe.ttf", &ttf(&spec()));
    let composed = compose_body(
        &dir,
        &ltr_paragraph(&format!("{}{}", run("", "ab"), run("", "cd"))),
    );
    let ids = placed_ids(&composed);
    let text: String = ids
        .iter()
        .map(|id| {
            "abcd"
                .chars()
                .find(|c| glyph_id(&spec(), *c) == Some(*id))
                .unwrap_or('?')
        })
        .collect();
    assert_eq!(text, "abcd", "the Latin line keeps its order");
}
