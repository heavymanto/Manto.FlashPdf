// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3 only, as published
// by the Free Software Foundation. See the GNU Affero General Public
// License for more details. You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L2 test of the law L-ANCHOR-FIRSTLINE: an anchored shape takes no
//! line, so the text that follows it in the same paragraph is still the
//! paragraph's FIRST line and keeps the hanging indent. Measured on
//! L5-178 (`ind left=1418 hanging=284`, a tick box before the label):
//! LibreOffice starts the label at left - hanging.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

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

fn compose(spec: DocxSpec, dir: &TempDir) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

const BOX: &str = concat!(
    r##"<w:r><w:pict><v:rect style="position:absolute;margin-left:200pt;margin-top:1pt;"##,
    r##"width:11.25pt;height:14.25pt" filled="f" strokecolor="#1f3763" strokeweight="1pt"/>"##,
    r##"</w:pict></w:r>"##,
);

/// The left edge of the last line of a hanging paragraph.
fn label_x(before_label: &str) -> i32 {
    let dir = TempDir::new("anchor-first-line");
    let paragraph = format!(
        concat!(
            r#"<w:p><w:pPr><w:ind w:left="1418" w:hanging="284"/></w:pPr>"#,
            r#"{}<w:r><w:t>label</w:t></w:r></w:p>"#
        ),
        before_label
    );
    let composed = compose(
        DocxSpec::a4(&["body"])
            .with_extra_body(&paragraph)
            .with_styles(&styles()),
        &dir,
    );
    let line = composed.document.pages[0].lines.last().expect("a line");
    line.runs.first().expect("the label run").x_tw.get()
}

#[test]
fn text_after_an_anchored_box_keeps_the_first_line_indent() {
    let plain = label_x("");
    assert_eq!(label_x(BOX), plain, "one anchored box before the label");
    assert_eq!(
        label_x(&format!("{BOX}{BOX}")),
        plain,
        "two anchored boxes before the label"
    );
}
