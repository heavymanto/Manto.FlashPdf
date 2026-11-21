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

//! L1 tests of `mantoconvert-units` (interface I-11, task T06 — cycle 1):
//! the three typed units of the OOXML world and their explicit
//! conversions. One unit factor wrong here is a silent layout bug
//! in every document: the factors are pinned by tests, not by
//! memory.

use mantoconvert_units::{Emu, HalfPoints, Twips};

#[test]
fn twips_round_trip_and_sign() {
    // Signed: hanging indents and negative offsets are legal in
    // WordprocessingML (ST_SignedTwipsMeasure).
    assert_eq!(Twips::new(-360).get(), -360);
    assert_eq!(Twips::new(1440).get(), 1440);
}

#[test]
fn half_points_round_trip() {
    // 24 half-points = 12 pt, the default body size of Word.
    assert_eq!(HalfPoints::new(24).get(), 24);
}

#[test]
fn emu_round_trip() {
    // 914400 EMU = 1 inch.
    assert_eq!(Emu::new(914_400).get(), 914_400);
}

#[test]
fn twips_to_points() {
    // 20 twips = 1 point exactly.
    assert_eq!(Twips::new(20).to_points(), 1.0);
    assert_eq!(Twips::new(1440).to_points(), 72.0);
    assert_eq!(Twips::new(-40).to_points(), -2.0);
}

#[test]
fn half_points_to_points() {
    assert_eq!(HalfPoints::new(2).to_points(), 1.0);
    assert_eq!(HalfPoints::new(24).to_points(), 12.0);
    assert_eq!(HalfPoints::new(21).to_points(), 10.5);
}

#[test]
fn twips_to_emu_exact_factor() {
    // 1 twip = 635 EMU, exactly.
    assert_eq!(Twips::new(1).to_emu(), Emu::new(635));
    assert_eq!(Twips::new(100).to_emu(), Emu::new(63_500));
    assert_eq!(Twips::new(-2).to_emu(), Emu::new(-1270));
}

#[test]
fn half_points_to_emu_exact_factor() {
    // 1 half-point = 6350 EMU, exactly (1 point = 12700 EMU). The
    // factor originally recorded in ADR-0001 was 127 - off by 50x;
    // this test and the cross-check below pin the correct one.
    assert_eq!(HalfPoints::new(1).to_emu(), Emu::new(6350));
    assert_eq!(HalfPoints::new(24).to_emu(), Emu::new(152_400));
}

#[test]
fn one_point_agrees_across_units() {
    // 1 point is 20 twips and 2 half-points: both must be 12700 EMU.
    // This cross-checks the two factors against each other.
    assert_eq!(Twips::new(20).to_emu(), Emu::new(12_700));
    assert_eq!(HalfPoints::new(2).to_emu(), Emu::new(12_700));
    assert_eq!(Twips::new(20).to_emu(), HalfPoints::new(2).to_emu());
}

#[test]
fn units_are_copy_comparable_and_debuggable() {
    // The units travel by value through the pipeline and appear in
    // assertion failures: Copy + Eq + Debug are part of the
    // contract of a good citizen type.
    fn assert_traits<T: Copy + PartialEq + Eq + std::fmt::Debug>() {}
    assert_traits::<Twips>();
    assert_traits::<HalfPoints>();
    assert_traits::<Emu>();
}
