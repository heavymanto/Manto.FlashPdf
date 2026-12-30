// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3 only, as published
// by the Free Software Foundation. See the GNU Affero General Public
// License for more details. You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the painted `wps:wsp` connector (L-CONNECTOR-PAINT, the
//! paint of the served primitive of L-CONNECTOR-MAP2): the connector is
//! a freeform of the painted channel - one open two-point subpath
//! stroked in the `a:ln` colour and width (the segment), plus one
//! closed triangle filled in the same colour when the `a:tailEnd` draws
//! a head. The measured law (verbale `TMP\l-connector-map2\verbale-round2.md`):
//! the ink is accent1 solid (79,129,189), the body 2.5 pt, the head a
//! triangle of 5.9 pt base. A connector the paint cannot place keeps an
//! honest reason, never a silent drop.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const W_NS_STYLES: &str = support::W_NS;

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        W_NS_STYLES
    )
}

fn compose(spec: DocxSpec, dir: &TempDir) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// A vertical connector (cx=0) of 317500 EMU (25 pt) at the page
/// anchor (1000000 EMU = 1575 tw from the column, 2000000 EMU = 3150 tw
/// from the paragraph), a:ln 32512 EMU (2.56 pt = 51 tw), accent1 solid,
/// a triangle tail.
const CONNECTOR_WSP: &str = concat!(
    r#"<mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>"#,
    r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
    r#"<wp:simplePos x="0" y="0"/>"#,
    r#"<wp:positionH relativeFrom="page"><wp:posOffset>1000000</wp:posOffset></wp:positionH>"#,
    r#"<wp:positionV relativeFrom="page"><wp:posOffset>2000000</wp:posOffset></wp:positionV>"#,
    r#"<wp:extent cx="0" cy="317500"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/>"#,
    r#"<wp:docPr id="1" name="Straight Arrow Connector 1"/><wp:cNvGraphicFramePr/>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
    r#"<wps:wsp><wps:cNvCnPr/>"#,
    r#"<wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="317500"/></a:xfrm>"#,
    r#"<a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom>"#,
    r#"<a:ln w="32512"><a:solidFill><a:srgbClr val="4F81BD"/></a:solidFill>"#,
    r#"<a:tailEnd type="triangle"/></a:ln></wps:spPr><wps:bodyPr/></wps:wsp>"#,
    r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice></mc:AlternateContent>"#,
);

fn body_with(shape: &str) -> DocxSpec {
    DocxSpec::a4(&["corpo"])
        .with_extra_body(&format!("<w:p><w:r>{shape}</w:r></w:p>"))
        .with_styles(&styles())
}

#[test]
fn a_textless_connector_paints_a_stroked_segment_in_its_ink() {
    // The segment: one open two-point subpath along the box diagonal
    // (a vertical connector runs the full height at x = 0), stroked in
    // accent1 at the a:ln width. No fill for the bare segment.
    let dir = TempDir::new("wpsconn-segment");
    let composed = compose(body_with(CONNECTOR_WSP), &dir);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a painted connector is no reason"
    );
    let page = &composed.document.pages[0];
    let segment = page
        .freeforms
        .iter()
        .find(|f| f.stroke.is_some() && f.subpaths.iter().any(|s| s.len() == 2))
        .expect("the connector segment is a painted freeform");
    assert_eq!(segment.width_tw, Twips::new(0), "cx=0 -> a vertical box");
    assert_eq!(segment.height_tw, Twips::new(317500 / 635));
    assert_eq!(
        segment.x_tw,
        Twips::new(1000000 / 635),
        "page-relative posOffset"
    );
    assert_eq!(
        segment.y_tw,
        Twips::new(2000000 / 635),
        "page-relative posOffset"
    );
    assert_eq!(
        segment.stroke_width_tw,
        Twips::new(32512 / 635),
        "a:ln/@w in twips"
    );
    let stroke = segment.stroke.expect("accent1 stroke");
    assert_eq!((stroke.r * 255.0).round() as u8, 0x4F);
    assert_eq!((stroke.g * 255.0).round() as u8, 0x81);
    assert_eq!((stroke.b * 255.0).round() as u8, 0xBD);
    assert_eq!(segment.subpaths_closed, vec![false], "the segment is open");
    assert!(segment.fill.is_none(), "the bare segment fills nothing");
}

#[test]
fn a_connector_with_a_tail_triangle_paints_a_filled_head() {
    // The head: one closed three-point subpath filled in the same ink,
    // no stroke of its own (the head is the a:tailEnd triangle - the
    // measured 5.9 pt base, decreasing to the tip).
    let dir = TempDir::new("wpsconn-head");
    let composed = compose(body_with(CONNECTOR_WSP), &dir);
    let page = &composed.document.pages[0];
    let head = page
        .freeforms
        .iter()
        .find(|f| f.fill.is_some())
        .expect("the tail triangle is a painted freeform");
    assert_eq!(head.subpaths.len(), 1, "one triangle subpath");
    assert_eq!(head.subpaths[0].len(), 3, "a triangle has three points");
    assert_eq!(head.subpaths_closed, vec![true]);
    assert!(head.stroke.is_none(), "the head is filled, not stroked");
    let fill = head.fill.expect("accent1 fill");
    assert_eq!((fill.r * 255.0).round() as u8, 0x4F);
}

#[test]
fn a_connector_without_a_tail_draws_no_head() {
    // No a:tailEnd -> the segment alone: no filled freeform.
    let no_head = CONNECTOR_WSP.replace(r#"<a:tailEnd type="triangle"/>"#, "");
    let dir = TempDir::new("wpsconn-nohead");
    let composed = compose(body_with(&no_head), &dir);
    let page = &composed.document.pages[0];
    assert!(
        page.freeforms.iter().all(|f| f.fill.is_none()),
        "no head, no filled freeform"
    );
    assert_eq!(page.freeforms.len(), 1, "the segment only");
}

/// The REAL carrier form (L5-201, 10/10 connectors): the `a:ln` is
/// BARE (no `w`, no solidFill) and the paint lives in the
/// `wps:style/a:lnRef` - idx="2" schemeClr="accent1". The measured
/// law (L-CONNECTOR-INK, verbale `TMP\l-connector-map2\
/// verbale-round2.md`): the ink is the THEME's accent1 (4F81BD in
/// the carrier, full coverage), the width the lnRef lane (2.5 pt =
/// 50 tw, the only lane measured), the head the usual triangle.
const CONNECTOR_LNREF_WSP: &str = concat!(
    r#"<mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>"#,
    r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
    r#"<wp:simplePos x="0" y="0"/>"#,
    r#"<wp:positionH relativeFrom="page"><wp:posOffset>1000000</wp:posOffset></wp:positionH>"#,
    r#"<wp:positionV relativeFrom="page"><wp:posOffset>2000000</wp:posOffset></wp:positionV>"#,
    r#"<wp:extent cx="0" cy="317500"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/>"#,
    r#"<wp:docPr id="1" name="Straight Arrow Connector 2"/><wp:cNvGraphicFramePr/>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
    r#"<wps:wsp><wps:cNvCnPr/>"#,
    r#"<wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="317500"/></a:xfrm>"#,
    r#"<a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom>"#,
    r#"<a:ln><a:tailEnd type="triangle"/></a:ln></wps:spPr>"#,
    r#"<wps:style><a:lnRef idx="2"><a:schemeClr val="accent1"/></a:lnRef>"#,
    r#"<a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef>"#,
    r#"</wps:style><wps:bodyPr/></wps:wsp>"#,
    r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice></mc:AlternateContent>"#,
);

/// The carrier theme (L5-201): the standard Office colour scheme
/// with accent1 4F81BD - the ink the golden draws.
const CARRIER_THEME: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
    r#"<a:themeElements><a:clrScheme name="Office">"#,
    r#"<a:accent1><a:srgbClr val="4F81BD"/></a:accent1>"#,
    r#"</a:clrScheme></a:themeElements></a:theme>"#,
);

#[test]
fn a_lnref_connector_paints_in_the_theme_accent1_at_the_lane_width() {
    // L-CONNECTOR-INK: the bare `a:ln` + `a:lnRef schemeClr
    // "accent1"` draws in the THEME's accent1 (not the black
    // fallback) at the lnRef lane width (2.5 pt = 50 tw, the
    // measured idx-2 lane); the head fills in the same ink.
    let dir = TempDir::new("wpsconn-lnref");
    let spec = DocxSpec::a4(&["corpo"])
        .with_extra_body(&format!(r#"<w:p><w:r>{CONNECTOR_LNREF_WSP}</w:r></w:p>"#))
        .with_styles(&styles())
        .with_theme(CARRIER_THEME);
    let composed = compose(spec, &dir);
    let page = &composed.document.pages[0];
    let segment = page
        .freeforms
        .iter()
        .find(|f| f.stroke.is_some() && f.subpaths.iter().any(|s| s.len() == 2))
        .expect("the lnRef connector paints a stroked segment");
    assert_eq!(
        segment.stroke_width_tw,
        Twips::new(50),
        "the bare a:ln takes the lnRef lane (the measured 2.5 pt)"
    );
    let stroke = segment.stroke.expect("theme accent1 stroke");
    assert_eq!((stroke.r * 255.0).round() as u8, 0x4F);
    assert_eq!((stroke.g * 255.0).round() as u8, 0x81);
    assert_eq!((stroke.b * 255.0).round() as u8, 0xBD);
    let head = page
        .freeforms
        .iter()
        .find(|f| f.fill.is_some())
        .expect("the tail triangle paints in the same ink");
    let fill = head.fill.expect("theme accent1 fill");
    assert_eq!((fill.r * 255.0).round() as u8, 0x4F);
}

/// Every freeform of the one connector `shape`, as twip points.
fn drawn(tag: &str, shape: &str) -> Vec<Vec<(i32, i32)>> {
    let composed = compose(body_with(shape), &TempDir::new(tag));
    composed.document.pages[0]
        .freeforms
        .iter()
        .map(|f| {
            f.subpaths[0]
                .iter()
                .map(|p| (p.0.get(), p.1.get()))
                .collect()
        })
        .collect()
}

/// The connector above, 100 pt wide and 1 pt thick, with these ends.
fn level(ends: &str) -> String {
    CONNECTOR_WSP
        .replace(r#"cx="0" cy="317500""#, r#"cx="1270000" cy="0""#)
        .replace(r#"w="32512""#, r#"w="25400""#)
        .replace(r#"<a:tailEnd type="triangle"/>"#, ends)
}

#[test]
fn a_triangle_is_three_line_widths_long_and_wide() {
    // L-LINEEND: 2 pt line, 6 pt head; the line stops inside it.
    let drawn = drawn("wpsconn-size", &level(r#"<a:tailEnd type="triangle"/>"#));
    assert_eq!(drawn[0], [(0, 0), (1888, 0)]);
    assert_eq!(drawn[1], [(2000, 0), (1880, 60), (1880, -60)]);
}

#[test]
fn a_line_end_scales_with_its_width_and_length() {
    let ends = r#"<a:tailEnd type="triangle" w="sm" len="lg"/>"#;
    let drawn = drawn("wpsconn-scale", &level(ends));
    assert_eq!(drawn[1], [(2000, 0), (1800, 40), (1800, -40)]);
}

#[test]
fn a_thin_line_keeps_a_readable_head() {
    // Below 1.98 pt the head no longer shrinks with the line.
    let thin = level(r#"<a:tailEnd type="triangle"/>"#).replace(r#"w="25400""#, r#"w="6350""#);
    assert_eq!(
        drawn("wpsconn-thin", &thin)[1],
        [(2000, 0), (1881, 60), (1881, -60)]
    );
}

#[test]
fn a_connector_draws_both_its_ends() {
    let ends = r#"<a:headEnd type="diamond"/><a:tailEnd type="triangle"/>"#;
    let drawn = drawn("wpsconn-both", &level(ends));
    assert_eq!(drawn.len(), 3);
    // The diamond is centered on the very end of the line.
    let mut diamond = drawn[1].clone();
    diamond.sort_unstable();
    assert_eq!(diamond, [(-60, 0), (0, -60), (0, 60), (60, 0)]);
}

#[test]
fn a_flipped_connector_runs_along_the_other_diagonal() {
    let diagonal = level("").replace(r#"cx="1270000" cy="0""#, r#"cx="1270000" cy="635000""#);
    for (flip, line) in [
        ("", [(0, 0), (2000, 1000)]),
        (r#" flipV="1""#, [(0, 1000), (2000, 0)]),
        (r#" flipH="1""#, [(2000, 0), (0, 1000)]),
    ] {
        let shape = diagonal.replace("<a:xfrm>", &format!("<a:xfrm{flip}>"));
        assert_eq!(drawn("wpsconn-flip", &shape)[0], line, "{flip}");
    }
}

#[test]
fn a_line_reference_takes_the_width_of_the_theme() {
    // L5-201: idx="2" of a theme whose second line is 2 pt wide.
    let lines = concat!(
        r#"</a:clrScheme><a:fmtScheme name="Office"><a:lnStyleLst>"#,
        r#"<a:ln w="9525"/><a:ln w="25400"><a:prstDash val="solid"/></a:ln>"#,
        r#"</a:lnStyleLst></a:fmtScheme>"#,
    );
    let theme = CARRIER_THEME.replace("</a:clrScheme>", lines);
    let spec = body_with(CONNECTOR_LNREF_WSP).with_theme(&theme);
    let composed = compose(spec, &TempDir::new("wpsconn-themewidth"));
    let widths: Vec<_> = composed.document.pages[0]
        .freeforms
        .iter()
        .filter(|f| f.stroke.is_some())
        .map(|f| f.stroke_width_tw.get())
        .collect();
    assert_eq!(widths, [40]);
}

/// A textless block arrow, 20 pt wide and 60 pt tall, filled in white.
fn block_arrow(preset: &str, guides: &str) -> String {
    let fill = r#"</a:prstGeom><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#;
    CONNECTOR_WSP
        .replace(r#"cx="0" cy="317500""#, r#"cx="254000" cy="762000""#)
        .replace("straightConnector1", preset)
        .replace("<a:avLst/>", &format!("<a:avLst>{guides}</a:avLst>"))
        .replace("</a:prstGeom>", fill)
        .replace(
            r#"<a:tailEnd type="triangle"/>"#,
            "<a:headEnd/><a:tailEnd/>",
        )
}

#[test]
fn a_down_arrow_paints_its_outline() {
    // L-BLOCKARROW: half the width for the shaft, half the short side
    // for the head.
    let drawn = drawn("wpsarrow-down", &block_arrow("downArrow", ""));
    let outline = [
        (0, 1000),
        (100, 1000),
        (100, 0),
        (300, 0),
        (300, 1000),
        (400, 1000),
        (200, 1200),
    ];
    assert_eq!(drawn, [outline]);
}

#[test]
fn a_block_arrow_follows_its_guides_and_its_direction() {
    let guides = r#"<a:gd name="adj1" fmla="val 20000"/><a:gd name="adj2" fmla="val 25000"/>"#;
    let up = drawn("wpsarrow-up", &block_arrow("upArrow", guides));
    assert_eq!(up[0][..3], [(0, 100), (160, 100), (160, 1200)]);
    assert_eq!(up[0][6], (200, 0));
    let right = drawn("wpsarrow-right", &block_arrow("rightArrow", guides));
    assert_eq!(right[0][..3], [(300, 0), (300, 480), (0, 480)]);
    assert_eq!(right[0][6], (400, 600));
    let left = drawn("wpsarrow-left", &block_arrow("leftArrow", guides));
    assert_eq!(left[0][..3], [(100, 0), (100, 480), (400, 480)]);
    assert_eq!(left[0][6], (0, 600));
}

#[test]
fn a_block_arrow_replaces_its_fallback_twin() {
    let twin = concat!(
        r#"</mc:Choice><mc:Fallback><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml" "#,
        r#"style="position:absolute;margin-left:10pt;margin-top:10pt;width:20pt;height:60pt" "#,
        r#"fillcolor="white" path="m0,0l1000,0,1000,1000xe"/></w:pict></mc:Fallback>"#,
    );
    let shape = block_arrow("downArrow", "").replace("</mc:Choice>", twin);
    let drawn = drawn("wpsarrow-twin", &shape);
    assert_eq!(drawn.len(), 1, "{drawn:?}");
    assert_eq!(drawn[0].len(), 7);
}

#[test]
fn a_color_follows_its_modifiers() {
    // L-INKMOD (R-29), `sonda561.py`: the levels LibreOffice writes.
    let ink = |color: &str, modifiers: &[(&str, i32)]| {
        let children: String = modifiers
            .iter()
            .map(|(name, value)| format!(r#"<a:{name} val="{value}"/>"#))
            .collect();
        let shape = CONNECTOR_WSP.replace(
            r#"<a:srgbClr val="4F81BD"/>"#,
            &format!(r#"<a:srgbClr val="{color}">{children}</a:srgbClr>"#),
        );
        let composed = compose(body_with(&shape), &TempDir::new("wpsconn-inkmod"));
        let page = &composed.document.pages[0];
        let stroke = page.freeforms.iter().find_map(|f| f.stroke).expect("ink");
        [stroke.r, stroke.g, stroke.b].map(|level| (level * 255.0).round() as u8)
    };
    let (dim, lift) = (("lumMod", 20_000), ("lumOff", 80_000));
    assert_eq!(ink("4F81BD", &[dim, lift]), [220, 230, 242]);
    assert_eq!(ink("BBE0E3", &[("shade", 50_000)]), [138, 165, 167]);
    assert_eq!(ink("4F81BD", &[("tint", 50_000)]), [194, 204, 225]);
    let both = [("shade", 80_000), ("lumMod", 75_000)];
    assert_eq!(ink("4F81BD", &both), [53, 88, 128]);
    assert_eq!(ink("4F81BD", &[("satMod", 105_000)]), [76, 129, 192]);
    assert_eq!(ink("4F81BD", &[("alpha", 50_000)]), [79, 129, 189]);
}

#[test]
fn a_connector_turns_around_the_centre_of_its_box() {
    // L-LINETURN (R-29), `sonda561.py`: clockwise, after the flips. The
    // vertical line of 500 tw turns around (0, 250).
    let turned = |attributes: &str| {
        let shape = CONNECTOR_WSP
            .replace("<a:xfrm>", &format!("<a:xfrm {attributes}>"))
            .replace(r#"<a:tailEnd type="triangle"/>"#, "");
        drawn("wpsconn-turn", &shape)[0].clone()
    };
    assert_eq!(turned(r#"rot="5400000""#), [(250, 250), (-250, 250)]);
    assert_eq!(turned(r#"rot="16200000""#), [(-250, 250), (250, 250)]);
    assert_eq!(turned(r#"rot="10800000""#), [(0, 500), (0, 0)]);
    let flipped = turned(r#"rot="5400000" flipV="1""#);
    assert_eq!(flipped, [(-250, 250), (250, 250)]);
}

#[test]
fn a_line_stops_a_fifteenth_of_the_head_width_past_its_base() {
    // L-LINEEND, `sonda562.py`: a 2 pt line (40 tw) of 2000 tw.
    let stop = |kind: &str, wide: &str, long: &str| {
        let end = format!(r#"<a:tailEnd type="{kind}" w="{wide}" len="{long}"/>"#);
        drawn("wpsconn-stop", &level(&end))[0][1].0
    };
    for kind in ["triangle", "stealth"] {
        assert_eq!(stop(kind, "med", "med"), 2000 - 120 + 8, "{kind}");
        assert_eq!(stop(kind, "sm", "lg"), 2000 - 200 + 5, "{kind}");
        assert_eq!(stop(kind, "lg", "sm"), 2000 - 80 + 13, "{kind}");
    }
}

#[test]
fn a_two_headed_arrow_paints_its_outline() {
    // L-BLOCKARROW, `sonda562.py`: a shaft of half the height and a head
    // on each side, never longer than half the arrow.
    let guides = r#"<a:gd name="adj1" fmla="val 50000"/><a:gd name="adj2" fmla="val 25000"/>"#;
    let outline = |preset: &str, guides: &str| {
        let mut points = drawn("wpsconn-twoheads", &block_arrow(preset, guides))[0].clone();
        points.sort_unstable();
        points
    };
    let level = outline("leftRightArrow", guides);
    assert_eq!(level.len(), 10);
    let (width, height) = (level[9].0, level.iter().map(|p| p.1).max().unwrap_or(0));
    assert_eq!((level[0], level[9]), ((0, height / 2), (width, height / 2)));
    let head = width.min(height) / 4;
    assert_eq!(level[1], (head, 0));
    assert_eq!(level[8], (width - head, height));
    let upright = outline("upDownArrow", guides);
    assert!(upright.contains(&(width / 2, 0)) && upright.contains(&(width / 2, height)));
    let long = r#"<a:gd name="adj1" fmla="val 50000"/><a:gd name="adj2" fmla="val 900000"/>"#;
    assert_eq!(outline("leftRightArrow", long)[1].0, width / 2);
}

/// The dashes of the connector or of the box that `shape` draws.
fn dashes(tag: &str, shape: &str) -> Option<Vec<f64>> {
    let composed = compose(body_with(shape), &TempDir::new(tag));
    let page = &composed.document.pages[0];
    let lines = page.freeforms.iter().map(|line| &line.dash);
    let mut all = lines.chain(page.textboxes.iter().map(|text| &text.dash));
    let dash = all.next().expect("a shape").as_ref();
    dash.map(|dash| dash.lengths_pt.clone())
}

#[test]
fn a_line_and_a_box_take_their_dashes() {
    // L-DASH (R-29, `sonda592.py`); carrier L5-107.
    let line = |dash: &str| {
        let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
        CONNECTOR_WSP
            .replace(r#"w="32512""#, r#"w="12700""#)
            .replace(
                r#"<a:solidFill><a:srgbClr val="4F81BD"/></a:solidFill>"#,
                &format!("{red}{dash}"),
            )
            .replace(r#"<a:tailEnd type="triangle"/>"#, "")
    };
    let long = line(r#"<a:prstDash val="lgDash"/>"#);
    assert_eq!(dashes("dash-line", &long), Some(vec![8.0, 3.0]));
    assert_eq!(
        dashes("dash-solid", &line(r#"<a:prstDash val="solid"/>"#)),
        None
    );
    let custom = line(r#"<a:custDash><a:ds d="300000" sp="100000"/></a:custDash>"#);
    assert_eq!(dashes("dash-custom", &custom), Some(vec![3.0, 1.0]));
    // A box with text, its outline in the DrawingML half alone.
    let text = "<wps:txbx><w:txbxContent><w:p><w:r><w:t>a</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr/>";
    let boxed = long
        .replace(r#"cx="0" cy="317500""#, r#"cx="1270000" cy="635000""#)
        .replace("straightConnector1", "rect")
        .replace("wps:cNvCnPr", "wps:cNvSpPr")
        .replace("<wps:bodyPr/>", text);
    assert_eq!(dashes("dash-box", &boxed), Some(vec![8.0, 3.0]));
}
