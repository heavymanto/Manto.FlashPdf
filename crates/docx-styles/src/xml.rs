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

//! Private XML scanning for the parts this crate reads
//! (`word/styles.xml`, the theme, the style references of the
//! document part). Same conventions as the I-02 parser: streaming
//! quick-xml, typed errors with byte positions, a nesting limit,
//! never a panic. Leaner than the document parser: these parts are
//! shallow and carry no text to unescape.

use quick_xml::Reader;
use quick_xml::events::{BytesDecl, BytesStart, Event};

use crate::error::StylesError;

/// Maximum element nesting accepted in the parts read here. DOCX-NEW
/// causa 7 (law L-BIGSTACK): the limit rose with the I-02 parser's
/// (256 -> 65536) - the engine runs the walks on a dedicated
/// big-stack thread, so this is a sanity guard, never a stack
/// proxy. LibreOffice renders a 5000-level nested-table document.
const MAX_ELEMENT_DEPTH: usize = 65_536;

/// One attribute value, unescaped, as an owned string.
pub(crate) fn attribute(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    key: &str,
) -> Result<Option<String>, StylesError> {
    for found in element.attributes() {
        let found = found.map_err(|_| scanner.xml_error())?;
        if found.key.as_ref() == key {
            let value = found
                .normalized_value(scanner.xml_version)
                .map_err(|_| scanner.xml_error())?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

/// ST_OnOff (R-01 par. 4.5): a missing `w:val` means on, and so do
/// `true`/`1`/`on`; `false`/`0`/`off` mean off.
pub(crate) fn on_off(scanner: &Scanner<'_>, element: &BytesStart<'_>) -> Result<bool, StylesError> {
    let off = matches!(
        attribute(scanner, element, "w:val")?.as_deref(),
        Some("false") | Some("0") | Some("off")
    );
    Ok(!off)
}

/// An ST_OnOff ATTRIBUTE (ERRATA L-LISTSPACING): absent -> `None`
/// (inherit), present -> `Some(value)`. The presence is the payload
/// the boundary law reads - the value is inert in LibreOffice
/// (matrix `TMP\g3\lsp-errata`, auto0-both == auto1-both).
pub(crate) fn on_off_attribute(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    key: &str,
) -> Result<Option<bool>, StylesError> {
    match attribute(scanner, element, key)? {
        None => Ok(None),
        Some(value) => Ok(Some(!matches!(value.as_str(), "false" | "0" | "off"))),
    }
}

/// One attribute value as a signed integer (twips).
pub(crate) fn attribute_i32(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    key: &str,
) -> Result<Option<i32>, StylesError> {
    attribute(scanner, element, key)?
        .map(|value| value.parse::<i32>())
        .transpose()
        .map_err(|_| scanner.xml_error())
}

/// One attribute value as twips (a signed integer, or a DOCX-NEW
/// causa 7 universal measure - law L-UMASURE, the shared
/// `mantoconvert_units::Twips::parse_measure`: the strict-OOXML
/// documents write `8pt`, `12.95pt` in their styles too).
pub(crate) fn attribute_twips(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    key: &str,
) -> Result<Option<mantoconvert_units::Twips>, StylesError> {
    match attribute(scanner, element, key)? {
        None => Ok(None),
        Some(value) => mantoconvert_units::Twips::parse_measure(&value)
            .map(Some)
            .ok_or_else(|| scanner.xml_error()),
    }
}

/// One attribute value as an unsigned integer.
pub(crate) fn attribute_u32(
    scanner: &Scanner<'_>,
    element: &BytesStart<'_>,
    key: &str,
) -> Result<Option<u32>, StylesError> {
    attribute(scanner, element, key)?
        .map(|value| value.parse::<u32>())
        .transpose()
        .map_err(|_| scanner.xml_error())
}

/// A streaming scanner over one part (I-02 parser conventions,
/// reduced to what the style parts need).
pub(crate) struct Scanner<'a> {
    reader: Reader<&'a [u8]>,
    /// Current element depth: `Start` grows it, `End` shrinks it.
    /// The numbering parser (T16b) reads it to scope its blocks.
    pub(crate) depth: usize,
    part: &'a str,
    xml_version: quick_xml::XmlVersion,
}

impl<'a> Scanner<'a> {
    pub(crate) fn new(xml: &'a str, part: &'a str) -> Self {
        Self {
            reader: Reader::from_str(xml),
            depth: 0,
            part,
            xml_version: quick_xml::XmlVersion::Implicit1_0,
        }
    }

    /// The next event. `Start` grows the depth (checked against
    /// the nesting limit), `End` shrinks it, a declaration fixes
    /// the XML version used for attribute-value normalization.
    pub(crate) fn next(&mut self) -> Result<Event<'a>, StylesError> {
        let event = self.reader.read_event().map_err(|_| self.xml_error())?;
        if let Event::Decl(decl) = &event {
            self.xml_version = xml_version_of(decl);
        }
        match &event {
            Event::Start(_) => {
                self.depth += 1;
                if self.depth > MAX_ELEMENT_DEPTH {
                    return Err(self.xml_error());
                }
            }
            Event::End(_) => self.depth = self.depth.saturating_sub(1),
            _ => {}
        }
        Ok(event)
    }

    /// Skip the rest of an element whose `Start` was just read:
    /// the balanced subtree is consumed, nesting-safe.
    pub(crate) fn skip_subtree(&mut self) -> Result<(), StylesError> {
        let depth = self.depth;
        loop {
            match self.next()? {
                Event::End(_) if self.depth < depth => return Ok(()),
                Event::Eof => return Err(self.xml_error()),
                _ => {}
            }
        }
    }

    /// Skip the content of an element that was just matched,
    /// unless it was self-closing (`Empty`): nothing to skip.
    pub(crate) fn skip_content(&mut self, empty: bool) -> Result<(), StylesError> {
        if empty { Ok(()) } else { self.skip_subtree() }
    }

    /// Malformed or truncated XML at the current position.
    pub(crate) fn xml_error(&self) -> StylesError {
        StylesError::XmlInvalid {
            part: self.part.to_owned(),
            position: usize::try_from(self.reader.buffer_position()).unwrap_or(usize::MAX),
        }
    }
}

/// XML version of a declaration; 1.0 without one. Same logic as
/// the I-02 parser.
fn xml_version_of(decl: &BytesDecl<'_>) -> quick_xml::XmlVersion {
    match decl.version().as_deref() {
        Ok("1.1") => quick_xml::XmlVersion::Explicit1_1,
        Ok(_) => quick_xml::XmlVersion::Explicit1_0,
        Err(_) => quick_xml::XmlVersion::Implicit1_0,
    }
}
