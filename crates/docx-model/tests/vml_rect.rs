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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the law L-VMLRECT (G3, verbale
//! `TMP/g3/diag-tbl/verbale.md` sezione B1): the typed VML shapes
//! `v:rect`/`v:roundrect` carry textboxes exactly like the `v:shape`
//! of T22f - the L5-204 PRISMA diagram and the L5-201 flow boxes
//! lose their whole text today (`Other(w:pict)`). A `v:group` nests
//! its members: each member textbox parses with its own geometry,
//! transformed from the group coordinate space (coordsize) into the
//! anchor space, inheriting the group's relative origins.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, Feature, RunContent, TextboxRelative};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> docx_model::Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    docx_model::parse(&package).expect("parse succeeds")
}

/// The L5-204 carrier shape (verbatim measures): a `v:rect` with an
/// absolute style, `filled="f"`, a stroke, and one content paragraph.
const RECT_PICT: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r#"<v:rect id="Rectangle 60" style="position:absolute;margin-left:44.05pt;margin-top:162.1pt;width:148.6pt;height:41.45pt;z-index:251658242;visibility:visible;v-text-anchor:middle" filled="f" strokecolor="black [3213]" strokeweight="1pt">"#,
    r#"<v:textbox><w:txbxContent><w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
    r#"<w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="18"/></w:rPr><w:t>Records screened</w:t></w:r></w:p></w:txbxContent>"#,
    r#"</v:textbox></v:rect></w:pict></w:r></w:p>"#
);

const LINE_PICT: &str = concat!(
    r#"<w:p><w:r><w:pict><v:line id="l1" style="position:absolute;z-index:1;"#,
    r#"mso-position-horizontal-relative:margin;mso-position-vertical-relative:text" "#,
    r##"from="72pt,100pt" to="300pt,100pt" strokecolor="#ff0000" strokeweight="4pt"/>"##,
    r#"</w:pict></w:r></w:p>"#
);

fn body_vml_line(document: &docx_model::Document) -> Option<&docx_model::VmlStroke> {
    let Block::Paragraph(paragraph) = document.sections[0].body.first()? else {
        return None;
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .find_map(|content| match content {
            RunContent::VmlStroke(stroke) => Some(stroke),
            _ => None,
        })
}

fn body_textbox(document: &docx_model::Document) -> Option<&docx_model::Textbox> {
    let Block::Paragraph(paragraph) = document.sections[0].body.first()? else {
        return None;
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .find_map(|content| match content {
            RunContent::Textbox(textbox) => Some(textbox),
            _ => None,
        })
}

/// A `v:rect` with a textbox parses with the T22f law: the content
/// paragraph, the box geometry from the VML style, and no `w:pict`
/// fallback reason (the text no longer disappears).
#[test]
fn a_vml_rect_textbox_parses_with_content_and_geometry() {
    let document = parse_body(RECT_PICT);

    let Some(textbox) = body_textbox(&document) else {
        panic!("the v:rect pict must carry a Textbox, not lose its text");
    };

    // The content paragraph, with its direct props.
    assert_eq!(textbox.paragraphs.len(), 1, "one content paragraph");
    let content = &textbox.paragraphs[0];
    assert_eq!(content.runs.len(), 1);
    assert!(matches!(&content.runs[0].content[0],
        RunContent::Text(text) if text == "Records screened"));

    // The box geometry from the VML style (pt -> twips: x 20).
    assert_eq!(textbox.position.left_tw, 881, "margin-left 44.05pt");
    assert_eq!(textbox.position.top_tw, 3242, "margin-top 162.1pt");
    assert_eq!(textbox.position.width_tw, 2972, "width 148.6pt");
    assert_eq!(textbox.position.height_tw, 829, "height 41.45pt");

    // A modeled pict is no fallback reason.
    assert!(
        !document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pict")),
        "the v:rect textbox must not land in the unsupported list"
    );
}

/// The L5-201 carrier: a `v:roundrect` is a textbox under the same
/// law (the flow-diagram boxes carry the same content and style
/// shape as the rects).
#[test]
fn b_vml_roundrect_textbox_parses_like_a_rect() {
    let roundrect = RECT_PICT.replace("<v:rect ", "<v:roundrect ");
    let roundrect = roundrect.replace("</v:rect>", "</v:roundrect>");
    assert!(roundrect.contains("<v:roundrect "), "the tag is swapped");
    let document = parse_body(&roundrect);

    let Some(textbox) = body_textbox(&document) else {
        panic!("the v:roundrect pict must carry a Textbox");
    };
    assert_eq!(textbox.paragraphs.len(), 1, "one content paragraph");
    assert_eq!(textbox.position.width_tw, 2972, "width 148.6pt");
}

/// The L5-187 carrier: a `v:group` nests its members - each member
/// textbox parses with its own geometry, transformed from the group
/// coordinate space (`coordsize`) into the anchor space, inheriting
/// the group's relative origins (the members carry none of their
/// own). A member without a textbox contributes nothing.
#[test]
fn c_vml_group_collects_the_member_textboxes_with_transformed_geometry() {
    let group_pict = concat!(
        r##"<w:p><w:r><w:pict>"##,
        r##"<v:group id="Group 1" style="position:absolute;margin-left:100pt;margin-top:50pt;width:200pt;height:100pt;z-index:251658242;mso-position-horizontal-relative:text;mso-position-vertical-relative:page" coordsize="10000,5000">"##,
        r##"<v:rect id="Rectangle A" style="position:absolute;left:2500;top:1250;width:5000;height:2500" filled="f">"##,
        r#"<v:textbox><w:txbxContent><w:p><w:r><w:t>Four</w:t></w:r></w:p></w:txbxContent></v:textbox>"#,
        r#"</v:rect>"#,
        r##"<v:shape id="Graphic 2" style="position:absolute;top:10;width:9999;height:2520" fillcolor="#28285d" stroked="f"/>"##,
        r#"</v:group></w:pict></w:r></w:p>"#
    );
    let document = parse_body(group_pict);

    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is a paragraph");
    };
    let textboxes: Vec<&docx_model::Textbox> = paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Textbox(textbox) => Some(textbox),
            _ => None,
        })
        .collect();
    assert_eq!(
        textboxes.len(),
        1,
        "the one member with a textbox emits one Textbox, the bare graphic none"
    );
    let textbox = textboxes[0];

    // The group geometry: left 100pt = 2000tw, top 50pt = 1000tw,
    // size 4000x2000tw over a 10000x5000 coordsize - the member
    // scales at 0.4.
    assert_eq!(
        textbox.position.left_tw, 3000,
        "group left 2000 + member 2500 x 0.4"
    );
    assert_eq!(
        textbox.position.top_tw, 1500,
        "group top 1000 + member 1250 x 0.4"
    );
    assert_eq!(textbox.position.width_tw, 2000, "member 5000 x 0.4");
    assert_eq!(textbox.position.height_tw, 1000, "member 2500 x 0.4");

    // The member inherits the group's relative origins (it declares
    // none of its own).
    assert_eq!(textbox.position.h_relative, TextboxRelative::Text);
    assert_eq!(textbox.position.v_relative, TextboxRelative::Page);

    // The member's own text.
    assert_eq!(textbox.paragraphs.len(), 1);
    assert!(matches!(&textbox.paragraphs[0].runs[0].content[0],
        RunContent::Text(text) if text == "Four"));

    assert!(
        !document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pict")),
        "a group with a member textbox is no fallback reason"
    );
}

/// L-PICT round 6 (law L-PICT-FRAME): a plain `v:rect` with no text
/// and an explicit hex stroke is a frame - the golden draws its
/// outline (`S` with the strokeweight, `RG` from strokecolor). It
/// emits a Textbox carrying the stroke and no `w:pict` fallback.
const FRAME_PICT: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:rect id="Frame 1" style="position:absolute;margin-left:107pt;margin-top:728.9pt;width:14pt;height:13pt;z-index:-1" filled="f" strokecolor="#1f3763" strokeweight="1pt"/>"##,
    r#"</w:pict></w:r></w:p>"#
);

/// L-PICT round 8 (law L-PICT-CHOICE), errata L-CHOICE-BOX: the
/// reference renders the Choice, never the VML twin. A textless wps
/// `rect` Choice has no primitive of its own, so dropping the twin
/// too lost the whole box (the 22 tick boxes of the L5-174..L5-184
/// complaint forms). The golden draws the box at the twin's own
/// geometry (L5-182: 13.5 x 13 pt, 1 pt stroke), so the twin serves
/// it. Any other preset keeps the round 8 silence: the twin would
/// paint a wrong outline.
const CHOICE_FALLBACK_FRAME: &str = concat!(
    r##"<w:p><w:r><mc:AlternateContent>"##,
    r##"<mc:Choice Requires="wps"><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>1000000</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>1000000</wp:posOffset></wp:positionV><wp:extent cx="1000000" cy="1000000"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/><wp:docPr id="1" name="Shape 1"/><wp:cNvGraphicFramePr/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="12700"><a:solidFill><a:srgbClr val="1F3763"/></a:solidFill></a:ln></wps:spPr><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice>"##,
    r##"<mc:Fallback><w:pict>"##,
    r##"<v:rect id="Frame 2" style="position:absolute;margin-left:107pt;margin-top:728.9pt;width:14pt;height:13pt;z-index:-1" filled="f" strokecolor="#1f3763" strokeweight="1pt"/>"##,
    r##"</w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p>"##
);

#[test]
fn e_textless_rect_choice_is_served_by_its_vml_twin() {
    let document = parse_body(CHOICE_FALLBACK_FRAME);

    let textbox = body_textbox(&document).expect("the box of the Choice is painted");
    assert!(textbox.paragraphs.is_empty() && textbox.blocks.is_empty());
    assert!(textbox.stroke.is_some(), "the outline carries its stroke");
    assert_eq!(textbox.stroke_width_tw, 20, "strokeweight 1pt");
    assert_eq!(textbox.position.width_tw, 280, "width 14pt");
    assert_eq!(textbox.position.height_tw, 260, "height 13pt");
    assert!(
        !document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pict")),
        "a painted box is no fallback reason"
    );
}

#[test]
fn e_bare_frame_of_another_preset_stays_dead_markup() {
    let arrow = CHOICE_FALLBACK_FRAME.replace(r#"prst="rect""#, r#"prst="downArrow""#);
    assert!(arrow.contains("downArrow"), "the preset is swapped");
    let document = parse_body(&arrow);

    assert!(
        body_textbox(&document).is_none(),
        "a rectangle must not stand in for an arrow"
    );
}

#[test]
fn f_plain_vml_line_emits_its_stroke_with_color_and_weight() {
    let document = parse_body(LINE_PICT);

    let Some(line) = body_vml_line(&document) else {
        panic!("a plain stroked v:line must emit its stroke, not vanish");
    };
    assert_eq!(
        line.stroke,
        Some(docx_model::Color {
            r: 0xff,
            g: 0x00,
            b: 0x00
        })
    );
    assert_eq!(line.weight_tw, 80, "strokeweight 4pt");
    assert_eq!(line.from_x_tw, 1440, "from x 72pt");
    assert_eq!(line.to_x_tw, 6000, "to x 300pt");
    assert_eq!(line.from_y_tw, 2000, "from y 100pt");
}

#[test]
fn d_plain_vml_frame_emits_its_outline_and_no_fallback() {
    let document = parse_body(FRAME_PICT);

    let Some(textbox) = body_textbox(&document) else {
        panic!("a plain v:rect frame must emit its outline, not vanish");
    };
    assert!(textbox.paragraphs.is_empty() && textbox.blocks.is_empty());
    assert_eq!(textbox.fill, None, "filled=f paints no fill");
    assert_eq!(
        textbox.stroke,
        Some(docx_model::Color {
            r: 0x1f,
            g: 0x37,
            b: 0x63
        }),
        "the hex strokecolor is the outline color"
    );
    assert_eq!(textbox.stroke_width_tw, 20, "strokeweight 1pt");
    assert_eq!(textbox.position.left_tw, 2140, "margin-left 107pt");

    assert!(
        !document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pict")),
        "a plain frame must not land in the unsupported list"
    );
}

/// The L5-191 carrier (verbatim): a `v:rect` with a `fillcolor` and no
/// text, no `path`, no `v:imagedata` - the barra gialla of the cover.
/// It paints its fill (the golden draws the yellow bar): the bare
/// filled frame emits its box with the fill, as the plain outline
/// emits its stroke. The strokes stay off (`stroked="f"`).
const FILLED_BAR_PICT: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:rect id="Rectangle 2" style="position:absolute;margin-left:-12.9pt;margin-top:272.95pt;width:464.25pt;height:3.6pt;z-index:251658240;visibility:visible" fillcolor="#fc0 [3209]" stroked="f" strokeweight="1.5pt"><w10:wrap anchorx="margin"/></v:rect>"##,
    r#"</w:pict></w:r></w:p>"#
);

/// The header watermark (verbatim census carrier): a `v:shape` with a
/// `fillcolor` and a `v:textpath` child is a text-path, not a box. Its
/// fill must NOT paint: the text-path territory is separate (L-VML-FILL
/// scoping, the five L-regressions of the blast).
const WATERMARK_PICT: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:shape id="PowerPlusWaterMarkObject1" style="position:absolute;margin-left:0;margin-top:0;width:412.4pt;height:247.4pt;rotation:315;z-index:-251657216" o:allowincell="f" fillcolor="#bfbfbf [2412]" stroked="f"><v:fill opacity=".5"/><v:textpath style="font-family:&quot;Calibri&quot;;font-size:1pt" string="DRAFT"/></v:shape>"##,
    r#"</w:pict></w:r></w:p>"#
);

#[test]
fn f_filled_watermark_with_textpath_stays_silent() {
    let document = parse_body(WATERMARK_PICT);
    assert!(
        body_textbox(&document).is_none(),
        "a text-path watermark must not paint its fill"
    );
}

/// The filled bare frame paints its fill: the barra gialla of L5-191
/// (`#fc0 [3209]`, the theme-suffixed hex) lands as a Textbox whose
/// fill is the parsed color and whose box is the VML style geometry.
#[test]
fn e_filled_bare_vml_frame_paints_its_fill() {
    let document = parse_body(FILLED_BAR_PICT);

    let Some(textbox) = body_textbox(&document) else {
        panic!("a filled bare v:rect must paint its fill, not vanish");
    };
    assert!(textbox.paragraphs.is_empty() && textbox.blocks.is_empty());
    assert_eq!(
        textbox.fill,
        Some(docx_model::Color {
            r: 0xff,
            g: 0xcc,
            b: 0x00
        }),
        "fillcolor #fc0 is the golden's 1 0.8 0 rg yellow"
    );
    assert_eq!(textbox.stroke, None, "stroked=f draws no outline");
    assert_eq!(textbox.position.width_tw, 9285, "width 464.25pt");
    assert_eq!(textbox.position.height_tw, 72, "height 3.6pt");
}

/// L-CHOICE-BOX: the bare twin keeps its own ink. The Choice colour
/// reads without its `a:shade` child, so stamping it over the twin
/// painted #4472C4 where the golden draws the shaded #2f528f family.
#[test]
fn g_bare_twin_keeps_its_own_stroke_colour() {
    let shaded = CHOICE_FALLBACK_FRAME
        .replace(
            r#"<a:srgbClr val="1F3763"/>"#,
            r#"<a:srgbClr val="4472C4"><a:shade val="50000"/></a:srgbClr>"#,
        )
        .replace("#1f3763", "#2f528f");
    let document = parse_body(&shaded);

    let stroke = body_textbox(&document)
        .and_then(|textbox| textbox.stroke)
        .expect("the outline carries its stroke");
    assert_eq!((stroke.r, stroke.g, stroke.b), (0x2f, 0x52, 0x8f));
}

/// L-CHOICE-BOX, second errata (the real L1-005): Word writes no
/// `strokecolor` for the black default, so the twin carries no ink of its
/// own and the outline of the Choice draws the box.
#[test]
fn h_a_twin_without_ink_takes_the_box_of_the_choice() {
    let plain = CHOICE_FALLBACK_FRAME
        .replace(
            r##" filled="f" strokecolor="#1f3763" strokeweight="1pt"/>"##,
            r##"><v:fill opacity="0"/></v:rect>"##,
        )
        .replace("1F3763", "000000")
        .replace(r#"<a:ln w="12700">"#, r#"<a:ln w="9525">"#);
    let document = parse_body(&plain);
    let textbox = body_textbox(&document).expect("the box of the Choice is painted");
    assert_eq!(textbox.stroke, Some(docx_model::Color { r: 0, g: 0, b: 0 }));
    assert_eq!((textbox.stroke_width_tw, textbox.fill), (15, None));
    assert_eq!(textbox.position.width_tw, 1574, "the extent of the Choice");

    let unstroked = plain.replace(r#"<a:ln w="9525">"#, "<a:ln>");
    assert!(body_textbox(&parse_body(&unstroked)).is_none());
}

/// L-VML-FILL, errata (the real L5-224): the keyword colours fill too.
#[test]
fn i_a_keyword_fillcolor_paints_the_fill() {
    let white = FILLED_BAR_PICT.replace("#fc0 [3209]", "white [3201]");
    let fill = |xml: &str| body_textbox(&parse_body(xml)).and_then(|textbox| textbox.fill);
    let paper = docx_model::Color {
        r: 255,
        g: 255,
        b: 255,
    };
    assert_eq!(fill(&white), Some(paper));
    assert_eq!(
        fill(&white.replace("fillcolor", r#"filled="f" fillcolor"#)),
        None
    );
}
