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

//! L1 tests of the reserved "Hyperlink" character style (G3
//! campaign, laws L-HLSZ + L-HLINK-RPR, `TMP\g3\diag-wrap\verbale.md`
//! legge 5 with the `TMP\g3\wt-hlink-rpr\` errata): when a run's
//! `w:rStyle` resolves on a CHARACTER style whose `w:name` is exactly
//! "Hyperlink" and the style declares `w:sz`, the effective size is
//! the style's - the run's direct `w:sz` is IGNORED (bold/color/
//! underline direct still win normally) - **but only in the merged
//! shape**: the run sits inside a `w:hyperlink` whose boundary run
//! faces an immediately adjacent sibling with the SAME rPr. Every
//! other shape honours the direct `w:sz` (law L-HLINK-RPR, L4-099:
//! the golden renders the GDPR link at the direct 11.0 pt).
//!
//! ERRATA of the original L-HLSZ measurement: its evidence URL was
//! L4-095's merged p3 shape (the '.' sibling carries the identical
//! rPr) and its M2/P1 probes mutated BOTH runs of the pair
//! (replace-all sz edits), so "the style always wins" generalised the
//! merge quirk to every Hyperlink-styled run. The falsification
//! campaign of `TMP\g3\wt-hlink-rpr\` (predicate matrix on L4-095
//! itself + the L4-099 mutations) separated the two regimes; the
//! park census counts 126 exposed simple runs vs ONE merged run.
//!
//! The measured numbers (L4-095, the URL rows of the privacy-notice
//! family, ArialMT in both engines): style sz=24, run direct sz=22 -
//! the merged p3 URL renders 12.0 pt in LibreOffice, the simple p6
//! URL (no sibling) 11.0 pt; the style mutation 24 -> 30 moves the
//! merged URL to 15.0 pt - the style commands the merged slot. A
//! different name, a localized name or a style without `w:sz` keep
//! the direct size. Probes: M2 (direct 22 -> 44 on BOTH runs) still
//! 12.0 - the merge survives an identical edit of the pair; M4
//! (rStyle removed, direct 22) 11.0 - without rStyle the direct
//! wins; P1 (style 24 -> 30) 15.0; P2 (custom name "WrapProbe"
//! sz=28) 11.0 - not the general char-style precedence, the reserved
//! name; P7 (Hyperlink without sz, direct 26) 13.0; P8 (name
//! "Collegamento ipertestuale" sz=28) 11.0 - the exact English name
//! only.
//!
//! RED stage: runtime - `CascadeRun::finish` applies the direct
//! font_size last (`direct.font_size.or(self.font_size)`), so the
//! resolution returns 22 half-points today.

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Paragraph, RunContent};
use docx_styles::Styles;
use mantoconvert_units::HalfPoints;
use ooxml_pkg::Package;

/// docDefaults + the default paragraph style "Normal": the shared
/// prefix of the fixtures (body resolves to the theme minor font at
/// 11 pt, zero after).
fn base_styles(extra: &str) -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US"/>"#,
            r#"</w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
            r#"{}"#,
            r#"</w:styles>"#,
        ),
        common::W_NS,
        extra
    )
}

/// Parse a body fragment against the given styles and open the
/// resolver: the document and the Styles share one package.
fn resolve_with(inner: &str, styles: &str) -> (Document, Styles) {
    let bytes = styled_docx_with(&wrap_body(inner), Some(styles), Some(THEME));
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    (document, styles)
}

fn paragraph(document: &Document, index: usize) -> &Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[index] else {
        panic!("block {index} is not a paragraph");
    };
    paragraph
}

/// The resolved size of paragraph `index`'s first run.
fn resolved_size(document: &Document, styles: &Styles, index: usize) -> HalfPoints {
    let paragraph = paragraph(document, index);
    styles
        .resolve_run(paragraph, &paragraph.runs[0])
        .font_size
        .expect("the size resolves")
}

#[test]
fn hyperlink_style_size_wins_over_the_direct_sz() {
    // The merged shape of the law (L4-095 p3, re-pinned by
    // L-HLINK-RPR): the character style named exactly "Hyperlink"
    // declares sz=24 while the hyperlink run carries a direct sz=22
    // AND the run right after the hyperlink carries the SAME rPr -
    // the effective size is the style's 24 (= 12.0 pt, the
    // LibreOffice rendering of the merged p3 URL), never the direct
    // 22 (= 11.0 pt, the simple case's own). Probes M2 (direct 44 on
    // both runs) and P1 (style 30 -> 15.0 pt) show the style
    // commanding the merged slot. ERRATA: the original fixture was a
    // bare run outside any hyperlink - under L-HLINK-RPR that shape
    // resolves at the direct 22 (the nohl-pair probe), so the
    // fixture gained the hyperlink and its identical sibling.
    let extra = concat!(
        r#"<w:style w:type="character" w:styleId="Link">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:hyperlink w:anchor="a"><w:r><w:rPr><w:rStyle w:val="Link"/><w:sz w:val="22"/></w:rPr><w:t>url</w:t></w:r></w:hyperlink><w:r><w:rPr><w:rStyle w:val="Link"/><w:sz w:val="22"/></w:rPr><w:t>.</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    // The re-pin resolves the run INSIDE the hyperlink (the original
    // fixture resolved a bare top-level run).
    let paragraph = paragraph(&document, 0);
    let mut hyperlink_run = None;
    for run in &paragraph.runs {
        for content in &run.content {
            if let RunContent::Hyperlink(link) = content {
                hyperlink_run = Some(&link.runs[0]);
            }
        }
    }
    let run = styles
        .resolve_run(paragraph, hyperlink_run.expect("the hyperlink run"))
        .font_size
        .expect("the size resolves");
    assert_eq!(
        run,
        HalfPoints::new(24),
        "the merged shape's reserved sz wins over the direct sz"
    );
}

#[test]
fn other_names_and_szless_hyperlink_keep_the_direct_sz() {
    // The pin (probes P2/P7/P8): the reservation is narrow - only
    // the exact English name "Hyperlink" on a character style that
    // DECLARES sz. A localized name (P8) and any other name (P2)
    // are ordinary character styles, and a Hyperlink without sz
    // (P7) leaves the direct size alone. The direct BOLD under the
    // reserved name still wins: the law reserves the size slot
    // only.
    let extra = concat!(
        // P8: the localized name is not the reserved one.
        r#"<w:style w:type="character" w:styleId="Localized">"#,
        r#"<w:name w:val="Collegamento ipertestuale"/>"#,
        r#"<w:rPr><w:sz w:val="28"/></w:rPr></w:style>"#,
        // P2: any other name is an ordinary character style.
        r#"<w:style w:type="character" w:styleId="Custom">"#,
        r#"<w:name w:val="WrapProbe"/>"#,
        r#"<w:rPr><w:sz w:val="28"/></w:rPr></w:style>"#,
        // P7: the reserved name WITHOUT sz leaves the direct size.
        r#"<w:style w:type="character" w:styleId="Bare">"#,
        r#"<w:name w:val="Hyperlink"/></w:style>"#,
        // The reserved name itself (the bold pin's subject).
        r#"<w:style w:type="character" w:styleId="Link">"#,
        r#"<w:name w:val="Hyperlink"/>"#,
        r#"<w:rPr><w:sz w:val="24"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rStyle w:val="Localized"/><w:sz w:val="22"/></w:rPr><w:t>url</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:rStyle w:val="Custom"/><w:sz w:val="22"/></w:rPr><w:t>url</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:rStyle w:val="Bare"/><w:sz w:val="26"/></w:rPr><w:t>url</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:rStyle w:val="Link"/><w:b/><w:sz w:val="22"/></w:rPr><w:t>url</w:t></w:r></w:p>"#,
        ),
        &base_styles(extra),
    );
    assert_eq!(
        resolved_size(&document, &styles, 0),
        HalfPoints::new(22),
        "P8: the localized name keeps the direct sz"
    );
    assert_eq!(
        resolved_size(&document, &styles, 1),
        HalfPoints::new(22),
        "P2: a custom name keeps the direct sz"
    );
    assert_eq!(
        resolved_size(&document, &styles, 2),
        HalfPoints::new(26),
        "P7: a Hyperlink without sz keeps the direct sz"
    );
    // The direct bold still wins UNDER THE RESERVED NAME (the law
    // reserves the size slot only - bold/color/underline direct
    // behave normally).
    let paragraph = paragraph(&document, 3);
    let run = styles.resolve_run(paragraph, &paragraph.runs[0]);
    assert_eq!(run.bold, Some(true), "the direct bold wins normally");
}
