// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Parsing of `[Content_Types].xml` (OPC content types stream).

use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::events::Event;

/// The parsed content types map: `Default` entries by file extension
/// plus `Override` entries by part name (ECMA-376 Part 2, §10.1.2).
#[derive(Debug, Default)]
pub(crate) struct ContentTypes {
    /// extension (ASCII-lowercased) -> MIME type
    defaults: HashMap<String, String>,
    /// canonical part name (no leading `/`) -> MIME type
    overrides: HashMap<String, String>,
}

impl ContentTypes {
    /// Parse the content types stream.
    ///
    /// Unknown elements are tolerated (forward compatibility);
    /// malformed XML, `Default`/`Override` elements missing their
    /// required attributes, and a truncated document are not. On
    /// duplicates the last entry wins.
    pub(crate) fn parse(xml: &str) -> Result<Self, String> {
        let mut reader = Reader::from_str(xml);
        let mut parsed = Self::default();
        // XML version from the declaration, used for attribute-value
        // normalization; 1.0 is assumed without a declaration.
        let mut xml_version = quick_xml::XmlVersion::Implicit1_0;
        let mut depth: usize = 0;
        let mut buffer = Vec::new();

        loop {
            match reader.read_event_into(&mut buffer) {
                Ok(Event::Decl(decl)) => {
                    xml_version = match decl.version().as_deref() {
                        Ok("1.1") => quick_xml::XmlVersion::Explicit1_1,
                        Ok(_) => quick_xml::XmlVersion::Explicit1_0,
                        Err(_) => quick_xml::XmlVersion::Implicit1_0,
                    };
                }
                Ok(Event::Start(element)) => {
                    depth += 1;
                    parsed.read_element(&element, xml_version)?;
                }
                Ok(Event::Empty(element)) => {
                    // Self-closing element: no depth change, same
                    // attributes as the opening form.
                    parsed.read_element(&element, xml_version)?;
                }
                Ok(Event::End(_)) => {
                    depth = depth.saturating_sub(1);
                }
                Ok(Event::Eof) => {
                    if depth != 0 {
                        return Err("unexpected end of document".to_owned());
                    }
                    return Ok(parsed);
                }
                // Whitespace, comments, PIs: not meaningful for the
                // content types map.
                Ok(_) => {}
                Err(err) => return Err(format!("XML error: {err}")),
            }
            buffer.clear();
        }
    }

    fn read_element(
        &mut self,
        element: &quick_xml::events::BytesStart<'_>,
        xml_version: quick_xml::XmlVersion,
    ) -> Result<(), String> {
        match element.name().as_ref() {
            "Default" => {
                let extension = required_attribute(element, "Extension", xml_version)?;
                let content_type = required_attribute(element, "ContentType", xml_version)?;
                if extension.is_empty() {
                    return Err("Default with empty Extension".to_owned());
                }
                self.defaults
                    .insert(extension.to_ascii_lowercase(), content_type);
            }
            "Override" => {
                let part_name = required_attribute(element, "PartName", xml_version)?;
                let content_type = required_attribute(element, "ContentType", xml_version)?;
                if part_name.is_empty() {
                    return Err("Override with empty PartName".to_owned());
                }
                self.overrides.insert(
                    part_name.strip_prefix('/').unwrap_or(&part_name).to_owned(),
                    content_type,
                );
            }
            // Unknown elements are tolerated.
            _ => {}
        }
        Ok(())
    }

    /// Content type of a part, by canonical name: `Override` first,
    /// then the `Default` for the extension. Part names are matched
    /// case-sensitively, extensions case-insensitively (ECMA-376
    /// Part 2, §10.1.2.2).
    pub(crate) fn get(&self, canonical_name: &str) -> Option<&str> {
        if let Some(content_type) = self.overrides.get(canonical_name) {
            return Some(content_type.as_str());
        }
        let file_name = canonical_name
            .rsplit_once('/')
            .map(|(_, file)| file)
            .unwrap_or(canonical_name);
        let extension = file_name.rsplit_once('.')?.1;
        self.defaults
            .get(&extension.to_ascii_lowercase())
            .map(String::as_str)
    }
}

/// Extract a required attribute value, normalized per the XML
/// specification version of the document.
fn required_attribute(
    element: &quick_xml::events::BytesStart<'_>,
    key: &str,
    xml_version: quick_xml::XmlVersion,
) -> Result<String, String> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|err| format!("bad attribute: {err}"))?;
        if attribute.key.as_ref() == key {
            let value = attribute
                .normalized_value(xml_version)
                .map_err(|err| format!("bad attribute value: {err}"))?;
            return Ok(value.into_owned());
        }
    }
    Err(format!(
        "missing {key} attribute on <{}>",
        element.name().as_ref()
    ))
}
