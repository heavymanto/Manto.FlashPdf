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
//!
//! G3 (law L-SDT-ROOM, `TMP\g3\sdtroom\`): the shell edge is NOT
//! layout-free. A whitespace-only run beside an sdt boundary counts
//! its own metrics in LibreOffice (the blank-portion merge the
//! wrapper blocks, measured on the L1-011 questionnaire: a 26.9 pt
//! line on a 13.4 pt body), so the strip now RECORDS the edges
//! instead of dropping them silently: every `w:sdt` opening and
//! closing tag becomes one marker run (`w:r` carrying a `w:sdtEdge`
//! element, the [`crate::RunContent::SdtEdge`] vocabulary). The
//! markers flush right before the next `w:r` of the run stream, or
//! at the paragraph close when no run follows (the trailing empty
//! sdt); a block-level sdt around a whole paragraph flushes inside
//! it the same way. A pending edge that reaches a `w:tbl` is
//! dropped - a block sdt around a table stays fully transparent (a
//! declared lacuna, zero carriers in the park census).
//!
//! R-42 (law L-CHOICEBLOCK): a drop-down or a combo box around whole
//! paragraphs keeps none of the properties of its runs, so their
//! `w:rPr` goes with the shell.

use std::borrow::Cow;

use quick_xml::{
    Reader, Writer,
    events::{BytesEnd, BytesStart},
};

use crate::error::ModelError;

/// What the strip has to know of an open control (R-42).
#[derive(Default)]
struct Control {
    choice: bool,
    block: bool,
}

impl Control {
    fn strips_runs(&self) -> bool {
        self.choice && self.block
    }
}

/// Remove the `w:sdt` shells from one part's XML, injecting the
/// boundary markers of L-SDT-ROOM. A part with no wrapper returns
/// borrowed - zero copies, zero cost for every certified document.
pub(crate) fn strip_sdt<'a>(xml: &'a str, part: &str) -> Result<Cow<'a, str>, ModelError> {
    if !xml.contains("<w:sdt") {
        return Ok(Cow::Borrowed(xml));
    }
    let mut reader = Reader::from_str(xml);
    let mut writer = Writer::new(Vec::with_capacity(xml.len()));
    // The element depth inside a dropped metadata block
    // (`w:sdtPr` / `w:sdtEndPr`): zero outside.
    let mut dropped = 0usize;
    // The sdt shell edges seen but not yet flushed into the run
    // stream (`true` = an opening tag, `false` = a closing one).
    let mut pending: Vec<bool> = Vec::new();
    // R-42: one entry per open control - whether it is a choice, and
    // whether it holds whole paragraphs.
    let mut controls: Vec<Control> = Vec::new();
    let mut content_opens = false;
    let mut run_opens = false;
    let position =
        |reader: &Reader<&[u8]>| usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
    let error = |position: usize| ModelError::XmlInvalid {
        part: part.to_owned(),
        position,
    };
    // One marker run per pending edge, ahead of the event about to
    // be written.
    let flush = |writer: &mut Writer<Vec<u8>>, pending: &mut Vec<bool>| {
        for open in pending.drain(..) {
            writer
                .write_event(quick_xml::events::Event::Start(BytesStart::new("w:r")))
                .map_err(|_| ModelError::XmlInvalid {
                    part: part.to_owned(),
                    position: 0,
                })?;
            let mut edge = BytesStart::new("w:sdtEdge");
            edge.push_attribute(("w:val", if open { "start" } else { "end" }));
            writer
                .write_event(quick_xml::events::Event::Empty(edge))
                .map_err(|_| ModelError::XmlInvalid {
                    part: part.to_owned(),
                    position: 0,
                })?;
            writer
                .write_event(quick_xml::events::Event::End(BytesEnd::new("w:r")))
                .map_err(|_| ModelError::XmlInvalid {
                    part: part.to_owned(),
                    position: 0,
                })?;
        }
        Ok::<(), ModelError>(())
    };
    loop {
        let event = reader
            .read_event()
            .map_err(|_| error(position(&reader).saturating_sub(1)))?;
        if let quick_xml::events::Event::Start(element) | quick_xml::events::Event::Empty(element) =
            &event
        {
            let name = element.name();
            if dropped > 0 {
                if matches!(name.as_ref(), "w:dropDownList" | "w:comboBox")
                    && let Some(control) = controls.last_mut()
                {
                    control.choice = true;
                }
            } else {
                if content_opens
                    && name.as_ref() == "w:p"
                    && let Some(control) = controls.last_mut()
                {
                    control.block = true;
                }
                content_opens = name.as_ref() == "w:sdtContent";
            }
        }
        let run_opened = std::mem::take(&mut run_opens);
        match &event {
            quick_xml::events::Event::Start(element) => {
                if dropped > 0 {
                    dropped += 1;
                    continue;
                }
                match element.name().as_ref() {
                    // The shell edge: recorded, the tag goes.
                    "w:sdt" => {
                        pending.push(true);
                        controls.push(Control::default());
                    }
                    "w:rPr" if run_opened && controls.iter().any(Control::strips_runs) => {
                        dropped = 1;
                    }
                    // The transparent inner shell: the tag goes, no
                    // edge of its own.
                    "w:sdtContent" => {}
                    // The control's metadata block: the whole
                    // subtree is dropped.
                    "w:sdtPr" | "w:sdtEndPr" => dropped = 1,
                    // The run stream: the pending edges flush ahead
                    // of the run they precede.
                    "w:r" => {
                        flush(&mut writer, &mut pending)?;
                        run_opens = true;
                        writer
                            .write_event(event)
                            .map_err(|_| error(position(&reader)))?;
                    }
                    // A block-level sdt around a table stays fully
                    // transparent: the pending edges are dropped (a
                    // declared lacuna, zero carriers in the census).
                    "w:tbl" => {
                        pending.clear();
                        writer
                            .write_event(event)
                            .map_err(|_| error(position(&reader)))?;
                    }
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
                    "w:r" => {
                        flush(&mut writer, &mut pending)?;
                        writer
                            .write_event(event)
                            .map_err(|_| error(position(&reader)))?;
                    }
                    "w:tbl" => {
                        pending.clear();
                        writer
                            .write_event(event)
                            .map_err(|_| error(position(&reader)))?;
                    }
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
                if element.name().as_ref() == "w:sdt" {
                    pending.push(false);
                    controls.pop();
                    continue;
                }
                if element.name().as_ref() == "w:sdtContent" {
                    continue;
                }
                // The paragraph close flushes the trailing edges (an
                // empty sdt at the paragraph end, the probe G1
                // shape).
                if element.name().as_ref() == "w:p" {
                    flush(&mut writer, &mut pending)?;
                }
                writer
                    .write_event(event)
                    .map_err(|_| error(position(&reader)))?;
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
