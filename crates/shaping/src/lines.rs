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

//! The line law R-03 (I-05): break opportunities, greedy on the
//! rightmost eligible one, the hyphen divisions, the
//! emergency cut. The base classifier is `unicode-linebreak`
//! (ADR-0006), filtered down to what the golden does: only after a
//! space or a hyphen, never after NBSP, dot or slash.

use crate::hyphen::{HyphenMark, is_address};
use unicode_linebreak::linebreaks;

use crate::types::{
    BreakKind, K_JUSTIFY_SPACE_WEIGHT, K_PUNCT_PREFIX_CHARS, Line, LineMetrics, ShapedText,
    TailGlue,
};

fn is_opening(character: char) -> bool {
    matches!(character, '(' | '[' | '{')
}

/// The signs that go with a number, before or behind it.
fn is_measure_sign(character: char) -> bool {
    matches!(
        character,
        '£' | '$' | '€' | '¥' | '¢' | '%' | '‰' | '°' | '+' | '±' | '\\'
    )
}

/// A break opportunity of R-03 par. 4.1, already filtered: strictly
/// inside the text, after a space or after a hyphen (T31t: or after
/// the exclam/question mark - LibreOffice's mid-token break).
struct Opportunity {
    /// Byte position: the break happens after the character ending
    /// here.
    pos: usize,
    /// L-SPACEBREAK: after a space UAX#14 glues to the next sign; it
    /// serves only when that space overflows the line.
    glued: bool,
    /// `true`: after a hyphen (a division whose piece must
    /// fit); `false`: after a space.
    hyphen: bool,
    /// T31t: after `!` or `?` - the mark rides the line, no
    /// threshold, `BreakKind::Punctuation`.
    punct: bool,
    /// A STRUCTURAL division: never subject to the R-03 par. 4.3
    /// threshold, but only firing where a break is NEEDED (the
    /// needed-guard: the word carrying the mark must overflow the
    /// thread). Two members:
    ///
    /// - L-HYPHEN-CELL (G3 lotto 20, verbale
    ///   `TMP\g3\diag-c10\verbale.md` legge 3, probes
    ///   `TMP\g3\hyphcell-impl\`): the ASCII hyphen follows a
    ///   contiguous NUMERIC CONTEXT - a maximal run of ASCII digits
    ///   and the measured numeric separators (`.` `/` `,` `;` `)`)
    ///   holding at least one digit. The reference breaks a
    ///   date/version/identifier token structurally: the opportunity
    ///   after a hyphen-digit exists (UAX#14 LB25 glues it here) and
    ///   every numeric-context hyphen - digit- or letter-followed -
    ///   skips the threshold (the L4-126 portator '17/23-XI-1998;'
    ///   divides at slack 28.3 against `run('XI') + c` = 21.5; the
    ///   gate1/gate2 probes divide at slack 32.2/34.3). A separator
    ///   run without a digit, a letter anywhere in the run and '('
    ///   (not a numeric separator) leave the glue and the gate
    ///   standing.
    /// - L-EN-DASH (G3 lotto 26, probes `TMP\g3\endash-impl\`): the
    ///   EN DASH U+2013, in EVERY context - the numeric context is
    ///   not needed ('ab–cd' and 'aaa–01' divide where the ASCII
    ///   twins glue or gate), because UAX#14 classes it BA (not HY)
    ///   and offers the post-dash position itself. The reference
    ///   divides ungated at any slack (measured up to ~473 pt) and
    ///   keeps the needed-guard ('20–29 ' and 'ab–cd ' stay whole).
    /// - L-EM-DASH (G3 lotto 28, probes `TMP\g3\emdash-impl\`): the
    ///   EM DASH U+2014 is UAX#14 class B2 - the break comes on BOTH
    ///   sides. The after-break is the EN DASH twin's law (every
    ///   context, ungated up to ~466 pt of slack, needed-guard,
    ///   rightmost); the before-break fires when the after-piece
    ///   does not fit but the before-piece does (the reference
    ///   renders 'aaaa' | U+2014 | 'bbbb', the dash landing ALONE on
    ///   the line it opens - the B2 signature), token-ending dashes
    ///   included ('mmmm' | U+2014 + ' nnn'). The needed-guard reads
    ///   the whole word on both halves ('20—29 ', 'ab—cd ' and
    ///   'aaaa—bb ' stay whole); a dash that opens its token after a
    ///   space never breaks before itself (the space break at the
    ///   same byte already governs, the L-HYPHEN2010 razor).
    structural: bool,
}

/// The detected paragraph-end NBSP glue tail (L-NBSPGLUE): where
/// the text portion ends and which trailing runs render as ghost
/// lines.
struct GlueTail {
    /// Glyph index the text portion ends at: the final space run is
    /// always a ghost; in the two-run shape the NBSP run glues to
    /// the last word and stays in the text portion instead.
    text_end: usize,
    /// The two-run shape: force the chunk from the last opportunity
    /// onto a line of its own (the structural break).
    structural: bool,
    /// The ghost runs' glyph ranges, in order (one in the two-run
    /// shape, two otherwise).
    ghosts: Vec<(usize, usize)>,
}

impl ShapedText {
    /// The full paragraph text, runs in document order (I-05:
    /// conservation and debug).
    pub fn full_text(&self) -> String {
        self.text.clone()
    }

    /// Breaks the shaped text on the given thread (I-05): the right
    /// margin minus the resolved indents, in pt. Never fails: a line
    /// always has at least one glyph; a thread thinner than the first
    /// glyph degenerates into one-glyph lines (emergency cut).
    pub fn break_lines(&self, width_pt: f64) -> Vec<Line> {
        self.break_lines_with(width_pt, width_pt)
    }

    /// Breaks the shaped text on a thread whose FIRST line owns its
    /// own width (I-05 amendment, T18a: R-05 par. 4.3 - a hanging
    /// indent widens the first line's thread, a `firstLine` narrows
    /// it). Every following line breaks against `rest_width_pt`.
    /// `break_lines(w)` is `break_lines_with(w, w)`.
    pub fn break_lines_with(&self, first_width_pt: f64, rest_width_pt: f64) -> Vec<Line> {
        self.break_lines_justify_with(first_width_pt, rest_width_pt, 0.0)
    }

    /// Breaks the shaped text with the justified-compression budget
    /// (T28x-e): `compression` is the fraction of every space's
    /// natural advance the piece may exceed the thread by - the
    /// caller passes [`K_JUSTIFY_COMPRESSION`] for a justified
    /// paragraph of a compatibilityMode >= 15 document, `0.0`
    /// everywhere else. Only the SPACE breaks read the budget: the
    /// paragraph's last line is ragged (never compressed) and the
    /// hyphen/emergency rules keep their natural arithmetic.
    pub fn break_lines_justify_with(
        &self,
        first_width_pt: f64,
        rest_width_pt: f64,
        compression: f64,
    ) -> Vec<Line> {
        self.break_lines_tail_glue_with(first_width_pt, rest_width_pt, compression, TailGlue::Full)
    }

    /// The gate-aware break (L-NBSPGLUE re-diagnosis): the same laws
    /// as [`break_lines_justify_with`] with the paragraph-end NBSP
    /// tail machine in the measured `glue` regime - `Full` is the
    /// default every legacy caller keeps, `BreakOnly` is a justified
    /// paragraph (the break fires, the tail renders inline, no
    /// ghost), `Off` disables the machine entirely (a legacy
    /// compatibility mode, or flow content following the tail).
    pub fn break_lines_tail_glue_with(
        &self,
        first_width_pt: f64,
        rest_width_pt: f64,
        compression: f64,
        glue: TailGlue,
    ) -> Vec<Line> {
        self.break_range(0, first_width_pt, rest_width_pt, compression, glue, false)
    }

    /// L-TRAILSPACE-C (G3 lotto 20, the L2-058 header cell '20-29 '):
    /// [`break_lines`] for a table cell, where a remainder of spaces
    /// alone never opens a line of its own - the trailing space hangs
    /// on the last line. The body keeps the ordinary law.
    pub fn break_lines_in_cell_tail_glue_with(
        &self,
        first_width_pt: f64,
        rest_width_pt: f64,
        compression: f64,
        glue: TailGlue,
    ) -> Vec<Line> {
        self.break_range(0, first_width_pt, rest_width_pt, compression, glue, true)
    }

    /// N2-1 stage B (law L-W4, `TMP\docx-new2\verbale-n2-1.md`):
    /// breaks the shaped text from a glyph index at ONE width - the
    /// beside-wrap band driver discards the line that exits the
    /// current band and re-breaks the remainder at the next band's
    /// width. The paragraph-end and compression laws are the
    /// `break_lines_justify_with` ones; the range's first line
    /// breaks at `width_pt` like every following one (the range is
    /// not the paragraph's head, the first-line thread does not
    /// apply).
    pub fn break_lines_from(&self, start: usize, width_pt: f64, compression: f64) -> Vec<Line> {
        self.break_lines_from_tail_glue(start, width_pt, compression, TailGlue::Full)
    }

    /// The band driver's gate-aware re-break (L-NBSPGLUE
    /// re-diagnosis): [`break_lines_from`] with the tail machine in
    /// the measured `glue` regime.
    pub fn break_lines_from_tail_glue(
        &self,
        start: usize,
        width_pt: f64,
        compression: f64,
        glue: TailGlue,
    ) -> Vec<Line> {
        self.break_range(start, width_pt, width_pt, compression, glue, false)
    }

    /// The break entry point over `[start, total)`: the full
    /// paragraph's laws, with the L-NBSPGLUE paragraph-end tail
    /// dispatched to its own machine under the measured `glue`
    /// regime.
    fn break_range(
        &self,
        start: usize,
        first_width_pt: f64,
        rest_width_pt: f64,
        compression: f64,
        glue: TailGlue,
        cell: bool,
    ) -> Vec<Line> {
        // L-NBSPGLUE (G3 batch 12, verbale `TMP\g3\nbspglue\
        // verbale.md`, gates from the re-diagnosis `TMP\g3\
        // nbsp-glue-impl\discr2\`): a paragraph whose trailing
        // whitespace suffix ends with a space run and contains an
        // NBSP run breaks and ghosts at the end - the law lives in
        // `break_glued`. The gates: a legacy compatibility mode (<
        // 15) or non-final flow content (a math zone, an image after
        // the tail) disables the machine entirely.
        if glue != TailGlue::Off
            && let Some(glue_tail) = self.nbsp_glue_tail()
        {
            return self.break_glued(
                start,
                &glue_tail,
                first_width_pt,
                rest_width_pt,
                compression,
                glue,
            );
        }
        self.break_span(
            start,
            self.glyphs.len(),
            first_width_pt,
            rest_width_pt,
            compression,
            BreakKind::ParagraphEnd,
            true,
            cell,
        )
    }

    /// The room the glyphs `[start, end)` keep free after an italic last
    /// letter (law L-SLANTFIT, R-03): a twelfth of its natural line
    /// height, in whole twips.
    fn italic_room_pt(&self, start: usize, end: usize) -> f64 {
        if !self.italic_room || end <= start {
            return 0.0;
        }
        let last = &self.runs[self.glyphs[end - 1].run];
        if last.italic {
            f64::from(last.single_tw / 12) / 20.0
        } else {
            0.0
        }
    }

    /// The width of the glyphs `[start, end)` as a line of their own: the
    /// automatic space after the last one leaves with the line (law
    /// L-SCRIPTGAP, R-03).
    fn width_between(&self, start: usize, end: usize) -> f64 {
        let trailing = if end > start {
            self.glyphs[end - 1].script_gap_pt
        } else {
            0.0
        };
        self.prefix[end] - self.prefix[start] - trailing
    }

    /// The width of the glyphs `[start, end)` as the text of a line: the
    /// letter spacing behind the last one leaves with it too (law
    /// L-SPACINGEND, R-03). A negative one is L-TRACKEND's.
    fn text_width(&self, start: usize, end: usize) -> f64 {
        let spacing = if end > start {
            self.runs[self.glyphs[end - 1].run].tracking_pt.max(0.0)
        } else {
            0.0
        };
        self.width_between(start, end) - spacing
    }

    /// What the closed stretches of equal formatting in `[start, end)`
    /// lose (law L-PORTIONFIT, R-03): LibreOffice keeps the width of
    /// each one in whole twips, rounded down. The last one keeps its
    /// exact width, and so does one with kerning. A line with letter
    /// spacing loses nothing (it follows another law, not found).
    fn portion_loss_pt(&self, start: usize, end: usize) -> f64 {
        let first = self.portions.partition_point(|&at| at <= start);
        let mut from = start;
        let mut loss_tw = 0.0;
        for &at in self.portions[first..].iter().take_while(|&&at| at < end) {
            let width_tw = (self.width_between(from, at)) * 20.0;
            // The margin keeps a whole number whole whatever the sums
            // round to.
            let run = &self.runs[self.glyphs[from].run];
            if run.tracking_pt != 0.0 {
                return 0.0;
            }
            if !run.kern {
                loss_tw += (width_tw - (width_tw + 1e-6).floor()).max(0.0);
            }
            from = at;
        }
        loss_tw / 20.0
    }

    /// How far the glyphs `[start, end)` may exceed the line they close
    /// (law L-WIDEFIT, R-03): up to a twip when they are wider than
    /// 0.577 em on average, nothing otherwise.
    fn wide_fit_pt(&self, start: usize, end: usize) -> f64 {
        const TWIP_PT: f64 = 0.05;
        if self.is_wide(start, end) {
            // The margin keeps a whole twip out whatever the sums round to.
            TWIP_PT - 1e-6
        } else {
            0.0
        }
    }

    /// Whether the last line `[start, end)` keeps its spaces natural (law
    /// L-WIDEEND, R-03): its last portion has a thread, a quarter of the
    /// spaces of the line included, with more than half the height of a line
    /// for each glyph. One word alone in its portion asks the same of the
    /// thread for the text before it.
    fn is_wide_end(&self, start: usize, end: usize, width_pt: f64, compression: f64) -> bool {
        let bound = self.portions.partition_point(|&at| at < end);
        let from = self.portions[..bound]
            .last()
            .map_or(start, |&at| at.max(start));
        let half_lines_pt = |from: usize, end: usize| -> f64 {
            self.glyphs[from..end]
                .iter()
                .map(|glyph| f64::from(self.runs[glyph.run].single_tw) / 40.0)
                .sum()
        };
        let room_pt = width_pt - self.width_between(start, from)
            + compression * self.counted_spaces_pt(start, end, end);
        let one_word = !(from..end)
            .skip_while(|&at| self.is_plain_space(at))
            .any(|at| self.is_plain_space(at));
        room_pt > half_lines_pt(from, end) && (!one_word || width_pt > half_lines_pt(start, from))
    }

    /// Whether the glyphs `[start, end)` are wider than 0.577 em on average
    /// (law L-WIDEFIT, R-03).
    fn is_wide(&self, start: usize, end: usize) -> bool {
        const WIDE_EM: f64 = 0.577;
        let ems: f64 = self.glyphs[start..end]
            .iter()
            .map(|glyph| self.runs[glyph.run].size_pt)
            .sum();
        self.width_between(start, end) > WIDE_EM * ems
    }

    /// The width of the mark that closes `[start, end)` past the margin
    /// (law L-CJKBREAK, R-03): a full-width stop or comma, in Chinese the
    /// other sentence marks too. The rest of the line has to fit.
    fn hanging_mark_pt(&self, start: usize, end: usize) -> f64 {
        if end < start + 2 {
            return 0.0;
        }
        let glyph = &self.glyphs[end - 1];
        let hangs = match self
            .text
            .get(glyph.byte_start..)
            .and_then(|text| text.chars().next())
        {
            Some('\u{3001}' | '\u{3002}' | '\u{ff0c}' | '\u{ff0e}') => true,
            Some('\u{ff01}' | '\u{ff1a}' | '\u{ff1b}' | '\u{ff1f}') => !self.kana(),
            _ => false,
        };
        if hangs && !self.latin_before(glyph.byte_start) {
            self.prefix[end] - self.prefix[end - 1]
        } else {
            0.0
        }
    }

    /// Whether the last letter or digit before `pos` is not East Asian: the
    /// mark behind it belongs to its word (law L-LATINHANG, R-03).
    fn latin_before(&self, pos: usize) -> bool {
        self.text[..pos]
            .chars()
            .rev()
            .find(|c| c.is_alphanumeric())
            .is_some_and(|c| !is_east_asian(c))
    }

    /// Whether the text holds kana, which only Japanese does.
    fn kana(&self) -> bool {
        self.text.contains(|c| matches!(c, '\u{3041}'..='\u{30fa}'))
    }

    /// The break loop over a range: the first line of the RANGE
    /// breaks against `first_width_pt`, every following one against
    /// `rest_width_pt`. The range's final close carries `close_kind`
    /// (the full paragraph's `ParagraphEnd`, or the mid-paragraph
    /// `Space` of a forced L-NBSPGLUE break) and may lean on the
    /// T30d justified-compression close only when `end_budget` says
    /// the range ends the paragraph.
    // The span laws read the whole break context (the range bounds
    // and the thread) straight from the break loop - the same
    // justification as `space_budget` below.
    #[allow(clippy::too_many_arguments)]
    fn break_span(
        &self,
        start: usize,
        total: usize,
        first_width_pt: f64,
        rest_width_pt: f64,
        compression: f64,
        close_kind: BreakKind,
        end_budget: bool,
        cell: bool,
    ) -> Vec<Line> {
        let opportunities = self.opportunities();
        let mut lines = Vec::new();
        let mut start = start;
        // L-HYPHENFREE: a word past the opening one reads the gate of
        // the punctuation divisions on every line it reaches.
        let opening = (start..total).find(|&index| !self.is_space_glyph(index));
        let span_byte = opening.map_or(0, |index| self.glyphs[index].byte_start);

        while start < total {
            // The thread of the line being built: the first line
            // owns its own width, the rest share the thread.
            let width_pt = if lines.is_empty() {
                first_width_pt
            } else {
                rest_width_pt
            };
            // L-TRAILSPACE-C (cell only): a remainder of spaces alone
            // never opens a line of its own after an emitted line - the
            // trailing space hangs on the last line.
            if cell && !lines.is_empty() && (start..total).all(|index| self.is_space_glyph(index)) {
                break;
            }
            // The whole remainder fits: the range ends here. The
            // trailing space glyphs hang and never count (R-03
            // amendment, the general form of L-TRAILSPACE-C).
            let end = self.text_end(start, total);
            let rest_pt = self.text_width(start, end) - self.portion_loss_pt(start, end)
                + self.italic_room_pt(start, end)
                - self.hanging_mark_pt(start, end);
            if rest_pt <= width_pt + self.wide_fit_pt(start, end) {
                lines.push(self.line(start, total, close_kind, false));
                break;
            }
            // T30d (the letter 013749590's razor, probe
            // `TMP\t30\piece_width.py`): the remainder that only
            // fits through the compression budget closes the
            // paragraph as ONE compressed line - the golden master
            // squeezes the last line to the filo (13% per space on
            // the letter, inside the 15% budget) instead of breaking
            // the last word away. Without the budget (a ragged
            // paragraph, a pre-15 mode) the ordinary break follows.
            // MODE-15 (errata T28x-e): the paragraph-end budget is
            // a QUARTER of the space advance sum (the V-words flip,
            // 0.25 exact).
            // L-SPACEWEIGH holds here too: the line without its last word
            // is weighed like in the middle of a paragraph. L-WIDEEND: a
            // thread with room for wide glyphs squeezes nothing. L-TAILBLANK:
            // the blanks behind the last word weigh nothing here either.
            if end_budget
                && end > start
                && !self.is_wide_end(start, end, width_pt, compression)
                && self.text_width(start, end) + self.italic_room_pt(start, end)
                    <= width_pt
                        + self.space_budget(
                            &opportunities,
                            opportunities.partition_point(|opportunity| {
                                opportunity.pos <= self.glyphs[end - 1].byte_start
                            }),
                            start,
                            self.glyphs[start].byte_start,
                            end,
                            width_pt,
                            compression,
                        )
            {
                lines.push(self.line(start, end, BreakKind::ParagraphEndCompressed, true));
                break;
            }

            // R-03 par. 4.2: the rightmost eligible opportunity whose
            // piece fits; retreat left when it does not.
            let start_byte = self.glyphs[start].byte_start;
            // The chosen break: glyph range, next glyph, close kind
            // and whether the admission leaned on the budget (the
            // render's squeeze flag).
            let mut chosen: Option<(usize, usize, BreakKind, bool)> = None;
            // L-HYPHENFREE: the start of the word a refused punctuation
            // division moves - no break inside the word is left.
            let mut moved_word: Option<usize> = None;
            for (index, opportunity) in opportunities.iter().enumerate().rev() {
                if opportunity.pos <= start_byte {
                    // Everything further left belongs to closed lines.
                    break;
                }
                if moved_word.is_some_and(|start| opportunity.pos > start) {
                    continue;
                }
                // The glyph carrying the break character: the last one
                // starting before the break position.
                // C2 (G3, stability): guard the subtract (the linear
                // finder of a non-monotonic order can return 0) and
                // reject a carrier before the line's start - it
                // belongs to a closed piece, and the hyphen/punct
                // width checks below would read a NEGATIVE piece
                // (always fitting) otherwise.
                let at = self.first_glyph_at_or_after(opportunity.pos);
                if at == 0 {
                    continue;
                }
                let carrier = at - 1;
                if carrier < start {
                    continue;
                }
                if opportunity.hyphen {
                    let piece = self.text_width(start, carrier + 1)
                        - self.portion_loss_pt(start, carrier + 1)
                        - self.hanging_mark_pt(start, carrier + 1);
                    // L-HYPHENSQUEEZE: the piece leans on the same
                    // budget of a space break. A structural division
                    // keeps the natural width (not measured).
                    let overfull = piece > width_pt;
                    if overfull
                        && (opportunity.structural
                            || piece
                                > width_pt
                                    + self.space_budget(
                                        &opportunities,
                                        index,
                                        start,
                                        start_byte,
                                        carrier + 1,
                                        width_pt,
                                        compression,
                                    ))
                    {
                        continue;
                    }
                    // L-HYPHEN-CELL / L-EN-DASH: a structural
                    // division - the threshold never reads it, but it
                    // only fires where a break is NEEDED: the word
                    // carrying the mark must overflow the thread from
                    // the line start. A paragraph whose only overflow
                    // is the trailing space run keeps its token whole -
                    // the emergency fill is the reference's rendering
                    // there (the L2-058 header cell '20-29 ': golden
                    // and gated engine both keep '20-29', the ungated
                    // division split it; the '20–29 ' and 'ab–cd '
                    // knife-edge probes hold for the en dash too).
                    if opportunity.structural
                        && self.text_width(start, self.word_end_from(opportunity.pos)) <= width_pt
                    {
                        continue;
                    }
                    // L-HYPHENFREE: a division whose piece fits is
                    // taken whatever the slack.
                    chosen = Some((
                        carrier + 1,
                        carrier + 1,
                        BreakKind::HyphenDivision,
                        overfull,
                    ));
                    break;
                } else if opportunity.punct {
                    // T31t: the mark rides the line - the hyphen's
                    // stay without the division threshold.
                    let piece = self.text_width(start, carrier + 1)
                        - self.portion_loss_pt(start, carrier + 1);
                    if piece > width_pt {
                        continue;
                    }
                    // N2-7a (the one-char law, L-ONECHAR): the break
                    // is eligible only when at least one character
                    // of the remainder fits beyond the piece - the
                    // break never sits on the overflow frontier.
                    // Measured on the fixed-geometry matrix (family
                    // W refused below one `i` of slack, family V
                    // taken above the first remainder character).
                    let next_glyph = self.first_glyph_at_or_after(opportunity.pos);
                    let one_char = if next_glyph < self.glyphs.len() {
                        self.prefix[next_glyph + 1] - self.prefix[next_glyph]
                    } else {
                        // A break at the very end of the text closes
                        // the paragraph instead; unreachable here.
                        0.0
                    };
                    if piece + one_char > width_pt {
                        continue;
                    }
                    // L-EMERGCUT-SLASH (G3 batch 15, verbale
                    // `TMP\g3\emergcut\verbale.md`): the eligibility
                    // is a per-line regime decided by the word's
                    // position and history - the abrogated N2-7a
                    // last-resort law (a punct division never
                    // competes with a fitting space) was an
                    // artifact of out-of-gate pieces.
                    //
                    // The word this opportunity lives in starts at
                    // `word_start`, just after the last space before
                    // it (0 when the word opens the text). HOME: the
                    // word opens the paragraph - no gate, the
                    // rightmost fitting opportunity wins. Any other
                    // word reads the character gate, on the line it
                    // overflows and on every line it reaches
                    // (L-HYPHENFREE, `sonda253.py` and `sonda254.py`):
                    // the piece from the WORD's start must count at
                    // least K_PUNCT_PREFIX_CHARS characters (the
                    // 65/66 razor, in characters).
                    let word_start = self.text[..opportunity.pos]
                        .rfind(' ')
                        .map(|index| index + 1)
                        .unwrap_or(0);
                    // Below the gate the word moves whole, past its own
                    // hyphens. When no space break precedes it the
                    // move is impossible and LibreOffice divides below
                    // the gate - UAX#14 LB13 prohibits the break BEFORE
                    // `?`, `!` and `/` even after a space (the L5-226
                    // '?' matrix family).
                    let movable = opportunities.iter().any(|opportunity| {
                        !opportunity.hyphen
                            && !opportunity.punct
                            && opportunity.pos == word_start
                            && !opportunity.glued
                    });
                    // Where words are divided the gate only holds for
                    // an address (L-HYPHENATE).
                    let gated = self.divisions.is_none() || {
                        let word = self.text[word_start..].split(' ').next();
                        word.is_some_and(is_address)
                    };
                    if gated
                        && word_start > span_byte
                        && movable
                        && self.text[word_start..opportunity.pos].chars().count()
                            < K_PUNCT_PREFIX_CHARS
                    {
                        moved_word = Some(word_start);
                        continue;
                    }
                    chosen = Some((carrier + 1, carrier + 1, BreakKind::Punctuation, false));
                    break;
                } else {
                    // A space break is always eligible when it fits
                    // (R-03 par. 4.2). L-SPACERUN-HANG (G3, the
                    // L4-145 header cells): the whole run of spaces
                    // ending at this opportunity HANGS - excluded
                    // from the piece (the fit) and from the line
                    // (text, width, positioning). For the single
                    // breaking space the retreat below is the
                    // identity: that space was already excluded by
                    // construction (R-03, "the breaking space is
                    // not counted"). A run that opens the line
                    // (hang piece empty) is still a legal break -
                    // the loop after the choice consumes it without
                    // emitting a line (the measured leading-run
                    // law).
                    let mut hang_end = carrier;
                    while hang_end > start && self.is_space_glyph(hang_end - 1) {
                        hang_end -= 1;
                    }
                    let piece =
                        self.text_width(start, hang_end) - self.portion_loss_pt(start, hang_end);
                    // T28x-e + MODE-15 (the errata): a justified
                    // piece may lean on the compression budget of
                    // its own spaces - the quarter cap, halved
                    // against the alternative stretch.
                    // Only a piece that overflows is squeezed: the
                    // italic room alone never asks for it (L-SLANTFIT).
                    let budget = if piece > width_pt {
                        self.space_budget(
                            &opportunities,
                            index,
                            start,
                            start_byte,
                            hang_end,
                            width_pt,
                            compression,
                        )
                    } else {
                        0.0
                    };
                    // L-SPACEBREAK: on a squeezed line the space before
                    // the sign fits when the squeeze makes room for it.
                    let fits = self.text_width(start, carrier + 1) <= width_pt + budget;
                    if opportunity.glued && fits
                        || piece + self.italic_room_pt(start, hang_end) > width_pt + budget
                    {
                        continue;
                    }
                    let next = self.first_glyph_at_or_after(opportunity.pos);
                    chosen = Some((hang_end, next, BreakKind::Space, piece > width_pt));
                    break;
                }
            }

            // L-HYPHENATE: a part of the word behind the chosen break
            // still fits.
            let from = chosen.map_or(start, |(_, next, _, _)| next);
            let division = self.word_division(start, from, width_pt, &lines);
            let soft = self.soft_division(start, from, width_pt);
            let latest = division.into_iter().chain(soft).max_by_key(|(end, _)| *end);
            if let Some((end, mark)) = latest {
                let mut line = self.line(start, end, BreakKind::WordDivision, false);
                line.width_pt += mark.advance_pt;
                line.centre_pt += mark.advance_pt;
                line.hyphen = Some(mark);
                lines.push(line);
                start = end;
                continue;
            }

            // R-03 par. 4.4: no eligible opportunity - cut at the last
            // glyph that fits, one glyph minimum.
            let (end, next, mut kind, overfull) = match chosen {
                Some(found) => found,
                None => {
                    let mut end = start + 1;
                    while end < total && self.text_width(start, end + 1) <= width_pt {
                        end += 1;
                    }
                    (end, end, BreakKind::EmergencyCut, false)
                }
            };
            // L-SPACERUN-HANG: a run that opens the line is consumed
            // whole - no empty line is emitted, the paragraph starts
            // at the first word (the measured lead20/lead30 law; the
            // sonda3 single-space case included).
            if end == start {
                start = next;
                continue;
            }
            // The line that exhausts the range closes it.
            if end >= total {
                kind = close_kind;
            }
            lines.push(self.line(start, end, kind, overfull));
            start = next;
        }

        lines
    }

    /// The last soft hyphen behind the glyph `from` that fits the line which
    /// opens at `start`, its hyphen included (law L-SOFTHYPHEN, R-47).
    fn soft_division(
        &self,
        start: usize,
        from: usize,
        width_pt: f64,
    ) -> Option<(usize, HyphenMark)> {
        let fits = |&&(glyph, mark): &&(usize, HyphenMark)| {
            glyph > from.max(start)
                && self.width_between(start, glyph) + mark.advance_pt <= width_pt
        };
        self.soft_hyphens.iter().rfind(fits).copied()
    }

    /// The last place behind the glyph `from` where a word may be divided
    /// and its first part fits the line that opens at `start`, with the
    /// hyphen it takes (law L-HYPHENATE, R-47).
    fn word_division(
        &self,
        start: usize,
        from: usize,
        width_pt: f64,
        lines: &[Line],
    ) -> Option<(usize, HyphenMark)> {
        let divisions = self.divisions.as_ref()?;
        let rule = divisions.rule;
        if let Some(limit) = rule.limit {
            let divided = lines.iter().rev().take_while(|line| line.hyphen.is_some());
            if divided.count() >= limit as usize {
                return None;
            }
        }
        // The last word opened where the line overflows is the only one
        // that may be divided.
        let mut over = from.max(start);
        while over + 1 < self.glyphs.len() && self.width_between(start, over + 1) <= width_pt {
            over += 1;
        }
        let opened = divisions.words.partition_point(|&word| word <= over);
        let word = *divisions.words.get(opened.checked_sub(1)?)?;
        // Between two formats the zone counts from the division itself.
        let meets_zone = |glyph: usize| {
            self.portions.binary_search(&glyph).is_err()
                || width_pt - self.width_between(start, glyph) > rule.zone_pt
        };
        let behind = divisions
            .places
            .partition_point(|place| place.glyph <= from.max(start));
        divisions.places[behind..]
            .iter()
            .take_while(|place| place.word <= word)
            .filter(|place| {
                place.word == word
                    && meets_zone(place.glyph)
                    && self.width_between(start, place.glyph) + place.mark.advance_pt <= width_pt
                    && (place.stretch <= start
                        || width_pt - self.width_between(start, place.stretch) > rule.zone_pt)
            })
            .last()
            .map(|place| (place.glyph, place.mark))
    }

    /// Whether the glyph at `index` is an NBSP (U+00A0): the
    /// coverage rule of `is_space_glyph` over the NBSP's UTF-8
    /// bytes (L-NBSPGLUE; a combining mark fused into the cluster
    /// spans other bytes and is not an NBSP).
    fn is_nbsp_glyph(&self, index: usize) -> bool {
        let glyph = &self.glyphs[index];
        let bytes = &self.text.as_bytes()[glyph.byte_start..glyph.byte_end];
        glyph.byte_start < glyph.byte_end
            && bytes.len().is_multiple_of(2)
            && bytes.chunks(2).all(|pair| pair == [0xC2, 0xA0])
    }

    /// Whether the glyph at `index` is tail whitespace of either
    /// kind (L-NBSPGLUE): a plain space or an NBSP, not a check box.
    fn is_tail_whitespace(&self, index: usize) -> bool {
        !self.runs[self.glyphs[index].run].control
            && (self.is_space_glyph(index) || self.is_nbsp_glyph(index))
    }

    /// The paragraph-end NBSP glue tail (L-NBSPGLUE): the trailing
    /// whitespace suffix, segmented into maximal per-kind runs,
    /// TRIGGERS when it ends with a space run and carries an NBSP
    /// run before it (the alternation of maximal runs makes the run
    /// before the final space an NBSP run). A suffix that closes
    /// with NBSP and a single space run stay benign (the trailing face
    /// of SPACERUN-HANG is a separate deferred family). Without a word a
    /// space at the start takes no line of its own (`sonda507.py`).
    fn nbsp_glue_tail(&self) -> Option<GlueTail> {
        let total = self.glyphs.len();
        let mut word_end = total;
        while word_end > 0 && self.is_tail_whitespace(word_end - 1) {
            word_end -= 1;
        }
        if word_end == total {
            return None;
        }
        // Maximal per-kind runs of the tail, left to right.
        let mut runs: Vec<(bool, usize, usize)> = Vec::new();
        let mut index = word_end;
        while index < total {
            let nbsp = self.is_nbsp_glyph(index);
            let run_start = index;
            while index < total && self.is_nbsp_glyph(index) == nbsp {
                index += 1;
            }
            runs.push((nbsp, run_start, index));
        }
        let last = runs.last()?;
        if runs.len() < 2 || last.0 {
            // No NBSP before the final space run, or the tail closes
            // with NBSP: all inline.
            return None;
        }
        let sp_run = (last.1, last.2);
        let nbsp_run = (runs[runs.len() - 2].1, runs[runs.len() - 2].2);
        if word_end == 0 && runs.len() == 3 {
            Some(GlueTail {
                text_end: sp_run.0,
                structural: false,
                ghosts: vec![sp_run],
            })
        } else if runs.len() == 2 {
            // The NBSP run is the tail's FIRST run, glued to the last
            // word: the structural-break shape - the NBSP rides the
            // forced line, the final space run is the only ghost.
            Some(GlueTail {
                text_end: sp_run.0,
                structural: true,
                ghosts: vec![sp_run],
            })
        } else {
            // The NBSP run is preceded by more tail: everything
            // before it stays INLINE, it and the final space run
            // ghost on a line each - no break.
            Some(GlueTail {
                text_end: nbsp_run.0,
                structural: false,
                ghosts: vec![nbsp_run, sp_run],
            })
        }
    }

    /// The L-NBSPGLUE machine: the text portion breaks under the
    /// ordinary laws (minus the T30d end budget - the line before a
    /// ghost behaves as the paragraph's last line, the mw-just
    /// probe), the structural break of the two-run shape forces the
    /// chunk from the last opportunity onto its own line
    /// unconditionally, and the ghost runs render as real closing
    /// lines with their own run's metrics (R-02, probe2 B2) - the
    /// reference emits their glyphs at the pen with null ink.
    ///
    /// The `BreakOnly` regime (a JUSTIFIED paragraph, the
    /// re-diagnosis gates): the structural break still fires but the
    /// tail renders INLINE on the forced line - no ghost, the text
    /// portion runs to the paragraph's whole remainder (the mw-ust
    /// raw dump: 'fox.' + NBSP + SP on one line).
    fn break_glued(
        &self,
        start: usize,
        glue: &GlueTail,
        first_width_pt: f64,
        rest_width_pt: f64,
        compression: f64,
        regime: TailGlue,
    ) -> Vec<Line> {
        // BreakOnly keeps the whole tail inline: the text portion is
        // the full remainder, the ghost runs never open.
        let text_end = if regime == TailGlue::BreakOnly {
            self.glyphs.len()
        } else {
            glue.text_end
        };
        let mut lines = Vec::new();
        if start < text_end {
            let forced_next = if glue.structural {
                self.forced_break_next(start, text_end)
            } else {
                None
            };
            match forced_next {
                Some(next) => {
                    // The run ending at the forced break hangs (the
                    // SPACERUN-HANG retreat): the pre-break span
                    // excludes it, exactly like an ordinary space
                    // break. A run that opens the span is consumed
                    // whole (no empty line).
                    let mut hang_end = next;
                    while hang_end > start && self.is_space_glyph(hang_end - 1) {
                        hang_end -= 1;
                    }
                    if hang_end > start {
                        lines = self.break_span(
                            start,
                            hang_end,
                            first_width_pt,
                            rest_width_pt,
                            compression,
                            BreakKind::Space,
                            false,
                            false,
                        );
                    }
                    // The forced line: the last word with its glued
                    // NBSP run, closing like a last line.
                    lines.push(self.line(next, text_end, BreakKind::ParagraphEnd, false));
                }
                None => {
                    lines = self.break_span(
                        start,
                        text_end,
                        first_width_pt,
                        rest_width_pt,
                        compression,
                        BreakKind::ParagraphEnd,
                        false,
                        false,
                    );
                }
            }
        }
        // The ghost runs: real lines at the pen, null ink, the metrics
        // of their own run (R-02) - the paragraph's closing lines.
        // BreakOnly never reaches them (the text portion runs to the
        // whole remainder, the tail rides the forced line).
        if regime == TailGlue::Full {
            for &(ghost_start, ghost_end) in &glue.ghosts {
                let clamped = ghost_start.max(start);
                if clamped < ghost_end {
                    lines.push(self.line(clamped, ghost_end, BreakKind::ParagraphEnd, false));
                }
            }
        }
        lines
    }

    /// The glyph index the forced line of the two-run glue shape
    /// starts at: one past the RIGHTMOST break opportunity that
    /// lands strictly inside the text portion after `start`. The
    /// break is unconditional (E3: it fires with room to spare) and
    /// a no-op when the chunk already sits at a line start (the
    /// L4-103 portator - the construction below starts the line
    /// exactly there, so the natural and forced results coincide).
    fn forced_break_next(&self, start: usize, text_end: usize) -> Option<usize> {
        let start_byte = self.glyphs[start].byte_start;
        let text_end_byte = if text_end < self.glyphs.len() {
            self.glyphs[text_end].byte_start
        } else {
            self.text.len()
        };
        for opportunity in self.opportunities().iter().rev() {
            if opportunity.pos <= start_byte || opportunity.pos >= text_end_byte {
                continue;
            }
            let next = self.first_glyph_at_or_after(opportunity.pos);
            if next > start && next < text_end {
                return Some(next);
            }
        }
        None
    }

    /// Whether the glyph at `index` is a plain U+0020 space (the
    /// L-SPACERUN-HANG retreat; the NBSP and every other whitespace
    /// are not plain spaces and never hang). L1-007 errata: the
    /// classification reads the glyph's COVERING byte range - a
    /// non-empty range that is all U+0020, the same predicate as
    /// the T28t tracking fold in `shape.rs`. A combining mark fused
    /// into a space's cluster (rustybuzz cluster level 1) inherits
    /// the space's byte_start but its coverage spans the mark's
    /// bytes too: it is not a space and never hangs, so its ink
    /// survives the retreat (the reference closes the line after
    /// the mark and hangs only the spaces that follow it). The
    /// space of the merged cluster carries an empty range (the
    /// mark's glyph closes it) - unreachable in practice, the
    /// retreat always stops at the mark first.
    fn is_space_glyph(&self, index: usize) -> bool {
        let glyph = &self.glyphs[index];
        glyph.byte_start < glyph.byte_end
            && self.text.as_bytes()[glyph.byte_start..glyph.byte_end]
                .iter()
                .all(|&b| b == b' ')
    }

    /// The end of `[start, total)` without its trailing space glyphs
    /// (R-03 amendment): the spaces that close a line hang and never
    /// count in the fit check.
    fn text_end(&self, start: usize, total: usize) -> usize {
        let mut end = total;
        while end > start && self.is_space_glyph(end - 1) {
            end -= 1;
        }
        end
    }

    /// The natural advance of every space glyph in `[start, end)`
    /// (T28x-e): the raw material of the justified-compression
    /// budget. A space glyph is one whose character is U+0020.
    fn space_advance_sum(&self, start: usize, end: usize) -> f64 {
        let mut sum = 0.0;
        for index in start..end {
            let glyph = &self.glyphs[index];
            if self.is_plain_space(index) {
                sum += self.runs[glyph.run]
                    .compression_space_pt
                    .unwrap_or(self.prefix[index + 1] - self.prefix[index]);
            }
        }
        sum
    }

    /// The spaces of `[start, end)`, each as wide as one of the text that
    /// closes the line at `close` (law L-LASTSPACE, R-03).
    fn counted_spaces_pt(&self, start: usize, end: usize, close: usize) -> f64 {
        let spaces = (start..end).filter(|&at| self.is_plain_space(at)).count();
        spaces as f64 * self.last_space_pt(start, close)
    }

    /// Whether the glyph is a U+0020.
    fn is_plain_space(&self, index: usize) -> bool {
        self.text
            .get(self.glyphs[index].byte_start..)
            .is_some_and(|text| text.starts_with(' '))
    }

    /// The width of a space in the run of the last letter of `[start, end)`.
    fn last_space_pt(&self, start: usize, end: usize) -> f64 {
        let last = self.text_end(start, end).saturating_sub(1).max(start);
        let run = &self.runs[self.glyphs[last].run];
        run.compression_space_pt
            .unwrap_or(run.space_pt + run.tracking_pt)
    }

    /// The justified-compression budget of a MID-PARAGRAPH space
    /// break (MODE-15, errata T28x-e, the verbale of
    /// `TMP\g3\mode15`, section 2.2): the piece `[start, carrier)`
    /// may exceed the thread by
    /// `compression x space_advance_sum`, or less when the squeezed
    /// space weighs more than the stretched one (L-SPACEWEIGH, R-03:
    /// [`K_JUSTIFY_SPACE_WEIGHT`]): the stretch is the filo minus the natural
    /// width of the piece WITHOUT its last word - the alternative
    /// line the wrap would produce, computable from the prefix sums
    /// (the previous space opportunity inside the line closes that
    /// alternative piece). A piece without an inner space carries no
    /// budget (its space sum is zero).
    // The budget reads the whole break context (the opportunity
    /// table, the line's bounds and the thread) straight from the
    // break loop - the same justification as the paginator's
    // per-line laws.
    #[allow(clippy::too_many_arguments)]
    fn space_budget(
        &self,
        opportunities: &[Opportunity],
        index: usize,
        start: usize,
        start_byte: usize,
        carrier: usize,
        width_pt: f64,
        compression: f64,
    ) -> f64 {
        if compression <= 0.0 {
            return 0.0;
        }
        let spaces = self.space_advance_sum(start, carrier);
        if spaces <= 0.0 {
            return 0.0;
        }
        // L-LASTSPACE: the line counts its spaces, all as wide as one of
        // the text that closes it.
        let counted = |end: usize| self.counted_spaces_pt(start, end, carrier);
        let spaces = counted(carrier);
        let mut budget = compression * spaces;
        for prev in opportunities[..index].iter().rev() {
            if prev.pos <= start_byte {
                // Everything further left belongs to closed lines.
                break;
            }
            if prev.punct || prev.structural {
                continue;
            }
            let at = self.first_glyph_at_or_after(prev.pos);
            if at == 0 {
                continue;
            }
            // L-HYPHENSQUEEZE: a hyphen stays on its line, and it is
            // an alternative only when its piece fits.
            let prev_carrier = if prev.hyphen { at } else { at - 1 };
            if prev_carrier <= start {
                continue;
            }
            let stretch = width_pt - self.text_width(start, prev_carrier);
            if prev.hyphen && stretch < 0.0 {
                continue;
            }
            // L-SPACEWEIGH: a last word in a portion of its own, or cut
            // by one, is not weighed.
            let alternative = counted(prev_carrier);
            let bound = self.portions.partition_point(|&at| at < prev_carrier);
            if alternative > 0.0 && self.portions.get(bound).is_some_and(|&at| at < carrier) {
                break;
            }
            // L-SPACEWEIGH: `natural / squeezed - 1` against the
            // weighed `stretched / natural - 1`, solved for the squeeze.
            let weighed = K_JUSTIFY_SPACE_WEIGHT * stretch.max(0.0);
            // One word alone has no space to stretch, and nothing squeezes.
            budget = if alternative > 0.0 {
                budget.min(spaces * weighed / (alternative + weighed))
            } else {
                0.0
            };
            break;
        }
        budget
    }

    /// R-03 par. 4.1 opportunities, ascending by position: every
    /// `unicode-linebreak` break strictly inside the text that follows
    /// a space or a hyphen. NBSP, dots and slashes never pass the
    /// filter; the end of the text is not a line break here (the
    /// paragraph end closes the last line).
    fn opportunities(&self) -> Vec<Opportunity> {
        let mut out = Vec::new();
        for (pos, _) in linebreaks(&self.text) {
            if pos >= self.text.len() {
                continue;
            }
            match self.text[..pos].chars().next_back() {
                Some(' ') => out.push(Opportunity {
                    pos,
                    glued: false,
                    hyphen: false,
                    punct: false,
                    structural: false,
                }),
                // L-HYPHENWORD: a hyphen opening a word stays with it.
                Some('-')
                    if self.text[..pos - 1]
                        .chars()
                        .next_back()
                        .is_none_or(char::is_whitespace)
                        && self.text[pos..].starts_with(char::is_alphabetic) => {}
                Some('-') => {
                    // G3 (lotto 19, law L-NOBREAKHYPHEN): the
                    // element's hyphen is glue - a flagged run never
                    // offers the division (probe S2: the reference
                    // moves the whole token where the literal
                    // hyphen divides). The owner lookup mirrors
                    // the break loop's (the glyph ending at the
                    // break position).
                    let carrier = self.first_glyph_at_or_after(pos);
                    if carrier == 0 {
                        // No glyph ends at the break position: not a
                        // division we can attribute (defensive - the
                        // classifier guarantees a carrier).
                        continue;
                    }
                    let owner = self.glyphs[carrier - 1].run;
                    if self.runs[owner].no_break_hyphen {
                        continue;
                    }
                    out.push(Opportunity {
                        pos,
                        glued: false,
                        hyphen: true,
                        punct: false,
                        // L-HYPHEN-CELL: the letter-following hyphen
                        // of a numeric token ('17/23-xi…') skips the
                        // threshold too.
                        structural: self.numeric_context_before(pos),
                    })
                }
                // L-EN-DASH (G3 lotto 26): the EN DASH U+2013 is class
                // BA, not HY - UAX#14 offers the post-dash position in
                // every context (no LB25 `HY × NU` glue covers it), and
                // the reference takes it structurally: ungated at any
                // slack (probe3b divides 'a–mmm…' at ~473 pt of slack),
                // no numeric context needed ('ab–cd', 'aaa–01' divide
                // where the ASCII twins glue or gate), token-opening
                // included ('zzz –' | '01…' beats the space break).
                // The BEFORE position comes from the direct scan below
                // (L-DASHBEFORE).
                // The element's flagged hyphen never renders U+2013
                // (L-NOBREAKHYPHEN emits U+002D), so no guard mirrors
                // the ASCII branch here.
                Some('\u{2013}') => out.push(Opportunity {
                    pos,
                    glued: false,
                    hyphen: true,
                    punct: false,
                    structural: true,
                }),
                // L-USPACE (R-03): the breaking Unicode spaces; unlike
                // U+0020 they take their width on the line.
                Some(
                    '\u{1680}'
                    | '\u{2000}'..='\u{2006}'
                    | '\u{2008}'..='\u{200b}'
                    | '\u{205f}'
                    | '\u{3000}',
                ) => out.push(Opportunity {
                    pos,
                    glued: false,
                    hyphen: true,
                    punct: false,
                    structural: true,
                }),
                // L-HYPHEN2010 (G3 lotto 27, the handed-over
                // measurement `TMP\g3\hdranchor-bis\REPORT.md`
                // par. 1.1, probe `probe2010.txt`): the HYPHEN
                // U+2010 inverts the ASCII law - the AFTER position
                // is class BA so the classifier offers it, but the
                // reference REFUSES it even when its piece would fit
                // (the probe's 6200 row: 'deep' + U+2010 ends at
                // 498.4 inside the 523.4 thread, the reference still
                // closes at 'deep'). The explicit arm pins the
                // refusal; the BEFORE position comes from the direct
                // scan below.
                Some('\u{2010}') => {}
                // L-EM-DASH (G3 lotto 28, the declared lacuna of the
                // L-EN-DASH twin): the EM DASH U+2014 is class B2 -
                // the AFTER position is offered in every context
                // (like the EN DASH twin) and the reference takes it
                // structurally: ungated at any slack (probe m6huge
                // divides 'a—mmm…' at ~466 pt), no numeric context
                // needed, token-opening included ('zzz —' | '01…'
                // beats the space break). The needed-guard stands
                // (probe m7guard: '20—29 ' stays whole). The BEFORE
                // position comes from the fallthrough arm below.
                Some('\u{2014}') => out.push(Opportunity {
                    pos,
                    glued: false,
                    hyphen: true,
                    punct: false,
                    structural: true,
                }),
                // T31t (the 07725 garbage-box law): LibreOffice
                // breaks mid-token after the exclam/question mark,
                // the mark riding the line. N2-7a (errata of the
                // R-03 par. 4.1 S series): the SLASH offers the same
                // mid-token break - measured on the real document's
                // namespace table, the fixed-geometry matrix and the
                // two-column paper body, in both fonts (the old
                // "never" was a minimal-docx probe artifact; both
                // this engine and LibreOffice follow UAX#14 here,
                // which offers the break after SY).
                Some('!' | '?' | '/') if !self.text[pos..].starts_with(is_east_asian) => {
                    out.push(Opportunity {
                        pos,
                        glued: false,
                        hyphen: false,
                        punct: true,
                        structural: false,
                    })
                }
                // L-EM-DASH (G3 lotto 28, probes
                // `TMP\g3\emdash-impl\probe1/probe2`): the BEFORE
                // position - the half the EN DASH twin refuses. UAX#14
                // offers it directly (class B2 breaks both sides), and
                // the reference takes it when the after-piece does not
                // fit but the before-piece does: the line closes
                // BEFORE the dash, which rides the next line ALONE
                // (probe m4before: 'aaaa' | U+2014 | 'bbbb'; the
                // token-ending 'mmmm' | U+2014 + ' nnn', m11endspace)
                // and divides after itself there. The break is
                // structural with the needed-guard reading the WHOLE
                // word (probe m8bguard: 'aaaa—bb ' stays whole), the
                // L-EN-DASH mirror. The fallthrough arm only: a dash
                // whose left neighbour is a space (the space break at
                // the same byte position already governs, probe m1ctx
                // row 4 'zzz —' rides), an ASCII hyphen or another
                // dash of this family never duplicates those arms'
                // opportunities.
                _ if pos > 0 && self.text[pos..].starts_with('\u{2014}') => out.push(Opportunity {
                    pos,
                    glued: false,
                    hyphen: true,
                    punct: false,
                    structural: true,
                }),
                // L-CJKBREAK (R-03): two marks open no Chinese line, but
                // behind the sign of a Latin word (L-LATINCOLON).
                before
                    if before.is_some_and(is_east_asian)
                        && self.text[pos..].starts_with(['\u{fe30}', '\u{b7}'])
                        && !self.kana()
                        && (before.is_some_and(char::is_alphanumeric)
                            || !self.latin_before(pos)) => {}
                // L-CJKBREAK (R-03): Chinese and Japanese text breaks
                // between its characters, where the classifier keeps the
                // closing marks up and the opening ones down.
                before
                    if before.is_some_and(is_east_asian)
                        || self.text[pos..].starts_with(is_east_asian) =>
                {
                    out.push(Opportunity {
                        pos,
                        glued: false,
                        hyphen: true,
                        punct: false,
                        structural: true,
                    });
                }
                _ => {}
            }
        }
        // L-SPACEBREAK (R-03): the spaces UAX#14 glues to the next sign
        // (LB13, LB14) close a line too, when they overflow it.
        for (pos, character) in self.text.char_indices() {
            let joined = matches!(character, ' ' | '\u{2060}' | '\u{feff}');
            if !joined
                && self.text[..pos].ends_with(' ')
                && !out.iter().any(|opportunity| opportunity.pos == pos)
            {
                // A decimal mark opens a line freely.
                let mut next = self.text[pos..].chars();
                let decimal = matches!(next.next(), Some('.' | ',' | ':' | ';'))
                    && next.next().is_some_and(|digit| digit.is_ascii_digit());
                // L-QUOTESPACE (R-03): a space behind a quote opens too,
                // where UAX#14 (LB15) glues an opening mark to it.
                let quote = |c: char| "\"'”’»“«‘".contains(c);
                let quoted = self.text[..pos].trim_end_matches(' ').ends_with(quote)
                    && (is_opening(character) || character == '„');
                out.push(Opportunity {
                    pos,
                    glued: !decimal && !quoted,
                    hyphen: false,
                    punct: false,
                    structural: false,
                });
            }
        }
        // L-HYPHEN-CELL (law A, G3 lotto 20): UAX#14 LB25 glues every
        // `HY × NU` pair, but the reference divides after a hyphen
        // that follows a numeric context and precedes a digit
        // ('a1.1-01…', '23/-01…' - the L3-070 portator 'A1.1-01M').
        // The classifier never offers those positions, so the scan
        // synthesizes them; the flagged-run guard mirrors the branch
        // above (the element's own hyphen stays glue).
        let bytes = self.text.as_bytes();
        for (index, &byte) in bytes.iter().enumerate() {
            if byte != b'-' {
                continue;
            }
            let pos = index + 1;
            if pos >= bytes.len() || !bytes[pos].is_ascii_digit() {
                continue;
            }
            if !self.numeric_context_before(pos) {
                continue;
            }
            let carrier = self.first_glyph_at_or_after(pos);
            if carrier == 0 {
                continue;
            }
            let owner = self.glyphs[carrier - 1].run;
            if self.runs[owner].no_break_hyphen {
                continue;
            }
            out.push(Opportunity {
                pos,
                glued: false,
                hyphen: true,
                punct: false,
                structural: true,
            });
        }
        // L-HYPHEN2010 (G3 lotto 27, probe `probe2010.txt`): the
        // reference breaks BEFORE the U+2010 - the hyphen rides the
        // next line ('AAAAAAAAAA deep' | U+2010 + 'water...'), the
        // measured mirror of the ASCII hyphen's after-division.
        // UAX#14 LB21 (`x BA`) never offers the before-position, so
        // the scan synthesizes it (the L-HYPHEN-CELL pattern); the
        // break is structural with the needed-guard, the L-EN-DASH
        // mirror - the par. 4.3 threshold corner is unmeasured
        // (declared lacuna). A U+2010 that opens its token (preceded
        // by a space) never synthesizes: the space break at the same
        // byte position already governs and must keep its hang piece
        // (unmeasured corner, declared lacuna). The NON-BREAKING
        // HYPHEN U+2011 is class GL and never divides - nothing to
        // synthesize.
        // L-CJKBREAK: after an East Asian character a line may close
        // before an ellipsis, in Chinese before a percent sign too, on
        // the outer side of the curly quotes and between the two halves
        // of a dash, and a Latin word lets go of a full-width bracket;
        // the classifier offers none of them.
        // L-SIGNBRACKET (R-03): so do the ASCII signs that close nothing.
        let lets_go = |c: char| c.is_ascii_alphanumeric() || "~*%#$&+=@\\^_<>".contains(c);
        let mut before = None;
        for (index, character) in self.text.char_indices() {
            if (character == '\u{2026}' || (matches!(character, '%' | '\u{ff05}') && !self.kana()))
                && before.is_some_and(is_east_asian)
                || matches!(character, '\u{2018}' | '\u{201c}') && before.is_some_and(is_east_asian)
                || matches!(before, Some('\u{2019}' | '\u{201d}')) && is_ideograph(character)
                || matches!(character, '\u{ff08}' | '\u{300c}') && before.is_some_and(lets_go)
                || matches!(character, '\u{2014}' | '\u{2500}')
                    && before == Some(character)
                    && self.text[..index]
                        .trim_end_matches(character)
                        .ends_with(is_east_asian)
            {
                out.push(Opportunity {
                    pos: index,
                    glued: false,
                    hyphen: true,
                    punct: false,
                    structural: true,
                });
            }
            before = Some(character);
        }
        // L-SIGNBRACKET (R-03): a sign before or behind a number lets go of
        // an opening bracket, unless a number stands in it; the classifier
        // holds them all.
        let mut sign = false;
        for (index, character) in self.text.char_indices() {
            if sign && is_opening(character) {
                let inside = &self.text[index + 1..];
                let number = inside.strip_prefix(['.', ',']).unwrap_or(inside);
                if !number.starts_with(|c: char| c.is_ascii_digit()) {
                    out.push(Opportunity {
                        pos: index,
                        glued: false,
                        hyphen: true,
                        punct: false,
                        structural: true,
                    });
                }
            }
            sign = is_measure_sign(character);
        }
        // L-CLOSEBREAK (R-03): the breaks inside a word behind a closing
        // or a dividing sign.
        for (pos, character) in self.text.char_indices() {
            if self.closing_break(pos, character) && !out.iter().any(|at| at.pos == pos) {
                out.push(Opportunity {
                    pos,
                    glued: false,
                    hyphen: true,
                    punct: false,
                    structural: true,
                });
            }
        }
        for (index, character) in self.text.char_indices() {
            // L-DASHBEFORE: the en dash that does not fit opens the next
            // line the same way.
            if !matches!(character, '\u{2010}' | '\u{2013}')
                || index == 0
                || self.text[..index].ends_with(' ')
            {
                continue;
            }
            out.push(Opportunity {
                pos: index,
                glued: false,
                hyphen: true,
                punct: false,
                structural: true,
            });
        }
        // N2-7a: the `:`/`;` twins are ABROGATED - LibreOffice never
        // breaks mid-token after them (it prefers the emergency cut;
        // the golden audits show zero instances, and the 07725
        // `[tab:...]` tokens stay whole where the old law split
        // them). The T31t-bis direct scan is removed; UAX#14 offers
        // no break after the infix class before alphanumeric, which
        // matches the measured golden behaviour.
        out.sort_by_key(|o| o.pos);
        out
    }

    /// L-CLOSEBREAK: whether a line may end before `next`, at `pos`, for
    /// the sign that stands there.
    fn closing_break(&self, pos: usize, next: char) -> bool {
        let before = &self.text[..pos];
        let Some(last) = before.chars().next_back() else {
            return false;
        };
        match last {
            '|' | '\u{2026}' | '}'
                if next.is_alphanumeric()
                    || is_opening(next)
                    || matches!(next, '<' | '#' | '§' | '*' | '&' | '=' | '@' | '~') =>
            {
                true
            }
            '.' | ',' | ';' | ':' | ')' | ']' if is_opening(next) => true,
            '|' | '\u{2026}' => is_measure_sign(next),
            // A number, its own closing signs included, keeps the sign.
            '.' | ',' | ';' | ':' | ')' | ']' | '}' => {
                is_measure_sign(next)
                    && !before
                        .trim_end_matches(['.', ',', ';', ':', ')', ']', '}'])
                        .ends_with(|c: char| c.is_ascii_digit())
            }
            _ => is_measure_sign(last) && is_measure_sign(next),
        }
    }

    /// L-HYPHEN-CELL: whether the hyphen ending at `pos` is preceded
    /// by a contiguous numeric context - the maximal run of ASCII
    /// digits and numeric separators (`.` `/` `,` `;` `)`) ending at
    /// the hyphen, holding at least one digit. Measured separators
    /// (probe `TMP\g3\hyphcell-impl\probe3.py`): '.' '/' ',' ';' ')'
    /// continue the run, '(' does not, a letter anywhere in it breaks
    /// the context, and a bare separator run without a digit glues
    /// ('ab;-01…'). All set members are ASCII, so the byte walk is
    /// char-boundary safe; any non-ASCII byte stops it.
    fn numeric_context_before(&self, pos: usize) -> bool {
        let bytes = self.text.as_bytes();
        // `pos` sits one past the hyphen; walk strictly left of the
        // hyphen's own byte.
        let mut index = pos - 1;
        let mut digit = false;
        while index > 0 {
            let byte = bytes[index - 1];
            if byte.is_ascii_digit() {
                digit = true;
            } else if !matches!(byte, b'.' | b'/' | b',' | b';' | b')') {
                break;
            }
            index -= 1;
        }
        digit
    }

    /// L-HYPHEN-CELL: the glyph index where the word that starts at
    /// `pos` (one past a hyphen) ends - the next plain space or the
    /// end of the text, whichever comes first. The structural break's
    /// needed-guard reads it: the break fires only when the text from
    /// the line start to this point overflows the thread, so a
    /// paragraph whose only overflow is the trailing space keeps its
    /// token whole. Byte scan over non-space bytes only: a multi-byte
    /// character's bytes are never U+0020, so no boundary can be
    /// missed. Tabs never reach the shaper's text (the tab flow splits
    /// them upstream, T30e); a tab inside the scan is a declared
    /// lacuna.
    fn word_end_from(&self, pos: usize) -> usize {
        let bytes = self.text.as_bytes();
        let mut end = pos;
        while end < bytes.len() && bytes[end] != b' ' {
            end += 1;
        }
        self.first_glyph_at_or_after(end)
    }

    /// First glyph index whose text starts at or after `pos`.
    fn first_glyph_at_or_after(&self, pos: usize) -> usize {
        // C2 (G3, stability): the binary search relies on the
        // ascending byte order the LTR runs guarantee; the visual
        // order of an RTL run breaks it. The linear scan is well
        // defined whatever the order (the proper bidi mapping is
        // the C2 assembly law, a separate measure).
        if self.byte_monotonic {
            self.glyphs.partition_point(|glyph| glyph.byte_start < pos)
        } else {
            self.glyphs
                .iter()
                .position(|glyph| glyph.byte_start >= pos)
                .unwrap_or(self.glyphs.len())
        }
    }

    /// Builds the line `[start, end)`: text from the raw byte range
    /// (no normalization - the breaking space is excluded by
    /// construction, the NBSP is kept), width from the prefix sums,
    /// metrics as the max per metric over the runs present (R-02
    /// par. 4.2/4.4). T30c: a whitespace-only run rides the box -
    /// the max reads the runs with text; a line of exempt runs only
    /// falls back to them (never the negative-infinity seeds).
    /// L-SPACETAB-ROOM (G3, lotto 17, falsified 11 Dec 2026): the
    /// fallback is a KNOWN divergence from the golden master - a
    /// tab post of ONLY big spaces takes the spaces' own box here,
    /// while LibreOffice keeps the plain body box (probe matrix 7,
    /// `TMP\g3\spacetab\`: LO 13.5 pt vs MC 16.2 pt on a sz-44
    /// tab+space coda). Zero carriers in the whole park (census
    /// `census_fallback.py`, cert/laundered/G3 all 0) and the
    /// faithful fix needs the body font here, which the shaper
    /// does not know - declared lacuna, pinned by the guard test.
    /// The law itself (a big tab+space run raising the box) only
    /// fires in LibreOffice when the neighbouring runs sit inside
    /// `w:sdt` content controls (the wrapper blocks the blank
    /// merge) - see the verbale for the L-SDT-ROOM successor.
    /// MODE-15: `compressed` marks the overfull admission through
    /// the justified-compression budget.
    fn line(&self, start: usize, end: usize, kind: BreakKind, compressed: bool) -> Line {
        // C2 (G3, stability): the line's text is the COVERING
        // byte range of its glyphs - the glyph order is the
        // VISUAL order, and an RTL run's byte ranges descend
        // (a mixed line interleaves). For LTR lines the covering
        // range is exactly the old [first, last] pair (the byte
        // order is the array order).
        let first = self.glyphs[start..end]
            .iter()
            .map(|glyph| glyph.byte_start)
            .min()
            .expect("a line has at least one glyph");
        let last = self.glyphs[start..end]
            .iter()
            .map(|glyph| glyph.byte_end)
            .max()
            .expect("a line has at least one glyph");
        let mut ascent = f64::NEG_INFINITY;
        let mut descent = f64::NEG_INFINITY;
        let mut single = i32::MIN;
        let mut ambient = f64::NEG_INFINITY;
        let mut nominal_ascent = f64::NEG_INFINITY;
        let mut nominal_descent = f64::NEG_INFINITY;
        let mut contributed = false;
        let mut blank = 0;
        let text_end = self.text_end(start, end);
        for (index, glyph) in self.glyphs[start..end].iter().enumerate() {
            let info = &self.runs[glyph.run];
            if info.metrics_exempt {
                // L-BLANKLEAD: not the blanks that close the line.
                if start + index < text_end {
                    blank = blank.max(info.single_tw);
                }
                continue;
            }
            contributed = true;
            if info.box_nominal {
                nominal_ascent = nominal_ascent.max(info.ascent_pt);
                nominal_descent = nominal_descent.max(info.descent_pt);
            } else {
                ascent = ascent.max(info.ascent_pt);
                descent = descent.max(info.descent_pt);
            }
            single = single.max(info.single_tw);
            ambient = ambient.max(info.ambient_ascent_pt);
        }
        if !contributed {
            for glyph in &self.glyphs[start..end] {
                let info = &self.runs[glyph.run];
                ascent = ascent.max(info.ascent_pt);
                descent = descent.max(info.descent_pt);
                single = single.max(info.single_tw);
                ambient = ambient.max(info.ambient_ascent_pt);
            }
        }
        // L-MIXBOX (R-02): the highest ascent over the lowest descent.
        if ascent.is_finite() {
            single = single.max(((ascent + descent) * 20.0).round() as i32);
        }
        if !ascent.is_finite() {
            ascent = nominal_ascent;
            descent = nominal_descent;
        }
        let text_end = self.text_end(start, end);
        Line {
            glyph_start: start,
            glyph_end: end,
            text: self.text[first..last].to_string(),
            width_pt: self.width_between(start, end),
            // L-SLANTPLACE (R-05): the placement reads the room too.
            // L-SPACINGEND (R-03): the spacing behind the last letter leaves,
            // and a negative one is given back.
            centre_pt: self.width_between(start, text_end)
                - (start..text_end)
                    .last()
                    .map_or(0.0, |last| self.runs[self.glyphs[last].run].tracking_pt)
                + self.italic_room_pt(start, text_end),
            break_kind: kind,
            compressed,
            hyphen: None,
            metrics: LineMetrics {
                ascent_pt: ascent,
                ambient_ascent_pt: if ambient.is_finite() { ambient } else { ascent },
                descent_pt: descent,
                single_tw: single,
                blank_single_tw: blank,
            },
        }
    }
}

/// Whether LibreOffice opens an automatic space between the two
/// characters: an ideograph or a kana beside a letter or a digit of
/// another script (law L-SCRIPTGAP, R-03).
pub(crate) fn takes_script_gap(left: char, right: char) -> bool {
    let east = |c: char| {
        is_ideograph(c)
            || matches!(
                c,
                '\u{3005}' | '\u{3007}' | '\u{30fc}' | '\u{20000}'..='\u{3ffff}'
            )
    };
    // Raised, enclosed and Roman numbers are signs (`sonda670.py`).
    let sign = |c: char| {
        matches!(
            c,
            '\u{b2}' | '\u{b3}' | '\u{b9}' | '\u{2070}' | '\u{2074}'..='\u{2079}' | '\u{2080}'..='\u{2089}' | '\u{2150}'..='\u{2188}' | '\u{2460}'..='\u{24ff}' | '\u{2776}'..='\u{2793}'
        )
    };
    let other = |c: char| c.is_alphanumeric() && !sign(c) && !is_justified_east_asian(c);
    east(left) && other(right) || other(left) && east(right)
}

/// Whether a justified line widens after `character` like after a space:
/// Chinese, Japanese and Korean text (law L-EASTJUSTIFY, R-03).
pub fn is_justified_east_asian(character: char) -> bool {
    is_east_asian(character)
        || matches!(character, '\u{1100}'..='\u{11ff}' | '\u{3131}'..='\u{318e}' | '\u{ac00}'..='\u{d7a3}')
}

/// Whether `character` is an ideograph or a kana: it may open a line.
fn is_ideograph(character: char) -> bool {
    matches!(character, '\u{3041}'..='\u{3096}' | '\u{30a1}'..='\u{30fa}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
}

/// Whether `character` belongs to Chinese or Japanese text: ideographs,
/// kana, their punctuation and the full-width forms. Korean breaks at
/// its spaces.
fn is_east_asian(character: char) -> bool {
    matches!(
        character,
        '\u{2e80}'..='\u{2fdf}'
            | '\u{3001}'..='\u{312f}'
            | '\u{3190}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}'
            | '\u{fe30}'..='\u{fe4f}'
            | '\u{ff00}'..='\u{ff9f}'
            | '\u{ffe0}'..='\u{ffe6}'
            | '\u{20000}'..='\u{3ffff}'
    )
}
