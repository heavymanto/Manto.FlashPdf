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

//! L1 tests of the first/even header/footer variants (task T28d,
//! DOCK-ADV series, cause C-H1 - laws HF-L1/HF-L2 of the passo-0
//! verbale `TMP\t28\t28d\passo0\verbale-passo0.md`): the selection
//! of which part a page carries. Everything is observed through the
//! public compose result - the placed lines and the fallback
//! decision - never the engine internals.
//!
//! The probe-face numbers, frozen by the T20a fixtures: A = 176 and
//! D = 44 at 11 pt (sz 22), scaling linearly - 352/88 at sz 44,
//! 704/176 at sz 88. Header anchor 360, footer anchor 16838 - 360 =
//! 16478; the body top is 720, so a plain body line lands at 896
//! and one pushed under a clamp of 800 lands at 976.
//!
//! RED stage: runtime - the laws do not exist yet (every first/even
//! reference is an honest reason, nothing renders).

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

/// A `w:hdr` part wrapping the given inner XML.
fn hdr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">{inner}</w:hdr>"#,
        support::W_NS
    )
}

/// A `w:ftr` part wrapping the given inner XML.
fn ftr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">{inner}</w:ftr>"#,
        support::W_NS
    )
}

/// The probe `rPr` at the given half-point size.
fn rpr(half_points: u32) -> String {
    format!(
        concat!(
            r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="{}"/><w:szCs w:val="{}"/></w:rPr>"#,
        ),
        half_points, half_points
    )
}

/// One centered paragraph of a part at the given half-point size
/// (the size discriminates the variants: every baseline in this
/// suite is a function of it).
fn hf_para_at(half_points: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        rpr(half_points),
        text
    )
}

/// A `w:settings` part wrapping the given inner XML.
fn settings(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:settings xmlns:w="{}">{inner}</w:settings>"#,
        support::W_NS
    )
}

/// A full sectPr with the given inner XML (references), top margin
/// and footer anchor; the header anchor stays 360.
fn sectpr(inner: &str, top: i32, footer_anchor: i32) -> String {
    format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="{}" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="{}" w:gutter="0"/></w:sectPr>"#,
        ),
        inner, top, footer_anchor
    )
}

/// The plain A4 sectPr of the builder default, for the override.
fn default_sectpr() -> String {
    sectpr("", 720, 360)
}

/// One paragraph per page: every paragraph but the last closes with
/// a hard page-break run.
fn paged_body(pages: &[&str]) -> String {
    let mut body = String::new();
    for (index, text) in pages.iter().enumerate() {
        let br = if index + 1 == pages.len() {
            ""
        } else {
            r#"<w:r><w:br w:type="page"/></w:r>"#
        };
        body.push_str(&format!(
            concat!(r#"<w:p><w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>{}</w:p>"#,),
            RPR, text, br
        ));
    }
    body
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

/// Whether the page carries a line at the baseline.
fn has_line_at(page: &RenderPage, baseline: i32) -> bool {
    page.lines
        .iter()
        .any(|line| line.baseline_tw.get() == baseline)
}

// --- HF-L1: the first variant ---------------------------------------------

#[test]
fn first_header_replaces_the_default_on_the_title_page() {
    // `w:titlePg` with a `first` reference: page 1 carries the first
    // variant (sz 44, baseline 360 + 352 = 712) and its extent
    // clamps the text area (800), pushing the body to 976; page 2
    // carries the default variant (536) with the body back at 896.
    // The old honest reason is gone: the decision is Convert.
    let dir = TempDir::new("hf-first-hdr");
    let spec = base(&[])
        .with_extra_body(&paged_body(&["prima", "seconda"]))
        .with_sectpr(&sectpr(
            concat!(
                r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
                r#"<w:headerReference w:type="first" r:id="rIdH2"/>"#,
                r#"<w:titlePg/>"#,
            ),
            720,
            360,
        ))
        .with_header(&hdr(&hf_para_at(22, "D")))
        .with_header(&hdr(&hf_para_at(44, "P")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.pages.len(), 2);
    let first = &composed.document.pages[0];
    assert!(
        has_line_at(first, 712),
        "page 1 carries the first variant (sz 44)"
    );
    assert!(
        !has_line_at(first, 536),
        "page 1 does not carry the default variant"
    );
    assert!(
        has_line_at(first, 976),
        "the first-variant extent (clamp 800) pushes the body down"
    );
    let second = &composed.document.pages[1];
    assert!(has_line_at(second, 536), "page 2 carries the default");
    assert!(
        has_line_at(second, 896),
        "the default extent leaves the body at the margin top"
    );
}

#[test]
fn first_footer_replaces_the_default_on_the_title_page() {
    // The footer twin: the first variant (sz 44, D = 88) anchors at
    // 16478 - 88 = 16390 on page 1, the default (D = 44) at 16434 on
    // page 2.
    let dir = TempDir::new("hf-first-ftr");
    let spec = base(&[])
        .with_extra_body(&paged_body(&["prima", "seconda"]))
        .with_sectpr(&sectpr(
            concat!(
                r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#,
                r#"<w:footerReference w:type="first" r:id="rIdF2"/>"#,
                r#"<w:titlePg/>"#,
            ),
            720,
            360,
        ))
        .with_footer(&ftr(&hf_para_at(22, "D")))
        .with_footer(&ftr(&hf_para_at(44, "P")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.pages.len(), 2);
    let first = &composed.document.pages[0];
    assert!(
        has_line_at(first, 16390),
        "page 1 carries the first footer variant (sz 44)"
    );
    assert!(
        !has_line_at(first, 16434),
        "page 1 does not carry the default footer variant"
    );
    assert!(
        has_line_at(&composed.document.pages[1], 16434),
        "page 2 carries the default footer variant"
    );
}

/// Whether the title page and the page behind it carry the default
/// footer (sz 22, baseline 16478 - 44).
fn default_footer_on(references: &str) -> [bool; 2] {
    let dir = TempDir::new("hf-first-shared");
    let spec = base(&[])
        .with_extra_body(&paged_body(&["prima", "seconda"]))
        .with_sectpr(&sectpr(&format!("{references}<w:titlePg/>"), 720, 360))
        .with_header(&hdr(&hf_para_at(44, "P")))
        .with_header(&hdr(&hf_para_at(22, "D")))
        .with_footer(&ftr(&hf_para_at(22, "F")));
    let pages = compose(&dir, &spec).document.pages;
    assert_eq!(pages.len(), 2);
    [has_line_at(&pages[0], 16434), has_line_at(&pages[1], 16434)]
}

const DEFAULT_FOOTER: &str = r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#;
const FIRST_HEADER: &str = r#"<w:headerReference w:type="first" r:id="rIdH1"/>"#;
const DEFAULT_HEADER: &str = r#"<w:headerReference w:type="default" r:id="rIdH2"/>"#;

#[test]
fn a_first_header_alone_shares_the_default_footer() {
    // R-25 (L-FIRSTFOOT, the L4-111 shape): the section that brings
    // the first header and the default footer, and no default header,
    // shows that footer on its title page too.
    let shared = format!("{DEFAULT_FOOTER}{FIRST_HEADER}");
    assert_eq!(default_footer_on(&shared), [true, true]);
    // With a default header, or without the first one, it does not.
    let full = format!("{DEFAULT_HEADER}{DEFAULT_FOOTER}{FIRST_HEADER}");
    assert_eq!(default_footer_on(&full), [false, true]);
    assert_eq!(default_footer_on(DEFAULT_FOOTER), [false, true]);
}

// --- HF-L2: the even variant -----------------------------------------------

#[test]
fn even_header_renders_on_even_pages_with_the_flag() {
    // `w:evenAndOddHeaders` in the settings switches the even
    // references on: the physical page 2 carries the even variant
    // (sz 44, 712, clamp 800 pushing the body to 976), the odd
    // pages the default (536/896).
    let dir = TempDir::new("hf-even-on");
    let spec = base(&[])
        .with_extra_body(&paged_body(&["prima", "seconda", "terza"]))
        .with_settings(&settings(r#"<w:evenAndOddHeaders/>"#))
        .with_sectpr(&sectpr(
            concat!(
                r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
                r#"<w:headerReference w:type="even" r:id="rIdH2"/>"#,
            ),
            720,
            360,
        ))
        .with_header(&hdr(&hf_para_at(22, "D")))
        .with_header(&hdr(&hf_para_at(44, "E")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.pages.len(), 3);
    assert!(has_line_at(&composed.document.pages[0], 536));
    assert!(has_line_at(&composed.document.pages[0], 896));
    let even = &composed.document.pages[1];
    assert!(has_line_at(even, 712), "page 2 carries the even variant");
    assert!(
        has_line_at(even, 976),
        "the even-variant extent pushes the body down"
    );
    assert!(has_line_at(&composed.document.pages[2], 536));
    assert!(has_line_at(&composed.document.pages[2], 896));
}

#[test]
fn even_reference_without_the_flag_is_inert() {
    // The same fixture without the settings switch (the REN3 shape:
    // Word writes even references the settings never activate):
    // every page carries the default variant and NO honest reason -
    // the references are inert, as ECMA-376 wants.
    let dir = TempDir::new("hf-even-off");
    let spec = base(&[])
        .with_extra_body(&paged_body(&["prima", "seconda", "terza"]))
        .with_sectpr(&sectpr(
            concat!(
                r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
                r#"<w:headerReference w:type="even" r:id="rIdH2"/>"#,
            ),
            720,
            360,
        ))
        .with_header(&hdr(&hf_para_at(22, "D")))
        .with_header(&hdr(&hf_para_at(44, "E")));
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "an inert even reference reports nothing"
    );
    assert_eq!(composed.document.pages.len(), 3);
    for page in &composed.document.pages {
        assert!(has_line_at(page, 536), "every page carries the default");
        assert!(
            !has_line_at(page, 712),
            "the even variant never renders without the flag"
        );
    }
}

#[test]
fn even_references_inherit_per_type() {
    // The inheritance is per reference type, like the default one
    // (T20a law L1): section 1 declares the default and the even
    // references, the trailing section 2 declares none - its even
    // page (physical page 2) inherits the even variant (712, clamp
    // 800, body 976), its odd page the default (536/896).
    let dir = TempDir::new("hf-even-inherit");
    let sect1 = sectpr(
        concat!(
            r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
            r#"<w:headerReference w:type="even" r:id="rIdH2"/>"#,
        ),
        720,
        360,
    );
    let body = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">due</w:t></w:r>"#,
            r#"<w:r><w:br w:type="page"/></w:r></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">tre</w:t></w:r></w:p>"#,
        ),
        sect1, RPR, RPR
    );
    let spec = base(&["uno"])
        .with_extra_body(&body)
        .with_settings(&settings(r#"<w:evenAndOddHeaders/>"#))
        .with_sectpr(&default_sectpr())
        .with_header(&hdr(&hf_para_at(22, "D")))
        .with_header(&hdr(&hf_para_at(44, "E")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.pages.len(), 3);
    assert!(
        has_line_at(&composed.document.pages[0], 536),
        "page 1 (odd, section 1) carries the default"
    );
    let even = &composed.document.pages[1];
    assert!(
        has_line_at(even, 712),
        "page 2 (even, section 2) inherits the even variant"
    );
    assert!(has_line_at(even, 976), "the even extent pushes the body");
    assert!(has_line_at(&composed.document.pages[2], 536));
}

#[test]
fn first_variant_wins_over_even_on_the_first_page() {
    // A section whose first page is even, with titlePg and both a
    // first and an even reference: the first variant wins (the Word
    // precedence, zero real instances - hermetic choice declared in
    // the verbale). The even variant (sz 88, 1064) must NOT render
    // on page 2; the first one (sz 44, 712) does; page 3 is odd and
    // carries the default.
    let dir = TempDir::new("hf-first-vs-even");
    let body = format!(
        concat!(r#"<w:p><w:pPr>{}</w:pPr></w:p>"#, r#"{}"#,),
        default_sectpr(),
        paged_body(&["due", "tre"]),
    );
    let spec = base(&["uno"])
        .with_extra_body(&body)
        .with_settings(&settings(r#"<w:evenAndOddHeaders/>"#))
        .with_sectpr(&sectpr(
            concat!(
                r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
                r#"<w:headerReference w:type="first" r:id="rIdH2"/>"#,
                r#"<w:headerReference w:type="even" r:id="rIdH3"/>"#,
                r#"<w:titlePg/>"#,
            ),
            720,
            360,
        ))
        .with_header(&hdr(&hf_para_at(22, "D")))
        .with_header(&hdr(&hf_para_at(44, "P")))
        .with_header(&hdr(&hf_para_at(88, "E")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.pages.len(), 3);
    let even_first = &composed.document.pages[1];
    assert!(
        has_line_at(even_first, 712),
        "the section's first page carries the first variant"
    );
    assert!(
        !has_line_at(even_first, 1064),
        "the even variant yields to the first one on a title page"
    );
    assert!(
        has_line_at(&composed.document.pages[2], 536),
        "page 3 (odd) carries the default"
    );
}
