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

//! L-TXBX-MARK (G3, the A4 lacuna `L-TXBX-PAR` declared in
//! `TMP\g3\diag-hftxbx\verbale.md`): the numbering MARKER of a
//! `w:numPr` paragraph inside `w:txbxContent` renders - the same
//! T16c/T28i/L-MARKER-CHAIN machinery the body and the cells walk
//! (the shaped level text with the author run's face - the level
//! rPr over the paragraph-mark chain over docDefaults - offset into
//! the level's hanging zone, the text landing on the L-NUMTAB pen).
//!
//! The golden measure (fresh render `TMP\g3\txbxmark\lo-out\L5-170.pdf`,
//! page 1): the marker «1.» at x 49.10, the text «Most» at 60.45 =
//! 49.10 + 11.35 (the level hanging, 227 tw), the wrapped line
//! «you,» back at 60.45 (the level left) - the body law verbatim.
//! Today the textbox paragraph composes (L-TXBX-PAR) but the marker
//! glyph never renders: the walk threads the level geometry through
//! `resolve_paragraph` and the numbering discriminator switches the
//! first-line box off, yet no marker run reaches the line.
//!
//! The counters are the BOX's own (the part precedent, declared
//! unmeasured on the golden): every textbox carries a fresh map -
//! the body's document-wide sequence never leaks into a box. The
//! engine today renders no marker at all inside a textbox - both
//! tests are RED on that path.
//!
//! The probe face at 11 pt: every letter advances 500/1000 em =
//! 5.5 pt = 110 tw, the digits 110 tw, the period 55 tw. The
//! carrier shape mirrors the L-TXBX-PAR suite (264.6 pt = 5292 tw,
//! unitless zero insets). A decimal level 0 (left 720, hanging 360,
//! "%1.") threads the box: the thread left sits at 720, the marker
//! at 720 - 360 = 360, the text on the numbering pen at 720.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The probe face plus the marker glyphs: the digits and the period.
fn marker_face() -> FaceSpec {
    FaceSpec::probe()
        .with_glyph('1', 500)
        .with_glyph('2', 500)
        .with_glyph('.', 250)
}

/// abstractNum 9 counts in decimal (left 720, hanging 360, "%1.").
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="9">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="10"><w:abstractNumId w:val="9"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

/// The docDefaults the content runs fold to: the probe family at
/// 11 pt, single spacing, no after.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The L-TXBX-PAR carrier shape: 264.6 pt wide (5292 tw), unitless
/// zero insets. The `content` varies per law.
fn carrier(content: &str) -> String {
    let head = r##"<w:p><w:r><w:pict><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##;
    let shape = r##"<v:shape id="mrpTextBox1" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:264.6pt;height:100pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"##;
    let open = r##"<v:textbox inset="0,0,0,0">"##;
    format!("{head}{shape}{open}<w:txbxContent>{content}</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>")
}

/// One numbered textbox paragraph (level 0, numId 10) with a probe
/// run at 11 pt.
fn numbered_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="10"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>{}</w:t></w:r></w:p>"#,
        ),
        text,
    )
}

/// Composes the document over the caller's body and returns it.
fn compose(tag: &str, body: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&marker_face()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(body)
                .with_styles(&styles())
                .with_numbering(&numbering()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The glyph ids of one placed run, in order.
fn run_ids(run: &pdf_out::PlacedRun) -> Vec<u16> {
    run.glyphs.iter().map(|glyph| glyph.id).collect()
}

#[test]
fn decimal_marker_renders_in_the_hanging_zone() {
    // The law (the golden L5-170 p1 measure, the body law verbatim):
    // the marker «1.» renders with the author run's face at the
    // level left minus the hanging - 720 - 360 = 360, plus the 2 tw
    // emission calibration = 362 - and the text lands on the
    // numbering pen at the level left (the implicit L-NUMTAB stop:
    // the marker's 165 tw tail stays inside the first 709 tw grid
    // cell past `left`), 720 + 2 = 722.
    let composed = compose(
        "txbxmark-decimal",
        &carrier(&numbered_para("voce uno")),
    );
    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the textbox reaches the render document");
    let lines = &boxes[0].lines;
    assert_eq!(lines.len(), 1, "one paragraph, one line");
    let line = &lines[0];
    assert_eq!(line.runs.len(), 2, "the marker run precedes the text run");
    let (marker, text) = (&line.runs[0], &line.runs[1]);
    let face = marker_face();
    let one = glyph_id(&face, '1').expect("the face maps '1'");
    let period = glyph_id(&face, '.').expect("the face maps '.'");
    assert_eq!(run_ids(marker), vec![one, period], "the marker glyphs");
    assert_eq!(marker.size_pt, 11.0, "the author run's size (docDefaults)");
    assert_eq!(
        marker.x_tw.get(),
        362,
        "the hanging zone: the level left 720 minus the hanging 360, plus 2"
    );
    assert_eq!(text.x_tw.get(), 722, "the text lands on the numbering pen");
}

#[test]
fn textbox_counters_are_local_not_shared_with_the_body() {
    // The part precedent (declared unmeasured on the golden): the
    // counters live on the BOX - a fresh map per textbox. The body
    // paragraph counts first ("1."), yet the box's own two
    // paragraphs restart the sequence ("1." then "2."): a shared
    // document-wide map would render "2." and "3." inside the box.
    let composed = compose(
        "txbxmark-local",
        &format!(
            "{}{}",
            numbered_para("voce corpo"),
            &carrier(&(numbered_para("voce uno") + &numbered_para("voce due")))
        ),
    );
    // The control: the body's own marker counted "1.".
    let body_line = &composed.document.pages[0].lines[0];
    assert_eq!(body_line.runs.len(), 2, "the body marker precedes the text");
    let face = marker_face();
    let one = glyph_id(&face, '1').expect("the face maps '1'");
    let two = glyph_id(&face, '2').expect("the face maps '2'");
    let period = glyph_id(&face, '.').expect("the face maps '.'");
    assert_eq!(
        run_ids(&body_line.runs[0]),
        vec![one, period],
        "the body counted first (the control)"
    );
    // The box: its own sequence, restart at "1.".
    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the textbox reaches the render document");
    let lines = &boxes[0].lines;
    assert_eq!(lines.len(), 2, "two numbered paragraphs, one line each");
    assert_eq!(
        run_ids(&lines[0].runs[0]),
        vec![one, period],
        "the box's first marker restarts the local sequence"
    );
    assert_eq!(
        run_ids(&lines[1].runs[0]),
        vec![two, period],
        "the box's second marker advances the local sequence"
    );
}
