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

//! The OMML math zone parser (I-02 amendment, 22 Nov 2026, T27a):
//! `m:oMath` becomes the typed tree of the minimum perimeter
//! (R-16 Q1) - text runs, fractions, superscripts, subscripts - and
//! the `m:oMathPara` wrapper is transparent (R-16 L9). The parser is
//! silent on math (pattern T21a): the out-of-perimeter constructs
//! are recorded on the zone for the engine walk, which owns the
//! honest `Feature::Math` reasons at the host paragraph. The no-op
//! vocabulary of R-16 L12 (`m:sty`, `w:rPr` inside `m:r`, `m:ctrlPr`
//! and the property containers) is counted, never a reason.

use quick_xml::events::Event;

use crate::error::ModelError;
use crate::math::{MathNode, MathZone};

use super::ParseContext;
use super::Scanner;
use super::run::collect_text;

/// The benign property containers of the math vocabulary (R-16 L12
/// and the property elements of the perimeter constructs). They
/// carry no layout meaning of their own; they nest one level
/// (`m:fPr` carries `m:ctrlPr`, `m:ctrlPr` carries `w:rPr`), so the
/// walker counts the container and descends into it - every element
/// seen is counted under its name as written, never silent.
const MATH_PROPS_CONTAINERS: &[&str] = &[
    "m:rPr",
    "m:fPr",
    "m:sSupPr",
    "m:sSubPr",
    "m:sSubSupPr",
    "m:ctrlPr",
    "m:oMathParaPr",
    "m:boxPr",
    // DOCX-NEW causa 17: the property containers of the four new
    // constructs (the L6-79 `m:func` shapes carry `m:funcPr` with a
    // `m:ctrlPr` inside - the container recorded as out-of-perimeter
    // and kept the whole zone honest).
    "m:funcPr",
    "m:sPrePr",
    "m:radPr",
    "m:groupChrPr",
];

/// Whether one element is a math property container.
fn is_math_props(name: &str) -> bool {
    MATH_PROPS_CONTAINERS.contains(&name)
}

/// Parse one `m:oMath` (I-02 amendment): the zone whose `Start` (or
/// `Empty`) was just read. A self-closing element is an empty zone.
pub(crate) fn parse_math_zone(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
) -> Result<MathZone, ModelError> {
    let mut zone = MathZone::default();
    if !empty {
        zone.nodes = parse_math_nodes(scanner, context, "m:oMath", &mut zone)?;
    }
    Ok(zone)
}

/// Parse the children of one structural math element - the zone
/// root, `m:num`, `m:den`, `m:e`, `m:sup`, `m:sub` - and return the
/// collected constructs in document order. The in-perimeter
/// constructs build the list; the benign property containers are
/// counted and consumed; anything else is a construct outside the
/// perimeter (R-16 Q1): its name is recorded on the zone
/// (deduplicated, first-encounter order) and its subtree consumed -
/// the engine walk owns the reason, the parser stays silent.
fn parse_math_nodes(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    closing: &str,
    zone: &mut MathZone,
) -> Result<Vec<MathNode>, ModelError> {
    let mut nodes = Vec::new();
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    "m:r" => {
                        if let Some(node) = parse_math_run(scanner, context, empty, zone)? {
                            nodes.push(node);
                        }
                    }
                    "m:f" => {
                        let (num, den) = parse_math_fraction(scanner, context, empty, zone)?;
                        nodes.push(MathNode::Fraction { num, den });
                    }
                    "m:sSup" => {
                        let (base, sup) = parse_math_script(scanner, context, empty, zone, true)?;
                        nodes.push(MathNode::Sup { base, sup });
                    }
                    "m:sSub" => {
                        let (base, sub) = parse_math_script(scanner, context, empty, zone, false)?;
                        nodes.push(MathNode::Sub { base, sub });
                    }
                    "m:sSubSup" => {
                        // T29: the combined script - `m:e` base plus
                        // BOTH sides; a missing side is an empty list
                        // (the single-side shapes degenerate to their
                        // own constructs, never here).
                        let (base, sub, sup) =
                            parse_math_script_pair(scanner, context, empty, zone, "m:sSubSup")?;
                        nodes.push(MathNode::SubSup { base, sub, sup });
                    }
                    "m:d" => {
                        // T29 + L-DMULTIE: the delimiter group - the
                        // `m:dPr` begChr/endChr/sepChr overrides
                        // (defaults "(", ")" and "|"; an empty value
                        // suppresses the side) plus every `m:e`
                        // element in document order.
                        let (elems, beg, end, sep) =
                            parse_math_delimiter(scanner, context, empty, zone)?;
                        nodes.push(MathNode::Delim {
                            elems,
                            beg,
                            end,
                            sep,
                        });
                    }
                    "m:nary" => {
                        // T29: the n-ary operator - the
                        // `m:naryPr/m:chr` glyph (the integral by
                        // default), the sub/sup limits and the base.
                        let (op, sub, sup, base) = parse_math_nary(scanner, context, empty, zone)?;
                        nodes.push(MathNode::Nary { op, sub, sup, base });
                    }
                    "m:m" => {
                        // T29: the matrix - the `m:mr` rows of `m:e`
                        // cells; the `m:mPr` alignment properties are
                        // benign.
                        let rows = parse_math_matrix(scanner, context, empty, zone)?;
                        nodes.push(MathNode::Matrix { rows });
                    }
                    "m:eqArr" => {
                        // T29: the equation array - one `m:e`
                        // equation per row; the `m:eqArrPr`
                        // properties are benign.
                        let rows = parse_math_eqarr(scanner, context, empty, zone)?;
                        nodes.push(MathNode::EqArr { rows });
                    }
                    "m:limLow" => {
                        // T29: the lower limit - the `m:e` base with
                        // its `m:lim` below.
                        let (base, lim) =
                            parse_math_limlow(scanner, context, empty, zone, "m:limLow")?;
                        nodes.push(MathNode::LimLow { base, lim });
                    }
                    "m:limUpp" => {
                        // T29b: the upper limit - the `m:e` base
                        // with its `m:lim` above (the mirror of
                        // `m:limLow`).
                        let (base, lim) =
                            parse_math_limlow(scanner, context, empty, zone, "m:limUpp")?;
                        nodes.push(MathNode::LimUpp { base, lim });
                    }
                    "m:box" => {
                        // T29b: the grouping box is TRANSPARENT (the
                        // LO probe renders the wrapped content at
                        // byte-identical positions with and without
                        // it): its `m:e` children join the tree in
                        // document order, the `m:boxPr` properties
                        // (m:opEmu) count as benign.
                        let boxed = parse_math_box(scanner, context, empty, zone)?;
                        nodes.extend(boxed);
                    }
                    "m:acc" => {
                        // T29: the accent - the `m:e` base with its
                        // `m:accPr/m:chr` glyph above.
                        let (base, chr) = parse_math_acc(scanner, context, empty, zone)?;
                        nodes.push(MathNode::Acc { base, chr });
                    }
                    // DOCX-NEW causa 17 (OMML-RESTANTI): the radical,
                    // the function, the group character and the
                    // pre-script pair join the perimeter - the laws
                    // measured in `verbale-c17-passo0.md`.
                    "m:rad" => {
                        let (deg, base) = parse_math_radical(scanner, context, empty, zone)?;
                        nodes.push(MathNode::Radical { deg, base });
                    }
                    "m:func" => {
                        let (name, base) = parse_math_named_pair(
                            scanner, context, empty, zone, "m:func", "m:fName",
                        )?;
                        nodes.push(MathNode::Func { name, base });
                    }
                    "m:groupChr" => {
                        let (base, chr, pos_top) =
                            parse_math_groupchr(scanner, context, empty, zone)?;
                        nodes.push(MathNode::GroupChr { base, chr, pos_top });
                    }
                    "m:sPre" => {
                        let (base, sub, sup) =
                            parse_math_script_pair(scanner, context, empty, zone, "m:sPre")?;
                        nodes.push(MathNode::SPre { base, sub, sup });
                    }
                    name if is_math_props(name) => {
                        context.note_skipped(name);
                        parse_math_props(scanner, context, empty, name)?;
                    }
                    name => {
                        record_out_of_perimeter(zone, name);
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == closing => break,
            Event::Eof => return Err(scanner.xml_error()),
            // Whitespace between the constructs.
            _ => {}
        }
    }
    Ok(nodes)
}

/// Parse one `m:r` (the text run of the zone): its `m:t` children
/// concatenate into one `TextRun` (R-13 par. 3 - the same character
/// data law as `w:t`, entities unescaped, no trimming); the `w:rPr`
/// and the math property containers are no-ops (R-16 L12), counted
/// and consumed. L-SCR-DOUBLESTRUCK: a run whose own `m:rPr`
/// declares `m:scr m:val="double-struck"` builds a
/// `DoubleStruckRun` instead (the engine owns the character map).
fn parse_math_run(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<Option<MathNode>, ModelError> {
    let mut text: Option<String> = None;
    let mut double_struck = false;
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:t" => {
                            if !empty {
                                let value = collect_text(scanner, "m:t")?;
                                text.get_or_insert_with(String::new).push_str(&value);
                            }
                        }
                        "w:rPr" => {
                            context.note_skipped("w:rPr");
                            scanner.skip_content(empty)?;
                        }
                        "m:rPr" => {
                            // L-SCR-DOUBLESTRUCK: the run's own
                            // property container carries the `m:scr`
                            // script declaration - the one script the
                            // law reads (double-struck). The container
                            // stays counted under its name (R-16 L12:
                            // every element seen is counted, never
                            // silent) and its children keep the
                            // benign-container law.
                            context.note_skipped("m:rPr");
                            if !empty {
                                double_struck |= parse_math_run_props(scanner, context)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:r" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(text.map(|text| {
        if double_struck {
            MathNode::DoubleStruckRun(text)
        } else {
            MathNode::TextRun(text)
        }
    }))
}

/// The `m:rPr` children of one run (L-SCR-DOUBLESTRUCK): every
/// element counted under its name as written (the benign-container
/// law), with the `m:scr` script declaration read - `true` only for
/// the double-struck value, the one script LibreOffice maps at the
/// character level (the p3-scr probe).
fn parse_math_run_props(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
) -> Result<bool, ModelError> {
    let mut double_struck = false;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    "m:scr" => {
                        if let Some(value) = scanner.attribute(&element, "m:val").ok().flatten() {
                            double_struck |= value == "double-struck";
                        }
                        context.note_skipped("m:scr");
                        scanner.skip_content(empty)?;
                    }
                    name if is_math_props(name) => {
                        context.note_skipped(name);
                        parse_math_props(scanner, context, empty, name)?;
                    }
                    name => {
                        context.note_skipped(name);
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == "m:rPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(double_struck)
}

/// Parse one `m:f` (fraction): the `m:num` and `m:den` children are
/// construct lists; a missing side is an empty list (tolerant, the
/// well-formed documents always carry both). The `m:fPr` property
/// container is a no-op.
fn parse_math_fraction(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<(Vec<MathNode>, Vec<MathNode>), ModelError> {
    let mut num = Vec::new();
    let mut den = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:num" => {
                            if !empty {
                                num = parse_math_nodes(scanner, context, "m:num", zone)?;
                            }
                        }
                        "m:den" => {
                            if !empty {
                                den = parse_math_nodes(scanner, context, "m:den", zone)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:f" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((num, den))
}

/// Parse one `m:sSup` or `m:sSub` (script structure): the `m:e` base
/// and the `m:sup`/`m:sub` side are construct lists; a missing side
/// is an empty list. The `m:sSupPr`/`m:sSubPr` property containers
/// are no-ops.
fn parse_math_script(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
    sup_not_sub: bool,
) -> Result<(Vec<MathNode>, Vec<MathNode>), ModelError> {
    let closing = if sup_not_sub { "m:sSup" } else { "m:sSub" };
    let side_tag = if sup_not_sub { "m:sup" } else { "m:sub" };
    let mut base = Vec::new();
    let mut side = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            if !empty {
                                base = parse_math_nodes(scanner, context, "m:e", zone)?;
                            }
                        }
                        tag if tag == side_tag => {
                            if !empty {
                                side = parse_math_nodes(scanner, context, side_tag, zone)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == closing => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((base, side))
}

/// Parse one `m:sSubSup` (T29): the `m:e` base plus the `m:sub` and
/// `m:sup` sides, all construct lists; a missing side is an empty
/// list. The property containers are no-ops.
/// The three construct lists of `m:sSubSup`: base, sub, sup.
type ScriptPair = (Vec<MathNode>, Vec<MathNode>, Vec<MathNode>);

fn parse_math_script_pair(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
    closing: &str,
) -> Result<ScriptPair, ModelError> {
    let mut base = Vec::new();
    let mut sub = Vec::new();
    let mut sup = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            if !empty {
                                base = parse_math_nodes(scanner, context, "m:e", zone)?;
                            }
                        }
                        "m:sub" => {
                            if !empty {
                                sub = parse_math_nodes(scanner, context, "m:sub", zone)?;
                            }
                        }
                        "m:sup" => {
                            if !empty {
                                sup = parse_math_nodes(scanner, context, "m:sup", zone)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == closing => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((base, sub, sup))
}

/// The `m:d` shape (T29 + L-DMULTIE): every `m:e` element's
/// constructs in document order, then the begChr/endChr/sepChr
/// characters.
type DelimParts = (Vec<Vec<MathNode>>, String, String, String);

/// Parse one `m:d` (T29 + L-DMULTIE): the `m:dPr` property container
/// carries the `begChr`/`endChr`/`sepChr` overrides (defaults "(",
/// ")" and "|"; an empty value suppresses the side - and the
/// separator - ECMA-376) and every `m:e` child is a construct list,
/// in document order. The single-`m:e` documents of the old
/// perimeter keep exactly one element; the multi-`m:e` shapes (the
/// pandoc conditionals, L6-239) carry their alternatives as
/// siblings.
fn parse_math_delimiter(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<DelimParts, ModelError> {
    let mut elems = Vec::new();
    let mut beg = "(".to_owned();
    let mut end = ")".to_owned();
    // L-DMULTIE: the separator default is the pipe, also without a
    // declaration (ECMA-376; the golden renders '|' on the 39
    // multi-e zones of L6-239 whose dPr declares nothing).
    let mut sep = "|".to_owned();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            if !empty {
                                elems.push(parse_math_nodes(scanner, context, "m:e", zone)?);
                            }
                        }
                        "m:dPr" => {
                            if !empty {
                                let (b, e, s) = parse_math_delim_props(scanner, context, zone)?;
                                if let Some(b) = b {
                                    beg = b;
                                }
                                if let Some(e) = e {
                                    end = e;
                                }
                                if let Some(s) = s {
                                    sep = s;
                                }
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:d" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((elems, beg, end, sep))
}

/// The `m:dPr` overrides: begChr, endChr, sepChr.
type DelimProps = (Option<String>, Option<String>, Option<String>);

/// The `m:dPr` children: `begChr`/`endChr`/`sepChr` carry the
/// delimiter characters (the `m:val` attribute; an empty string
/// suppresses the side - and the separator). Everything else is a
/// benign property, counted and consumed.
fn parse_math_delim_props(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    zone: &mut MathZone,
) -> Result<DelimProps, ModelError> {
    let mut beg = None;
    let mut end = None;
    let mut sep = None;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    "m:begChr" => {
                        beg = Some(
                            scanner
                                .attribute(&element, "m:val")
                                .ok()
                                .flatten()
                                .unwrap_or_default(),
                        );
                        if !empty {
                            scanner.skip_content(false)?;
                        }
                    }
                    "m:endChr" => {
                        end = Some(
                            scanner
                                .attribute(&element, "m:val")
                                .ok()
                                .flatten()
                                .unwrap_or_default(),
                        );
                        if !empty {
                            scanner.skip_content(false)?;
                        }
                    }
                    // L-DMULTIE: the separator character leaves the
                    // benign list - the multi-e law reads it (the
                    // explicit `","` of the p2-multie probe renders
                    // "(a,b)"). An absent `m:val` suppresses it.
                    "m:sepChr" => {
                        sep = Some(
                            scanner
                                .attribute(&element, "m:val")
                                .ok()
                                .flatten()
                                .unwrap_or_default(),
                        );
                        if !empty {
                            scanner.skip_content(false)?;
                        }
                    }
                    // The remaining dPr children (m:grow) are benign
                    // properties of the perimeter shape - counted,
                    // never a reason.
                    "m:grow" => {
                        context.note_skipped("m:dPr child");
                        scanner.skip_content(empty)?;
                    }
                    name if is_math_props(name) => {
                        context.note_skipped(name);
                        parse_math_props(scanner, context, empty, name)?;
                    }
                    name => {
                        record_out_of_perimeter(zone, name);
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == "m:dPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok((beg, end, sep))
}

/// Parse one `m:rad` (DOCX-NEW causa 17): the optional `m:deg`
/// degree (`m:radPr/m:degHide` suppresses it - the plain square
/// root) and the `m:e` base, both construct lists. The `m:radPr`
/// property container is consumed here (it carries the degHide
/// attribute).
fn parse_math_radical(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<(Option<Vec<MathNode>>, Vec<MathNode>), ModelError> {
    let mut deg = None;
    let mut deg_hide = false;
    let mut base = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:radPr" => {
                            // The property container's children: the
                            // `m:degHide` flag (an OnOff value on the
                            // child itself; absent value = true). The
                            // flag is evaluated after the loop - the
                            // property container precedes `m:deg` in
                            // document order.
                            if !empty {
                                loop {
                                    let event = scanner.next()?;
                                    let empty = matches!(event, Event::Empty(_));
                                    match event {
                                        Event::Start(element) | Event::Empty(element) => {
                                            context.count_rsid_attributes(&element);
                                            match element.name().as_ref() {
                                                "m:degHide" => {
                                                    if scanner
                                                        .attribute(&element, "m:val")?
                                                        .as_deref()
                                                        .is_some_and(|value| {
                                                            value != "0" && value != "false"
                                                        })
                                                        || scanner
                                                            .attribute(&element, "m:val")?
                                                            .is_none()
                                                    {
                                                        deg_hide = true;
                                                    }
                                                    if !empty {
                                                        scanner.skip_content(false)?;
                                                    }
                                                }
                                                name if is_math_props(name) => {
                                                    context.note_skipped(name);
                                                    parse_math_props(
                                                        scanner, context, empty, name,
                                                    )?;
                                                }
                                                name => {
                                                    record_out_of_perimeter(zone, name);
                                                    scanner.skip_content(empty)?;
                                                }
                                            }
                                        }
                                        Event::End(element)
                                            if element.name().as_ref() == "m:radPr" =>
                                        {
                                            break;
                                        }
                                        Event::Eof => return Err(scanner.xml_error()),
                                        _ => {}
                                    }
                                }
                            }
                        }
                        "m:deg" => {
                            if !empty {
                                let nodes = parse_math_nodes(scanner, context, "m:deg", zone)?;
                                if !nodes.is_empty() {
                                    deg = Some(nodes);
                                }
                            }
                        }
                        "m:e" => {
                            if !empty {
                                base = parse_math_nodes(scanner, context, "m:e", zone)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:rad" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    if deg_hide {
        deg = None;
    }
    Ok((deg, base))
}

/// Parse one named-pair construct - `m:func` (`m:fName` + `m:e`,
/// DOCX-NEW causa 17): the property containers are no-ops, both
/// sides construct lists, a missing side empty.
fn parse_math_named_pair(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
    closing: &str,
    first_tag: &str,
) -> Result<(Vec<MathNode>, Vec<MathNode>), ModelError> {
    let mut first = Vec::new();
    let mut base = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        tag if tag == first_tag => {
                            if !empty {
                                first = parse_math_nodes(scanner, context, first_tag, zone)?;
                            }
                        }
                        "m:e" => {
                            if !empty {
                                base = parse_math_nodes(scanner, context, "m:e", zone)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == closing => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((first, base))
}

/// Parse one `m:groupChr` (DOCX-NEW causa 17): the `m:groupChrPr`
/// property container carries the `m:chr` glyph (U+23DF by default)
/// and the `m:pos` placement (top/bot, bot by default); the `m:e`
/// group is a construct list.
fn parse_math_groupchr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<(Vec<MathNode>, String, bool), ModelError> {
    let mut chr = "\u{23df}".to_owned();
    let mut pos_top = false;
    let mut base = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:groupChrPr" => loop {
                            let event = scanner.next()?;
                            let empty = matches!(event, Event::Empty(_));
                            match event {
                                Event::Start(element) | Event::Empty(element) => {
                                    context.count_rsid_attributes(&element);
                                    match element.name().as_ref() {
                                        "m:chr" => {
                                            chr = scanner
                                                .attribute(&element, "m:val")
                                                .ok()
                                                .flatten()
                                                .unwrap_or_else(|| chr.clone());
                                            if !empty {
                                                scanner.skip_content(false)?;
                                            }
                                        }
                                        "m:pos" => {
                                            pos_top = scanner
                                                .attribute(&element, "m:val")
                                                .ok()
                                                .flatten()
                                                .is_some_and(|value| value == "top");
                                            if !empty {
                                                scanner.skip_content(false)?;
                                            }
                                        }
                                        name if is_math_props(name) => {
                                            context.note_skipped(name);
                                            parse_math_props(scanner, context, empty, name)?;
                                        }
                                        name => {
                                            record_out_of_perimeter(zone, name);
                                            scanner.skip_content(empty)?;
                                        }
                                    }
                                }
                                Event::End(element)
                                    if element.name().as_ref() == "m:groupChrPr" =>
                                {
                                    break;
                                }
                                Event::Eof => return Err(scanner.xml_error()),
                                _ => {}
                            }
                        },
                        "m:e" => {
                            if !empty {
                                base = parse_math_nodes(scanner, context, "m:e", zone)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:groupChr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((base, chr, pos_top))
}

/// Parse one `m:nary` (T29): the `m:naryPr/m:chr` operator glyph
/// (the integral by default), the `m:sub`/`m:sup` limits and the
/// `m:e` base - all construct lists, a missing side empty.
/// The `m:nary` shape: the operator glyph, the two limits, the base.
type NaryParts = (String, Vec<MathNode>, Vec<MathNode>, Vec<MathNode>);

fn parse_math_nary(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<NaryParts, ModelError> {
    let mut op = "\u{222b}".to_owned();
    let mut sub = Vec::new();
    let mut sup = Vec::new();
    let mut base = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            if !empty {
                                base = parse_math_nodes(scanner, context, "m:e", zone)?;
                            }
                        }
                        "m:sub" => {
                            if !empty {
                                sub = parse_math_nodes(scanner, context, "m:sub", zone)?;
                            }
                        }
                        "m:sup" => {
                            if !empty {
                                sup = parse_math_nodes(scanner, context, "m:sup", zone)?;
                            }
                        }
                        "m:naryPr" => {
                            if !empty {
                                op = parse_math_nary_props(scanner, context, zone)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:nary" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((op, sub, sup, base))
}

/// The `m:naryPr` children: `m:chr` carries the operator character
/// (the `m:val` attribute); everything else is a benign property,
/// counted and consumed.
fn parse_math_nary_props(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    zone: &mut MathZone,
) -> Result<String, ModelError> {
    let mut op = None;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    "m:chr" => {
                        op = Some(
                            scanner
                                .attribute(&element, "m:val")
                                .ok()
                                .flatten()
                                .unwrap_or_default(),
                        );
                        if !empty {
                            scanner.skip_content(false)?;
                        }
                    }
                    // The remaining naryPr children (m:limLoc,
                    // m:subHide, m:supHide, m:grow) are benign
                    // properties of the perimeter shape - counted,
                    // never a reason. DOCX-NEW causa 17: the grow
                    // flag is GEOMETRICALLY INERT in LO (the A/B
                    // probe on L6-82 - 24/24 identical rows with and
                    // without it) but the T29 list missed it, so the
                    // flag kept nine carriers' whole zones honest.
                    "m:limLoc" | "m:subHide" | "m:supHide" | "m:grow" => {
                        context.note_skipped("m:naryPr child");
                        scanner.skip_content(empty)?;
                    }
                    name if is_math_props(name) => {
                        context.note_skipped(name);
                        parse_math_props(scanner, context, empty, name)?;
                    }
                    name => {
                        record_out_of_perimeter(zone, name);
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == "m:naryPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(op.unwrap_or_else(|| "\u{222b}".to_owned()))
}

/// Parse one `m:m` (T29): the `m:mr` rows, each a vector of `m:e`
/// cells (construct lists). The `m:mPr` alignment properties are
/// benign, counted and consumed.
fn parse_math_matrix(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<Vec<Vec<Vec<MathNode>>>, ModelError> {
    let mut rows: Vec<Vec<Vec<MathNode>>> = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:mr" => {
                            let cells = parse_math_matrix_row(scanner, context, empty, zone)?;
                            rows.push(cells);
                        }
                        "m:mPr" => {
                            context.note_skipped("m:mPr");
                            scanner.skip_content(empty)?;
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:m" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(rows)
}

/// One `m:mr` row: its `m:e` cells in order.
fn parse_math_matrix_row(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<Vec<Vec<MathNode>>, ModelError> {
    let mut cells = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            let cell = if empty {
                                Vec::new()
                            } else {
                                parse_math_nodes(scanner, context, "m:e", zone)?
                            };
                            cells.push(cell);
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:mr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(cells)
}

/// Parse one `m:eqArr` (T29): one `m:e` equation per row. The
/// `m:eqArrPr` properties are benign, counted and consumed.
fn parse_math_eqarr(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<Vec<Vec<MathNode>>, ModelError> {
    let mut rows: Vec<Vec<MathNode>> = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            let row = if empty {
                                Vec::new()
                            } else {
                                parse_math_nodes(scanner, context, "m:e", zone)?
                            };
                            rows.push(row);
                        }
                        "m:eqArrPr" => {
                            context.note_skipped("m:eqArrPr");
                            scanner.skip_content(empty)?;
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:eqArr" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(rows)
}

/// Parse one `m:limLow` (T29) or `m:limUpp` (T29b): the `m:e` base
/// with its `m:lim` on the opposite side; the `m:limLowPr` /
/// `m:limUppPr` properties are benign.
fn parse_math_limlow(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
    closing: &str,
) -> Result<(Vec<MathNode>, Vec<MathNode>), ModelError> {
    let mut base = Vec::new();
    let mut lim = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            if !empty {
                                base = parse_math_nodes(scanner, context, "m:e", zone)?;
                            }
                        }
                        "m:lim" => {
                            if !empty {
                                lim = parse_math_nodes(scanner, context, "m:lim", zone)?;
                            }
                        }
                        "m:limLowPr" | "m:limUppPr" => {
                            context.note_skipped(element.name().as_ref());
                            scanner.skip_content(empty)?;
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == closing => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((base, lim))
}

/// Parse one `m:box` (T29b): the transparent grouping wrapper. Its
/// `m:e` children join the caller's list in document order; the
/// `m:boxPr` properties (m:opEmu and friends) count as benign.
fn parse_math_box(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<Vec<MathNode>, ModelError> {
    let mut nodes = Vec::new();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            if !empty {
                                nodes.extend(parse_math_nodes(scanner, context, "m:e", zone)?);
                            }
                        }
                        "m:boxPr" => {
                            context.note_skipped("m:boxPr");
                            parse_math_props(scanner, context, empty, "m:boxPr")?;
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:box" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok(nodes)
}

/// Parse one `m:acc` (T29): the `m:accPr/m:chr` accent glyph (the
/// combining circumflex by default) and the `m:e` base.
fn parse_math_acc(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    zone: &mut MathZone,
) -> Result<(Vec<MathNode>, String), ModelError> {
    let mut base = Vec::new();
    let mut chr = "\u{302}".to_owned();
    if !empty {
        loop {
            let event = scanner.next()?;
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(element) | Event::Empty(element) => {
                    context.count_rsid_attributes(&element);
                    match element.name().as_ref() {
                        "m:e" => {
                            if !empty {
                                base = parse_math_nodes(scanner, context, "m:e", zone)?;
                            }
                        }
                        "m:accPr" => {
                            if !empty {
                                chr = parse_math_acc_props(scanner, context, zone)?;
                            }
                        }
                        name if is_math_props(name) => {
                            context.note_skipped(name);
                            parse_math_props(scanner, context, empty, name)?;
                        }
                        name => {
                            record_out_of_perimeter(zone, name);
                            scanner.skip_content(empty)?;
                        }
                    }
                }
                Event::End(element) if element.name().as_ref() == "m:acc" => break,
                Event::Eof => return Err(scanner.xml_error()),
                _ => {}
            }
        }
    }
    Ok((base, chr))
}

/// The `m:accPr` children: `m:chr` carries the accent character.
fn parse_math_acc_props(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    zone: &mut MathZone,
) -> Result<String, ModelError> {
    let mut chr = None;
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    "m:chr" => {
                        chr = Some(
                            scanner
                                .attribute(&element, "m:val")
                                .ok()
                                .flatten()
                                .unwrap_or_default(),
                        );
                        if !empty {
                            scanner.skip_content(false)?;
                        }
                    }
                    name if is_math_props(name) => {
                        context.note_skipped(name);
                        parse_math_props(scanner, context, empty, name)?;
                    }
                    name => {
                        record_out_of_perimeter(zone, name);
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == "m:accPr" => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(chr.unwrap_or_else(|| "\u{302}".to_owned()))
}

/// Parse the children of one benign property container (R-16 L12):
/// every element seen is counted under its name as written and its
/// subtree consumed; a nested container (`m:ctrlPr` inside `m:fPr`)
/// is descended the same way. Never a reason, never silent.
fn parse_math_props(
    scanner: &mut Scanner<'_>,
    context: &mut ParseContext,
    empty: bool,
    closing: &str,
) -> Result<(), ModelError> {
    if empty {
        return Ok(());
    }
    loop {
        let event = scanner.next()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(element) | Event::Empty(element) => {
                context.count_rsid_attributes(&element);
                match element.name().as_ref() {
                    name if is_math_props(name) => {
                        context.note_skipped(name);
                        parse_math_props(scanner, context, empty, name)?;
                    }
                    name => {
                        context.note_skipped(name);
                        scanner.skip_content(empty)?;
                    }
                }
            }
            Event::End(element) if element.name().as_ref() == closing => break,
            Event::Eof => return Err(scanner.xml_error()),
            _ => {}
        }
    }
    Ok(())
}

/// Record one out-of-perimeter construct name on the zone:
/// deduplicated, first-encounter order (the engine walk owns the
/// honest `Feature::Math` reason, once per kind - pattern T21a).
fn record_out_of_perimeter(zone: &mut MathZone, name: &str) {
    if !zone.unsupported.iter().any(|found| found == name) {
        zone.unsupported.push(name.to_owned());
    }
}
