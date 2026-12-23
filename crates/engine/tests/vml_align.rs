// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 end-to-end tests of the law L-WPSTXBX (G3, verbale
//! `TMP/g3/diag-d2/verbale.md` famiglia D4): the VML
//! `mso-position-horizontal` alignment reaches the PLACED textbox.
//! The IHM trio carrier (L5-191 AC[6]) writes a right-aligned rect
//! (`mso-position-horizontal:right`, `-relative:margin`) with a
//! stale `margin-left:397.5pt`: the offset reading places the box
//! at 8670 tw - outside the A4 filo (720..11186), the text lost.
//! The law: the layout's `resolve_horizontal` alignment branch
//! (the DrawingML `wp:align` twin) places the box's RIGHT edge at
//! the filo's right edge: x = text_left + filo - width.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The L5-191 carrier rect, verbatim measures: stale
/// margin-left 397.5pt, width 448.7pt (8974 tw), right-aligned in
/// the margin box. The `align` flag swaps the alignment keyword
/// away for the offset pin.
fn ihm_pict(align: bool) -> String {
    let keyword = if align {
        r#";mso-position-horizontal:right;mso-position-horizontal-relative:margin"#
    } else {
        r#";mso-position-horizontal:absolute;mso-position-horizontal-relative:margin"#
    };
    format!(
        concat!(
            r#"<w:p><w:r><w:pict>"#,
            r#"<v:rect id="Rectangle 3" style="position:absolute;margin-left:397.5pt;margin-top:2.05pt;width:448.7pt;height:200pt;z-index:251658245{KW};mso-position-vertical:absolute;mso-position-vertical-relative:text" filled="f">"#,
            r#"<v:textbox><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>Purpose: This evidence summary</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:rect></w:pict></w:r></w:p>"#
        ),
        KW = keyword
    )
}

/// The docDefaults the content run folds to: the probe family at
/// 11 pt.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    )
}

fn compose_fixture(tag: &str, align: bool) -> (TempDir, engine::Composed) {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&ihm_pict(align))
        .with_styles(&styles());
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    (dir, composed)
}

/// The law: a right-aligned shape places its RIGHT edge at the
/// filo's right edge - the A4 fixture (margins 720, filo 10466)
/// puts the 8974-tw box at x = 720 + 10466 - 8974 = 2212, not at
/// the stale offset 720 + 7950 = 8670 (outside the filo, the IHM
/// text loss).
#[test]
fn a_right_aligned_textbox_places_its_right_edge_at_the_filo() {
    let (_dir, composed) = compose_fixture("vml-align-right", true);

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a modeled aligned textbox is no fallback reason"
    );
    assert_eq!(composed.document.pages.len(), 1);
    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the textbox reaches the render document");
    let textbox = &boxes[0];
    assert_eq!(
        textbox.width_tw.get(),
        8974,
        "the box measures 448.7pt from the VML style"
    );
    assert_eq!(
        textbox.x_tw.get(),
        2212,
        "the right alignment places the right edge at the filo (720 + 10466 - 8974)"
    );
    assert!(
        !textbox.lines.is_empty(),
        "the text composes inside the placed box"
    );
}

/// The pin (T22f verbatim): without the alignment keyword the
/// offset law keeps placing the box at the margin-left offset -
/// the measured vocabulary of every aligned-less carrier.
#[test]
fn an_offset_shape_keeps_the_offset_placement() {
    let (_dir, composed) = compose_fixture("vml-align-offset", false);

    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the textbox reaches the render document");
    assert_eq!(
        boxes[0].x_tw.get(),
        8670,
        "the offset law keeps the margin-left placement (720 + 7950)"
    );
}
