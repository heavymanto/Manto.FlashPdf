// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The baseline LZW TIFF decoder (campaign G3, family IMMAGINI, law
//! L-TIFF-LZW of `TMP\g3\diag-img\verbale.md` LEGGE 4; the decoder law
//! validated byte-exact against Pillow on all the park media in
//! `TMP\g3\tiff-impl\`, no LibreOffice source read): the `.tiff`
//! media parts of the park are single-frame RGB/RGBA photographs,
//! strip-organized, LZW-compressed with the horizontal-differencing
//! predictor - an errata of the verbale, which claimed no predictor;
//! every park file carries predictor 2.
//!
//! The vocabulary is deliberately the park's and nothing more
//! (everything else is an honest rejection, never a panic):
//!
//! - little- or big-endian headers, chunky planar configuration,
//!   FillOrder 1, 8-bit samples, photometric RGB, 3 or 4 samples per
//!   pixel (4 requires the unassociated-alpha ExtraSamples), LZW
//!   compression only, strip storage only (tiled layouts reject),
//!   single frame;
//! - the codes pack MSB-first and the code width grows one code
//!   EARLY on the decoder side (511/1023/2047) - the classic TIFF
//!   convention interlocking with an encoder that widens at
//!   512/1024/2048 because its table inserts run one code ahead;
//! - each strip decodes to its **expected byte count**
//!   (rows-in-strip x stride): one strip per park file lacks the EOI
//!   code and its zero padding would otherwise read as literal codes
//!   (the over-production law), so the count, not the EOI, ends the
//!   strip;
//! - the expected plane size is checked against the T28e guard
//!   BEFORE any decoding: a lying header must reject, never allocate.
//!
//! The decoded image reuses the split-planes vocabulary of the RGBA
//! PNG channel (T28e): RGB carries the interleaved rows with no
//! SMask, RGBA splits the alpha plane (a uniformly 255 alpha drops
//! the mask, law L4) - the renderer and the SMask emission are
//! shared with the PNGs.

/// The TIFF sniff of the media dispatch: the II/MM magic, either
/// endianness.
pub(crate) fn is_tiff(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && ((bytes[0] == b'I' && bytes[1] == b'I' && bytes[2] == 0x2A && bytes[3] == 0x00)
            || (bytes[0] == b'M' && bytes[1] == b'M' && bytes[2] == 0x00 && bytes[3] == 0x2A))
}

/// One IFD entry as read from the header: the tag, the field type,
/// the value count and the raw four-byte value field (the value
/// itself when it fits, the offset to it otherwise).
struct RawEntry {
    tag: u16,
    field_type: u16,
    count: u32,
    value: [u8; 4],
}

/// The endianness of one TIFF header.
struct Endian(bool);

impl Endian {
    fn u16(&self, bytes: &[u8]) -> u16 {
        if self.0 {
            u16::from_le_bytes([bytes[0], bytes[1]])
        } else {
            u16::from_be_bytes([bytes[0], bytes[1]])
        }
    }
    fn u32(&self, bytes: &[u8]) -> u32 {
        if self.0 {
            u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
        } else {
            u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
        }
    }
}

/// Reads one IFD entry's values: the count times the field size
/// (BYTE 1, SHORT 2, LONG 4), inline when they fit the value field,
/// at the offset the field carries otherwise. Every offset is
/// guarded: a lying header rejects, never panics. The field types
/// the vocabulary never reads (RATIONAL and friends, the resolution
/// and software tags of the real headers) skip as `None`: the park
/// headers carry them and the channel ignores them.
fn read_values(
    bytes: &[u8],
    endian: &Endian,
    entry: &RawEntry,
) -> Result<Option<Vec<u64>>, String> {
    let size = match entry.field_type {
        1 => 1usize, // BYTE
        3 => 2,      // SHORT
        4 => 4,      // LONG
        _ => return Ok(None),
    };
    let count = entry.count as usize;
    let total = count.checked_mul(size).ok_or("tiff: a field overflows")?;
    let raw: &[u8] = if total <= 4 {
        &entry.value[..total]
    } else {
        let offset = endian.u32(&entry.value) as usize;
        let end = offset
            .checked_add(total)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| "tiff: a value runs past the part".to_string())?;
        &bytes[offset..end]
    };
    Ok(Some(
        (0..count)
            .map(|i| match size {
                1 => u64::from(raw[i]),
                2 => u64::from(endian.u16(&raw[i * 2..i * 2 + 2])),
                _ => u64::from(endian.u32(&raw[i * 4..i * 4 + 4])),
            })
            .collect(),
    ))
}

/// The first value of one tag, when the tag is present.
fn scalar(tags: &[(u16, Vec<u64>)], tag: u16) -> Option<u64> {
    tags.iter()
        .find(|(t, _)| *t == tag)
        .and_then(|(_, values)| values.first().copied())
}

/// The decoded size guard, the T28e law mirrored: the biggest sane
/// park photograph decodes to ~7.7 MB; anything beyond half a
/// gigabyte is not a document, it is a bomb.
const MAX_DECODED_BYTES: u64 = 512 * 1024 * 1024;

/// The LZW table capacity: twelve-bit codes, 0..=4095.
const TABLE_FULL: usize = 4096;

/// The chain sentinel of the literal codes.
const LITERAL: u16 = u16::MAX;

/// Reads one baseline LZW TIFF into the split planes of the RGBA PNG
/// channel (law L-TIFF-LZW). The error strings start with `tiff` and
/// name the channel: they become the `Feature::Other` payload of the
/// honest reasons.
pub(crate) fn parse_tiff(bytes: &[u8]) -> Result<crate::image::TiffImage, String> {
    if bytes.len() < 8 {
        return Err("tiff: not a TIFF stream".to_string());
    }
    let little = match &bytes[..4] {
        [b'I', b'I', 0x2A, 0x00] => true,
        [b'M', b'M', 0x00, 0x2A] => false,
        _ => return Err("tiff: not a TIFF stream".to_string()),
    };
    let endian = Endian(little);
    let ifd = endian.u32(&bytes[4..8]) as usize;
    if ifd + 2 > bytes.len() {
        return Err("tiff: the directory runs past the part".to_string());
    }
    let entries = endian.u16(&bytes[ifd..ifd + 2]) as usize;
    // Every entry must fit the part before the loop reads one.
    ifd.checked_add(2)
        .and_then(|base| base.checked_add(entries.checked_mul(12)?))
        .filter(|end| *end + 4 <= bytes.len())
        .ok_or_else(|| "tiff: the directory runs past the part".to_string())?;
    // The decoded tag table, last entry wins (the spec orders and
    // unique-ifies the tags; a duplicate is a corrupt header either
    // way, and the honest rejection is not this channel's job).
    let mut tags: Vec<(u16, Vec<u64>)> = Vec::with_capacity(entries);
    for i in 0..entries {
        let base = ifd + 2 + i * 12;
        let entry = RawEntry {
            tag: endian.u16(&bytes[base..base + 2]),
            field_type: endian.u16(&bytes[base + 2..base + 4]),
            count: endian.u32(&bytes[base + 4..base + 8]),
            value: [
                bytes[base + 8],
                bytes[base + 9],
                bytes[base + 10],
                bytes[base + 11],
            ],
        };
        let values = match read_values(bytes, &endian, &entry)? {
            Some(values) => values,
            // A field type outside the read vocabulary (RATIONAL,
            // ASCII, ...): the entry skips, tag unseen.
            None => continue,
        };
        tags.retain(|(tag, _)| *tag != entry.tag);
        tags.push((entry.tag, values));
    }
    // The vocabulary gates, each an honest rejection.
    if scalar(&tags, 322).is_some() || scalar(&tags, 323).is_some() {
        return Err("tiff: tiled images are outside the vocabulary".to_string());
    }
    let compression = scalar(&tags, 259).unwrap_or(1);
    if compression != 5 {
        return Err(format!(
            "tiff: compression {compression} is outside the vocabulary"
        ));
    }
    if scalar(&tags, 262).unwrap_or(1) != 2 {
        return Err("tiff: the photometric interpretation is outside the vocabulary".to_string());
    }
    let width = scalar(&tags, 256).ok_or_else(|| "tiff: no image width".to_string())?;
    let height = scalar(&tags, 257).ok_or_else(|| "tiff: no image length".to_string())?;
    if width == 0 || height == 0 || width > u32::MAX as u64 || height > u32::MAX as u64 {
        return Err("tiff: a zero or overflowing dimension".to_string());
    }
    let width = width as u32;
    let height = height as u32;
    let spp = scalar(&tags, 277).unwrap_or(1);
    if spp != 3 && spp != 4 {
        return Err(format!(
            "tiff: {spp} samples per pixel are outside the vocabulary"
        ));
    }
    let spp = spp as usize;
    let bits = tags
        .iter()
        .find(|(tag, _)| *tag == 258)
        .map(|(_, values)| values.clone())
        .ok_or_else(|| "tiff: no bits per sample".to_string())?;
    if bits.len() != spp || bits.iter().any(|&b| b != 8) {
        return Err("tiff: only 8-bit samples are in vocabulary".to_string());
    }
    if scalar(&tags, 339).is_some_and(|format| format != 1) {
        return Err("tiff: only unsigned integer samples are in vocabulary".to_string());
    }
    if scalar(&tags, 284).unwrap_or(1) != 1 {
        return Err("tiff: the planar configuration is outside the vocabulary".to_string());
    }
    if let Some(fill) = scalar(&tags, 266).filter(|&fill| fill != 1) {
        return Err(format!("tiff: fill order {fill} is outside the vocabulary"));
    }
    let predictor = scalar(&tags, 317).unwrap_or(1);
    if predictor != 1 && predictor != 2 {
        return Err(format!(
            "tiff: predictor {predictor} is outside the vocabulary"
        ));
    }
    if spp == 4 {
        match scalar(&tags, 338) {
            Some(2) => {}
            _ => return Err("tiff: the extra samples are outside the vocabulary".to_string()),
        }
    }
    // The strip geometry.
    let offsets = tags
        .iter()
        .find(|(tag, _)| *tag == 273)
        .map(|(_, values)| values.clone())
        .ok_or_else(|| "tiff: no strip offsets".to_string())?;
    let counts = tags
        .iter()
        .find(|(tag, _)| *tag == 279)
        .map(|(_, values)| values.clone())
        .ok_or_else(|| "tiff: no strip byte counts".to_string())?;
    if offsets.is_empty() || offsets.len() != counts.len() {
        return Err("tiff: the strip geometry disagrees".to_string());
    }
    let rows_per_strip = scalar(&tags, 278).unwrap_or(u64::from(height));
    if rows_per_strip == 0 || rows_per_strip > u64::from(u32::MAX) {
        return Err("tiff: the rows-per-strip is outside the vocabulary".to_string());
    }
    let rows_per_strip = rows_per_strip.min(u64::from(height)) as u32;
    // The anti-bomb guard BEFORE any decoding (the T28e law): the
    // expected plane size must fit.
    let stride = u64::from(width) * spp as u64;
    let expected = stride * u64::from(height);
    if expected > MAX_DECODED_BYTES {
        return Err("tiff: image data too large".to_string());
    }
    let stride = stride as usize;
    let mut raw = Vec::with_capacity(expected as usize);
    for (index, (&offset, &count)) in offsets.iter().zip(&counts).enumerate() {
        let offset = offset as usize;
        let count = count as usize;
        let end = offset
            .checked_add(count)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| "tiff: a strip runs past the part".to_string())?;
        let consumed = (index as u64 * u64::from(rows_per_strip)).min(u64::from(height));
        let rows_here = u64::from(rows_per_strip).min(u64::from(height) - consumed) as u32;
        let strip_expected = rows_here as usize * stride;
        raw.extend(decode_lzw_strip(&bytes[offset..end], strip_expected)?);
    }
    // A lying strip list that does not cover the image is an honest
    // rejection, never a short buffer.
    if raw.len() != expected as usize {
        return Err("tiff: the strips do not cover the image".to_string());
    }
    // The horizontal-differencing predictor, per row (the park law:
    // every file carries it).
    if predictor == 2 {
        for y in 0..height as usize {
            let base = y * stride;
            for x in spp..stride {
                raw[base + x] = raw[base + x].wrapping_add(raw[base + x - spp]);
            }
        }
    }
    // The split planes of the RGBA PNG channel (T28e): RGB keeps the
    // interleaved rows, RGBA separates the alpha (uniform 255 drops
    // the mask).
    let pixels = if spp == 3 {
        crate::image::PngPixels::SplitPlanes {
            rgb: raw,
            alpha: None,
        }
    } else {
        let mut rgb = Vec::with_capacity(raw.len() / 4 * 3);
        let mut alpha = Vec::with_capacity(raw.len() / 4);
        let mut opaque = true;
        for pixel in raw.as_chunks::<4>().0 {
            rgb.extend_from_slice(&pixel[..3]);
            opaque = opaque && pixel[3] == 0xFF;
            alpha.push(pixel[3]);
        }
        crate::image::PngPixels::SplitPlanes {
            rgb,
            alpha: if opaque { None } else { Some(alpha) },
        }
    };
    Ok(crate::image::TiffImage {
        width_px: width,
        height_px: height,
        pixels,
    })
}

/// Decodes one LZW strip to its **expected byte count** (the
/// over-production law): the count, not the EOI, ends the strip - one
/// strip per park file lacks the EOI code and its zero padding would
/// otherwise read as literal codes. The codes pack MSB-first, start
/// at nine bits and the width grows one code EARLY (511/1023/2047,
/// the classic TIFF convention); the ClearCode resets the table, the
/// table caps at 4096 entries and a code outside it is a corrupt
/// stream - an honest rejection, never a panic.
fn decode_lzw_strip(strip: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    // The dictionary as a suffix chain: entry[code] is
    // (prefix code, appended byte); the literals carry the sentinel.
    let mut prefix = [LITERAL; TABLE_FULL];
    let mut suffix = [0u8; TABLE_FULL];
    for (code, slot) in suffix.iter_mut().enumerate().take(256) {
        *slot = code as u8;
    }
    let mut next = 258usize;
    let mut nbits = 9u32;
    let mut acc = 0u32;
    let mut have = 0u32;
    let mut pos = 0usize;
    let mut prev: Option<u16> = None;
    let mut out = Vec::with_capacity(expected);
    let mut walk: Vec<u8> = Vec::new();
    while out.len() < expected {
        // Read one MSB-first code, refilling the accumulator by bytes.
        while have < nbits {
            if pos == strip.len() {
                return Err("tiff: a truncated strip".to_string());
            }
            acc = (acc << 8) | u32::from(strip[pos]);
            pos += 1;
            have += 8;
        }
        let mask = (1u32 << nbits) - 1;
        let code = ((acc >> (have - nbits)) & mask) as u16;
        have -= nbits;
        if code == 257 {
            // End of information: honest only when the count is met.
            break;
        }
        if code == 256 {
            next = 258;
            nbits = 9;
            prev = None;
            continue;
        }
        // The entry of this code: a literal, a chain walk, or the
        // KwKwK case (the code being defined right now).
        let kwick = code == next as u16;
        let entry_end = if kwick {
            prev.ok_or_else(|| "tiff: a corrupt LZW stream".to_string())?
        } else if code > next as u16 {
            return Err("tiff: a corrupt LZW stream".to_string());
        } else {
            code
        };
        walk.clear();
        let mut chain = entry_end;
        while chain != LITERAL {
            walk.push(suffix[chain as usize]);
            chain = prefix[chain as usize];
        }
        walk.reverse();
        if kwick {
            // The KwKwK first byte: the root of the previous chain.
            let mut root = entry_end;
            while prefix[root as usize] != LITERAL {
                root = prefix[root as usize];
            }
            walk.push(suffix[root as usize]);
        }
        if let Some(previous) = prev.filter(|_| next < TABLE_FULL) {
            // The new entry: the previous string plus the first
            // byte of this one.
            let first = walk[0];
            prefix[next] = previous;
            suffix[next] = first;
            next += 1;
            // The early change: the width grows one code before
            // the naive boundary (511/1023/2047).
            if next >= (1usize << nbits) - 1 && nbits < 12 {
                nbits += 1;
            }
        }
        out.extend_from_slice(&walk);
        prev = Some(code);
    }
    if out.len() < expected {
        return Err("tiff: a truncated strip".to_string());
    }
    out.truncate(expected);
    Ok(out)
}
