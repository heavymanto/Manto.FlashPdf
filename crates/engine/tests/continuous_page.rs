// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-CONTPAGE (R-12): a continuous section keeps the page of the section
//! before it, top and bottom margins included, on the pages it opens too.
//! LibreOffice probe `TMP\\confronto\\sonde\\sonda131.py`; carrier L4-161.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The first and last baseline of the pages of a document whose second
/// section of 80 lines has the given kind and vertical margins.
fn pages(kind: &str, top: i32, bottom: i32) -> Vec<(i32, i32)> {
    let dir = TempDir::new("continuous-page");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let section = |kind: &str, top: i32, bottom: i32| {
        format!(
            concat!(
                r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
                r#"<w:pgMar w:top="{}" w:right="1000" w:bottom="{}" w:left="1000"/></w:sectPr>"#
            ),
            kind, top, bottom
        )
    };
    let line = r#"<w:p><w:r><w:t>AB</w:t></w:r></w:p>"#;
    let body = format!(
        r#"<w:p><w:pPr>{}</w:pPr><w:r><w:t>AB</w:t></w:r></w:p>{}"#,
        section("", 1000, 1000),
        line.repeat(80)
    );
    let kind = format!(r#"<w:type w:val="{kind}"/>"#);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_sectpr(&section(&kind, top, bottom));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let spans = composed.document.pages.iter().map(|page| {
        let baselines = page.lines.iter().map(|line| line.baseline_tw.get());
        (
            baselines.clone().min().expect("a line"),
            baselines.max().expect("a line"),
        )
    });
    spans.collect()
}

#[test]
fn a_continuous_section_keeps_the_vertical_margins_of_the_page() {
    let same = pages("continuous", 1000, 1000);
    assert!(same.len() > 1);
    assert_eq!(pages("continuous", 1600, 1000), same);
    assert_eq!(pages("continuous", 1000, 3000), same);
    assert_eq!(pages("continuous", 600, 2000), same);
}

#[test]
fn a_next_page_section_brings_its_own_margins() {
    let same = pages("nextPage", 1000, 1000);
    let lower = pages("nextPage", 1600, 1000);
    assert_eq!(lower[0], same[0]);
    assert_eq!(lower[1].0 - same[1].0, 600);
}
