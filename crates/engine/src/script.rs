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

//! The script itemization of one run's text (G3 series
//! SCRIPT-COMPLESSI, laws L-SIZCS + L-SCRIPTSLOT, verbale
//! `TMP\g3\wt-scriptcomp\verbale.md` §3 + the implementation probes
//! `lo-ctl`/`lo-ctl3`): a run splits into maximal same-class
//! segments, each shaping with its own slot of the run properties -
//! the CTL segment at `w:szCs`/`w:bCs`/`w:iCs` and the `w:cs` font
//! slot, the CJK segment at the `w:eastAsia` slot, everything else
//! at the plain properties and the ascii slot.
//!
//! The class law (the `lo-ctl3` per-glyph probe, 'شكوى (IAA)
//! اختبار' at sz=36/szCs=28: the Arabic and its spaces at 14 pt,
//! '(IAA) ' at 18 pt): the characters of a CTL Unicode block are
//! Ctl, the characters of a CJK block are EastAsia, the WHITESPACE
//! is neutral and attaches to the preceding strong segment (the
//! leading neutrals take the first strong class), and every other
//! character - Latin letters, digits, ASCII punctuation - is Latin
//! (strong). `w:hint="eastAsia"` forces the whitespace onto the
//! EastAsia class (the `lo-ctl3` case 08: the two spaces of a Latin
//! text render from the eastAsia face).

use docx_model::FontHint;

/// The default CTL family (L-SCRIPTSLOT, the `lo-ctl2` chain and the
/// L5-179 title): with no cs slot resolving anywhere, the reference
/// renders the CTL text from Arial Unicode MS - its default
/// complex-script face on this bench - never from the ascii face.
pub const CTL_DEFAULT_FAMILY: &str = "Arial Unicode MS";

/// The coverage-fallback ladder of the CTL segments
/// (L-SCRIPTSLOT): when the resolved face cannot map the segment's
/// characters (the bench's Arial Italic carries no Arabic), the
/// segment retries these families in order - the measured reference
/// behaviour of L5-174 (`w:iCs` runs render from Tahoma) with the
/// two families the other goldens show (SegoeUI-Bold on L5-180,
/// ArialUnicodeMS on L5-176/L5-179). The ladder is CTL-only: a
/// Latin or CJK segment keeps its resolved face whatever it maps.
pub const CTL_FALLBACK_LADDER: [&str; 7] = [
    "Tahoma",
    "Segoe UI",
    CTL_DEFAULT_FAMILY,
    // L-GLYPHFALL (R-38): the scripts the first three do not cover.
    "Nirmala UI",
    "Leelawadee UI",
    "Myanmar Text",
    "Ebrima",
];

/// The family that stands in for a missing `family` of the eastAsia slot
/// (law L-EASTASIASUB, R-10), whatever the language of the text.
pub fn east_asian_substitute(family: &str) -> &'static str {
    match family.trim_start_matches('@') {
        "黑体" | "SimHei" => "SimSun",
        "楷体" | "FangSong" | "MingLiU" | "PMingLiU" | "新細明體" | "MS Mincho" | "ＭＳ 明朝"
        | "MS PMincho" | "Batang" | "BatangChe" | "Gungsuh" | "GungsuhChe" | "바탕" | "" => {
            "Arial Unicode MS"
        }
        "Meiryo" => "MS Gothic",
        "Gulim" | "GulimChe" | "Dotum" | "DotumChe" | "돋움" => "Malgun Gothic",
        _ => "MS UI Gothic",
    }
}

/// Whether the eastAsia slot replaces `family` whatever the machine
/// holds: the empty name of a theme, and the Korean name LibreOffice
/// never finds (L-EATHEME, R-10).
pub fn always_substituted(family: &str) -> bool {
    matches!(family, "" | "맑은 고딕")
}

/// Whether the store holds nothing for the family it resolved. A name in
/// Asian script reads a family of its own in Latin text (L-ASIANLATIN,
/// R-10), which does not make it present for the other slots.
pub fn is_missing(resolved: &fonts::ResolvedFamily) -> bool {
    let latin_only = resolved.substituted.as_ref().is_some_and(|hit| {
        let asian = hit.original.chars().any(|letter| letter >= '\u{2E80}');
        let stand_ins = [
            "Arial Unicode MS",
            "Malgun Gothic",
            "MS Gothic",
            "MS UI Gothic",
            "SimSun",
        ];
        asian && hit.original != "宋体" && stand_ins.contains(&hit.replacement.as_str())
    });
    latin_only || resolved.class.is_some() || resolved.origin == fonts::FontOrigin::LastResort
}

/// Whether the font declares a code page of East Asia, bits 17-21 of the
/// `ulCodePageRange1` of its `OS/2` table (law L-CJKLINE, R-02).
pub(crate) fn declares_east_asian(face: &fonts::FontFace) -> bool {
    code_pages(&face.bytes, face.face_index).is_some_and(|ranges| ranges >> 17 & 0b1_1111 != 0)
}

/// The `ulCodePageRange1` of a face, when its `OS/2` table has one.
fn code_pages(bytes: &[u8], face_index: u32) -> Option<u32> {
    let short = |at: usize| {
        let raw = bytes.get(at..at.checked_add(2)?)?;
        Some(u16::from_be_bytes(raw.try_into().ok()?))
    };
    let long = |at: usize| {
        let raw = bytes.get(at..at.checked_add(4)?)?;
        Some(u32::from_be_bytes(raw.try_into().ok()?))
    };
    let start = if bytes.starts_with(b"ttcf") {
        long(
            usize::try_from(face_index)
                .ok()?
                .checked_mul(4)?
                .checked_add(12)?,
        )? as usize
    } else {
        0
    };
    let tables = usize::from(short(start.checked_add(4)?)?);
    let entry = (0..tables)
        .map(|table| start + 12 + table * 16)
        .find(|&at| bytes.get(at..at + 4) == Some(b"OS/2"))?;
    let table = long(entry + 8)? as usize;
    // Version 0 ends before the code pages.
    if short(table)? == 0 {
        return None;
    }
    long(table.checked_add(78)?)
}

/// Whether `face` maps every non-whitespace character of `text`
/// through its cmap (the coverage test of the ladder).
pub fn covered(face: &fonts::FontFace, text: &str) -> bool {
    text.chars()
        .filter(|character| !character.is_whitespace())
        .all(|character| face.glyph_ink(character).is_some())
}

/// Where a character the run's font lacks comes from, in order (laws
/// L-SYMFALL and L-GLYPHFALL, R-38).
pub const SYMBOL_FALLBACK_LADDER: [&str; 15] = [
    "Segoe UI",
    "OpenSymbol",
    "Microsoft YaHei",
    "Lucida Sans Unicode",
    "Yu Gothic UI",
    "Javanese Text",
    "MS Gothic",
    "Segoe UI Emoji",
    "Segoe UI Symbol",
    "Malgun Gothic Semilight",
    "Malgun Gothic",
    "Ebrima",
    "Leelawadee UI",
    "Myanmar Text",
    "Nirmala UI",
];

/// Whether `face` draws `character`, a symbol font's private page
/// (U+F000-U+F0FF for U+0000-U+00FF) included.
pub fn carries(face: &fonts::FontFace, character: char) -> bool {
    let has = |character: char| face.glyph_ink(character).is_some();
    let code = u32::from(character);
    has(character)
        // A symbol cmap (Wingdings) answers no Unicode lookup at all, not
        // even the blank: only the shaper reads its private page.
        || (code <= 0xFF && (!has(' ') || char::from_u32(0xF000 + code).is_some_and(has)))
}

/// Whether `character` may come from another font: it has ink of its own
/// and no private meaning.
pub fn is_borrowable(character: char) -> bool {
    !character.is_whitespace()
        && !character.is_control()
        && !matches!(u32::from(character),
            0x00AD
            // The joiners, the direction marks and the invisible operators.
            | 0x200B..=0x200F
            | 0x2028..=0x202E
            | 0x2060..=0x206F
            // The variation selectors and the byte order mark.
            | 0xFE00..=0xFE0F
            | 0xFEFF
            // The private use areas.
            | 0xE000..=0xF8FF
            | 0xE0000..)
}

/// The script class of one segment (the slot it resolves through).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptClass {
    /// Arabic, Hebrew, Thai, Devanagari...: the complex scripts -
    /// `w:szCs`/`w:bCs`/`w:iCs` and the `w:cs` font slot.
    Ctl,
    /// The CJK blocks: the `w:eastAsia` font slot.
    EastAsia,
    /// Latin letters, digits, punctuation: the plain properties and
    /// the ascii slot.
    Latin,
}

/// Whether `character` belongs to a complex-script Unicode block
/// (the blocks Word treats as CTL - the fixed tables of the writing
/// systems whose shaping needs the complex-script slots).
fn is_ctl(character: char) -> bool {
    matches!(u32::from(character),
        // Hebrew.
        0x0590..=0x05FF
        // Arabic, Syriac, the Arabic supplements and extensions.
        | 0x0600..=0x08FF
        // The Indic blocks (Devanagari through Sinhala).
        | 0x0900..=0x0DFF
        // Thai, Lao, Tibetan, Myanmar.
        | 0x0E00..=0x109F
        // Mongolian.
        | 0x1800..=0x18AF
        // The Arabic presentation forms.
        | 0xFB50..=0xFDFF
        | 0xFE70..=0xFEFF)
}

/// Whether `character` belongs to a CJK Unicode block.
fn is_east_asia(character: char) -> bool {
    matches!(u32::from(character),
        // CJK punctuation and kana.
        0x3000..=0x30FF
        // The CJK extensions and the unified ideographs.
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        // Hangul syllables.
        | 0xAC00..=0xD7AF
        // The CJK compatibility forms and the fullwidth forms.
        | 0xF900..=0xFAFF
        | 0xFF00..=0xFFEF)
}

/// Whether `character` is a mark East Asian and western text share:
/// quotes, dashes, the ellipsis, letterlike signs, arrows, operators and
/// shapes. The signs of Latin-1 stay western (measured one by one).
fn is_shared_mark(character: char) -> bool {
    matches!(u32::from(character), 0x2010..=0x2027 | 0x2030..=0x205E | 0x2100..=0x2BFF)
}

/// The strong class of `character` (`None` on whitespace).
fn strong_class(character: char) -> Option<ScriptClass> {
    if is_ctl(character) {
        Some(ScriptClass::Ctl)
    } else if is_east_asia(character) {
        Some(ScriptClass::EastAsia)
    } else if character.is_whitespace() {
        None
    } else {
        Some(ScriptClass::Latin)
    }
}

/// Appends `text` to the last segment when it carries `class`,
/// pushes a new segment otherwise.
fn push_or_extend(result: &mut Vec<(ScriptClass, String)>, class: ScriptClass, text: String) {
    match result.last_mut() {
        Some((last, segment)) if *last == class => segment.push_str(&text),
        _ => result.push((class, text)),
    }
}

/// The class the neutrals at the start of a paragraph take, the one of its
/// first strong character (L-NEUTRALRUN).
pub(crate) fn opening_class<'a>(texts: impl Iterator<Item = &'a str>) -> Option<ScriptClass> {
    texts
        .flat_map(str::chars)
        .filter(|&character| !is_shared_mark(character))
        .find_map(strong_class)
}

/// The maximal same-class segments of `text` (L-SIZCS +
/// L-SCRIPTSLOT): the neutrals (whitespace) attach to the preceding
/// strong segment, the leading ones to the first strong class, and a
/// neutral-only text is Latin (the `w:hint="eastAsia"` text takes
/// EastAsia). The empty text yields no segment.
pub fn segments(text: &str, hint: Option<FontHint>) -> Vec<(ScriptClass, String)> {
    segments_after(text, hint, None)
}

/// [`segments`] of a run whose line already holds text ending in the
/// class `previous`: the shared mark and the spaces opening the run
/// follow it (L-MARKRUN, L-NEUTRALRUN).
pub(crate) fn segments_after(
    text: &str,
    hint: Option<FontHint>,
    previous: Option<ScriptClass>,
) -> Vec<(ScriptClass, String)> {
    let hint_east_asia = matches!(hint, Some(FontHint::EastAsia));
    let mut result: Vec<(ScriptClass, String)> = Vec::new();
    let mut pending = String::new();
    for (index, character) in text.char_indices() {
        let class = if is_shared_mark(character) {
            // The mark follows the text before it, at the start the text
            // after it.
            let east_asian = hint_east_asia
                || match result.last().map(|(class, _)| *class).or(previous) {
                    Some(class) => class == ScriptClass::EastAsia,
                    None => text[index..]
                        .chars()
                        .find(|&next| !is_shared_mark(next) && !next.is_whitespace())
                        .is_some_and(is_east_asia),
                };
            Some(if east_asian {
                ScriptClass::EastAsia
            } else {
                ScriptClass::Latin
            })
        } else {
            strong_class(character)
        };
        match class {
            Some(class) => {
                // The neutrals accumulated so far attach to the
                // preceding strong segment; before the first strong
                // character they join the class now starting.
                if !pending.is_empty() {
                    let before = result.last().map(|(class, _)| *class);
                    let target = before.or(previous).unwrap_or(class);
                    let neutrals = std::mem::take(&mut pending);
                    push_or_extend(&mut result, target, neutrals);
                }
                push_or_extend(&mut result, class, character.to_string());
            }
            // The hint forces the whitespace onto the EastAsia class
            // (the measured case 08); without it the neutrals wait
            // for the next strong character.
            None if hint_east_asia => {
                let neutrals = std::mem::take(&mut pending);
                let joined = format!("{neutrals}{character}");
                push_or_extend(&mut result, ScriptClass::EastAsia, joined);
            }
            None => pending.push(character),
        }
    }
    if !pending.is_empty() {
        let before = result.last().map(|(class, _)| *class);
        let target = before.or(previous).unwrap_or(ScriptClass::Latin);
        push_or_extend(&mut result, target, pending);
    }
    result.retain(|(_, segment)| !segment.is_empty());
    result
}
