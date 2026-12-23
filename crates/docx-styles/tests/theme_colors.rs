// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-CONNECTOR-INK): the theme's `a:clrScheme/a:accent1`
//! slot, the colour behind the `wps:style/a:lnRef
//! schemeClr="accent1"` references of the L5-201 connectors. The
//! measured law (verbale `TMP\l-connector-map2\verbale-round2.md`):
//! the golden's connector ink is the carrier theme's accent1
//! (4F81BD, the standard Office scheme) at full coverage. The
//! font-scheme reader (R-01 par. 4.4) stays untouched; the colour
//! scheme reads only the slot the law consults - `accent1` - in
//! both Word's spellings (`a:srgbClr/@val`, `a:sysClr/@lastClr`).
//! A missing scheme, slot or value resolves NOTHING (`None`,
//! never an error - the font-scheme precedent).

mod common;

use common::{W_NS, styled_docx_with, wrap_body};
use docx_styles::Styles;
use ooxml_pkg::Package;

/// A theme with a colour scheme: the carrier shape (L5-201) - the
/// font scheme the existing laws read, plus the standard Office
/// `a:clrScheme` with `accent1` as an `a:srgbClr`.
const CLR_THEME: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
    r#"<a:themeElements><a:fontScheme name="Office">"#,
    r#"<a:majorFont><a:latin typeface="Cambria"/></a:majorFont>"#,
    r#"<a:minorFont><a:latin typeface="Calibri"/></a:minorFont>"#,
    r#"</a:fontScheme>"#,
    r#"<a:clrScheme name="Office">"#,
    r#"<a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>"#,
    r#"<a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>"#,
    r#"<a:accent1><a:srgbClr val="4F81BD"/></a:accent1>"#,
    r#"</a:clrScheme>"#,
    r#"</a:themeElements></a:theme>"#,
);

/// The same scheme with `accent1` spelled as `a:sysClr/@lastClr`
/// (the dk1/lt1 spelling Word writes for the system slots).
const SYSCLR_THEME: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
    r#"<a:themeElements><a:clrScheme name="Office">"#,
    r#"<a:accent1><a:sysClr val="accent1" lastClr="4F81BD"/></a:accent1>"#,
    r#"</a:clrScheme></a:themeElements></a:theme>"#,
);

/// The minimal styles part: the theme slot resolution needs no
/// style at all, the part only anchors the package shape.
fn base_styles() -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        W_NS
    )
}

fn styles_with(theme: &str) -> Styles {
    let bytes = styled_docx_with(&wrap_body(r#"<w:p/>"#), Some(&base_styles()), Some(theme));
    let package = Package::from_bytes(&bytes).expect("package opens");
    Styles::from_package(&package).expect("styles open")
}

#[test]
fn theme_accent1_reads_the_clr_scheme_slot() {
    let styles = styles_with(CLR_THEME);
    assert_eq!(
        styles.theme_accent1(),
        Some([0x4F, 0x81, 0xBD]),
        "the accent1 slot resolves to the scheme colour"
    );
}

#[test]
fn theme_accent1_reads_the_sysclr_last_colour() {
    let styles = styles_with(SYSCLR_THEME);
    assert_eq!(
        styles.theme_accent1(),
        Some([0x4F, 0x81, 0xBD]),
        "the sysClr spelling resolves through lastClr"
    );
}

#[test]
fn theme_accent1_without_a_scheme_stays_none() {
    // The font-scheme-only theme (the corpus shape, the existing
    // THEME constant) resolves no colour - `None`, never an error.
    let styles = styles_with(common::THEME);
    assert_eq!(styles.theme_accent1(), None);
}
