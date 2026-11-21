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

//! The window icon (T15q, the `mrp-gui\src\icona.rs` pattern,
//! ADR-0014): the same project PNG that the file carries decodes to
//! the 8-bit RGBA points the viewport wants - in the title bar and
//! in the taskbar. The `png` crate is already in the tree through
//! eframe: zero new crates (ADR-0013 census).

use std::io::Cursor;

use eframe::egui::IconData;

/// The project PNG icon.
pub const PNG: &[u8] = include_bytes!("../assets/icon.png");

/// The icon as the window wants it: 8-bit RGBA points. `None` if the
/// PNG is not 8-bit RGBA (it is: a test pins the format).
pub fn icona_finestra() -> Option<IconData> {
    let mut lettore = png::Decoder::new(Cursor::new(PNG)).read_info().ok()?;
    let mut punti = vec![0; lettore.output_buffer_size()?];
    let quadro = lettore.next_frame(&mut punti).ok()?;
    if quadro.color_type != png::ColorType::Rgba || quadro.bit_depth != png::BitDepth::Eight {
        return None;
    }
    punti.truncate(quadro.buffer_size());
    Some(IconData {
        rgba: punti,
        width: quadro.width,
        height: quadro.height,
    })
}
