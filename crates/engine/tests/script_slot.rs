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

//! L1 end-to-end tests of the per-script font slots (G3 series
//! SCRIPT-COMPLESSI, law L-SCRIPTSLOT, verbale
//! `TMP\g3\wt-scriptcomp\verbale.md` §2.1/§2.2 + the implementation
//! probes `lo-ctl`/`lo-ctl2`/`lo-ctl3`): the CJK text of a run
//! resolves through the `w:eastAsia` slot, the CTL text through the
//! `w:cs` slot - never through the ascii slot the whole run reads
//! today. The measured reference behaviours:
//!
//! * the `lo-ctl2` chain: with NO cs slot anywhere LibreOffice
//!   renders the CTL text from Arial Unicode MS (its default CTL
//!   face on this bench), never from the ascii face - the L5-175
//!   golden renders SimSun for CJK the way the L5-179 golden renders
//!   ArialUnicodeMS for the theme-empty title;
//! * `w:hint="eastAsia"` forces the WHITESPACE onto the eastAsia
//!   face (`lo-ctl3` case 08: the two spaces of a Latin text render
//!   from SimSun);
//! * a family the store cannot cover for the segment's script falls
//!   back to a face with coverage - the L5-174 golden renders the
//!   `w:iCs` runs from Tahoma because the bench's Arial Italic
//!   carries no Arabic glyphs (`font-coverage.txt`);
//! * a missing styled family falls back per script: Mangal -> Nirmala UI
//!   (the L5-179 golden's body face).
//!
//! RED stage: runtime - the cs/eastAsia slots and the hint are not
//! carried by the vocabulary today, so every CTL/CJK segment reads
//! the ascii face and its unmapped glyphs come out notdef.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The CJK probe character (U+79FB, the first ideograph of the
/// L5-175 title).
const CJK: char = '移';
/// The CTL probe character (U+0634, the first letter of the L5-174
/// title's second word).
const ARABIC: char = 'ش';
/// The Devanagari probe character (U+0915, the L5-179 body).
const DEVA: char = 'क';

/// The regular probe face: Latin coverage only - the CJK and CTL
/// probes are DELIBERATELY unmapped so every test observes the slot
/// law through the advance of the face that rendered them.
fn probe_latin() -> FaceSpec {
    FaceSpec::probe()
}

/// The eastAsia-slot face: the CJK probe at 800 units.
fn probe_east_asia() -> FaceSpec {
    FaceSpec {
        family: "ProbeEA".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    }
    .with_glyph(CJK, 800)
    .with_glyph(' ', 300)
}

/// The cs-slot face: the Arabic probe at 700 units.
fn probe_cs() -> FaceSpec {
    FaceSpec {
        family: "ProbeCs".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    }
    .with_glyph(ARABIC, 700)
}

/// The italic probe face (the Arial-Italic twin of the coverage
/// law): no Arabic coverage at all.
fn probe_italic() -> FaceSpec {
    FaceSpec {
        family: "Probe".to_string(),
        subfamily: "Italic".to_string(),
        ..FaceSpec::probe()
    }
}

/// The coverage-fallback face, named like the reference's ladder
/// family: the Arabic probe at 750 units.
fn probe_tahoma() -> FaceSpec {
    FaceSpec {
        family: "Tahoma".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    }
    .with_glyph(ARABIC, 750)
}

/// The decoy the LastResort would pick (alphabetically first in
/// the fixture dir): the Devanagari probe at 111 units - the test
/// must discriminate the SUBSTITUTION row from the fallback.
fn probe_decoy() -> FaceSpec {
    FaceSpec {
        family: "AaaDecoy".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    }
    .with_glyph(DEVA, 111)
}

/// The Devanagari fallback of a styled Mangal: the Devanagari probe
/// at 850 units.
fn probe_nirmala() -> FaceSpec {
    FaceSpec {
        family: "Nirmala UI".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    }
    .with_glyph(DEVA, 850)
}

/// The plain default of a missing family: no Devanagari.
fn probe_liberation() -> FaceSpec {
    FaceSpec {
        family: "Liberation Serif".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    }
}

/// The CTL default face (the law's constant family): the Arabic
/// probe at 900 units.
fn probe_ctl_default() -> FaceSpec {
    FaceSpec {
        family: "Arial Unicode MS".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    }
    .with_glyph(ARABIC, 900)
}

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One paragraph with a single run whose `w:rFonts` carries the
/// slots under test.
fn paragraph(rfonts: &str, extra_rpr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts {}/>{}</w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        rfonts, extra_rpr, text
    )
}

fn compose_body(dir: &TempDir, body: &str) -> engine::Composed {
    compose_spec(dir, DocxSpec::a4(&[]), body)
}

/// [`compose_body`] on a character grid of the given `w:charSpace`.
fn compose_on_grid(dir: &TempDir, char_space: i32, body: &str) -> engine::Composed {
    let section = format!(
        concat!(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1000" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="200" w:footer="200" w:gutter="0"/>"#,
            r#"<w:docGrid w:type="linesAndChars" w:linePitch="312" w:charSpace="{}"/></w:sectPr>"#
        ),
        char_space
    );
    compose_spec(dir, DocxSpec::a4(&[]).with_sectpr(&section), body)
}

fn compose_spec(dir: &TempDir, spec: DocxSpec, body: &str) -> engine::Composed {
    let spec = spec
        .with_extra_body(body)
        .with_styles(&styles())
        .with_theme(concat!(
            r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="t">"#,
            r#"<a:themeElements><a:fontScheme name="f"><a:minorFont><a:latin typeface="Probe"/>"#,
            r#"<a:ea typeface=""/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#,
        ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn advances(composed: &engine::Composed) -> Vec<f64> {
    composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| line.runs.iter())
        .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.advance_pt))
        .collect()
}

/// Asserts the flattened advances against the expected sequence
/// (tolerant: the engine's advance arithmetic and the fixture's
/// differ in the last ulp).
fn assert_advances(composed: &engine::Composed, expected: &[f64]) {
    let actual = advances(composed);
    assert_eq!(actual.len(), expected.len(), "one advance per glyph");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (actual - expected).abs() < 1e-9,
            "glyph {index}: {actual} (expected {expected})"
        );
    }
}

/// [`assert_advances`] to two thousandths of the 11 pt size: an advance
/// with tracking is set in whole thousandths.
fn assert_close(composed: &engine::Composed, expected: &[f64]) {
    let actual = advances(composed);
    assert_eq!(actual.len(), expected.len(), "one advance per glyph");
    for (actual, expected) in actual.iter().zip(expected) {
        assert!(
            (actual - expected).abs() <= 0.022,
            "{actual} (expected {expected})"
        );
    }
}

/// The glyph advances a probe face renders for `characters` at
/// `size_pt` (the fixture arithmetic of the assertions).
fn at(units: u16, size_pt: f64) -> f64 {
    f64::from(units) / 1000.0 * size_pt
}

/// The automatic space of an ideograph before a letter (L-SCRIPTGAP, R-03,
/// `sonda369.py`): a fifth of an em, in thousandths rounded down.
const SCRIPT_GAP: u16 = 199;

#[test]
fn cjk_resolves_the_east_asia_slot() {
    // The L5-175 law: the CJK text reads the `w:eastAsia` slot - the
    // ideograph renders from the eastAsia face (800 units at 11 pt =
    // 8.8) while the Latin 'a' keeps the ascii face (5.5). Today the
    // whole run reads Probe and the ideograph comes out notdef.
    let dir = TempDir::new("l-slot-cjk");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("ProbeEA.ttf", &ttf(&probe_east_asia()));
    let composed = compose_body(
        &dir,
        &paragraph(
            r#"w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="ProbeEA""#,
            "",
            "移a",
        ),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the slot law is a modeled property, never a reason"
    );
    assert_advances(&composed, &[at(800 + SCRIPT_GAP, 11.0), at(500, 11.0)]);
}

#[test]
fn a_character_grid_widens_the_east_asian_text() {
    // R-37, `sonda634.py`: `charSpace` is in 4096ths of a point, cut to
    // the twip; a negative one is rounded down. The Latin text stays.
    let dir = TempDir::new("chargrid");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("ProbeEA.ttf", &ttf(&probe_east_asia()));
    let slots = r#"w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="ProbeEA""#;
    let text = paragraph(slots, "", "移移") + &paragraph(slots, "", "aa");
    for (char_space, tw) in [
        (0, 0.0),
        (204, 0.0),
        (205, 1.0),
        (400, 1.0),
        (410, 2.0),
        (4096, 20.0),
        (-1, 0.0),
        (-205, -1.0),
        (-400, -2.0),
        (-410, -2.0),
    ] {
        let composed = compose_on_grid(&dir, char_space, &text);
        let wide = at(800, 11.0) + tw / 20.0;
        let latin = at(500, 11.0);
        assert_eq!(composed.decision, FallbackDecision::Convert, "{char_space}");
        assert_close(&composed, &[wide, wide, latin, latin]);
    }
    let table = |content: &str| {
        format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr>"#,
                r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
                r#"<w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl><w:p/>"#
            ),
            content
        )
    };
    let wide = at(800, 11.0) + 1.0;
    let one = paragraph(slots, "", "移");
    assert_close(&compose_on_grid(&dir, 4096, &table(&one)), &[wide]);
    // A paragraph off the grid keeps its characters too (`sonda637.py`).
    let off = one.replacen(
        "<w:p>",
        r#"<w:p><w:pPr><w:snapToGrid w:val="0"/></w:pPr>"#,
        1,
    );
    assert_advances(&compose_on_grid(&dir, 4096, &off), &[at(800, 11.0)]);
    assert_advances(&compose_on_grid(&dir, 4096, &table(&off)), &[at(800, 11.0)]);
}

#[test]
fn a_character_grid_cuts_each_width_to_the_twip() {
    // R-37, `sonda638.py`: 797 thousandths of 220 twips are 175.34. On the
    // grid each character counts 175 plus its space, so ten of them fill
    // 1760 twips, where the plain sum needs 1764.
    let dir = TempDir::new("chargrid-fit");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    let face = FaceSpec {
        family: "ProbeEA".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    }
    .with_glyph(CJK, 797);
    dir.write("ProbeEA.ttf", &ttf(&face));
    let slots = r#"w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="ProbeEA""#;
    let lines = |width: i32| {
        // The page leaves 10466 twips.
        let indent = format!(
            r#"<w:p><w:pPr><w:ind w:right="{}"/></w:pPr>"#,
            10466 - width
        );
        let text = paragraph(slots, "", "移移移移移移移移移移").replacen("<w:p>", &indent, 1);
        let composed = compose_on_grid(&dir, 400, &text);
        let page = &composed.document.pages[0];
        page.lines
            .iter()
            .filter(|line| !line.runs.is_empty())
            .count()
    };
    assert_eq!(lines(1760), 1);
    assert_eq!(lines(1759), 2);
}

#[test]
fn ctl_resolves_the_cs_slot() {
    // The L5-174/L5-176 law: the Arabic text reads the `w:cs` slot
    // (700 units = 7.7 at 11 pt), the Latin keeps the ascii face.
    let dir = TempDir::new("l-slot-cs");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("ProbeCs.ttf", &ttf(&probe_cs()));
    let composed = compose_body(
        &dir,
        &paragraph(
            r#"w:ascii="Probe" w:hAnsi="Probe" w:cs="ProbeCs""#,
            "",
            "aش",
        ),
    );
    assert_advances(&composed, &[at(500, 11.0), at(700, 11.0)]);
}

#[test]
fn hint_east_asia_takes_the_whitespace() {
    // The `lo-ctl3` case 08: `w:hint="eastAsia"` forces the spaces
    // onto the eastAsia face - 300 units (3.3) instead of the ascii
    // face's 250 (2.75).
    let dir = TempDir::new("l-slot-hint");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("ProbeEA.ttf", &ttf(&probe_east_asia()));
    let composed = compose_body(
        &dir,
        &paragraph(
            r#"w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="ProbeEA" w:hint="eastAsia""#,
            "",
            "a b",
        ),
    );
    assert_eq!(
        advances(&composed),
        vec![at(500, 11.0), at(300, 11.0), at(500, 11.0)]
    );
}

#[test]
fn ctl_without_a_cs_slot_takes_the_default_ctl_family() {
    // The `lo-ctl2` chain and the L5-179 title: with no cs slot
    // anywhere, the reference renders the CTL text from its default
    // CTL face (Arial Unicode MS on this bench) - never from the
    // ascii face whose glyphs the text cannot use.
    let dir = TempDir::new("l-slot-default");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("ArialUnicodeMS.ttf", &ttf(&probe_ctl_default()));
    let composed = compose_body(
        &dir,
        &paragraph(r#"w:ascii="Probe" w:hAnsi="Probe""#, "", "ش"),
    );
    assert_advances(&composed, &[at(900, 11.0)]);
}

#[test]
fn italic_without_coverage_falls_back_to_the_ladder() {
    // The L5-174 coverage law: the run asks the Probe face italic
    // (`w:iCs`) but that face carries no Arabic - the segment falls
    // back to the ladder's Tahoma (750 units = 8.25), the measured
    // reference behaviour for the bench's italic Arial.
    let dir = TempDir::new("l-slot-ladder");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("ProbeItalic.ttf", &ttf(&probe_italic()));
    dir.write("Tahoma.ttf", &ttf(&probe_tahoma()));
    let composed = compose_body(
        &dir,
        &paragraph(
            r#"w:ascii="Probe" w:hAnsi="Probe" w:cs="Probe""#,
            "<w:iCs/>",
            "ش",
        ),
    );
    assert_advances(&composed, &[at(750, 11.0)]);
}

#[test]
fn a_styled_missing_complex_family_falls_back_by_script() {
    // L-CTLSUB (`sonda217.py`): with `w:bCs` the missing Mangal draws
    // its Devanagari from Nirmala UI, never from the first font at hand.
    let dir = TempDir::new("l-slot-mangal");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("AaaDecoy.ttf", &ttf(&probe_decoy()));
    dir.write("NirmalaUI.ttf", &ttf(&probe_nirmala()));
    dir.write("LiberationSerif.ttf", &ttf(&probe_liberation()));
    let composed = compose_body(
        &dir,
        &paragraph(
            r#"w:ascii="Mangal" w:hAnsi="Mangal" w:cs="Mangal""#,
            "<w:bCs/>",
            &DEVA.to_string(),
        ),
    );
    assert_advances(&composed, &[at(850, 11.0)]);
}

#[test]
fn shared_marks_follow_the_east_asian_text() {
    // L-SCRIPTSLOT: the marks both scripts use (quotes, dashes, the
    // ellipsis, arrows, shapes) take the eastAsia slot after an East
    // Asian character, at the start before one, and under the hint;
    // the Latin-1 signs, Greek and Cyrillic never do.
    use docx_model::FontHint;
    use engine::script::{ScriptClass, segments};
    let east_asian = |text: &str, hint: Option<FontHint>| -> String {
        segments(text, hint)
            .into_iter()
            .filter(|(class, _)| *class == ScriptClass::EastAsia)
            .map(|(_, text)| text)
            .collect()
    };
    for mark in "“”‘’…—–→■●★①Ⅰ─†‰℃№≤√".chars() {
        assert_eq!(east_asian(&format!("中{mark}a"), None), format!("中{mark}"));
        assert_eq!(east_asian(&format!("{mark}中a"), None), format!("{mark}中"));
        assert_eq!(east_asian(&format!("a{mark}中"), None), "中");
        assert_eq!(east_asian(&format!("a{mark}a"), None), "");
        let hint = Some(FontHint::EastAsia);
        assert_eq!(east_asian(&format!("a{mark}a"), hint), mark.to_string());
    }
    for sign in "·×÷°±§©£½αБ".chars() {
        let text = format!("中{sign}中");
        assert_eq!(
            east_asian(&text, Some(FontHint::EastAsia)),
            "中中",
            "{sign}"
        );
    }
}

#[test]
fn a_missing_east_asian_family_has_its_own_substitutes() {
    // L-EASTASIASUB (R-10): the name decides, MS UI Gothic takes the
    // rest. Each face maps the ideograph at a width of its own.
    let dir = TempDir::new("l-slot-east-asia-substitute");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    let faces = [
        ("AaaDecoy", 111),
        ("SimSun", 700),
        ("Arial Unicode MS", 750),
        ("MS Gothic", 800),
        ("Malgun Gothic", 850),
        ("MS UI Gothic", 900),
        ("KaiTi", 600),
    ];
    for (family, units) in faces {
        let spec = FaceSpec {
            family: family.to_string(),
            subfamily: "Regular".to_string(),
            ..FaceSpec::probe()
        }
        .with_glyph(CJK, units);
        dir.write(&format!("{family}.ttf"), &ttf(&spec));
    }
    for (declared, units) in [
        ("黑体", 700),
        ("SimHei", 700),
        ("楷体", 750),
        ("PMingLiU", 750),
        ("바탕", 750),
        ("Meiryo", 800),
        ("돋움", 850),
        ("GulimChe", 850),
        ("Gungsuh", 750),
        ("@MingLiU", 750),
        ("等线", 900),
        ("Noto Sans CJK SC", 900),
        // Never the installed Malgun Gothic, nor the SimSun of the ascii slot.
        ("맑은 고딕", 900),
        // An installed family needs none.
        ("KaiTi", 600),
    ] {
        let slots = format!(r#"w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="{declared}""#);
        let composed = compose_body(&dir, &paragraph(&slots, "", "移a"));
        assert_advances(&composed, &[at(units + SCRIPT_GAP, 11.0), at(500, 11.0)]);
    }
    // The empty name of a theme without an eastAsia face (L-EATHEME).
    let slots = r#"w:ascii="Probe" w:hAnsi="Probe" w:eastAsiaTheme="minorEastAsia""#;
    let composed = compose_body(&dir, &paragraph(slots, "", "移a"));
    assert_advances(&composed, &[at(750 + SCRIPT_GAP, 11.0), at(500, 11.0)]);
}

#[test]
fn the_east_asian_spaces_squeeze_like_the_latin_ones() {
    // L-JUSTLATIN (`sonda214.py`): four words and three 11 pt spaces are
    // 77 pt wide. In 73 pt a quarter of the drawn spaces would fit them,
    // a quarter of the Latin ones (2.75 pt each) does not. The long word
    // behind them keeps the line inside the paragraph: these wide letters
    // never squeeze at its end (L-WIDEEND, `sonda632.py`).
    let dir = TempDir::new("l-slot-justify");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    let wide = FaceSpec {
        family: "ProbeEA".to_string(),
        subfamily: "Regular".to_string(),
        ..FaceSpec::probe()
    };
    dir.write("ProbeEA.ttf", &ttf(&wide.with_glyph(' ', 1000)));
    let settings = format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting w:name="compatibilityMode" "#,
            r#"w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#
        ),
        support::W_NS
    );
    let lines = |width_tw: i32| {
        let body = format!(
            concat!(
                r#"<w:p><w:pPr><w:ind w:right="{}"/><w:jc w:val="both"/></w:pPr><w:r><w:rPr>"#,
                r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="ProbeEA" w:hint="eastAsia"/>"#,
                r#"</w:rPr><w:t>aa aa aa aa aaaaaaaaaaa</w:t></w:r></w:p>"#
            ),
            9906 - width_tw
        );
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&body)
            .with_styles(&styles())
            .with_settings(&settings)
            .with_sectpr(concat!(
                r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
                r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
            ));
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let composed = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds")
        .compose(&docx)
        .expect("the fixture composes");
        composed.document.pages[0].lines.len()
    };
    assert_eq!(lines(1560), 2, "78 pt hold the text");
    assert_eq!(lines(1510), 2, "1.5 pt squeeze");
    assert_eq!(lines(1460), 3, "4 pt do not");
}

#[test]
fn the_balanced_width_gives_east_asian_spaces_half_an_em() {
    // L-BALANCESPACE (`sonda215.py`): with the compatibility switch, in
    // any East Asian font, the Latin spaces of one keep their width.
    let dir = TempDir::new("l-slot-balance");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("ProbeEA.ttf", &ttf(&probe_east_asia()));
    let spaces = |compat: &str, hint: &str| {
        let slots = format!(r#"w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="ProbeEA"{hint}"#);
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&paragraph(&slots, "", "a a"))
            .with_styles(&styles())
            .with_settings(&format!(
                r#"<w:settings xmlns:w="{}"><w:compat>{compat}</w:compat></w:settings>"#,
                support::W_NS
            ));
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        engine.compose(&docx).expect("the fixture composes")
    };
    let (on, hint) = (
        "<w:balanceSingleByteDoubleByteWidth/>",
        r#" w:hint="eastAsia""#,
    );
    for (compat, hint, units) in [("", hint, 300), (on, hint, 500), (on, "", 250)] {
        let line = spaces(compat, hint);
        assert_advances(&line, &[at(500, 11.0), at(units, 11.0), at(500, 11.0)]);
    }
}

#[test]
fn the_balanced_width_widens_the_latin_spaces_at_the_edge_of_a_run() {
    // L-BALANCESPACE (`sonda454.py`, `sonda455.py`): a space that opens or
    // closes a stretch of formatting, or stands beside another one, takes
    // half an em; the ones between two words keep their width.
    let dir = TempDir::new("l-slot-balance-latin");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    let widths = |compat: &str, runs: &[(&str, &str)]| -> Vec<f64> {
        let runs: String = runs
            .iter()
            .map(|(text, rpr)| {
                format!(r#"<w:r><w:rPr>{rpr}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
            })
            .collect();
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&format!("<w:p>{runs}</w:p>"))
            .with_styles(&styles())
            .with_settings(&format!(
                r#"<w:settings xmlns:w="{}"><w:compat>{compat}</w:compat></w:settings>"#,
                support::W_NS
            ));
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        let composed = engine.compose(&docx).expect("the fixture composes");
        let line = &composed.document.pages[0].lines[0];
        let glyphs = line.runs.iter().flat_map(|run| &run.glyphs);
        glyphs
            .map(|glyph| (glyph.advance_pt / 11.0 * 1000.0).round())
            .collect()
    };
    const ON: &str = "<w:balanceSingleByteDoubleByteWidth/>";
    const RED: &str = r#"<w:color w:val="FF0000"/>"#;
    let opening = [("a", ""), (" a a", RED)];
    assert_eq!(widths(ON, &opening), [500.0, 500.0, 500.0, 250.0, 500.0]);
    assert_eq!(widths("", &opening), [500.0, 250.0, 500.0, 250.0, 500.0]);
    let closing = [("a a ", ""), ("a", RED)];
    assert_eq!(widths(ON, &closing), [500.0, 250.0, 500.0, 500.0, 500.0]);
    // Two in a row, also inside a run.
    assert_eq!(widths(ON, &[("a  a", "")]), [500.0; 4]);
    // The text scale leaves the half em alone: 5.48 pt at 11 pt, measured.
    let scaled = widths(ON, &[("a", ""), (" a", r#"<w:w w:val="150"/>"#)]);
    assert_eq!(scaled, [500.0, 498.0, 750.0]);
}

#[test]
fn a_shared_mark_follows_the_run_before_it() {
    // L-MARKRUN (`sonda216.py`): the mark opening a run, spaces before
    // it included, takes the class the previous run ends with.
    let dir = TempDir::new("l-slot-mark-run");
    dir.write("Probe.ttf", &ttf(&probe_latin().with_glyph('→', 400)));
    dir.write("ProbeEA.ttf", &ttf(&probe_east_asia().with_glyph('→', 900)));
    let run = |text: &str, hint: &str| {
        format!(
            concat!(
                r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="ProbeEA"{}/>"#,
                r#"</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#
            ),
            hint, text
        )
    };
    let hint = r#" w:hint="eastAsia""#;
    let (ideograph, letter, east, latin) = (800, 500, 900, 400);
    for (before, hinted, mark, after, units) in [
        ("移", hint, "→", "a", vec![ideograph, east, letter]),
        ("移", hint, " →", "a", vec![ideograph, 300, east, letter]),
        ("a ", hint, "→", "a", vec![letter, 300, east, letter]),
        // The Latin end of the run before beats the ideograph after.
        ("a", hint, "→", "移", vec![letter, latin, ideograph]),
        (
            "移a",
            hint,
            "→",
            "a",
            vec![ideograph + SCRIPT_GAP, letter, latin, letter],
        ),
        // At the start of the paragraph the text after it still decides.
        ("", "", "→", "移", vec![east, ideograph]),
    ] {
        let runs = format!(
            "{}{}",
            run(before, hinted),
            run(&format!("{mark}{after}"), "")
        );
        let composed = compose_body(&dir, &format!("<w:p>{runs}</w:p>"));
        let expected: Vec<f64> = units.into_iter().map(|units| at(units, 11.0)).collect();
        assert_advances(&composed, &expected);
    }
}

#[test]
fn a_missing_complex_family_reads_the_default_one_when_upright() {
    // L-CTLSUB (`sonda217.py`, `sonda218.py`): an unknown complex-script
    // family is Arial Unicode MS in the regular style, whatever the
    // script; bold and italic fall back by script as before.
    let dir = TempDir::new("l-slot-complex-substitute");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write("LiberationSerif.ttf", &ttf(&probe_liberation()));
    for (family, units) in [
        ("Nirmala UI", 850),
        ("Arial Unicode MS", 900),
        ("Tahoma", 750),
        ("Kokila", 600),
    ] {
        let spec = FaceSpec {
            family: family.to_string(),
            subfamily: "Regular".to_string(),
            ..FaceSpec::probe()
        }
        .with_glyph(DEVA, units);
        dir.write(&format!("{family}.ttf"), &ttf(&spec));
    }
    for (declared, style, units) in [
        ("Mangal", "", 900),
        ("Raavi", "", 900),
        ("Foobar", "<w:b/>", 900),
        // The Thai families of Windows have their own.
        ("Angsana New", "", 750),
        // An installed family needs none.
        ("Kokila", "", 600),
        ("Mangal", "<w:bCs/>", 850),
        ("Mangal", "<w:iCs/>", 850),
    ] {
        let slots = format!(r#"w:ascii="Probe" w:hAnsi="Probe" w:cs="{declared}""#);
        let composed = compose_body(&dir, &paragraph(&slots, style, &DEVA.to_string()));
        assert_advances(&composed, &[at(units, 11.0)]);
    }
}

#[test]
fn the_latin_text_of_a_missing_complex_family_reads_the_plain_default() {
    // L-CTLSUB (`sonda222.py`): the complex-script substitute never
    // serves the Latin text of the same family.
    let dir = TempDir::new("l-slot-complex-latin");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    for (family, units) in [
        ("Nirmala UI", 850),
        ("Liberation Serif", 600),
        ("Tahoma", 750),
        ("Arial Unicode MS", 900),
    ] {
        let spec = FaceSpec {
            family: family.to_string(),
            subfamily: "Regular".to_string(),
            ..FaceSpec::probe()
        }
        .with_glyph('a', units);
        dir.write(&format!("{family}.ttf"), &ttf(&spec));
    }
    for (declared, units) in [("Mangal", 600), ("Foobar", 600), ("Angsana New", 750)] {
        let slots = format!(r#"w:ascii="{declared}" w:hAnsi="{declared}" w:cs="{declared}""#);
        let composed = compose_body(&dir, &paragraph(&slots, "", "a"));
        assert_advances(&composed, &[at(units, 11.0)]);
    }
}

#[test]
fn a_missing_open_sans_reads_the_symbol_face() {
    // L-OPENSANS (`sonda231.py`): the upright regular Open Sans is
    // OpenSymbol; the bold one is not.
    let dir = TempDir::new("l-slot-open-sans");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    for (family, units) in [("Liberation Serif", 600), ("OpenSymbol", 750)] {
        let spec = FaceSpec {
            family: family.to_string(),
            subfamily: "Regular".to_string(),
            ..FaceSpec::probe()
        }
        .with_glyph('1', units);
        dir.write(&format!("{family}.ttf"), &ttf(&spec));
    }
    for (family, extra, units) in [
        ("Open Sans", "", 750),
        ("OpenSans", "", 750),
        ("Open Sans", "<w:b/>", 600),
        ("Foobar", "", 600),
    ] {
        let slots = format!(r#"w:ascii="{family}" w:hAnsi="{family}""#);
        let composed = compose_body(&dir, &paragraph(&slots, extra, "1"));
        assert_advances(&composed, &[at(units, 11.0)]);
    }
}

#[test]
fn a_space_follows_the_script_of_another_run() {
    // L-NEUTRALRUN (R-10, `sonda698.py`): the spaces look past their own
    // run, whose format may differ.
    let dir = TempDir::new("neutral-run");
    dir.write("Probe.ttf", &ttf(&probe_latin()));
    dir.write(
        "ProbeEA.ttf",
        &ttf(&probe_east_asia().with_glyph('\u{a0}', 300)),
    );
    let spaces = |runs: &[(&str, &str)]| {
        let body: String = (runs.iter().enumerate())
            .map(|(index, (hint, text))| {
                format!(
                    concat!(
                        r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe" w:eastAsia="ProbeEA" {}/>"#,
                        r#"<w:color w:val="00000{}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#
                    ),
                    hint, index, text
                )
            })
            .collect();
        let composed = compose_body(&dir, &format!("<w:p>{body}</w:p>"));
        let texts: String = runs.iter().map(|(_, text)| *text).collect();
        let advances = advances(&composed);
        assert_eq!(advances.len(), texts.chars().count());
        (texts.chars().zip(advances))
            .filter(|(character, _)| character.is_whitespace())
            .map(|(_, advance)| (advance - at(300, 11.0)).abs() < 1e-9)
            .collect::<Vec<bool>>()
    };
    let hint = r#"w:hint="eastAsia""#;
    // After an ideograph, after a letter.
    assert_eq!(spaces(&[("", "移"), ("", " "), ("", "a")]), [true]);
    assert_eq!(spaces(&[("", "移"), ("", " a")]), [true]);
    assert_eq!(spaces(&[("", "a"), ("", " "), ("", "移")]), [false]);
    assert_eq!(spaces(&[("", "a"), ("", " 移")]), [false]);
    // At the start of the paragraph the text after it decides.
    assert_eq!(spaces(&[("", "\u{a0}"), (hint, "移")]), [true]);
    assert_eq!(spaces(&[("", " "), ("", "a"), ("", "移")]), [false]);
    assert_eq!(spaces(&[("", "a"), ("", " ")]), [false]);
}
