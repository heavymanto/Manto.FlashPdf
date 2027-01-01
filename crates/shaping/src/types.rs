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

//! Public types of the I-05 contract: the shaper input (`ShapeRun`),
//! its output (`ShapedText`), the broken `Line` and the R-02 vertical
//! metrics.

use fonts::FontFace;

use crate::hyphen::{self, Division, Divisions, HyphenMark, Hyphenation};

/// The hyphen-division threshold factor of R-03 (D5): `c = k x body`
/// with `k` the center of the measured bracket [1.83; 1.87] em.
/// Changing it is a calibration event (ADR), not a refactor.
///
/// No longer read: L-HYPHENFREE (R-03) found that the reference has no
/// threshold. It stays for the I-05 contract.
pub const K_HYPHEN_DIVISION: f64 = 1.85;

/// The PREFIX-regime character gate of the mid-token punctuation
/// break (L-EMERGCUT-SLASH, G3 batch 15, verbale
/// `TMP\g3\emergcut\verbale.md`): a `/`, `!` or `?` division of a
/// word that overflows a line which already carries content before
/// it is eligible only when the word-piece - from the word's first
/// character through the separator - counts at least this many
/// CHARACTERS. Measured black-box on LibreOffice 26.2.6.3: the
/// 65/66 razor with identical markers; the count is in characters,
/// not width (a 43-char piece of wide glyphs is refused, a
/// 71-char piece of narrow ones is taken). Below the gate the word
/// moves whole to the next line and is ATOMIC there (char-fill
/// only); a word opening its line divides freely (no gate). The
/// full regime machine lives in `lines.rs`.
pub const K_PUNCT_PREFIX_CHARS: usize = 66;

/// The justified-compression budget scale (T28x-e, MODE-15 errata,
/// verbale `TMP\g3\mode15\verbale.md`): under
/// `w:compatSetting compatibilityMode >= 15` a JUSTIFIED line may
/// exceed the wrap width by this fraction of the natural advance of
/// every space in its piece - LibreOffice compresses the spaces
/// rather than breaking. The MODE-15 flip curves measure the
/// PARAGRAPH-END regime at exactly 1/4 of the space advance sum
/// (V-words 8.25 pt over 33 pt of spaces; P-A 0.244-0.246; the
/// letter 013749590's 13% razor and the L6-240 graft title's 22.5%
/// stay inside), so the old flat 0.22 (itself the second taratura
/// of the original 0.15 bracket) rises to the measured 0.25. The
/// MID-PARAGRAPH regime weighs the same quarter against the
/// alternative stretch ([`K_JUSTIFY_SPACE_WEIGHT`]).
/// The corpus generator writes mode 14, so the certified gates
/// never fire it. Zero disables it: ragged lines and the pre-15
/// compatibility modes break at the natural width.
pub const K_JUSTIFY_COMPRESSION: f64 = 0.25;

/// The mid-paragraph regime of the justified-compression budget
/// (L-SPACEWEIGH, R-03): a space break followed by more text squeezes
/// its spaces only while `natural / squeezed - 1` stays within this
/// fraction of `stretched / natural - 1`, the space of the line without
/// its last word. Measured on three fonts and four sizes
/// (`sonda309.py`, `sonda310.py`: 0.591 to 0.593); the flat half of
/// the stretch read before (0.481-0.50) was its value on long words.
pub const K_JUSTIFY_SPACE_WEIGHT: f64 = 0.592;

/// Retired: no line reads it. It was the threshold of an ellipsis law that
/// `sonda615.py` disproved - what keeps a dotted paragraph end from squeezing
/// is the width of its glyphs (L-WIDEEND, R-03).
pub const K_JUSTIFY_ELLIPSIS_CLIFF: f64 = 13.4;

/// A run ready for shaping (I-05): already resolved by the style and
/// font layers - text, chosen face, body size.
#[derive(Debug, Clone)]
pub struct ShapeRun {
    /// UTF-8 text of the run.
    pub text: String,
    /// Face bytes and index (I-04 `load`).
    pub face: FontFace,
    /// Body size in pt.
    pub size_pt: f64,
    /// Pair kerning requested by the run (T12e, I-05 amendment
    /// ratified 13 Nov 2026): `true` activates the `kern` feature
    /// for this run. The caller resolves the boolean (K1: the
    /// `w:kern` value > 0, threshold ignored - observed on the
    /// golden master).
    pub kern: bool,
    /// Character tracking per glyph in pt (T12e, I-05 amendment):
    /// `w:spacing`/20, independent of the body size. Added to every
    /// glyph advance, spaces included (T1/T2), so the R-03 breaks
    /// see the tracked widths (T4).
    pub tracking_pt: f64,
    /// The `w:w` text scale (G3, law L-WSCALE): an integer percent
    /// that multiplies every HORIZONTAL advance of the run by
    /// N/100 - spaces included, the kern and the tracking riding on
    /// the scaled advances - while the vertical metrics (R-02) stay
    /// at the face's natural values (the verbale's W1/W2/W3 probes:
    /// the line pitch never moves, LibreOffice squashes only the
    /// horizontal). 100 = no scale, the default every caller keeps.
    pub scale_percent: u32,
    /// G3 (law L-FORMCHECK, `TMP\g3\formcheck\verbale.md`): the
    /// fixed horizontal advance of every glyph of the run, in twips;
    /// the checkbox atom is one synthetic NBSP whose advance is
    /// the control font's lineHeight (hhea asc+gap+desc), so the
    /// breaks, the line width and the placement pen all read the
    /// atom's box, never the NBSP's natural width. The override also
    /// rewrites `advance_units` (to the twip-exact unit count), so
    /// the T22g integer-pen law telescopes over the atom at the same
    /// width. `None` on every ordinary run.
    pub advance_tw: Option<i32>,
    /// Nominal body size of the line box in pt (T12d-lone-bis, I-05
    /// amendment additive, ratifica differita). `None` - every
    /// ordinary run - reads `size_pt`. A vertAlign run sets `Some` of
    /// its unreduced body: the line box (ascent, descent, single)
    /// keeps the nominal size while the glyphs, the advances and the
    /// superscript exceed keep the reduced `size_pt` (law T12d-lone).
    pub box_size_pt: Option<f64>,
    /// How far the run leaves the baseline, in twips (I-05 amendment,
    /// law L-POSITION): positive grows the line above it, negative below.
    pub raise_tw: i32,
    /// L-SSIM-037-QUATER (I-05 amendment additive, ratifica
    /// differita): the advance of every space glyph of the run, in em
    /// of the body, replacing the face's natural space advance. `None`
    /// on every ordinary run; `Some(0.5)` on a `w:hint="eastAsia"`
    /// run whose eastAsia slot is absent (the bench fallback of the
    /// golden's NSimSun). Letters keep their natural advance.
    pub space_advance_em: Option<f64>,
    /// The width a space of the run counts for in the justified
    /// compression, in points (I-05 amendment, law L-JUSTLATIN):
    /// the space of the text's Latin font when the run sets its spaces
    /// in the East Asian one. `None` reads the advance itself.
    pub compression_space_pt: Option<f64>,
}

/// A shaped paragraph (I-05): glyph advances in pt, per-run metrics,
/// everything indexed from zero. Owned by the caller; nothing borrows
/// the `Shaper`.
#[derive(Debug)]
pub struct ShapedText {
    /// The full paragraph text (runs concatenated in document order).
    pub(crate) text: String,
    /// Per-run geometry and vertical metrics, in run order.
    pub(crate) runs: Vec<RunInfo>,
    /// All glyphs, flat, in document order (byte offsets in `text`).
    pub(crate) glyphs: Vec<Glyph>,
    /// `prefix[i]` = advance of `glyphs[..i]` in pt; `prefix[0] = 0`.
    pub(crate) prefix: Vec<f64>,
    /// C2 (G3, stability): whether every glyph's `byte_start` is
    /// `>=` the previous one's - the LTR invariant the break
    /// machinery's binary searches rely on. The visual order of
    /// an RTL run breaks it; the finders fall back to a linear
    /// scan (the proper bidi mapping is the C2 assembly law).
    pub(crate) byte_monotonic: bool,
    /// Whether an italic line end keeps its room (law L-SLANTFIT).
    pub(crate) italic_room: bool,
    /// The glyphs that open a new stretch of equal formatting, in order
    /// (law L-PORTIONFIT); empty when the caller did not tell.
    pub(crate) portions: Vec<usize>,
    /// Where the words may be divided (law L-HYPHENATE, R-47).
    pub(crate) divisions: Option<Divisions>,
    /// The soft hyphens (law L-SOFTHYPHEN, R-47): the glyph behind each, in
    /// order, and the hyphen it shows.
    pub(crate) soft_hyphens: Vec<(usize, HyphenMark)>,
}

impl ShapedText {
    /// Whether a line that ends in italic keeps a twelfth of the
    /// letter's natural line height free (I-05 amendment, law
    /// L-SLANTFIT, R-03): LibreOffice does from compatibility mode 15
    /// on. Off by default.
    pub fn with_italic_room(mut self, keep: bool) -> Self {
        self.italic_room = keep;
        self
    }

    /// Tells which runs open a new stretch of equal formatting (I-05
    /// amendment, law L-PORTIONFIT, R-03), in the order of the runs
    /// given to the shaper; the ones without text included.
    pub fn with_portions(mut self, opens: &[bool]) -> Self {
        self.join_tracking(opens);
        self.portions = self
            .glyphs
            .iter()
            .enumerate()
            .skip(1)
            .filter(|&(index, glyph)| {
                self.glyphs[index - 1].run != glyph.run
                    && opens
                        .get(self.runs[glyph.run].source)
                        .copied()
                        .unwrap_or(false)
            })
            .map(|(index, _)| index)
            .collect();
        self
    }

    /// Widens the characters of each run by the space of the document grid,
    /// in twips and in the order of the runs given to the shaper (I-05
    /// amendment, law L-GRIDSPACE, R-37). Under it the reference cuts the
    /// width of every character to the twip; a run of zero is left alone.
    pub fn with_char_grid(mut self, extra_tw: &[i32]) -> Self {
        if extra_tw.iter().all(|extra| *extra == 0) {
            return self;
        }
        let mut before = 0.0;
        let mut shift = 0.0;
        for (index, glyph) in self.glyphs.iter().enumerate() {
            let after = self.prefix[index + 1];
            let source = self.runs[glyph.run].source;
            let extra = extra_tw.get(source).copied().unwrap_or(0);
            // The automatic space beside a letter is not the character's.
            let own_tw = (after - before - glyph.script_gap_pt) * 20.0;
            if extra != 0 && own_tw > 0.0 {
                let seat_tw = (own_tw + 1e-6).floor() + f64::from(extra);
                shift += (seat_tw - own_tw) / 20.0;
            }
            self.prefix[index + 1] = after + shift;
            before = after;
        }
        self
    }

    /// Gives the negative tracking back to the last glyph of a run whose
    /// formatting goes on into the next one (law L-TRACKEND, R-03).
    fn join_tracking(&mut self, opens: &[bool]) {
        let no_break = |glyph: &Glyph| {
            self.text
                .get(glyph.byte_start..)
                .is_some_and(|rest| rest.starts_with('\u{a0}'))
        };
        let mut shift = 0.0;
        for index in 1..self.glyphs.len() {
            let (last, next) = (&self.glyphs[index - 1], &self.glyphs[index]);
            let goes_on = last.run != next.run
                && !opens
                    .get(self.runs[next.run].source)
                    .copied()
                    .unwrap_or(true);
            if last.tracking_held && goes_on && !no_break(last) && !no_break(next) {
                shift += self.runs[last.run].tracking_pt;
                self.glyphs[index - 1].tracking_held = false;
            }
            self.prefix[index] += shift;
        }
        if let Some(total) = self.prefix.last_mut() {
            *total += shift;
        }
    }

    /// Divides the English words that do not fit (I-05 amendment, law
    /// L-HYPHENATE, R-47). `marks` follows the runs given to the shaper;
    /// `None` keeps the words of a run whole.
    pub fn with_hyphenation(mut self, rule: Hyphenation, marks: &[Option<HyphenMark>]) -> Self {
        if !self.byte_monotonic {
            return self;
        }
        let mark_of = |glyph: usize| {
            let source = self.runs[self.glyphs[glyph].run].source;
            marks.get(source).copied().flatten()
        };
        let glyph_at = |byte: usize| {
            let found = self.glyphs.partition_point(|glyph| glyph.byte_start < byte);
            (self.glyphs.get(found)?.byte_start == byte).then_some(found)
        };
        let mut opened = Vec::new();
        let mut places = Vec::new();
        for (at, word) in hyphen::words(&self.text) {
            let Some(first) = glyph_at(at) else {
                continue;
            };
            opened.push(first);
            let Some(language) = mark_of(first).map(|mark| mark.language) else {
                continue;
            };
            let space = self.text[..at].rfind(' ').map_or(0, |space| space + 1);
            let stretch = self.text[space..].split(' ').next().unwrap_or("");
            let capitals = !word.chars().any(char::is_lowercase);
            if capitals && !rule.capitals || hyphen::is_address(stretch) {
                continue;
            }
            for offset in language.divisions(word) {
                if let Some(glyph) = glyph_at(at + offset)
                    && glyph > first
                    && let Some(mark) = mark_of(glyph - 1)
                {
                    places.push(Division {
                        glyph,
                        stretch: glyph_at(space).unwrap_or(first),
                        word: first,
                        mark,
                    });
                }
            }
        }
        self.divisions =
            (!opened.is_empty() && marks.iter().any(Option::is_some)).then_some(Divisions {
                rule,
                words: opened,
                places,
            });
        self
    }

    /// The number of shaped glyphs (I-05 amendment, T22g, ratifica
    /// differita): the policy gates read the decomposition and
    /// ligature counts as their observable.
    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    /// The data of one glyph (I-05 amendment): run index, glyph id,
    /// advance and offsets in pt, and the covered text (the cluster).
    /// The glyph-to-Unicode map of the ToUnicode CMap (I-07) is
    /// built in composition from these - no new semantics here.
    pub fn glyph(&self, index: usize) -> GlyphData<'_> {
        let glyph = &self.glyphs[index];
        GlyphData {
            run: glyph.run,
            id: glyph.id,
            advance_pt: self.prefix[index + 1] - self.prefix[index],
            advance_units: glyph.advance_units,
            x_offset_pt: glyph.x_offset_pt,
            y_offset_pt: glyph.y_offset_pt,
            script_gap_pt: glyph.script_gap_pt,
            tracking_held: glyph.tracking_held,
            cluster: self
                .text
                .get(glyph.byte_start..glyph.byte_end)
                .unwrap_or(""),
        }
    }

    /// The face of a run (I-05 amendment): a clone of the `Arc`-shared
    /// bytes the run was shaped with.
    pub fn run_face(&self, run: usize) -> FontFace {
        self.runs[run].face.clone()
    }

    /// The body size of a run in pt (I-05 amendment).
    pub fn run_size_pt(&self, run: usize) -> f64 {
        self.runs[run].size_pt
    }

    /// The units-per-em of a run's face (I-05 amendment, T22g,
    /// ratifica differita): the denominator of the unit -> twip
    /// conversion of the placement law.
    pub fn run_units_per_em(&self, run: usize) -> u16 {
        self.runs[run].units_per_em
    }
}

/// Per-glyph exposure of the shaper output (I-05 amendment): what
/// the I-07 composition needs to place a glyph and build the
/// ToUnicode map.
#[derive(Debug, Clone, Copy)]
pub struct GlyphData<'a> {
    /// Index into the runs of the `ShapedText`.
    pub run: usize,
    /// Glyph id in the face.
    pub id: u32,
    /// Horizontal advance in pt.
    pub advance_pt: f64,
    /// Natural horizontal advance in font units (I-05 amendment,
    /// T22g): straight from the shaper positions, before the T12e
    /// fold and the tracking - the integer-pen and /W laws consume
    /// it.
    pub advance_units: i32,
    /// Placement offset in pt (GPOS marks; zero without positioning).
    pub x_offset_pt: f64,
    /// Placement offset in pt (GPOS marks; zero without positioning).
    pub y_offset_pt: f64,
    /// The slice of paragraph text the glyph covers.
    pub cluster: &'a str,
    /// The automatic space after the glyph, in pt, already in
    /// `advance_pt` (I-05 amendment, law L-SCRIPTGAP, R-03).
    pub script_gap_pt: f64,
    /// The glyph closes a stretch of equal formatting and keeps its width
    /// under the negative tracking of its run (I-05 amendment, law
    /// L-TRACKEND, R-03).
    pub tracking_held: bool,
}

/// Per-run geometry and R-02 metrics (internal).
#[derive(Debug)]
pub(crate) struct RunInfo {
    /// The index of the run the caller gave (the empty ones are not
    /// shaped).
    pub(crate) source: usize,
    /// Whether the run has pair kerning or letter spacing (law
    /// L-PORTIONFIT).
    pub(crate) kern: bool,
    pub(crate) tracking_pt: f64,
    /// The face the run was shaped with (I-05 amendment: the
    /// composition needs it back).
    pub(crate) face: FontFace,
    /// Body size in pt (owner of `c`, I-05 Q6).
    pub(crate) size_pt: f64,
    /// R-02 par. 4.1: hhea ascent with the gap folded in.
    pub(crate) ascent_pt: f64,
    /// Ascent at the run's own size (T12d-lone-bis, I-05 amendment
    /// additive, ratifica differita): the ambient line the vertAlign
    /// exceed is measured against, unaffected by `box_size_pt`.
    pub(crate) ambient_ascent_pt: f64,
    /// True on a vertAlign run carrying the nominal box (T12d-lone-bis):
    /// its box ascent joins the line only when no ambient run does.
    pub(crate) box_nominal: bool,
    /// R-02 par. 4.1: hhea descent, positive.
    pub(crate) descent_pt: f64,
    /// R-02 par. 4.4: `round((asc + gap - desc) / upem * size * 20)`.
    pub(crate) single_tw: i32,
    /// Whether the run's face is italic (law L-SLANTFIT, R-03).
    pub(crate) italic: bool,
    /// Units per em of the run's face (T22g): the denominator of
    /// the unit -> twip conversion of the placement law.
    pub(crate) units_per_em: u16,
    /// T30c: the run's entire text is ASCII spaces - it rides the
    /// line box (contributes no metrics to the max of R-02 par.
    /// 4.2/4.4).
    pub(crate) metrics_exempt: bool,
    /// What a space of the run counts for in the justified
    /// compression, when not its own advance (L-JUSTLATIN).
    pub(crate) compression_space_pt: Option<f64>,
    /// The width of a space of the run, whether its text has one or not.
    pub(crate) space_pt: f64,
    /// G3 (lotto 19, law L-NOBREAKHYPHEN): the run carries the
    /// non-breaking hyphen - a '-' (U+002D) that is never a division
    /// point of R-03 par. 4.1. The flag travels parallel to the
    /// shaper input (the `Walk::runs` chunk flag, pattern
    /// `blank_blocked`); `opportunities` skips every hyphen break
    /// whose owning glyph belongs to a flagged run (a flagged run is
    /// the element's own chunk, its text exactly "-").
    pub(crate) no_break_hyphen: bool,
    /// A control of a fixed width (a check box): its placeholder is no
    /// blank of the paragraph tail (L-NBSPGLUE).
    pub(crate) control: bool,
}

/// One shaped glyph (internal): the byte range of the text it covers
/// (the advance lives in the prefix sums), the glyph id and the GPOS
/// placement offsets. Decompositions share a cluster (empty range);
/// ligatures span up to the next distinct cluster - no character is
/// ever lost or doubled.
#[derive(Debug)]
pub(crate) struct Glyph {
    /// Index into `ShapedText::runs`.
    pub(crate) run: usize,
    /// Glyph id in the face (rustybuzz codepoint).
    pub(crate) id: u32,
    /// Natural advance in font units (T22g): the raw shaper
    /// position, before the T12e fold and the tracking.
    pub(crate) advance_units: i32,
    /// GPOS placement offset in pt.
    pub(crate) x_offset_pt: f64,
    /// GPOS placement offset in pt.
    pub(crate) y_offset_pt: f64,
    /// First byte of the covered text (start of the cluster).
    pub(crate) byte_start: usize,
    /// One past the last byte (start of the next glyph's cluster).
    pub(crate) byte_end: usize,
    /// The automatic space after the glyph (law L-SCRIPTGAP).
    pub(crate) script_gap_pt: f64,
    /// Law L-TRACKEND: the negative tracking spares the glyph.
    pub(crate) tracking_held: bool,
}

/// A line produced by `ShapedText::break_lines` (I-05).
#[derive(Debug)]
pub struct Line {
    /// Glyph range `[start, end)` inside the `ShapedText`.
    pub glyph_start: usize,
    pub glyph_end: usize,
    /// Line text as the measurement channel sees it: words separated,
    /// the division hyphen stays at the end of the line, the breaking
    /// space is excluded, NBSP is kept.
    pub text: String,
    /// Effective line width in pt: internal spaces included, breaking
    /// space excluded.
    pub width_pt: f64,
    /// Width the centring law reads: the line without its trailing
    /// space glyphs (LibreOffice centres on the ink, the hanging space
    /// does not count). `width_pt` keeps the fit law.
    pub centre_pt: f64,
    /// How the line closes (R-03 par. 4.1-4.4).
    pub break_kind: BreakKind,
    /// MODE-15 (errata T28x-e): the line was admitted overfull
    /// through the justified-compression budget - a T30d
    /// `ParagraphEndCompressed` close, or a mid-paragraph space
    /// break whose piece leaned on the budget. The render squeezes
    /// such a line to the filo (the negative e-rule) instead of
    /// letting the ink pend past the margin.
    pub compressed: bool,
    /// Vertical metrics of the line (R-02 par. 4.2/4.4: max per metric
    /// over the runs present).
    pub metrics: LineMetrics,
    /// The hyphen that closes a line ending inside a word, already in the
    /// widths; it takes the run of the last glyph (I-05 amendment, law
    /// L-HYPHENATE).
    pub hyphen: Option<HyphenMark>,
}

/// The paragraph-end NBSP glue treatment (L-NBSPGLUE, G3 batch 12
/// re-diagnosis, evidence `TMP\g3\nbsp-glue-impl\discr2\`): the
/// machine has three measured regimes. `Full` is the law - the
/// structural break plus the ghost lines. `BreakOnly` is a JUSTIFIED
/// paragraph: the structural break still fires but the tail renders
/// INLINE on the forced line, never a ghost (the mw-ust probe's raw
/// dump - the verbale had over-read its own measurement). `Off` is
/// the machine disabled: a cell of a legacy `compatibilityMode` < 15
/// document (the L4-121 mode-14 A/B), or flow content following the tail (a
/// math zone, an image - the tail is not the paragraph's end and the
/// convergent mid-paragraph law owns it, the L6-236 census artifact).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailGlue {
    /// The full law: structural break + ghost lines.
    Full,
    /// Justified: the break fires, the tail renders inline, no ghost.
    BreakOnly,
    /// The machine is off: plain pre-law breaking, the tail inline.
    Off,
}

/// How a line closes (R-03 par. 4.1-4.4).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakKind {
    /// Break after a space (the space is not counted).
    Space,
    /// Eligible division after a hyphen (the R-03 par. 4.3 threshold
    /// passed).
    HyphenDivision,
    /// Emergency cut at the last glyph that fits (R-03 par. 4.4).
    EmergencyCut,
    /// Inside a word, where its language allows (law L-HYPHENATE).
    WordDivision,
    /// The last line of the paragraph.
    ParagraphEnd,
    /// The last line of the paragraph that only fits through the
    /// justified-compression budget (T30d, the letter 013749590's
    /// razor): the natural width exceeds the thread but stays within
    /// the budget of its own spaces - the golden master squeezes the
    /// line to the filo instead of breaking the last word away. The
    /// engine treats it as a JUSTIFIED line (the placement
    /// compresses it); the flow treats it as the paragraph's close.
    ParagraphEndCompressed,
    /// Break after `!`, `?`, `:` or `;` mid-token (T31t +
    /// T31t-bis, the 07725 garbage-box law): LibreOffice breaks
    /// the token right after the rightmost mark that fits, the
    /// mark riding the line. No division threshold (it is not a
    /// hyphen split). The `:`/`;` twins were deferred at T31t on
    /// a phantom census (paragraph boundaries); the per-paragraph
    /// census shows zero instances on corpus and campaign.
    Punctuation,
}

/// Vertical metrics of a line (R-02).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMetrics {
    /// Max of the run ascents (hhea, gap included).
    pub ascent_pt: f64,
    /// Max of the run ascents at their own size, ignoring the
    /// nominal line box (T12d-lone-bis, I-05 amendment additive,
    /// ratifica differita): the ambient reference of the vertAlign
    /// exceed (law L-INKSTACK).
    pub ambient_ascent_pt: f64,
    /// Max of the run descents (hhea, positive).
    pub descent_pt: f64,
    /// Max of the run singles, in twips.
    pub single_tw: i32,
    /// Max of the singles of the blank runs INSIDE the line, which
    /// `single_tw` leaves out (I-05 amendment, law L-BLANKLEAD): zero
    /// when there are none.
    pub blank_single_tw: i32,
}

/// The paragraph line-spacing rule (I-05): translated by the caller
/// from `w:spacing`; no OOXML inside this crate.
#[derive(Debug, Clone, Copy)]
pub enum LineRule {
    /// `auto`: `line` is the 240ths multiple (240 = single).
    Auto { line: i32 },
    /// `atLeast`: `twips` is the minimum line height.
    AtLeast { twips: i32 },
    /// `exact`: `twips` is the exact line height.
    Exact { twips: i32 },
}

/// Failures of `Shaper::shape` (I-05): valid inputs never fail; the
/// double check of I-04 `load` makes this a defense in depth.
#[non_exhaustive]
#[derive(Debug)]
pub enum ShapingError {
    /// Face bytes not parseable by rustybuzz.
    InvalidFace { face_index: u32 },
}

impl std::fmt::Display for ShapingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShapingError::InvalidFace { face_index } => write!(
                f,
                "face at index {face_index} is not parseable by the shaper"
            ),
        }
    }
}

impl std::error::Error for ShapingError {}
