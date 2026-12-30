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

//! The dashes of a drawn line (law L-DASH, R-29).

/// How the pieces of a dashed line end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineCap {
    /// Cut at the length of the piece.
    #[default]
    Flat,
    Round,
    Square,
}

/// The dashes of a line: how long the inked pieces and the gaps between
/// them are, by turns, in thousandths of the line width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineDash {
    /// The declared lengths, an even number of them.
    pub steps: Vec<u32>,
    /// The ends of the pieces.
    pub cap: LineCap,
}

/// The pairs of a declared pattern that are read.
const MOST_PAIRS: usize = 32;

/// What a round or a square end takes from a piece and gives to the gap,
/// in line widths.
const CAP_ROOM: f64 = 0.99;

impl LineDash {
    /// The pattern of an `a:prstDash`; `None` is a solid line.
    pub fn preset(name: &str, cap: LineCap) -> Option<Self> {
        let widths: &[u32] = match name {
            "dot" => &[1, 3],
            "dash" => &[4, 3],
            "lgDash" => &[8, 3],
            "dashDot" => &[4, 3, 1, 3],
            "lgDashDot" => &[8, 3, 1, 3],
            "lgDashDotDot" => &[8, 3, 1, 3, 1, 3],
            "sysDash" => &[3, 1],
            "sysDot" => &[1, 1],
            "sysDashDot" => &[3, 1, 1, 1],
            "sysDashDotDot" => &[3, 1, 1, 1, 1, 1],
            _ => return None,
        };
        let steps = widths.iter().map(|width| width * 1000).collect();
        Some(Self { steps, cap })
    }

    /// The pattern of an `a:custDash`: every piece with its gap, in
    /// 100,000ths of the line width.
    pub fn custom(pairs: &[(u32, u32)], cap: LineCap) -> Option<Self> {
        let pairs = &pairs[..pairs.len().min(MOST_PAIRS)];
        let steps: Vec<u32> = pairs
            .iter()
            .flat_map(|(ink, gap)| [ink / 100, gap / 100])
            .collect();
        let gaps = steps.iter().skip(1).step_by(2);
        (gaps.max() > Some(&0)).then_some(Self { steps, cap })
    }

    /// The lengths on a line of that width, in its unit.
    pub fn lengths(&self, width: f64) -> Vec<f64> {
        let room = match self.cap {
            LineCap::Flat => 0.0,
            LineCap::Round | LineCap::Square => CAP_ROOM,
        };
        let step = |(index, step): (usize, &u32)| {
            let widths = f64::from(*step) / 1000.0;
            let ink = index % 2 == 0;
            width
                * if ink {
                    (widths - room).max(0.0)
                } else {
                    widths + room
                }
        };
        self.steps.iter().enumerate().map(step).collect()
    }
}
