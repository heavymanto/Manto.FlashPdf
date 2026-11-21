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

//! The PNG channel of the image passthrough (task T19, campaign «50
//! uguali», cause C4; law 5.6 of the passo-0 verbale, black-box
//! evidence, no LibreOffice source read): the corpus media are RGB
//! 8-bit non-interlaced PNGs, and an IDAT stream is exactly the
//! zlib RFC-1950 payload a PDF `/FlateDecode` stream with the PNG
//! predictors consumes - so the renderer needs the IHDR facts and
//! the raw IDAT bytes, nothing more. Zero new dependencies.
//!
//! Everything outside the passthrough vocabulary - alpha
//! (colortype 4/6), palette (3), grayscale (0), 16-bit depth,
//! Adam7 interlacing, a `tRNS` chunk - is an honest rejection: the
//! caller reports a `Feature::Other` reason, never a panic.

/// The IHDR facts and the IDAT payload of one PNG (T19).
pub(crate) struct PngImage {
    pub(crate) width_px: u32,
    pub(crate) height_px: u32,
    /// The IDAT chunk payloads concatenated, verbatim (the
    /// passthrough law: one stream, however many chunks Word
    /// split it into).
    pub(crate) idat: Vec<u8>,
}

/// Reads one PNG (T19 law 5.6): the signature, then the chunk
/// walk - IHDR carries the dimensions and the channel facts, IDAT
/// accumulates verbatim, `PLTE`/`tRNS` reject, everything else is
/// skipped. The error string starts with `png` and names the
/// channel: it becomes the `Feature::Other` payload.
pub(crate) fn parse_png(bytes: &[u8]) -> Result<PngImage, String> {
    const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < SIGNATURE.len() || &bytes[..SIGNATURE.len()] != SIGNATURE {
        return Err("png: not a PNG stream".to_string());
    }
    let mut width = 0u32;
    let mut height = 0u32;
    let mut depth = 0u8;
    let mut color_type = 0u8;
    let mut interlace = 0u8;
    let mut saw_ihdr = false;
    let mut idat = Vec::new();
    let mut cursor = SIGNATURE.len();
    while cursor + 8 <= bytes.len() {
        let length = u32::from_be_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
        let kind = &bytes[cursor + 4..cursor + 8];
        cursor += 8;
        let end = cursor
            .checked_add(length)
            .filter(|end| *end + 4 <= bytes.len());
        let Some(end) = end else {
            return Err("png: truncated chunk".to_string());
        };
        let data = &bytes[cursor..end];
        // Past the payload and the CRC.
        cursor = end + 4;
        match kind {
            b"IHDR" => {
                if data.len() < 13 {
                    return Err("png: short IHDR".to_string());
                }
                width = u32::from_be_bytes(data[0..4].try_into().unwrap());
                height = u32::from_be_bytes(data[4..8].try_into().unwrap());
                depth = data[8];
                color_type = data[9];
                // data[10] compression and data[11] filter: only the
                // PNG-defined values exist, nothing to validate.
                interlace = data[12];
                saw_ihdr = true;
            }
            b"PLTE" => return Err("png: palette".to_string()),
            b"tRNS" => return Err("png: transparency".to_string()),
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }
    if !saw_ihdr {
        return Err("png: no IHDR".to_string());
    }
    if color_type != 2 {
        return Err(format!("png: color type {color_type}"));
    }
    if depth != 8 {
        return Err(format!("png: bit depth {depth}"));
    }
    if interlace != 0 {
        return Err("png: interlaced".to_string());
    }
    if idat.is_empty() {
        return Err("png: no IDAT".to_string());
    }
    Ok(PngImage {
        width_px: width,
        height_px: height,
        idat,
    })
}
