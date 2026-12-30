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

//! The styles that hide their text (law L-STYLEHIDDEN, R-48): the slice
//! of `word/styles.xml` the parser needs to drop hidden text, as it does
//! for a `w:vanish` on the run. The part belongs to `docx-styles`, which
//! reports what is wrong with it; here a broken one hides nothing.

use std::collections::BTreeMap;

use ooxml_pkg::Package;
use quick_xml::events::Event;

use super::{Scanner, on_off};

/// What a style declares of `w:vanish`, and where it inherits from.
#[derive(Debug, Default)]
struct Style {
    based_on: Option<String>,
    vanish: Option<bool>,
}

/// The styles of a document, by their id.
#[derive(Debug, Default)]
pub(crate) struct HiddenStyles {
    styles: BTreeMap<String, Style>,
    /// The paragraph style of the paragraphs that name none.
    default: Option<String>,
}

impl HiddenStyles {
    /// Reads the styles of the package, none at all from a missing or
    /// malformed part.
    pub(crate) fn read(package: &Package) -> Self {
        let read = || {
            let part = package.styles_part()?.name.clone();
            let bytes = package.read_part(&part).ok()?;
            Self::parse(std::str::from_utf8(&bytes).ok()?, part)
        };
        read().unwrap_or_default()
    }

    fn parse(xml: &str, part: String) -> Option<Self> {
        let mut hidden = Self::default();
        let mut scanner = Scanner::new(xml, part);
        let mut open: Option<(String, Style)> = None;
        // Only the `w:rPr` of the style itself: a table style carries one
        // more in each of its conditional formats.
        let mut inside: Vec<String> = Vec::new();
        loop {
            let event = scanner.next().ok()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    let name = element.name().as_ref().to_owned();
                    let parent = inside.last().map(String::as_str);
                    match (name.as_str(), parent, &mut open) {
                        ("w:style", _, _) => {
                            let id = scanner.attribute(&element, "w:styleId").ok()?;
                            let kind = scanner.attribute(&element, "w:type").ok()?;
                            let default = scanner.attribute(&element, "w:default").ok()?;
                            if kind.as_deref() == Some("paragraph")
                                && matches!(default.as_deref(), Some("1" | "true" | "on"))
                            {
                                hidden.default.clone_from(&id);
                            }
                            open = id.map(|id| (id, Style::default()));
                        }
                        ("w:basedOn", Some("w:style"), Some((_, style))) => {
                            style.based_on = scanner.attribute(&element, "w:val").ok()?;
                        }
                        ("w:vanish", Some("w:rPr"), Some((_, style)))
                            if inside.iter().rev().nth(1).is_some_and(|at| at == "w:style") =>
                        {
                            style.vanish = Some(on_off(&scanner, &element).ok()?);
                        }
                        _ => {}
                    }
                    if !empty {
                        inside.push(name);
                    }
                }
                Event::End(element) => {
                    inside.pop();
                    if element.name().as_ref() == "w:style"
                        && let Some((id, style)) = open.take()
                    {
                        hidden.styles.insert(id, style);
                    }
                }
                Event::Eof => return Some(hidden),
                _ => {}
            }
        }
    }

    /// What a style says of its text through the styles it is based on.
    fn vanish(&self, id: &str) -> Option<bool> {
        let mut next = Some(id);
        // No chain is longer than the number of the styles.
        for _ in 0..self.styles.len() {
            let style = self.styles.get(next?)?;
            if style.vanish.is_some() {
                return style.vanish;
            }
            next = style.based_on.as_deref();
        }
        None
    }

    /// Whether the style of a paragraph hides its text.
    pub(crate) fn hides_paragraph(&self, id: Option<&str>) -> bool {
        id.or(self.default.as_deref())
            .and_then(|id| self.vanish(id))
            .unwrap_or(false)
    }

    /// Whether the styles hide a run that says nothing itself. The style
    /// of the characters, whatever it declares, shows the text of a
    /// hidden paragraph.
    pub(crate) fn hides_run(&self, id: Option<&str>, paragraph_hidden: bool) -> bool {
        match id.and_then(|id| self.vanish(id)) {
            Some(hidden) => hidden && !paragraph_hidden,
            None => paragraph_hidden,
        }
    }
}
