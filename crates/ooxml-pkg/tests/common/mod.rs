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

//! Shared fixtures for the L1 tests of `ooxml-pkg`: in-memory
//! docx-shaped ZIP packages, plus byte-level patches of their ZIP
//! headers for hostile inputs the writer cannot produce (lying
//! sizes, encrypted flag, unsupported method).
//!
//! Every helper is deterministic; nothing touches the disk.

#![allow(dead_code)]

use std::io::Write as _;

pub const DOC_CT: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
pub const RELS_CT: &str = "application/vnd.openxmlformats-package.relationships+xml";

pub const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;

/// Generic content types: Defaults for the extensions used by the
/// fixtures (rels/xml/png/emf) plus the document Override.
pub const GENERIC_CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="emf" ContentType="image/x-emf"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;

pub const PACKAGE_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

pub const DOCUMENT_XML: &str =
    r#"<?xml version="1.0"?><w:document xmlns:w="urn:x"><w:body><w:p/></w:body></w:document>"#;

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

/// The smallest valid docx-shaped package: content types, package
/// relationships, one document part.
pub fn minimal_docx() -> Vec<u8> {
    zip_bytes(&[
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
    ])
}

/// A package with the generic content types plus the given entries.
pub fn package(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut all: Vec<(&str, &[u8])> =
        vec![("[Content_Types].xml", GENERIC_CONTENT_TYPES.as_bytes())];
    all.extend_from_slice(entries);
    zip_bytes(&all)
}

/// A package whose `word/document.xml` declares 1 KiB uncompressed
/// but actually inflates to 8 MiB (deflated zeros): the header lies,
/// only the decompression-time counters can catch it.
pub fn mendacious_docx() -> Vec<u8> {
    let mut bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", &vec![0u8; 8 * 1024 * 1024]),
    ]);
    patch_uncompressed_size(&mut bytes, "word/document.xml", 1024);
    bytes
}

// ---------------------------------------------------------------------------
// Byte-level ZIP header patching (hostile fixtures).
//
// Offsets follow the ZIP application note: central directory record
// (46-byte fixed part) and local file header (30-byte fixed part).

const EOCD_SIG: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const CENTRAL_SIG: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().expect("u16 slice"))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("u32 slice"))
}

fn write_u16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Offset of the central directory record of `entry`.
fn central_record_of(bytes: &[u8], entry: &str) -> usize {
    let eocd = bytes
        .windows(4)
        .rposition(|window| window == EOCD_SIG)
        .expect("EOCD not found");
    let mut pos = u32_at(bytes, eocd + 16) as usize;
    let count = u16_at(bytes, eocd + 10) as usize;
    for _ in 0..count {
        assert_eq!(
            &bytes[pos..pos + 4],
            &CENTRAL_SIG,
            "central directory signature"
        );
        let name_len = u16_at(bytes, pos + 28) as usize;
        let extra_len = u16_at(bytes, pos + 30) as usize;
        let comment_len = u16_at(bytes, pos + 32) as usize;
        let name = String::from_utf8_lossy(&bytes[pos + 46..pos + 46 + name_len]).into_owned();
        if name == entry {
            return pos;
        }
        pos += 46 + name_len + extra_len + comment_len;
    }
    panic!("entry '{entry}' not found in the central directory");
}

/// Offset of the local header of the entry whose central record is at
/// `central`.
fn local_header_of(bytes: &[u8], central: usize) -> usize {
    u32_at(bytes, central + 42) as usize
}

/// Rewrite the compression method of one entry (central + local).
pub fn patch_method(bytes: &mut [u8], entry: &str, method: u16) {
    let central = central_record_of(bytes, entry);
    write_u16(bytes, central + 10, method);
    let local = local_header_of(bytes, central);
    write_u16(bytes, local + 8, method);
}

/// Set the general-purpose flag bit 0 (encrypted) of one entry.
pub fn patch_encrypted_flag(bytes: &mut [u8], entry: &str) {
    let central = central_record_of(bytes, entry);
    write_u16(bytes, central + 8, u16_at(bytes, central + 8) | 0x1);
    let local = local_header_of(bytes, central);
    write_u16(bytes, local + 6, u16_at(bytes, local + 6) | 0x1);
}

/// Rewrite the declared uncompressed size of one entry (central +
/// local): the fixture for lying headers.
pub fn patch_uncompressed_size(bytes: &mut [u8], entry: &str, size: u32) {
    let central = central_record_of(bytes, entry);
    write_u32(bytes, central + 24, size);
    let local = local_header_of(bytes, central);
    write_u32(bytes, local + 22, size);
}
