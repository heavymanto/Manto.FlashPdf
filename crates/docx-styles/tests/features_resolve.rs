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

//! L1 corpus tests of the style resolution (task T08): the five
//! `features\` files chosen by the reviewer (f-01, f-02, f-03,
//! f-06, f-07) with expectations hand-computed from the raw XML of
//! the documents and of the shared python-docx template
//! (`TMP\t08\red_files.txt` and `details.txt`, session of 9 Nov
//! 2026). Template facts the values depend on: docDefaults
//! minorHAnsi + sz 22 / spacing after=200 line=276 auto; theme
//! major.latin=Calibri, minor.latin=Cambria, ea/cs empty.
//!
//! Slow lane: `--features bench`, local bench only (the testbench
//! tree lives outside the repo, AGENTS.md).

#![cfg(feature = "bench")]

use std::path::{Path, PathBuf};

use docx_model::parse;
use docx_model::{Block, BorderBottom, BorderStyle, Color, Document, LineSpacing, Paragraph};
use docx_styles::{Property, StyleNote, Styles, ThemeSlot};
use mantoconvert_units::{HalfPoints, Twips};
use ooxml_pkg::Package;

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/corpus")
        .canonicalize()
        .expect("testbench corpus not found")
}

fn open_feature(name: &str) -> (Document, Styles) {
    let path = corpus_root().join("features").join(format!("{name}.docx"));
    let package =
        Package::open(&path).unwrap_or_else(|err| panic!("{}: open failed: {err}", path.display()));
    let document =
        parse(&package).unwrap_or_else(|err| panic!("{}: parse failed: {err}", path.display()));
    let styles = Styles::from_package(&package)
        .unwrap_or_else(|err| panic!("{}: styles failed: {err}", path.display()));
    (document, styles)
}

fn paragraph(document: &Document, index: usize) -> &Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[index] else {
        panic!("block {index} is not a paragraph");
    };
    paragraph
}

fn dropped_count(styles: &Styles, property: &Property) -> Option<usize> {
    styles
        .report()
        .dropped
        .iter()
        .find(|dropped| &dropped.property == property)
        .map(|dropped| dropped.count)
}

#[test]
fn f01_title_resolves_the_full_cascade() {
    // p[0] carries only pStyle=Title; every effective value comes
    // from the chain: docDefaults -> Normal -> Title (R-01 par. 4).
    let (document, styles) = open_feature("f-01");
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(300)));
    assert_eq!(props.line_spacing, Some(LineSpacing::Multiple(1.0)));
    assert_eq!(props.contextual_spacing, Some(true));
    assert!(!props.keep_with_next);
    assert_eq!(props.numbering, None);
    assert!(props.tabs.is_empty());
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some("Calibri"));
    assert_eq!(run.font_theme, None);
    assert_eq!(run.font_size, Some(HalfPoints::new(52)));
    assert_eq!(
        run.color,
        Some(Color {
            r: 0x17,
            g: 0x36,
            b: 0x5D
        })
    );
    assert_eq!(run.bold, None);
    assert_eq!(run.italic, None);
}

#[test]
fn f01_body_resolves_doc_defaults() {
    // The nine unstyled paragraphs resolve to docDefaults: body
    // Cambria 11 pt, 10 pt after, 1.15 line spacing (R-01 par. 4.1
    // and evidence 7.2/7.3).
    let (document, styles) = open_feature("f-01");
    for index in 1..10 {
        let props = styles.resolve_paragraph(paragraph(&document, index));
        assert_eq!(props.spacing_after, Some(Twips::new(200)));
        assert_eq!(props.line_spacing, Some(LineSpacing::Multiple(1.15)));
        assert_eq!(props.contextual_spacing, None);
        let run = styles.resolve_run(
            paragraph(&document, index),
            &paragraph(&document, index).runs[0],
        );
        assert_eq!(run.font_family.as_deref(), Some("Cambria"));
        assert_eq!(run.font_size, Some(HalfPoints::new(22)));
        assert_eq!(run.color, None);
    }
}

#[test]
fn f01_report_notes_and_dropped() {
    // The template theme leaves the East-Asian and complex-script
    // slots empty (R-01 par. 4.4). The closure of
    // f-01 is docDefaults + Normal + Title (+ the empty default
    // character style): the formatting the vocabulary does not
    // carry is counted (R-01 D6/D9).
    let (document, styles) = open_feature("f-01");
    let report = styles.report();
    // L-EATHEME re-pin: the settings bind the eastAsia theme language to
    // `ja-JP` and the theme carries a `Jpan` face, so the slot resolves
    // (`sonda209.py`).
    assert!(!report.notes.contains(&StyleNote::ThemeFontUnresolved {
        slot: ThemeSlot::EastAsia
    }));
    // G3 (law L-EMPTYFONT) re-pin: a DECLARED-EMPTY cs slot is a
    // NAME now (the empty family), not an unresolved slot - the
    // note fires only for a MISSING cs element (f-01 declares it
    // empty, the corpus template's shape).
    assert!(!report.notes.contains(&StyleNote::ThemeFontUnresolved {
        slot: ThemeSlot::Cs
    }));
    // G3 (lotto 33, law L-SIZCS) re-pin: the ComplexScriptVariant
    // declarations (w:szCs/bCs/iCs) are PARSED vocabulary now - the
    // run splits into script segments and composes at the cs sizes;
    // nothing drops as ComplexScriptVariant anymore (was Some(2)
    // when the property was unrepresented).
    assert_eq!(
        dropped_count(&styles, &Property::ComplexScriptVariant),
        None
    );
    assert_eq!(dropped_count(&styles, &Property::Language), Some(1));
    // The Title pBdr is parsed since T11a (I-02 amendment): only
    // its bottom exists, so nothing drops as ParagraphBorder
    // anymore. Since T12e (13 Nov 2026) the Title w:spacing/w:kern
    // are modeled in the cascade too: they resolve onto the run
    // instead of dropping (Title = tracking 5, kern 28).
    assert_eq!(dropped_count(&styles, &Property::ParagraphBorder), None);
    let title = paragraph(&document, 0);
    let title_run = styles.resolve_run(title, &title.runs[0]);
    assert_eq!(title_run.tracking, Some(5));
    assert_eq!(title_run.kern, Some(28));
    let _ = paragraph(&document, 0);
}

#[test]
fn f01_title_carries_the_bottom_border() {
    // T11a regression (ratified 11 Nov 2026): in the corpus the
    // paragraph border lives in the Title style - pBdr/w:bottom
    // single, sz=8, space=4 - the +5.00 pt of the Title->body
    // boundary step (R-04 section 4.1 errata). Resolved, the
    // Title paragraph of f-01 (p[0]) carries it, color included
    // since T12c (the corpus declares the accent blue).
    let (document, styles) = open_feature("f-01");
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Single,
            width_eighths: 8,
            space_pt: 4,
            color: Some(Color {
                r: 0x4F,
                g: 0x81,
                b: 0xBD
            })
        })
    );
}

#[test]
fn f02_direct_run_formatting_wins() {
    // Direct run properties override the inherited defaults
    // (R-01 par. 4.2.5): bold/italic/underline, sizes, explicit
    // fonts beating the theme reference (D1).
    let (document, styles) = open_feature("f-02");
    let body = paragraph(&document, 1);
    assert_eq!(styles.resolve_run(body, &body.runs[2]).bold, Some(true));
    assert_eq!(styles.resolve_run(body, &body.runs[3]).italic, Some(true));
    assert_eq!(
        styles.resolve_run(body, &body.runs[4]).underline,
        Some(docx_model::UnderlineStyle::Single)
    );
    let sizes = paragraph(&document, 2);
    assert_eq!(
        styles.resolve_run(sizes, &sizes.runs[0]).font_size,
        Some(HalfPoints::new(18))
    );
    assert_eq!(
        styles.resolve_run(sizes, &sizes.runs[1]).font_size,
        Some(HalfPoints::new(32))
    );
    let fonts = paragraph(&document, 3);
    assert_eq!(
        styles
            .resolve_run(fonts, &fonts.runs[0])
            .font_family
            .as_deref(),
        Some("Georgia")
    );
    assert_eq!(
        styles
            .resolve_run(fonts, &fonts.runs[1])
            .font_family
            .as_deref(),
        Some("Trebuchet MS")
    );
    assert_eq!(
        styles
            .resolve_run(paragraph(&document, 4), &paragraph(&document, 4).runs[0])
            .bold,
        Some(true)
    );
    assert_eq!(
        styles
            .resolve_run(paragraph(&document, 5), &paragraph(&document, 5).runs[0])
            .italic,
        Some(true)
    );
    let mixed = paragraph(&document, 6);
    let mixed_run = styles.resolve_run(mixed, &mixed.runs[0]);
    assert_eq!(mixed_run.font_size, Some(HalfPoints::new(24)));
    assert_eq!(
        mixed_run.underline,
        Some(docx_model::UnderlineStyle::Single)
    );
}

#[test]
fn f03_vertalign_highlight_color_and_monospace() {
    let (document, styles) = open_feature("f-03");
    let scripts = paragraph(&document, 1);
    assert_eq!(
        styles.resolve_run(scripts, &scripts.runs[2]).vert_align,
        Some(docx_model::VertAlign::Subscript)
    );
    assert_eq!(
        styles.resolve_run(scripts, &scripts.runs[4]).vert_align,
        Some(docx_model::VertAlign::Superscript)
    );
    let colors = paragraph(&document, 2);
    assert_eq!(
        styles.resolve_run(colors, &colors.runs[0]).highlight,
        Some(Color {
            r: 0xFF,
            g: 0xFF,
            b: 0x00
        })
    );
    assert_eq!(
        styles.resolve_run(colors, &colors.runs[1]).color,
        Some(Color {
            r: 0xC0,
            g: 0x50,
            b: 0x4D
        })
    );
    let mono = paragraph(&document, 3);
    let mono_run = styles.resolve_run(mono, &mono.runs[1]);
    assert_eq!(mono_run.font_family.as_deref(), Some("Consolas"));
    assert_eq!(mono_run.font_size, Some(HalfPoints::new(18)));
}

#[test]
fn f06_direct_spacing_lines_and_flags() {
    let (document, styles) = open_feature("f-06");
    // p[1]: direct before/after, line spacing inherited (1.15).
    let props = styles.resolve_paragraph(paragraph(&document, 1));
    assert_eq!(props.spacing_before, Some(Twips::new(360)));
    assert_eq!(props.spacing_after, Some(Twips::new(120)));
    assert_eq!(props.line_spacing, Some(LineSpacing::Multiple(1.15)));
    // p[4]: exact line rule; after still inherited from docDefaults.
    let props = styles.resolve_paragraph(paragraph(&document, 4));
    assert_eq!(
        props.line_spacing,
        Some(LineSpacing::Exact(Twips::new(280)))
    );
    assert_eq!(props.spacing_after, Some(Twips::new(200)));
    assert_eq!(props.spacing_before, None);
    // p[7]: multiple 1.5.
    let props = styles.resolve_paragraph(paragraph(&document, 7));
    assert_eq!(props.line_spacing, Some(LineSpacing::Multiple(1.5)));
    // p[8]: keepNext. p[9]: widowControl off (an explicit value).
    assert!(
        styles
            .resolve_paragraph(paragraph(&document, 8))
            .keep_with_next
    );
    assert_eq!(
        styles
            .resolve_paragraph(paragraph(&document, 9))
            .widow_control,
        Some(false)
    );
}

#[test]
fn f07_heading_chain_resolution() {
    let (document, styles) = open_feature("f-07");
    // p[1] Subtitle: italic, major font, 12 pt, accent color; the
    // numPr without numId yields no numbering (R-01 par. 5).
    let subtitle = styles.resolve_paragraph(paragraph(&document, 1));
    assert_eq!(subtitle.numbering, None);
    assert_eq!(subtitle.spacing_after, Some(Twips::new(200)));
    assert_eq!(subtitle.line_spacing, Some(LineSpacing::Multiple(1.15)));
    let run = styles.resolve_run(paragraph(&document, 1), &paragraph(&document, 1).runs[0]);
    assert_eq!(run.italic, Some(true));
    assert_eq!(run.font_family.as_deref(), Some("Calibri"));
    assert_eq!(run.font_size, Some(HalfPoints::new(24)));
    assert_eq!(
        run.color,
        Some(Color {
            r: 0x4F,
            g: 0x81,
            b: 0xBD
        })
    );
    // p[2] Heading1 (+ direct keepNext): 24 pt before, 0 after,
    // bold 14 pt in the major font, darker blue.
    let heading1 = styles.resolve_paragraph(paragraph(&document, 2));
    assert_eq!(heading1.spacing_before, Some(Twips::new(480)));
    assert_eq!(heading1.spacing_after, Some(Twips::new(0)));
    assert!(heading1.keep_with_next);
    let run = styles.resolve_run(paragraph(&document, 2), &paragraph(&document, 2).runs[0]);
    assert_eq!(run.bold, Some(true));
    assert_eq!(run.font_size, Some(HalfPoints::new(28)));
    assert_eq!(
        run.color,
        Some(Color {
            r: 0x36,
            g: 0x5F,
            b: 0x91
        })
    );
    assert_eq!(run.font_family.as_deref(), Some("Calibri"));
    // p[5] Heading2: 10 pt before, 0 after, bold 13 pt.
    let heading2 = styles.resolve_paragraph(paragraph(&document, 5));
    assert_eq!(heading2.spacing_before, Some(Twips::new(200)));
    assert_eq!(heading2.spacing_after, Some(Twips::new(0)));
    let run = styles.resolve_run(paragraph(&document, 5), &paragraph(&document, 5).runs[0]);
    assert_eq!(run.bold, Some(true));
    assert_eq!(run.font_size, Some(HalfPoints::new(26)));
    // p[8] Heading3 declares no sz: the run inherits 22 from
    // docDefaults through the chain.
    let run = styles.resolve_run(paragraph(&document, 8), &paragraph(&document, 8).runs[0]);
    assert_eq!(run.bold, Some(true));
    assert_eq!(run.font_size, Some(HalfPoints::new(22)));
    // p[11] Heading4: keep_with_next and keep_lines come from the
    // style only (no direct flag), bold + italic, sz inherited.
    let heading4 = styles.resolve_paragraph(paragraph(&document, 11));
    assert!(heading4.keep_with_next);
    assert!(heading4.keep_lines);
    let run = styles.resolve_run(paragraph(&document, 11), &paragraph(&document, 11).runs[0]);
    assert_eq!(run.bold, Some(true));
    assert_eq!(run.italic, Some(true));
    assert_eq!(run.font_size, Some(HalfPoints::new(22)));
    // p[3] unstyled body: docDefaults.
    let run = styles.resolve_run(paragraph(&document, 3), &paragraph(&document, 3).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some("Cambria"));
    assert_eq!(run.font_size, Some(HalfPoints::new(22)));
}

#[test]
fn f07_dropped_counts() {
    // Closure of f-07: docDefaults + Normal + Title + Subtitle +
    // Heading1-4 (+ the empty default character style). Every
    // formatting declaration the vocabulary does not carry is
    // counted once (R-01 D6/D9, I-03 extension 9 Nov 2026).
    let (document, styles) = open_feature("f-07");
    // G3 (lotto 33, law L-SIZCS) re-pin: ComplexScriptVariant is
    // parsed vocabulary now (the script-segment split composes at
    // szCs) - the drop note no longer fires (was Some(11) when the
    // property was unrepresented).
    assert_eq!(
        dropped_count(&styles, &Property::ComplexScriptVariant),
        None
    );
    assert_eq!(dropped_count(&styles, &Property::Language), Some(1));
    // Title pBdr parsed since T11a: no ParagraphBorder drop. Since
    // T12e the run w:spacing/w:kern declarations are modeled: no
    // CharacterSpacing/Kerning drops either - they resolve onto the
    // runs (Title: 5/28, Subtitle: 15/none, f-07 template).
    assert_eq!(dropped_count(&styles, &Property::ParagraphBorder), None);
    let mut title_seen = false;
    let mut subtitle_seen = false;
    for block in &document.sections[0].body {
        let docx_model::Block::Paragraph(paragraph) = block else {
            continue;
        };
        for run in &paragraph.runs {
            let props = styles.resolve_run(paragraph, run);
            if props.tracking == Some(5) && props.kern == Some(28) {
                title_seen = true;
            }
            if props.tracking == Some(15) && props.kern.is_none() {
                subtitle_seen = true;
            }
        }
    }
    assert!(
        title_seen,
        "the f-07 Title run resolves tracking 5, kern 28"
    );
    assert!(
        subtitle_seen,
        "the f-07 Subtitle run resolves tracking 15, no kern"
    );
    // T11b: w:keepLines left the dropped epilogue too - it is
    // modeled in the cascade now (Heading1-4 resolve it onto their
    // paragraphs), no KeepLines drop anymore. T31s re-pin: the
    // outline level joined the cascade too (the chapter
    // classification the note-numbering restart reads) - no
    // OutlineLevel drop anymore either.
    assert_eq!(dropped_count(&styles, &Property::OutlineLevel), None);
    let _ = paragraph(&document, 0);
}
