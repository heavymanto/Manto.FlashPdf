// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-DIAG-215 (law L-HIDDENMARK, `TMP\diag-215\verbale-passo0.md`):
//! a paragraph whose paragraph MARK is hidden (`w:pPr/w:rPr/w:vanish`)
//! and that carries text joins the NEXT paragraph on one line. The
//! merged paragraph takes the successor's properties; the hidden
//! paragraph's spacing is dropped.
//!
//! The probe (`TMP\diag-215\probe`, both renderers): a `CHAPTER `
//! lead with a hidden mark followed by `1 TITLE ALPHA` renders both
//! words on the same baseline in LibreOffice; the control with no
//! vanish renders them on the same baseline too, as two separate
//! paragraphs whose successor keeps its own spacing.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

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
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn paragraph(text: &str, hidden_mark: bool) -> String {
    let mark = if hidden_mark {
        r#"<w:rPr><w:vanish/></w:rPr>"#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>{}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        mark, text,
    )
}

/// The baselines of the page-one lines, each with its run count, top
/// to bottom.
fn lines_of(body: &str, tag: &str) -> Vec<(i32, usize)> {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            (line.baseline_tw.get(), line.runs.len())
        })
        .collect()
}

#[test]
fn a_hidden_mark_lead_shares_the_line_of_its_successor() {
    // The control is the same two paragraphs with no vanish: the
    // successor's line carries both words on its own baseline. The
    // hidden lead must merge into that line, so the merged output
    // has the same single line and the same successor baseline.
    let hidden = lines_of(
        &format!(
            "{}{}",
            paragraph("CHAPTER ", true),
            paragraph("1 TITLE ALPHA", false)
        ),
        "hidden-mark-merge-hidden",
    );
    let control = lines_of(
        &format!(
            "{}{}",
            paragraph("CHAPTER ", false),
            paragraph("1 TITLE ALPHA", false)
        ),
        "hidden-mark-merge-control",
    );
    assert_eq!(
        hidden.len(),
        1,
        "the hidden-mark lead must merge into the successor's line, got {hidden:?}"
    );
    assert_eq!(
        hidden[0].1, 2,
        "the merged line holds the lead's run and the successor's run"
    );
    assert_eq!(
        hidden[0].0,
        control[0].0,
        "the merged line sits on the lead's baseline, as the control's first line (control)"
    );
}
