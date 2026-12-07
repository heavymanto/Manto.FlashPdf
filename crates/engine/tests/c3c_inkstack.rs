// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-INKSTACK, `TMP\g3\verbale-c3c-l3072.md`): the
//! vAlign-center cell stack grows by the vertAlign run's EXCEED
//! above the line box top.
//!
//! The measured golden (the probe `c3c_inkstack2_probe.py`, the
//! L3-072 shape): a superscript run WITHOUT its own `w:sz` inherits
//! the bigger docDefaults size inside a smaller-ambient paragraph -
//! its raised box pokes ABOVE the line box top (the exceed 2.66 pt
//! at 12 pt inherited over a 7.5 pt ambient) and LibreOffice grows
//! the cell's centering stack by that amount: the cell's text
//! shifts DOWN by ~exceed/2 (1.6 pt measured) while the sibling
//! cell without the superscript stays put. The line METRICS stay
//! untouched (T12d holds - it is the centering stack that reads
//! the raised ink).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            // The INHERITED size: 12 pt (the sz-less superscript run
            // of the law reads this).
            r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The AMBIENT runs declare sz 15 (7.5 pt); the superscript run
/// carries NO sz (it inherits the 12 pt of the docDefaults).
fn cell(text: &str, with_dagger: bool) -> String {
    let rpr15 = concat!(
        r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="15"/></w:rPr>"#,
    );
    let dagger = concat!(
        r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:vertAlign w:val="superscript"/></w:rPr><w:t>q</w:t></w:r>"#,
    );
    let tail = if with_dagger { dagger } else { "" };
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>"#,
            r#"<w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r>{t15}<w:t>{text}</w:t></w:r>{dagger}</w:p>"#,
        ),
        t15 = rpr15,
        text = text,
        dagger = tail,
    )
}

fn compose_fixture(tag: &str, dagger: bool) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:trPr><w:trHeight w:val="2000"/></w:trPr>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"<w:vAlign w:val="center"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"<w:vAlign w:val="center"/></w:tcPr>{}</w:tc>"#,
            r#"</w:tr></w:tbl>"#,
        ),
        cell("xa", false),
        cell("xb", dagger),
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// (text, baseline) of page 1's lines.
fn line_baselines(composed: &engine::Composed) -> Vec<(String, i32)> {
    let fonts = &composed.document.fonts;
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            let mut text = String::new();
            for run in &line.runs {
                for glyph in &run.glyphs {
                    text.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
            (text, line.baseline_tw.get())
        })
        .collect()
}

#[test]
fn the_valign_center_stack_grows_by_the_superscript_exceed() {
    // The law (probe `c3c_inkstack2_probe.py`): the sz-less
    // superscript run inherits 12 pt over the 7.5 pt ambient - its
    // box pokes above the line box top and the centering stack
    // grows by the exceed, shifting the cell's text DOWN.
    //
    // The probe face (hhea 800/-200/0, upem 1000):
    // - the ambient line (7.5 pt): ascent 0.8 x 7.5 = 6 pt = 120 tw;
    // - the va run (12 pt): va = 7.0 pt, offset = 0.8 x (12 - 7) =
    //   4 pt = 80 tw; its box top = 80 + 7.0 x 0.8 x 20 = 192 tw
    //   above the baseline;
    // - the exceed = 192 - 120 = 72 tw;
    // - the centering shift = 72 / 2 = 36 tw (the stack grows only
    //   in the dagger cell: the plain cell stays at its own
    //   centering).
    let composed = compose_fixture("c3c-inkstack", true);
    let lines = line_baselines(&composed);
    let xa = lines
        .iter()
        .find(|(t, _)| t.contains("xa"))
        .expect("the plain cell renders");
    let xb = lines
        .iter()
        .find(|(t, _)| t.contains("xb"))
        .expect("the dagger cell renders");
    assert_eq!(
        xb.1 - xa.1,
        36,
        "the dagger cell's text centers 36 tw lower (the L-INKSTACK law): \
         got {} tw",
        xb.1 - xa.1
    );
}

#[test]
fn the_plain_cells_keep_their_centering() {
    // The control: without the dagger both cells center identically
    // (the sibling of the probe - 'xa' never moves).
    let composed = compose_fixture("c3c-inkstack-plain", false);
    let lines = line_baselines(&composed);
    let xa = lines
        .iter()
        .find(|(t, _)| t.contains("xa"))
        .expect("the plain cell renders");
    let xb = lines
        .iter()
        .find(|(t, _)| t.contains("xb"))
        .expect("the second cell renders");
    assert_eq!(xa.1, xb.1, "without the exceed both cells center alike");
}
