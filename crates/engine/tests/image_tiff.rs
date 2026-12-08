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

//! L1 end-to-end tests of the TIFF LZW image channel (campaign G3,
//! family IMMAGINI, law L-TIFF-LZW of `TMP\g3\diag-img\verbale.md`
//! LEGGE 4, black-box evidence, no LibreOffice source read): the nine
//! `.tiff` media parts of the park (RGB/RGBA, single frame, LZW
//! baseline) decode and embed exactly like the PNGs - RGB becomes an
//! image, RGBA an image plus SMask - placed by the unchanged inline
//! law T19 (the TIFF-A probe: the rectangle depends only on the DOCX
//! extent).
//!
//! The passo-0 probes (`TMP\g3\tiff-impl\`, validated byte-exact
//! against Pillow on all the park files) fix the decoder law:
//!
//! - every park file carries **predictor 2** (horizontal
//!   differencing) - an errata of the verbale, which claimed none -
//!   so the decode applies it per row;
//! - the codes pack MSB-first (FillOrder 1) and the width grows one
//!   code EARLY on the decoder side (511/1023/2047) - the classic
//!   TIFF convention, interlocking with an encoder that widens at
//!   512/1024/2048 because its table inserts run one code ahead;
//! - each strip decodes to its **expected byte count**
//!   (rows-in-strip x stride): one strip per failing park file
//!   lacks the EOI code and its zero padding would otherwise read
//!   as literal codes (the over-production law);
//! - the header lies are rejected on the size guard before any
//!   allocation (the T28e anti-bomb law mirrored).
//!
//! The fixtures are built by a TIFF writer living in this file: the
//! LZW encoder implements the encoder half of the interlock and the
//! assembler lays out a little-endian baseline header with the park
//! tag vocabulary (256/257/258/259/262/273/277/278/279/284/317, 338
//! for the alpha).
//!
//! RED stage: runtime - today a TIFF part is the honest rejection
//! "png: not a PNG stream" from the PNG fallthrough of the media
//! dispatch, so every Convert assertion and every "tiff:" reason
//! fails for the intended motive.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use pdf_out::{RenderImage, RenderImagePixels, RenderImageXObject};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, png_idat, ttf};

/// The corpus styles of the T19 image suite (docDefaults Probe 11 pt,
/// after=200, line=276, an empty default paragraph style).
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

/// One centered inline drawing referencing `embed` (the T19 campaign
/// shape; the extent is the campaign figure: 1905000 x 952500 EMU =
/// 3000 x 1500 twips).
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
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="immagine.tiff"/><pic:cNvPicPr/></pic:nvPicPr>"#,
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

/// One caption paragraph at 9 pt (sz 18) - the third line of the T19
/// frozen placement numbers.
fn caption_paragraph() -> String {
    concat!(
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
        r#"<w:t xml:space="preserve">didascalia</w:t></w:r></w:p>"#
    )
    .to_string()
}

/// Composes a document whose body carries one paragraph ("Body text"),
/// the figure paragraph and the caption, with `media` parts reachable
/// through `rIdMedia1`.
fn fixture(dir: &TempDir, media: Vec<(String, Vec<u8>)>) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: image_paragraph("rIdMedia1") + &caption_paragraph(),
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

/// The baselines of every line of page `index`.
fn baselines(composed: &Composed, index: usize) -> Vec<i32> {
    composed.document.pages[index]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

/// Forward LZW-encodes `data` with the TIFF baseline conventions
/// (MSB-first packing, initial ClearCode, no EOI - the quirky park
/// writer - and the zero-padded final byte). The width grows at
/// 512/1024/2048 next-codes: the encoder half of the early-change
/// interlock (the decoder widens at 511/1023/2047 because its table
/// inserts run one code behind the encoder's).
fn lzw_encode(data: &[u8]) -> Vec<u8> {
    use std::collections::HashMap;
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut held: u32 = 0;
    let mut width: u32 = 9;
    let mut table: HashMap<Vec<u8>, u16> = HashMap::new();
    let mut next: u32 = 258;
    fn push_code(out: &mut Vec<u8>, acc: &mut u32, held: &mut u32, width: &u32, code: u16) {
        *acc = (*acc << *width) | u32::from(code);
        *held += *width;
        while *held >= 8 {
            *held -= 8;
            out.push(((*acc >> *held) & 0xFF) as u8);
        }
        *acc &= (1u32 << *held) - 1;
    }
    push_code(&mut out, &mut acc, &mut held, &width, 256);
    let mut w: Vec<u8> = Vec::new();
    for &k in data {
        if w.is_empty() {
            w.push(k);
            continue;
        }
        let mut cand = w.clone();
        cand.push(k);
        if table.contains_key(&cand) {
            w = cand;
        } else {
            let code = table.get(&w).copied().unwrap_or(u16::from(w[0]));
            push_code(&mut out, &mut acc, &mut held, &width, code);
            table.insert(cand, next as u16);
            next += 1;
            if next >= (1 << width) && width < 12 {
                width += 1;
            }
            w.clear();
            w.push(k);
        }
    }
    if !w.is_empty() {
        let code = table.get(&w).copied().unwrap_or(u16::from(w[0]));
        push_code(&mut out, &mut acc, &mut held, &width, code);
    }
    if held > 0 {
        out.push(((acc << (8 - held)) & 0xFF) as u8);
    }
    out
}

/// One IFD entry: tag, field type (3 = SHORT, 4 = LONG), count, values.
type Entry = (u16, u16, u32, Vec<u32>);

fn value_len(entry: &Entry) -> usize {
    entry.2 as usize * if entry.1 == 3 { 2 } else { 4 }
}

/// Assembles one little-endian baseline TIFF from the `entries` and
/// the `strips`: the IFD at offset 8, the out-of-line value arrays in
/// tag order behind it, then the strip bytes. The StripOffsets (273)
/// and StripByteCounts (279) values are filled automatically from the
/// strips; single-value arrays stay inline (four bytes fit the value
/// field), multi-value arrays go out-of-line, exactly like the park
/// headers.
fn assemble_tiff(mut entries: Vec<Entry>, strips: &[Vec<u8>]) -> Vec<u8> {
    entries.sort_by_key(|entry| entry.0);
    let nstrips = strips.len() as u32;
    for entry in &mut entries {
        if entry.0 == 273 || entry.0 == 279 {
            entry.2 = nstrips;
            entry.3.clear();
        }
    }
    let ifd_off = 8usize;
    let ifd_size = 2 + 12 * entries.len() + 4;
    // The out-of-line arrays, laid out in tag order behind the IFD.
    let mut array_off = ifd_off + ifd_size;
    let mut external: Vec<Option<usize>> = Vec::with_capacity(entries.len());
    for entry in &entries {
        if value_len(entry) > 4 {
            external.push(Some(array_off));
            array_off += value_len(entry);
        } else {
            external.push(None);
        }
    }
    let data_off = array_off;
    let mut positions = Vec::with_capacity(strips.len());
    let mut pos = data_off;
    for strip in strips {
        positions.push(pos as u32);
        pos += strip.len();
    }
    // Fill the strip geometry now that the layout is known.
    for entry in &mut entries {
        if entry.0 == 273 {
            entry.3 = positions.clone();
        } else if entry.0 == 279 {
            entry.3 = strips.iter().map(|s| s.len() as u32).collect();
        }
    }
    let mut buf = Vec::with_capacity(pos);
    buf.extend_from_slice(b"II");
    buf.extend_from_slice(&42u16.to_le_bytes());
    buf.extend_from_slice(&(ifd_off as u32).to_le_bytes());
    buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (index, entry) in entries.iter().enumerate() {
        buf.extend_from_slice(&entry.0.to_le_bytes());
        buf.extend_from_slice(&entry.1.to_le_bytes());
        buf.extend_from_slice(&entry.2.to_le_bytes());
        let mut bytes = Vec::with_capacity(value_len(entry));
        for &v in &entry.3 {
            if entry.1 == 3 {
                bytes.extend_from_slice(&(v as u16).to_le_bytes());
            } else {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
        }
        if bytes.len() <= 4 {
            bytes.resize(4, 0);
            buf.extend_from_slice(&bytes);
        } else {
            let off = external[index].expect("every out-of-line array has its offset");
            buf.extend_from_slice(&(off as u32).to_le_bytes());
        }
    }
    buf.extend_from_slice(&0u32.to_le_bytes());
    // The out-of-line arrays, in tag order.
    for entry in &entries {
        if value_len(entry) > 4 {
            for &v in &entry.3 {
                if entry.1 == 3 {
                    buf.extend_from_slice(&(v as u16).to_le_bytes());
                } else {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
    }
    debug_assert_eq!(buf.len(), data_off, "the arrays filled the layout");
    for strip in strips {
        buf.extend_from_slice(strip);
    }
    buf
}

/// Builds one park-shaped TIFF: `rows` are the clean pixel lines
/// (interleaved, `width` x `spp` bytes each), forward-differenced per
/// row when `predictor` is 2, split into strips of `rows_per_strip`
/// rows, each LZW-encoded as an independent stream. `extra` carries
/// the out-of-vocabulary tags of the rejection probes; `compression`
/// lands in tag 259 untouched. The eight parameters are the fixture
/// axes of the law - each one is varied by at least one test below
/// (the compose.rs `place_row_lines` precedent for the allow).
#[allow(clippy::too_many_arguments)]
fn tiff_part(
    width: u32,
    height: u32,
    spp: u16,
    rows: &[Vec<u8>],
    rows_per_strip: u32,
    predictor: u16,
    compression: u16,
    extra: &[Entry],
) -> Vec<u8> {
    let stride = width as usize * spp as usize;
    debug_assert!(rows.iter().all(|row| row.len() == stride));
    let mut raw = Vec::with_capacity(stride * height as usize);
    for row in rows {
        for x in 0..stride {
            let left = if x >= spp as usize {
                row[x - spp as usize]
            } else {
                0
            };
            raw.push(row[x].wrapping_sub(left));
        }
    }
    let nstrips = height.div_ceil(rows_per_strip);
    let strips: Vec<Vec<u8>> = (0..nstrips)
        .map(|s| {
            let start = s as usize * rows_per_strip as usize * stride;
            let end = (((s + 1) * rows_per_strip).min(height)) as usize * stride;
            lzw_encode(&raw[start..end.min(raw.len())])
        })
        .collect();
    let mut entries: Vec<Entry> = vec![
        (256, 3, 1, vec![width]),
        (257, 3, 1, vec![height]),
        (258, 3, u32::from(spp), vec![8; spp as usize]),
        (259, 3, 1, vec![u32::from(compression)]),
        (262, 3, 1, vec![2]),
        (273, 4, nstrips, vec![]),
        (277, 3, 1, vec![u32::from(spp)]),
        (278, 3, 1, vec![rows_per_strip]),
        (279, 4, nstrips, vec![]),
        (284, 3, 1, vec![1]),
        (317, 3, 1, vec![u32::from(predictor)]),
    ];
    if spp == 4 {
        entries.push((338, 3, 1, vec![2]));
    }
    entries.extend_from_slice(extra);
    assemble_tiff(entries, &strips)
}

/// Pseudo-random pixel rows (a deterministic LCG): the noise defeats
/// the greedy LZW matching, so the dictionary of each strip grows past
/// the 511 and 1023 boundaries - the fixture crosses both code-width
/// switches and pins the early-change interlock.
fn lcg_rows(width: u32, height: u32, spp: u16) -> Vec<Vec<u8>> {
    let mut seed: u64 = 12345;
    (0..height)
        .map(|_| {
            (0..width as usize * spp as usize)
                .map(|_| {
                    seed = seed.wrapping_mul(1103515245).wrapping_add(12345) & 0x7FFF_FFFF;
                    ((seed >> 16) & 0xFF) as u8
                })
                .collect()
        })
        .collect()
}

/// Distinct RGBA rows (the T28e fixture shape): every byte differs so
/// a wrong predictor or unfilter cannot cancel out; the alpha plane
/// varies, so the SMask stays.
fn rgba_rows(width: u32, height: u32) -> Vec<Vec<u8>> {
    (0..height)
        .map(|y| {
            (0..width)
                .flat_map(|x| {
                    vec![
                        (10 * y + x * 4 + 1) as u8,
                        (10 * y + x * 4 + 2) as u8,
                        (10 * y + x * 4 + 3) as u8,
                        (200 + 10 * y + x) as u8,
                    ]
                })
                .collect()
        })
        .collect()
}

#[test]
fn an_lzw_rgb_tiff_decodes_into_split_planes_and_places_the_extent() {
    // The park shape: 64 x 16 RGB, predictor 2, two strips of eight
    // rows, the dictionary crossing both width switches. The image
    // interns with the decoded RGB plane (no SMask: RGB), and the
    // inline law T19 is untouched - the frozen baselines (the
    // L-IMGLINE errata: the auto excess 33) and the centered
    // extent rectangle of the T19 suite.
    let dir = TempDir::new("tiff-rgb");
    let rows = lcg_rows(64, 16, 3);
    let media = tiff_part(64, 16, 3, &rows, 8, 2, 5, &[]);
    let composed = fixture(&dir, vec![("word/media/image1.tiff".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the LZW TIFF channel is in vocabulary"
    );
    assert_eq!(composed.document.pages.len(), 1);
    assert_eq!(baselines(&composed, 0), vec![896, 2673, 3050]);
    let image_line = &composed.document.pages[0].lines[1];
    assert!(
        image_line.runs.is_empty(),
        "the image sits alone on its line (the T19 law)"
    );
    assert_eq!(
        image_line.images,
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
        "the centered figure: 720 + (10466 - 3000) / 2, extent from EMU"
    );
    // The RGB plane of an spp-3 image is the interleaved data itself.
    let rgb: Vec<u8> = rows.concat();
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 64,
            height_px: 16,
            pixels: RenderImagePixels::SplitPlanes { rgb, alpha: None },
        }],
        "the decode recovers the clean predictor-2 rows, both width switches crossed"
    );
}

#[test]
fn an_lzw_rgba_tiff_splits_the_alpha_plane() {
    // The RGBA park shape (L5-219/L5-220): single strip, predictor 2,
    // ExtraSamples 2 - the image plus its SMask, exactly like the
    // color-type-6 PNGs of T28e.
    let dir = TempDir::new("tiff-rgba");
    let rows = rgba_rows(6, 4);
    let media = tiff_part(6, 4, 4, &rows, 4, 2, 5, &[]);
    let composed = fixture(&dir, vec![("word/media/image1.tiff".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the RGBA TIFF channel is in vocabulary"
    );
    let mut rgb = Vec::new();
    let mut alpha = Vec::new();
    for row in &rows {
        for x in 0..6 {
            rgb.extend_from_slice(&row[x as usize * 4..x as usize * 4 + 3]);
            alpha.push(row[x as usize * 4 + 3]);
        }
    }
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 6,
            height_px: 4,
            pixels: RenderImagePixels::SplitPlanes {
                rgb,
                alpha: Some(alpha),
            },
        }],
        "the decode splits the RGB rows and the alpha plane"
    );
}

#[test]
fn the_png_passthrough_stays_untouched() {
    // The dispatch pin: the TIFF branch enters the media dispatch
    // BEFORE the PNG fallthrough - a PNG part must keep its verbatim
    // IDAT passthrough (the T19 law).
    let dir = TempDir::new("tiff-png-pin");
    let media = flat_png(6, 3, 2, 0x7B);
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media.clone())],
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 6,
            height_px: 3,
            pixels: RenderImagePixels::PassthroughIdat(png_idat(&media)),
        }],
        "the PNG channel is unchanged by the TIFF branch"
    );
}

#[test]
fn out_of_vocabulary_tiffs_reject_honestly() {
    // The declared limits, each an honest `Feature::Other` reason
    // naming the TIFF channel - never a panic: tiled layouts, a
    // compression other than LZW, a reversed fill order, and the
    // anti-bomb guard on a lying header.
    let dir = TempDir::new("tiff-reject");
    let rows = rgba_rows(6, 4);
    let tiled = tiff_part(
        6,
        4,
        4,
        &rows,
        4,
        2,
        5,
        &[(322, 3, 1, vec![16]), (323, 3, 1, vec![16])],
    );
    let uncompressed = tiff_part(6, 4, 4, &rows, 4, 2, 1, &[]);
    let reversed_fill = tiff_part(6, 4, 4, &rows, 4, 2, 5, &[(266, 3, 1, vec![2])]);
    // A lying header claiming 65535 x 65535 RGBA (17 GB of expected
    // plane data) over a tiny strip: the guard must reject before any
    // allocation. The header is assembled directly - the part builder
    // only builds honest fixtures.
    let bomb = assemble_tiff(
        vec![
            (256, 3, 1, vec![65535]),
            (257, 3, 1, vec![65535]),
            (258, 3, 4, vec![8, 8, 8, 8]),
            (259, 3, 1, vec![5]),
            (262, 3, 1, vec![2]),
            (273, 4, 1, vec![]),
            (277, 3, 1, vec![4]),
            (278, 3, 1, vec![65535]),
            (279, 4, 1, vec![]),
            (284, 3, 1, vec![1]),
            (317, 3, 1, vec![2]),
            (338, 3, 1, vec![2]),
        ],
        &[lzw_encode(&[1, 2, 3, 4])],
    );
    for (label, bytes) in [
        ("tiled", tiled),
        ("uncompressed", uncompressed),
        ("reversed fill", reversed_fill),
        ("bomb", bomb),
    ] {
        let composed = fixture(&dir, vec![(format!("word/media/{label}.tiff"), bytes)]);
        let FallbackDecision::Fallback(reasons) = composed.decision else {
            panic!("the {label} TIFF is an honest rejection, not a conversion");
        };
        assert!(
            reasons.iter().any(|reason| matches!(
                reason,
                engine::FallbackReason { feature: docx_model::Feature::Other(text), .. }
                    if text.starts_with("tiff:")
            )),
            "the {label} reason names the TIFF channel, got {reasons:?}"
        );
    }
}
