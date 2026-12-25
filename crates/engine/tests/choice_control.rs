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

//! R-42 (law L-CHOICEBLOCK): the text of a drop-down around a whole
//! paragraph loses every property of its own.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::Color;
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

const LIST: &str = r#"<w:dropDownList><w:listItem w:value="x"/></w:dropDownList>"#;
const COMBO: &str = "<w:comboBox/>";
const RUN: &str =
    concat!(r#"<w:r><w:rPr><w:color w:val="FF0000"/><w:sz w:val="40"/></w:rPr><w:t>x</w:t></w:r>"#);

/// The size and the color of the only run.
fn look(tag: &str, body: &str) -> (f64, Color) {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let styles = concat!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
    );
    let spec = DocxSpec::a4(&[]).with_styles(styles).with_extra_body(body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let run = composed.document.pages[0]
        .lines
        .iter()
        .find_map(|line| line.runs.first())
        .expect("a run");
    (run.size_pt, run.color)
}

fn control(kind: &str, content: &str) -> String {
    format!("<w:sdt><w:sdtPr>{kind}</w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>")
}

const BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
};
const RED: Color = Color {
    r: 1.0,
    g: 0.0,
    b: 0.0,
};

#[test]
fn a_choice_around_a_paragraph_drops_the_run_properties() {
    let paragraph = format!("<w:p>{RUN}</w:p>");
    for (tag, kind) in [("choice-list", LIST), ("choice-combo", COMBO)] {
        assert_eq!(look(tag, &control(kind, &paragraph)), (11.0, BLACK));
    }
    // Any other control keeps them, and so does the text after it.
    assert_eq!(look("choice-rich", &control("", &paragraph)), (20.0, RED));
    let after = control(LIST, "<w:p/>") + &paragraph;
    assert_eq!(look("choice-after", &after), (20.0, RED));
}

#[test]
fn a_choice_inside_a_paragraph_keeps_them() {
    let body = format!("<w:p>{}</w:p>", control(LIST, RUN));
    assert_eq!(look("choice-inline", &body), (20.0, RED));
}
