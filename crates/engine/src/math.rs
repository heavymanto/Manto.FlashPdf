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

//! The OMML math zone composition (task T27b, rule R-16, ratifica
//! differita alla revisione di serie T27): the pure box law that
//! turns a [`MathZone`] tree into the placed [`RenderMath`] - the
//! atoms with pen positions and baselines, the fraction bars, the
//! unmapped characters and the ink width - plus the ink box the
//! line metrics blend with the pilcrow (law L8, the T19 image
//! pattern). Pure math over the faces' glyph ink: no I/O, no
//! shaper, no layout. The face selection and the guard probe live
//! in [`crate::compose`] (the `FontTable` owns the faces); the PDF
//! emission is T27c.
//!
//! Declared lacunae (R-16 par. 5, zero instances in the corpus and
//! the campaign): a zone always sits alone on its own line, so
//! math inline in text breaks the line (L10 measures the golden
//! flowing it - T27c territory); the sub attach mirrors the sup
//! law (par. 5.3); `÷`, `>=` and `\\` stay unmapped (par. 5.5 -
//! expected LSI by family, off the measured map); the inter-atom
//! gap G scales with the next atom's size (the measured law is
//! 12-pt only); nested scripts at level >= 2 keep the level-1
//! attach (par. 5.9).

use docx_model::{MathNode, MathZone};
use fonts::FontFace;
use mantoconvert_units::Twips;
use pdf_out::{RenderMath, RenderMathAtom, RenderMathBar};

/// The L1 map family (R-16 L1/Q4): both faces of the minimum
/// perimeter, resolved through the normal R-10 cascade.
pub(crate) const FAMILY: &str = "Liberation Serif";

/// The OpenSymbol fallback family (T30b, the R-16 L1-bis): the
/// golden master's own carrier for the math characters the two L1
/// faces lack.
pub(crate) const FALLBACK_FAMILY: &str = "OpenSymbol";

/// The second fallback family (T31b): the golden master's carrier
/// for the four codepoints OpenSymbol lacks (`↦` U+21A6, `⋃`
/// U+22C3, `⋄` U+22C4, `⋆` U+22C6 — the T31 passo-0 census). A
/// proprietary Windows system font: resolved from the cascade,
/// never bundled (ADR-0018 covers OpenSymbol alone).
pub(crate) const FALLBACK2_FAMILY: &str = "Lucida Sans Unicode";

/// The sentinel render-font index of the fallback atoms (T30b):
/// `usize::MAX` while composing, rewritten to the real index when -
/// and only when - the font actually registers (a document without
/// fallback characters stays byte-identical).
pub(crate) const FALLBACK_FONT: usize = usize::MAX;
/// The sentinel of the second fallback atoms (T31b), the twin law.
pub(crate) const FALLBACK2_FONT: usize = usize::MAX - 1;

/// The math body size (R-16 L2): 12.00 pt fixed, blind to the host
/// paragraph's size.
const MATH_SIZE_PT: f64 = 12.0;

/// The inter-atom ink-to-ink gap (R-16 L7): G = 5/24 em.
const GAP_EM: f64 = 5.0 / 24.0;

/// The fraction bar (R-16 L3): the bottom sits 0.2533 em above the
/// main baseline, the thickness is 0.05 em.
const BAR_BOTTOM_EM: f64 = 0.2533;
const BAR_THICKNESS_EM: f64 = 0.05;

/// The border LibreOffice grows around the ink of a glyph (R-16,
/// L-MATHOBJECT): two borders and a tenth of an em make the gap G.
const BORDER_EM: f64 = (GAP_EM - 0.1) / 2.0;

/// The room a formula object keeps past a fraction bar (L-MATHOBJECT).
const BAR_ROOM_EM: f64 = 0.05;

/// The room of the object above and below its rows, in pt (L-MATHSEAT).
const OBJECT_ROOM_PT: f64 = 0.05;

/// How much a glyph standing in for the italic face leans (L-MATHOBJECT).
const STAND_IN_SLANT: f64 = 0.3463;

/// The bar-to-num/den ink gap (R-16 L3): 0.05 em.
const BAR_GAP_EM: f64 = 0.05;

/// The script laws (R-16 L5 with the passo-0 errata): size
/// `round_twips(0.60 x parent)`, attach `0.144 em x script size`
/// ink-to-ink, sup baseline `0.5 em` above the base, sub `0.2333
/// em` below (the sub attach mirrors the sup law - lacuna par.
/// 5.3).
const SCRIPT_SIZE_FACTOR: f64 = 0.60;

/// The delimiter margin of `m:d` (T29): each side of the content ink
/// gets this much of the parent size before the glyph scales to
/// cover it. A declared approximation of LibreOffice's quantized
/// stretched delimiters (the simple-content probe measures 0.975 pt
/// per side at 12 pt, the fraction-content one 2.77 pt - the mean
/// law keeps the papers readable without chasing OpenSymbol's size
/// ladder).
const DELIM_MARGIN_EM: f64 = 0.1;

/// The delimiter rect inflation (T31q-C): LibreOffice's formula
/// box around an `m:d` is the content rooms inflated by 5% of the
/// content height PER SIDE (the measured pads of the golden's own
/// Formula clips: 4.8-5.3% across seven zones, the real cases
/// zone at 5.11/5.07% - the even split; the same clip with and
/// without `m:grow`, a union never additive with two naries, and
/// the flat zones WITHOUT `m:d` keep T31f's exact rooms - the
/// rect belongs to the delimiter node). Both the cover target and
/// the zone line box read the rect.
const DELIM_RECT_EM: f64 = 0.05;

/// The n-ary operator scale of `m:nary` (T29, amended T31g-2): the
/// operator renders at this multiple of the parent size - the Tm
/// probe of the golden's own PDF measures **17.5 pt on the 12 pt
/// body** (`nary_tm3.py`), not the 1.5 x 12 of the original
/// approximation.
const NARY_SCALE: f64 = 17.5 / 12.0;
/// The m:m row gap (T29d, probe `TMP\t29d\matrix-pitch.txt`): the
/// measured 1.06 pt at the 12 pt math size - LibreOffice keeps the
/// rows' flat font room plus this sliver, never the pen gap G.
const MATRIX_ROW_GAP_EM: f64 = 0.0875;
/// The m:eqArr row gap (T29d, same probe): the measured 0.61 pt at
/// the 12 pt math size.
const EQARR_ROW_GAP_EM: f64 = 0.05;
/// The n-ary limit gap (T31q-C part 3, L-NARYGAP): LibreOffice
/// attaches the limits' flat rooms to the operator's ink edges
/// plus this fixed sliver - constant across operators (0.92/0.88
/// on SUM, 0.93/0.91 on INT at the 12 pt parent: 18 tw,
/// LO-internal provenance, +/-0.03 declared noise).
const NARY_LIMIT_GAP_PT: f64 = 0.9;
const SCRIPT_ATTACH_EM: f64 = 0.144;
const SUP_BASELINE_EM: f64 = 0.5;
const SUB_BASELINE_EM: f64 = 0.2333;
/// DOCX-NEW causa 17 (L-RADICAL): the sign renders at this multiple
/// of the parent size (the synthetic probe: 14.7 pt on the 12 pt
/// body) with the horizontal squash below.
const RADICAL_SCALE: f64 = 14.7 / 12.0;
/// The golden's own Tm (`0.8125 0 0 1`): the sign squashed
/// horizontally.
const RADICAL_SQUASH: f64 = 0.8125;
/// The base sits this far (of the parent size) past the sign's ink
/// end (the probe: 1.5 pt at 12 pt).
const RADICAL_BASE_GAP_EM: f64 = 0.125;
/// The radical bar thickness (the probe: 0.4 pt at 12 pt).
const RADICAL_BAR_EM: f64 = 1.0 / 30.0;
/// DOCX-NEW causa 17 (L-GROUPCHR): the group character renders at
/// this multiple of the parent size (the probe: 18 pt on the 12 pt
/// body), stretched horizontally to cover the group's ink span.
const GROUPCHR_SCALE: f64 = 1.5;

/// The faces of the L1 map plus its fallback, already selected
/// through the `FontTable` (the render font indices travel on the
/// atoms), with the italic face's hhea pair in em - the L8 pavement
/// and the L3 fraction constants.
pub(crate) struct MathFaces {
    /// The italic face (letters, `±`/`√`/`×`/`<=`, the space).
    pub italic: FontFace,
    /// Its render font index.
    pub italic_font: usize,
    /// The regular face (digits, `=`/`+`/`-`).
    pub regular: FontFace,
    /// Its render font index.
    pub regular_font: usize,
    /// The OpenSymbol fallback (T30b, L1-bis): the characters off
    /// the two L1 faces render from it - the golden master's own
    /// carrier for `∈`/`∥`/`⋅` (probe `lo_font_probe2.txt`). Without
    /// OpenSymbol in the cascade this is the regular face (its
    /// lookups just miss, the characters stay transparent - the
    /// behavior is unchanged).
    pub symbol: FontFace,
    /// Its render font index.
    pub symbol_font: usize,
    /// The second fallback (T31b): the golden master's Lucida Sans
    /// Unicode carrier for the four codepoints OpenSymbol lacks
    /// (`↦`/`⋃`/`⋄`/`⋆`). The chain order mirrors the golden: a
    /// character both faces carry renders from `symbol`. Without
    /// the face in the cascade this is the regular face (the
    /// characters stay transparent).
    pub lucida: FontFace,
    /// Its render font index.
    pub lucida_font: usize,
    /// T31q-C part 3: whether the OpenSymbol face actually resolved
    /// (when it did not, `symbol` is the regular-face substitute
    /// and its hits must NOT ride the sentinel font index - the
    /// nary operator chain gates on this).
    pub symbol_available: bool,
    /// The same gate for the Lucida second fallback.
    pub lucida_available: bool,
    /// The BARE hhea ascent in em, without the line gap (T31g-4):
    /// the fraction's den attaches at this one (the gap is not part
    /// of a structure's internal geometry - the gap-once law).
    pub bare_ascent_em: f64,
    /// The italic hhea descent in em, positive down (443/2048).
    pub descent_em: f64,
}

/// One composed math zone (T27b): the placed [`RenderMath`] plus
/// the ink box the line metrics blend with the pilcrow (L8) and
/// the per-atom font notes - every placed glyph must land in its
/// font's ToUnicode/widths maps, exactly like the text walk.
pub(crate) struct ComposedMath {
    pub render: RenderMath,
    /// The ink top above the main baseline, in pt.
    pub box_ascent_pt: f64,
    /// The ink bottom below the main baseline, in pt.
    pub box_descent_pt: f64,
    /// `(font index, glyph id, text, advance in em)` per atom, in
    /// document order.
    pub notes: Vec<(usize, u16, char, f64)>,
}

/// The literal class of one character (R-16 L1/L7): the face it
/// maps to and whether the merge regime applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// Latin and Greek letters - the italic face, merged runs.
    Letter,
    /// ASCII digits - the regular face, merged runs.
    Digit,
    /// The ASCII signs - the regular face, never merged.
    Sign,
    /// The other characters the text face carries - the italic face,
    /// never merged.
    Symbol,
    /// `(`, `)`, `[`, `]`, `{`, `}` - OpenSymbol, never merged.
    Bracket,
    /// The space - the italic face's blank glyph, never merged.
    Space,
}

impl Class {
    /// The merge regime (L7 a): only letters with letters and
    /// digits with digits, inside one `m:t`.
    fn merges(self) -> bool {
        matches!(self, Class::Letter | Class::Digit)
    }

    fn italic(self) -> bool {
        matches!(
            self,
            Class::Letter | Class::Symbol | Class::Bracket | Class::Space
        )
    }
}

/// Classifies one character of `m:t` (R-16, L-MATHFONT, measured on
/// `sonda236.py` and `sonda240.py`): the ASCII signs are upright but for
/// `,` `;` `!` and the apostrophe, the brackets are OpenSymbol's. `None`
/// reads the text face when it carries the character, then the fallback
/// chain.
fn classify(character: char) -> Option<Class> {
    match character {
        ' ' => Some(Class::Space),
        '(' | ')' | '[' | ']' | '{' | '}' => Some(Class::Bracket),
        ',' | ';' | '!' | '\'' => Some(Class::Symbol),
        '\u{b1}' | '\u{221a}' | '\u{d7}' | '\u{2264}' => Some(Class::Symbol),
        // T29 (m:nary): the n-ary operators join the map.
        '\u{222b}' | '\u{2211}' | '\u{220f}' => Some(Class::Symbol),
        _ if is_letter(character) => Some(Class::Letter),
        _ if character.is_ascii_digit() => Some(Class::Digit),
        _ if character.is_ascii_punctuation() => Some(Class::Sign),
        _ => None,
    }
}

/// The letter class of the map: Latin and Greek.
fn is_letter(character: char) -> bool {
    character.is_ascii_alphabetic() || ('\u{0370}'..='\u{03ff}').contains(&character)
}

/// The double-struck character map (L-SCR-DOUBLESTRUCK, G3 math
/// laws verbale `TMP\g3\diag-math\verbale.md` legge 4): the
/// Mathematical Alphanumeric block with the Unicode HOLES - the
/// codepoints that live elsewhere (the capitals C H N P Q R Z and
/// the lowercase e g o). The map is applied only when the cascade
/// carries the mapped glyph (the `cascade_has` check at the call
/// site - the measured LO inertia keeps every unmapped letter
/// base).
fn double_struck_char(character: char) -> Option<char> {
    const CAPITAL_HOLES: [(char, u32); 7] = [
        ('C', 0x2102),
        ('H', 0x210D),
        ('N', 0x2115),
        ('P', 0x2119),
        ('Q', 0x211a),
        ('R', 0x211d),
        ('Z', 0x2124),
    ];
    const LOWER_HOLES: [(char, u32); 3] = [('e', 0x2147), ('g', 0x2107), ('o', 0x2134)];
    if character.is_ascii_digit() {
        return char::from_u32(0x1d7d8 + u32::from(character as u8 - b'0'));
    }
    let (base, first, holes): (u32, char, &[(char, u32)]) = if character.is_ascii_uppercase() {
        (0x1d538, 'A', &CAPITAL_HOLES)
    } else if character.is_ascii_lowercase() {
        (0x1d552, 'a', &LOWER_HOLES)
    } else {
        return None;
    };
    for (letter, code) in holes {
        if *letter == character {
            return char::from_u32(*code);
        }
    }
    char::from_u32(base + (u32::from(character) - u32::from(first)))
}

/// How a node sequence starts: at an absolute pen (the zone, the
/// fraction num/den at local 0) or ink-anchored (a structure after
/// the previous atom, a script after its base).
#[derive(Clone, Copy)]
enum Start {
    Pen(f64),
    Ink(f64),
}

/// One atom in the pen frame, before the ink normalization.
struct AtomDraft {
    slanted: bool,
    font: usize,
    size_pt: f64,
    /// The vertical scale (T31d, I-07 amendment): equals `size_pt`
    /// on every plain atom; a stretched delimiter keeps the parent
    /// x size and covers vertically at this one.
    y_size_pt: f64,
    /// The horizontal scale (DOCX-NEW causa 17, I-07 amendment):
    /// equals `size_pt` everywhere except the horizontally-scaled
    /// math glyphs (the radical sign's squash, the group char's
    /// cover stretch).
    x_size_pt: f64,
    glyph: u16,
    text: char,
    x_tw: f64,
    baseline_pt: f64,
    advance_em: f64,
}

/// One fraction bar in the pen frame.
struct BarDraft {
    x0_tw: f64,
    x1_tw: f64,
    top_pt: f64,
    thickness_pt: f64,
}

/// The formulas of the line under composition (R-16, L-MATHSEAT): a
/// formula is an object centred on the box of the text beside it, and an
/// object alone gives the line its own box.
#[derive(Default)]
pub(crate) struct MathSeats {
    line: usize,
    /// The ascent and descent of the line's text, once it has some.
    text: Option<(f64, f64)>,
    /// The ascent and descent of every formula, in line order.
    boxes: Vec<(f64, f64)>,
}

impl MathSeats {
    /// Seats a new formula on `line` and returns the ascent and descent the
    /// line needs for it. `text` is the box of the text already there.
    pub(crate) fn push(
        &mut self,
        line: usize,
        text: Option<(f64, f64)>,
        zone: (f64, f64),
        render: &mut RenderMath,
    ) -> (f64, f64) {
        if self.line != line || self.boxes.is_empty() {
            *self = Self {
                line,
                text,
                boxes: Vec::new(),
            };
        }
        self.boxes.push(zone);
        self.text.map_or(zone, |text| seat(zone, text, render))
    }

    /// Text joins `line`: the formulas that opened it centre on `text`.
    /// Returns the box they need, `None` when they already sit.
    pub(crate) fn join_text(
        &mut self,
        line: usize,
        text: (f64, f64),
        formulas: &mut [RenderMath],
    ) -> Option<(f64, f64)> {
        if self.line != line || self.boxes.is_empty() || self.text.is_some() {
            return None;
        }
        self.text = Some(text);
        self.boxes
            .iter()
            .zip(formulas)
            .map(|(zone, render)| seat(*zone, text, render))
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
    }
}

/// Moves one formula onto the centre of the text box; returns how far its
/// object reaches above and below the text baseline.
fn seat(zone: (f64, f64), text: (f64, f64), render: &mut RenderMath) -> (f64, f64) {
    let half = (zone.0 + zone.1) / 2.0;
    let centre = (text.0 - text.1) / 2.0;
    let drop = zone.0 - half - centre;
    for atom in &mut render.atoms {
        atom.baseline_pt += drop;
    }
    for bar in &mut render.bars {
        bar.top_pt += drop;
    }
    (half + centre, half - centre)
}

/// The zone composer: accumulates atoms, bars and unmapped
/// characters in one pen frame while tracking the ink span and the
/// vertical boxes (relative to the zone's main baseline): the ink
/// union AND every row's flat-equivalent hhea box taken at that
/// row's own baseline and size (the T27c errata of L8 - the sci-10
/// page-5 pitch: the den row reserves its hhea descent, the script
/// rows their hhea ascent, exactly like a flat row would).
struct Composer<'a> {
    faces: &'a MathFaces,
    atoms: Vec<AtomDraft>,
    bars: Vec<BarDraft>,
    unmapped: Vec<char>,
    ink_x0: f64,
    ink_x1: f64,
    /// The edges of the glyph boxes: the ink grown by its border, or the
    /// advance where it reaches further (L-MATHOBJECT).
    box_x0: f64,
    box_x1: f64,
    top_pt: f64,
    bottom_pt: f64,
    row_top_pt: f64,
    row_bottom_pt: f64,
    /// T31q-C part 2 (L-ROWANCHOR): the zone carries `m:m`/`m:eqArr`
    /// rows - its line box reads the FIRST ROW's flat room (bare),
    /// not the gapped main-baseline pavement (the sonda's measured
    /// -0.45 anchor error = 11.203 - 10.693). A flat zone keeps the
    /// T31f pavement (the 13.82 gapped box).
    bare_line: bool,
    /// DOCX-NEW causa 17 (L-FUNC): the function-name context forces
    /// the UPRIGHT face on the letters (the golden's /F1 regular -
    /// the L1 map alone classifies them italic). `false` everywhere
    /// else.
    upright: bool,
    /// The nodes are the zone itself, not the content of a structure.
    top_level: bool,
}

impl<'a> Composer<'a> {
    fn new(faces: &'a MathFaces) -> Self {
        Composer {
            faces,
            atoms: Vec::new(),
            bars: Vec::new(),
            unmapped: Vec::new(),
            ink_x0: f64::INFINITY,
            ink_x1: f64::NEG_INFINITY,
            box_x0: f64::INFINITY,
            box_x1: f64::NEG_INFINITY,
            top_pt: f64::NEG_INFINITY,
            bottom_pt: f64::NEG_INFINITY,
            row_top_pt: f64::NEG_INFINITY,
            row_bottom_pt: f64::NEG_INFINITY,
            bare_line: false,
            upright: false,
            top_level: false,
        }
    }

    /// The ink span width of what has been placed so far.
    fn width_tw(&self) -> f64 {
        if self.ink_x0.is_finite() {
            self.ink_x1 - self.ink_x0
        } else {
            0.0
        }
    }

    fn push_unmapped(&mut self, character: char) {
        if !self.unmapped.contains(&character) {
            self.unmapped.push(character);
        }
    }

    /// Extends the object box around an extent and its room.
    fn grow_box(&mut self, x0: f64, x1: f64, room: f64) {
        self.box_x0 = self.box_x0.min(x0 - room);
        self.box_x1 = self.box_x1.max(x1 + room);
    }

    /// The glyph of one text character and the font that carries it
    /// (L-MATHFONT): the text face of its class, then OpenSymbol, then
    /// Lucida Sans Unicode (T30b, T31b); a bracket tries OpenSymbol first.
    fn text_glyph(
        &self,
        character: char,
        class: Option<Class>,
    ) -> Option<(fonts::GlyphInk, usize, bool)> {
        let italic = !self.upright && class.is_none_or(Class::italic);
        let text = if italic {
            (&self.faces.italic, self.faces.italic_font)
        } else {
            (&self.faces.regular, self.faces.regular_font)
        };
        let symbol = (&self.faces.symbol, self.faces.symbol_font);
        let lucida = (&self.faces.lucida, self.faces.lucida_font);
        let chain = if class == Some(Class::Bracket) && !self.upright && self.faces.symbol_available
        {
            [symbol, text, lucida]
        } else {
            [text, symbol, lucida]
        };
        chain.into_iter().find_map(|(face, font)| {
            // A glyph standing in for the italic face leans.
            let slanted = italic && class.is_none() && font != text.1;
            let ink = if slanted {
                face.glyph_ink_slanted(character, STAND_IN_SLANT)
            } else {
                face.glyph_ink(character)
            };
            Some((ink?, font, slanted))
        })
    }

    /// Whether the text-atom cascade carries one codepoint
    /// (L-SCR-DOUBLESTRUCK): a mapped codepoint no face carries keeps the
    /// base letter (the measured LO inertia).
    fn cascade_has(&self, character: char) -> bool {
        self.text_glyph(character, classify(character)).is_some()
    }

    fn track(
        &mut self,
        ink: &fonts::GlyphInk,
        size_pt: f64,
        baseline_pt: f64,
        ink_x0: f64,
        ink_x1: f64,
    ) {
        self.ink_x0 = self.ink_x0.min(ink_x0);
        self.ink_x1 = self.ink_x1.max(ink_x1);
        self.grow_box(ink_x0, ink_x1, BORDER_EM * size_pt * 20.0);
        self.top_pt = self.top_pt.max(-baseline_pt + ink.ink_y1_em * size_pt);
        self.bottom_pt = self.bottom_pt.max(baseline_pt - ink.ink_y0_em * size_pt);
        // The T27c errata of L8 with the T31r errata (the sci-10
        // clips): every row reserves its flat hhea box at its own
        // baseline and size, ink or not - the den row's descent and
        // the script rows' ascent are hhea rooms - but a row OFF the
        // main baseline reads the BARE ascent: the line gap belongs
        // to the zone line once, through the main-baseline pavement
        // (a main-baseline row's bare room is always covered by the
        // gapped pavement of `finish`).
        self.row_top_pt = self
            .row_top_pt
            .max(-baseline_pt + self.faces.bare_ascent_em * size_pt);
        self.row_bottom_pt = self
            .row_bottom_pt
            .max(baseline_pt + self.faces.descent_em * size_pt);
    }

    /// The ink-only tracking of a stretched delimiter (T31d, law L1):
    /// the vertical extents at the y scale, the horizontal at the
    /// parent size - never the flat hhea rooms (a scaled delimiter is
    /// a drawing, not a line-rhythm atom).
    fn track_ink_only(
        &mut self,
        ink: &fonts::GlyphInk,
        y_size_pt: f64,
        baseline_pt: f64,
        ink_x0: f64,
        ink_x1: f64,
    ) {
        self.ink_x0 = self.ink_x0.min(ink_x0);
        self.ink_x1 = self.ink_x1.max(ink_x1);
        self.grow_box(ink_x0, ink_x1, BORDER_EM * MATH_SIZE_PT * 20.0);
        self.top_pt = self.top_pt.max(-baseline_pt + ink.ink_y1_em * y_size_pt);
        self.bottom_pt = self.bottom_pt.max(baseline_pt - ink.ink_y0_em * y_size_pt);
    }

    /// Composes one node sequence (R-16 L7): the first node starts
    /// at `start`, every node after it attaches ink-to-ink with G.
    /// Within one text run the merge regime walks the advance
    /// instead; an unmapped character is transparent and breaks
    /// the merge.
    fn nodes(&mut self, nodes: &[MathNode], size_pt: f64, baseline_pt: f64, start: Start) {
        let size_tw = size_pt * 20.0;
        let mut prev_end: Option<f64> = None;
        for (index, node) in nodes.iter().enumerate() {
            match node {
                MathNode::TextRun(text) | MathNode::DoubleStruckRun(text) => {
                    let closing = self.top_level && index + 1 == nodes.len();
                    // L-SCR-DOUBLESTRUCK: the run's script declaration
                    // selects the character map below; the loop body
                    // is otherwise the plain text-run law.
                    let double_struck = matches!(node, MathNode::DoubleStruckRun(_));
                    let mut merge: Option<Class> = None;
                    let mut prev_pen = 0.0;
                    let mut prev_advance_tw = 0.0;
                    let mut characters = text.chars().peekable();
                    while let Some(character) = characters.next() {
                        // L-U2061 (G3 math laws, verbale
                        // `TMP\g3\diag-math\verbale.md` legge 5):
                        // FUNCTION APPLICATION - a source character
                        // pandoc inserts after the function names
                        // ('Pr', 'ln', 'log'; LO never generates it
                        // composing m:func, the p4 probe). No face
                        // carries the codepoint, so it renders as the
                        // EMPTY `.notdef` glyph (gid 0, the blank
                        // outline every face carries) with a ZERO
                        // advance and its own ToUnicode voice - the
                        // golden's own shape (the F2 gid-1 empty
                        // glyph of the p4 PDF). Transparent to the
                        // pen law AND the merge regime: no ink, no
                        // prev_end, no merge break (the trailing
                        // letter keeps the pen it would have without
                        // the character).
                        if character == '\u{2061}' {
                            let font = if self.upright {
                                self.faces.regular_font
                            } else {
                                self.faces.italic_font
                            };
                            let x_tw = if merge.is_some() {
                                prev_pen + prev_advance_tw
                            } else if let Some(end) = prev_end {
                                end
                            } else {
                                match start {
                                    Start::Pen(pen) => pen,
                                    Start::Ink(x) => x,
                                }
                            };
                            self.atoms.push(AtomDraft {
                                slanted: false,
                                font,
                                size_pt,
                                y_size_pt: size_pt,
                                x_size_pt: size_pt,
                                glyph: 0,
                                text: character,
                                x_tw,
                                baseline_pt,
                                advance_em: 0.0,
                            });
                            continue;
                        }
                        // L-SCR-DOUBLESTRUCK (G3 math laws, verbale
                        // `TMP\g3\diag-math\verbale.md` legge 4): a
                        // double-struck run maps its characters onto
                        // the Mathematical Alphanumeric codepoints -
                        // but ONLY when the cascade carries the
                        // mapped glyph (the measured LO inertia: the
                        // lowercase block is on no face of the bench,
                        // those letters render base; 'Z' -> U+2124
                        // from OpenSymbol, the golden's GID 1).
                        let character = if double_struck
                            && let Some(mapped) = double_struck_char(character)
                            && self.cascade_has(mapped)
                        {
                            mapped
                        } else {
                            character
                        };
                        // L-MATHFONT: a decimal point belongs to its
                        // number; the one closing the zone is italic.
                        let class = match (character, characters.peek()) {
                            ('.', None) if closing => Some(Class::Symbol),
                            ('.', Some(next))
                                if merge == Some(Class::Digit) && next.is_ascii_digit() =>
                            {
                                Some(Class::Digit)
                            }
                            _ => classify(character),
                        };
                        let Some((ink, font, slanted)) = self.text_glyph(character, class) else {
                            // Off every face of the chain: the honest
                            // transparent gap (L1).
                            self.push_unmapped(character);
                            merge = None;
                            continue;
                        };
                        // L-MATHOBJECT: the box of a glyph is its ink
                        // grown by the border, or its advance where that
                        // reaches further. Seen from inside the border
                        // the pen law reads these edges; between its
                        // neighbours a bracket reads the bare ink.
                        let box_x0_tw = ink.ink_x0_em.min(BORDER_EM) * size_tw;
                        let box_x1_tw = ink.ink_x1_em.max(ink.advance_em - BORDER_EM) * size_tw;
                        let bracket = class == Some(Class::Bracket);
                        let lsb_tw = if bracket {
                            ink.ink_x0_em * size_tw
                        } else {
                            box_x0_tw
                        };
                        let pen = if class.is_some_and(|class| {
                            merge.is_some_and(|previous| previous == class && class.merges())
                        }) {
                            prev_pen + prev_advance_tw
                        } else if let Some(end) = prev_end {
                            end + gap_tw(size_tw) - lsb_tw
                        } else {
                            match start {
                                Start::Pen(pen) => pen,
                                Start::Ink(x) => x - lsb_tw,
                            }
                        };
                        self.atoms.push(AtomDraft {
                            slanted,
                            font,
                            size_pt,
                            y_size_pt: size_pt,
                            x_size_pt: size_pt,
                            glyph: ink.gid,
                            text: character,
                            x_tw: pen,
                            baseline_pt,
                            advance_em: ink.advance_em,
                        });
                        self.track(&ink, size_pt, baseline_pt, pen + box_x0_tw, pen + box_x1_tw);
                        if bracket {
                            // The box of a bracket follows its ink.
                            self.top_pt = self
                                .top_pt
                                .max((ink.ink_y1_em + BORDER_EM) * size_pt - baseline_pt);
                            self.bottom_pt = self
                                .bottom_pt
                                .max(baseline_pt - (ink.ink_y0_em - BORDER_EM) * size_pt);
                        }
                        prev_end = Some(if bracket {
                            pen + ink.ink_x1_em * size_tw
                        } else {
                            pen + box_x1_tw
                        });
                        // The fallback atom (class `None`) breaks the
                        // merge regime.
                        merge = class;
                        prev_pen = pen;
                        prev_advance_tw = ink.advance_em * size_tw;
                    }
                }
                MathNode::Fraction { num, den } => {
                    // L3 + the L4 errata: the bar starts at the
                    // slot (the previous ink end plus G), its width
                    // is `max(num ink, den ink) + G`; the num and
                    // the den compose independently - flush when
                    // the chain's first glyph is an ASCII sign,
                    // centered otherwise - and the fraction acts as
                    // one atom whose ink ends at the bar end.
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let bar_bottom_pt = -BAR_BOTTOM_EM * size_pt;
                    let bar_top_pt = bar_bottom_pt - BAR_THICKNESS_EM * size_pt;
                    let num_baseline = bar_top_pt - (self.faces.descent_em + BAR_GAP_EM) * size_pt;
                    // T31g-4: the den attaches at the BARE ascent -
                    // the line gap is not part of the fraction's
                    // internal geometry (the gap-once law; the
                    // golden's measured num-den gap is 15.10 pt).
                    let den_baseline =
                        bar_bottom_pt + (self.faces.bare_ascent_em + BAR_GAP_EM) * size_pt;
                    let num = self.sub(num, size_pt, num_baseline);
                    let den = self.sub(den, size_pt, den_baseline);
                    let bar_width_tw = num.width_tw().max(den.width_tw()) + gap_tw(size_tw);
                    let num_shift = shift_tw(&num, slot, bar_width_tw, leading_sign(&num));
                    let den_shift = shift_tw(&den, slot, bar_width_tw, leading_sign(&den));
                    self.merge_sub(num, num_shift);
                    self.merge_sub(den, den_shift);
                    self.bars.push(BarDraft {
                        x0_tw: slot,
                        x1_tw: slot + bar_width_tw,
                        top_pt: bar_top_pt,
                        thickness_pt: BAR_THICKNESS_EM * size_pt,
                    });
                    self.ink_x0 = self.ink_x0.min(slot);
                    self.ink_x1 = self.ink_x1.max(slot + bar_width_tw);
                    self.grow_box(slot, slot + bar_width_tw, BAR_ROOM_EM * size_tw);
                    prev_end = Some(slot + bar_width_tw);
                }
                MathNode::Sup { base, sup } => {
                    let (base_end, script) =
                        self.script(base, sup, size_pt, baseline_pt, prev_end, start, true);
                    self.merge_sub(script, 0.0);
                    if base_end.is_finite() {
                        prev_end = Some(base_end);
                    }
                }
                MathNode::Sub { base, sub } => {
                    let (base_end, script) =
                        self.script(base, sub, size_pt, baseline_pt, prev_end, start, false);
                    self.merge_sub(script, 0.0);
                    if base_end.is_finite() {
                        prev_end = Some(base_end);
                    }
                }
                MathNode::SubSup { base, sub, sup } => {
                    // T29 (papers, 233 instances): the measured law
                    // is the Sup/Sub pair on one base (`laws-v2.txt`:
                    // both scripts 0.60x, the sub below and the sup
                    // above, anchored at the same ink end).
                    let (base_end, scripts) =
                        self.script_pair(base, sub, sup, size_pt, baseline_pt, prev_end, start);
                    self.merge_sub(scripts.0, 0.0);
                    self.merge_sub(scripts.1, 0.0);
                    if base_end.is_finite() {
                        prev_end = Some(base_end);
                    }
                }
                MathNode::Delim {
                    elems,
                    beg,
                    end,
                    sep,
                } => {
                    // T29 (papers, 226 instances): the content
                    // composes at the parent size, each delimiter
                    // scales to cover the content ink plus the
                    // margin and centers on it. LibreOffice draws
                    // quantized stretched delimiters (OpenSymbol);
                    // this scale-to-fit law is a declared
                    // approximation (the papers' readability first).
                    //
                    // L-DMULTIE (the G3 math laws, verbale
                    // `TMP\g3\diag-math\verbale.md` legge 2): every
                    // `m:e` element composes in order, the sepChr
                    // between consecutive ones placed by the same
                    // delimiter law (grown against the same cover).
                    // A single element (the old perimeter, every
                    // corpus and paper zone) keeps the exact T29
                    // arithmetic.
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let mut parts: Vec<Composer<'_>> = elems
                        .iter()
                        .map(|elem| self.sub(elem, size_pt, baseline_pt))
                        .collect();
                    if parts.is_empty() {
                        // An `m:d` without any `m:e` keeps the old
                        // empty-content shape (the transparent
                        // degeneration of T30), never a skip.
                        parts.push(self.sub(&[], size_pt, baseline_pt));
                    }
                    // T30: an empty-ink content (unmapped glyphs,
                    // R-16 L1) is transparent - the delimiters
                    // degenerate to the parent-size pair around the
                    // slot, never to an infinite content box (which
                    // drove the delimiter scale to the absurd).
                    // T31g-3: the cover reads the content's ROOMS
                    // (the flat hhea boxes of the T27c errata), not
                    // its ink - LibreOffice's zone box is the union
                    // of the content rooms and the brace ink, the
                    // brace covering the rooms plus the margins (the
                    // Tm probes of the golden's own PDFs). With more
                    // elements the rooms and the ink span are the
                    // UNION over the parts (the separator covers
                    // them all, the pipe measured taller than the
                    // paren on the tall content of the p2 probe).
                    let content_anchored = parts.iter().any(|part| part.ink_x0.is_finite());
                    let content_top = if content_anchored {
                        parts
                            .iter()
                            .filter(|part| part.ink_x0.is_finite())
                            .map(|part| part.row_top_pt.max(part.top_pt))
                            .fold(f64::NEG_INFINITY, f64::max)
                    } else {
                        0.0
                    };
                    let content_bottom = if content_anchored {
                        parts
                            .iter()
                            .filter(|part| part.ink_x0.is_finite())
                            .map(|part| part.row_bottom_pt.max(part.bottom_pt))
                            .fold(f64::NEG_INFINITY, f64::max)
                    } else {
                        0.0
                    };
                    // T31q-C (the delimiter rect): LibreOffice's
                    // formula box around an `m:d` is the content
                    // rooms inflated by 5% of the content height
                    // per side, even split - the cover target AND
                    // the zone line box read the rect (the
                    // symmetric inflation keeps the content center,
                    // so the placement law is unchanged).
                    let rect_span = content_top + content_bottom;
                    let rect_top = content_top + DELIM_RECT_EM * rect_span;
                    let rect_bottom = content_bottom + DELIM_RECT_EM * rect_span;
                    // The cover box (the errata of part 1, measured
                    // on five zones): LibreOffice's cover ink = the
                    // rect shrunk by one rect-border per side - the
                    // placement's own 0.1-em margins then land the
                    // ink at rect - 2 x 0.05 em x parent (the v1
                    // 29.22, the real zone 54.14, all within 0.1).
                    // The symmetric shrink keeps the center.
                    let cover_slack = (DELIM_RECT_EM + DELIM_MARGIN_EM) * size_pt;
                    let cover_top = rect_top - cover_slack;
                    let cover_bottom = rect_bottom - cover_slack;
                    let content_x0 = parts
                        .iter()
                        .map(|part| part.ink_x0)
                        .filter(|x| x.is_finite())
                        .fold(f64::INFINITY, f64::min);
                    let content_x1 = parts
                        .iter()
                        .map(|part| part.ink_x1)
                        .filter(|x| x.is_finite())
                        .fold(f64::NEG_INFINITY, f64::max);
                    let top_before = self.top_pt;
                    let bottom_before = self.bottom_pt;
                    let mut parts = parts.into_iter();
                    let Some(first) = parts.next() else {
                        // No element at all: the delimiters keep the
                        // transparent degeneration around the slot.
                        prev_end = Some(slot);
                        continue;
                    };
                    let (content_shift, after_content) = if !beg.is_empty() {
                        let (beg_end, _) = self.delim_placement(
                            beg,
                            cover_top,
                            cover_bottom,
                            size_pt,
                            slot,
                            false,
                        );
                        if content_anchored {
                            let shift = beg_end + gap_tw(size_tw) - content_x0;
                            (shift, shift + content_x1)
                        } else {
                            (0.0, beg_end)
                        }
                    } else if content_anchored {
                        let shift = slot - content_x0;
                        (shift, shift + content_x1)
                    } else {
                        (0.0, slot)
                    };
                    self.merge_sub(first, content_shift);
                    // L-DMULTIE: every following element places
                    // after the separator - the same grown-delimiter
                    // law against the same cover (the pipe measured
                    // h15.53 against the paren's h14.26 on the tall
                    // p2 probe: the intrinsic glyph box, an LO
                    // quantization sliver this law declares) - or,
                    // with a suppressed separator, at the standard
                    // pen step after the previous ink.
                    let mut after = after_content;
                    for part in parts {
                        let (part_x0, part_x1) = (part.ink_x0, part.ink_x1);
                        if !sep.is_empty() {
                            let (sep_end, _) = self.delim_placement(
                                sep,
                                cover_top,
                                cover_bottom,
                                size_pt,
                                after,
                                true,
                            );
                            after = sep_end;
                        }
                        let shift = if part_x0.is_finite() {
                            after + gap_tw(size_tw) - part_x0
                        } else {
                            0.0
                        };
                        self.merge_sub(part, shift);
                        if part_x1.is_finite() {
                            after = shift + part_x1;
                        }
                    }
                    // The closing delimiter places after the content
                    // merge (document atom order), on the same law
                    // and the standard pen step (ink end + G - lsb).
                    let pen = if !end.is_empty() {
                        let (end_x, _) = self.delim_placement(
                            end,
                            cover_top,
                            cover_bottom,
                            size_pt,
                            after,
                            true,
                        );
                        end_x
                    } else {
                        after
                    };
                    // T31q-C: the rect IS the zone's line box - the
                    // delimiter ink is a DRAWING clipped to the rect
                    // (LibreOffice's own Formula clip cuts the brace
                    // at the box), so the cover margin's overshoot
                    // never extends the box: the box reads
                    // max(prior ink, the rect), never the scaled
                    // delimiters' ink (which covers the rect plus
                    // the margins by law). Only with real content -
                    // the transparent degeneration keeps the
                    // parent-size pair's own ink.
                    if content_anchored {
                        self.top_pt = top_before.max(rect_top);
                        self.bottom_pt = bottom_before.max(rect_bottom);
                    }
                    // The zone ink comes from the atoms (the opening
                    // delimiter's lsb is the left edge - never the
                    // slot, which sits left of it).
                    self.ink_x1 = self.ink_x1.max(pen);
                    prev_end = Some(pen);
                }
                MathNode::Nary { op, sub, sup, base } => {
                    // T29 (papers, 245 instances): the operator
                    // renders at NARY_SCALE of the parent size, the
                    // limits stack OUTSIDE its ink at the script
                    // size, the base follows after the ink plus G
                    // (probe `laws-v2.txt`).
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let Some(character) = op.chars().next() else {
                        prev_end = Some(slot);
                        continue;
                    };
                    // T31q-C part 3: the operator renders from the
                    // FALLBACK CHAIN, symbol face FIRST when it
                    // resolved - LibreOffice's own carrier for the
                    // big operators is OpenSymbol (the golden's
                    // ToUnicode probe: the file identical to our
                    // pinned bundle), even though Liberation Serif
                    // also carries the glyphs with 1.5 pt shorter
                    // ink. The classified L1 face follows, then the
                    // other one, then the second fallback - every
                    // step gated on the face actually being there
                    // (the substitutes must not ride the sentinel).
                    let class = classify(character);
                    let mut ink = if self.faces.symbol_available {
                        self.faces.symbol.glyph_ink(character)
                    } else {
                        None
                    };
                    let mut op_font = self.faces.symbol_font;
                    if ink.is_none() {
                        let (face, font) = match class {
                            Some(class) if class.italic() => {
                                (&self.faces.italic, self.faces.italic_font)
                            }
                            _ => (&self.faces.regular, self.faces.regular_font),
                        };
                        ink = face.glyph_ink(character);
                        op_font = font;
                    }
                    if ink.is_none() {
                        // The other L1 face (the big operators sit
                        // on the classified-italic bucket but the
                        // italic face does not carry them - the
                        // regular one does).
                        ink = self.faces.regular.glyph_ink(character);
                        op_font = self.faces.regular_font;
                    }
                    if ink.is_none() && self.faces.lucida_available {
                        // T31b: the second fallback for the
                        // codepoints every other face lacks.
                        ink = self.faces.lucida.glyph_ink(character);
                        op_font = self.faces.lucida_font;
                    }
                    if let Some(ink) = ink {
                        let nary_size_pt = f64::from(round_twips(NARY_SCALE * size_pt)) / 20.0;
                        let nary_size_tw = nary_size_pt * 20.0;
                        let ink_x0 = slot + ink.ink_x0_em * nary_size_tw;
                        let ink_x1 = slot + ink.ink_x1_em * nary_size_tw;
                        // T31q-C part 3 (L-NARYANCHOR): the
                        // operator's INK centers on the row's
                        // flat-room center - both SUM and INT land
                        // exactly 1.60 pt below the row main on the
                        // real faces (the floor-to-twip of this
                        // law), never ON it.
                        let ink_center = (ink.ink_y1_em + ink.ink_y0_em) / 2.0 * nary_size_pt;
                        let flat_center =
                            (self.faces.bare_ascent_em - self.faces.descent_em) / 2.0 * size_pt;
                        let op_baseline = baseline_pt + ink_center - flat_center;
                        self.atoms.push(AtomDraft {
                            slanted: false,
                            font: op_font,
                            size_pt: nary_size_pt,
                            y_size_pt: nary_size_pt,
                            x_size_pt: nary_size_pt,
                            glyph: ink.gid,
                            text: character,
                            x_tw: slot,
                            baseline_pt: op_baseline,
                            advance_em: ink.advance_em,
                        });
                        self.track(&ink, nary_size_pt, op_baseline, ink_x0, ink_x1);
                        // The limits: the script size, attached
                        // ROOM to INK plus the fixed 0.9 pt gap
                        // (T31g-2 + the T31q-C part 3 errata, the
                        // golden's Tm probe): the sup's room bottom
                        // sits at the operator's ink top LESS the
                        // gap, the sub's room top at the ink bottom
                        // PLUS it - the gap is constant across
                        // operators (0.92/0.88 on SUM, 0.93/0.91 on
                        // INT: 18 tw, LO-internal provenance).
                        let script_size_pt =
                            f64::from(round_twips(SCRIPT_SIZE_FACTOR * size_pt)) / 20.0;
                        let glyph_center = (ink_x0 + ink_x1) / 2.0;
                        for (nodes, below) in [(sub.as_slice(), true), (sup.as_slice(), false)] {
                            if nodes.is_empty() {
                                continue;
                            }
                            let mut limit = Composer::new(self.faces);
                            limit.nodes(nodes, script_size_pt, 0.0, Start::Pen(0.0));
                            if limit.ink_x0.is_finite() {
                                let shift = glyph_center - limit.ink_x1 / 2.0 - limit.ink_x0 / 2.0;
                                let baseline_shift = if below {
                                    // The sub's ROOM top (the bare
                                    // ascent at the script size)
                                    // sits at the operator's ink
                                    // bottom PLUS the gap.
                                    op_baseline - ink.ink_y0_em * nary_size_pt
                                        + self.faces.bare_ascent_em * script_size_pt
                                        + NARY_LIMIT_GAP_PT
                                } else {
                                    // The sup's ROOM bottom (the
                                    // descent at the script size)
                                    // sits at the operator's ink
                                    // top LESS the gap.
                                    op_baseline
                                        - ink.ink_y1_em * nary_size_pt
                                        - self.faces.descent_em * script_size_pt
                                        - NARY_LIMIT_GAP_PT
                                };
                                self.merge_shifted(limit, shift, baseline_shift);
                            } else {
                                self.merge_shifted(limit, 0.0, 0.0);
                            }
                        }
                        // The base follows the operator's ink. T30:
                        // an empty-ink base is transparent - the
                        // sequence just ends at the operator's ink.
                        let base_composer = self.sub(base, size_pt, baseline_pt);
                        let after = if base_composer.ink_x0.is_finite() {
                            let base_shift = ink_x1 + gap_tw(size_tw) - base_composer.ink_x0;
                            let after = base_shift + base_composer.ink_x1;
                            self.merge_sub(base_composer, base_shift);
                            after
                        } else {
                            ink_x1 + gap_tw(size_tw)
                        };
                        self.ink_x1 = self.ink_x1.max(after);
                        prev_end = Some(after);
                    } else {
                        // Off the face: transparent, the base
                        // composes at the slot. T30: an empty base
                        // leaves the pen at the slot.
                        let base_composer = self.sub(base, size_pt, baseline_pt);
                        let after = if base_composer.ink_x0.is_finite() {
                            let base_shift = slot - base_composer.ink_x0;
                            let after = base_shift + base_composer.ink_x1;
                            self.merge_sub(base_composer, base_shift);
                            after
                        } else {
                            slot
                        };
                        self.ink_x1 = self.ink_x1.max(after);
                        prev_end = Some(after);
                    }
                }
                MathNode::Matrix { rows } => {
                    // T29 (papers, 157 instances): every cell
                    // composes at the parent size; the columns size
                    // to their widest cell (centered), the rows stack
                    // with a line gap, and the whole block centers on
                    // the line baseline (probe `laws-v2.txt`).
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    if rows.is_empty() {
                        prev_end = Some(slot);
                        continue;
                    }
                    // T31q-C part 2 (L-ROWANCHOR): the zone's line box
                    // reads the rows' flat rooms, not the gapped
                    // pavement.
                    self.bare_line = true;
                    // Compose every cell in its own frame.
                    let mut cells: Vec<Vec<Composer<'a>>> = Vec::new();
                    for row in rows {
                        let mut row_cells = Vec::new();
                        for cell in row {
                            row_cells.push(self.sub(cell, size_pt, baseline_pt));
                        }
                        cells.push(row_cells);
                    }
                    // The column widths: the max cell ink per column.
                    let columns = cells.iter().map(Vec::len).max().unwrap_or(0);
                    let mut column_tw: Vec<f64> = vec![0.0; columns];
                    for row in &cells {
                        for (index, cell) in row.iter().enumerate() {
                            if cell.ink_x0.is_finite() {
                                column_tw[index] = column_tw[index].max(cell.ink_x1 - cell.ink_x0);
                            }
                        }
                    }
                    // T29d (probe `TMP\t29d\matrix-pitch.txt`): the
                    // row height is the FLAT HHEA box, the row gap
                    // the measured MATRIX_ROW_GAP_EM - the COLUMN
                    // advance keeps the twip G. T31g-1: the row
                    // height is the BARE room (the line gap is not
                    // a row height - one gap per zone line, in the
                    // closing room).
                    // T31g-1 + T31r: the row height is the BARE room
                    // (the line gap is not a row height - one gap per
                    // zone line, in the closing pavement); `track`
                    // reads the bare ascent now, no subtraction.
                    let gap_tw_value = gap_tw(size_tw);
                    let gap = MATRIX_ROW_GAP_EM * size_pt;
                    let mut row_heights: Vec<f64> = Vec::new();
                    for row in &cells {
                        let height = row
                            .iter()
                            .map(|cell| {
                                if cell.row_top_pt.is_finite() {
                                    cell.row_top_pt + cell.row_bottom_pt
                                } else {
                                    cell.top_pt + cell.bottom_pt
                                }
                            })
                            .fold(0.0, f64::max);
                        row_heights.push(height.max(0.0));
                    }
                    // The rows stack from the top (the first row is
                    // the TOP row); T31e (the anchoring law): the
                    // FIRST ROW rides the normal line position -
                    // its baseline sits ON the line baseline (the
                    // clean probe `anchoring-probe.txt`: the a-row
                    // box top = baseline minus the hhea ascent,
                    // exactly a plain line's position) and the
                    // following rows stack BELOW. The T29d
                    // mean-cell-baseline centering was measured on a
                    // degenerate probe and lifted the block half a
                    // block up (the paper cases zones ~9pt too
                    // high).
                    let mut top = 0.0;
                    let mut row_shifts: Vec<f64> = Vec::new();
                    for height in &row_heights {
                        row_shifts.push(top);
                        top += height + gap;
                    }
                    // T31q-C part 2 (L-ROWSTACK): the rows stack by
                    // FLAT rooms, never by glyph ink - the pitch is
                    // below_rooms_k + gap + above_rooms_{k+1} (the
                    // sonda's four variants all within 0.06 pt; the
                    // ink alignment carried a glyph-dependent
                    // (slack_k - slack_{k+1}) term, -3.54 pt on the
                    // sup-row probe). The first row's flat room is
                    // the anchor; every cell's flat room lands on
                    // its row slot's top.
                    let first_row_top = cells
                        .first()
                        .map(|row| {
                            row.iter()
                                .filter(|cell| cell.ink_x0.is_finite())
                                .map(|cell| {
                                    if cell.row_top_pt.is_finite() {
                                        cell.row_top_pt
                                    } else {
                                        cell.top_pt
                                    }
                                })
                                .fold(0.0, f64::max)
                        })
                        .unwrap_or(0.0);
                    let centering = -first_row_top;
                    // Place every cell: centered in its column, its
                    // ink top at the row's top.
                    let mut column_starts: Vec<f64> = Vec::new();
                    let mut x = slot;
                    for width in &column_tw {
                        column_starts.push(x);
                        x += width + gap_tw_value;
                    }
                    let after = x - gap_tw_value;
                    for (row_index, row) in cells.into_iter().enumerate() {
                        let top = row_shifts[row_index];
                        for (column_index, cell) in row.into_iter().enumerate() {
                            if !cell.ink_x0.is_finite() {
                                continue;
                            }
                            let width = cell.ink_x1 - cell.ink_x0;
                            let shift_x = column_starts[column_index]
                                + (column_tw[column_index] - width) / 2.0
                                - cell.ink_x0;
                            // T31q-C part 2: the cell's FLAT room top
                            // (not its ink) lands on the row's top -
                            // the baseline sits `top` BELOW the block
                            // origin (down-positive), plus the
                            // centering.
                            let room_top = if cell.row_top_pt.is_finite() {
                                cell.row_top_pt
                            } else {
                                cell.top_pt
                            };
                            let baseline_shift = top + room_top + centering;
                            self.merge_shifted(cell, shift_x, baseline_shift);
                        }
                    }
                    self.ink_x1 = self.ink_x1.max(after);
                    prev_end = Some(after);
                }
                MathNode::EqArr { rows } => {
                    // T29 (papers, 50 instances): one equation per
                    // row at the parent size, left-aligned, stacked
                    // with a line gap, the block centered on the
                    // line baseline (the m:m law, one column).
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    if rows.is_empty() {
                        prev_end = Some(slot);
                        continue;
                    }
                    // T31q-C part 2: the eqArr zone reads the rows'
                    // flat rooms like the matrix.
                    self.bare_line = true;
                    let mut row_composers: Vec<Composer<'a>> = Vec::new();
                    for row in rows {
                        row_composers.push(self.sub(row, size_pt, baseline_pt));
                    }
                    // T29d (probe `TMP\t29d\matrix-pitch.txt`): the
                    // row height is the FLAT HHEA box, the gap the
                    // measured EQARR_ROW_GAP_EM. T31e (the anchoring
                    // law): the FIRST ROW rides the line baseline
                    // (the m:m law, one column) - the block extends
                    // below, never centered. T31g-1 + T31r: the row
                    // height is the BARE room (the line gap is not
                    // a row height; `track` reads the bare ascent
                    // now, no subtraction).
                    let gap = EQARR_ROW_GAP_EM * size_pt;
                    let row_heights: Vec<f64> = row_composers
                        .iter()
                        .map(|row| {
                            if row.row_top_pt.is_finite() {
                                row.row_top_pt + row.row_bottom_pt
                            } else {
                                row.top_pt + row.bottom_pt
                            }
                        })
                        .map(|height| height.max(0.0))
                        .collect();
                    let mut top = 0.0;
                    let mut row_shifts: Vec<f64> = Vec::new();
                    for height in &row_heights {
                        row_shifts.push(top);
                        top += height + gap;
                    }
                    // T31q-C part 2 (L-ROWSTACK): the eqArr rows stack
                    // by FLAT rooms like the matrix - the first row's
                    // flat room anchors, every row's flat room lands
                    // on its slot's top.
                    let first_row_top = row_composers
                        .first()
                        .filter(|row| row.ink_x0.is_finite())
                        .map(|row| {
                            if row.row_top_pt.is_finite() {
                                row.row_top_pt
                            } else {
                                row.top_pt
                            }
                        })
                        .unwrap_or(0.0);
                    let centering = -first_row_top;
                    let mut after = slot;
                    for (row, row_top) in row_composers.into_iter().zip(row_shifts) {
                        if row.ink_x0.is_finite() {
                            let shift_x = slot - row.ink_x0;
                            after = after.max(shift_x + row.ink_x1);
                            let room_top = if row.row_top_pt.is_finite() {
                                row.row_top_pt
                            } else {
                                row.top_pt
                            };
                            let baseline_shift = row_top + room_top + centering;
                            self.merge_shifted(row, shift_x, baseline_shift);
                        }
                    }
                    self.ink_x1 = self.ink_x1.max(after);
                    prev_end = Some(after);
                }
                MathNode::LimLow { base, lim } => {
                    // T29 (papers, 82 instances): the limit composes
                    // at the script size BELOW the base's ink,
                    // centered on it (the m:nary sub law).
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let base_composer = self.sub(base, size_pt, baseline_pt);
                    let (base_x0, base_x1) = (base_composer.ink_x0, base_composer.ink_x1);
                    // T30 (the 06399 truncation): an empty-ink base
                    // (unmapped glyphs, R-16 L1) is TRANSPARENT - the
                    // anchor falls back to the slot and the law
                    // baseline to the main one, never to the base's
                    // infinite extents (which poisoned the pen frame
                    // and truncated whole documents).
                    let base_anchored = base_x0.is_finite();
                    let base_bottom = if base_anchored {
                        base_composer.bottom_pt
                    } else {
                        0.0
                    };
                    let base_center = if base_anchored {
                        (base_x0 + base_x1) / 2.0
                    } else {
                        slot
                    };
                    let base_shift = slot - base_x0;
                    self.merge_sub(base_composer, base_shift);
                    let mut after = if base_anchored {
                        base_shift + base_x1
                    } else {
                        slot
                    };
                    if !lim.is_empty() {
                        let script_size_pt =
                            f64::from(round_twips(SCRIPT_SIZE_FACTOR * size_pt)) / 20.0;
                        let limit = self.sub(lim, script_size_pt, baseline_pt);
                        if limit.ink_x0.is_finite() {
                            // Centered on the base, the ink top moved
                            // down onto the base's ink bottom.
                            let shift_x = base_center - (limit.ink_x0 + limit.ink_x1) / 2.0;
                            let baseline_shift = limit.top_pt + base_bottom;
                            let limit_end = shift_x + limit.ink_x1;
                            self.merge_shifted(limit, shift_x, baseline_shift);
                            if !base_anchored {
                                after = after.max(limit_end);
                            }
                        } else {
                            self.merge_shifted(limit, 0.0, 0.0);
                        }
                    }
                    self.ink_x1 = self.ink_x1.max(after);
                    prev_end = Some(after);
                }
                MathNode::LimUpp { base, lim } => {
                    // T29b (1 instance): the mirror of LimLow - the
                    // limit composes at the script size ABOVE the
                    // base's ink, centered on it, its ink bottom on
                    // the base's ink top (the LO probe: 78.91 on
                    // 78.96).
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let base_composer = self.sub(base, size_pt, baseline_pt);
                    let (base_x0, base_x1) = (base_composer.ink_x0, base_composer.ink_x1);
                    // T30: the empty-ink base is transparent (the
                    // LimLow law) - the slot anchors, the law
                    // baseline degenerates to the main one.
                    let base_anchored = base_x0.is_finite();
                    let base_top = if base_anchored {
                        base_composer.top_pt
                    } else {
                        0.0
                    };
                    let base_center = if base_anchored {
                        (base_x0 + base_x1) / 2.0
                    } else {
                        slot
                    };
                    let base_shift = slot - base_x0;
                    self.merge_sub(base_composer, base_shift);
                    let mut after = if base_anchored {
                        base_shift + base_x1
                    } else {
                        slot
                    };
                    if !lim.is_empty() {
                        let script_size_pt =
                            f64::from(round_twips(SCRIPT_SIZE_FACTOR * size_pt)) / 20.0;
                        let limit = self.sub(lim, script_size_pt, baseline_pt);
                        if limit.ink_x0.is_finite() {
                            // Centered on the base, the ink bottom
                            // moved up onto the base's ink top.
                            let shift_x = base_center - (limit.ink_x0 + limit.ink_x1) / 2.0;
                            let baseline_shift = -base_top - limit.bottom_pt;
                            let limit_end = shift_x + limit.ink_x1;
                            self.merge_shifted(limit, shift_x, baseline_shift);
                            if !base_anchored {
                                after = after.max(limit_end);
                            }
                        } else {
                            self.merge_shifted(limit, 0.0, 0.0);
                        }
                    }
                    self.ink_x1 = self.ink_x1.max(after);
                    prev_end = Some(after);
                }
                MathNode::Acc { base, chr } => {
                    // T29 (papers, 121 instances): the accent glyph
                    // at the script size, centered above the base's
                    // ink with its own ink bottom on the base's ink
                    // top. An accent off the face degrades
                    // transparently (the base still composes).
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let base_composer = self.sub(base, size_pt, baseline_pt);
                    let (base_x0, base_x1) = (base_composer.ink_x0, base_composer.ink_x1);
                    // T30: the empty-ink base is transparent (the
                    // LimLow law) - the accent anchors at the slot.
                    let base_anchored = base_x0.is_finite();
                    let base_top = if base_anchored {
                        base_composer.top_pt
                    } else {
                        0.0
                    };
                    let base_center = if base_anchored {
                        (base_x0 + base_x1) / 2.0
                    } else {
                        slot
                    };
                    let base_shift = slot - base_x0;
                    self.merge_sub(base_composer, base_shift);
                    let mut after = if base_anchored {
                        base_shift + base_x1
                    } else {
                        slot
                    };
                    let script_size_pt =
                        f64::from(round_twips(SCRIPT_SIZE_FACTOR * size_pt)) / 20.0;
                    let accent = self.sub(
                        &[MathNode::TextRun(chr.clone())],
                        script_size_pt,
                        baseline_pt,
                    );
                    if accent.ink_x0.is_finite() {
                        // Centered on the base, the ink bottom moved
                        // up onto the base's ink top.
                        let shift_x = base_center - (accent.ink_x0 + accent.ink_x1) / 2.0;
                        let baseline_shift = -base_top - accent.bottom_pt;
                        let accent_end = shift_x + accent.ink_x1;
                        self.merge_shifted(accent, shift_x, baseline_shift);
                        if !base_anchored {
                            after = after.max(accent_end);
                        }
                    } else {
                        self.merge_shifted(accent, 0.0, 0.0);
                    }
                    self.ink_x1 = self.ink_x1.max(after);
                    prev_end = Some(after);
                }
                // DOCX-NEW causa 17 (OMML-RESTANTI): the four measured
                // constructs compose - the laws in
                // `verbale-c17-passo0.md` (the synthetic LO probe).
                MathNode::Func { name, base } => {
                    // L-FUNC: the name runs UPRIGHT (the golden's
                    // /F1 regular face - the function context forces
                    // it over the L1 italic map) at the slot; the
                    // argument follows one G past the name's ink, on
                    // the same baseline.
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let mut name_composer = Composer::new(self.faces);
                    name_composer.upright = true;
                    name_composer.nodes(name, size_pt, baseline_pt, Start::Ink(slot));
                    let name_end = if name_composer.ink_x1.is_finite() {
                        name_composer.ink_x1
                    } else {
                        slot
                    };
                    let base_start = if name_composer.ink_x1.is_finite() {
                        Start::Ink(name_end + gap_tw(size_tw))
                    } else {
                        Start::Ink(slot)
                    };
                    let mut base_composer = Composer::new(self.faces);
                    base_composer.nodes(base, size_pt, baseline_pt, base_start);
                    let after = if base_composer.ink_x1.is_finite() {
                        base_composer.ink_x1
                    } else {
                        name_end
                    };
                    self.merge_sub(name_composer, 0.0);
                    self.merge_sub(base_composer, 0.0);
                    self.ink_x1 = self.ink_x1.max(after);
                    prev_end = Some(after);
                }
                MathNode::Radical { deg, base } => {
                    // L-RADICAL: the sign renders from the
                    // symbol-first chain at RADICAL_SCALE with the
                    // golden's horizontal squash, its ink center on
                    // the row's flat-room center (the nary
                    // L-NARYANCHOR law); the base one BASE_GAP past
                    // the sign's ink end; the bar spans [sign ink
                    // end, base ink end]; the degree at the script
                    // size, its baseline one script size above the
                    // sign's, centered on the sign's ink.
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let character = '\u{221a}';
                    let mut ink = if self.faces.symbol_available {
                        self.faces.symbol.glyph_ink(character)
                    } else {
                        None
                    };
                    let mut sign_font = self.faces.symbol_font;
                    if ink.is_none() {
                        ink = self.faces.regular.glyph_ink(character);
                        sign_font = self.faces.regular_font;
                    }
                    if let Some(ink) = ink {
                        let sign_size_pt = f64::from(round_twips(RADICAL_SCALE * size_pt)) / 20.0;
                        let x_size_pt = sign_size_pt * RADICAL_SQUASH;
                        let x_size_tw = x_size_pt * 20.0;
                        let ink_x0 = slot + ink.ink_x0_em * x_size_tw;
                        let ink_x1 = slot + ink.ink_x1_em * x_size_tw;
                        let ink_center = (ink.ink_y1_em + ink.ink_y0_em) / 2.0 * sign_size_pt;
                        let flat_center =
                            (self.faces.bare_ascent_em - self.faces.descent_em) / 2.0 * size_pt;
                        let sign_baseline = baseline_pt + ink_center - flat_center;
                        self.atoms.push(AtomDraft {
                            slanted: false,
                            font: sign_font,
                            size_pt: sign_size_pt,
                            y_size_pt: sign_size_pt,
                            x_size_pt,
                            glyph: ink.gid,
                            text: character,
                            x_tw: slot,
                            baseline_pt: sign_baseline,
                            advance_em: ink.advance_em,
                        });
                        self.track(&ink, sign_size_pt, sign_baseline, ink_x0, ink_x1);
                        // The degree: the script size, one script
                        // size above the sign's baseline, centered on
                        // the sign's ink span (merged before the base
                        // - the document order).
                        if let Some(deg) = deg {
                            let script_size_pt =
                                f64::from(round_twips(SCRIPT_SIZE_FACTOR * size_pt)) / 20.0;
                            let mut deg_composer = Composer::new(self.faces);
                            deg_composer.nodes(
                                deg,
                                script_size_pt,
                                sign_baseline - script_size_pt,
                                Start::Pen(0.0),
                            );
                            if deg_composer.ink_x0.is_finite() {
                                let sign_center = (ink_x0 + ink_x1) / 2.0;
                                let deg_center = (deg_composer.ink_x0 + deg_composer.ink_x1) / 2.0;
                                let shift = sign_center - deg_center;
                                self.merge_shifted(deg_composer, shift, 0.0);
                            }
                        }
                        // The base: one BASE_GAP past the sign's ink.
                        let mut base_composer = Composer::new(self.faces);
                        base_composer.nodes(
                            base,
                            size_pt,
                            baseline_pt,
                            Start::Ink(ink_x1 + RADICAL_BASE_GAP_EM * size_tw),
                        );
                        let base_end = if base_composer.ink_x1.is_finite() {
                            base_composer.ink_x1
                        } else {
                            ink_x1
                        };
                        self.merge_sub(base_composer, 0.0);
                        // The bar spans [sign ink end, base ink end],
                        // its top just below the sign's ink top.
                        let thickness_pt = RADICAL_BAR_EM * size_pt;
                        self.bars.push(BarDraft {
                            x0_tw: ink_x1,
                            x1_tw: base_end.max(ink_x1),
                            top_pt: -sign_baseline + ink.ink_y1_em * sign_size_pt + thickness_pt,
                            thickness_pt,
                        });
                        let after = base_end.max(ink_x1);
                        self.ink_x1 = self.ink_x1.max(after);
                        prev_end = Some(after);
                    } else {
                        // No sign glyph on any face: the radical
                        // degenerates to its base (the honest
                        // transparent gap, the L1 law).
                        let mut base_composer = Composer::new(self.faces);
                        base_composer.nodes(base, size_pt, baseline_pt, Start::Ink(slot));
                        let after = if base_composer.ink_x1.is_finite() {
                            base_composer.ink_x1
                        } else {
                            slot
                        };
                        self.merge_sub(base_composer, 0.0);
                        self.ink_x1 = self.ink_x1.max(after);
                        prev_end = Some(after);
                    }
                }
                MathNode::GroupChr { base, chr, pos_top } => {
                    // L-GROUPCHR: the group composes at the slot; the
                    // character renders from the symbol-first chain
                    // at GROUPCHR_SCALE, its ink stretched
                    // horizontally to cover the group's ink span and
                    // placed above (pos top: its ink bottom on the
                    // group's ink top) or below (pos bot: its ink top
                    // on the group's ink bottom).
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let mut group_composer = Composer::new(self.faces);
                    group_composer.nodes(base, size_pt, baseline_pt, Start::Ink(slot));
                    let group_shift = if group_composer.ink_x0.is_finite() {
                        slot - group_composer.ink_x0
                    } else {
                        0.0
                    };
                    let group_span = group_composer.width_tw();
                    let group_top = group_composer.top_pt;
                    let group_bottom = group_composer.bottom_pt;
                    self.merge_shifted(group_composer, group_shift, 0.0);
                    let Some(character) = chr.chars().next() else {
                        prev_end = Some(slot + group_span);
                        continue;
                    };
                    let mut ink = if self.faces.symbol_available {
                        self.faces.symbol.glyph_ink(character)
                    } else {
                        None
                    };
                    let mut char_font = self.faces.symbol_font;
                    if ink.is_none() {
                        ink = self.faces.regular.glyph_ink(character);
                        char_font = self.faces.regular_font;
                    }
                    if let Some(ink) = ink {
                        let char_size_pt = f64::from(round_twips(GROUPCHR_SCALE * size_pt)) / 20.0;
                        let char_size_tw = char_size_pt * 20.0;
                        let char_span_tw = (ink.ink_x1_em - ink.ink_x0_em) * char_size_tw;
                        let x_size_pt = if char_span_tw > 0.0 && group_span > 0.0 {
                            char_size_pt * group_span / char_span_tw
                        } else {
                            char_size_pt
                        };
                        let x_size_tw = x_size_pt * 20.0;
                        let group_x0 = slot;
                        let pen = group_x0 - ink.ink_x0_em * x_size_tw;
                        let ink_x0 = pen + ink.ink_x0_em * x_size_tw;
                        let ink_x1 = pen + ink.ink_x1_em * x_size_tw;
                        // pos top: the char's ink bottom (down-pos
                        // `baseline - ink_y0 x size`) on the group's
                        // ink top (a negative down-positive value);
                        // pos bot: the char's ink top on the group's
                        // ink bottom (positive).
                        let baseline = if *pos_top {
                            -group_top + ink.ink_y0_em * char_size_pt
                        } else {
                            group_bottom + ink.ink_y1_em * char_size_pt
                        };
                        self.atoms.push(AtomDraft {
                            slanted: false,
                            font: char_font,
                            size_pt: char_size_pt,
                            y_size_pt: char_size_pt,
                            x_size_pt,
                            glyph: ink.gid,
                            text: character,
                            x_tw: pen,
                            baseline_pt: baseline,
                            advance_em: ink.advance_em,
                        });
                        // A drawing, not a line-rhythm atom (the T31d
                        // L1 precedent): ink only.
                        self.track_ink_only(&ink, char_size_pt, baseline, ink_x0, ink_x1);
                    }
                    let after = slot + group_span;
                    self.ink_x1 = self.ink_x1.max(after);
                    prev_end = Some(after);
                }
                MathNode::SPre { base, sub, sup } => {
                    // L-SPRE: the pre-scripts at the script size with
                    // the MIRROR offsets of the L5 post-script law
                    // (the sup 0.2333 em ABOVE, the sub 0.5 em BELOW -
                    // the synthetic probe), their ink right edges one
                    // script-attach left of the base's ink start.
                    let slot = match prev_end {
                        Some(end) => end + gap_tw(size_tw),
                        None => match start {
                            Start::Pen(pen) => pen,
                            Start::Ink(x) => x,
                        },
                    };
                    let mut base_composer = Composer::new(self.faces);
                    base_composer.nodes(base, size_pt, baseline_pt, Start::Ink(slot));
                    let script_size_pt =
                        f64::from(round_twips(SCRIPT_SIZE_FACTOR * size_pt)) / 20.0;
                    let attach_tw = f64::from(round_twips(SCRIPT_ATTACH_EM * script_size_pt));
                    let script_right = if base_composer.ink_x0.is_finite() {
                        base_composer.ink_x0 - attach_tw
                    } else {
                        slot - attach_tw
                    };
                    let mut sub_composer = Composer::new(self.faces);
                    sub_composer.nodes(
                        sub,
                        script_size_pt,
                        baseline_pt + SUP_BASELINE_EM * size_pt,
                        Start::Pen(0.0),
                    );
                    let mut sup_composer = Composer::new(self.faces);
                    sup_composer.nodes(
                        sup,
                        script_size_pt,
                        baseline_pt - SUB_BASELINE_EM * size_pt,
                        Start::Pen(0.0),
                    );
                    // The ink RIGHT edges land one attach left of the
                    // base's ink start (the mirror of the post-script
                    // attach). The merges follow the document order:
                    // sub, sup, base.
                    let end = base_composer
                        .ink_x1
                        .max(sub_composer.ink_x1)
                        .max(sup_composer.ink_x1);
                    if sub_composer.ink_x1.is_finite() {
                        let shift = script_right - sub_composer.ink_x1;
                        self.merge_shifted(sub_composer, shift, 0.0);
                    }
                    if sup_composer.ink_x1.is_finite() {
                        let shift = script_right - sup_composer.ink_x1;
                        self.merge_shifted(sup_composer, shift, 0.0);
                    }
                    self.merge_sub(base_composer, 0.0);
                    self.ink_x1 = self.ink_x1.max(end);
                    prev_end = Some(end);
                }
                // The enum is non-exhaustive (I-02 style): the
                // constructs the composer does not model yet stay
                // recorded on `zone.unsupported` with their honest
                // `Feature::Math` reason (T27a) - there is nothing to
                // compose here.
                _ => {}
            }
        }
    }

    /// The script structure (L5 errata): the base composes like any
    /// sequence - at `start` when first, ink-anchored one G past
    /// the previous ink otherwise - and the script attaches
    /// ink-to-ink `0.144 em x script size` past the base's ink
    /// end, on its own baseline (`0.5 em` above for sup, `0.2333
    /// em` below for sub, of the base size). Returns the
    /// structure's ink end and the composed script (the base is
    /// already merged in place).
    #[allow(clippy::too_many_arguments)]
    fn script(
        &mut self,
        base: &[MathNode],
        script: &[MathNode],
        size_pt: f64,
        baseline_pt: f64,
        prev_end: Option<f64>,
        start: Start,
        sup: bool,
    ) -> (f64, Composer<'a>) {
        let size_tw = size_pt * 20.0;
        let script_size_pt = f64::from(round_twips(SCRIPT_SIZE_FACTOR * size_pt)) / 20.0;
        let base_start = match prev_end {
            Some(end) => Start::Ink(end + gap_tw(size_tw)),
            None => start,
        };
        let mut base_composer = Composer::new(self.faces);
        base_composer.nodes(base, size_pt, baseline_pt, base_start);
        let attach_tw = f64::from(round_twips(SCRIPT_ATTACH_EM * script_size_pt));
        // T30: an empty-ink base (unmapped glyphs, R-16 L1) is
        // transparent - the script anchors at the base's start pen,
        // never at the base's infinite ink end.
        let script_anchor = if base_composer.ink_x1.is_finite() {
            base_composer.ink_x1 + attach_tw
        } else {
            match base_start {
                Start::Pen(pen) => pen,
                Start::Ink(x) => x,
            }
        };
        let script_baseline = if sup {
            baseline_pt - SUP_BASELINE_EM * size_pt
        } else {
            baseline_pt + SUB_BASELINE_EM * size_pt
        };
        let mut script_composer = Composer::new(self.faces);
        script_composer.nodes(
            script,
            script_size_pt,
            script_baseline,
            Start::Ink(script_anchor),
        );
        let end = base_composer.ink_x1.max(script_composer.ink_x1);
        self.merge_sub(base_composer, 0.0);
        (end, script_composer)
    }

    /// The combined script structure (T29, `m:sSubSup`): the base
    /// composes like any sequence, then BOTH scripts attach at the
    /// same anchor - the base's ink end plus the attach gap - each
    /// on its own baseline (the single-side `script` law: `0.5 em`
    /// above for the sup, `0.2333 em` below for the sub, of the
    /// base size). Returns the structure's ink end and the two
    /// composed scripts.
    #[allow(clippy::too_many_arguments)]
    fn script_pair(
        &mut self,
        base: &[MathNode],
        sub_nodes: &[MathNode],
        sup_nodes: &[MathNode],
        size_pt: f64,
        baseline_pt: f64,
        prev_end: Option<f64>,
        start: Start,
    ) -> (f64, (Composer<'a>, Composer<'a>)) {
        let size_tw = size_pt * 20.0;
        let script_size_pt = f64::from(round_twips(SCRIPT_SIZE_FACTOR * size_pt)) / 20.0;
        let base_start = match prev_end {
            Some(end) => Start::Ink(end + gap_tw(size_tw)),
            None => start,
        };
        let mut base_composer = Composer::new(self.faces);
        base_composer.nodes(base, size_pt, baseline_pt, base_start);
        let attach_tw = f64::from(round_twips(SCRIPT_ATTACH_EM * script_size_pt));
        // T30: an empty-ink base (unmapped glyphs, R-16 L1) is
        // transparent - the script anchors at the base's start pen,
        // never at the base's infinite ink end.
        let script_anchor = if base_composer.ink_x1.is_finite() {
            base_composer.ink_x1 + attach_tw
        } else {
            match base_start {
                Start::Pen(pen) => pen,
                Start::Ink(x) => x,
            }
        };
        let mut sub_composer = Composer::new(self.faces);
        sub_composer.nodes(
            sub_nodes,
            script_size_pt,
            baseline_pt + SUB_BASELINE_EM * size_pt,
            Start::Ink(script_anchor),
        );
        let mut sup_composer = Composer::new(self.faces);
        sup_composer.nodes(
            sup_nodes,
            script_size_pt,
            baseline_pt - SUP_BASELINE_EM * size_pt,
            Start::Ink(script_anchor),
        );
        let end = base_composer
            .ink_x1
            .max(sub_composer.ink_x1)
            .max(sup_composer.ink_x1);
        self.merge_sub(base_composer, 0.0);
        (end, (sub_composer, sup_composer))
    }

    /// A nested sequence in its own composer (fraction num/den).
    fn sub(&self, nodes: &[MathNode], size_pt: f64, baseline_pt: f64) -> Composer<'a> {
        let mut sub = Composer::new(self.faces);
        sub.nodes(nodes, size_pt, baseline_pt, Start::Pen(0.0));
        sub
    }

    /// Places one delimiter glyph of an `m:d` (T29): the glyph
    /// scales so its ink height covers the content ink plus
    /// `2 x DELIM_MARGIN_EM` of the parent size, and its ink center
    /// sits on the content's. The atom lands at the computed size
    /// and baseline; the ink end and the baseline return to the
    /// caller.
    ///
    /// L-DELIMFALLBACK (G3 math laws, verbale
    /// `TMP\g3\diag-math\verbale.md` legge 3): the glyph resolves
    /// through the regular L1 face FIRST (the ASCII delimiters never
    /// move - the byte-identity guard of every existing pin), then
    /// the fallback cascade - OpenSymbol, then Lucida Sans Unicode -
    /// for the characters the L1 faces lack (the golden's own
    /// carriers: U+27E8/U+27E9 from OpenSymbol GID 2/3). The
    /// fallback atoms ride the sentinel font indices, rewritten to
    /// the real render fonts when - and only when - the face
    /// registers (the T30b determinism law).
    #[allow(clippy::too_many_arguments)]
    fn delim_placement(
        &mut self,
        delimiter: &str,
        content_top_pt: f64,
        content_bottom_pt: f64,
        parent_size_pt: f64,
        anchor: f64,
        after_content: bool,
    ) -> (f64, f64) {
        let Some(character) = delimiter.chars().next() else {
            return (anchor, 0.0);
        };
        let mut ink = self.faces.regular.glyph_ink(character);
        let mut delim_font = self.faces.regular_font;
        if ink.is_none() && self.faces.symbol_available {
            ink = self.faces.symbol.glyph_ink(character);
            delim_font = self.faces.symbol_font;
        }
        if ink.is_none() && self.faces.lucida_available {
            // T31b: the second fallback for the codepoints every
            // other face lacks.
            ink = self.faces.lucida.glyph_ink(character);
            delim_font = self.faces.lucida_font;
        }
        let Some(ink) = ink else {
            // Off every face of the chain: transparent like any
            // unmapped character.
            return (anchor, 0.0);
        };
        let ink_height_em = ink.ink_y1_em - ink.ink_y0_em;
        let ink_center_em = (ink.ink_y1_em + ink.ink_y0_em) / 2.0;
        if ink_height_em <= 0.0 {
            return (anchor, 0.0);
        }
        let target_pt = content_top_pt + content_bottom_pt + 2.0 * DELIM_MARGIN_EM * parent_size_pt;
        // T31d (L2, the natural width): LibreOffice stretches the
        // grown delimiter VERTICALLY ONLY (the cases probe: its brace
        // is 6.62 pt wide at 65 pt tall). The x geometry - lsb, ink
        // end, advance - stays at the parent size; the y geometry
        // scales to the cover target.
        let y_size_pt = f64::from(round_twips(target_pt / ink_height_em)) / 20.0;
        let parent_size_tw = parent_size_pt * 20.0;
        let lsb_tw = ink.ink_x0_em * parent_size_tw;
        // The standard pen law after content: ink end + G (of the
        // parent size) - the natural lsb; the first atom of the
        // structure places at the anchor as-is.
        let pen = if after_content {
            anchor + gap_tw(parent_size_tw) - lsb_tw
        } else {
            anchor
        };
        // The ink centers coincide (the T31d errata of the T29
        // approximation, now measured exactly on the cases probe):
        // the glyph's ink center sits `ink_center_em x y_size` above
        // its own baseline, the content center `(top - bottom) / 2`
        // above the line baseline - the baseline lands DOWN at the
        // difference (down-positive).
        let content_center_pt = (content_top_pt - content_bottom_pt) / 2.0;
        let baseline_pt = ink_center_em * y_size_pt - content_center_pt;
        let ink_x0 = pen + lsb_tw;
        let ink_x1 = pen + ink.ink_x1_em * parent_size_tw;
        self.atoms.push(AtomDraft {
            slanted: false,
            font: delim_font,
            size_pt: parent_size_pt,
            y_size_pt,
            x_size_pt: parent_size_pt,
            glyph: ink.gid,
            text: character,
            x_tw: pen,
            baseline_pt,
            advance_em: ink.advance_em,
        });
        // T31d (L1, the flat room): a scaled delimiter is a DRAWING,
        // not a line-rhythm atom - it tracks its ink (at the y scale
        // vertically, the parent size horizontally) but NEVER its
        // flat hhea room (the room of a 25.55 pt brace was ~7.4 pt of
        // dead ascent per cases zone, the paper drift).
        self.track_ink_only(&ink, y_size_pt, baseline_pt, ink_x0, ink_x1);
        (ink_x1, baseline_pt)
    }

    /// Merges a nested composition into this one, shifted by
    /// `shift_tw` twips (the fraction num/den placement).
    fn merge_sub(&mut self, sub: Composer<'a>, shift: f64) {
        for mut atom in sub.atoms {
            atom.x_tw += shift;
            self.atoms.push(atom);
        }
        for mut bar in sub.bars {
            bar.x0_tw += shift;
            bar.x1_tw += shift;
            self.bars.push(bar);
        }
        for character in sub.unmapped {
            self.push_unmapped(character);
        }
        if sub.ink_x0.is_finite() {
            self.ink_x0 = self.ink_x0.min(sub.ink_x0 + shift);
            self.ink_x1 = self.ink_x1.max(sub.ink_x1 + shift);
            self.grow_box(sub.box_x0 + shift, sub.box_x1 + shift, 0.0);
        }
        self.top_pt = self.top_pt.max(sub.top_pt);
        self.bottom_pt = self.bottom_pt.max(sub.bottom_pt);
        self.row_top_pt = self.row_top_pt.max(sub.row_top_pt);
        self.row_bottom_pt = self.row_bottom_pt.max(sub.row_bottom_pt);
        self.bare_line |= sub.bare_line;
    }

    /// Merges a nested composition with BOTH a horizontal and a
    /// baseline shift (T29, the matrix cells): `baseline_shift` is
    /// down-positive, added to every atom's baseline; the tracked
    /// extents follow (the top moves by `-shift`, the bottom by
    /// `+shift`).
    fn merge_shifted(&mut self, sub: Composer<'a>, shift_x: f64, baseline_shift: f64) {
        for mut atom in sub.atoms {
            atom.x_tw += shift_x;
            atom.baseline_pt += baseline_shift;
            self.atoms.push(atom);
        }
        for mut bar in sub.bars {
            bar.x0_tw += shift_x;
            bar.x1_tw += shift_x;
            bar.top_pt -= baseline_shift;
            self.bars.push(bar);
        }
        for character in sub.unmapped {
            self.push_unmapped(character);
        }
        if sub.ink_x0.is_finite() {
            self.ink_x0 = self.ink_x0.min(sub.ink_x0 + shift_x);
            self.ink_x1 = self.ink_x1.max(sub.ink_x1 + shift_x);
            self.grow_box(sub.box_x0 + shift_x, sub.box_x1 + shift_x, 0.0);
        }
        self.top_pt = self.top_pt.max(sub.top_pt - baseline_shift);
        self.bottom_pt = self.bottom_pt.max(sub.bottom_pt + baseline_shift);
        self.row_top_pt = self.row_top_pt.max(sub.row_top_pt - baseline_shift);
        self.row_bottom_pt = self.row_bottom_pt.max(sub.row_bottom_pt + baseline_shift);
        self.bare_line |= sub.bare_line;
    }

    /// Normalizes the pen frame to the ink origin and builds the
    /// render zone plus the line box (L8 with the T27c errata and
    /// its probe2 correction: the union of the ink box, every row's
    /// flat hhea box at its own baseline and size, and the
    /// main-baseline hhea pavement - NO pad: the single-rule
    /// departure of the probe measures the flat descent at exactly
    /// `desc x 12`, and every clean transition closes within one
    /// twip).
    fn finish(self) -> ComposedMath {
        let empty = self.atoms.is_empty() && self.bars.is_empty();
        // L-MATHOBJECT: the object opens and closes with the glyph boxes.
        let (x0, x1) = (self.ink_x0.min(self.box_x0), self.ink_x1.max(self.box_x1));
        let shift = if empty { 0.0 } else { x0 };
        let width = if x0.is_finite() { x1 - x0 } else { 0.0 };
        let atoms = self
            .atoms
            .iter()
            .map(|atom| RenderMathAtom {
                font: atom.font,
                size_pt: atom.size_pt,
                y_size_pt: atom.y_size_pt,
                x_size_pt: atom.x_size_pt,
                glyph: atom.glyph,
                text: atom.text,
                x_tw: Twips::new(twips(atom.x_tw - shift)),
                baseline_pt: atom.baseline_pt,
                slanted: atom.slanted,
            })
            .collect();
        let bars = self
            .bars
            .iter()
            .map(|bar| RenderMathBar {
                x0_tw: Twips::new(twips(bar.x0_tw - shift)),
                x1_tw: Twips::new(twips(bar.x1_tw - shift)),
                top_pt: bar.top_pt,
                thickness_pt: bar.thickness_pt,
            })
            .collect();
        let notes = self
            .atoms
            .iter()
            .map(|atom| (atom.font, atom.glyph, atom.text, atom.advance_em))
            .collect();
        // T31q-C part 2 (L-ROWANCHOR): a zone carrying m:m/eqArr
        // rows reads the FIRST ROW's flat room as its line box
        // ascent - the gapped main pavement does NOT floor it (the
        // sonda's -0.45 anchor error). A flat zone keeps the T31f
        // pavement (the 13.82 gapped box).
        let mut box_ascent_pt = self.top_pt.max(self.row_top_pt);
        if !self.bare_line {
            box_ascent_pt = box_ascent_pt.max(self.faces.bare_ascent_em * MATH_SIZE_PT);
        }
        ComposedMath {
            render: RenderMath {
                atoms,
                bars,
                unmapped: self.unmapped,
                width_tw: Twips::new(twips(width)),
                graft: None,
            },
            box_ascent_pt: box_ascent_pt + OBJECT_ROOM_PT,
            box_descent_pt: self
                .bottom_pt
                .max(self.row_bottom_pt)
                .max(self.faces.descent_em * MATH_SIZE_PT)
                + OBJECT_ROOM_PT,
            notes,
        }
    }
}

/// The num/den placement inside the bar (L4 errata): flush when
/// the chain's first glyph is an ASCII sign (its ink starts at the
/// bar start), centered otherwise.
fn shift_tw(sub: &Composer<'_>, slot: f64, bar_width: f64, flush: bool) -> f64 {
    if sub.ink_x0.is_finite() {
        if flush {
            slot - sub.ink_x0
        } else {
            slot + (bar_width - sub.width_tw()) / 2.0 - sub.ink_x0
        }
    } else {
        0.0
    }
}

/// Whether a chain's first placed glyph is an ASCII `+` or `-`
/// (the L4 errata flush trigger - the numerator `-b` and a signed
/// denominator both go flush).
fn leading_sign(sub: &Composer<'_>) -> bool {
    sub.atoms
        .first()
        .is_some_and(|atom| atom.text == '+' || atom.text == '-')
}

/// The inter-atom gap at one size, in twips (L7).
fn gap_tw(size_tw: f64) -> f64 {
    GAP_EM * size_tw
}

/// Points to integer twips (the R-06 emission rounding).
fn round_twips(points: f64) -> i32 {
    (points * 20.0).round() as i32
}

/// A twips float to the integer twip (the pen frame quantization).
fn twips(value: f64) -> i32 {
    value.round() as i32
}

/// Composes one zone on the given faces (T27b, R-16): the entry
/// point the `FontTable` calls after the guard probe.
pub(crate) fn compose_zone(zone: &MathZone, faces: &MathFaces) -> ComposedMath {
    let mut composer = Composer::new(faces);
    composer.top_level = true;
    composer.nodes(&zone.nodes, MATH_SIZE_PT, 0.0, Start::Pen(0.0));
    composer.finish()
}
