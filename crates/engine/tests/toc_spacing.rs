// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C2 (law L-C2, `TMP\docx-new2\verbale-c2.md`, the decisive probes
//! `c2_decisive.py`/`c2_twin.py` on the LO golden): on a document
//! carrying a TOC field, LibreOffice resolves the direct
//! `w:spacing` before/after of the paragraphs AFTER the field from
//! the STYLE chain, ignoring the direct values - measured with the
//! direct before varied 0/280/320/2000 (fixed at the style's 320)
//! and the H2 twin after (fixed at the style's 120). A PAGE field
//! does not trigger; the TOC field does even unbalanced;
//! paragraphs without a resolved style keep their direct spacing.
//! The tests are differential - the exact step depends on the probe
//! face, the LAW is the 40-twip (style minus direct) difference.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: the probe face at 11 pt, zero spacing; a
/// Heading3 style carrying before=320 after=80 (the law's style
/// values).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Heading3">"#,
            r#"<w:name w:val="heading 3"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:spacing w:before="320" w:after="80"/></w:pPr>"#,
            r#"<w:rPr><w:b/><w:sz w:val="26"/><w:szCs w:val="26"/></w:rPr>"#,
            r#"</w:style></w:styles>"#,
        ),
        support::W_NS
    )
}

/// One TOC field paragraph: begin + instruction + separate + the
/// cached entry text + end (all in one paragraph - the flag needs
/// only the field's separate). The instruction carries the `\t`
/// switch with a style-mapping argument - the ERRATA of the law:
/// ONLY the style-mapped TOC (`\t` + argument) makes LibreOffice
/// resolve the direct spacing from the style (a bare ` TOC \h \u `
/// or ` TOC \t ` without argument does not trigger, switch matrix
/// `c2bis_switch_matrix.py`).
const TOC_FIELD: &str = concat!(
    r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
    r#"<w:r><w:instrText xml:space="preserve"> TOC \t "Heading 3,3," </w:instrText></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
    r#"<w:r><w:t>toc entry</w:t></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
);

/// The plain TOC twin (no `\t` mapping - no trigger, errata).
const PLAIN_TOC_FIELD: &str = concat!(
    r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
    r#"<w:r><w:instrText xml:space="preserve"> TOC \h \u </w:instrText></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
    r#"<w:r><w:t>toc entry</w:t></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
);

/// The bare `\t` twin (switch without argument - no trigger).
const BARE_T_FIELD: &str = concat!(
    r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
    r#"<w:r><w:instrText xml:space="preserve"> TOC \t </w:instrText></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
    r#"<w:r><w:t>toc entry</w:t></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
);

/// The PAGE-field twin (the trigger discriminator).
const PAGE_FIELD: &str = concat!(
    r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
    r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
    r#"<w:r><w:t>1</w:t></w:r>"#,
    r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
);

/// One body paragraph (no style) with caller-chosen spacing.
fn body(before: i32, after: i32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="{before}" w:after="{after}"/></w:pPr>"#,
            r#"<w:r><w:t>Body text</w:t></w:r></w:p>"#,
        ),
        before = before,
        after = after,
    )
}

/// One Heading3 paragraph with a caller-chosen DIRECT before (the
/// law's victim).
fn h3(direct_before: i32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading3"/>"#,
            r#"<w:spacing w:before="{before}"/>"#,
            r#"<w:rPr><w:b/><w:sz w:val="26"/><w:szCs w:val="26"/></w:rPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:b/><w:sz w:val="26"/><w:szCs w:val="26"/></w:rPr>"#,
            r#"<w:t>Heading three</w:t></w:r></w:p>"#,
        ),
        before = direct_before,
    )
}

fn compose(dir: &TempDir, body_xml: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: body_xml.to_string(),
            styles_xml: Some(styles()),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baseline step from the body line to the H3 line (twips).
fn body_to_h3_step(composed: &Composed) -> i32 {
    let lines = &composed.document.pages[0].lines;
    // The last body line (the paragraph before the heading).
    let mut body_baseline = None;
    let mut h3_baseline = None;
    for line in lines {
        if line.runs.is_empty() {
            continue;
        }
        let text_is_heading = line.runs.iter().any(|run| run.size_pt > 12.0);
        if text_is_heading {
            h3_baseline = Some(line.baseline_tw.get());
            break;
        }
        body_baseline = Some(line.baseline_tw.get());
    }
    h3_baseline.expect("the heading line renders") - body_baseline.expect("the body line renders")
}

#[test]
fn a_toc_field_makes_the_style_spacing_win_after_it() {
    // L-C2: with the TOC field in the document, the H3's DIRECT
    // before=280 resolves from the STYLE (320) - the boundary
    // grows by exactly the style-minus-direct difference.
    let with = compose(
        &TempDir::new("toc-field"),
        &(TOC_FIELD.to_owned() + &body(240, 240) + &h3(280)),
    );
    let without = compose(&TempDir::new("no-field"), &(body(240, 240) + &h3(280)));
    assert_eq!(
        with.decision,
        FallbackDecision::Convert,
        "the cached TOC entry flows, no field reason"
    );
    let step_with = body_to_h3_step(&with);
    let step_without = body_to_h3_step(&without);
    assert_eq!(
        step_with - step_without,
        40,
        "the style before (320) replaces the direct (280): +40 tw"
    );
}

#[test]
fn a_huge_direct_before_is_ignored_after_a_toc_field() {
    // The decisive measurement: with the field, even a direct
    // before=2000 renders at the style's 320 - the direct value is
    // not clamped, it is REPLACED.
    let with = compose(
        &TempDir::new("toc-field-huge"),
        &(TOC_FIELD.to_owned() + &body(240, 240) + &h3(2000)),
    );
    let without = compose(&TempDir::new("no-field-280"), &(body(240, 240) + &h3(280)));
    let step_with = body_to_h3_step(&with);
    let step_without = body_to_h3_step(&without);
    assert_eq!(
        step_with - step_without,
        40,
        "the 2000-tw direct is replaced by the style's 320, not clamped"
    );
}

#[test]
fn a_page_field_does_not_trigger_the_style_resolution() {
    // The trigger discriminator: a closed PAGE field keeps the
    // direct spacing.
    let with = compose(
        &TempDir::new("page-field"),
        &(PAGE_FIELD.to_owned() + &body(240, 240) + &h3(280)),
    );
    let without = compose(&TempDir::new("no-field-page"), &(body(240, 240) + &h3(280)));
    assert_eq!(
        body_to_h3_step(&with) - body_to_h3_step(&without),
        0,
        "a PAGE field leaves the direct before in place"
    );
}

#[test]
fn a_styleless_paragraph_keeps_the_direct_spacing_after_the_field() {
    // The exemption: the body paragraph (no style) keeps its direct
    // after even after the TOC field - the law touches only
    // style-carrying paragraphs. The body's after=400 exceeds the
    // heading's before on both sides, so the step pins it.
    let with = compose(
        &TempDir::new("toc-field-body"),
        &(TOC_FIELD.to_owned() + &body(240, 400) + &h3(280)),
    );
    let without = compose(&TempDir::new("no-field-body"), &(body(240, 400) + &h3(280)));
    assert_eq!(
        body_to_h3_step(&with) - body_to_h3_step(&without),
        0,
        "the styleless body keeps its direct after=400"
    );
}

#[test]
fn a_plain_toc_field_does_not_trigger_the_style_resolution() {
    // ERRATA of the law: only the style-mapped TOC (`\t` with an
    // argument) triggers - a plain ` TOC \h \u ` field leaves the
    // direct spacing in place (switch matrix on the golden).
    let with = compose(
        &TempDir::new("plain-toc"),
        &(PLAIN_TOC_FIELD.to_owned() + &body(240, 240) + &h3(280)),
    );
    let without = compose(
        &TempDir::new("no-field-plain"),
        &(body(240, 240) + &h3(280)),
    );
    assert_eq!(
        body_to_h3_step(&with) - body_to_h3_step(&without),
        0,
        "a TOC field without the style-mapping switch does not trigger"
    );
}

#[test]
fn a_bare_t_switch_without_argument_does_not_trigger() {
    // The `\t` switch WITHOUT its style-mapping argument is inert
    // (measured: ` TOC \\t ` renders the direct spacing).
    let with = compose(
        &TempDir::new("bare-t"),
        &(BARE_T_FIELD.to_owned() + &body(240, 240) + &h3(280)),
    );
    let without = compose(&TempDir::new("no-field-bare"), &(body(240, 240) + &h3(280)));
    assert_eq!(
        body_to_h3_step(&with) - body_to_h3_step(&without),
        0,
        "the bare \\t switch (no argument) does not trigger"
    );
}

#[test]
fn a_paragraph_before_the_field_resolves_from_the_style() {
    // ERRATA of the law: the scope is the WHOLE body, not only the
    // paragraphs after the field - the style-mapped TOC field makes
    // LibreOffice rewrite the document model, so a style-carrying
    // paragraph BEFORE the field also resolves its direct spacing
    // from the style chain (the real document's title: direct
    // before=480 rendered at the style's 400, +4 pt drift on p1).
    // Layout: body, H3(280), FIELD - the H3 precedes the field.
    let with = compose(
        &TempDir::new("before-field"),
        &(body(240, 240) + &h3(280) + TOC_FIELD),
    );
    let without = compose(
        &TempDir::new("no-field-before"),
        &(body(240, 240) + &h3(280)),
    );
    assert_eq!(
        body_to_h3_step(&with) - body_to_h3_step(&without),
        40,
        "the style before (320) replaces the direct (280) even BEFORE the field"
    );
}

#[test]
fn only_the_headings_the_field_names_resolve_from_the_style() {
    // `sonda474.py`, `sonda475.py`; carriers L6-241 ("Heading 9,1") and
    // L4-105 (styles of its own, "Level 1,1").
    let step = |mapping: &str, tag: &str| {
        let field = TOC_FIELD.replace("Heading 3,3,", mapping);
        body_to_h3_step(&compose(
            &TempDir::new(tag),
            &(field + &body(240, 240) + &h3(280)),
        ))
    };
    let direct = body_to_h3_step(&compose(
        &TempDir::new("toc-names-none"),
        &(body(240, 240) + &h3(280)),
    ));
    assert_eq!(step("Heading 9,1", "toc-names-9") - direct, 0);
    assert_eq!(step("Level 1,1", "toc-names-own") - direct, 0);
    assert_eq!(step("Heading 1,1,Heading 3,2", "toc-names-3") - direct, 40);
    assert_eq!(
        step("Heading 1;1;heading 3;1", "toc-names-semi") - direct,
        40
    );
}

/// The mark of a named heading reads its style too (`sonda515.py`,
/// `sonda516.py`): an empty heading ignores the size written on it.
#[test]
fn a_named_heading_reads_its_mark_from_the_style() {
    let step = |field: &str, size: u32| -> i32 {
        let dir = TempDir::new("toc-mark");
        let heading = format!(
            concat!(
                r#"<w:p><w:pPr><w:pStyle w:val="Heading3"/><w:rPr><w:sz w:val="{}"/></w:rPr>"#,
                r#"</w:pPr></w:p>"#
            ),
            size
        );
        let composed = compose(
            &dir,
            &(field.to_string() + &body(0, 0) + &heading + &body(0, 0)),
        );
        let lines = &composed.document.pages[0].lines;
        lines[lines.len() - 1].baseline_tw.get() - lines[1].baseline_tw.get()
    };
    assert_eq!(step(TOC_FIELD, 96), step(TOC_FIELD, 26));
    assert!(step(PLAIN_TOC_FIELD, 96) > step(PLAIN_TOC_FIELD, 26));
}
