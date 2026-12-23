// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (batch 13, law L-HFTAB, verbale `TMP\g3\diag-c6\verbale.md` F6,
//! sonde `TMP\g3\hftab-impl\sonda3.py`): the tabs of a header/footer
//! paragraph run to the paragraph's stop vocabulary - the STYLE CHAIN
//! resolves (the Footer/Header pairs declare center+right; the
//! L-STYLETABS cascade merges the direct stops with clear), the same
//! laws of the body tab path. The center stop CENTERS its post on the
//! stop, the right stop ends the post AT the stop, and a tab past the
//! last declared stop advances the pen to the next DEFAULT-GRID
//! multiple (`defaultTabStop`, the T30e law) where the post BEGINS.
//!
//! The measured carrier: L4-081 (footer, 8 tabs, style stops
//! center 4513 + right 9026, `defaultTabStop` 720) - the golden
//! places the post at 18 x 720 = 12960 tw, i.e. center, right, then
//! six grid steps. The census (`TMP\g3\hftab-impl\census.py`, complete
//! lists): 15 G3 carriers, ZERO on the certified 128 (corpus 78 +
//! campaign 50) - the law owns the parts alone.
//!
//! The probe-face numbers: A4 with the 720 tw margins (filo 10466 tw,
//! box left 720), letters advance 110 tw at 11 pt so "bbbbbb" is
//! 660 tw wide. Style stops center 2000 + right 4000, grid 720:
//! one tab centers the post at 720 + 2000 = 2720 (start 2390), the
//! second ends it at 720 + 4000 = 4720 (start 4060), the third
//! begins at 720 + 4320 = 5040 (the first grid multiple past 4000).
//!
//! RED stage: runtime - today the parts mirror every tab as a space
//! (`mirror_tabs`), so the marker run starts at the line origin
//! plus the mirrored spaces, never at a stop.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: the Footer style declares the standard stop
/// PAIR (center + right) - the Word footer shape the carrier exposes.
fn styles(with_pair: bool) -> String {
    let stops = if with_pair {
        concat!(
            r#"<w:tabs><w:tab w:val="center" w:pos="2000"/>"#,
            r#"<w:tab w:val="right" w:pos="4000"/></w:tabs>"#
        )
    } else {
        ""
    };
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
            r#"<w:style w:type="paragraph" w:styleId="Footer">"#,
            r#"<w:name w:val="footer"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr>{}</w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS,
        stops
    )
}

/// A `w:ftr` part: `n_tabs` tab runs then the marker text.
fn footer(n_tabs: usize) -> String {
    let tabs = "<w:r><w:tab/></w:r>".repeat(n_tabs);
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">"#,
            r#"<w:p><w:pPr><w:pStyle w:val="Footer"/></w:pPr>{}"#,
            r#"<w:r>{}<w:t>bbbbbb</w:t></w:r></w:p></w:ftr>"#,
        ),
        support::W_NS,
        tabs,
        RPR,
    )
}

const SETTINGS: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:defaultTabStop w:val="720"/></w:settings>"#,
);

fn compose(tag: &str, with_pair: bool, n_tabs: usize) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&["Corpo"])
        .with_styles(&styles(with_pair))
        .with_settings(SETTINGS)
        .with_footer(&footer(n_tabs));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The x origin of the run carrying the marker text, page 1.
fn marker_x(composed: &engine::Composed) -> i32 {
    let fonts = &composed.document.fonts;
    for line in &composed.document.pages[0].lines {
        for run in &line.runs {
            let text: String = run
                .glyphs
                .iter()
                .filter_map(|glyph| fonts[run.font].to_unicode.get(&glyph.id).cloned())
                .collect();
            if text.contains("bbbbbb") {
                return run.x_tw.get();
            }
        }
    }
    panic!("no marker run on page 1");
}

#[test]
fn the_style_center_stop_centers_the_part_tab_post() {
    // Sonda u01: one tab, style stops center 2000 + right 4000 - the
    // post centers on the center stop: 720 + 2000 - 660/2 = 2390 tw.
    let composed = compose("hf-tab-center", true, 1);
    assert_eq!(
        marker_x(&composed),
        2390,
        "the post centers on the style's center stop"
    );
}

#[test]
fn the_second_tab_ends_the_post_at_the_style_right_stop() {
    // Sonda u02: two tabs - the first lands the pen on the center
    // stop, the second ends the post at the right stop:
    // 720 + 4000 - 660 = 4060 tw.
    let composed = compose("hf-tab-right", true, 2);
    assert_eq!(
        marker_x(&composed),
        4060,
        "the post ends at the style's right stop"
    );
}

#[test]
fn a_tab_past_the_last_stop_advances_to_the_default_grid() {
    // Sonda u03/u04 (and the L4-081 golden, 18 x 720): past the last
    // declared stop each tab advances to the next default-grid
    // multiple - the post BEGINS at 720 + 4320 = 5040 tw.
    let composed = compose("hf-tab-grid", true, 3);
    assert_eq!(
        marker_x(&composed),
        5040,
        "the third tab lands on the 720 grid"
    );
}

#[test]
fn a_part_tab_without_stops_reads_the_default_grid() {
    // Sonda u05/u06: no stop at all (the style declares no pair) -
    // the T30e law serves the tab from the default grid:
    // the post begins at 720 + 720 = 1440 tw.
    let composed = compose("hf-tab-nostops", false, 1);
    assert_eq!(
        marker_x(&composed),
        1440,
        "the stop-less tab reads the default grid"
    );
}

#[test]
fn a_right_aligned_part_tab_line_shifts_the_whole_line() {
    // Sonda4 v01/v04/v06 (the L4-076 regression): a `w:jc="right"`
    // part paragraph shifts the WHOLE tab line - the anchored posts
    // included. The grid lands the post at 1440 (two tabs past the
    // 440 tw pre), the line extent is 2100 tw and the right shift is
    // 10466 - 2100 = 8366: the marker run sits at
    // 720 + 1440 + 8366 = 10526 tw, its right edge at the filo.
    let dir = TempDir::new("hf-tab-jcright");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let footer = format!(
        concat!(
            r#"<?xml version="1.0"?><w:ftr xmlns:w="{}">"#,
            r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr>"#,
            r#"<w:r>{}<w:t>aaaa</w:t></w:r>"#,
            r#"<w:r>{}<w:tab/></w:r><w:r>{}<w:tab/></w:r>"#,
            r#"<w:r>{}<w:t>bbbbbb</w:t></w:r></w:p></w:ftr>"#,
        ),
        support::W_NS,
        RPR,
        RPR,
        RPR,
        RPR,
    );
    let spec = DocxSpec::a4(&["Corpo"])
        .with_styles(&styles(false))
        .with_settings(SETTINGS)
        .with_footer(&footer);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        marker_x(&composed),
        10526,
        "the right-aligned tab line shifts its anchored post to the filo"
    );
}
