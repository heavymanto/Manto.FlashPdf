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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The Enhanced Metafile reader (law L-EMF): the records of the
//! published MS-EMF format played onto a [`Figure`]. Supported: solid
//! brushes and pens, shapes, paths, bitmaps, Unicode text at 0 and 90
//! degrees, rectangular clips. Declared lacunae: dashes, hatches,
//! raster operations beyond the copies, clips that are not rectangles
//! (their bounding box applies) and the EMF+ comments (the dual files
//! carry the plain records as well).
//!
//! The input is untrusted: every read is checked and a malformed
//! record is skipped, never a panic.

use pdf_out::{Color, RenderImagePixels, RenderImageXObject};

use crate::figure::{Figure, HAnchor, Point, Subpath, Text, TextSize, VAnchor};

/// The pixel guard of one embedded bitmap.
const MAX_PIXELS: usize = 64 * 1024 * 1024;

/// The guard on the points one metafile may emit.
const MAX_POINTS: usize = 4_000_000;

pub(crate) fn is_emf(bytes: &[u8]) -> bool {
    bytes.starts_with(&[1, 0, 0, 0]) && bytes.get(40..44) == Some(b" EMF")
}

/// One record: checked little-endian reads at byte offsets from the
/// record start.
#[derive(Clone, Copy)]
struct Record<'a>(&'a [u8]);

impl<'a> Record<'a> {
    fn u32(self, at: usize) -> Option<u32> {
        let end = at.checked_add(4)?;
        Some(u32::from_le_bytes(self.0.get(at..end)?.try_into().ok()?))
    }
    fn i32(self, at: usize) -> Option<i32> {
        self.u32(at).map(|value| value as i32)
    }
    fn u16(self, at: usize) -> Option<u16> {
        let end = at.checked_add(2)?;
        Some(u16::from_le_bytes(self.0.get(at..end)?.try_into().ok()?))
    }
    fn f32(self, at: usize) -> Option<f64> {
        let value = f64::from(f32::from_bits(self.u32(at)?));
        value.is_finite().then_some(value)
    }
    fn pair(self, at: usize) -> Option<Point> {
        Some((f64::from(self.i32(at)?), f64::from(self.i32(at + 4)?)))
    }
    fn rect(self, at: usize) -> Option<(Point, Point)> {
        Some((self.pair(at)?, self.pair(at + 8)?))
    }
    fn color(self, at: usize) -> Option<Color> {
        Some(rgb(self.u32(at)?))
    }
    fn matrix(self, at: usize) -> Option<Matrix> {
        let mut m = [0.0; 6];
        for (index, slot) in m.iter_mut().enumerate() {
            *slot = self.f32(at + 4 * index)?;
        }
        Some(m)
    }
    fn slice(self, at: usize, len: usize) -> Option<&'a [u8]> {
        self.0.get(at..at.checked_add(len)?)
    }
    /// `count` points at `at`, 16 or 32 bit.
    fn points(self, at: usize, count: usize, short: bool) -> Option<Vec<Point>> {
        let step = if short { 4 } else { 8 };
        if count.checked_mul(step)? > self.0.len() {
            return None;
        }
        (0..count)
            .map(|index| {
                let at = at + index * step;
                if short {
                    Some((
                        f64::from(self.u16(at)? as i16),
                        f64::from(self.u16(at + 2)? as i16),
                    ))
                } else {
                    self.pair(at)
                }
            })
            .collect()
    }
}

fn rgb(value: u32) -> Color {
    let channel = |shift: u32| f64::from((value >> shift) & 0xFF) / 255.0;
    Color {
        r: channel(0),
        g: channel(8),
        b: channel(16),
    }
}

type Matrix = [f64; 6];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `first` applied before `then`.
fn concat(first: Matrix, then: Matrix) -> Matrix {
    let [a, b, c, d, e, f] = first;
    let [p, q, r, s, t, u] = then;
    [
        a * p + b * r,
        a * q + b * s,
        c * p + d * r,
        c * q + d * s,
        e * p + f * r + t,
        e * q + f * s + u,
    ]
}

fn apply(m: Matrix, (x, y): Point) -> Point {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

#[derive(Clone)]
struct Font {
    height: f64,
    upward: bool,
    bold: bool,
    italic: bool,
    underline: bool,
    family: String,
}

#[derive(Clone)]
enum Object {
    Pen(Option<(Color, f64, bool)>),
    Brush(Option<Color>),
    Font(Font),
}

/// The drawing state `EMR_SAVEDC` stacks.
#[derive(Clone)]
struct State {
    world: Matrix,
    map_mode: u32,
    window: (Point, Point),
    viewport: (Point, Point),
    /// Color, width, and whether the width is in logical units.
    pen: Option<(Color, f64, bool)>,
    brush: Option<Color>,
    font: Font,
    text_color: Color,
    back_color: Color,
    opaque: bool,
    align: u32,
    cursor: Point,
    clip: Option<(Point, Point)>,
    silent: bool,
}

struct Player {
    figure: Figure,
    state: State,
    saved: Vec<State>,
    objects: Vec<Option<Object>>,
    /// Device pixels per millimetre.
    density: Point,
    /// The frame origin in points.
    origin: Point,
    path: Option<Vec<Subpath>>,
    finished: Vec<Subpath>,
    points: usize,
    /// The opaque mask an `SRCPAINT` left for the next `SRCAND`.
    mask: Option<(Point, Point, Bitmap)>,
}

/// Plays one metafile. The error string becomes the honest reason.
pub(crate) fn parse_emf(bytes: &[u8]) -> Result<Figure, String> {
    let header = Record(bytes);
    let frame = header.rect(24).ok_or("emf: a short header")?;
    let device = header.pair(72).ok_or("emf: a short header")?;
    let millimetres = header.pair(80).ok_or("emf: a short header")?;
    if device.0 <= 0.0 || device.1 <= 0.0 || millimetres.0 <= 0.0 || millimetres.1 <= 0.0 {
        return Err("emf: an empty reference device".to_string());
    }
    let to_points = 72.0 / 2540.0;
    let width = (frame.1.0 - frame.0.0) * to_points;
    let height = (frame.1.1 - frame.0.1) * to_points;
    if !(0.1..=20_000.0).contains(&width) || !(0.1..=20_000.0).contains(&height) {
        return Err("emf: an unusable frame".to_string());
    }
    let mut player = Player {
        figure: Figure::new(width, height),
        state: State {
            world: IDENTITY,
            map_mode: 1,
            window: ((0.0, 0.0), (1.0, 1.0)),
            viewport: ((0.0, 0.0), (1.0, 1.0)),
            pen: Some((Color::default(), 0.0, false)),
            brush: Some(rgb(0xFF_FFFF)),
            font: system_font(),
            text_color: Color::default(),
            back_color: rgb(0xFF_FFFF),
            opaque: true,
            align: 0,
            cursor: (0.0, 0.0),
            clip: None,
            silent: false,
        },
        saved: Vec::new(),
        objects: Vec::new(),
        density: (device.0 / millimetres.0, device.1 / millimetres.1),
        origin: (frame.0.0 * to_points, frame.0.1 * to_points),
        path: None,
        finished: Vec::new(),
        points: 0,
        mask: None,
    };
    let mut at = 0usize;
    while let (Some(kind), Some(size)) = (header.u32(at), header.u32(at + 4)) {
        let size = size as usize;
        let Some(record) = header.slice(at, size).filter(|_| size >= 8) else {
            break;
        };
        if kind == 14 {
            break;
        }
        // A malformed record answers `None` and is skipped.
        let _ = player.play(kind, Record(record));
        if player.points > MAX_POINTS {
            return Err("emf: too many points".to_string());
        }
        at += size;
    }
    if player.figure.is_empty() {
        return Err("emf: no supported drawing record".to_string());
    }
    Ok(player.figure)
}

fn system_font() -> Font {
    Font {
        height: 0.0,
        upward: false,
        bold: false,
        italic: false,
        underline: false,
        family: "Arial".to_string(),
    }
}

impl Player {
    /// Logical units to device pixels.
    fn device(&self, point: Point) -> Point {
        let s = &self.state;
        let (x, y) = apply(s.world, point);
        let (window, view) = (s.window, s.viewport);
        // Pixels per logical unit; the metric modes grow upward.
        let metric = |mm: f64| (self.density.0 * mm, -self.density.1 * mm);
        let (sx, sy) = match s.map_mode {
            2 => metric(0.1),
            3 => metric(0.01),
            4 => metric(0.254),
            5 => metric(0.0254),
            6 => metric(25.4 / 1440.0),
            7 | 8 => {
                let sx = view.1.0 / non_zero(window.1.0);
                let sy = view.1.1 / non_zero(window.1.1);
                if s.map_mode == 7 {
                    let least = sx.abs().min(sy.abs());
                    (least.copysign(sx), least.copysign(sy))
                } else {
                    (sx, sy)
                }
            }
            _ => (1.0, 1.0),
        };
        (
            (x - window.0.0) * sx + view.0.0,
            (y - window.0.1) * sy + view.0.1,
        )
    }

    /// Device pixels to figure points.
    fn page(&self, (x, y): Point) -> Point {
        let mm = 72.0 / 25.4;
        (
            x / self.density.0 * mm - self.origin.0,
            y / self.density.1 * mm - self.origin.1,
        )
    }

    fn to_page(&self, point: Point) -> Point {
        self.page(self.device(point))
    }

    /// The figure length of a logical vector.
    fn length(&self, vector: Point) -> f64 {
        let zero = self.to_page((0.0, 0.0));
        let tip = self.to_page(vector);
        (tip.0 - zero.0).hypot(tip.1 - zero.1)
    }

    fn map(&mut self, points: &[Point]) -> Vec<Point> {
        self.points += points.len();
        points.iter().map(|&point| self.to_page(point)).collect()
    }

    /// The current subpath of the open path, opened at the cursor.
    fn extend(&mut self, points: Vec<Point>) {
        let cursor = self.to_page(self.state.cursor);
        if let Some(path) = &mut self.path {
            if path.last().is_none_or(|sub| sub.closed) {
                path.push(Subpath {
                    points: vec![cursor],
                    closed: false,
                });
            }
            if let Some(sub) = path.last_mut() {
                sub.points.extend(points);
            }
        } else {
            let mut all = vec![cursor];
            all.extend(points);
            self.stroke(vec![Subpath {
                points: all,
                closed: false,
            }]);
        }
    }

    /// A whole shape: into the open path, or painted at once.
    fn shape(&mut self, subpaths: Vec<Subpath>, filled: bool) {
        if let Some(path) = &mut self.path {
            path.extend(subpaths);
            return;
        }
        if filled {
            self.fill(subpaths.clone());
        }
        self.stroke(subpaths);
    }

    fn fill(&mut self, subpaths: Vec<Subpath>) {
        let Some(color) = self.state.brush.filter(|_| !self.state.silent) else {
            return;
        };
        let clipped = match self.state.clip {
            Some(clip) => subpaths
                .into_iter()
                .map(|sub| Subpath {
                    points: clip_polygon(sub.points, clip),
                    closed: true,
                })
                .collect(),
            None => subpaths,
        };
        self.figure.fill(clipped, color);
    }

    fn stroke(&mut self, subpaths: Vec<Subpath>) {
        let Some((color, width, logical)) = self.state.pen.filter(|_| !self.state.silent) else {
            return;
        };
        let pixel = 72.0 / 25.4 / self.density.0;
        let width = if logical {
            self.length((width, 0.0)).max(pixel)
        } else {
            width.max(1.0) * pixel
        };
        let clipped = match self.state.clip {
            Some(clip) => subpaths
                .into_iter()
                .flat_map(|sub| clip_polyline(sub, clip))
                .collect(),
            None => subpaths,
        };
        self.figure.stroke(clipped, color, width);
    }

    fn rectangle(&mut self, a: Point, b: Point) -> Subpath {
        Subpath {
            points: self.map(&[a, (b.0, a.1), b, (a.0, b.1)]),
            closed: true,
        }
    }

    fn select(&mut self, handle: u32) {
        let grey = |level: u32| Object::Brush(Some(rgb(level * 0x01_0101)));
        let object = if handle & 0x8000_0000 != 0 {
            match handle & 0x7FFF_FFFF {
                0 => grey(0xFF),
                1 => grey(0xC0),
                2 => grey(0x80),
                3 => grey(0x40),
                4 => grey(0x00),
                5 => Object::Brush(None),
                6 => Object::Pen(Some((rgb(0xFF_FFFF), 0.0, false))),
                7 => Object::Pen(Some((Color::default(), 0.0, false))),
                8 => Object::Pen(None),
                10..=17 => Object::Font(system_font()),
                _ => return,
            }
        } else {
            match self.objects.get(handle as usize) {
                Some(Some(object)) => object.clone(),
                _ => return,
            }
        };
        match object {
            Object::Pen(pen) => self.state.pen = pen,
            Object::Brush(brush) => self.state.brush = brush,
            Object::Font(font) => self.state.font = font,
        }
    }

    fn create(&mut self, handle: u32, object: Object) {
        let handle = handle as usize;
        if handle > 0xFFFF {
            return;
        }
        if self.objects.len() <= handle {
            self.objects.resize(handle + 1, None);
        }
        self.objects[handle] = Some(object);
    }

    fn clip_to(&mut self, a: Point, b: Point, intersect: bool) {
        let mut next = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
        if let Some(old) = self.state.clip.filter(|_| intersect) {
            next.0 = (next.0.0.max(old.0.0), next.0.1.max(old.0.1));
            next.1 = (next.1.0.min(old.1.0), next.1.1.min(old.1.1));
        }
        self.state.clip = Some(next);
    }

    fn play(&mut self, kind: u32, r: Record<'_>) -> Option<()> {
        match kind {
            // The poly shapes: 32 bit records, then their 16 bit twins.
            2..=6 | 85..=89 => {
                let short = kind >= 85;
                let points = r.points(28, r.u32(24)? as usize, short)?;
                let last = *points.last()?;
                let mapped = self.map(&points);
                match if short { kind - 83 } else { kind } {
                    2 => {
                        let mut curve = vec![*mapped.first()?];
                        bezier(&mut curve, &mapped[1..]);
                        self.shape(
                            vec![Subpath {
                                points: curve,
                                closed: false,
                            }],
                            false,
                        );
                    }
                    3 => self.shape(
                        vec![Subpath {
                            points: mapped,
                            closed: true,
                        }],
                        true,
                    ),
                    4 => self.shape(
                        vec![Subpath {
                            points: mapped,
                            closed: false,
                        }],
                        false,
                    ),
                    5 => {
                        let mut curve = vec![self.to_page(self.state.cursor)];
                        bezier(&mut curve, &mapped);
                        curve.remove(0);
                        self.points += curve.len();
                        self.extend(curve);
                        self.state.cursor = last;
                    }
                    _ => {
                        self.extend(mapped);
                        self.state.cursor = last;
                    }
                }
            }
            7 | 8 | 90 | 91 => {
                let short = kind >= 90;
                let closed = kind == 8 || kind == 91;
                let groups = r.u32(24)? as usize;
                let mut at = 32usize.checked_add(groups.checked_mul(4)?)?;
                r.slice(32, groups * 4)?;
                let mut subpaths = Vec::with_capacity(groups);
                for group in 0..groups {
                    let count = r.u32(32 + 4 * group)? as usize;
                    let points = r.points(at, count, short)?;
                    at += count * if short { 4 } else { 8 };
                    subpaths.push(Subpath {
                        points: self.map(&points),
                        closed,
                    });
                }
                self.shape(subpaths, closed);
            }
            9 => self.state.window.1 = r.pair(8)?,
            10 => self.state.window.0 = r.pair(8)?,
            11 => self.state.viewport.1 = r.pair(8)?,
            12 => self.state.viewport.0 = r.pair(8)?,
            17 => self.state.map_mode = r.u32(8)?,
            18 => self.state.opaque = r.u32(8)? == 2,
            20 => self.state.silent = r.u32(8)? == 11,
            22 => self.state.align = r.u32(8)?,
            24 => self.state.text_color = r.color(8)?,
            25 => self.state.back_color = r.color(8)?,
            27 => {
                self.state.cursor = r.pair(8)?;
                let start = self.to_page(self.state.cursor);
                if let Some(path) = &mut self.path {
                    path.push(Subpath {
                        points: vec![start],
                        closed: false,
                    });
                }
            }
            30 => {
                let (a, b) = r.rect(8)?;
                let (a, b) = (self.to_page(a), self.to_page(b));
                self.clip_to(a, b, true);
            }
            31 | 32 => {
                let (n, d) = r.rect(8)?;
                let (sx, sy) = (n.0 / non_zero(n.1), d.0 / non_zero(d.1));
                let extent = if kind == 31 {
                    &mut self.state.viewport.1
                } else {
                    &mut self.state.window.1
                };
                *extent = (extent.0 * sx, extent.1 * sy);
            }
            33 if self.saved.len() < 1024 => self.saved.push(self.state.clone()),
            34 => {
                let back = r.i32(8)?;
                let depth = self.saved.len() as i64;
                let level = if back < 0 {
                    depth + i64::from(back)
                } else {
                    i64::from(back) - 1
                };
                if (0..depth).contains(&level) {
                    self.state = self.saved[level as usize].clone();
                    self.saved.truncate(level as usize);
                }
            }
            35 => self.state.world = r.matrix(8)?,
            36 => match r.u32(32)? {
                1 => self.state.world = IDENTITY,
                2 => self.state.world = concat(r.matrix(8)?, self.state.world),
                3 => self.state.world = concat(self.state.world, r.matrix(8)?),
                4 => self.state.world = r.matrix(8)?,
                _ => {}
            },
            37 => self.select(r.u32(8)?),
            38 => {
                let pen = (r.color(24)?, f64::from(r.i32(16)?.max(0)), true);
                let visible = r.u32(12)? & 0xF != 5;
                self.create(r.u32(8)?, Object::Pen(visible.then_some(pen)));
            }
            95 => {
                let style = r.u32(28)?;
                let pen = (r.color(40)?, f64::from(r.u32(32)?), style & 0x1_0000 != 0);
                let visible = style & 0xF != 5 && r.u32(36)? != 1;
                self.create(r.u32(8)?, Object::Pen(visible.then_some(pen)));
            }
            39 => {
                let visible = r.u32(12)? != 1;
                let color = r.color(16)?;
                self.create(r.u32(8)?, Object::Brush(visible.then_some(color)));
            }
            // The pattern brushes paint nothing (declared lacuna).
            93 | 94 => self.create(r.u32(8)?, Object::Brush(None)),
            40 => {
                if let Some(slot) = self.objects.get_mut(r.u32(8)? as usize) {
                    *slot = None;
                }
            }
            42 => {
                let (a, b) = r.rect(8)?;
                let shape = self.arc(a, b, 0.0, std::f64::consts::TAU);
                self.shape(vec![shape], true);
            }
            43 | 44 => {
                let (a, b) = r.rect(8)?;
                let shape = self.rectangle(a, b);
                self.shape(vec![shape], true);
            }
            45..=47 => {
                let (a, b) = r.rect(8)?;
                let centre = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                let radius = (non_zero((b.0 - a.0) / 2.0), non_zero((b.1 - a.1) / 2.0));
                let angle =
                    |p: Point| ((centre.1 - p.1) / radius.1).atan2((p.0 - centre.0) / radius.0);
                let (from, mut to) = (angle(r.pair(24)?), angle(r.pair(32)?));
                if to <= from {
                    to += std::f64::consts::TAU;
                }
                let mut shape = self.arc(a, b, from, to);
                shape.closed = kind != 45;
                if kind == 47 {
                    shape.points.push(self.to_page(centre));
                }
                self.shape(vec![shape], kind != 45);
            }
            54 => {
                let point = r.pair(8)?;
                let mapped = self.map(&[point]);
                self.extend(mapped);
                self.state.cursor = point;
            }
            59 => self.path = Some(Vec::new()),
            60 => self.finished = self.path.take()?,
            61 => {
                if let Some(sub) = self.path.as_mut().and_then(|path| path.last_mut()) {
                    sub.closed = true;
                }
            }
            62..=64 => {
                let path = std::mem::take(&mut self.finished);
                if kind == 64 {
                    self.stroke(path);
                } else {
                    self.fill(path.clone());
                    if kind == 63 {
                        self.stroke(path);
                    }
                }
            }
            67 => {
                let path = std::mem::take(&mut self.finished);
                let mode = r.u32(8)?;
                let (a, b) = bounds(path.iter().flat_map(|sub| &sub.points))?;
                if mode == 5 || mode == 1 {
                    self.clip_to(a, b, mode == 1);
                }
            }
            68 => {
                self.path = None;
                self.finished.clear();
            }
            75 => {
                let (size, mode) = (r.u32(8)?, r.u32(12)?);
                if size == 0 {
                    if mode == 5 {
                        self.state.clip = None;
                    }
                    return Some(());
                }
                let count = r.u32(24)? as usize;
                let mut corners = Vec::new();
                r.slice(48, count.checked_mul(16)?)?;
                for index in 0..count {
                    let (a, b) = r.rect(48 + 16 * index)?;
                    corners.extend([self.page(a), self.page(b)]);
                }
                let (a, b) = bounds(corners.iter())?;
                if mode == 5 || mode == 1 {
                    self.clip_to(a, b, mode == 1);
                }
            }
            76 | 77 | 114 => {
                let (at, size) = (r.pair(24)?, r.pair(32)?);
                let to = (at.0 + size.0, at.1 + size.1);
                let code = r.u32(40)?;
                let brush = match code {
                    _ if kind == 114 => None,
                    0x00F0_0021 => self.state.brush,
                    0x0000_0042 => Some(Color::default()),
                    0x00FF_0062 => Some(rgb(0xFF_FFFF)),
                    _ => None,
                };
                if let Some(color) = brush {
                    let shape = self.rectangle(at, to);
                    let old = self.state.brush.replace(color);
                    self.fill(vec![shape]);
                    self.state.brush = old;
                } else if kind == 114 || code == 0x00CC_0020 {
                    let mut bitmap = self.dib(r, 84)?;
                    if kind == 114 {
                        bitmap.blend(code);
                    } else {
                        bitmap.alpha.fill(255);
                    }
                    self.bitmap(at, to, bitmap);
                }
            }
            81 => {
                let (at, size) = (r.pair(24)?, r.pair(72)?);
                let to = (at.0 + size.0, at.1 + size.1);
                let mut bitmap = self.dib(r, 48)?;
                match r.u32(68)? {
                    0x00EE_0086 => self.mask = Some((at, to, bitmap)),
                    0x0088_00C6 => {
                        // The masked pair: white mask pixels show the
                        // image, black ones keep the page.
                        let (_, _, mask) =
                            self.mask.take().filter(|(a, b, _)| *a == at && *b == to)?;
                        bitmap.mask(&mask);
                        self.bitmap(at, to, bitmap);
                    }
                    0x00CC_0020 => {
                        bitmap.alpha.fill(255);
                        self.bitmap(at, to, bitmap);
                    }
                    _ => {}
                }
            }
            82 => {
                let face: Vec<u16> = (0..32)
                    .map_while(|index| r.u16(40 + 2 * index))
                    .take_while(|&unit| unit != 0)
                    .collect();
                let mut family = String::from_utf16_lossy(&face);
                let flags = r.u32(32)?;
                let mut bold = r.i32(28)? >= 600;
                // Some producers write the style into the family name.
                if let Some(plain) = family.strip_suffix(" Bold") {
                    family = plain.to_string();
                    bold = true;
                }
                let font = Font {
                    height: f64::from(r.i32(12)?),
                    upward: (450..1350).contains(&r.i32(20)?.rem_euclid(3600)),
                    bold,
                    italic: flags & 0xFF != 0,
                    underline: flags & 0xFF00 != 0,
                    family,
                };
                self.create(r.u32(8)?, Object::Font(font));
            }
            83 | 84 => self.text(r, kind == 84)?,
            _ => {}
        }
        Some(())
    }

    fn text(&mut self, r: Record<'_>, wide: bool) -> Option<()> {
        let count = r.u32(44)? as usize;
        let start = r.u32(48)? as usize;
        let options = r.u32(52)?;
        if options & 0x02 != 0 && !self.state.silent {
            let (a, b) = r.rect(56)?;
            let shape = self.rectangle(a, b);
            let old = self.state.brush.replace(self.state.back_color);
            self.fill(vec![shape]);
            self.state.brush = old;
        }
        // Glyph indices carry no text (declared lacuna).
        if options & 0x10 != 0 || count == 0 {
            return None;
        }
        let value = if wide {
            let bytes = r.slice(start, count.checked_mul(2)?)?;
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        } else {
            r.slice(start, count)?
                .iter()
                .map(|&b| char::from(b))
                .collect()
        };
        let value: String = value
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let step = if options & 0x2000 != 0 { 8 } else { 4 };
        let offset = r.u32(72)? as usize;
        let unit = self.length((1.0, 0.0));
        let advances: Option<Vec<f64>> = (offset != 0)
            .then(|| {
                r.slice(offset, count.checked_mul(step)?)?;
                (0..count)
                    .map(|index| Some(f64::from(r.i32(offset + index * step)?) * unit))
                    .collect()
            })
            .flatten();
        let s = &self.state;
        let origin = if s.align & 1 != 0 {
            s.cursor
        } else {
            r.pair(36)?
        };
        let at = self.to_page(origin);
        if let Some((a, b)) = s.clip {
            let slack = 2.0;
            let inside = at.0 <= b.0 + slack && at.1 >= a.1 - slack;
            if !inside {
                return None;
            }
        }
        if s.silent {
            return None;
        }
        let height = s.font.height;
        let length = self.length((0.0, height.abs()));
        let size = if height < 0.0 {
            TextSize::Em(length)
        } else if height > 0.0 {
            TextSize::Cell(length)
        } else {
            TextSize::Em(12.0 * 72.0 / 25.4 / self.density.1)
        };
        let text = Text {
            value,
            at,
            h: match s.align & 6 {
                6 => HAnchor::Center,
                2 => HAnchor::Right,
                _ => HAnchor::Left,
            },
            v: match s.align & 24 {
                24 => VAnchor::Baseline,
                8 => VAnchor::Bottom,
                _ => VAnchor::Top,
            },
            size,
            family: s.font.family.clone(),
            bold: s.font.bold,
            italic: s.font.italic,
            underline: s.font.underline,
            color: s.text_color,
            upward: s.font.upward,
            background: s.opaque.then_some(s.back_color),
            advances,
        };
        self.figure.text(text);
        Some(())
    }

    /// An elliptic arc of the box, counterclockwise from `from`.
    fn arc(&mut self, a: Point, b: Point, from: f64, to: f64) -> Subpath {
        let centre = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let radius = ((b.0 - a.0) / 2.0, (b.1 - a.1) / 2.0);
        let points: Vec<Point> = (0..=64)
            .map(|step| {
                let t = from + (to - from) * f64::from(step) / 64.0;
                (centre.0 + radius.0 * t.cos(), centre.1 - radius.1 * t.sin())
            })
            .collect();
        Subpath {
            points: self.map(&points),
            closed: true,
        }
    }

    fn bitmap(&mut self, from: Point, to: Point, bitmap: Bitmap) {
        if self.state.silent {
            return;
        }
        let (from, to) = (self.to_page(from), self.to_page(to));
        self.figure.bitmap(from, to, bitmap.into_image());
    }

    /// The device independent bitmap whose offsets sit at `at`.
    fn dib(&self, r: Record<'_>, at: usize) -> Option<Bitmap> {
        let info = Record(r.slice(r.u32(at)? as usize, r.u32(at + 4)? as usize)?);
        let bits = r.slice(r.u32(at + 8)? as usize, r.u32(at + 12)? as usize)?;
        Bitmap::read(info, bits)
    }
}

fn non_zero(value: f64) -> f64 {
    if value == 0.0 { 1.0 } else { value }
}

/// Flattens the cubic segments of `points` onto `out` (whose last
/// point is the start of the first one).
fn bezier(out: &mut Vec<Point>, points: &[Point]) {
    for segment in points.as_chunks::<3>().0 {
        let Some(&p0) = out.last() else { return };
        let (p1, p2, p3) = (segment[0], segment[1], segment[2]);
        let span = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1);
        let length = span(p0, p1) + span(p1, p2) + span(p2, p3);
        let steps = (length * 4.0).sqrt().ceil().clamp(3.0, 32.0) as u32;
        for step in 1..=steps {
            let t = f64::from(step) / f64::from(steps);
            let u = 1.0 - t;
            let mix = |a: f64, b: f64, c: f64, d: f64| {
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            out.push((mix(p0.0, p1.0, p2.0, p3.0), mix(p0.1, p1.1, p2.1, p3.1)));
        }
    }
}

fn bounds<'p>(points: impl Iterator<Item = &'p Point>) -> Option<(Point, Point)> {
    points.fold(None, |found, &(x, y)| {
        Some(match found {
            None => ((x, y), (x, y)),
            Some((a, b)) => ((a.0.min(x), a.1.min(y)), (b.0.max(x), b.1.max(y))),
        })
    })
}

/// A polygon cut by a rectangle, one half plane at a time.
fn clip_polygon(mut points: Vec<Point>, (low, high): (Point, Point)) -> Vec<Point> {
    let planes: [(bool, f64, f64); 4] = [
        (true, low.0, 1.0),
        (true, high.0, -1.0),
        (false, low.1, 1.0),
        (false, high.1, -1.0),
    ];
    for (horizontal, edge, sign) in planes {
        let depth = |p: Point| ((if horizontal { p.0 } else { p.1 }) - edge) * sign;
        let mut kept = Vec::with_capacity(points.len());
        for (index, &point) in points.iter().enumerate() {
            let before = points[(index + points.len() - 1) % points.len()];
            let (d0, d1) = (depth(before), depth(point));
            if (d0 < 0.0) != (d1 < 0.0) {
                let t = d0 / (d0 - d1);
                kept.push((
                    before.0 + (point.0 - before.0) * t,
                    before.1 + (point.1 - before.1) * t,
                ));
            }
            if d1 >= 0.0 {
                kept.push(point);
            }
        }
        points = kept;
    }
    points
}

/// The pieces of a polyline inside a rectangle.
fn clip_polyline(sub: Subpath, clip: (Point, Point)) -> Vec<Subpath> {
    let inside =
        |p: &Point| p.0 >= clip.0.0 && p.0 <= clip.1.0 && p.1 >= clip.0.1 && p.1 <= clip.1.1;
    if sub.points.iter().all(inside) {
        return vec![sub];
    }
    let mut points = sub.points;
    if sub.closed {
        points.extend(points.first().copied());
    }
    let mut pieces: Vec<Subpath> = Vec::new();
    for pair in points.windows(2) {
        let Some((a, b)) = clip_segment(pair[0], pair[1], clip) else {
            continue;
        };
        match pieces.last_mut() {
            Some(piece) if piece.points.last() == Some(&a) => piece.points.push(b),
            _ => pieces.push(Subpath {
                points: vec![a, b],
                closed: false,
            }),
        }
    }
    pieces
}

fn clip_segment(a: Point, b: Point, (low, high): (Point, Point)) -> Option<(Point, Point)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut enter, mut leave) = (0.0f64, 1.0f64);
    for (step, room) in [
        (-dx, a.0 - low.0),
        (dx, high.0 - a.0),
        (-dy, a.1 - low.1),
        (dy, high.1 - a.1),
    ] {
        if step == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if step < 0.0 {
            enter = enter.max(room / step);
        } else {
            leave = leave.min(room / step);
        }
    }
    let seat = |t: f64| {
        if t == 0.0 {
            a
        } else if t == 1.0 {
            b
        } else {
            (a.0 + dx * t, a.1 + dy * t)
        }
    };
    (enter <= leave).then(|| (seat(enter), seat(leave)))
}

/// A decoded bitmap, rows from the top.
struct Bitmap {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
    alpha: Vec<u8>,
}

impl Bitmap {
    /// Reads an uncompressed 1, 4, 8, 24 or 32 bit bitmap.
    fn read(info: Record<'_>, bits: &[u8]) -> Option<Bitmap> {
        let head = info.u32(0)? as usize;
        let width = usize::try_from(info.i32(4)?).ok()?;
        let rows = info.i32(8)?;
        let height = rows.unsigned_abs() as usize;
        let depth = usize::from(info.u16(14)?);
        let packing = info.u32(16)?;
        if width == 0 || height == 0 || width.checked_mul(height)? > MAX_PIXELS {
            return None;
        }
        // The 32 bit field masks of the usual order read as plain.
        let plain = packing == 0 || (packing == 3 && depth == 32);
        if !plain || !matches!(depth, 1 | 4 | 8 | 16 | 24 | 32) {
            return None;
        }
        let stride = width.checked_mul(depth)?.div_ceil(32) * 4;
        if bits.len() < stride.checked_mul(height)? {
            return None;
        }
        let mut rgb = Vec::with_capacity(width * height * 3);
        let mut alpha = Vec::with_capacity(width * height);
        for y in 0..height {
            let row = if rows > 0 { height - 1 - y } else { y };
            let row = &bits[row * stride..(row + 1) * stride];
            for x in 0..width {
                let pixel = match depth {
                    16 => {
                        let word = u16::from_le_bytes([row[x * 2], row[x * 2 + 1]]);
                        let five = |shift: u16| {
                            let value = (word >> shift & 0x1F) as u8;
                            value << 3 | value >> 2
                        };
                        [five(0), five(5), five(10), 255]
                    }
                    24 => [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255],
                    32 => [row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]],
                    _ => {
                        let per_byte = 8 / depth;
                        let shift = 8 - depth * (x % per_byte + 1);
                        let index = usize::from(row[x / per_byte] >> shift) & ((1 << depth) - 1);
                        let entry = info.slice(head.checked_add(index * 4)?, 4)?;
                        [entry[0], entry[1], entry[2], 255]
                    }
                };
                rgb.extend([pixel[2], pixel[1], pixel[0]]);
                alpha.push(pixel[3]);
            }
        }
        // The fourth byte means alpha only to `EMR_ALPHABLEND`.
        Some(Bitmap {
            width,
            height,
            rgb,
            alpha,
        })
    }

    /// The `BLENDFUNCTION` of `EMR_ALPHABLEND`: premultiplied pixels
    /// when the source alpha flag is set, times the constant alpha.
    fn blend(&mut self, function: u32) {
        let constant = (function >> 16) & 0xFF;
        let per_pixel = function >> 24 == 1;
        for (index, alpha) in self.alpha.iter_mut().enumerate() {
            let own = if per_pixel { u32::from(*alpha) } else { 255 };
            if per_pixel && own > 0 {
                for channel in &mut self.rgb[index * 3..index * 3 + 3] {
                    *channel = (u32::from(*channel) * 255 / own).min(255) as u8;
                }
            }
            *alpha = (own * constant / 255) as u8;
        }
    }

    fn mask(&mut self, mask: &Bitmap) {
        for y in 0..self.height {
            for x in 0..self.width {
                let at = (y * mask.height / self.height) * mask.width + x * mask.width / self.width;
                self.alpha[y * self.width + x] = if mask.rgb[at * 3] > 127 { 255 } else { 0 };
            }
        }
    }

    fn into_image(self) -> RenderImageXObject {
        let opaque = self.alpha.iter().all(|&value| value == 255);
        RenderImageXObject {
            width_px: self.width as u32,
            height_px: self.height as u32,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: self.rgb,
                alpha: (!opaque).then_some(self.alpha),
            },
        }
    }
}
