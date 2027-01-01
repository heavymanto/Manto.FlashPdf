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

//! L-FIXMARGIN (R-29): a negative top or bottom margin is an exact
//! distance, which a tall header or footer does not push (`sonda696.py`).

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::RenderPage;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn root(tag: &str, inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:{tag} xmlns:w="{}">{inner}</w:{tag}>"#,
        support::W_NS
    )
}

/// The pages of ninety lines between a header and a footer of so many
/// lines.
fn pages(top: i32, bottom: i32, part_lines: usize) -> Vec<RenderPage> {
    let dir = TempDir::new("fixmargin");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let text = |count: usize, color: &str| {
        format!(
            r#"<w:p><w:r><w:rPr><w:color w:val="{color}"/></w:rPr><w:t>testo</w:t></w:r></w:p>"#
        )
        .repeat(count)
    };
    let references = if part_lines > 0 {
        r#"<w:headerReference w:type="default" r:id="rIdH1"/><w:footerReference w:type="default" r:id="rIdF1"/>"#
    } else {
        ""
    };
    let spec = DocxSpec::a4(&["prima"])
        .with_extra_body(&text(90, "FF0000"))
        .with_styles(&root(
            "styles",
            r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>"#,
        ))
        .with_header(&root("hdr", &text(part_lines.max(1), "0000FF")))
        .with_footer(&root("ftr", &text(part_lines.max(1), "0000FF")))
        .with_sectpr(&format!(
            r#"<w:sectPr>{references}<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="{top}" w:right="700" w:bottom="{bottom}" w:left="2000" w:header="600" w:footer="600" w:gutter="0"/></w:sectPr>"#
        ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine
        .compose(&docx)
        .expect("the fixture composes")
        .document
        .pages
}

/// The baselines of the body, which is red after its first line.
fn body(pages: &[RenderPage]) -> Vec<Vec<i32>> {
    let on_page = |page: &RenderPage| {
        let lines = page.lines.iter();
        lines
            .filter(|line| line.runs.iter().any(|run| run.color.r > 0.5))
            .map(|line| line.baseline_tw.get())
            .collect()
    };
    pages.iter().map(on_page).collect()
}

#[test]
fn a_negative_margin_is_a_distance() {
    assert_eq!(body(&pages(-1400, -1400, 0)), body(&pages(1400, 1400, 0)));
    assert_eq!(body(&pages(-1400, 1400, 1)), body(&pages(1400, 1400, 1)));
}

#[test]
fn a_tall_part_does_not_push_a_fixed_margin() {
    let plain = body(&pages(1400, 1400, 1));
    assert_ne!(body(&pages(1400, 1400, 8)), plain);
    assert_eq!(body(&pages(-1400, -1400, 8)), plain);
}

#[test]
fn a_part_inside_a_fixed_margin_keeps_a_sliver() {
    // The header starts below the margin: the text begins a millimetre
    // under it, however tall it is.
    let low = body(&pages(-500, -500, 1));
    assert_eq!(body(&pages(-500, -500, 8)), low);
    assert_eq!(low, body(&pages(657, 657, 0)));
}
