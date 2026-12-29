// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not,
// see <https://www.gnu.org/licenses/>.

//! L1 tests of the simulated styles (law L-SYNTHSTYLE, R-10): a bold the
//! face lacks is a stroke of size / 30 in the text color, an italic a
//! slant of 0.34625.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    SyntheticStyle, merge, render,
};

use support::{FaceSpec, face_bytes, glyph_id, to_unicode, widths};

fn probe_font(spec: &FaceSpec, synthetic: SyntheticStyle) -> RenderFont {
    RenderFont {
        name: "ProbeFace".to_string(),
        bytes: face_bytes(spec),
        face_index: 0,
        units_per_em: spec.units_per_em,
        underline: pdf_out::PostUnderline {
            position_units: spec.post.0,
            thickness_units: spec.post.1,
        },
        win: pdf_out::WinBox {
            ascent_units: spec.win.0,
            descent_units: spec.win.1,
        },
        to_unicode: to_unicode(spec),
        widths: widths(spec),
        synthetic,
    }
}

fn probe_metadata() -> Metadata {
    Metadata {
        title: None,
        author: None,
        subject: None,
        producer: "MantoFlashPdf test".to_string(),
    }
}

const PLAIN: SyntheticStyle = SyntheticStyle {
    bold: false,
    italic: false,
};
const BOLD: SyntheticStyle = SyntheticStyle {
    bold: true,
    italic: false,
};
const ITALIC: SyntheticStyle = SyntheticStyle {
    bold: false,
    italic: true,
};

/// One red 24 pt glyph per style, on one line.
fn document(styles: &[SyntheticStyle], rotated: bool) -> RenderDocument {
    let spec = FaceSpec::new().with_units_per_em(1000).with_glyph('H', 500);
    let run = |font: usize| PlacedRun {
        font,
        size_pt: 24.0,
        x_tw: Twips::new(1000 + 1000 * font as i32),
        color: Color {
            r: 1.0,
            g: 0.0,
            b: 0.0,
        },
        underline: false,
        highlight: None,
        baseline_offset_tw: Twips::new(0),
        glyphs: vec![PlacedGlyph {
            id: glyph_id(&spec, 'H'),
            advance_pt: 12.0,
            x_offset_pt: 0.0,
        }],
        spans: Vec::new(),
        revision: None,
        text_scale: 1.0,
    };
    RenderDocument {
        pages: vec![RenderPage {
            lines: vec![RenderLine {
                rotated,
                downward: false,
                math: Vec::new(),
                baseline_tw: Twips::new(2000),
                images: Vec::new(),
                checkboxes: Vec::new(),
                runs: (0..styles.len()).map(run).collect(),
            }],
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: styles
            .iter()
            .map(|&style| probe_font(&spec, style))
            .collect(),
        metadata: probe_metadata(),
    }
}

/// The text object of the first page, one operator per line.
fn text(document: &RenderDocument) -> String {
    let bytes = render(document).expect("the document renders");
    let streams = support::Emitted::new(bytes).content_streams();
    let content = String::from_utf8_lossy(&streams[0]).into_owned();
    let start = content.find("BT").expect("a text object");
    let end = content.find("ET").expect("a text object");
    content[start..end].replace('\n', " ")
}

#[test]
fn a_simulated_bold_strokes_its_glyphs() {
    let text = text(&document(&[PLAIN, BOLD, PLAIN], false));
    assert_eq!(text.matches("2 Tr").count(), 1, "{text}");
    let bold = text.find("2 Tr").unwrap();
    let plain = text.find("0 Tr").expect("the next run fills again");
    let inside = &text[bold..plain];
    assert!(inside.contains("0.8 w"), "{text}");
    assert!(inside.contains("1 0 0 RG"), "{text}");
    assert_eq!(inside.matches("Tj").count(), 1, "{text}");
}

#[test]
fn a_simulated_italic_slants_its_glyphs() {
    let upright = text(&document(&[PLAIN, ITALIC], false));
    assert_eq!(upright.matches("1 0 0.3463").count(), 1, "{upright}");
    assert_eq!(upright.matches("1 0 0 1 ").count(), 1, "{upright}");
    assert!(!upright.contains(" Tr"), "{upright}");
    let rotated = text(&document(&[ITALIC], true));
    assert!(rotated.contains("0 1 -1 0.3463"), "{rotated}");
}

#[test]
fn a_merge_keeps_the_styles_of_one_face_apart() {
    let merged = merge(&[document(&[PLAIN], false), document(&[BOLD], false)]).unwrap();
    assert_eq!(merged.fonts.len(), 2);
    assert_eq!(merged.pages[1].lines[0].runs[0].font, 1);
}

#[test]
fn a_text_scale_stretches_the_glyphs() {
    // L-WSTRETCH (R-24): the scale rides the text matrix along the line,
    // the slant of a simulated italic and the height stay.
    let scaled = |style, rotated| {
        let mut document = document(&[style], rotated);
        document.pages[0].lines[0].runs[0].text_scale = 1.25;
        text(&document)
    };
    let upright = scaled(PLAIN, false);
    assert!(upright.contains("1.25 0 0 1 "), "{upright}");
    let italic = scaled(ITALIC, false);
    assert!(italic.contains("1.25 0 0.3463 1 "), "{italic}");
    let rotated = scaled(PLAIN, true);
    assert!(rotated.contains("0 1.25 -1 0 "), "{rotated}");
}
