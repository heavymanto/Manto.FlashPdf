// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the embedded DOCX font law (campaign DOCX-NEW2, cause
//! N2-2; laws L-EMB1..L-EMB4 in `TMP\docx-new2\verbale-n2-2.md`,
//! black-box evidence on the sample-files.com basic-text document,
//! no LibreOffice source read):
//!
//! - **L-EMB1**: a `.odttf` part is a TrueType file whose FIRST 32
//!   bytes are XORed with the key derived from the `w:fontKey` GUID
//!   of the `w:embedRegular|Bold|Italic|BoldItalic` declaration -
//!   the GUID's hex digits (braces and dashes stripped), 16 bytes in
//!   REVERSED order, repeated twice. Verified on the sample's three
//!   embedded faces (Source Code Pro, Calibri, Cambria).
//! - **L-EMB4**: `embedded_face` reads the identity, style and
//!   metrics of a de-obfuscated face in memory - the twin of the
//!   store's index parse (name table multi-record L-LOCALNAME, the
//!   real PostScript name L-PSNAME, the hhea/OS/2/post metrics).
//!
//! RED stage: compile-time - `deobfuscate_odttf` and `embedded_face`
//! do not exist yet (E0432).

mod support;

use fonts::{deobfuscate_odttf, embedded_face};

use support::{FontSpec, ttf};

/// The writer twin of the L-EMB1 obfuscation (the fixture builds
/// its own odttf): XOR the first 32 bytes with the reversed GUID
/// key.
fn obfuscate(font: &[u8], guid: &str) -> Vec<u8> {
    let mut key: Vec<u8> = Vec::new();
    let hex: Vec<u8> = guid
        .bytes()
        .filter(|b| b.is_ascii_hexdigit())
        .collect();
    for pair in hex.chunks(2) {
        let hi = (pair[0] as char).to_digit(16).unwrap() as u8;
        let lo = (pair.get(1).map(|b| (*b as char).to_digit(16).unwrap()) as Option<u32>)
            .unwrap_or(0) as u8;
        key.push(hi << 4 | lo);
    }
    key.reverse();
    let mut out = font.to_vec();
    for i in 0..32 {
        out[i] ^= key[i % 16];
    }
    out
}

const GUID: &str = "810FD621-B43B-4C6F-8F52-E4085956D483";

#[test]
fn odttf_round_trip_deobfuscates_the_first_32_bytes() {
    // L-EMB1: the sample's fontKey shape - braces, dashes, reversed
    // byte order. The obfuscated part is written and read back like
    // the package part it comes from.
    let dir = support::TempDir::new("odttf");
    let font = ttf(&FontSpec::new("EmbeddedProbe", "Regular"));
    let odttf = obfuscate(&font, GUID);
    assert_ne!(&odttf[..32], &font[..32], "the head is obfuscated");
    assert_eq!(&odttf[32..], &font[32..], "the rest is verbatim");
    dir.write("font1.odttf", &odttf);
    let part = std::fs::read(dir.path().join("font1.odttf")).expect("the part reads back");
    let deobfuscated = deobfuscate_odttf(
        &part,
        "{810FD621-B43B-4C6F-8F52-E4085956D483}",
    )
    .expect("the odttf de-obfuscates");
    assert_eq!(deobfuscated, font, "the round trip restores the font");
}

#[test]
fn embedded_face_reads_the_identity_and_metrics() {
    // L-EMB4: the in-memory twin of the index parse - the family,
    // the subfamily, the real PostScript name and the vertical
    // metrics the composition registers.
    let spec = FontSpec::new("EmbeddedProbe", "Regular");
    let font = embedded_face(&ttf(&spec)).expect("the face parses");
    assert_eq!(font.family, "EmbeddedProbe");
    assert_eq!(font.subfamily, "Regular");
    assert!(!font.style.bold);
    assert!(!font.style.italic);
    assert_eq!(font.metrics.units_per_em, 1000);
    assert_eq!(font.metrics.hhea.ascender, 800);
    assert_eq!(font.metrics.hhea.descender, -200);
    assert_eq!(font.metrics.os2_win.ascent, 850);
    assert_eq!(font.metrics.post.underline_position, -100);
    assert_eq!(font.metrics.post.underline_thickness, 50);
}

#[test]
fn embedded_face_rejects_garbage() {
    // A part that does not de-obfuscate to a TrueType file is a
    // typed error, never a panic - the composition falls back to
    // the ordinary cascade for that family.
    assert!(embedded_face(b"not a font at all").is_err());
}
