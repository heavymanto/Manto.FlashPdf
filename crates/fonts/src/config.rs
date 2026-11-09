// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
