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

//! The name of the native DLL (micro-task T14c, the MantoFlashPdf
//! rename): the `ffi` crate builds the C ABI of the product as a
//! `cdylib`, and the artifact name is the product name. The name
//! lives in the crate manifest, so the pin reads the manifest -
//! the declaration-test precedent (the signature pins of T12/T14).
//!
//! RED stage: runtime - the manifest has no `[[lib]]` name yet, so
//! the artifact is still `ffi.dll`.

#[test]
fn the_native_dll_is_named_mantoflashpdf() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        manifest.contains("[lib]"),
        "the ffi crate must declare its lib section"
    );
    assert!(
        manifest.contains("name = \"mantoflashpdf\""),
        "the cdylib artifact must be mantoflashpdf.dll (the product name), \
         not the anonymous ffi.dll"
    );
}
