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

//! L1 tests of the merge amendment of the render contract (task T13,
//! interface I-07, Q6 ratified 11 Nov 2026): `merge` fuses the
//! `RenderDocument`s MantoFlashPdf produced in the same batch - pages
//! concatenated in order, font table unified with remapped run
//! references, document metadata dropped but the producer kept.
//!
//! RED stage: compile-time. `pdf_out::merge` does not exist yet
//! (E0432).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PdfOutError, PlacedGlyph, PlacedRun, RenderDocument, RenderFont,
    RenderImagePixels, RenderImageXObject, RenderLine, RenderMath, RenderMathAtom, RenderPage,
    RenderTextbox, merge, render,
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
        synthetic: Default::default(),
    }
}

/// A one-page document with one run of one glyph of font `font`, on a
/// page `width_tw` twips wide (so the tests can tell pages apart).
fn one_page_document(width_tw: i32, spec: &FaceSpec, font: usize) -> RenderDocument {
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            width_tw: Twips::new(width_tw),
            height_tw: Twips::new(16838),
            lines: vec![RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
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
                    revision: None,
                    text_scale: 1.0,
                }],
                checkboxes: Vec::new(),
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
            producer: "MantoFlashPdf test".to_string(),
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
        revision: None,
        text_scale: 1.0,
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
fn merge_remaps_the_runs_and_images_inside_the_textboxes() {
    // Regression of the latent T22f defect, surfaced by the T14b
    // merge gate over the synthetic tier (mkt-10 carries a
    // `w:pict`): the textbox lines joined `RenderPage` after the
    // merge was written, so their run font references and line
    // image references were never remapped - a stale index that
    // silently points at the wrong font (or fails the render when
    // the shifted entry lacks the ToUnicode of the used glyph).
    let mut first = one_page_document(11906, &face_a(), 0);
    // A distinct image in the first document: the second document's
    // image 0 shifts to the merged index 1.
    first.images.push(RenderImageXObject {
        width_px: 2,
        height_px: 1,
        pixels: RenderImagePixels::PassthroughIdat(vec![1, 2, 3]),
    });
    let mut second = one_page_document(11906, &face_b(), 0);
    // One image in the textbox line, referencing the document's
    // image 0; the merged table shifts it.
    second.images.push(RenderImageXObject {
        width_px: 4,
        height_px: 4,
        pixels: RenderImagePixels::PassthroughIdat(vec![9; 11]),
    });
    second.pages[0].textboxes.push(RenderTextbox {
        x_tw: Twips::new(1000),
        y_tw: Twips::new(1000),
        width_tw: Twips::new(3000),
        height_tw: Twips::new(2000),
        fill: None,
        stroke: None,
        stroke_width_tw: Twips::new(0),
        dash: None,
        corner_radius_tw: Twips::new(0),
        lines: vec![RenderLine {
            rotated: false,
            downward: false,
            math: Vec::new(),
            baseline_tw: Twips::new(300),
            images: vec![pdf_out::RenderImage {
                image: 0,
                x_tw: Twips::new(0),
                y_tw: Twips::new(0),
                width_tw: Twips::new(960),
                height_tw: Twips::new(960),
                floating: false,
                behind_doc: false,
                crop: None,
            }],
            runs: vec![PlacedRun {
                font: 0,
                size_pt: 11.0,
                x_tw: Twips::new(120),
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
                revision: None,
                text_scale: 1.0,
            }],
            checkboxes: Vec::new(),
        }],
    });

    let merged = merge(&[first, second]).expect("the two documents merge");
    assert_eq!(merged.fonts.len(), 2, "face A and face B stay distinct");
    let textbox = &merged.pages[1].textboxes[0];
    // Face B is the merged font 1: the textbox run must point there.
    assert_eq!(
        textbox.lines[0].runs[0].font, 1,
        "the textbox runs remap like the page lines"
    );
    assert_eq!(
        textbox.lines[0].images[0].image, 1,
        "the textbox line images remap like the page line images"
    );
    // And the merged document renders: every used glyph keeps its
    // ToUnicode (the original symptom).
    let bytes = render(&merged).expect("the merged document renders");
    assert!(bytes.starts_with(b"%PDF-"));
}

#[test]
fn merge_drops_the_document_metadata_but_keeps_the_producer() {
    let mut first = one_page_document(11906, &face_a(), 0);
    first.metadata = Metadata {
        title: Some("First".to_string()),
        author: Some("A".to_string()),
        subject: Some("S".to_string()),
        producer: "MantoFlashPdf first".to_string(),
    };
    let mut second = one_page_document(11906, &face_b(), 0);
    second.metadata.producer = "MantoFlashPdf second".to_string();

    let merged = merge(&[first, second]).expect("the two documents merge");
    assert_eq!(merged.metadata.title, None, "no invented title");
    assert_eq!(merged.metadata.author, None);
    assert_eq!(merged.metadata.subject, None);
    assert_eq!(
        merged.metadata.producer, "MantoFlashPdf first",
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

#[test]
fn merge_remaps_the_fonts_of_the_math_atoms() {
    // The user's merge report (01/12/2026): «the document does not
    // compose: page 811 (math): font 3 (Calibri-Italic): math atom
    // glyph 91 is used but has no ToUnicode entry». The math zones
    // are inline boxes of the line - their atoms carry font indices
    // of their own, and the merge never walked them: a math face met
    // after other faces shifted the merged table, the atoms kept
    // their OLD index and landed on the wrong face (which lacked the
    // ToUnicode of the used glyph, failing the whole run).
    let first = one_page_document(11906, &face_a(), 0);
    let mut second = one_page_document(11906, &face_b(), 0);
    // One math zone on the page line: its atom references the
    // document's font 0 (face B) - the merged table shifts it to 1.
    second.pages[0].lines[0].math.push(RenderMath {
        atoms: vec![RenderMathAtom {
            font: 0,
            size_pt: 12.0,
            y_size_pt: 12.0,
            x_size_pt: 12.0,
            glyph: support::glyph_id(&face_b(), 'B'),
            text: 'B',
            x_tw: Twips::new(0),
            baseline_pt: 0.0,
            slanted: false,
        }],
        bars: Vec::new(),
        unmapped: Vec::new(),
        width_tw: Twips::new(240),
        graft: None,
    });

    let merged = merge(&[first, second]).expect("the two documents merge");
    assert_eq!(merged.fonts.len(), 2, "face A and face B stay distinct");
    let zona = &merged.pages[1].lines[0].math[0];
    // Face B is the merged font 1: the math atom must point there,
    // not at the shifted-in face A (the original symptom).
    assert_eq!(zona.atoms[0].font, 1, "the math atoms remap like the runs");
    // And the merged document renders: the atom's glyph keeps its
    // face, its ToUnicode and its /W (the original error).
    let bytes = render(&merged).expect("the merged document renders");
    assert!(bytes.starts_with(b"%PDF-"));
}
