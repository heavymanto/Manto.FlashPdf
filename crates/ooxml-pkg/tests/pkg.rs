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

//! L1 tests of `ooxml-pkg` (interface I-01, task T05 — cycle 1:
//! package opening, parts, content types, `read_part`, typed errors).
//!
//! Fixtures come from the shared `common` module: tiny in-memory ZIPs
//! built with the write side of the `zip` dependency itself
//! (ADR-0003). No files on disk (except one `open(path)` test on a
//! temp file), no bench needed.

mod common;

use common::{DOC_CT, DOCUMENT_XML, PACKAGE_RELS, RELS_CT, minimal_docx, zip_bytes};
use ooxml_pkg::{Package, PackageOptions, PkgError};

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
    let path = std::env::temp_dir().join(format!("mantoconvert-ooxml-{}.docx", std::process::id()));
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
fn tolerates_part_without_content_type() {
    // extra.bin has neither an Override nor a Default for its
    // extension. Re-pin of causa 5 (law L-CTYPETOLER): the golden
    // master opens packages with untyped parts (L0-01 media it
    // renders, L5-147 junk) - the part carries the octet-stream
    // fallback instead of failing the open. A malformed
    // [Content_Types] stream still fails (the test above).
    let bytes = zip_bytes(&[
        ("[Content_Types].xml", common::CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/extra.bin", b"\x00\x01"),
    ]);
    let pkg = Package::from_bytes(&bytes).expect("the untyped part is tolerated");
    let extra = pkg
        .parts()
        .iter()
        .find(|p| p.name == "word/extra.bin")
        .expect("the part stays in the index");
    assert_eq!(extra.content_type, "application/octet-stream");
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
