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

//! Parsing of `[Content_Types].xml` (OPC content types stream).

use std::collections::HashMap;

use quick_xml::events::BytesStart;

use crate::xml::{required_attribute, walk_elements};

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
        let mut parsed = Self::default();
        walk_elements(xml, &mut |element, xml_version| {
            parsed.read_element(element, xml_version)
        })?;
        Ok(parsed)
    }

    fn read_element(
        &mut self,
        element: &BytesStart<'_>,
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
