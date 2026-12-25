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

//! The top and bottom borders of the header and footer paragraphs (law
//! L-HFRULE, R-33). A border takes `space + sz/8` pt above or below the
//! text, its stroke at the outer edge; equal borders of adjacent
//! paragraphs join. ERRATA of the L4-088 reading, which put the top rule
//! below the text: the reference draws it above (L4-105, L4-112, L5-172).
//!
//! Fixture arithmetic (probe face at 11 pt): ascent 176 tw, descent 44,
//! single 220; `w:footer` 360 closes the footer at 16478.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The footer paragraph of L4-088: a top border sz=4 space=8 in
/// the footer's own paragraph properties.
const FOOTER_WITH_TOP_RULE: &str = concat!(
    r#"<?xml version="1.0"?><w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:p><w:pPr><w:pBdr><w:top w:val="single" w:sz="4" w:space="8" w:color="0046AD"/></w:pBdr>"#,
    r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
    r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr>"#,
    r#"<w:t>ftr</w:t></w:r></w:p></w:ftr>"#,
);

const STYLES: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
    r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>"#,
    r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
    r#"<w:name w:val="Normal"/></w:style></w:styles>"#,
);

fn spec() -> DocxSpec {
    DocxSpec::a4(&[r#"<w:p><w:r><w:t>body</w:t></w:r></w:p>"#])
        .with_styles(STYLES)
        .with_footer(FOOTER_WITH_TOP_RULE)
        .with_sectpr(concat!(
            r#"<w:sectPr><w:footerReference w:type="default" r:id="rIdF1"/>"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ))
}

#[test]
fn a_footer_top_border_draws_a_rule_above_the_footer_line() {
    let dir = TempDir::new("ftr-top-rule");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec()));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    // Baseline 16434, less the ascent, 160 of space and 10 of stroke.
    let rules = &composed.document.pages[0].rules;
    assert!(
        rules.iter().any(|rule| rule.top_tw.get() == 16088),
        "the footer top border must draw at 16088 tw: {:?}",
        rules.iter().map(|r| r.top_tw.get()).collect::<Vec<_>>()
    );
}

/// The baselines and the rule tops of a page whose header opens at 600 and
/// whose footer closes at 16238, around a one-line body.
fn page(part: &str, paragraphs: &str) -> (Vec<i32>, Vec<i32>) {
    let dir = TempDir::new("hf-rule");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let (tag, reference) = match part {
        "header" => (
            "hdr",
            r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
        ),
        _ => (
            "ftr",
            r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#,
        ),
    };
    let xml = format!(
        r#"<?xml version="1.0"?><w:{tag} xmlns:w="{}">{paragraphs}</w:{tag}>"#,
        support::W_NS
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&bordered("body", ""))
        .with_styles(STYLES);
    let spec = match part {
        "header" => spec.with_header(&xml),
        _ => spec.with_footer(&xml),
    };
    let spec = spec.with_sectpr(&format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="600" w:footer="600" w:gutter="0"/></w:sectPr>"#
        ),
        reference
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    let mut baselines: Vec<i32> = page
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .collect();
    baselines.sort_unstable();
    let rules = page.rules.iter().map(|rule| rule.top_tw.get()).collect();
    (baselines, rules)
}

/// A paragraph with a 2.25 pt border, 1 pt away, on each named side: each
/// takes 65 tw.
fn bordered(text: &str, sides: &str) -> String {
    let borders: String = sides
        .split_whitespace()
        .map(|side| format!(r#"<w:{side} w:val="single" w:sz="18" w:space="1" w:color="auto"/>"#))
        .collect();
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pBdr>{}</w:pBdr><w:spacing w:before="0" w:after="0"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr>"#,
            r#"<w:t>{}</w:t></w:r></w:p>"#
        ),
        borders, text
    )
}

#[test]
fn a_header_border_takes_its_room() {
    assert_eq!(
        page("header", &bordered("AB", "top")),
        (vec![841, 1061], vec![600])
    );
    assert_eq!(
        page("header", &bordered("AB", "bottom")),
        (vec![776, 1061], vec![840])
    );
}

#[test]
fn a_footer_border_takes_its_room() {
    let (baselines, rules) = page("footer", &bordered("AB", "top"));
    assert_eq!(baselines.last(), Some(&16194));
    assert_eq!(rules, [16194 - 176 - 65]);
    let (baselines, rules) = page("footer", &bordered("AB", "bottom"));
    assert_eq!(baselines.last(), Some(&16129));
    assert_eq!(rules, [16129 + 44 + 20]);
}

#[test]
fn equal_borders_of_adjacent_paragraphs_join() {
    let two = format!("{}{}", bordered("AB", "top"), bordered("CD", "top"));
    assert_eq!(page("header", &two), (vec![841, 1061, 1281], vec![600]));
    let mixed = format!("{}{}", bordered("AB", ""), bordered("CD", "top"));
    assert_eq!(page("header", &mixed), (vec![776, 1061, 1281], vec![820]));
}
