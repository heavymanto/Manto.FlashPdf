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

//! T15q RED: the window icon (pattern `mrp-gui\src\icona.rs` +
//! `mrp-gui\tests\icona.rs`, ADR-0014). The same project PNG that
//! `build.rs` embeds for Explorer decodes to the RGBA points the
//! viewport wants - the `png` crate is already in the tree through
//! eframe, zero new crates. The sample points are read with another
//! program (System.Drawing), never from the code under test.
//! RED: the module does not exist yet (E0432).

use gui::icona::{PNG, icona_finestra};

#[test]
fn the_window_icon_is_the_png_decoded_to_rgba() {
    let i = icona_finestra().expect("the window icon decodes");
    assert_eq!((i.width, i.height), (64, 64));
    assert_eq!(i.rgba.len(), 64 * 64 * 4);
    let punto = |x: usize, y: usize| -> [u8; 4] {
        let k = (y * 64 + x) * 4;
        [i.rgba[k], i.rgba[k + 1], i.rgba[k + 2], i.rgba[k + 3]]
    };
    // corners almost opaque, the center blue
    assert_eq!(punto(0, 0), [12, 19, 35, 220]);
    assert_eq!(punto(63, 0), [24, 41, 61, 221]);
    assert_eq!(punto(32, 32), [61, 150, 205, 255]);
    assert_eq!(punto(10, 50), [0, 2, 14, 255]);
    assert_eq!(punto(63, 63), [11, 18, 34, 222]);
    // the embedded PNG is the project asset, byte for byte
    assert_eq!(PNG, include_bytes!("../assets/icon.png"));
}

#[test]
fn the_png_of_the_project_is_what_the_icon_says_it_is() {
    // 64 x 64, 8 bit, RGBA: the header read by hand
    // (`u32::from_be_bytes`, the IHDR is big-endian).
    assert_eq!(&PNG[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&PNG[12..16], b"IHDR");
    assert_eq!(u32::from_be_bytes([PNG[16], PNG[17], PNG[18], PNG[19]]), 64);
    assert_eq!(u32::from_be_bytes([PNG[20], PNG[21], PNG[22], PNG[23]]), 64);
    assert_eq!((PNG[24], PNG[25]), (8, 6), "bit depth 8, color type RGBA");
}
