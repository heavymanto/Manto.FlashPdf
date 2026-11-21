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

//! Configuration of the cascade sources (R-10 par. 4.1).

use std::path::PathBuf;

/// The sources of the font cascade, in precedence order.
#[derive(Debug, Clone, Default)]
pub struct FontStoreConfig {
    /// Configured directories, in order of precedence. Each may be
    /// missing: the cascade continues with a note.
    pub extra_dirs: Vec<PathBuf>,
    /// The OFL bundle of the product (Carlito/Caladea/Liberation,
    /// versions pinned by a dedicated ADR). Optional: the bench never
    /// needs it (every family the corpus requests is installed).
    pub bundle_dir: Option<PathBuf>,
    /// Include the system fonts (canonical Windows directories).
    /// `false` in the L1 tests, which must be hermetic.
    pub include_system: bool,
}
