// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the VML textbox placement inside header/footer parts
//! (DOCX-NEW campaign, causa 3c HF-TXBX - law L-HFTXBX, measured on
//! the L5-74 golden master and the `taratura-3c` probe): a textbox
//! anchored in a part paragraph composes with the body's own box law
//! (`compose_textbox` verbatim - the insets, the wrap width, the
//! first baseline at the top inset) and places page-absolute on
//! every page of the section: **H = the page left margin plus the
//! VML margin-left, V = the anchor paragraph's BASELINE plus the
//! VML margin-top** (the header golden reads 46,66 - 33 + 3,6 =
//! 17,26 pt; the footer probe moved the box by exactly the offset
//! delta from the bottom-anchored carrier's baseline). The carrier
//! paragraph keeps its pilcrow line when the anchor is its only
//! content (the body law).
//!
//! The probe-face numbers, frozen by the T20a fixtures: A = 176 at
//! 11 pt; header anchor 360 (the carrier's pilcrow baseline at 536),
//! footer anchor 16478 (the carrier's baseline at 16478 - 44 =
//! 16434). A4 with the 720 tw margins: text left 720. The fixture
//! shape sits at (100 pt, 20 pt), 120 x 60 pt, the Word default
//! insets (144/72/144/72 tw): the box lands at x = 720 + 2000 =
//! 2720, the header box top at 536 + 400 = 936, the footer box top
//! at 16434 + 400 = 16834; the first line's box-relative baseline
//! sits at the top inset (72) and its first run at the left inset
//! plus the +2 tw emission calibration (146).
//!
//! RED stage: runtime - today a textbox in a part falls to the
//! generic image arm (the honest `image in header/footer` reason and
//! a pilcrow line, no box).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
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

/// The VML shape of the fixtures: absolute at (100 pt, 20 pt), 120 x
/// 60 pt, the Word default insets.
const SHAPE_STYLE: &str =
    "position:absolute;margin-left:100pt;margin-top:20pt;width:120pt;height:60pt";

/// One `w:pict` VML textbox carrying one probe-face paragraph.
fn pict_textbox(text: &str) -> String {
    format!(
        concat!(
            r#"<w:pict><v:shape style="{}">"#,
            r#"<v:textbox>"#,
            r#"<w:txbxContent>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict>"#,
        ),
        SHAPE_STYLE, RPR, text
    )
}

/// A `w:hdr`/`w:ftr` part wrapping the given inner XML, with the VML
/// namespace the fixture needs.
fn part(root: &str, inner: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:{} xmlns:w="{}""#,
            r#" xmlns:v="urn:schemas-microsoft-com:vml">{}</w:{}>"#,
        ),
        root,
        support::W_NS,
        inner,
        root
    )
}

fn base(paragraphs: &[&str]) -> DocxSpec {
    DocxSpec::a4(paragraphs).with_styles(&styles())
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The decision reasons as "Debug-of-feature@location" strings.
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

#[test]
fn header_textbox_places_on_the_anchor_paragraph_line_top() {
    // The measured law (L5-74 golden, re-read by L-ANCHOR-TXBX): the
    // box top sits at the anchor paragraph's first line BOX TOP (the
    // carrier's pilcrow line: box top 360, one 176 tw ascent above
    // its 536 baseline) plus the VML margin-top (20 pt = 400), the
    // box left at the page margin (720) plus the VML margin-left
    // (2000). The old pin read the BASELINE (936): the taratura-3c
    // probe measured only offset deltas - top and baseline shift
    // equally - and the golden's absolute (46,66 = 33 + 3,6 + 10,06)
    // reads the ¶ top plus the top inset plus the box's own
    // first-line ascent. The box lines are the body's own textbox
    // composition: the first baseline one effective ascent (176)
    // below the top inset (72, box relative), the first run at the
    // left inset plus the emission calibration (146).
    let dir = TempDir::new("hf-txbx-hdr");
    let header = part(
        "hdr",
        &format!(r#"<w:p><w:r>{}</w:r></w:p>"#, pict_textbox("aaaa")),
    );
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the composed part textbox discharges the honest reason, found: {:?}",
        reasons(&composed)
    );
    let page = &composed.document.pages[0];
    assert_eq!(page.textboxes.len(), 1, "one textbox on the page");
    let textbox = &page.textboxes[0];
    assert_eq!(textbox.x_tw.get(), 2720, "left margin + margin-left");
    assert_eq!(textbox.y_tw.get(), 760, "carrier line top + margin-top");
    assert_eq!(textbox.width_tw.get(), 2400);
    assert_eq!(textbox.height_tw.get(), 1200);
    assert_eq!(textbox.lines.len(), 1);
    assert_eq!(
        textbox.lines[0].baseline_tw.get(),
        248,
        "the top inset plus the first line's own ascent, box relative (L-ANCHOR-TXBX)"
    );
    assert_eq!(
        textbox.lines[0].runs[0].x_tw.get(),
        146,
        "left inset + the emission calibration, box relative"
    );
}

#[test]
fn footer_textbox_places_on_the_bottom_anchored_paragraph_line_top() {
    // The footer twin (the taratura-3c probe, re-read by
    // L-ANCHOR-TXBX): the anchor paragraph's line comes from the
    // bottom-anchored stack - the carrier's pilcrow baseline sits at
    // 16478 - D(44) = 16434, its line box top one 176 tw ascent
    // above (16258), so the box top lands at 16258 + 400 = 16658.
    let dir = TempDir::new("hf-txbx-ftr");
    let footer = part(
        "ftr",
        &format!(r#"<w:p><w:r>{}</w:r></w:p>"#, pict_textbox("bbbb")),
    );
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert_eq!(page.textboxes.len(), 1);
    let textbox = &page.textboxes[0];
    assert_eq!(textbox.x_tw.get(), 2720);
    assert_eq!(
        textbox.y_tw.get(),
        16658,
        "the bottom-anchored carrier line top + margin-top"
    );
    assert_eq!(
        textbox.lines[0].baseline_tw.get(),
        248,
        "the top inset plus the first line's own ascent (L-ANCHOR-TXBX)"
    );
}

#[test]
fn carrier_paragraph_keeps_its_pilcrow_line() {
    // The body law (the textbox does not consume a line; a paragraph
    // whose only segment is the anchor still needs its pilcrow so
    // the paragraph exists): the header's carrier line sits at the
    // ordinary first-line baseline 536.
    let dir = TempDir::new("hf-txbx-pilcrow");
    let header = part(
        "hdr",
        &format!(r#"<w:p><w:r>{}</w:r></w:p>"#, pict_textbox("aaaa")),
    );
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    let page = &composed.document.pages[0];
    let at_536 = page
        .lines
        .iter()
        .filter(|line| line.baseline_tw.get() == 536)
        .count();
    assert_eq!(
        at_536, 1,
        "the carrier's pilcrow line rides the ordinary part anchor"
    );
}

/// The box of `pict_textbox` in the line of its paragraph (no
/// `position` in the style), 100 x 30 pt.
fn box_in_line(text: &str) -> String {
    pict_textbox(text).replace(SHAPE_STYLE, "width:100pt;height:30pt")
}

#[test]
fn a_box_in_the_line_of_a_part_takes_its_room() {
    // L-VMLINLINE (R-43, `sonda594.py`); carriers L5-132, L5-145.
    let seat = |tag: &str, footer: bool, jc: &str| {
        let shape = box_in_line("aaaa");
        let inner = format!(
            r#"<w:p><w:pPr><w:jc w:val="{jc}"/></w:pPr><w:r>{shape}</w:r></w:p><w:p><w:r>{RPR}<w:t>bb</w:t></w:r></w:p>"#
        );
        let spec = base(&["Corpo"]);
        let spec = if footer {
            spec.with_footer(&part("ftr", &inner))
        } else {
            spec.with_header(&part("hdr", &inner))
        };
        let composed = compose(&TempDir::new(tag), &spec);
        let page = &composed.document.pages[0];
        assert_eq!(page.textboxes.len(), 1);
        let shape = &page.textboxes[0];
        let mut lines: Vec<i32> = page
            .lines
            .iter()
            .filter(|l| !l.runs.is_empty())
            .map(|l| l.baseline_tw.get())
            .collect();
        lines.sort_unstable();
        let line = if footer {
            lines[lines.len() - 1]
        } else {
            lines[0]
        };
        (shape.x_tw.get(), shape.y_tw.get(), line)
    };
    // The header starts at 360, the box is 600 high and keeps 180 on its
    // sides.
    assert_eq!(
        seat("hf-inline-h", false, "left"),
        (900, 360, 360 + 600 + 176)
    );
    // The footer ends at 16478 with a line of 220.
    assert_eq!(seat("hf-inline-f", true, "left"), (900, 16258 - 600, 16434));
    // The text area is 10466 wide, the box 2000.
    assert_eq!(
        seat("hf-inline-c", false, "center").0,
        720 + (10466 - 2000) / 2
    );
    assert_eq!(seat("hf-inline-r", false, "right").0, 720 + 10466 - 2180);
}
