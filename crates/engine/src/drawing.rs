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

//! The DrawingML vocabulary the chart figures share: theme colors,
//! lines, text styles and paragraphs, and the ruler that measures text
//! before it is placed (laws L-CHART and L-FIGURE).

use fonts::FontStore;
use pdf_out::Color;
use shaping::Shaper;

use crate::EngineError;
use crate::compose::FontTable;
use crate::figure::{Figure, HAnchor, Point, Text, TextSize, VAnchor, shape_line};
use crate::xmltree::{Node, finite};

/// EMU per point.
pub(crate) const EMU: f64 = 12_700.0;

/// The colors and the two font slots of the document theme.
#[derive(Debug, Clone, Default)]
pub(crate) struct Theme {
    colors: Vec<(String, Color)>,
    major: Option<String>,
    minor: Option<String>,
}

pub(crate) fn hex(text: &str) -> Option<Color> {
    let value = u32::from_str_radix(text, 16)
        .ok()
        .filter(|_| text.len() == 6)?;
    let channel = |shift: u32| f64::from((value >> shift) & 0xFF) / 255.0;
    Some(Color {
        r: channel(16),
        g: channel(8),
        b: channel(0),
    })
}

impl Theme {
    pub(crate) fn parse(bytes: &[u8]) -> Theme {
        let Some(root) = Node::parse(bytes) else {
            return Theme::default();
        };
        let mut theme = Theme::default();
        if let Some(scheme) = root.at(&["themeElements", "clrScheme"]) {
            for slot in &scheme.children {
                let color = slot.child("srgbClr").and_then(|c| c.attribute("val"));
                let system = slot.child("sysClr").and_then(|c| c.attribute("lastClr"));
                if let Some(color) = color.or(system).and_then(hex) {
                    theme.colors.push((slot.name.clone(), color));
                }
            }
        }
        let face = |slot: &str| {
            root.at(&["themeElements", "fontScheme", slot, "latin"])?
                .attribute("typeface")
                .filter(|name| !name.is_empty())
                .map(str::to_string)
        };
        theme.major = face("majorFont");
        theme.minor = face("minorFont");
        theme
    }

    fn slot(&self, name: &str) -> Option<Color> {
        let name = match name {
            "tx1" => "dk1",
            "bg1" => "lt1",
            "tx2" => "dk2",
            "bg2" => "lt2",
            other => other,
        };
        self.colors
            .iter()
            .find(|(slot, _)| slot == name)
            .map(|&(_, color)| color)
            .or(match name {
                "dk1" => Some(Color::default()),
                "lt1" => hex("FFFFFF"),
                _ => None,
            })
    }

    /// The color of series or slice number `index` (the accents).
    pub(crate) fn accent(&self, index: usize) -> Color {
        const OFFICE: [&str; 6] = ["4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47"];
        self.slot(&format!("accent{}", index % 6 + 1))
            .or_else(|| hex(OFFICE[index % 6]))
            .unwrap_or_default()
    }

    fn family(&self, name: &str) -> Option<String> {
        match name {
            "+mn-lt" => self.minor.clone(),
            "+mj-lt" => self.major.clone(),
            "" => None,
            other => Some(other.to_string()),
        }
    }

    /// The color element inside `parent` with its modifiers.
    fn color(&self, parent: &Node) -> Option<Color> {
        let (node, mut color) = parent.children.iter().find_map(|node| {
            let value = node.attribute("val").unwrap_or_default();
            let color = match node.name.as_str() {
                "srgbClr" => hex(value),
                "schemeClr" => self.slot(value),
                "sysClr" => node.attribute("lastClr").and_then(hex),
                "prstClr" => match value {
                    "white" => hex("FFFFFF"),
                    "black" => hex("000000"),
                    _ => None,
                },
                _ => None,
            }?;
            Some((node, color))
        })?;
        for change in &node.children {
            let Some(amount) = change.attribute("val").and_then(finite) else {
                continue;
            };
            let amount = amount / 100_000.0;
            color = match change.name.as_str() {
                "lumMod" => luminance(color, |l| l * amount),
                "lumOff" => luminance(color, |l| l + amount),
                "shade" => blend(color, 0.0, amount),
                "tint" => blend(color, 1.0, amount),
                _ => color,
            };
        }
        Some(color)
    }

    /// The fill a shape properties node declares: `None` when it says
    /// nothing, `Some(None)` for an explicit `noFill`.
    pub(crate) fn fill(&self, properties: Option<&Node>) -> Option<Option<Color>> {
        let node = properties?;
        if node.child("noFill").is_some() {
            return Some(None);
        }
        if let Some(solid) = node.child("solidFill") {
            return Some(self.color(solid));
        }
        // A gradient reads as its first stop (declared lacuna).
        let stop = node.at(&["gradFill", "gsLst", "gs"])?;
        Some(self.color(stop))
    }

    /// The outline of a shape properties node, `fallback` filling what
    /// it leaves open.
    pub(crate) fn line(
        &self,
        properties: Option<&Node>,
        fallback: Option<(Color, f64)>,
    ) -> Option<(Color, f64)> {
        let Some(line) = properties.and_then(|node| node.child("ln")) else {
            return fallback;
        };
        let width = line
            .attribute("w")
            .and_then(finite)
            .map(|emu| (emu / EMU).clamp(0.0, 200.0))
            .or(fallback.map(|(_, width)| width))
            .unwrap_or(0.75);
        match self.fill(Some(line)) {
            Some(color) => color.map(|color| (color, width)),
            None => fallback.map(|(color, _)| (color, width)),
        }
    }
}

fn blend(color: Color, target: f64, keep: f64) -> Color {
    let mix = |channel: f64| (channel * keep + target * (1.0 - keep)).clamp(0.0, 1.0);
    Color {
        r: mix(color.r),
        g: mix(color.g),
        b: mix(color.b),
    }
}

/// Changes the HSL luminance of a color, hue and saturation kept.
fn luminance(color: Color, change: impl Fn(f64) -> f64) -> Color {
    let Color { r, g, b } = color;
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let (light, range) = ((high + low) / 2.0, high - low);
    let (mut hue, mut saturation) = (0.0, 0.0);
    if range > 0.0 {
        saturation = range / (1.0 - (2.0 * light - 1.0).abs()).max(1e-9);
        hue = if high == r {
            ((g - b) / range).rem_euclid(6.0)
        } else if high == g {
            (b - r) / range + 2.0
        } else {
            (r - g) / range + 4.0
        };
    }
    let light = change(light).clamp(0.0, 1.0);
    let chroma = (1.0 - (2.0 * light - 1.0).abs()) * saturation.min(1.0);
    let second = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
    let (r, g, b) = match hue as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let base = light - chroma / 2.0;
    let seat = |channel: f64| (channel + base).clamp(0.0, 1.0);
    Color {
        r: seat(r),
        g: seat(g),
        b: seat(b),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TextStyle {
    pub(crate) size: f64,
    pub(crate) bold: bool,
    italic: bool,
    color: Color,
    family: String,
    /// The language the text declares, when its words can be divided.
    language: Option<shaping::HyphenLanguage>,
}

impl TextStyle {
    pub(crate) fn base(theme: &Theme) -> TextStyle {
        TextStyle {
            size: 10.0,
            bold: false,
            italic: false,
            color: Color::default(),
            family: theme.minor.clone().unwrap_or_else(|| "Calibri".into()),
            language: None,
        }
    }

    /// Overlays one `a:rPr` / `a:defRPr`.
    fn with(mut self, properties: Option<&Node>, theme: &Theme) -> TextStyle {
        let Some(node) = properties else { return self };
        let flag = |name: &str| node.attribute(name).map(|v| v == "1" || v == "true");
        if let Some(size) = node.attribute("sz").and_then(finite) {
            self.size = (size / 100.0).clamp(1.0, 400.0);
        }
        self.bold = flag("b").unwrap_or(self.bold);
        if let Some(tag) = node.attribute("lang") {
            self.language = shaping::HyphenLanguage::of_tag(tag);
        }
        self.italic = flag("i").unwrap_or(self.italic);
        if let Some(color) = theme.fill(Some(node)).flatten() {
            self.color = color;
        }
        if let Some(family) = node
            .child("latin")
            .and_then(|latin| latin.attribute("typeface"))
            .and_then(|name| theme.family(name))
        {
            self.family = family;
        }
        self
    }

    /// Overlays the default run properties of a `c:txPr`.
    pub(crate) fn with_block(self, block: Option<&Node>, theme: &Theme) -> TextStyle {
        self.with(block.and_then(|b| b.at(&["p", "pPr", "defRPr"])), theme)
    }
}

pub(crate) type Span = (String, TextStyle);
/// The two sides of a divided word.
type Halves = (Vec<Span>, Vec<Span>);

/// One paragraph: its alignment and its styled spans.
#[derive(Debug, Clone)]
pub(crate) struct Paragraph {
    pub(crate) align: HAnchor,
    pub(crate) spans: Vec<Span>,
}

/// The paragraphs of a rich text body.
pub(crate) fn paragraphs(body: &Node, base: &TextStyle, theme: &Theme) -> Vec<Paragraph> {
    body.all("p")
        .map(|paragraph| {
            let properties = paragraph.child("pPr");
            let style = base
                .clone()
                .with(properties.and_then(|p| p.child("defRPr")), theme);
            let spans = paragraph
                .children
                .iter()
                .filter(|node| node.name == "r" || node.name == "fld")
                .filter_map(|run| {
                    let style = style.clone().with(run.child("rPr"), theme);
                    // `cap="all"` does not show: measured on L5-225.
                    Some((run.child("t")?.text.clone(), style))
                })
                .collect();
            Paragraph {
                align: match properties.and_then(|p| p.attribute("algn")) {
                    Some("ctr") => HAnchor::Center,
                    Some("r") => HAnchor::Right,
                    _ => HAnchor::Left,
                },
                spans,
            }
        })
        .collect()
}

/// Adds the pieces of a word to a line, joined to the span they go on from.
fn join(line: &mut Vec<Span>, word: Vec<Span>) {
    for (text, style) in word {
        match line.last_mut() {
            Some((open, last)) if *last == style => open.push_str(&text),
            _ => line.push((text, style)),
        }
    }
}

/// Measures text with the very fonts that will draw it.
pub(crate) struct Ruler<'a> {
    pub(crate) store: &'a FontStore,
    pub(crate) shaper: &'a Shaper,
    pub(crate) table: FontTable,
}

/// The width, the ascent and the descent of a line, in points.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Extent {
    pub(crate) width: f64,
    pub(crate) ascent: f64,
    descent: f64,
}

impl Extent {
    pub(crate) fn height(self) -> f64 {
        self.ascent + self.descent
    }
}

impl Ruler<'_> {
    pub(crate) fn span(&mut self, text: &str, style: &TextStyle) -> Result<Extent, EngineError> {
        let (face, font) =
            self.table
                .select(self.store, &style.family, style.bold, style.italic)?;
        let metrics = self.table.face_metrics(font);
        let upem = f64::from(metrics.units_per_em.max(1));
        let shaped = shape_line(self.shaper, text, face, style.size)?;
        Ok(Extent {
            width: (0..shaped.glyph_count())
                .map(|index| shaped.glyph(index).advance_pt)
                .sum(),
            // The line gap stays out: measured on Calibri, Arial, Times.
            ascent: f64::from(metrics.hhea.ascender) / upem * style.size,
            descent: f64::from(-metrics.hhea.descender) / upem * style.size,
        })
    }

    pub(crate) fn line(&mut self, spans: &[Span]) -> Result<Extent, EngineError> {
        let mut total = Extent::default();
        for (text, style) in spans {
            let one = self.span(text, style)?;
            total.width += one.width;
            total.ascent = total.ascent.max(one.ascent);
            total.descent = total.descent.max(one.descent);
        }
        Ok(total)
    }

    /// Breaks the spans into lines no wider than `width`, at spaces.
    pub(crate) fn wrap(
        &mut self,
        spans: &[Span],
        width: f64,
    ) -> Result<Vec<Vec<Span>>, EngineError> {
        let mut lines: Vec<Vec<Span>> = vec![Vec::new()];
        let mut used = 0.0;
        for (text, style) in spans {
            // A new span never joins the text of the one before.
            let mut joined = false;
            for word in text.split_inclusive([' ', '\n']) {
                let bare = word.trim_end_matches([' ', '\n']);
                let ink = self.span(bare, style)?.width;
                if used > 0.0 && used + ink > width {
                    lines.push(Vec::new());
                    used = 0.0;
                    joined = false;
                }
                let line = lines.last_mut().expect("one line is always open");
                let kept = word.trim_end_matches('\n');
                match line.last_mut().filter(|_| joined) {
                    Some((open, _)) => open.push_str(kept),
                    None => line.push((kept.to_string(), style.clone())),
                }
                joined = true;
                used += self.span(kept, style)?.width;
                if word.ends_with('\n') {
                    lines.push(Vec::new());
                    used = 0.0;
                    joined = false;
                }
            }
        }
        for line in &mut lines {
            if let Some((text, _)) = line.last_mut() {
                let end = text.trim_end().len();
                text.truncate(end);
            }
        }
        lines.retain(|line| !line.is_empty());
        Ok(lines)
    }

    /// Breaks the spans of a chart title into lines no wider than `width`,
    /// at spaces and within the words their language divides (law
    /// L-CHARTHYPHEN, R-47).
    pub(crate) fn wrap_title(
        &mut self,
        spans: &[Span],
        width: f64,
    ) -> Result<Vec<Vec<Span>>, EngineError> {
        let mut words: Vec<Vec<Span>> = vec![Vec::new()];
        for (text, style) in spans {
            for piece in text.split_inclusive([' ', '\n']) {
                let word = words.last_mut().expect("one word is always open");
                word.push((piece.to_string(), style.clone()));
                if piece.ends_with([' ', '\n']) {
                    words.push(Vec::new());
                }
            }
        }
        let mut lines: Vec<Vec<Span>> = vec![Vec::new()];
        let mut used = 0.0;
        for mut word in words {
            let closes = word.last().is_some_and(|(text, _)| text.ends_with('\n'));
            loop {
                let mut ink = 0.0;
                for (text, style) in &word {
                    let bare = text.trim_end_matches([' ', '\n']);
                    ink += self.span(bare, style)?.width;
                }
                if used + ink <= width {
                    break;
                }
                if let Some((head, tail)) = self.divide(&word, width - used)? {
                    join(lines.last_mut().expect("a line is open"), head);
                    word = tail;
                } else if used <= 0.0 {
                    break;
                }
                lines.push(Vec::new());
                used = 0.0;
            }
            for (text, _) in &mut word {
                text.truncate(text.trim_end_matches('\n').len());
            }
            for (text, style) in &word {
                used += self.span(text, style)?.width;
            }
            join(lines.last_mut().expect("a line is open"), word);
            if closes {
                lines.push(Vec::new());
                used = 0.0;
            }
        }
        for line in &mut lines {
            if let Some((text, _)) = line.last_mut() {
                text.truncate(text.trim_end().len());
            }
        }
        lines.retain(|line| !line.is_empty());
        Ok(lines)
    }

    /// Divides a word at the last place that leaves its head, with the
    /// hyphen, within `room`.
    fn divide(&mut self, word: &[Span], room: f64) -> Result<Option<Halves>, EngineError> {
        let Some(language) = word.first().and_then(|(_, style)| style.language) else {
            return Ok(None);
        };
        let whole: String = word.iter().map(|(text, _)| text.as_str()).collect();
        let whole = whole.trim_end();
        if whole.contains("://") || whole.starts_with("www.") {
            return Ok(None);
        }
        for place in language.divisions(whole).into_iter().rev() {
            let (mut head, mut tail) = (Vec::new(), Vec::new());
            let mut left = place;
            for (text, style) in word {
                let (before, after) = text.split_at(left.min(text.len()));
                left -= before.len();
                if !before.is_empty() {
                    head.push((before.to_string(), style.clone()));
                }
                if !after.is_empty() {
                    tail.push((after.to_string(), style.clone()));
                }
            }
            if let Some((text, _)) = head.last_mut() {
                text.push('-');
            }
            let mut ink = 0.0;
            for (text, style) in &head {
                ink += self.span(text, style)?.width;
            }
            if ink <= room {
                return Ok(Some((head, tail)));
            }
        }
        Ok(None)
    }

    /// Draws one line of spans anchored at `at`, on its baseline.
    pub(crate) fn draw(
        &mut self,
        figure: &mut Figure,
        spans: &[Span],
        at: Point,
        align: HAnchor,
        upward: bool,
    ) -> Result<(), EngineError> {
        let mut along = match align {
            HAnchor::Left => 0.0,
            HAnchor::Center => -self.line(spans)?.width / 2.0,
            HAnchor::Right => -self.line(spans)?.width,
        };
        for (text, style) in spans {
            figure.text(Text {
                value: text.clone(),
                at: if upward {
                    (at.0, at.1 - along)
                } else {
                    (at.0 + along, at.1)
                },
                h: HAnchor::Left,
                v: VAnchor::Baseline,
                size: TextSize::Em(style.size),
                family: style.family.clone(),
                bold: style.bold,
                italic: style.italic,
                underline: false,
                color: style.color,
                upward,
                background: None,
                advances: None,
            });
            along += self.span(text, style)?.width;
        }
        Ok(())
    }

    /// Draws paragraphs downward from `top`, wrapped at `width` when
    /// one is given.
    pub(crate) fn block(
        &mut self,
        figure: &mut Figure,
        paragraphs: &[Paragraph],
        (left, right): (f64, f64),
        mut top: f64,
        wrap: bool,
    ) -> Result<(), EngineError> {
        let width = if wrap { right - left } else { f64::MAX };
        for paragraph in paragraphs {
            for line in self.wrap(&paragraph.spans, width)? {
                let extent = self.line(&line)?;
                let x = match paragraph.align {
                    HAnchor::Left => left,
                    HAnchor::Center => (left + right) / 2.0,
                    HAnchor::Right => right,
                };
                let at = (x, top + extent.ascent);
                self.draw(figure, &line, at, paragraph.align, false)?;
                top += extent.height();
            }
        }
        Ok(())
    }
}
