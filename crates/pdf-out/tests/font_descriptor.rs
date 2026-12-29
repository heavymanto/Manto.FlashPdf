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

//! L1 tests of the FontDescriptor vertical metrics (law L-FDASC,
//! DOCX-NEW diag-c2 §2.1): the descriptor of every embedded CID face
//! declares `/Ascent` and `/Descent` scaled from the OS/2 win pair of
//! the face - the same values LibreOffice writes in its reference
//! PDFs, which the text channel (poppler's word boxes of
//! `pdftotext -bbox-layout`) reads to build the per-word boxes.
//! Without the declaration poppler computes the boxes from the font
//! program (~1.30 em), so adjacent lines at a 1.12 em pitch fuse or
//! split and the M4 channel reports spurious MANCA/ACAPO.
//!
//! Law (measured per face on the LO reference PDFs of `refs-g3`,
//! probe `TMP\g3\fdasc-impl\lo_fd_discriminator.py`): wherever the
//! hhea and win pairs differ - Calibri, OpenSymbol, Palatino
//! Linotype, Footlight MT Light, Lucida Sans, Arial Narrow, six
//! independent families - LibreOffice declares the WIN pair; the
//! "hhea" label of the diagnosis verbale was the coincidence of
//! Arial, whose two pairs coincide. The scaling truncates toward
//! zero on both sides (Tahoma 2049/2048 -> 1000, not 1001; Arial
//! 434/2048 -> 211, not 212) and the descent is negated (usWinDescent
//! is positive in the font). The guardia of the verbale (L2-045
//! regressing under blanket Arial values) is the per-face reading:
//! every face declares its own pair.
//!
//! RED stage: runtime - the descriptor is written today without
//! `/Ascent`/`/Descent`, so the needle assertions fail.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    render,
};

use support::{FaceSpec, face_bytes, glyph_id, to_unicode, widths};

fn document_on(spec: &FaceSpec, name: &str, used: &[char]) -> RenderDocument {
    let glyphs: Vec<PlacedGlyph> = used
        .iter()
        .map(|character| PlacedGlyph {
            id: glyph_id(spec, *character),
            advance_pt: 3.0,
            x_offset_pt: 0.0,
        })
        .collect();
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: vec![RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
                baseline_tw: Twips::new(2000),
                images: Vec::new(),
                runs: vec![PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(1440),
                    color: Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                    },
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs,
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
        fonts: vec![RenderFont {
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
        }],
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

/// The body of every FontDescriptor object of an emitted PDF (the
/// dict with `/Type/FontDescriptor`, not the fonts referencing it).
fn descriptor_bodies(bytes: &[u8]) -> Vec<Vec<u8>> {
    support::Emitted::new(bytes.to_vec())
        .objects()
        .into_iter()
        .map(|(_, body)| body)
        .filter(|body| {
            body.windows(b"/Type/FontDescriptor".len())
                .any(|w| w == b"/Type/FontDescriptor")
        })
        .collect()
}

fn assert_declares(spec: &FaceSpec, ascent: &[u8], descent: &[u8]) {
    let bytes = render(&document_on(spec, "ProbeFace", &['H'])).expect("render must succeed");
    let descriptors = descriptor_bodies(&bytes);
    assert_eq!(descriptors.len(), 1, "exactly one font descriptor");
    for needle in [ascent, descent] {
        assert!(
            descriptors[0].windows(needle.len()).any(|w| w == needle),
            "the font descriptor must declare {needle:?} (body: {})",
            String::from_utf8_lossy(&descriptors[0])
        );
    }
}

#[test]
fn the_descriptor_declares_the_win_pair_scaled() {
    // The Arial law values measured on the LO references: win
    // 1854/434 at 2048 units per em -> /Ascent 905 /Descent -211
    // (1854*1000/2048 = 905.27, 434*1000/2048 = 211.91; both
    // truncate). The fixture's hhea (800/-200) is deliberately far
    // away: an hhea implementation would emit 390/-97.
    let spec = FaceSpec::new()
        .with_glyph('H', 330)
        .with_units_per_em(2048)
        .with_win(1854, 434);
    assert_declares(&spec, b"/Ascent 905", b"/Descent -211");
}

#[test]
fn descriptor_scaling_truncates_toward_zero() {
    // The Tahoma law values: 2049*1000/2048 = 1000.49 -> 1000 (a
    // rounding implementation would emit 1001) and
    // 423*1000/2048 = 206.54 -> 206 (rounding would emit -207).
    let spec = FaceSpec::new()
        .with_glyph('H', 330)
        .with_units_per_em(2048)
        .with_win(2049, 423);
    assert_declares(&spec, b"/Ascent 1000", b"/Descent -206");
}
