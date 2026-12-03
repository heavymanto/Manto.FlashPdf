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
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the localized family names (DOCX-NEW micro-causa 21,
//! L-LOCALNAME): a real CJK font carries SEVERAL nameID 1 records -
//! the English family under en-US and the localized one under its
//! own Windows langID (simsun.ttc: "SimSun" 0x0409 + "宋体" 0x0804;
//! msyh.ttc: "Microsoft YaHei" + "微软雅黑"). LibreOffice resolves
//! BOTH; the store indexed only the first Windows record, so a
//! document declaring the localized name fell into the substitution
//! chain while its font sat installed - the "font mancante" of the
//! AMBIENTALE documents that were not missing at all.
//!
//! Every fixture carries a DECOY font that sorts FIRST: with a
//! single-font store the LastResort ("first available face") masks
//! the miss and returns the right file by accident - the probe of
//! the first RED draft measured it (select hit the decoy with
//! `approximated = false`).

mod support;

use std::path::PathBuf;

use fonts::{FontStore, FontStoreConfig, FontStyle};
use support::{FontSpec, TempDir, ttf};

/// Opens a hermetic store on the fixture directory (the store.rs
/// harness).
fn open_store(extra_dirs: Vec<PathBuf>, bundle_dir: Option<PathBuf>) -> FontStore {
    FontStore::open(&FontStoreConfig {
        extra_dirs,
        bundle_dir,
        include_system: false,
    })
    .expect("the hermetic store opens")
}

#[test]
fn localized_family_name_selects_the_same_face() {
    // The simsun shape: one face, two nameID 1 records (en-US
    // "SimSun", zh-CN "宋体"), plus the decoy that sorts first - a
    // document declaring the localized name must hit the right face,
    // not the LastResort first-available.
    let dir = TempDir::new("localized-select");
    let mut spec = FontSpec::new("SimSun", "Regular");
    spec.localized_names = vec![(0x0804, "宋体".to_string())];
    dir.write("a-decoy.ttf", &ttf(&FontSpec::new("DecoyFace", "Regular")));
    dir.write("b-simsun.ttf", &ttf(&spec));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let selected = store.select("宋体", FontStyle::default());
    assert_eq!(
        selected.path.file_name().and_then(|n| n.to_str()),
        Some("b-simsun.ttf"),
        "the localized name selects its own face, not the decoy"
    );
    assert_eq!(selected.subfamily, "Regular");
}

#[test]
fn english_name_keeps_working_after_the_localized_registration() {
    // Control: the English key stays the canonical spelling of the
    // same bucket - both names address one face.
    let dir = TempDir::new("localized-both");
    let mut spec = FontSpec::new("SimSun", "Regular");
    spec.localized_names = vec![(0x0804, "宋体".to_string())];
    dir.write("a-decoy.ttf", &ttf(&FontSpec::new("DecoyFace", "Regular")));
    dir.write("b-simsun.ttf", &ttf(&spec));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let selected = store.select("SimSun", FontStyle::default());
    assert_eq!(
        selected.path.file_name().and_then(|n| n.to_str()),
        Some("b-simsun.ttf")
    );
}

#[test]
fn localized_name_alongside_the_typographic_alias() {
    // The msyh.ttc modern shape: the typographic family (nameID 16)
    // coexists with a localized nameID 1 - every record of both
    // family ids registers its key.
    let dir = TempDir::new("localized-16");
    let mut spec = FontSpec::new("Probe YaHei", "Regular");
    spec.typographic_family = Some("Microsoft YaHei".to_string());
    spec.localized_names = vec![(0x0804, "微软雅黑".to_string())];
    dir.write("a-decoy.ttf", &ttf(&FontSpec::new("DecoyFace", "Regular")));
    dir.write("b-yahei.ttf", &ttf(&spec));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let selected = store.select("微软雅黑", FontStyle::default());
    assert_eq!(
        selected.path.file_name().and_then(|n| n.to_str()),
        Some("b-yahei.ttf"),
        "the localized name selects its own face, not the decoy"
    );
}
