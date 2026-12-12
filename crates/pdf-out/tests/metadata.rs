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

//! L1 tests of the Info dict metadata (task T12, interface I-07
//! Q4): title/author/subject from `core.xml` travel as PDF text
//! strings, the producer is the fixed product string, absent
//! fields stay absent, `dc:description` is not copied (parity with
//! the observed reference behavior).
//!
//! Fixture correction, documented at GREEN (precedent: the T11
//! corrections): pdf-writer's `TextStr` writes bare-ASCII payloads
//! (bytes 32..=126) as PDF literal strings `(value)` and only
//! non-ASCII ones as UTF-16BE hex `<FEFF...>` (object.rs of
//! pdf-writer 0.15, upstream test `test_primitive!(TextStr("Hallo"),
//! b"(Hallo)")`). The RED assumed UTF-16BE for every value; the
//! helper below now mirrors the actual serialization law instead.
//!
//! RED stage: compile-time (the contract types do not exist yet).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{Metadata, RenderDocument, RenderPage, render};

fn empty_pages_document(metadata: Metadata) -> RenderDocument {
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: Vec::new(),
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: Vec::new(),
        metadata,
    }
}

/// The PDF serialization of a text string, mirroring pdf-writer's
/// `TextStr` law: literal `(value)` for bare-ASCII payloads, hex
/// UTF-16BE with BOM otherwise (`<FEFF...>`, uppercase hex digits -
/// upstream test `test_primitive!(TextStr("??!"), b"<FEFFD83DDE000021>")`).
fn pdf_text_string(text: &str) -> Vec<u8> {
    if text.bytes().all(|b| (32..=126).contains(&b)) {
        let mut bytes = vec![b'('];
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(b')');
        bytes
    } else {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"<FEFF");
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(format!("{unit:04X}").as_bytes());
        }
        bytes.push(b'>');
        bytes
    }
}

#[test]
fn the_info_dict_carries_the_core_properties() {
    let doc = empty_pages_document(Metadata {
        title: Some("Preventivo n. 2026/1".to_string()),
        author: Some("Davide Rinaldi".to_string()),
        subject: Some("Corpus sintetico MantoFlashPdf — commerciale".to_string()),
        producer: "MantoFlashPdf 0.1.0".to_string(),
    });
    let bytes = render(&doc).expect("render must succeed");

    for (key, value) in [
        (&b"/Title"[..], "Preventivo n. 2026/1"),
        (b"/Author", "Davide Rinaldi"),
        (b"/Subject", "Corpus sintetico MantoFlashPdf — commerciale"),
        (b"/Producer", "MantoFlashPdf 0.1.0"),
    ] {
        let mut needle = key.to_vec();
        needle.extend_from_slice(&pdf_text_string(value));
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "the Info dict must carry {key:?} = {value:?} as a text string"
        );
    }
}

#[test]
fn absent_fields_stay_absent() {
    let doc = empty_pages_document(Metadata {
        title: None,
        author: None,
        subject: None,
        producer: "MantoFlashPdf 0.1.0".to_string(),
    });
    let bytes = render(&doc).expect("render must succeed");
    for key in [&b"/Title"[..], b"/Author", b"/Subject"] {
        assert!(
            !bytes.windows(key.len()).any(|w| w == key),
            "an absent field must not appear: {key:?}"
        );
    }
    // Fixture correction, documented at GREEN: the window must be
    // as wide as the 9-byte needle - a size-8 window can never
    // match it (the RED would have been vacuously red).
    assert!(
        bytes.windows(b"/Producer".len()).any(|w| w == b"/Producer"),
        "the producer is always present"
    );
}
