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

//! L1 tests of the level-declared numbering tab stop (law
//! L-NUMTAB-STOP, diagnosis `TMP\diag-130\`, probes
//! `TMP\diag-130\probe\`): a `w:tab w:val="num" w:pos` in the level
//! `w:pPr/w:tabs` is the numbering tab stop of that level. The parse
//! side reads it into `NumberingLevel::tab_stop_tw`; `None` = no
//! declaration. A `clear` or any other `w:val` never enters it.

mod common;

use common::{THEME, W_NS, numbered_docx_with, wrap_body};
use docx_model::parse;
use docx_styles::Styles;
use mantoconvert_units::Twips;

fn resolve_numbering(numbering_xml: &str) -> Styles {
    let bytes = numbered_docx_with(&wrap_body(""), None, Some(THEME), Some(numbering_xml));
    let package = ooxml_pkg::Package::from_bytes(&bytes).expect("package opens");
    parse(&package).expect("parse succeeds");
    Styles::from_package(&package).expect("styles open")
}

fn numbering(level_ppr: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="14">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr>{}</w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="16"><w:abstractNumId w:val="14"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        W_NS, level_ppr
    )
}

#[test]
fn level_num_stop_is_parsed_into_the_level() {
    let styles = resolve_numbering(&numbering(
        r#"<w:tabs><w:tab w:val="num" w:pos="720"/></w:tabs><w:ind w:left="864" w:hanging="504"/>"#,
    ));
    let level = &styles.numbering_instance(16).expect("numId 16").levels[&0];
    assert_eq!(level.tab_stop_tw, Some(Twips::new(720)));
    assert_eq!(level.left_tw, Twips::new(864));
}

#[test]
fn level_without_tabs_has_no_stop() {
    let styles = resolve_numbering(&numbering(r#"<w:ind w:left="864" w:hanging="504"/>"#));
    let level = &styles.numbering_instance(16).expect("numId 16").levels[&0];
    assert_eq!(level.tab_stop_tw, None);
}

#[test]
fn level_clear_tab_is_not_a_num_stop() {
    let styles = resolve_numbering(&numbering(
        r#"<w:tabs><w:tab w:val="clear" w:pos="720"/></w:tabs><w:ind w:left="864" w:hanging="504"/>"#,
    ));
    let level = &styles.numbering_instance(16).expect("numId 16").levels[&0];
    assert_eq!(level.tab_stop_tw, None);
}

