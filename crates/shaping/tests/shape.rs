// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
    }];
    let error = shaper.shape(&runs).unwrap_err();
    assert!(
        matches!(error, ShapingError::InvalidFace { face_index: 7 }),
        "unexpected error: {error:?}"
    );
}
