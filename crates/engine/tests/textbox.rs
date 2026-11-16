// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
