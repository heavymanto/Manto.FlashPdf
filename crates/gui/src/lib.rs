// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The GUI crate of MantoConvertPdf (interface I-13): a headless
//! session core (`core`, all of the unit-testable surface) and a thin
//! egui shell (`finestra`, series T15p-T15t) that only draws and
//! forwards. The GUI never contains conversion, discovery or merge
//! logic: it presents a batch and marshals its events.

pub mod core;
pub mod finestra;
pub mod icona;

pub mod icone;
pub mod lang;
pub mod settings;
pub mod temi;
pub mod texts;
