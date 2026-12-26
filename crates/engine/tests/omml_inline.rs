// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along
// with this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 tests of the INLINE math-zone flow (task T29c, the law
//! measured black-box on the golden master, `TMP\t29c\lo_full_dump.py`):
//! a zone between text does NOT open its own line - LibreOffice
//! keeps the surrounding text on the same baseline ('zone'/'end'
//! share y in the probe), the line box covers the zone's ink
//! (the L8 union, already the law), the zone's ink starts at the
//! text's ink end (gap 0-1.3 pt in the probes, ink-to-ink), and
//! the text after the zone CONTINUES on that line breaking against
//! the remaining width.
//!
//! Before T29c the walk opened a dedicated segment for every zone
//! (the T27b image-line pattern, "mixed text+zone is a declared
//! lacuna"): a paragraph "pre <zone> post" composed THREE lines
//! with the zone one full line below its text - the driver of the
//! papers' page inflation (06399: 57 pages vs LibreOffice's 46,
//! 1099 mixed zones in the census `TMP\t29c\census.txt`).
//!
//! The gate-immunity pin: the corpus and the campaign carry only
//! ALONE zones (sci-10, 2+2, zero mixed) - the alone shape keeps
//! today's own-line composition byte-identically.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (the omml_box
/// shape - no line rule, so a math boundary carries no extra).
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

/// One paragraph of raw run-level XML.
fn paragraph(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

/// One plain text run on the docDefaults face.
#[track_caller]
fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// The small fraction zone (the omml_box shape): `a` over `b` -
/// both glyphs live on the probe math faces (a `1` num would be a
/// transparent unmapped char: the math_regular fixture carries no
/// `1` glyph).
const ZONE_FRAC: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:f>"#,
    r#"<m:num><m:r><m:t>a</m:t></m:r></m:num>"#,
    r#"<m:den><m:r><m:t>b</m:t></m:r></m:den>"#,
    r#"</m:f>"#,
    r#"</m:oMath>"#,
);

/// Composes a document with the given extra body XML and the math
/// faces next to the paragraph's Probe face.
fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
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
fn inline_zone_flows_on_the_text_line() {
    // The T29c law: "ab <1/2> cd" is ONE line - the zone between
    // the text, the post text continuing after it. Before T29c the
    // walk composed three lines (pre / zone / post).
    let dir = TempDir::new("omml-inline-flow");
    let body = paragraph(&format!("{}{ZONE_FRAC}{}", run("ab "), run(" cd")));
    let composed = compose(&dir, &body);
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(
        page.lines.len(),
        1,
        "the inline zone flows on the text line, not three lines"
    );
    let line = &page.lines[0];
    assert_eq!(line.math.len(), 1, "the zone renders on the line");
    assert!(!line.runs.is_empty(), "the text renders");
    // The zone sits between the pre ink and the post text: the
    // first atom's pen is past the pre text's start, and the post
    // run starts past the zone's last atom.
    let math = &line.math[0];
    assert!(!math.atoms.is_empty());
    let zone_end = math
        .atoms
        .iter()
        .map(|atom| atom.x_tw.get())
        .max()
        .expect("the fraction carries atoms");
    let zone_start = math.atoms[0].x_tw.get();
    assert!(
        zone_start > 720,
        "the zone starts after the pre text, not at the box left: {zone_start}"
    );
    let post_start = line
        .runs
        .last()
        .map(|last| last.x_tw.get())
        .expect("the post text renders on the line");
    assert!(
        post_start >= zone_end,
        "the post text follows the zone: post {post_start} vs zone end {zone_end}"
    );
    // The zone's baseline is the LINE baseline: the fraction's
    // atoms sit at their law offsets (num -6.84, den +8.25), never
    // a full line lower (the pre-T29c own-line defect).
    for atom in &math.atoms {
        assert!(
            atom.baseline_pt.abs() < 10.0,
            "the atom sits on the line baseline: {}",
            atom.baseline_pt
        );
    }
}

#[test]
fn grafted_line_justifies_around_the_zone() {
    // T29c v2: a justified paragraph's line that carries the zone
    // stretches like LibreOffice - the text glyphs fill the box
    // AROUND the zone (the v1 exemption left the line short). The
    // stretch is baked into the placed advances, so the sum of the
    // line's glyph advances plus the zone's width reaches the box.
    let dir = TempDir::new("omml-inline-justify");
    let pre = "ab ".repeat(30);
    let post = "cd ".repeat(30);
    let body = format!(
        r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>{}{ZONE_FRAC}{}</w:p>"#,
        run(&pre),
        run(&post)
    );
    let composed = compose(&dir, &body);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 2, "the paragraph wraps to two lines");
    let line = &page.lines[0];
    assert_eq!(line.math.len(), 1, "the zone rides the first line");
    let advance: f64 = line
        .runs
        .iter()
        .flat_map(|run| &run.glyphs)
        .map(|glyph| glyph.advance_pt)
        .sum();
    let zone_w_pt = f64::from(line.math[0].width_tw.get()) / 20.0;
    // The A4 column box: 11906 - 2 x 720 = 10466 tw = 523.3 pt. The
    // integer e-rule leaves a remainder under one twip per gap (the
    // frozen T22g law, LibreOffice's own), so the filled line sits
    // within ~2 pt of the box - the exempt v1 line sat 10 pt short.
    assert!(
        advance + zone_w_pt >= 520.0,
        "the justified line fills the box around the zone: {advance} + {zone_w_pt}"
    );
}

#[test]
fn lone_zone_keeps_its_own_line() {
    // The gate-immunity pin (the sci-10 shape): a zone ALONE in
    // its paragraph composes one math-only line exactly as before
    // T29c - no text to blend with, the display form.
    let dir = TempDir::new("omml-inline-lone");
    let composed = compose(&dir, &paragraph(ZONE_FRAC));
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "one line");
    let line = &page.lines[0];
    assert_eq!(line.math.len(), 1, "the zone renders");
    assert!(line.runs.is_empty(), "no text runs on the lone-zone line");
}

#[test]
fn zone_that_does_not_fit_opens_the_next_line() {
    // The pre text fills the line, so the fraction cannot join it:
    // the zone moves to the NEXT line and the post text follows it
    // there (the line-graft law of the tab path, mirrored).
    let dir = TempDir::new("omml-inline-nofit");
    // 38 x "ab " = 10450 tw: the pre fills the A4 box (10466 tw)
    // leaving no room for the 140-tw fraction.
    let pre = "ab ".repeat(38);
    let body = paragraph(&format!("{}{ZONE_FRAC}{}", run(&pre), run(" cd")));
    let composed = compose(&dir, &body);
    let page = &composed.document.pages[0];
    assert!(
        (2..=3).contains(&page.lines.len()),
        "the pre stays on line 1 and the zone moves: {} lines",
        page.lines.len()
    );
    let last = page.lines.last().expect("the page has lines");
    assert_eq!(last.math.len(), 1, "the zone leads the last line");
    assert!(
        !last.runs.is_empty(),
        "the post text follows the zone on its line"
    );
    assert!(
        page.lines[0].math.is_empty(),
        "the full first line carries no zone"
    );
}
