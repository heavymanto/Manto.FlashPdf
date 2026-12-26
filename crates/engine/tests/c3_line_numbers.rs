// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3a (G3, law L-LN, `TMP\g3\verbale-c3-passo0.md`): the line
//! numbers render. The observable is the number column - the runs
//! that hang left of the text edge, resolved through the merged
//! font's ToUnicode map (the text channel the comparison reads).
//!
//! - every placed body line carries the next number, empty lines
//!   included (L-LN1/L-LN6);
//! - `restart=continuous` never resets across pages (L-LN2), and
//!   the declaration is DOCUMENT-wide: a `w:lnNumType` in any
//!   section numbers every section's pages, the body counter
//!   continuing through the non-declaring ones (L-LN2-bis, the
//!   `TMP\g3\lnnum\verbale.md` sonda C);
//! - table cell lines never number (L-LN1);
//! - the header and footer lines number with a counter of their
//!   own - one per document, continuous, independent of the body's,
//!   scanning each page's header lines first and its footer lines
//!   then - unless the paragraph's pStyle names a DEFINED style of
//!   styleId `Footer`/`Header`, the built-in pair LibreOffice
//!   excludes (L-LN3-bis);
//! - the number is right-aligned at the text left minus the declared
//!   `w:distance` (default 283tw, LNNUM-DRIFT errata of L-LN4), on
//!   its line's baseline, shaped on the DOCUMENT-DEFAULT run - the
//!   `w:rPrDefault` resolved alone, never the line's own font
//!   (LNNUM-DRIFT errata of L-LN6's font half).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The text left edge of the fixture sectPr (margins 720).
const TEXT_LEFT_TW: i32 = 720;
/// The default `w:distance` (L-LN4, LNNUM-DRIFT errata): the number
/// column's right edge hangs 283tw left of the text edge - 0.5cm
/// quantized to the twip, measured exactly on both real carriers
/// (the golden right edge 57.95 against the 72.10 text left) and
/// confirmed by the LO distance matrix (0/360/720 all exact), see
/// `TMP\g3\lnnumdrift\verbale-passo0.md` section 2.
const NUMBER_GAP_TW: i32 = 283;
/// The number column's right edge: the text edge the BODY renders
/// at - the T22g measured calibration polarizes the line origin to
/// `box left + 2tw` (LNNUM-DRIFT: the column hangs from the same
/// origin, both carriers measure the golden edge exactly there).
const NUMBER_RIGHT_TW: i32 = TEXT_LEFT_TW + 2 - NUMBER_GAP_TW;

/// The fixture sectPr: the support default geometry plus the line
/// numbering declaration the whole carrier park uses.
const SECTPR_LNNUM: &str = concat!(
    r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
    r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
    r#" w:header="360" w:footer="360" w:gutter="0"/>"#,
    r#"<w:lnNumType w:countBy="1" w:restart="continuous"/></w:sectPr>"#,
);

/// A `w:hdr` part wrapping the given inner XML.
fn hdr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">{inner}</w:hdr>"#,
        support::W_NS
    )
}

/// One header paragraph with the probe rPr.
fn hf_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The probe face with the ten digits mapped (the number column's
/// text): the plain probe maps letters only.
fn probe_with_digits() -> Vec<u8> {
    let mut face = FaceSpec::probe();
    for digit in "0123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    ttf(&face)
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> Result<engine::Composed, engine::EngineError> {
    dir.write("Probe.ttf", &probe_with_digits());
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx)
}

/// The document-default face of the LNNUM-DRIFT fixtures: family
/// `ProbeTwo`, digits at 700/1000 em (the probe face's digits sit at
/// 500) - the advance pins WHICH face shaped the column.
fn probe_two_with_digits() -> Vec<u8> {
    ttf(&FaceSpec {
        family: "ProbeTwo".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 1000,
        hhea: (800, -200, 0),
        glyphs: "0123456789".chars().map(|digit| (digit, 700)).collect(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        postscript_name: None,
    })
}

/// The two-face compose: the body's probe face plus the
/// document-default `ProbeTwo` face the column must shape on.
fn compose_two_faces(
    dir: &TempDir,
    spec: &DocxSpec,
) -> Result<engine::Composed, engine::EngineError> {
    dir.write("Probe.ttf", &probe_with_digits());
    dir.write("ProbeTwo.ttf", &probe_two_with_digits());
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx)
}

/// A styles part whose docDefaults name `family` at `sz_half`
/// half-points: the rPrDefault the number column reads (no Normal
/// style - the matrix probe measured the Normal overlay never
/// reaches the column).
fn docdefaults_styles(family: &str, sz_half: u32) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="{}" w:hAnsi="{}"/>"#,
            r#"<w:sz w:val="{}"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault/></w:docDefaults></w:styles>"#,
        ),
        support::W_NS,
        family,
        family,
        sz_half
    )
}

/// One number of the column: its text, baseline, left edge and
/// right edge (the right edge is the right-alignment law's
/// observable, the left edge pins the digits' face and size).
struct Number {
    text: String,
    baseline_tw: i32,
    x0_tw: i32,
    right_tw: i32,
}

/// The number runs of a page: every run left of the text edge
/// (nothing else renders there - the number column ends 280tw
/// left of the text edge and the body starts at it).
fn numbers_of(composed: &engine::Composed, page_index: usize) -> Vec<Number> {
    let page = &composed.document.pages[page_index];
    let fonts = &composed.document.fonts;
    let mut out = Vec::new();
    for line in &page.lines {
        for run in &line.runs {
            if run.x_tw.get() >= TEXT_LEFT_TW - 100 {
                continue;
            }
            let text: String = run
                .glyphs
                .iter()
                .map(|glyph| {
                    fonts[run.font]
                        .to_unicode
                        .get(&glyph.id)
                        .cloned()
                        .unwrap_or_default()
                })
                .collect();
            let width_tw: i32 = run
                .glyphs
                .iter()
                .map(|glyph| (glyph.advance_pt * 20.0).round() as i32)
                .sum();
            out.push(Number {
                text,
                baseline_tw: line.baseline_tw.get(),
                x0_tw: run.x_tw.get(),
                right_tw: run.x_tw.get() + width_tw,
            });
        }
    }
    out.sort_by_key(|number| number.baseline_tw);
    out
}

/// The body text-area top (margins 720): every header line sits
/// above it, the body's first line below it.
const BODY_TOP_TW: i32 = 720;
/// The body text-area bottom (page height minus the 720 margin):
/// every footer line sits below it.
const BODY_BOTTOM_TW: i32 = 16838 - 720;

/// The numbers of a page within a baseline band (the header band
/// above the text top, the footer band below the text bottom - the
/// two bands the hf lines live in).
fn numbers_in_band(
    composed: &engine::Composed,
    page_index: usize,
    band: impl Fn(i32) -> bool,
) -> Vec<Number> {
    numbers_of(composed, page_index)
        .into_iter()
        .filter(|number| band(number.baseline_tw))
        .collect()
}

/// A `w:ftr` part wrapping the given inner XML.
fn ftr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">{inner}</w:ftr>"#,
        support::W_NS
    )
}

/// The fixture sectPr with or without the `w:lnNumType`
/// declaration: the document-scope laws declare it in ONE section
/// only (the other section's sectPr stays plain).
fn sectpr(declared: bool) -> String {
    format!(
        concat!(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/>{}"#,
            r#"</w:sectPr>"#,
        ),
        if declared {
            r#"<w:lnNumType w:countBy="1" w:restart="continuous"/>"#
        } else {
            ""
        }
    )
}

/// A body paragraph with one probe run: the second section's
/// content of the document-scope fixtures, appended through
/// `with_extra_body` after the section break.
fn body_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// A part paragraph carrying `style` as its pStyle: the mark rPr
/// keeps the pilcrow of the empty variant on the probe face, the
/// optional run carries the text.
fn styled_hf_para(style: &str, text: Option<&str>) -> String {
    let run = text
        .map(|text| {
            format!(
                concat!(
                    r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
                    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
                    r#"<w:t xml:space="preserve">{}</w:t></w:r>"#,
                ),
                text
            )
        })
        .unwrap_or_default();
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="{}"/>"#,
            r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:pPr>"#,
            r#"{}"#,
            r#"</w:p>"#,
        ),
        style, run
    )
}

/// A styles part defining one paragraph style per id (the
/// discriminant fixtures: a pStyle numbers unless it names a
/// DEFINED `Footer`/`Header` style).
fn styles_part(ids: &[&str]) -> String {
    let styles: String = ids
        .iter()
        .map(|id| {
            format!(
                r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="fixture {id}"/></w:style>"#
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0"?><w:styles xmlns:w="{}">{styles}</w:styles>"#,
        support::W_NS
    )
}

#[test]
fn body_lines_carry_consecutive_numbers() {
    let dir = TempDir::new("lnnum-body");
    let spec = DocxSpec::a4(&["prima riga", "seconda riga", "terza riga"])
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    let numbers = numbers_of(&composed, 0);
    let texts: Vec<&str> = numbers.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, vec!["1", "2", "3"], "one number per body line");
    for number in &numbers {
        assert!(
            (number.right_tw - NUMBER_RIGHT_TW).abs() <= 2,
            "right-aligned at the text left minus the default 283tw: {} at {}",
            number.text,
            number.right_tw
        );
    }
    // L-LN4: each number sits on its own line's baseline.
    let baselines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    for number in &numbers {
        assert!(
            baselines.contains(&number.baseline_tw),
            "the number {} shares a placed line's baseline",
            number.text
        );
    }
}

#[test]
fn numbers_continue_across_pages() {
    let dir = TempDir::new("lnnum-continuous");
    let paragraphs: Vec<String> = (0..80)
        .map(|index| format!("riga numero {index} del documento"))
        .collect();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = DocxSpec::a4(&refs).with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert!(
        composed.document.pages.len() >= 2,
        "the fixture spans pages: {}",
        composed.document.pages.len()
    );
    let first = numbers_of(&composed, 0);
    let second = numbers_of(&composed, 1);
    let first_max = first
        .iter()
        .filter_map(|n| n.text.parse::<u32>().ok())
        .max()
        .expect("page one carries numbers");
    let second_min = second
        .iter()
        .filter_map(|n| n.text.parse::<u32>().ok())
        .min()
        .expect("page two carries numbers");
    assert_eq!(
        second_min,
        first_max + 1,
        "restart=continuous never resets (L-LN2)"
    );
}

#[test]
fn table_lines_are_not_numbered() {
    let dir = TempDir::new("lnnum-table");
    let spec = DocxSpec::a4(&["paragrafo prima della tabella"])
        .with_extra_body(&format!(
            concat!(
                r#"{}"#,
                r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
                r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
                r#"<w:t>paragrafo dopo la tabella</w:t></w:r></w:p>"#,
            ),
            support::GRID_TABLE_BODY.replace("{w}", support::W_NS),
        ))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    let numbers = numbers_of(&composed, 0);
    let texts: Vec<&str> = numbers.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["1", "2"],
        "the two paragraphs number, the cell line never does (L-LN1)"
    );
}

#[test]
fn defined_header_style_stays_out_of_the_numbering() {
    // RE-PIN (errata, `TMP\g3\lnnum\verbale.md` §5): the original
    // fixture's header paragraphs carried NO pStyle and pinned the
    // C3a reading "the hf lines never number"
    // (`L-LN3-confutata`). The verbale's sonde E1/E2 and the
    // L6-235 header falsified it: an unstyled part paragraph
    // NUMBERS. What stays out is the built-in pair - a pStyle
    // resolving to a DEFINED style of styleId `Header` (the
    // `Footer` half is the measured one, L4-148 baseline + sonde
    // J/B3; the `Header` half is the symmetric unmeasured reading,
    // zero instances in the park).
    let dir = TempDir::new("lnnum-hf");
    let paragraphs: Vec<String> = (0..80)
        .map(|index| format!("riga numero {index} del documento"))
        .collect();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = DocxSpec::a4(&refs)
        .with_styles(&styles_part(&["Header"]))
        .with_header(&hdr(&format!(
            "{}{}",
            styled_hf_para("Header", Some("intestazione una")),
            styled_hf_para("Header", Some("intestazione due"))
        )))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert!(composed.document.pages.len() >= 2);
    for page_index in 0..2 {
        let numbers = numbers_of(&composed, page_index);
        // The body numbers exist (the declaration is served)...
        assert!(!numbers.is_empty(), "the body numbers (page {page_index})");
        // ...and every one of them sits on a body line - the two
        // header lines (the smallest baselines of the page) never
        // carry one.
        let header_band = composed.document.pages[page_index]
            .lines
            .iter()
            .map(|line| line.baseline_tw.get())
            .fold(i32::MAX, i32::min);
        for number in &numbers {
            assert!(
                number.baseline_tw > header_band,
                "no number on an hf line (page {page_index}, {} at {})",
                number.text,
                number.baseline_tw
            );
        }
    }
}

#[test]
fn empty_lines_carry_the_number() {
    let dir = TempDir::new("lnnum-empty");
    let spec = DocxSpec::a4(&["prima riga", "", "terza riga"])
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    let numbers = numbers_of(&composed, 0);
    let texts: Vec<&str> = numbers.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["1", "2", "3"],
        "the empty paragraph's line numbers with the inherited font (L-LN1/L-LN6)"
    );
}

#[test]
fn without_the_declaration_no_column_exists() {
    let dir = TempDir::new("lnnum-absent");
    let spec = DocxSpec::a4(&["prima riga", "seconda riga", "terza riga"]);
    let composed = compose(&dir, &spec).expect("the document composes");
    for page_index in 0..composed.document.pages.len() {
        assert!(
            numbers_of(&composed, page_index).is_empty(),
            "no declaration, no number column (byte-identity guard)"
        );
    }
}

/// G3 (law L-LN2-bis, `TMP\g3\lnnum\verbale.md` §4): the
/// declaration is document-wide. A `w:lnNumType` in the FIRST
/// section only numbers the second section's pages too, the body
/// counter continuing through the non-declaring section without a
/// reset and without freezing (the increment lives inside the
/// numbering branch - a frozen counter would restart at 1).
#[test]
fn any_section_declaration_numbers_the_whole_document() {
    let dir = TempDir::new("lnnum-docscope");
    let break_par = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>fine della prima sezione</w:t></w:r></w:p>"#,
        ),
        sectpr(true)
    );
    let spec = DocxSpec::a4(&["riga uno", "riga due"])
        .with_extra_body(&format!(
            "{}{}{}",
            break_par,
            body_para("riga tre"),
            body_para("riga quattro")
        ))
        .with_sectpr(&sectpr(false));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert_eq!(
        composed.document.pages.len(),
        2,
        "the section break opens the second section's page"
    );
    let first = numbers_of(&composed, 0);
    let texts: Vec<&str> = first.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, vec!["1", "2", "3"], "the declaring section numbers");
    let second = numbers_of(&composed, 1);
    let texts: Vec<&str> = second.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["4", "5"],
        "the non-declaring section numbers, the counter continuing (L-LN2-bis)"
    );
    for number in &second {
        assert!(
            (number.right_tw - NUMBER_RIGHT_TW).abs() <= 2,
            "the column hangs from the page's own section text left: {} at {}",
            number.text,
            number.right_tw
        );
    }
}

/// G3 (law L-LN2-bis, the sonda C mirror): the declaration in the
/// LAST section only numbers the whole document from 1 - the
/// switch reads the document, not the section the page belongs to.
#[test]
fn last_section_declaration_numbers_from_the_start() {
    let dir = TempDir::new("lnnum-docscope-last");
    let break_par = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>fine della prima sezione</w:t></w:r></w:p>"#,
        ),
        sectpr(false)
    );
    let spec = DocxSpec::a4(&["riga uno", "riga due"])
        .with_extra_body(&format!(
            "{}{}{}",
            break_par,
            body_para("riga tre"),
            body_para("riga quattro")
        ))
        .with_sectpr(&sectpr(true));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert_eq!(
        composed.document.pages.len(),
        2,
        "the section break opens the second section's page"
    );
    let first = numbers_of(&composed, 0);
    let texts: Vec<&str> = first.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["1", "2", "3"],
        "the non-declaring first section numbers from the start (sonda C)"
    );
    let second = numbers_of(&composed, 1);
    let texts: Vec<&str> = second.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["4", "5"],
        "the declaring section continues the count"
    );
}

/// G3 (law L-LN3-bis, `TMP\g3\lnnum\verbale.md` §5): the footer
/// lines number - their OWN counter, one per document, continuous
/// across the pages, independent of the body's - one number per
/// rendered line, the empty paragraph's pilcrow included (the
/// L-LN6 inheritance gives it the previous line's font). The
/// footer paragraphs carry a DEFINED custom pStyle: only the
/// built-in `Footer`/`Header` pair stays out (the pin below).
#[test]
fn hf_lines_number_with_their_own_document_counter() {
    let dir = TempDir::new("lnnum-hf-counter");
    let paragraphs: Vec<String> = (0..150)
        .map(|index| format!("riga numero {index} del documento"))
        .collect();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = DocxSpec::a4(&refs)
        .with_styles(&styles_part(&["MyFooter"]))
        .with_footer(&ftr(&format!(
            "{}{}",
            styled_hf_para("MyFooter", Some("piè di pagina")),
            styled_hf_para("MyFooter", None)
        )))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert!(
        composed.document.pages.len() >= 3,
        "the fixture spans three pages: {}",
        composed.document.pages.len()
    );
    for page_index in 0..3 {
        let footer = numbers_in_band(&composed, page_index, |baseline| baseline > BODY_BOTTOM_TW);
        let first = (2 * page_index + 1).to_string();
        let second = (2 * page_index + 2).to_string();
        let texts: Vec<&str> = footer.iter().map(|n| n.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![first.as_str(), second.as_str()],
            "the footer counter is continuous per document (page {page_index})"
        );
        for number in &footer {
            assert!(
                (number.right_tw - NUMBER_RIGHT_TW).abs() <= 2,
                "the hf column is the body's own (L-LN3-bis geometry): {} at {}",
                number.text,
                number.right_tw
            );
        }
    }
    // The two counters are independent: page one's body numbers are
    // all past page zero's dozens of body lines, while its footer
    // numbers are 3 and 4.
    let body_min = numbers_in_band(&composed, 1, |baseline| {
        (BODY_TOP_TW..=BODY_BOTTOM_TW).contains(&baseline)
    })
    .iter()
    .filter_map(|n| n.text.parse::<u32>().ok())
    .min()
    .expect("page one carries body numbers");
    assert!(
        body_min > 4,
        "the body counter never feeds the hf counter (min body number {body_min})"
    );
}

/// G3 (law L-LN3-bis): the header lines number too - a paragraph
/// WITHOUT a pStyle always numbers (the L6-235 header, sonde E1) -
/// and the page's header numbers BEFORE its footer (the scan
/// order: the header lines first, the footer lines then).
#[test]
fn unstyled_header_lines_number_before_the_footer() {
    let dir = TempDir::new("lnnum-hf-order");
    let paragraphs: Vec<String> = (0..80)
        .map(|index| format!("riga numero {index} del documento"))
        .collect();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = DocxSpec::a4(&refs)
        .with_styles(&styles_part(&["MyFooter"]))
        .with_header(&hdr(&hf_para("intestazione")))
        .with_footer(&ftr(&styled_hf_para("MyFooter", Some("piè di pagina"))))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert!(
        composed.document.pages.len() >= 2,
        "the fixture spans two pages: {}",
        composed.document.pages.len()
    );
    for page_index in 0..2 {
        let header = numbers_in_band(&composed, page_index, |baseline| baseline < BODY_TOP_TW);
        let footer = numbers_in_band(&composed, page_index, |baseline| baseline > BODY_BOTTOM_TW);
        let header_expected = (2 * page_index + 1).to_string();
        let footer_expected = (2 * page_index + 2).to_string();
        let header_texts: Vec<&str> = header.iter().map(|n| n.text.as_str()).collect();
        assert_eq!(
            header_texts,
            vec![header_expected.as_str()],
            "the unstyled header line numbers first (page {page_index})"
        );
        let footer_texts: Vec<&str> = footer.iter().map(|n| n.text.as_str()).collect();
        assert_eq!(
            footer_texts,
            vec![footer_expected.as_str()],
            "the footer line numbers after the header (page {page_index})"
        );
    }
}

/// G3 (law L-LN3-bis, the discriminant): a footer paragraph whose
/// pStyle names a DEFINED style of styleId `Footer` never numbers -
/// the built-in pair LibreOffice excludes (the L4-148 baseline,
/// sonde J, sonda B3). A dangling reference would number (sonda
/// B2), so the predicate reads the DEFINITION, not the reference
/// string.
#[test]
fn defined_footer_style_stays_out_of_the_numbering() {
    let dir = TempDir::new("lnnum-hf-footer-style");
    let paragraphs: Vec<String> = (0..80)
        .map(|index| format!("riga numero {index} del documento"))
        .collect();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = DocxSpec::a4(&refs)
        .with_styles(&styles_part(&["Footer"]))
        .with_footer(&ftr(&styled_hf_para("Footer", Some("piè di pagina"))))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert!(
        composed.document.pages.len() >= 2,
        "the fixture spans two pages: {}",
        composed.document.pages.len()
    );
    for page_index in 0..2 {
        let footer = numbers_in_band(&composed, page_index, |baseline| baseline > BODY_BOTTOM_TW);
        assert!(
            footer.is_empty(),
            "a defined Footer styleId stays out of the numbering (page {page_index}): {:?}",
            footer.iter().map(|n| n.text.as_str()).collect::<Vec<_>>()
        );
        // The body numbers still exist - the declaration is served.
        let body = numbers_in_band(&composed, page_index, |baseline| {
            (BODY_TOP_TW..=BODY_BOTTOM_TW).contains(&baseline)
        });
        assert!(!body.is_empty(), "the body numbers (page {page_index})");
    }
}

/// G3 (law LNNUM-DRIFT, `TMP\g3\lnnumdrift\verbale-passo0.md`
/// sections 2-3): the number column shapes on the DOCUMENT-DEFAULT
/// run - the `w:rPrDefault` resolved ALONE - never on the numbered
/// line's own font. The LO matrix measured it three ways: a 28pt
/// bold body run leaves the column at the docDefaults' Calibri 11;
/// a docDefaults without `w:sz` renders the column at the 10pt spec
/// default; a Normal style carrying another family/size overlays
/// the BODY but never the column. The fixture's docDefaults name
/// `ProbeTwo` at 15pt while the body runs stay `Probe` at 11pt: the
/// digits' advance pins the face AND the size (700/1000 em at 15pt
/// = 210tw per digit; the line's inherited face would give 110tw).
#[test]
fn the_column_shapes_on_the_document_default_font() {
    let dir = TempDir::new("lnnum-default-font");
    let spec = DocxSpec::a4(&["prima riga", "seconda riga", "terza riga"])
        .with_styles(&docdefaults_styles("ProbeTwo", 30))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose_two_faces(&dir, &spec).expect("the document composes");
    let numbers = numbers_of(&composed, 0);
    let texts: Vec<&str> = numbers.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, vec!["1", "2", "3"], "the column numbers every line");
    for number in &numbers {
        let digits = number.text.len() as i32;
        assert_eq!(
            number.right_tw - number.x0_tw,
            digits * 132,
            "docDefaults face ProbeTwo, its 15 pt shrunk to 9.4 on 11 pt lines: {}",
            number.text
        );
        assert!(
            (number.right_tw - NUMBER_RIGHT_TW).abs() <= 2,
            "right-aligned at the text left minus the default distance: {} at {}",
            number.text,
            number.right_tw
        );
    }
}

/// The width of the number of a line `half_points` tall under `spacing`,
/// in a document whose default is 12 pt on the face with 700/1000 digits.
fn number_width_tw(name: &str, half_points: u32, spacing: &str) -> i32 {
    let body = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr><w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="{}"/></w:rPr>"#,
            r#"<w:t>riga</w:t></w:r></w:p>"#,
        ),
        spacing, half_points
    );
    let dir = TempDir::new(name);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&docdefaults_styles("ProbeTwo", 24))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose_two_faces(&dir, &spec).expect("the document composes");
    let numbers = numbers_of(&composed, 0);
    let number = numbers.first().expect("the line is numbered");
    assert!((number.right_tw - NUMBER_RIGHT_TW).abs() <= 2);
    number.right_tw - number.x0_tw
}

#[test]
fn a_number_taller_than_its_line_shrinks() {
    // L-LNSHRINK (`sonda246.py`): a line lower than the 12 pt of the number
    // takes 0.85 of its height, to a tenth of a point. The Probe face stands
    // one em tall, a digit is 0.7 em wide.
    let width = |size: f64| (0.7 * size * 20.0).round() as i32;
    let auto75 = r#"<w:spacing w:line="180" w:lineRule="auto"/>"#;
    let auto150 = r#"<w:spacing w:line="360" w:lineRule="auto"/>"#;
    let exact10 = r#"<w:spacing w:line="200" w:lineRule="exact"/>"#;
    let least20 = r#"<w:spacing w:line="400" w:lineRule="atLeast"/>"#;
    for (name, half_points, spacing, size) in [
        ("shrink-12", 24, "", 12.0),
        ("shrink-10", 20, "", 8.5),
        ("shrink-7", 14, "", 6.0),
        ("shrink-150", 20, auto150, 8.5),
        ("shrink-75", 28, auto75, 8.9),
        ("shrink-exact", 28, exact10, 8.5),
        ("shrink-least", 20, least20, 12.0),
    ] {
        let found = number_width_tw(name, half_points, spacing);
        assert_eq!(found, width(size), "{name}");
    }
}

/// One line of the probe face, with the given paragraph properties.
fn numbered_para(text: &str, ppr: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>{}"#,
            r#"</w:pPr><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#,
        ),
        ppr, text
    )
}

fn number_texts(composed: &engine::Composed, page: usize) -> Vec<String> {
    let numbers = numbers_of(composed, page).into_iter();
    numbers.map(|number| number.text).collect()
}

#[test]
fn an_empty_section_mark_is_not_numbered() {
    // L-LNMARK (R-02, `sonda263.py`): the paragraph that only carries
    // the section break has no number; an empty paragraph has one.
    let mark =
        format!(r#"<w:p><w:pPr><w:rPr><w:sz w:val="22"/></w:rPr>{SECTPR_LNNUM}</w:pPr></w:p>"#);
    let body = numbered_para("", "") + &mark + &numbered_para("dopo", "");
    let dir = TempDir::new("lnnum-mark");
    let spec = DocxSpec::a4(&["prima"])
        .with_extra_body(&body)
        .with_sectpr(SECTPR_LNNUM);
    let composed = compose(&dir, &spec).expect("the document composes");
    assert_eq!(number_texts(&composed, 0), ["1", "2"]);
    assert_eq!(number_texts(&composed, 1), ["3"]);
}

/// A line, a floating table of 36 rows of 1100 tw over three pages, two
/// lines: the numbers of each page, with their baselines.
fn beside_a_float(tag: &str, x: i32, width: i32) -> Vec<Vec<(String, i32)>> {
    let row = format!(
        concat!(
            r#"<w:tr><w:trPr><w:trHeight w:val="1100"/></w:trPr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="{w}" w:type="dxa"/></w:tcPr>{p}</w:tc></w:tr>"#,
        ),
        w = width,
        p = numbered_para("cella", "")
    );
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblpPr w:leftFromText="141" w:rightFromText="141""#,
            r#" w:vertAnchor="text" w:tblpX="{x}" w:tblpY="1"/><w:tblW w:w="{w}" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="{w}"/></w:tblGrid>"#,
            r#"{rows}</w:tbl>{after}{after}"#,
        ),
        x = x,
        w = width,
        rows = row.repeat(36),
        after = numbered_para("dopo", "")
    );
    let dir = TempDir::new(tag);
    let spec = DocxSpec::a4(&["prima"])
        .with_extra_body(&body)
        .with_sectpr(SECTPR_LNNUM);
    let composed = compose(&dir, &spec).expect("the document composes");
    (0..composed.document.pages.len())
        .map(|page| {
            let numbers = numbers_of(&composed, page).into_iter();
            let numbers = numbers.map(|n| (n.text, n.baseline_tw));
            // A wide table brings its own text left of the margin.
            numbers.filter(|(text, _)| text != "cella").collect()
        })
        .collect()
}

#[test]
fn a_floating_table_takes_a_number_on_every_page_it_leaves() {
    // L-LNFLOAT (R-02, `sonda263.py`): the line that anchors the table
    // repeats on every page the table goes on from, and is counted.
    let texts = |page: &Vec<(String, i32)>| -> Vec<String> {
        page.iter().map(|(text, _)| text.clone()).collect()
    };
    // As wide as the text: the line stands below the rows.
    let pages = beside_a_float("lnnum-float", 1, 10400);
    assert_eq!(pages.len(), 3, "{pages:?}");
    assert_eq!(texts(&pages[0]), ["1", "2"]);
    assert_eq!(texts(&pages[1]), ["3"]);
    assert_eq!(texts(&pages[2]), ["4", "5"]);
    assert!(pages[1][0].1 > 720 + 13 * 1100, "{pages:?}");
    // Past both edges of the text: at its own place on the first page,
    // below the last whole row on the others.
    let pages = beside_a_float("lnnum-float-wide", -300, 11200);
    assert_eq!(texts(&pages[0]), ["1", "2"]);
    assert!(pages[0][1].1 < 720 + 1100, "{pages:?}");
    // With room beside it: at the top.
    let pages = beside_a_float("lnnum-float-narrow", 1, 4000);
    assert_eq!(texts(&pages[1]), ["3"]);
    assert!(pages[1][0].1 < 720 + 400, "{pages:?}");
}
