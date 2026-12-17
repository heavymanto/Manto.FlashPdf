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

//! L1 tests of the footer top rule (DOCX-NEW campaign, L4-088
//! `Footer-CMAAddress`: `w:pBdr/w:top` sz=4 space=8 on the footer
//! paragraph). The rule is drawn by LibreOffice, so the footer must
//! carry it. Measured law (`TMP\l-ssim-088-005\verbale-passo0.md`,
//! probe `gen_footer.py`): `top = baseline + (asc + gap) + space +
//! w/2`, thickness `sz/8` pt, column extents as the body rules.
//!
//! Fixture arithmetic (probe face at 11 pt, as footer_after.rs):
//! ascent 176 tw + gap 0, single 220 tw; `w:footer` 360 -> anchor
//! 16478, descent 44 -> baseline 16434. Space 8 pt = 160 tw, sz 4 =
//! 0,5 pt = 10 tw thickness, half of it 5 tw. Top = 16434 + 176 +
//! 160 + 5 = 16775.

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
    let rules = &composed.document.pages[0].rules;
    assert!(
        rules.iter().any(|rule| rule.top_tw.get() == 16775),
        "the footer top border must draw at 16775 tw: {:?}",
        rules.iter().map(|r| r.top_tw.get()).collect::<Vec<_>>()
    );
}
