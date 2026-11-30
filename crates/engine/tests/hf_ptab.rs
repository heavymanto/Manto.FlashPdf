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

//! L1 tests of the positional tab in the header/footer parts
//! (DOCX-NEW campaign, causa 3a HF-TAB - law L-PTAB measured on the
//! L3-28 golden master): a `w:ptab` SEGMENTS the line of a part -
//! the text before it flows from the line origin, the text after a
//! `center` ptab sits centered on the text filo, the text after a
//! `right` ptab ends at the filo's right edge. The ptab itself
//! renders nothing. The census (`TMP\docx-new\census_ptab.py`): 11
//! instances over 4 documents, header/footer parts ONLY,
//! `relativeTo=margin` with `center`/`right` alignment - zero
//! instances in every certified corpus, so the law lives in the
//! part composition alone.
//!
//! The probe-face numbers, frozen by the T20a fixtures: A = 176 at
//! 11 pt; header anchor 360, so the single part line sits at
//! baseline 536. A4 with the 720 tw margins: the part box is
//! 10466 tw wide at box left 720. The probe letters advance 110 tw
//! at 11 pt, so "aaaa" is 440, "bbbbbb" 660 and "cccccccc" 880 tw
//! wide: the center segment starts at 720 + (10466 - 660) / 2 =
//! 5623, the right one at 720 + 10466 - 880 = 10306.
//!
//! RED stage: runtime - today every ptab drops with the honest
//! `Other(w:ptab)` reason and the three texts glue onto one
//! concatenated line (the 722 / 1162 / 1822 shape).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderPage;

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

/// One positional-tab run (`relativeTo=margin`, the given
/// alignment).
fn ptab(alignment: &str) -> String {
    format!(
        r#"<w:r>{}<w:ptab w:relativeTo="margin" w:alignment="{}" w:leader="none"/></w:r>"#,
        RPR, alignment
    )
}

/// One text run of the probe face.
fn text_run(text: &str) -> String {
    format!(
        r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#,
        RPR, text
    )
}

/// A `w:hdr` part wrapping the given inner XML.
fn hdr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">{inner}</w:hdr>"#,
        support::W_NS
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

/// The x origins, left to right, of the part line at the baseline.
fn line_xs(page: &RenderPage, baseline: i32) -> Vec<i32> {
    page.lines
        .iter()
        .find(|line| line.baseline_tw.get() == baseline)
        .unwrap_or_else(|| panic!("no part line at baseline {baseline}"))
        .runs
        .iter()
        .map(|run| run.x_tw.get())
        .collect()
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
fn three_segments_header_places_center_and_right() {
    // The campaign shape (L3-28): pre / ptab center / mid / ptab
    // right / post on ONE part line. The pre flows from the line
    // origin (the +2 tw calibration of the emission law), the mid
    // segment centers on the filo ((10466 - 660) / 2 = 4903 from
    // the box left), the post ends at the filo's right edge
    // (10466 - 880 = 9586).
    let dir = TempDir::new("hf-ptab-3seg");
    let header = hdr(&format!(
        concat!(
            r#"<w:p>{}{}{}{}{}</w:p>"#,
        ),
        text_run("aaaa"),
        ptab("center"),
        text_run("bbbbbb"),
        ptab("right"),
        text_run("cccccccc"),
    ));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the modeled ptab discharges the honest reason"
    );
    let xs = line_xs(&composed.document.pages[0], 536);
    assert_eq!(
        xs,
        vec![722, 5623, 10306],
        "pre at the line origin, mid centered on the filo, post at the right edge"
    );
}

#[test]
fn leading_ptab_composes_on_the_pilcrow_line() {
    // A ptab in head position: the pre is empty, so the line base
    // is the pilcrow (zero glyphs) and the centered segment anchors
    // on it - one run at 5623.
    let dir = TempDir::new("hf-ptab-lead");
    let header = hdr(&format!(
        concat!(r#"<w:p>{}{}</w:p>"#,),
        ptab("center"),
        text_run("bbbbbb"),
    ));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let xs = line_xs(&composed.document.pages[0], 536);
    assert_eq!(xs, vec![5623], "the centered segment rides the pilcrow line");
}

#[test]
fn body_ptab_stays_honest() {
    // The law owns the header/footer parts only: in the body a
    // modeled ptab keeps an honest reason at the carrying block
    // (the text still composes - the chunk renders nothing, like
    // every unmodeled position shift). Zero instances in the park
    // census, so the reason is the whole contract.
    let dir = TempDir::new("hf-ptab-body");
    let body = format!(
        concat!(
            r#"<w:p>{}{}{}</w:p>"#,
        ),
        text_run("aaaa"),
        ptab("center"),
        text_run("bbbbbb"),
    );
    let spec = base(&[]).with_extra_body(&body);
    let composed = compose(&dir, &spec);
    let found = reasons(&composed);
    assert!(
        found.iter().any(|reason| reason.contains("w:ptab in body")),
        "the body ptab reports its own honest reason, found: {found:?}"
    );
}

#[test]
fn unknown_relative_to_stays_honest() {
    // Vocabulary pin: `relativeTo=indent` (or any value outside
    // margin) never enters the law - the parser keeps the honest
    // `Other(w:ptab)` at the part name and the text still composes.
    let dir = TempDir::new("hf-ptab-vocab");
    let header = hdr(&format!(
        concat!(
            r#"<w:p>{}"#,
            r#"<w:r>{}<w:ptab w:relativeTo="indent" w:alignment="center" w:leader="none"/></w:r>"#,
            r#"{}"#,
            r#"</w:p>"#,
        ),
        text_run("aaaa"),
        RPR,
        text_run("bbbbbb"),
    ));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    let found = reasons(&composed);
    assert!(
        found
            .iter()
            .any(|reason| reason.contains("w:ptab") && reason.contains("word/header1.xml")),
        "the out-of-vocabulary ptab keeps the parser reason, found: {found:?}"
    );
}
