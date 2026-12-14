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

//! L1 end-to-end tests of the GIF image channel (campaign G3, document
//! L6-234, bucket wps-textbox): a single-frame, non-interlaced GIF89a
//! logo with a global palette and a transparent index is a media part
//! of the park. Today it falls through the media dispatch to the PNG
//! channel and is rejected as "png: not a PNG stream", which costs
//! the document its 80 x 78 logo on pages 18, 29 and 40 (15 of 18
//! images placed against the golden's 18).
//!
//! Law L-GIF (passo 0, `WT\slot6\probe\wps\gif_census.py`): the part
//! is `GIF89a`, 80 x 78, global colour table of 256 entries, one
//! frame at 0,0 with no local colour table and no interlace, a
//! Graphic Control Extension carrying the transparency flag. The
//! golden master renders it as an RGB image plus an SMask, so the
//! channel decodes it into the same split planes as the RGBA TIFF:
//! RGB from the palette, alpha 0 at the transparent index and 255
//! elsewhere.
//!
//! RED stage: runtime - today the GIF part is the honest rejection
//! "png: not a PNG stream", so every Convert assertion fails for the
//! intended motive.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::{RenderImagePixels, RenderImageXObject};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles, as in the TIFF suite.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One centered inline drawing referencing `embed` at 1905000 x 952500
/// EMU (3000 x 1500 twips), the T19 campaign shape.
fn image_paragraph(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Immagine 1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="logo.gif"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{}"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r></w:p>"#,
        ),
        embed
    )
}

/// Composes a one-paragraph body plus the figure, the media part
/// reachable through `rIdMedia1`.
fn fixture(dir: &TempDir, media: Vec<(String, Vec<u8>)>) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: image_paragraph("rIdMedia1"),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media,
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// A GIF89a, 2 x 2, global table of four colours (index 0 red, 1
/// green, 2 blue, 3 white), one frame with the pixel indices
/// [0, 1, 2, 3], the GCE transparency flag set on index 3, and the
/// image data LZW-coded at minimum code size 2 with the clear and
/// end-of-information codes around the four literals.
fn gif_2x2_transparent() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"GIF89a");
    out.extend_from_slice(&[2, 0, 2, 0]);
    // Packed: global table present, colour resolution 2, size 2^(1+1)=4.
    out.push(0x81);
    out.push(0);
    out.push(0);
    out.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
    // Graphic Control Extension: transparency flag, index 3.
    out.extend_from_slice(&[0x21, 0xF9, 4, 0x01, 0, 0, 3, 0]);
    // Image descriptor at 0,0, 2 x 2, no local table, no interlace.
    out.extend_from_slice(&[0x2C, 0, 0, 0, 0, 2, 0, 2, 0, 0]);
    out.push(2);
    // Codes with their widths: clear 4, 0, 1, 2 at 3 bits; the entry
    // added by code 2 fills the 3-bit dictionary (8 entries), so the
    // width grows to 4 bits for code 3 and end 5. Packed LSB-first.
    let codes: [(u16, u32); 6] = [(4, 3), (0, 3), (1, 3), (2, 3), (3, 4), (5, 4)];
    let mut acc: u32 = 0;
    let mut held: u32 = 0;
    let mut packed = Vec::new();
    for (code, width) in codes {
        acc |= (code as u32) << held;
        held += width;
        while held >= 8 {
            packed.push((acc & 0xFF) as u8);
            acc >>= 8;
            held -= 8;
        }
    }
    if held > 0 {
        packed.push((acc & 0xFF) as u8);
    }
    out.push(packed.len() as u8);
    out.extend_from_slice(&packed);
    out.push(0);
    out.push(0x3B);
    out
}

#[test]
fn a_transparent_gif_decodes_into_rgb_and_alpha_planes() {
    // The park law reduced to its shape: index 3 is the transparent
    // colour, so its pixel is alpha 0 and the RGB of index 3 is the
    // table entry (white) kept verbatim.
    let dir = TempDir::new("gif-transparent");
    let media = gif_2x2_transparent();
    let composed = fixture(&dir, vec![("word/media/image1.gif".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the GIF channel is in vocabulary"
    );
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 2,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255],
                alpha: Some(vec![255, 255, 255, 0]),
            },
        }],
        "the palette expands to RGB and the transparent index to alpha 0"
    );
}
