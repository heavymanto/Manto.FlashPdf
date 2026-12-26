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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-EATHEME (R-10): the eastAsia theme references resolve through the
//! per-script entry of the `w:themeFontLang w:eastAsia` language, then
//! through `a:ea` (`sonda209.py`, 72 documents).

mod common;

use common::{W_NS, settings_docx_with, wrap_body};
use docx_model::Block;
use docx_styles::Styles;
use ooxml_pkg::Package;

/// The eastAsia family of a run on `minorEastAsia`, for one `a:ea`, one
/// list of per-script entries and one bound language.
fn family(ea: &str, scripts: &[(&str, &str)], lang: Option<&str>) -> Option<String> {
    resolve(r#"w:eastAsiaTheme="minorEastAsia""#, "", ea, scripts, lang)
}

/// The same, for the `w:rFonts` slots of the document defaults and of the run.
fn resolve(
    defaults: &str,
    direct: &str,
    ea: &str,
    scripts: &[(&str, &str)],
    lang: Option<&str>,
) -> Option<String> {
    let entries: String = scripts
        .iter()
        .map(|(script, face)| format!(r#"<a:font script="{script}" typeface="{face}"/>"#))
        .collect();
    let side = |name: &str| {
        format!(
            r#"<a:{name}><a:latin typeface="Arial"/><a:ea typeface="{ea}"/><a:cs typeface=""/>{entries}</a:{name}>"#
        )
    };
    let theme = format!(
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="t"><a:themeElements><a:fontScheme name="f">{}{}</a:fontScheme></a:themeElements></a:theme>"#,
        side("majorFont"),
        side("minorFont"),
    );
    let binding = lang.map_or(String::new(), |lang| format!(r#" w:eastAsia="{lang}""#));
    let settings = format!(
        r#"<w:settings xmlns:w="{W_NS}"><w:themeFontLang w:val="en-US"{binding}/></w:settings>"#
    );
    let styles = format!(
        r#"<w:styles xmlns:w="{W_NS}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial" {defaults}/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
    );
    let bytes = settings_docx_with(
        &wrap_body(&format!(
            "<w:p><w:r><w:rPr><w:rFonts {direct}/></w:rPr><w:t>a</w:t></w:r></w:p>"
        )),
        Some(&styles),
        Some(&theme),
        Some(&settings),
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = docx_model::parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("a paragraph");
    };
    styles
        .resolve_run(paragraph, &paragraph.runs[0])
        .font_family_east_asia
}

const SCRIPTS: [(&str, &str); 4] = [
    ("Jpan", "MS Gothic"),
    ("Hang", "Batang"),
    ("Hans", "SimSun"),
    ("Hant", "PMingLiU"),
];

#[test]
fn the_bound_language_picks_the_entry_of_its_script() {
    for (lang, face) in [
        ("zh-CN", "SimSun"),
        ("ja-JP", "MS Gothic"),
        ("ko-KR", "Batang"),
        ("zh-TW", "PMingLiU"),
    ] {
        for ea in ["", "Meiryo"] {
            assert_eq!(
                family(ea, &SCRIPTS, Some(lang)).as_deref(),
                Some(face),
                "{lang}, a:ea {ea:?}"
            );
        }
    }
}

#[test]
fn without_an_entry_the_ea_slot_holds() {
    for (scripts, lang) in [
        (&SCRIPTS[..], None),
        (&SCRIPTS[..], Some("en-US")),
        (&[][..], Some("zh-CN")),
    ] {
        assert_eq!(family("Meiryo", scripts, lang).as_deref(), Some("Meiryo"));
        // A declared-empty slot is the empty name, as for `a:cs`.
        assert_eq!(family("", scripts, lang).as_deref(), Some(""));
    }
}

#[test]
fn the_theme_reference_beats_the_explicit_name() {
    // `sonda213.py`: on the run and in the styles alike.
    let both = r#"w:eastAsia="Meiryo" w:eastAsiaTheme="minorEastAsia""#;
    let named = r#"w:eastAsia="Meiryo""#;
    for (defaults, direct, face) in [
        (both, "", "SimSun"),
        (named, both, "SimSun"),
        (both, named, "Meiryo"),
    ] {
        assert_eq!(
            resolve(defaults, direct, "", &SCRIPTS, Some("zh-CN")).as_deref(),
            Some(face),
            "{defaults} | {direct}"
        );
    }
}
