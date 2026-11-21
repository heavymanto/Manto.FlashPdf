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

//! Anti zip-bomb limits (I-01, reviewer decision 2).

/// Safety limits applied while opening and reading a package.
///
/// These are safety valves against decompression bombs (a hostile
/// archive declaring terabytes), not tight quotas: real documents
/// stay far below every default. The engine can override any of them
/// (decision 2 of I-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackageOptions {
    /// Maximum number of parts in the package (measure 1).
    pub max_parts: usize,
    /// Maximum declared uncompressed size of a single part, in bytes
    /// (measure 2).
    pub max_part_size: u64,
    /// Maximum declared uncompressed total across all parts, in bytes
    /// (measure 3).
    pub max_total_uncompressed: u64,
}

impl Default for PackageOptions {
    fn default() -> Self {
        Self {
            // Real .docx files stay in the hundreds of parts even
            // with heavy media; 10_000 stops part floods.
            max_parts: 10_000,
            // A single part above 256 MiB is exceptional even for
            // huge embedded media.
            max_part_size: 256 * 1024 * 1024,
            // 2 GiB of declared uncompressed content is far above any
            // real document and stops archive bombs.
            max_total_uncompressed: 2 * 1024 * 1024 * 1024,
        }
    }
}
