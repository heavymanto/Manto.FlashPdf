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

//! G3 L-FONTTABLE taglia (b) (12 Dec 2026, verbale
//! `TMP\g3\wt-fonttable\verbale.md` §2/§6): the parse of
//! `word/fontTable.xml` into the I-02 vocabulary - one `w:font`
//! declaration per family with the `w:family` class and the
//! `w:pitch` (the only attributes LibreOffice's substitution reads,
//! the verbale's attribute matrix M1: altName, panose, charset, sig
//! and notTrueType are inert in every measured combination). The
//! part is metadata, never content: an absent or malformed part
//! reads as an empty table (the settings precedent), the unknown
//! element children are skipped and counted.
//!
//! RED stage: compile-time - the vocabulary does not exist.

mod common;

use common::{DEFAULT_SECTPR, W_NS, docx_with_parts};
use docx_model::{Document, FontFamilyClass, FontPitch, parse};
use ooxml_pkg::Package;

/// A valid relationships part with no relationships (the document
/// part of the fontTable fixtures carries none).
const EMPTY_RELS: &str = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#;

/// A document with the given `word/fontTable.xml` content.
fn docx_with_font_table(table: &str) -> Document {
    let bytes = docx_with_parts(
        &plain_document(),
        EMPTY_RELS,
        &[("word/fontTable.xml", table)],
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// A minimal document body for the fixtures.
fn plain_document() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="{}"><w:body><w:p/>{}</w:body></w:document>"#,
        ),
        W_NS, DEFAULT_SECTPR,
    )
}

/// The `w:fonts` wrapper around the entries.
fn fonts_xml(entries: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:fonts xmlns:w="{}">{}</w:fonts>"#,
        ),
        W_NS, entries,
    )
}

/// The full attribute shape of the real carriers: charset, family,
/// pitch, sig - exactly what Word writes (the L5-189 Aptos entry).
#[test]
fn parses_the_font_declarations_with_family_and_pitch() {
    let document = docx_with_font_table(&fonts_xml(concat!(
        r#"<w:font w:name="Aptos">"#,
        r#"<w:charset w:val="00"/><w:family w:val="swiss"/>"#,
        r#"<w:pitch w:val="variable"/>"#,
        r#"<w:sig w:usb0="20000287" w:usb1="00000003"/>"#,
        r#"</w:font>"#,
        r#"<w:font w:name="Times New Roman">"#,
        r#"<w:family w:val="roman"/><w:pitch w:val="variable"/>"#,
        r#"</w:font>"#,
        r#"<w:font w:name="Zz Mono"><w:family w:val="swiss"/><w:pitch w:val="fixed"/></w:font>"#,
        r#"<w:font w:name="Zz Auto"><w:family w:val="auto"/></w:font>"#,
        r#"<w:font w:name="Zz None"><w:altName w:val="Calibri"/><w:charset w:val="4D"/></w:font>"#,
    )));
    let table = &document.font_table;
    assert_eq!(table.len(), 5, "every w:font declaration parses");
    assert_eq!(
        document
            .font_table_entry("Aptos")
            .map(|font| (font.family, font.pitch)),
        Some((Some(FontFamilyClass::Swiss), Some(FontPitch::Variable)))
    );
    assert_eq!(
        document
            .font_table_entry("times new roman")
            .map(|font| font.family),
        Some(Some(FontFamilyClass::Roman)),
        "the lookup folds (trim + lowercase)"
    );
    assert_eq!(
        document.font_table_entry("Zz Mono").map(|font| font.pitch),
        Some(Some(FontPitch::Fixed))
    );
    assert_eq!(
        document.font_table_entry("Zz Auto").map(|font| font.family),
        Some(Some(FontFamilyClass::Auto))
    );
    let none = document
        .font_table_entry("Zz None")
        .expect("the entry parses");
    assert_eq!(none.family, None, "no w:family means no class");
    assert_eq!(none.alt_name.as_deref(), Some("Calibri"));
}

/// The unknown `w:family` value is not an error: the voice reads as
/// absent (inert, like every unmeasured attribute).
#[test]
fn unknown_family_value_reads_as_absent() {
    let document = docx_with_font_table(&fonts_xml(
        r#"<w:font w:name="Zz"><w:family w:val="fantasy"/></w:font>"#,
    ));
    assert_eq!(document.font_table.len(), 1);
    assert_eq!(document.font_table_entry("Zz").unwrap().family, None);
}

/// An absent part is an empty table, never an error (the settings
/// precedent: fontTable is metadata, not content).
#[test]
fn missing_part_reads_as_an_empty_table() {
    let bytes = docx_with_parts(&plain_document(), EMPTY_RELS, &[]);
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    assert!(document.font_table.is_empty());
    assert_eq!(document.font_table_entry("Aptos"), None);
}

/// The main table wins over the glossary one on the same name
/// (first-wins, the census `setdefault` order: main part first).
#[test]
fn the_main_table_wins_over_the_glossary_one() {
    let main = fonts_xml(concat!(
        r#"<w:font w:name="Dup"><w:family w:val="swiss"/></w:font>"#,
        r#"<w:font w:name="OnlyMain"><w:family w:val="script"/></w:font>"#,
    ));
    let glossary = fonts_xml(concat!(
        r#"<w:font w:name="Dup"><w:family w:val="roman"/></w:font>"#,
        r#"<w:font w:name="OnlyGlossary"><w:family w:val="modern"/></w:font>"#,
    ));
    let bytes = docx_with_parts(
        &plain_document(),
        EMPTY_RELS,
        &[
            ("word/fontTable.xml", main.as_str()),
            ("word/glossary/fontTable.xml", glossary.as_str()),
        ],
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    assert_eq!(
        document
            .font_table_entry("Dup")
            .and_then(|font| font.family),
        Some(FontFamilyClass::Swiss),
        "the main part wins on the duplicate name"
    );
    assert_eq!(
        document
            .font_table_entry("OnlyGlossary")
            .and_then(|font| font.family),
        Some(FontFamilyClass::Modern),
        "a glossary-only name still reads"
    );
    assert_eq!(
        document
            .font_table_entry("OnlyMain")
            .and_then(|font| font.family),
        Some(FontFamilyClass::Script)
    );
}
