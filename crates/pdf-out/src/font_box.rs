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

//! The box of an embedded face (law L-FONTBOX, R-10): the `head` table
//! of a subset declares the union of the boxes of the glyphs it keeps,
//! like the fonts LibreOffice embeds. The box of the whole face can be
//! many times larger, and a viewer that sizes its glyph cache on it
//! (poppler does) then gives up placing the letters within a pixel.

/// Where a table lies in the program: its directory record, its first
/// byte and its length.
struct Table {
    record: usize,
    start: usize,
    length: usize,
}

/// Narrows the box of a TrueType `program` to its glyphs. A program
/// without `glyf` outlines, or not well formed, stays as it is.
pub(crate) fn narrow(program: &mut [u8]) {
    let Some((head, bounds)) = glyph_bounds(program) else {
        return;
    };
    let bytes: Vec<u8> = bounds
        .iter()
        .flat_map(|value| value.to_be_bytes())
        .collect();
    let end = head.start + head.length;
    program[head.start + 36..head.start + 44].copy_from_slice(&bytes);
    // The sums of the table and of the file, the latter over a zero.
    program[head.start + 8..head.start + 12].fill(0);
    let sum = checksum(&program[head.start..end]);
    program[head.record + 4..head.record + 8].copy_from_slice(&sum.to_be_bytes());
    let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(checksum(program));
    program[head.start + 8..head.start + 12].copy_from_slice(&adjustment.to_be_bytes());
}

/// The `head` table and the union of the glyph boxes, as xMin, yMin,
/// xMax, yMax.
fn glyph_bounds(program: &[u8]) -> Option<(Table, [i16; 4])> {
    let head = table(program, b"head").filter(|head| head.length >= 54)?;
    let glyf = table(program, b"glyf")?;
    let loca = table(program, b"loca")?;
    let long = u16_at(program, head.start + 50)? != 0;
    let count = loca.length / if long { 4 } else { 2 };
    let offset = |index: usize| {
        if long {
            u32_at(program, loca.start + index * 4).map(|value| value as usize)
        } else {
            u16_at(program, loca.start + index * 2).map(|value| usize::from(value) * 2)
        }
    };
    let mut bounds: Option<[i16; 4]> = None;
    for index in 1..count {
        let (from, to) = (offset(index - 1)?, offset(index)?);
        if from >= to {
            continue;
        }
        if to > glyf.length || to - from < 10 {
            return None;
        }
        let at = glyf.start + from;
        if u16_at(program, at)? == 0 {
            continue;
        }
        let mut glyph = [0i16; 4];
        for (value, field) in glyph.iter_mut().zip([2, 4, 6, 8]) {
            *value = u16_at(program, at + field)? as i16;
        }
        bounds = Some(bounds.map_or(glyph, |all| {
            [
                all[0].min(glyph[0]),
                all[1].min(glyph[1]),
                all[2].max(glyph[2]),
                all[3].max(glyph[3]),
            ]
        }));
    }
    Some((head, bounds?))
}

fn table(program: &[u8], tag: &[u8; 4]) -> Option<Table> {
    (0..usize::from(u16_at(program, 4)?))
        .map(|index| 12 + index * 16)
        .find(|record| program.get(*record..record + 4) == Some(tag.as_slice()))
        .and_then(|record| {
            let start = u32_at(program, record + 8)? as usize;
            let length = u32_at(program, record + 12)? as usize;
            program.get(start..start.checked_add(length)?)?;
            Some(Table {
                record,
                start,
                length,
            })
        })
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let pair = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([pair[0], pair[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let word = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([word[0], word[1], word[2], word[3]]))
}

/// The sum of the big-endian words, the last one padded with zeros.
fn checksum(bytes: &[u8]) -> u32 {
    bytes.chunks(4).fold(0, |sum: u32, chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}
