// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 tests of the PostScript name law (DOCX-NEW campaign, causa 14
//! L-PSNAME): the name an embedded font carries in the PDF is the
//! face's REAL PostScript name — nameID 6 of the name table — not a
//! family/subfamily pair constructed by us. LibreOffice emits the real
//! names (`TimesNewRomanPSMT`, `SymbolMT`, `Wingdings-Regular`,
//! `CourierNewPSMT` — verified with fontTools on the system fonts);
//! our constructed names invented `-Normal`/`-Negreta` suffixes
//! because `name_string` prefers Windows records and the first
//! Windows nameID 2 record of the Microsoft fonts is the ITALIAN one
//! (langID 1027: "Negreta"/"Normal"). nameID 6 records are uniform in
//! every language, so reading them is immune to the localization.
//!
//! The support builder already writes nameID 6 as
//! `{family}-{subfamily}` with spaces stripped: for the regular probe
//! face that is `Probe-Regular`, where the old construction produced
//! just `Probe` (the suffix is dropped for the plain subfamily).

mod support;

use fonts::{FontStore, FontStoreConfig, FontStyle};
use support::{FontSpec, TempDir, ttf};

const PLAIN: FontStyle = FontStyle {
    bold: false,
    italic: false,
};
const BOLD: FontStyle = FontStyle {
    bold: true,
    italic: false,
};

/// Opens a hermetic store (`include_system = false`) on one fixture
/// directory carrying the given files.
fn store_with(files: &[(&str, Vec<u8>)]) -> FontStore {
    let dir = TempDir::new("ps-name");
    for (name, bytes) in files {
        dir.write(name, bytes);
    }
    FontStore::open(&FontStoreConfig {
        extra_dirs: vec![dir.path().to_path_buf()],
        bundle_dir: None,
        include_system: false,
    })
    .expect("open hermetic store")
}

#[test]
fn selection_exposes_the_face_postscript_name() {
    // Law L-PSNAME, data side: the store carries the real PostScript
    // name of the selected face. The builder writes nameID 6 =
    // "Probe-Regular" for the regular probe face; today no field
    // exposes it.
    let store = store_with(&[("font.ttf", ttf(&FontSpec::new("Probe", "Regular")))]);
    let selected = store.select("Probe", PLAIN);
    assert_eq!(selected.postscript_name.as_deref(), Some("Probe-Regular"));
}

#[test]
fn selection_exposes_the_postscript_name_of_every_style() {
    // The bold face of a family: nameID 6 = "Probe-Bold" - the name is
    // data carried by each face, not a construction.
    let store = store_with(&[
        ("regular.ttf", ttf(&FontSpec::new("Probe", "Regular"))),
        ("bold.ttf", ttf(&FontSpec::new("Probe", "Bold"))),
    ]);
    let selected = store.select("Probe", BOLD);
    assert_eq!(selected.postscript_name.as_deref(), Some("Probe-Bold"));
}
