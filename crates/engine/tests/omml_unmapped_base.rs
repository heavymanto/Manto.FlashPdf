// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the empty-ink base law (T30, night campaign, found on
//! the real paper 2512.06399v2): a construct whose base carries ONLY
//! unmapped characters (the n-ary union U+22C3 is off the Liberation
//! Serif cmap, like every exotic math glyph) must degrade
//! TRANSPARENTLY (R-16 L1) - the visible parts (the limit, the
//! script, the accent) compose at the construct's slot and the pen
//! frame stays finite. The defect this pins: the T29/T29b construct
//! arms fed the empty base's infinite extents (`ink_x0 = +inf`,
//! `top_pt = -inf`) into the anchor arithmetic, so `slot - inf`
//! poisoned `prev_end` with `-inf`, the following atoms landed at
//! `-inf`, `twips(-inf)` saturated to `i32::MIN` and the placement
//! overflowed - in release the wrapped coordinates corrupted the
//! layout and the document TRUNCATED at the zone (the paper lost
//! everything after one `m:limLow` wrapping an `m:limUpp` on the
//! n-ary union: 8904 words, 15 pages, references included).
//!
//! The law: an empty-ink base is transparent - the sub-part (limit,
//! script, accent) composes at the slot on its own law baseline, the
//! construct's ink is the visible part's ink, and the sequence
//! continues from it. The paragraph after the zone always survives.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (the omml_box shape).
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

/// Composes a document with the given extra body XML: BEFORE, the
/// zone paragraph, AFTER. Returns the composed document.
fn compose(dir: &TempDir, zone_body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    let body = format!(
        concat!(
            r#"<w:p><w:r><w:t>BEFORE</w:t></w:r></w:p>"#,
            r#"<w:p>{}</w:p>"#,
            r#"<w:p><w:r><w:t>AFTER</w:t></w:r></w:p>"#,
        ),
        zone_body,
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The law shared by every test: the zone's atoms all sit in a sane
/// pen frame, the zone has a finite width, and the paragraphs around
/// the zone survive as text lines.
#[track_caller]
fn assert_sane(composed: &engine::Composed) -> Vec<String> {
    let mut texts = Vec::new();
    for page in &composed.document.pages {
        for line in &page.lines {
            let glyphs: usize = line.runs.iter().map(|r| r.glyphs.len()).sum();
            if glyphs > 0 {
                texts.push(format!("{glyphs} glyphs"));
            }
            for zone in &line.math {
                assert!(
                    zone.width_tw.get() > 0 && zone.width_tw.get() < 20_000,
                    "the zone width {} is sane",
                    zone.width_tw.get()
                );
                for atom in &zone.atoms {
                    assert!(
                        atom.x_tw.get().abs() < 100_000,
                        "the atom {} pen {} is finite",
                        atom.text,
                        atom.x_tw.get()
                    );
                    assert!(
                        atom.baseline_pt.abs() < 1000.0,
                        "the atom {} baseline {} is finite",
                        atom.text,
                        atom.baseline_pt
                    );
                }
            }
        }
    }
    texts
}

/// The unmapped base character: `q` is off both math probe faces
/// (`math_italic` maps a, b, c, x; `math_regular` maps the digits and
/// the operators), so a construct over `q` has an empty-ink base -
/// the shape of the n-ary union on the real papers.
const Q: &str = "<m:r><m:t>q</m:t></m:r>";

#[test]
fn limlow_unmapped_base_degrades_transparently() {
    let dir = TempDir::new("unmapped-limlow");
    let zone = format!(
        concat!(
            r#"<m:oMath>"#,
            r#"<m:r><m:t>a</m:t></m:r>"#,
            r#"<m:limLow><m:e>{}</m:e><m:lim><m:r><m:t>b</m:t></m:r></m:lim></m:limLow>"#,
            r#"<m:r><m:t>c</m:t></m:r>"#,
            r#"</m:oMath>"#,
        ),
        Q,
    );
    let composed = compose(&dir, &zone);
    let texts = assert_sane(&composed);
    // BEFORE (6 glyphs) + AFTER (5) both survive the zone.
    assert_eq!(
        texts.len(),
        2,
        "the text paragraphs around the zone: {texts:?}"
    );
    // The zone keeps its visible ink: the base `a`, the limit `b`
    // and the trailing `c` - the unmapped `q` is transparent.
    let atoms: Vec<char> = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|l| l.math.iter())
        .flat_map(|m| m.atoms.iter().map(|a| a.text))
        .collect();
    assert_eq!(atoms, vec!['a', 'b', 'c'], "the visible atoms");
}

#[test]
fn limupp_unmapped_base_degrades_transparently() {
    let dir = TempDir::new("unmapped-limupp");
    let zone = format!(
        concat!(
            r#"<m:oMath>"#,
            r#"<m:r><m:t>a</m:t></m:r>"#,
            r#"<m:limUpp><m:e>{}</m:e><m:lim><m:r><m:t>b</m:t></m:r></m:lim></m:limUpp>"#,
            r#"<m:r><m:t>c</m:t></m:r>"#,
            r#"</m:oMath>"#,
        ),
        Q,
    );
    let composed = compose(&dir, &zone);
    let texts = assert_sane(&composed);
    assert_eq!(
        texts.len(),
        2,
        "the text paragraphs around the zone: {texts:?}"
    );
    let atoms: Vec<char> = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|l| l.math.iter())
        .flat_map(|m| m.atoms.iter().map(|a| a.text))
        .collect();
    assert_eq!(atoms, vec!['a', 'b', 'c'], "the visible atoms");
}

#[test]
fn nested_limlow_limupp_unmapped_base_degrades_transparently() {
    // The real 06399 shape: the outer limit over a base that is
    // ITSELF an upper limit on the unmapped n-ary union.
    let dir = TempDir::new("unmapped-nested");
    let zone = format!(
        concat!(
            r#"<m:oMath>"#,
            r#"<m:r><m:t>a</m:t></m:r>"#,
            r#"<m:limLow><m:e><m:limUpp><m:e>{}</m:e>"#,
            r#"<m:lim><m:r><m:t>b</m:t></m:r></m:lim></m:limUpp></m:e>"#,
            r#"<m:lim><m:r><m:t>x</m:t></m:r></m:lim></m:limLow>"#,
            r#"<m:r><m:t>c</m:t></m:r>"#,
            r#"</m:oMath>"#,
        ),
        Q,
    );
    let composed = compose(&dir, &zone);
    let texts = assert_sane(&composed);
    assert_eq!(
        texts.len(),
        2,
        "the text paragraphs around the zone: {texts:?}"
    );
    let atoms: Vec<char> = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|l| l.math.iter())
        .flat_map(|m| m.atoms.iter().map(|a| a.text))
        .collect();
    assert_eq!(atoms, vec!['a', 'b', 'x', 'c'], "the visible atoms");
}

#[test]
fn acc_unmapped_base_degrades_transparently() {
    let dir = TempDir::new("unmapped-acc");
    let zone = format!(
        concat!(
            r#"<m:oMath>"#,
            r#"<m:r><m:t>a</m:t></m:r>"#,
            r#"<m:acc><m:e>{}</m:e></m:acc>"#,
            r#"<m:r><m:t>c</m:t></m:r>"#,
            r#"</m:oMath>"#,
        ),
        Q,
    );
    let composed = compose(&dir, &zone);
    let texts = assert_sane(&composed);
    assert_eq!(
        texts.len(),
        2,
        "the text paragraphs around the zone: {texts:?}"
    );
}

#[test]
fn sup_unmapped_base_degrades_transparently() {
    let dir = TempDir::new("unmapped-sup");
    let zone = format!(
        concat!(
            r#"<m:oMath>"#,
            r#"<m:r><m:t>a</m:t></m:r>"#,
            r#"<m:sSup><m:e>{}</m:e><m:sup><m:r><m:t>b</m:t></m:r></m:sup></m:sSup>"#,
            r#"<m:r><m:t>c</m:t></m:r>"#,
            r#"</m:oMath>"#,
        ),
        Q,
    );
    let composed = compose(&dir, &zone);
    let texts = assert_sane(&composed);
    assert_eq!(
        texts.len(),
        2,
        "the text paragraphs around the zone: {texts:?}"
    );
    let atoms: Vec<char> = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|l| l.math.iter())
        .flat_map(|m| m.atoms.iter().map(|a| a.text))
        .collect();
    assert_eq!(atoms, vec!['a', 'b', 'c'], "the visible atoms");
}

#[test]
fn sub_unmapped_base_degrades_transparently() {
    let dir = TempDir::new("unmapped-sub");
    let zone = format!(
        concat!(
            r#"<m:oMath>"#,
            r#"<m:r><m:t>a</m:t></m:r>"#,
            r#"<m:sSub><m:e>{}</m:e><m:sub><m:r><m:t>b</m:t></m:r></m:sub></m:sSub>"#,
            r#"<m:r><m:t>c</m:t></m:r>"#,
            r#"</m:oMath>"#,
        ),
        Q,
    );
    let composed = compose(&dir, &zone);
    let texts = assert_sane(&composed);
    assert_eq!(
        texts.len(),
        2,
        "the text paragraphs around the zone: {texts:?}"
    );
    let atoms: Vec<char> = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|l| l.math.iter())
        .flat_map(|m| m.atoms.iter().map(|a| a.text))
        .collect();
    assert_eq!(atoms, vec!['a', 'b', 'c'], "the visible atoms");
}

#[test]
fn delim_unmapped_content_degrades_transparently() {
    // `m:d` wrapping only unmapped characters: the delimiters must
    // not scale to an infinite content box (target_pt = -inf -> the
    // absurd font size), and the frame must stay finite.
    let dir = TempDir::new("unmapped-delim");
    let zone = format!(
        concat!(
            r#"<m:oMath>"#,
            r#"<m:r><m:t>a</m:t></m:r>"#,
            r#"<m:d><m:e>{}</m:e></m:d>"#,
            r#"<m:r><m:t>c</m:t></m:r>"#,
            r#"</m:oMath>"#,
        ),
        Q,
    );
    let composed = compose(&dir, &zone);
    let texts = assert_sane(&composed);
    assert_eq!(
        texts.len(),
        2,
        "the text paragraphs around the zone: {texts:?}"
    );
    // The delimiters still draw (they are mapped), at a sane size:
    // the empty content is transparent, the pair degenerates to the
    // parent-size delimiters.
    for page in &composed.document.pages {
        for line in &page.lines {
            for zone in &line.math {
                for atom in &zone.atoms {
                    assert!(
                        atom.size_pt < 100.0,
                        "the delimiter size {} is sane",
                        atom.size_pt
                    );
                }
            }
        }
    }
}
