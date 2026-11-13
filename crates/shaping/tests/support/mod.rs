// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Test support for the `shaping` L1 suite (I-05 Q4, ratified
//! 10 Nov 2026): minimal, structurally valid TrueType fonts
//! generated in memory with **programmable glyph advances** — no
//! binary assets, no dependence on the machine's fonts.
//!
//! This extends the T09 precedent (`fonts/tests/support`) with the
//! tables a shaper reads instead of the tables a store reads:
//! `cmap` (character to glyph) and a per-glyph `hmtx`, plus `hhea`
//! for the R-02 metrics. No `name`/`OS/2`: identity is not under
//! test here, and keeping the two builders separate keeps each
//! minimal. Table checksums are zero: the parsers do not verify
//! them. No `GSUB`/`GPOS`: one glyph per character, no ligatures,
//! no kerning — exactly the neutral shaping the L1 arithmetic
//! needs (R-03 par. 2: kerning absent, ligatures metrically
//! neutral).

use std::sync::Arc;

use fonts::FontFace;

/// Specification of one minimal TrueType face for shaping tests.
#[derive(Clone)]
pub struct FaceSpec {
    pub units_per_em: u16,
    /// hhea: ascender, descender (negative), line gap (R-02 par. 4.1).
    pub hhea: (i16, i16, i16),
    /// (character, advance in font units). Glyph ids are assigned
    /// in ascending codepoint order starting from 1; `.notdef`
    /// (glyph 0) advances 0.
    pub glyphs: Vec<(char, u16)>,
    /// Legacy `kern` (version 0, format 0) pairs: (left character,
    /// right character, value in font units). Written as a `kern`
    /// table when non-empty (T12e: the hermetic kern fixture - a
    /// format rustybuzz honors, verified on a scratch probe before
    /// the RED).
    pub kern_pairs: Vec<(char, char, i16)>,
}

impl FaceSpec {
    /// A face with plausible defaults: 1000 units per em, hhea
    /// 800/-200/0, no mapped characters.
    pub fn new() -> Self {
        Self {
            units_per_em: 1000,
            hhea: (800, -200, 0),
            glyphs: Vec::new(),
            kern_pairs: Vec::new(),
        }
    }

    /// Maps `character` to a glyph advancing `units` font units;
    /// a repeated character keeps the last advance.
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

    /// Adds one legacy kern pair (T12e): the `left` glyph advance
    /// shrinks by `units` font units when `right` follows.
    // Read by the tracking/kern suite only; shared support,
    // per-binary analysis (same as `with_hhea` below).
    #[allow(dead_code)]
    pub fn with_kern_pair(mut self, left: char, right: char, units: i16) -> Self {
        self.kern_pairs.push((left, right, units));
        self
    }

    /// Sets the hhea vertical metrics (ascender, descender, gap).
    // The R-02 knobs are read by the `line_metrics` gate only; each
    // test binary compiles this module on its own, so `break_lines`
    // sees them as dead. Shared support, per-binary analysis.
    #[allow(dead_code)]
    pub fn with_hhea(mut self, ascender: i16, descender: i16, gap: i16) -> Self {
        self.hhea = (ascender, descender, gap);
        self
    }

    /// Sets the units per em.
    #[allow(dead_code)]
    pub fn with_units_per_em(mut self, units: u16) -> Self {
        self.units_per_em = units;
        self
    }
}

impl Default for FaceSpec {
    fn default() -> Self {
        Self::new()
    }
}

/// A ready-to-shape `FontFace` built from `spec`.
pub fn face(spec: &FaceSpec) -> FontFace {
    let bytes = ttf(spec);
    FontFace {
        bytes: Arc::from(bytes.into_boxed_slice()),
        face_index: 0,
    }
}

/// A single-face TrueType file with the tables a shaper reads.
pub fn ttf(spec: &FaceSpec) -> Vec<u8> {
    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"cmap", cmap_table(&spec.glyphs)),
        (*b"head", head_table(spec.units_per_em)),
        (*b"hhea", hhea_table(spec)),
        (*b"hmtx", hmtx_table(&spec.glyphs)),
        (*b"maxp", maxp_table(&spec.glyphs)),
    ];
    if !spec.kern_pairs.is_empty() {
        tables.push((*b"kern", kern_table(&spec.glyphs, &spec.kern_pairs)));
    }
    // The table directory must be sorted by tag.
    tables.sort_by_key(|table| table.0);
    assemble(&tables)
}

/// A legacy `kern` table (version 0, format 0) with the spec pairs:
/// one horizontal subtable, pairs sorted by (left, right) glyph id
/// as the format requires. rustybuzz reads it through the `kern`
/// feature; the value applies to the pair (negative = tighten).
fn kern_table(glyphs: &[(char, u16)], pairs: &[(char, char, i16)]) -> Vec<u8> {
    let ids: Vec<(u32, u16)> = mapped(glyphs)
        .into_iter()
        .map(|(code, glyph, _)| (code, glyph))
        .collect();
    let id_of = |character: char| {
        ids.iter()
            .find(|(code, _)| *code == u32::from(character))
            .map(|(_, glyph)| *glyph)
            .unwrap_or(0)
    };
    let mut entries: Vec<(u16, u16, i16)> = pairs
        .iter()
        .map(|(left, right, value)| (id_of(*left), id_of(*right), *value))
        .collect();
    entries.sort_by_key(|(left, right, _)| (*left, *right));

    let n_pairs = entries.len() as u16;
    // searchRange = pair size * largest power of two <= nPairs.
    let searchable = n_pairs.max(1);
    let search_range = 6 * searchable.next_power_of_two().min(searchable);
    let mut b = Buf::new();
    // Header: version 0, one subtable.
    b.u16(0);
    b.u16(1);
    // Subtable: version 0, length, coverage (horizontal, format 0).
    let length = 14 + 6 * n_pairs;
    b.u16(0);
    b.u16(length);
    b.u16(0x0001);
    b.u16(n_pairs);
    b.u16(search_range);
    b.u16(0); // entrySelector
    b.u16(0); // rangeShift
    for (left, right, value) in entries {
        b.u16(left);
        b.u16(right);
        b.i16(value);
    }
    b.0
}

/// Mapped characters sorted by codepoint, as
/// (codepoint, glyph id, advance): glyph ids are 1-based and
/// ascend with the codepoint, so a cmap segment needs one delta.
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

fn hhea_table(spec: &FaceSpec) -> Vec<u8> {
    let metrics = 1 + spec.glyphs.len() as u16;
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
    b.u16(metrics); // number of h metrics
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

fn maxp_table(glyphs: &[(char, u16)]) -> Vec<u8> {
    let mut b = Buf::new();
    b.u32(0x0001_0000); // version 1.0
    b.u16(1 + glyphs.len() as u16); // glyph count
    for _ in 0..13 {
        b.u16(0);
    }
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
