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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the style-closure coverage of the NOTES parts (T31k,
//! ratifica differita): a style referenced only from
//! `word/footnotes.xml`/`word/endnotes.xml` belongs to the document's
//! style closure - the note paragraphs resolve against it, not
//! against the bare docDefaults. The gap was invisible to the
//! certified corpus (the real note styles reach the closure through
//! their `w:link` edge or a body reference) and surfaced on the
//! synthetic probes of the paper campaign: a FootnoteText carrying
//! `240 auto` + 7.5 pt composed at the docDefaults' exact rule and
//! 5 pt (TMP\t31\t31k\closure_test.py: adding ONE dummy body
//! reference to the same style flips the notes to the correct
//! rhythm - the closure, not the resolution, is the defect).

mod common;

use common::{PACKAGE_RELS, STYLES_REL, THEME_REL, W_NS, zip_bytes};
use docx_model::{LineSpacing, parse};
use docx_styles::Styles;
use ooxml_pkg::Package;

const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const FOOTNOTES_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";
const ENDNOTES_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes";

fn styles_xml() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:styles xmlns:w="NS">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
        r#"<w:pPrDefault><w:pPr>"#,
        r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
        r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
        r#"<w:name w:val="Normal"/></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="NotePara">"#,
        r#"<w:name w:val="note para"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
        r#"<w:ind w:left="480"/></w:pPr>"#,
        r#"</w:style>"#,
        r#"</w:styles>"#,
    )
    .replace("NS", W_NS)
}

fn footnotes_xml() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:footnotes xmlns:w="NS">"#,
        r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:r>"#,
        r#"<w:separator/></w:r></w:p></w:footnote>"#,
        r#"<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r>"#,
        r#"<w:continuationSeparator/></w:r></w:p></w:footnote>"#,
        r#"<w:footnote w:id="1"><w:p><w:pPr>"#,
        r#"<w:pStyle w:val="NotePara"/></w:pPr>"#,
        r#"<w:r><w:t>note text</w:t></w:r></w:p></w:footnote>"#,
        r#"</w:footnotes>"#,
    )
    .replace("NS", W_NS)
}

/// A minimal package whose footnotes part carries the only
/// reference to the NotePara style: the document body references
/// nothing but Normal.
fn notes_package(footnotes: &str, endnotes: Option<&str>) -> Vec<u8> {
    let document = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="{}" xmlns:r="{}"><w:body>"#,
            r#"<w:p><w:r><w:t>body</w:t></w:r></w:p>"#,
            r#"</w:body></w:document>"#,
        ),
        W_NS, R_NS
    );
    let mut rels = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"<Relationship Id="rId1" Type="{}" Target="styles.xml"/>"#,
        ),
        STYLES_REL
    );
    rels.push_str(&format!(
        r#"<Relationship Id="rId2" Type="{}" Target="footnotes.xml"/>"#,
        FOOTNOTES_REL
    ));
    let mut types = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/>"#,
        r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
        r#"<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>"#,
        r#"<Override PartName="/word/footnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml"/>"#,
        r#"</Types>"#,
    )
    .to_owned();
    if let Some(endnotes) = endnotes {
        rels.push_str(&format!(
            r#"<Relationship Id="rId3" Type="{}" Target="endnotes.xml"/>"#,
            ENDNOTES_REL
        ));
        types = types.replace(
            "</Types>",
            concat!(
                r#"<Override PartName="/word/endnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml"/>"#,
                r#"</Types>"#,
            ),
        );
        rels.push_str("</Relationships>");
        let styles_owned = styles_xml();
        let entries: Vec<(&str, &[u8])> = vec![
            ("[Content_Types].xml", types.as_bytes()),
            ("_rels/.rels", PACKAGE_RELS.as_bytes()),
            ("word/_rels/document.xml.rels", rels.as_bytes()),
            ("word/document.xml", document.as_bytes()),
            ("word/styles.xml", styles_owned.as_bytes()),
            ("word/footnotes.xml", footnotes.as_bytes()),
            ("word/endnotes.xml", endnotes.as_bytes()),
        ];
        return zip_bytes(&entries);
    }
    rels.push_str("</Relationships>");
    let styles_owned = styles_xml();
    let entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("word/document.xml", document.as_bytes()),
        ("word/styles.xml", styles_owned.as_bytes()),
        ("word/footnotes.xml", footnotes.as_bytes()),
    ];
    zip_bytes(&entries)
}

fn resolve_note(footnotes: &str, endnotes: Option<&str>) -> docx_model::ParagraphProps {
    let bytes = notes_package(footnotes, endnotes);
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    let entry = document
        .footnotes
        .iter()
        .find(|entry| entry.id == 1)
        .expect("the real note entry parses");
    styles.resolve_paragraph(&entry.paragraphs[0])
}

#[test]
fn a_notes_part_style_joins_the_closure() {
    // The note paragraph carries pStyle NotePara (240 auto + left
    // indent 480); nothing else in the package references it. The
    // closure must include the footnotes part: the note resolves
    // against the STYLE, not against the docDefaults (276 auto =
    // Multiple(1.15), indent none).
    let resolved = resolve_note(&footnotes_xml(), None);
    assert_eq!(
        resolved.line_spacing,
        Some(LineSpacing::Multiple(1.0)),
        "the note paragraph reads its style's 240 auto, not the docDefaults' 276"
    );
    assert_eq!(
        resolved.indent.and_then(|ind| ind.left).map(|t| t.get()),
        Some(480),
        "the note paragraph reads its style's indent"
    );
}

#[test]
fn an_endnotes_part_style_joins_the_closure() {
    // The endnote twin: the same law on word/endnotes.xml.
    let endnotes = footnotes_xml()
        .replace("w:footnotes", "w:endnotes")
        .replace("w:footnote", "w:endnote");
    let bytes = notes_package(&footnotes_xml(), Some(&endnotes));
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    let entry = document
        .endnotes
        .iter()
        .find(|entry| entry.id == 1)
        .expect("the real endnote entry parses");
    let resolved = styles.resolve_paragraph(&entry.paragraphs[0]);
    assert_eq!(
        resolved.line_spacing,
        Some(LineSpacing::Multiple(1.0)),
        "the endnote paragraph reads its style's 240 auto"
    );
}
