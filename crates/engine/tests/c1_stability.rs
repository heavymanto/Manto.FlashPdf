// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C1 (G3 stability, the NO-PDF documents of `TMP\g3\backlog.md`):
//! real documents that crash the engine today.
//!
//! - **L6-241** (`w:defaultTabStop w:val="0"`): the numbered-tab pen
//!   divides by the declared grid step and PANICS (`attempt to
//!   divide by zero`, compose.rs 1964). A zero tab stop is degenerate
//!   - the honest law treats it as absent (the 709 tw LibreOffice
//!   fallback, the same default `unwrap_or` already reads).
//! - **L5-205** (docDefaults without `w:sz`, the whole cascade
//!   size-less): the compose fails with the typed
//!   `a resolved run carries no font size` error. LibreOffice
//!   renders the document at 10 pt (measured on the golden:
//!   `TMP\g3\c1_diag_lo_size.py`, F2/F4 body = 10 pt) - the
//!   last-resort size when nothing declares one.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(dir: &TempDir, spec: &DocxSpec) -> Result<engine::Composed, engine::EngineError> {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx)
}

const SETTINGS_TAB_ZERO: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:settings xmlns:w="{w}"><w:defaultTabStop w:val="0"/></w:settings>"#,
);

const NUMBERING_TAB: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="{w}">"#,
    r#"<w:abstractNum w:abstractNumId="50">"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:suff w:val="tab"/>"#,
    r#"<w:lvlText w:val="%1."/>"#,
    r#"<w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:num w:numId="50"><w:abstractNumId w:val="50"/></w:num>"#,
    r#"</w:numbering>"#,
);

#[test]
fn a_zero_default_tab_stop_never_panics() {
    // L6-241: the marker pen's grid arithmetic divides by the
    // declared step. A `w:defaultTabStop w:val="0"` must compose -
    // the zero is degenerate and reads as absent (709 tw).
    let dir = TempDir::new("c1-tab-zero");
    let spec = DocxSpec {
        extra_body: concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/>"#,
            r#"<w:numId w:val="50"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:t>testo numerato con tab</w:t></w:r></w:p>"#,
        )
        .to_string(),
        numbering_xml: Some(NUMBERING_TAB.replace("{w}", support::W_NS)),
        settings_xml: Some(SETTINGS_TAB_ZERO.replace("{w}", support::W_NS)),
        ..DocxSpec::a4(&[])
    };
    let composed = compose(&dir, &spec);
    assert!(
        composed.is_ok(),
        "a zero tab stop composes (degenerate = absent): {composed:?}"
    );
}

#[test]
fn a_run_without_any_size_falls_back_to_ten_points() {
    // L5-205: no `w:sz` anywhere in the cascade - LibreOffice
    // renders at 10 pt (the golden's body Tf). The compose must not
    // fail. The failing path is the TEXTBOX composer (the main
    // walk already reads the 10 pt fallback at compose.rs 6605;
    // the two textbox twins raise the typed error) - the fixture
    // carries a size-less VML textbox paragraph.
    let styles = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"</w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let textbox = format!(
        concat!(
            r#"<w:pict><v:shape style="position:absolute;margin-left:100pt;margin-top:20pt;width:120pt;height:60pt">"#,
            r#"<v:textbox>"#,
            r#"<w:txbxContent>"#,
            r#"<w:p><w:r><w:t xml:space="preserve">testo senza size</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict>"#,
        ),
    );
    let dir = TempDir::new("c1-no-size");
    let spec = DocxSpec {
        extra_body: format!(
            r#"<w:p>{textbox}</w:p><w:p><w:r><w:t>testo senza size dichiarata</w:t></w:r></w:p>"#
        ),
        styles_xml: Some(styles),
        media: vec![(
            "word/media/image1.png".to_string(),
            support::flat_png(6, 3, 2, 0x7B),
        )],
        ..DocxSpec::a4(&[])
    };
    let composed = compose(&dir, &spec);
    assert!(
        composed.is_ok(),
        "a size-less cascade composes at the 10 pt last resort: {composed:?}"
    );
    let composed = composed.expect("checked above");
    assert!(
        !composed.document.pages.is_empty()
            && !composed.document.pages[0].lines.is_empty(),
        "the body line composes"
    );
    assert!(
        composed
            .document
            .pages
            .iter()
            .any(|p| !p.textboxes.is_empty()),
        "the textbox parses and composes: {:?}",
        composed.decision
    );
}
