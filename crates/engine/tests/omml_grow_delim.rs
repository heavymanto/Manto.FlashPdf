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

//! L1 tests of the grown delimiter geometry (T31d, Phase 2 of the
//! paper-quality series): the `m:d` with `m:grow` around a matrix -
//! the paper cases shape (06399 p2, probe
//! `TMP/t31/fase2/cases-probe.txt`) - measures TWO laws against the
//! golden master:
//!
//! - **L1, the flat room**: a scaled delimiter is a DRAWING, not a
//!   line-rhythm atom - it tracks its ink but never its flat hhea
//!   room (the pre-fix brace at 25.55 pt reserved `0.891 x 25.55` of
//!   ascent, ~7.4 pt of dead space above the ink per cases zone -
//!   the +22 pt drift of the paper pages);
//! - **L2, the natural width**: LibreOffice stretches the grown
//!   delimiter VERTICALLY ONLY (its brace is 6.62 pt wide at 65 pt
//!   tall); the x geometry - lsb, ink end, advance - stays at the
//!   parent size, the y geometry scales to cover the content plus
//!   the margins. The atom carries an explicit y scale (I-07
//!   amendment: `RenderMathAtom::y_size_pt`).
//!
//! ERRATA (T31q-C, the delimiter rect): the formula box around an
//! `m:d` is the content rooms INFLATED by 5% of the content height
//! per side - both the cover target and the zone line box read the
//! rect, and the delimiter ink is a drawing CLIPPED to it (the
//! golden's own Formula clip cuts the brace at the box), so the
//! cover margin's overshoot never extends the line box.
//!
//! Fixture arithmetic (the omml probes, 12 pt math, italic `b` ink
//! x [128,896] y [-256,1792] em/2048, regular `(` ink x [128,384] y
//! [-512,1792]): the two-row matrix anchors its FIRST ROW on the
//! line baseline (the T31e law: rows at 0 / +14.3390625). T31q-C:
//! the rooms [10.693359375 up, 16.934765625 down] inflate to the
//! rect [12.074765625 up, 18.316171875 down] (the 5% pad 1.3814
//! per side) + 2 x 0.1 em margins = 32.7909375 -> the y size
//! 29.15 pt at baseline 12.230078125 DOWN; the line box ascent is
//! the RECT 12.074765625 (the ink, clipped, never exceeds it) ->
//! baseline 961; the content starts at the natural brace ink end
//! 45 tw + G 50 -> the first `b` pen 80 tw from the zone ink
//! origin, zone width 170 tw.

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

/// The cases shape: `m:d` (grow, `(` only) around a two-row matrix
/// of `b`.
const ZONE_CASES: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:d><m:dPr><m:begChr m:val="("/><m:sepChr m:val=""/><m:endChr m:val=""/><m:grow/></m:dPr>"#,
    r#"<m:e><m:m>"#,
    r#"<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>"#,
    r#"<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>"#,
    r#"</m:m></m:e></m:d>"#,
    r#"</m:oMath>"#,
);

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

/// The zone of the single line of the single page.
fn zone(composed: &engine::Composed) -> &pdf_out::RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    assert_eq!(page.lines[0].math.len(), 1, "one zone per line");
    &page.lines[0].math[0]
}

/// L1 (with the T31q-C errata): the line box ascent is the RECT -
/// the content rooms inflated 5% per side - never the brace's
/// scaled font room, and never the cover ink (a drawing clipped to
/// the rect, like LibreOffice's own Formula clip).
#[test]
fn the_grown_delimiter_reserves_no_flat_room() {
    let dir = TempDir::new("grow-room");
    let composed = compose(&dir, &format!("<w:p>{ZONE_CASES}</w:p>"));
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let baseline = composed.document.pages[0].lines[0].baseline_tw.get();
    assert_eq!(
        baseline, 961,
        "the line box is the rect (12.0748 up), not the brace room or ink"
    );
}

/// L2: the x geometry stays at the parent size - the content starts
/// at the natural brace ink end (45 tw) plus G (50 tw), the first
/// `b` pen 80 tw from the zone ink origin, the zone 170 tw wide.
#[test]
fn the_grown_delimiter_keeps_its_natural_width() {
    let dir = TempDir::new("grow-width");
    let composed = compose(&dir, &format!("<w:p>{ZONE_CASES}</w:p>"));
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "brace, b, b");
    let brace = &math.atoms[0];
    assert_eq!(brace.text, '(', "the opening delimiter");
    assert_eq!(brace.size_pt, 12.0, "the x size stays the parent size");
    // The cover centers on the content's RECT shrunk by one
    // rect-border per side (T31g-3 + the T31q-C errata of part 1:
    // the cover ink = the rect - 2 x 0.05 em x parent, measured on
    // five zones): the rooms [10.693359375 up, 16.934765625 down]
    // inflate to the rect [12.074765625 up, 18.316171875 down],
    // the cover box = the rect - 1.8 per side -> the y size 25.95,
    // so the baseline sits 11.230078125 DOWN (every symmetric box
    // keeps the content center).
    assert!(
        (brace.baseline_pt - 11.230078125).abs() < 1e-9,
        "the cover centers on the content: {}",
        brace.baseline_pt
    );
    assert_eq!(
        math.atoms[1].x_tw.get() - math.atoms[0].x_tw.get(),
        80,
        "the b pen: the natural brace ink end (45) + G (50) - the cell's own lsb (15)"
    );
    assert_eq!(
        math.atoms[2].x_tw.get(),
        math.atoms[1].x_tw.get(),
        "the single column aligns the rows"
    );
    assert_eq!(math.width_tw.get(), 170, "the zone width");
}

/// The y scale of the stretched delimiter (I-07 amendment): 25.95 pt
/// from the cover target 29.191 pt (the content RECT - the rooms
/// inflated 5% per side - shrunk by one rect-border per side, the
/// measured law on five zones) over the 1.125 em ink height.
#[test]
fn the_stretched_delimiter_carries_its_y_scale() {
    let dir = TempDir::new("grow-yscale");
    let composed = compose(&dir, &format!("<w:p>{ZONE_CASES}</w:p>"));
    let math = zone(&composed);
    assert_eq!(
        math.atoms[0].y_size_pt, 25.95,
        "the vertical cover scale over the rect minus the border"
    );
    assert_eq!(
        math.atoms[1].y_size_pt, 12.0,
        "the plain atoms are unstretched"
    );
}

/// The matrix anchoring pin (the T31e law): the FIRST ROW rides the
/// line baseline, the second stacks below at the row pitch.
#[test]
fn the_matrix_first_row_rides_the_line_baseline() {
    let dir = TempDir::new("grow-rows");
    let composed = compose(&dir, &format!("<w:p>{ZONE_CASES}</w:p>"));
    let math = zone(&composed);
    assert!(
        (math.atoms[1].baseline_pt).abs() < 1e-9,
        "row 1 rides the line baseline: {}",
        math.atoms[1].baseline_pt
    );
    assert!(
        (math.atoms[2].baseline_pt - 14.3390625).abs() < 1e-9,
        "row 2 stacks below at the row pitch: {}",
        math.atoms[2].baseline_pt
    );
}
