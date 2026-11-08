// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Relationship parts (`.rels`) of an OPC package (ECMA-376 Part 2):
//! public types, XML parsing, target resolution.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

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
    let mut reader = Reader::from_str(xml);
    let mut relationships = Vec::new();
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
                if let Some(rel) = read_relationship(&element, xml_version)? {
                    relationships.push(rel);
                }
            }
            Ok(Event::Empty(element)) => {
                if let Some(rel) = read_relationship(&element, xml_version)? {
                    relationships.push(rel);
                }
            }
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => {
                if depth != 0 {
                    return Err("unexpected end of document".to_owned());
                }
                return Ok(relationships);
            }
            // Whitespace, comments, PIs: not meaningful here.
            Ok(_) => {}
            Err(err) => return Err(format!("XML error: {err}")),
        }
        buffer.clear();
    }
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

/// Extract a required attribute value, normalized per the XML
/// specification version of the document.
fn required_attribute(
    element: &BytesStart<'_>,
    key: &str,
    xml_version: quick_xml::XmlVersion,
) -> Result<String, String> {
    optional_attribute(element, key, xml_version)?
        .ok_or_else(|| format!("missing {key} attribute on <Relationship>"))
}

/// Extract an optional attribute value, normalized per the XML
/// specification version of the document.
fn optional_attribute(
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
