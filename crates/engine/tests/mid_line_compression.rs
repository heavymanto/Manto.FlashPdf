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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the MODE-15 errata of T28x-e on the RENDER side
//! (verbale `TMP\g3\mode15\verbale.md`, section 4 law 4): the
//! mid-paragraph line admitted through the justified-compression
//! budget must render SQUEEZED to the filo - the negative e-rule,
//! today reserved to the T30d `ParagraphEndCompressed` close and to
//! the graft merges - instead of rendering natural with the ink
//! pending past the margin (the declared lacuna the L1-001 cases
//! B/C exposed: 19 words at x1 547.58 against a ~528 filo). The
//! squeeze never compresses the `...` glyphs (the P-H probe:
//! ellipsis adj_sum 0.000 while spaces, letters and periods
//! compress).

mod support;

use docx_model::Alignment;
use engine::align::{ComposedLine, LineGlyph, LineRun, LineUse, place_line};
use engine::{Engine, EngineOptions};
use pdf_out::{Color, PlacedRun};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const BOX_LEFT: i32 = 1440;

// ------------------------------------------------------ the placement law

/// A plain black run at 11 pt on font `font`, 1000 units per em.
fn run(font: usize) -> LineRun {
    LineRun {
        font,
        size_pt: 11.0,
        color: Color::default(),
        underline: false,
        highlight: None,
        baseline_offset_tw: 0,
        units_per_em: 1000,
        tracking_tw: 0,
        revision: None,
        scale_percent: 100,
        zero_ink: false,
    }
}

fn glyph(id: u16, units: i32) -> LineGlyph {
    LineGlyph {
        id,
        advance_pt: units as f64 / 1000.0 * 11.0,
        run: 0,
        stretchable: false,
        advance_units: units,
        x_offset_pt: 0.0,
    }
}

fn space(units: i32) -> LineGlyph {
    LineGlyph {
        id: 3,
        stretchable: true,
        ..glyph(3, units)
    }
}

#[test]
fn the_squeeze_never_compresses_the_ellipsis_glyphs() {
    // The P-H probe (verbale section 2.3): in a squeezed line the
    // `...` glyphs keep their natural advance - the whole gap e
    // rides on the space. Glyphs A ... _ B ... _ C: N = 880 tw
    // over the 800 tw box, e = floor(-79/2) = -40 on two gaps; the
    // ellipsis letters take 0, the spaces take -40 each. The old
    // e-rule split e over the letter too (e_l = -20), squeezing
    // the ellipsis advance a full point below its natural 11 pt.
    let glyphs = vec![
        glyph(40, 500),
        glyph(41, 1000),
        space(250),
        glyph(42, 500),
        glyph(41, 1000),
        space(250),
        glyph(40, 500),
    ];
    let uses = vec![
        LineUse {
            index: 0,
            text: "a".to_string(),
        },
        LineUse {
            index: 1,
            text: "\u{2026}".to_string(),
        },
        LineUse {
            index: 3,
            text: "b".to_string(),
        },
        LineUse {
            index: 4,
            text: "\u{2026}".to_string(),
        },
        LineUse {
            index: 6,
            text: "c".to_string(),
        },
    ];
    let line = ComposedLine {
        alignment: Alignment::Justify,
        last_line: false,
        compressed: true,
        marker: None,
        anchors: Vec::new(),
        runs: vec![run(0)],
        glyphs,
        actual: Vec::new(),
        uses,
        images: Vec::new(),
        math: Vec::new(),
        width_pt: 44.0,
    };
    let placed = place_line(&line, BOX_LEFT, 800);
    assert_eq!(placed.len(), 1);
    let run = &placed[0];
    assert_eq!(run.glyphs.len(), 7);
    for index in [1usize, 4] {
        let advance = run.glyphs[index].advance_pt;
        assert!(
            (advance - 11.0).abs() < 0.05,
            "the ellipsis at {index} stays natural: {advance}"
        );
    }
    for index in [2usize, 5] {
        let advance = run.glyphs[index].advance_pt;
        assert!(
            advance < 2.0,
            "the space at {index} carries the squeeze: {advance}"
        );
    }
}

// ------------------------------------------------------ the end-to-end law

/// The compatibilityMode 15 settings (the T28x-e gate).
fn settings_compat15() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:compat><w:compatSetting w:name="compatibilityMode""#,
        r#" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#,
        r#"</w:settings>"#,
    )
    .to_string()
}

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

/// Composes a justified one-paragraph document at the given thread
/// (a custom sectPr) on the given probe face.
fn compose_justify(
    dir: &TempDir,
    spec: &FaceSpec,
    body: &str,
    thread_tw: i32,
) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(spec));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_settings(&settings_compat15())
        .with_sectpr(&format!(
            concat!(
                r#"<w:sectPr><w:pgSz w:w="{}" w:h="16838"/>"#,
                r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
                r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
            ),
            thread_tw + 1440
        ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The ink end of a placed line: the last run's origin plus every
/// glyph advance, in twips.
fn line_end_tw(line: &pdf_out::RenderLine) -> i32 {
    let run = line.runs.last().expect("the line has runs");
    let advances: f64 = run.glyphs.iter().map(|glyph| glyph.advance_pt).sum();
    run.x_tw.get() + (advances * 20.0).round() as i32
}

fn just_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

#[test]
fn the_mid_paragraph_admission_renders_squeezed_to_the_filo() {
    // The letter-shape geometry on the probe face: 38 one-letter
    // words then a 40-letter word (the candidate line, 10670 tw
    // natural against the 10466 thread - a 204 tw squeeze), ten
    // trailing words keep the line mid-paragraph. The alternative
    // 38-word piece measures 6215: the wrap would stretch 4251 tw,
    // so the half-stretch term (2126) and the quarter of the 2090 tw
    // of spaces (522) both cover the squeeze - the line is admitted
    // (as the old flat budget admitted it too), and the RENDER must
    // squeeze it to the filo: the old engine let the ink pend 204 tw
    // past the margin (the L1-001 case-B shape).
    let dir = TempDir::new("mode15-mid-plain");
    let text = format!(
        "{}{} B C D E F G H I J K",
        "A ".repeat(38),
        "X".repeat(40)
    );
    let composed = compose_justify(&dir, &FaceSpec::probe(), &just_para(&text), 10466);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 2, "the paragraph keeps two lines");
    assert!(
        page.lines[0]
            .runs
            .last()
            .is_some_and(|run| run.glyphs.len() > 10),
        "the long word rides the first line"
    );
    let end = line_end_tw(&page.lines[0]);
    let filo = 720 + 10466;
    assert!(
        end <= filo + 6,
        "the admitted line squeezes to the filo: {end} vs {filo}"
    );
    assert!(
        end >= filo - 120,
        "the squeeze is to the need, not the floor: {end} vs {filo}"
    );
}

#[test]
fn the_ellipsis_cliff_renders_the_dotted_module_on_two_lines() {
    // The L1-001 case A end-to-end (the verbale's section 3 table):
    // the dotted PA module - 24 dots over 7 spaces (ratio 13.7,
    // past the cliff), a 44 tw (2.2 pt) deficit. The old flat budget
    // fused the paragraph on ONE compressed line; the golden master
    // renders TWO lines (the module stretches 6.12).
    let dir = TempDir::new("mode15-cliff-e2e");
    let face = FaceSpec::probe().with_glyph('\u{2026}', 1000);
    let text = format!(
        "ab {} cd {} ef {} gh klmn",
        "\u{2026}".repeat(14),
        "\u{2026}".repeat(9),
        "\u{2026}"
    );
    // Natural 6985 tw (6600 of words + 385 of spaces); the thread
    // sits 44 tw under it.
    let composed = compose_justify(&dir, &face, &just_para(&text), 6941);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 2, "the cliff kills the budget");
    let glyphs: usize = page.lines[0]
        .runs
        .iter()
        .map(|run| run.glyphs.len())
        .sum();
    assert_eq!(
        glyphs, 32,
        "the first line keeps everything but the last word (2+14+2+9+2+1+2)"
    );
    let end = line_end_tw(&page.lines[0]);
    let filo = 720 + 6941;
    assert!(
        end <= filo,
        "the natural first line never pends past the filo: {end} vs {filo}"
    );
}

#[test]
fn the_refused_mid_paragraph_line_breaks_earlier() {
    // The case-B geometry on the probe face: the 19-word candidate
    // (18 `abcd` + `ab`, 9130 tw) over the 8930 thread squeezes 200
    // tw, but the alternative 18-word piece (8855) leaves only 75 tw
    // of stretch - half of it (37.5) does not cover the squeeze, the
    // admission is refused and the first line keeps the 18 words
    // (like the golden's 18-word line). The old flat budget (217.8)
    // admitted the overfull line and rendered it natural past the
    // filo.
    let dir = TempDir::new("mode15-mid-refused");
    let text = format!("{}ab x y z", "abcd ".repeat(18));
    let composed = compose_justify(&dir, &FaceSpec::probe(), &just_para(&text), 8930);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 2);
    let glyphs: usize = page.lines[0]
        .runs
        .iter()
        .map(|run| run.glyphs.len())
        .sum();
    assert_eq!(
        glyphs, 89,
        "the first line keeps the 18 words (72 letters + 17 spaces), not the 19-word admission"
    );
    let end = line_end_tw(&page.lines[0]);
    let filo = 720 + 8930;
    assert!(
        end <= filo,
        "the kept line fits naturally, never past the filo: {end} vs {filo}"
    );
}
