// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Multi-document batch (interface I-09, ratified 11 Nov 2026):
//! discovery of the files to convert (explicit list, or directory
//! with glob filter and optional recursion), deterministic
//! ordering, separate PDFs or one merged PDF, skip/overwrite of
//! existing outputs, dry-run, typed report and a progress trait
//! that CLI and GUI each implement their own way.
//!
//! The engine is injected: `run` receives a `&Engine` and never
//! builds one. The merge fuses the `RenderDocument`s MRP produced
//! in the same batch (I-07 amendment) - no arbitrary PDF is ever
//! parsed. Sequential in T13 (I-09 Q12); rayon arrives at T14.
//!
//! RED stage of T13: the contract types do not exist yet.
