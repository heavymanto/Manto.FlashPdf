// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-GROUP-IMG, `TMP\g3\diag-img\verbale.md` LEGGE 3): the
//! `pic:pic` nested in a `wpg:wgp` group (the chain
//! `mc:Choice > w:drawing > wp:anchor > a:graphicData wpg >
//! wpg:wgp > pic:pic`) collects through the GROUP TRANSFORM:
//!
//! `pos_assoluta = pos_ancora + (pic_off - chOff) * (group_ext / chExt)`
//! `size = pic_ext * (group_ext / chExt)`
//!
//! measured closed to a tenth of a point on the L5-187 carrier
//! (anchor relH=page/1234506 EMU = 97.20pt, group ext=chExt, pic
//! off=(705312,13352) ext=(474583,154786) -> x0=152.73pt,
//! w=37.36pt; golden 152.8/37.3). The `mc:Fallback` VML half of the
//! same couple renders NOTHING image-wise (LibreOffice uses only
//! the Choice: L5-170 has 17 couples and renders exactly the 19
//! pic of the Choice) - its textboxes keep the causa-3c fallback
//! law, its `v:imagedata` members stay dark.
//!
//! RED stage: runtime - the wpg choice today falls into the
//! generic `a:graphic` skip, so no image collects from the Choice
//! and the fallback's imagedata member renders instead.

mod common;

use common::{PACKAGE_RELS, zip_bytes};
use docx_model::parse;
use docx_model::{Block, Document, ImageRef, PosOrAlign, RelativeFrom, RunContent, WrapKind};
use mantoconvert_units::Emu;
use ooxml_pkg::Package;

/// The two image relationships of the couple: `rId16` is the
/// Choice's pic, `rId13` the fallback's imagedata twin (both
/// relative to `word/`, like Word writes them).
const GROUP_RELS: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    r#"<Relationship Id="rId16" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
    r#"<Relationship Id="rId13" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image2.png"/>"#,
    r#"</Relationships>"#,
);

/// Opaque media bytes (the model carries the reference only, I-02
/// decision 4): a PNG signature is enough.
const MEDIA: &[u8] = b"\x89PNG\r\n\x1a\n-fixture-media-";

const WPG_URI: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup";

/// One wpg Choice: a `wp:anchor` (page H / paragraph V, wrapNone)
/// carrying a `wpg:wgp` group with one `pic:pic`. All the geometry
/// knobs the transform reads are caller-chosen; the group `a:off`
/// stays (0,0), the measured shape of every censused group.
#[allow(clippy::too_many_arguments)]
fn wpg_group_anchor(
    anchor_h: i64,
    anchor_v: i64,
    g_ext: (i64, i64),
    g_ch_off: (i64, i64),
    g_ch_ext: (i64, i64),
    pic_off: (i64, i64),
    pic_ext: (i64, i64),
) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture""#,
            r#" xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">"#,
            r#"<mc:Choice Requires="wpg"><w:drawing>"#,
            r#"<wp:anchor behindDoc="1" distT="0" distB="0" distL="0" distR="0" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="page"><wp:posOffset>{anchor_h}</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>{anchor_v}</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{g_cx}" cy="{g_cy}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Group 1"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"<a:graphic><a:graphicData uri="{uri}">"#,
            r#"<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm>"#,
            r#"<a:off x="0" y="0"/><a:ext cx="{g_cx}" cy="{g_cy}"/>"#,
            r#"<a:chOff x="{ch_x}" y="{ch_y}"/><a:chExt cx="{ch_cx}" cy="{ch_cy}"/>"#,
            r#"</a:xfrm></wpg:grpSpPr>"#,
            r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="2" name="immagine.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rId16"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="{p_x}" y="{p_y}"/><a:ext cx="{p_cx}" cy="{p_cy}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></wpg:wgp></a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></mc:Choice>"#,
            r#"</mc:AlternateContent>"#,
        ),
        anchor_h = anchor_h,
        anchor_v = anchor_v,
        g_cx = g_ext.0,
        g_cy = g_ext.1,
        ch_x = g_ch_off.0,
        ch_y = g_ch_off.1,
        ch_cx = g_ch_ext.0,
        ch_cy = g_ch_ext.1,
        p_x = pic_off.0,
        p_y = pic_off.1,
        p_cx = pic_ext.0,
        p_cy = pic_ext.1,
        uri = WPG_URI,
    )
}

/// The VML half of the same couple: a `v:group` whose member shape
/// carries a `v:imagedata` (the L5-187 fallback shape - the member
/// mirrors the Choice pic's off/ext in group-local units).
fn vml_fallback() -> String {
    concat!(
        r#"<mc:Fallback><w:pict xmlns:v="urn:schemas-microsoft-com:vml">"#,
        r#"<v:group id="Group 1" style="width:31pt;height:25.65pt" coordsize="393700,325755">"#,
        r#"<v:shape id="Pic 1" style="position:absolute;left:125575;top:182105;width:102044;height:113010">"#,
        r#"<v:imagedata r:id="rId13"/>"#,
        r#"</v:shape></v:group></w:pict></mc:Fallback>"#,
    )
    .to_string()
}

/// A package with both media parts and the couple relationships.
fn parse_couple(choice: &str, fallback: Option<&str>) -> Document {
    let mut wrapper = choice.to_string();
    if let Some(fallback) = fallback {
        // Splice the fallback in before the closing wrapper tag.
        wrapper = wrapper.replace(
            "</mc:AlternateContent>",
            &format!("{fallback}</mc:AlternateContent>"),
        );
    }
    let body = format!(r#"<w:p><w:r>{wrapper}</w:r></w:p>"#);
    let document = common::wrap_body(&body);
    let types = common::CONTENT_TYPES.replace(
        "</Types>",
        r#"<Default Extension="png" ContentType="image/png"/></Types>"#,
    );
    let entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/_rels/document.xml.rels", GROUP_RELS.as_bytes()),
        ("word/media/image1.png", MEDIA),
        ("word/media/image2.png", MEDIA),
        ("word/document.xml", document.as_bytes()),
    ];
    let package = Package::from_bytes(&zip_bytes(&entries)).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The images of the first body paragraph.
fn paragraph_images(document: &Document) -> Vec<&ImageRef> {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Image(image) => Some(image),
            _ => None,
        })
        .collect()
}

/// The L5-187 measured pair, verbatim: anchor page/1234506 EMU
/// (97.20pt) + paragraph/51725 EMU, group ext=chExt (the identity
/// transform), pic off=(705312,13352) ext=(474583,154786).
#[test]
fn a_identity_group_collects_the_pic_with_the_anchor_offset() {
    let document = parse_couple(
        &wpg_group_anchor(
            1234506,
            51725,
            (1180465, 169545),
            (0, 0),
            (1180465, 169545),
            (705312, 13352),
            (474583, 154786),
        ),
        None,
    );
    let images = paragraph_images(&document);
    assert_eq!(images.len(), 1, "the Choice's pic collects as one image");
    let image = images[0];

    // The verbale's algebra, closed on the golden: x0 = 97.20 +
    // 55.53 = 152.73pt = (1234506 + 705312) EMU / 635 = 3054 tw;
    // w = 474583 EMU = 37.36pt.
    let WrapKind::Floating(position) = &image.wrap else {
        panic!("the group pic is an anchored (floating) image, not inline");
    };
    assert_eq!(
        position.horizontal.relative_from,
        RelativeFrom::Page,
        "the anchor's H origin carries over"
    );
    assert_eq!(
        position.horizontal.pos_or_align,
        PosOrAlign::Offset(3054),
        "x0 = anchor + pic off = 1939818 EMU = 3054 tw = 152.7pt (golden 152.8)"
    );
    assert_eq!(
        position.vertical.relative_from,
        RelativeFrom::Paragraph,
        "the anchor's V origin carries over"
    );
    assert_eq!(
        position.vertical.pos_or_align,
        PosOrAlign::Offset(102),
        "y0 = anchor + pic off = 65077 EMU = 102 tw"
    );
    assert_eq!(
        position.extent_cx, 474583,
        "the identity group keeps the pic extent verbatim (37.36pt)"
    );
    assert_eq!(position.extent_cy, 154786, "the pic height verbatim");
    assert_eq!(image.dimensions.width, Emu::new(474583));
    assert_eq!(image.dimensions.height, Emu::new(154786));
    assert_eq!(image.part, "word/media/image1.png", "the Choice's blip");
    assert!(position.behind_doc, "the anchor's behindDoc carries over");
}

/// A scaled group (group_ext != chExt): the pic offset measures
/// from chOff and everything scales by the group ratio.
#[test]
fn b_scaled_group_scales_the_pic_offset_and_size() {
    // chExt 2000000x2000000, ext 1000000x1000000 -> scale 0.5;
    // chOff (500000,250000), pic off (1500000,750000) ->
    // (pic - chOff) * 0.5 = (500000,250000); anchor page/635000 +
    // margin/127000 -> abs H = 1135000 EMU = 1787 tw, abs V =
    // 377000 EMU = 593 tw; pic ext (500000,600000) -> (250000,300000).
    let document = parse_couple(
        &wpg_group_anchor(
            635000,
            127000,
            (1000000, 1000000),
            (500000, 250000),
            (2000000, 2000000),
            (1500000, 750000),
            (500000, 600000),
        ),
        None,
    );
    let images = paragraph_images(&document);
    assert_eq!(images.len(), 1, "the scaled group still collects");
    let WrapKind::Floating(position) = &images[0].wrap else {
        panic!("floating");
    };
    assert_eq!(
        position.horizontal.pos_or_align,
        PosOrAlign::Offset(1787),
        "abs H = 635000 + (1500000-500000)*0.5 = 1135000 EMU = 1787 tw"
    );
    assert_eq!(
        position.vertical.pos_or_align,
        PosOrAlign::Offset(593),
        "abs V = 127000 + (750000-250000)*0.5 = 377000 EMU = 593 tw"
    );
    assert_eq!(
        position.extent_cx, 250000,
        "the pic width halves with the group"
    );
    assert_eq!(
        position.extent_cy, 300000,
        "the pic height halves with the group"
    );
    assert_eq!(images[0].dimensions.width, Emu::new(250000));
    assert_eq!(images[0].dimensions.height, Emu::new(300000));
}

/// The images and textboxes of the first body paragraph.
fn paragraph_textboxes(document: &Document) -> Vec<&docx_model::Textbox> {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Textbox(textbox) => Some(textbox),
            _ => None,
        })
        .collect()
}

/// The L5-187 "Year x-1" group, verbatim geometry: the anchor
/// page/1868802 EMU (2943 tw) + paragraph/3185538 EMU (5017 tw), the
/// group ext=chExt=725805x338455 (identity), the textbox child at the
/// group origin with the same extent, its `w:txbxContent` one
/// paragraph.
#[test]
fn d_a_group_textbox_composes_at_the_group_transform() {
    let wsp = concat!(
        r#"<wps:wsp><wps:cNvPr id="284" name="Textbox 282"/><wps:cNvSpPr txBox="1"/>"#,
        r#"<wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="725805" cy="338455"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr>"#,
        r#"<wps:txbx><w:txbxContent><w:p><w:r><w:t>Year x-1</w:t></w:r></w:p></w:txbxContent></wps:txbx>"#,
        r#"<wps:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0"><a:noAutofit/></wps:bodyPr>"#,
        r#"</wps:wsp>"#,
    );
    let wrapper = wpg_group_anchor(
        1868802,
        3185538,
        (725805, 338455),
        (0, 0),
        (725805, 338455),
        (0, 0),
        (725805, 338455),
    )
    .replace("</wpg:wgp>", &format!("{wsp}</wpg:wgp>"))
    .replace(
        r#"xmlns:wpg="#,
        r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="#,
    );
    let document = parse_couple(&wrapper, None);
    let textboxes = paragraph_textboxes(&document);
    assert_eq!(
        textboxes.len(),
        1,
        "the group text box composes as one textbox"
    );
    let textbox = textboxes[0];

    let text: String = textbox
        .paragraphs
        .iter()
        .flat_map(|paragraph| paragraph.runs.iter())
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Text(value) => Some(value.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "Year x-1", "the textbox carries the group's own text");

    // The group transform of the identity group: the box sits on the
    // anchor, 2943 tw from the page left (1868802 / 635) and 5017 tw
    // from the paragraph (3185538 / 635); its extent 1143 x 533 tw.
    assert_eq!(textbox.position.left_tw, 2943, "x = anchor page offset");
    assert_eq!(textbox.position.top_tw, 5017, "y = anchor paragraph offset");
    assert_eq!(textbox.position.width_tw, 1143, "width = ext / 635");
    assert_eq!(textbox.position.height_tw, 533, "height = ext / 635");
    assert_eq!(
        textbox.position.h_relative,
        docx_model::TextboxRelative::Page,
        "the anchor's H origin carries over"
    );
}

/// The couple's fallback renders no image: the Choice's group owns
/// the images (LibreOffice renders only the Choice half - L5-170:
/// 17 couples, exactly the 19 Choice pic), so the fallback's
/// `v:imagedata` member stays dark while its textboxes keep the
/// causa-3c law.
#[test]
fn c_the_fallback_pict_of_a_group_couple_renders_no_image() {
    let document = parse_couple(
        &wpg_group_anchor(
            1234506,
            51725,
            (1180465, 169545),
            (0, 0),
            (1180465, 169545),
            (705312, 13352),
            (474583, 154786),
        ),
        Some(&vml_fallback()),
    );
    let images = paragraph_images(&document);
    assert_eq!(
        images.len(),
        1,
        "exactly one image: the Choice's pic, never the fallback's twin"
    );
    assert_eq!(
        images[0].part, "word/media/image1.png",
        "the image is the Choice's pic, not the fallback's imagedata (word/media/image2.png)"
    );
    assert!(
        matches!(&images[0].wrap, WrapKind::Floating(_)),
        "the surviving image is the anchored Choice pic, not the fallback's inline twin"
    );
}

/// A wps text shape inside the group (the L5-209 form labels): its
/// `w:txbxContent` is not composed, so the group must say so.
#[test]
fn a_group_text_shape_is_an_honest_reason_not_a_silent_skip() {
    let wrapper = wpg_group_anchor(
        1234506,
        51725,
        (4464685, 1516380),
        (0, 0),
        (4464685, 1516380),
        (705312, 13352),
        (474583, 154786),
    )
    .replace(
        "</wpg:wgp>",
        r#"<wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr/><wps:txbx><w:txbxContent><w:p><w:r><w:t>Identifiant</w:t></w:r></w:p></w:txbxContent></wps:txbx></wps:wsp></wpg:wgp>"#,
    )
    .replace(
        r#"xmlns:wpg="#,
        r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="#,
    );
    let document = parse_couple(&wrapper, None);
    let reasons: Vec<String> = document
        .unsupported_features()
        .iter()
        .map(|unsupported| format!("{:?}", unsupported.feature))
        .collect();
    assert!(
        reasons
            .iter()
            .any(|reason| reason.contains("wpg:wgp textbox")),
        "the group text shape must leave an honest reason, got {reasons:?}"
    );
}

/// L-GROUPTWIN (R-29, L5-147): the text box of a group and its VML twin carry
/// the same text, that is drawn once, with the paint of the twin.
#[test]
fn a_group_textbox_is_not_doubled_by_its_twin() {
    let wsp = concat!(
        r#"<wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/>"#,
        r#"<a:ext cx="725805" cy="338455"/></a:xfrm></wps:spPr><wps:txbx><w:txbxContent>"#,
        r#"<w:p><w:r><w:t>Year x-1</w:t></w:r></w:p></w:txbxContent></wps:txbx>"#,
        r#"<wps:bodyPr lIns="63500" bIns="0" anchor="ctr"/></wps:wsp>"#,
    );
    let size = (725805, 338455);
    let wrapper = wpg_group_anchor(1868802, 3185538, size, (0, 0), size, (0, 0), size)
        .replace("</wpg:wgp>", &format!("{wsp}</wpg:wgp>"))
        .replace(
            r#"xmlns:wpg="#,
            r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:wpg="#,
        );
    let twin = concat!(
        r#"<mc:Fallback><w:pict xmlns:v="urn:schemas-microsoft-com:vml">"#,
        r#"<v:group style="position:absolute;width:57pt;height:27pt" coordsize="7258,3384">"#,
        r##"<v:shape fillcolor="#FF0000" "##,
        r#"style="position:absolute;width:7258;height:3384">"#,
        r#"<v:textbox><w:txbxContent><w:p><w:r><w:t>Year x-1</w:t></w:r></w:p></w:txbxContent>"#,
        r#"</v:textbox></v:shape></v:group></w:pict></mc:Fallback>"#,
    );
    let document = parse_couple(&wrapper, Some(twin));
    let textboxes = paragraph_textboxes(&document);
    assert_eq!(textboxes.len(), 1, "one text, one box");
    assert_eq!(textboxes[0].position.left_tw, 2943, "the seat of the group");
    let position = &textboxes[0].position;
    let sides = (position.inset_left_tw, position.inset_right_tw);
    assert_eq!(sides, (100, 144), "its own insets, else the defaults");
    let ends = (position.inset_top_tw, position.inset_bottom_tw);
    assert_eq!(ends, (72, 0));
    assert!(position.text_middle_anchored);
    let red = textboxes[0].fill.map(|color| (color.r, color.g, color.b));
    assert_eq!(red, Some((255, 0, 0)), "the paint of the twin");
}

/// L-SRCRECT (L5-147): the picture of a group keeps its crop.
#[test]
fn a_picture_of_a_group_keeps_its_crop() {
    let size = (725805, 338455);
    let group = wpg_group_anchor(0, 0, size, (0, 0), size, (0, 0), size);
    let cropped = group.replace(
        r#"<a:blip r:embed="rId16"/>"#,
        r#"<a:blip r:embed="rId16"/><a:srcRect l="74187" r="-1358"/>"#,
    );
    let crop = |choice: &str| {
        let document = parse_couple(choice, None);
        let WrapKind::Floating(position) = &paragraph_images(&document)[0].wrap else {
            panic!("the picture is anchored");
        };
        let rect = position.src_rect.as_ref();
        rect.map(|rect| (rect.left, rect.top, rect.right, rect.bottom))
    };
    assert_eq!(crop(&group), None);
    assert_eq!(crop(&cropped), Some((74187, 0, -1358, 0)));
}
