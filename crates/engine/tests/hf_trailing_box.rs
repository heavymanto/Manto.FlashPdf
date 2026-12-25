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
// this program. If not, see <https://www.gnu.org/licenses/>.

//! The last paragraph of a header or footer (law L-HFTRAIL, R-33): its
//! declared line box counts even when it is empty, and the multiple
//! spacing of an image line stays below the image.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (line 240 auto).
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

/// A header part with ONE paragraph carrying the given spacing; an
/// empty `text` writes the L4-106 shape (no run at all, the
/// paragraph's whole height is spacing).
fn para(line: i32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r>{}<w:t>{}</w:t></w:r></w:p>"#
        ),
        line, RPR, text
    )
}

/// The baselines of the first page, sorted.
fn baselines(name: &str, spec: DocxSpec) -> Vec<i32> {
    let dir = TempDir::new(name);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec.with_styles(&styles())));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let mut out: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .collect();
    out.sort_unstable();
    out
}

fn sect(reference: &str) -> String {
    format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="300" w:right="720" w:bottom="300" w:left="720""#,
            r#" w:header="200" w:footer="200" w:gutter="0"/></w:sectPr>"#
        ),
        reference
    )
}

/// One inline image, sizes in twips.
fn image(width: i32, height: i32) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="{0}" cy="{1}"/><wp:docPr id="1" name="I"/><a:graphic>"#,
            r#"<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="i.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{0}" cy="{1}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        ),
        width * 635,
        height * 635
    )
}

/// An empty paragraph under the given line rule.
fn empty(line: i32, rule: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{line}" w:lineRule="{rule}"/></w:pPr></w:p>"#
    )
}

#[test]
fn an_empty_last_paragraph_takes_its_declared_box() {
    // The header opens at 200 with a 220 line, the body text sits 176
    // below the header; the footer closes at 16638.
    for (line, rule, tall) in [
        (300, "exact", 300),
        (400, "atLeast", 400),
        (100, "atLeast", 220),
    ] {
        let part = |tag: &str| {
            format!(
                r#"<?xml version="1.0"?><w:{tag} xmlns:w="{}">{}{}</w:{tag}>"#,
                support::W_NS,
                para(240, "AB"),
                empty(line, rule)
            )
        };
        let at = baselines(
            "hftrail-header",
            DocxSpec::a4(&[])
                .with_header(&part("hdr"))
                .with_extra_body(&para(240, "CD"))
                .with_sectpr(&sect(
                    r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
                )),
        );
        assert_eq!(at, [376, 420 + tall + 176], "header {line} {rule}");
        let at = baselines(
            "hftrail-footer",
            DocxSpec::a4(&[])
                .with_footer(&part("ftr"))
                .with_extra_body(&para(240, "CD"))
                .with_sectpr(&sect(
                    r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#,
                )),
        );
        assert_eq!(
            at.last(),
            Some(&(16638 - tall - 44)),
            "footer {line} {rule}"
        );
    }
}

#[test]
fn the_multiple_spacing_of_a_header_image_stays_below_it() {
    // The style chain reads 11 pt: its standard single is 253.
    for (line, excess) in [(240, 0), (288, 50), (360, 126)] {
        let mut spec = DocxSpec::a4(&[])
            .with_extra_body(&para(240, "CD"))
            .with_sectpr(&sect(
                r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#,
            ));
        spec.hf_parts.push((
            "word/header1.xml".to_string(),
            format!(
                concat!(
                    r#"<w:hdr xmlns:w="{}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#,
                    r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
                    r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
                    r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
                    r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="auto"/></w:pPr>{}</w:p></w:hdr>"#
                ),
                support::W_NS,
                line,
                image(2000, 900)
            ),
        ));
        spec.header_refs.push("header1.xml".to_string());
        spec.part_rels.push((
            "word/header1.xml".to_string(),
            concat!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
                r#"<Relationship Id="rIdMedia1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
                r#"</Relationships>"#
            )
            .to_string(),
        ));
        spec.media = vec![("word/media/image1.png".to_string(), flat_png(2, 2, 2, 200))];
        let at = baselines("hftrail-image", spec);
        assert_eq!(at, [200 + 900 + excess + 176], "line {line}");
    }
}
