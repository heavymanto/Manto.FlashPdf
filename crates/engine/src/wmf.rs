// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The Windows Metafile reader (law L-WMF): the records of the published
//! MS-WMF format, rewritten as their Enhanced Metafile twins and played by
//! [`crate::emf`]. The picture is the box of the placeable header; the
//! window maps onto it. Declared lacunae: a metafile without the placeable
//! header, regions, pattern brushes, palettes, the byte texts of code pages
//! other than 1252 and the raster operations the EMF reader has not.
//!
//! The input is untrusted: every read is checked and a malformed record is
//! skipped, never a panic.

use crate::figure::Figure;

const PLACEABLE_KEY: [u8; 4] = [0xD7, 0xCD, 0xC6, 0x9A];

/// Device pixels per inch of the rewritten metafile.
const DENSITY: f64 = 1440.0;

/// The guard on the graphic objects one metafile may keep.
const MAX_OBJECTS: usize = 0xFFFF;

pub(crate) fn is_wmf(bytes: &[u8]) -> bool {
    bytes.starts_with(&PLACEABLE_KEY)
}

/// The parameters of one record: checked little-endian 16 bit words.
#[derive(Clone, Copy)]
struct Words<'a>(&'a [u8]);

impl<'a> Words<'a> {
    fn u16(self, at: usize) -> Option<u16> {
        let start = at.checked_mul(2)?;
        let pair = self.0.get(start..start.checked_add(2)?)?;
        Some(u16::from_le_bytes([pair[0], pair[1]]))
    }
    fn i16(self, at: usize) -> Option<i32> {
        self.u16(at).map(|value| i32::from(value as i16))
    }
    fn u32(self, at: usize) -> Option<u32> {
        Some(u32::from(self.u16(at)?) | (u32::from(self.u16(at + 1)?) << 16))
    }
    /// `count` bytes from the word `at`.
    fn bytes(self, at: usize, count: usize) -> Option<&'a [u8]> {
        let start = at.checked_mul(2)?;
        self.0.get(start..start.checked_add(count)?)
    }
    /// The vertical coordinate comes first in every record.
    fn pair(self, at: usize) -> Option<[i32; 2]> {
        Some([self.i16(at + 1)?, self.i16(at)?])
    }
    /// Bottom, right, top, left at `at`, as left, top, right, bottom.
    fn rect(self, at: usize) -> Option<[i32; 4]> {
        let ([right, bottom], [left, top]) = (self.pair(at)?, self.pair(at + 2)?);
        Some([left, top, right, bottom])
    }
}

/// What a slot of the object table holds; only a font is asked for more.
#[derive(Clone, Copy)]
enum Slot {
    Font(Letters),
    Other,
}

/// How a font reads the bytes of a text.
#[derive(Clone, Copy)]
enum Letters {
    /// Code page 1252.
    Latin,
    /// The private range of a symbol font.
    Private,
    /// The signs of MT Extra, which MathType installs and few machines have.
    MathExtra,
}

struct Writer {
    out: Vec<u8>,
    objects: Vec<Option<Slot>>,
    /// How the selected font reads its bytes.
    letters: Letters,
    saved: Vec<Letters>,
}

/// Plays one placeable metafile. The error string becomes the honest reason.
pub(crate) fn parse_wmf(bytes: &[u8]) -> Result<Figure, String> {
    let header = Words(bytes);
    let corner = |at: usize| header.i16(at).ok_or("wmf: a short header");
    let (left, top, right, bottom) = (corner(3)?, corner(4)?, corner(5)?, corner(6)?);
    let inch = f64::from(header.u16(7).ok_or("wmf: a short header")?);
    let (width, height) = (right.abs_diff(left), bottom.abs_diff(top));
    if inch == 0.0 || width == 0 || height == 0 {
        return Err("wmf: an unusable frame".to_string());
    }
    let inches = [f64::from(width) / inch, f64::from(height) / inch];
    let device = inches.map(|size| (size * DENSITY).round().max(1.0) as i32);
    let mut writer = Writer {
        out: Vec::new(),
        objects: Vec::new(),
        letters: Letters::Latin,
        saved: Vec::new(),
    };
    let mut head = [0i32; 20];
    [head[6], head[7]] = inches.map(|size| (size * 2540.0).round() as i32);
    // The reference device: ten inches at the density.
    [head[16], head[17]] = [DENSITY as i32 * 10; 2];
    [head[18], head[19]] = [254; 2];
    writer.emit(1, &head);
    writer.emit(17, &[8]);
    writer.emit(10, &[left.min(right), top.min(bottom)]);
    writer.emit(9, &[width as i32, height as i32]);
    writer.emit(11, &device);
    let mut at = 22 + 18;
    while let Some(record) = bytes.get(at..) {
        let words = Words(record);
        let (Some(size), Some(kind)) = (words.u32(0), words.u16(2)) else {
            break;
        };
        let Some(size) = (size as usize).checked_mul(2) else {
            break;
        };
        if size < 6 || kind == 0 {
            break;
        }
        // The last record may be cut short by its producer.
        let parameters = &record[6..size.min(record.len())];
        // A malformed record answers `None` and is skipped.
        let _ = writer.play(kind, Words(parameters));
        let Some(next) = at.checked_add(size) else {
            break;
        };
        at = next;
    }
    writer.emit(14, &[0, 0, 20]);
    crate::emf::parse_emf(&writer.out).map_err(|reason| reason.replacen("emf", "wmf", 1))
}

impl Writer {
    fn emit(&mut self, kind: u32, words: &[i32]) {
        self.emit_with(kind, words, &[]);
    }

    /// One record: its words, then `tail` padded to a whole word.
    fn emit_with(&mut self, kind: u32, words: &[i32], tail: &[u8]) {
        let padded = tail.len().next_multiple_of(4);
        let Ok(size) = u32::try_from(8 + 4 * words.len() + padded) else {
            return;
        };
        self.out.extend(kind.to_le_bytes());
        self.out.extend(size.to_le_bytes());
        self.out
            .extend(words.iter().flat_map(|word| word.to_le_bytes()));
        self.out.extend(tail);
        self.out.resize(self.out.len() + padded - tail.len(), 0);
    }

    /// Every object takes the lowest free slot.
    fn slot(&mut self, object: Slot) -> Option<i32> {
        let free = self.objects.iter().position(Option::is_none);
        let index = free.unwrap_or(self.objects.len());
        if index >= MAX_OBJECTS {
            return None;
        }
        if index == self.objects.len() {
            self.objects.push(None);
        }
        self.objects[index] = Some(object);
        Some(index as i32)
    }

    fn play(&mut self, kind: u16, r: Words<'_>) -> Option<()> {
        match kind {
            0x020B => self.emit(10, &r.pair(0)?),
            0x020C => self.emit(9, &r.pair(0)?),
            0x0214 => self.emit(27, &r.pair(0)?),
            0x0213 => self.emit(54, &r.pair(0)?),
            0x0102 => self.emit(18, &[r.i16(0)?]),
            0x0104 => self.emit(20, &[r.i16(0)?]),
            0x012E => self.emit(22, &[r.i16(0)?]),
            0x0209 => self.emit(24, &[r.u32(0)? as i32]),
            0x0201 => self.emit(25, &[r.u32(0)? as i32]),
            // As many levels as the player keeps.
            0x001E if self.saved.len() < 1024 => {
                self.saved.push(self.letters);
                self.emit(33, &[]);
            }
            0x0127 => {
                let back = r.i16(0)?;
                let depth = self.saved.len() as i32;
                let level = if back < 0 { depth + back } else { back - 1 };
                if (0..depth).contains(&level) {
                    self.letters = self.saved[level as usize];
                    self.saved.truncate(level as usize);
                    self.emit(34, &[back]);
                }
            }
            0x0416 => self.emit(30, &r.rect(0)?),
            0x041B => self.emit(43, &r.rect(0)?),
            0x0418 => self.emit(42, &r.rect(0)?),
            0x061C => self.emit(44, &r.rect(2)?),
            // Arc, pie and chord: the end, the start, then the box.
            0x0817 | 0x081A | 0x0830 => {
                let ([ex, ey], [sx, sy]) = (r.pair(0)?, r.pair(2)?);
                let [left, top, right, bottom] = r.rect(4)?;
                let twin = match kind {
                    0x0817 => 45,
                    0x0830 => 46,
                    _ => 47,
                };
                self.emit(twin, &[left, top, right, bottom, sx, sy, ex, ey]);
            }
            0x0324 | 0x0325 => {
                let count = usize::from(r.u16(0)?);
                let points = r.bytes(1, count * 4)?;
                let twin = if kind == 0x0324 { 86 } else { 87 };
                self.emit_with(twin, &[0, 0, 0, 0, count as i32], points);
            }
            0x0538 => {
                let groups = usize::from(r.u16(0)?);
                let counts: Option<Vec<i32>> = (0..groups)
                    .map(|group| r.u16(1 + group).map(i32::from))
                    .collect();
                let counts = counts?;
                let total: i32 = counts.iter().sum();
                let points = r.bytes(1 + groups, (total as usize).checked_mul(4)?)?;
                let mut words = vec![0, 0, 0, 0, groups as i32, total];
                words.extend(counts);
                self.emit_with(91, &words, points);
            }
            0x012D => {
                let index = r.u16(0)?;
                if let Some(Slot::Font(letters)) = *self.objects.get(usize::from(index))? {
                    self.letters = letters;
                }
                self.emit(37, &[i32::from(index)]);
            }
            0x01F0 => {
                let index = r.u16(0)?;
                *self.objects.get_mut(usize::from(index))? = None;
                self.emit(40, &[i32::from(index)]);
            }
            0x02FA => {
                let slot = self.slot(Slot::Other)?;
                let color = r.u32(3)? as i32;
                self.emit(38, &[slot, r.i16(0)?, r.i16(1)?, 0, color]);
            }
            0x02FC => {
                let slot = self.slot(Slot::Other)?;
                self.emit(39, &[slot, r.i16(0)?, r.u32(1)? as i32, 0]);
            }
            0x02FB => {
                let flags = r.bytes(5, 4)?;
                let name = r.0.get(18..)?.split(|&byte| byte == 0).next()?;
                let letters = if name.eq_ignore_ascii_case(b"MT Extra") {
                    Letters::MathExtra
                } else if flags[3] == 2 || name.eq_ignore_ascii_case(b"Symbol") {
                    Letters::Private
                } else {
                    Letters::Latin
                };
                let slot = self.slot(Slot::Font(letters))?;
                let mut words = vec![slot];
                for at in 0..5 {
                    words.push(r.i16(at)?);
                }
                words.push(i32::from_le_bytes([flags[0], flags[1], flags[2], flags[3]]));
                words.push(0);
                let mut face = [0i32; 16];
                for (index, &byte) in name.iter().take(31).enumerate() {
                    face[index / 2] |=
                        (character(byte, Letters::Latin) as i32) << (16 * (index % 2));
                }
                words.extend(face);
                self.emit(82, &words);
            }
            // The other objects only take their slot.
            0x00F7 | 0x0142 | 0x01F9 | 0x06FF => {
                self.slot(Slot::Other)?;
            }
            0x0A32 => {
                let at = r.pair(0)?;
                let count = usize::from(r.u16(2)?);
                let options = r.u16(3)?;
                let (mut start, mut frame) = (4, [0; 4]);
                if options & 6 != 0 {
                    for (index, side) in frame.iter_mut().enumerate() {
                        *side = r.i16(4 + index)?;
                    }
                    start = 8;
                }
                let value = r.bytes(start, count)?;
                let advances: Option<Vec<i32>> = (0..count)
                    .map(|index| r.i16(start + count.div_ceil(2) + index))
                    .collect();
                self.text(at, i32::from(options), frame, value, advances);
            }
            0x0521 => {
                let count = usize::from(r.u16(0)?);
                let at = r.pair(1 + count.div_ceil(2))?;
                self.text(at, 0, [0; 4], r.bytes(1, count)?, None);
            }
            0x061D => {
                let ([width, height], [x, y]) = (r.pair(2)?, r.pair(4)?);
                let code = r.u32(0)? as i32;
                self.emit(76, &[0, 0, 0, 0, x, y, width, height, code, 0, 0, 0]);
            }
            0x0F43 => self.bitmap(r, r.pair(7)?, r.pair(9)?, 11)?,
            0x0B41 => self.bitmap(r, r.pair(6)?, r.pair(8)?, 10)?,
            0x0940 => self.bitmap(r, r.pair(4)?, r.pair(6)?, 8)?,
            _ => {}
        }
        Some(())
    }

    fn text(
        &mut self,
        [x, y]: [i32; 2],
        options: i32,
        frame: [i32; 4],
        value: &[u8],
        advances: Option<Vec<i32>>,
    ) {
        // The string starts after the 76 bytes of the fixed part.
        let length = value.len().next_multiple_of(2) * 2;
        let spacing = if advances.is_some() { 76 + length } else { 0 };
        let mut words = vec![0, 0, 0, 0, 2, 0, 0, x, y, value.len() as i32, 76, options];
        words.extend(frame);
        words.push(spacing as i32);
        let mut tail: Vec<u8> = value
            .iter()
            .flat_map(|&byte| (character(byte, self.letters) as u16).to_le_bytes())
            .collect();
        tail.resize(length, 0);
        for advance in advances.unwrap_or_default() {
            tail.extend(advance.to_le_bytes());
        }
        self.emit_with(84, &words, &tail);
    }

    /// A device independent bitmap at the word `at`, stretched to its box.
    fn bitmap(
        &mut self,
        r: Words<'_>,
        [width, height]: [i32; 2],
        [x, y]: [i32; 2],
        at: usize,
    ) -> Option<()> {
        let dib = r.0.get(at * 2..)?;
        let head = Words(dib);
        let (size, depth, packing) = (head.u32(0)?, head.u16(7)?, head.u32(8)?);
        let used = head.u32(16)?;
        let colors = match depth {
            1 | 4 | 8 if used == 0 => 1 << depth,
            1 | 4 | 8 => used.min(1 << depth),
            _ => used.min(256),
        };
        let masks = if packing == 3 && size == 40 { 12 } else { 0 };
        let start = size.checked_add(masks)?.checked_add(colors * 4)?;
        let bits = dib.len().checked_sub(start as usize)?;
        let (info, bits, code) = (start as i32, i32::try_from(bits).ok()?, r.u32(0)? as i32);
        // The fixed part is 80 bytes long.
        let words = [
            0,
            0,
            0,
            0,
            x,
            y,
            0,
            0,
            0,
            0,
            80,
            info,
            80 + info,
            bits,
            0,
            code,
            width,
            height,
        ];
        self.emit_with(81, &words, dib);
        Some(())
    }
}

/// The signs of MT Extra (law L-WMF, R-17), measured code by code.
const MATH_EXTRA: &[(u8, char)] = &[
    (0x26, '\u{A8}'),
    (0x28, '⌣'),
    (0x29, '⌢'),
    (0x3C, '▷'),
    (0x3E, '◁'),
    (0x40, '≜'),
    (0x41, '≙'),
    (0x42, '≐'),
    (0x43, '∐'),
    (0x44, 'ƛ'),
    (0x4A, '℧'),
    (0x4B, '…'),
    (0x4C, '⋯'),
    (0x4D, '⋮'),
    (0x4E, '⋰'),
    (0x4F, '⋱'),
    (0x50, '∥'),
    (0x51, '∵'),
    (0x53, '∢'),
    (0x56, '△'),
    (0x5A, '↗'),
    (0x5B, '↙'),
    (0x5D, '↘'),
    (0x5E, '↖'),
    (0x61, '↦'),
    (0x62, '↕'),
    (0x63, '⇕'),
    (0x64, '○'),
    (0x65, '⊙'),
    (0x66, '≻'),
    (0x68, 'ℏ'),
    (0x6C, 'ℓ'),
    (0x6D, '∓'),
    (0x6F, '∘'),
    (0x70, '≺'),
    (0x72, '˙'),
    (0x80, '⇄'),
    (0x83, '⇌'),
    (0x86, '⇀'),
    (0x87, '↽'),
    (0xA1, 'ℝ'),
    (0xA2, 'ℤ'),
    (0xA3, 'ℂ'),
    (0xA4, 'ℚ'),
    (0xA5, 'ℕ'),
    (0xA7, '⟦'),
];

/// The character of a byte as its font reads it.
fn character(byte: u8, letters: Letters) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x20.. if !matches!(letters, Letters::Latin) => {
            let sign = MATH_EXTRA
                .iter()
                .find(|(code, _)| matches!(letters, Letters::MathExtra) && *code == byte);
            let private = char::from_u32(0xF000 + u32::from(byte)).unwrap_or(' ');
            sign.map_or(private, |&(_, sign)| sign)
        }
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}
