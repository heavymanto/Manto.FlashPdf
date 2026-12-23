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

//! L1 tests of the numbering marker on an aligned first line (campaign
//! L-DIAG-213, law L-MARKERALIGN, measured on the LibreOffice golden
//! master by a synthetic probe): a numbered paragraph with `w:jc`
//! center or right moves its marker together with the first line's
//! text origin - marker = text origin - hanging - for every alignment.
//! With `w:jc` left the shift is zero and the law is the existing one.
//!
//! Probe numbers (LO, 12 pt probe face, level 0 hanging 432 tw =
//! 21.6 pt, level 1 hanging 576 tw = 28.8 pt): centred `1.` at 253.0
//! with text at 274.6; right-aligned `1.` at 433.95 with text at
//! 455.55; the margin-pinned marker of the earlier engine sat at
//! 72.1 for both.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// Page width chosen for small arithmetic (margins stay 720).
const PAGE_W: i32 = 5000;

/// Level-0 hanging of the decimal fixture, in twips.
const HANGING: i32 = 432;

/// One decimal-numbered paragraph (numId 1, level 0) with the given
/// `w:jc` and six-letter words.
fn numbered(jc: &str, words: usize) -> String {
    let text = vec!["aaaaaa"; words].join(" ");
    format!(
        concat!(
            r#"<w:p><w:pPr>"#,
            r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#,
            r#"<w:spacing w:before="0" w:after="0"/><w:jc w:val="{jc}"/>"#,
            r#"</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        jc = jc,
        text = text,
    )
}

/// The decimal numbering fixture: level 0 `%1.` with `left=432
/// hanging=432`, numId 1 defined.
fn decimal_numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="0">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/><w:lvlJc w:val="left"/>"#,
            r#"<w:pPr><w:ind w:left="432" w:hanging="432"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

/// The fixture styles: the probe face at 11 pt, zero paragraph spacing.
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

/// Composes one numbered paragraph and returns its first line's
/// `(marker x, text x)` in twips.
fn marker_and_text(jc: &str) -> (i32, i32) {
    let dir = TempDir::new(&format!("marker-align-{jc}"));
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = numbered(jc, 3);
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_numbering(&decimal_numbering());
    spec.page = (PAGE_W, 16838);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the marker rides the first line");
    (line.runs[0].x_tw.get(), line.runs[1].x_tw.get())
}

#[test]
fn centred_marker_hangs_from_the_centred_text_origin() {
    let (marker, text) = marker_and_text("center");
    assert_eq!(
        text - marker,
        HANGING,
        "the marker sits one hanging left of the centred text origin"
    );
    assert!(
        marker > 720 + 2,
        "the centred marker leaves the margin: it is no longer pinned"
    );
}

#[test]
fn right_marker_hangs_from_the_right_text_origin() {
    let (marker, text) = marker_and_text("right");
    assert_eq!(
        text - marker,
        HANGING,
        "the marker sits one hanging left of the right-aligned text origin"
    );
}

#[test]
fn left_marker_keeps_the_margin_law() {
    let (marker, text) = marker_and_text("left");
    assert_eq!(
        text - marker,
        HANGING,
        "with jc left the marker keeps its law: text origin - hanging"
    );
    assert_eq!(marker, 722 - 0, "the left marker stays at the margin");
}
