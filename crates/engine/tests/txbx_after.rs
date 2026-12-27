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

//! L1 tests of the law L-TXBX-PARAFTER (G3 lotto 33, the package
//! MICRO-L5-199: verbale `TMP/g3/workbook/verbale.md` section 9
//! RED-2, measured on the L5-199 golden p13): the R-04 paragraph
//! spacing cascade applies INSIDE the textbox too - the inter-block
//! boundary between two box paragraphs is the departing paragraph's
//! own line step under its resolved rule PLUS
//! `max(after_departing, before_arriving)`.
//!
//! The measured carrier (the workbook's Evidence signature boxes):
//! pStyle Body (`w:spacing after="170" line="280" lineRule="atLeast"`)
//! renders in LO at a 450 tw pitch per line (280 line + 170 after);
//! our box machine stepped the bare probe single (293 tw on the
//! carrier, 220 on this hermetic probe) and dropped the `after`
//! entirely - the R-04 cascade never reached the box.
//!
//! The probe face at 11 pt: single 220 tw (hhea 800/-200/0, gap 0),
//! ascent 176, descent 44. Every fixture keeps the atLeast floor
//! dominant (or explicitly not, test 3) so the expectations are
//! face-independent.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The three-paragraph signature box: the carrier of
/// `txbx_par.rs` (264.6 pt wide, unitless zero insets) with one
/// paragraph per entry.
fn box_of(paragraphs: &[String]) -> String {
    let head = r##"<w:p><w:r><w:pict><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##;
    let shape = r##"<v:shape id="mrpTextBox1" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:264.6pt;height:200pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"##;
    let open = r##"<v:textbox inset="0,0,0,0">"##;
    format!(
        "{head}{shape}{open}<w:txbxContent>{}</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>",
        paragraphs.concat()
    )
}

/// One signature paragraph: the given pPr and a single short run.
fn para(ppr: &str, text: &str) -> String {
    format!(r#"<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

/// The docDefaults of every fixture: the probe family at 11 pt.
fn styles(extra: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"{extra}"#,
            r#"</w:styles>"#
        ),
        W = support::W_NS,
        extra = extra
    )
}

/// The BodySig style of the measured carrier: `after=170
/// line=280 atLeast` (the workbook's Body style, verbatim values).
fn body_sig_style() -> String {
    r#"<w:style w:type="paragraph" w:styleId="BodySig"><w:name w:val="Body Sig"/><w:pPr><w:spacing w:after="170" w:line="280" w:lineRule="atLeast"/></w:pPr></w:style>"#.to_string()
}

/// Composes one three-paragraph box and returns the box-relative
/// baseline of each line (the T12d run-offset channel).
fn baselines(tag: &str, body: &str, styles_xml: &str) -> Vec<i32> {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(styles_xml);
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a modeled textbox is no fallback reason"
    );
    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the textbox reaches the render document");
    boxes[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

/// The measured law (the verbale's RED-2, with the lotto-33
/// contextualSpacing mirror): three pStyle BodySig paragraphs pitch
/// at 450 tw - the atLeast line step (280, the floor over the 220
/// single) plus the style's 170 after. Today the boundary steps the
/// bare probe single (220) and drops the after entirely.
#[test]
fn style_after_threads_the_box_boundary() {
    let body = box_of(&[
        para(r#"<w:pStyle w:val="BodySig"/>"#, "One"),
        para(r#"<w:pStyle w:val="BodySig"/>"#, "Two"),
        para(r#"<w:pStyle w:val="BodySig"/>"#, "Three"),
    ]);
    let got = baselines("txbxafter-style", &body, &styles(&body_sig_style()));
    // First line: the ascent (176) under the 60 tw the floor adds over
    // the 220 single (L-BOXLINE, `sonda426`).
    assert_eq!(
        got,
        vec![236, 686, 1136],
        "the pitch is line 280 + after 170"
    );
}

/// The errata-2 pin (the T16a mirror, measured on the L5-218 golden
/// and the L5-222/L5-199 pair): the box boundary follows the BODY's
/// contextualSpacing law - the after dies at a SAME-STYLE boundary
/// when the departing paragraph carries the flag, and applies at
/// every other boundary whatever declares it (the docDefaults
/// included: the L5-218 golden pitches its plain/foreign-style
/// boundaries at line+after under docDefaults after=160 while its
/// Lijstalinea runs stay at the line step).
#[test]
fn same_style_contextual_spacing_suppresses_the_boundary_after() {
    // The style carries after=170, line=280 atLeast AND
    // contextualSpacing: within the same-style run the after dies
    // (280), at the foreign-style boundary it lives (450).
    let style = concat!(
        r#"<w:style w:type="paragraph" w:styleId="BodySig"><w:name w:val="Body Sig"/>"#,
        r#"<w:pPr><w:spacing w:after="170" w:line="280" w:lineRule="atLeast"/>"#,
        r#"<w:contextualSpacing/></w:pPr></w:style>"#,
    );
    let styles_xml = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>{extra}</w:styles>"#
        ),
        W = support::W_NS,
        extra = style
    );
    let body = box_of(&[
        para(r#"<w:pStyle w:val="BodySig"/>"#, "One"),
        para(r#"<w:pStyle w:val="BodySig"/>"#, "Two"),
        para("", "Three"),
    ]);
    let got = baselines("txbxafter-contextual", &body, &styles_xml);
    // 1->2: same style + the flag -> the after dies, the bare 280.
    // 2->3: different styles -> the departing after lives (450).
    assert_eq!(
        got,
        vec![236, 516, 906],
        "the same-style contextual boundary drops the after, the foreign one keeps it"
    );
}

/// The docDefaults after APPLIES between plain same-style paragraphs
/// (the first errata's inertness reading refuted: the L5-218 golden
/// pitches its plain boundaries at line+after under docDefaults
/// after=160 - only the contextualSpacing flag suppresses).
#[test]
fn docdefaults_after_applies_between_plain_paragraphs() {
    let styles_xml = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="170" w:line="280" w:lineRule="atLeast"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    );
    let body = box_of(&[para("", "One"), para("", "Two"), para("", "Three")]);
    let got = baselines("txbxafter-docdefaults", &body, &styles_xml);
    assert_eq!(
        got,
        vec![236, 686, 1136],
        "the docDefaults after applies at a plain same-style boundary"
    );
}

/// The control: the same box without any spacing (after=0) pitches
/// at the atLeast line step alone (280).
#[test]
fn no_after_keeps_the_line_step() {
    let style = r#"<w:style w:type="paragraph" w:styleId="BodySig"><w:name w:val="Body Sig"/><w:pPr><w:spacing w:after="0" w:line="280" w:lineRule="atLeast"/></w:pPr></w:style>"#;
    let body = box_of(&[
        para(r#"<w:pStyle w:val="BodySig"/>"#, "One"),
        para(r#"<w:pStyle w:val="BodySig"/>"#, "Two"),
        para(r#"<w:pStyle w:val="BodySig"/>"#, "Three"),
    ]);
    let got = baselines("txbxafter-control", &body, &styles(style));
    assert_eq!(got, vec![236, 516, 796], "no after, the bare 280 line step");
}

/// The atLeast floor never shrinks the step below the single: a
/// 100 tw atLeast with the 220 single keeps 220, plus the 170 after.
#[test]
fn at_least_below_single_keeps_the_single() {
    let style = r#"<w:style w:type="paragraph" w:styleId="BodySig"><w:name w:val="Body Sig"/><w:pPr><w:spacing w:after="170" w:line="100" w:lineRule="atLeast"/></w:pPr></w:style>"#;
    let body = box_of(&[
        para(r#"<w:pStyle w:val="BodySig"/>"#, "One"),
        para(r#"<w:pStyle w:val="BodySig"/>"#, "Two"),
        para(r#"<w:pStyle w:val="BodySig"/>"#, "Three"),
    ]);
    let got = baselines("txbxafter-floor", &body, &styles(style));
    assert_eq!(got, vec![176, 566, 956], "max(single, N) + after");
}

/// The R-04 max: the ARRIVING paragraph's before wins when it
/// exceeds the departing after (direct values over the style's 0).
#[test]
fn the_arriving_before_wins_the_max() {
    let style = r#"<w:style w:type="paragraph" w:styleId="BodySig"><w:name w:val="Body Sig"/><w:pPr><w:spacing w:after="0" w:line="280" w:lineRule="atLeast"/></w:pPr></w:style>"#;
    let body = box_of(&[
        para(
            r#"<w:pStyle w:val="BodySig"/><w:spacing w:after="100"/>"#,
            "One",
        ),
        para(
            r#"<w:pStyle w:val="BodySig"/><w:spacing w:before="400"/>"#,
            "Two",
        ),
        para(r#"<w:pStyle w:val="BodySig"/>"#, "Three"),
    ]);
    let got = baselines("txbxafter-before", &body, &styles(style));
    // 1->2: 280 + max(100, 400) = 680; 2->3: 280 + max(0, 0) = 280.
    assert_eq!(
        got,
        vec![236, 916, 1196],
        "max(after, before) at the boundary"
    );
}

/// L-BOXSTEP (L5-170): the step to the next paragraph takes the descent
/// of the line that ends and the ascent of the one that starts.
#[test]
fn a_smaller_next_paragraph_steps_by_its_own_ascent() {
    let run = |size: u32| {
        format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:sz w:val="{size}"/></w:rPr><w:t>H</w:t></w:r></w:p>"#
        )
    };
    let body = box_of(&[run(44), run(22), run(44)]);
    let got = baselines("txbxafter-sizes", &body, &styles(""));
    // 22 pt: 352 up, 88 down. 11 pt: 176 up, 44 down.
    assert_eq!(got, vec![352, 352 + 88 + 176, 352 + 88 + 176 + 44 + 352]);
    // An empty paragraph between them takes its own line, 440 tall
    // (L5-172, L5-201).
    let empty = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:rPr><w:sz w:val="44"/></w:rPr></w:pPr></w:p>"#;
    let body = box_of(&[run(22), empty.to_string(), run(22)]);
    let got = baselines("txbxafter-empty", &body, &styles(""));
    assert_eq!(got, vec![176, 176 + 44 + 440 + 176]);
}
