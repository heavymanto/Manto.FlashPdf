// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3 only, as published
// by the Free Software Foundation. See the GNU Affero General Public
// License for more details. You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the painted VML freeform collection (lotto 30, law
//! L-VMFREEFORM, verbale `TMP\g3\wt-checkbox-group\verbale.md` §2):
//! the anchored polygon the parser now emits - zero flow
//! consumption, absolute placement through the L-VMLRECT chain (the
//! textbox twin `assign` law), the group transform measured on the
//! L5-200 golden (the purple circle at page x 945..1619 tw), the
//! z-order (top-level shapes in ascending z, group members in
//! document order) and the header-part collection (the L5-198
//! header2.xml shapes, page/page relatives, every page of the
//! section). Ratifica differita (pattern campagna).

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T20a fixture (docDefaults Probe 11 pt,
/// after=0, an empty default paragraph style).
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
        support::W_NS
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

/// One painted shape, page/page relatives (the L5-198 header twin):
/// the box at (567, 1134) tw after the mm100 round-trip of the
/// declared 28.35/56.7 pt, size 1760x709, the banner polygon inside.
const PAGE_SHAPE: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:shape style="position:absolute;margin-left:28.35pt;margin-top:56.7pt;"##,
    r##"width:88pt;height:35.45pt;mso-position-horizontal-relative:page;"##,
    r##"mso-position-vertical-relative:page;z-index:5" coordorigin="9588,68" "##,
    r##"coordsize="1760,709" path="m11347,68l9588,68,9588,777,11347,777,11347,68xe" "##,
    r##"filled="true" fillcolor="#0072bc" stroked="false">"##,
    r##"<v:fill type="solid"/></v:shape></w:pict></w:r></w:p>"##,
);

/// The L5-200 group (page/page in this fixture so the y is pinnable):
/// one painted member, the purple circle - the measured transform
/// chain lands its box at page x 945, y 1134 + (302-68) = 1368.
const GROUP_SHAPE: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:group style="position:absolute;margin-left:28.346901pt;margin-top:56.7pt;"##,
    r##"width:71.55pt;height:65.75pt;mso-position-horizontal-relative:page;"##,
    r##"mso-position-vertical-relative:page;z-index:1096" coordorigin="567,68" "##,
    r##"coordsize="1431,1315">"##,
    r##"<v:shape style="position:absolute;left:945;top:302;width:675;height:954" "##,
    r##"coordorigin="946,302" coordsize="675,954" "##,
    r##"path="m1283,302l1045,541,1283,1256,1521,1018,1283,302xe" "##,
    r##"filled="true" fillcolor="#6c2672" stroked="false"/></v:group></w:pict></w:r></w:p>"##,
);

#[test]
fn a_toplevel_freeform_places_page_absolute_and_discharges_the_reason() {
    // The law: the shape's box lands at the mm100-round-trip anchor
    // (28.35 pt -> 567 tw, 56.7 pt -> 1134 tw), size 1760x709, the
    // path normalized into the box as integer twip offsets, the fill
    // #0072bc; the painted shape is no fallback reason.
    let dir = TempDir::new("vmff-top");
    let composed = compose(
        DocxSpec::a4(&["corpo"])
            .with_extra_body(PAGE_SHAPE)
            .with_styles(&styles()),
        &dir,
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a painted freeform is no reason"
    );
    let page = &composed.document.pages[0];
    assert_eq!(page.freeforms.len(), 1, "one freeform on the page");
    let f = &page.freeforms[0];
    assert_eq!(
        f.x_tw,
        Twips::new(567),
        "28.35pt -> 567 tw (mm100 round-trip)"
    );
    assert_eq!(
        f.y_tw,
        Twips::new(1134),
        "56.7pt -> 1134 tw (mm100 round-trip)"
    );
    assert_eq!(f.width_tw, Twips::new(1760));
    assert_eq!(f.height_tw, Twips::new(709));
    assert_eq!(
        f.subpaths,
        vec![vec![
            (Twips::new(1759), Twips::new(0)),
            (Twips::new(0), Twips::new(0)),
            (Twips::new(0), Twips::new(709)),
            (Twips::new(1759), Twips::new(709)),
            (Twips::new(1759), Twips::new(0)),
        ]],
        "the path normalized into the box, integer twips"
    );
    assert_eq!(f.subpaths_closed, vec![true]);
    let fill = f.fill.expect("the banner is filled");
    assert_eq!((fill.r * 255.0).round() as u8, 0x00);
    assert_eq!((fill.g * 255.0).round() as u8, 0x72);
    assert_eq!((fill.b * 255.0).round() as u8, 0xbc);
    assert!(f.stroke.is_none(), "stroked=false");
}

#[test]
fn a_group_member_transforms_into_the_anchor_space() {
    // The measured L5-200 chain: the member box (945,302,675,954,
    // group-local) maps through the group (anchor 567/1134 tw, coord
    // window (567,68), scale 1) onto page (945, 1368), the path
    // points normalized against the member's own coord window
    // (946,302)+675x954 - the golden's purple-circle f* bbox.
    let dir = TempDir::new("vmff-group");
    let composed = compose(
        DocxSpec::a4(&["corpo"])
            .with_extra_body(GROUP_SHAPE)
            .with_styles(&styles()),
        &dir,
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert_eq!(page.freeforms.len(), 1);
    let f = &page.freeforms[0];
    assert_eq!(f.x_tw, Twips::new(945), "567 + (945-567) x 1");
    assert_eq!(f.y_tw, Twips::new(1368), "1134 + (302-68) x 1");
    assert_eq!(f.width_tw, Twips::new(675));
    assert_eq!(f.height_tw, Twips::new(954));
    assert_eq!(
        f.subpaths,
        vec![vec![
            (Twips::new(337), Twips::new(0)),
            (Twips::new(99), Twips::new(239)),
            (Twips::new(337), Twips::new(954)),
            (Twips::new(575), Twips::new(716)),
            (Twips::new(337), Twips::new(0)),
        ]],
        "the path in member coord space, normalized into the member box"
    );
}

#[test]
fn toplevel_freeforms_sort_by_ascending_z() {
    // The law (probe E, variant 2): the top-level shapes of a page
    // paint in ASCENDING z order (the higher z paints last, on top);
    // the group members keep their document order (probe D). The
    // high-z shape is declared FIRST here - the stable z sort must
    // still paint it LAST.
    let hi = PAGE_SHAPE.replace(r#"z-index:5"#, r#"z-index:1120"#);
    let lo = PAGE_SHAPE
        .replace(r#"z-index:5"#, r#"z-index:1096"#)
        .replace(r##"fillcolor="#0072bc""##, r##"fillcolor="#123456""##);
    let dir = TempDir::new("vmff-z");
    let composed = compose(
        DocxSpec::a4(&["corpo"])
            .with_extra_body(&format!("{hi}{lo}"))
            .with_styles(&styles()),
        &dir,
    );
    let page = &composed.document.pages[0];
    assert_eq!(page.freeforms.len(), 2, "both shapes collected");
    let first = &page.freeforms[0];
    let fill = first.fill.expect("filled");
    assert_eq!(
        (fill.g * 255.0).round() as u8,
        0x34,
        "the z=1096 shape paints before the z=1120 one (stable ascending z)"
    );
    let second = &page.freeforms[1];
    let fill = second.fill.expect("filled");
    assert_eq!(
        (fill.g * 255.0).round() as u8,
        0x72,
        "the z=1120 shape (declared first) paints last"
    );
}

#[test]
fn the_paragraph_keyword_anchors_at_the_text_area_top() {
    // The measured L5-200 law: the literal `paragraph` keyword of
    // `mso-position-vertical-relative` (not a classic VML value -
    // the Word of the carrier writes it) anchors the shape at the
    // TEXT AREA TOP in LibreOffice, not at the host paragraph's
    // line-box top: the golden's banner box sits at
    // 549 tw = text_top 480 + offset 69 (mm100 round-trip of
    // 3.419866 pt), while the line-box top would say 568 (the
    // before 88 above it). This fixture's text top is the default
    // margin 720, so the shape lands at 720 + 69 = 789.
    let shape = PAGE_SHAPE.replace(
        r#"mso-position-vertical-relative:page"#,
        r#"mso-position-vertical-relative:paragraph"#,
    );
    let shape = shape.replace(r#"margin-top:56.7pt"#, r#"margin-top:3.419866pt"#);
    let dir = TempDir::new("vmff-para");
    let composed = compose(
        DocxSpec::a4(&["corpo"])
            .with_extra_body(&shape)
            .with_styles(&styles()),
        &dir,
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert_eq!(page.freeforms.len(), 1);
    assert_eq!(
        page.freeforms[0].y_tw,
        Twips::new(789),
        "the paragraph keyword anchors at text_top (720) + 69, not the line-box top"
    );
    assert_eq!(
        page.freeforms[0].x_tw,
        Twips::new(567),
        "the H page law stays"
    );
}

#[test]
fn a_header_freeform_renders_on_every_page_of_the_section() {
    // The L5-198 header2.xml law: a painted shape in a header part
    // with page/page relatives renders on EVERY page carrying that
    // header, at the page-absolute coordinates.
    let header = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:hdr xmlns:w="{}">{}</w:hdr>"#,
        ),
        support::W_NS,
        PAGE_SHAPE
    );
    let body: Vec<&str> = (0..150).map(|_| "corpo").collect();
    let dir = TempDir::new("vmff-hf");
    let composed = compose(
        DocxSpec::a4(&body)
            .with_styles(&styles())
            .with_header(&header),
        &dir,
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert!(composed.document.pages.len() >= 2, "two body pages");
    for page in &composed.document.pages {
        assert_eq!(page.freeforms.len(), 1, "the header shape on every page");
        assert_eq!(page.freeforms[0].x_tw, Twips::new(567));
        assert_eq!(page.freeforms[0].y_tw, Twips::new(1134));
    }
}

#[test]
fn header_shapes_that_share_a_box_all_render() {
    // L5-198: the letters of a logo are one shape each, all with the
    // box and the window of the whole logo (L-VMLNEST).
    let letter =
        |path: &str| PAGE_SHAPE.replace("m11347,68l9588,68,9588,777,11347,777,11347,68xe", path);
    let header = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr xmlns:w="{}">{}{}</w:hdr>"#,
        support::W_NS,
        letter("m9588,68l9700,68,9700,777xe"),
        letter("m9900,68l9999,68,9999,777xe"),
    );
    let dir = TempDir::new("vmff-hf-letters");
    let composed = compose(
        DocxSpec::a4(&["corpo"])
            .with_styles(&styles())
            .with_header(&header),
        &dir,
    );
    assert_eq!(composed.document.pages[0].freeforms.len(), 2);
}
