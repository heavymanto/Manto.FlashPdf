// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 tests of the footer anchor under inherited spacing (DOCX-NEW
//! campaign, causa 15 HF-FOOTER-AFTER): the T20a law L4 pinned the
//! last footer line's ink at `page height - w:footer` and IGNORED the
//! paragraph's `after` and `line` - true on the certified corpus,
//! whose Footer styles all carry `after=0 line=240` (census
//! `census_c15_footers.py`), but wrong by 11.85 pt on the real
//! templates whose Footer style inherits `after=200 line=276` from
//! Normal (goldens L3-26/L3-28, the two B documents blocked from A by
//! dy_p95 11.85 - header and body rows match to the tenth).
//!
//! The measured law (`probe_c15_param.py`, eight geometries, LO on
//! this bench, fit exact on every case): LibreOffice anchors the last
//! footer line's BOX BOTTOM at `page height - w:footer - after`, the
//! auto-line extra sitting BELOW the baseline (the same side our own
//! `line_advance_tw` puts it) - so the baseline reads
//! `anchor - after - descent - rule_extra` with
//! `rule_extra = trunc((line - 240) / 240 * standard)` (the standard
//! line of the style, 253 tw at 11 pt: L-PARTEXTRA, R-33) for auto lines
//! at or above single.
//!
//! Fixture arithmetic: probe face at 11 pt (ascent 176 tw, descent
//! 44 tw, single 220 tw), A4 16838, `w:footer` 360 -> anchor 16478.
//! The T20a pin (after 0, line 240) stays: 16478 - 44 = 16434.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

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

/// A footer part with ONE paragraph carrying the given spacing.
fn footer(after: i32, line: i32) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">"#,
            r#"<w:p><w:pPr><w:spacing w:after="{}" w:line="{}""#,
            r#" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:t>ftr</w:t></w:r></w:p></w:ftr>"#,
        ),
        support::W_NS,
        after,
        line,
    )
}

/// A4, `w:footer` 360, the footer part referenced as the default.
fn spec(footer_xml: &str) -> DocxSpec {
    DocxSpec::a4(&[r#"<w:p><w:r><w:t>body</w:t></w:r></w:p>"#])
        .with_styles(&styles())
        .with_footer(footer_xml)
        .with_sectpr(concat!(
            r#"<w:sectPr><w:footerReference w:type="default" r:id="rIdF1"/>"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ))
}

fn footer_baselines(dir: &TempDir, footer_xml: &str) -> Vec<i32> {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec(footer_xml)));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn after_zero_line_240_keeps_the_t20a_anchor() {
    // The corpus pin: the certified Footer styles carry
    // `after=0 line=240`, and the T20a law L4 holds there -
    // 16478 - 44 = 16434. This must NOT move (the certified bytes).
    let dir = TempDir::new("ftr-pin");
    let baselines = footer_baselines(&dir, &footer(0, 240));
    assert!(
        baselines.contains(&16434),
        "the T20a anchor must hold at after=0 line=240: {baselines:?}"
    );
}

#[test]
fn after_lifts_the_footer_by_the_full_after() {
    // Law L-FOOTER-AFTER: the trailing after of the last footer
    // paragraph lifts the anchor - 16478 - 44 - 400 = 16034 (today
    // the footer ignores the after and stays at 16434).
    let dir = TempDir::new("ftr-after");
    let baselines = footer_baselines(&dir, &footer(400, 240));
    assert!(
        baselines.contains(&16034),
        "the after must lift the footer: {baselines:?}"
    );
}

#[test]
fn auto_line_extra_lifts_the_footer_below_the_baseline() {
    // The auto-line extra sits BELOW the baseline (the same side
    // `line_advance_tw` puts it): line 276 adds
    // trunc(36 / 240 * 253) = 37 - 16478 - 44 - 37 = 16397 (today
    // the footer ignores the line and stays at 16434).
    let dir = TempDir::new("ftr-line");
    let baselines = footer_baselines(&dir, &footer(0, 276));
    assert!(
        baselines.contains(&16397),
        "the line extra must lift the footer: {baselines:?}"
    );
}

#[test]
fn after_and_line_lift_together() {
    // The L3-26 shape (Normal inherits after=200 line=276 into the
    // Footer style): 16478 - 44 - 200 - 37 = 16197 - the 11.85 pt
    // the golden master measures (today 16434).
    let dir = TempDir::new("ftr-both");
    let baselines = footer_baselines(&dir, &footer(200, 276));
    assert!(
        baselines.contains(&16197),
        "after + line must lift the footer together: {baselines:?}"
    );
}

#[test]
fn the_leading_before_keeps_the_body_above_the_footer() {
    // Law L-FOOTER-BEFORE (probes I15-*, LO 26.2.6.3): the FIRST
    // footer paragraph's `before` belongs to the footer's extent as
    // the header's does - the body stops above it. The footer text
    // itself does not move. Before 2000 raises the footer top to
    // 16478 - 220 - 2000 = 14258, 1860 tw above the bare 16118.
    let last_body_line = |before: i32| {
        let dir = TempDir::new("ftr-before");
        dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
        let footer = footer(0, 240).replace(
            "<w:spacing ",
            &format!(r#"<w:spacing w:before="{before}" "#),
        );
        let mut spec = spec(&footer);
        spec.extra_body = r#"<w:p><w:r><w:t>body</w:t></w:r></w:p>"#.repeat(80);
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        let composed = engine.compose(&docx).expect("the fixture composes");
        let baselines: Vec<i32> = composed.document.pages[0]
            .lines
            .iter()
            .map(|line| line.baseline_tw.get())
            .collect();
        assert!(baselines.contains(&16434), "the footer stays: {before}");
        let body = baselines.into_iter().filter(|&baseline| baseline != 16434);
        body.max().expect("the body has lines") + 44
    };
    let bare = last_body_line(0);
    assert!((16118 - 220..=16118).contains(&bare), "{bare}");
    let spaced = last_body_line(2000);
    assert!((14258 - 220..=14258).contains(&spaced), "{spaced}");
}
