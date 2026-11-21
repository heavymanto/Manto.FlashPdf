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

//! Relationship parts (`.rels`) of an OPC package (ECMA-376 Part 2):
//! public types, XML parsing, target resolution.

use quick_xml::events::BytesStart;

use crate::xml::{optional_attribute, required_attribute, walk_elements};

/// One relationship of a source part (I-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    /// Relationship id, unique within the source part
    /// (e.g. `rId1`).
    pub id: String,
    /// Internal mode: the resolved canonical part name. External
    /// mode: the raw target (e.g. a URL), never resolved and never
    /// fetched.
    pub target: String,
    /// What the relationship points to.
    pub kind: RelKind,
    /// Whether the target lives inside the package.
    pub mode: TargetMode,
}

/// Where a relationship target lives (I-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    /// A part of this package.
    Internal,
    /// Outside the package (e.g. the URL of a hyperlink): not
    /// resolved, not downloaded.
    External,
}

/// The kind of a relationship, from its type URI (I-01, decision 5).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RelKind {
    Document,
    Styles,
    Numbering,
    Theme,
    Settings,
    CoreProperties,
    Header,
    Footer,
    Footnotes,
    Endnotes,
    Image,
    /// Unknown type URI: never fails the opening (I-01, decision 3).
    Other(String),
}

/// A relationship as read from the XML, before target resolution.
pub(crate) struct RawRelationship {
    pub(crate) id: String,
    pub(crate) type_uri: String,
    pub(crate) target: String,
    pub(crate) external: bool,
}

/// Parse a relationships part. Unknown elements are tolerated;
/// malformed XML and `Relationship` elements missing their required
/// attributes are not.
pub(crate) fn parse_rels(xml: &str) -> Result<Vec<RawRelationship>, String> {
    let mut relationships = Vec::new();
    walk_elements(xml, &mut |element, xml_version| {
        if let Some(rel) = read_relationship(element, xml_version)? {
            relationships.push(rel);
        }
        Ok(())
    })?;
    Ok(relationships)
}

/// Read one `Relationship` element; `None` for other elements.
fn read_relationship(
    element: &BytesStart<'_>,
    xml_version: quick_xml::XmlVersion,
) -> Result<Option<RawRelationship>, String> {
    if element.name().as_ref() != "Relationship" {
        return Ok(None);
    }
    let id = required_attribute(element, "Id", xml_version)?;
    let type_uri = required_attribute(element, "Type", xml_version)?;
    let target = required_attribute(element, "Target", xml_version)?;
    let mode = optional_attribute(element, "TargetMode", xml_version)?;
    Ok(Some(RawRelationship {
        id,
        type_uri,
        target,
        // Any value other than "External" means internal (ECMA-376
        // Part 2, §9.1.2.5); the attribute is optional.
        external: mode.as_deref() == Some("External"),
    }))
}

/// Resolve a relationship target against its source part (I-01):
/// absolute targets (leading `/`) name a package part directly,
/// relative ones resolve against the source part's directory, `.`
/// and `..` segments are normalized.
pub(crate) fn resolve_target(source: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_owned();
    }
    let base_directory = match source.rfind('/') {
        Some(index) => &source[..index],
        None => "",
    };
    let mut segments: Vec<&str> = base_directory
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            // Popping beyond the root stays at the root: the target
            // then names no part and fails validation.
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    segments.join("/")
}

/// The source part described by a relationships part:
/// `word/_rels/document.xml.rels` -> `word/document.xml`,
/// `_rels/.rels` -> `""` (the package root). `None` for parts that
/// are not relationships parts.
pub(crate) fn rels_source_part(rels_name: &str) -> Option<String> {
    let (directory, file) = rels_name.rsplit_once('/')?;
    let (parent, rels_directory) = match directory.rsplit_once('/') {
        Some(split) => split,
        None => ("", directory),
    };
    if rels_directory != "_rels" {
        return None;
    }
    let file = file.strip_suffix(".rels")?;
    if parent.is_empty() {
        Some(file.to_owned())
    } else {
        Some(format!("{parent}/{file}"))
    }
}

const OFFICE_RELATIONSHIPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const CORE_PROPERTIES_RELATIONSHIP: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";

/// Map a relationship type URI to its kind (I-01). Unknown URIs
/// become [`RelKind::Other`] and never fail the opening.
pub(crate) fn rel_kind(type_uri: &str) -> RelKind {
    if let Some(suffix) = type_uri.strip_prefix(OFFICE_RELATIONSHIPS) {
        match suffix {
            "officeDocument" => RelKind::Document,
            "styles" => RelKind::Styles,
            "numbering" => RelKind::Numbering,
            "theme" => RelKind::Theme,
            "settings" => RelKind::Settings,
            "header" => RelKind::Header,
            "footer" => RelKind::Footer,
            "footnotes" => RelKind::Footnotes,
            "endnotes" => RelKind::Endnotes,
            "image" => RelKind::Image,
            _ => RelKind::Other(type_uri.to_owned()),
        }
    } else if type_uri == CORE_PROPERTIES_RELATIONSHIP {
        RelKind::CoreProperties
    } else {
        RelKind::Other(type_uri.to_owned())
    }
}
