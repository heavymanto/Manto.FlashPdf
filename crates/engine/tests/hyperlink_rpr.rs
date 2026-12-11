// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 end-to-end tests of the hyperlink run size (G3 campaign, law
//! L-HLINK-RPR, `TMP\g3\diag-c9\verbale.md` legge 1.1): the golden of
//! L4-099 renders the GDPR hyperlink ('UK General Data Protection
//! Regulation (GDPR) 2018', rStyle Hyperlink + direct sz=22 against a
//! style declaring sz=24) at 11.0 pt - the run composes at its own
//! direct size, never at the reserved style's 12.0 pt. The merged
//! shape alone (L4-095 p3: the run after the hyperlink carries the
//! same rPr) keeps the style's size - the L-HLSZ quirk, now gated.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// docDefaults at the probe family (11 pt) + the reserved character
/// style: name "Hyperlink" on styleId "Link", declaring sz=24 (the
/// privacy-notice family shape).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="character" w:styleId="Link">"#,
            r#"<w:name w:val="Hyperlink"/>"#,
            r#"<w:rPr><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The hyperlink run's rPr (the L4-099 GDPR shape).
const LINK_RPR: &str = r#"<w:rStyle w:val="Link"/><w:sz w:val="22"/>"#;

/// Composes `body` and returns the composed size (pt) of every run of
/// the first line of the first page.
fn line_sizes(body: &str) -> Vec<f64> {
    let dir = TempDir::new("hlink-rpr");
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let options = EngineOptions {
        fonts: font_config(&dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0].lines[0]
        .runs
        .iter()
        .map(|run| run.size_pt)
        .collect()
}

#[test]
fn hyperlink_run_composes_at_the_direct_sz() {
    // THE LAW (L4-099): the plain sibling after the hyperlink carries
    // no rPr - the hyperlink run composes at its direct 11.0 pt, the
    // golden's own size (we compose at 12.0 pt today, +9% width per
    // line, the pag 6/5 driver). RED.
    let sizes = line_sizes(&format!(
        r#"<w:p><w:hyperlink w:anchor="a"><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>url</w:t></w:r></w:hyperlink><w:r><w:t>.</w:t></w:r></w:p>"#,
    ));
    assert_eq!(sizes[0], 11.0, "the direct sz composes (the golden's 11.0)");
}

#[test]
fn merged_shape_composes_at_the_style_sz() {
    // The merged shape (L4-095 p3): the identical sibling keeps the
    // reservation alive for the hyperlink run (12.0 pt) while the
    // sibling itself composes at its own direct 11.0 pt (the
    // golden's dot).
    let sizes = line_sizes(&format!(
        r#"<w:p><w:hyperlink w:anchor="a"><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>url</w:t></w:r></w:hyperlink><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>.</w:t></w:r></w:p>"#,
    ));
    assert_eq!(sizes[0], 12.0, "the merged hyperlink keeps the style sz");
    assert_eq!(sizes[1], 11.0, "the merged sibling keeps its direct sz");
}
