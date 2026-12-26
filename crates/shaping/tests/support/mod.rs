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
    /// GPOS MarkToBase attachments (T22g): (base character, mark
    /// character, x offset, y offset) in font units - the offset the
    /// mark receives when it follows the base, the representation
    /// the golden master emits for combining marks. Written as a
    /// `GPOS` MarkBasePos format 1 subtable plus a `GDEF` classing
    /// the marks, when non-empty (verified on a scratch probe before
    /// the RED, `TMP\t22\fix3\gpos-probe.txt`).
    pub mark_pairs: Vec<(char, char, i16, i16)>,
    /// `ulCodePageRange1` of a version 1 `OS/2` table; the face has
    /// no such table when `None`.
    pub code_pages: Option<u32>,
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
            mark_pairs: Vec::new(),
            code_pages: None,
        }
    }

    /// Declares the code pages of the face.
    #[allow(dead_code)]
    pub fn with_code_pages(mut self, ranges: u32) -> Self {
        self.code_pages = Some(ranges);
        self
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

    /// Adds one GPOS mark attachment (T22g): when `mark` follows
    /// `base` the mark glyph carries `(x, y)` font units of offset
    /// and no advance of its own (map the mark with 0 units).
    // Read by the mark suite only; shared support, per-binary
    // analysis (same as `with_kern_pair` above).
    #[allow(dead_code)]
    pub fn with_mark_pair(mut self, base: char, mark: char, x_units: i16, y_units: i16) -> Self {
        self.mark_pairs.push((base, mark, x_units, y_units));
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
    if !spec.mark_pairs.is_empty() {
        tables.push((*b"GDEF", gdef_table(&spec.glyphs, &spec.mark_pairs)));
        tables.push((*b"GPOS", gpos_table(&spec.glyphs, &spec.mark_pairs)));
    }
    if let Some(ranges) = spec.code_pages {
        // Version 1: 78 bytes of fields left at zero, then the ranges.
        let mut b = Buf::new();
        b.u16(1);
        b.bytes(&[0; 76]);
        b.u32(ranges);
        b.u32(0);
        tables.push((*b"OS/2", b.0));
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

/// A `GPOS` MarkToBase attachment table (lookup type 4, format 1)
/// for the spec pairs: one lookup, one class, script `DFLT` and
/// `latn` (the buffer guesses Latin for the fixture texts), feature
/// `mark` (on by default in rustybuzz). The pair's `(dx, dy)` is
/// the LO-style mark offset: relative to the pen AFTER the base's
/// natural advance - the TJ adjustment the golden master emits.
/// rustybuzz (HarfBuzz attachment semantics, verified on the probe
/// `gpos-probe.txt`) yields the mark offset from the pen after the
/// preceding advances, which is the same reference point once the
/// base anchor sits at `dx + advance(base)`; the mark anchors at
/// (0, 0). A base glyph repeated across pairs keeps its first
/// anchor (one class per base: the fixtures never attach two
/// differently-offset marks to one base).
fn gpos_table(glyphs: &[(char, u16)], pairs: &[(char, char, i16, i16)]) -> Vec<u8> {
    let ids: Vec<(u32, u16, u16)> = mapped(glyphs);
    let id_of = |character: char| {
        ids.iter()
            .find(|(code, _, _)| *code == u32::from(character))
            .map(|(_, glyph, _)| *glyph)
            .unwrap_or(0)
    };
    let units_of = |glyph: u16| {
        ids.iter()
            .find(|(_, id, _)| *id == glyph)
            .map(|(_, _, units)| *units)
            .unwrap_or(0)
    };
    let mut mark_ids: Vec<u16> = Vec::new();
    let mut base_ids: Vec<u16> = Vec::new();
    for (base, mark, _, _) in pairs {
        let (b, m) = (id_of(*base), id_of(*mark));
        if !base_ids.contains(&b) {
            base_ids.push(b);
        }
        if !mark_ids.contains(&m) {
            mark_ids.push(m);
        }
    }
    mark_ids.sort_unstable();
    base_ids.sort_unstable();
    // The base anchor carries the pair offset lifted over the base's
    // own advance, so the shaped mark offset is the pair's dx.
    let anchor_of = |base: u16| {
        (pairs.iter().find(|(b, _, _, _)| id_of(*b) == base))
            .map(|(_, _, dx, dy)| (i32::from(*dx) + i32::from(units_of(base)), *dy))
            .unwrap_or((0, 0))
    };

    let nm = mark_ids.len();
    let nb = base_ids.len();

    // Fixed layout (offsets from the table start). The LangSys is
    // 8 bytes with one feature index (lookup order, required
    // feature, index count, one index).
    //
    //   0      GPOS header (10)
    //   10     ScriptList: count + 2 records (14)
    //   24     Script DFLT (4) + LangSys (8)
    //   36     Script latn (4) + LangSys (8)
    //   48     FeatureList: count + 1 record (8)
    //   56     Feature (6)
    //   62     LookupList: count + 1 offset (4)
    //   66     Lookup: type/flag/count/subtable offset (8)
    //   74     MarkBasePos format 1 header (12)
    //   then   MarkCoverage (4 + 2*nm)
    //   then   BaseCoverage (4 + 2*nb)
    //   then   MarkArray: count + nm records of (class, offset),
    //          nm anchors of (format, x=0, y=0)
    //   then   BaseArray: count + nb anchor offsets, nb anchors of
    //          (format, dx, dy)
    //
    // Record offsets are relative to their list (the OpenType
    // convention), verified against ttf-parser resolution; the
    // MarkBasePos-internal offsets are relative to the subtable.
    let coverage_len = |count: usize| 4 + 2 * count;
    let mark_cov_rel = 12; // header size of the subtable itself
    let base_cov_rel = mark_cov_rel + coverage_len(nm);
    let mark_array_rel = base_cov_rel + coverage_len(nb);
    let base_array_rel = mark_array_rel + 2 + 4 * nm + 6 * nm;

    let mut b = Buf::new();
    b.u16(1); // major version
    b.u16(0); // minor version
    b.u16(10); // script list offset
    b.u16(48); // feature list offset
    b.u16(62); // lookup list offset

    b.u16(2); // script count
    b.bytes(b"DFLT");
    b.u16(14); // -> Script DFLT (24)
    b.bytes(b"latn");
    b.u16(26); // -> Script latn (36)

    b.u16(4); // DFLT: default LangSys offset
    b.u16(0); // langSys count
    b.u16(0); // lookup order
    b.u16(0xFFFF); // required feature: none
    b.u16(1); // feature index count
    b.u16(0); // -> feature 0 ('mark')

    b.u16(4); // latn: default LangSys offset
    b.u16(0); // langSys count
    b.u16(0); // lookup order
    b.u16(0xFFFF); // required feature: none
    b.u16(1); // feature index count
    b.u16(0); // -> feature 0 ('mark')

    b.u16(1); // feature count
    b.bytes(b"mark");
    b.u16(8); // -> Feature (56)
    b.u16(0); // feature params: none
    b.u16(1); // lookup index count
    b.u16(0); // -> lookup 0

    b.u16(1); // lookup count
    b.u16(4); // -> Lookup (66)
    b.u16(4); // lookup type: MarkToBase
    b.u16(0); // lookup flag
    b.u16(1); // subtable count
    b.u16(8); // -> subtable (74)

    b.u16(1); // position format
    b.u16(mark_cov_rel as u16); // mark coverage offset
    b.u16(base_cov_rel as u16); // base coverage offset
    b.u16(1); // class count
    b.u16(mark_array_rel as u16); // mark array offset
    b.u16(base_array_rel as u16); // base array offset

    b.u16(1); // coverage format: list
    b.u16(nm as u16);
    for id in &mark_ids {
        b.u16(*id);
    }
    b.u16(1); // coverage format: list
    b.u16(nb as u16);
    for id in &base_ids {
        b.u16(*id);
    }

    // MarkArray: every mark anchors at (0, 0).
    b.u16(nm as u16);
    for i in 0..nm {
        b.u16(0); // class 0
        b.u16((2 + 4 * nm + 6 * i) as u16); // anchor offset
    }
    for _ in 0..nm {
        b.u16(1); // anchor format: without contour points
        b.i16(0);
        b.i16(0);
    }

    // BaseArray: base j anchors at the pair's (dx, dy).
    b.u16(nb as u16);
    for j in 0..nb {
        b.u16((2 + 2 * nb + 6 * j) as u16); // anchor offset
    }
    for id in base_ids {
        let (dx, dy) = anchor_of(id);
        b.u16(1); // anchor format: without contour points
        b.i16(dx as i16);
        b.i16(dy);
    }
    b.0
}

/// A `GDEF` table (version 1.0) classing the spec mark glyphs as
/// combining marks (class 3) via a format 1 GlyphClassDef over the
/// contiguous id span that covers them; the non-mark glyphs inside
/// the span are bases (class 1).
fn gdef_table(glyphs: &[(char, u16)], pairs: &[(char, char, i16, i16)]) -> Vec<u8> {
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
    let mut mark_ids: Vec<u16> = pairs
        .iter()
        .map(|(_, mark, _, _)| id_of(*mark))
        .filter(|id| *id != 0)
        .collect();
    mark_ids.sort_unstable();
    mark_ids.dedup();
    let start = mark_ids[0];
    let count = mark_ids.last().unwrap() - start + 1;

    let mut b = Buf::new();
    b.u16(1); // major version
    b.u16(0); // minor version
    b.u16(12); // glyph class def offset
    b.u16(0); // attach list: none
    b.u16(0); // ligature caret list: none
    b.u16(0); // mark attach class def: none
    b.u16(1); // class def format: ranges of values
    b.u16(start); // first glyph id
    b.u16(count); // glyph count
    for id in start..start + count {
        b.u16(if mark_ids.contains(&id) { 3 } else { 1 });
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
