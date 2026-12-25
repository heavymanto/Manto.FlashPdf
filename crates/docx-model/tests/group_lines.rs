// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the law L-WPG-LINES (verbale `TMP\l-wpg-lines\`): a
//! textless `wps:wsp` member of a `wpg:wgp` group whose geometry is a
//! `a:custGeom` open path (`a:moveTo` + `a:lnTo`) with a solid `a:ln`
//! stroke enters the vocabulary as `RunContent::WpgLine`. Its points
//! are carried already in the anchor frame of the group, in twips
//! (the group transform of the L-GROUP-IMG law, the same arithmetic
//! that places the group's pics), so the engine receives absolute
//! geometry and never learns the group.
//!
//! The carrier is L5-227: the group ext = chExt x 1 (identity
//! transform) and the members are 10772 child units wide, 0 high.

mod common;

use common::{PACKAGE_RELS, zip_bytes};
use docx_model::parse;
use docx_model::{Block, Document, RunContent};
use ooxml_pkg::Package;

const WPG_URI: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup";

/// Three verbatim-shaped line members under one group, the L5-227
/// shape (`custGeom` open path, `a:ln` black `w=7239`, `noFill`).
/// The group ext is 6847205 x 43815 EMU over a chExt of 10783 x 69:
/// the member at child y=6 lands at anchor top + 6 x (43815/69).
fn lines_couple() -> String {
    let member = |id: u32, off_y: i64, cx: i64| {
        format!(
            concat!(
                r#"<wpg:grpSp><wpg:cNvPr id="{id}" name="Group {id}"/><wpg:cNvGrpSpPr/>"#,
                r#"<wpg:grpSpPr><a:xfrm><a:off x="6" y="{oy}"/><a:ext cx="{cx}" cy="2"/>"#,
                r#"<a:chOff x="6" y="{oy}"/><a:chExt cx="{cx}" cy="2"/></a:xfrm></wpg:grpSpPr>"#,
                r#"<wps:wsp><wps:cNvPr id="{pid}" name="Freeform {pid}"/><wps:cNvSpPr/>"#,
                r#"<wps:spPr bwMode="auto"><a:xfrm><a:off x="6" y="{oy}"/><a:ext cx="{cx}" cy="2"/></a:xfrm>"#,
                r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>"#,
                r#"<a:pathLst><a:path w="{cx}"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>"#,
                r#"<a:lnTo><a:pt x="{last}" y="0"/></a:lnTo></a:path></a:pathLst></a:custGeom>"#,
                r#"<a:noFill/><a:ln w="7239"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
                // The L5-227 members carry an `a:extLst` AFTER the
                // line - its `a:ext uri` element (the hiddenFill
                // extension) is the REGRESSION PIN of the extent law:
                // an `a:ext` without `cx`/`cy` never zeroes the box.
                r#"<a:extLst><a:ext uri="{{909E8E84-426E-40DD-AFC4-6F175D3DCCD1}}">"#,
                r#"<a14:hiddenFill xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main">"#,
                r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a14:hiddenFill>"#,
                r#"</a:ext></a:extLst>"#,
                r#"</wps:spPr><wps:bodyPr/></wps:wsp></wpg:grpSp>"#,
            ),
            id = id,
            pid = id + 1,
            oy = off_y,
            cx = cx,
            last = cx - 1,
        )
    };
    format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
            r#" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">"#,
            r#"<mc:Choice Requires="wpg"><w:drawing>"#,
            r#"<wp:anchor behindDoc="1" distT="0" distB="0" distL="0" distR="0" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="page"><wp:posOffset>1000000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="6847205" cy="43815"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Group 1"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"<a:graphic><a:graphicData uri="{uri}">"#,
            r#"<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm>"#,
            r#"<a:off x="0" y="0"/><a:ext cx="6847205" cy="43815"/>"#,
            r#"<a:chOff x="0" y="0"/><a:chExt cx="10783" cy="69"/>"#,
            r#"</a:xfrm></wpg:grpSpPr>{m1}{m2}{m3}</wpg:wgp></a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></mc:Choice>"#,
            r#"</mc:AlternateContent>"#,
        ),
        uri = WPG_URI,
        m1 = member(10, 6, 10772),
        m2 = member(20, 63, 10772),
        m3 = member(30, 30, 5000),
    )
}

fn parse_lines() -> Document {
    parse_couple(&lines_couple())
}

fn parse_couple(couple: &str) -> Document {
    let body = format!(r#"<w:p><w:r>{couple}</w:r></w:p>"#);
    let document = common::wrap_body(&body);
    let entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", common::CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", document.as_bytes()),
    ];
    let package = Package::from_bytes(&zip_bytes(&entries)).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn first_paragraph_lines(document: &Document) -> Vec<&docx_model::WpgLine> {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::WpgLine(line) => Some(line),
            _ => None,
        })
        .collect()
}

#[test]
fn every_textless_custgeom_member_enters_as_a_wpg_line() {
    let document = parse_lines();
    assert_eq!(first_paragraph_lines(&document).len(), 3);
}

#[test]
fn a_line_member_carries_its_path_in_anchor_twips() {
    let document = parse_lines();
    let lines = first_paragraph_lines(&document);
    // Member 1: child width 10772 over chExt 10783 scales the
    // anchor width 6847205 EMU; the line runs its full width.
    let first = lines[0];
    assert_eq!(first.subpaths.len(), 1);
    let subpath = &first.subpaths[0];
    assert_eq!(subpath.len(), 2);
    assert_eq!(subpath[0].0, 0);
    assert!(
        subpath[1].0 > 10_000,
        "the segment spans the group width: {subpath:?}"
    );
    assert_eq!(first.stroke_hex.as_deref(), Some("000000"));
}

#[test]
fn a_line_member_keeps_its_stroke_width_in_twips() {
    let document = parse_lines();
    let lines = first_paragraph_lines(&document);
    // a:ln w=7239 EMU / 635 = 11.4 tw.
    assert_eq!(lines[0].stroke_width_tw, 11);
}

#[test]
fn a_member_whose_line_is_off_draws_no_line() {
    // L5-170 (L-VMLGROUPINK): Word keeps the colour of a line that is
    // off in the `hiddenLine` extension.
    let off = lines_couple()
        .replace(
            r#"<a:ln w="7239"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
            "<a:ln><a:noFill/></a:ln>",
        )
        .replace("hiddenFill", "hiddenLine");
    assert!(first_paragraph_lines(&parse_couple(&off)).is_empty());
}

#[test]
fn the_extensions_do_not_colour_the_line() {
    let hidden = lines_couple().replace(
        r#"</a:solidFill></a:ln><a:extLst>"#,
        r#"</a:solidFill><a:extLst><a:ext uri="x"><a:srgbClr val="FF0000"/></a:ext></a:extLst></a:ln><a:extLst>"#,
    );
    let document = parse_couple(&hidden);
    assert_eq!(
        first_paragraph_lines(&document)[0].stroke_hex.as_deref(),
        Some("000000")
    );
}
