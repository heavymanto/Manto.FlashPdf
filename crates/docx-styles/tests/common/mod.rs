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

//! Shared fixtures for the L1 tests of `docx-styles` (task T08):
//! tiny in-memory docx-shaped ZIP packages carrying a
//! `word/styles.xml` and a `word/theme/theme1.xml` besides the
//! document part. Every helper is deterministic; nothing touches
//! the disk.

#![allow(dead_code)]

use std::io::Write as _;

/// WordprocessingML, relationship and DrawingML namespaces, as
/// Word writes them.
pub const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// Relationship types of the parts this crate reads.
pub const STYLES_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
pub const THEME_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";
pub const NUMBERING_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";

/// A minimal theme, shaped like the corpus template: major latin
/// Calibri, minor latin Cambria, East-Asian and complex-script
/// slots empty (R-01 par. 4.4).
pub const THEME: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<a:theme xmlns:a="#,
    r#""http://schemas.openxmlformats.org/drawingml/2006/main""#,
    r#"><a:themeElements><a:fontScheme name="Test">"#,
    r#"<a:majorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>"#,
    r#"<a:minorFont><a:latin typeface="Cambria"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>"#,
    r#"</a:fontScheme></a:themeElements></a:theme>"#,
);

/// A theme whose latin slots are empty (the unresolved-slot path,
/// R-01 par. 4.4).
pub const EMPTY_THEME: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<a:theme xmlns:a="#,
    r#""http://schemas.openxmlformats.org/drawingml/2006/main""#,
    r#"><a:themeElements><a:fontScheme name="Empty">"#,
    r#"<a:majorFont><a:latin typeface=""/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>"#,
    r#"<a:minorFont><a:latin typeface=""/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>"#,
    r#"</a:fontScheme></a:themeElements></a:theme>"#,
);

/// Content types matching the parts actually present.
fn content_types(styles: bool, theme: bool, numbering: bool) -> String {
    let mut xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/>"#,
        r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
    )
    .to_owned();
    if styles {
        xml.push_str(
            r#"<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>"#,
        );
    }
    if theme {
        xml.push_str(
            r#"<Override PartName="/word/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#,
        );
    }
    if numbering {
        xml.push_str(
            r#"<Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/>"#,
        );
    }
    xml.push_str("</Types>");
    xml
}

pub const PACKAGE_RELS: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    r#"<Relationship Id="rId1" "#,
    r#"Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" "#,
    r#"Target="word/document.xml"/></Relationships>"#,
);

/// Wrap a `w:body` inner fragment into a full document.
pub fn wrap_body(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{W_NS}" xmlns:r="{R_NS}"><w:body>{inner}</w:body></w:document>"#
    )
}

/// Build a ZIP in memory from (name, data) entries.
pub fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        writer.start_file(*name, options).expect("start_file");
        writer.write_all(data).expect("write entry");
    }
    writer.finish().expect("finish zip").into_inner()
}

/// Full control over the parts (I-03: parts absent => no error,
/// the resolution works on direct properties only and the report
/// carries the notes). The theme, when present, is related from
/// the document part as OOXML requires.
pub fn styled_docx_with(document_xml: &str, styles: Option<&str>, theme: Option<&str>) -> Vec<u8> {
    parts_docx_with(document_xml, styles, theme, None)
}

/// Like [`styled_docx_with`] with an optional `word/numbering.xml`
/// (T12f: the dangling-numId suppression reads the numbering part).
pub fn numbered_docx_with(
    document_xml: &str,
    styles: Option<&str>,
    theme: Option<&str>,
    numbering: Option<&str>,
) -> Vec<u8> {
    parts_docx_with(document_xml, styles, theme, numbering)
}

fn parts_docx_with(
    document_xml: &str,
    styles: Option<&str>,
    theme: Option<&str>,
    numbering: Option<&str>,
) -> Vec<u8> {
    let mut rels = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    )
    .to_owned();
    let types = content_types(styles.is_some(), theme.is_some(), numbering.is_some());
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
    ];
    if let Some(styles) = styles {
        rels.push_str(&format!(
            r#"<Relationship Id="rId1" Type="{STYLES_REL}" Target="styles.xml"/>"#
        ));
        entries.push(("word/styles.xml", styles.as_bytes()));
    }
    if let Some(theme) = theme {
        rels.push_str(&format!(
            r#"<Relationship Id="rId2" Type="{THEME_REL}" Target="theme/theme1.xml"/>"#
        ));
        entries.push(("word/theme/theme1.xml", theme.as_bytes()));
    }
    if let Some(numbering) = numbering {
        rels.push_str(&format!(
            r#"<Relationship Id="rId3" Type="{NUMBERING_REL}" Target="numbering.xml"/>"#
        ));
        entries.push(("word/numbering.xml", numbering.as_bytes()));
    }
    rels.push_str("</Relationships>");
    entries.push(("word/_rels/document.xml.rels", rels.as_bytes()));
    entries.push(("word/document.xml", document_xml.as_bytes()));
    zip_bytes(&entries)
}

/// Like [`styled_docx_with`] with an optional `word/settings.xml`
/// (G3 law L-MAJORBIDI: the theme-font-lang binding the bidi theme
/// references resolve through). The part sits at Word's canonical
/// location, so no relationship is needed.
pub fn settings_docx_with(
    document_xml: &str,
    styles: Option<&str>,
    theme: Option<&str>,
    settings: Option<&str>,
) -> Vec<u8> {
    let mut rels = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    )
    .to_owned();
    // The content types: the three optional parts plus the settings
    // override when the fixture carries one.
    let mut types = content_types(styles.is_some(), theme.is_some(), false);
    if settings.is_some() {
        types.insert_str(
            types.len() - "</Types>".len(),
            concat!(
                r#"<Override PartName="/word/settings.xml""#,
                r#" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>"#,
            ),
        );
    }
    let types = types; // immutable from here
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
    ];
    if let Some(styles) = styles {
        rels.push_str(&format!(
            r#"<Relationship Id="rId1" Type="{STYLES_REL}" Target="styles.xml"/>"#
        ));
        entries.push(("word/styles.xml", styles.as_bytes()));
    }
    if let Some(theme) = theme {
        rels.push_str(&format!(
            r#"<Relationship Id="rId2" Type="{THEME_REL}" Target="theme/theme1.xml"/>"#
        ));
        entries.push(("word/theme/theme1.xml", theme.as_bytes()));
    }
    rels.push_str("</Relationships>");
    entries.push(("word/_rels/document.xml.rels", rels.as_bytes()));
    if let Some(settings) = settings {
        entries.push(("word/settings.xml", settings.as_bytes()));
    }
    entries.push(("word/document.xml", document_xml.as_bytes()));
    zip_bytes(&entries)
}

/// The docx of the missing-parts paths: no styles, no theme.
pub fn bare_docx(document_xml: &str) -> Vec<u8> {
    styled_docx_with(document_xml, None, None)
}
