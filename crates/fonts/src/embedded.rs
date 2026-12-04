// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The embedded DOCX fonts (campaign DOCX-NEW2, cause N2-2; laws
//! L-EMB1..L-EMB4 in `TMP\docx-new2\verbale-n2-2.md`, black-box
//! evidence on the sample-files.com basic-text document, no
//! LibreOffice source read): a `.odttf` part is a TrueType file
//! whose first 32 bytes are XORed with the key derived from the
//! `w:fontKey` GUID of its `w:embedRegular|Bold|Italic|BoldItalic`
//! declaration - the GUID's hex digits (braces and dashes
//! stripped), 16 bytes in reversed order, repeated twice. The
//! de-obfuscated face parses in memory like the directory index
//! does (L-EMB4): the composition's per-document table owns it,
//! never the shared store (a batch converts many documents through
//! one engine - the embedded fonts must not leak across them).

use std::sync::Arc;

use crate::index::face_core;
use crate::types::{FontError, FontFace, FontMetrics, FontStyle};

/// One embedded DOCX font, ready for the composition's per-document
/// table: the identity, the style, the metrics the render font
/// registration reads, and the face bytes for the shaper.
#[derive(Debug, Clone)]
pub struct EmbeddedFont {
    /// The face's canonical family (nameID 1, first record).
    pub family: String,
    /// The subfamily (nameID 2).
    pub subfamily: String,
    /// The face's real PostScript name (nameID 6), law L-PSNAME.
    pub postscript_name: Option<String>,
    /// The style flags of the face.
    pub style: FontStyle,
    /// The vertical metrics (R-10 par. 4.6: every family separate).
    pub metrics: FontMetrics,
    /// The face bytes, ready for the shaper and the embedder.
    pub face: FontFace,
}

/// De-obfuscates one `.odttf` part (law L-EMB1): the first 32 bytes
/// XOR the reversed GUID key. `guid` arrives as Word writes it -
/// braces and dashes included; a malformed GUID (not 32 hex digits)
/// or a part shorter than the obfuscated head is a typed error.
pub fn deobfuscate_odttf(bytes: &[u8], guid: &str) -> Result<Vec<u8>, FontError> {
    let mut key: Vec<u8> = Vec::with_capacity(16);
    let hex: Vec<u8> = guid.bytes().filter(|b| b.is_ascii_hexdigit()).collect();
    if hex.len() != 32 {
        return Err(FontError::InvalidEmbeddedFont);
    }
    for pair in hex.chunks(2) {
        let hi = (pair[0] as char).to_digit(16).expect("hex digit");
        let lo = (pair[1] as char).to_digit(16).expect("hex digit");
        key.push(((hi << 4) | lo) as u8);
    }
    // L-EMB1: the reversed byte order.
    key.reverse();
    if bytes.len() < 32 {
        return Err(FontError::InvalidEmbeddedFont);
    }
    let mut out = bytes.to_vec();
    for (i, byte) in out.iter_mut().take(32).enumerate() {
        *byte ^= key[i % 16];
    }
    Ok(out)
}

/// Reads one de-obfuscated embedded face in memory (law L-EMB4):
/// the twin of the store's index parse - the same identity, style
/// and metrics core (`face_core`), never a second implementation.
pub fn embedded_face(bytes: &[u8]) -> Result<EmbeddedFont, FontError> {
    let face = ttf_parser::Face::parse(bytes, 0).map_err(|_| FontError::InvalidEmbeddedFont)?;
    let core = face_core(&face).ok_or(FontError::InvalidEmbeddedFont)?;
    Ok(EmbeddedFont {
        family: core.family,
        subfamily: core.subfamily,
        postscript_name: core.postscript_name,
        style: core.style,
        metrics: core.metrics,
        face: FontFace {
            bytes: Arc::from(bytes),
            face_index: 0,
        },
    })
}
