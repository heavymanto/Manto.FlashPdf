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

//! The merge amendment of the render contract (I-07, Q6 ratified
//! 11 Nov 2026): fuses the render documents MantoFlashPdf produced in the
//! same batch into one. Pages concatenate in the input order (the
//! plan order of I-09), the font table unifies with the run
//! references remapped, and the document metadata drops except the
//! producer of the first document - no invented information.
//!
//! Pure over the inputs: no I/O, no clocks; `render` of a merge is
//! deterministic like any other document. Arbitrary PDFs are not
//! parsed here (a declared non-goal of I-09: merging foreign PDFs
//! is a separate feature, if ever, with its own ADR).

use crate::types::{Metadata, PdfOutError, RenderDocument, RenderFont, RenderImageXObject};

/// Fuses `documents` into one render document (I-07 amendment).
/// Faces deduplicate by `(bytes, face_index)` - the same program in
/// the same collection slot is the same face, wherever it was
/// selected first; the Unicode and width maps of a re-met face
/// merge in with first-write-wins semantics, exactly like the
/// composition builders accumulate them. The batch is never empty
/// (the caller plans it), but an empty slice is a typed error, not
/// a panic.
pub fn merge(documents: &[RenderDocument]) -> Result<RenderDocument, PdfOutError> {
    let Some(first) = documents.first() else {
        return Err(PdfOutError::InvalidDocument(
            "nothing to merge: the batch is empty".to_string(),
        ));
    };
    let producer = first.metadata.producer.clone();

    let mut pages = Vec::new();
    let mut fonts: Vec<RenderFont> = Vec::new();
    let mut images: Vec<RenderImageXObject> = Vec::new();
    for document in documents {
        // Old font index -> merged index, per document.
        let mut remap = Vec::with_capacity(document.fonts.len());
        for font in &document.fonts {
            let merged = match fonts.iter().position(|existing| {
                existing.face_index == font.face_index
                    && existing.synthetic == font.synthetic
                    && existing.bytes == font.bytes
            }) {
                Some(index) => {
                    // Same face met through another document: the
                    // glyph coverage is the union of both uses.
                    let existing = &mut fonts[index];
                    for (id, text) in &font.to_unicode {
                        existing
                            .to_unicode
                            .entry(*id)
                            .or_insert_with(|| text.clone());
                    }
                    for (id, width) in &font.widths {
                        existing.widths.entry(*id).or_insert(*width);
                    }
                    index
                }
                None => {
                    let index = fonts.len();
                    fonts.push(font.clone());
                    index
                }
            };
            remap.push(merged);
        }
        // Old image index -> merged index: an identical XObject
        // (same dimensions and pixel payload) dedups, mirroring the
        // font law - the T28e split planes included (the whole
        // `pixels` enum compares).
        let mut image_remap = Vec::with_capacity(document.images.len());
        for image in &document.images {
            let merged = match images.iter().position(|existing| {
                existing.width_px == image.width_px
                    && existing.height_px == image.height_px
                    && existing.pixels == image.pixels
            }) {
                Some(index) => index,
                None => {
                    let index = images.len();
                    images.push(image.clone());
                    index
                }
            };
            image_remap.push(merged);
        }
        for page in &document.pages {
            let mut page = page.clone();
            // The font and image remaps visit every line container of
            // the page: the placed lines AND the textbox lines (the
            // T22f channel - a textbox line carries runs and images
            // exactly like a page line, and the merged indices shift
            // for both).
            for line in page.lines.iter_mut().chain(
                page.textboxes
                    .iter_mut()
                    .flat_map(|box_| box_.lines.iter_mut()),
            ) {
                for run in &mut line.runs {
                    run.font = remap[run.font];
                }
                for image in &mut line.images {
                    image.image = image_remap[image.image];
                }
                // The math zones are inline boxes of the line: their
                // atoms carry font indices of their OWN, and the
                // merge walks them too. The old law forgot them - a
                // math face met after other faces shifted the merged
                // table and the atoms kept pointing at their OLD
                // index, landing on the wrong face (the user's merge
                // report, 01/12/2026: «math atom glyph 91 is used
                // but has no ToUnicode entry» on a Calibri-Italic
                // that never saw math).
                for zona in &mut line.math {
                    for atomo in &mut zona.atoms {
                        atomo.font = remap[atomo.font];
                    }
                }
            }
            pages.push(page);
        }
    }

    Ok(RenderDocument {
        pages,
        fonts,
        images,
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer,
        },
    })
}
