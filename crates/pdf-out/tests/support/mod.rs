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

//! Test support for the `pdf-out` L1 suite (task T12, interface
//! I-07): minimal, structurally valid TrueType fonts generated in
//! memory — no binary assets, no dependence on the machine's fonts —
//! plus a naive PDF reader that asserts on the emitted bytes.
//!
//! The font builder extends the T09/T10 precedent (`fonts` and
//! `shaping` test support) with the tables a subsetter rewrites:
//! `glyf`/`loca` (empty outlines: all loca offsets equal), `name`
//! (zero records) and the 32-byte `post` v3.0 header with
//! programmable underline metrics (the I-04 amendment). Table
//! checksums are zero: no parser in play verifies them.
//!
//! The PDF reader is deliberately naive — the crate emits
//! uncompressed streams, so byte-level scanning works. It provides:
//! object/stream extraction, a text-show interpreter (BT/ET with
//! `Tf`/`Tm`/`Td`/`Tj`/`TJ`, fill color via `rg`), a stroke
//! interpreter (`w`/`RG`/`m`/`l`/`S`) and a decimal-precision scanner for
//! the R-06 law. It assumes the MantoFlashPdf content dialect: absolute page
//! coordinates (no `cm` inside text runs), one font size per `Tf`.
//! It decodes both PDF string forms - hex and literal with escapes -
//! because pdf-writer picks the form by payload content (`Str` law:
//! all-ASCII bytes, CIDs included, become escaped literals).

// Shared support, per-binary analysis: every L1 suite includes this
// module but uses a different slice of it, and the dead-code lint
// runs per test binary (precedent: the shaping T10 support, there
// per-item).
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

// ------------------------------------------------------------ font builder

/// Specification of one minimal TrueType face for pdf-out tests.
#[derive(Clone)]
pub struct FaceSpec {
    pub units_per_em: u16,
    /// hhea: ascender, descender (negative), line gap.
    pub hhea: (i16, i16, i16),
    /// post header: underline position, underline thickness.
    pub post: (i16, i16),
    /// OS/2 win box: usWinAscent, usWinDescent (both positive). The
    /// highlight law of T23 reads it from `RenderFont` (composition
    /// data, not parsed here: the minimal fixture font carries no
    /// OS/2 table).
    pub win: (i16, i16),
    /// (character, advance in font units). Glyph ids are assigned in
    /// ascending codepoint order starting from 1; `.notdef` (glyph
    /// 0) advances 0.
    pub glyphs: Vec<(char, u16)>,
    /// (character, [xMin, yMin, xMax, yMax]): the box in the header of
    /// the glyph's outline. The other glyphs are empty.
    pub outlines: Vec<(char, [i16; 4])>,
}

impl FaceSpec {
    /// A face with plausible defaults: 1000 units per em, no mapped
    /// characters, post (-100, 50).
    pub fn new() -> Self {
        Self {
            units_per_em: 1000,
            hhea: (800, -200, 0),
            post: (-100, 50),
            win: (900, 200),
            glyphs: Vec::new(),
            outlines: Vec::new(),
        }
    }

    /// Gives `character` an outline with this header box.
    pub fn with_outline(mut self, character: char, bounds: [i16; 4]) -> Self {
        self.outlines.push((character, bounds));
        self
    }

    /// Maps `character` to a glyph advancing `units` font units.
    pub fn with_glyph(mut self, character: char, units: u16) -> Self {
        if let Some(entry) = self
            .glyphs
            .iter_mut()
            .find(|(mapped, _)| *mapped == character)
        {
            entry.1 = units;
        } else {
            self.glyphs.push((character, units));
        }
        self
    }

    /// Sets the units per em.
    pub fn with_units_per_em(mut self, units: u16) -> Self {
        self.units_per_em = units;
        self
    }

    /// Sets the post header underline metrics (position, thickness).
    pub fn with_post(mut self, position: i16, thickness: i16) -> Self {
        self.post = (position, thickness);
        self
    }

    /// Sets the OS/2 win box (ascent, descent, both positive).
    pub fn with_win(mut self, ascent: i16, descent: i16) -> Self {
        self.win = (ascent, descent);
        self
    }
}

impl Default for FaceSpec {
    fn default() -> Self {
        Self::new()
    }
}

/// Mapped characters sorted by codepoint, as
/// (codepoint, glyph id, advance): glyph ids are 1-based and ascend
/// with the codepoint.
fn mapped(glyphs: &[(char, u16)]) -> Vec<(u32, u16, u16)> {
    let mut entries: Vec<(u32, u16)> = glyphs
        .iter()
        .map(|(character, units)| (u32::from(*character), *units))
        .collect();
    entries.sort_by_key(|(code, _)| *code);
    entries.dedup_by(|a, b| a.0 == b.0);
    entries
        .into_iter()
        .enumerate()
        .map(|(index, (code, units))| (code, index as u16 + 1, units))
        .collect()
}

/// The glyph id of `character` under the fixture law.
pub fn glyph_id(spec: &FaceSpec, character: char) -> u16 {
    mapped(&spec.glyphs)
        .iter()
        .find(|(code, _, _)| *code == u32::from(character))
        .map(|(_, id, _)| *id)
        .unwrap_or(0)
}

/// The glyph -> Unicode map of a face, as the I-07 composition
/// builds it from the shaper clusters (here: the identity of the
/// fixture law, one character per glyph).
pub fn to_unicode(spec: &FaceSpec) -> BTreeMap<u16, String> {
    mapped(&spec.glyphs)
        .into_iter()
        .map(|(code, id, _)| (id, char::from_u32(code).unwrap().to_string()))
        .collect()
}

/// The per-glyph widths of a face, as the I-07 amendment has the
/// composition build them: the advance in font units normalized to
/// the 1000-unit glyph space (size-independent by construction).
pub fn widths(spec: &FaceSpec) -> BTreeMap<u16, u16> {
    mapped(&spec.glyphs)
        .into_iter()
        .map(|(_, id, units)| {
            let normalized = (f64::from(units) * 1000.0 / f64::from(spec.units_per_em)).round();
            (id, normalized as u16)
        })
        .collect()
}

/// A single-face TrueType file with the tables a subsetter reads.
pub fn ttf(spec: &FaceSpec) -> Vec<u8> {
    let num_glyphs = 1 + spec.glyphs.len() as u16;
    let (glyf, loca) = outline_tables(spec, num_glyphs);
    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"cmap", cmap_table(&spec.glyphs)),
        (*b"glyf", glyf),
        (*b"head", head_table(spec.units_per_em)),
        (*b"hhea", hhea_table(spec, num_glyphs)),
        (*b"hmtx", hmtx_table(&spec.glyphs)),
        (*b"loca", loca),
        (*b"maxp", maxp_table(num_glyphs)),
        (*b"name", name_table()),
        (*b"post", post_table(spec)),
    ];
    tables.sort_by_key(|table| table.0);
    assemble(&tables)
}

struct Buf(Vec<u8>);

impl Buf {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn u16(&mut self, value: u16) {
        self.0.extend_from_slice(&value.to_be_bytes());
    }

    fn i16(&mut self, value: i16) {
        self.0.extend_from_slice(&value.to_be_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_be_bytes());
    }

    fn bytes(&mut self, value: &[u8]) {
        self.0.extend_from_slice(value);
    }
}

fn assemble(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let num = tables.len() as u16;
    let selector = u32::from(num).ilog2();
    let search_range = (1 << selector) * 16;

    let mut out = Buf::new();
    out.u32(0x0001_0000); // sfnt version: TrueType
    out.u16(num);
    out.u16(search_range as u16);
    out.u16(selector as u16);
    out.u16((u32::from(num) * 16 - search_range) as u16);

    let data_start = 12 + 16 * tables.len();
    let mut offset = data_start;
    for (tag, bytes) in tables {
        out.bytes(tag);
        out.u32(0); // checksum: not verified by the parsers
        out.u32(offset as u32);
        out.u32(bytes.len() as u32);
        offset += bytes.len().div_ceil(4) * 4;
    }
    for (_, bytes) in tables {
        out.bytes(bytes);
        let pad = bytes.len() % 4;
        if pad != 0 {
            out.bytes(&[0; 3][..4 - pad]);
        }
    }
    out.0
}

fn head_table(units_per_em: u16) -> Vec<u8> {
    let mut b = Buf::new();
    b.u32(0x0001_0000); // version
    b.u32(0); // font revision
    b.u32(0); // checksum adjustment (not verified)
    b.u32(0x5F0F_3CF5); // magic number
    b.u16(0); // flags
    b.u16(units_per_em);
    b.u32(0);
    b.u32(0); // created
    b.u32(0);
    b.u32(0); // modified
    b.i16(0);
    b.i16(0); // xMin, yMin
    b.i16(1000);
    b.i16(1000); // xMax, yMax
    b.u16(0); // mac style
    b.u16(8); // lowest readable PPEM
    b.i16(2); // direction hint
    b.i16(0); // indexToLocFormat: short
    b.i16(0); // glyph data format
    b.0
}

fn hhea_table(spec: &FaceSpec, num_glyphs: u16) -> Vec<u8> {
    let mut b = Buf::new();
    b.u32(0x0001_0000); // version
    b.i16(spec.hhea.0);
    b.i16(spec.hhea.1);
    b.i16(spec.hhea.2);
    b.u16(600); // advance width max
    b.i16(0);
    b.i16(0); // min side bearings
    b.i16(600); // xMaxExtent
    b.i16(1); // caret slope rise
    b.i16(0); // caret slope run
    b.i16(0); // caret offset
    for _ in 0..4 {
        b.i16(0); // reserved
    }
    b.i16(0); // metric data format
    b.u16(num_glyphs); // number of h metrics
    b.0
}

fn hmtx_table(glyphs: &[(char, u16)]) -> Vec<u8> {
    let mut b = Buf::new();
    // Glyph 0 (.notdef): zero advance.
    b.u16(0);
    b.i16(0); // left side bearing
    for (_, _, units) in mapped(glyphs) {
        b.u16(units);
        b.i16(0); // left side bearing
    }
    b.0
}

/// The `glyf` table and its short `loca`: one contour of one point for
/// every glyph with an outline, nothing for the others.
fn outline_tables(spec: &FaceSpec, num_glyphs: u16) -> (Vec<u8>, Vec<u8>) {
    let (mut glyf, mut loca) = (Buf::new(), Buf::new());
    for id in 0..num_glyphs {
        loca.u16((glyf.0.len() / 2) as u16);
        let outline = spec
            .outlines
            .iter()
            .find(|(character, _)| glyph_id(spec, *character) == id && id != 0);
        if let Some((_, bounds)) = outline {
            glyf.i16(1); // number of contours
            bounds.iter().for_each(|value| glyf.i16(*value));
            glyf.u16(0); // last point of the contour
            glyf.u16(0); // no instructions
            glyf.bytes(&[0x31, 0]); // one point at the origin, padding
        }
    }
    loca.u16((glyf.0.len() / 2) as u16);
    (glyf.0, loca.0)
}

fn maxp_table(num_glyphs: u16) -> Vec<u8> {
    let mut b = Buf::new();
    b.u32(0x0001_0000); // version 1.0
    b.u16(num_glyphs);
    for _ in 0..13 {
        b.u16(0);
    }
    b.0
}

/// A name table with zero records.
fn name_table() -> Vec<u8> {
    let mut b = Buf::new();
    b.u16(0); // format
    b.u16(0); // count
    b.u16(6); // string storage offset
    b.0
}

/// The common 32-byte post header, version 3.0 (no glyph names):
/// underline position and thickness are the I-04 amendment fields.
fn post_table(spec: &FaceSpec) -> Vec<u8> {
    let mut b = Buf::new();
    b.u32(0x0003_0000); // version 3.0
    b.u32(0); // italic angle: 0.0
    b.i16(spec.post.0); // underline position
    b.i16(spec.post.1); // underline thickness
    b.u32(0); // is fixed pitch
    b.u32(0); // min mem type 42
    b.u32(0); // max mem type 42
    b.u32(0); // min mem type 1
    b.u32(0); // max mem type 1
    b.0
}

fn cmap_table(glyphs: &[(char, u16)]) -> Vec<u8> {
    // Segments of contiguous codepoints: glyph ids ascend with the
    // codepoint, so one idDelta per segment maps them all.
    let entries = mapped(glyphs);
    let mut segments: Vec<(u32, u32, u16)> = Vec::new(); // (start, end, first glyph)
    for (code, glyph, _) in &entries {
        match segments.last_mut() {
            Some(last) if last.1 + 1 == *code => last.1 = *code,
            _ => segments.push((*code, *code, *glyph)),
        }
    }
    // The required 0xFFFF terminator.
    segments.push((0xFFFF, 0xFFFF, 1));

    let count = segments.len();
    let selector = (count as u32).ilog2().min(15);
    let search_range = 2 * (1 << selector);
    let subtable_len = 16 + 8 * count;

    let mut b = Buf::new();
    b.u16(0); // version
    b.u16(1); // num tables
    b.u16(3); // platform: Windows
    b.u16(1); // encoding: Unicode BMP
    b.u32(12); // subtable offset
    // Format 4 subtable.
    b.u16(4); // format
    b.u16(subtable_len as u16);
    b.u16(0); // language
    b.u16((count * 2) as u16); // segCountX2
    b.u16(search_range as u16);
    b.u16(selector as u16);
    b.u16((count * 2 - search_range) as u16); // rangeShift
    for (_, end, _) in &segments {
        b.u16(*end as u16);
    }
    b.u16(0); // reservedPad
    for (start, _, _) in &segments {
        b.u16(*start as u16);
    }
    for (start, _, glyph) in &segments {
        b.i16(glyph.wrapping_sub(*start as u16) as i16);
    }
    for _ in &segments {
        b.u16(0); // idRangeOffset: idDelta math only
    }
    b.0
}

// ------------------------------------------------------------ PDF reading

/// An emitted PDF, read back naively for assertions.
pub struct Emitted {
    pub bytes: Vec<u8>,
}

impl Emitted {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// All indirect object bodies (`<num> 0 obj ... endobj`), in
    /// file order, as (object number, body bytes).
    pub fn objects(&self) -> Vec<(u32, Vec<u8>)> {
        let mut objects = Vec::new();
        let mut cursor = 0usize;
        while let Some(rel) = find(&self.bytes[cursor..], b" 0 obj") {
            let at = cursor + rel;
            // The object number: the number token ending at `at`.
            let head = &self.bytes[..at];
            let num_start = head
                .iter()
                .rposition(|b| !b.is_ascii_digit())
                .map(|p| p + 1)
                .unwrap_or(0);
            let num: u32 = std::str::from_utf8(&head[num_start..at])
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let body_start = at + b" 0 obj".len();
            let body_end = find(&self.bytes[body_start..], b"endobj")
                .map(|p| body_start + p)
                .unwrap_or(self.bytes.len());
            objects.push((num, self.bytes[body_start..body_end].to_vec()));
            cursor = body_end;
        }
        objects
    }

    /// The payload of every stream in the file.
    pub fn streams(&self) -> Vec<Vec<u8>> {
        self.objects()
            .into_iter()
            .filter_map(|(_, body)| stream_payload(&body))
            .collect()
    }

    /// The RAW payload of every stream (no filter inflation) - the
    /// passthrough assertions read the verbatim bytes (C3c: the
    /// content compression made `streams` inflate).
    pub fn raw_streams(&self) -> Vec<Vec<u8>> {
        self.objects()
            .into_iter()
            .filter_map(|(_, body)| stream_payload_raw(&body))
            .collect()
    }

    /// The file bytes with every `/FlateDecode` payload replaced by
    /// its inflated form (C3c: the decimal scans read the content -
    /// non-filtered payloads, the font programs, stay out).
    pub fn readable_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (_, body) in self.objects() {
            let Some(at) = find(&body, b"stream") else {
                out.extend_from_slice(&body);
                continue;
            };
            out.extend_from_slice(&body[..at]);
            if find(&body[..at], b"/FlateDecode").is_some()
                && let Some(inflated) = stream_payload(&body)
            {
                out.extend_from_slice(&inflated);
            }
        }
        out
    }

    /// Streams whose payload looks like page content (`BT` present).
    pub fn content_streams(&self) -> Vec<Vec<u8>> {
        self.streams()
            .into_iter()
            .filter(|payload| payload.windows(2).any(|w| w == b"BT"))
            .collect()
    }

    /// Byte ranges of binary font streams (dict carries /Length1):
    /// the decimal scanner skips them.
    pub fn binary_stream_ranges(&self) -> Vec<(usize, usize)> {
        let mut ranges = Vec::new();
        let mut cursor = 0usize;
        while let Some(rel) = find(&self.bytes[cursor..], b"/Length1") {
            let at = cursor + rel;
            if let Some(stream_rel) = find(&self.bytes[at..], b"stream") {
                let start = at + stream_rel + b"stream".len();
                let start = start + line_skip(&self.bytes[start.min(self.bytes.len())..]);
                if let Some(end_rel) = find(&self.bytes[start..], b"endstream") {
                    ranges.push((start, start + end_rel));
                }
            }
            cursor = at + b"/Length1".len();
        }
        ranges
    }

    /// The first `max` numbers following each occurrence of
    /// `needle` in the raw bytes (dict values such as /Count or the
    /// /MediaBox array).
    pub fn numbers_after(&self, needle: &[u8], max: usize) -> Vec<f64> {
        let mut numbers = Vec::new();
        let mut cursor = 0usize;
        while let Some(rel) = find(&self.bytes[cursor..], needle) {
            numbers.extend(numbers_in(&self.bytes[cursor + rel + needle.len()..], max));
            cursor += rel + needle.len();
        }
        numbers
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The length of the line break after `stream` (\n or \r\n).
fn line_skip(bytes: &[u8]) -> usize {
    if bytes.starts_with(b"\r\n") {
        2
    } else if bytes.starts_with(b"\n") || bytes.starts_with(b"\r") {
        1
    } else {
        0
    }
}

fn stream_payload_raw(body: &[u8]) -> Option<Vec<u8>> {
    let at = find(body, b"stream")?;
    let start = at + b"stream".len() + line_skip(&body[at + b"stream".len()..]);
    let end = find(&body[start..], b"endstream")? + start;
    // The writer separates the data from `endstream` with a line
    // break; it is a separator, not payload.
    let payload = &body[start..end];
    let payload = payload
        .strip_suffix(b"\r\n")
        .or_else(|| payload.strip_suffix(b"\n"))
        .or_else(|| payload.strip_suffix(b"\r"))
        .unwrap_or(payload);
    Some(payload.to_vec())
}

fn stream_payload(body: &[u8]) -> Option<Vec<u8>> {
    let raw = stream_payload_raw(body)?;
    // C3c (the content compression): a `/FlateDecode` stream
    // inflates here, transparently to every byte-level assertion.
    let at = find(body, b"stream")?;
    if find(&body[..at], b"/FlateDecode").is_some() {
        use std::io::Read;
        let mut decoder = flate2::read::ZlibDecoder::new(&raw[..]);
        let mut inflated = Vec::new();
        decoder.read_to_end(&mut inflated).ok()?;
        return Some(inflated);
    }
    Some(raw)
}

/// Up to `max` ASCII numbers starting at `bytes`.
fn numbers_in(bytes: &[u8], max: usize) -> Vec<f64> {
    let mut numbers = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() && numbers.len() < max {
        let b = bytes[i];
        if b == b'-' || b == b'+' || b == b'.' || b.is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i] == b'-'
                    || bytes[i] == b'+'
                    || bytes[i] == b'.'
                    || bytes[i].is_ascii_digit())
            {
                i += 1;
            }
            if let Some(value) = std::str::from_utf8(&bytes[start..i])
                .ok()
                .and_then(|s| s.parse::<f64>().ok())
            {
                numbers.push(value);
            }
        } else {
            i += 1;
        }
    }
    numbers
}

// ------------------------------------------------------ content tokenizer

#[derive(Debug, Clone)]
enum Token {
    Name(Vec<u8>),
    /// A string (hex or literal), decoded to its raw bytes.
    Str(Vec<u8>),
    Num(f64),
    Op(Vec<u8>),
    ArrayOpen,
    ArrayClose,
}

fn tokenize(stream: &[u8]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < stream.len() {
        let b = stream[i];
        match b {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'[' => {
                tokens.push(Token::ArrayOpen);
                i += 1;
            }
            b']' => {
                tokens.push(Token::ArrayClose);
                i += 1;
            }
            b'/' => {
                let start = i + 1;
                i = start;
                while i < stream.len() && !is_delim(stream[i]) {
                    i += 1;
                }
                tokens.push(Token::Name(stream[start..i].to_vec()));
            }
            b'<' => {
                let start = i + 1;
                i = start;
                while i < stream.len() && stream[i] != b'>' {
                    i += 1;
                }
                tokens.push(Token::Str(decode_hex(&stream[start..i])));
                i += 1; // the '>'
            }
            b'(' => {
                // pdf-writer writes CID payloads with ASCII bytes as
                // literal strings with octal escapes (`Str` law), so
                // the reader must decode both string forms.
                let (bytes, next) = literal_string(stream, i);
                tokens.push(Token::Str(bytes));
                i = next;
            }
            _ => {
                let start = i;
                while i < stream.len() && !is_delim(stream[i]) {
                    i += 1;
                }
                if i == start {
                    // An unhandled delimiter (a stray `>`): skip it
                    // instead of looping forever.
                    i += 1;
                    continue;
                }
                let raw = &stream[start..i];
                if let Ok(text) = std::str::from_utf8(raw)
                    && let Ok(value) = text.parse::<f64>()
                {
                    tokens.push(Token::Num(value));
                    continue;
                }
                tokens.push(Token::Op(raw.to_vec()));
            }
        }
    }
    tokens
}

/// Decodes a literal string starting at `start` (the opening
/// paren): backslash escapes (`\n \r \t \b \f \( \) \\`, up to
/// three octal digits, line continuation) and balanced inner
/// parentheses. Returns the decoded bytes and the index just after
/// the closing paren.
fn literal_string(stream: &[u8], start: usize) -> (Vec<u8>, usize) {
    let mut bytes = Vec::new();
    let mut depth = 0usize;
    let mut i = start;
    while i < stream.len() {
        let b = stream[i];
        match b {
            b'\\' => {
                let Some(&escaped) = stream.get(i + 1) else {
                    break;
                };
                i += 2;
                match escaped {
                    b'n' => bytes.push(b'\n'),
                    b'r' => bytes.push(b'\r'),
                    b't' => bytes.push(b'\t'),
                    b'b' => bytes.push(0x08),
                    b'f' => bytes.push(0x0C),
                    b'(' | b')' | b'\\' => bytes.push(escaped),
                    b'0'..=b'7' => {
                        let mut value = u32::from(escaped - b'0');
                        for _ in 0..2 {
                            match stream.get(i) {
                                Some(&digit @ b'0'..=b'7') => {
                                    value = value * 8 + u32::from(digit - b'0');
                                    i += 1;
                                }
                                _ => break,
                            }
                        }
                        bytes.push(value as u8);
                    }
                    _ => {} // line continuation or unknown escape
                }
            }
            b'(' => {
                depth += 1;
                if depth > 1 {
                    bytes.push(b);
                }
                i += 1;
            }
            b')' => {
                depth -= 1;
                if depth == 0 {
                    i += 1;
                    break;
                }
                bytes.push(b);
                i += 1;
            }
            _ => {
                bytes.push(b);
                i += 1;
            }
        }
    }
    (bytes, i)
}

/// Decodes the hex digits of a hex string (whitespace ignored; an
/// odd trailing digit is padded with zero).
fn decode_hex(digits: &[u8]) -> Vec<u8> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let clean: Vec<u8> = digits
        .iter()
        .copied()
        .filter(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        .collect();
    let mut bytes = Vec::with_capacity(clean.len() / 2);
    for pair in clean.chunks(2) {
        let high = value(pair[0]).unwrap_or(0);
        let low = pair.get(1).and_then(|b| value(*b)).unwrap_or(0);
        bytes.push(high << 4 | low);
    }
    bytes
}

fn is_delim(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t' | b'\r' | b'\n' | b'[' | b']' | b'/' | b'<' | b'>' | b'(' | b')'
    )
}

// -------------------------------------------------- text-show interpreter

/// One shown string: position, font size, fill color and the raw
/// hex payload (the CID big-endian bytes).
#[derive(Debug, Clone)]
pub struct TextShow {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub fill: (f64, f64, f64),
    pub hex: String,
}

/// Interprets the text operators of a content stream. The MantoFlashPdf
/// dialect uses absolute `Tm` matrices per glyph and one `Tf` per
/// run; `Td`/`TJ` are handled for completeness.
pub fn text_shows(stream: &[u8]) -> Vec<TextShow> {
    let tokens = tokenize(stream);
    let mut shows = Vec::new();
    let mut tm = [1.0f64, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut tlm = tm;
    let mut size = 0.0f64;
    let mut fill = (0.0f64, 0.0, 0.0);

    let mut i = 0usize;
    while i < tokens.len() {
        // Collect the operand run (numbers, names, strings, array
        // delimiters), then the operator.
        let mut operands: Vec<Token> = Vec::new();
        while i < tokens.len() && !matches!(tokens[i], Token::Op(_)) {
            operands.push(tokens[i].clone());
            i += 1;
        }
        let Some(Token::Op(op)) = tokens.get(i) else {
            break;
        };
        let op = op.clone();
        i += 1;

        let nums: Vec<f64> = operands
            .iter()
            .filter_map(|t| match t {
                Token::Num(v) => Some(*v),
                _ => None,
            })
            .collect();

        match op.as_slice() {
            b"BT" => {
                tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                tlm = tm;
            }
            b"Tf" => {
                if let Some(value) = nums.last() {
                    size = *value;
                }
            }
            b"Tm" => {
                if nums.len() == 6 {
                    tm = [nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]];
                    tlm = tm;
                }
            }
            b"Td" | b"TD" => {
                if nums.len() == 2 {
                    tlm[4] += nums[0];
                    tlm[5] += nums[1];
                    tm = tlm;
                }
            }
            b"rg" => {
                if nums.len() == 3 {
                    fill = (nums[0], nums[1], nums[2]);
                }
            }
            b"Tj" | b"TJ" => {
                for token in &operands {
                    if let Token::Str(bytes) = token {
                        shows.push(TextShow {
                            x: tm[4],
                            y: tm[5],
                            size,
                            fill,
                            hex: bytes
                                .iter()
                                .map(|byte| format!("{byte:02X}"))
                                .collect::<String>(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    shows
}

// -------------------------------------------------------- stroke reading

/// One stroked path: the line width, the stroke color in force
/// (`RG`, parsed like a consumer would) and its points.
#[derive(Debug, Clone)]
pub struct Stroke {
    pub width: f64,
    pub color: (f64, f64, f64),
    pub points: Vec<(f64, f64)>,
}

/// Interprets `w`/`RG`/`m`/`l`/`S` of a content stream.
pub fn strokes(stream: &[u8]) -> Vec<Stroke> {
    let tokens = tokenize(stream);
    let mut strokes = Vec::new();
    let mut width = 0.0f64;
    let mut color = (0.0f64, 0.0, 0.0);
    let mut points: Vec<(f64, f64)> = Vec::new();

    let mut i = 0usize;
    while i < tokens.len() {
        let mut operands: Vec<Token> = Vec::new();
        while i < tokens.len() && !matches!(tokens[i], Token::Op(_)) {
            operands.push(tokens[i].clone());
            i += 1;
        }
        let Some(Token::Op(op)) = tokens.get(i) else {
            break;
        };
        let op = op.clone();
        i += 1;

        let nums: Vec<f64> = operands
            .iter()
            .filter_map(|t| match t {
                Token::Num(v) => Some(*v),
                _ => None,
            })
            .collect();

        match op.as_slice() {
            b"w" => {
                if let Some(value) = nums.last() {
                    width = *value;
                }
            }
            b"RG" => {
                if nums.len() == 3 {
                    color = (nums[0], nums[1], nums[2]);
                }
            }
            b"m" => {
                points.clear();
                if nums.len() == 2 {
                    points.push((nums[0], nums[1]));
                }
            }
            b"l" => {
                if nums.len() == 2 {
                    points.push((nums[0], nums[1]));
                }
            }
            b"S" if !points.is_empty() => {
                strokes.push(Stroke {
                    width,
                    color,
                    points,
                });
                points = Vec::new();
            }
            _ => {}
        }
    }
    strokes
}

// ---------------------------------------------------------- fill reading

/// One filled rectangle: the fill color in force (`rg`) and the `re`
/// operands (x, y, width, height), in PDF page coordinates.
#[derive(Debug, Clone)]
pub struct Fill {
    pub color: (f64, f64, f64),
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Interprets `rg`/`re`/`f` of a content stream (the table cell
/// fills of T17e): a fill is recorded at the `f` operator with the
/// pending rectangle and fill color, like a consumer would.
pub fn fills(stream: &[u8]) -> Vec<Fill> {
    let tokens = tokenize(stream);
    let mut fills = Vec::new();
    let mut color = (0.0f64, 0.0, 0.0);
    let mut rect: Option<(f64, f64, f64, f64)> = None;

    let mut i = 0usize;
    while i < tokens.len() {
        let mut operands: Vec<Token> = Vec::new();
        while i < tokens.len() && !matches!(tokens[i], Token::Op(_)) {
            operands.push(tokens[i].clone());
            i += 1;
        }
        let Some(Token::Op(op)) = tokens.get(i) else {
            break;
        };
        let op = op.clone();
        i += 1;

        let nums: Vec<f64> = operands
            .iter()
            .filter_map(|t| match t {
                Token::Num(v) => Some(*v),
                _ => None,
            })
            .collect();

        match op.as_slice() {
            b"rg" => {
                if nums.len() == 3 {
                    color = (nums[0], nums[1], nums[2]);
                }
            }
            b"re" => {
                if nums.len() == 4 {
                    rect = Some((nums[0], nums[1], nums[2], nums[3]));
                }
            }
            b"f" | b"f*" => {
                if let Some((x, y, width, height)) = rect.take() {
                    fills.push(Fill {
                        color,
                        x,
                        y,
                        width,
                        height,
                    });
                }
            }
            _ => {}
        }
    }
    fills
}

// ------------------------------------------------------ R-06 number law

/// Asserts the R-06 emission law: no decimal number with more than
/// four fractional digits outside the binary font streams. Returns
/// how many decimal tokens were seen, so callers can guard against
/// a vacuous pass.
pub fn count_decimals_and_check_law(bytes: &[u8], skip: &[(usize, usize)]) -> usize {
    let mut masked = bytes.to_vec();
    for (start, end) in skip {
        let start = (*start).min(masked.len());
        let end = (*end).min(masked.len());
        for byte in &mut masked[start..end] {
            *byte = b' ';
        }
    }
    let mut seen = 0usize;
    let mut i = 0usize;
    while i < masked.len() {
        if masked[i].is_ascii_digit()
            || (masked[i] == b'.' && i + 1 < masked.len() && masked[i + 1].is_ascii_digit())
        {
            let start = i;
            while i < masked.len()
                && (masked[i].is_ascii_digit()
                    || masked[i] == b'.'
                    || ((masked[i] == b'-' || masked[i] == b'+') && i == start))
            {
                i += 1;
            }
            let raw = &masked[start..i];
            if let Some(dot) = raw.iter().position(|b| *b == b'.') {
                let text = String::from_utf8_lossy(raw);
                if text.parse::<f64>().is_ok() {
                    seen += 1;
                    let fractional = raw.len() - dot - 1;
                    assert!(
                        fractional <= 4,
                        "R-06 violation: {text} has {fractional} fractional digits"
                    );
                }
            }
        } else {
            i += 1;
        }
    }
    seen
}

/// A face ready for a `RenderFont`, as `Arc`-shared bytes.
pub fn face_bytes(spec: &FaceSpec) -> Arc<[u8]> {
    Arc::from(ttf(spec).into_boxed_slice())
}
