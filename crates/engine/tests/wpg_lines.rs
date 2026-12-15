// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-WPG-LINES, engine half): a `WpgLine` collected by the
//! parser paints as a stroked `Freeform` on the anchor paragraph's
//! page - the same channel the wps connector rides (L-CONNECTOR-PAINT).
//! The measured law (verbale `TMP\l-wpg-lines\verbale-passo0.md`):
//! the golden draws 16 horizontal rules on L5-227 p1 (x 261-484,
//! y 122-436) where the pre-law render drew 2 misplaced ones; the
//! members are textless `a:custGeom` open paths, `a:noFill`, a
//! black `a:ln`, nested in identity `wpg:grpSp` groups under the
//! top group's EMU transform (ext 6847205 x 43815 over chExt
//! 10783 x 69, the census 48/48 identity nests).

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

/// One line member verbatim-shaped from the L5-227 carrier: a
/// textless `wps:wsp` with a `custGeom` open path (`a:path w` equal
/// to the extent, points 0 -> extent-1) and a black `a:ln w=7239`,
/// nested in an IDENTITY `wpg:grpSp` (ext == chExt, off == chOff)
/// under the top group (ext 6847205 x 43815 EMU over chExt 10783 x
/// 69). The anchor is page-relative at 1000000 x 2000000 EMU.
const GROUP_LINES: &str = concat!(
    r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
    r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
    r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
    r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
    r#" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">"#,
    r#"<mc:Choice Requires="wpg"><w:drawing>"#,
    r#"<wp:anchor behindDoc="1" distT="0" distB="0" distL="0" distR="0" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
    r#"<wp:simplePos x="0" y="0"/>"#,
    r#"<wp:positionH relativeFrom="page"><wp:posOffset>1000000</wp:posOffset></wp:positionH>"#,
    r#"<wp:positionV relativeFrom="page"><wp:posOffset>2000000</wp:posOffset></wp:positionV>"#,
    r#"<wp:extent cx="6847205" cy="43815"/>"#,
    r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
    r#"<wp:docPr id="1" name="Group 1"/>"#,
    r#"<wp:wrapNone/>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">"#,
    r#"<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm>"#,
    r#"<a:off x="0" y="0"/><a:ext cx="6847205" cy="43815"/>"#,
    r#"<a:chOff x="0" y="0"/><a:chExt cx="10783" cy="69"/>"#,
    r#"</a:xfrm></wpg:grpSpPr>"#,
    r#"<wpg:grpSp><wpg:cNvPr id="10" name="Group 10"/><wpg:cNvGrpSpPr/>"#,
    r#"<wpg:grpSpPr><a:xfrm><a:off x="6" y="6"/><a:ext cx="10772" cy="2"/>"#,
    r#"<a:chOff x="6" y="6"/><a:chExt cx="10772" cy="2"/></a:xfrm></wpg:grpSpPr>"#,
    r#"<wps:wsp><wps:cNvPr id="11" name="Freeform 11"/><wps:cNvSpPr/>"#,
    r#"<wps:spPr bwMode="auto"><a:xfrm><a:off x="6" y="6"/><a:ext cx="10772" cy="2"/></a:xfrm>"#,
    r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/>"#,
    r#"<a:pathLst><a:path w="10772"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>"#,
    r#"<a:lnTo><a:pt x="10771" y="0"/></a:lnTo></a:path></a:pathLst></a:custGeom>"#,
    r#"<a:noFill/><a:ln w="7239"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
    r#"</wps:spPr><wps:bodyPr/></wps:wsp></wpg:grpSp>"#,
    r#"</wpg:wgp></a:graphicData></a:graphic>"#,
    r#"</wp:anchor></w:drawing></mc:Choice>"#,
    r#"</mc:AlternateContent>"#,
);

#[test]
fn a_wpg_line_paints_a_stroked_segment_on_the_anchor_page() {
    // The law: the collected line reaches the page as a stroked
    // freeform - one open two-point subpath spanning the group width
    // (the member is 10772 child units over chExt 10783, the anchor
    // 6847205 EMU wide: the segment runs ~10769 tw), stroked black
    // at the `a:ln` width (7239 EMU = 11 tw). Pre-law the member
    // vanished in the walk (the counted skip).
    let dir = TempDir::new("wpglines-segment");
    let spec = DocxSpec::a4(&["corpo"])
        .with_extra_body(&format!(r#"<w:p><w:r>{GROUP_LINES}</w:r></w:p>"#))
        .with_styles(&styles());
    let composed = compose(spec, &dir);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a painted group line is no reason"
    );
    let page = &composed.document.pages[0];
    let segment = page
        .freeforms
        .iter()
        .find(|f| f.stroke.is_some() && f.subpaths.iter().any(|s| s.len() == 2))
        .expect("the wpg line paints a stroked freeform");
    let subpath = &segment.subpaths[0];
    assert_eq!(subpath.len(), 2, "one open two-point subpath");
    assert_eq!(
        subpath[0].0,
        Twips::new(0),
        "the path starts at the member origin"
    );
    assert!(
        subpath[1].0.get() > 10_000 && subpath[1].0.get() < 10_800,
        "the segment spans the group width: {:?}",
        subpath
    );
    assert_eq!(
        segment.stroke_width_tw,
        Twips::new(11),
        "a:ln w=7239 EMU = 11 tw"
    );
    let stroke = segment.stroke.expect("black stroke");
    assert_eq!((stroke.r * 255.0).round() as u8, 0x00);
    assert_eq!((stroke.g * 255.0).round() as u8, 0x00);
    assert_eq!((stroke.b * 255.0).round() as u8, 0x00);
    assert!(segment.fill.is_none(), "the bare line fills nothing");
    // The placement: the member origin is child (6, 6) - the anchor
    // offsets plus the scaled child offsets, in twips
    // (1000000/635 = 1574.8 + 6.0 = 1580.8 -> 1581;
    // 2000000/635 = 3149.6 + 6.0 = 3155.6 -> 3156).
    assert_eq!(
        segment.x_tw,
        Twips::new(1581),
        "page-relative origin + 6 child units"
    );
    assert_eq!(
        segment.y_tw,
        Twips::new(3156),
        "page-relative origin + 6 child units"
    );
}
