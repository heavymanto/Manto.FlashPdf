// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The GUI crate of MantoConvertPdf (interface I-13): a headless
//! session core (`core`, all of the unit-testable surface) and a thin
//! native-windows-gui layer (`shell`) that only draws and forwards.
//! The GUI never contains conversion, discovery or merge logic: it
//! presents a batch and marshals its events.

pub mod core;
pub mod icons;
pub mod lang;
pub mod paint;
pub mod settings;
pub mod shell;
pub mod temi;
pub mod texts;
pub mod theme;
