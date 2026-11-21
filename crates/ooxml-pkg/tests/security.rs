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
//! anti zip-bomb limits, hostile containers, part streaming).

mod common;

use std::io::Read as _;

use common::{
    DOCUMENT_XML, GENERIC_CONTENT_TYPES, PACKAGE_RELS, mendacious_docx, minimal_docx, package,
    patch_encrypted_flag, patch_method,
};
use ooxml_pkg::{Package, PackageOptions, PkgError};

fn options(max_parts: usize, max_part_size: u64, max_total: u64) -> PackageOptions {
    PackageOptions {
        max_parts,
        max_part_size,
        max_total_uncompressed: max_total,
    }
}

#[test]
fn too_many_parts_fails_at_open() {
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/extra.xml", b"<x/>"),
    ]);
    let err = Package::from_bytes_with(&bytes, &options(3, u64::MAX, u64::MAX)).unwrap_err();
    assert!(
        matches!(err, PkgError::TooManyParts { count: 4, limit: 3 }),
        "got: {err:?}"
    );
}

#[test]
fn part_too_large_fails_at_open_by_declared_size() {
    // The first entry in ZIP order is [Content_Types].xml (~330 B),
    // larger than the limit: the declared-size check trips there.
    let bytes = minimal_docx();
    let err = Package::from_bytes_with(&bytes, &options(1000, 100, u64::MAX)).unwrap_err();
    assert!(
        matches!(
            err,
            PkgError::PartTooLarge { ref name, size, limit: 100 }
                if name == "[Content_Types].xml" && size > 100
        ),
        "got: {err:?}"
    );
}

#[test]
fn total_too_large_fails_at_open_by_declared_sum() {
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", DOCUMENT_XML.as_bytes()),
        ("word/one.xml", &[7u8; 300]),
        ("word/two.xml", &[7u8; 300]),
        ("word/three.xml", &[7u8; 300]),
        ("word/four.xml", &[7u8; 300]),
    ]);
    let err = Package::from_bytes_with(&bytes, &options(1000, u64::MAX, 1000)).unwrap_err();
    assert!(
        matches!(err, PkgError::TotalTooLarge { total, limit: 1000 } if total > 1000),
        "got: {err:?}"
    );
}

#[test]
fn mendacious_part_size_fails_during_read() {
    // Declared 1 KiB, inflates to 8 MiB: opening passes (the header
    // lies within the limits), the decompression counter must not.
    let bytes = mendacious_docx();
    let pkg = Package::from_bytes_with(&bytes, &options(1000, 64 * 1024, u64::MAX))
        .expect("declared sizes are within the limits");
    let err = pkg.read_part("word/document.xml").unwrap_err();
    assert!(
        matches!(
            err,
            PkgError::PartTooLarge { ref name, limit, .. }
                if name == "word/document.xml" && limit == 64 * 1024
        ),
        "got: {err:?}"
    );
}

#[test]
fn mendacious_total_fails_during_read() {
    // Per-part limit generous, total limit small: the cumulative
    // counter trips while decompressing the lying part.
    let bytes = mendacious_docx();
    let pkg = Package::from_bytes_with(&bytes, &options(1000, 16 * 1024 * 1024, 1024 * 1024))
        .expect("declared sizes are within the limits");
    let err = pkg.read_part("word/document.xml").unwrap_err();
    assert!(
        matches!(err, PkgError::TotalTooLarge { limit, .. } if limit == 1024 * 1024),
        "got: {err:?}"
    );
}

#[test]
fn encrypted_entry_fails_at_open() {
    let mut bytes = minimal_docx();
    patch_encrypted_flag(&mut bytes, "word/document.xml");
    let err = Package::from_bytes(&bytes).unwrap_err();
    assert!(matches!(err, PkgError::Encrypted), "got: {err:?}");
}

#[test]
fn unsupported_compression_fails_at_open() {
    // Method 12 = bzip2, known to the ZIP layer but not compiled in
    // (deflate-miniz only): rejected at the opening scan.
    let mut bytes = minimal_docx();
    patch_method(&mut bytes, "word/document.xml", 12);
    let err = Package::from_bytes(&bytes).unwrap_err();
    assert!(
        matches!(err, PkgError::UnsupportedCompression(ref method) if !method.is_empty()),
        "got: {err:?}"
    );
}

#[test]
fn open_stream_reads_part_bytes() {
    let pkg = Package::from_bytes(&minimal_docx()).unwrap();
    let mut stream = pkg.open_stream("word/document.xml").unwrap();
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, DOCUMENT_XML.as_bytes());
}

#[test]
fn open_stream_missing_part_is_typed() {
    let pkg = Package::from_bytes(&minimal_docx()).unwrap();
    let err = pkg.open_stream("word/nope.xml").unwrap_err();
    assert!(
        matches!(err, PkgError::PartMissing { ref name } if name == "word/nope.xml"),
        "got: {err:?}"
    );
}

#[test]
fn open_stream_enforces_part_limit() {
    let bytes = mendacious_docx();
    let pkg = Package::from_bytes_with(&bytes, &options(1000, 64 * 1024, u64::MAX))
        .expect("declared sizes are within the limits");
    let mut stream = pkg.open_stream("word/document.xml").unwrap();
    let mut buffer = [0u8; 1024];
    let err = stream.read(&mut buffer).unwrap_err();
    let inner = err
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<PkgError>())
        .expect("io error wraps a typed PkgError");
    assert!(
        matches!(inner, PkgError::PartTooLarge { name, .. } if name == "word/document.xml"),
        "got: {inner:?}"
    );
}

#[test]
fn concurrent_streams_do_not_deadlock() {
    let pkg = Package::from_bytes(&minimal_docx()).unwrap();
    let mut first = pkg.open_stream("word/document.xml").unwrap();
    let mut second = pkg.open_stream("_rels/.rels").unwrap();

    let mut head = [0u8; 20];
    first.read_exact(&mut head).unwrap();

    let mut second_bytes = Vec::new();
    second.read_to_end(&mut second_bytes).unwrap();
    assert_eq!(second_bytes, PACKAGE_RELS.as_bytes());

    let mut rest = Vec::new();
    first.read_to_end(&mut rest).unwrap();
    assert_eq!([&head[..], &rest[..]].concat(), DOCUMENT_XML.as_bytes());
}

#[test]
fn stream_serves_parts_larger_than_one_chunk() {
    // A part bigger than the internal chunk (256 KiB) forces
    // multiple refills, each re-opening the entry and skipping past
    // the bytes already served: the stream must reconstruct the
    // part exactly, and reads smaller than the chunk must be
    // served from the chunk buffer without extra work.
    let document = vec![b'z'; 600 * 1024];
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", &document),
    ]);
    let pkg = Package::from_bytes(&bytes).unwrap();
    let mut stream = pkg.open_stream("word/document.xml").unwrap();
    let mut read = Vec::new();
    // Odd-sized slices: partial chunk consumption between refills.
    let mut buffer = [0u8; 1000];
    loop {
        let count = stream.read(&mut buffer).unwrap();
        if count == 0 {
            break;
        }
        read.extend_from_slice(&buffer[..count]);
    }
    assert_eq!(read, document);
}

#[test]
fn repeated_reads_count_against_total() {
    // The total counter is cumulative across reads (conservative,
    // documented in I-01's ownership rules). The budget is computed
    // from the fixture itself: opening serves GENERIC_CONTENT_TYPES
    // + PACKAGE_RELS, then one read of the document fits with one
    // byte to spare - the second read must trip. (The original
    // hand-written 800-byte budget was wrong: opening + first read
    // already reaches 811, so the first read tripped instead of the
    // second; the semantics tested are unchanged.)
    let document = vec![b'x'; 4 * 1024];
    let bytes = package(&[
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", &document),
    ]);
    let opening = GENERIC_CONTENT_TYPES.len() + PACKAGE_RELS.len();
    let budget = (opening + document.len() + 1) as u64;
    let pkg = Package::from_bytes_with(&bytes, &options(100, u64::MAX, budget)).unwrap();
    assert_eq!(pkg.read_part("word/document.xml").unwrap(), document);
    let err = pkg.read_part("word/document.xml").unwrap_err();
    assert!(
        matches!(err, PkgError::TotalTooLarge { .. }),
        "got: {err:?}"
    );
}
