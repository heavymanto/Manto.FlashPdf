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

//! Test support for the `engine` and `batch` L1 suites (task T13):
//! hermetic end-to-end fixtures - minimal TrueType fonts and tiny
//! in-memory docx packages - so the tests never touch the machine's
//! fonts (I-04 Q4 precedent) and no side effect survives a test.
//!
//! The font builder merges the three T09/T10/T12 precedents, because
//! an end-to-end fixture must satisfy every consumer of the walk at
//! once: the `fonts` store (name table identity, OS/2 style and
//! metrics), the shaper (cmap, programmable hmtx advances) and the
//! subsetter at render time (glyf/loca with empty outlines, post
//! header). The `batch` suite includes this module via `#[path]`:
//! same rationale as the intra-crate shares of T10 (Sacra 8: the
//! context is written once, not rediscovered).
//!
//! Table checksums are zero: no parser in play verifies them.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use fonts::FontStoreConfig;

// ------------------------------------------------------------------ temp dir

static DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

/// A unique directory under the system temp dir, removed on drop.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let n = DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("mantoconvert-t13-{tag}-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `bytes` to `name` inside the directory and returns the
    /// full path.
    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("write fixture file");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ------------------------------------------------------------- font builder

/// The family every fixture requests (`w:rFonts w:ascii`).
pub const PROBE_FAMILY: &str = "Probe";

/// Specification of one minimal end-to-end TrueType face: identity
/// (name table), style and metrics (OS/2, hhea) and shaping data
/// (cmap plus per-glyph hmtx advances).
#[derive(Clone)]
pub struct FaceSpec {
    pub family: String,
    pub subfamily: String,
    pub units_per_em: u16,
    /// hhea: ascender, descender (negative), line gap.
    pub hhea: (i16, i16, i16),
    /// (character, advance in font units). Glyph ids are assigned in
    /// ascending codepoint order starting from 1; `.notdef` (glyph
    /// 0) advances 0.
    pub glyphs: Vec<(char, u16)>,
    /// Legacy `kern` (version 0, format 0) pairs, T12e: (left
    /// character, right character, value in font units).
    pub kern_pairs: Vec<(char, char, i16)>,
    /// Real outlines (T27b, R-16): (character, x0, x1, y0, y1) ink
    /// box in font units for the glyphs the math ink law reads. The
    /// simple-glyph corners ARE the box and the hmtx lsb equals the
    /// ink x0 (the well-behaved-font shape the Liberation metrics
    /// report measured). Empty keeps the legacy empty-outline bytes.
    pub inks: Vec<(char, i16, i16, i16, i16)>,
    /// The face's nameID 6 (law L-PSNAME, DOCX-NEW causa 14): when
    /// `None` the name table writer uses the convention
    /// `{family}-{subfamily}` with spaces stripped; a fixture that
    /// mimics a REAL font sets the real PostScript name here (the
    /// system `LiberationSerif-Regular.ttf` declares
    /// `LiberationSerif`, no suffix).
    pub postscript_name: Option<String>,
}

impl FaceSpec {
    /// The fixture face: family "Probe", regular, 1000 units per
    /// em, hhea 800/-200/0, mapping the ASCII letters and the space
    /// at 500 units.
    pub fn probe() -> Self {
        let letters: Vec<(char, u16)> = "abcdefghijklmnopqrstuvwxyz"
            .chars()
            .chain("ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars())
            .map(|c| (c, 500))
            .collect();
        Self {
            family: PROBE_FAMILY.to_string(),
            subfamily: "Regular".to_string(),
            units_per_em: 1000,
            hhea: (800, -200, 0),
            glyphs: letters,
            kern_pairs: Vec::new(),
            inks: Vec::new(),
            postscript_name: None,
        }
        .with_glyph(' ', 250)
    }

    /// Maps `character` to a glyph advancing `units` font units; a
    /// repeated character keeps the last advance.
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

    /// Adds one legacy kern pair (T12e, 13 Nov 2026): the `left`
    /// glyph advance shrinks by `units` font units when `right`
    /// follows. Same format the shaping suite writes (a legacy
    /// `kern` version 0 format 0 table, honored by rustybuzz).
    pub fn with_kern_pair(mut self, left: char, right: char, units: i16) -> Self {
        self.kern_pairs.push((left, right, units));
        self
    }

    /// Gives `character` (already mapped by `with_glyph`) a real
    /// outline: a rectangle contour whose bbox is the ink box, so
    /// the glyf header and the outline read the same ink, and the
    /// hmtx lsb becomes the ink x0 (T27b, R-16 L7).
    // Shared support, per-binary dead-code analysis (the with_post
    // precedent of the fonts suite).
    #[allow(dead_code)]
    pub fn with_ink(mut self, character: char, x0: i16, x1: i16, y0: i16, y1: i16) -> Self {
        self.inks.push((character, x0, x1, y0, y1));
        self
    }

    /// The Liberation Serif italic probe face of the math suites
    /// (T27b, R-16 L1): upem 2048 and hhea 1825/-443/0 like the real
    /// face, every glyph coordinate a multiple of 128 units so each
    /// em x size lands on an integer twip at 12 and 7.2 pt. The
    /// letters and symbols of the L1 map with hand-computable ink
    /// boxes; the space stays a blank glyph (the R-16 ink law:
    /// [lsb, advance]).
    #[allow(dead_code)]
    pub fn math_italic() -> Self {
        let mut spec = Self {
            family: "Liberation Serif".to_string(),
            subfamily: "Italic".to_string(),
            units_per_em: 2048,
            hhea: (1825, -443, 0),
            glyphs: Vec::new(),
            kern_pairs: Vec::new(),
            inks: Vec::new(),
            postscript_name: None,
        };
        spec = spec.with_glyph(' ', 512);
        for c in ['a', 'b', 'c', 'x'] {
            spec = spec.with_glyph(c, 1024);
        }
        for c in ['\u{b1}', '\u{394}', '\u{221a}'] {
            spec = spec.with_glyph(c, 1024);
        }
        for c in ['a', 'c', 'x'] {
            spec = spec.with_ink(c, 128, 896, -384, 896);
        }
        spec = spec.with_ink('b', 128, 896, -256, 1792);
        spec = spec.with_ink('\u{b1}', 0, 1024, -512, 1024);
        spec = spec.with_ink('\u{394}', 256, 768, 0, 1792);
        spec = spec.with_ink('\u{221a}', 256, 1024, -512, 1792);
        spec
    }

    /// The Liberation Serif regular probe face (T27b, R-16 L1): the
    /// digits and the ASCII operators of the map, same metrics as
    /// [`FaceSpec::math_italic`].
    #[allow(dead_code)]
    pub fn math_regular() -> Self {
        let mut spec = Self {
            family: "Liberation Serif".to_string(),
            subfamily: "Regular".to_string(),
            units_per_em: 2048,
            hhea: (1825, -443, 0),
            glyphs: Vec::new(),
            kern_pairs: Vec::new(),
            inks: Vec::new(),
            // The REAL face the fixture mimics: the system
            // LiberationSerif-Regular.ttf declares nameID 6
            // "LiberationSerif" (no suffix), as the golden LO PDFs
            // emit it.
            postscript_name: Some("LiberationSerif".to_string()),
        };
        for c in ['2', '=', '+'] {
            spec = spec.with_glyph(c, 1024);
        }
        spec = spec.with_glyph('-', 512);
        // T29 (m:d): the ASCII delimiters - advance 512, ink
        // [128, 384] x [-512, 1792] (height 1.125 em, center
        // 0.3125 em above the baseline) so the scale-to-fit law
        // lands on whole twips at 12 pt.
        for c in ['(', ')'] {
            spec = spec.with_glyph(c, 512);
        }
        // T29 (m:nary): the integral and the sum - advance 1024,
        // ink [128, 896] x [-768, 2560] (height 1.625 em, center
        // 0.4375 em above the baseline).
        for c in ['\u{222b}', '\u{2211}'] {
            spec = spec.with_glyph(c, 1024);
        }
        spec = spec.with_ink('2', 128, 896, 0, 1792);
        for c in ['=', '+'] {
            spec = spec.with_ink(c, 256, 896, 384, 768);
        }
        spec = spec.with_ink('-', 128, 384, 512, 640);
        for c in ['(', ')'] {
            spec = spec.with_ink(c, 128, 384, -512, 1792);
        }
        for c in ['\u{222b}', '\u{2211}'] {
            spec = spec.with_ink(c, 128, 896, -768, 2560);
        }
        spec
    }
}

impl Default for FaceSpec {
    fn default() -> Self {
        Self::probe()
    }
}

/// A single-face TrueType file with every table the walk reads.
pub fn ttf(spec: &FaceSpec) -> Vec<u8> {
    let num_glyphs = 1 + spec.glyphs.len() as u16;
    // T27b: real outlines for the inked glyphs, blank otherwise
    // (with no inks the bytes stay the legacy empty-outline ones).
    let (lengths, glyf) = outline_tables(spec);
    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"OS/2", os2_table(spec)),
        (*b"cmap", cmap_table(&spec.glyphs)),
        (*b"glyf", glyf),
        (*b"head", head_table(spec.units_per_em)),
        (*b"hhea", hhea_table(spec, num_glyphs)),
        (*b"hmtx", hmtx_table(&spec.glyphs, &spec.inks)),
        (*b"loca", loca_table(&lengths)),
        (*b"maxp", maxp_table(num_glyphs)),
        (*b"name", name_table(spec)),
        (*b"post", post_table()),
    ];
    if !spec.kern_pairs.is_empty() {
        tables.push((*b"kern", kern_table(&spec.glyphs, &spec.kern_pairs)));
    }
    // The table directory must be sorted by tag.
    tables.sort_by_key(|table| table.0);
    assemble(&tables)
}

/// Writes the probe face into `dir` as `Probe.ttf` (the store scans
/// the directory for `.ttf` files).
pub fn write_probe_font(dir: &TempDir) {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
}

/// The hermetic store configuration: one extra directory (the
/// fixture dir), no system fonts, no bundle.
pub fn font_config(dir: &TempDir) -> FontStoreConfig {
    FontStoreConfig {
        extra_dirs: vec![dir.path().to_path_buf()],
        bundle_dir: None,
        include_system: false,
    }
}

/// Mapped characters sorted by codepoint, as (codepoint, glyph id,
/// advance): glyph ids are 1-based and ascend with the codepoint.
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

/// The glyph id `character` maps to in a fixture face (T16c): the
/// `mapped` convention exposed to the tests, so a suite can pin the
/// exact glyphs of a shaped marker ("1." and friends) without
/// reaching into the builder tables.
pub fn glyph_id(spec: &FaceSpec, character: char) -> Option<u16> {
    let mut codepoints: Vec<u32> = spec
        .glyphs
        .iter()
        .map(|(mapped, _)| u32::from(*mapped))
        .collect();
    codepoints.sort_unstable();
    codepoints.dedup();
    codepoints
        .iter()
        .position(|&code| code == u32::from(character))
        .map(|index| index as u16 + 1)
}

struct Buf(Vec<u8>);

impl Buf {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn u8(&mut self, value: u8) {
        self.0.push(value);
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
    b.u16(0); // mac style: regular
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

fn hmtx_table(glyphs: &[(char, u16)], inks: &[(char, i16, i16, i16, i16)]) -> Vec<u8> {
    let mut b = Buf::new();
    // Glyph 0 (.notdef): zero advance.
    b.u16(0);
    b.i16(0); // left side bearing
    for (code, _, units) in mapped(glyphs) {
        let character = char::from_u32(code).expect("mapped codepoint");
        // T27b: the lsb of an inked glyph is its ink x0; blank
        // glyphs keep the legacy zero.
        let lsb = inks
            .iter()
            .find(|(inked, ..)| *inked == character)
            .map(|&(_, x0, ..)| x0)
            .unwrap_or(0);
        b.u16(units);
        b.i16(lsb);
    }
    b.0
}

/// A legacy `kern` table (version 0, format 0) with the spec pairs
/// (T12e): one horizontal subtable, pairs sorted by (left, right)
/// glyph id as the format requires. Only written when the spec has
/// pairs, so the existing fixtures keep their exact bytes.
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

/// The per-glyph outline lengths and the glyf table bytes (T27b):
/// every inked glyph gets one rectangle contour - the header bbox
/// IS the ink box and the four on-curve corners are its edges, so
/// the header and the outline read the same ink - while blank
/// glyphs (and `.notdef`) stay empty. Each glyph is padded to an
/// even length: the short loca stores offsets divided by two. With
/// no inks at all the table is empty, the legacy bytes.
fn outline_tables(spec: &FaceSpec) -> (Vec<usize>, Vec<u8>) {
    let mut lengths = vec![0usize]; // .notdef
    let mut glyf = Buf::new();
    if spec.inks.is_empty() {
        // Blank glyphs: no outline, one zero length each (the
        // same-item push is the point here - size, not content).
        lengths.extend(std::iter::repeat_n(0, spec.glyphs.len()));
        return (lengths, glyf.0);
    }
    for (code, _, _) in mapped(&spec.glyphs) {
        let character = char::from_u32(code).expect("mapped codepoint");
        let Some(&(_, x0, x1, y0, y1)) = spec.inks.iter().find(|(inked, ..)| *inked == character)
        else {
            lengths.push(0);
            continue;
        };
        let start = glyf.0.len();
        // Simple glyph: one contour, no instructions.
        glyf.i16(1); // numberOfContours
        glyf.i16(x0); // xMin
        glyf.i16(y0); // yMin
        glyf.i16(x1); // xMax
        glyf.i16(y1); // yMax
        glyf.u16(3); // endPtsOfContours: the last point index
        glyf.u16(0); // instructionLength
        for _ in 0..4 {
            glyf.u8(0x0001); // on-curve, int16 deltas (one byte per point)
        }
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        // Simple-glyph points: the x deltas first, then the y deltas
        // (two separate arrays, each relative to the previous point).
        let mut prev = (0, 0);
        let deltas: Vec<(i16, i16)> = corners
            .iter()
            .map(|(x, y)| {
                let delta = (x - prev.0, y - prev.1);
                prev = (*x, *y);
                delta
            })
            .collect();
        for (dx, _) in &deltas {
            glyf.i16(*dx);
        }
        for (_, dy) in &deltas {
            glyf.i16(*dy);
        }
        let mut len = glyf.0.len() - start;
        if !len.is_multiple_of(2) {
            glyf.u16(0); // pad to even, part of the glyph's extent
            len += 1;
        }
        lengths.push(len);
    }
    (lengths, glyf.0)
}

/// Short loca format: `lengths.len() + 1` offsets (glyph starts
/// plus the final end), stored divided by two. All-zero lengths
/// give the legacy all-zero table.
fn loca_table(lengths: &[usize]) -> Vec<u8> {
    let mut b = Buf::new();
    let mut offset = 0usize;
    for len in lengths {
        b.u16((offset / 2) as u16);
        offset += len;
    }
    b.u16((offset / 2) as u16);
    b.0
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

/// A name table with the identity records the store reads: family
/// (1), subfamily (2), full name (4), PostScript name (6).
fn name_table(spec: &FaceSpec) -> Vec<u8> {
    let ps_name = spec.postscript_name.clone().unwrap_or_else(|| {
        format!(
            "{}-{}",
            spec.family.replace(' ', ""),
            spec.subfamily.replace(' ', "")
        )
    });
    let records: Vec<(u16, String)> = vec![
        (1, spec.family.clone()),
        (2, spec.subfamily.clone()),
        (4, format!("{} {}", spec.family, spec.subfamily)),
        (6, ps_name),
    ];

    let mut b = Buf::new();
    b.u16(0); // format
    b.u16(records.len() as u16);
    b.u16((6 + 12 * records.len()) as u16); // string offset
    let mut strings = Buf::new();
    for (id, value) in &records {
        let encoded: Vec<u8> = value
            .encode_utf16()
            .flat_map(|unit| unit.to_be_bytes())
            .collect();
        b.u16(3); // platform: Windows
        b.u16(1); // encoding: Unicode BMP
        b.u16(0x0409); // language: en-US
        b.u16(*id);
        b.u16(encoded.len() as u16);
        b.u16(strings.0.len() as u16);
        strings.bytes(&encoded);
    }
    b.bytes(&strings.0);
    b.0
}

/// The common 32-byte post header, version 3.0 (no glyph names):
/// underline position -100, thickness 50 (plausible, unused by the
/// plain fixtures).
fn post_table() -> Vec<u8> {
    let mut b = Buf::new();
    b.u32(0x0003_0000); // version 3.0
    b.u32(0); // italic angle: 0.0
    b.i16(-100); // underline position
    b.i16(50); // underline thickness
    b.u32(0); // is fixed pitch
    b.u32(0); // min mem type 42
    b.u32(0); // max mem type 42
    b.u32(0); // min mem type 1
    b.u32(0); // max mem type 1
    b.0
}

/// An OS/2 version 4 table with regular style and plausible metrics
/// (the values the store reads for style and vertical metrics).
fn os2_table(spec: &FaceSpec) -> Vec<u8> {
    let mut b = Buf::new();
    b.u16(4); // version 4
    b.i16(500); // average char width
    b.u16(400); // weight class: regular
    b.u16(5); // width class: normal
    b.u16(0); // embedding: installable
    for _ in 0..10 {
        b.i16(0); // subscript, superscript, strikeout
    }
    b.i16(0); // family class
    b.bytes(&[0; 10]); // panose
    for _ in 0..4 {
        b.u32(1); // unicode ranges: basic latin
    }
    // T23 fixture fix: the vendor id is 4 bytes (achVendID), not 16
    // - the long string shifted every later field by 12 bytes and
    // the win metrics landed on fsSelection/usFirstCharIndex (the
    // T14c vendor-id class). "MRP0" like the fonts-suite fixture.
    b.bytes(b"MRP0"); // vendor id
    // T27b: the italic face declares its style (fsSelection bit 0,
    // the production `is_italic` read); the regular face keeps the
    // plain bit, so the legacy fixtures stay byte-identical.
    // C5b: the BOLD face declares its style too (fsSelection bit 5,
    // the production `is_bold` read, plus weight 700) - the
    // conditional-run tests need a selectable bold face.
    let selection: u16 = if spec.subfamily.eq_ignore_ascii_case("italic") {
        1
    } else if spec.subfamily.eq_ignore_ascii_case("bold") {
        1 << 5
    } else {
        1 << 6
    };
    b.u16(selection); // selection: italic / bold / regular
    b.u16(0x20); // first char index
    b.u16(0x7E); // last char index
    b.i16(730); // typo ascender
    b.i16(-270); // typo descender
    b.i16(0); // typo line gap
    b.u16(850); // win ascent
    b.u16(250); // win descent
    b.u32(1); // code page ranges: latin 1
    b.u32(0);
    b.i16(500); // x height
    b.i16(700); // cap height
    b.u16(0); // default char
    b.u16(0x20); // break char: space
    b.u16(1); // max context
    b.u16(0); // lower point size
    b.u16(0); // upper point size
    b.u32(0); // unicode ranges 4-7
    b.u32(0);
    b.u32(0);
    b.u32(0);
    b.u32(0); // code page ranges 2
    b.u32(0);
    b.u32(0x0000_FFFF); // variation selectors and beyond: none read
    b.u32(0);
    b.u32(0);
    b.u32(0);
    b.u32(0);
    b.u32(0);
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

// ---------------------------------------------------------- PNG builder

/// The PNG color types of the fixture vocabulary: 2 is truecolor RGB
/// (the T19 embeddable case), 6 adds an alpha channel (the honest
/// rejection case). The other codes exist for completeness only.
const PNG_GRAYSCALE: u8 = 0;
const PNG_TRUECOLOR: u8 = 2;
const PNG_GRAYSCALE_ALPHA: u8 = 4;
const PNG_TRUECOLOR_ALPHA: u8 = 6;

/// Bytes per pixel of a PNG color type at 8-bit depth.
fn png_bytes_per_pixel(color_type: u8) -> usize {
    match color_type {
        PNG_TRUECOLOR => 3,
        PNG_GRAYSCALE_ALPHA | PNG_TRUECOLOR_ALPHA => 4,
        _ => 1, // grayscale (and the unused palette code)
    }
}

/// CRC-32 of a PNG chunk (reflected, poly 0xEDB88320).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Adler-32 of the raw image data (the zlib checksum).
fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// A zlib stream of stored (uncompressed) deflate blocks: no
/// compressor in play, so the IDAT bytes are fully determined by
/// the raw data - exactly what the passthrough assertions need.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01]; // CMF/FLG: deflate, no dict
    let chunks: Vec<&[u8]> = if data.is_empty() {
        vec![&[][..]]
    } else {
        data.chunks(65535).collect()
    };
    for (index, block) in chunks.iter().enumerate() {
        let last = index + 1 == chunks.len();
        out.push(u8::from(last)); // BFINAL + BTYPE 00 (stored)
        out.extend_from_slice(&(block.len() as u16).to_le_bytes());
        out.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// One PNG chunk: length, type, data, CRC.
fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&out[4..]).to_be_bytes());
    out
}

/// A minimal PNG: signature, IHDR (8-bit depth, no interlace, the
/// given color type), one IDAT (the stored-block zlib stream) and
/// IEND. `row` is the pixel data of one scanline, repeated for
/// every row, each prefixed with filter byte 0. The IDAT is a
/// single chunk, like the corpus media parts.
pub fn png(width: u32, height: u32, color_type: u8, row: &[u8]) -> Vec<u8> {
    let bpp = png_bytes_per_pixel(color_type);
    assert_eq!(
        row.len(),
        width as usize * bpp,
        "the row must carry exactly one pixel line"
    );
    let mut raw = Vec::with_capacity(height as usize * (1 + row.len()));
    for _ in 0..height {
        raw.push(0); // filter: none
        raw.extend_from_slice(row);
    }
    png_from_raw(width, height, color_type, &raw)
}

/// A palette PNG (DOCX-NEW causa 8, law L-PPAL): colortype 3, the
/// given bit depth (1/2/4/8), a PLTE of RGB entries, an optional
/// tRNS alpha table, and one scanline of palette indices per row
/// (MSB-first packing at sub-byte depths, filter 0).
pub fn palette_png(
    width: u32,
    height: u32,
    depth: u8,
    palette: &[(u8, u8, u8)],
    trns: Option<&[u8]>,
    indices: &[u8],
) -> Vec<u8> {
    let per_byte = 8 / depth as usize;
    let row_bytes = (width as usize).div_ceil(per_byte);
    let mut raw = Vec::with_capacity(height as usize * (1 + row_bytes));
    for y in 0..height as usize {
        raw.push(0); // filter: none
        raw.extend_from_slice(&indices[y * row_bytes..(y + 1) * row_bytes]);
    }
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(depth);
    ihdr.push(3); // color type: palette
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    let mut plte = Vec::with_capacity(palette.len() * 3);
    for (r, g, b) in palette {
        plte.extend_from_slice(&[*r, *g, *b]);
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"PLTE", &plte));
    if let Some(alpha) = trns {
        out.extend_from_slice(&png_chunk(b"tRNS", alpha));
    }
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib_stored(&raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// The chunk assembly shared by the PNG builders: signature, IHDR
/// (8-bit depth, the given color type and interlace flag), one IDAT
/// of the (already filtered) raw scanline stream, IEND.
fn png_from_raw_interlaced(
    width: u32,
    height: u32,
    color_type: u8,
    raw: &[u8],
    interlace: u8,
) -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(color_type);
    ihdr.push(0); // compression: deflate
    ihdr.push(0); // filter: adaptive
    ihdr.push(interlace);
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib_stored(raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// The non-interlaced assembly (T19/T28e): signature, IHDR (8-bit
/// depth, no interlace, the given color type), one IDAT of the
/// (already filtered) raw scanline stream, IEND.
fn png_from_raw(width: u32, height: u32, color_type: u8, raw: &[u8]) -> Vec<u8> {
    png_from_raw_interlaced(width, height, color_type, raw, 0)
}

/// The Paeth predictor of the PNG filters (the fixture side of the
/// T28e unfiltering: forward and reverse must agree byte for byte).
fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let pa = (p - i32::from(a)).abs();
    let pb = (p - i32::from(b)).abs();
    let pc = (p - i32::from(c)).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// A PNG whose scanlines carry the given per-row filters (T28e): the
/// clean `rows` (pixel bytes only, one entry per scanline) are
/// filtered FORWARD with each row's filter, so the production decode
/// must unfilter them back to the clean pixels. The exact inverse of
/// the decode, one fixture for all five filters.
pub fn png_filtered(
    width: u32,
    height: u32,
    color_type: u8,
    rows: &[Vec<u8>],
    filters: &[u8],
) -> Vec<u8> {
    let bpp = png_bytes_per_pixel(color_type);
    assert_eq!(rows.len(), height as usize, "one row per scanline");
    assert_eq!(filters.len(), height as usize, "one filter per scanline");
    let stride = width as usize * bpp;
    let mut raw = Vec::with_capacity(height as usize * (1 + stride));
    let mut prev = vec![0u8; stride];
    for (row, filter) in rows.iter().zip(filters) {
        assert_eq!(
            row.len(),
            stride,
            "the row must carry exactly one pixel line"
        );
        raw.push(*filter);
        for i in 0..stride {
            let a = if i >= bpp { row[i - bpp] } else { 0 };
            let b = prev[i];
            let c = if i >= bpp { prev[i - bpp] } else { 0 };
            let predicted = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => paeth_predictor(a, b, c),
                other => panic!("unknown PNG filter {other}"),
            };
            raw.push(row[i].wrapping_sub(predicted));
        }
        prev = row.clone();
    }
    png_from_raw(width, height, color_type, &raw)
}

/// A PNG whose IHDR claims `width` x `height` but whose IDAT is a
/// tiny stored stream (T28e anti-bomb law): the decode must reject
/// on the expected-size guard before any allocation.
pub fn lying_png(width: u32, height: u32, color_type: u8) -> Vec<u8> {
    png_from_raw(width, height, color_type, b"tiny")
}

/// The lying IHDR of `lying_png`, interlaced (T28x-b): the guard
/// must fire before any Adam7 pass is read.
pub fn lying_png_interlaced(width: u32, height: u32, color_type: u8) -> Vec<u8> {
    png_from_raw_interlaced(width, height, color_type, b"tiny", 1)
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

/// An interlaced (Adam7) PNG (T28x-b): the clean `rows` (pixel
/// bytes only, one entry per scanline) are re-ordered into the
/// seven passes; every row of pass `p` is forward-filtered with
/// `pass_filters[p]` (one uniform filter per pass). The exact
/// inverse of the production de-interlacing decode.
pub fn png_interlaced(
    width: u32,
    height: u32,
    color_type: u8,
    rows: &[Vec<u8>],
    pass_filters: &[u8; 7],
) -> Vec<u8> {
    let bpp = png_bytes_per_pixel(color_type);
    assert_eq!(rows.len(), height as usize, "one row per scanline");
    let w = width as usize;
    let h = height as usize;
    let mut raw = Vec::new();
    for (p, &(x0, y0, dx, dy)) in ADAM7.iter().enumerate() {
        let pw = if w > x0 { (w - x0).div_ceil(dx) } else { 0 };
        let ph = if h > y0 { (h - y0).div_ceil(dy) } else { 0 };
        if pw == 0 || ph == 0 {
            continue;
        }
        let stride = pw * bpp;
        let mut prev = vec![0u8; stride];
        for j in 0..ph {
            let y = y0 + j * dy;
            let clean: Vec<u8> = (0..pw)
                .flat_map(|i| {
                    let x = x0 + i * dx;
                    rows[y][x * bpp..x * bpp + bpp].to_vec()
                })
                .collect();
            let filter = pass_filters[p];
            raw.push(filter);
            for i in 0..stride {
                let a = if i >= bpp { clean[i - bpp] } else { 0 };
                let b = prev[i];
                let c = if i >= bpp { prev[i - bpp] } else { 0 };
                let predicted = match filter {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    4 => paeth_predictor(a, b, c),
                    other => panic!("unknown PNG filter {other}"),
                };
                raw.push(clean[i].wrapping_sub(predicted));
            }
            prev = clean;
        }
    }
    png_from_raw_interlaced(width, height, color_type, &raw, 1)
}

/// A PNG of one flat color: every pixel byte is `byte`.
pub fn flat_png(width: u32, height: u32, color_type: u8, byte: u8) -> Vec<u8> {
    let row = vec![byte; width as usize * png_bytes_per_pixel(color_type)];
    png(width, height, color_type, &row)
}

// ------------------------------------- sub-byte interlaced builders
// (law PNG-ADAM7-CT0/CT3, lot 23 of the DOCX-NEW campaign)

/// The IHDR bytes of a PNG of the given facts (the depth-aware
/// assembly the sub-byte builders need; the 8-bit builders above
/// keep their own inline copies).
fn png_ihdr(width: u32, height: u32, depth: u8, color_type: u8, interlace: u8) -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(depth);
    ihdr.push(color_type);
    ihdr.push(0); // compression: deflate
    ihdr.push(0); // filter: adaptive
    ihdr.push(interlace);
    ihdr
}

/// The MSB-first packing of `depth`-bit samples into bytes (the
/// fixture side of the sub-byte channels, the mirror of the
/// production unpack): 1/2/4-bit samples fill a byte from the top.
fn pack_samples(samples: &[u8], depth: u8) -> Vec<u8> {
    let per_byte = 8 / depth as usize;
    let mut out = vec![0u8; samples.len().div_ceil(per_byte)];
    for (i, &sample) in samples.iter().enumerate() {
        let shift = 8 - depth as usize * ((i % per_byte) + 1);
        out[i / per_byte] |= sample << shift;
    }
    out
}

/// The Adam7 re-ordering + forward filtering of a sub-byte sample
/// grid (law PNG-ADAM7-CT0/CT3): `sample(x, y)` is the raw
/// `depth`-bit sample of the full-resolution pixel; every row of
/// pass `p` is forward-filtered with `pass_filters[p]` at bpp = 1
/// (the filter unit of a sub-byte channel is one byte, RFC 2083
/// §5). The exact inverse of the production de-interlacing decode.
fn interlaced_packed_raw(
    width: usize,
    height: usize,
    depth: u8,
    sample: &dyn Fn(usize, usize) -> u8,
    pass_filters: &[u8; 7],
) -> Vec<u8> {
    let mut raw = Vec::new();
    for (p, &(x0, y0, dx, dy)) in ADAM7.iter().enumerate() {
        let pw = if width > x0 {
            (width - x0).div_ceil(dx)
        } else {
            0
        };
        let ph = if height > y0 {
            (height - y0).div_ceil(dy)
        } else {
            0
        };
        if pw == 0 || ph == 0 {
            continue;
        }
        let stride = (pw * depth as usize).div_ceil(8);
        let mut prev = vec![0u8; stride];
        for j in 0..ph {
            let y = y0 + j * dy;
            let samples: Vec<u8> = (0..pw).map(|i| sample(x0 + i * dx, y)).collect();
            let clean = pack_samples(&samples, depth);
            let filter = pass_filters[p];
            raw.push(filter);
            for i in 0..stride {
                let a = if i >= 1 { clean[i - 1] } else { 0 };
                let b = prev[i];
                let c = if i >= 1 { prev[i - 1] } else { 0 };
                let predicted = match filter {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    4 => paeth_predictor(a, b, c),
                    other => panic!("unknown PNG filter {other}"),
                };
                raw.push(clean[i].wrapping_sub(predicted));
            }
            prev = clean;
        }
    }
    raw
}

/// An interlaced (Adam7) palette PNG (law PNG-ADAM7-CT0/CT3): the
/// colortype-3 form at any depth 1/2/4/8 - a PLTE of RGB entries, an
/// optional tRNS alpha table, and the full-resolution index grid
/// (one raw index per pixel) re-ordered into the seven passes.
pub fn palette_png_interlaced(
    width: u32,
    height: u32,
    depth: u8,
    palette: &[(u8, u8, u8)],
    trns: Option<&[u8]>,
    indices: &[u8],
    pass_filters: &[u8; 7],
) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    assert_eq!(indices.len(), w * h, "one raw index per pixel");
    let raw = interlaced_packed_raw(w, h, depth, &|x, y| indices[y * w + x], pass_filters);
    let mut plte = Vec::with_capacity(palette.len() * 3);
    for (r, g, b) in palette {
        plte.extend_from_slice(&[*r, *g, *b]);
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&png_chunk(b"IHDR", &png_ihdr(width, height, depth, 3, 1)));
    out.extend_from_slice(&png_chunk(b"PLTE", &plte));
    if let Some(alpha) = trns {
        out.extend_from_slice(&png_chunk(b"tRNS", alpha));
    }
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib_stored(&raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// An interlaced (Adam7) grayscale PNG (law PNG-ADAM7-CT0/CT3): the
/// colortype-0 form at any depth 1/2/4/8, the raw sample grid (one
/// sub-byte sample per pixel) re-ordered into the seven passes.
pub fn gray_png_interlaced(
    width: u32,
    height: u32,
    depth: u8,
    samples: &[u8],
    pass_filters: &[u8; 7],
) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    assert_eq!(samples.len(), w * h, "one raw sample per pixel");
    let raw = interlaced_packed_raw(w, h, depth, &|x, y| samples[y * w + x], pass_filters);
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&png_chunk(b"IHDR", &png_ihdr(width, height, depth, 0, 1)));
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib_stored(&raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// A flat (non-interlaced) grayscale PNG (law PNG-ADAM7-CT0/CT3, the
/// natural completion): the colortype-0 form at any depth 1/2/4/8,
/// filter-0 rows of MSB-first packed samples.
pub fn gray_png(width: u32, height: u32, depth: u8, samples: &[u8]) -> Vec<u8> {
    let w = width as usize;
    assert_eq!(
        samples.len(),
        w * height as usize,
        "one raw sample per pixel"
    );
    let mut raw = Vec::with_capacity(height as usize * (1 + w.div_ceil(8 / depth as usize)));
    for y in 0..height as usize {
        raw.push(0); // filter: none
        raw.extend_from_slice(&pack_samples(&samples[y * w..(y + 1) * w], depth));
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&png_chunk(b"IHDR", &png_ihdr(width, height, depth, 0, 0)));
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib_stored(&raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// The lying IHDR of `lying_png_interlaced`, palette flavor (law
/// PNG-ADAM7-CT0/CT3): the colortype-3 decode needs a PLTE - without
/// one the channel rejects on the missing palette before the size
/// guard can fire.
pub fn lying_palette_png_interlaced(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&png_chunk(b"IHDR", &png_ihdr(width, height, 8, 3, 1)));
    out.extend_from_slice(&png_chunk(b"PLTE", &[1, 2, 3, 4, 5, 6]));
    out.extend_from_slice(&png_chunk(b"IDAT", b"tiny"));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// The IDAT payload of a PNG: the bytes the T19 passthrough law
/// copies verbatim into the XObject stream. The fixture PNGs carry
/// one IDAT, so the first is the payload.
pub fn png_idat(png: &[u8]) -> Vec<u8> {
    let at = png
        .windows(4)
        .position(|window| window == b"IDAT")
        .expect("the fixture carries an IDAT chunk");
    let len = u32::from_be_bytes(png[at - 4..at].try_into().unwrap()) as usize;
    png[at + 4..at + 4 + len].to_vec()
}

// ------------------------------------------------------------ docx builder

pub const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// The OMML namespace (T27a): math fixtures write `m:` elements in
/// the extra body, so the document root declares it.
pub const M_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;

const PACKAGE_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

/// One fixture document: a page size in twips, one run per
/// paragraph (probe font, 11 pt) and optional raw body XML (e.g. a
/// `w:tbl` for the fallback decision tests).
pub struct DocxSpec {
    /// (width, height) of the page in twips.
    pub page: (i32, i32),
    /// Text of each paragraph.
    pub paragraphs: Vec<String>,
    /// Raw WordprocessingML injected into the body before the
    /// sectPr.
    pub extra_body: String,
    /// Optional `word/styles.xml` part (T12e: style-declared
    /// tracking/kern through the whole engine pipeline). When
    /// present the part is declared in [Content_Types].xml and
    /// found by `docx-styles` through the canonical-path fallback.
    pub styles_xml: Option<String>,
    /// Optional `word/numbering.xml` part (T16c: defined numIds with
    /// markers and counters through the whole engine pipeline).
    /// Same canonical-path fallback as the styles part.
    pub numbering_xml: Option<String>,
    /// Media parts of the package (T19): (canonical part name, file
    /// bytes), e.g. `("word/media/image1.png", png_bytes)`. Each
    /// entry gains an image relationship `rIdMedia<n>` from the
    /// document part and a content-type default derived from its
    /// extension; while any media is present the document root also
    /// declares the drawing namespaces, so raw body XML can carry
    /// `w:drawing` fragments bare.
    pub media: Vec<(String, Vec<u8>)>,
    /// Full trailing `w:sectPr` XML (T20a): `None` keeps the default
    /// (the page size, margins 720, header/footer anchors at 360). A
    /// custom sectPr carries its own references (e.g.
    /// `<w:headerReference w:type="default" r:id="rIdH1"/>`) and its
    /// own full `w:pgSz`/`w:pgMar`.
    pub sectpr: Option<String>,
    /// Header/footer parts of the package (T20a): (canonical part
    /// name, XML). `with_header`/`with_footer` fill this plus the
    /// matching relationship; a part written here by hand needs its
    /// own relationship entry to be referenced.
    pub hf_parts: Vec<(String, String)>,
    /// Optional `word/footnotes.xml` part (T21b): the note entries
    /// of the fixture, wired with its relationship from the document
    /// part (the notes parts hang off the document, T21a).
    pub footnotes_xml: Option<String>,
    /// Optional `word/endnotes.xml` part (T21b): the endnote twin of
    /// [`footnotes_xml`](Self::footnotes_xml).
    pub endnotes_xml: Option<String>,
    /// Optional `word/settings.xml` part (T28d): the document
    /// settings, wired with their relationship from the document
    /// part - the `w:evenAndOddHeaders` switch of the variant laws.
    pub settings_xml: Option<String>,
    /// Optional `word/theme/theme1.xml` part (DOCX-NEW causa 1,
    /// L-DEF): the theme font scheme, found through the canonical
    /// path (no relationship needed - `Package::theme_part`).
    pub theme_xml: Option<String>,
    /// Optional `word/fontTable.xml` part (G3 L-FONTTABLE (b)):
    /// the font voices of the fixture, found through the canonical
    /// path (the theme precedent, no relationship needed).
    pub font_table_xml: Option<String>,
    /// Header relationship targets, relative to `word/`: the n-th
    /// entry becomes `rIdH<n>` of the document part (T20a).
    pub header_refs: Vec<String>,
    /// Footer relationship targets, relative to `word/`: the n-th
    /// entry becomes `rIdF<n>` of the document part (T20a).
    pub footer_refs: Vec<String>,
    /// Extra relationship parts (T20a): (the part the relationships
    /// belong to, full rels XML), written to
    /// `word/_rels/<name>.rels` - the per-part rels of a header
    /// carrying an image, for instance.
    pub part_rels: Vec<(String, String)>,
    /// Embedded DOCX fonts (N2-2, law L-EMB1/L-EMB2): (declared
    /// family, GUID of the fontKey, the plain TTF bytes). The
    /// builder obfuscates the bytes into `word/fonts/fontN.odttf`
    /// and wires `word/fontTable.xml` with its relationships.
    pub embedded_fonts: Vec<(String, String, Vec<u8>)>,
}

impl DocxSpec {
    /// A one-page-capable A4 document with the given paragraphs.
    pub fn a4(paragraphs: &[&str]) -> Self {
        Self {
            page: (11906, 16838),
            paragraphs: paragraphs.iter().map(|text| (*text).to_string()).collect(),
            extra_body: String::new(),
            styles_xml: None,
            numbering_xml: None,
            media: Vec::new(),
            sectpr: None,
            hf_parts: Vec::new(),
            footnotes_xml: None,
            endnotes_xml: None,
            settings_xml: None,
            theme_xml: None,
            font_table_xml: None,
            header_refs: Vec::new(),
            footer_refs: Vec::new(),
            part_rels: Vec::new(),
            embedded_fonts: Vec::new(),
        }
    }

    /// Adds an embedded DOCX font (N2-2): the declared family, the
    /// GUID of the `w:fontKey` and the plain TTF bytes - the builder
    /// obfuscates them (L-EMB1) and wires the `word/fontTable.xml`
    /// part with its relationships (L-EMB2).
    pub fn with_embedded_font(mut self, family: &str, guid: &str, ttf_bytes: Vec<u8>) -> Self {
        self.embedded_fonts
            .push((family.to_string(), guid.to_string(), ttf_bytes));
        self
    }

    /// Adds raw body XML (unsupported-feature probes).
    pub fn with_extra_body(mut self, extra: &str) -> Self {
        self.extra_body = extra.to_string();
        self
    }

    /// A column of `width - 1440` tw at 720 from the left, on a sheet
    /// 100 tw wider than `width`: the small round widths of the
    /// fixtures sit next to real paper sides (5000 tw is 88 mm) and
    /// would snap to them (law L-PAPERSIDE).
    #[allow(dead_code)]
    pub fn with_narrow_page(self, width: i32) -> Self {
        self.with_sectpr(&format!(
            concat!(
                r#"<w:sectPr><w:pgSz w:w="{}" w:h="16838"/>"#,
                r#"<w:pgMar w:top="720" w:right="820" w:bottom="720" w:left="720""#,
                r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
            ),
            width + 100
        ))
    }

    /// Replaces the trailing sectPr (T20a): the full
    /// `<w:sectPr>...</w:sectPr>` XML, references included.
    pub fn with_sectpr(mut self, sectpr: &str) -> Self {
        self.sectpr = Some(sectpr.to_string());
        self
    }

    /// Adds a header part `word/header<n>.xml` with the given XML
    /// and its relationship `rIdH<n>` (target `header<n>.xml`,
    /// relative to `word/`), referenced from the sectPr as
    /// `<w:headerReference w:type="default" r:id="rIdH1"/>`.
    pub fn with_header(mut self, xml: &str) -> Self {
        let n = self.header_refs.len() + 1;
        self.hf_parts
            .push((format!("word/header{n}.xml"), xml.to_string()));
        self.header_refs.push(format!("header{n}.xml"));
        self
    }

    /// Adds a footer part `word/footer<n>.xml` with the given XML
    /// and its relationship `rIdF<n>`.
    pub fn with_footer(mut self, xml: &str) -> Self {
        let n = self.footer_refs.len() + 1;
        self.hf_parts
            .push((format!("word/footer{n}.xml"), xml.to_string()));
        self.footer_refs.push(format!("footer{n}.xml"));
        self
    }

    /// Adds a `word/footnotes.xml` part (T21b): the part joins the
    /// package with its relationship from the document part, so the
    /// parser discovers it (`RelKind::Footnotes`, T21a).
    pub fn with_footnotes(mut self, xml: &str) -> Self {
        self.footnotes_xml = Some(xml.to_string());
        self
    }

    /// Adds a `word/endnotes.xml` part (T21b).
    pub fn with_endnotes(mut self, xml: &str) -> Self {
        self.endnotes_xml = Some(xml.to_string());
        self
    }

    /// Adds a `word/settings.xml` part (T28d): the document settings
    /// (the `w:evenAndOddHeaders` switch of the even/odd variants).
    pub fn with_settings(mut self, xml: &str) -> Self {
        self.settings_xml = Some(xml.to_string());
        self
    }

    /// Settings with the default tab stop Word writes, half an inch (law
    /// L-TABSTEP, R-20: without the part the step is 709).
    #[allow(dead_code)]
    pub fn with_half_inch_tabs(self) -> Self {
        self.with_settings(&format!(
            r#"<w:settings xmlns:w="{W_NS}"><w:defaultTabStop w:val="720"/></w:settings>"#
        ))
    }

    /// Adds a `word/styles.xml` part (T12e).
    pub fn with_styles(mut self, styles: &str) -> Self {
        self.styles_xml = Some(styles.to_string());
        self
    }

    /// Adds a `word/theme/theme1.xml` part (DOCX-NEW causa 1, L-DEF):
    /// found through the canonical path, no relationship needed.
    pub fn with_theme(mut self, xml: &str) -> Self {
        self.theme_xml = Some(xml.to_string());
        self
    }

    /// Adds a `word/fontTable.xml` part (G3 L-FONTTABLE (b)): the
    /// font voices, found through the canonical path.
    pub fn with_font_table(mut self, xml: &str) -> Self {
        self.font_table_xml = Some(xml.to_string());
        self
    }

    /// Adds a `word/numbering.xml` part (T16c).
    pub fn with_numbering(mut self, numbering: &str) -> Self {
        self.numbering_xml = Some(numbering.to_string());
        self
    }

    /// Adds a media part (T19): `part` is the canonical name inside
    /// the package (e.g. `word/media/image1.png`), reachable from
    /// the raw body XML through the `rIdMedia<n>` relationships.
    pub fn with_media(mut self, part: &str, bytes: Vec<u8>) -> Self {
        self.media.push((part.to_string(), bytes));
        self
    }
}

/// The drawing namespaces of the document root when media is
/// present (the relationship namespace plus the `w:drawing`
/// vocabulary of the T19 fixtures).
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WP_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PIC_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
const MC_NS: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const WPS_NS: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
const V_NS: &str = "urn:schemas-microsoft-com:vml";
const IMAGE_REL_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const HEADER_REL_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header";
const FOOTER_REL_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer";
const FOOTNOTES_REL_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";
const ENDNOTES_REL_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes";
const SETTINGS_REL_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings";

/// The relationships of the document part when it carries any media,
/// header/footer or notes reference: one image relationship per media
/// part (`rIdMedia<n>`), one per header target (`rIdH<n>`), one per
/// footer target (`rIdF<n>`), one for the footnotes part and one for
/// the endnotes part, all in declaration order (the targets are
/// relative to `word/`, like Word writes them).
fn document_rels(spec: &DocxSpec) -> Option<String> {
    if spec.media.is_empty()
        && spec.header_refs.is_empty()
        && spec.footer_refs.is_empty()
        && spec.footnotes_xml.is_none()
        && spec.endnotes_xml.is_none()
        && spec.settings_xml.is_none()
    {
        return None;
    }
    let mut rels = String::new();
    for (index, (part, _)) in spec.media.iter().enumerate() {
        let target = part.strip_prefix("word/").unwrap_or(part.as_str());
        rels.push_str(&format!(
            r#"<Relationship Id="rIdMedia{}" Type="{IMAGE_REL_TYPE}" Target="{target}"/>"#,
            index + 1
        ));
    }
    for (index, target) in spec.header_refs.iter().enumerate() {
        rels.push_str(&format!(
            r#"<Relationship Id="rIdH{}" Type="{HEADER_REL_TYPE}" Target="{target}"/>"#,
            index + 1
        ));
    }
    for (index, target) in spec.footer_refs.iter().enumerate() {
        rels.push_str(&format!(
            r#"<Relationship Id="rIdF{}" Type="{FOOTER_REL_TYPE}" Target="{target}"/>"#,
            index + 1
        ));
    }
    if spec.footnotes_xml.is_some() {
        rels.push_str(&format!(
            r#"<Relationship Id="rIdFn" Type="{FOOTNOTES_REL_TYPE}" Target="footnotes.xml"/>"#
        ));
    }
    if spec.endnotes_xml.is_some() {
        rels.push_str(&format!(
            r#"<Relationship Id="rIdEn" Type="{ENDNOTES_REL_TYPE}" Target="endnotes.xml"/>"#
        ));
    }
    if spec.settings_xml.is_some() {
        rels.push_str(&format!(
            r#"<Relationship Id="rIdSettings" Type="{SETTINGS_REL_TYPE}" Target="settings.xml"/>"#
        ));
    }
    Some(format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"{}</Relationships>"#,
        ),
        rels
    ))
}

/// The docx ZIP bytes of `spec`.
pub fn docx_bytes(spec: &DocxSpec) -> Vec<u8> {
    // The `r:` namespace is needed as soon as the document carries
    // references (media embeds or header/footer references); the
    // drawing namespaces only with media.
    let needs_r =
        !spec.media.is_empty() || !spec.header_refs.is_empty() || !spec.footer_refs.is_empty();
    // T27a: the math namespace is always declared - the math fixtures
    // write `m:` elements in the extra body. N2-5: the markup-
    // compatibility and wps namespaces too - the wps shape fixtures
    // write `mc:`/`wps:` elements bare.
    let math_ns = format!(r#" xmlns:m="{M_NS}""#);
    let wps_ns = format!(r#" xmlns:mc="{MC_NS}" xmlns:wps="{WPS_NS}" xmlns:v="{V_NS}""#);
    // The anchored-shape fixtures (wps) need the drawing namespaces on
    // the root and the `Ignorable` marker the minimal reference carries;
    // only a body that carries `wps:` pulls them in (additive: the other
    // fixtures keep their root byte for byte).
    let wps_drawing = if spec.extra_body.contains("wps:") {
        format!(r#" xmlns:wp="{WP_NS}" xmlns:a="{A_NS}" mc:Ignorable="wps""#)
    } else {
        String::new()
    };
    let namespaces = if spec.media.is_empty() {
        if needs_r {
            format!(r#"xmlns:w="{W_NS}" xmlns:r="{R_NS}"{math_ns}{wps_ns}{wps_drawing}"#)
        } else {
            format!(r#"xmlns:w="{W_NS}"{math_ns}{wps_ns}{wps_drawing}"#)
        }
    } else {
        format!(
            concat!(
                r#"xmlns:w="{}" xmlns:r="{}" xmlns:wp="{}""#,
                r#" xmlns:a="{}" xmlns:pic="{}""#,
            ),
            W_NS, R_NS, WP_NS, A_NS, PIC_NS
        ) + &math_ns
            + &wps_ns
    };
    let mut body = String::new();
    for text in &spec.paragraphs {
        body.push_str(&format!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="{PROBE_FAMILY}" w:hAnsi="{PROBE_FAMILY}"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
        ));
    }
    body.push_str(&spec.extra_body);
    // T20a fixture plumbing (completed at GREEN, documented): the
    // `with_header`/`with_footer` parts wire their default
    // references into the trailing sectPr - the single-section
    // fixtures get a referenced part for free. The multi-section
    // fixtures write their own references in the body XML (the
    // inheritance shapes), so injection steps aside when the body
    // already carries a reference of that kind; a custom sectPr
    // that names one directly (e.g. the `w:type="first"` probe)
    // keeps its own wiring too.
    let inject_headers =
        !spec.header_refs.is_empty() && !spec.extra_body.contains("headerReference");
    let inject_footers =
        !spec.footer_refs.is_empty() && !spec.extra_body.contains("footerReference");
    let header_refs_xml: String = (0..spec.header_refs.len())
        .map(|index| {
            format!(
                r#"<w:headerReference w:type="default" r:id="rIdH{}"/>"#,
                index + 1
            )
        })
        .collect();
    let footer_refs_xml: String = (0..spec.footer_refs.len())
        .map(|index| {
            format!(
                r#"<w:footerReference w:type="default" r:id="rIdF{}"/>"#,
                index + 1
            )
        })
        .collect();
    let sectpr = match &spec.sectpr {
        Some(custom) => {
            let mut sectpr = custom.clone();
            if inject_headers && !sectpr.contains("headerReference") {
                sectpr = sectpr.replacen("<w:sectPr>", &format!("<w:sectPr>{header_refs_xml}"), 1);
            }
            if inject_footers && !sectpr.contains("footerReference") {
                sectpr = sectpr.replacen("<w:sectPr>", &format!("<w:sectPr>{footer_refs_xml}"), 1);
            }
            sectpr
        }
        None => format!(
            concat!(
                r#"<w:sectPr>{}{}<w:pgSz w:w="{}" w:h="{}"/>"#,
                r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
                r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
            ),
            if inject_headers {
                header_refs_xml.as_str()
            } else {
                ""
            },
            if inject_footers {
                footer_refs_xml.as_str()
            } else {
                ""
            },
            spec.page.0,
            spec.page.1
        ),
    };
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document {namespaces}><w:body>{body}{sectpr}</w:body></w:document>"#
    );

    let mut types_xml = CONTENT_TYPES.to_string();
    if spec.styles_xml.is_some() {
        types_xml = types_xml.replace(
            "</Types>",
            r#"<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#,
        );
    }
    if spec.numbering_xml.is_some() {
        types_xml = types_xml.replace(
            "</Types>",
            r#"<Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#,
        );
    }
    if spec.footnotes_xml.is_some() {
        types_xml = types_xml.replace(
            "</Types>",
            r#"<Override PartName="/word/footnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml"/></Types>"#,
        );
    }
    if spec.endnotes_xml.is_some() {
        types_xml = types_xml.replace(
            "</Types>",
            r#"<Override PartName="/word/endnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml"/></Types>"#,
        );
    }
    if spec.settings_xml.is_some() {
        types_xml = types_xml.replace(
            "</Types>",
            r#"<Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/></Types>"#,
        );
    }
    if spec.theme_xml.is_some() {
        types_xml = types_xml.replace(
            "</Types>",
            r#"<Override PartName="/word/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/></Types>"#,
        );
    }
    if spec.font_table_xml.is_some() {
        types_xml = types_xml.replace(
            "</Types>",
            r#"<Override PartName="/word/fontTable.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml"/></Types>"#,
        );
    }
    // One content-type default per distinct media extension.
    for (part, _) in &spec.media {
        let extension = part.rsplit('.').next().unwrap_or("bin");
        let default =
            format!(r#"<Default Extension="{extension}" ContentType="image/{extension}"/>"#);
        if !types_xml.contains(&default) {
            types_xml = types_xml.replace("</Types>", &format!("{default}</Types>"));
        }
    }
    // N2-2 (laws L-EMB1/L-EMB2): the embedded DOCX fonts - the
    // obfuscated parts, the fontTable declaration and its
    // relationships, the content types.
    if !spec.embedded_fonts.is_empty() {
        types_xml = types_xml.replace(
            "</Types>",
            concat!(
                r#"<Override PartName="/word/fontTable.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml"/>"#,
                r#"<Default Extension="odttf" ContentType="application/vnd.openxmlformats-officedocument.obfuscatedFont"/>"#,
                "</Types>",
            ),
        );
    }
    let rels = document_rels(spec);
    // N2-2 (laws L-EMB1/L-EMB2): the embedded font parts - the
    // obfuscated odttf twins of the plain TTF bytes, the fontTable
    // declaration with its relationships (owned buffers; the
    // entries vec borrows).
    let mut embedded_entries: Vec<(String, Vec<u8>)> = Vec::new();
    if !spec.embedded_fonts.is_empty() {
        let mut table = format!(
            concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                r#"<w:fonts xmlns:w="{}">"#,
            ),
            W_NS
        );
        let mut table_rels = format!(
            concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                r#"<Relationships xmlns="{}">"#,
            ),
            "http://schemas.openxmlformats.org/package/2006/relationships"
        );
        for (n, (family, guid, ttf_bytes)) in spec.embedded_fonts.iter().enumerate() {
            let rid = format!("rIdE{}", n + 1);
            table.push_str(&format!(
                r#"<w:font w:name="{family}"><w:embedRegular r:id="{rid}" w:fontKey="{{{guid}}}"/></w:font>"#
            ));
            table_rels.push_str(&format!(
                r#"<Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/font" Target="fonts/font{}.odttf"/>"#,
                n + 1
            ));
            embedded_entries.push((
                format!("word/fonts/font{}.odttf", n + 1),
                obfuscate_odttf(ttf_bytes, guid),
            ));
        }
        table.push_str("</w:fonts>");
        table_rels.push_str("</Relationships>");
        embedded_entries.push(("word/fontTable.xml".to_string(), table.into_bytes()));
        embedded_entries.push((
            "word/_rels/fontTable.xml.rels".to_string(),
            table_rels.into_bytes(),
        ));
    }
    // The per-part rels of the T20a fixtures: `word/_rels/<name>.rels`.
    let part_rels_files: Vec<(String, &String)> = spec
        .part_rels
        .iter()
        .map(|(part, rels_xml)| {
            let stem = part.strip_prefix("word/").unwrap_or(part.as_str());
            (format!("word/_rels/{stem}.rels"), rels_xml)
        })
        .collect();
    let entries: Vec<(&str, &[u8])> = {
        let mut entries: Vec<(&str, &[u8])> = vec![
            ("[Content_Types].xml", types_xml.as_bytes()),
            ("_rels/.rels", PACKAGE_RELS.as_bytes()),
            ("word/document.xml", document.as_bytes()),
        ];
        if let Some(styles) = &spec.styles_xml {
            entries.push(("word/styles.xml", styles.as_bytes()));
        }
        if let Some(numbering) = &spec.numbering_xml {
            entries.push(("word/numbering.xml", numbering.as_bytes()));
        }
        if let Some(rels) = &rels {
            entries.push(("word/_rels/document.xml.rels", rels.as_bytes()));
        }
        for (part, xml) in &spec.hf_parts {
            entries.push((part.as_str(), xml.as_bytes()));
        }
        if let Some(footnotes) = &spec.footnotes_xml {
            entries.push(("word/footnotes.xml", footnotes.as_bytes()));
        }
        if let Some(endnotes) = &spec.endnotes_xml {
            entries.push(("word/endnotes.xml", endnotes.as_bytes()));
        }
        if let Some(settings) = &spec.settings_xml {
            entries.push(("word/settings.xml", settings.as_bytes()));
        }
        if let Some(theme) = &spec.theme_xml {
            entries.push(("word/theme/theme1.xml", theme.as_bytes()));
        }
        if let Some(table) = &spec.font_table_xml {
            assert!(
                spec.embedded_fonts.is_empty(),
                "a fixture cannot mix a hand-written fontTable with embedded fonts"
            );
            entries.push(("word/fontTable.xml", table.as_bytes()));
        }
        for (file, rels_xml) in &part_rels_files {
            entries.push((file.as_str(), rels_xml.as_bytes()));
        }
        for (part, bytes) in &spec.media {
            entries.push((part.as_str(), bytes.as_slice()));
        }
        for (part, bytes) in &embedded_entries {
            entries.push((part.as_str(), bytes.as_slice()));
        }
        entries
    };
    zip_bytes(&entries)
}

/// The L-EMB1 obfuscation writer (the fixture twin of the
/// de-obfuscation the engine performs): XOR the first 32 bytes with
/// the reversed GUID key.
pub fn obfuscate_odttf(font: &[u8], guid: &str) -> Vec<u8> {
    let hex: Vec<u8> = guid.bytes().filter(|b| b.is_ascii_hexdigit()).collect();
    let mut key: Vec<u8> = Vec::with_capacity(16);
    for pair in hex.chunks(2) {
        let hi = (pair[0] as char).to_digit(16).expect("hex digit");
        let lo = (pair[1] as char).to_digit(16).expect("hex digit");
        key.push(((hi << 4) | lo) as u8);
    }
    key.reverse();
    let mut out = font.to_vec();
    for (i, byte) in out.iter_mut().take(32).enumerate() {
        *byte ^= key[i % 16];
    }
    out
}

/// A minimal one-cell table, for the `Feature::Table` probes (no
/// declared grid: out of the measured vocabulary).
pub const TABLE_BODY: &str = r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#;

/// A table inside the measured vocabulary (T17a): style reference,
/// auto width, fixed layout, inert `tblLook`, a declared two-column
/// grid and one dxa cell. The parser builds it; the walk composes
/// its cells (T17c) but cannot render it until T17e. The cell run
/// carries an explicit probe `rPr` - the fixture package has no
/// styles part, so a bare run would resolve no font family (the
/// T17c exposure: before, the walk skipped cell runs entirely).
pub const GRID_TABLE_BODY: &str = r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid><w:gridCol w:w="4675"/><w:gridCol w:w="4675"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/></w:tcPr><w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr><w:t>cella</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write as _;
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        writer.start_file(*name, options).expect("start_file");
        writer.write_all(data).expect("write entry");
    }
    writer.finish().expect("finish zip").into_inner()
}

// ------------------------------------------------------------- fixtures

/// Writes a docx fixture with the given paragraphs and returns its
/// path.
pub fn write_docx(dir: &TempDir, name: &str, paragraphs: &[&str]) -> PathBuf {
    dir.write(name, &docx_bytes(&DocxSpec::a4(paragraphs)))
}

/// Writes a docx fixture with extra raw body XML (unsupported
/// features) and returns its path.
pub fn write_docx_with_body(dir: &TempDir, name: &str, extra_body: &str) -> PathBuf {
    let spec = DocxSpec::a4(&["Body text"]).with_extra_body(extra_body);
    dir.write(name, &docx_bytes(&spec))
}
