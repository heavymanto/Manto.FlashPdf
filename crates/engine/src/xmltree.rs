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

//! A small XML tree for the drawing parts (charts and their overlay
//! shapes): these parts are read once, whole, and queried by path.
//! Names lose their prefix. The input is untrusted: the depth and the
//! node count are bounded, a malformed part answers `None`.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

const MAX_DEPTH: usize = 128;
const MAX_NODES: usize = 1_000_000;

#[derive(Debug, Clone, Default)]
pub(crate) struct Node {
    pub(crate) name: String,
    attributes: Vec<(String, String)>,
    pub(crate) children: Vec<Node>,
    pub(crate) text: String,
}

fn local(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

fn reference(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        other => {
            let digits = other.strip_prefix('#')?;
            let code = match digits.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => digits.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

impl Node {
    fn open(element: &BytesStart<'_>) -> Option<Node> {
        let mut attributes = Vec::new();
        for attribute in element.attributes() {
            let attribute = attribute.ok()?;
            let value = attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()?;
            attributes.push((
                local(attribute.key.as_ref()).to_string(),
                value.into_owned(),
            ));
        }
        Some(Node {
            name: local(element.name().as_ref()).to_string(),
            attributes,
            ..Node::default()
        })
    }

    /// Parses one part into its root element.
    pub(crate) fn parse(bytes: &[u8]) -> Option<Node> {
        // XML folds every line end into a line feed.
        let text = std::str::from_utf8(bytes).ok()?.replace("\r\n", "\n");
        let mut reader = Reader::from_str(text.trim_start_matches('\u{feff}'));
        let mut stack = vec![Node::default()];
        let mut nodes = 0usize;
        loop {
            match reader.read_event().ok()? {
                Event::Start(element) => {
                    nodes += 1;
                    if stack.len() > MAX_DEPTH || nodes > MAX_NODES {
                        return None;
                    }
                    stack.push(Node::open(&element)?);
                }
                Event::Empty(element) => {
                    nodes += 1;
                    let node = Node::open(&element)?;
                    stack.last_mut()?.children.push(node);
                }
                Event::End(_) => {
                    let node = stack.pop()?;
                    stack.last_mut()?.children.push(node);
                }
                Event::Text(content) => stack.last_mut()?.text.push_str(&content),
                Event::CData(content) => stack.last_mut()?.text.push_str(&content),
                Event::GeneralRef(name) => stack.last_mut()?.text.extend(reference(&name)),
                Event::Eof => break,
                _ => {}
            }
        }
        if stack.len() != 1 {
            return None;
        }
        stack.pop()?.children.into_iter().next()
    }

    pub(crate) fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|node| node.name == name)
    }

    pub(crate) fn all<'n>(&'n self, name: &'n str) -> impl Iterator<Item = &'n Node> {
        self.children.iter().filter(move |node| node.name == name)
    }

    pub(crate) fn at(&self, path: &[&str]) -> Option<&Node> {
        path.iter().try_fold(self, |node, name| node.child(name))
    }

    pub(crate) fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The `val` attribute of a child element.
    pub(crate) fn val(&self, name: &str) -> Option<&str> {
        self.child(name)?.attribute("val")
    }

    /// The `val` of a child as a finite number.
    pub(crate) fn number(&self, name: &str) -> Option<f64> {
        finite(self.val(name)?)
    }

    /// An on/off child: a missing `val` means on.
    pub(crate) fn flag(&self, name: &str) -> Option<bool> {
        let value = self.child(name)?.attribute("val").unwrap_or("1");
        Some(value == "1" || value == "true")
    }
}

/// A number the drawing arithmetic can carry safely.
pub(crate) fn finite(text: &str) -> Option<f64> {
    let value: f64 = text.trim().parse().ok()?;
    (value.is_finite() && value.abs() < 1e15).then_some(value)
}
