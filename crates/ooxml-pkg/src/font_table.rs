// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The embedded font declarations of `word/fontTable.xml` (campaign
//! DOCX-NEW2, cause N2-2; laws L-EMB1/L-EMB2 in
//! `TMP\docx-new2\verbale-n2-2.md`, black-box evidence on the
//! sample-files.com basic-text document, no LibreOffice source
//! read): one `w:font` per declared family, up to four embedded
//! faces (regular/bold/italic/boldItalic), each with the
//! relationship id of its `.odttf` part and the `w:fontKey` GUID of
//! the L-EMB1 obfuscation. The part is optional - a document
//! without embedded fonts reports no entries.

/// The style slot of one embedded face declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddedFontKind {
    Regular,
    Bold,
    Italic,
    BoldItalic,
}

/// One embedded face declaration (law L-EMB2): the declared family
/// (`w:font/@w:name` - the name the runs ask for), the style slot,
/// the relationship id of the `.odttf` part and its `w:fontKey`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontTableEntry {
    pub family: String,
    pub kind: EmbeddedFontKind,
    pub id: String,
    pub font_key: String,
}
