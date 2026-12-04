// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-3 stage B (laws L-PN1..L-PN4, `TMP\docx-new2\verbale-n2-3.md`,
//! probe `gen_probe_pgnum.py` on the LO golden): the PAGE field of
//! the parts honors `w:pgNumType`. The numbering is a document run
//! with per-section restarts - a section that declares `w:start=N`
//! numbers its first page N, a section without it continues the run
//! (measured: after a lowerRoman start=10 section of two pages, a
//! bare section renders 12, 13). The shape is per-section and never
//! inherited (measured: the bare section after the roman one is
//! decimal again). A served declaration carries no honest reason -
//! the stage A reason moves here, it does not survive the service.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:sz w:val="22"/></w:rPr>"#
);

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:sz w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn ftr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">{inner}</w:ftr>"#,
        support::W_NS
    )
}

/// One centered footer paragraph with a complex PAGE field (the
/// campaign shape of the L2-17 sample).
fn page_footer() -> String {
    ftr(concat!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
        r#"<w:r><w:t xml:space="preserve">9</w:t></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        r#"</w:p>"#,
    ))
}

/// A full sectPr with the given inner XML.
fn sectpr(inner: &str) -> String {
    format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ),
        inner
    )
}

/// The fixture face: the probe letters plus the digits the expected
/// numbers use (1, 2, 3, 5).
fn face() -> FaceSpec {
    FaceSpec::probe()
        .with_glyph('1', 250)
        .with_glyph('2', 250)
        .with_glyph('3', 250)
        .with_glyph('5', 250)
}

fn glyph_ids(text: &str) -> Vec<u16> {
    text.chars()
        .map(|character| {
            glyph_id(&face(), character)
                .unwrap_or_else(|| panic!("{character:?} must map in the fixture face"))
        })
        .collect()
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

/// The footer line glyph ids of one page (the footer baseline of
/// the hf_fields arithmetic: 16838 - 360 - 44 = 16434).
fn footer_glyphs(page: &pdf_out::RenderPage) -> Vec<u16> {
    let line = page
        .lines
        .iter()
        .find(|line| line.baseline_tw.get() == 16434)
        .unwrap_or_else(|| {
            panic!(
                "no footer line, baselines: {:?}",
                page.lines
                    .iter()
                    .map(|l| l.baseline_tw.get())
                    .collect::<Vec<i32>>()
            )
        });
    line.runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.id))
        .collect()
}

/// The four-section probe shape: control, start=5, lowerRoman
/// start=10, bare. One paragraph per section, one page each.
fn spec() -> DocxSpec {
    let sect1 = sectpr(r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#);
    let sect2 = sectpr(r#"<w:pgNumType w:start="5"/>"#);
    let sect3 = sectpr(r#"<w:pgNumType w:fmt="lowerRoman" w:start="10"/>"#);
    let body = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">due</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr>{}</w:pPr></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">tre</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr>{}</w:pPr></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">quattro</w:t></w:r></w:p>"#,
        ),
        sect1, RPR, sect2, RPR, sect3, RPR
    );
    DocxSpec::a4(&["uno"])
        .with_styles(&styles())
        .with_extra_body(&body)
        .with_footer(&page_footer())
}

#[test]
fn page_field_honors_the_section_restart_and_shape() {
    let dir = TempDir::new("pgnum-evaluation");
    let composed = compose(&dir, &spec());
    assert_eq!(composed.document.pages.len(), 4, "one page per section");
    // L-PN1: the control section numbers 1; the start=5 section
    // numbers 5. L-PN2: the lowerRoman start=10 section renders x.
    // L-PN3: the bare section after it continues the run (11) and
    // returns to decimal (the shape never inherits).
    let expected = ["1", "5", "x", "11"];
    for (index, text) in expected.iter().enumerate() {
        assert_eq!(
            footer_glyphs(&composed.document.pages[index]),
            glyph_ids(text),
            "page {} carries {text}",
            index + 1
        );
    }
}

#[test]
fn a_served_declaration_carries_no_reason() {
    // The stage A reason moves with the service: a parseable
    // start/fmt served by the evaluation is no fallback reason.
    let dir = TempDir::new("pgnum-no-reason");
    let composed = compose(&dir, &spec());
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a served w:pgNumType is no reason"
    );
}
