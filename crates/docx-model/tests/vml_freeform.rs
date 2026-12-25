// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3 only, as published
// by the Free Software Foundation. See the GNU Affero General Public
// License for more details. You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the law L-VMFREEFORM (lotto 30, verbale
//! `TMP\g3\wt-checkbox-group\verbale.md` §2, the lot-29 diagnosis):
//! the painted VML shape - a `v:shape` whose `path` carries polygon
//! ink (fill and/or stroke) with no textbox and no `v:imagedata`
//! (zero coexistence in the whole park, the census) - enters the
//! vocabulary as `RunContent::VmlFreeform` and discharges the honest
//! `Other(w:pict)` reason (the lot-28 bisect's residual source, the
//! L5-200 picts 0-1).
//!
//! The measured laws (all on the L5-200 golden + the lot-29 LO
//! probes): the path grammar `m`/`l`/`r`/`x`/`e` with `r` a
//! RELATIVE lineto and an empty numeric component reading 0; the
//! fill-drop predicate (a FILLED shape with >=2 subpaths loses the
//! fill when the LAST subpath is not closed with `x` or the trailing
//! `e` is missing - the member-5 mystery, 1/513 shapes); the
//! strokeweight quantization pt -> round 1/100 mm -> round twips
//! (probe A, seven points exact); the default fillcolor WHITE (probe
//! B) and the default coordsize 1000x1000 (507/513 shapes); the
//! group member keeping its RAW geometry with the group transform
//! riding along (the L-VMLRECT chain, now for polygon ink).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, Document, Feature, RunContent, TextboxRelative, VmlFreeform, parse};
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full document.
fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The freeforms of the first paragraph's runs.
fn freeforms(document: &Document) -> Vec<VmlFreeform> {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::VmlFreeform(freeform) => Some(freeform.clone()),
            _ => None,
        })
        .collect()
}

fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

/// One painted shape, the verbatim L5-200 blue banner (pict 1): a
/// top-level `v:shape` with a two-subpath path, filled #0072bc.
const BANNER: &str = concat!(
    r##"<w:pict><v:shape style="position:absolute;margin-left:479.381012pt;margin-top:3.419866pt;"##,
    r##"width:88pt;height:35.450pt;mso-position-horizontal-relative:page;"##,
    r##"mso-position-vertical-relative:paragraph;z-index:1120" coordorigin="9588,68" "##,
    r##"coordsize="1760,709" path="m11347,68l9588,68,9588,777,11347,777,11347,68xe" "##,
    r##"filled="true" fillcolor="#0072bc" stroked="false"><w10:wrap type="none"/></v:shape></w:pict>"##,
);

/// The verbatim L5-200 group (pict 0, members abridged to the purple
/// circle): `v:group` with coordorigin/coordsize, one painted member.
const GROUP: &str = concat!(
    r##"<w:pict><v:group style="position:absolute;margin-left:28.346901pt;margin-top:3.419866pt;"##,
    r##"width:71.55pt;height:65.75pt;mso-position-horizontal-relative:page;"##,
    r##"mso-position-vertical-relative:paragraph;z-index:1096" coordorigin="567,68" "##,
    r##"coordsize="1431,1315">"##,
    r##"<v:shape style="position:absolute;left:945;top:302;width:675;height:954" "##,
    r##"coordorigin="946,302" coordsize="675,954" "##,
    r##"path="m1283,302l1045,541,1283,1256,1521,1018,1283,302xe" "##,
    r##"filled="true" fillcolor="#6c2672" stroked="false"/></v:group></w:pict>"##,
);

/// The banner pict in a run, with a custom `path` attribute (the
/// grammar and fill-drop probes swap it).
fn banner_body(path: &str) -> String {
    format!(
        r#"<w:p><w:r>{}</w:r></w:p>"#,
        BANNER.replace(
            r##"path="m11347,68l9588,68,9588,777,11347,777,11347,68xe""##,
            &format!(r#"path="{path}""#)
        )
    )
}

/// The banner pict in a run with the stroke declarations swapped in.
fn banner_attrs(extra: &str) -> String {
    format!(
        r#"<w:p><w:r>{}</w:r></w:p>"#,
        BANNER.replace(r##"stroked="false""##, extra)
    )
}

#[test]
fn painted_shape_parses_as_freeform_and_discharges_the_reason() {
    // The law: the bare painted shape emits `RunContent::VmlFreeform`
    // (the L5-200 banner, verbatim geometry) and the pict-level
    // honest reason is gone.
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:t>x</w:t></w:r><w:r>{BANNER}</w:r></w:p>"#
    ));
    let freeforms = freeforms(&document);
    assert_eq!(freeforms.len(), 1, "the banner emits one freeform");
    assert!(
        features(&document).is_empty(),
        "Other(w:pict) is discharged - the lot-28 bisect's residual source"
    );
}

#[test]
fn path_grammar_moves_lines_and_closes() {
    // The law: `m` opens a subpath, `l` lines, `x` closes, `e` ends;
    // an `r` segment is a RELATIVE lineto (delta from the current
    // point, the v-rline probe: m920,380 l944,380 r20,20 lands on
    // (964,400)); an empty numeric component reads 0 (the v-empty
    // probe: l944,,40,44 pairs as (944,0),(40,44)).
    let document = parse_body(&banner_body("m100,100l200,100r20,20l200,180xe"));
    let f = &freeforms(&document)[0];
    assert_eq!(f.subpaths.len(), 1, "one subpath");
    assert_eq!(
        f.subpaths[0],
        vec![
            (100.0, 100.0),
            (200.0, 100.0),
            (220.0, 120.0),
            (200.0, 180.0)
        ],
        "m, l, r (relative) and l again - measured v-rline"
    );
    assert!(f.subpaths_closed[0], "the x closes the subpath");
}

#[test]
fn empty_path_components_read_zero() {
    // The v-empty probe: `l944,,40,44` pairs as (944,0),(40,44) - the
    // empty numeric component is 0, never a parse failure.
    let document = parse_body(&banner_body("m10,10l944,,40,44xe"));
    let f = &freeforms(&document)[0];
    assert_eq!(
        f.subpaths[0],
        vec![(10.0, 10.0), (944.0, 0.0), (40.0, 44.0)],
        "the empty component reads 0 - measured v-empty"
    );
}

#[test]
fn multi_subpath_paths_keep_every_subpath() {
    // The law: each `m` opens a new subpath (the banner's holes and
    // the member-5 seven-subpath icon, the v-* probes).
    let document = parse_body(&banner_body(
        "m0,0l10,0,10,10,0,10xm20,0l30,0,30,10,20,10xe",
    ));
    let f = &freeforms(&document)[0];
    assert_eq!(f.subpaths.len(), 2, "two subpaths");
    assert_eq!(f.subpaths[0][0], (0.0, 0.0));
    assert_eq!(f.subpaths[1][0], (20.0, 0.0));
    assert_eq!(f.subpaths_closed, vec![true, true]);
}

#[test]
fn fill_drops_when_the_last_subpath_stays_open() {
    // The law (the L5-200 member-5 mystery, probes v-two-unclosed /
    // v-first-closed / v-both-closed / v-one-only / v-no-e): a FILLED
    // shape with two or more subpaths loses its fill when the LAST
    // subpath is not closed with `x` (or the trailing `e` is
    // missing); a single-subpath fill closes implicitly; the strokes
    // of the same path always render (probe v-fill1).
    let unclosed = banner_body("m0,0l10,0,10,10,0,10,0,0m20,0l30,0,30,10,20,10,20,0e");
    let closed = banner_body("m0,0l10,0,10,10,0,10,0,0xm20,0l30,0,30,10,20,10,20,0xe");
    let single = banner_body("m0,0l10,0,10,10,0,10,0,0e");
    assert!(
        freeforms(&parse_body(&unclosed))[0].fill.is_none(),
        "two subpaths, last open: the fill drops (L5-200 member 5)"
    );
    assert!(
        freeforms(&parse_body(&closed))[0].fill.is_some(),
        "two subpaths, last closed: the fill renders (v-both-closed)"
    );
    assert!(
        freeforms(&parse_body(&single))[0].fill.is_some(),
        "one subpath, open: the fill renders (v-one-only)"
    );
}

#[test]
fn stroke_weight_quantizes_through_mm100_and_twips() {
    // The law (probe A, seven points exact): the emitted stroke width
    // is the declared one rounded to 1/100 mm, then rounded to twips
    // - .57pt -> 20 (1/100mm) -> 11 tw = 0.55pt; .673pt -> 24 -> 14
    // tw = 0.70pt (the golden's `q 0.7 w`); 1.0947mm -> 109 -> 62 tw.
    let document = parse_body(&banner_attrs(
        r##"stroked="true" strokeweight=".57pt" strokecolor="#000000""##,
    ));
    let f = &freeforms(&document)[0];
    assert_eq!(
        f.stroke_width_tw, 11,
        ".57pt -> 20 (1/100mm) -> 11 tw = 0.55pt"
    );
    let mm = parse_body(&banner_attrs(
        r##"stroked="true" strokeweight="1.0947mm" strokecolor="#000000""##,
    ));
    assert_eq!(
        freeforms(&mm)[0].stroke_width_tw,
        62,
        "1.0947mm -> 109 (1/100mm) -> 62 tw = 3.1pt"
    );
}

#[test]
fn default_fill_is_white_and_default_coordsize_is_1000() {
    // The law: a filled shape without `fillcolor` renders WHITE
    // (probe B: fill=1 1 1); a shape without `coordsize` reads the
    // VML default 1000x1000 (507 of the 513 censused shapes).
    let stripped = BANNER
        .replace(r##" fillcolor="#0072bc""##, "")
        .replace(r#" coordorigin="9588,68" coordsize="1760,709""#, "");
    let document = parse_body(&format!(r#"<w:p><w:r>{stripped}</w:r></w:p>"#));
    let f = &freeforms(&document)[0];
    assert_eq!(
        f.fill,
        Some(docx_model::Color {
            r: 255,
            g: 255,
            b: 255
        })
    );
    assert_eq!(f.coord_size, (1000.0, 1000.0));
    assert_eq!(f.coord_origin, (0.0, 0.0), "the default coordorigin is 0,0");
}

#[test]
fn group_members_keep_the_raw_geometry_and_the_transform() {
    // The law: the member's path lives in its own coordorigin/
    // coordsize space, normalized into the member box (group-local
    // units), then scaled by the group's coordsize onto the group's
    // anchor box - the L-VMLRECT chain, now for polygon ink. The
    // parse keeps the member geometry RAW (the engine walk owns the
    // transform); the measured L5-200 purple circle: member box
    // (945,302,675,954), coord window (946,302)-(1621,1256), group
    // (567,68,1431,1315) - the golden's f* bbox 47.25..80.95 pt.
    let document = parse_body(&format!(r#"<w:p><w:r>{GROUP}</w:r></w:p>"#));
    let freeforms = freeforms(&document);
    assert_eq!(freeforms.len(), 1, "the group member emits its freeform");
    let f = &freeforms[0];
    assert_eq!(
        f.position.left_tw, 945,
        "the member left in group-local units"
    );
    assert_eq!(f.position.width_tw, 675);
    assert_eq!(f.coord_origin, (946.0, 302.0));
    assert_eq!(f.coord_size, (675.0, 954.0));
    // The group transform rides along: the L5-200 group anchors at
    // 28.346901 pt (567 tw after the mm100 round-trip), its coord
    // window opens at (567,68) and its scale is 1431/1431 = 1.
    let group = f
        .group
        .as_ref()
        .expect("the member carries the group transform");
    assert_eq!(
        group.left_tw, 567,
        "the group anchor left, mm100 round-trip"
    );
    assert_eq!(group.origin_x, 567.0);
    assert_eq!(group.scale_x, 1.0);
}

#[test]
fn a_theme_suffixed_fillcolor_keeps_its_hex() {
    // ERRATA (L-SSIM-191): this test used to pin the honest reason
    // for theme-suffixed colours (`#0a121c [484]`). The measured law
    // supersedes it: Word's theme hint after the hex is ignored and
    // the declared hex is kept (family evidence: 10 documents improve,
    // 0 regress, and L5-230 - the document the old pin protected -
    // is byte-stable at 0.8059). The freeform now enters the
    // vocabulary carrying its declared fill.
    let themed = BANNER.replace(r##"fillcolor="#0072bc""##, r##"fillcolor="#0a121c [484]""##);
    let document = parse_body(&format!(r#"<w:p><w:r>{themed}</w:r></w:p>"#));
    let shapes = freeforms(&document);
    let freeform = shapes
        .first()
        .expect("the theme-suffixed colour keeps the shape in the vocabulary");
    let fill = freeform
        .fill
        .expect("the declared fill survives the theme hint");
    assert_eq!((fill.r, fill.g, fill.b), (0x0a, 0x12, 0x1c));
}

/// A page-anchored group whose window opens at (`origin`), 1 twip per
/// unit, around `members`.
fn page_group(origin: &str, members: &str) -> Vec<VmlFreeform> {
    let style = concat!(
        "position:absolute;margin-left:0;margin-top:0;width:500pt;height:500pt;z-index:-2;",
        "mso-position-horizontal-relative:page;mso-position-vertical-relative:page"
    );
    freeforms(&parse_body(&format!(
        r#"<w:p><w:r><w:pict><v:group style="{style}" coordorigin="{origin}" coordsize="10000,10000">{members}</v:group></w:pict></w:r></w:p>"#
    )))
}

const SQUARE: &str =
    r##"coordsize="100,100" path="m0,0l100,0,100,100xe" fillcolor="#112233" stroked="f""##;

#[test]
fn an_omitted_coordinate_of_the_origin_is_zero() {
    // L5-198: coordorigin=",283".
    let member = format!(
        r#"<v:shape style="position:absolute;left:300;top:700;width:100;height:100" {SQUARE}/>"#
    );
    let window = |origin: &str| {
        let group = page_group(origin, &member)[0].group.expect("a member");
        (group.origin_x, group.origin_y)
    };
    assert_eq!(window(",283"), (0.0, 283.0));
    assert_eq!(window("283,"), (283.0, 0.0));
    assert_eq!(window("283"), (283.0, 0.0));
}

#[test]
fn a_nested_group_stands_in_its_parent() {
    // L5-198: the logos are groups inside the page group.
    let nested = format!(
        concat!(
            r#"<v:group style="position:absolute;left:600;top:900;width:400;height:200" "#,
            r#"coordorigin="600,900" coordsize="200,100">"#,
            r#"<v:shape style="position:absolute;left:650;top:950;width:50;height:50" {}/></v:group>"#
        ),
        SQUARE
    );
    let shape = &page_group("100,300", &nested)[0];
    let group = shape.group.expect("the nested transform");
    assert_eq!((group.left_tw, group.top_tw), (500, 600));
    assert_eq!((group.scale_x, group.scale_y), (2.0, 2.0));
    assert_eq!((group.origin_x, group.origin_y), (600.0, 900.0));
    assert_eq!(shape.position.h_relative, TextboxRelative::Page);
    assert_eq!(shape.position.v_relative, TextboxRelative::Page);
    assert_eq!(shape.position.z_index, -2);
}

#[test]
fn the_bare_rects_and_the_lines_of_a_group_paint() {
    // L5-170 (L-VMLGROUPINK): the page background is a filled rect, the
    // table rules are lines; a line without length leaves no trace.
    let shapes = page_group(
        "100,300",
        concat!(
            r##"<v:rect style="position:absolute;left:300;top:700;width:200;height:50" fillcolor="#112233" stroked="f"/>"##,
            r##"<v:line style="position:absolute" from="700,900" to="200,900" strokecolor="white" strokeweight="1pt"/>"##,
            r##"<v:line style="position:absolute" from="700,900" to="700,900" strokecolor="white" strokeweight="1pt"/>"##,
        ),
    );
    assert_eq!(shapes.len(), 2);
    let rect = &shapes[0];
    assert_eq!(rect.position.left_tw, 300);
    assert_eq!(rect.position.height_tw, 50);
    assert_eq!(rect.subpaths[0].len(), 4);
    assert!(rect.fill.is_some() && rect.stroke.is_none());
    let line = &shapes[1];
    assert!(line.fill.is_none() && line.stroke.is_some());
    assert_eq!((line.position.left_tw, line.position.top_tw), (200, 900));
    assert_eq!((line.position.width_tw, line.position.height_tw), (500, 0));
    assert_eq!(line.subpaths, vec![vec![(1000.0, 0.0), (0.0, 0.0)]]);
    assert_eq!(line.stroke_width_tw, 20);
    assert_eq!(line.position.z_index, -2);
}
