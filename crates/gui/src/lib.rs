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

//! The GUI crate of MantoConvertPdf (interface I-13): a headless
//! session core (`core`, all of the unit-testable surface) and a thin
//! egui shell (`finestra`, series T15p-T15t) that only draws and
//! forwards. The GUI never contains conversion, discovery or merge
//! logic: it presents a batch and marshals its events.

pub mod core;
pub mod finestra;
#[cfg(feature = "mockup")]
pub mod fixture;
pub mod fonti;
pub mod icona;

pub mod icone;
pub mod lang;
pub mod settings;
pub mod stato;
pub mod tema;
pub mod texts;
pub mod tratto;
