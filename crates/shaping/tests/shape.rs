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

//! L1 suite of the shaper contract (task T10, interface I-05): the
//! typed error path. `Shaper::shape` fails only on unparseable face
//! bytes - defense in depth over the I-04 `load` verification - and
//! the failure is a typed error, never a panic (plan rule 8).

use std::sync::Arc;

use fonts::FontFace;
use shaping::{ShapeRun, Shaper, ShapingError};

#[test]
fn unparseable_face_bytes_fail_with_the_typed_error() {
    let shaper = Shaper::new();
    let face = FontFace {
        bytes: Arc::from(&b"not a font at all"[..]),
        face_index: 7,
    };
    let runs = [ShapeRun {
        text: "abc".to_string(),
        face,
        size_pt: 11.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }];
    let error = shaper.shape(&runs).unwrap_err();
    assert!(
        matches!(error, ShapingError::InvalidFace { face_index: 7 }),
        "unexpected error: {error:?}"
    );
}
