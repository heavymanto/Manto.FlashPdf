// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the causa-18 vocabulary (DOCX-NEW campaign, MINORI-2):
//! the Word 2010 text effects `w14:glow`/`w14:ligatures`/`w14:shadow`/
//! `w14:textOutline`/`w14:textFill` are INERT in LibreOffice (A/B
//! probes `passo0_c18_probe2.py`: L6-64 and L4-125 render
//! righe_ok 100% with the elements stripped), so they join the rPr
//! allowlist; `w:smartTag` is TRANSPARENT (L4-51 unwrap probe: 100%)
//! and its content must flow; the tracked-change wrappers `w:del` and
//! `w:ins` carry content that LibreOffice RENDERS (L4-70 strip probe:
//! 83.3% - the deleted words are in the golden text channel), so the
//! runs inside them flow too - including the `w:delText` element the
//! standard uses inside deletions - while an honest `Feature::Other`
//! reason stays until the marks (author color, strike, underline,
//! change bar) are modeled (causa 19, REVISIONI-MARCHE).
//!
//! The measured laws live in `verbale-c18-passo0.md`.

mod common;

use common::docx_bytes;
use docx_model::parse;
use docx_model::{Block, Document, Feature};
use ooxml_pkg::Package;

const W14_NS: &str = "http://schemas.microsoft.com/office/word/2010/wordml";

fn wrap_w14(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{}" xmlns:r="{}" xmlns:w14="{}"><w:body>{inner}</w:body></w:document>"#,
        common::W_NS,
        common::R_NS,
        W14_NS
    )
}

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_w14(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn first_text(document: &Document) -> String {
    for section in &document.sections {
        for block in &section.body {
            let Block::Paragraph(paragraph) = block else {
                continue;
            };
            return paragraph
                .runs
                .iter()
                .flat_map(|run| run.content.iter())
                .filter_map(|content| match content {
                    docx_model::RunContent::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("");
        }
    }
    panic!("no paragraph in the document");
}

fn has_unsupported(document: &Document, name: &str) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(&found.feature, Feature::Other(other) if other == name))
}

fn skipped_count(document: &Document, element: &str) -> usize {
    document
        .skipped_elements()
        .iter()
        .find(|skipped| skipped.element == element)
        .map(|skipped| skipped.count)
        .unwrap_or(0)
}

#[test]
fn w14_text_effects_are_allowlisted_in_rpr() {
    // L-W14-INERT: the five Word 2010 text effects carry no layout in
    // LibreOffice (probes A and E, righe_ok 100%). The run text must
    // flow and none of the elements may appear as unsupported.
    let document = parse_body(
        r#"<w:p><w:r><w:rPr>
            <w14:glow w14:rad="63500"><w14:srgbClr w14:val="00B0F0"><w14:alpha w14:val="40000"/></w14:srgbClr></w14:glow>
            <w14:ligatures w14:val="standard"/>
            <w14:shadow w14:blurRad="50800" w14:dist="38100" w14:dir="2700000" w14:algn="tl"/>
            <w14:textOutline w14:w="19050"><w14:noFill/></w14:textOutline>
            <w14:textFill><w14:solidFill><w14:srgbClr w14:val="FF0000"/></w14:solidFill></w14:textFill>
            <w:b/>
        </w:rPr><w:t>effettato</w:t></w:r></w:p>"#,
    );
    assert_eq!(first_text(&document), "effettato");
    for element in [
        "w14:glow",
        "w14:ligatures",
        "w14:shadow",
        "w14:textOutline",
        "w14:textFill",
    ] {
        assert!(
            !has_unsupported(&document, element),
            "{element} is inert in LO and must not be unsupported"
        );
        assert!(
            skipped_count(&document, element) >= 1,
            "{element} must be counted as benign"
        );
    }
}

#[test]
fn smart_tag_is_transparent_and_its_content_flows() {
    // L-SMARTTAG: the wrapper is invisible (L4-51 unwrap probe,
    // 100%) - the runs inside flow and the element is benign.
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">prima </w:t></w:r><w:smartTag w:uri="urn:x" w:element="cognome"><w:r><w:t>Rossi</w:t></w:r></w:smartTag><w:r><w:t xml:space="preserve"> dopo</w:t></w:r></w:p>"#,
    );
    assert_eq!(first_text(&document), "prima Rossi dopo");
    assert!(
        !has_unsupported(&document, "w:smartTag"),
        "the transparent smartTag must not be unsupported"
    );
    assert_eq!(skipped_count(&document, "w:smartTag"), 1);
}

#[test]
fn deleted_text_flows_and_stays_honest_about_the_marks() {
    // L-DELTEXT: LibreOffice renders the deleted words (L4-70 probe)
    // - both the standard `w:delText` and a plain `w:t` inside the
    // wrapper. The content flows. Causa 19 ERRATA (re-pin): the
    // honest reason causa 18 kept for the unmodeled marks is
    // DISCHARGED - the revision marks are model vocabulary now
    // (Revision on the run, rendered downstream).
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">resta </w:t></w:r><w:del w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:delText xml:space="preserve">cancellato </w:delText></w:r><w:r><w:t>tollerato</w:t></w:r></w:del><w:r><w:t xml:space="preserve"> fine</w:t></w:r></w:p>"#,
    );
    assert_eq!(first_text(&document), "resta cancellato tollerato fine");
    assert!(
        !has_unsupported(&document, "w:del"),
        "causa 19: the marks are rendered - no honest reason stays"
    );
}

#[test]
fn inserted_text_flows_and_stays_honest_about_the_marks() {
    // L-INS: the wrapper carries no layout (L5-75 unwrap probe,
    // 100%) - the runs inside flow like normal runs. Causa 19 ERRATA
    // (re-pin): the honest reason is discharged - the marks render.
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">resta </w:t></w:r><w:ins w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>inserito</w:t></w:r></w:ins><w:r><w:t xml:space="preserve"> fine</w:t></w:r></w:p>"#,
    );
    assert_eq!(first_text(&document), "resta inserito fine");
    assert!(
        !has_unsupported(&document, "w:ins"),
        "causa 19: the marks are rendered - no honest reason stays"
    );
}

#[test]
fn paragraph_mark_deletion_is_inert() {
    // Probe `passo0_c18_probe5.py`: stripping ONLY the four rPr
    // paragraph-mark deletions of L4-70 leaves LibreOffice at
    // righe_ok 100% - the deleted pilcrow is a display mark, the
    // layout stays. The rPr-level `w:del` is benign; the change bar
    // it draws in the margin belongs to causa 19.
    let document = parse_body(
        r#"<w:p><w:pPr><w:rPr><w:del w:id="9" w:author="a" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr><w:r><w:t>resta</w:t></w:r></w:p>"#,
    );
    assert!(
        !has_unsupported(&document, "w:del"),
        "the paragraph-mark deletion is layout-inert in LO"
    );
    assert_eq!(skipped_count(&document, "w:del"), 1);
}

#[test]
fn w14_props3d_and_reflection_are_allowlisted() {
    // Probe `passo0_c18_probe6.py` on L5-103: stripping props3d and
    // reflection leaves LibreOffice at righe_ok 100% - the same
    // L-W14-INERT family as the five measured effects.
    let document = parse_body(
        r#"<w:p><w:r><w:rPr>
            <w14:props3d w14:perspective="0" w14:fov="0" w14:flipH="0" w14:flipV="0" w14:rotZ="0"/>
            <w14:reflection w14:blurRad="6350" w14:stA="50000" w14:endA="300"/>
        </w:rPr><w:t>tridimensionale</w:t></w:r></w:p>"#,
    );
    assert_eq!(first_text(&document), "tridimensionale");
    for element in ["w14:props3d", "w14:reflection"] {
        assert!(
            !has_unsupported(&document, element),
            "{element} is inert in LO and must not be unsupported"
        );
        assert!(
            skipped_count(&document, element) >= 1,
            "{element} must be counted as benign"
        );
    }
}

#[test]
fn smart_tag_pr_is_allowlisted() {
    // Probe `passo0_c18_probe6.py` on L4-44: the smartTag property
    // element is inert (100%) - the tag itself is transparent
    // (L-SMARTTAG), so its property carries nothing. REAL SHAPE: the
    // misura-21 carrier check showed smartTagPr as a DIRECT CHILD of
    // w:smartTag (paragraph level), not inside rPr - the GREEN-2
    // rPr entry alone left six carriers with a spurious reason.
    let document = parse_body(
        r#"<w:p><w:smartTag w:uri="urn:x" w:element="luogo"><w:smartTagPr w:uri="urn:x" w:element="luogo"/><w:r><w:t>Bolzano</w:t></w:r></w:smartTag></w:p>"#,
    );
    assert_eq!(first_text(&document), "Bolzano");
    assert!(
        !has_unsupported(&document, "w:smartTagPr"),
        "the smartTag property is inert and must not be unsupported"
    );
    assert_eq!(skipped_count(&document, "w:smartTagPr"), 1);
    // The rPr position stays benign too (GREEN-2 entry).
    let document_rpr = parse_body(
        r#"<w:p><w:r><w:rPr><w:smartTagPr w:uri="urn:x" w:element="luogo"/></w:rPr><w:t>Bz</w:t></w:r></w:p>"#,
    );
    assert!(!has_unsupported(&document_rpr, "w:smartTagPr"));
}

#[test]
fn revision_wrappers_in_parts_flow_too() {
    // The header/footer paragraphs walk the same parser: a deletion
    // inside a part must flow as well (L5-75 carries w:ins/w:del in
    // header3.xml).
    let document_xml = wrap_w14(
        r#"<w:p><w:ins w:id="2" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>nellheader</w:t></w:r></w:ins></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:headerReference w:type="default" r:id="rIdH"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr>"#,
    );
    let header_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr xmlns:w="{}" xmlns:r="{}" xmlns:w14="{}"><w:p><w:del w:id="3" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>contenuto</w:delText></w:r></w:del></w:p></w:hdr>"#,
        common::W_NS,
        common::R_NS,
        W14_NS
    );
    let bytes = common::docx_with_parts(
        &document_xml,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdH" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/></Relationships>"#,
        &[("word/header1.xml", &header_xml)],
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let part = document
        .header_footer_parts
        .get("word/header1.xml")
        .expect("the referenced header part is parsed");
    let header_text: String = part.paragraphs[0]
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            docx_model::RunContent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(header_text, "contenuto");
}
