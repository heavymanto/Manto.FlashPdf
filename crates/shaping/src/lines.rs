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
//! rightmost eligible one, the hyphen-division threshold, the
//! emergency cut. The base classifier is `unicode-linebreak`
//! (ADR-0006), filtered down to what the golden does: only after a
//! space or a hyphen, never after NBSP, dot or slash.

use unicode_linebreak::linebreaks;

use crate::types::{
    BreakKind, K_HYPHEN_DIVISION, K_JUSTIFY_ELLIPSIS_CLIFF, K_JUSTIFY_MID_STRETCH, Line,
    LineMetrics, ShapedText,
};

/// A break opportunity of R-03 par. 4.1, already filtered: strictly
/// inside the text, after a space or after a hyphen (T31t: or after
/// the exclam/question mark - LibreOffice's mid-token break).
struct Opportunity {
    /// Byte position: the break happens after the character ending
    /// here.
    pos: usize,
    /// `true`: after a hyphen (a division candidate, subject to the
    /// par. 4.3 threshold); `false`: after a space.
    hyphen: bool,
    /// T31t: after `!` or `?` - the mark rides the line, no
    /// threshold, `BreakKind::Punctuation`.
    punct: bool,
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
        self.break_range(0, first_width_pt, rest_width_pt, compression)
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
        self.break_range(start, width_pt, width_pt, compression)
    }

    /// The break loop over `[start, total)`: the first line of the
    /// RANGE breaks against `first_width_pt`, every following one
    /// against `rest_width_pt`.
    fn break_range(
        &self,
        start: usize,
        first_width_pt: f64,
        rest_width_pt: f64,
        compression: f64,
    ) -> Vec<Line> {
        let opportunities = self.opportunities();
        let total = self.glyphs.len();
        let mut lines = Vec::new();
        let mut start = start;

        while start < total {
            // The thread of the line being built: the first line
            // owns its own width, the rest share the thread.
            let width_pt = if lines.is_empty() {
                first_width_pt
            } else {
                rest_width_pt
            };
            // The whole remainder fits: the paragraph ends here.
            if self.prefix[total] - self.prefix[start] <= width_pt {
                lines.push(self.line(start, total, BreakKind::ParagraphEnd, false));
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
            // 0.25 exact) and the ellipsis cliff zeroes it (the
            // L1-001 dotted module wraps even at a 0.1 pt deficit).
            if compression > 0.0
                && !self.ellipsis_cliff(start, total)
                && self.prefix[total] - self.prefix[start]
                    <= width_pt + compression * self.space_advance_sum(start, total)
            {
                lines.push(self.line(start, total, BreakKind::ParagraphEndCompressed, true));
                break;
            }

            // R-03 par. 4.2: the rightmost eligible opportunity whose
            // piece fits; retreat left when it does not.
            let start_byte = self.glyphs[start].byte_start;
            // N2-7a (the last-resort law): whether any SPACE
            // opportunity of this line fits (the compression budget
            // included, as the space branch reads it) - a punctuation
            // division never competes with a fitting space.
            let mut space_fits = false;
            for (index, space) in opportunities.iter().enumerate() {
                if space.pos <= start_byte || space.hyphen || space.punct {
                    continue;
                }
                // C2 (G3, stability): the linear finder of a
                // non-monotonic (RTL) order can return an index
                // whose carrier belongs to a closed piece - or
                // nothing at all. Guard both before the subtract.
                let at = self.first_glyph_at_or_after(space.pos);
                if at == 0 {
                    continue;
                }
                let carrier = at - 1;
                if carrier < start {
                    continue;
                }
                // L-SPACERUN-HANG: the same retreat as the choice
                // below - the run ending at the opportunity hangs,
                // so a consumable run always counts as a fitting
                // space (a punctuation division never competes
                // with it).
                let mut hang_end = carrier;
                while hang_end > start && self.is_space_glyph(hang_end - 1) {
                    hang_end -= 1;
                }
                let piece = self.prefix[hang_end] - self.prefix[start];
                let budget = self.space_budget(
                    &opportunities,
                    index,
                    start,
                    start_byte,
                    hang_end,
                    width_pt,
                    compression,
                );
                if piece <= width_pt + budget {
                    space_fits = true;
                    break;
                }
            }
            // The chosen break: glyph range, next glyph, close kind
            // and whether the admission leaned on the budget (the
            // render's squeeze flag).
            let mut chosen: Option<(usize, usize, BreakKind, bool)> = None;
            for (index, opportunity) in opportunities.iter().enumerate().rev() {
                if opportunity.pos <= start_byte {
                    // Everything further left belongs to closed lines.
                    break;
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
                    let piece = self.prefix[carrier + 1] - self.prefix[start];
                    if piece > width_pt {
                        continue;
                    }
                    if self.hyphen_eligible(opportunity, width_pt - piece) {
                        chosen = Some((carrier + 1, carrier + 1, BreakKind::HyphenDivision, false));
                        break;
                    }
                } else if opportunity.punct {
                    // T31t: the mark rides the line - the hyphen's
                    // stay without the division threshold.
                    let piece = self.prefix[carrier + 1] - self.prefix[start];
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
                    // N2-7a (the last-resort law): a punctuation
                    // division never competes with a fitting SPACE
                    // break - LibreOffice uses the slash/bang marks
                    // only when the line holds the token alone (no
                    // space opportunity fits). The leg-06/08 legal
                    // paragraphs and the 07725 golden p1 pandoc block
                    // refuse the mark and move the whole token;
                    // the matrix cells, the E1 probes and the verbatim
                    // namespace rows (token alone) take it. Hyphen
                    // divisions are NOT last-resort (the T4 probe:
                    // `aaaaa-` divides with spaces around).
                    if space_fits {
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
                    let piece = self.prefix[hang_end] - self.prefix[start];
                    // T28x-e + MODE-15 (the errata): a justified
                    // piece may lean on the compression budget of
                    // its own spaces - the quarter cap, halved
                    // against the alternative stretch, zeroed past
                    // the ellipsis cliff.
                    let budget = self.space_budget(
                        &opportunities,
                        index,
                        start,
                        start_byte,
                        hang_end,
                        width_pt,
                        compression,
                    );
                    if piece > width_pt + budget {
                        continue;
                    }
                    let next = self.first_glyph_at_or_after(opportunity.pos);
                    chosen = Some((hang_end, next, BreakKind::Space, piece > width_pt));
                    break;
                }
            }

            // R-03 par. 4.4: no eligible opportunity - cut at the last
            // glyph that fits, one glyph minimum.
            let (end, next, mut kind, overfull) = match chosen {
                Some(found) => found,
                None => {
                    let mut end = start + 1;
                    while end < total && self.prefix[end + 1] - self.prefix[start] <= width_pt {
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
            // The line that exhausts the paragraph closes it.
            if end >= total {
                kind = BreakKind::ParagraphEnd;
            }
            lines.push(self.line(start, end, kind, overfull));
            start = next;
        }

        lines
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

    /// The natural advance of every space glyph in `[start, end)`
    /// (T28x-e): the raw material of the justified-compression
    /// budget. A space glyph is one whose character is U+0020.
    fn space_advance_sum(&self, start: usize, end: usize) -> f64 {
        let mut sum = 0.0;
        for index in start..end {
            let glyph = &self.glyphs[index];
            if self.text.is_char_boundary(glyph.byte_start)
                && self.text[glyph.byte_start..].starts_with(' ')
            {
                sum += self.prefix[index + 1] - self.prefix[index];
            }
        }
        sum
    }

    /// The justified-compression budget of a MID-PARAGRAPH space
    /// break (MODE-15, errata T28x-e, the verbale of
    /// `TMP\g3\mode15`, section 2.2): the piece `[start, carrier)`
    /// may exceed the thread by
    /// `min(compression x space_advance_sum, K_JUSTIFY_MID_STRETCH x
    /// stretch)` where the stretch is the filo minus the natural
    /// width of the piece WITHOUT its last word - the alternative
    /// line the wrap would produce, computable from the prefix sums
    /// (the previous space opportunity inside the line closes that
    /// alternative piece). The ellipsis cliff zeroes the budget
    /// (section 2.3). A piece without an inner space carries no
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
        if self.ellipsis_cliff(start, carrier) {
            return 0.0;
        }
        let mut budget = compression * spaces;
        for prev in opportunities[..index].iter().rev() {
            if prev.pos <= start_byte {
                // Everything further left belongs to closed lines.
                break;
            }
            if prev.hyphen || prev.punct {
                continue;
            }
            let at = self.first_glyph_at_or_after(prev.pos);
            if at == 0 {
                continue;
            }
            let prev_carrier = at - 1;
            if prev_carrier <= start {
                continue;
            }
            let stretch = width_pt - (self.prefix[prev_carrier] - self.prefix[start]);
            budget = budget.min(K_JUSTIFY_MID_STRETCH * stretch);
            break;
        }
        budget
    }

    /// The ellipsis cliff (MODE-15, errata T28x-e, verbale
    /// `TMP\g3\mode15\verbale.md` section 2.3): `true` when the
    /// `...` advance of `[start, end)` dominates the piece's spaces
    /// past [`K_JUSTIFY_ELLIPSIS_CLIFF`] - LibreOffice compresses
    /// no space of such a piece (the dotted module of L1-001 wraps
    /// even at a 0.1 pt deficit, while the same shape one dot
    /// lighter compresses). A piece without spaces never cliffs
    /// (its budget is zero anyway).
    fn ellipsis_cliff(&self, start: usize, end: usize) -> bool {
        let spaces = self.space_advance_sum(start, end);
        if spaces <= 0.0 {
            return false;
        }
        let mut ellipsis = 0.0;
        for index in start..end {
            let glyph = &self.glyphs[index];
            if self.text.is_char_boundary(glyph.byte_start)
                && self.text[glyph.byte_start..].starts_with('\u{2026}')
            {
                ellipsis += self.prefix[index + 1] - self.prefix[index];
            }
        }
        ellipsis / spaces >= K_JUSTIFY_ELLIPSIS_CLIFF
    }

    /// The R-03 par. 4.3 threshold: a hyphen division whose piece fits
    /// is eligible iff `slack <= run + c`, where `run` is the maximal
    /// ASCII alphanumeric run that follows the hyphen and `c` scales
    /// with the body of the run owning the first character after it
    /// (I-05 Q6).
    fn hyphen_eligible(&self, opportunity: &Opportunity, slack: f64) -> bool {
        let first_after = self.first_glyph_at_or_after(opportunity.pos);
        // The letter run: maximal ASCII alphanumeric sequence after
        // the hyphen (R-03 par. 5.3: letters and digits ASCII).
        let mut letter_end = opportunity.pos;
        for character in self.text[opportunity.pos..].chars() {
            if character.is_ascii_alphanumeric() {
                letter_end += character.len_utf8();
            } else {
                break;
            }
        }
        let last_after = self.first_glyph_at_or_after(letter_end);
        let run_width = if first_after < last_after {
            self.prefix[last_after] - self.prefix[first_after]
        } else {
            0.0
        };
        // The owner of c: the run of the glyph covering the first
        // character after the hyphen.
        let owner = self.glyphs[self.first_glyph_strictly_after(opportunity.pos) - 1].run;
        let c = K_HYPHEN_DIVISION * self.runs[owner].size_pt;
        slack <= run_width + c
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
                    hyphen: false,
                    punct: false,
                }),
                Some('-') => out.push(Opportunity {
                    pos,
                    hyphen: true,
                    punct: false,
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
                Some('!') | Some('?') | Some('/') => out.push(Opportunity {
                    pos,
                    hyphen: false,
                    punct: true,
                }),
                _ => {}
            }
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

    /// First glyph index whose text starts strictly after `pos`
    /// (i.e. one past the glyph covering `pos`).
    fn first_glyph_strictly_after(&self, pos: usize) -> usize {
        if self.byte_monotonic {
            self.glyphs.partition_point(|glyph| glyph.byte_start <= pos)
        } else {
            self.glyphs
                .iter()
                .position(|glyph| glyph.byte_start > pos)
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
        let mut contributed = false;
        for glyph in &self.glyphs[start..end] {
            let info = &self.runs[glyph.run];
            if info.metrics_exempt {
                continue;
            }
            contributed = true;
            ascent = ascent.max(info.ascent_pt);
            descent = descent.max(info.descent_pt);
            single = single.max(info.single_tw);
        }
        if !contributed {
            for glyph in &self.glyphs[start..end] {
                let info = &self.runs[glyph.run];
                ascent = ascent.max(info.ascent_pt);
                descent = descent.max(info.descent_pt);
                single = single.max(info.single_tw);
            }
        }
        Line {
            glyph_start: start,
            glyph_end: end,
            text: self.text[first..last].to_string(),
            width_pt: self.prefix[end] - self.prefix[start],
            break_kind: kind,
            compressed,
            metrics: LineMetrics {
                ascent_pt: ascent,
                descent_pt: descent,
                single_tw: single,
            },
        }
    }
}
