// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-LISTSPACING, errata of the L-SSIM-083-136 session): the
//! list boundary drops the BEFORE term of a paragraph that carries
//! `w:beforeAutospacing="0"` DIRECTLY (presence = the auto mode
//! turned on, the value is inert), even when that paragraph's own
//! `w:before` is declared directly.
//!
//! Measured on the real L1-012 (base `feab7d3`, golden master): the
//! ListParagraph ¶18 after a same-numId ¶17 that carries
//! `beforeAutospacing="0"` contributes `before = 0`, the step between
//! their baselines is the bare line pitch. HEAD `17d373a` filters the
//! attribute out of the same-list predicate
//! (`before_autospacing.filter(|_| !before_declared_directly)`), keeps
//! the declared 120, and lengthens the step by 120 tw (6 pt) on every
//! such boundary: L1-012 0.8631 -> 0.7124, L4-136 0.8895 -> 0.8113.
//!
//! The probe: both paragraphs carry the direct
//! `w:beforeAutospacing="0"` next to their own `w:before="120"`, as all
//! the items of L1-012 but the last do. On the second one alone the
//! attribute drops nothing: LibreOffice keeps the 120 there (probe
//! sonda110, 25 dic 2026; R-04 par. 4.8, `list_autospacing.rs`). The
//! pin measures the step between the two baselines: it must equal the
//! bare line pitch, no before term.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0">"#,
    r#"<w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="-"/>"#,
    r#"<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
    r#"</w:lvl></w:abstractNum>"#,
    r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    r#"</w:numbering>"#,
);

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn compose_pair(tag: &str, second_ppr: &str) -> Vec<i32> {
    let dir = TempDir::new(tag);
    let mut face = FaceSpec::probe();
    for digit in "0123456789abcdefghijklmnopqrstuvwxyz".chars() {
        face = face.with_glyph(digit, 500);
    }
    dir.write("Probe.ttf", &ttf(&face));
    let run = r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr><w:t>a</w:t></w:r>"#;
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#,
            r#"<w:spacing w:before="120" w:beforeAutospacing="0" w:after="0"/></w:pPr>{run}</w:p>"#,
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#,
            r#"{second}</w:pPr>{run}</w:p>"#,
        ),
        run = run,
        second = second_ppr,
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_numbering(NUMBERING);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn direct_zero_autospacing_drops_the_list_before_term() {
    // Second ¶: its own declared before=120 plus a direct
    // beforeAutospacing="0". The list boundary must zero the before
    // term (presence of the attribute), so the step between the two
    // baselines is the bare pitch of the line, no +120.
    let baselines = compose_pair(
        "list-before-direct-zero",
        r#"<w:spacing w:before="120" w:beforeAutospacing="0" w:after="0"/>"#,
    );
    assert_eq!(baselines.len(), 2, "two lines, one per paragraph");
    let step = baselines[1] - baselines[0];
    let plain = compose_pair(
        "list-before-plain",
        r#"<w:spacing w:before="0" w:after="0"/>"#,
    );
    let bare = plain[1] - plain[0];
    assert_eq!(
        step, bare,
        "the list boundary drops the before of a same-list ¶ carrying a direct beforeAutospacing=\"0\""
    );
}
