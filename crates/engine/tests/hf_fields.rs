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

//! L1 tests of the PAGE/NUMPAGES evaluation in footers (task T20b,
//! campaign «50 uguali» - law L6 of the passo-0 verbale): the field
//! value is evaluated per page at compose time - PAGE is the
//! document-wide page number (never per-section), NUMPAGES the
//! total page count - and the cached XML value never renders. The
//! field run without an rPr resolves its formatting through the
//! style chain (the 11 pt docDefaults default, the verbale's
//! «corpo ereditato dal run»). Every other instruction stays the
//! honest `Feature::Field` of T20a (control).
//!
//! Everything is observed through the public compose result - the
//! placed lines and glyphs, and the fallback decision - never the
//! walk internals.
//!
//! Fixture arithmetic: A4 11906 x 16838, margins 720, footer anchor
//! 360. The probe face at 11 pt: A = 176 tw, D = 44 tw; at 8 pt:
//! A = 128, D = 32 (the R-02 max law makes the 11 pt run govern a
//! mixed line). Footer baseline = 16838 - 360 - 44 = 16434, extent
//! top 16258 (no clamp: 16258 > 16118). Body baseline = 896, one ¶
//! per 220 tw, 70 lines per page (three pages = 150 one-word ¶).
//! The fixture face maps the digits 1-3 (250 units, the space's
//! advance) on top of the probe letters.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderPage;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The same at 8 pt (the mixed-size law probe).
const RPR8: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="16"/><w:szCs w:val="16"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (the sect-break
/// pilcrow of the multi-section fixture resolves through them).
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

/// A `w:ftr` part wrapping the given inner XML.
fn ftr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">{inner}</w:ftr>"#,
        support::W_NS
    )
}

/// One centered footer paragraph with a complex field (the campaign
/// shape): a static prefix run at `prefix_rpr`, then the field runs
/// (begin, instruction, separate, a cached result, end) with no
/// rPr, so the value run resolves through the style chain.
fn field_footer(prefix_rpr: &str, prefix: &str, instruction: &str, cached: &str) -> String {
    ftr(&format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> {} </w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r#"</w:p>"#,
        ),
        prefix_rpr, prefix, instruction, cached
    ))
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

/// The fixture face: the probe letters plus the digits 1-3.
fn face() -> FaceSpec {
    FaceSpec::probe()
        .with_glyph('1', 250)
        .with_glyph('2', 250)
        .with_glyph('3', 250)
        .with_glyph('d', 500)
        .with_glyph('i', 250)
        .with_glyph('n', 500)
        .with_glyph('o', 500)
        .with_glyph('p', 500)
        .with_glyph('t', 300)
        .with_glyph('u', 500)
        .with_glyph('.', 250)
}

/// A body paragraph holding one complex field with a cached result.
fn body_field_paragraph(instruction: &str, cached: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> {} </w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
        ),
        instruction, cached
    )
}

/// The glyph ids `text` maps to in the fixture face.
fn glyph_ids(text: &str) -> Vec<u16> {
    text.chars()
        .map(|character| {
            glyph_id(&face(), character)
                .unwrap_or_else(|| panic!("{character:?} must map in the fixture face"))
        })
        .collect()
}

fn base(paragraphs: &[&str]) -> DocxSpec {
    DocxSpec::a4(paragraphs).with_styles(&styles())
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&face()));
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The line at `baseline`, with a useful panic otherwise.
fn line_at(page: &RenderPage, baseline: i32) -> &pdf_out::RenderLine {
    page.lines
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
        })
}

/// Whether the page carries a line at the baseline.
fn has_line_at(page: &RenderPage, baseline: i32) -> bool {
    page.lines
        .iter()
        .any(|line| line.baseline_tw.get() == baseline)
}

/// The glyph ids of the line at `baseline`, flattened across its
/// runs in order.
fn line_glyphs(page: &RenderPage, baseline: i32) -> Vec<u16> {
    line_at(page, baseline)
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.id))
        .collect()
}

/// The (size, glyph ids) of every run of the line at `baseline`.
fn line_runs(page: &RenderPage, baseline: i32) -> Vec<(f64, Vec<u16>)> {
    line_at(page, baseline)
        .runs
        .iter()
        .map(|run| {
            (
                run.size_pt,
                run.glyphs.iter().map(|glyph| glyph.id).collect(),
            )
        })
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

/// A three-page single-section body: 150 one-word paragraphs at 70
/// lines per page.
fn three_page_body() -> Vec<String> {
    (0..150).map(|_| "corpo".to_string()).collect()
}

// --- L6: PAGE renders the fresh value per page --------------------------------

#[test]
fn page_plus_sectionpages_footer_renders_value_and_cache() {
    // T28x-c (the letters' footer): "Pagina " + PAGE (evaluated per
    // page) + " di " + SECTIONPAGES (NOT evaluated by LO - the
    // cached "2" renders, measured black-box with a lying cache).
    // A 2-page document carries "Pagina 1 di 2" / "Pagina 2 di 2",
    // and the document converts: the cached field is no reason.
    let dir = TempDir::new("hf-fields-sectionpages");
    let paragraphs: Vec<String> = (0..100).map(|_| "corpo".to_string()).collect();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let footer = ftr(&format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r>{}<w:t xml:space="preserve">Pagina </w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:t xml:space="preserve">9</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r#"<w:r>{}<w:t xml:space="preserve"> di </w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> SECTIONPAGES </w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:t xml:space="preserve">2</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r#"</w:p>"#,
        ),
        RPR, RPR
    ));
    let spec = base(&refs).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the cached SECTIONPAGES field is no reason, got {:?}",
        reasons(&composed)
    );
    assert_eq!(composed.document.pages.len(), 2);
    for (index, expected) in ["Pagina 1 di 2", "Pagina 2 di 2"].into_iter().enumerate() {
        let page = &composed.document.pages[index];
        assert_eq!(
            line_glyphs(page, 16434),
            glyph_ids(expected),
            "page {} footer",
            index + 1
        );
    }
}

#[test]
fn filename_footer_renders_the_source_file_name_not_the_cache() {
    // LO evaluates FILENAME to the source file name with its
    // extension, verbatim: the cached "3" never renders and the
    // `\* Caps` switch does not apply to the golden master.
    let dir = TempDir::new("hf-fields-filename");
    let paragraphs = three_page_body();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = base(&refs).with_footer(&field_footer(RPR, "", "FILENAME  \\* Caps", "3"));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    for index in 0..3 {
        let page = &composed.document.pages[index];
        assert_eq!(
            line_glyphs(page, 16434),
            glyph_ids("input.docx"),
            "page {} shows the source file name",
            index + 1
        );
    }
}

#[test]
fn filename_body_field_flows_the_source_file_name_not_the_cache() {
    // The body law (T22c) flows the cached result of every field;
    // FILENAME is the exception: its fresh value is the source name.
    let dir = TempDir::new("hf-fields-filename-body");
    let spec = base(&[]).with_extra_body(&body_field_paragraph("FILENAME", "3"));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    let rendered: Vec<Vec<u16>> = page
        .lines
        .iter()
        .map(|line| {
            line.runs
                .iter()
                .flat_map(|run| run.glyphs.iter().map(|g| g.id))
                .collect()
        })
        .collect();
    assert!(
        rendered.contains(&glyph_ids("input.docx")),
        "the body carries the source file name, lines {rendered:?}"
    );
    assert!(
        !rendered.contains(&glyph_ids("3")),
        "the cached result must not flow"
    );
}

#[test]
fn page_field_renders_the_fresh_value_on_every_page() {
    // PAGE evaluates per page: page 1 carries "Pagina 1", page 2
    // "Pagina 2", page 3 "Pagina 3" - never the cached "9" - and
    // the document converts (an evaluable field is no reason).
    let dir = TempDir::new("hf-fields-page");
    let paragraphs = three_page_body();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = base(&refs).with_footer(&field_footer(RPR, "Pagina ", "PAGE", "9"));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.pages.len(), 3);
    for (index, expected) in ["Pagina 1", "Pagina 2", "Pagina 3"].into_iter().enumerate() {
        let page = &composed.document.pages[index];
        assert!(
            has_line_at(page, 896),
            "page {} must keep its body line",
            index + 1
        );
        assert_eq!(
            line_glyphs(page, 16434),
            glyph_ids(expected),
            "page {} footer",
            index + 1
        );
    }
}

#[test]
fn numpages_field_renders_the_document_total_on_every_page() {
    // NUMPAGES evaluates once per document: every page carries
    // "di 3" - the total page count, never the cached "8".
    let dir = TempDir::new("hf-fields-numpages");
    let paragraphs = three_page_body();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = base(&refs).with_footer(&field_footer(RPR, "di ", "NUMPAGES", "8"));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.document.pages.len(), 3);
    for page in &composed.document.pages {
        assert_eq!(line_glyphs(page, 16434), glyph_ids("di 3"));
    }
}

#[test]
fn field_run_without_rpr_resolves_through_the_chain() {
    // «Corpo ereditato dal run»: the field run carries no rPr, so
    // its value renders at the docDefaults 11 pt while the static
    // prefix stays at its explicit 8 pt. The R-02 max law makes the
    // 11 pt run govern the line (A = 176, D = 44), so the footer
    // baseline stays 16434.
    let dir = TempDir::new("hf-fields-chain");
    let spec = base(&["Corpo"]).with_footer(&field_footer(RPR8, "Pagina ", "PAGE", "9"));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert!(has_line_at(page, 896));
    assert_eq!(
        line_runs(page, 16434),
        vec![(8.0, glyph_ids("Pagina ")), (11.0, glyph_ids("1"))],
        "the static prefix stays 8 pt, the field value resolves to 11 pt"
    );
}

// --- L6: the numbering is document-wide ----------------------------------------

#[test]
fn page_number_is_document_wide_across_sections() {
    // Two sections, the footer referenced by section 1 and inherited
    // by section 2: PAGE counts pages across the whole document -
    // page 3, the first page of section 2, carries "Pagina 3", not
    // the per-section "Pagina 1".
    let dir = TempDir::new("hf-fields-sections");
    let sect1 = sectpr(
        r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#,
        720,
        360,
    );
    let body = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">due</w:t></w:r>"#,
            r#"<w:r>{}<w:br w:type="page"/></w:r></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">tre</w:t></w:r></w:p>"#,
        ),
        sect1, RPR, RPR, RPR
    );
    let spec = base(&["uno"])
        .with_extra_body(&body)
        .with_footer(&field_footer(RPR, "Pagina ", "PAGE", "9"));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.document.pages.len(), 3);
    for (index, expected) in ["Pagina 1", "Pagina 2", "Pagina 3"].into_iter().enumerate() {
        assert_eq!(
            line_glyphs(&composed.document.pages[index], 16434),
            glyph_ids(expected),
            "page {}",
            index + 1
        );
    }
}

// --- every other instruction renders its cached result (T28x-c) ------------------

#[test]
fn date_field_footer_flows_its_cached_result() {
    // T28x-c (flip of the old T20a pin, documented in the GREEN):
    // a DATE footer with a cached result renders it - LO renders
    // the cache of everything it does not evaluate per page, and
    // the parity gap on DATE (LO evaluates the date itself) is the
    // declared T24 channel lacuna, not a fallback reason.
    let dir = TempDir::new("hf-fields-date");
    // The cache text sticks to the fixture face's glyphs (the probe
    // letters plus 1-3): the law under test is the flow, not the
    // date format.
    let spec = base(&["Corpo"]).with_footer(&field_footer(RPR, "del ", "DATE", "3"));
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a cached DATE field is no reason, got {:?}",
        reasons(&composed)
    );
    let page = &composed.document.pages[0];
    assert_eq!(
        line_glyphs(page, 16434),
        glyph_ids("del 3"),
        "the cached result renders in the footer line"
    );
    assert!(has_line_at(page, 896));
}
