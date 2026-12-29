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

//! Public types of the font store (interface I-04): style flags,
//! resolution outcomes, face metrics, report notes and errors.

use std::path::PathBuf;
use std::sync::Arc;

/// Requested/effective style flags of a face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FontStyle {
    pub bold: bool,
    pub italic: bool,
}

/// Origin of the effective family (R-10 par. 4.1/4.5).
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontOrigin {
    /// `FontStoreConfig::extra_dirs[i]`.
    Configured(usize),
    /// The canonical Windows font directories.
    System,
    /// The OFL bundle shipped with the product.
    Bundle,
    /// Nothing resolved: the deterministic fallback face (R-10 4.5).
    LastResort,
}

/// A substitution-table hit (R-10 par. 4.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Substitution {
    /// The requested spelling, e.g. "Calibri".
    pub original: String,
    /// The effective family, e.g. "Carlito".
    pub replacement: String,
}

/// One indexed face (metrics in font units, R-10 par. 4.6).
#[derive(Debug, Clone)]
pub struct FaceInfo {
    /// nameID 2/17, e.g. "Bold".
    pub subfamily: String,
    /// The face's real PostScript name (nameID 6), e.g.
    /// "TimesNewRomanPSMT" — the name an embedded font carries in the
    /// PDF (law L-PSNAME, DOCX-NEW causa 14). `None` when the face
    /// declares no nameID 6.
    pub postscript_name: Option<String>,
    /// From the OS/2 style flags.
    pub style: FontStyle,
    pub metrics: FontMetrics,
    pub path: PathBuf,
    /// Index of the face inside its file (TTC).
    pub face_index: u32,
}

/// Outcome of resolving one family through the cascade.
#[derive(Debug, Clone)]
pub struct ResolvedFamily {
    /// The requested family (post I-03 cascade).
    pub requested: String,
    /// The effective family (post substitution).
    pub family: String,
    pub origin: FontOrigin,
    /// `Some` when the R-10 par. 4.3 table fired.
    pub substituted: Option<Substitution>,
    /// G3 L-FONTTABLE (b): the structural class decision behind the
    /// resolution, `None` on every other path (the cascade, the
    /// flat rows, the metric table, LastResort). The BOLD usage of
    /// the plain swiss, script and serif-default classes switches
    /// FAMILY (Arial Black / Segoe Script / Bodoni MT Black - the
    /// verbale's M1 matrix), a style-qualified modulation
    /// [`FontStore::select`] applies on top; a name token that
    /// already switched the family clears the marker (the token
    /// decided).
    pub class: Option<ClassResolution>,
    pub faces: Vec<FaceInfo>,
}

/// The structural class decision (G3 L-FONTTABLE (b), I-04
/// amendment): which fontTable class a missing family resolved
/// through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassResolution {
    /// The swiss class (`fixed_pitch` = the mono posture the
    /// swiss + fixed-pitch voice takes).
    Swiss { fixed_pitch: bool },
    /// The script class.
    Script,
    /// The serif default: roman, modern, decorative, the no-class
    /// fallthrough and the theme bypass.
    SerifDefault,
}

impl ClassResolution {
    /// The family the BOLD usage of the class switches to (the
    /// verbale's M1 matrix; `None` when the class's own family
    /// carries the bold face and `nearest_face` decides).
    pub(crate) fn bold_family(self) -> Option<&'static str> {
        match self {
            Self::Swiss { fixed_pitch: false } => Some("Arial Black"),
            // The mono posture keeps the family (Consolas-Bold).
            Self::Swiss { fixed_pitch: true } => None,
            // Segoe Script carries its own bold face on the bench.
            Self::Script => Some("Segoe Script"),
            Self::SerifDefault => Some("Bodoni MT Black"),
        }
    }
}

/// The face chosen for one family + style request.
#[derive(Debug, Clone)]
pub struct SelectedFont {
    pub requested: String,
    pub family: String,
    pub origin: FontOrigin,
    pub substituted: Option<Substitution>,
    pub subfamily: String,
    /// The face's real PostScript name (nameID 6), e.g.
    /// "TimesNewRomanPSMT" — the name an embedded font carries in the
    /// PDF (law L-PSNAME, DOCX-NEW causa 14). `None` when the face
    /// declares no nameID 6 (the consumer falls back to constructing).
    pub postscript_name: Option<String>,
    /// The style of the chosen face.
    pub style: FontStyle,
    /// `true` when the face is not an exact style match (R-10 4.4).
    pub approximated: bool,
    pub metrics: FontMetrics,
    pub path: PathBuf,
    pub face_index: u32,
}

/// hhea vertical metrics, in font units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VMetrics {
    pub ascender: i16,
    pub descender: i16,
    pub line_gap: i16,
}

/// OS/2 usWinAscent/Descent, in font units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WinMetrics {
    pub ascent: i16,
    pub descent: i16,
}

/// The post header underline metrics (I-04 amendment, ratified
/// 11 Nov 2026): raw `underlinePosition`/`underlineThickness`
/// table fields, in font units. They live in the common 32-byte
/// header, present in every version of the table including 3.0
/// (no glyph names) — the T12 underline law reads them from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PostMetrics {
    pub underline_position: i16,
    pub underline_thickness: i16,
}

/// Every family of vertical metrics the store exposes (R-10 par. 4.6).
///
/// Which one governs the line height is deliberately not decided
/// here: it is an R-11/T11 decision on bench evidence (R-10 D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontMetrics {
    pub units_per_em: u16,
    pub hhea: VMetrics,
    pub os2_typo: VMetrics,
    pub os2_win: WinMetrics,
    /// OS/2 v2+ sCapHeight.
    pub cap_height: Option<i16>,
    /// post header underline metrics (I-04 amendment).
    pub post: PostMetrics,
}

/// Face bytes ready for the shaper (T10) and the embedder (T12).
#[derive(Debug, Clone)]
pub struct FontFace {
    pub bytes: Arc<[u8]>,
    pub face_index: u32,
}

/// The ink of one character (I-04 amendment, T27b, R-16): the cmap
/// glyph id, the hmtx advance and the outline box, all in em units —
/// the raw material of the math pen law (R-16 L7: the side bearings
/// anchor the pen, the ink spans close the gaps). A blank glyph has
/// no outline: its ink is the `[lsb, advance]` span with a
/// zero-height y, the declared convention the math space atom
/// follows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphInk {
    /// The glyph id the cmap resolves the character to.
    pub gid: u16,
    /// The hmtx advance, in em units.
    pub advance_em: f64,
    /// The left edge of the ink, in em units (the glyf bbox x_min;
    /// the hmtx lsb for a blank glyph).
    pub ink_x0_em: f64,
    /// The right edge of the ink, in em units.
    pub ink_x1_em: f64,
    /// The bottom edge of the ink, in em units (up-positive).
    pub ink_y0_em: f64,
    /// The top edge of the ink, in em units (up-positive).
    pub ink_y1_em: f64,
}

impl FontFace {
    /// Whether the face serves a bold without a simulated one (law
    /// L-SYNTHSTYLE, R-10): a weight of 600 or a variable weight.
    pub fn is_bold_enough(&self) -> bool {
        ttf_parser::Face::parse(&self.bytes, self.face_index).is_ok_and(|face| {
            face.weight().to_number() >= 600
                || face
                    .variation_axes()
                    .into_iter()
                    .any(|axis| axis.tag == ttf_parser::Tag::from_bytes(b"wght"))
        })
    }

    /// The ink of one character (I-04 amendment, T27b, R-16): the
    /// glyph id from the cmap, the advance from hmtx and the box
    /// from the glyf outline header — read on demand, like
    /// [`FontStore::load`] the method is stateless. A character off
    /// the cmap has no ink (`None`, the math walk's
    /// unmapped-transparent regime); a blank glyph (no outline) inks
    /// the `[lsb, advance]` span with a zero-height y.
    pub fn glyph_ink(&self, character: char) -> Option<GlyphInk> {
        let face = ttf_parser::Face::parse(&self.bytes, self.face_index).ok()?;
        let gid = face.glyph_index(character)?;
        let upem = f64::from(face.units_per_em());
        let advance = f64::from(face.glyph_hor_advance(gid)?);
        let (x0, x1, y0, y1) = match face.glyph_bounding_box(gid) {
            Some(rect) => (
                f64::from(rect.x_min),
                f64::from(rect.x_max),
                f64::from(rect.y_min),
                f64::from(rect.y_max),
            ),
            None => {
                let lsb = f64::from(face.glyph_hor_side_bearing(gid).unwrap_or(0));
                (lsb, advance, 0.0, 0.0)
            }
        };
        Some(GlyphInk {
            gid: gid.0,
            advance_em: advance / upem,
            ink_x0_em: x0 / upem,
            ink_x1_em: x1 / upem,
            ink_y0_em: y0 / upem,
            ink_y1_em: y1 / upem,
        })
    }

    /// The ink of a glyph leaning by `slant` (R-16, L-MATHOBJECT): the
    /// horizontal extent follows the sheared outline, everything else is
    /// [`FontFace::glyph_ink`]'s.
    pub fn glyph_ink_slanted(&self, character: char, slant: f64) -> Option<GlyphInk> {
        let mut ink = self.glyph_ink(character)?;
        let face = ttf_parser::Face::parse(&self.bytes, self.face_index).ok()?;
        let mut span = SlantedSpan::new(slant);
        if face
            .outline_glyph(ttf_parser::GlyphId(ink.gid), &mut span)
            .is_some()
            && span.x0 <= span.x1
        {
            let upem = f64::from(face.units_per_em());
            ink.ink_x0_em = span.x0 / upem;
            ink.ink_x1_em = span.x1 / upem;
        }
        Some(ink)
    }

    /// The closed contours of a glyph and its advance, in ems with y
    /// upwards (L-WORDART, R-49), the curves already divided. `None` for a
    /// character off the cmap; a blank glyph has no contour.
    pub fn glyph_contours(&self, character: char) -> Option<GlyphContours> {
        let face = ttf_parser::Face::parse(&self.bytes, self.face_index).ok()?;
        let gid = face.glyph_index(character)?;
        let upem = f64::from(face.units_per_em());
        let mut paths = ContourPen::default();
        let _ = face.outline_glyph(gid, &mut paths);
        for point in paths.contours.iter_mut().flatten() {
            *point = (point.0 / upem, point.1 / upem);
        }
        paths.contours.retain(|contour| contour.len() > 2);
        Some(GlyphContours {
            advance_em: f64::from(face.glyph_hor_advance(gid)?) / upem,
            contours: paths.contours,
        })
    }

    /// The natural `hmtx` advance of one glyph id, in font units
    /// (L-WDECL, lotto 20): the width the embedded subset program
    /// carries, unlike the shaped advance a kern-enabled run
    /// measures (the GPOS pair adjustment of one particular
    /// occurrence). Stateless like [`FontFace::glyph_ink`]; `None`
    /// when the face does not parse or the glyph has no entry.
    pub fn glyph_advance_units(&self, gid: u16) -> Option<u16> {
        let face = ttf_parser::Face::parse(&self.bytes, self.face_index).ok()?;
        face.glyph_hor_advance(ttf_parser::GlyphId(gid))
    }
}

/// The outline of one glyph, see [`FontFace::glyph_contours`].
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphContours {
    /// The advance, in ems.
    pub advance_em: f64,
    /// The closed contours, in ems.
    pub contours: Vec<Vec<(f64, f64)>>,
}

/// Collects the contours of an outline, its curves divided in chords.
#[derive(Default)]
struct ContourPen {
    contours: Vec<Vec<(f64, f64)>>,
}

impl ContourPen {
    /// The chords of one curve.
    const STEPS: u32 = 8;

    fn curve(&mut self, controls: &[(f32, f32)], weigh: impl Fn(f64) -> Vec<f64>) {
        let Some(contour) = self.contours.last_mut() else {
            return;
        };
        let mut points = vec![contour.last().copied().unwrap_or_default()];
        points.extend(controls.iter().map(|&(x, y)| (f64::from(x), f64::from(y))));
        for step in 1..=Self::STEPS {
            let weights = weigh(f64::from(step) / f64::from(Self::STEPS));
            contour.push(blend(&points, &weights));
        }
    }
}

impl ttf_parser::OutlineBuilder for ContourPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.contours.push(vec![(f64::from(x), f64::from(y))]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        if let Some(contour) = self.contours.last_mut() {
            contour.push((f64::from(x), f64::from(y)));
        }
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.curve(&[(x1, y1), (x, y)], |t| {
            let s = 1.0 - t;
            vec![s * s, 2.0 * t * s, t * t]
        });
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.curve(&[(x1, y1), (x2, y2), (x, y)], |t| {
            let s = 1.0 - t;
            vec![s * s * s, 3.0 * t * s * s, 3.0 * t * t * s, t * t * t]
        });
    }

    fn close(&mut self) {}
}

/// The horizontal extent of an outline sheared by `slant`.
struct SlantedSpan {
    slant: f64,
    pen: (f64, f64),
    x0: f64,
    x1: f64,
}

impl SlantedSpan {
    /// The points sampled on one curve.
    const STEPS: u32 = 8;

    fn new(slant: f64) -> Self {
        Self {
            slant,
            pen: (0.0, 0.0),
            x0: f64::INFINITY,
            x1: f64::NEG_INFINITY,
        }
    }

    fn add(&mut self, (x, y): (f64, f64)) {
        let x = x + self.slant * y;
        self.x0 = self.x0.min(x);
        self.x1 = self.x1.max(x);
    }

    /// Adds the curve `at` draws from 0 to 1 and moves the pen to its end.
    fn curve(&mut self, at: impl Fn(f64) -> (f64, f64)) {
        for step in 1..=Self::STEPS {
            self.add(at(f64::from(step) / f64::from(Self::STEPS)));
        }
        self.pen = at(1.0);
    }
}

impl ttf_parser::OutlineBuilder for SlantedSpan {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pen = (f64::from(x), f64::from(y));
        self.add(self.pen);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.move_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let points = [
            self.pen,
            (f64::from(x1), f64::from(y1)),
            (f64::from(x), f64::from(y)),
        ];
        self.curve(|t| {
            let weights = [(1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t];
            blend(&points, &weights)
        });
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let points = [
            self.pen,
            (f64::from(x1), f64::from(y1)),
            (f64::from(x2), f64::from(y2)),
            (f64::from(x), f64::from(y)),
        ];
        self.curve(|t| {
            let s = 1.0 - t;
            let weights = [s * s * s, 3.0 * t * s * s, 3.0 * t * t * s, t * t * t];
            blend(&points, &weights)
        });
    }

    fn close(&mut self) {}
}

/// The weighted sum of the control points of a curve.
fn blend(points: &[(f64, f64)], weights: &[f64]) -> (f64, f64) {
    points
        .iter()
        .zip(weights)
        .fold((0.0, 0.0), |(x, y), (point, weight)| {
            (x + point.0 * weight, y + point.1 * weight)
        })
}

/// Typed transparency notes of the report (pattern `StyleNote`).
#[non_exhaustive]
#[derive(Debug, Clone)]
pub enum FontNote {
    /// A family fell back to LastResort (R-10 par. 4.5).
    MissingFont { family: String },
    /// The requested style had no exact face (R-10 par. 4.4).
    FaceApproximated {
        family: String,
        requested: FontStyle,
        used: FontStyle,
    },
    /// The substitution table fired (R-10 par. 4.3).
    Substituted {
        original: String,
        replacement: String,
    },
    /// A file in a source was skipped at indexing time.
    SkippedInvalidFont { path: PathBuf },
    /// A configured directory does not exist.
    FontDirMissing { path: PathBuf },
}

/// One aggregate row of the report: every `select` call with the same
/// (folded family, style) request folds into one row — the first
/// requested spelling is the one the row keeps — with the count of
/// the calls that folded into it (R-10 par. 4.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontResolution {
    /// The first requested family spelling, e.g. "Calibri".
    pub requested: String,
    /// The effective family, post substitution (e.g. "Carlito").
    pub family: String,
    /// The requested style — the second half of the aggregate key.
    pub requested_style: FontStyle,
    pub origin: FontOrigin,
    /// `Some` when the R-10 par. 4.3 table fired.
    pub substituted: Option<Substitution>,
    /// The subfamily of the selected face, e.g. "Bold".
    pub subfamily: String,
    /// The style of the selected face.
    pub style: FontStyle,
    /// `true` when the face is not an exact style match (R-10 4.4).
    pub approximated: bool,
    /// How many `select` calls folded into this row.
    pub count: usize,
}

/// Aggregate of the resolutions performed so far (R-10 par. 4.7): the
/// typed notes — with multiplicity, indexing time included — plus one
/// row per (folded family, style) selection, in first-request order,
/// with counts. The rows are the completion micro-task T09b of the
/// 10 Nov 2026 review (rilievo R1, ratified): the sum of the counts
/// equals the number of `select` calls performed (I-04), while
/// `resolve` alone does not aggregate.
#[derive(Debug, Clone, Default)]
pub struct FontReport {
    pub notes: Vec<FontNote>,
    pub resolutions: Vec<FontResolution>,
}

/// The strict outcome of `FontStore::require`: every family that fell
/// back to LastResort, in request order, deduplicated per family.
#[derive(Debug, Clone)]
pub struct MissingFonts {
    pub families: Vec<String>,
}

/// Errors of opening the sources (I-04: `resolve`/`select` never
/// fail; only opening and loading do).
#[non_exhaustive]
#[derive(Debug)]
pub enum FontStoreError {
    /// A source directory could not be opened (other than missing).
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// Every source was empty or unusable.
    NoFontsIndexed,
}

/// Errors of `FontStore::load`.
#[non_exhaustive]
#[derive(Debug)]
pub enum FontError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The face was indexed but does not parse anymore.
    InvalidFont { path: PathBuf },
    /// An embedded DOCX font (N2-2, law L-EMB1/L-EMB4) that does not
    /// de-obfuscate or parse - the composition falls back to the
    /// ordinary cascade for that family.
    InvalidEmbeddedFont,
}
