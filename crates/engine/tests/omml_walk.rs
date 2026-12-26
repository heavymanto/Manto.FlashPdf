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

//! L1 tests of the math-zone honest reasons (T27a, the engine half
//! of the I-02 amendment ratified 22 Nov 2026): the parser models the
//! zones and stays silent, the walk owns the `Feature::Math` reasons
//! at the host paragraph - pattern T21a. Until T27c renders the
//! formulas, every zone keeps one reason under the zone element name
//! (`m:oMath`), and every out-of-perimeter construct recorded on the
//! zone (R-16 Q1 perimeter) adds one reason under its own name, once
//! per (kind, location). Host locations: `body[i]` for paragraphs and
//! tables, the part name for header/footer parts, `notes[id]` for
//! note flows. Visible behavior only: the fallback decision.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: docDefaults give the default run the probe face
/// at 11 pt and zero the paragraph spacing (the shared shape of the
/// engine suites).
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

/// A probe run's `rPr` at 11 pt.
const RPR: &str = r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#;

/// One text run.
#[track_caller]
fn run(text: &str) -> String {
    format!(r#"<w:r>{RPR}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// One paragraph of raw run-level XML.
fn paragraph(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

/// One in-perimeter math zone (the sci-10 fraction shape).
const ZONE_FRACTION: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:r><m:t>x=</m:t></m:r>"#,
    r#"<m:f>"#,
    r#"<m:num><m:r><m:t>-b&#177;&#8730;&#916;</m:t></m:r></m:num>"#,
    r#"<m:den><m:r><m:t>2a</m:t></m:r></m:den>"#,
    r#"</m:f>"#,
    r#"</m:oMath>"#,
);

/// One zone carrying the given out-of-perimeter constructs.
fn zone_with(constructs: &str) -> String {
    format!(r#"<m:oMath><m:r><m:t>a</m:t></m:r>{constructs}</m:oMath>"#)
}

/// Composes a document with the given extra body XML (and the
/// optional header and footnotes parts).
fn compose(
    dir: &TempDir,
    body: &str,
    header: Option<&str>,
    footnotes: Option<&str>,
) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    if let Some(xml) = header {
        spec = spec.with_header(xml);
    }
    if let Some(xml) = footnotes {
        spec = spec.with_footnotes(xml);
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The decision reasons as "Debug-of-feature@location" strings.
#[track_caller]
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

#[test]
fn zone_keeps_the_honest_math_reason_at_the_host_paragraph() {
    // The zone is model vocabulary now (the parser is silent), but
    // the formula does not render until T27c: the walk keeps the
    // honest reason under the zone element name, at the host
    // paragraph's body location.
    let dir = TempDir::new("math-body");
    let body = paragraph(&format!("{}{ZONE_FRACTION}", run("Formula: ")));
    let composed = compose(&dir, &body, None, None);
    assert_eq!(
        reasons(&composed),
        vec!["Math(\"m:oMath\")@body[0]".to_owned()],
        "one reason per zone, at the host paragraph"
    );
}

#[test]
fn out_of_perimeter_constructs_reason_once_per_kind() {
    // Two `m:bar` and one `m:phant` inside one zone (T29 moved `m:d`,
    // `m:m`, `m:eqArr`, `m:limLow` and `m:acc` into the perimeter,
    // T29b moved `m:box` in as a transparent wrapper, DOCX-NEW causa
    // 17 moved `m:rad` and `m:sPre` in): the zone reason plus one
    // reason per construct kind, deduplicated.
    let dir = TempDir::new("math-kinds");
    let zone = zone_with(concat!(
        r#"<m:bar><m:e><m:r><m:t>b</m:t></m:r></m:e></m:bar>"#,
        r#"<m:phant><m:e><m:r><m:t>c</m:t></m:r></m:e></m:phant>"#,
        r#"<m:bar><m:e><m:r><m:t>e</m:t></m:r></m:e></m:bar>"#,
    ));
    let body = paragraph(&zone);
    let composed = compose(&dir, &body, None, None);
    assert_eq!(
        reasons(&composed),
        vec![
            "Math(\"m:oMath\")@body[0]".to_owned(),
            "Math(\"m:bar\")@body[0]".to_owned(),
            "Math(\"m:phant\")@body[0]".to_owned(),
        ],
        "the zone reason first, then one per construct kind in first-encounter order"
    );
}

#[test]
fn box_and_limupp_do_not_add_their_own_reasons() {
    // T29b: the transparent `m:box` and the `m:limUpp` are perimeter
    // vocabulary - whatever the zone's own state, neither construct
    // adds a reason under its own name (before T29b the box carried
    // `Math("m:box")` and the upper limit `Math("m:limUpp")`).
    let dir = TempDir::new("math-t29b");
    let zone = concat!(
        r#"<m:oMath><m:r><m:t>a</m:t></m:r>"#,
        r#"<m:box><m:boxPr><m:opEmu/></m:boxPr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:box>"#,
        r#"<m:limUpp><m:e><m:r><m:t>P</m:t></m:r></m:e><m:lim><m:r><m:t>0</m:t></m:r></m:lim></m:limUpp>"#,
        r#"</m:oMath>"#,
    );
    let body = paragraph(zone);
    let composed = compose(&dir, &body, None, None);
    let found = reasons(&composed);
    assert!(
        !found.iter().any(|r| r.contains("m:box")),
        "the transparent box adds no reason: {found:?}"
    );
    assert!(
        !found.iter().any(|r| r.contains("m:limUpp")),
        "the upper limit adds no reason: {found:?}"
    );
}

#[test]
fn each_host_paragraph_carries_its_own_location() {
    let dir = TempDir::new("math-locations");
    let body = format!("{}{}", paragraph(ZONE_FRACTION), paragraph(ZONE_FRACTION));
    let composed = compose(&dir, &body, None, None);
    assert_eq!(
        reasons(&composed),
        vec![
            "Math(\"m:oMath\")@body[0]".to_owned(),
            "Math(\"m:oMath\")@body[1]".to_owned(),
        ],
        "one reason line per host paragraph"
    );
}

#[test]
fn math_in_a_table_cell_reasons_at_the_table_body_location() {
    // The T21a table shape: the reason of a zone inside a cell (or a
    // nested table) lands on the table's own body location.
    let dir = TempDir::new("math-table");
    let cell = paragraph(ZONE_FRACTION);
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4675"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        cell
    );
    let composed = compose(&dir, &table, None, None);
    assert_eq!(
        reasons(&composed),
        vec!["Math(\"m:oMath\")@body[0]".to_owned()],
        "the table carries the reason of its cells"
    );
}

#[test]
fn math_in_a_header_part_reasons_at_the_part_name() {
    let dir = TempDir::new("math-header");
    let header = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:hdr xmlns:w="{}" xmlns:m="{}">"#,
            r#"<w:p>{}{}</w:p>"#,
            r#"</w:hdr>"#,
        ),
        support::W_NS,
        support::M_NS,
        run("Hdr: "),
        ZONE_FRACTION
    );
    let composed = compose(&dir, "", Some(&header), None);
    assert_eq!(
        reasons(&composed),
        vec!["Math(\"m:oMath\")@word/header1.xml".to_owned()],
        "a per-page part reasons once, at its part name"
    );
}

#[test]
fn math_nested_in_a_note_reasons_at_the_note_location() {
    // A resolving reference renders (no Footnote reason); the math
    // zone inside the note's own paragraph reasons at the note's
    // location (the T21b nested shape).
    let dir = TempDir::new("math-note");
    let reference = format!(r#"<w:r>{RPR}<w:footnoteReference w:id="1"/></w:r>"#);
    let body = paragraph(&format!("{}{}", run("Nota"), reference));
    let separator_entries = concat!(
        r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr>"#,
        r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
        r#"<w:r><w:separator/></w:r></w:p></w:footnote>"#,
        r#"<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr>"#,
        r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
        r#"<w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#,
    );
    let footnotes = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:footnotes xmlns:w="{}" xmlns:m="{}">"#,
            r#"{}"#,
            r#"<w:footnote w:id="1"><w:p>{}{}</w:p></w:footnote>"#,
            r#"</w:footnotes>"#,
        ),
        support::W_NS,
        support::M_NS,
        separator_entries,
        run(" Una"),
        ZONE_FRACTION
    );
    let composed = compose(&dir, &body, None, Some(&footnotes));
    assert_eq!(
        reasons(&composed),
        vec!["Math(\"m:oMath\")@footnotes[1]".to_owned()],
        "the note carries the reason of its own paragraphs"
    );
}
