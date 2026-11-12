// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Image references in the model (I-02 decision 4): the bytes stay
//! in the package, the model carries the reference and the declared
//! dimensions only. `pdf-out` reads the part when it is used.

use mantoconvert_units::Emu;

/// Reference to an image part of the package (I-02).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageRef {
    /// Canonical name of the media part (e.g.
    /// `word/media/image1.png`). Lazy: the bytes are not in the
    /// model.
    pub part: String,
    /// Declared size of the image.
    pub dimensions: Dimensions,
    /// How the image sits in the text. Inline is the MVP;
    /// [`WrapKind::Anchored`] goes to the unsupported list.
    pub wrap: WrapKind,
}

/// Declared size of an image, in EMU (I-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dimensions {
    pub width: Emu,
    pub height: Emu,
}

/// How an image sits in the text (I-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WrapKind {
    /// Flows with the text (MVP).
    #[default]
    Inline,
    /// Anchored to the page: not rendered in the MVP, reported as
    /// [`Feature::AnchoredImage`](crate::Feature::AnchoredImage).
    Anchored,
}
