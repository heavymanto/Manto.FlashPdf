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

/// The 80 lines of the second section, with `opening` before the fifth.
fn second_body(opening: &str) -> String {
    let line = |content: &str| format!(r#"<w:p>{content}<w:r><w:t>AB</w:t></w:r></w:p>"#);
    line("").repeat(4) + &line(opening) + &line("").repeat(75)
}

/// The first and last baseline of the pages of a document whose second
/// section has the given type, margins, header distance and references.
fn pages(kind: &str, [top, bottom, header]: [i32; 3], refs: &str, body: &str) -> Vec<(i32, i32)> {
    let dir = TempDir::new("continuous-page");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let section = |kind: &str, [top, bottom, header]: [i32; 3]| {
        format!(
            concat!(
                r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
                r#"<w:pgMar w:top="{}" w:right="1000" w:bottom="{}" w:left="1000" w:header="{}"/>"#,
                r#"</w:sectPr>"#
            ),
            kind, top, bottom, header
        )
    };
    let body = format!(
        r#"<w:p><w:pPr>{}</w:pPr><w:r><w:t>AB</w:t></w:r></w:p>{}"#,
        section(HEADER, PAGE),
        body
    );
    let kind = format!(r#"{refs}<w:type w:val="{kind}"/>"#);
    let part = concat!(
        r#"<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:p><w:r><w:t>AB</w:t></w:r></w:p></w:hdr>"#
    );
    let spec = DocxSpec::a4(&[])
        .with_header(part)
        .with_extra_body(&body)
        .with_sectpr(&section(&kind, [top, bottom, header]));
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

const PAGE: [i32; 3] = [1400, 1000, 500];
const HEADER: &str = r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#;
const PAGE_BREAK: &str = r#"<w:r><w:br w:type="page"/></w:r>"#;
const BREAK_BEFORE: &str = r#"<w:pPr><w:pageBreakBefore/></w:pPr>"#;

#[test]
fn a_continuous_section_keeps_the_vertical_margins_of_the_page() {
    let body = second_body("");
    let same = pages("continuous", PAGE, "", &body);
    assert!(same.len() > 1);
    for page in [[2000, 1000, 500], [1400, 3000, 500], [1000, 2000, 300]] {
        assert_eq!(pages("continuous", page, "", &body), same);
        assert_eq!(pages("continuous", page, HEADER, &body), same);
    }
}

#[test]
fn a_hard_break_turns_to_the_page_of_a_section_with_its_own_header() {
    for opening in [PAGE_BREAK, BREAK_BEFORE] {
        let body = second_body(opening);
        let kept = pages("continuous", PAGE, "", &body);
        assert_eq!(pages("continuous", [2000, 1000, 300], "", &body), kept);
        let own = pages("continuous", [2000, 1000, 300], HEADER, &body);
        assert_eq!((own[0].0, own[1].0), (kept[0].0, kept[1].0 - 200));
    }
}

#[test]
fn a_next_page_section_brings_its_own_margins() {
    let body = second_body("");
    let same = pages("nextPage", PAGE, "", &body);
    let higher = pages("nextPage", [2000, 1000, 300], "", &body);
    assert_eq!(higher[0], same[0]);
    assert_eq!(higher[1].0 - same[1].0, -200);
}

/// Every line of a document of two sections as (page, left edge, right edge)
/// of its text: the second section starts after one paragraph and has the
/// side margins `second`; `turn` opens its second paragraph.
fn edges(first: i32, second: i32, refs: &str, turn: &str) -> Vec<(usize, i32, i32)> {
    let dir = TempDir::new("continuous-sides");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let section = |side: i32, refs: &str| {
        format!(
            concat!(
                r#"<w:sectPr>{}<w:type w:val="continuous"/><w:pgSz w:w="11906" w:h="16838"/>"#,
                r#"<w:pgMar w:top="1000" w:right="{}" w:bottom="1000" w:left="{}" w:header="0"/>"#,
                r#"</w:sectPr>"#
            ),
            refs, side, side
        )
    };
    let paragraph = |ppr: &str, opening: &str| {
        let text = "ABAB ".repeat(60);
        format!(
            r#"<w:p><w:pPr>{ppr}</w:pPr>{opening}<w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
        )
    };
    let body = paragraph(&section(first, ""), "") + &paragraph("", "") + &paragraph("", turn);
    let part = concat!(
        r#"<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:p/></w:hdr>"#
    );
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_sectpr(&section(second, refs));
    if !refs.is_empty() {
        spec = spec.with_header(part);
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let pages = composed.document.pages.iter().enumerate();
    let lines =
        pages.flat_map(|(page, content)| content.lines.iter().map(move |line| (page, line)));
    lines
        .filter(|(_, line)| !line.runs.is_empty())
        .map(|(page, line)| {
            let glyphs = line.runs.iter().flat_map(|run| &run.glyphs);
            let width_pt: f64 = glyphs.map(|glyph| glyph.advance_pt).sum();
            let left = line.runs[0].x_tw.get();
            (page, left, left + (width_pt * 20.0) as i32)
        })
        .collect()
}

/// The left edge and the longest reach of the lines of a page.
fn reach(edges: &[(usize, i32, i32)], page: usize) -> (i32, i32) {
    let own = edges.iter().filter(|edge| edge.0 == page);
    let left = own.clone().map(|edge| edge.1).min().expect("a line");
    (left, own.map(|edge| edge.2).max().expect("a line"))
}

#[test]
fn a_continuous_section_keeps_the_side_margins_of_the_page() {
    // `sonda456.py`, `sonda457.py`.
    for (first, second) in [(2000, 1000), (1000, 2000)] {
        for refs in ["", HEADER] {
            assert_eq!(
                edges(first, second, refs, ""),
                edges(first, first, refs, "")
            );
        }
        let turned = edges(first, second, "", PAGE_BREAK);
        assert_eq!(turned, edges(first, first, "", PAGE_BREAK));
    }
}

#[test]
fn a_hard_break_turns_to_the_side_margins_of_a_section_with_its_own_header() {
    for (first, second) in [(2000, 1000), (1000, 2000)] {
        let turned = edges(first, second, HEADER, PAGE_BREAK);
        let kept = edges(first, first, HEADER, PAGE_BREAK);
        let own = edges(second, second, HEADER, PAGE_BREAK);
        assert_eq!(reach(&turned, 0), reach(&kept, 0));
        assert_eq!(reach(&turned, 1), reach(&own, 1));
    }
}
