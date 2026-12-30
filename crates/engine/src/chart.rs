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

//! The DrawingML chart renderer (law L-CHART): the cached data of a
//! `c:chartSpace` drawn onto a [`Figure`]. Kinds: bar and column
//! (clustered, stacked, percent), line, area, scatter, pie, doughnut;
//! the 3-D variants draw flat. The page proportions are measured on
//! LibreOffice 26.2.6.3 output (L5-207, L5-212, L5-225, L5-231):
//! outer margins 2% of the page, tick marks 1.5 mm, labels 1 mm from
//! their axis, a pie with outer labels at 70% of the free height.
//!
//! Declared lacunae: secondary axes, dashes, trend lines, logarithmic
//! and date axes, data tables.

use docx_model::{LineCap, LineDash};
use pdf_out::Color;

use crate::EngineError;
use crate::drawing::{EMU, Extent, Paragraph, Ruler, Span, TextStyle, Theme, hex, paragraphs};
use crate::figure::{Figure, HAnchor, Point, Subpath};
use crate::xmltree::{Node, finite};

/// The length of an axis tick mark: 1.5 mm.
const TICK: f64 = 4.25;
/// The air between an axis and its labels: 1 mm.
const GAP: f64 = 2.83;
/// The inner air of a title box.
const PAD: f64 = 3.8;
/// The length of the line before a legend name: 8 mm at any size.
const LINE_KEY: f64 = 22.68;
/// The cached points kept per series.
const MAX_POINTS: usize = 100_000;

/// A parsed chart part with everything its drawing needs.
#[derive(Debug, Clone)]
pub(crate) struct Chart {
    root: Node,
    shapes: Option<Node>,
    theme: Theme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Bar,
    Line,
    Area,
    Scatter,
    Pie,
}

fn kind_of(name: &str) -> Option<Kind> {
    Some(match name {
        "barChart" | "bar3DChart" => Kind::Bar,
        "lineChart" | "line3DChart" => Kind::Line,
        "areaChart" | "area3DChart" => Kind::Area,
        "scatterChart" => Kind::Scatter,
        "pieChart" | "pie3DChart" | "doughnutChart" => Kind::Pie,
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Rect {
    /// The rectangle between two opposite corners.
    fn span(a: Point, b: Point) -> Rect {
        Rect {
            left: a.0.min(b.0),
            top: a.1.min(b.1),
            right: a.0.max(b.0),
            bottom: a.1.max(b.1),
        }
    }
    fn width(self) -> f64 {
        self.right - self.left
    }
    fn height(self) -> f64 {
        self.bottom - self.top
    }
    fn centre(self) -> Point {
        (
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        )
    }
    fn path(self) -> Vec<Subpath> {
        polygon(vec![
            (self.left, self.top),
            (self.right, self.top),
            (self.right, self.bottom),
            (self.left, self.bottom),
        ])
    }
}

fn polygon(points: Vec<Point>) -> Vec<Subpath> {
    vec![Subpath {
        points,
        closed: true,
    }]
}

fn open(points: Vec<Point>) -> Vec<Subpath> {
    vec![Subpath {
        points,
        closed: false,
    }]
}

/// The cached points of a `c:cat`, `c:val`, `c:xVal`...: literal or
/// referenced, indexed, holes kept; then their format code.
fn cache(node: Option<&Node>) -> (Vec<Option<String>>, Option<String>) {
    let source = node.and_then(|node| {
        node.children
            .iter()
            .find_map(|child| match child.name.as_str() {
                "strLit" | "numLit" => Some(child),
                "strRef" => child.child("strCache"),
                "numRef" => child.child("numCache"),
                // The innermost level of a grouped category axis.
                "multiLvlStrRef" => child.at(&["multiLvlStrCache", "lvl"]),
                _ => None,
            })
    });
    let Some(source) = source else {
        return (Vec::new(), None);
    };
    let index = |pt: &Node| pt.attribute("idx").and_then(|i| i.parse::<usize>().ok());
    let last = source.all("pt").filter_map(index).max();
    let count = source
        .number("ptCount")
        .map_or(0, |count| count.max(0.0) as usize)
        .max(last.map_or(0, |last| last.saturating_add(1)));
    let mut values = vec![None; count.min(MAX_POINTS)];
    for pt in source.all("pt") {
        if let Some(slot) = index(pt).and_then(|index| values.get_mut(index)) {
            *slot = pt.child("v").map(|v| v.text.clone());
        }
    }
    let format = source.child("formatCode").map(|node| node.text.clone());
    (values, format)
}

struct Series<'c> {
    node: &'c Node,
    index: usize,
    name: String,
    values: Vec<Option<f64>>,
    xs: Vec<Option<f64>>,
    format: Option<String>,
}

struct Plot<'c> {
    kind: Kind,
    node: &'c Node,
    series: Vec<Series<'c>>,
}

/// One row of the legend.
struct Entry {
    name: String,
    key: Key,
}

/// The sign before a legend name: a filled box, or a line and its marker.
enum Key {
    Box(Color),
    Line(
        Option<(Color, f64)>,
        Option<LineDash>,
        Option<(String, Color)>,
    ),
}

/// One axis: the numeric range it spans and how it reads.
struct Axis<'c> {
    node: Option<&'c Node>,
    min: f64,
    max: f64,
    step: f64,
    reversed: bool,
    horizontal: bool,
    /// Category names; empty on a value axis.
    names: Vec<String>,
}

impl Axis<'_> {
    fn shown(&self) -> bool {
        self.node
            .is_some_and(|node| node.flag("delete") != Some(true))
    }

    /// The page coordinate of a value.
    fn seat(&self, value: f64, plot: Rect) -> f64 {
        let span = (self.max - self.min).max(1e-300);
        let mut part = ((value - self.min) / span).clamp(0.0, 1.0);
        if self.reversed {
            part = 1.0 - part;
        }
        if self.horizontal {
            plot.left + part * plot.width()
        } else {
            plot.bottom - part * plot.height()
        }
    }

    fn ticks(&self) -> Vec<f64> {
        let count = ((self.max - self.min) / self.step + 1e-6)
            .floor()
            .clamp(0.0, 1000.0) as usize;
        (0..=count)
            .map(|index| self.min + self.step * index as f64)
            .collect()
    }

    /// The label texts and the axis values they sit at.
    fn labels(&self, style: &NumberStyle) -> Vec<(f64, String)> {
        if self.names.is_empty() {
            self.ticks()
                .into_iter()
                .map(|value| (value, style.show(value)))
                .collect()
        } else {
            self.names
                .iter()
                .enumerate()
                .map(|(index, name)| (index as f64 + 0.5, name.clone()))
                .collect()
        }
    }

    fn label_side(&self) -> &str {
        self.node
            .and_then(|node| node.val("tickLblPos"))
            .unwrap_or("nextTo")
    }

    /// How far the tick marks reach toward the labels.
    fn outer_tick(&self) -> f64 {
        match self.node.and_then(|node| node.val("majorTickMark")) {
            Some("none" | "in") => 0.0,
            _ => TICK,
        }
    }
}

/// How the numbers read: format code plus decimal mark.
struct NumberStyle {
    code: String,
    comma: bool,
}

impl NumberStyle {
    fn show(&self, value: f64) -> String {
        let code = self.code.split(';').next().unwrap_or_default();
        let general = code.is_empty() || code == "General" || !code.contains(['0', '#']);
        let mut text = if general {
            // Ten significant digits, no trailing noise.
            let digits = 9 - value.abs().max(1e-9).log10().floor() as i32;
            let rounded = format!("{:.*}", digits.clamp(0, 12) as usize, value);
            if rounded.contains('.') {
                rounded
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_string()
            } else {
                rounded
            }
        } else {
            let percent = code.contains('%');
            let decimals = code.split_once('.').map_or(0, |(_, tail)| {
                tail.chars().take_while(|c| *c == '0').count().min(12)
            });
            let value = if percent { value * 100.0 } else { value };
            let mut text = format!("{value:.decimals$}");
            if code.contains(",#") || code.contains(",0") {
                let start = usize::from(text.starts_with('-'));
                let mut at = text.find('.').unwrap_or(text.len());
                while at > start + 3 {
                    at -= 3;
                    // A stand-in until the decimal mark is settled.
                    text.insert(at, '\u{1}');
                }
            }
            if percent {
                text.push('%');
            }
            text
        };
        if text == "-0" {
            text = "0".to_string();
        }
        if self.comma {
            text.replace('.', ",").replace('\u{1}', ".")
        } else {
            text.replace('\u{1}', ",")
        }
    }
}

/// The range and a round step: at most ten intervals, `room` points
/// for each label.
fn nice(range: (f64, f64), length: f64, room: f64, declared: Option<&Node>) -> (f64, f64, f64) {
    let bound = |name: &str| declared?.child("scaling")?.number(name);
    let (fixed_low, fixed_high) = (bound("min"), bound("max"));
    let low = fixed_low.unwrap_or(range.0);
    let mut high = fixed_high.unwrap_or(range.1);
    if high <= low {
        high = low + low.abs().max(1.0);
    }
    let cells = (length / room.max(1.0)).floor().clamp(1.0, 10.0);
    let step = declared
        .and_then(|node| node.number("majorUnit"))
        .filter(|step| *step > 0.0 && (high - low) / step < 1000.0)
        .unwrap_or_else(|| {
            let mut decade = 10f64.powf(((high - low) / cells).log10().floor());
            loop {
                for factor in [1.0, 2.0, 5.0] {
                    let step = decade * factor;
                    let from = (low / step + 1e-9).floor();
                    let to = (high / step - 1e-9).ceil();
                    // One interval always does: the loop ends.
                    if to - from <= cells || step > (high - low) * 20.0 {
                        return step;
                    }
                }
                decade *= 10.0;
            }
        });
    let min = fixed_low.unwrap_or_else(|| (low / step + 1e-9).floor() * step);
    let max = fixed_high.unwrap_or_else(|| (high / step - 1e-9).ceil() * step);
    // A value that reaches the last tick gains one more interval.
    let full = fixed_high.is_none() && range.1 > 0.0 && (max - range.1).abs() < step * 1e-6;
    let max = if full && max / step < 9.5 {
        max + step
    } else {
        max
    };
    (min, max.max(min + step * 1e-3), step)
}

impl Chart {
    /// Reads a chart part; the error is the honest reason.
    pub(crate) fn parse(
        bytes: &[u8],
        shapes: Option<&[u8]>,
        theme: Theme,
    ) -> Result<Chart, String> {
        let root = Node::parse(bytes).ok_or("chart: the part does not parse")?;
        let area = root
            .at(&["chart", "plotArea"])
            .ok_or("chart: no plot area")?;
        let mut plots = 0;
        for node in area.children.iter().filter(|n| n.name.ends_with("Chart")) {
            if kind_of(&node.name).is_none() {
                return Err(format!("chart: {} is not supported", node.name));
            }
            plots += 1;
        }
        if plots == 0 {
            return Err("chart: no plot".to_string());
        }
        Ok(Chart {
            shapes: shapes.and_then(Node::parse),
            root,
            theme,
        })
    }

    fn plots(&self) -> Vec<Plot<'_>> {
        let Some(area) = self.root.at(&["chart", "plotArea"]) else {
            return Vec::new();
        };
        let mut order = 0;
        let mut plots = Vec::new();
        for node in &area.children {
            let Some(kind) = kind_of(&node.name) else {
                continue;
            };
            let mut series = Vec::new();
            for ser in node.all("ser") {
                series.push(read_series(ser, order));
                order += 1;
            }
            plots.push(Plot { kind, node, series });
        }
        plots
    }

    /// Draws the chart into a `width` x `height` point figure.
    pub(crate) fn draw(
        &self,
        width: f64,
        height: f64,
        ruler: &mut Ruler<'_>,
    ) -> Result<Figure, EngineError> {
        let mut painter = Painter {
            chart: self,
            figure: Figure::new(width, height),
            ruler,
            base: TextStyle::base(&self.theme).with_block(self.root.child("txPr"), &self.theme),
            page: Rect::span((0.0, 0.0), (width, height)),
            comma: !self.root.val("lang").unwrap_or("en").starts_with("en"),
        };
        painter.paint()?;
        Ok(painter.figure)
    }
}

fn read_series(node: &Node, order: usize) -> Series<'_> {
    let numbers = |list: Vec<Option<String>>| {
        list.into_iter()
            .map(|v| v.as_deref().and_then(finite))
            .collect::<Vec<_>>()
    };
    let tx = node.child("tx");
    let name = tx
        .and_then(|tx| tx.child("v"))
        .map(|v| v.text.clone())
        .or_else(|| cache(tx).0.into_iter().flatten().next())
        .unwrap_or_default();
    let (values, format) = cache(node.child("val").or(node.child("yVal")));
    let values = numbers(values);
    let mut xs = numbers(cache(node.child("xVal")).0);
    if xs.iter().all(Option::is_none) {
        xs = (0..values.len()).map(|i| Some(i as f64 + 1.0)).collect();
    }
    Series {
        node,
        index: node.number("idx").map_or(order, |i| i.max(0.0) as usize),
        name,
        values,
        xs,
        format,
    }
}

struct Painter<'c, 'r, 's> {
    chart: &'c Chart,
    figure: Figure,
    ruler: &'r mut Ruler<'s>,
    base: TextStyle,
    page: Rect,
    comma: bool,
}

impl<'c> Painter<'c, '_, '_> {
    fn paint(&mut self) -> Result<(), EngineError> {
        let theme = &self.chart.theme;
        let root = &self.chart.root;
        let page = self.page;
        let frame = root.child("spPr");
        if let Some(color) = theme.fill(frame).unwrap_or(hex("FFFFFF")) {
            self.figure.fill(page.path(), color);
        }
        let grey = hex("D9D9D9").map(|color| (color, 0.75));
        if let Some((color, width)) = theme.line(frame, grey.filter(|_| frame.is_none())) {
            // The border lies inside the frame, which would cut half of it.
            let inset = width / 2.0;
            let border = Rect {
                left: page.left + inset,
                top: page.top + inset,
                right: page.right - inset,
                bottom: page.bottom - inset,
            };
            self.figure.stroke(border.path(), color, width);
        }
        let Some(chart) = root.child("chart") else {
            return Ok(());
        };
        let plots = self.chart.plots();
        let mut free = Rect {
            left: page.width() * 0.02,
            top: page.height() * 0.02,
            right: page.width() * 0.98,
            bottom: page.height() * 0.98,
        };
        let mut titled = false;
        if let Some(title) = chart.child("title") {
            let bottom = self.title(title, &plots)?;
            if title.flag("overlay") != Some(true) {
                free.top = free.top.max(bottom);
                titled = true;
            }
        }
        // The legend claims its room first and is painted over the plot.
        let below = self.figure.take();
        if let Some(legend) = chart.child("legend") {
            free = self.legend(legend, &plots, free)?;
        }
        let legend = std::mem::replace(&mut self.figure, below);
        if let Some(area) = chart.child("plotArea") {
            let manual = manual_box(area, page);
            if plots.iter().all(|plot| plot.kind == Kind::Pie) {
                for plot in &plots {
                    self.pie(plot, manual, free)?;
                }
            } else {
                if titled {
                    free.top += page.height() * 0.02;
                }
                self.cartesian(area, &plots, manual, free)?;
            }
        }
        self.figure.append(legend);
        self.overlay()
    }

    /// Draws the title and answers its bottom.
    fn title(&mut self, title: &Node, plots: &[Plot<'_>]) -> Result<f64, EngineError> {
        let theme = &self.chart.theme;
        let mut style = self.base.clone();
        style.size = 18.0;
        style.bold = true;
        let style = style.with_block(title.child("txPr"), theme);
        let mut text = title
            .at(&["tx", "rich"])
            .map(|rich| paragraphs(rich, &style, theme))
            .unwrap_or_default();
        if text.is_empty() {
            let name = cache(title.child("tx")).0.into_iter().flatten().next();
            let series = plots.iter().flat_map(|plot| &plot.series).next();
            let name = name.or_else(|| series.map(|s| s.name.clone()));
            text.push(Paragraph {
                align: HAnchor::Center,
                spans: vec![(name.unwrap_or_default(), style)],
            });
        }
        let limit = self.page.width() * 0.8 - 2.0 * PAD;
        let mut lines = Vec::new();
        let mut widest: f64 = 0.0;
        for paragraph in &text {
            for line in self.ruler.wrap_title(&paragraph.spans, limit)? {
                widest = widest.max(self.ruler.line(&line)?.width);
                lines.push(line);
            }
        }
        let (x, y) = manual_corner(title, self.page);
        let centre = x.map_or(self.page.width() / 2.0, |x| x + widest / 2.0 + PAD);
        let mut top = y.unwrap_or(self.page.height() * 0.04) + PAD;
        for line in &lines {
            let extent = self.ruler.line(line)?;
            let at = (centre, top + extent.ascent);
            self.ruler
                .draw(&mut self.figure, line, at, HAnchor::Center, false)?;
            top += extent.height();
        }
        Ok(top + PAD)
    }

    /// The legend entries, in the order of the series.
    fn legend_entries(&self, plots: &[Plot<'_>]) -> Vec<Entry> {
        let mut entries = Vec::new();
        for plot in plots {
            if plot.kind == Kind::Pie {
                let Some(series) = plot.series.first() else {
                    continue;
                };
                let names = cache(series.node.child("cat")).0;
                for index in 0..series.values.len() {
                    let name = names.get(index).cloned().flatten();
                    let name = name.unwrap_or_else(|| (index + 1).to_string());
                    let color = self.point_color(plot, series, Some(index));
                    entries.push(Entry {
                        name,
                        key: Key::Box(color.unwrap_or_default()),
                    });
                }
                continue;
            }
            for series in &plot.series {
                let key = if matches!(plot.kind, Kind::Line | Kind::Scatter) {
                    let marker = self.marker(plot, series);
                    Key::Line(
                        self.series_line(series),
                        series_dash(series),
                        marker.map(|(symbol, _, color)| (symbol.to_string(), color)),
                    )
                } else {
                    Key::Box(self.point_color(plot, series, None).unwrap_or_default())
                };
                entries.push(Entry {
                    name: series.name.clone(),
                    key,
                });
            }
        }
        entries
    }

    /// Draws the legend and answers the room it leaves.
    fn legend(
        &mut self,
        legend: &Node,
        plots: &[Plot<'_>],
        free: Rect,
    ) -> Result<Rect, EngineError> {
        let style = self
            .base
            .clone()
            .with_block(legend.child("txPr"), &self.chart.theme);
        let hidden: Vec<usize> = legend
            .all("legendEntry")
            .filter(|entry| entry.flag("delete") == Some(true))
            .filter_map(|entry| Some(entry.number("idx")?.max(0.0) as usize))
            .collect();
        let entries: Vec<_> = self
            .legend_entries(plots)
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !hidden.contains(index))
            .map(|(_, entry)| entry)
            .collect();
        if entries.is_empty() {
            return Ok(free);
        }
        let mut widest: f64 = 0.0;
        let mut extent = Extent::default();
        for entry in &entries {
            extent = self.ruler.span(&entry.name, &style)?;
            widest = widest.max(extent.width);
        }
        let side = legend.val("legendPos").unwrap_or("r");
        let flat = side == "t" || side == "b";
        let side_of_key = style.size * 0.6;
        let lined = entries.iter().any(|e| matches!(e.key, Key::Line(..)));
        let key = if lined { LINE_KEY } else { side_of_key };
        let entry = key + GAP + widest;
        let air = style.size * 0.4;
        let gap = 8.0;
        let columns = if flat {
            let fit = ((free.width() + gap) / (entry + gap)).floor().max(1.0);
            (fit as usize).min(entries.len())
        } else {
            1
        };
        let line = extent.height();
        let width = entry * columns as f64 + gap * (columns - 1) as f64;
        let height = line * entries.len().div_ceil(columns) as f64 + 2.0 * air;
        // A side legend centres on the page, not on the free room.
        let middle = (free.centre().0, self.page.centre().1);
        let (x, y) = match side {
            "t" => (middle.0 - width / 2.0, free.top),
            "b" => (middle.0 - width / 2.0, free.bottom - height),
            "l" => (free.left, middle.1 - height / 2.0),
            "tr" => (free.right - width, free.top),
            _ => (free.right - width, middle.1 - height / 2.0),
        };
        let mut left = free;
        if legend.flag("overlay") != Some(true) {
            match side {
                "t" => left.top += height,
                "b" => left.bottom -= height,
                "l" => left.left += width + 2.0 * GAP,
                _ => left.right -= width + 2.0 * GAP,
            }
        }
        let (manual_x, manual_y) = manual_corner(legend, self.page);
        let (x, y) = (manual_x.unwrap_or(x), manual_y.unwrap_or(y));
        for (index, Entry { name, key: sign }) in entries.into_iter().enumerate() {
            let at = (
                x + (index % columns) as f64 * (entry + gap),
                y + air + (index / columns) as f64 * line,
            );
            let centre = at.1 + extent.height() / 2.0;
            let half = side_of_key / 2.0;
            let middle = (at.0 + key / 2.0, centre);
            match sign {
                Key::Line(line, dash, marker) => {
                    if let Some((color, width)) = line {
                        let ends = vec![(at.0, centre), (at.0 + key, centre)];
                        self.figure.stroke_dashed(open(ends), color, width, dash);
                    }
                    if let Some((symbol, color)) = marker {
                        self.figure.fill(marker_shape(&symbol, middle, half), color);
                    }
                }
                Key::Box(color) => {
                    let corner = (middle.0 - half, centre - half);
                    let mark = Rect::span(corner, (middle.0 + half, centre + half));
                    self.figure.fill(mark.path(), color);
                }
            }
            let seat = (at.0 + key + GAP, at.1 + extent.ascent);
            let spans = [(name, style.clone())];
            self.ruler
                .draw(&mut self.figure, &spans, seat, HAnchor::Left, false)?;
        }
        Ok(left)
    }

    /// The fill of one data point (the point, the series, the accent)
    /// or, without an index, of the whole series.
    fn point_color(
        &self,
        plot: &Plot<'_>,
        series: &Series<'_>,
        index: Option<usize>,
    ) -> Option<Color> {
        let theme = &self.chart.theme;
        let varied = plot
            .node
            .flag("varyColors")
            .unwrap_or(plot.kind == Kind::Pie)
            && (plot.kind == Kind::Pie || plot.series.len() == 1);
        index
            .and_then(|index| theme.fill(point(series.node, "dPt", index)?.child("spPr")))
            .or_else(|| theme.fill(series.node.child("spPr")))
            .unwrap_or_else(|| {
                let own = index.filter(|_| varied).unwrap_or(series.index);
                Some(theme.accent(own))
            })
    }

    /// The outline one data point declares.
    fn point_line(&self, series: &Series<'_>, index: usize) -> Option<(Color, f64)> {
        let own = point(series.node, "dPt", index).and_then(|p| p.child("spPr"));
        self.chart
            .theme
            .line(own.or(series.node.child("spPr")), None)
    }

    fn series_line(&self, series: &Series<'_>) -> Option<(Color, f64)> {
        let theme = &self.chart.theme;
        // A line that declares itself without a width is one point.
        let declared = series.node.at(&["spPr", "ln"]);
        let bare = declared.is_some_and(|line| line.attribute("w").is_none());
        let width = if bare { 1.0 } else { 2.25 };
        let default = (theme.accent(series.index), width);
        theme.line(series.node.child("spPr"), Some(default))
    }

    fn number_style(&self, node: Option<&Node>, source: Option<&String>) -> NumberStyle {
        let format = node.and_then(|node| node.child("numFmt"));
        let linked = format.is_none_or(|f| f.attribute("sourceLinked") == Some("1"));
        let declared = format.and_then(|f| f.attribute("formatCode"));
        NumberStyle {
            code: source
                .filter(|_| linked)
                .map(String::as_str)
                .or(declared)
                .unwrap_or("General")
                .to_string(),
            comma: self.comma,
        }
    }

    /// The label of one point: its text, style and manual offset.
    fn label(
        &self,
        plot: &Plot<'_>,
        series: &Series<'_>,
        index: usize,
        total: f64,
    ) -> Option<Label> {
        let theme = &self.chart.theme;
        let block = series.node.child("dLbls");
        let own = block.and_then(|block| point(block, "dLbl", index));
        if own.or(block).and_then(|node| node.flag("delete")) == Some(true) {
            return None;
        }
        // The nearest declaration wins: point, series, plot.
        let sources: Vec<&Node> = [own, block, plot.node.child("dLbls")]
            .into_iter()
            .flatten()
            .collect();
        let shows = |name: &str| sources.iter().find_map(|node| node.flag(name)) == Some(true);
        let value = series.values.get(index).copied().flatten()?;
        let format = sources
            .iter()
            .find(|node| node.child("numFmt").is_some())
            .copied();
        let mut parts = Vec::new();
        if shows("showSerName") {
            parts.push(series.name.clone());
        }
        if shows("showCatName") {
            let names = cache(series.node.child("cat")).0;
            parts.extend(names.get(index).cloned().flatten());
        }
        if shows("showVal") {
            let style = self.number_style(format, series.format.as_ref());
            parts.push(style.show(value));
        }
        if shows("showPercent") && total > 0.0 {
            let code = format
                .and_then(|node| node.child("numFmt")?.attribute("formatCode"))
                .filter(|code| code.contains('%'))
                .unwrap_or("0%");
            let style = NumberStyle {
                code: code.to_string(),
                comma: self.comma,
            };
            parts.push(style.show(value.abs() / total));
        }
        let separator = sources.iter().find_map(|node| node.child("separator"));
        let default = if plot.kind == Kind::Pie { "\n" } else { ", " };
        let mut text = parts.join(separator.map_or(default, |node| node.text.as_str()));
        let mut style = self.base.clone();
        for node in sources.iter().rev() {
            style = style.with_block(node.child("txPr"), theme);
        }
        if let Some(rich) = own.and_then(|own| own.at(&["tx", "rich"])) {
            let lines: Vec<String> = paragraphs(rich, &style, theme)
                .into_iter()
                .map(|p| p.spans.into_iter().map(|(text, _)| text).collect())
                .collect();
            text = lines.join("\n");
        }
        if text.trim().is_empty() {
            return None;
        }
        let layout = own.and_then(|own| own.at(&["layout", "manualLayout"]));
        Some(Label {
            text,
            style,
            offset: layout.map(|layout| {
                (
                    layout.number("x").unwrap_or(0.0) * self.page.width(),
                    layout.number("y").unwrap_or(0.0) * self.page.height(),
                )
            }),
            place: sources
                .iter()
                .find_map(|node| node.val("dLblPos"))
                .map(str::to_string),
        })
    }

    /// The wrapped lines of a label and their size.
    fn label_lines(
        &mut self,
        label: &Label,
        limit: f64,
    ) -> Result<(Lines, (f64, f64)), EngineError> {
        let spans = [(label.text.clone(), label.style.clone())];
        let lines = self.ruler.wrap(&spans, limit)?;
        let mut size = (0.0f64, 0.0f64);
        for line in &lines {
            let extent = self.ruler.line(line)?;
            size = (size.0.max(extent.width), size.1 + extent.height());
        }
        Ok((lines, size))
    }

    /// Draws a label around the centre `seat` finds for its size;
    /// answers the box.
    fn put_label(
        &mut self,
        label: &Label,
        limit: f64,
        seat: impl Fn(f64, f64) -> Point,
    ) -> Result<Rect, EngineError> {
        let (lines, size) = self.label_lines(label, limit)?;
        let centre = seat(size.0, size.1);
        let half = (size.0 / 2.0, size.1 / 2.0);
        let mut top = centre.1 - half.1;
        for line in &lines {
            let extent = self.ruler.line(line)?;
            let at = (centre.0, top + extent.ascent);
            self.ruler
                .draw(&mut self.figure, line, at, HAnchor::Center, false)?;
            top += extent.height();
        }
        Ok(Rect::span(
            (centre.0 - half.0, centre.1 - half.1),
            (centre.0 + half.0, centre.1 + half.1),
        ))
    }

    fn pie(
        &mut self,
        plot: &Plot<'_>,
        manual: Option<Rect>,
        free: Rect,
    ) -> Result<(), EngineError> {
        let ringed = plot.node.name == "doughnutChart";
        let rings = if ringed { plot.series.len() } else { 1 };
        let hole = if ringed {
            let size = plot.node.number("holeSize").unwrap_or(50.0);
            size.clamp(1.0, 90.0) / 100.0
        } else {
            0.0
        };
        let sum =
            |series: &Series<'_>| -> f64 { series.values.iter().flatten().map(|v| v.abs()).sum() };
        let outside =
            |label: &Label| !ringed && !matches!(label.place.as_deref(), Some("ctr" | "inEnd"));
        let labelled = plot.series.first().is_some_and(|series| {
            (0..series.values.len())
                .filter_map(|index| self.label(plot, series, index, sum(series)))
                .any(|label| outside(&label))
        });
        let area = manual.unwrap_or(free);
        let share = if labelled && manual.is_none() {
            0.7
        } else {
            1.0
        };
        let radius = area.width().min(area.height()) / 2.0 * share;
        if radius <= 0.0 {
            return Ok(());
        }
        let limit = self.page.width() * 0.2;
        let start = plot
            .node
            .number("firstSliceAng")
            .unwrap_or(0.0)
            .to_radians();
        let mut centre = area.centre();
        if let Some(series) = plot.series.first().filter(|_| share < 1.0) {
            // The pie and its outer labels centre together; the hand
            // moves do not count.
            let total = sum(series);
            let (mut left, mut right, mut from) = (-radius, radius, start);
            for (index, value) in series.values.iter().enumerate() {
                let turn = value.unwrap_or(0.0).abs() / total.max(1e-300) * std::f64::consts::TAU;
                let side = (from + turn / 2.0).sin();
                from += turn;
                let Some(label) = self.label(plot, series, index, total).filter(outside) else {
                    continue;
                };
                let width = self.label_lines(&label, limit)?.1.0;
                let middle = side * (radius + 5.0 + width / 2.0);
                left = left.min(middle - width / 2.0);
                right = right.max(middle + width / 2.0);
            }
            centre.0 -= (left + right) / 2.0;
        }
        let seat = |angle: f64, radius: f64| {
            (
                centre.0 + radius * angle.sin(),
                centre.1 - radius * angle.cos(),
            )
        };
        for (ring, series) in plot.series.iter().take(rings).enumerate() {
            let band = (1.0 - hole) / rings as f64;
            let inner = radius * (hole + band * ring as f64);
            let outer = inner + radius * band;
            let total = sum(series);
            if total <= 0.0 {
                continue;
            }
            let mut from = start;
            for (index, value) in series.values.iter().enumerate() {
                let turn = value.unwrap_or(0.0).abs() / total * std::f64::consts::TAU;
                if turn <= 0.0 {
                    continue;
                }
                let steps = (turn.to_degrees() / 3.0).ceil().max(1.0) as usize;
                let arc = |radius: f64| -> Vec<Point> {
                    (0..=steps)
                        .map(|step| seat(from + turn * step as f64 / steps as f64, radius))
                        .collect()
                };
                let mut points = arc(outer);
                if inner > 0.0 {
                    points.extend(arc(inner).into_iter().rev());
                } else {
                    points.push(centre);
                }
                if let Some(color) = self.point_color(plot, series, Some(index)) {
                    self.figure.fill(polygon(points.clone()), color);
                }
                if let Some((color, width)) = self.point_line(series, index) {
                    self.figure.stroke(polygon(points), color, width);
                }
                let middle = from + turn / 2.0;
                from += turn;
                let Some(label) = self.label(plot, series, index, total) else {
                    continue;
                };
                let out = outside(&label);
                let offset = label.offset.unwrap_or_default();
                let place = self.put_label(&label, limit, |w, h| {
                    let base = if out {
                        let edge = seat(middle, outer + 5.0);
                        (
                            edge.0 + middle.sin() * w / 2.0,
                            edge.1 - middle.cos() * h / 2.0,
                        )
                    } else {
                        seat(middle, (inner + outer) / 2.0)
                    };
                    (base.0 + offset.0, base.1 + offset.1)
                })?;
                // A label moved by hand keeps a leader line.
                if out && label.offset.is_some() {
                    let edge = seat(middle, outer);
                    let tip = (
                        edge.0.clamp(place.left, place.right),
                        edge.1.clamp(place.top, place.bottom),
                    );
                    self.figure
                        .stroke(open(vec![edge, tip]), Color::default(), 0.25);
                }
            }
        }
        Ok(())
    }

    /// The lowest and highest value the plots pile up to, and the
    /// longest series.
    fn value_range(&self, plots: &[Plot<'_>]) -> ((f64, f64), usize) {
        let mut range = (f64::MAX, f64::MIN);
        let mut grow = |value: f64| range = (range.0.min(value), range.1.max(value));
        let mut count = 0;
        for plot in plots {
            let stacked = stacking(plot);
            let length = plot.series.iter().map(|s| s.values.len()).max();
            count = count.max(length.unwrap_or(0));
            for index in 0..length.unwrap_or(0) {
                let column = plot
                    .series
                    .iter()
                    .filter_map(|s| s.values.get(index).copied().flatten());
                match stacked {
                    Stack::None => column.for_each(&mut grow),
                    Stack::Sum => {
                        let (up, down): (Vec<f64>, Vec<f64>) =
                            column.partition(|value| *value >= 0.0);
                        grow(up.iter().sum());
                        grow(down.iter().sum());
                    }
                    Stack::Percent => {
                        grow(0.0);
                        grow(1.0);
                    }
                }
            }
        }
        (range, count)
    }

    fn cartesian(
        &mut self,
        area: &Node,
        plots: &[Plot<'_>],
        manual: Option<Rect>,
        free: Rect,
    ) -> Result<(), EngineError> {
        let scatter = plots.iter().any(|plot| plot.kind == Kind::Scatter);
        let sideways = plots
            .iter()
            .any(|plot| plot.kind == Kind::Bar && plot.node.val("barDir") == Some("bar"));
        let reversed = |node: Option<&Node>| {
            node.and_then(|n| n.child("scaling")?.val("orientation")) == Some("maxMin")
        };
        let flat = |axis: &&Node| matches!(axis.val("axPos"), Some("b" | "t"));
        let (first, second) = if scatter {
            (
                area.all("valAx").find(flat),
                area.all("valAx").find(|axis| !flat(axis)),
            )
        } else {
            (
                area.child("catAx").or(area.child("dateAx")),
                area.child("valAx"),
            )
        };

        let (range, count) = self.value_range(plots);
        let grounded = plots
            .iter()
            .any(|plot| matches!(plot.kind, Kind::Bar | Kind::Area));
        let line = self.ruler.span("0", &self.axis_style(second))?.height();
        let room = manual.unwrap_or(free);
        let (length, need) = if sideways {
            (room.width(), line * 1.6)
        } else if manual.is_some() {
            (room.height(), line)
        } else {
            (room.height() - 2.0 * line, line)
        };
        let (min, max, step) = nice(with_zero(range, grounded), length, need, second);
        let value_axis = Axis {
            node: second,
            min,
            max,
            step,
            reversed: reversed(second),
            horizontal: sideways,
            names: Vec::new(),
        };
        let every = || plots.iter().flat_map(|plot| &plot.series);
        let main_axis = if scatter {
            let mut xs = (f64::MAX, f64::MIN);
            for x in every().flat_map(|series| series.xs.iter().flatten()) {
                xs = (xs.0.min(*x), xs.1.max(*x));
            }
            let (min, max, step) = nice(with_zero(xs, false), room.width(), line * 1.6, first);
            Axis {
                node: first,
                min,
                max,
                step,
                reversed: reversed(first),
                horizontal: true,
                names: Vec::new(),
            }
        } else {
            let (names, format) = cache(every().find_map(|series| series.node.child("cat")));
            let style = self.number_style(first, format.as_ref());
            let count = count.max(1);
            Axis {
                node: first,
                min: 0.0,
                max: count as f64,
                step: 1.0,
                reversed: reversed(first),
                horizontal: !sideways,
                names: (0..count)
                    .map(|index| match names.get(index).cloned().flatten() {
                        Some(name) if format.is_some() => {
                            finite(&name).map_or(name, |number| style.show(number))
                        }
                        Some(name) => name,
                        None if names.is_empty() => (index + 1).to_string(),
                        None => String::new(),
                    })
                    .collect(),
            }
        };
        // Series that disagree on their format read as General.
        let formats: Vec<_> = every().filter_map(|series| series.format.clone()).collect();
        let source = formats
            .first()
            .filter(|first| formats.iter().all(|format| format == *first))
            .cloned()
            .or(Some("General".to_string()));
        let mut value_style = self.number_style(second, source.as_ref());
        let percent = plots.iter().any(|plot| stacking(plot) == Stack::Percent);
        if percent && !value_style.code.contains('%') {
            value_style.code = "0%".to_string();
        }
        let main_labels = main_axis.labels(&self.number_style(first, None));
        let value_labels = value_axis.labels(&value_style);

        let plot = match manual {
            Some(plot) => plot,
            None => {
                let axes = [(&main_axis, &main_labels), (&value_axis, &value_labels)];
                self.inner_plot(free, axes, line)?
            }
        };
        if plot.width() < 1.0 || plot.height() < 1.0 {
            return Ok(());
        }

        let theme = &self.chart.theme;
        let frame = area.child("spPr");
        if let Some(Some(color)) = theme.fill(frame) {
            self.figure.fill(plot.path(), color);
        }
        if let Some((color, width)) = theme.line(frame, None) {
            self.figure.stroke(plot.path(), color, width);
        }
        for axis in [&main_axis, &value_axis] {
            self.grid(axis, plot);
        }
        for one in plots {
            match one.kind {
                Kind::Bar => self.bars(one, &main_axis, &value_axis, plot)?,
                Kind::Pie => {}
                _ => self.curves(one, &main_axis, &value_axis, plot)?,
            }
        }
        self.axis(&main_axis, &value_axis, main_labels, plot)?;
        self.axis(&value_axis, &main_axis, value_labels, plot)
    }

    /// The plot rectangle the axis titles and labels leave.
    fn inner_plot(
        &mut self,
        free: Rect,
        axes: [(&Axis<'_>, &Vec<(f64, String)>); 2],
        line: f64,
    ) -> Result<Rect, EngineError> {
        let mut plot = free;
        for (axis, labels) in axes {
            let titled = match axis.node.and_then(|node| node.child("title")) {
                Some(title) => self.axis_title_size(title)? + PAD,
                None => 0.0,
            };
            let mut widest = 0.0f64;
            let mut tallest = 0.0f64;
            let mut last = 0.0;
            if axis.shown() && axis.label_side() != "none" {
                let style = self.axis_style(axis.node);
                let limit = self.label_limit(axis, plot);
                for (_, text) in labels {
                    let mut height = 0.0;
                    for one in self.ruler.wrap(&[(text.clone(), style.clone())], limit)? {
                        let extent = self.ruler.line(&one)?;
                        widest = widest.max(extent.width);
                        last = extent.width;
                        height += extent.height();
                    }
                    tallest = tallest.max(height);
                }
                let air = GAP + axis.outer_tick();
                widest += air;
                tallest += air;
            }
            let numeric = axis.names.is_empty();
            if axis.horizontal {
                plot.bottom -= tallest + titled;
                if numeric {
                    plot.right -= last / 2.0;
                }
            } else {
                plot.left += widest + titled;
                if numeric {
                    plot.top += line / 2.0;
                }
            }
        }
        Ok(plot)
    }

    fn grid(&mut self, axis: &Axis<'_>, plot: Rect) {
        let Some(grid) = axis.node.and_then(|node| node.child("majorGridlines")) else {
            return;
        };
        let grey = hex("868686").map(|color| (color, 0.75));
        let Some((color, width)) = self.chart.theme.line(grid.child("spPr"), grey) else {
            return;
        };
        for tick in axis.ticks() {
            let at = axis.seat(tick, plot);
            let ends = if axis.horizontal {
                vec![(at, plot.top), (at, plot.bottom)]
            } else {
                vec![(plot.left, at), (plot.right, at)]
            };
            self.figure.stroke(open(ends), color, width);
        }
    }

    fn axis_style(&self, node: Option<&Node>) -> TextStyle {
        self.base
            .clone()
            .with_block(node.and_then(|n| n.child("txPr")), &self.chart.theme)
    }

    /// The width a label may take before it wraps.
    fn label_limit(&self, axis: &Axis<'_>, plot: Rect) -> f64 {
        if axis.names.is_empty() {
            f64::MAX
        } else if axis.horizontal {
            plot.width() / axis.names.len() as f64
        } else {
            self.page.width() * 0.5
        }
    }

    fn axis_title_text(&self, title: &Node) -> Vec<Paragraph> {
        let mut style = self.base.clone();
        style.bold = true;
        let style = style.with_block(title.child("txPr"), &self.chart.theme);
        title
            .at(&["tx", "rich"])
            .map(|rich| paragraphs(rich, &style, &self.chart.theme))
            .unwrap_or_default()
    }

    fn axis_title_size(&mut self, title: &Node) -> Result<f64, EngineError> {
        let mut height = 0.0;
        for paragraph in self.axis_title_text(title) {
            height += self.ruler.line(&paragraph.spans)?.height();
        }
        Ok(height)
    }

    fn axis(
        &mut self,
        axis: &Axis<'_>,
        cross: &Axis<'_>,
        labels: Vec<(f64, String)>,
        plot: Rect,
    ) -> Result<(), EngineError> {
        let Some(node) = axis.node else { return Ok(()) };
        if let Some(title) = node.child("title") {
            self.axis_title(axis, title, plot)?;
        }
        if !axis.shown() {
            return Ok(());
        }
        let value = node
            .number("crossesAt")
            .unwrap_or_else(|| match node.val("crosses") {
                Some("max") => cross.max,
                Some("min") => cross.min,
                _ => 0f64.clamp(cross.min, cross.max),
            });
        let seat = cross.seat(value, plot);
        // Outward is down and left; an axis declared at the far end
        // flips it, a reversed cross axis flips it back.
        let at_end = node.val("crosses") == Some("max");
        let near = at_end == cross.reversed;
        let out = if near == axis.horizontal { 1.0 } else { -1.0 };
        let toward = out;
        let grey = hex("868686").map(|color| (color, 0.75));
        if let Some((color, width)) = self.chart.theme.line(node.child("spPr"), grey) {
            let spot = |along: f64, away: f64| {
                if axis.horizontal {
                    (along, seat + away)
                } else {
                    (seat + away, along)
                }
            };
            let (from, to) = if axis.horizontal {
                (plot.left, plot.right)
            } else {
                (plot.top, plot.bottom)
            };
            let ends = vec![spot(from, 0.0), spot(to, 0.0)];
            self.figure.stroke(open(ends), color, width);
            let reach = match node.val("majorTickMark").unwrap_or("out") {
                "out" => Some((0.0, TICK * out)),
                "in" => Some((0.0, -TICK * out)),
                "cross" => Some((-TICK, TICK)),
                _ => None,
            };
            if let Some((near, far)) = reach {
                for tick in axis.ticks() {
                    let along = axis.seat(tick, plot);
                    let ends = vec![spot(along, near), spot(along, far)];
                    self.figure.stroke(open(ends), color, width);
                }
            }
        }
        let (origin, out) = match axis.label_side() {
            "none" => return Ok(()),
            side @ ("low" | "high") => {
                let end = if side == "low" { cross.min } else { cross.max };
                let at = cross.seat(end, plot);
                let middle = plot.centre();
                let middle = if axis.horizontal { middle.1 } else { middle.0 };
                (at, if at > middle { 1.0 } else { -1.0 })
            }
            _ => (seat, out),
        };
        let inward = node.val("majorTickMark") == Some("in") && toward != out;
        let reach = if inward { TICK } else { axis.outer_tick() };
        let away = origin + out * (GAP + reach);
        self.axis_labels(axis, labels, plot, away, out)
    }

    fn axis_title(&mut self, axis: &Axis<'_>, title: &Node, plot: Rect) -> Result<(), EngineError> {
        let lines = self.axis_title_text(title);
        let mut widest: f64 = 0.0;
        let mut height = 0.0;
        for line in &lines {
            let extent = self.ruler.line(&line.spans)?;
            widest = widest.max(extent.width);
            height += extent.height();
        }
        let (x, y) = manual_corner(title, self.page);
        let middle = plot.centre();
        let half = PAD + widest / 2.0;
        let (centre, mut down) = if axis.horizontal {
            (
                x.map_or(middle.0, |x| x + half),
                y.map_or(self.page.height() * 0.98 - height - 2.0 * PAD, |y| y + PAD),
            )
        } else {
            (
                y.map_or(middle.1, |y| y + half),
                x.map_or(self.page.width() * 0.02, |x| x + PAD),
            )
        };
        for line in &lines {
            let extent = self.ruler.line(&line.spans)?;
            let baseline = down + extent.ascent;
            let at = if axis.horizontal {
                (centre, baseline)
            } else {
                (baseline, centre)
            };
            let upward = !axis.horizontal;
            self.ruler
                .draw(&mut self.figure, &line.spans, at, HAnchor::Center, upward)?;
            down += extent.height();
        }
        Ok(())
    }

    fn axis_labels(
        &mut self,
        axis: &Axis<'_>,
        labels: Vec<(f64, String)>,
        plot: Rect,
        away: f64,
        out: f64,
    ) -> Result<(), EngineError> {
        let style = self.axis_style(axis.node);
        let limit = self.label_limit(axis, plot);
        let mut wrapped = Vec::new();
        let mut widest: f64 = 0.0;
        for (at, text) in labels {
            let lines = self.ruler.wrap(&[(text, style.clone())], limit)?;
            for line in &lines {
                widest = widest.max(self.ruler.line(line)?.width);
            }
            wrapped.push((at, lines));
        }
        // Labels that cannot stand side by side thin out.
        let mut every = 1;
        if axis.horizontal {
            let pitch = plot.width() * axis.step / (axis.max - axis.min).max(1e-300);
            every = (widest / pitch.max(0.1)).ceil().clamp(1.0, 1000.0) as usize;
        }
        for (at, lines) in wrapped.into_iter().step_by(every) {
            let along = axis.seat(at, plot);
            let mut height = 0.0;
            for line in &lines {
                height += self.ruler.line(line)?.height();
            }
            let mut top = if !axis.horizontal {
                along - height / 2.0
            } else if out > 0.0 {
                away
            } else {
                away - height
            };
            for line in &lines {
                let extent = self.ruler.line(line)?;
                let baseline = top + extent.ascent;
                let (at, align) = if axis.horizontal {
                    ((along, baseline), HAnchor::Center)
                } else if out > 0.0 {
                    ((away, baseline), HAnchor::Left)
                } else {
                    ((away, baseline), HAnchor::Right)
                };
                self.ruler.draw(&mut self.figure, line, at, align, false)?;
                top += extent.height();
            }
        }
        Ok(())
    }

    fn bars(
        &mut self,
        plot: &Plot<'_>,
        main: &Axis<'_>,
        value: &Axis<'_>,
        area: Rect,
    ) -> Result<(), EngineError> {
        let stacked = stacking(plot);
        let percent = |name: &str, default: f64| plot.node.number(name).unwrap_or(default) / 100.0;
        let gap = percent("gapWidth", 150.0).clamp(0.0, 5.0);
        let overlap = percent("overlap", 0.0).clamp(-1.0, 1.0);
        let lanes = if stacked == Stack::None {
            plot.series.len().max(1) as f64
        } else {
            1.0
        };
        let bar = 1.0 / (lanes - (lanes - 1.0) * overlap + gap);
        let base = 0f64.clamp(value.min, value.max);
        let mut piles = vec![(0.0f64, 0.0f64); main.names.len()];
        for (lane, series) in plot.series.iter().enumerate() {
            let lane = if stacked == Stack::None {
                lane as f64
            } else {
                0.0
            };
            for (index, amount) in series.values.iter().enumerate() {
                let Some(amount) = *amount else { continue };
                let (from, to) = pile(plot, stacked, &mut piles, index, amount, base);
                let low = index as f64 + gap * bar / 2.0 + lane * bar * (1.0 - overlap);
                let (a, b) = (main.seat(low, area), main.seat(low + bar, area));
                let (c, d) = (value.seat(from, area), value.seat(to, area));
                let shape = if value.horizontal {
                    Rect::span((c, a), (d, b))
                } else {
                    Rect::span((a, c), (b, d))
                };
                if let Some(color) = self.point_color(plot, series, Some(index)) {
                    self.figure.fill(shape.path(), color);
                }
                if let Some((color, width)) = self.point_line(series, index) {
                    self.figure.stroke(shape.path(), color, width);
                }
                let Some(label) = self.label(plot, series, index, 0.0) else {
                    continue;
                };
                let default = if stacked == Stack::None {
                    "outEnd"
                } else {
                    "ctr"
                };
                let place = label.place.clone().unwrap_or_else(|| default.to_string());
                let offset = label.offset.unwrap_or_default();
                // The page direction in which the bar grows.
                let grows_right = value.horizontal != value.reversed;
                let sign = if (amount >= 0.0) == grows_right {
                    1.0
                } else {
                    -1.0
                };
                self.put_label(&label, f64::MAX, |w, h| {
                    let size = if value.horizontal { w } else { h };
                    let along = match place.as_str() {
                        "ctr" => (c + d) / 2.0,
                        "inEnd" => d - sign * (size / 2.0 + GAP),
                        "inBase" => c + sign * (size / 2.0 + GAP),
                        _ => d + sign * (size / 2.0 + GAP),
                    };
                    let across = (a + b) / 2.0;
                    let (x, y) = if value.horizontal {
                        (along, across)
                    } else {
                        (across, along)
                    };
                    (x + offset.0, y + offset.1)
                })?;
            }
        }
        Ok(())
    }

    /// Lines, areas and scatters.
    fn curves(
        &mut self,
        plot: &Plot<'_>,
        main: &Axis<'_>,
        value: &Axis<'_>,
        area: Rect,
    ) -> Result<(), EngineError> {
        let stacked = stacking(plot);
        let between = value
            .node
            .and_then(|node| node.val("crossBetween"))
            .is_none_or(|v| v == "between");
        let base = 0f64.clamp(value.min, value.max);
        let mut piles = vec![(0.0f64, 0.0f64); main.names.len()];
        for series in &plot.series {
            let last = series.values.len().saturating_sub(1).max(1) as f64;
            // The spot of every value, and the floor under it.
            let mut spots: Vec<Option<(Point, f64)>> = Vec::new();
            for (index, amount) in series.values.iter().enumerate() {
                let x = if plot.kind == Kind::Scatter {
                    series.xs.get(index).copied().flatten()
                } else if between && plot.kind != Kind::Area {
                    Some(index as f64 + 0.5)
                } else {
                    Some(index as f64 / last * main.max)
                };
                spots.push(amount.zip(x).map(|(amount, x)| {
                    let (from, to) = pile(plot, stacked, &mut piles, index, amount, base);
                    let at = (main.seat(x, area), value.seat(to, area));
                    (at, value.seat(from, area))
                }));
            }
            if plot.kind == Kind::Area {
                let top = spots.iter().flatten().map(|(at, _)| *at);
                let floor = spots.iter().flatten().rev().map(|(at, low)| (at.0, *low));
                if let Some(color) = self.point_color(plot, series, None) {
                    self.figure.fill(polygon(top.chain(floor).collect()), color);
                }
                continue;
            }
            if let Some((color, width)) = self.series_line(series) {
                // A hole in the data breaks the line.
                let pieces = spots
                    .split(Option::is_none)
                    .map(|piece| Subpath {
                        points: piece.iter().flatten().map(|(at, _)| *at).collect(),
                        closed: false,
                    })
                    .collect();
                self.figure
                    .stroke_dashed(pieces, color, width, series_dash(series));
            }
            for (sign, name) in [(1.0, "plus"), (-1.0, "minus")] {
                self.error_bars(series, &spots, (value, area), sign, name);
            }
            self.markers(plot, series, &spots);
            for (index, spot) in spots.iter().enumerate() {
                let Some(((x, y), _)) = *spot else { continue };
                let Some(label) = self.label(plot, series, index, 0.0) else {
                    continue;
                };
                let offset = label.offset.unwrap_or_default();
                let place = label.place.clone().unwrap_or_else(|| "r".to_string());
                self.put_label(&label, f64::MAX, |w, h| {
                    let air = GAP + 2.0;
                    let (dx, dy) = match place.as_str() {
                        "t" => (0.0, -h / 2.0 - air),
                        "b" => (0.0, h / 2.0 + air),
                        "l" => (-w / 2.0 - air, 0.0),
                        "ctr" => (0.0, 0.0),
                        _ => (w / 2.0 + air, 0.0),
                    };
                    (x + dx + offset.0, y + dy + offset.1)
                })?;
            }
        }
        Ok(())
    }

    /// The symbol, the size and the color of the markers of a series.
    /// They are filled with the color of the line, whatever fill they
    /// declare; a series without a line keeps the one it declares.
    fn marker<'s>(&self, plot: &Plot<'_>, series: &Series<'s>) -> Option<(&'s str, f64, Color)> {
        let theme = &self.chart.theme;
        let marker = series.node.child("marker");
        let automatic = plot.kind == Kind::Scatter || plot.node.flag("marker") == Some(true);
        let symbol = match marker.and_then(|m| m.val("symbol")) {
            None if !automatic => return None,
            Some("none") => return None,
            None | Some("auto") => ["diamond", "square", "triangle", "circle"][series.index % 4],
            Some(symbol) => symbol,
        };
        let size = marker.and_then(|m| m.number("size")).unwrap_or(7.0);
        let own = marker.and_then(|m| m.child("spPr"));
        let line = self.series_line(series).map(|(color, _)| color);
        let color = line
            .or_else(|| theme.fill(own).flatten())
            .unwrap_or_else(|| theme.accent(series.index));
        Some((symbol, size.clamp(1.0, 72.0), color))
    }

    fn markers(&mut self, plot: &Plot<'_>, series: &Series<'_>, spots: &[Option<(Point, f64)>]) {
        let Some((symbol, size, color)) = self.marker(plot, series) else {
            return;
        };
        for (at, _) in spots.iter().flatten() {
            let shape = marker_shape(symbol, *at, size / 2.0);
            self.figure.fill(shape, color);
        }
    }

    fn error_bars(
        &mut self,
        series: &Series<'_>,
        spots: &[Option<(Point, f64)>],
        (value, area): (&Axis<'_>, Rect),
        sign: f64,
        name: &str,
    ) {
        let bars = series
            .node
            .all("errBars")
            .find(|bars| bars.val("errDir") != Some("x"));
        let Some(bars) = bars else { return };
        let kind = bars.val("errBarType").unwrap_or("both");
        if kind != "both" && kind != name {
            return;
        }
        let default = Some((Color::default(), 0.75));
        let Some((color, width)) = self.chart.theme.line(bars.child("spPr"), default) else {
            return;
        };
        let custom = cache(bars.child(name)).0;
        let fixed = bars.number("val");
        for (index, spot) in spots.iter().enumerate() {
            let Some(((x, y), _)) = *spot else { continue };
            let own = series.values.get(index).copied().flatten().unwrap_or(0.0);
            let amount = match bars.val("errValType") {
                Some("cust") => {
                    let index = if custom.len() == 1 { 0 } else { index };
                    custom.get(index).and_then(|v| finite(v.as_deref()?))
                }
                Some("percentage") => fixed.map(|v| v / 100.0 * own.abs()),
                Some("fixedVal") => fixed,
                _ => None,
            };
            let Some(amount) = amount else { continue };
            let tip = value.seat(own + sign * amount, area);
            let mut paths = open(vec![(x, y), (x, tip)]);
            if bars.flag("noEndCap") != Some(true) {
                paths.extend(open(vec![(x - GAP, tip), (x + GAP, tip)]));
            }
            self.figure.stroke(paths, color, width);
        }
    }

    /// The shapes drawn over the chart (`c:userShapes`): text boxes,
    /// rectangles and connectors, placed in page fractions.
    fn overlay(&mut self) -> Result<(), EngineError> {
        let chart = self.chart;
        let Some(shapes) = &chart.shapes else {
            return Ok(());
        };
        let theme = &chart.theme;
        for anchor in &shapes.children {
            let corner = |name: &str| {
                let node = anchor.child(name)?;
                let part = |axis: &str| finite(&node.child(axis)?.text);
                Some((
                    part("x")? * self.page.width(),
                    part("y")? * self.page.height(),
                ))
            };
            let Some(from) = corner("from") else { continue };
            let extent = || {
                let size = anchor.child("ext")?;
                let part = |name: &str| Some(finite(size.attribute(name)?)? / EMU);
                Some((from.0 + part("cx")?, from.1 + part("cy")?))
            };
            let Some(to) = corner("to").or_else(extent) else {
                continue;
            };
            if let Some(line) = anchor.child("cxnSp") {
                let properties = line.child("spPr");
                let frame = properties.and_then(|p| p.child("xfrm"));
                let flip = |name: &str| frame.and_then(|x| x.attribute(name)) == Some("1");
                let ends = if flip("flipH") != flip("flipV") {
                    vec![(from.0, to.1), (to.0, from.1)]
                } else {
                    vec![from, to]
                };
                let default = Some((theme.accent(0), 0.75));
                if let Some((color, width)) = theme.line(properties, default) {
                    self.figure.stroke(open(ends), color, width);
                }
            }
            let Some(shape) = anchor.child("sp") else {
                continue;
            };
            let frame = Rect::span(from, to);
            let properties = shape.child("spPr");
            if let Some(Some(color)) = theme.fill(properties) {
                self.figure.fill(frame.path(), color);
            }
            if let Some((color, width)) = theme.line(properties, None) {
                self.figure.stroke(frame.path(), color, width);
            }
            let Some(body) = shape.child("txBody") else {
                continue;
            };
            let mut style = TextStyle::base(theme);
            style.size = 18.0;
            let settings = body.child("bodyPr");
            let inset = |name: &str, default: f64| {
                settings
                    .and_then(|s| s.attribute(name))
                    .and_then(finite)
                    .map_or(default, |emu| emu / EMU)
            };
            let wrap = settings.and_then(|s| s.attribute("wrap")) != Some("none");
            let sides = (
                frame.left + inset("lIns", 7.2),
                frame.right - inset("rIns", 7.2),
            );
            let top = frame.top + inset("tIns", 3.6);
            let text = paragraphs(body, &style, theme);
            self.ruler
                .block(&mut self.figure, &text, sides, top, wrap)?;
        }
        Ok(())
    }
}

/// Wrapped text: the spans of every line.
type Lines = Vec<Vec<Span>>;

struct Label {
    text: String,
    style: TextStyle,
    offset: Option<Point>,
    place: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stack {
    None,
    Sum,
    Percent,
}

fn stacking(plot: &Plot<'_>) -> Stack {
    match plot.node.val("grouping") {
        Some("stacked") => Stack::Sum,
        Some("percentStacked") => Stack::Percent,
        _ => Stack::None,
    }
}

/// The range an axis covers: a grounded axis always shows the zero, a
/// free one unless the values huddle far from it.
fn with_zero((low, high): (f64, f64), grounded: bool) -> (f64, f64) {
    if low > high {
        (0.0, 1.0)
    } else if low >= 0.0 && (grounded || low < high * 5.0 / 6.0) {
        (0.0, high)
    } else if high <= 0.0 && (grounded || high > low * 5.0 / 6.0) {
        (low, 0.0)
    } else {
        (low, high)
    }
}

/// Where one value starts and ends once the piles below it count.
fn pile(
    plot: &Plot<'_>,
    stacked: Stack,
    piles: &mut [(f64, f64)],
    index: usize,
    amount: f64,
    base: f64,
) -> (f64, f64) {
    let slot = match piles.get_mut(index) {
        Some(slot) if stacked != Stack::None => slot,
        _ => return (base, amount),
    };
    let mut amount = amount;
    if stacked == Stack::Percent {
        let total: f64 = plot
            .series
            .iter()
            .filter_map(|series| series.values.get(index).copied().flatten())
            .map(f64::abs)
            .sum();
        amount = if total > 0.0 { amount / total } else { 0.0 };
    }
    let side = if amount >= 0.0 {
        &mut slot.0
    } else {
        &mut slot.1
    };
    let from = *side;
    *side += amount;
    (from, *side)
}

/// The per-point override `name` whose `c:idx` is `index`.
fn point<'n>(node: &'n Node, name: &'n str, index: usize) -> Option<&'n Node> {
    node.all(name)
        .find(|point| point.number("idx") == Some(index as f64))
}

/// The declared inner plot rectangle.
fn manual_box(area: &Node, page: Rect) -> Option<Rect> {
    let layout = area.at(&["layout", "manualLayout"])?;
    let left = layout.number("x")? * page.width();
    let top = layout.number("y")? * page.height();
    Some(Rect {
        left,
        top,
        right: left + layout.number("w")? * page.width(),
        bottom: top + layout.number("h")? * page.height(),
    })
}

/// The declared top left corner of a title or a legend.
fn manual_corner(node: &Node, page: Rect) -> (Option<f64>, Option<f64>) {
    let layout = node.at(&["layout", "manualLayout"]);
    let part = |name: &str, mode: &str, size: f64| {
        let layout = layout.filter(|layout| layout.val(mode) == Some("edge"))?;
        Some(layout.number(name)? * size)
    };
    (
        part("x", "xMode", page.width()),
        part("y", "yMode", page.height()),
    )
}

fn marker_shape(symbol: &str, (x, y): Point, half: f64) -> Vec<Subpath> {
    match symbol {
        "diamond" => polygon(vec![
            (x, y - half),
            (x + half, y),
            (x, y + half),
            (x - half, y),
        ]),
        "triangle" => polygon(vec![
            (x, y - half),
            (x + half, y + half),
            (x - half, y + half),
        ]),
        "circle" | "dot" => polygon(
            (0..24)
                .map(|step| {
                    let angle = f64::from(step) * std::f64::consts::TAU / 24.0;
                    (x + half * angle.cos(), y + half * angle.sin())
                })
                .collect(),
        ),
        _ => Rect::span((x - half, y - half), (x + half, y + half)).path(),
    }
}

/// The dashes a series declares for its line (law L-DASH, R-29).
fn series_dash(series: &Series<'_>) -> Option<LineDash> {
    let line = series.node.at(&["spPr", "ln"])?;
    let cap = match line.attribute("cap") {
        Some("rnd") => LineCap::Round,
        Some("sq") => LineCap::Square,
        _ => LineCap::Flat,
    };
    LineDash::preset(line.val("prstDash")?, cap)
}
