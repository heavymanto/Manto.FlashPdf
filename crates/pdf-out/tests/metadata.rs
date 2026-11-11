// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of the Info dict metadata (task T12, interface I-07
//! Q4): title/author/subject from `core.xml` travel as PDF text
//! strings (UTF-16BE with BOM), the producer is the fixed product
//! string, absent fields stay absent, `dc:description` is not
//! copied (parity with the observed reference behavior).
//!
//! RED stage: compile-time (the contract types do not exist yet).

mod support;

use mrp_units::Twips;
use pdf_out::{Metadata, RenderDocument, RenderPage, render};

fn empty_pages_document(metadata: Metadata) -> RenderDocument {
    RenderDocument {
        pages: vec![RenderPage {
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: Vec::new(),
        }],
        fonts: Vec::new(),
        metadata,
    }
}

/// The PDF literal-string bytes of `text`: UTF-16BE with BOM.
fn pdf_text_string(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFE, 0xFF];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_be_bytes());
    }
    bytes
}

#[test]
fn the_info_dict_carries_the_core_properties() {
    let doc = empty_pages_document(Metadata {
        title: Some("Preventivo n. 2026/1".to_string()),
        author: Some("Davide Rinaldi".to_string()),
        subject: Some("Corpus sintetico MRP — commerciale".to_string()),
        producer: "MRP 0.1.0".to_string(),
    });
    let bytes = render(&doc).expect("render must succeed");

    for (key, value) in [
        (&b"/Title"[..], "Preventivo n. 2026/1"),
        (b"/Author", "Davide Rinaldi"),
        (b"/Subject", "Corpus sintetico MRP — commerciale"),
        (b"/Producer", "MRP 0.1.0"),
    ] {
        let mut needle = key.to_vec();
        needle.extend_from_slice(&pdf_text_string(value));
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "the Info dict must carry {key:?} = {value:?} as a UTF-16BE text string"
        );
    }
}

#[test]
fn absent_fields_stay_absent() {
    let doc = empty_pages_document(Metadata {
        title: None,
        author: None,
        subject: None,
        producer: "MRP 0.1.0".to_string(),
    });
    let bytes = render(&doc).expect("render must succeed");
    for key in [&b"/Title"[..], b"/Author", b"/Subject"] {
        assert!(
            !bytes.windows(key.len()).any(|w| w == key),
            "an absent field must not appear: {key:?}"
        );
    }
    assert!(
        bytes.windows(8).any(|w| w == b"/Producer"),
        "the producer is always present"
    );
}
