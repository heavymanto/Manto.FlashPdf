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
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the `w:numStyleLink` resolution (G3 lotto 16, law
//! L-NUMSTYLELINK, `TMP\g3\numstylelink\VERBALE-PASSO0.md`).
//!
//! An abstractNum carrying `w:numStyleLink` defines no levels of its
//! own: the levels, the geometry and the counter identity come from
//! the abstractNum reached through the numbering style's OWN numPr
//! (`numStyleLink S` -> style S -> numId -> num -> abstractNum - the
//! `w:styleLink` of the target is decorative, probe nsl2). The
//! numbering counters key on the RESOLVED abstract: every numId
//! whose resolution lands on the same target shares one sequence
//! (probes nsl1/nsl6), the numId's own `w:startOverride` resets that
//! shared counter (the real L4-088: numId 21 restarts at 1 and the
//! style-driven numId 8 continues at 2) and an integral
//! `w:lvlOverride` replaces the level of the RESOLVED series (probe
//! nsl7: 'OVA / 2. / OVC' on one shared counter). The numbering
//! style contributes ONLY the numId reference - neither its pPr nor
//! its rPr reach the linked paragraphs (probe nsl4).
//!
//! One hop only: a link whose target abstract itself carries a
//! `w:numStyleLink` resolves to nothing (probe nsl8 - LibreOffice
//! falls back to its built-in default list there, our honest
//! divergence, a declared lacuna), and so does a dangling style
//! reference (probe nsl5).

mod common;

use common::{THEME, numbered_docx_with};
use docx_styles::{NumberingFormat, Styles};
use ooxml_pkg::Package;

/// The probe shape (the L4-088 skeleton, minimized): `LS` is a
/// numbering style whose own numPr points at num 1 (abstract 10, the
/// levels owner); abstract 12 links to it; `LS2` chains one hop too
/// far (its num 5 points at abstract 16, itself linked); abstract 20
/// links to `LS2`; abstract 14 links to a missing style.
const STYLES: &str = concat!(
    r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
    r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US"/>"#,
    r#"</w:rPr></w:rPrDefault>"#,
    r#"<w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
    r#"</w:docDefaults>"#,
    r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
    // The numbering style: its OWN numPr (numId 1) is the link
    // target. The decorative pPr/rPr of nsl4 stay out of the assert
    // surface here - they never flow, the law keeps them inert.
    r#"<w:style w:type="numbering" w:customStyle="1" w:styleId="LS">"#,
    r#"<w:name w:val="LS"/>"#,
    r#"<w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style>"#,
    // The second-hop style: its num 5 points at a LINKED abstract.
    r#"<w:style w:type="numbering" w:customStyle="1" w:styleId="LS2">"#,
    r#"<w:name w:val="LS2"/>"#,
    r#"<w:pPr><w:numPr><w:numId w:val="5"/></w:numPr></w:pPr></w:style>"#,
    r#"</w:styles>"#,
);

const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    // The levels owner: styleLink is decorative (probe nsl2).
    r#"<w:abstractNum w:abstractNumId="10">"#,
    r#"<w:styleLink w:val="LS"/>"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%1."/>"#,
    r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
    r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
    r#"<w:lvlText w:val="(%2)"/>"#,
    r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    // The linked abstract (the L4-088 shape): no levels.
    r#"<w:abstractNum w:abstractNumId="12">"#,
    r#"<w:numStyleLink w:val="LS"/></w:abstractNum>"#,
    // Dangling link.
    r#"<w:abstractNum w:abstractNumId="14">"#,
    r#"<w:numStyleLink w:val="Missing"/></w:abstractNum>"#,
    // The chain middle: linked itself, target of LS2's num 5.
    r#"<w:abstractNum w:abstractNumId="16">"#,
    r#"<w:numStyleLink w:val="LS"/></w:abstractNum>"#,
    // The chain head: its link resolves to a linked abstract.
    r#"<w:abstractNum w:abstractNumId="20">"#,
    r#"<w:numStyleLink w:val="LS2"/></w:abstractNum>"#,
    // num 1: direct to the levels owner (the counter-sharing probe).
    r#"<w:num w:numId="1"><w:abstractNumId w:val="10"/></w:num>"#,
    // num 2: linked, with a startOverride (the L4-088 restart shape).
    r#"<w:num w:numId="2"><w:abstractNumId w:val="12"/>"#,
    r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/></w:lvlOverride></w:num>"#,
    // num 3: linked, with an integral level override.
    r#"<w:num w:numId="3"><w:abstractNumId w:val="12"/>"#,
    r#"<w:lvlOverride w:ilvl="0"><w:lvl w:ilvl="0">"#,
    r#"<w:start w:val="1"/><w:numFmt w:val="upperLetter"/>"#,
    r#"<w:lvlText w:val="OV%1"/>"#,
    r#"<w:pPr><w:ind w:left="1800" w:hanging="900"/></w:pPr>"#,
    r#"</w:lvl></w:lvlOverride></w:num>"#,
    // num 4: dangling link.
    r#"<w:num w:numId="4"><w:abstractNumId w:val="14"/></w:num>"#,
    // num 5: the chain middle.
    r#"<w:num w:numId="5"><w:abstractNumId w:val="16"/></w:num>"#,
    // num 6: the chain head.
    r#"<w:num w:numId="6"><w:abstractNumId w:val="20"/></w:num>"#,
    r#"</w:numbering>"#,
);

/// One paragraph, no numbering: the fixture only exercises the index.
fn styles_of_numbering() -> Styles {
    let document = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:body><w:p><w:r><w:t>x</w:t></w:r></w:p>"#,
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr>"#,
        r#"</w:body></w:document>"#,
    );
    let bytes = numbered_docx_with(document, Some(STYLES), Some(THEME), Some(NUMBERING));
    let package = Package::from_bytes(&bytes).expect("package opens");
    Styles::from_package(&package).expect("styles open")
}

#[test]
fn linked_abstract_inherits_the_target_levels() {
    // The measured law (probe nsl1, the real L4-088): a numId whose
    // abstract carries a resolvable `w:numStyleLink` renders the
    // TARGET's levels - text, format and geometry alike.
    let styles = styles_of_numbering();
    let instance = styles.numbering_instance(2).expect("numId 2 defined");
    let level = instance.levels.get(&0).expect("level 0 resolved");
    assert_eq!(level.lvl_text, "%1.");
    assert_eq!(level.num_fmt, NumberingFormat::Decimal);
    assert_eq!(level.left_tw.get(), 720);
    assert_eq!(level.hanging_tw.get(), 360);
    let level1 = instance.levels.get(&1).expect("level 1 resolved");
    assert_eq!(level1.lvl_text, "(%2)");
    assert_eq!(level1.num_fmt, NumberingFormat::Other("lowerLetter".into()));
    assert_eq!(level1.left_tw.get(), 1440);
    assert_eq!(level1.hanging_tw.get(), 720);
}

#[test]
fn linked_instance_counters_key_on_the_resolved_abstract() {
    // L-SHAREDCOUNTER on the resolved abstract (probes nsl1/nsl6, the
    // real L4-088): the linked numId 2 and the direct numId 1 share
    // one counter - and two linked abstracts resolving to the same
    // target would too. The original (level-less) abstract is NOT the
    // counter identity.
    let styles = styles_of_numbering();
    assert_eq!(
        styles.numbering_instance(2).expect("numId 2").abstract_id,
        10
    );
    assert_eq!(
        styles.numbering_instance(1).expect("numId 1").abstract_id,
        10
    );
}

#[test]
fn lvl_override_composes_with_the_resolved_levels() {
    // Probe nsl7: an integral `w:lvlOverride` of the linked numId
    // replaces the level of the RESOLVED series - the other levels
    // still come from the target.
    let styles = styles_of_numbering();
    let instance = styles.numbering_instance(3).expect("numId 3 defined");
    let level = instance.levels.get(&0).expect("level 0 overridden");
    assert_eq!(level.lvl_text, "OV%1");
    assert_eq!(level.num_fmt, NumberingFormat::Other("upperLetter".into()));
    assert_eq!(level.left_tw.get(), 1800);
    assert_eq!(level.hanging_tw.get(), 900);
    let level1 = instance.levels.get(&1).expect("level 1 from the target");
    assert_eq!(level1.lvl_text, "(%2)");
}

#[test]
fn dangling_numstyle_link_keeps_no_levels() {
    // Probe nsl5: a link to a style the part does not define resolves
    // to nothing - no levels, the honest no-marker outcome
    // (LibreOffice renders its built-in default list here: declared
    // lacuna of the law, sized by the census).
    let styles = styles_of_numbering();
    let instance = styles.numbering_instance(4).expect("numId 4 defined");
    assert!(instance.levels.is_empty());
    assert_eq!(instance.abstract_id, 14);
}

#[test]
fn chained_numstyle_link_resolves_to_nothing() {
    // Probe nsl8: one hop only - when the abstract reached through
    // the style itself carries a `w:numStyleLink`, the chain stops
    // and no levels resolve (LibreOffice falls back to its built-in
    // default list: the same declared lacuna).
    let styles = styles_of_numbering();
    let instance = styles.numbering_instance(6).expect("numId 6 defined");
    assert!(instance.levels.is_empty());
    assert_eq!(instance.abstract_id, 20);
}

#[test]
fn start_overrides_survive_the_link_resolution() {
    // The real L4-088 restart shape: the numId's own startOverride
    // table travels unchanged through the resolution - the engine
    // resets the shared counter at this numId's first use of the
    // level (numId 21 restarts the body at 1, numId 22 the headings).
    let styles = styles_of_numbering();
    let instance = styles.numbering_instance(2).expect("numId 2 defined");
    assert_eq!(instance.start_overrides.get(&0), Some(&5));
}
