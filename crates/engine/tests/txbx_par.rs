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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the law L-TXBX-PAR (G3, fila A of the HF/TXBX
//! diagnosis, verbale `TMP/g3/diag-hftxbx/verbale.md` section (a)):
//! the paragraph inside `w:txbxContent` composes with the BODY's
//! own machine - the R-05 thread (`w:ind` left/right/firstLine/
//! hanging direct AND from the style cascade), the declared tab
//! stops measured from the content border, and the T30e default
//! grid (a left stop every 720 tw) when no stop is declared.
//!
//! The anti-byte-identical pin (the verbale's killer evidence):
//! today seven mutations of `w:ind`, tab stops and inset over the
//! L5-198 carrier leave our PDF byte-identical - the reduced
//! textbox path threads every paragraph at the bare content box
//! and mirrors every tab as a space. Every test here is one of
//! those mutations, so each one is RED on the reduced path.
//!
//! The probe face at 11 pt: every letter advances 500/1000 em =
//! 5.5 pt = 110 tw, the space 2.75 pt. The carrier shape mirrors
//! the verbale's measure box (264.6 pt wide, `inset="0,0,0,0"`).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The carrier shape of the verbale's fila-A mutants: 264.6 pt wide
/// (5292 tw), unitless zero insets - the form 2422 of the 2444
/// park textboxes carry. The `ppr` and run XML vary per law.
fn carrier(ppr: &str, runs: &str) -> String {
    let head = r##"<w:p><w:r><w:pict><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##;
    let shape = r##"<v:shape id="mrpTextBox1" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:264.6pt;height:100pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"##;
    let open = r##"<v:textbox inset="0,0,0,0">"##;
    format!(
        "{head}{shape}{open}<w:txbxContent><w:p>{ppr}{runs}</w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"
    )
}

/// The carrier twin at a narrower box (200 pt = 4000 tw), the wrap
/// control of the right-indent law.
fn narrow(ppr: &str, runs: &str) -> String {
    let head = r##"<w:p><w:r><w:pict><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##;
    let shape = r##"<v:shape id="mrpTextBox1" type="#_x0000_t202" style="position:absolute;margin-left:0;margin-top:0;width:200pt;height:100pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"##;
    let open = r##"<v:textbox inset="0,0,0,0">"##;
    format!(
        "{head}{shape}{open}<w:txbxContent><w:p>{ppr}{runs}</w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>"
    )
}

/// The docDefaults the content run folds to: the probe family at
/// 11 pt, single spacing.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="BodyText">"#,
            r#"<w:name w:val="Body Text"/>"#,
            r#"<w:pPr><w:ind w:left="40"/></w:pPr></w:style>"#,
            r#"</w:styles>"#
        ),
        W = support::W_NS
    )
}

/// Composes the document over one carrier and returns its textbox
/// lines' placed runs, box-relative.
fn compose_box(tag: &str, extra_body: &str) -> Vec<Vec<i32>> {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(extra_body)
        .with_styles(&styles());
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
        .map(|line| line.runs.iter().map(|run| run.x_tw.get()).collect())
        .collect()
}

/// A1 (the verbale's base mutant): `w:ind w:left="434"` (21.7 pt)
/// threads the box - the pen starts at the content border plus the
/// indent (LO x0 = 301.45 + 21.7 + 0.1). The style cascade lives
/// in the textbox too: a paragraph without a direct ind folds the
/// BodyText style's 40 tw (LO x0 = 303.55). Today both mutations
/// leave the PDF byte-identical (the pen at the bare border).
#[test]
fn a_ind_left_threads_the_box_direct_and_from_the_style() {
    // Direct: 434 tw + the 2 tw emission calibration.
    let run_origins = compose_box(
        "txbxpar-ind-direct",
        &carrier(
            r#"<w:pPr><w:ind w:left="434"/></w:pPr>"#,
            r#"<w:r><w:t>Male</w:t></w:r>"#,
        ),
    );
    assert_eq!(
        run_origins,
        vec![vec![436]],
        "the direct left indent threads the content box"
    );

    // Style: the BodyText chain's 40 tw (the cascade R-01).
    let run_origins = compose_box(
        "txbxpar-ind-style",
        &carrier(
            r#"<w:pPr><w:pStyle w:val="BodyText"/></w:pPr>"#,
            r#"<w:r><w:t>Male</w:t></w:r>"#,
        ),
    );
    assert_eq!(
        run_origins,
        vec![vec![42]],
        "the style's left indent affords without a direct one"
    );

    // Control: no indent at all - the bare border plus the
    // calibration (the anti-byte-identical discriminator).
    let run_origins = compose_box(
        "txbxpar-ind-none",
        &carrier("", r#"<w:r><w:t>Male</w:t></w:r>"#),
    );
    assert_eq!(
        run_origins,
        vec![vec![2]],
        "an indent-free paragraph keeps the bare content border"
    );
}

/// A1 (the right-indent mutant): `w:ind w:right="1500"` (75 pt)
/// narrows the wrap - LO breaks the line at the border minus the
/// indent while we break at the full border today (the verbale's
/// "leaflet on pregnancy" wrap divergence). Two 17-H words =
/// 189.75 pt: they fit the 200 pt box but not the 125 pt thread.
#[test]
fn b_ind_right_narrows_the_wrap() {
    let words = "HHHHHHHHHHHHHHHHH HHHHHHHHHHHHHHHHH";
    let body = format!(r#"<w:r><w:t>{words}</w:t></w:r>"#);

    let control = compose_box(
        "txbxpar-right-none",
        &narrow(r#"<w:pPr></w:pPr>"#, &body),
    );
    assert_eq!(
        control.len(),
        1,
        "the words fit the full 200 pt box (the control)"
    );

    let narrowed = compose_box(
        "txbxpar-right-1500",
        &narrow(r#"<w:pPr><w:ind w:right="1500"/></w:pPr>"#, &body),
    );
    assert_eq!(
        narrowed.len(),
        2,
        "the right indent breaks the line at the narrowed thread"
    );
}

/// A2 (the base tab mutant): the DECLARED left stops 1721/3462 tw
/// anchor the posts - "Female" begins at 86.05 pt and "Prefer" at
/// 173.10 pt from the content border (LO 387.60/474.65 on the
/// 301.45 carrier). The paragraph's own `w:ind` does NOT shift the
/// stop origin (the verbale's w4-maleind0 control): the stops
/// measure from the content border, before the indent.
#[test]
fn c_declared_left_stops_anchor_the_posts() {
    let tabs = r#"<w:pPr><w:tabs><w:tab w:val="left" w:pos="1721"/><w:tab w:val="left" w:pos="3462"/></w:tabs></w:pPr>"#;
    let runs = r#"<w:r><w:t>Male</w:t><w:tab/><w:t>Female</w:t><w:tab/><w:t>Prefer</w:t></w:r>"#;

    let run_origins = compose_box("txbxpar-stops", &carrier(tabs, runs));
    assert_eq!(
        run_origins,
        vec![vec![0, 1721, 3462]],
        "the declared stops anchor Female at 1721 and Prefer at 3462"
    );

    // The ind control: a 434 tw left indent moves the pre's pen but
    // not the stops.
    let indented = format!(
        r#"<w:pPr><w:ind w:left="434"/><w:tabs><w:tab w:val="left" w:pos="1721"/><w:tab w:val="left" w:pos="3462"/></w:tabs></w:pPr>"#
    );
    let run_origins = compose_box(
        "txbxpar-stops-ind",
        &carrier(&indented, runs),
    );
    assert_eq!(
        run_origins,
        vec![vec![434, 1721, 3462]],
        "the indent threads the pre but never shifts the stop origin"
    );
}

/// A3 (the v5-notab mutant): a tab WITHOUT declared stops reads the
/// T30e default grid - a left stop every 720 tw from the content
/// border. The pen after "Male" (440 tw) lands the post on the
/// first grid stop past it, 720 (LO Female@337.55 = 301.45 + 36 +
/// 0.1 on the carrier). Today the tab mirrors as a plain space, so
/// the whole content rides one run at the border.
#[test]
fn d_undeclared_tabs_read_the_default_grid() {
    let run_origins = compose_box(
        "txbxpar-grid",
        &carrier(
            r#"<w:pPr></w:pPr>"#,
            r#"<w:r><w:t>Male</w:t><w:tab/><w:t>Female</w:t></w:r>"#,
        ),
    );
    assert_eq!(
        run_origins,
        vec![vec![0, 720]],
        "the undeclared tab lands the post on the first 720 tw grid stop"
    );
}
