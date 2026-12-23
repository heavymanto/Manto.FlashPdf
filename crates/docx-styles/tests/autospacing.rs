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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the autospacing cascade (ERRATA L-LISTSPACING, batch
//! 10, `TMP\g3\lsp-errata\verbale-passo0.md`): the
//! `w:beforeAutospacing`/`w:afterAutospacing` attributes of a style's
//! `w:spacing` cascade like the other paragraph properties - the
//! direct declaration wins, an absent attribute inherits. The VALUE
//! is inert for the list boundary (LibreOffice ignores it, "0"
//! activates the mode too: the matrix cell b-noauto-style) - the
//! engine reads the PRESENCE of the merged Option.
//!
//! RED stage: compile-time (`ParagraphProps::before_autospacing` /
//! `after_autospacing` on the resolved paragraph).

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document};
use docx_styles::Styles;
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

fn base_styles(extra: &str) -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
            r#"<w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
            r#"{}"#,
            r#"</w:styles>"#,
        ),
        common::W_NS,
        extra
    )
}

fn resolve_with(inner: &str, styles: &str) -> (Document, Styles) {
    let bytes = styled_docx_with(&wrap_body(inner), Some(styles), Some(THEME));
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    (document, styles)
}

fn resolved_props(document: &Document, styles: &Styles) -> docx_model::ParagraphProps {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is not a paragraph");
    };
    styles.resolve_paragraph(paragraph)
}

#[test]
fn style_declared_autospacing_flows_into_the_paragraph() {
    // The L1-012 shape: the "paragraph" style declares
    // beforeAutospacing="1"/afterAutospacing="1" on its `w:spacing`; a
    // paragraph without a direct declaration inherits them (matrix
    // b-noauto-direct: the style cascade alone keeps the auto mode
    // on - LibreOffice still suppresses the list boundary).
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="paragraph">"#,
        r#"<w:name w:val="paragraph"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="100" w:afterAutospacing="1"/></w:pPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="paragraph"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &styles,
    );
    let props = resolved_props(&document, &resolver);
    assert_eq!(props.before_autospacing, Some(true));
    assert_eq!(props.after_autospacing, Some(true));
}

#[test]
fn direct_zero_wins_the_merge_and_stays_present() {
    // The full L1-012 signature: the style declares ="1", the direct
    // pPr declares ="0". The direct declaration wins the standard
    // cascade (Some(false)) - and the PRESENCE survives, which is
    // what the engine reads: LibreOffice ignores the value and keeps
    // the auto mode on either way (matrix auto0-both).
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="paragraph">"#,
        r#"<w:name w:val="paragraph"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="100" w:afterAutospacing="1"/></w:pPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="paragraph"/>"#,
            r#"<w:spacing w:before="120" w:beforeAutospacing="0" w:after="120" w:afterAutospacing="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        ),
        &styles,
    );
    let props = resolved_props(&document, &resolver);
    assert_eq!(props.before_autospacing, Some(false));
    assert_eq!(props.after_autospacing, Some(false));
}

#[test]
fn plain_paragraphs_stay_off() {
    // The L4-096 world: no attribute anywhere in the chain - None,
    // the mode is off and the declared terms apply at every boundary
    // (the errata: our old engine suppressed where LibreOffice
    // applies).
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="paragraph">"#,
        r#"<w:name w:val="paragraph"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:before="100" w:after="100"/></w:pPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="paragraph"/>"#,
            r#"<w:spacing w:after="160" w:line="288" w:lineRule="auto"/>"#,
            r#"</w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        ),
        &styles,
    );
    let props = resolved_props(&document, &resolver);
    assert_eq!(props.before_autospacing, None);
    assert_eq!(props.after_autospacing, None);
    assert_eq!(props.spacing_after, Some(Twips::new(160)));
}

#[test]
fn direct_before_marks_the_paragraph_against_inherited_autospacing() {
    // The X4 shape (verbale L4-136, probes `TMP\l-ssim-083-136\probe1`):
    // the style declares beforeAutospacing="1"; the paragraph declares
    // its own w:before="240" without any autospacing attribute. The
    // inherited flag stays Some(true), and LibreOffice keeps the
    // DECLARED before (681 vs 679 with the constant): the direct w:before
    // is the flag the layout reads to skip the HTML constant.
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="paragraph">"#,
        r#"<w:name w:val="paragraph"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="100" w:afterAutospacing="1"/></w:pPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="paragraph"/><w:spacing w:before="240" w:after="240"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &styles,
    );
    let props = resolved_props(&document, &resolver);
    assert_eq!(props.before_autospacing, Some(true));
    assert!(props.before_declared_directly);
}

#[test]
fn direct_before_with_own_autospacing_on_is_not_kept() {
    // Probe `TMP\l-ssim-083-136\probe2\direct_before_plus_attr`: the
    // paragraph declares its own w:before AND w:beforeAutospacing="1".
    // LibreOffice then replaces the declared term with the HTML
    // constant (679 pt, not 681): the keep law needs the paragraph
    // NOT to switch the autospacing on itself.
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="paragraph">"#,
        r#"<w:name w:val="paragraph"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="100" w:afterAutospacing="1"/></w:pPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="paragraph"/><w:spacing w:before="240" w:beforeAutospacing="1" w:after="240"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &styles,
    );
    let props = resolved_props(&document, &resolver);
    assert_eq!(props.before_autospacing, Some(true));
    assert!(!props.before_declared_directly);
}

#[test]
fn style_only_before_is_not_marked_as_direct() {
    // Negative pin: the before comes from the style alone (no direct
    // w:before on the paragraph) - the flag stays off and the constant
    // applies.
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="paragraph">"#,
        r#"<w:name w:val="paragraph"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:before="100" w:beforeAutospacing="1" w:after="100" w:afterAutospacing="1"/></w:pPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="paragraph"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &styles,
    );
    let props = resolved_props(&document, &resolver);
    assert_eq!(props.before_autospacing, Some(true));
    assert!(!props.before_declared_directly);
}
