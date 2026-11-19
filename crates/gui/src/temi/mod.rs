// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The MantoPad themes of the new egui shell (T15p, ADR-0013/0014):
//! `term` is the verbatim port of the Manto.RustPad theme engine
//! (six themes + the Windows console ANSI table), `stile` is the
//! verbatim port of the egui palette that paints panels, popups
//! and selections. Pure additive: the nwg shell keeps its own
//! two-theme `crate::theme` until T15q replaces it.

pub mod stile;
pub mod term;
