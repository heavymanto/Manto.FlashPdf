// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The color modifiers of a DrawingML color (law L-INKMOD, R-29).

use crate::Color;

/// The exponent `a:shade` and `a:tint` mix the channels with.
const GAMMA: f64 = 2.3;

/// A color while its modifiers apply, each channel from 0 to 1.
pub(super) struct Ink {
    channels: [f64; 3],
}

impl Ink {
    pub(super) fn new(color: Color) -> Self {
        Self {
            channels: [color.r, color.g, color.b].map(|level| f64::from(level) / 255.0),
        }
    }

    /// Applies one modifier; the names the law does not know change
    /// nothing. `amount` is the `@val` over 100000.
    pub(super) fn modify(&mut self, name: &str, amount: f64) {
        self.channels = match name {
            "a:lumMod" => self.with_hsl(|s, l| (s, l * amount)),
            "a:lumOff" => self.with_hsl(|s, l| (s, l + amount)),
            "a:satMod" => self.with_hsl(|s, l| (s * amount, l)),
            "a:shade" => self.mixed(amount, 0.0),
            "a:tint" => self.mixed(amount, 1.0 - amount),
            _ => return,
        };
    }

    pub(super) fn color(&self) -> Color {
        let [r, g, b] = self
            .channels
            .map(|level| (level.clamp(0.0, 1.0) * 255.0).round() as u8);
        Color { r, g, b }
    }

    /// The channels scaled and lifted in linear light, whole levels.
    fn mixed(&self, scale: f64, lift: f64) -> [f64; 3] {
        self.channels.map(|level| {
            let mixed = (level.powf(GAMMA) * scale + lift).clamp(0.0, 1.0);
            (mixed.powf(1.0 / GAMMA) * 255.0 + 1e-9).floor() / 255.0
        })
    }

    /// The channels after `change` of their saturation and lightness.
    fn with_hsl(&self, change: impl Fn(f64, f64) -> (f64, f64)) -> [f64; 3] {
        let [r, g, b] = self.channels;
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        let (sum, range) = (high + low, high - low);
        let (mut hue, mut saturation) = (0.0, 0.0);
        if range > 0.0 {
            saturation = range / if sum > 1.0 { 2.0 - sum } else { sum };
            hue = if high == r {
                (g - b) / range
            } else if high == g {
                2.0 + (b - r) / range
            } else {
                4.0 + (r - g) / range
            };
        }
        let (saturation, light) = change(saturation, sum / 2.0);
        let (saturation, light) = (saturation.clamp(0.0, 1.0), light.clamp(0.0, 1.0));
        let reach = saturation * light.min(1.0 - light);
        [0.0, 8.0, 4.0].map(|turn| {
            let seat = (turn + hue * 2.0).rem_euclid(12.0);
            let slope = (seat - 3.0).min(9.0 - seat).clamp(-1.0, 1.0);
            (light - reach * slope).clamp(0.0, 1.0)
        })
    }
}
