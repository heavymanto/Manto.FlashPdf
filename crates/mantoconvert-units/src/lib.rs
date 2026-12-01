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

//! Typed units shared by `docx-model`, `fonts` and `layout`
//! (interface I-11, ADR-0001): `Twips`, `HalfPoints`, `Emu`.
//!
//! OOXML measures everything in unit-specific integers: twentieths
//! of a point for layout distances, half points for font sizes,
//! English Metric Units for images and shapes. Mixing them is the
//! classic source of silent layout bugs, so each unit is a distinct
//! type and there is **no implicit conversion**: the explicit
//! factors live here, in one place, pinned by tests.
//!
//! The units are tiny value types (`Copy`): they travel by value
//! through the whole pipeline.

/// Twentieths of a point: layout distances in WordprocessingML
/// (margins, indents, spacing, table grids). Signed, because
/// indents and offsets can be negative (ST_SignedTwipsMeasure).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Twips(i32);

impl Twips {
    /// 1 twip = 635 EMU, exactly.
    pub const EMU_PER_TWIP: i64 = 635;
    /// 20 twips = 1 point, exactly.
    pub const TWIPS_PER_POINT: i32 = 20;

    #[doc(alias = "of")]
    pub const fn new(value: i32) -> Self {
        Self(value)
    }

    /// One ST_TwipsMeasure value (DOCX-NEW campaign, causa 7, law
    /// L-UMASURE): a signed twip integer (`"240"`) or a universal
    /// measure - a decimal with a unit suffix (`"612pt"`,
    /// `"1.5cm"`) - converted at the ECMA-376 Part 1 §22.9.2.15
    /// factors, rounded to the nearest twip. The strict-OOXML
    /// documents write their lengths in that form. `None` when the
    /// string is neither (an unknown unit is malformed input).
    pub fn parse_measure(raw: &str) -> Option<Self> {
        if let Ok(twips) = raw.parse::<i32>() {
            return Some(Self(twips));
        }
        let split = raw
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .map(|index| raw.split_at(index))?;
        let value: f64 = split.0.parse().ok()?;
        let factor = match split.1 {
            "pt" => 20.0,
            "pc" => 240.0,
            "in" => 1440.0,
            "cm" => 1440.0 / 2.54,
            "mm" => 1440.0 / 25.4,
            _ => return None,
        };
        let twips = (value * factor).round();
        if twips >= i32::MIN as f64 && twips <= i32::MAX as f64 {
            Some(Self(twips as i32))
        } else {
            None
        }
    }

    /// The raw twips value.
    pub const fn get(self) -> i32 {
        self.0
    }

    /// Convert to EMU (exact: `635` EMU per twip).
    pub const fn to_emu(self) -> Emu {
        Emu(self.0 as i64 * Self::EMU_PER_TWIP)
    }

    /// Convert to typographic points (exact: 20 twips per point).
    pub fn to_points(self) -> f64 {
        self.0 as f64 / Self::TWIPS_PER_POINT as f64
    }
}

/// Half points: font sizes in WordprocessingML (24 = 12 pt, the
/// Word default body size). Unsigned (ST_HpsMeasure).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct HalfPoints(u32);

impl HalfPoints {
    /// 1 half-point = 6350 EMU, exactly (1 point = 12700 EMU, one
    /// half = 6350). ADR-0001 originally recorded 127 EMU here -
    /// off by a factor of 50; caught by the cross-check test of
    /// this crate and corrected on 9 Nov 2026.
    pub const EMU_PER_HALF_POINT: i64 = 6350;

    #[doc(alias = "of")]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// The raw half-point value.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// Convert to EMU (exact: `6350` EMU per half-point, i.e. 12700
    /// per point).
    pub const fn to_emu(self) -> Emu {
        Emu(self.0 as i64 * Self::EMU_PER_HALF_POINT)
    }

    /// Convert to typographic points (exact: 2 half-points per
    /// point).
    pub fn to_points(self) -> f64 {
        self.0 as f64 / 2.0
    }
}

/// English Metric Units: images, shapes and drawing positions
/// (914400 per inch). Signed for coordinate arithmetic; the OOXML
/// schema for sizes is positive (ST_PositiveCoordinate).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Emu(i64);

impl Emu {
    #[doc(alias = "of")]
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    /// The raw EMU value.
    pub const fn get(self) -> i64 {
        self.0
    }
}
