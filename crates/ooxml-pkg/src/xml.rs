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

//! Shared quick-xml plumbing for the package parsers: XML-version
//! tracking from the declaration, attribute extraction with value
//! normalization, and a depth-checked element walker.

use quick_xml::Reader;
use quick_xml::events::{BytesDecl, BytesStart, Event};

/// XML version of a declaration event; 1.0 is assumed without a
/// declaration.
pub(crate) fn xml_version_of(decl: &BytesDecl<'_>) -> quick_xml::XmlVersion {
    match decl.version().as_deref() {
        Ok("1.1") => quick_xml::XmlVersion::Explicit1_1,
        Ok(_) => quick_xml::XmlVersion::Explicit1_0,
        Err(_) => quick_xml::XmlVersion::Implicit1_0,
    }
}

/// Walk the elements of an XML document, calling `on_element` for
/// every start tag and self-closing tag with the document's XML
/// version (used for attribute-value normalization). Malformed XML
/// and truncated documents are rejected; whitespace, comments and
/// processing instructions are skipped.
pub(crate) fn walk_elements(
    xml: &str,
    on_element: &mut dyn FnMut(&BytesStart<'_>, quick_xml::XmlVersion) -> Result<(), String>,
) -> Result<(), String> {
    let mut reader = Reader::from_str(xml);
    let mut xml_version = quick_xml::XmlVersion::Implicit1_0;
    let mut depth: usize = 0;
    let mut buffer = Vec::new();

    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Decl(decl)) => xml_version = xml_version_of(&decl),
            Ok(Event::Start(element)) => {
                depth += 1;
                on_element(&element, xml_version)?;
            }
            // Self-closing element: no depth change, same attributes
            // as the opening form.
            Ok(Event::Empty(element)) => on_element(&element, xml_version)?,
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => {
                if depth != 0 {
                    return Err("unexpected end of document".to_owned());
                }
                return Ok(());
            }
            // Whitespace, comments, PIs: not meaningful for the
            // package parsers.
            Ok(_) => {}
            Err(err) => return Err(format!("XML error: {err}")),
        }
        buffer.clear();
    }
}

/// Extract a required attribute value, normalized per the XML
/// specification version of the document.
pub(crate) fn required_attribute(
    element: &BytesStart<'_>,
    key: &str,
    xml_version: quick_xml::XmlVersion,
) -> Result<String, String> {
    optional_attribute(element, key, xml_version)?
        .ok_or_else(|| format!("missing {key} attribute on <{}>", element.name().as_ref()))
}

/// Extract an optional attribute value, normalized per the XML
/// specification version of the document.
pub(crate) fn optional_attribute(
    element: &BytesStart<'_>,
    key: &str,
    xml_version: quick_xml::XmlVersion,
) -> Result<Option<String>, String> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|err| format!("bad attribute: {err}"))?;
        if attribute.key.as_ref() == key {
            let value = attribute
                .normalized_value(xml_version)
                .map_err(|err| format!("bad attribute value: {err}"))?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}
