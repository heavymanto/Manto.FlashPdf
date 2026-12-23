// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the I-02 amendment ratified 22 Nov 2026 (T27 passo 0,
//! Q3): an OMML math zone (`m:oMath`, the `m:oMathPara` wrapper
//! transparent per R-16 L9) becomes model vocabulary - the typed tree
//! of the minimum perimeter (Q1): text runs `m:r`/`m:t`, fraction
//! `m:f`, superscript `m:sSup`, subscript `m:sSub`. The rendering
//! laws live in R-16 and land in T27b/T27c; here only the parse.
//!
//! The two evidence shapes (census `testbench\reports\
//! omml-census.txt`, `TMP\t27\passo0-pre\censimento-sci10-omath.txt`):
//! the corpus sci-10 form - naked `m:oMath` children of the host
//! paragraph, numeric character references in the text - and the
//! laundered campaign form - the same formulas re-normalized by Word
//! with an `m:oMathPara` wrapper, `m:ctrlPr` property containers and
//! `w:rPr/w:rFonts` inside the `m:r`. The parser must digest both.
//!
//! Honest reasons (amendment, pattern T21a): the parser is silent on
//! math - the out-of-perimeter constructs inside a zone (`m:rad`,
//! `m:d`, ...) are recorded on the zone for the engine walk, which
//! owns the `Feature::Math` reasons at the host paragraph. The math
//! text flows in the R-13 channel since T27c (Q5): every `m:t` of
//! the zone in document order.

mod common;

use common::docx_bytes;
use docx_model::parse;
use docx_model::{Block, Document, Feature, MathNode, MathZone, Paragraph, RunContent};
use ooxml_pkg::Package;

/// The OMML namespace, as Word writes it.
const M_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// Wrap a `w:body` fragment into a document that also declares the
/// math namespace.
fn wrap_math(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{}" xmlns:r="{}" xmlns:m="{}"><w:body>{inner}</w:body></w:document>"#,
        common::W_NS,
        common::R_NS,
        M_NS
    )
}

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_math(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The math zones of one paragraph, in document order (the runs'
/// content, the hyperlink flattening of decision 10).
fn paragraph_zones(paragraph: &Paragraph) -> Vec<&MathZone> {
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Math(zone) => Some(zone),
            _ => None,
        })
        .collect()
}

/// Every math zone of the document's body paragraphs, in document
/// order.
fn body_zones(document: &Document) -> Vec<&MathZone> {
    let mut zones = Vec::new();
    for section in &document.sections {
        for block in &section.body {
            if let Block::Paragraph(paragraph) = block {
                zones.extend(paragraph_zones(paragraph));
            }
        }
    }
    zones
}

/// How many times one element was benignly skipped and counted.
fn skipped_count(document: &Document, element: &str) -> usize {
    document
        .skipped_elements()
        .iter()
        .find(|skipped| skipped.element == element)
        .map(|skipped| skipped.count)
        .unwrap_or(0)
}

/// The sci-10 corpus form of formula 1 (the naked `m:oMath` of
/// `censimento-sci10-omath.txt`: `x=` then the fraction, the text
/// with numeric character references exactly as Word writes it).
const FORMULA_FRACTION: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:r><m:t>x=</m:t></m:r>"#,
    r#"<m:f>"#,
    r#"<m:num><m:r><m:t>-b&#177;&#8730;&#916;</m:t></m:r></m:num>"#,
    r#"<m:den><m:r><m:t>2a</m:t></m:r></m:den>"#,
    r#"</m:f>"#,
    r#"</m:oMath>"#,
);

/// The sci-10 corpus form of formula 2 (`E=m` then the superscript).
const FORMULA_SUP: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:r><m:t>E=m</m:t></m:r>"#,
    r#"<m:sSup>"#,
    r#"<m:e><m:r><m:t>c</m:t></m:r></m:e>"#,
    r#"<m:sup><m:r><m:t>2</m:t></m:r></m:sup>"#,
    r#"</m:sSup>"#,
    r#"</m:oMath>"#,
);

/// The expected tree of [`FORMULA_FRACTION`]: `x=` then the fraction
/// with its two text runs. The numeric references resolve to the
/// literal characters (R-13 par. 3).
fn fraction_tree() -> MathZone {
    MathZone {
        nodes: vec![
            MathNode::TextRun("x=".to_owned()),
            MathNode::Fraction {
                num: vec![MathNode::TextRun("-b\u{b1}\u{221a}\u{394}".to_owned())],
                den: vec![MathNode::TextRun("2a".to_owned())],
            },
        ],
        unsupported: Vec::new(),
        display_jc: None,
    }
}

#[test]
fn fraction_zone_parses_into_the_typed_tree() {
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:t xml:space="preserve">Formula: </w:t></w:r>{FORMULA_FRACTION}</w:p>"#
    ));
    assert_eq!(body_zones(&document).len(), 1, "one zone in the paragraph");
    assert_eq!(body_zones(&document)[0], &fraction_tree());
}

#[test]
fn superscript_zone_parses_into_the_typed_tree() {
    let document = parse_body(&format!(r#"<w:p>{FORMULA_SUP}</w:p>"#));
    let expected = MathZone {
        nodes: vec![
            MathNode::TextRun("E=m".to_owned()),
            MathNode::Sup {
                base: vec![MathNode::TextRun("c".to_owned())],
                sup: vec![MathNode::TextRun("2".to_owned())],
            },
        ],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn subscript_zone_parses_into_the_typed_tree() {
    // `m:sSub` is perimeter (Q1) even though the corpus never
    // carries it: the probe F05 shape.
    let document = parse_body(
        r#"<w:p><m:oMath><m:sSub><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sub><m:r><m:t>n</m:t></m:r></m:sub></m:sSub></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Sub {
            base: vec![MathNode::TextRun("x".to_owned())],
            sub: vec![MathNode::TextRun("n".to_owned())],
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn subsup_zone_parses_into_the_typed_tree() {
    // T29 (papers of 26-27 Nov): `m:sSubSup` is perimeter - the
    // census counts 233 instances on the scientific papers and the
    // measured law is the Sup/Sub pair on one base (probe
    // `TMP\t29-omml\passo0\laws-v2.txt`: both scripts 0.60x, the
    // sub below and the sup above the base's ink end).
    let document = parse_body(
        r#"<w:p><m:oMath><m:r><m:t>XX</m:t></m:r><m:sSubSup><m:e><m:r><m:t>X</m:t></m:r></m:e><m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSubSup></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![
            MathNode::TextRun("XX".to_owned()),
            MathNode::SubSup {
                base: vec![MathNode::TextRun("X".to_owned())],
                sub: vec![MathNode::TextRun("i".to_owned())],
                sup: vec![MathNode::TextRun("2".to_owned())],
            },
        ],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn delimiter_zone_parses_into_the_typed_tree() {
    // T29 (m:d, 226 instances on the papers): the default
    // delimiters are the ASCII parentheses; `m:dPr` carries
    // `begChr`/`endChr` overrides (an empty value suppresses the
    // side, ECMA-376).
    let document = parse_body(
        r#"<w:p><m:oMath><m:r><m:t>ab</m:t></m:r><m:d><m:e><m:r><m:t>cd</m:t></m:r></m:e></m:d></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![
            MathNode::TextRun("ab".to_owned()),
            MathNode::Delim {
                elems: vec![vec![MathNode::TextRun("cd".to_owned())]],
                beg: "(".to_owned(),
                end: ")".to_owned(),
                sep: "|".to_owned(),
            },
        ],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn delimiter_zone_honors_the_begchr_endchr_overrides() {
    let document = parse_body(
        r#"<w:p><m:oMath><m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val=""/></m:dPr><m:e><m:r><m:t>cd</m:t></m:r></m:e></m:d></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Delim {
            elems: vec![vec![MathNode::TextRun("cd".to_owned())]],
            beg: "[".to_owned(),
            end: String::new(),
            sep: "|".to_owned(),
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn multi_e_delimiter_collects_every_element_in_order() {
    // L-DMULTIE (G3 math laws, verbale `TMP\g3\diag-math\verbale.md`
    // legge 2): an `m:d` with N `m:e` siblings - the pandoc
    // conditional-probability shapes ("Pr(0|0, s)", 39 zones on
    // L6-239) - keeps EVERY element in document order. The parser of
    // the old perimeter kept only the LAST one ("(0, s)" for a
    // "(0|0, s)" golden).
    let document = parse_body(
        r#"<w:p><m:oMath><m:d><m:e><m:r><m:t>0</m:t></m:r></m:e><m:e><m:r><m:t>0, s</m:t></m:r></m:e></m:d></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Delim {
            elems: vec![
                vec![MathNode::TextRun("0".to_owned())],
                vec![MathNode::TextRun("0, s".to_owned())],
            ],
            beg: "(".to_owned(),
            end: ")".to_owned(),
            sep: "|".to_owned(),
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn delim_sepchr_is_honored_and_suppressible() {
    // L-DMULTIE: the explicit `m:sepChr` overrides the pipe default
    // (the p2-multie probe renders "(a,b)"); an empty value
    // suppresses the separator (ECMA-376, the begChr/endChr law).
    let document = parse_body(
        r#"<w:p><m:oMath><m:d><m:dPr><m:sepChr m:val=","/></m:dPr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:d></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Delim {
            elems: vec![
                vec![MathNode::TextRun("a".to_owned())],
                vec![MathNode::TextRun("b".to_owned())],
            ],
            beg: "(".to_owned(),
            end: ")".to_owned(),
            sep: ",".to_owned(),
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);

    let suppressed = parse_body(
        r#"<w:p><m:oMath><m:d><m:dPr><m:sepChr m:val=""/></m:dPr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:d></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Delim {
            elems: vec![
                vec![MathNode::TextRun("a".to_owned())],
                vec![MathNode::TextRun("b".to_owned())],
            ],
            beg: "(".to_owned(),
            end: ")".to_owned(),
            sep: String::new(),
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&suppressed).len(), 1);
    assert_eq!(body_zones(&suppressed)[0], &expected);
}

#[test]
fn double_struck_run_parses_into_the_typed_tree() {
    // L-SCR-DOUBLESTRUCK (G3 math laws, verbale
    // `TMP\g3\diag-math\verbale.md` legge 4): the run's `m:rPr`
    // declares `m:scr m:val="double-struck"` - the ONE script LibreOffice
    // maps at the character level ('Z' -> U+2124, the p3-scr probe:
    // 15 combinations render the base letter, only ℤ maps). The
    // literal text stays verbatim; the engine owns the mapping.
    let document = parse_body(
        r#"<w:p><m:oMath><m:r><m:rPr><m:scr m:val="double-struck"/><m:sty m:val="p"/></m:rPr><m:t>Z</m:t></m:r></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::DoubleStruckRun("Z".to_owned())],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn the_other_scripts_parse_as_plain_runs() {
    // The measured inertia: script, fraktur, sans-serif and
    // monospace never map (the base letter in both engines) - the
    // plain TextRun, the already-ours behavior.
    for scr in ["script", "fraktur", "sans-serif", "monospace"] {
        let document = parse_body(&format!(
            r#"<w:p><m:oMath><m:r><m:rPr><m:scr m:val="{}"/></m:rPr><m:t>Z</m:t></m:r></m:oMath></w:p>"#,
            scr
        ));
        let expected = MathZone {
            nodes: vec![MathNode::TextRun("Z".to_owned())],
            unsupported: Vec::new(),
            display_jc: None,
        };
        assert_eq!(body_zones(&document).len(), 1);
        assert_eq!(body_zones(&document)[0], &expected, "the {scr} run");
    }
}

#[test]
fn nary_zone_parses_into_the_typed_tree() {
    // T29 (m:nary, 245 instances on the papers): the `m:naryPr/m:chr`
    // operator (the integral by default), the `m:sub`/`m:sup` limits
    // and the `m:e` base.
    let document = parse_body(
        r#"<w:p><m:oMath><m:nary><m:sub><m:r><m:t>0</m:t></m:r></m:sub><m:sup><m:r><m:t>1</m:t></m:r></m:sup><m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Nary {
            op: "\u{222b}".to_owned(),
            sub: vec![MathNode::TextRun("0".to_owned())],
            sup: vec![MathNode::TextRun("1".to_owned())],
            base: vec![MathNode::TextRun("x".to_owned())],
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn nary_zone_honors_the_chr_override() {
    let document = parse_body(
        r#"<w:p><m:oMath><m:nary><m:naryPr><m:chr m:val="&#8721;"/></m:naryPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Nary {
            op: "\u{2211}".to_owned(),
            sub: Vec::new(),
            sup: Vec::new(),
            base: vec![MathNode::TextRun("x".to_owned())],
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn matrix_zone_parses_into_the_typed_tree() {
    // T29 (m:m, 157 instances on the papers): the `m:mr` rows of
    // `m:e` cells; the `m:mPr` alignment properties are benign.
    let document = parse_body(
        r#"<w:p><m:oMath><m:m><m:mr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr><m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e><m:e><m:r><m:t>d</m:t></m:r></m:e></m:mr></m:m></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Matrix {
            rows: vec![
                vec![
                    vec![MathNode::TextRun("a".to_owned())],
                    vec![MathNode::TextRun("b".to_owned())],
                ],
                vec![
                    vec![MathNode::TextRun("c".to_owned())],
                    vec![MathNode::TextRun("d".to_owned())],
                ],
            ],
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn eqarr_zone_parses_into_the_typed_tree() {
    // T29 (m:eqArr, 50 instances): the equation array - one `m:e`
    // equation per row, stacked.
    let document = parse_body(
        r#"<w:p><m:oMath><m:eqArr><m:e><m:r><m:t>x=1</m:t></m:r></m:e><m:e><m:r><m:t>y=2</m:t></m:r></m:e></m:eqArr></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::EqArr {
            rows: vec![
                vec![MathNode::TextRun("x=1".to_owned())],
                vec![MathNode::TextRun("y=2".to_owned())],
            ],
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn limlow_zone_parses_into_the_typed_tree() {
    // T29 (m:limLow, 82 instances): the base with its lower limit
    // (`m:lim`); the `m:limLowPr` properties are benign.
    let document = parse_body(
        r#"<w:p><m:oMath><m:limLow><m:e><m:r><m:t>lim</m:t></m:r></m:e><m:lim><m:r><m:t>n&#8594;&#8734;</m:t></m:r></m:lim></m:limLow></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::LimLow {
            base: vec![MathNode::TextRun("lim".to_owned())],
            lim: vec![MathNode::TextRun("n\u{2192}\u{221e}".to_owned())],
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn acc_zone_parses_into_the_typed_tree() {
    // T29 (m:acc, 121 instances): the base with its accent
    // (`m:chr`, the combining circumflex by default); the
    // `m:accPr` properties are benign.
    let document = parse_body(
        r#"<w:p><m:oMath><m:acc><m:accPr><m:chr m:val="&#770;"/></m:accPr><m:e><m:r><m:t>a</m:t></m:r></m:e></m:acc></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::Acc {
            base: vec![MathNode::TextRun("a".to_owned())],
            chr: "\u{302}".to_owned(),
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn box_is_a_transparent_wrapper() {
    // T29b (m:box, 39 instances on the heaviest paper): the grouping
    // box is TRANSPARENT - the LO probe renders the wrapped content
    // at byte-identical positions with and without the box (and its
    // `m:boxPr/m:opEmu`). The children join the tree in document
    // order; the property container counts as skipped, never a
    // reason.
    let document = parse_body(concat!(
        r#"<w:p><m:oMath>"#,
        r#"<m:r><m:t>ab</m:t></m:r>"#,
        r#"<m:box><m:boxPr><m:opEmu/></m:boxPr><m:e><m:r><m:t>cd</m:t></m:r></m:e></m:box>"#,
        r#"<m:r><m:t>ef</m:t></m:r>"#,
        r#"</m:oMath></w:p>"#,
    ));
    let expected = MathZone {
        nodes: vec![
            MathNode::TextRun("ab".to_owned()),
            MathNode::TextRun("cd".to_owned()),
            MathNode::TextRun("ef".to_owned()),
        ],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
    assert_eq!(skipped_count(&document, "m:boxPr"), 1);
    assert_eq!(skipped_count(&document, "m:opEmu"), 1);
    assert!(
        document.unsupported_features().is_empty(),
        "the transparent box carries no reason: {:?}",
        document.unsupported_features()
    );
}

#[test]
fn limupp_zone_parses_into_the_typed_tree() {
    // T29b (m:limUpp, 1 instance): the base with its UPPER limit
    // (`m:lim`) - the exact mirror of `m:limLow`; the `m:limUppPr`
    // properties are benign.
    let document = parse_body(
        r#"<w:p><m:oMath><m:limUpp><m:e><m:r><m:t>P</m:t></m:r></m:e><m:lim><m:r><m:t>0</m:t></m:r></m:lim></m:limUpp></m:oMath></w:p>"#,
    );
    let expected = MathZone {
        nodes: vec![MathNode::LimUpp {
            base: vec![MathNode::TextRun("P".to_owned())],
            lim: vec![MathNode::TextRun("0".to_owned())],
        }],
        unsupported: Vec::new(),
        display_jc: None,
    };
    assert_eq!(body_zones(&document).len(), 1);
    assert_eq!(body_zones(&document)[0], &expected);
}

#[test]
fn omathpara_wrapper_is_transparent_with_noop_properties() {
    // The laundered campaign form of formula 1: the `m:oMathPara`
    // wrapper (transparent, R-16 L9) with the Word re-normalization
    // noise - `m:rPr/m:sty`, `w:rPr/w:rFonts` inside the runs, the
    // `m:fPr/m:ctrlPr` property containers. Same typed tree as the
    // naked form; every no-op element counted, never a reason.
    let laundered = concat!(
        r#"<m:oMathPara>"#,
        r#"<m:oMath>"#,
        r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr>"#,
        r#"<w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/></w:rPr>"#,
        r#"<m:t>x=</m:t></m:r>"#,
        r#"<m:f><m:fPr><m:ctrlPr><w:rPr><w:i/></w:rPr></m:ctrlPr></m:fPr>"#,
        r#"<m:num><m:r><w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/></w:rPr>"#,
        r#"<m:t>-b&#177;&#8730;&#916;</m:t></m:r></m:num>"#,
        r#"<m:den><m:r><w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/></w:rPr>"#,
        r#"<m:t>2a</m:t></m:r></m:den>"#,
        r#"</m:f>"#,
        r#"</m:oMath>"#,
        r#"</m:oMathPara>"#,
    );
    let document = parse_body(&format!(r#"<w:p>{laundered}</w:p>"#));
    assert_eq!(body_zones(&document).len(), 1, "the wrapper is one zone");
    // DOCX-NEW causa 17 (L-DISPLAYJC): the wrapper marks its zone
    // DISPLAY with the ECMA default center - the tree is the same,
    // the placement law changes (the engine's own test pins it).
    let mut expected = fraction_tree();
    expected.display_jc = Some(docx_model::Alignment::Center);
    assert_eq!(body_zones(&document)[0], &expected);
    // The no-op vocabulary (R-16 L12): counted under the names as
    // written, never silent, never a reason.
    assert_eq!(skipped_count(&document, "m:oMathPara"), 1);
    assert_eq!(skipped_count(&document, "m:rPr"), 1);
    assert_eq!(skipped_count(&document, "m:sty"), 1);
    assert_eq!(skipped_count(&document, "w:rPr"), 4);
    assert_eq!(skipped_count(&document, "m:fPr"), 1);
    assert_eq!(skipped_count(&document, "m:ctrlPr"), 1);
    assert!(
        document.unsupported_features().is_empty(),
        "the laundered no-ops carry no reason: {:?}",
        document.unsupported_features()
    );
}

#[test]
fn sub_sup_property_container_is_benign_not_out_of_perimeter() {
    // DOCX-NEW (law L-SSUBSUPPR): `m:sSubSupPr` is the property
    // container of the combined script (the sibling of `m:sSupPr`
    // and `m:sSubPr`, which are benign): it carries `m:ctrlPr` and no
    // construct content, so it must not be recorded as out-of-
    // perimeter - the whole zone would discharge for nothing.
    let document = parse_body(concat!(
        r#"<w:p><m:oMath>"#,
        r#"<m:sSubSup>"#,
        r#"<m:sSubSupPr><m:ctrlPr><w:rPr><w:i/></w:rPr></m:ctrlPr></m:sSubSupPr>"#,
        r#"<m:e><m:r><m:t>a</m:t></m:r></m:e>"#,
        r#"<m:sub><m:r><m:t>i</m:t></m:r></m:sub>"#,
        r#"<m:sup><m:r><m:t>j</m:t></m:r></m:sup>"#,
        r#"</m:sSubSup>"#,
        r#"</m:oMath></w:p>"#,
    ));
    let zones = body_zones(&document);
    assert_eq!(zones.len(), 1);
    assert!(
        zones[0].unsupported.is_empty(),
        "the property container is benign, found {:?}",
        zones[0].unsupported
    );
    assert!(
        matches!(zones[0].nodes.as_slice(), [MathNode::SubSup { .. }]),
        "the combined script is kept as one node, found {:?}",
        zones[0].nodes
    );
}

#[test]
fn out_of_perimeter_constructs_are_recorded_on_the_zone() {
    // `m:bar` and `m:phant` are outside the perimeter (Q1; T29
    // moved `m:d`, `m:m`, `m:eqArr`, `m:limLow` and `m:acc` IN, T29b
    // moved `m:box` IN as a transparent wrapper, DOCX-NEW causa 17
    // moved `m:rad` and `m:sPre` IN): their subtrees are not modeled,
    // the names are recorded on the zone - deduplicated,
    // first-encounter order - for the engine walk reasons. The
    // in-perimeter siblings keep their tree.
    let document = parse_body(concat!(
        r#"<w:p><m:oMath>"#,
        r#"<m:r><m:t>a</m:t></m:r>"#,
        r#"<m:bar><m:e><m:r><m:t>n</m:t></m:r></m:e></m:bar>"#,
        r#"<m:phant><m:e><m:r><m:t>c</m:t></m:r></m:e></m:phant>"#,
        r#"<m:bar><m:e><m:r><m:t>e</m:t></m:r></m:e></m:bar>"#,
        r#"</m:oMath></w:p>"#,
    ));
    let zones = body_zones(&document);
    assert_eq!(zones.len(), 1);
    assert_eq!(
        zones[0].nodes,
        vec![MathNode::TextRun("a".to_owned())],
        "only the in-perimeter constructs build the tree"
    );
    assert_eq!(zones[0].unsupported, vec!["m:bar", "m:phant"]);
    // The parser is silent (pattern T21a): no reason at parse time,
    // the engine walk owns them at the host paragraph.
    assert!(
        document
            .unsupported_features()
            .iter()
            .all(|found| !matches!(&found.feature, Feature::Math(_))),
        "the parser records the names on the zone, not in the report"
    );
}

#[test]
fn in_perimeter_zone_is_silent_in_the_transparency_reports() {
    let document = parse_body(&format!(r#"<w:p>{FORMULA_FRACTION}</w:p>"#));
    assert!(
        document.unsupported_features().is_empty(),
        "a perimeter zone carries no reason: {:?}",
        document.unsupported_features()
    );
    assert!(
        document.skipped_elements().is_empty(),
        "the naked corpus form carries no no-op either: {:?}",
        document.skipped_elements()
    );
}

#[test]
fn math_text_flows_in_the_r13_channel_in_document_order() {
    // Q5 (T27c): the zone text flows into the R-13 channel - every
    // `m:t` of the zone in document order, num before den, base
    // before script - the same walk the golden mirror extends
    // (pattern T22c). The renderer draws the same glyphs with their
    // ToUnicode voices, so the pdftotext channel sees them.
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:t xml:space="preserve">Formula: </w:t></w:r>{FORMULA_FRACTION}{FORMULA_SUP}</w:p>"#
    ));
    let paragraphs = document.text_paragraphs();
    assert_eq!(paragraphs.len(), 1);
    assert_eq!(
        paragraphs[0].text,
        "Formula: x=-b\u{b1}\u{221a}\u{394}2aE=mc2"
    );
}

#[test]
fn host_paragraph_mixes_text_and_math_in_order() {
    // The host paragraph can mix text and math (measured, R-16 L10):
    // the zones attach to the run content (decision 10 flattening)
    // and both zones of one paragraph survive.
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:t>a</w:t></w:r>{FORMULA_FRACTION}{FORMULA_SUP}<w:r><w:t>b</w:t></w:r></w:p>"#
    ));
    let zones = body_zones(&document);
    assert_eq!(zones.len(), 2, "both zones of the paragraph");
    assert_eq!(zones[0], &fraction_tree());
    let paragraphs = document.text_paragraphs();
    assert_eq!(
        paragraphs[0].text, "ax=-b\u{b1}\u{221a}\u{394}2aE=mc2b",
        "the author text and the zone text flow in document order"
    );
}

#[test]
fn empty_omath_is_an_empty_zone() {
    let document = parse_body(r#"<w:p><m:oMath/></w:p>"#);
    let zones = body_zones(&document);
    assert_eq!(zones.len(), 1);
    assert_eq!(zones[0], &MathZone::default());
    assert!(document.unsupported_features().is_empty());
}

#[test]
fn math_feature_is_distinct_from_other() {
    // The amendment motivation: the fallback statistic must
    // distinguish math from the rest - `Feature::Math("m:rad")` and
    // `Feature::Other("m:rad")` are different reasons.
    assert_ne!(
        Feature::Math("m:rad".to_owned()),
        Feature::Other("m:rad".to_owned())
    );
    assert_eq!(
        Feature::Math("m:rad".to_owned()),
        Feature::Math("m:rad".to_owned())
    );
}
