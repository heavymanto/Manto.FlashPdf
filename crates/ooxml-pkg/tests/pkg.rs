// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of `ooxml-pkg` (interface I-01, task T05 — cycle 1:
//! package opening, parts, content types, `read_part`, typed errors).
//!
//! Every fixture is a tiny ZIP built in memory with the write side of
//! the `zip` dependency itself (ADR-0003): no files on disk (except
//! one `open(path)` test on a temp file), no bench needed.

use std::io::Write as _;

use ooxml_pkg::{Package, PackageOptions, PkgError};

const DOC_CT: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
const RELS_CT: &str = "application/vnd.openxmlformats-package.relationships+xml";

const CONTENT_TYPES: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
    r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
    r#"<Default Extension="xml" ContentType="application/xml"/>"#,
    r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
    r#"</Types>"#,
);

const PACKAGE_RELS: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>"#,
    r#"</Relationships>"#,
);

const DOCUMENT_XML: &str =
    r#"<?xml version="1.0"?><w:document xmlns:w="urn:x"><w:body><w:p/></w:body></w:document>"#;

/// Build a minimal in-memory ZIP from (name, data) entries.
fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        writer.start_file(*name, options).expect("start_file");
        writer.write_all(data).expect("write entry");
    }
    writer.finish().expect("finish zip").into_inner()
}

/// The smallest valid docx-shaped package: content types, package
/// relationships, one document part.
fn minimal_docx() -> Vec<u8> {
    zip_bytes(&[
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
    ])
}

#[test]
fn opens_minimal_docx_from_bytes() {
    let pkg = Package::from_bytes(&minimal_docx()).expect("valid minimal docx");
    assert_eq!(pkg.parts().len(), 3);

    let doc = pkg.document_part().expect("document part");
    assert_eq!(doc.name, "word/document.xml");
    assert_eq!(doc.content_type, DOC_CT);
    assert_eq!(doc.uncompressed_size, DOCUMENT_XML.len() as u64);

    let bytes = pkg.read_part("word/document.xml").expect("read document");
    assert_eq!(bytes, DOCUMENT_XML.as_bytes());
}

#[test]
fn resolves_content_type_by_default_extension() {
    let pkg = Package::from_bytes(&minimal_docx()).unwrap();
    let rels = pkg
        .parts()
        .iter()
        .find(|p| p.name == "_rels/.rels")
        .expect("package rels part");
    assert_eq!(rels.content_type, RELS_CT);
}

#[test]
fn canonicalizes_leading_slash_on_read() {
    let pkg = Package::from_bytes(&minimal_docx()).unwrap();
    let bytes = pkg
        .read_part("/word/document.xml")
        .expect("leading slash must be canonicalized");
    assert_eq!(bytes, DOCUMENT_XML.as_bytes());
}

#[test]
fn opens_from_file_with_and_without_options() {
    let path = std::env::temp_dir().join(format!("mrp-ooxml-{}.docx", std::process::id()));
    std::fs::write(&path, minimal_docx()).expect("write temp docx");
    let with_default = Package::open(&path).expect("open with defaults");
    let with_options =
        Package::open_with(&path, &PackageOptions::default()).expect("open with options");
    assert_eq!(with_default.parts().len(), with_options.parts().len());
    assert_eq!(
        with_default.read_part("word/document.xml").unwrap(),
        with_options.read_part("word/document.xml").unwrap(),
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn rejects_not_a_zip() {
    let err = Package::from_bytes(b"this is not a zip file at all").unwrap_err();
    assert!(matches!(err, PkgError::NotAZip), "got: {err:?}");
    assert!(!err.to_string().is_empty());
}

#[test]
fn rejects_missing_content_types() {
    let bytes = zip_bytes(&[("word/document.xml", DOCUMENT_XML.as_bytes())]);
    let err = Package::from_bytes(&bytes).unwrap_err();
    assert!(matches!(err, PkgError::ContentTypesMissing), "got: {err:?}");
}

#[test]
fn rejects_malformed_content_types_xml() {
    let bytes = zip_bytes(&[
        // Truncated XML: opening tag never closed.
        (r#"[Content_Types].xml"#, b"<Types xmlns='broken'"),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
    ]);
    let err = Package::from_bytes(&bytes).unwrap_err();
    assert!(
        matches!(err, PkgError::ContentTypesInvalid(_)),
        "got: {err:?}"
    );
}

#[test]
fn rejects_part_without_content_type() {
    // extra.bin has neither an Override nor a Default for its
    // extension: the package is not a valid OPC container.
    let bytes = zip_bytes(&[
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/extra.bin", b"\x00\x01"),
    ]);
    let err = Package::from_bytes(&bytes).unwrap_err();
    assert!(
        matches!(err, PkgError::ContentTypesInvalid(ref msg) if msg.contains("extra.bin")),
        "got: {err:?}"
    );
}

#[test]
fn read_part_missing_is_typed() {
    let pkg = Package::from_bytes(&minimal_docx()).unwrap();
    let err = pkg.read_part("word/nope.xml").unwrap_err();
    assert!(
        matches!(err, PkgError::PartMissing { ref name } if name == "word/nope.xml"),
        "got: {err:?}"
    );
}

#[test]
fn default_options_are_conservative() {
    let options = PackageOptions::default();
    assert!(
        options.max_parts >= 1_000,
        "max_parts: {}",
        options.max_parts
    );
    assert!(
        options.max_part_size >= 64 * 1024 * 1024,
        "max_part_size: {}",
        options.max_part_size
    );
    assert!(
        options.max_total_uncompressed >= 1024 * 1024 * 1024,
        "max_total_uncompressed: {}",
        options.max_total_uncompressed
    );
}

#[test]
fn package_is_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Package>();
}
