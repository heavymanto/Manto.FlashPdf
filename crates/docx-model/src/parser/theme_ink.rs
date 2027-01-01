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

//! The ink a theme gives the shapes (law L-THEMEINK, R-29): the slice of
//! `word/theme/theme1.xml` behind an `a:schemeClr` and behind the
//! `a:fillRef` and the `a:lnRef` of a `wps:style`. A broken or missing
//! part gives no ink; `docx-styles` reports what is wrong with it.

use std::collections::BTreeMap;

use ooxml_pkg::Package;
use quick_xml::events::{BytesStart, Event};

use super::Scanner;
use super::ink::Ink;
use super::run::{line_cap, parse_vml_color};
use crate::Color;
use crate::line_dash::LineDash;

/// A color of the theme: its own, or (`None`) the one of the shape that
/// refers to it, then the modifiers of either.
#[derive(Debug, Default)]
struct Tone {
    own: Option<Color>,
    changes: Vec<(String, f64)>,
}

impl Tone {
    fn on(&self, color: Color) -> Color {
        let mut ink = Ink::new(self.own.unwrap_or(color));
        for (name, amount) in &self.changes {
            ink.modify(name, *amount);
        }
        ink.color()
    }
}

/// One `a:ln` of the theme.
#[derive(Debug, Default)]
struct ThemeLine {
    tone: Option<Tone>,
    width_tw: i32,
    dash: Option<LineDash>,
}

/// The colors, the fills and the lines of a theme.
#[derive(Debug, Default)]
pub(crate) struct ThemeInk {
    colors: BTreeMap<String, Color>,
    /// `None` for what is no plain color.
    fills: Vec<Option<Tone>>,
    lines: Vec<ThemeLine>,
}

/// The entry a 1-based reference names; past the end, the last one.
fn entry<T>(list: &[T], index: u32) -> Option<&T> {
    let at = usize::try_from(index).ok()?.checked_sub(1)?;
    list.get(at.min(list.len().checked_sub(1)?))
}

impl ThemeInk {
    /// Reads the theme of the package.
    pub(crate) fn read(package: &Package) -> Self {
        let read = || {
            let part = package.theme_part()?.name.clone();
            let bytes = package.read_part(&part).ok()?;
            Self::parse(std::str::from_utf8(&bytes).ok()?, part)
        };
        read().unwrap_or_default()
    }

    /// The color of an `a:schemeClr/@val`. Without a theme only the text
    /// and the background have one.
    pub(crate) fn color(&self, name: &str) -> Option<Color> {
        let slot = match name {
            "bg1" => "lt1",
            "tx1" => "dk1",
            "bg2" => "lt2",
            "tx2" => "dk2",
            other => other,
        };
        let level = |level: u8| Color {
            r: level,
            g: level,
            b: level,
        };
        self.colors.get(slot).copied().or(match slot {
            "lt1" => Some(level(255)),
            "dk1" => Some(level(0)),
            _ => None,
        })
    }

    /// The fill `a:fillRef/@idx` names, `None` when it is no plain color.
    pub(crate) fn fill(&self, index: u32, color: Color) -> Option<Color> {
        let tone = entry(&self.fills, index)?.as_ref()?;
        Some(tone.on(color))
    }

    /// The color, the width and the dashes of the line `a:lnRef/@idx` names.
    pub(crate) fn line(
        &self,
        index: u32,
        color: Color,
    ) -> Option<(Option<Color>, i32, Option<&LineDash>)> {
        let line = entry(&self.lines, index)?;
        let ink = line.tone.as_ref().map(|tone| tone.on(color));
        Some((ink, line.width_tw, line.dash.as_ref()))
    }

    fn parse(xml: &str, part: String) -> Option<Self> {
        let mut theme = Self::default();
        let mut scanner = Scanner::new(xml, part);
        let mut path: Vec<String> = Vec::new();
        loop {
            let event = scanner.next().ok()?;
            match &event {
                Event::Start(element) => {
                    theme.element(&scanner, element, &path)?;
                    path.push(element.name().as_ref().to_string());
                }
                Event::Empty(element) => theme.element(&scanner, element, &path)?,
                Event::End(_) => {
                    path.pop();
                }
                Event::Eof => return Some(theme),
                _ => {}
            }
        }
    }

    /// The color under construction at `path`, inside a fill or a line.
    fn tone(&mut self, path: &[String]) -> Option<&mut Tone> {
        let above = |back: usize| {
            let at = path.len().checked_sub(back)?;
            path.get(at).map(String::as_str)
        };
        match (above(1), above(2), above(3)) {
            (Some("a:solidFill"), Some("a:fillStyleLst"), _) => self.fills.last_mut()?.as_mut(),
            (Some("a:solidFill"), Some("a:ln"), Some("a:lnStyleLst")) => {
                self.lines.last_mut()?.tone.as_mut()
            }
            _ => None,
        }
    }

    /// Reads one element, `path` the open ones above it; `None` when it is
    /// malformed.
    fn element(
        &mut self,
        scanner: &Scanner<'_>,
        element: &BytesStart<'_>,
        path: &[String],
    ) -> Option<()> {
        let name = element.name();
        let name: &str = name.as_ref();
        let attribute = |name: &str| scanner.attribute(element, name).ok();
        let (parent, rest) = match path.split_last() {
            Some((parent, rest)) => (parent.as_str(), rest),
            None => ("", path),
        };
        let literal = match name {
            "a:srgbClr" => attribute("val")?,
            "a:sysClr" => attribute("lastClr")?,
            _ => None,
        }
        .and_then(|raw| parse_vml_color(&format!("#{raw}")));
        if rest.last().is_some_and(|above| above == "a:clrScheme") {
            if let (Some(color), Some(slot)) = (literal, parent.strip_prefix("a:")) {
                self.colors.insert(slot.to_string(), color);
            }
            return Some(());
        }
        match (parent, name) {
            ("a:fillStyleLst", name) => {
                let plain = name == "a:solidFill";
                self.fills.push(plain.then(Tone::default));
            }
            ("a:lnStyleLst", "a:ln") => {
                let width = attribute("w")?.and_then(|raw| raw.parse::<i64>().ok());
                self.lines.push(ThemeLine {
                    width_tw: width
                        .and_then(|emu| i32::try_from(emu / 635).ok())
                        .unwrap_or(0),
                    ..ThemeLine::default()
                });
            }
            ("a:ln", "a:solidFill") if rest.last().is_some_and(|at| at == "a:lnStyleLst") => {
                self.lines.last_mut()?.tone = Some(Tone::default());
            }
            ("a:ln", "a:prstDash") if rest.last().is_some_and(|at| at == "a:lnStyleLst") => {
                let preset = attribute("val")?;
                self.lines.last_mut()?.dash =
                    preset.and_then(|name| LineDash::preset(&name, line_cap(None)));
            }
            ("a:solidFill", _) => {
                let own = match name {
                    "a:schemeClr" => attribute("val")?.and_then(|name| self.color(&name)),
                    _ => literal,
                };
                if let Some(tone) = self.tone(path) {
                    tone.own = own;
                }
            }
            _ => {
                let value = attribute("val")?.and_then(|raw| raw.parse::<i32>().ok());
                if let (Some(value), Some(tone)) = (value, self.tone(rest)) {
                    let change = (name.to_string(), f64::from(value) / 100_000.0);
                    tone.changes.push(change);
                }
            }
        }
        Some(())
    }
}
