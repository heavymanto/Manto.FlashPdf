// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of the merge amendment of the render contract (task T13,
//! interface I-07, Q6 ratified 11 Nov 2026): `merge` fuses the
//! `RenderDocument`s MantoConvertPdf produced in the same batch - pages
//! concatenated in order, font table unified with remapped run
//! references, document metadata dropped but the producer kept.
//!
//! RED stage: compile-time. `pdf_out::merge` does not exist yet
//! (E0432).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PdfOutError, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine,
    RenderPage, merge, render,
};

use support::{FaceSpec, face_bytes, to_unicode, widths};

/// A face spec with a distinguishing advance, so two specs build two
/// byte-distinct font programs.
fn face_a() -> FaceSpec {
    FaceSpec::new().with_glyph('A', 330)
}

fn face_b() -> FaceSpec {
    FaceSpec::new().with_glyph('B', 220)
}

fn probe_font(spec: &FaceSpec, name: &str) -> RenderFont {
    RenderFont {
        name: name.to_string(),
        bytes: face_bytes(spec),
        face_index: 0,
        units_per_em: spec.units_per_em,
        underline: pdf_out::PostUnderline {
            position_units: spec.post.0,
            thickness_units: spec.post.1,
        },
        win: pdf_out::WinBox {
            ascent_units: spec.win.0,
            descent_units: spec.win.1,
        },
        to_unicode: to_unicode(spec),
        widths: widths(spec),
    }
}

/// A one-page document with one run of one glyph of font `font`, on a
/// page `width_tw` twips wide (so the tests can tell pages apart).
fn one_page_document(width_tw: i32, spec: &FaceSpec, font: usize) -> RenderDocument {
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            anchored_images: Vec::new(),
            width_tw: Twips::new(width_tw),
            height_tw: Twips::new(16838),
            lines: vec![RenderLine {
                baseline_tw: Twips::new(2000),
                images: Vec::new(),
                runs: vec![PlacedRun {
                    font,
                    size_pt: 11.0,
                    x_tw: Twips::new(1440),
                    color: Color::default(),
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs: vec![PlacedGlyph {
                        id: support::glyph_id(spec, spec.glyphs[0].0),
                        advance_pt: 3.63,
                        x_offset_pt: 0.0,
                    }],

                    spans: Vec::new(),
                }],
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![probe_font(spec, "ProbeFace")],
        metadata: Metadata {
            title: Some("Source".to_string()),
            author: None,
            subject: None,
            producer: "MantoConvertPdf test".to_string(),
        },
    }
}

#[test]
fn merge_rejects_an_empty_batch() {
    let error = merge(&[]).expect_err("nothing to merge is an error");
    assert!(matches!(error, PdfOutError::InvalidDocument(_)));
}

#[test]
fn merge_of_one_document_keeps_it_intact() {
    let doc = one_page_document(11906, &face_a(), 0);
    let merged = merge(std::slice::from_ref(&doc)).expect("a single document merges");
    assert_eq!(merged.pages.len(), 1);
    assert_eq!(merged.pages[0].width_tw, Twips::new(11906));
    assert_eq!(merged.fonts.len(), 1);
}

#[test]
fn merge_concatenates_the_pages_in_order() {
    let first = one_page_document(10000, &face_a(), 0);
    let mut second = one_page_document(20000, &face_b(), 0);
    second.pages.push(second.pages[0].clone());

    let merged = merge(&[first, second]).expect("the two documents merge");
    assert_eq!(merged.pages.len(), 3, "the page count is the sum");
    let widths: Vec<i32> = merged
        .pages
        .iter()
        .map(|page| page.width_tw.get())
        .collect();
    assert_eq!(
        widths,
        vec![10000, 20000, 20000],
        "the order is the input order"
    );
}

#[test]
fn merge_unifies_the_font_table_and_remaps_the_runs() {
    // Both documents use face X (byte-identical programs); the
    // second also uses face Y.
    let x_first = one_page_document(11906, &face_a(), 0);
    let mut x_second = one_page_document(11906, &face_a(), 0);
    x_second.fonts.push(probe_font(&face_b(), "FaceY"));
    x_second.pages[0].lines[0].runs.push(PlacedRun {
        font: 1,
        size_pt: 11.0,
        x_tw: Twips::new(2400),
        color: Color::default(),
        underline: false,
        highlight: None,
        baseline_offset_tw: Twips::new(0),
        glyphs: vec![PlacedGlyph {
            id: support::glyph_id(&face_b(), 'B'),
            advance_pt: 2.42,
            x_offset_pt: 0.0,
        }],

        spans: Vec::new(),
    });

    let merged = merge(&[x_first, x_second]).expect("the two documents merge");
    assert_eq!(
        merged.fonts.len(),
        2,
        "the shared face is deduplicated, the distinct one is kept"
    );
    // Page 0 (from the first document) still points at X.
    assert_eq!(merged.pages[0].lines[0].runs[0].font, 0);
    // Page 1 (from the second document): X remapped to 0, Y to 1.
    assert_eq!(merged.pages[1].lines[0].runs[0].font, 0);
    assert_eq!(merged.pages[1].lines[0].runs[1].font, 1);
}

#[test]
fn merge_drops_the_document_metadata_but_keeps_the_producer() {
    let mut first = one_page_document(11906, &face_a(), 0);
    first.metadata = Metadata {
        title: Some("First".to_string()),
        author: Some("A".to_string()),
        subject: Some("S".to_string()),
        producer: "MantoConvertPdf first".to_string(),
    };
    let mut second = one_page_document(11906, &face_b(), 0);
    second.metadata.producer = "MantoConvertPdf second".to_string();

    let merged = merge(&[first, second]).expect("the two documents merge");
    assert_eq!(merged.metadata.title, None, "no invented title");
    assert_eq!(merged.metadata.author, None);
    assert_eq!(merged.metadata.subject, None);
    assert_eq!(
        merged.metadata.producer, "MantoConvertPdf first",
        "the producer of the first document carries over"
    );
}

#[test]
fn the_merged_document_renders_deterministically() {
    let first = one_page_document(11906, &face_a(), 0);
    let second = one_page_document(11906, &face_b(), 0);

    let merged_a = merge(&[first.clone(), second.clone()]).expect("merge one");
    let merged_b = merge(&[first, second]).expect("merge two");
    let bytes_a = render(&merged_a).expect("the merged document renders");
    let bytes_b = render(&merged_b).expect("the merged document renders");
    assert_eq!(bytes_a, bytes_b, "merge then render is deterministic");
    assert!(bytes_a.starts_with(b"%PDF-"));
}
