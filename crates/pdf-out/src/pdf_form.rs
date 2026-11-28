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

//! The import of the embedded PDF images (T31h, laws L1-L6 of the
//! passo-0 verbale `TMP\t31\imgpdf\verbale-passo0.md`, ratifica
//! differita; ADR-0019: lopdf parse-side, MIT): the charts of the
//! ADV1 papers are single-page vector PDFs in `word/media/` and
//! LibreOffice paints them as vector figures. The import is a RAW
//! COPY - no content interpretation, no re-encoding:
//!
//! - the page content, decoded and concatenated (a bounded manual
//!   inflate: only `/FlateDecode`, the budget of law L6 enforced
//!   against the sum), becomes the form's stream, deflated like
//!   every stream this crate writes;
//! - the page `/Resources` (inheritance resolved) is deep-copied:
//!   every reference is remapped onto a fresh `Ref`, every stream
//!   keeps its OWN filter and its raw bytes (only `/Length` is
//!   rewritten, by the writer);
//! - the BBox is the page MediaBox (inheritance resolved).
//!
//! The copy runs in two phases so the writer's borrow discipline
//! holds: phase one walks the lopdf graph into an owned tree (the
//! fresh `Ref`s allocated depth-first in file order, the reference
//! map entered BEFORE the recursion so a cycle resolves onto the
//! in-progress object), phase two writes the tree through the
//! pdf-writer builders with no other borrow alive. Determinism
//! (law L5): both phases iterate in file order, the map is a
//! lookup table never iterated, no date or clock enters the output.
//!
//! The engine validates the bytes at intern time through
//! [`validate_pdf_form`] (law L2: one honest `pdf: ...` reason per
//! broken part); the render-time import of a validated part cannot
//! fail in practice, but a failure is the typed
//! [`PdfOutError::InvalidPdfForm`](crate::PdfOutError::InvalidPdfForm),
//! never a panic.

use std::collections::HashMap;
use std::io::Read;

use lopdf::{Dictionary as LDictionary, Object as LObject, ObjectId};
use pdf_writer::{Name, Obj, Pdf, Rect, Ref, Str};

/// The decoded-content budget of one imported figure (law L6): the
/// real charts decompress to 11-123 KB; a lying stream must reject,
/// never allocate without bound.
const MAX_CONTENT_BYTES: usize = 64 * 1024 * 1024;

/// The inheritance depth guard of the page-tree walk: a page tree
/// deeper than this is not a document, it is a bomb.
const MAX_TREE_DEPTH: usize = 64;

/// Validates one embedded-PDF image part (law L2): loads the
/// document, resolves the first page and its MediaBox. The error
/// string starts with `pdf` and becomes the `Feature::Other`
/// payload of the honest reason.
pub fn validate_pdf_form(bytes: &[u8]) -> Result<(), String> {
    let document = load(bytes)?;
    let (_number, page) = first_page(&document)?;
    mediabox(&document, page)?;
    Ok(())
}

/// Writes one embedded PDF as a Form XObject (law L3) and returns
/// its BBox: the caller scales it into the drawn box (law L4). The
/// fresh references of the copied resource graph come from `alloc`
/// in deterministic depth-first order.
pub(crate) fn write_form(
    pdf: &mut Pdf,
    alloc: &mut dyn FnMut() -> Ref,
    id: Ref,
    bytes: &[u8],
) -> Result<Rect, String> {
    let document = load(bytes)?;
    let (_number, page) = first_page(&document)?;
    let bbox = mediabox(&document, page)?;
    let content = page_content(&document, page, MAX_CONTENT_BYTES)?;
    // The resources, inheritance resolved (an absent or non-resource
    // value degrades to an empty dict - the figure still paints).
    let resources = match inherited(&document, page, b"Resources") {
        Some(LObject::Dictionary(dict)) => LObject::Dictionary(dict.clone()),
        Some(other) => other.clone(),
        None => LObject::Dictionary(LDictionary::new()),
    };
    // Phase one: the owned copy of the resource graph, references
    // remapped onto fresh indirect objects.
    let mut copier = Copier {
        document: &document,
        remap: HashMap::new(),
        queue: Vec::new(),
    };
    let resources_node = copier.copy(&resources, alloc)?;
    let resources_ref = match &resources_node {
        CopyNode::Dict(entries) if entries.is_empty() => None,
        CopyNode::Dict(_) => {
            let reference = alloc();
            copier.queue.push((reference, resources_node));
            Some(reference)
        }
        // A non-dictionary /Resources is malformed: an empty dict
        // replaces it (the figure still paints).
        _ => None,
    };
    // Phase two: the copied objects, then the form itself.
    for (reference, node) in &copier.queue {
        write_indirect(pdf, *reference, node);
    }
    // The law of every stream this crate writes: the content is
    // deflated at a fixed level (byte-deterministic, ADR-0017).
    let deflated = crate::render::deflate(&content);
    let mut form = pdf.form_xobject(id, &deflated);
    form.filter(pdf_writer::Filter::FlateDecode);
    form.bbox(bbox);
    if let Some(reference) = resources_ref {
        form.pair(Name(b"Resources"), reference);
    }
    Ok(bbox)
}

/// One copied object of the resource graph (phase one): an owned
/// tree whose references are already the fresh output `Ref`s.
enum CopyNode {
    Null,
    Boolean(bool),
    Integer(i32),
    Real(f32),
    Name(Vec<u8>),
    Str(Vec<u8>),
    Array(Vec<CopyNode>),
    Dict(Vec<(Vec<u8>, CopyNode)>),
    Reference(Ref),
    Stream {
        dict: Vec<(Vec<u8>, CopyNode)>,
        content: Vec<u8>,
    },
}

/// The phase-one copier: walks the lopdf graph, allocates the fresh
/// references, queues the indirect objects.
struct Copier<'a> {
    document: &'a lopdf::Document,
    remap: HashMap<ObjectId, Ref>,
    queue: Vec<(Ref, CopyNode)>,
}

impl Copier<'_> {
    /// Copies one object (law L5: a reference enters the map BEFORE
    /// the recursion, so a cycle resolves onto the in-progress
    /// object).
    fn copy(
        &mut self,
        object: &LObject,
        alloc: &mut dyn FnMut() -> Ref,
    ) -> Result<CopyNode, String> {
        match object {
            LObject::Null => Ok(CopyNode::Null),
            LObject::Boolean(value) => Ok(CopyNode::Boolean(*value)),
            LObject::Integer(value) => Ok(CopyNode::Integer(*value as i32)),
            LObject::Real(value) => Ok(CopyNode::Real(*value)),
            LObject::Name(name) => Ok(CopyNode::Name(name.clone())),
            LObject::String(bytes, _format) => Ok(CopyNode::Str(bytes.clone())),
            LObject::Array(items) => {
                let mut copied = Vec::with_capacity(items.len());
                for item in items {
                    copied.push(self.copy(item, alloc)?);
                }
                Ok(CopyNode::Array(copied))
            }
            LObject::Dictionary(dict) => {
                let mut copied = Vec::with_capacity(dict.len());
                for (key, value) in dict.iter() {
                    copied.push((key.clone(), self.copy(value, alloc)?));
                }
                Ok(CopyNode::Dict(copied))
            }
            LObject::Reference(object_id) => {
                if let Some(found) = self.remap.get(object_id) {
                    return Ok(CopyNode::Reference(*found));
                }
                let reference = alloc();
                self.remap.insert(*object_id, reference);
                let target = self
                    .document
                    .objects
                    .get(object_id)
                    .cloned()
                    .ok_or_else(|| format!("pdf: a dangling reference {object_id:?}"))?;
                let node = self.copy(&target, alloc)?;
                self.queue.push((reference, node));
                Ok(CopyNode::Reference(reference))
            }
            LObject::Stream(stream) => {
                // The raw copy: the bytes verbatim, every dict entry
                // except /Length (the writer's business).
                let mut dict = Vec::with_capacity(stream.dict.len());
                for (key, value) in stream.dict.iter() {
                    if key == b"Length" {
                        continue;
                    }
                    dict.push((key.clone(), self.copy(value, alloc)?));
                }
                Ok(CopyNode::Stream {
                    dict,
                    content: stream.content.clone(),
                })
            }
        }
    }
}

/// Phase two: writes one copied object as an indirect object of the
/// output.
fn write_indirect(pdf: &mut Pdf, reference: Ref, node: &CopyNode) {
    if let CopyNode::Stream { dict, content } = node {
        // Through the deref: the stream dictionary is the plain
        // dictionary of the writer.
        let mut stream = pdf.stream(reference, content);
        write_pairs(&mut stream, dict);
    } else {
        write_tree(pdf.indirect(reference), node);
    }
}

/// Writes one copied tree into an open writer slot: pure builder,
/// no other borrow alive.
fn write_tree(target: Obj, node: &CopyNode) {
    match node {
        CopyNode::Null => target.primitive(pdf_writer::Null),
        CopyNode::Boolean(value) => target.primitive(*value),
        CopyNode::Integer(value) => target.primitive(*value),
        CopyNode::Real(value) => target.primitive(*value),
        CopyNode::Name(name) => target.primitive(Name(name)),
        CopyNode::Str(bytes) => target.primitive(Str(bytes)),
        CopyNode::Reference(reference) => target.primitive(*reference),
        CopyNode::Array(items) => {
            let mut array = target.array();
            for item in items {
                write_tree(array.push(), item);
            }
        }
        CopyNode::Dict(pairs) => {
            let mut dict = target.dict();
            write_pairs(&mut dict, pairs);
        }
        CopyNode::Stream { .. } => unreachable!("streams write through write_indirect"),
    }
}

/// Writes the `(key, value)` pairs of a copied dictionary into an
/// open dictionary builder (also the stream dictionaries, through
/// the deref).
fn write_pairs(dict: &mut pdf_writer::Dict, pairs: &[(Vec<u8>, CopyNode)]) {
    for (key, value) in pairs {
        let slot = dict.insert(Name(key));
        write_tree(slot, value);
    }
}

/// Loads one embedded PDF: `pdf: ...` on any failure, the honest
/// channel prefix of law L2.
fn load(bytes: &[u8]) -> Result<lopdf::Document, String> {
    let document = lopdf::Document::load_from(bytes)
        .map_err(|error| format!("pdf: the document does not load ({error})"))?;
    if document.is_encrypted() {
        return Err("pdf: the document is encrypted".to_string());
    }
    Ok(document)
}

/// The first page of the document, `(page number, object id)`.
fn first_page(document: &lopdf::Document) -> Result<(u32, ObjectId), String> {
    document
        .get_pages()
        .iter()
        .next()
        .map(|(number, id)| (*number, *id))
        .ok_or_else(|| "pdf: the document has no pages".to_string())
}

/// The MediaBox of a page, inheritance resolved (law L3): a page
/// may inherit the box from its parents.
fn mediabox(document: &lopdf::Document, page: ObjectId) -> Result<Rect, String> {
    let box_object = inherited(document, page, b"MediaBox")
        .ok_or_else(|| "pdf: the page has no MediaBox".to_string())?;
    let LObject::Array(items) = box_object else {
        return Err("pdf: the MediaBox is not an array".to_string());
    };
    if items.len() != 4 {
        return Err("pdf: the MediaBox has the wrong arity".to_string());
    }
    let mut corners = [0f32; 4];
    for (index, item) in items.iter().enumerate() {
        corners[index] = match item {
            LObject::Integer(value) => *value as f32,
            LObject::Real(value) => *value,
            _ => return Err("pdf: the MediaBox has a bad corner".to_string()),
        };
    }
    Ok(Rect::new(corners[0], corners[1], corners[2], corners[3]))
}

/// Walks the page tree up for one inherited attribute (`MediaBox`,
/// `Resources`): the page's own value wins, then the parent chain.
fn inherited<'a>(document: &'a lopdf::Document, page: ObjectId, key: &[u8]) -> Option<&'a LObject> {
    let mut current = page;
    for _ in 0..MAX_TREE_DEPTH {
        let LObject::Dictionary(dict) = document.objects.get(&current)? else {
            return None;
        };
        if let Ok(value) = dict.get(key) {
            return Some(value);
        }
        let LObject::Reference(parent) = dict.get(b"Parent").ok()? else {
            return None;
        };
        current = *parent;
    }
    None
}

/// The decoded page content, concatenated and bounded (law L6):
/// only `/FlateDecode` (or an unfiltered stream), the budget
/// enforced against the SUM of the parts.
fn page_content(
    document: &lopdf::Document,
    page: ObjectId,
    budget: usize,
) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    for stream_id in document.get_page_contents(page) {
        let Some(LObject::Stream(stream)) = document.objects.get(&stream_id) else {
            continue;
        };
        match stream.dict.get(b"Filter").ok() {
            None => out.extend_from_slice(&stream.content),
            Some(LObject::Name(name)) if name == b"FlateDecode" => {
                if stream.dict.get(b"DecodeParms").is_ok() {
                    return Err("pdf: the content carries decode parms".to_string());
                }
                let mut inflater = flate2::read::ZlibDecoder::new(&stream.content[..]);
                let mut limited = inflater.by_ref().take((budget - out.len()) as u64);
                limited
                    .read_to_end(&mut out)
                    .map_err(|_| "pdf: the content does not inflate".to_string())?;
            }
            _ => return Err("pdf: the content carries an unknown filter".to_string()),
        }
        if out.len() > budget {
            return Err("pdf: the content exceeds the budget".to_string());
        }
    }
    Ok(out)
}
