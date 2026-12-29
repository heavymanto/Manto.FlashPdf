// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-VMLAFTER (R-30): an inline VML picture keeps below itself the
//! `w:after` its paragraph declares. LibreOffice probes
//! `TMP\\confronto\\sonde\\sonda540.py`, `sonda541.py`; carrier L4-129.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// A picture of 1000 by 2000 tw.
const SHAPE: &str = concat!(
    r#"<v:shape style="width:50pt;height:100pt">"#,
    r#"<v:imagedata r:id="rIdMedia1"/></v:shape>"#
);

fn pict() -> String {
    format!("<w:r><w:pict>{SHAPE}</w:pict></w:r>")
}

/// The top of the picture as drawn, the baseline of the text beside it and
/// the one of the next paragraph, in twips.
fn stand(ppr: &str, picture: &str) -> (i32, i32, i32) {
    let dir = TempDir::new("vml-image-space");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Far"><w:name w:val="Far"/>"#,
            r#"<w:pPr><w:spacing w:after="300"/></w:pPr></w:style></w:styles>"#
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles);
    spec.extra_body = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr>{}<w:r><w:t>beside</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:t>below</w:t></w:r></w:p>"#
        ),
        ppr, picture
    );
    spec.media = vec![("word/media/image1.png".to_string(), flat_png(2, 2, 2, 200))];
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let document = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
    .document;
    let lines = &document.pages[0].lines;
    let (baseline, image) = lines
        .iter()
        .flat_map(|line| {
            line.images
                .iter()
                .map(|image| (line.baseline_tw.get(), image))
        })
        .next()
        .expect("the picture is drawn");
    // The crop is what the picture has beyond its box, less when negative.
    let (above, under) = image
        .crop
        .as_ref()
        .map_or((0, 0), |crop| (crop.top_tw.get(), crop.bottom_tw.get()));
    let height = image.height_tw.get();
    assert_eq!(height + above + under, 2000, "the picture keeps its height");
    let mut text = lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get());
    let beside = text.next().expect("the text beside the picture");
    let below = text.next_back().expect("the text below");
    (baseline - height - above, beside, below)
}

#[test]
fn the_declared_space_after_stands_below_the_picture_too() {
    let (top, beside, below) = stand(r#"<w:spacing w:after="0"/>"#, &pict());
    let object = format!("<w:r><w:object>{SHAPE}</w:object></w:r>");
    let link = format!(r#"<w:hyperlink w:anchor="a">{}</w:hyperlink>"#, pict());
    for picture in [pict(), object, link] {
        assert_eq!(
            stand(r#"<w:spacing w:after="300"/>"#, &picture),
            (top, beside + 300, below + 600),
            "{picture}"
        );
    }
}

#[test]
fn other_spaces_stay_out_of_the_line() {
    let (top, beside, below) = stand("", &pict());
    assert_eq!(
        stand(r#"<w:pStyle w:val="Far"/>"#, &pict()),
        (top, beside, below + 300),
        "the space of the style"
    );
    let before = stand(r#"<w:spacing w:before="300"/>"#, &pict());
    assert_eq!(before.1 - before.0, beside - top, "the space before");
    let member = concat!(
        r#"<w:r><w:pict><v:group style="width:50pt;height:100pt" coordsize="1000,2000">"#,
        r#"<v:shape style="left:0;top:0;width:1000;height:2000">"#,
        r#"<v:imagedata r:id="rIdMedia1"/></v:shape></v:group></w:pict></w:r>"#
    );
    let bare = stand("", member);
    let spaced = stand(r#"<w:spacing w:after="300"/>"#, member);
    assert_eq!(
        (spaced.0, spaced.1),
        (bare.0, bare.1),
        "the member of a group"
    );
}
