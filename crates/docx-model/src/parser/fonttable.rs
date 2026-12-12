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

//! The `word/fontTable.xml` slice (G3 L-FONTTABLE (b), I-02
//! amendment): the font voices of the document. The part is
//! metadata, never content - the settings shape: an absent part, an
//! unreadable or non-UTF-8 one, or a broken XML all read as an
//! empty table (a documented gap, never a refusal). The main table
//! comes first; `word/glossary/fontTable.xml` fills the names the
//! main one does not carry (first-wins, the order the census
//! measured with its `setdefault`).

use quick_xml::events::Event;

use ooxml_pkg::Package;

use crate::fonttable::{FontFamilyClass, FontPitch, FontTableFont};

use super::Scanner;

/// The font voices of the package: `word/fontTable.xml` first, then
/// the glossary table for the names the main one does not declare.
pub(crate) fn parse(package: &Package) -> Vec<FontTableFont> {
    let mut fonts = read_part(package, "word/fontTable.xml");
    if fonts.is_empty() {
        // A hand-written main table wins outright; the glossary
        // fills only an absent or empty main one (the shapes the
        // park carries: L4-092 declares both, identical on the
        // shared names).
        fonts = read_part(package, "word/glossary/fontTable.xml");
    } else {
        let declared: Vec<String> = fonts.iter().map(|font| font.key()).collect();
        for font in read_part(package, "word/glossary/fontTable.xml") {
            if !declared.contains(&font.key()) {
                fonts.push(font);
            }
        }
    }
    fonts
}

/// One table part: absent, unreadable or malformed reads as empty.
fn read_part(package: &Package, name: &str) -> Vec<FontTableFont> {
    let Ok(bytes) = package.read_part(name) else {
        return Vec::new();
    };
    let Ok(xml) = std::str::from_utf8(&bytes) else {
        return Vec::new();
    };
    let mut scanner = Scanner::new(xml, name.to_owned());
    let mut fonts = Vec::new();
    let mut current: Option<FontTableFont> = None;
    loop {
        let event = match scanner.next() {
            Ok(event) => event,
            // A malformed part reads as absent (the settings shape:
            // metadata, never a refusal).
            Err(_) => return Vec::new(),
        };
        match event {
            Event::Start(element) | Event::Empty(element) => {
                match element.name().as_ref() {
                    "w:font" => {
                        if let Some(font) = current.take() {
                            fonts.push(font);
                        }
                        current = Some(FontTableFont {
                            name: scanner
                                .attribute(&element, "w:name")
                                .ok()
                                .flatten()
                                .unwrap_or_default(),
                            family: None,
                            pitch: None,
                            alt_name: None,
                        });
                    }
                    "w:family" => {
                        if let Some(font) = current.as_mut() {
                            font.family = scanner
                                .attribute(&element, "w:val")
                                .ok()
                                .flatten()
                                .as_deref()
                                .and_then(family_class);
                        }
                    }
                    "w:pitch" => {
                        if let Some(font) = current.as_mut() {
                            font.pitch = scanner
                                .attribute(&element, "w:val")
                                .ok()
                                .flatten()
                                .as_deref()
                                .and_then(pitch);
                        }
                    }
                    "w:altName" => {
                        if let Some(font) = current.as_mut() {
                            font.alt_name = scanner.attribute(&element, "w:val").ok().flatten();
                        }
                    }
                    // The inert attributes (charset, sig, panose,
                    // notTrueType) and the embedded-face declarations
                    // (w:embedRegular & co., the N2-2 law reads them
                    // through its own part walk) read through.
                    _ => {}
                }
            }
            // quick-xml keeps answering Eof once the input is over:
            // exit, never loop.
            Event::Eof => break,
            _ => continue,
        }
    }
    if let Some(font) = current.take() {
        fonts.push(font);
    }
    fonts
        .into_iter()
        .filter(|font| !font.name.is_empty())
        .collect()
}

/// The ST_FontFamily values; anything else is inert (reads as
/// absent).
fn family_class(value: &str) -> Option<FontFamilyClass> {
    match value {
        "auto" => Some(FontFamilyClass::Auto),
        "swiss" => Some(FontFamilyClass::Swiss),
        "roman" => Some(FontFamilyClass::Roman),
        "modern" => Some(FontFamilyClass::Modern),
        "script" => Some(FontFamilyClass::Script),
        "decorative" => Some(FontFamilyClass::Decorative),
        _ => None,
    }
}

/// The ST_FontPitch values.
fn pitch(value: &str) -> Option<FontPitch> {
    match value {
        "default" => Some(FontPitch::Default),
        "fixed" => Some(FontPitch::Fixed),
        "variable" => Some(FontPitch::Variable),
        _ => None,
    }
}
