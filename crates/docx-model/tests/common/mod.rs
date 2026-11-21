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

//! Shared fixtures for the L1 tests of the `docx-model` parser
//! (task T07): tiny in-memory docx-shaped ZIP packages. Every
//! helper is deterministic; nothing touches the disk.

#![allow(dead_code)]

use std::io::Write as _;

/// WordprocessingML and relationship namespaces, as Word writes
/// them.
pub const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;

pub const PACKAGE_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

/// Document-level relationships: one external hyperlink (`rId5`)
/// and one internal header part (`rId7`).
pub const DOCUMENT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId5" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.com/" TargetMode="External"/><Relationship Id="rId7" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/></Relationships>"#;

/// A plain A4 sectPr, as python-docx writes it.
pub const DEFAULT_SECTPR: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1418" w:right="1134" w:bottom="1418" w:left="1134" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>"#;

/// Wrap a `w:body` inner fragment into a full document.
pub fn wrap_body(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W_NS}" xmlns:r="{R_NS}"><w:body>{inner}</w:body></w:document>"#
    )
}

/// Build a ZIP in memory from (name, data) entries.
pub fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        writer.start_file(*name, options).expect("start_file");
        writer.write_all(data).expect("write entry");
    }
    writer.finish().expect("finish zip").into_inner()
}

/// The smallest docx for these tests: content types, package
/// relationships, the given `word/document.xml`.
pub fn docx_bytes(document_xml: &str) -> Vec<u8> {
    docx_parts(document_xml.as_bytes(), None)
}

/// A docx whose document part carries relationships (hyperlink
/// tests): `word/_rels/document.xml.rels` plus a dummy header part
/// so the internal target validates (I-01).
pub fn docx_with_rels(document_xml: &str) -> Vec<u8> {
    docx_parts(
        document_xml.as_bytes(),
        Some((
            DOCUMENT_RELS.as_bytes(),
            b"<?xml version=\"1.0\"?><w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>".as_slice(),
        )),
    )
}

/// A docx whose document part carries arbitrary relationships and
/// arbitrary extra parts (T20a header/footer tests): the rels XML
/// is written verbatim as `word/_rels/document.xml.rels`, every
/// `parts` entry (canonical name, XML) lands in the package as-is.
/// The document root of `wrap_body` already declares `xmlns:r`, so
/// the body can carry `w:headerReference` elements; the parts carry
/// their own namespaces.
pub fn docx_with_parts(document_xml: &str, document_rels: &str, parts: &[(&str, &str)]) -> Vec<u8> {
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/_rels/document.xml.rels", document_rels.as_bytes()),
    ];
    for (name, xml) in parts {
        entries.push((name, xml.as_bytes()));
    }
    entries.push(("word/document.xml", document_xml.as_bytes()));
    zip_bytes(&entries)
}

fn docx_parts(document_xml: &[u8], rels: Option<(&[u8], &[u8])>) -> Vec<u8> {
    let mut entries: Vec<(&str, &[u8])> = vec![("[Content_Types].xml", CONTENT_TYPES.as_bytes())];
    match rels {
        Some((rels_xml, header)) => {
            entries.push(("_rels/.rels", PACKAGE_RELS.as_bytes()));
            entries.push(("word/_rels/document.xml.rels", rels_xml));
            entries.push(("word/header1.xml", header));
        }
        None => entries.push(("_rels/.rels", PACKAGE_RELS.as_bytes())),
    }
    entries.push(("word/document.xml", document_xml));
    zip_bytes(&entries)
}
