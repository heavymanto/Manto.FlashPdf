// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3 only, as published
// by the Free Software Foundation. See the GNU Affero General Public
// License for more details. You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the painted freeform emission (lotto 30, law
//! L-VMFREEFORM, the measured LibreOffice form - the L5-200 golden
//! content stream): the fill is ONE `f*` even-odd statement per shape
//! with every subpath concatenated (`m`/`l` points, `h` closepath);
//! the stroke is ONE `S` per subpath, each wrapped in its own
//! `q <w> w 0 J 1 j` state (butt cap, round join), the width the
//! quantized strokeweight; the colors ride the floor-safe channel of
//! T12b; the x operands are twip-exact, the y goes through the T22h
//! page law. Ratifica differita (pattern campagna).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, DashCap, Metadata, RenderDocument, RenderFont, RenderFreeform, RenderPage, StrokeDash,
    render,
};

use support::{Emitted, FaceSpec, face_bytes, glyph_id, to_unicode, widths};

/// One token of the content stream: a number or an operator word.
#[derive(Debug, Clone)]
enum Token {
    Num(f64),
    Op(String),
}

/// The naive whitespace tokenizer (the crate's own support keeps its
/// private; this test only needs numbers and bare operators).
fn tokenize(stream: &[u8]) -> Vec<Token> {
    let text = String::from_utf8_lossy(stream);
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        if let Ok(value) = word.parse::<f64>() {
            out.push(Token::Num(value));
        } else if word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'*' || byte == b'.')
        {
            out.push(Token::Op(word.to_string()));
        }
    }
    out
}

/// The probe face: 'H' advances 330 units at 1000 units per em.
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// One A4 page carrying the given freeform (and one text line so the
/// emission order - the freeform paints after the text - is real).
fn document(freeform: RenderFreeform) -> RenderDocument {
    let spec = face();
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            freeforms: vec![freeform],
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: vec![pdf_out::RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
                checkboxes: Vec::new(),
                images: Vec::new(),
                baseline_tw: Twips::new(896),
                runs: vec![pdf_out::PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(722),
                    color: Color::default(),
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs: vec![pdf_out::PlacedGlyph {
                        id: glyph_id(&spec, 'H'),
                        advance_pt: 3.63,
                        x_offset_pt: 0.0,
                    }],
                    spans: Vec::new(),
                    revision: None,
                    text_scale: 1.0,
                }],
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![RenderFont {
            name: "ProbeFace".to_string(),
            bytes: face_bytes(&spec),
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
            to_unicode: to_unicode(&spec),
            widths: widths(&spec),
            synthetic: Default::default(),
        }],
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

/// The L5-200 banner shape, one closed subpath of five points: the
/// box at (567, 1134) tw, 1760x709, filled #0072bc, stroked black at
/// the quantized .57pt (11 tw = 0.55 pt).
fn banner() -> RenderFreeform {
    RenderFreeform {
        x_tw: Twips::new(567),
        y_tw: Twips::new(1134),
        width_tw: Twips::new(1760),
        height_tw: Twips::new(709),
        subpaths: vec![vec![
            (Twips::new(1759), Twips::new(0)),
            (Twips::new(0), Twips::new(0)),
            (Twips::new(0), Twips::new(709)),
            (Twips::new(1759), Twips::new(709)),
            (Twips::new(1759), Twips::new(0)),
        ]],
        subpaths_closed: vec![true],
        fill: Some(Color {
            r: 0.0,
            g: f64::from(0x72) / 255.0,
            b: f64::from(0xbc) / 255.0,
        }),
        stroke: Some(Color::default()),
        stroke_width_tw: Twips::new(11),
        dash: None,
        behind_text: false,
    }
}

/// One painted statement of the stream: the points accumulated
/// since the last paint, the closepaths, and the state at paint
/// time (the fill/stroke color, the stroke width and the cap/join
/// operands of the enclosing `q`).
#[derive(Debug, Clone)]
struct Painted {
    op: String,
    color: (f64, f64, f64),
    width: f64,
    cap: f64,
    join: f64,
    points: Vec<(f64, f64)>,
    closes: usize,
}

/// Walk the single content stream and collect the painted path
/// statements (`f*` and `S`) with their state.
fn painted(document: &RenderDocument) -> Vec<Painted> {
    let bytes = render(document).expect("render must succeed");
    let emitted = Emitted::new(bytes);
    let streams = emitted.content_streams();
    assert_eq!(streams.len(), 1, "one page, one stream");
    let tokens = tokenize(&streams[0]);
    let mut out = Vec::new();
    let mut fill = (0.0f64, 0.0, 0.0);
    let mut stroke = (0.0f64, 0.0, 0.0);
    let mut width = 0.0f64;
    let mut cap = 0.0f64;
    let mut join = 0.0f64;
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut closes = 0usize;
    let mut i = 0usize;
    while i < tokens.len() {
        let mut operands: Vec<Token> = Vec::new();
        while i < tokens.len() && !matches!(tokens[i], Token::Op(_)) {
            operands.push(tokens[i].clone());
            i += 1;
        }
        let Some(Token::Op(op)) = tokens.get(i) else {
            break;
        };
        let op = op.as_bytes().to_vec();
        i += 1;
        let nums: Vec<f64> = operands
            .iter()
            .filter_map(|t| match t {
                Token::Num(v) => Some(*v),
                _ => None,
            })
            .collect();
        match op.as_slice() {
            b"rg" => {
                if nums.len() == 3 {
                    fill = (nums[0], nums[1], nums[2]);
                }
            }
            b"RG" => {
                if nums.len() == 3 {
                    stroke = (nums[0], nums[1], nums[2]);
                }
            }
            b"w" => {
                if let Some(value) = nums.last() {
                    width = *value;
                }
            }
            b"J" => {
                if let Some(value) = nums.last() {
                    cap = *value;
                }
            }
            b"j" => {
                if let Some(value) = nums.last() {
                    join = *value;
                }
            }
            b"m" => {
                points.clear();
                closes = 0;
                if nums.len() == 2 {
                    points.push((nums[0], nums[1]));
                }
            }
            b"l" => {
                if nums.len() == 2 {
                    points.push((nums[0], nums[1]));
                }
            }
            b"h" => closes += 1,
            b"f*" | b"S" => {
                out.push(Painted {
                    op: String::from_utf8_lossy(&op).into_owned(),
                    color: if op.as_slice() == b"f*" { fill } else { stroke },
                    width,
                    cap,
                    join,
                    points: std::mem::take(&mut points),
                    closes,
                });
                closes = 0;
            }
            _ => {}
        }
    }
    out
}

/// The consumer law for one component (T12b): parsed from the
/// emitted decimal, multiplied by 255, both a floor and a nearest
/// consumer must read the source byte back.
fn assert_component(channel: &str, emitted: f64, byte: u8) {
    let scaled = emitted * 255.0;
    let expected = f64::from(byte);
    assert_eq!(
        scaled.floor(),
        expected,
        "channel {channel}: a floor consumer reads {} from {emitted}, expected byte {byte}",
        scaled.floor()
    );
    assert_eq!(
        scaled.round(),
        expected,
        "channel {channel}: a nearest consumer reads {} from {emitted}, expected byte {byte}",
        scaled.round()
    );
}

#[test]
fn the_fill_is_one_even_odd_statement_with_every_subpath() {
    // The measured form: `rg` first, then the whole subpath
    // (m + l points, the closepath `h`), then ONE `f*` - the
    // banner's holes are even-odd subpaths of the same statement.
    let paints = painted(&document(banner()));
    let fills: Vec<&Painted> = paints.iter().filter(|p| p.op == "f*").collect();
    assert_eq!(fills.len(), 1, "one fill statement per shape");
    let fill = fills[0];
    assert_eq!(fill.points.len(), 5, "every point of the subpath");
    assert_eq!(fill.closes, 1, "the closepath rides the fill statement");
    // The first point, twip-exact x and the T22h y law:
    // (567+1759)/20 = 116.3; y_up = trunc3(841.9 - 56.7 - residue).
    assert_eq!(fill.points[0].0, 116.3, "the x is twip-exact");
    assert!(
        (fill.points[0].1 - 785.189).abs() < 0.0005,
        "the y goes through the T22h page law: {}",
        fill.points[0].1
    );
}

#[test]
fn the_fill_color_rides_the_floor_safe_channel() {
    let paints = painted(&document(banner()));
    let fill = paints.iter().find(|p| p.op == "f*").expect("the fill");
    assert_component("r", fill.color.0, 0x00);
    assert_component("g", fill.color.1, 0x72);
    assert_component("b", fill.color.2, 0xbc);
}

#[test]
fn the_stroke_is_one_statement_per_subpath_in_its_own_state() {
    // The measured form: one `S` per subpath, wrapped in its own
    // `q <w> w 0 J 1 j` state - the width the quantized strokeweight
    // (11 tw = 0.55 pt), the cap butt, the join round, the closepath
    // before the S.
    let paints = painted(&document(banner()));
    let strokes: Vec<&Painted> = paints.iter().filter(|p| p.op == "S").collect();
    assert_eq!(strokes.len(), 1, "one S per subpath");
    let stroke = strokes[0];
    assert_eq!(
        stroke.width, 0.55,
        "the quantized .57pt -> 11 tw -> 0.55 pt"
    );
    assert_eq!(stroke.cap, 0.0, "butt cap (0 J)");
    assert_eq!(stroke.join, 1.0, "round join (1 j)");
    assert_eq!(stroke.closes, 1, "the closepath precedes the S");
    assert_eq!(stroke.points.len(), 5);
    assert_component("r", stroke.color.0, 0x00);
    assert_component("g", stroke.color.1, 0x00);
    assert_component("b", stroke.color.2, 0x00);
}

#[test]
fn multi_subpath_shapes_stroke_once_per_subpath() {
    // The golden's member 1 (two subpaths -> two S statements): each
    // subpath carries its own q/Q state; an OPEN subpath still
    // strokes with `h` (the measured law: the closepath rides every
    // S).
    let mut shape = banner();
    shape.subpaths = vec![
        vec![
            (Twips::new(0), Twips::new(0)),
            (Twips::new(100), Twips::new(0)),
        ],
        vec![
            (Twips::new(0), Twips::new(50)),
            (Twips::new(100), Twips::new(50)),
        ],
    ];
    shape.subpaths_closed = vec![true, false];
    shape.fill = None;
    let paints = painted(&document(shape));
    assert!(paints.iter().all(|p| p.op == "S"), "no fill to paint");
    let strokes: Vec<&Painted> = paints.iter().filter(|p| p.op == "S").collect();
    assert_eq!(strokes.len(), 2, "two S statements");
    assert!(
        strokes.iter().all(|p| p.closes == 1),
        "every S closes its path (the open subpath too)"
    );
    assert!(
        strokes
            .iter()
            .all(|p| p.width == 0.55 && p.cap == 0.0 && p.join == 1.0),
        "one full state per subpath"
    );
}

/// Where the first painted shape and the first text object start.
fn paint_and_text(behind_text: bool) -> (usize, usize) {
    let mut freeform = banner();
    freeform.behind_text = behind_text;
    let emitted = Emitted::new(render(&document(freeform)).expect("render must succeed"));
    let stream = String::from_utf8_lossy(&emitted.content_streams()[0]).into_owned();
    let start = |operator: &str| {
        let found = stream.lines().position(|line| line == operator);
        found.expect("the operator is in the stream")
    };
    (start("f*"), start("BT"))
}

/// L-BEHIND (R-17): a shape behind the text never covers it.
#[test]
fn a_shape_behind_the_text_paints_first() {
    let (shape, text) = paint_and_text(true);
    assert!(shape < text, "shape at {shape}, text at {text}");
}

#[test]
fn a_shape_over_the_text_paints_last() {
    let (shape, text) = paint_and_text(false);
    assert!(shape > text, "shape at {shape}, text at {text}");
}

#[test]
fn an_image_behind_the_text_paints_first() {
    for behind_doc in [true, false] {
        let mut document = document(banner());
        document.pages[0].freeforms.clear();
        document.pages[0].anchored_images = vec![pdf_out::RenderImage {
            image: 0,
            x_tw: Twips::new(567),
            y_tw: Twips::new(567),
            width_tw: Twips::new(1000),
            height_tw: Twips::new(1000),
            floating: true,
            behind_doc,
            crop: None,
        }];
        document.images = vec![pdf_out::RenderImageXObject {
            width_px: 2,
            height_px: 1,
            pixels: pdf_out::RenderImagePixels::PassthroughIdat(vec![0; 8]),
        }];
        let emitted = Emitted::new(render(&document).expect("render must succeed"));
        let stream = String::from_utf8_lossy(&emitted.content_streams()[0]).into_owned();
        let image = stream.find(" Do").expect("the image is drawn");
        let text = stream.find("BT\n").expect("the text is drawn");
        assert_eq!(image < text, behind_doc, "image at {image}, text at {text}");
    }
}

#[test]
fn a_dashed_stroke_declares_its_pattern_and_stays_open() {
    // L-DASH (R-29).
    let mut shape = banner();
    shape.fill = None;
    shape.subpaths_closed = vec![false];
    let mut shown = |dash: Option<(DashCap, Vec<f64>)>| {
        shape.dash = dash.map(|(cap, lengths_pt)| StrokeDash { lengths_pt, cap });
        let document = document(shape.clone());
        let bytes = render(&document).expect("render must succeed");
        let stream = Emitted::new(bytes).content_streams().remove(0);
        let text = String::from_utf8_lossy(&stream).into_owned();
        let pattern = text.lines().find(|line| line.ends_with(" d"));
        let stroke = painted(&document).pop().expect("the stroke");
        (pattern.map(str::to_owned), stroke.cap, stroke.closes)
    };
    assert_eq!(shown(None), (None, 0.0, 1));
    let dashed = shown(Some((DashCap::Flat, vec![22.0, 8.25])));
    assert_eq!(dashed, (Some("[22 8.25] 0 d".to_string()), 0.0, 0));
    let round = shown(Some((DashCap::Round, vec![0.0225, 4.4775])));
    assert_eq!((round.1, round.2), (1.0, 0));
    assert_eq!(shown(Some((DashCap::Square, vec![1.0, 1.0]))).1, 2.0);
}
