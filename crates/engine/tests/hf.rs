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

//! L1 tests of the static header/footer (task T20a, campaign «50
//! uguali», cause C5 - laws L1-L5 of the passo-0 verbale): the
//! referenced parts compose and place on every page of their
//! section, the inheritance and titlePg rules decide which pages
//! carry them, and the extents clamp the text area. Everything is
//! observed through the public compose result - the placed lines
//! and the fallback decision - never the walk internals.
//!
//! T20b renders no field-carrying part (the honest `Feature::Field`
//! keeps com-09/tec-09 untouched); multi-line parts, first/even
//! references and images in parts are honest reasons, not output.
//!
//! Fixture arithmetic: A4 11906 x 16838, margins 720, header/footer
//! anchors 360. The probe face at 11 pt: A = 176 tw, D = 44 tw,
//! single 220; letters advance 5.5 pt, the space 2.75 pt. So:
//! - header baseline = 360 + 176 = 536, extent bottom 580 (no push:
//!   580 < 720, R-12 D1);
//! - footer baseline = 16838 - 360 - 44 = 16434, extent top 16258
//!   (no clamp: 16258 > 16118);
//! - body baseline = 720 + 176 = 896, one ¶ per 220 tw;
//! - the column is [720, 11186] = 10466 tw = 523.3 pt: a centered
//!   single letter (5.5 pt) starts at 720 + 2 + round(258.9 pt * 20) =
//!   5900 (T22g bias); at 9 pt (A = 144) the header baseline is 360 + 144 = 504
//!   and a centered letter (4.5 pt) starts at 5910.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderPage;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, glyph_id, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (the sect-break
/// pilcrow of the multi-section fixtures resolves through them).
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

/// The fixture styles plus the campaign header style `Intestazione`
/// (L7): basedOn Normal, after 0, single spacing, 9 pt.
fn styles_with_intestazione() -> String {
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
            r#"<w:style w:type="paragraph" w:styleId="Intestazione">"#,
            r#"<w:name w:val="header"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:rPr><w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr></w:style>"#,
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

/// One centered paragraph of a part with an explicit probe rPr (the
/// campaign shape: one ¶, `jc=center`).
fn hf_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        RPR, text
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

/// `n` six-letter words separated by single spaces.
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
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

/// The single run of the line at `baseline` (one run, one letter, by
/// construction of the fixtures).
fn single_run(page: &RenderPage, baseline: i32) -> &pdf_out::PlacedRun {
    let found = page
        .lines
        .iter()
        .find(|line| line.baseline_tw.get() == baseline)
        .unwrap_or_else(|| {
            panic!(
                "no line at {baseline}, the page carries {:?}",
                page.lines
                    .iter()
                    .map(|line| line.baseline_tw.get())
                    .collect::<Vec<i32>>()
            )
        });
    assert_eq!(found.runs.len(), 1, "the fixture line carries one run");
    &found.runs[0]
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

// --- L3/L4: the anchors -----------------------------------------------------

#[test]
fn header_and_footer_place_on_their_anchors() {
    // One centered "H" header and one centered "F" footer around one
    // body paragraph: three lines on one page, at 536, 896 and
    // 16434 - and the document converts (nothing unsupported).
    let dir = TempDir::new("hf-anchors");
    let spec = base(&["Corpo"])
        .with_header(&hdr(&hf_para("H")))
        .with_footer(&ftr(&hf_para("F")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert!(has_line_at(page, 896), "the body line must stay at 896");
    let header = single_run(page, 536);
    assert_eq!(header.x_tw.get(), 5900);
    assert_eq!(
        header
            .glyphs
            .iter()
            .map(|glyph| glyph.id)
            .collect::<Vec<_>>(),
        vec![glyph_id(&FaceSpec::probe(), 'H').expect("H maps")]
    );
    let footer = single_run(page, 16434);
    assert_eq!(footer.x_tw.get(), 5900);
    assert_eq!(
        footer
            .glyphs
            .iter()
            .map(|glyph| glyph.id)
            .collect::<Vec<_>>(),
        vec![glyph_id(&FaceSpec::probe(), 'F').expect("F maps")]
    );
}

// --- L5: the clamp ------------------------------------------------------------

#[test]
fn header_extent_pushes_the_body() {
    // Top margin 500 < header extent bottom 580: the first body
    // baseline moves from 500 + 176 = 676 (control, no header) to
    // 580 + 176 = 756; the header itself stays at 536.
    let dir = TempDir::new("hf-push");
    let control = base(&["Corpo"]).with_sectpr(&sectpr("", 500, 360));
    let control = compose(&dir, &control);
    assert!(has_line_at(&control.document.pages[0], 676));

    let dir = TempDir::new("hf-push-hf");
    let spec = base(&["Corpo"])
        .with_sectpr(&sectpr("", 500, 360))
        .with_header(&hdr(&hf_para("H")));
    let composed = compose(&dir, &spec);
    let page = &composed.document.pages[0];
    assert!(has_line_at(page, 536));
    assert!(
        has_line_at(page, 756),
        "the body must be pushed below the header extent"
    );
}

#[test]
fn footer_extent_clamps_the_body() {
    // Footer anchor 15000: the footer line sits at 16838 - 15000 -
    // 44 = 1794 and its extent top is 16838 - 15000 - 220 = 1618, so
    // five body paragraphs split 4 + 1 across two pages (the fit
    // test keeps baselines up to 1574). The control - same sectPr,
    // no footer part - keeps all five on one page.
    let dir = TempDir::new("hf-fclamp");
    let control = base(&["a", "b", "c", "d", "e"]).with_sectpr(&sectpr("", 720, 15000));
    let control = compose(&dir, &control);
    assert_eq!(control.document.pages.len(), 1);
    assert!(has_line_at(&control.document.pages[0], 1776));

    let dir = TempDir::new("hf-fclamp-hf");
    let spec = base(&["a", "b", "c", "d", "e"])
        .with_sectpr(&sectpr("", 720, 15000))
        .with_footer(&ftr(&hf_para("F")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.document.pages.len(), 2);
    let first = &composed.document.pages[0];
    assert!(has_line_at(first, 896) && has_line_at(first, 1556));
    assert!(!has_line_at(first, 1776), "the fifth line must move");
    assert!(has_line_at(first, 1794), "the footer line stays on page 1");
    let second = &composed.document.pages[1];
    assert!(has_line_at(second, 896));
    assert!(has_line_at(second, 1794), "the footer repeats on page 2");
}

// --- L2: titlePg ---------------------------------------------------------------

#[test]
fn title_page_suppresses_the_default_header_on_the_first_page() {
    // `w:titlePg`: page 1 carries no header line, page 2 (opened by
    // the hard page break) does; the body stays at 896 on both. The
    // flag is modeled - the decision is Convert.
    let dir = TempDir::new("hf-titlepg");
    let body = format!(
        concat!(
            r#"<w:p><w:r>{}<w:t xml:space="preserve">prima</w:t></w:r>"#,
            r#"<w:r>{}</w:r></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">seconda</w:t></w:r></w:p>"#,
        ),
        RPR, r#"<w:br w:type="page"/>"#, RPR
    );
    let spec = base(&[])
        .with_extra_body(&body)
        .with_sectpr(&sectpr("<w:titlePg/>", 720, 360))
        .with_header(&hdr(&hf_para("H")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.pages.len(), 2);
    let first = &composed.document.pages[0];
    assert!(
        !has_line_at(first, 536),
        "titlePg suppresses page 1's header"
    );
    assert!(has_line_at(first, 896));
    let second = &composed.document.pages[1];
    assert!(has_line_at(second, 536), "page 2 carries the header");
    assert!(has_line_at(second, 896));
}

// --- L1: the inheritance ---------------------------------------------------------

#[test]
fn section_without_references_inherits_the_previous_header() {
    // Section 1 references the header, section 2 (the trailing
    // sectPr, no references) inherits it: both pages carry the line
    // at 536. The sect-break pilcrow lands at 1116 on page 1.
    let dir = TempDir::new("hf-inherit");
    let sect1 = sectpr(
        r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
        720,
        360,
    );
    let body = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">due</w:t></w:r></w:p>"#,
        ),
        sect1, RPR
    );
    let spec = base(&["uno"])
        .with_extra_body(&body)
        .with_header(&hdr(&hf_para("H")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.document.pages.len(), 2);
    assert!(has_line_at(&composed.document.pages[0], 536));
    assert!(has_line_at(&composed.document.pages[1], 536));
}

#[test]
fn first_section_without_references_is_blank() {
    // The mirrored fixture: section 1 has no references (blank -
    // there is nothing to inherit), section 2's trailing sectPr
    // carries the reference and its pages show the header.
    let dir = TempDir::new("hf-blank-first");
    let body = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">due</w:t></w:r></w:p>"#,
        ),
        default_sectpr(),
        RPR
    );
    let spec = base(&["uno"])
        .with_extra_body(&body)
        .with_sectpr(&sectpr(
            r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
            720,
            360,
        ))
        .with_header(&hdr(&hf_para("H")));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.document.pages.len(), 2);
    assert!(
        !has_line_at(&composed.document.pages[0], 536),
        "a first section without references renders no header"
    );
    assert!(has_line_at(&composed.document.pages[1], 536));
}

// --- the honest reasons ------------------------------------------------------------

#[test]
fn field_in_footer_keeps_the_part_unrendered() {
    // T20b perimeter: a field-carrying footer renders nothing and
    // reports `Feature::Field` at the part location (com-09/tec-09
    // stay untouched). The body is unaffected.
    let dir = TempDir::new("hf-field");
    let footer = ftr(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="14"/><w:szCs w:val="14"/></w:rPr><w:t xml:space="preserve">Pagina </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>3</w:t></w:r></w:fldSimple></w:p>"#,
    );
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert!(
        reasons(&composed).contains(&"Field@word/footer1.xml".to_string()),
        "expected Field@word/footer1.xml, got {:?}",
        reasons(&composed)
    );
    let page = &composed.document.pages[0];
    assert!(!has_line_at(page, 16434));
    assert!(has_line_at(page, 896));
}

#[test]
fn multi_paragraph_footer_is_an_honest_reason() {
    // Two paragraphs in a footer are outside the perimeter (zero
    // instances in the campaign corpus): the honest reason, nothing
    // rendered.
    let dir = TempDir::new("hf-multi");
    let footer = ftr(&format!("{}{}", hf_para("riga uno"), hf_para("riga due")));
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert!(
        reasons(&composed)
            .contains(&"Other(\"multi-line header/footer\")@word/footer1.xml".to_string()),
        "expected the multi-line reason, got {:?}",
        reasons(&composed)
    );
    let page = &composed.document.pages[0];
    assert!(!has_line_at(page, 16434));
    assert!(has_line_at(page, 896));
}

#[test]
fn wrapping_footer_is_an_honest_reason() {
    // One paragraph, but 16 six-letter words measure 569.25 pt
    // against the 523.3 pt column: two broken lines, the same
    // multi-line reason.
    let dir = TempDir::new("hf-wrap");
    let footer = ftr(&hf_para(&words(16)));
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert!(
        reasons(&composed)
            .contains(&"Other(\"multi-line header/footer\")@word/footer1.xml".to_string()),
        "expected the multi-line reason, got {:?}",
        reasons(&composed)
    );
    assert!(!has_line_at(&composed.document.pages[0], 16434));
}

#[test]
fn first_or_even_reference_is_an_honest_reason() {
    // A `w:type="first"` reference (zero in the campaign corpus):
    // nothing renders anywhere - the section has no default header
    // and nothing to inherit - and the reason is honest.
    let dir = TempDir::new("hf-first-ref");
    let spec = base(&["Corpo"])
        .with_sectpr(&sectpr(
            r#"<w:headerReference w:type="first" r:id="rIdH1"/>"#,
            720,
            360,
        ))
        .with_header(&hdr(&hf_para("H")));
    let composed = compose(&dir, &spec);
    assert!(
        reasons(&composed)
            .contains(&"Other(\"first/even header reference\")@section 0".to_string()),
        "expected the first/even reason, got {:?}",
        reasons(&composed)
    );
    let page = &composed.document.pages[0];
    assert!(!has_line_at(page, 536));
    assert!(has_line_at(page, 896));
}

#[test]
fn image_in_header_is_an_honest_reason() {
    // An inline drawing inside a header part (the anchored logos of
    // com-10/mkt-10, T19 lacuna 1): the part renders nothing and the
    // reason names it. The image relationship lives in the part's
    // own rels.
    let dir = TempDir::new("hf-image");
    let header = format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr"#,
            r#" xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="{}" xmlns:a="{}" xmlns:pic="{}">"#,
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="630936" cy="190500"/>"#,
            r#"<wp:docPr id="1" name="Logo 1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdImg1"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="630936" cy="190500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r></w:p></w:hdr>"#,
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
        "http://schemas.openxmlformats.org/drawingml/2006/main",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    );
    let part_rels = concat!(
        r#"<?xml version="1.0"?><Relationships"#,
        r#" xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdImg1""#,
        r#" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image""#,
        r#" Target="media/logo.png"/></Relationships>"#,
    )
    .to_string();
    let mut spec = base(&["Corpo"]);
    spec.hf_parts.push(("word/header1.xml".to_string(), header));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), part_rels));
    spec.media
        .push(("word/media/logo.png".to_string(), flat_png(4, 4, 2, 0x80)));
    let composed = compose(&dir, &spec);
    assert!(
        reasons(&composed)
            .contains(&"Other(\"image in header/footer\")@word/header1.xml".to_string()),
        "expected the image-in-header reason, got {:?}",
        reasons(&composed)
    );
    let page = &composed.document.pages[0];
    assert!(!has_line_at(page, 536));
    assert!(has_line_at(page, 896));
}

// --- L7: the styles ------------------------------------------------------------

#[test]
fn header_style_resolves_through_the_chain() {
    // The campaign header style `Intestazione`: 9 pt through the
    // style chain (basedOn Normal, docDefaults family), so the
    // anchor is 360 + 144 = 504 and the run renders at 9.0 pt - a
    // centered 4.5 pt letter starts at 5910 (T22g bias).
    let dir = TempDir::new("hf-style");
    let header = hdr(
        r#"<w:p><w:pPr><w:pStyle w:val="Intestazione"/><w:jc w:val="center"/></w:pPr><w:r><w:t xml:space="preserve">H</w:t></w:r></w:p>"#,
    );
    let spec = DocxSpec::a4(&["Corpo"])
        .with_styles(&styles_with_intestazione())
        .with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    let run = single_run(page, 504);
    assert_eq!(run.size_pt, 9.0);
    assert_eq!(run.x_tw.get(), 5910);
    assert_eq!(
        run.glyphs.iter().map(|glyph| glyph.id).collect::<Vec<_>>(),
        vec![glyph_id(&FaceSpec::probe(), 'H').expect("H maps")]
    );
}

// --- the empty part -----------------------------------------------------------

#[test]
fn empty_part_renders_nothing_and_reports_nothing() {
    // A self-closing part root: a blank header - no line, no reason,
    // the document converts (control: this shape is already silent
    // today, the part simply was never parsed).
    let dir = TempDir::new("hf-empty");
    let empty = format!(
        r#"<?xml version="1.0"?><w:hdr xmlns:w="{}"/>"#,
        support::W_NS
    );
    let spec = base(&["Corpo"]).with_header(&empty);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert!(!has_line_at(page, 536));
    assert!(has_line_at(page, 896));
}
