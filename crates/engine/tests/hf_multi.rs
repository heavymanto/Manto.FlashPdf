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

//! L1 tests of the multi-line header/footer content (task T28d,
//! DOCK-ADV series, causes C-H2/C-H3 - laws HF-L3/HF-L4 of the
//! passo-0 verbale `TMP\t28\t28d\passo0\verbale-passo0.md`): a part
//! with several paragraphs (or one that wraps) composes ALL its
//! lines - the header stacks down from the anchor, the footer
//! bottom-anchors its last line - and an inline drawing inside a
//! part composes on its own line like the body figures (T19 law
//! 5.2). Everything is observed through the public compose result.
//!
//! The probe-face numbers, frozen by the T20a/T19 fixtures: A = 176
//! and D = 44 at 11 pt, single = 220 with zero spacing - so the
//! R-04 boundary step between two part lines is 220. Header anchor
//! 360, footer anchor 16838 - 360 = 16478; body top 720 (a plain
//! body line at 896). The figure: extent 1905000 x 952500 EMU =
//! 3000 x 1500 tw, a 6 x 3 flat PNG; a centered 3000 tw image on
//! the 10466 tw column starts at 4453.
//!
//! The image-line descent law (HF-L4, measured on the DOCK-ADV
//! footer banner): an image-only line in a part carries D = 0 - the
//! image bottom sits ON the anchor. This diverges from the body
//! image line (T19: the pilcrow's 44), both laws measured on their
//! own ground; the divergence is declared in the verbale.
//!
//! RED stage: runtime - the single-line law and the image reason
//! still hold (a multi-paragraph part and a part carrying a drawing
//! render nothing and report).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use pdf_out::{RenderImage, RenderImagePixels, RenderPage};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WP_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PIC_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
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

/// A `w:hdr` part wrapping the given inner XML.
fn hdr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">{inner}</w:hdr>"#,
        support::W_NS
    )
}

/// A `w:ftr` part wrapping the given inner XML.
fn ftr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">{inner}</w:ftr>"#,
        support::W_NS
    )
}

/// One centered paragraph of a part with the probe rPr (the
/// campaign shape: one ¶, `jc=center`).
fn hf_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        RPR, text
    )
}

/// `n` six-letter words separated by single spaces.
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

/// One paragraph per page: every paragraph but the last closes with
/// a hard page-break run.
fn paged_body(pages: &[&str]) -> String {
    let mut body = String::new();
    for (index, text) in pages.iter().enumerate() {
        let br = if index + 1 == pages.len() {
            ""
        } else {
            r#"<w:r><w:br w:type="page"/></w:r>"#
        };
        body.push_str(&format!(
            concat!(r#"<w:p><w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>{}</w:p>"#,),
            RPR, text, br
        ));
    }
    body
}

/// A header/footer part whose only paragraph carries an inline
/// drawing of the campaign extent (3000 x 1500 tw), centered - the
/// DOCK-ADV logo shape. `root` is `hdr` or `ftr`.
fn image_part(root: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:{}"#,
            r#" xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="{}" xmlns:a="{}" xmlns:pic="{}">"#,
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:docPr id="1" name="Logo 1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdImg1"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r></w:p></w:{}>"#,
        ),
        root,
        support::W_NS,
        R_NS,
        WP_NS,
        A_NS,
        PIC_NS,
        root
    )
}

/// The per-part rels of an image-carrying part (T20a shape): the
/// image relationship lives in the part's own rels.
fn image_part_rels() -> String {
    concat!(
        r#"<?xml version="1.0"?><Relationships"#,
        r#" xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdImg1""#,
        r#" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image""#,
        r#" Target="media/logo.png"/></Relationships>"#,
    )
    .to_string()
}

fn base(paragraphs: &[&str]) -> DocxSpec {
    DocxSpec::a4(paragraphs).with_styles(&styles())
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// Whether the page carries a line at the baseline.
fn has_line_at(page: &RenderPage, baseline: i32) -> bool {
    page.lines
        .iter()
        .any(|line| line.baseline_tw.get() == baseline)
}

/// The decision reasons as "Debug-of-feature@location" strings.
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

// --- HF-L3: the multi-paragraph stack ---------------------------------------

#[test]
fn two_paragraph_header_places_both_lines() {
    // Two paragraphs in a header: the first line anchors at 360 +
    // 176 = 536, the second follows at the R-04 boundary step
    // (round(44 + 176) = 220) = 756; the whole extent clamps the
    // text area (800), pushing the body from 896 to 976.
    let dir = TempDir::new("hf-multi-hdr");
    let header = hdr(&format!("{}{}", hf_para("riga uno"), hf_para("riga due")));
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert!(
        has_line_at(page, 536),
        "the first line anchors at the header anchor"
    );
    assert!(
        has_line_at(page, 756),
        "the second line follows at the boundary step"
    );
    assert!(
        has_line_at(page, 976),
        "the two-line extent pushes the body down"
    );
    assert!(
        !has_line_at(page, 896),
        "the body no longer sits at the margin top"
    );
}

#[test]
fn two_paragraph_footer_bottom_anchors_the_last_line() {
    // The footer is bottom-anchored: the LAST line's bottom sits on
    // the footer anchor (baseline 16478 - 44 = 16434), the first
    // line a boundary step above (16214). The body stays at 896 -
    // one line, no floor pressure.
    let dir = TempDir::new("hf-multi-ftr");
    let footer = ftr(&format!("{}{}", hf_para("riga uno"), hf_para("riga due")));
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert!(
        has_line_at(page, 16214),
        "the first line sits a boundary step above"
    );
    assert!(
        has_line_at(page, 16434),
        "the last line bottom-anchors on the anchor"
    );
    assert!(has_line_at(page, 896), "the body is unaffected");
}

#[test]
fn empty_then_text_footer_places_the_pilcrow_line_above() {
    // The DOCK-ADV footer shape: an empty paragraph before the
    // banner paragraph. The empty one keeps its pilcrow line (no
    // runs, baseline 16214) above the text line (16434).
    let dir = TempDir::new("hf-empty-first");
    let footer = ftr(&format!(r#"<w:p/>{}"#, hf_para("riga")));
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    let pilcrow = page
        .lines
        .iter()
        .find(|line| line.baseline_tw.get() == 16214)
        .expect("the empty paragraph keeps its pilcrow line");
    assert!(pilcrow.runs.is_empty(), "the pilcrow line carries no runs");
    assert!(has_line_at(page, 16434), "the text line bottom-anchors");
}

#[test]
fn wrapping_footer_places_both_lines() {
    // One paragraph, but 16 six-letter words measure 569.25 pt
    // against the 523.3 pt column: two broken lines, the same
    // stacking law as the two-paragraph footer (16214/16434).
    let dir = TempDir::new("hf-wrap");
    let footer = ftr(&hf_para(&words(16)));
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert!(
        has_line_at(page, 16214),
        "the first wrapped line sits above"
    );
    assert!(
        has_line_at(page, 16434),
        "the last wrapped line bottom-anchors"
    );
}

#[test]
fn field_carrying_two_paragraph_footer_fills_per_page() {
    // The T20b per-page law composed with the multi-paragraph one:
    // a PAGE field in the first of two footer paragraphs places
    // BOTH lines on every page, each composed with that page's
    // value (the wrap law re-checked per page).
    let dir = TempDir::new("hf-field-multi");
    let footer = ftr(&format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r>{}<w:t xml:space="preserve">Pagina </w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:t xml:space="preserve">1</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r#"</w:p>"#,
            r#"{}"#,
        ),
        RPR,
        hf_para("riga")
    ));
    let spec = base(&[])
        .with_extra_body(&paged_body(&["prima", "seconda"]))
        .with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.pages.len(), 2);
    for page in &composed.document.pages {
        assert!(has_line_at(page, 16214), "the field line sits above");
        assert!(has_line_at(page, 16434), "the text line bottom-anchors");
    }
}

// --- HF-L4: the images inside a part ----------------------------------------

#[test]
fn image_in_header_composes_on_its_own_line() {
    // The T19 law 5.2 inside a part: the drawing composes on its
    // own line, the image ascent extends the line (baseline 360 +
    // 1500 = 1860), the extent clamps the text area (1860) and
    // pushes the body to 2036. The honest image reason is gone.
    let dir = TempDir::new("hf-image-hdr");
    let mut spec = base(&["Corpo"]);
    spec.hf_parts
        .push(("word/header1.xml".to_string(), image_part("hdr")));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), image_part_rels()));
    spec.media
        .push(("word/media/logo.png".to_string(), flat_png(6, 3, 2, 0x80)));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(
        composed.document.images.len(),
        1,
        "the PNG interns as one XObject"
    );
    let page = &composed.document.pages[0];
    let line = page
        .lines
        .iter()
        .find(|line| line.baseline_tw.get() == 1860)
        .expect("the image line anchors at 360 + 1500");
    assert!(
        line.runs.is_empty(),
        "the image sits alone on its line (mixed text+image stays a declared lacuna)"
    );
    assert_eq!(
        line.images,
        vec![RenderImage {
            image: 0,
            x_tw: Twips::new(4453),
            y_tw: Twips::new(0),
            width_tw: Twips::new(3000),
            height_tw: Twips::new(1500),
            floating: false,
            behind_doc: false,
            crop: None,
        }],
        "the centered figure: 720 + (10466 - 3000) / 2, extent from EMU, bottom on the baseline"
    );
    assert!(
        has_line_at(page, 2036),
        "the image extent (clamp 1860) pushes the body down"
    );
    assert!(!has_line_at(page, 896));
}

/// A header part whose single paragraph carries two adjacent inline
/// drawings with no text between them (the L4-074 letterhead shape):
/// the second drawing shares the first one's line.
fn two_adjacent_images_part(root: &str) -> String {
    let drawing = |id: u32, cx: u32, cy: u32| {
        format!(
            concat!(
                r#"<w:r><w:drawing>"#,
                r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
                r#"<wp:extent cx="{}" cy="{}"/>"#,
                r#"<wp:docPr id="{}" name="Logo {}"/>"#,
                r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
                r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="{}" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
                r#"<pic:blipFill><a:blip r:embed="rIdImg1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
                r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#,
                r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
                r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#,
            ),
            cx, cy, id, id, id, cx, cy
        )
    };
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:{} xmlns:w="{}" xmlns:r="{}" xmlns:wp="{}" xmlns:a="{}" xmlns:pic="{}">"#,
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{}{}</w:p></w:{}>"#,
        ),
        root,
        support::W_NS,
        R_NS,
        WP_NS,
        A_NS,
        PIC_NS,
        drawing(1, 1905000, 952500),
        drawing(2, 1200000, 800000),
        root
    )
}

#[test]
fn two_adjacent_images_in_a_header_share_one_line() {
    // L4-074 (golden master): two adjacent inline drawings with no
    // text between them sit on one common baseline. The header's
    // single line carries both images; the body follows the one-line
    // extent (baseline 360 + 1500 = 1860 -> the body starts at 2036).
    let dir = TempDir::new("hf-two-images-hdr");
    let mut spec = base(&["Corpo"]);
    spec.hf_parts.push((
        "word/header1.xml".to_string(),
        two_adjacent_images_part("hdr"),
    ));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), image_part_rels()));
    spec.media
        .push(("word/media/logo.png".to_string(), flat_png(6, 3, 2, 0x80)));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    let line = page
        .lines
        .iter()
        .find(|line| line.images.len() == 2)
        .expect("both adjacent images compose on one line");
    assert_eq!(line.images[0].y_tw, line.images[1].y_tw, "common baseline");
    assert!(has_line_at(page, 1860), "one-line extent, not two");
    assert!(
        !has_line_at(page, 2036 + 1500),
        "the second image is not on its own line"
    );
}

#[test]
fn image_in_footer_bottom_anchors_the_image_bottom_on_the_anchor() {
    // The measured DOCK-ADV banner law: an image-only line carries
    // zero descent, so the image BOTTOM sits on the footer anchor
    // (baseline 16478 - 0), NOT a pilcrow descent above it (16434).
    let dir = TempDir::new("hf-image-ftr");
    let mut spec = base(&["Corpo"]);
    spec.hf_parts
        .push(("word/footer1.xml".to_string(), image_part("ftr")));
    spec.footer_refs.push("footer1.xml".to_string());
    spec.part_rels
        .push(("word/footer1.xml".to_string(), image_part_rels()));
    spec.media
        .push(("word/media/logo.png".to_string(), flat_png(6, 3, 2, 0x80)));
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    let line = page
        .lines
        .iter()
        .find(|line| line.baseline_tw.get() == 16478)
        .expect("the image bottom sits on the footer anchor");
    assert_eq!(line.images.len(), 1, "the banner composes on its own line");
    assert_eq!(line.images[0].y_tw.get(), 0);
    assert!(
        !has_line_at(page, 16434),
        "the image-only line has zero descent, not the pilcrow's 44"
    );
    assert!(has_line_at(page, 896), "the body is unaffected");
}

#[test]
fn rgba_image_in_a_part_composes_with_transparency() {
    // T28e flips this suite's own T28d pin: the color-6 logo no
    // longer rejects - it decodes into split planes and composes on
    // its own line exactly like the RGB one (the DOCK-ADV header
    // law), and no fallback reason remains in the whole document.
    let dir = TempDir::new("hf-image-rgba");
    let mut spec = base(&["Corpo"]);
    spec.hf_parts
        .push(("word/header1.xml".to_string(), image_part("hdr")));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), image_part_rels()));
    spec.media
        .push(("word/media/logo.png".to_string(), flat_png(6, 3, 6, 0x80)));
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the RGBA channel is in vocabulary: {:?}",
        reasons(&composed)
    );
    assert_eq!(
        composed.document.images.len(),
        1,
        "the RGBA PNG interns as one XObject"
    );
    assert!(
        matches!(
            &composed.document.images[0].pixels,
            RenderImagePixels::SplitPlanes { alpha: Some(alpha), .. } if alpha == &vec![0x80u8; 18]
        ),
        "a uniform partial alpha keeps the SMask: {:?}",
        composed.document.images[0].pixels
    );
    let page = &composed.document.pages[0];
    let line = page
        .lines
        .iter()
        .find(|line| line.baseline_tw.get() == 1860)
        .expect("the image line anchors at 360 + 1500 like the RGB one");
    assert_eq!(line.images.len(), 1);
    assert!(
        has_line_at(page, 2036),
        "the image extent (clamp 1860) pushes the body down"
    );
    assert!(!has_line_at(page, 536), "no collapsed pilcrow line remains");
    assert!(
        !has_line_at(page, 896),
        "the body moved off the clamp-free spot"
    );
}
