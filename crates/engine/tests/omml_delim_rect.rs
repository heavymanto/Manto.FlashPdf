// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or
// modify it under the terms of the GNU Affero General Public
// License, version 3, as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the delimiter rect (T31q-C, the cases-zone flow):
//! LibreOffice's formula box around an `m:d` is the content rooms
//! INFLATED by ~10% vertically - 5% of the content height per
//! side, even split - and both the delimiter's cover target and
//! the zone line box read that rect. The parametric probes
//! (`TMP\t31\t31q-c\cover_probe.py`, `pad_probe.py`,
//! `v8_nary_probe.py`, `v13_probe.py`) measure the bottom pad of
//! the golden's own Formula clip at 4.8-5.3% of the content
//! height across seven zones (one plain row 0.66/13.29, two rows
//! 1.36/27.69, with scripts 1.65/31.08, with an nary 2.26/46.92,
//! the real cases zone 2.55/50.28 - and the real zone's unclamped
//! top pad 2.57 = 5.11%, the even split), the SAME clip with and
//! without `m:grow` (v13), and two side-by-side naries sharing
//! one clip (v10 - a union of the rect, never additive). The flat
//! zones keep the exact 13.82 box of T31f (no `m:d`, no
//! inflation) - the rect belongs to the delimiter node.
//!
//! The fixture: two plain rows at 12 pt on the gap-0 probe faces.
//! Content rooms [10.693, 16.935] (span 27.628); the rect
//! [12.075, 18.316] (the 5% pad 1.381 per side). The zone line
//! baseline lands at 720 + round(12.075 x 20) = 961 (the
//! rooms-only reading gives 934) and the parenthesis covers the
//! rect plus the 0.1-em margins: y_size = (30.391 + 2.4) / 1.125
//! = 29.15 (the rooms-only reading gives 26.7).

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

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The two-row cases fixture: `m:d` around `m:m`, plain `x` rows.
const ZONE: &str = concat!(
    "<w:p><m:oMath><m:d><m:e><m:m>",
    "<m:mr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:mr>",
    "<m:mr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:mr>",
    "</m:m></m:e></m:d></m:oMath></w:p>",
);

/// The rect enters the zone line box: the line baseline is
/// 720 + round(12.075 x 20) = 961, not the rooms-only 934 - the
/// 5%-per-side inflation of the delimiter rect (the measured
/// bottom pads of the golden's Formula clips, 4.8-5.3% of the
/// content height across seven zones).
#[test]
fn the_delimiter_rect_inflates_the_line_box() {
    let dir = TempDir::new("delim-rect-box");
    let composed = compose(&dir, ZONE);
    assert_eq!(composed.document.pages.len(), 1, "one page");
    assert_eq!(
        composed.document.pages[0].lines.len(),
        1,
        "the math paragraph is one line"
    );
    let baseline = composed.document.pages[0].lines[0].baseline_tw.get();
    assert_eq!(
        baseline, 961,
        "the rect at 5% per side (the rooms-only reading gives 934)"
    );
}

/// The cover target reads the rect SHRUNK by one rect-border per
/// side - the measured law (the errata of part 1: my probe
/// analysis had divided the v1 y_size by the BRACE span, but v1
/// carries PARENTHESES - the glyph mix-up behind the false
/// "coincidence"): across five zones LibreOffice's cover ink =
/// the rect - 1.2 pt at the 12 pt parent (v1 29.22, the real
/// cases zone 54.14, v8 50.32, v11 13.51, v5 45.04, all within
/// 0.1 of rect - 2 x 0.05 em x parent). y_size = (30.391 - 1.2) /
/// 1.125 = 25.95 (the rect+margin reading of part 1 gave 29.15).
#[test]
fn the_cover_target_reads_the_inflated_rect() {
    let dir = TempDir::new("delim-rect-cover");
    let composed = compose(&dir, ZONE);
    let page = &composed.document.pages[0];
    let math = &page.lines[0].math[0];
    let paren = math
        .atoms
        .iter()
        .find(|atom| atom.text == '(')
        .expect("the opening parenthesis");
    assert!(
        (paren.y_size_pt - 25.95).abs() < 1e-9,
        "the cover over the rect minus the border: {}",
        paren.y_size_pt
    );
}
