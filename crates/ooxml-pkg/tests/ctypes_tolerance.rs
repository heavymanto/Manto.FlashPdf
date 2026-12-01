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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the content-types tolerance (DOCX-NEW campaign,
//! causa 5 PKG-TOLLERANZA - law L-CTYPETOLER): the golden master
//! opens two package shapes our strict check rejects, and the
//! campaign corpus carries both (`TMP\docx-new\passo0_c5_*.py`):
//!
//! - **Override-only packages** (L6-86, L6-87, L0-01): no `Default`
//!   entries at all - every part is typed by an `Override`, and the
//!   Content Types stream itself is not typed by anything. The
//!   stream is NOT a package part (ECMA-376 Part 2 §6.2): requiring
//!   a type for it was our over-application of the every-part-typed
//!   rule; normal packages pass by accident (their `Default
//!   Extension="xml"` covers the stream's own name).
//! - **Untyped parts** (L0-01 `word/media/image1.png` - which the
//!   golden RENDERS, 640x100 + smask; L5-147 `[trash]/0000.dat`
//!   junk): a part without a type entry carries the octet-stream
//!   fallback and the package opens. The consumers never trusted
//!   the MIME (media load by content sniffing), so nothing
//!   downstream changes; the corpus files all carry proper
//!   Defaults, so the tolerance never fires there (byte-immune).
//!
//! A malformed content-types stream still fails
//! (`ContentTypesInvalid`), and a missing stream still fails
//! (`ContentTypesMissing`).

mod common;

use common::{DOCUMENT_XML, PACKAGE_RELS, zip_bytes};

/// An Override-only content-types stream: every part typed by an
/// explicit `Override`, no `Default` at all (the L6-86 shape).
fn override_only_types() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Override PartName="/_rels/.rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
        r#"</Types>"#,
    )
    .to_string()
}

#[test]
fn override_only_package_opens() {
    // The stream itself is not a part (Part 2 §6.2): the package
    // opens, both parts typed by their Overrides.
    let bytes = zip_bytes(&[
        ("[Content_Types].xml", override_only_types().as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
    ]);
    let pkg = ooxml_pkg::Package::from_bytes(&bytes).expect("the override-only package opens");
    let doc = pkg.document_part().expect("document part");
    assert_eq!(
        doc.content_type,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"
    );
    let part = pkg
        .parts()
        .iter()
        .find(|p| p.name == "[Content_Types].xml")
        .expect("the stream stays in the part index");
    assert_eq!(
        part.content_type, "application/vnd.openxmlformats-package.content-types+xml",
        "the stream carries its implicit OPC type"
    );
}

#[test]
fn untyped_part_carries_the_octet_stream_fallback() {
    // extra.bin has neither an Override nor a Default (the L5-147
    // junk-part shape): the package opens and the part is readable,
    // typed octet-stream.
    let bytes = zip_bytes(&[
        ("[Content_Types].xml", common::CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/extra.bin", b"\x00\x01"),
    ]);
    let pkg = ooxml_pkg::Package::from_bytes(&bytes).expect("the untyped part is tolerated");
    let extra = pkg
        .parts()
        .iter()
        .find(|p| p.name == "word/extra.bin")
        .expect("the untyped part stays in the index");
    assert_eq!(extra.content_type, "application/octet-stream");
    assert_eq!(
        pkg.read_part("word/extra.bin")
            .expect("the part is readable"),
        b"\x00\x01"
    );
}

#[test]
fn untyped_media_part_opens_and_reads() {
    // The L0-01 shape: an image part with no type entry, referenced
    // by a relationship. The package opens and the bytes read (the
    // engine sniffs the PNG signature - it never trusted the MIME).
    let bytes = zip_bytes(&[
        ("[Content_Types].xml", common::CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/media/image1.png", b"\x89PNG\r\n\x1a\n"),
    ]);
    let pkg = ooxml_pkg::Package::from_bytes(&bytes).expect("the untyped media part is tolerated");
    assert_eq!(
        pkg.read_part("word/media/image1.png")
            .expect("the image reads"),
        b"\x89PNG\r\n\x1a\n"
    );
}
