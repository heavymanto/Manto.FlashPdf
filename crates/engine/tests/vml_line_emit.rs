// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3 only, as published
// by the Free Software Foundation. See the GNU Affero General Public
// License for more details. You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 test of the plain `v:line` emission (law L-VLINE-EMIT, the
//! render half of the L-VLINE-WRAP delivery): a stroked, unwrapped,
//! horizontal `v:line` paints its stroke. The golden L5-200 draws
//! the yellow filet as `q 4 w 0 J 1 j 28.35 691.789 m 566.95
//! 691.789 l S Q` - a horizontal path of weight `strokeweight` at
//! the from-y, from the from-x to the to-x, color `strokecolor`.
//!
//! RED stage: runtime - the model keeps the stroke (the predecessor's
//! GREEN) but the placed page carries no freeform, so the stroke
//! never reaches the render and the assertion fails for the intended
//! reason.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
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

/// The L5-200 yellow filet: page-relative from x 28.35 pt to 566.95
/// pt, the stroke centre at y 100 pt, weight 4 pt, a plain stroked
/// line (no `w10:wrap`).
const YELLOW_LINE: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:line style="position:absolute;z-index:1;"##,
    r##"mso-position-horizontal-relative:page;mso-position-vertical-relative:page" "##,
    r##"from="28.35pt,100pt" to="566.95pt,100pt" strokecolor="#f1eb52" strokeweight="4pt"/>"##,
    r##"</w:pict></w:r></w:p>"##,
);

#[test]
fn a_plain_stroked_vline_paints_its_filet_on_the_page() {
    let dir = TempDir::new("vline-emit");
    let composed = compose(
        DocxSpec::a4(&["corpo"])
            .with_extra_body(YELLOW_LINE)
            .with_styles(&styles()),
        &dir,
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a plain stroked v:line is no fallback reason"
    );
    let page = &composed.document.pages[0];
    assert_eq!(
        page.freeforms.len(),
        1,
        "the stroke reaches the page as one open stroked path"
    );
    let line = &page.freeforms[0];
    assert!(line.fill.is_none(), "a line is never filled");
    assert_eq!(line.stroke_width_tw, Twips::new(80), "strokeweight 4pt");
    assert_eq!(
        line.subpaths,
        vec![vec![
            (Twips::new(0), Twips::new(0)),
            (Twips::new(10_772), Twips::new(0)),
        ]],
        "from x 28.35 pt to 566.95 pt: 538.6 pt = 10772 tw, a horizontal path"
    );
    assert_eq!(line.subpaths_closed, vec![false], "an open path");
    assert_eq!(line.x_tw, Twips::new(567), "from x 28.35 pt");
    assert_eq!(line.y_tw, Twips::new(2_000), "stroke centre at y 100 pt");
}
