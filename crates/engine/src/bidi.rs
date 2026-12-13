// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not,
// see <https://www.gnu.org/licenses/>.

//! The bidi line assembly (G3 series SCRIPT-COMPLESSI, law L-BIDI,
//! verbale `TMP\g3\wt-scriptcomp\verbale.md` §2.3a): the shaper
//! already returns an RTL run in VISUAL order (the C2 stability
//! law), so the within-run ink is correct - what the reference adds
//! is the LINE level. An RTL-BASE line (its first strong character
//! is RTL, the UAX#9 paragraph rules P2/P3 - the `w:bidi`
//! paragraphs of the RTL portatori) lays its blocks RIGHT-TO-LEFT:
//! the logically first block sits rightmost, the golden's
//! `pdftotext -bbox` shows the last logical word leftmost. A Latin
//! block of an RTL-base line keeps its internal LTR order and goes
//! LEFT of the Arabic; the parentheses of a Latin block between
//! RTL blocks MIRROR (the golden renders '(IAA)' as ') IAA (' in
//! visual order - the glyph ids of the paren pair swap).
//!
//! The law is a pure permutation of one composed line's glyphs
//! (with the index-keyed fields remapped through the same
//! permutation): every all-Latin line takes the fast path and the
//! line comes out untouched, so the certificate is immune by
//! construction (zero RTL characters, census
//! `TMP\g3\wt-scriptcomp-impl\census-immunity.txt`).

use crate::align::ComposedLine;

/// Whether `text` carries a strong RTL character (the Arabic,
/// Hebrew and Syriac families - the blocks that render
/// right-to-left; the other complex scripts like Devanagari and
/// Thai are LTR and never trigger the law).
fn is_rtl_text(text: &str) -> bool {
    text.chars().any(is_rtl_char)
}

/// Whether `character` is a strong RTL character.
fn is_rtl_char(character: char) -> bool {
    matches!(u32::from(character),
        // Hebrew.
        0x0590..=0x05FF
        // Arabic, Syriac, the Arabic supplements and extensions.
        | 0x0600..=0x08FF
        // The Arabic presentation forms.
        | 0xFB50..=0xFDFF
        | 0xFE70..=0xFEFF)
}

/// Whether `text` carries a strong LTR character (a Latin letter or
/// digit - the ASCII punctuation is neutral).
fn is_latin_text(text: &str) -> bool {
    text.chars().any(|character| {
        character.is_ascii_alphanumeric()
            || (!character.is_whitespace()
                && !is_rtl_char(character)
                && u32::from(character) < 0x0590
                && !character.is_ascii_punctuation())
    })
}

/// The mirror of a paired character (UAX#9 rule L4), `None` on
/// every unpaired one.
fn mirror_of(character: char) -> Option<char> {
    Some(match character {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        _ => return None,
    })
}

/// The strong class of one glyph, from its use text (`None` on the
/// neutral glyphs - the spaces and the zero-ink runs the collection
/// skipped).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strong {
    Rtl,
    Latin,
}

/// The reordered line plus the old-index -> new-index map (the
/// caller's reanchor set rides it).
pub struct Visual {
    pub line: ComposedLine,
    pub index: Vec<usize>,
}

/// The visual permutation of `line` (L-BIDI), `None` when the line
/// carries no RTL text (the fast path - every all-Latin line is
/// returned untouched).
///
/// The blocks are the RUN groups of the line - the walk's script
/// segments, each already homogeneous in script (the neutral
/// whitespace joined its segment at the split, the measured
/// `lo-ctl3` rule). A block's class comes from its use texts; the
/// neutral blocks (the mirrors, the lone spaces) attach to the
/// preceding class, the leading ones to the first strong. The
/// consecutive blocks of one class merge into a SPAN; the base is
/// the first strong span's class (UAX#9 P2/P3). The visual order:
/// the RTL span's blocks read RIGHT-TO-LEFT with each block's
/// GLYPHS REVERSED (the shaper normalized them to logical order
/// for the break machinery - the placement reads the visual order
/// the emission walks left-to-right), the Latin spans read
/// left-to-right, and an RTL base reverses the span order itself.
/// The paren pairs of a Latin block an RTL block borders swap
/// their glyph ids (the golden's ') IAA (' rendering of '(IAA)').
pub fn visual(line: &ComposedLine) -> Option<Visual> {
    if !line.uses.iter().any(|used| is_rtl_text(&used.text)) {
        return None;
    }
    // The run blocks: the maximal groups of consecutive glyphs of
    // the same run.
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    for (index, glyph) in line.glyphs.iter().enumerate() {
        match blocks.last_mut() {
            Some((_, end)) if line.glyphs[*end - 1].run == glyph.run => *end = index + 1,
            _ => blocks.push((index, index + 1)),
        }
    }
    let use_text = |index: usize| -> &str {
        line.uses
            .iter()
            .find(|used| used.index == index)
            .map(|used| used.text.as_str())
            .unwrap_or("")
    };
    // A block's class: RTL wins (one Arabic glyph decides), the
    // Latin strong characters otherwise, neutral when neither.
    let classes: Vec<Option<Strong>> = blocks
        .iter()
        .map(|(start, end)| {
            let mut class = None;
            for index in *start..*end {
                let text = use_text(index);
                if is_rtl_text(text) {
                    return Some(Strong::Rtl);
                }
                if class.is_none() && is_latin_text(text) {
                    class = Some(Strong::Latin);
                }
            }
            class
        })
        .collect();
    // The neutral blocks attach to the preceding class, the leading
    // ones to the first strong class.
    let first_strong = classes.iter().flatten().copied().next();
    let mut resolved: Vec<Strong> = Vec::with_capacity(classes.len());
    let mut pending = first_strong.unwrap_or(Strong::Latin);
    for class in &classes {
        match class {
            Some(strong) => {
                pending = *strong;
                resolved.push(*strong);
            }
            None => resolved.push(pending),
        }
    }
    // The class spans: the consecutive blocks of one class merge.
    let mut spans: Vec<(usize, usize, Strong)> = Vec::new();
    for (index, class) in resolved.iter().enumerate() {
        match spans.last_mut() {
            Some((_, end, span_class)) if *span_class == *class => *end = index + 1,
            _ => spans.push((index, index + 1, *class)),
        }
    }
    // The base: the first block's resolved class (P2/P3 - the
    // leading neutrals took the first strong class).
    let base = resolved.first().copied()?;
    // The visual order: per span, the RTL spans' blocks reversed
    // (each block keeps its glyphs); the span order itself reverses
    // on an RTL base.
    let mut order: Vec<usize> = Vec::with_capacity(blocks.len());
    let span_orders: Vec<Vec<usize>> = spans
        .iter()
        .map(|(start, end, class)| {
            if *class == Strong::Rtl {
                (*start..*end).rev().collect()
            } else {
                (*start..*end).collect()
            }
        })
        .collect();
    if base == Strong::Rtl {
        for span in span_orders.iter().rev() {
            order.extend(span.iter().copied());
        }
    } else {
        for span in &span_orders {
            order.extend(span.iter().copied());
        }
    }
    // The permutation: the blocks in the visual order, the RTL
    // blocks' GLYPHS reversed too - the shaper normalized them to
    // logical order for the break machinery, the placement reads
    // the visual order (the emission walks left-to-right). The
    // Latin blocks keep everything.
    let mut index: Vec<usize> = Vec::with_capacity(line.glyphs.len());
    for block in &order {
        let (start, end) = blocks[*block];
        if resolved[*block] == Strong::Rtl {
            index.extend((start..end).rev());
        } else {
            index.extend(start..end);
        }
    }
    // The inverse map, for the caller's reanchor indices.
    let mut position: Vec<usize> = vec![0; index.len()];
    for (new, old) in index.iter().enumerate() {
        position[*old] = new;
    }
    let mut visual = line.clone();
    visual.glyphs = index.iter().map(|old| line.glyphs[*old].clone()).collect();
    for anchor in &mut visual.anchors {
        anchor.glyph_index = position[anchor.glyph_index.min(position.len() - 1)];
    }
    for span in &mut visual.actual {
        // A span of a REVERSED block maps to the inverted range:
        // the group's glyphs keep their set, the range normalizes
        // to [min, max+1).
        let new_start = position[span.start.min(position.len() - 1)];
        let new_last = position[(span.end - 1).min(position.len() - 1)];
        span.start = new_start.min(new_last);
        span.end = new_start.max(new_last) + 1;
    }
    for used in &mut visual.uses {
        used.index = position[used.index.min(position.len() - 1)];
    }
    for mark in &mut visual.checkboxes {
        mark.glyph_index = position[mark.glyph_index.min(position.len() - 1)];
    }
    for zone in &mut visual.math {
        if let Some(graft) = &mut zone.graft {
            graft.after = position[graft.after.min(position.len() - 1)];
        }
    }
    // The paren mirroring: the pairs of a Latin block that an RTL
    // block borders in the visual sequence swap their glyph ids -
    // the golden's ') IAA (' rendering of '(IAA)'. The ids swap IN
    // PLACE (the '(' glyph draws ')' and vice versa); the
    // ToUnicode notes (first-write per gid, taken at collection
    // time) keep their own text. The pairs match positionally in
    // the visual order - nested pairs are a declared lacuna, zero
    // instances in the portatori.
    if base == Strong::Rtl {
        let mirrorable = |text: &str| text.chars().next().and_then(mirror_of).is_some();
        let parens: std::collections::HashSet<usize> = visual
            .uses
            .iter()
            .filter(|used| mirrorable(&used.text))
            .map(|used| used.index)
            .collect();
        for window in order.windows(2) {
            for (here, there) in [(window[0], window[1]), (window[1], window[0])] {
                let (latin_start, latin_end) = blocks[here];
                if resolved[here] != Strong::Latin || resolved[there] != Strong::Rtl {
                    continue;
                }
                // The block's range in the NEW sequence (the
                // permutation keeps blocks contiguous).
                let new_start = position[latin_start];
                let new_end = position[latin_end - 1] + 1;
                let pairs: Vec<usize> = (new_start..new_end)
                    .filter(|index| parens.contains(index))
                    .collect();
                for pair in pairs.chunks(2) {
                    if pair.len() == 2 {
                        let left_id = visual.glyphs[pair[0]].id;
                        let right_id = visual.glyphs[pair[1]].id;
                        visual.glyphs[pair[0]].id = right_id;
                        visual.glyphs[pair[1]].id = left_id;
                    }
                }
            }
        }
    }
    Some(Visual {
        line: visual,
        index: position,
    })
}
