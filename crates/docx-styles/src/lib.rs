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

//! Style resolution for the document model (I-03, task T08):
//! document defaults, style inheritance (`basedOn`), linked
//! character styles and theme fonts - everything that turns the
//! style ids of the [`docx_model`] vocabulary into effective
//! properties.
//!
//! [`Styles`] opens `word/styles.xml` and the theme of a package
//! once, scans the style references of the document part and
//! precomputes the merge of every style chain the document can
//! reach (rule R-01). Resolution is then two pure calls:
//! [`Styles::resolve_paragraph`] and [`Styles::resolve_run`]
//! return I-02 vocabulary values; the theme references are
//! consumed, `font_family` carries the resolved name. The runs
//! nested in hyperlinks are resolved by the caller with the same
//! call - the resolver stays pure and walks nothing.
//!
//! A valid document is never refused: broken references, `basedOn`
//! cycles, duplicates and vocabulary gaps become notes and counts
//! in the [`StyleReport`]; only unreadable parts or malformed XML
//! raise a [`StylesError`].

mod cascade;
mod error;
mod numbering;
mod part;
mod report;
mod resolver;
mod theme;
mod xml;

pub use error::StylesError;
pub use numbering::{
    NumberSide, NumberSuffix, NumberingFormat, NumberingInstance, NumberingLevel, PictureBullet,
};
pub use report::{DroppedProperty, Property, StyleNote, StyleReport, StyleType, ThemeSlot};
pub use resolver::{CellMargins, Styles, TableCondProps, TableConditional, TableResolution};
