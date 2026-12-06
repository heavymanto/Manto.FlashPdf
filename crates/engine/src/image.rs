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
//! the raw IDAT bytes, nothing more.
//!
//! Task T28e (DOCK-ADV series) extends the vocabulary to the RGBA
//! PNGs (color type 6): the IDAT is inflated, the PNG row filters
//! unfiltered (all five, per row) and the planes split into the raw
//! RGB rows and the alpha plane - the I-07 amendment carries them
//! raw and `pdf-out` compresses them. A uniformly 255 alpha drops
//! the SMask (law L4).
//!
//! Everything still outside the vocabulary - alpha on grayscale
//! (colortype 4), palette (3), grayscale (0), 16-bit depth, Adam7
//! interlacing, a `tRNS` chunk, a lying IHDR beyond the size guard -
//! is an honest rejection: the caller reports a `Feature::Other`
//! reason, never a panic.

/// The IHDR facts and the pixel payload of one PNG (T19; T28e adds
/// the split planes).
pub(crate) struct PngImage {
    pub(crate) width_px: u32,
    pub(crate) height_px: u32,
    /// The pixel payload, in one of the two embedding vocabularies
    /// of the I-07 amendment.
    pub(crate) pixels: crate::image::PngPixels,
}

/// One media part of the image channel (T31h, law L1; DOCX-NEW
/// causa 2 adds the JPEG): a PNG, a JPEG or an embedded PDF figure -
/// the raw bytes travel to the renderer in all cases.
pub(crate) enum MediaImage {
    Png(PngImage),
    /// A single-page vector PDF (the charts of the ADV1 papers):
    /// validated through `pdf_out::validate_pdf_form` (law L2) and
    /// carried verbatim (law L1).
    Pdf(Vec<u8>),
    /// A JPEG (law L-JPEG): the SOF facts plus the file verbatim.
    Jpeg(JpegImage),
}

/// The SOF facts of one JPEG (DOCX-NEW causa 2, law L-JPEG): the
/// pixel dimensions and the component count the emission needs.
pub(crate) struct JpegImage {
    pub(crate) width_px: u32,
    pub(crate) height_px: u32,
    /// 1 = grayscale, 3 = RGB (4 = CMYK is an honest rejection).
    pub(crate) components: u8,
    /// The whole JPEG file, carried verbatim.
    pub(crate) data: Vec<u8>,
}

/// The size guard of one embedded PDF part (law L6): the real
/// figures are 18-365 KB; anything beyond this is not a figure.
const MAX_PDF_BYTES: usize = 16 * 1024 * 1024;

/// The size guard of the JPEG channel (law L-JPEG): the biggest
/// sane corpus photograph is a few MB; anything beyond this is not
/// a document, it is a bomb.
const MAX_JPEG_BYTES: usize = 32 * 1024 * 1024;

/// Reads one media part of the image channel (T31h law L1; causa 2
/// adds the JPEG sniff): a part whose bytes start with `%PDF-` is a
/// PDF image - validated, never re-encoded; a part starting with the
/// SOI marker is a JPEG - the SOF facts and the verbatim bytes; the
/// rest goes through the PNG channel. The error string names the
/// channel and becomes the `Feature::Other` payload of the honest
/// reason.
pub(crate) fn parse_media(bytes: &[u8]) -> Result<MediaImage, String> {
    if bytes.starts_with(b"%PDF-") {
        if bytes.len() > MAX_PDF_BYTES {
            return Err("pdf: the part is too large".to_string());
        }
        return pdf_out::validate_pdf_form(bytes).map(|()| MediaImage::Pdf(bytes.to_vec()));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return parse_jpeg(bytes).map(MediaImage::Jpeg);
    }
    parse_png(bytes).map(MediaImage::Png)
}

/// Reads one JPEG header (law L-JPEG): the marker walk up to SOS
/// finds the first SOF (baseline or progressive) and reads the
/// precision, the pixel dimensions and the component count. Only
/// 1 and 3 components enter the vocabulary - a CMYK photograph
/// stays an honest rejection - and the walk never trusts a lying
/// length past the end of the part.
fn parse_jpeg(bytes: &[u8]) -> Result<JpegImage, String> {
    if bytes.len() > MAX_JPEG_BYTES {
        return Err("jpeg: the part is too large".to_string());
    }
    let mut i = 2usize; // past SOI
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            return Err("jpeg: no marker where one was expected".to_string());
        }
        let marker = bytes[i + 1];
        // Standalone markers without a length payload.
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            i += 2;
            continue;
        }
        if marker == 0xDA {
            // Start of scan: the header ended without a SOF.
            return Err("jpeg: no SOF before the scan".to_string());
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        let seg = i + 4;
        let end = i + 2 + len;
        if end > bytes.len() || len < 2 {
            return Err("jpeg: a segment length runs past the part".to_string());
        }
        // SOF0..SOF15, skipping DHT (C4), JPG (C8) and DAC (CC).
        let is_sof =
            (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC;
        if is_sof {
            if seg + 6 > bytes.len() {
                return Err("jpeg: a truncated SOF".to_string());
            }
            let height = u16::from_be_bytes([bytes[seg + 1], bytes[seg + 2]]);
            let width = u16::from_be_bytes([bytes[seg + 3], bytes[seg + 4]]);
            let components = bytes[seg + 5];
            if width == 0 || height == 0 {
                return Err("jpeg: a zero SOF dimension".to_string());
            }
            if components != 1 && components != 3 {
                return Err(format!(
                    "jpeg: {components} components are outside the vocabulary"
                ));
            }
            return Ok(JpegImage {
                width_px: width as u32,
                height_px: height as u32,
                components,
                data: bytes.to_vec(),
            });
        }
        i = end;
    }
    Err("jpeg: the header ended before any SOF".to_string())
}

/// The pixel payload of one parsed PNG (the engine-side mirror of
/// the I-07 amendment, T28e).
pub(crate) enum PngPixels {
    /// Color type 2: the IDAT chunks concatenated, verbatim (the
    /// T19 passthrough law).
    PassthroughIdat(Vec<u8>),
    /// Color type 6: the decoded raw RGB rows and the alpha plane
    /// (`None` when uniformly 255).
    SplitPlanes {
        rgb: Vec<u8>,
        alpha: Option<Vec<u8>>,
    },
}

/// The decoded size guard of the RGBA channel (T28e law L2): the
/// expected raw scanline stream of the biggest sane image in the
/// perimeter is ~3 MB; a lying IHDR claiming 65535 x 65535 would
/// ask for 17 GB. Anything beyond half a gigabyte is not a document,
/// it is a bomb.
const MAX_DECODED_BYTES: u64 = 512 * 1024 * 1024;

/// The pixel guard (the 6 dic 2026 incident order): 100 megapixels
/// is beyond every document image in the perimeter - anything
/// larger is a bomb wearing an IHDR.
const MAX_IMAGE_PIXELS: u64 = 100_000_000;

/// Reads one PNG (T19 law 5.6, T28e laws L1/L2): the signature,
/// then the chunk walk - IHDR carries the dimensions and the channel
/// facts, IDAT accumulates verbatim, `PLTE`/`tRNS` reject,
/// everything else is skipped. Color type 2 passes through (T19);
/// color type 6 decodes into split planes (T28e). The error string
/// starts with `png` and names the channel: it becomes the
/// `Feature::Other` payload.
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
    // DOCX-NEW causa 8 (law L-PPAL): the palette channel - the PLTE
    // entries and the tRNS alpha table of a color-type-3 image.
    let mut palette: Option<Vec<(u8, u8, u8)>> = None;
    let mut trns: Option<Vec<u8>> = None;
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
            b"PLTE" => {
                if color_type == 3 {
                    // One to 256 RGB entries, byte-aligned.
                    if data.is_empty() || !data.len().is_multiple_of(3) || data.len() / 3 > 256 {
                        return Err("png: bad palette".to_string());
                    }
                    palette = Some(data.chunks(3).map(|c| (c[0], c[1], c[2])).collect());
                } else {
                    return Err("png: palette".to_string());
                }
            }
            b"tRNS" => {
                if color_type == 3 {
                    trns = Some(data.to_vec());
                } else {
                    return Err("png: transparency".to_string());
                }
            }
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }
    if !saw_ihdr {
        return Err("png: no IHDR".to_string());
    }
    if !matches!(color_type, 2 | 3 | 6) {
        return Err(format!("png: color type {color_type}"));
    }
    // The palette channel admits the sub-byte depths (1/2/4/8);
    // the truecolor channels stay 8-bit (the measured vocabulary).
    if color_type == 3 {
        if !matches!(depth, 1 | 2 | 4 | 8) {
            return Err(format!("png: bit depth {depth}"));
        }
    } else if depth != 8 {
        return Err(format!("png: bit depth {depth}"));
    }
    if interlace != 0 && color_type != 6 {
        // The passthrough channel cannot carry interlaced data
        // (declared lacuna, T28x-b): only the RGBA decode does; the
        // interlaced PALETTE form stays honest too (zero instances
        // in the corpus and the campaign).
        return Err("png: interlaced".to_string());
    }
    if idat.is_empty() {
        return Err("png: no IDAT".to_string());
    }
    let pixels = if color_type == 2 {
        PngPixels::PassthroughIdat(idat)
    } else if color_type == 6 {
        if interlace == 0 {
            decode_rgba(width, height, &idat)?
        } else {
            decode_rgba_adam7(width, height, &idat)?
        }
    } else {
        let palette = palette.ok_or_else(|| "png: palette".to_owned())?;
        decode_palette(width, height, depth, &idat, &palette, trns.as_deref())?
    };
    Ok(PngImage {
        width_px: width,
        height_px: height,
        pixels,
    })
}

/// The RGBA decode (T28e law L2): inflate the IDAT, unfilter the
/// five PNG row filters (bpp = 4), split the planes. The expected
/// raw size is checked against the guard BEFORE the inflate: a
/// lying IHDR must reject, never allocate.
fn decode_rgba(width: u32, height: u32, idat: &[u8]) -> Result<PngPixels, String> {
    let stride = u64::from(width) * 4;
    let expected = u64::from(height) * (1 + stride);
    if expected > MAX_DECODED_BYTES {
        return Err("png: image data too large".to_string());
    }
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        return Err("png: too many pixels".to_string());
    }
    let stride = stride as usize;
    let expected = expected as usize;
    let inflater = flate2::read::ZlibDecoder::new(idat);
    let mut raw = Vec::with_capacity(expected);
    use std::io::Read;
    // The inflate is CAPPED at expected + 1 (the 6 dic 2026
    // incident order): a bare read_to_end follows the stream to its
    // end, so a lying IHDR over a bomb IDAT inflated the whole bomb
    // into memory before the length check spoke. The +1 keeps the
    // check honest: the bomb reads one byte past its claim and dies
    // on the != expected below, a legitimate stream reads exactly
    // its claim.
    inflater
        .take(expected as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "png: corrupt IDAT".to_string())?;
    if raw.len() != expected {
        return Err("png: truncated image data".to_string());
    }
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    let mut alpha = Vec::with_capacity(width as usize * height as usize);
    let mut opaque = true;
    let mut prev = vec![0u8; stride];
    let mut cursor = 0usize;
    for _ in 0..height {
        let filter = raw[cursor];
        if filter > 4 {
            // RFC 2083 admits row filters 0-4 only; anything else is
            // a corrupt stream, an honest rejection (never a panic).
            return Err("png: unknown row filter".to_string());
        }
        cursor += 1;
        let row = &mut raw[cursor..cursor + stride];
        cursor += stride;
        unfilter_row(filter, row, &prev, 4);
        let mut x = 0usize;
        while x < stride {
            rgb.extend_from_slice(&row[x..x + 3]);
            let a = row[x + 3];
            opaque = opaque && a == 0xFF;
            alpha.push(a);
            x += 4;
        }
        prev.copy_from_slice(row);
    }
    Ok(PngPixels::SplitPlanes {
        rgb,
        alpha: if opaque { None } else { Some(alpha) },
    })
}

/// The palette decode (DOCX-NEW causa 8, law L-PPAL): the IDAT
/// unfilters at `bpp = 1` (one byte per pixel whatever the bit
/// depth, RFC 2083 §5), the indices unpack MSB-first at sub-byte
/// depths, and every index maps through the PLTE to its RGB entry
/// with the tRNS alpha (255 beyond the table). The output is the
/// same SplitPlanes the RGBA decode produces. The expected raw
/// size is checked against the guard BEFORE the inflate.
fn decode_palette(
    width: u32,
    height: u32,
    depth: u8,
    idat: &[u8],
    palette: &[(u8, u8, u8)],
    trns: Option<&[u8]>,
) -> Result<PngPixels, String> {
    let per_byte = 8 / depth as usize;
    let stride = u64::from(width) * u64::from(depth) / 8
        + u64::from(u64::from(width) * u64::from(depth) % 8 != 0);
    let expected = u64::from(height) * (1 + stride);
    if expected > MAX_DECODED_BYTES {
        return Err("png: image data too large".to_string());
    }
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        return Err("png: too many pixels".to_string());
    }
    let stride = stride as usize;
    let expected = expected as usize;
    let inflater = flate2::read::ZlibDecoder::new(idat);
    let mut raw = Vec::with_capacity(expected);
    use std::io::Read;
    // The capped inflate (see decode_rgba: the 6 dic 2026 incident
    // order - a bomb IDAT under a lying IHDR never inflates past
    // its claim plus one).
    inflater
        .take(expected as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "png: corrupt IDAT".to_string())?;
    if raw.len() != expected {
        return Err("png: truncated image data".to_string());
    }
    let mask: u8 = ((1u16 << depth) - 1) as u8;
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    let mut alpha = Vec::with_capacity(width as usize * height as usize);
    let mut opaque = true;
    let mut prev = vec![0u8; stride];
    let mut cursor = 0usize;
    for _ in 0..height {
        let filter = raw[cursor];
        if filter > 4 {
            return Err("png: unknown row filter".to_string());
        }
        cursor += 1;
        let row = &mut raw[cursor..cursor + stride];
        cursor += stride;
        unfilter_row(filter, row, &prev, 1);
        for x in 0..width as usize {
            let byte = row[x / per_byte];
            let shift = 8 - depth as usize * ((x % per_byte) + 1);
            let index = (byte >> shift) & mask;
            let Some(&(r, g, b)) = palette.get(usize::from(index)) else {
                return Err("png: palette index out of range".to_string());
            };
            rgb.extend_from_slice(&[r, g, b]);
            let a = trns
                .and_then(|table| table.get(usize::from(index)).copied())
                .unwrap_or(0xFF);
            opaque = opaque && a == 0xFF;
            alpha.push(a);
        }
        prev.copy_from_slice(row);
    }
    Ok(PngPixels::SplitPlanes {
        rgb,
        alpha: if opaque { None } else { Some(alpha) },
    })
}

/// The Adam7 pass geometry: (x offset, y offset, x stride, y
/// stride), per RFC 2083.
const ADAM7: [(usize, usize, usize, usize); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

/// The interlaced RGBA decode (T28x-b, the letter logos): the IDAT
/// inflates ONCE, each Adam7 pass unfilters on its own reduced
/// scanlines, and the pixels scatter into the full-resolution
/// planes. The expected size (summed over the seven passes) is
/// checked against the guard BEFORE the inflate - a lying IHDR must
/// reject, never allocate.
fn decode_rgba_adam7(width: u32, height: u32, idat: &[u8]) -> Result<PngPixels, String> {
    let w = width as usize;
    let h = height as usize;
    let mut expected = 0u64;
    for &(x0, y0, dx, dy) in &ADAM7 {
        let (pw, ph) = pass_size(w, h, x0, y0, dx, dy);
        if pw > 0 && ph > 0 {
            expected += (ph * (1 + pw * 4)) as u64;
        }
    }
    if expected > MAX_DECODED_BYTES {
        return Err("png: image data too large".to_string());
    }
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        return Err("png: too many pixels".to_string());
    }
    let inflater = flate2::read::ZlibDecoder::new(idat);
    let mut raw = Vec::with_capacity(expected as usize);
    use std::io::Read;
    // The capped inflate (see decode_rgba: the 6 dic 2026 incident
    // order).
    inflater
        .take(expected + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "png: corrupt IDAT".to_string())?;
    if raw.len() != expected as usize {
        return Err("png: truncated image data".to_string());
    }
    let mut rgb = vec![0u8; w * h * 3];
    let mut alpha = vec![0u8; w * h];
    let mut opaque = true;
    let mut cursor = 0usize;
    for &(x0, y0, dx, dy) in &ADAM7 {
        let (pw, ph) = pass_size(w, h, x0, y0, dx, dy);
        if pw == 0 || ph == 0 {
            continue;
        }
        let stride = pw * 4;
        let mut prev = vec![0u8; stride];
        for j in 0..ph {
            let filter = raw[cursor];
            if filter > 4 {
                return Err("png: unknown row filter".to_string());
            }
            cursor += 1;
            let row = &mut raw[cursor..cursor + stride];
            cursor += stride;
            unfilter_row(filter, row, &prev, 4);
            let y = y0 + j * dy;
            let base = y * w;
            for i in 0..pw {
                let x = x0 + i * dx;
                rgb[base * 3 + x * 3..base * 3 + x * 3 + 3].copy_from_slice(&row[i * 4..i * 4 + 3]);
                let a = row[i * 4 + 3];
                opaque = opaque && a == 0xFF;
                alpha[base + x] = a;
            }
            prev.copy_from_slice(row);
        }
    }
    Ok(PngPixels::SplitPlanes {
        rgb,
        alpha: if opaque { None } else { Some(alpha) },
    })
}

/// The reduced dimensions of one Adam7 pass (zero when the pass
/// falls entirely outside the image).
fn pass_size(w: usize, h: usize, x0: usize, y0: usize, dx: usize, dy: usize) -> (usize, usize) {
    let pw = if w > x0 { (w - x0).div_ceil(dx) } else { 0 };
    let ph = if h > y0 { (h - y0).div_ceil(dy) } else { 0 };
    (pw, ph)
}

/// Unfilters one PNG scanline IN PLACE (T28e): the five filters of
/// RFC 2083. `bpp` is the filter unit - 4 for the RGBA channel, 1
/// for the palette indices (one byte per pixel whatever the bit
/// depth, RFC 2083 §5). `prev` is the already unfiltered previous
/// row (zeros before the first).
fn unfilter_row(filter: u8, row: &mut [u8], prev: &[u8], bpp: usize) {
    match filter {
        0 => {}
        1 => {
            for i in bpp..row.len() {
                row[i] = row[i].wrapping_add(row[i - bpp]);
            }
        }
        2 => {
            for i in 0..row.len() {
                row[i] = row[i].wrapping_add(prev[i]);
            }
        }
        3 => {
            for i in 0..row.len() {
                let a = if i >= bpp { u16::from(row[i - bpp]) } else { 0 };
                let b = u16::from(prev[i]);
                row[i] = row[i].wrapping_add(((a + b) / 2) as u8);
            }
        }
        4 => {
            for i in 0..row.len() {
                let a = i32::from(if i >= bpp { row[i - bpp] } else { 0 });
                let b = i32::from(prev[i]);
                let c = i32::from(if i >= bpp { prev[i - bpp] } else { 0 });
                let p = a + b - c;
                let pa = (p - a).abs();
                let pb = (p - b).abs();
                let pc = (p - c).abs();
                let predicted = if pa <= pb && pa <= pc {
                    a
                } else if pb <= pc {
                    b
                } else {
                    c
                };
                row[i] = row[i].wrapping_add(predicted as u8);
            }
        }
        _ => unreachable!("the filter was validated against 0-4 above"),
    }
}
