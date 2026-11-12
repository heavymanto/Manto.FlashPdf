// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The name of the native DLL (micro-task T14c, the MantoConvertPdf
//! rename): the `ffi` crate builds the C ABI of the product as a
//! `cdylib`, and the artifact name is the product name. The name
//! lives in the crate manifest, so the pin reads the manifest -
//! the declaration-test precedent (the signature pins of T12/T14).
//!
//! RED stage: runtime - the manifest has no `[[lib]]` name yet, so
//! the artifact is still `ffi.dll`.

#[test]
fn the_native_dll_is_named_mantoconvert() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        manifest.contains("[[lib]]"),
        "the ffi crate must declare its lib section"
    );
    assert!(
        manifest.contains("name = \"mantoconvert\""),
        "the cdylib artifact must be mantoconvert.dll (the product name), \
         not the anonymous ffi.dll"
    );
}
