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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the VML textbox end-to-end composition (task T22f,
//! verbale `TMP/t22/fix3/verbale-t22f-passo0.md`): the walk must
//! dispatch `WrapKind::Textbox` BEFORE the image interning (the
//! textbox carries no image part - `intern("")` always failed and
//! the whole T22e render path was unreachable), resolve the run
//! through the cascade (`styles.resolve_run` - the mkt-10 carrier
//! runs have no direct rFonts), and hand the render document one
//! textbox entry with composed lines. The conversion must produce
//! PDF bytes without the subsetter panic (`used_glyphs` did not see
//! the textbox glyphs).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The mkt-10 carrier shape, verbatim measures (200x66 pt, fill
/// #f2f2f2, stroked off) with the probe text.
const PICT: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe">"#,
    r##"<v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##,
    r##"<v:shape id="mrpTextBox1" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:200pt;height:66pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"#,
    r##"<v:textbox inset="5.85pt,3.9pt,5.85pt,3.9pt">"#,
    r##"<w:txbxContent><w:p><w:pPr><w:jc w:val="center"/></w:pPr>"##,
    r##"<w:r><w:rPr><w:b/><w:color w:val="7F3F00"/></w:rPr><w:t>Offerta speciale</w:t></w:r></w:p></w:txbxContent>"##,
    r##"</v:textbox></v:shape></w:pict></w:r></w:p>"##
);

/// The docDefaults the content run folds to (no direct rFonts in
/// the carrier): the probe family at 11 pt.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    )
}

/// The composed document over the textbox fixture.
fn compose_textbox_fixture(tag: &str) -> (TempDir, engine::Composed) {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(PICT)
        .with_styles(&styles());
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    (dir, composed)
}

#[test]
fn a_vml_textbox_reaches_the_render_document_with_its_text() {
    let (_dir, composed) = compose_textbox_fixture("textbox-walk");

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a modeled VML textbox is no fallback reason"
    );
    assert_eq!(composed.document.pages.len(), 1);

    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the textbox reaches the render document");
    let textbox = &boxes[0];
    // The box measures from the VML style (pt -> twips: x 20).
    assert_eq!(textbox.width_tw.get(), 4000);
    assert_eq!(textbox.height_tw.get(), 1320);
    assert!(
        textbox.fill.is_some(),
        "the fillcolor reaches the render document"
    );

    // The content: one paragraph, one line at the 200pt box, its
    // glyphs composed, the baseline stamped inside the box.
    assert_eq!(textbox.lines.len(), 1, "one line at the 200pt box");
    let line = &textbox.lines[0];
    assert!(!line.runs.is_empty(), "the line carries its run");
    assert!(
        !line.runs[0].glyphs.is_empty(),
        "the glyphs are composed, not a stub"
    );
    assert!(
        line.baseline_tw.get() > 0 && line.baseline_tw.get() < 1320,
        "the line baseline sits inside the box, got {}",
        line.baseline_tw.get()
    );
}

#[test]
fn a_textbox_document_converts_to_pdf_bytes() {
    let dir = TempDir::new("textbox-convert");
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(PICT)
        .with_styles(&styles());
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");

    // The whole chain: the textbox glyphs enter the subsets (no
    // `used_glyphs` panic) and the render emits bytes.
    let conversion = engine.convert(&docx).expect("the conversion succeeds");
    assert!(!conversion.pdf.is_empty(), "the PDF carries content");
    assert_eq!(
        conversion.decision,
        FallbackDecision::Convert,
        "a modeled VML textbox converts, it does not fall back"
    );
}

// ------------------------------------------------- second cycle (T22f)
//
// The mkt-10 geometry diagnosis (`TMP/t22/fix3/geo-probe.txt`): the
// box anchor is exact, two laws are missing - the text wraps at the
// content width (box minus the VML insets: LO wraps at 188.03 pt =
// 200 - 5.85 - 5.85) and the lines step by the resolved spacing (LO
// steps 14.80 pt = the 12.90 pt single times the 276/240 docDefaults
// auto multiple, R-02 / I-05 `line_advance_tw`).

/// One probe-face word: 17 H at 5.5 pt each (500/1000 em at 11 pt)
/// = 93.5 pt.
const WORD17: &str = "HHHHHHHHHHHHHHHHH";

/// One probe-face word: 19 H = 104.5 pt.
const WORD19: &str = "HHHHHHHHHHHHHHHHHHH";

/// The carrier shape with a parameterized `v:textbox` opening tag
/// (the inset attribute varies across the laws under test) and
/// content XML.
fn pict(textbox_open: &str, content: &str) -> String {
    let head = r##"<w:p><w:r><w:pict><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##;
    let shape = r##"<v:shape id="mrpTextBox1" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:200pt;height:66pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"##;
    let tail = r##"</v:textbox></v:shape></w:pict></w:r></w:p>"##;
    format!("{head}{shape}{textbox_open}{content}{tail}")
}

/// The content of the wrap fixtures: two words around one space,
/// centered like the carrier.
fn two_words(word: &str) -> String {
    format!(
        r#"<w:txbxContent><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t xml:space="preserve">{word} {word}</w:t></w:r></w:p></w:txbxContent>"#
    )
}

/// The docDefaults the content run folds to, plus the mkt-10
/// paragraph default: the auto multiple 276/240 (the real carrier
/// folds its line spacing from the docDefaults pPrDefault too).
fn styles_with_step() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    )
}

/// Two 17-H words = 189.75 pt: past the 188.3 pt content width (the
/// box minus the carrier insets) but inside the 200 pt box - the
/// wrap must follow the insets. The control below pins the other
/// side of the boundary.
#[test]
fn b_textbox_wraps_at_the_content_width_box_minus_insets() {
    let dir = TempDir::new("textbox-wrap");
    write_probe_font(&dir);
    let pict = pict(
        r#"<v:textbox inset="5.85pt,3.9pt,5.85pt,3.9pt">"#,
        &two_words(WORD17),
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&pict)
        .with_styles(&styles());
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");

    let lines = &composed.document.pages[0].textboxes[0].lines;
    assert_eq!(
        lines.len(),
        2,
        "189.75 pt exceed the 188.3 pt content width"
    );
}

/// The control of the wrap law: the same words with zero insets fit
/// on the one line of the full 200 pt box.
#[test]
fn c_textbox_with_zero_insets_keeps_the_full_box_width() {
    let dir = TempDir::new("textbox-nowrap");
    write_probe_font(&dir);
    let pict = pict(r#"<v:textbox inset="0pt,0pt,0pt,0pt">"#, &two_words(WORD17));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&pict)
        .with_styles(&styles());
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");

    let lines = &composed.document.pages[0].textboxes[0].lines;
    assert_eq!(lines.len(), 1, "189.75 pt fit in the 200 pt box");
}

/// Two 19-H words = 211.75 pt wrap at any inset, so the step between
/// the two baselines is measurable on both engines: with the
/// docDefaults auto multiple 276/240 the step is the R-02 law -
/// natural (220 tw: probe face 800/-200/0 at 11 pt) plus
/// trunc((276-240)/240 x 220) = 253 tw, not the bare single.
#[test]
fn d_textbox_lines_step_by_the_resolved_spacing() {
    let dir = TempDir::new("textbox-step");
    write_probe_font(&dir);
    let pict = pict(
        r#"<v:textbox inset="5.85pt,3.9pt,5.85pt,3.9pt">"#,
        &two_words(WORD19),
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&pict)
        .with_styles(&styles_with_step());
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");

    let lines = &composed.document.pages[0].textboxes[0].lines;
    assert_eq!(lines.len(), 2, "the fixture wraps to two lines");
    let first = lines[0].baseline_tw.get();
    let second = lines[1].baseline_tw.get();
    assert_eq!(
        second - first,
        253,
        "the step is the auto-multiple advance, not the bare single 220"
    );
}

/// A left-aligned line starts at the left inset (117 tw for the
/// carrier), not at the box edge - the horizontal half of the
/// second-cycle law, placed by `place_line` at assemble time.
#[test]
fn e_left_textbox_line_starts_at_the_left_inset() {
    let dir = TempDir::new("textbox-inset-x");
    write_probe_font(&dir);
    let pict = pict(
        r#"<v:textbox inset="5.85pt,3.9pt,5.85pt,3.9pt">"#,
        "<w:txbxContent><w:p><w:r><w:t>Offerta speciale</w:t></w:r></w:p></w:txbxContent>",
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&pict)
        .with_styles(&styles());
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");

    let lines = &composed.document.pages[0].textboxes[0].lines;
    assert_eq!(lines.len(), 1, "the short line does not wrap");
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        119,
        "the line origin is the left inset, not the box edge (plus the T22g bias)"
    );
}

/// How many of five exact 20 pt lines the 66 pt carrier box writes.
fn exact_lines(textbox_open: &str) -> usize {
    let dir = TempDir::new("textbox-overflow");
    write_probe_font(&dir);
    let line = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/></w:pPr><w:r><w:t>H</w:t></w:r></w:p>"#;
    let content = format!("<w:txbxContent>{}</w:txbxContent>", line.repeat(5));
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles())
        .with_extra_body(&pict(textbox_open, &content));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0].textboxes[0].lines.len()
}

#[test]
fn a_fixed_box_does_not_write_the_lines_below_its_bottom() {
    // L-BOXCLIP (sonda165c): a line that starts above the bottom inset
    // stays, even when it does not end there.
    assert_eq!(exact_lines(r#"<v:textbox inset="0,0,0,0">"#), 4);
    assert_eq!(exact_lines(r#"<v:textbox inset="0,0,0,10pt">"#), 3);
}

#[test]
fn a_box_that_fits_its_text_writes_every_line() {
    assert_eq!(
        exact_lines(r#"<v:textbox style="mso-fit-shape-to-text:t" inset="0,0,0,0">"#),
        5
    );
}
