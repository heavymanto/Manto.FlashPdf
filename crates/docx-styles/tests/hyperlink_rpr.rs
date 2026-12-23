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

//! L1 tests of the hyperlink run size precedence (G3 campaign, law
//! L-HLINK-RPR, `TMP\g3\diag-c9\verbale.md` legge 1.1 + the passo-0
//! falsifications of `TMP\g3\wt-hlink-rpr\`): the direct `w:sz` of a
//! run inside a `w:hyperlink` WINS over the size declared by the
//! character style named "Hyperlink" - the normal Word precedence
//! LibreOffice honours on every simple shape (L4-099: the golden
//! renders the GDPR link at 11.0 pt, sz=22 direct over the style's
//! 24; removing the direct sz converges LO to the style's 12.0 pt,
//! the diag-c9 mutA). The L-HLSZ inversion (style wins) survives
//! only in LibreOffice's MERGED shape: the hyperlink run's rPr is
//! IDENTICAL to the rPr of the run immediately adjacent to the
//! hyperlink (before or after it, same paragraph) - measured on
//! L4-095, where the p3 URL (identical '.' sibling) renders at the
//! style's 12.0 pt while the p6 URL (no sibling) renders at the
//! direct 11.0 pt; the style's size mutation (24 -> 30) moves the
//! merged URL to 15.0 pt, proving the style commands that slot.
//! The adjacent sibling itself keeps its OWN direct size (the '.'
//! of the golden renders at 11.0 pt), and two adjacent identical
//! runs with NO hyperlink keep the direct size too (the nohl-pair
//! probe).
//!
//! ERRATA of the L-HLSZ measurement (`TMP\g3\diag-wrap\verbale.md`
//! legge 5): its evidence URL was the merged p3 shape of L4-095 and
//! its M2/P1 probes mutated BOTH runs of the pair (replace-all),
//! so the "style always wins" reading generalised the merge quirk
//! to every Hyperlink-styled run. The park census
//! (`TMP\g3\wt-hlink-rpr\census.txt`): 126 exposed simple runs vs
//! ONE merged run (six documents, all G3; the certified corpora
//! carry zero divergent-size exposure).
//!
//! RED stage: runtime - `resolve_run` reserves the size slot for
//! every run whose rStyle resolves on a "Hyperlink"-named style
//! that declares `w:sz` (L-HLSZ), so the simple, sibling and
//! no-hyperlink cases below resolve at 24 today.

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Paragraph, Run, RunContent};
use docx_styles::Styles;
use mantoconvert_units::HalfPoints;
use ooxml_pkg::Package;

/// docDefaults + Normal + the reserved character style: "Hyperlink"
/// (name) on styleId "Link", declaring sz=24 - the shared prefix of
/// every fixture (the privacy-notice family shape).
fn base_styles() -> String {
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
            r#"<w:style w:type="character" w:styleId="Link">"#,
            r#"<w:name w:val="Hyperlink"/>"#,
            r#"<w:rPr><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS
    )
}

/// The hyperlink run's rPr of every fixture: the L4-099 GDPR shape.
const LINK_RPR: &str = r#"<w:rStyle w:val="Link"/><w:sz w:val="22"/>"#;

/// Parse one body fragment against the shared styles and open the
/// resolver: the document and the Styles share one package.
fn resolve_with(inner: &str) -> (Document, Styles) {
    let bytes = styled_docx_with(&wrap_body(inner), Some(&base_styles()), Some(THEME));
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

/// The first run inside the first hyperlink of paragraph `index`.
// (gate fix: elide the lifetimes - the rust-1.99 clippy
// needless_lifetimes fires on the lotto's c8cd95a form, a
// pre-existing lint on the integration HEAD, not this law's diff.)
fn hyperlink_run(document: &Document, index: usize) -> &Run {
    let paragraph = paragraph(document, index);
    for run in &paragraph.runs {
        for content in &run.content {
            if let RunContent::Hyperlink(link) = content {
                return &link.runs[0];
            }
        }
    }
    panic!("no hyperlink run in paragraph {index}");
}

/// The resolved size of one paragraph's first hyperlink run.
fn hyperlink_size(document: &Document, styles: &Styles, index: usize) -> HalfPoints {
    let paragraph = paragraph(document, index);
    let run = hyperlink_run(document, index);
    styles
        .resolve_run(paragraph, run)
        .font_size
        .expect("the size resolves")
}

/// The resolved size of one paragraph's top-level run `run_index`.
fn run_size(document: &Document, styles: &Styles, index: usize, run_index: usize) -> HalfPoints {
    let paragraph = paragraph(document, index);
    styles
        .resolve_run(paragraph, &paragraph.runs[run_index])
        .font_size
        .expect("the size resolves")
}

#[test]
fn simple_case_direct_sz_wins() {
    // THE LAW (L4-099, the GDPR paragraph shape): the run before and
    // the run after the hyperlink carry a different rPr - the direct
    // sz=22 of the hyperlink run wins over the reserved style's 24
    // (the golden renders 'UK' at 11.0 pt). RED: L-HLSZ reserves the
    // slot unconditionally, so this resolves at 24 today.
    let (document, styles) = resolve_with(&format!(
        r#"<w:p><w:r><w:t xml:space="preserve">the </w:t></w:r><w:hyperlink w:anchor="a"><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>UK GDPR</w:t></w:r></w:hyperlink><w:r><w:t>,</w:t></w:r></w:p>"#,
    ));
    assert_eq!(
        hyperlink_size(&document, &styles, 0),
        HalfPoints::new(22),
        "the simple case honours the direct sz (L4-099 golden: 11.0 pt)"
    );
}

#[test]
fn merge_case_next_sibling_identical() {
    // The merged shape (L4-095 p3): the run right after the hyperlink
    // carries the SAME rPr - LibreOffice drops the direct sz and the
    // reserved style's size wins (the golden renders 12.0 pt; the
    // style mutation 24 -> 30 moves it to 15.0 pt).
    let (document, styles) = resolve_with(&format!(
        r#"<w:p><w:hyperlink w:anchor="a"><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>url</w:t></w:r></w:hyperlink><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>.</w:t></w:r></w:p>"#,
    ));
    assert_eq!(
        hyperlink_size(&document, &styles, 0),
        HalfPoints::new(24),
        "the merged shape keeps the reserved style size (L4-095 p3)"
    );
}

#[test]
fn merge_case_prev_sibling_identical() {
    // The merged shape from the other side (the pre-ident probe): the
    // run right before the hyperlink carries the same rPr - the
    // reservation applies as well.
    let (document, styles) = resolve_with(&format!(
        r#"<w:p><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t xml:space="preserve">see </w:t></w:r><w:hyperlink w:anchor="a"><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>url</w:t></w:r></w:hyperlink></w:p>"#,
    ));
    assert_eq!(
        hyperlink_size(&document, &styles, 0),
        HalfPoints::new(24),
        "an identical preceding run triggers the merge too"
    );
}

#[test]
fn merge_requires_identical_sibling_props() {
    // The boundary (the t-norfonts probe): a sibling run whose rPr
    // differs - no sz here - does NOT merge; the direct sz wins.
    let (document, styles) = resolve_with(&format!(
        r#"<w:p><w:hyperlink w:anchor="a"><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>url</w:t></w:r></w:hyperlink><w:r><w:rPr><w:rStyle w:val="Link"/></w:rPr><w:t>.</w:t></w:r></w:p>"#,
    ));
    assert_eq!(
        hyperlink_size(&document, &styles, 0),
        HalfPoints::new(22),
        "a sibling without the matching sz does not merge"
    );
}

#[test]
fn adjacent_sibling_keeps_its_direct_sz() {
    // The sibling side of the merged shape (the golden's '.' at
    // 11.0 pt): only the run INSIDE the hyperlink takes the reserved
    // size - the adjacent identical run keeps its own direct sz.
    let (document, styles) = resolve_with(&format!(
        r#"<w:p><w:hyperlink w:anchor="a"><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>url</w:t></w:r></w:hyperlink><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>.</w:t></w:r></w:p>"#,
    ));
    assert_eq!(
        run_size(&document, &styles, 0, 1),
        HalfPoints::new(22),
        "the merged sibling keeps its own direct sz (the golden's dot)"
    );
}

#[test]
fn plain_run_pair_without_hyperlink_keeps_the_direct_sz() {
    // The perimeter (the nohl-pair probe): two adjacent identical
    // Hyperlink-styled runs with NO hyperlink around them - the
    // direct sz wins; the reservation needs the hyperlink.
    let (document, styles) = resolve_with(&format!(
        r#"<w:p><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>a</w:t></w:r><w:r><w:rPr>{LINK_RPR}</w:rPr><w:t>b</w:t></w:r></w:p>"#,
    ));
    assert_eq!(
        run_size(&document, &styles, 0, 1),
        HalfPoints::new(22),
        "no hyperlink, no reservation (the nohl-pair probe)"
    );
    assert_eq!(
        run_size(&document, &styles, 0, 0),
        HalfPoints::new(22),
        "the first of the pair keeps its direct sz too"
    );
}
