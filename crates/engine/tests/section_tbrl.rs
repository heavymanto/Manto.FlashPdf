// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBRLPAGE (R-18): a section with `w:textDirection w:val="tbRl"` is the
//! upright page of its swapped sides, turned clockwise (`sonda548.py`).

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
            r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn rpr() -> &'static str {
    concat!(
        r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
    )
}

/// The rendered lines of page 1: (text, x, baseline).
fn lines(composed: &engine::Composed) -> Vec<(String, i32, i32)> {
    let fonts = &composed.document.fonts;
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            let mut text = String::new();
            for run in &line.runs {
                for glyph in &run.glyphs {
                    text.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
            (text, line.runs[0].x_tw.get(), line.baseline_tw.get())
        })
        .collect()
}

fn par(ppr: &str, text: &str) -> String {
    format!(
        "<w:p><w:pPr>{ppr}</w:pPr><w:r>{}<w:t>{text}</w:t></w:r></w:p>",
        rpr()
    )
}

const TURNED: &str = concat!(
    r#"<w:pgSz w:w="16838" w:h="11906"/><w:pgMar w:top="1800" w:right="1440" w:bottom="1700""#,
    r#" w:left="1300" w:header="851" w:footer="992" w:gutter="0"/><w:textDirection w:val="tbRl"/>"#,
);
const UPRIGHT: &str = concat!(
    r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1700" w:bottom="1300""#,
    r#" w:left="1800" w:header="851" w:footer="992" w:gutter="0"/>"#,
);

fn compose(body: &str, last_section: &str) -> engine::Composed {
    let dir = TempDir::new("tbrl-page");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_sectpr(&format!("<w:sectPr>{last_section}</w:sectPr>"));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn words(count: usize) -> String {
    vec!["word"; count].join(" ")
}

#[test]
fn a_turned_page_is_the_upright_one_seen_from_the_side() {
    let body = par("", &words(60)) + &par(r#"<w:jc w:val="right"/>"#, "end");
    let (upright, turned) = (compose(&body, UPRIGHT), compose(&body, TURNED));
    let page = &turned.document.pages[0];
    assert_eq!((page.width_tw.get(), page.height_tw.get()), (16838, 11906));
    assert!(page.lines.iter().all(|line| line.rotated && line.downward));
    let mut expected = lines(&upright);
    for (_, x, y) in &mut expected {
        (*x, *y) = (16838 - *y, *x);
    }
    assert!(expected.len() > 3, "the text wraps");
    assert_eq!(lines(&turned), expected);
}

#[test]
fn a_section_that_turns_the_text_opens_a_page() {
    // The swapped sides of the first are the ones of the second.
    let first = format!("<w:sectPr>{TURNED}</w:sectPr>");
    let body = par("", "one") + &par(&first, "two") + &par("", "three");
    let composed = compose(&body, &format!(r#"<w:type w:val="continuous"/>{UPRIGHT}"#));
    let pages = &composed.document.pages;
    let turned: Vec<bool> = pages.iter().map(|page| page.lines[0].rotated).collect();
    assert_eq!(turned, [true, false]);
}

#[test]
fn a_turned_section_with_more_than_text_stays_horizontal_and_says_so() {
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="2000" w:type="dxa"/></w:tblPr><w:tblGrid>"#,
            r#"<w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:tcPr/>{}</w:tc></w:tr></w:tbl>"#,
        ),
        par("", "cell")
    );
    let says = |composed: &engine::Composed| {
        format!("{:?}", composed.decision).contains("w:textDirection")
    };
    let plain = compose(&par("", "one"), TURNED);
    assert!(!says(&plain));
    let mixed = compose(&(par("", "one") + &table), TURNED);
    assert!(says(&mixed));
    assert!(
        mixed.document.pages[0]
            .lines
            .iter()
            .all(|line| !line.rotated)
    );
}
