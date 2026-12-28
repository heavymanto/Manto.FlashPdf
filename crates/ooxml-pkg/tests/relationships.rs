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

//! L1 tests of `ooxml-pkg` (interface I-01, task T05 — cycle 2:
//! relationships, target resolution, known-part shortcuts).

mod common;

use common::{DOC_CT, DOCUMENT_XML, GENERIC_CONTENT_TYPES, PACKAGE_RELS, package, zip_bytes};
use ooxml_pkg::{Package, PkgError, RelKind, TargetMode};

const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

const STYLES_XML: &str = r#"<?xml version="1.0"?><w:styles xmlns:w="urn:x"/>"#;

fn rels(entries: &[(&str, &str, &str)]) -> Vec<u8> {
    // (id, type, target) -> Internal relationship
    let mut xml = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#);
    xml.push_str(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for (id, rel_type, target) in entries {
        xml.push_str(&format!(
            r#"<Relationship Id="{id}" Type="{rel_type}" Target="{target}"/>"#
        ));
    }
    xml.push_str("</Relationships>");
    xml.into_bytes()
}

#[test]
fn package_relationships_are_parsed() {
    let pkg = Package::from_bytes(&common::minimal_docx()).unwrap();
    let rels = pkg.relationships("").unwrap();
    assert_eq!(rels.len(), 1);
    assert_eq!(rels[0].id, "rId1");
    assert_eq!(rels[0].kind, RelKind::Document);
    assert_eq!(rels[0].mode, TargetMode::Internal);
    assert_eq!(rels[0].target, "word/document.xml");
}

#[test]
fn document_part_resolves_via_package_relationships() {
    // The main part lives at a non-canonical name: only the
    // relationship can find it (decision 13.2-9 fallback is last).
    let content_types = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/main.xml" ContentType="{DOC_CT}"/></Types>"#
    );
    let package_rels = rels(&[("rId1", &format!("{OFFICE}/officeDocument"), "word/main.xml")]);
    let bytes = zip_bytes(&[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", &package_rels),
        ("word/main.xml", DOCUMENT_XML.as_bytes()),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    let document = pkg.document_part().expect("document via rels");
    assert_eq!(document.name, "word/main.xml");
    assert_eq!(document.content_type, DOC_CT);
}

#[test]
fn document_part_falls_back_to_canonical_name() {
    // No relationships at all: the canonical Word location decides.
    let bytes = zip_bytes(&[
        ("[Content_Types].xml", GENERIC_CONTENT_TYPES.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    assert_eq!(pkg.document_part().unwrap().name, "word/document.xml");
}

#[test]
fn document_part_is_none_without_document() {
    // Package relationships exist but carry no officeDocument kind,
    // and no canonical word/document.xml is present.
    let package_rels = rels(&[(
        "rId1",
        &format!("{PACKAGE_NS}/metadata/core-properties"),
        "docProps/core.xml",
    )]);
    let bytes = package(&[
        ("_rels/.rels", &package_rels),
        ("docProps/core.xml", b"<cp/>"),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    assert!(pkg.document_part().is_none());
}

#[test]
fn part_relationships_resolve_relative_targets() {
    let document_rels = rels(&[
        ("rId1", &format!("{OFFICE}/styles"), "styles.xml"),
        ("rId2", &format!("{OFFICE}/settings"), "/word/settings.xml"),
        ("rId3", &format!("{OFFICE}/theme"), "theme/theme1.xml"),
        (
            "rId4",
            "http://schemas.example.org/relationships/custom",
            "../customXml/item1.xml",
        ),
    ]);
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/_rels/document.xml.rels", &document_rels),
        ("word/styles.xml", STYLES_XML.as_bytes()),
        ("word/settings.xml", b"<w:settings/>"),
        ("word/theme/theme1.xml", b"<a:theme/>"),
        ("customXml/item1.xml", b"<item/>"),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();

    let rels = pkg.relationships("word/document.xml").unwrap();
    assert_eq!(rels.len(), 4);
    // Relative to the source part's directory.
    assert_eq!(rels[0].target, "word/styles.xml");
    assert_eq!(rels[0].kind, RelKind::Styles);
    assert_eq!(rels[1].target, "word/settings.xml");
    assert_eq!(rels[1].kind, RelKind::Settings);
    assert_eq!(rels[2].target, "word/theme/theme1.xml");
    assert_eq!(rels[2].kind, RelKind::Theme);
    // ../ escapes one directory; unknown type does not fail opening.
    assert_eq!(rels[3].target, "customXml/item1.xml");
    assert_eq!(
        rels[3].kind,
        RelKind::Other("http://schemas.example.org/relationships/custom".to_owned())
    );
}

#[test]
fn external_relationships_are_kept_raw() {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    xml.push_str(&format!(
        r#"<Relationship Id="rId1" Type="{OFFICE}/hyperlink" Target="https://example.com/page" TargetMode="External"/>"#
    ));
    xml.push_str("</Relationships>");
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/_rels/document.xml.rels", xml.as_bytes()),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();

    let rels = pkg.relationships("word/document.xml").unwrap();
    assert_eq!(rels.len(), 1);
    assert_eq!(rels[0].mode, TargetMode::External);
    // External targets are not resolved and not validated.
    assert_eq!(rels[0].target, "https://example.com/page");
    assert_eq!(rels[0].kind, RelKind::Other(format!("{OFFICE}/hyperlink")));
}

/// A link to a bookmark of the same document names no part (DOCX-NEW L4-49:
/// `Target="#_THIS_WEEK_IN"` without a `TargetMode`).
#[test]
fn a_fragment_target_is_kept_raw() {
    let document_rels = rels(&[("rId1", &format!("{OFFICE}/hyperlink"), "#_THIS_WEEK_IN")]);
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/_rels/document.xml.rels", &document_rels),
    ]);
    let pkg = Package::from_bytes(&bytes).expect("a bookmark link opens");
    let rels = pkg.relationships("word/document.xml").unwrap();
    assert_eq!(rels[0].target, "#_THIS_WEEK_IN");
    assert_eq!(rels[0].mode, TargetMode::External);
}

#[test]
fn broken_internal_relationship_fails_at_open() {
    let document_rels = rels(&[
        ("rId1", &format!("{OFFICE}/styles"), "missing.xml"), // relative to word/
    ]);
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/_rels/document.xml.rels", &document_rels),
    ]);
    let err = Package::from_bytes(&bytes).unwrap_err();
    assert!(
        matches!(
            &err,
            PkgError::RelationshipBroken { id, target }
                if id == "rId1" && target == "word/missing.xml"
        ),
        "got: {err:?}"
    );
}

#[test]
fn relationships_of_unknown_part_is_typed() {
    let pkg = Package::from_bytes(&common::minimal_docx()).unwrap();
    let err = pkg.relationships("word/nope.xml").unwrap_err();
    assert!(
        matches!(err, PkgError::PartMissing { ref name } if name == "word/nope.xml"),
        "got: {err:?}"
    );
}

#[test]
fn relationships_without_rels_part_is_empty() {
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    assert!(pkg.relationships("word/document.xml").unwrap().is_empty());
}

#[test]
fn known_relationship_kinds_are_recognized() {
    let document_rels = rels(&[
        ("rId1", &format!("{OFFICE}/header"), "header1.xml"),
        ("rId2", &format!("{OFFICE}/footer"), "footer1.xml"),
        ("rId3", &format!("{OFFICE}/footnotes"), "footnotes.xml"),
        ("rId4", &format!("{OFFICE}/endnotes"), "endnotes.xml"),
        ("rId5", &format!("{OFFICE}/numbering"), "numbering.xml"),
        ("rId6", &format!("{OFFICE}/image"), "media/image1.png"),
    ]);
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/_rels/document.xml.rels", &document_rels),
        ("word/header1.xml", b"<w:hdr/>"),
        ("word/footer1.xml", b"<w:ftr/>"),
        ("word/footnotes.xml", b"<w:footnotes/>"),
        ("word/endnotes.xml", b"<w:endnotes/>"),
        ("word/numbering.xml", b"<w:numbering/>"),
        ("word/media/image1.png", b"\x89PNG\r\n\x1a\n"),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    let rels = pkg.relationships("word/document.xml").unwrap();
    let kinds: Vec<&RelKind> = rels.iter().map(|rel| &rel.kind).collect();
    assert_eq!(
        kinds,
        vec![
            &RelKind::Header,
            &RelKind::Footer,
            &RelKind::Footnotes,
            &RelKind::Endnotes,
            &RelKind::Numbering,
            &RelKind::Image,
        ]
    );
}

#[test]
fn shortcuts_resolve_via_relationships_first() {
    // styles at a non-canonical name: only the relationship finds it.
    let document_rels = rels(&[("rId1", &format!("{OFFICE}/styles"), "mystyles.xml")]);
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/_rels/document.xml.rels", &document_rels),
        ("word/mystyles.xml", STYLES_XML.as_bytes()),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    assert_eq!(pkg.styles_part().unwrap().name, "word/mystyles.xml");
}

#[test]
fn shortcuts_fall_back_to_canonical_names() {
    let bytes = package(&[
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/styles.xml", STYLES_XML.as_bytes()),
        ("word/numbering.xml", b"<w:numbering/>"),
        ("word/theme/theme1.xml", b"<a:theme/>"),
        ("word/settings.xml", b"<w:settings/>"),
        ("docProps/core.xml", b"<cp:coreProperties/>"),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    assert_eq!(pkg.document_part().unwrap().name, "word/document.xml");
    assert_eq!(pkg.styles_part().unwrap().name, "word/styles.xml");
    assert_eq!(pkg.numbering_part().unwrap().name, "word/numbering.xml");
    assert_eq!(pkg.theme_part().unwrap().name, "word/theme/theme1.xml");
    assert_eq!(pkg.settings_part().unwrap().name, "word/settings.xml");
    assert_eq!(
        pkg.core_properties_part().unwrap().name,
        "docProps/core.xml"
    );
}

#[test]
fn core_properties_resolves_via_package_rels() {
    // core properties at a non-canonical name, found through the
    // package-level relationship.
    let package_rels = rels(&[(
        "rId1",
        &format!("{PACKAGE_NS}/metadata/core-properties"),
        "meta/core.xml",
    )]);
    let bytes = package(&[
        ("_rels/.rels", &package_rels),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("meta/core.xml", b"<cp:coreProperties/>"),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    assert_eq!(pkg.core_properties_part().unwrap().name, "meta/core.xml");
}

#[test]
fn media_parts_list_word_media() {
    let bytes = package(&[
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/media/image1.png", b"\x89PNG\r\n\x1a\n"),
        ("word/media/image2.emf", b"\x01\x00\x00\x00"),
        ("word/styles.xml", STYLES_XML.as_bytes()),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    let names: Vec<&str> = pkg.media_parts().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["word/media/image1.png", "word/media/image2.emf"]
    );
}

#[test]
fn malformed_rels_xml_is_typed() {
    // Truncated relationships XML: opening tag never closed.
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        (
            "word/_rels/document.xml.rels",
            b"<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1'",
        ),
    ]);
    let err = Package::from_bytes(&bytes).unwrap_err();
    assert!(
        matches!(err, PkgError::RelsInvalid(ref msg) if msg.contains("word/_rels/document.xml.rels")),
        "got: {err:?}"
    );
}
