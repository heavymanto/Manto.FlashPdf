// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-DIAG-215 (law L-HIDDENMARK, `TMP\diag-215\verbale-passo0.md`):
//! a paragraph whose paragraph MARK is hidden (`w:pPr/w:rPr/w:vanish`)
//! and that carries text joins the NEXT paragraph on one line. The
//! merged paragraph takes the successor's properties; the hidden
//! paragraph's spacing is dropped.
//!
//! The probe (`TMP\diag-215\probe`, both renderers): a `CHAPTER `
//! lead with a hidden mark followed by `1 TITLE ALPHA` renders both
//! words on the same baseline in LibreOffice; the control with no
//! vanish renders them on the same baseline too, as two separate
//! paragraphs whose successor keeps its own spacing.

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
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn paragraph(text: &str, hidden_mark: bool) -> String {
    let mark = if hidden_mark {
        r#"<w:rPr><w:vanish/></w:rPr>"#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>{}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        mark, text,
    )
}

/// The baselines of the page-one lines, each with its run count, top
/// to bottom.
fn lines_of(body: &str, tag: &str) -> Vec<(i32, usize)> {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| (line.baseline_tw.get(), line.runs.len()))
        .collect()
}

#[test]
fn a_hidden_mark_lead_shares_the_line_of_its_successor() {
    // The control is the same two paragraphs with no vanish: the
    // successor's line carries both words on its own baseline. The
    // hidden lead must merge into that line, so the merged output
    // has the same single line and the same successor baseline.
    let hidden = lines_of(
        &format!(
            "{}{}",
            paragraph("CHAPTER ", true),
            paragraph("1 TITLE ALPHA", false)
        ),
        "hidden-mark-merge-hidden",
    );
    let control = lines_of(
        &format!(
            "{}{}",
            paragraph("CHAPTER ", false),
            paragraph("1 TITLE ALPHA", false)
        ),
        "hidden-mark-merge-control",
    );
    assert_eq!(
        hidden.len(),
        1,
        "the hidden-mark lead must merge into the successor's line, got {hidden:?}"
    );
    assert_eq!(
        hidden[0].1, 2,
        "the merged line holds the lead's run and the successor's run"
    );
    assert_eq!(
        hidden[0].0, control[0].0,
        "the merged line sits on the lead's baseline, as the control's first line (control)"
    );
}

const HIDDEN: &str = "<w:rPr><w:vanish/></w:rPr>";
const RUN_IN: &str = "<w:rPr><w:vanish/><w:specVanish/></w:rPr>";
const RIGHT: &str = r#"<w:jc w:val="right"/>"#;
const NEW_PAGE: &str = "<w:pageBreakBefore/>";
const PAGE_BREAK: &str = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#;

fn plain(text: &str, ppr: &str) -> String {
    format!(r#"<w:p><w:pPr>{ppr}</w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

/// The runs of every line that has some, page by page, and whether the
/// first of them stands away from the left margin.
fn pages_of(body: &str, tag: &str) -> Vec<Vec<(usize, bool)>> {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let pages = &composed.document.pages;
    let left = pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .map(|run| run.x_tw.get())
        .min()
        .expect("the first page has text");
    pages
        .iter()
        .map(|page| {
            page.lines
                .iter()
                .filter(|line| !line.runs.is_empty())
                .map(|line| (line.runs.len(), line.runs[0].x_tw.get() > left + 100))
                .collect()
        })
        .collect()
}

#[test]
fn a_hidden_mark_keeps_the_first_paragraph_a_run_in_the_second() {
    // `sonda466.py`.
    let first = |mark: &str, tag: &str| {
        let lead = plain("lead ", &format!("{RIGHT}{mark}"));
        pages_of(&(plain("top", "") + &lead + &plain("next", "")), tag)
    };
    let second = |mark: &str, tag: &str| {
        let lead = plain("lead ", mark);
        pages_of(&(plain("top", "") + &lead + &plain("next", RIGHT)), tag)
    };
    let (right, left) = (
        vec![vec![(1, false), (2, true)]],
        vec![vec![(1, false), (2, false)]],
    );
    assert_eq!(first(HIDDEN, "mark-vanish-first"), right);
    assert_eq!(second(HIDDEN, "mark-vanish-second"), left);
    assert_eq!(first(RUN_IN, "mark-runin-first"), left);
    assert_eq!(second(RUN_IN, "mark-runin-second"), right);
}

#[test]
fn a_page_break_before_follows_the_paragraph_that_rules() {
    // `sonda465.py`.
    let of = |lead: &str, next: &str, tag: &str| {
        let body = plain("top", "") + &plain("lead ", lead) + &plain("next", next);
        pages_of(&body, tag)
    };
    let one = (1, false);
    let two = (2, false);
    let lead = |mark: &str| format!("{NEW_PAGE}{mark}");
    assert_eq!(of(&lead(HIDDEN), "", "mark-pbb-a"), [vec![one], vec![two]]);
    assert_eq!(of(&lead(RUN_IN), "", "mark-pbb-b"), [vec![one, two]]);
    // A break of the second paragraph keeps the two apart, unless the
    // first is a run-in, which goes along.
    assert_eq!(
        of(HIDDEN, NEW_PAGE, "mark-pbb-c"),
        [vec![one, one], vec![one]]
    );
    assert_eq!(of(RUN_IN, NEW_PAGE, "mark-pbb-d"), [vec![one], vec![two]]);
}

#[test]
fn a_run_in_drops_the_page_break_that_ends_the_paragraph_above() {
    // `sonda465.py`; carrier L6-241, the captions after a page break.
    let of = |mark: &str, tag: &str| {
        let body = plain("top", "") + PAGE_BREAK + &plain("lead ", mark) + &plain("next", "");
        pages_of(&body, tag)
    };
    let (one, two) = ((1, false), (2, false));
    assert_eq!(of(RUN_IN, "mark-break-runin"), [vec![one, two]]);
    assert_eq!(of(HIDDEN, "mark-break-vanish"), [vec![one], vec![two]]);
}

/// One cell in a table of its own.
fn boxed(content: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr><w:tblGrid>"#,
            r#"<w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#
        ),
        content
    )
}

/// A paragraph with nothing but its mark.
fn bare(ppr: &str) -> String {
    format!("<w:p><w:pPr>{ppr}</w:pPr></w:p>")
}

/// The baselines of the lines with text on the first page.
fn texts_of(body: &str, tag: &str) -> Vec<i32> {
    let lines = lines_of(body, tag).into_iter();
    lines.filter(|line| line.1 > 0).map(|line| line.0).collect()
}

#[test]
fn an_empty_paragraph_with_a_hidden_mark_takes_no_room() {
    // L-HIDDENEMPTY (R-48), `sonda542.py`, `sonda543.py`.
    let spaced = |mark: &str| {
        bare(&format!(
            r#"<w:shd w:val="clear" w:color="auto" w:fill="FFFF00"/><w:spacing w:before="200" w:after="300"/>{mark}"#
        ))
    };
    let (a, b) = (plain("a", ""), plain("b", ""));
    let bodies: [&dyn Fn(&str) -> String; 6] = [
        &|gone| format!("{a}{gone}{b}"),
        &|gone| format!("{gone}{a}{b}"),
        &|gone| format!("{a}{gone}{gone}{}{b}", boxed(&a)),
        &|gone| format!("{}{gone}{b}", boxed(&a)),
        &|gone| boxed(&format!("{a}{gone}{b}")) + &a,
        &|gone| boxed(&format!("{}{gone}{b}", boxed(&a))) + &a,
    ];
    for (index, body) in bodies.iter().enumerate() {
        let tag = format!("mark-empty-{index}");
        let without = texts_of(&body(""), &tag);
        assert_eq!(texts_of(&body(&spaced(HIDDEN)), &tag), without, "{index}");
        assert_ne!(texts_of(&body(&spaced("")), &tag), without, "{index}");
    }
}

#[test]
fn an_empty_hidden_paragraph_hands_its_page_break_on() {
    let body = plain("a", "") + &bare(&format!("{NEW_PAGE}{HIDDEN}")) + &plain("b", "");
    let one = (1, false);
    assert_eq!(pages_of(&body, "mark-empty-pbb"), [vec![one], vec![one]]);
    // Alone in its cell the paragraph stays: the row needs one.
    let alone = plain("a", "") + &boxed(&bare(HIDDEN)) + &plain("b", "");
    assert_eq!(texts_of(&alone, "mark-empty-cell").len(), 2);
}

#[test]
fn the_hidden_paragraph_a_floating_table_hangs_from_keeps_its_line() {
    // `sonda544.py`; carrier L5-144: only the first one after the table.
    let place = concat!(
        r#"<w:tblPr><w:tblpPr w:leftFromText="180" w:rightFromText="180" "#,
        r#"w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="227"/>"#
    );
    let float = boxed(&plain("f", "")).replace("<w:tblPr>", place);
    let (a, b) = (plain("a", ""), plain("b", ""));
    let (hidden, empty) = (bare(HIDDEN), bare(""));
    let body = |after: &str, tag: &str| texts_of(&format!("{a}{float}{after}{b}"), tag);
    let anchored = body(&empty, "mark-float-empty");
    assert_ne!(anchored, body("", "mark-float-none"));
    assert_eq!(body(&hidden, "mark-float-one"), anchored);
    assert_eq!(body(&hidden.repeat(3), "mark-float-three"), anchored);
    let below = format!("{empty}{hidden}");
    assert_eq!(body(&below, "mark-float-below"), anchored);
}

/// The lines of a body whose first list has a bullet at level 0 and whose
/// second and third ones count, the third from its third number.
fn listed(body: &str, tag: &str) -> Vec<String> {
    let level = |id: u32, start: u32, format: &str, text: &str| {
        format!(
            concat!(
                r#"<w:abstractNum w:abstractNumId="{0}"><w:lvl w:ilvl="0"><w:start w:val="{3}"/>"#,
                r#"<w:numFmt w:val="{1}"/><w:lvlText w:val="{2}"/></w:lvl></w:abstractNum>"#,
            ),
            id, format, text, start
        )
    };
    let numbering = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering xmlns:w="{}">{}{}{}"#,
            r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
            r#"<w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>"#,
            r#"<w:num w:numId="3"><w:abstractNumId w:val="2"/></w:num></w:numbering>"#,
        ),
        support::W_NS,
        level(0, 1, "bullet", "a"),
        level(1, 1, "lowerLetter", "%1"),
        level(2, 3, "lowerLetter", "%1"),
    );
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_numbering(&numbering);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = composed.document.pages[0].lines.iter();
    lines.map(|line| format!("{line:?}")).collect()
}

#[test]
fn an_empty_hidden_item_of_a_bullet_list_is_gone() {
    // `sonda589.py`; carrier L4-48.
    let item = |list: u32| {
        bare(&format!(
            r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{list}"/></w:numPr>{HIDDEN}"#
        ))
    };
    let (a, b) = (plain("a", ""), plain("b", ""));
    let body = |mid: &str, tag: &str| listed(&format!("{a}{mid}{b}"), tag);
    let without = body("", "mark-item-none");
    assert_eq!(body(&item(1), "mark-item-bullet"), without);
}

#[test]
fn an_empty_paragraph_below_a_hidden_text_reads_no_fixed_pitch() {
    // L-HIDDENPITCH (R-48), `sonda629.py`; carrier L4-48 page 24.
    let hidden = plain("nn", HIDDEN).replace("<w:r>", "<w:r><w:rPr><w:vanish/></w:rPr>");
    let (a, b) = (plain("a", ""), plain("b", ""));
    let pitch = |rule: &str| format!(r#"<w:spacing w:line="720" w:lineRule="{rule}"/>"#);
    let body = |mid: &str| texts_of(&format!("{a}{mid}{b}"), "mark-pitch");
    let natural = body(&bare(""));
    for rule in ["exact", "atLeast"] {
        let fixed = bare(&pitch(rule));
        assert_eq!(body(&(hidden.clone() + &fixed)), natural, "{rule}");
        assert_ne!(body(&(bare(HIDDEN) + &fixed)), natural, "{rule}: no text");
        let text = plain("c", &pitch(rule));
        assert_eq!(
            body(&(hidden.clone() + &text)),
            body(&text),
            "{rule}: with text"
        );
    }
    // The hidden text of a paragraph that stays does the same, blanks with it.
    for rule in ["exact", "atLeast"] {
        let own = plain("nn", &pitch(rule)).replace("<w:r>", "<w:r><w:rPr><w:vanish/></w:rPr>");
        assert_eq!(body(&own), natural, "{rule}: own");
        let blank = own.replace(
            "</w:p>",
            r#"<w:r><w:t xml:space="preserve"> </w:t></w:r></w:p>"#,
        );
        assert_eq!(body(&blank).last(), natural.last(), "{rule}: blank");
        let shown = own.replace("</w:p>", "<w:r><w:t>c</w:t></w:r></w:p>");
        assert_eq!(
            body(&shown),
            body(&plain("c", &pitch(rule))),
            "{rule}: shown"
        );
    }
    let multiple = bare(&pitch("auto"));
    assert_eq!(body(&(hidden + &multiple)), body(&multiple));
}

/// An item of the second or third list of `listed`.
fn item(list: u32, mark: &str, text: &str) -> String {
    plain(
        text,
        &format!(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{list}"/></w:numPr>{mark}"#),
    )
}

#[test]
fn a_hidden_item_of_a_counting_list_only_counts() {
    // L-HIDDENCOUNT (R-48), `sonda628.py`; carrier L4-125.
    let gone = [
        item(2, HIDDEN, "").replace("<w:r>", "<w:r><w:rPr><w:vanish/></w:rPr>"),
        bare(&format!(
            r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr>{HIDDEN}"#
        )),
    ];
    for (index, gone) in gone.iter().enumerate() {
        let hidden = item(2, "", "a") + gone + &item(2, "", "b");
        let third = item(2, "", "a") + &item(3, "", "b");
        let tag = format!("mark-count-{index}");
        assert_eq!(listed(&hidden, &tag), listed(&third, &tag), "{index}");
        // Before a table, whose cells count on.
        let hidden = item(2, "", "a") + gone + &boxed(&item(2, "", "b"));
        let third = item(2, "", "a") + &boxed(&item(3, "", "b"));
        assert_eq!(listed(&hidden, &tag), listed(&third, &tag), "{index}");
    }
}

#[test]
fn a_paragraph_with_hidden_text_alone_is_gone() {
    // L-HIDDENEMPTY (R-48), `sonda627.py`; carrier L4-125: the heading below
    // a hidden note keeps its own look.
    let note = |ppr: &str| {
        plain("nn", &format!("{ppr}{HIDDEN}")).replace("<w:r>", "<w:r><w:rPr><w:vanish/></w:rPr>")
    };
    let spaced = format!(r#"{RIGHT}<w:spacing w:before="300" w:after="500"/>"#);
    let (a, b) = (plain("a", ""), plain("b", ""));
    let bodies: [&dyn Fn(&str) -> String; 4] = [
        &|gone| format!("{a}{gone}{b}{a}"),
        &|gone| format!("{a}{gone}{gone}{b}{a}"),
        &|gone| format!("{a}{gone}{}", boxed(&b)),
        &|gone| boxed(&format!("{a}{gone}{b}")) + &a,
    ];
    for (index, body) in bodies.iter().enumerate() {
        let tag = format!("mark-note-{index}");
        assert_eq!(
            listed(&body(&note(&spaced)), &tag),
            listed(&body(""), &tag),
            "{index}"
        );
    }
    // A link whose text is hidden shows nothing either (L4-125).
    let link = note(&spaced)
        .replace("<w:r>", r#"<w:hyperlink w:anchor="x"><w:r>"#)
        .replace("</w:r>", "</w:r></w:hyperlink>");
    assert_eq!(
        listed(&bodies[0](&link), "mark-link"),
        listed(&bodies[0](""), "mark-link")
    );
    // Text that shows, a blank even, makes the first paragraph rule.
    let blank = plain(" ", &format!("{RIGHT}{HIDDEN}"));
    let body = |mid: &str, tag: &str| listed(&format!("{a}{mid}{b}"), tag);
    assert_ne!(body(&blank, "mark-blank"), body("", "mark-no-blank"));
}
