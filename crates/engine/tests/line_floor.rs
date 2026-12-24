// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! Line spacing below single (law L-LINEFLOOR, R-19 par. 6): the box is a
//! percent of the line, never less than half of it, in the body and in the
//! headers and footers alike.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (line 240 auto).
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

/// A header part with ONE paragraph carrying the given spacing; an
/// empty `text` writes the L4-106 shape (no run at all, the
/// paragraph's whole height is spacing).
fn para(line: i32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r>{}<w:t>{}</w:t></w:r></w:p>"#
        ),
        line, RPR, text
    )
}

/// The baselines of the first page, sorted.
fn baselines(name: &str, spec: DocxSpec) -> Vec<i32> {
    let dir = TempDir::new(name);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec.with_styles(&styles())));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let mut out: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .collect();
    out.sort_unstable();
    out
}

fn sect(reference: &str) -> String {
    format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="300" w:right="720" w:bottom="300" w:left="720""#,
            r#" w:header="200" w:footer="200" w:gutter="0"/></w:sectPr>"#
        ),
        reference
    )
}

#[test]
fn the_body_line_never_shrinks_below_half() {
    // The single is 220: half of it is 110, whatever the smaller rule.
    for line in [14, 60, 119, 120] {
        let body: String = ["AB", "CD", "EF"].iter().map(|t| para(line, t)).collect();
        let at = baselines("linefloor-body", DocxSpec::a4(&[]).with_extra_body(&body));
        let steps: Vec<i32> = at.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert_eq!(steps, [110, 110], "line {line}");
    }
}

#[test]
fn a_header_line_below_single_takes_its_percent_box() {
    // The header opens at 200: box 220, 183 (83%) or 110 (half), the text
    // at 80% of it; the body opens below.
    for (line, text, body) in [
        (240, 376, 596),
        (200, 345, 558),
        (120, 288, 486),
        (14, 288, 486),
    ] {
        let part = format!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">{}</w:hdr>"#,
            support::W_NS,
            para(line, "AB")
        );
        let at = baselines(
            "linefloor-header",
            DocxSpec::a4(&[])
                .with_header(&part)
                .with_extra_body(&para(240, "CD"))
                .with_sectpr(&sect(
                    r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
                )),
        );
        assert_eq!(at, [text, body], "line {line}");
    }
}

#[test]
fn a_footer_line_below_single_takes_its_percent_box() {
    // The footer closes at 16638; the text sits 20% of its box above. A
    // flat footer line leaves the body its full height.
    for (line, text) in [(240, 16594), (120, 16616), (14, 16616)] {
        let part = format!(
            r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">{}</w:ftr>"#,
            support::W_NS,
            para(line, "AB")
        );
        let body: String = (0..80).map(|_| para(240, "CD")).collect();
        let at = baselines(
            "linefloor-footer",
            DocxSpec::a4(&[])
                .with_footer(&part)
                .with_extra_body(&body)
                .with_sectpr(&sect(
                    r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#,
                )),
        );
        assert_eq!(at.last(), Some(&text), "line {line}");
    }
}
