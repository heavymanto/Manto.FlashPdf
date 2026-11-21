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

//! Test support for the `fonts` L1 suite (I-04 Q4, ratified 9 Nov 2026):
//! minimal, structurally valid TrueType fonts generated in memory — no
//! binary assets in the repo, no dependency on the machine's fonts —
//! plus a temp-dir guard so no side effect survives a test.
//!
//! The builder writes the tables `FontStore` reads (name for family
//! identity, OS/2 + head for style, hhea/OS/2 for metrics) with the
//! fields the tests need to steer. Table checksums are zero: the parser
//! used by the crate does not verify them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

// ------------------------------------------------------------------ temp dir

static DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

/// A unique directory under the system temp dir, removed on drop.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let n = DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "mantoconvert-fonts-{tag}-{}-{n}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `bytes` to `name` inside the directory.
    pub fn write(&self, name: &str, bytes: &[u8]) {
        fs::write(self.0.join(name), bytes).expect("write fixture file");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ------------------------------------------------------------- font builder

/// Specification of one minimal TrueType face.
#[derive(Clone)]
pub struct FontSpec {
    pub family: String,
    pub subfamily: String,
    pub bold: bool,
    pub italic: bool,
    pub units_per_em: u16,
    /// hhea: ascender, descender, line gap.
    pub hhea: (i16, i16, i16),
    /// OS/2 typo: ascender, descender, line gap.
    pub typo: (i16, i16, i16),
    /// OS/2 win: ascent, descent.
    pub win: (u16, u16),
    pub cap_height: i16,
    /// post header: underline position, underline thickness (the
    /// I-04 amendment ratified 11 Nov 2026 — the fields are part of
    /// the common post header, present in every version incl. 3.0).
    pub post: (i16, i16),
    /// Typographic family (nameID 16) when different from nameID 1.
    pub typographic_family: Option<String>,
}

impl FontSpec {
    /// A face with default, plausible metrics. Bold/italic are inferred
    /// from the subfamily name, as in real fonts.
    pub fn new(family: &str, subfamily: &str) -> Self {
        let lower = subfamily.to_ascii_lowercase();
        Self {
            family: family.to_string(),
            subfamily: subfamily.to_string(),
            bold: lower.contains("bold"),
            italic: lower.contains("italic"),
            units_per_em: 1000,
            hhea: (800, -200, 0),
            typo: (730, -270, 0),
            win: (850, 250),
            cap_height: 700,
            post: (-100, 50),
            typographic_family: None,
        }
    }

    /// Sets the post header underline metrics (position, thickness).
    // The post knobs are read by the `post_metrics` gate only; each
    // test binary compiles this module on its own, so `store` and
    // `corpus_fonts` see them as dead. Shared support, per-binary
    // analysis.
    #[allow(dead_code)]
    pub fn with_post(mut self, position: i16, thickness: i16) -> Self {
        self.post = (position, thickness);
        self
    }
}

/// A single-face TrueType file.
pub fn ttf(spec: &FontSpec) -> Vec<u8> {
    collection(std::slice::from_ref(spec))
}

/// A TrueType collection: one file, one directory entry per face.
/// Not every test binary using this support module needs it, hence
/// the allow (the dead-code lint is per test crate).
#[allow(dead_code)]
pub fn ttc(specs: &[FontSpec]) -> Vec<u8> {
    collection(specs)
}

struct Buf(Vec<u8>);

impl Buf {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    fn i16(&mut self, v: i16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }

    fn bytes(&mut self, v: &[u8]) {
        self.0.extend_from_slice(v);
    }
}

fn collection(specs: &[FontSpec]) -> Vec<u8> {
    let mut fonts: Vec<Vec<([u8; 4], Vec<u8>)>> = specs
        .iter()
        .map(|spec| {
            let mut tables = tables_of(spec);
            // The table directory must be sorted by tag.
            tables.sort_by_key(|table| table.0);
            tables
        })
        .collect();

    if fonts.len() == 1 {
        let tables = fonts.pop().expect("one font");
        return assemble(&tables, 0);
    }

    // TTC header: tag, version, count, then one offset per font.
    let count = fonts.len();
    let mut offsets = Vec::with_capacity(count);
    let mut cursor = 12 + 4 * count;
    for tables in &fonts {
        offsets.push(cursor);
        cursor += font_size(tables);
    }
    let mut out = Buf::new();
    out.bytes(b"ttcf");
    out.u32(0x0001_0000);
    out.u32(count as u32);
    for offset in &offsets {
        out.u32(*offset as u32);
    }
    for (tables, offset) in fonts.iter().zip(&offsets) {
        out.bytes(&assemble(tables, *offset));
    }
    out.0
}

fn tables_of(spec: &FontSpec) -> Vec<([u8; 4], Vec<u8>)> {
    vec![
        (*b"OS/2", os2_table(spec)),
        (*b"head", head_table(spec)),
        (*b"hhea", hhea_table(spec)),
        (*b"hmtx", hmtx_table()),
        (*b"maxp", maxp_table()),
        (*b"name", name_table(spec)),
        (*b"post", post_table(spec)),
    ]
}

/// The common 32-byte post header (version 3.0: no glyph names). The
/// underline fields are read by the store (I-04 amendment); the
/// italic angle is zero — upright probe faces only.
fn post_table(spec: &FontSpec) -> Vec<u8> {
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

fn font_size(tables: &[([u8; 4], Vec<u8>)]) -> usize {
    let data: usize = tables
        .iter()
        .map(|(_, bytes)| bytes.len().div_ceil(4) * 4)
        .sum();
    12 + 16 * tables.len() + data
}

fn assemble(tables: &[([u8; 4], Vec<u8>)], base: usize) -> Vec<u8> {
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
    let mut offset = base + data_start;
    for (tag, bytes) in tables {
        out.bytes(tag);
        out.u32(0); // checksum: not verified by the parser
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

fn head_table(spec: &FontSpec) -> Vec<u8> {
    let mut b = Buf::new();
    b.u32(0x0001_0000); // version
    b.u32(0); // font revision
    b.u32(0); // checksum adjustment (not verified)
    b.u32(0x5F0F_3CF5); // magic number
    b.u16(0); // flags
    b.u16(spec.units_per_em);
    b.u32(0);
    b.u32(0); // created
    b.u32(0);
    b.u32(0); // modified
    b.i16(0);
    b.i16(0); // xMin, yMin
    b.i16(1000);
    b.i16(1000); // xMax, yMax
    let mut mac_style: u16 = 0;
    if spec.bold {
        mac_style |= 1;
    }
    if spec.italic {
        mac_style |= 1 << 1;
    }
    b.u16(mac_style);
    b.u16(8); // lowest readable PPEM
    b.i16(2); // direction hint
    b.i16(0); // indexToLocFormat: short
    b.i16(0); // glyph data format
    b.0
}

fn hhea_table(spec: &FontSpec) -> Vec<u8> {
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
    b.u16(1); // number of h metrics
    b.0
}

fn hmtx_table() -> Vec<u8> {
    let mut b = Buf::new();
    b.u16(500); // advance width of glyph 0
    b.i16(0); // left side bearing
    b.0
}

fn maxp_table() -> Vec<u8> {
    let mut b = Buf::new();
    b.u32(0x0001_0000); // version 1.0
    b.u16(1); // glyph count
    for _ in 0..13 {
        b.u16(0);
    }
    b.0
}

fn name_table(spec: &FontSpec) -> Vec<u8> {
    let mut records: Vec<(u16, String)> = vec![
        (1, spec.family.clone()),
        (2, spec.subfamily.clone()),
        (4, format!("{} {}", spec.family, spec.subfamily)),
        (
            6,
            format!(
                "{}-{}",
                spec.family.replace(' ', ""),
                spec.subfamily.replace(' ', "")
            ),
        ),
    ];
    if let Some(typographic) = &spec.typographic_family {
        records.push((16, typographic.clone()));
        records.push((17, spec.subfamily.clone()));
    }
    // Name records must be sorted by name ID.
    records.sort_by_key(|(id, _)| *id);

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

fn os2_table(spec: &FontSpec) -> Vec<u8> {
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
    // The OS/2 vendor id is a fixed 4-byte tag: `MRP0` is the
    // historical fixture-internal tag (kept as-is by the
    // MantoConvertPdf rename - it is not product surface, and any
    // other length would shift the whole table).
    b.bytes(b"MRP0"); // vendor id
    let mut selection: u16 = 0;
    if spec.italic {
        selection |= 1; // italic
    }
    if spec.bold {
        selection |= 1 << 5; // bold
    }
    if !spec.bold && !spec.italic {
        selection |= 1 << 6; // regular
    }
    b.u16(selection);
    b.u16(0x20); // first char index
    b.u16(0x7E); // last char index
    b.i16(spec.typo.0);
    b.i16(spec.typo.1);
    b.i16(spec.typo.2);
    b.u16(spec.win.0);
    b.u16(spec.win.1);
    b.u32(1); // code page ranges: latin 1
    b.u32(0);
    b.i16(0); // x height (not read by the crate)
    b.i16(spec.cap_height);
    b.u16(0); // default char
    b.u16(0x20); // break char: space
    b.u16(1); // max context
    // Version 4 ends here (96 bytes): the optical point size fields
    // exist only in version 5 and are intentionally not written.
    b.0
}
