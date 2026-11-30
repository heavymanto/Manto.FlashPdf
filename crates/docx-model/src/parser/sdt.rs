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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The sdt transparency (DOCX-NEW causa 3b, law L-SDT): a
//! structured document tag is a tracking SHELL Word wraps around
//! content - the L3-27 header wraps its date cell and its title
//! runs in sdt controls, 15 DOCX-NEW documents carry them in the
//! body and the parts (census `TMP\docx-new\census_sdt.py`, zero
//! instances in every certified corpus). The wrapper adds no
//! layout meaning, so the parse reads through it: `w:sdt` and
//! `w:sdtContent` tags are removed, the content of `w:sdtPr` /
//! `w:sdtEndPr` (the control's own metadata) is dropped, and every
//! other event is copied verbatim. Applied to the document part,
//! the header/footer parts and the notes parts - one pass, before
//! the vocabulary walkers run.

use std::borrow::Cow;

use quick_xml::{Reader, Writer};

use crate::error::ModelError;

/// Remove the `w:sdt` shells from one part's XML. A part with no
/// wrapper returns borrowed - zero copies, zero cost for every
/// certified document.
pub(crate) fn strip_sdt<'a>(xml: &'a str, part: &str) -> Result<Cow<'a, str>, ModelError> {
    if !xml.contains("<w:sdt") {
        return Ok(Cow::Borrowed(xml));
    }
    let mut reader = Reader::from_str(xml);
    let mut writer = Writer::new(Vec::with_capacity(xml.len()));
    // The element depth inside a dropped metadata block
    // (`w:sdtPr` / `w:sdtEndPr`): zero outside.
    let mut dropped = 0usize;
    let position =
        |reader: &Reader<&[u8]>| usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
    let error = |position: usize| ModelError::XmlInvalid {
        part: part.to_owned(),
        position,
    };
    loop {
        let event = reader
            .read_event()
            .map_err(|_| error(position(&reader).saturating_sub(1)))?;
        match &event {
            quick_xml::events::Event::Start(element) => {
                if dropped > 0 {
                    dropped += 1;
                    continue;
                }
                match element.name().as_ref() {
                    // The transparent shells: the tags go, the
                    // content stays.
                    "w:sdt" | "w:sdtContent" => {}
                    // The control's metadata block: the whole
                    // subtree is dropped.
                    "w:sdtPr" | "w:sdtEndPr" => dropped = 1,
                    _ => writer
                        .write_event(event)
                        .map_err(|_| error(position(&reader)))?,
                }
            }
            quick_xml::events::Event::Empty(element) => {
                if dropped > 0 {
                    continue;
                }
                match element.name().as_ref() {
                    "w:sdt" | "w:sdtContent" | "w:sdtPr" | "w:sdtEndPr" => {}
                    _ => writer
                        .write_event(event)
                        .map_err(|_| error(position(&reader)))?,
                }
            }
            quick_xml::events::Event::End(element) => {
                if dropped > 0 {
                    dropped -= 1;
                    continue;
                }
                let is_shell = matches!(element.name().as_ref(), "w:sdt" | "w:sdtContent");
                if !is_shell {
                    writer
                        .write_event(event)
                        .map_err(|_| error(position(&reader)))?;
                }
            }
            quick_xml::events::Event::Eof => break,
            _ => writer
                .write_event(event)
                .map_err(|_| error(position(&reader)))?,
        }
    }
    let bytes = writer.into_inner();
    Ok(Cow::Owned(String::from_utf8_lossy(&bytes).into_owned()))
}
