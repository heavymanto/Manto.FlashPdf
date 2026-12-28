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

//! The numbering index (task T16b, interface I-03 amendment,
//! "ratifica differita"): the full parse of `word/numbering.xml`.
//! Every `w:num` instance resolves to the levels of its
//! abstractNum - format, marker text, geometry and start - plus the
//! per-level `startOverride` table (the restart instances of the
//! Word vocabulary). The laws measured on the golden master live in
//! `TMP\t16\passo0\word-level-report.txt`; the T12f probes read
//! a zero indent where a level declares none (L-EMPTYLABEL).
//!
//! The index feeds two consumers: the dangling test of the indent
//! suppression (R-05 par. 4.6 errata, T12f - a numId absent here
//! dangles) and the level-geometry replacement of the same rule
//! (T16b). The marker rendering (counters, text) is T16c and reads
//! the same tables.

use std::collections::{BTreeMap, HashMap};

use mantoconvert_units::{HalfPoints, Twips};
use quick_xml::events::Event;

use crate::error::StylesError;
use crate::xml::{Scanner, attribute, attribute_twips, attribute_u32};

/// The left of a level the abstract does not define (T12f probe D). A
/// level that is there and declares no indent has none.
pub(crate) const DEFAULT_LEFT_TW: i32 = 360;

/// The format of a level LibreOffice does not read (L-NUMFMT).
const REJECTED: &str = "custom";

/// The levels a list has in Word: the ones a rejected format leaves empty.
const LEVELS: u32 = 9;

/// The format of one numbering level (T16b): only what the marker
/// rendering of the measured vocabulary needs. `Decimal` counts,
/// `Bullet` is the honest unsupported marker (T16c), everything
/// else classifies as `Other` with the raw `w:numFmt` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberingFormat {
    Decimal,
    Bullet,
    /// DOCX-NEW causa 9 (law L-NONE-FMT): the explicit `w:numFmt`
    /// `none` renders the lvlText literal with the `%N` placeholders
    /// dropped - no counter (probe G4: "%1." -> "."). A level with
    /// NO `w:numFmt` element counts in decimal (L-NUMFMT, R-05).
    Literal,
    /// The raw `w:numFmt`; a `custom` format with leading zeros keeps its
    /// first number ("001"), any other one stays "custom" (L-NUMFMT).
    Other(String),
}

impl NumberingFormat {
    fn from_raw(value: &str) -> Self {
        match value {
            "decimal" => NumberingFormat::Decimal,
            "bullet" => NumberingFormat::Bullet,
            "none" => NumberingFormat::Literal,
            other => NumberingFormat::Other(other.to_string()),
        }
    }

    /// A `custom` format (L-NUMFMT): the three patterns with leading zeros
    /// LibreOffice reads.
    fn from_custom(pattern: Option<&str>) -> Self {
        let first = match pattern {
            Some("001, 002, 003, ...") => "001",
            Some("0001, 0002, 0003, ...") => "0001",
            Some("00001, 00002, 00003, ...") => "00001",
            _ => REJECTED,
        };
        NumberingFormat::Other(first.to_string())
    }

    /// The digits of a decimal format, one without leading zeros. The
    /// formats after the zeros count in plain decimal in LibreOffice.
    fn decimal_width(raw: &str) -> Option<usize> {
        match raw {
            "001" | "0001" | "00001" => Some(raw.len()),
            "decimalZero" => Some(2),
            "hex"
            | "numberInDash"
            | "decimalEnclosedParen"
            | "decimalEnclosedFullstop"
            | "decimalHalfWidth"
            | "decimalFullWidth"
            | "bahtText"
            | "dollarText"
            | "thaiNumbers"
            | "hindiNumbers" => Some(1),
            _ => None,
        }
    }

    /// Whether the format counts (DOCX-NEW causa 4, law
    /// L-LETTERMARK): `decimal` and the four letter/roman formats
    /// drive the use-then-increment counter of the marker walk;
    /// every other raw value (bullet, the literal `none`, ordinal,
    /// ...) does not.
    pub fn is_counter(&self) -> bool {
        match self {
            NumberingFormat::Decimal => true,
            NumberingFormat::Bullet | NumberingFormat::Literal => false,
            NumberingFormat::Other(raw) => {
                matches!(
                    raw.as_str(),
                    "lowerLetter" | "upperLetter" | "lowerRoman" | "upperRoman"
                ) || Self::decimal_width(raw).is_some()
            }
        }
    }

    /// Renders a counter value in this format (law L-LETTERMARK):
    /// the letters follow the bijective base-26 sequence (a..z,
    /// then aa, ab - the ECMA-376 reading), the romans the
    /// canonical subtractive form. `None` when the format does not
    /// count or the value has no canonical form (a roman above
    /// 3999) - the marker walk then keeps its honest reason.
    pub fn render_counter(&self, value: u32) -> Option<String> {
        let upper = match self {
            NumberingFormat::Decimal => return Some(value.to_string()),
            NumberingFormat::Bullet | NumberingFormat::Literal => return None,
            NumberingFormat::Other(raw) => match raw.as_str() {
                "lowerLetter" => false,
                "upperLetter" => true,
                "lowerRoman" => return roman(value, false),
                "upperRoman" => return roman(value, true),
                raw => {
                    let width = Self::decimal_width(raw)?;
                    return Some(format!("{value:0width$}"));
                }
            },
        };
        Some(letters(value, upper))
    }
}

/// The bijective base-26 letter sequence: 1 = a, 26 = z, 27 = aa,
/// 28 = ab (no zero digit - every position runs a..z).
fn letters(value: u32, upper: bool) -> String {
    let mut out = Vec::new();
    let mut rest = value;
    while rest > 0 {
        rest -= 1;
        let letter = (b'a' + (rest % 26) as u8) as char;
        out.push(if upper {
            letter.to_ascii_uppercase()
        } else {
            letter
        });
        rest /= 26;
    }
    out.reverse();
    out.into_iter().collect()
}

/// The canonical subtractive roman numeral; `None` above 3999 (no
/// canonical form exists - the honest reason stays).
fn roman(value: u32, upper: bool) -> Option<String> {
    if value == 0 || value > 3999 {
        return None;
    }
    const TABLE: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    let mut rest = value;
    for (amount, symbol) in TABLE {
        while rest >= amount {
            out.push_str(symbol);
            rest -= amount;
        }
    }
    Some(if upper { out.to_uppercase() } else { out })
}

/// One level of an abstractNum (T16b): the marker text, the format,
/// the geometry and the start value, all defaulted - a level read
/// without `w:ind` has no indent, `w:start` defaults
/// to 1 and an absent `w:numFmt` counts in decimal.
/// T28i (laws B2/B3): the level's `w:rPr` carries the marker's
/// font family and size when it declares them.
/// DOCX-NEW causa 13 (law L-FIRSTLINE-NUM): a `w:ind` carrying
/// `w:firstLine` (without `w:hanging`) keeps it - the marker renders
/// at `left + firstLine`, the hanging zone does not exist; and
/// `w:suff` decides the separator after the marker (law L-NUMTAB).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberingLevel {
    /// The `w:numFmt` classification.
    pub num_fmt: NumberingFormat,
    /// The `w:lvlText` marker template (`%1.`).
    pub lvl_text: String,
    /// Left edge of the level text box.
    pub left_tw: Twips,
    /// The marker zone (`left - hanging` is where the golden puts
    /// the marker); never a text offset.
    pub hanging_tw: Twips,
    /// The `w:firstLine` of the level `w:ind` (DOCX-NEW causa 13,
    /// golden L2-16: the override marker at 99.30 pt = filo + 432 +
    /// 135 tw) - `None` = the hanging geometry.
    pub first_line_tw: Option<Twips>,
    /// The `w:tab w:val="num"` stop declared in the level `w:pPr`
    /// (law L-NUMTAB-STOP, DOCX-NEW diag-130): the numbering tab
    /// stop of the level. `None` = no declaration.
    pub tab_stop_tw: Option<Twips>,
    /// The `w:suff` separator after the marker (law L-NUMTAB): `tab`
    /// (the default - the text lands on the first stop past the pen
    /// end: the implicit `left` stop or the default grid), `space`
    /// (golden L5-60: one space past the pen end) and `nothing`
    /// (golden L3-112: the text at the pen end).
    pub suffix: NumberSuffix,
    /// The `w:lvlJc` side of the number on its position (L-LVLJC).
    pub number_side: NumberSide,
    /// The `w:start` counter value.
    pub start: u32,
    /// The marker's font family from the level `w:rPr`
    /// (`w:rFonts w:ascii`, T28i law B2); `None` = the paragraph
    /// default (the T16 pilcrow calibration).
    pub marker_font: Option<String>,
    /// The marker's size from the level `w:rPr` (`w:sz`, T28i law
    /// B3: level > paragraph mark > resolved default); `None` =
    /// the default chain.
    pub marker_size: Option<HalfPoints>,
    /// The marker's `w:b`, `w:i` and `w:color` from the level `w:rPr`
    /// (law L-MARKSTYLE): each one wins over the paragraph mark, which
    /// wins over the style; `None` = not declared.
    pub marker_bold: Option<bool>,
    pub marker_italic: Option<bool>,
    /// `Some(None)` = `auto`.
    pub marker_color: Option<Option<docx_model::Color>>,
    /// The level `w:rPr` declares `w:vertAlign` (L-POSITION, I-03
    /// amendment): the marker ignores the lowering of the paragraph style.
    pub marker_on_baseline: bool,
    /// The picture that takes the place of the text (`w:lvlPicBulletId`,
    /// law L-PICBULLET, R-05).
    pub picture: Option<PictureBullet>,
}

/// The picture of a `w:numPicBullet` (law L-PICBULLET, R-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureBullet {
    /// The media part.
    pub part: String,
    /// The declared size: only its proportion counts.
    pub width: Twips,
    pub height: Twips,
}

/// The `w:suff` separator of a numbering level (DOCX-NEW causa 13,
/// law L-NUMTAB): what follows the marker before the text. The
/// default (`tab`) lands the text on the first stop past the marker's
/// pen end - the implicit `left` stop when the marker fits its
/// hanging zone, the default tab grid past it (the parametric probe
/// `passo0_c13_param.py`, both 708 and 720 declarations). `space`
/// glues one space past the pen end (golden L5-60), `nothing` glues
/// the text at the pen end (golden L3-112: 84.75 pt). An unknown
/// value reads as `Tab` (declared simplification, the census found
/// only the three).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberSuffix {
    /// `w:suff w:val="tab"` - the default.
    Tab,
    /// `w:suff w:val="space"`.
    Space,
    /// `w:suff w:val="nothing"`.
    Nothing,
}

/// Which part of the number sits on its position (`w:lvlJc`, law
/// L-LVLJC): its start, its middle or its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberSide {
    /// `left`, `start` and every other value.
    Start,
    /// `center`.
    Center,
    /// `right` and `end`.
    End,
}

impl NumberSide {
    fn from_raw(value: &str) -> Self {
        match value {
            "right" | "end" => NumberSide::End,
            "center" => NumberSide::Center,
            _ => NumberSide::Start,
        }
    }
}

impl NumberSuffix {
    /// The `w:val` classification; unknown values keep `Tab`.
    fn from_raw(value: &str) -> Self {
        match value {
            "space" => NumberSuffix::Space,
            "nothing" => NumberSuffix::Nothing,
            _ => NumberSuffix::Tab,
        }
    }
}

/// One `w:num` instance (T16b): the levels of its abstractNum, by
/// `w:ilvl`, and the `w:startOverride` table the restart instances
/// carry (numId 11 of the 50-target corpus overrides every level).
#[derive(Debug, Clone, PartialEq)]
pub struct NumberingInstance {
    /// DOCX-NEW causa 9 (law L-SHAREDCOUNTER): the abstract this
    /// instance points at - the numbering counters live on the
    /// abstract, shared by every numId referencing it.
    pub abstract_id: u32,
    /// The levels of the abstractNum, by ilvl - with the integral
    /// `w:lvlOverride > w:lvl` replacements of THIS numId applied
    /// (law L-LVLOVERRIDE). An abstract the numbering part does not
    /// define leaves this empty - every ilvl then renders at the
    /// 360/360 default.
    pub levels: BTreeMap<u32, NumberingLevel>,
    /// The `w:startOverride` values, by ilvl (the shared counter
    /// resets to the value at this numId's first use of the level).
    pub start_overrides: BTreeMap<u32, u32>,
}

/// The left edge one numbered paragraph resolves to: the level's
/// when the abstract defines it, the 360 default when it does not.
pub(crate) fn level_left_tw(instance: &NumberingInstance, ilvl: u32) -> Twips {
    instance
        .levels
        .get(&ilvl)
        .map(|level| level.left_tw)
        .unwrap_or_else(|| Twips::new(DEFAULT_LEFT_TW))
}

/// The firstLine one numbered paragraph resolves to (DOCX-NEW causa
/// 13): the level's when it carries one, `None` (the hanging
/// geometry) otherwise.
pub(crate) fn level_first_line_tw(instance: &NumberingInstance, ilvl: u32) -> Option<Twips> {
    instance
        .levels
        .get(&ilvl)
        .and_then(|level| level.first_line_tw)
}

/// One parsed `w:num` (DOCX-NEW causa 9): its id, the abstract it
/// points at, the `w:startOverride` table and the integral
/// `w:lvlOverride > w:lvl` replacements.
type ParsedNum = (
    u32,
    Option<u32>,
    BTreeMap<u32, u32>,
    BTreeMap<u32, NumberingLevel>,
);

/// Parse `word/numbering.xml` into the index of the defined numIds
/// (T16b). A `w:num` without `w:abstractNumId` is dropped - its
/// numId dangles like an undefined one.
///
/// G3 lotto 16 (law L-NUMSTYLELINK,
/// `TMP\g3\numstylelink\VERBALE-PASSO0.md`): an abstractNum carrying
/// `w:numStyleLink` defines no levels of its own - the levels, the
/// geometry and the counter identity (`abstract_id`, the
/// L-SHAREDCOUNTER key) come from the abstractNum reached through
/// the numbering style's OWN numPr: `numStyleLink S` -> style S ->
/// its numId -> that num's abstractNum (the target's `w:styleLink`
/// is decorative, probe nsl2). ONE hop only: a target that itself
/// carries a `w:numStyleLink` does not resolve (probe nsl8), and
/// neither does a dangling style reference (probe nsl5) - both keep
/// the level-less abstract and render no marker (LibreOffice falls
/// back to its built-in default list there: declared lacuna). The
/// numId's own `w:startOverride`/`w:lvlOverride` tables compose on
/// top of the resolved series (probe nsl7, the real L4-088).
pub(crate) fn parse_numberings(
    xml: &str,
    part: &str,
    style_num_ids: &HashMap<String, u32>,
    media: &dyn Fn(&str) -> Option<String>,
) -> Result<HashMap<u32, NumberingInstance>, StylesError> {
    let mut pictures: HashMap<String, PictureBullet> = HashMap::new();
    let mut scanner = Scanner::new(xml, part);
    let mut abstracts: HashMap<u32, BTreeMap<u32, NumberingLevel>> = HashMap::new();
    let mut links: HashMap<u32, String> = HashMap::new();
    let mut nums: Vec<ParsedNum> = Vec::new();
    loop {
        let event = scanner.next()?;
        let (empty, element) = match &event {
            Event::Start(element) => (false, element),
            Event::Empty(element) => (true, element),
            Event::Eof => break,
            _ => continue,
        };
        match element.name().as_ref() {
            "w:numPicBullet" if !empty => {
                let id = attribute(&scanner, element, "w:numPicBulletId")?;
                if let (Some(id), Some(mut picture)) = (id, parse_picture_bullet(&mut scanner)?)
                    && let Some(part) = media(&picture.part)
                {
                    picture.part = part;
                    pictures.insert(id, picture);
                }
            }
            "w:abstractNum" => {
                let id = attribute_u32(&scanner, element, "w:abstractNumId")?;
                match id {
                    Some(id) => {
                        let (levels, num_style_link) = if empty {
                            (BTreeMap::new(), None)
                        } else {
                            parse_abstract_body(&mut scanner)?
                        };
                        abstracts.insert(id, levels);
                        if let Some(style_id) = num_style_link {
                            links.insert(id, style_id);
                        }
                    }
                    // Without the id the block cannot be referenced:
                    // its subtree is skipped.
                    None => scanner.skip_content(empty)?,
                }
            }
            "w:num" => {
                let id = attribute_u32(&scanner, element, "w:numId")?;
                match id {
                    Some(id) => {
                        let (abstract_id, overrides, level_overrides) = if empty {
                            (None, BTreeMap::new(), BTreeMap::new())
                        } else {
                            parse_num_body(&mut scanner)?
                        };
                        nums.push((id, abstract_id, overrides, level_overrides));
                    }
                    None => scanner.skip_content(empty)?,
                }
            }
            // The root and every other top-level element: the
            // blocks above consume their own subtrees, nothing to
            // skip here (skipping would swallow the whole part).
            _ => {}
        }
    }

    let levels = abstracts.values_mut().flat_map(BTreeMap::values_mut);
    let overrides = nums.iter_mut().flat_map(|num| num.3.values_mut());
    for level in levels.chain(overrides) {
        level.picture = level
            .picture
            .take()
            .and_then(|picture| pictures.get(&picture.part).cloned());
    }

    // The numId -> abstractNum map the link resolution reads (the
    // numbering style's own numPr names a numId, not an abstract).
    let num_abstract: HashMap<u32, u32> = nums
        .iter()
        .filter_map(|(num_id, abstract_id, _, _)| abstract_id.map(|a| (*num_id, a)))
        .collect();

    let mut numberings = HashMap::new();
    for (num_id, abstract_id, overrides, level_overrides) in nums {
        let Some(abstract_id) = abstract_id else {
            continue; // no abstractNumId: the numId dangles
        };
        // L-NUMSTYLELINK: one hop through the numbering style's own
        // numPr. The unresolvable link (missing style, missing num,
        // a target that links onward) keeps the level-less abstract
        // - the honest no-marker outcome.
        let (effective_abstract, base_levels) = match links.get(&abstract_id) {
            Some(style_id) => {
                let resolved = style_num_ids
                    .get(style_id)
                    .and_then(|&link_num| num_abstract.get(&link_num).copied())
                    .filter(|target| !links.contains_key(target))
                    .and_then(|target| {
                        abstracts
                            .get(&target)
                            .cloned()
                            .map(|levels| (target, levels))
                    });
                match resolved {
                    Some(resolved) => resolved,
                    None => (
                        abstract_id,
                        abstracts.get(&abstract_id).cloned().unwrap_or_default(),
                    ),
                }
            }
            None => (
                abstract_id,
                abstracts.get(&abstract_id).cloned().unwrap_or_default(),
            ),
        };
        // DOCX-NEW causa 9 (law L-LVLOVERRIDE): a `w:lvlOverride >
        // w:lvl` replaces the level integrally for THIS numId -
        // format, text, geometry and start alike - on the RESOLVED
        // series (probe nsl7).
        let mut levels = base_levels;
        for (ilvl, level) in level_overrides {
            levels.insert(ilvl, level);
        }
        // L-NUMFMT (R-05): from the first level with a format LibreOffice
        // does not read down, the list has its default levels.
        let rejected = |level: &NumberingLevel| matches!(&level.num_fmt, NumberingFormat::Other(raw) if raw == REJECTED);
        let first = levels.iter().find(|(_, level)| rejected(level));
        if let Some(first) = first.map(|(ilvl, _)| *ilvl) {
            levels.retain(|ilvl, _| *ilvl < first);
            levels.extend((first..LEVELS).map(|ilvl| (ilvl, default_level(ilvl))));
        }
        numberings.insert(
            num_id,
            NumberingInstance {
                abstract_id: effective_abstract,
                levels,
                start_overrides: overrides,
            },
        );
    }
    Ok(numberings)
}

/// The body of one `w:abstractNum`: the `w:lvl` children by ilvl and
/// the `w:numStyleLink`, when present (the decorative `w:styleLink`
/// of the target abstracts stays unread - probe nsl2).
fn parse_abstract_body(
    scanner: &mut Scanner<'_>,
) -> Result<(BTreeMap<u32, NumberingLevel>, Option<String>), StylesError> {
    let mut levels = BTreeMap::new();
    let mut num_style_link = None;
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let (empty, element) = match &event {
            Event::Start(element) => (false, element),
            Event::Empty(element) => (true, element),
            Event::End(_) if scanner.depth < depth => {
                return Ok((levels, num_style_link));
            }
            Event::Eof => return Err(scanner.xml_error()),
            _ => continue,
        };
        if element.name().as_ref() == "w:lvl"
            && let Some(ilvl) = attribute_u32(scanner, element, "w:ilvl")?
        {
            let level = parse_level(scanner, empty)?;
            levels.insert(ilvl, level);
        } else if element.name().as_ref() == "w:numStyleLink" {
            if let Some(style_id) = attribute(scanner, element, "w:val")? {
                num_style_link = Some(style_id);
            }
            scanner.skip_content(empty)?;
        } else {
            scanner.skip_content(empty)?;
        }
    }
}

/// One `w:numPicBullet`: the VML shape with its size and the relationship
/// of its picture.
fn parse_picture_bullet(scanner: &mut Scanner<'_>) -> Result<Option<PictureBullet>, StylesError> {
    let depth = scanner.depth;
    let (mut size, mut relationship) = (None, None);
    loop {
        let event = scanner.next()?;
        let element = match &event {
            Event::Start(element) | Event::Empty(element) => element,
            Event::End(_) if scanner.depth < depth => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => continue,
        };
        match element.name().as_ref() {
            "v:shape" | "v:rect" => {
                if let Some(style) = attribute(scanner, element, "style")? {
                    size = Some((style_twips(&style, "width"), style_twips(&style, "height")));
                }
            }
            "v:imagedata" => relationship = attribute(scanner, element, "r:id")?,
            _ => {}
        }
    }
    let (Some((Some(width), Some(height))), Some(part)) = (size, relationship) else {
        return Ok(None);
    };
    Ok(Some(PictureBullet {
        part,
        width,
        height,
    }))
}

/// A positive length of a VML `style`.
fn style_twips(style: &str, property: &str) -> Option<Twips> {
    let value = style.split(';').find_map(|entry| {
        let (name, value) = entry.split_once(':')?;
        (name.trim() == property).then(|| value.trim())
    })?;
    let unit = value.find(|c: char| c.is_ascii_alphabetic());
    let (number, unit) = value.split_at(unit.unwrap_or(value.len()));
    let twips = match unit {
        "in" => 1440.0,
        "cm" => 1440.0 / 2.54,
        "mm" => 144.0 / 2.54,
        "px" => 15.0,
        _ => 20.0,
    };
    let length = number.trim().parse::<f64>().ok()? * twips;
    (1.0..1.0e6)
        .contains(&length)
        .then(|| Twips::new(length.round() as i32))
}

/// The level LibreOffice draws when it drops the declared one (L-NUMFMT).
fn default_level(ilvl: u32) -> NumberingLevel {
    NumberingLevel {
        lvl_text: format!("%{}.", ilvl + 1),
        left_tw: Twips::new(720 + 360 * ilvl as i32),
        hanging_tw: Twips::new(360),
        ..empty_level()
    }
}

/// A level that declares nothing.
fn empty_level() -> NumberingLevel {
    NumberingLevel {
        num_fmt: NumberingFormat::Decimal,
        lvl_text: String::new(),
        // L-EMPTYLABEL (R-05 par. 4.9): what the level leaves out is zero.
        left_tw: Twips::new(0),
        hanging_tw: Twips::new(0),
        first_line_tw: None,
        tab_stop_tw: None,
        suffix: NumberSuffix::Tab,
        number_side: NumberSide::Start,
        start: 1,
        marker_font: None,
        marker_size: None,
        marker_bold: None,
        marker_on_baseline: false,
        marker_italic: None,
        marker_color: None,
        picture: None,
    }
}

/// One `w:lvl` block: start, format, text and the `w:ind` geometry
/// of the level.
fn parse_level(scanner: &mut Scanner<'_>, empty: bool) -> Result<NumberingLevel, StylesError> {
    let mut level = empty_level();
    if empty {
        return Ok(level);
    }
    parse_level_fields(scanner, &mut level)?;
    Ok(level)
}

/// The children of one `w:lvl`, or of the branch of an `mc:AlternateContent`
/// inside it: the level fields, until the enclosing element closes.
fn parse_level_fields(
    scanner: &mut Scanner<'_>,
    level: &mut NumberingLevel,
) -> Result<(), StylesError> {
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let (self_empty, element) = match &event {
            Event::Start(element) => (false, element),
            Event::Empty(element) => (true, element),
            Event::End(_) if scanner.depth < depth => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => continue,
        };
        match element.name().as_ref() {
            "w:start" => {
                if let Some(start) = attribute_u32(scanner, element, "w:val")? {
                    level.start = start;
                }
                scanner.skip_content(self_empty)?;
            }
            "w:numFmt" => {
                if let Some(value) = attribute(scanner, element, "w:val")? {
                    level.num_fmt = if value == "custom" {
                        let pattern = attribute(scanner, element, "w:format")?;
                        NumberingFormat::from_custom(pattern.as_deref())
                    } else {
                        NumberingFormat::from_raw(&value)
                    };
                }
                scanner.skip_content(self_empty)?;
            }
            "w:lvlText" => {
                if let Some(text) = attribute(scanner, element, "w:val")? {
                    level.lvl_text = text;
                }
                scanner.skip_content(self_empty)?;
            }
            // DOCX-NEW causa 13 (law L-NUMTAB): the separator after
            // the marker.
            "w:suff" => {
                if let Some(value) = attribute(scanner, element, "w:val")? {
                    level.suffix = NumberSuffix::from_raw(&value);
                }
                scanner.skip_content(self_empty)?;
            }
            "w:lvlJc" => {
                if let Some(value) = attribute(scanner, element, "w:val")? {
                    level.number_side = NumberSide::from_raw(&value);
                }
                scanner.skip_content(self_empty)?;
            }
            // The part name waits for the relationships of the numbering.
            "w:lvlPicBulletId" => {
                level.picture = attribute(scanner, element, "w:val")?.map(|id| PictureBullet {
                    part: id,
                    width: Twips::new(0),
                    height: Twips::new(0),
                });
                scanner.skip_content(self_empty)?;
            }
            "w:pPr" => parse_level_ind(scanner, self_empty, level)?,
            // T28i laws B2/B3: the marker's dedicated font and size.
            "w:rPr" => parse_level_rpr(scanner, self_empty, level)?,
            // DOCX-NEW causa 9: Word wraps its custom formats. The choice
            // that asks for `w14` holds, else the fallback (L-NUMFMT).
            "mc:AlternateContent" => {
                let wrapper_depth = scanner.depth;
                let mut chosen = false;
                loop {
                    let event = scanner.next()?;
                    let (inner_empty, element) = match &event {
                        Event::Start(element) => (false, element),
                        Event::Empty(element) => (true, element),
                        Event::End(_) if scanner.depth < wrapper_depth => break,
                        Event::Eof => return Err(scanner.xml_error()),
                        _ => continue,
                    };
                    let holds = match element.name().as_ref() {
                        "mc:Choice" => {
                            attribute(scanner, element, "Requires")?.as_deref() == Some("w14")
                        }
                        name => name == "mc:Fallback",
                    };
                    if holds && !chosen && !inner_empty {
                        chosen = true;
                        parse_level_fields(scanner, level)?;
                    } else {
                        scanner.skip_content(inner_empty)?;
                    }
                }
            }
            _ => scanner.skip_content(self_empty)?,
        }
    }
}

/// The `w:rPr` of one level (T28i, laws B2/B3): only the marker's
/// font family (`w:rFonts w:ascii`) and size (`w:sz`) enter - the
/// bold/italic/color the DOCK-ADV levels declare as no-ops stay
/// out (declared lacuna, zero real carriers).
fn parse_level_rpr(
    scanner: &mut Scanner<'_>,
    empty: bool,
    level: &mut NumberingLevel,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let (self_empty, element) = match &event {
            Event::Start(element) => (false, element),
            Event::Empty(element) => (true, element),
            Event::End(_) if scanner.depth < depth => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => continue,
        };
        match element.name().as_ref() {
            "w:rFonts" => {
                if let Some(family) = attribute(scanner, element, "w:ascii")? {
                    level.marker_font = Some(family);
                }
                scanner.skip_content(self_empty)?;
            }
            "w:sz" => {
                if let Some(size) = attribute_u32(scanner, element, "w:val")? {
                    level.marker_size = Some(HalfPoints::new(size));
                }
                scanner.skip_content(self_empty)?;
            }
            "w:b" | "w:i" => {
                let on = crate::xml::on_off(scanner, element)?;
                if element.name().as_ref() == "w:b" {
                    level.marker_bold = Some(on);
                } else {
                    level.marker_italic = Some(on);
                }
                scanner.skip_content(self_empty)?;
            }
            "w:vertAlign" => {
                level.marker_on_baseline = true;
                scanner.skip_content(self_empty)?;
            }
            "w:color" => {
                if let Some(value) = attribute(scanner, element, "w:val")? {
                    level.marker_color = match u32::from_str_radix(&value, 16) {
                        Ok(rgb) if value.len() == 6 => Some(Some(docx_model::Color {
                            r: (rgb >> 16) as u8,
                            g: (rgb >> 8) as u8,
                            b: rgb as u8,
                        })),
                        _ if value == "auto" => Some(None),
                        _ => None,
                    };
                }
                scanner.skip_content(self_empty)?;
            }
            _ => scanner.skip_content(self_empty)?,
        }
    }
}

/// The `w:ind` inside the level `w:pPr`: left, hanging and
/// firstLine. DOCX-NEW causa 13 (law L-FIRSTLINE-NUM, probe
/// `probe_c13b_left_absent.py`): a `w:ind` ELEMENT present reads its
/// unspecified `w:left` as zero, like a level
/// without `w:ind` at all; a `w:firstLine`
/// without `w:hanging` is the firstLine geometry (the marker at
/// `left + firstLine`, the golden L2-16 override).
fn parse_level_ind(
    scanner: &mut Scanner<'_>,
    empty: bool,
    level: &mut NumberingLevel,
) -> Result<(), StylesError> {
    if empty {
        return Ok(());
    }
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let (self_empty, element) = match &event {
            Event::Start(element) => (false, element),
            Event::Empty(element) => (true, element),
            Event::End(_) if scanner.depth < depth => return Ok(()),
            Event::Eof => return Err(scanner.xml_error()),
            _ => continue,
        };
        if element.name().as_ref() == "w:tabs" {
            continue;
        }
        if element.name().as_ref() == "w:tab" {
            if attribute(scanner, element, "w:val")?.as_deref() == Some("num")
                && let Some(pos) = attribute_twips(scanner, element, "w:pos")?
            {
                level.tab_stop_tw = Some(pos);
            }
            scanner.skip_content(self_empty)?;
            continue;
        }
        if element.name().as_ref() == "w:ind" {
            // Causa 7 (law L-UMASURE): the universal-measure
            // suffixes and the strict `w:start` synonym of
            // `w:left` (the numbering of L5-77 writes
            // `w:start="36pt" w:hanging="18pt"`). Causa 13: an
            // absent left in a PRESENT element reads zero.
            let left = match attribute_twips(scanner, element, "w:left")? {
                Some(left) => Some(left),
                None => match attribute_twips(scanner, element, "w:start")? {
                    Some(start) => Some(start),
                    None => Some(Twips::new(0)),
                },
            };
            if let Some(left) = left {
                level.left_tw = left;
            }
            if let Some(hanging) = attribute_twips(scanner, element, "w:hanging")? {
                level.hanging_tw = hanging;
            }
            if let Some(first_line) = attribute_twips(scanner, element, "w:firstLine")? {
                level.first_line_tw = Some(first_line);
            }
        }
        scanner.skip_content(self_empty)?;
    }
}

/// One `w:num` block: the abstractNumId it instantiates and the
/// per-level `w:startOverride` values.
/// The `w:num` body: the abstract it points at, the
/// `w:startOverride` table and the integral level overrides.
type NumBody = (
    Option<u32>,
    BTreeMap<u32, u32>,
    BTreeMap<u32, NumberingLevel>,
);

fn parse_num_body(scanner: &mut Scanner<'_>) -> Result<NumBody, StylesError> {
    let mut abstract_id = None;
    let mut overrides = BTreeMap::new();
    let mut level_overrides = BTreeMap::new();
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let (self_empty, element) = match &event {
            Event::Start(element) => (false, element),
            Event::Empty(element) => (true, element),
            Event::End(_) if scanner.depth < depth => {
                return Ok((abstract_id, overrides, level_overrides));
            }
            Event::Eof => return Err(scanner.xml_error()),
            _ => continue,
        };
        match element.name().as_ref() {
            "w:abstractNumId" => {
                abstract_id = attribute_u32(scanner, element, "w:val")?;
                scanner.skip_content(self_empty)?;
            }
            // DOCX-NEW causa 9: one `w:lvlOverride` carries either a
            // `w:startOverride` (the shared counter resets) or a
            // whole `w:lvl` (the integral replacement, law
            // L-LVLOVERRIDE) - or both.
            "w:lvlOverride" => {
                let ilvl = attribute_u32(scanner, element, "w:ilvl")?;
                match ilvl {
                    Some(ilvl) => {
                        if self_empty {
                            scanner.skip_content(true)?;
                        } else {
                            let (start, level) = parse_lvl_override(scanner, ilvl)?;
                            if let Some(value) = start {
                                overrides.insert(ilvl, value);
                            }
                            if let Some(level) = level {
                                level_overrides.insert(ilvl, level);
                            }
                        }
                    }
                    None => scanner.skip_content(self_empty)?,
                }
            }
            _ => scanner.skip_content(self_empty)?,
        }
    }
}

/// The children of one `w:lvlOverride`: the `w:startOverride` value
/// and the integral `w:lvl` replacement, whichever are present.
fn parse_lvl_override(
    scanner: &mut Scanner<'_>,
    ilvl: u32,
) -> Result<(Option<u32>, Option<NumberingLevel>), StylesError> {
    let mut start = None;
    let mut level = None;
    let depth = scanner.depth;
    loop {
        let event = scanner.next()?;
        let (self_empty, element) = match &event {
            Event::Start(element) => (false, element),
            Event::Empty(element) => (true, element),
            Event::End(_) if scanner.depth < depth => return Ok((start, level)),
            Event::Eof => return Err(scanner.xml_error()),
            _ => continue,
        };
        match element.name().as_ref() {
            "w:startOverride" => {
                start = attribute_u32(scanner, element, "w:val")?;
                scanner.skip_content(self_empty)?;
            }
            "w:lvl" => {
                // The replacement parses with the level machinery
                // verbatim - the outer w:ilvl decides where it
                // lands (a mismatching inner ilvl still replaces
                // the outer level, the ECMA reading).
                let _ = ilvl;
                level = Some(parse_level(scanner, self_empty)?);
            }
            _ => scanner.skip_content(self_empty)?,
        }
    }
}
