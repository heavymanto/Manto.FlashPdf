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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-LISTIND (R-05 par. 4.7): the `w:ind` of a style that carries the
//! list wins over the one of the numbering level, slot by slot. What
//! counts is where the `w:numId` is declared: the indents of that style
//! and of the styles based on it win, the ones declared below it lose to
//! the level, and a `w:numId` on the paragraph itself drops them all.
//!
//! Measured on LibreOffice in modes 14 and 15, 36 cases (the corpus
//! shape is L4-160, bullets at 425 over a level at 360).

mod common;

use common::{THEME, numbered_docx_with, wrap_body};
use docx_model::{Block, Indent, parse};
use docx_styles::Styles;
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

const LIST: &str = r#"<w:numPr><w:numId w:val="1"/></w:numPr>"#;
const LIST_2: &str = r#"<w:numPr><w:numId w:val="2"/></w:numPr>"#;
const LIST_3: &str = r#"<w:numPr><w:numId w:val="3"/></w:numPr>"#;
const LEVEL_1: &str = r#"<w:numPr><w:ilvl w:val="1"/></w:numPr>"#;
const IND: &str = r#"<w:ind w:left="1000" w:hanging="700"/>"#;

/// Level 0 of list 1 stands at 360/360, its level 1 at 860/400; list 2
/// stands at 600/250, the level of list 3 declares no indent.
fn numbering() -> String {
    let level = |ilvl: u32, left: i32, hanging: i32| {
        format!(
            r#"<w:lvl w:ilvl="{ilvl}"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:pPr><w:ind w:left="{left}" w:hanging="{hanging}"/></w:pPr></w:lvl>"#
        )
    };
    format!(
        r#"<w:numbering xmlns:w="{}"><w:abstractNum w:abstractNumId="0">{}{}</w:abstractNum><w:abstractNum w:abstractNumId="1">{}</w:abstractNum><w:abstractNum w:abstractNumId="2"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="-"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="3"><w:abstractNumId w:val="2"/></w:num></w:numbering>"#,
        common::W_NS,
        level(0, 360, 360),
        level(1, 860, 400),
        level(0, 600, 250),
    )
}

/// The indent of a paragraph of style `Leaf`, based on `Base`, as
/// `[left, right, first line, hanging]`.
fn indent(base: &str, leaf: &str, direct: &str) -> [Option<i32>; 4] {
    let styles = format!(
        r#"<w:styles xmlns:w="{}"><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:rPr><w:sz w:val="20"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Base"><w:name w:val="Base"/><w:pPr>{base}</w:pPr></w:style><w:style w:type="paragraph" w:styleId="Leaf"><w:name w:val="Leaf"/><w:basedOn w:val="Base"/><w:pPr>{leaf}</w:pPr></w:style></w:styles>"#,
        common::W_NS
    );
    let body = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Leaf"/>{direct}</w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#
    );
    let bytes = numbered_docx_with(
        &wrap_body(&body),
        Some(&styles),
        Some(THEME),
        Some(&numbering()),
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("a paragraph");
    };
    let Indent {
        left,
        right,
        first_line,
        hanging,
    } = styles
        .resolve_paragraph(paragraph)
        .indent
        .expect("a list paragraph is indented");
    [left, right, first_line, hanging].map(|slot| slot.map(Twips::get))
}

fn ind(slots: &str) -> String {
    format!("<w:ind {slots}/>")
}

#[test]
fn the_indent_of_the_list_style_wins_over_the_level() {
    let own = [Some(1000), None, None, Some(700)];
    assert_eq!(indent("", &format!("{LIST}{IND}"), ""), own, "same style");
    assert_eq!(indent(&format!("{LIST}{IND}"), "", ""), own, "inherited");
    assert_eq!(indent(LIST, IND, ""), own, "declared above the list");
}

#[test]
fn each_slot_wins_on_its_own() {
    let of = |slots: &str| indent("", &format!("{LIST}{}", ind(slots)), "");
    assert_eq!(of(r#"w:left="1000""#), [Some(1000), None, None, None]);
    assert_eq!(of(r#"w:hanging="700""#), [Some(360), None, None, Some(700)]);
    assert_eq!(
        of(r#"w:firstLine="300""#),
        [Some(360), None, Some(300), None]
    );
    assert_eq!(
        of(r#"w:left="0" w:firstLine="0""#),
        [Some(0), None, Some(0), None]
    );
}

#[test]
fn the_styles_above_the_list_merge_their_slots() {
    let base = format!("{LIST}{IND}");
    assert_eq!(
        indent(&base, &ind(r#"w:left="1500""#), ""),
        [Some(1500), None, None, Some(700)]
    );
    let first = format!("{LIST}{}", ind(r#"w:firstLine="300""#));
    assert_eq!(
        indent(&first, &ind(r#"w:hanging="300""#), ""),
        [Some(360), None, None, Some(300)],
        "a hanging replaces the first line below it"
    );
    let hanging = format!("{LIST}{}", ind(r#"w:hanging="300""#));
    assert_eq!(
        indent(&hanging, &ind(r#"w:firstLine="300""#), ""),
        [Some(360), None, Some(300), None],
        "and the other way round"
    );
}

#[test]
fn a_list_declared_later_takes_its_level() {
    let base = format!("{LIST}{IND}");
    assert_eq!(indent(IND, LIST, ""), [Some(360), None, None, None]);
    assert_eq!(indent(&base, LIST_2, ""), [Some(600), None, None, None]);
    assert_eq!(indent("", &base, LIST), [Some(360), None, None, None]);
    assert_eq!(indent("", &base, LIST_2), [Some(600), None, None, None]);
}

#[test]
fn a_level_alone_does_not_drop_the_style_indent() {
    let base = format!("{LIST}{IND}");
    let own = [Some(1000), None, None, Some(700)];
    assert_eq!(indent(&base, LEVEL_1, ""), own, "in a style");
    assert_eq!(indent("", &base, LEVEL_1), own, "on the paragraph");
}

#[test]
fn the_direct_slots_win_over_the_style_ones() {
    let base = format!("{LIST}{IND}");
    assert_eq!(
        indent("", &base, &ind(r#"w:left="1500""#)),
        [Some(1500), None, None, Some(700)]
    );
    assert_eq!(
        indent("", &base, &ind(r#"w:hanging="200""#)),
        [Some(1000), None, None, Some(200)]
    );
}

/// L-INDCHARS (R-05, `sonda169.py`, `sonda169c.py`): a character is as wide
/// as the size of the default paragraph style, here 10 pt.
#[test]
fn a_direct_indent_in_characters_wins_over_its_twips() {
    let of = |slots: &str| indent("", "", &ind(slots));
    assert_eq!(
        of(r#"w:leftChars="300" w:left="100""#),
        [Some(600), None, None, None]
    );
    assert_eq!(
        of(r#"w:left="300" w:firstLineChars="200" w:firstLine="420""#),
        [Some(300), None, Some(400), None]
    );
    // The hanging part adds to the left one, whatever the twips say.
    assert_eq!(
        of(r#"w:leftChars="1" w:left="567" w:hangingChars="256" w:hanging="565""#),
        [Some(514), None, None, Some(512)]
    );
    assert_eq!(
        of(r#"w:left="800" w:hangingChars="200" w:hanging="300""#),
        [Some(400), None, None, Some(400)]
    );
    // Zero characters leave the twips.
    assert_eq!(
        of(r#"w:leftChars="0" w:left="600""#),
        [Some(600), None, None, None]
    );
}

/// L-INDCHARS (`sonda169b.py`, L4-090): in a list, zero characters
/// without their twips drop the slot of the level.
#[test]
fn zero_characters_drop_the_slot_of_the_level() {
    let style = ind(r#"w:left="720""#);
    let of = |slots: &str| indent("", &style, &format!("{LIST}{}", ind(slots)));
    assert_eq!(
        of(r#"w:leftChars="0" w:firstLineChars="0""#),
        [Some(720), None, Some(0), None]
    );
    assert_eq!(of(r#"w:leftChars="0""#), [Some(720), None, None, None]);
    assert_eq!(
        of(r#"w:firstLineChars="0""#),
        [Some(360), None, Some(0), None]
    );
    assert_eq!(
        of(r#"w:leftChars="0" w:firstLineChars="0" w:left="500""#),
        [Some(500), None, None, None]
    );
}

/// L-INDCHARS (`sonda493.py`, L2-17): the slot dropped from the level is
/// the one of the style, and a right indent keeps the level.
#[test]
fn zero_characters_give_the_first_line_back_to_the_style() {
    let of = |style: &str, slots: &str| indent("", &ind(style), &format!("{LIST}{}", ind(slots)));
    let zero = r#"w:firstLineChars="0""#;
    let first = r#"w:firstLineChars="200" w:firstLine="420""#;
    assert_eq!(of(first, zero), [Some(360), None, Some(420), None]);
    assert_eq!(
        of(first, r#"w:hangingChars="0""#),
        [Some(360), None, Some(420), None]
    );
    let hanging = r#"w:left="600" w:hanging="200""#;
    assert_eq!(of(hanging, zero), [Some(360), None, None, Some(200)]);
    assert_eq!(
        of(first, r#"w:right="150" w:firstLineChars="0""#),
        [Some(360), Some(150), None, None]
    );
    assert_eq!(
        of(
            hanging,
            r#"w:right="150" w:leftChars="0" w:firstLineChars="0""#
        ),
        [Some(600), Some(150), None, None]
    );
}

#[test]
fn an_indented_list_style_reads_the_missing_slots_below_it() {
    // `sonda463.py`; carrier L6-241.
    let left = ind(r#"w:left="1000""#);
    let first = ind(r#"w:firstLine="600""#);
    let both = [Some(1000), None, Some(600), None];
    assert_eq!(indent(&first, &format!("{LIST}{left}"), ""), both);
    assert_eq!(indent(&left, &format!("{LIST}{first}"), ""), both);
    // The indent of the paragraph asks for them too, whatever its slot.
    assert_eq!(indent(&first, LIST, &left), both);
    let right = ind(r#"w:right="500""#);
    let mut with_right = both;
    with_right[1] = Some(500);
    let base = ind(r#"w:left="1000" w:firstLine="600""#);
    assert_eq!(indent(&base, LIST, &right), with_right);
    // A style with the right side alone keeps the level, and so does a
    // paragraph that declares the list itself.
    let level = [Some(360), Some(500), None, None];
    assert_eq!(indent(&base, &format!("{LIST}{right}"), ""), level);
    let own = [Some(1000), None, None, None];
    assert_eq!(indent(&first, "", &format!("{LIST}{left}")), own);
}

#[test]
fn the_styles_merge_their_indents_slot_by_slot() {
    // L-INDMERGE (R-05, `sonda464.py`), without a list.
    let base = ind(r#"w:left="1000" w:firstLine="600" w:right="500""#);
    let of = |leaf: &str, direct: &str| indent(&base, &ind(leaf), direct);
    let left = [Some(720), Some(500), Some(600), None];
    assert_eq!(of(r#"w:left="720""#, ""), left);
    let right = [Some(1000), Some(300), Some(600), None];
    assert_eq!(of(r#"w:right="300""#, ""), right);
    // The first line and the hanging are one slot, for the paragraph too.
    let hanging = [Some(1000), Some(500), None, Some(300)];
    assert_eq!(of(r#"w:hanging="300""#, ""), hanging);
    assert_eq!(indent(&base, "", &ind(r#"w:hanging="300""#)), hanging);
    let flat = [Some(1000), Some(500), Some(0), None];
    assert_eq!(of(r#"w:firstLine="0""#, ""), flat);
}

#[test]
fn an_indented_paragraph_with_its_own_list_reads_the_style_where_the_level_is_zero() {
    // `sonda564.py` and `sonda565.py`: 420 cases (the real one is L5-104).
    let of = |list: &str, slots: &str| indent(IND, "", &format!("{list}{}", ind(slots)));
    let hung = [Some(1478), None, None, Some(700)];
    assert_eq!(of(LIST_3, r#"w:left="1478""#), hung);
    let shorter = [Some(1000), Some(300), None, Some(700)];
    assert_eq!(of(LIST_3, r#"w:right="300""#), shorter);
    let level = [Some(360), Some(300), None, None];
    assert_eq!(of(LIST, r#"w:right="300""#), level, "the level is not zero");
    let first = [Some(1000), None, Some(300), None];
    assert_eq!(of(LIST, r#"w:firstLine="300""#), first, "any level");
    let back = [Some(360), None, None, Some(200)];
    assert_eq!(of(LIST, r#"w:hanging="200""#), back);
    assert_eq!(indent(IND, "", LIST_3), [Some(0), None, None, None]);
    let bare = indent(IND, "", &format!("{LIST_3}<w:ind/>"));
    assert_eq!(bare, [Some(0), None, None, None]);
}
