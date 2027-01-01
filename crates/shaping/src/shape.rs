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

//! The shaper (I-05): the only place in the project that talks to
//! rustybuzz. Produces glyph advances in pt and the per-run R-02
//! metrics; the R-03 line law lives in `lines`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use fonts::FontFace;
use rustybuzz::{Direction, Script, ShapePlan, UnicodeBuffer};

use crate::hyphen::{HyphenLanguage, HyphenMark};
use crate::lines::takes_script_gap;
use crate::types::{Glyph, RunInfo, ShapeRun, ShapedText, ShapingError};

/// Cache entry: the compiled plan plus the face bytes that keep the
/// key (a pointer) from being recycled while the entry lives.
struct PlanEntry {
    /// Never read on purpose: holding the Arc pins the address the
    /// key points to, so a different face can never reuse it while
    /// this entry lives.
    #[allow(dead_code)]
    keepalive: Arc<[u8]>,
    plan: Arc<ShapePlan>,
}

/// Plan identity: the face (bytes pointer + index), the segment
/// properties the plan was compiled for and the kerning/ligature
/// policies - the feature set lives in the plan, so every on/off
/// combination needs its own plan (T12e, I-05 amendment; T22g adds
/// the ligature axis).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PlanKey {
    bytes: usize,
    index: u32,
    direction: Direction,
    script: Script,
    kern: bool,
    no_liga: bool,
}

/// The shaping feature policy of the golden (T10 L2 evidence,
/// T12e amendment 13 Nov 2026): pair kerning is OFF unless the run
/// asks for it. In OOXML kerning is opt-in via `w:kern` and the
/// corpus body paragraphs do not carry it, so the references are
/// laid out un-kerned - while rustybuzz, like HarfBuzz, enables
/// the `kern` feature by default. With kerning on, the URL words
/// of synthetic/mkt-06 measure ~0.7 pt narrower than the reference
/// and the R-03 par. 4.3 threshold (ratified k) rejects the
/// golden's hyphen division; with it off every kerned word matches
/// the reference within ~0.1 pt. A run that declares `w:kern`
/// with a value > 0 (K1, boolean - the golden master ignores the
/// ECMA half-point threshold) turns the feature on: the Title
/// styles of this corpus do (kern 28 at 26 pt).
///
/// `ccmp` stays ON (T22g, black-box evidence `TMP\t22\fix3\`): the
/// reference itself decomposes the precomposed letters - Cambria's
/// `ccmp` splits "è" into the base `e` (advance 999) plus a
/// zero-advance combining mark (xoff -194), exactly what the LO
/// references draw (probe `loprobe.py`, ToUnicode of every ref: the
/// base keeps its plain-letter cid, the mark cid is unmapped and the
/// cluster is covered by an `/Span<</ActualText>>` in the content
/// stream). The 11 Nov 2026 decision to turn `ccmp` off rested on a
/// text-channel premise ("poppler would read eè") that the evidence
/// refutes: poppler extracts the NFC cluster from the ActualText
/// span. Inversion ratified in deferred campaign review.
///
/// `liga` follows the reference too (T22g probe `loprobe.py`,
/// matrix font x italic x tracking): the golden ligates Calibri
/// ("ti", "tt", "ffi" - the `ti` ligature gid415 fires in every
/// Calibri face, Cambria never ligates) but a run with tracking
/// (`w:spacing` != 0) is emitted WITHOUT ligatures by the reference
/// in every face and style. So `liga` is on by default and off for
/// tracked runs - the corpus Title (spacing 5) and Subtitle
/// (spacing 15) styles are the tracked ones.
fn plan_features(kern: bool, no_liga: bool) -> Vec<rustybuzz::Feature> {
    let mut features = vec![rustybuzz::Feature::new(
        rustybuzz::ttf_parser::Tag::from_bytes(b"kern"),
        u32::from(kern),
        ..,
    )];
    if no_liga {
        features.push(rustybuzz::Feature::new(
            rustybuzz::ttf_parser::Tag::from_bytes(b"liga"),
            0,
            ..,
        ));
    }
    features
}

/// The shaper (I-05): one shape plan per face and segment properties,
/// compiled once and reused - plan building walks the whole GSUB/GPOS
/// cascade and is the expensive part; the advance math is per run.
///
/// `Send + Sync` by contract so one shaper serves a whole batch
/// conversion (I-09); `shape` takes `&self`.
pub struct Shaper {
    plans: Mutex<HashMap<PlanKey, PlanEntry>>,
}

// I-05 "Ownership and concurrency": the contract made executable.
const _: fn() = || {
    fn require_send_sync<T: Send + Sync>() {}
    require_send_sync::<Shaper>();
};

impl Default for Shaper {
    fn default() -> Self {
        Self::new()
    }
}

impl Shaper {
    /// An empty shaper: no plan compiled yet.
    pub fn new() -> Self {
        Self {
            plans: Mutex::new(HashMap::new()),
        }
    }

    /// Shapes the runs of one paragraph (I-05), in document order.
    /// Fails only on unparseable face bytes (typed error, defense in
    /// depth over I-04 `load`); never panics.
    pub fn shape(&self, runs: &[ShapeRun]) -> Result<ShapedText, ShapingError> {
        self.shape_inner(runs, &[], &[])
    }

    /// G3 (law L-SDT-ROOM, `TMP\g3\sdtroom\`): the shape entry with
    /// the blank-blocked flags, one per input run (a missing entry
    /// reads unblocked). A whitespace-only run stays metrics-exempt
    /// (T30c) UNLESS its flag is set - a blank an sdt boundary
    /// blocks contributes its own R-02 metrics to the line box,
    /// exactly like a text run, while its advance stays its own
    /// (the golden master keeps the pen untouched: probe 1, the
    /// matrix-5 x parity).
    pub fn shape_marked(
        &self,
        runs: &[ShapeRun],
        blank_blocked: &[bool],
    ) -> Result<ShapedText, ShapingError> {
        self.shape_no_break(runs, blank_blocked, &[])
    }

    /// G3 (lotto 19, law L-NOBREAKHYPHEN): the shape entry with the
    /// non-breaking-hyphen flags too, one per input run (a missing
    /// entry reads breakable) - the run carrying the element's '-'
    /// never offers a division point of R-03 par. 4.1, the measured
    /// reference behaviour (probe S2: the literal hyphen divides at
    /// the same geometry, the element's token moves whole).
    pub fn shape_no_break(
        &self,
        runs: &[ShapeRun],
        blank_blocked: &[bool],
        no_break_hyphen: &[bool],
    ) -> Result<ShapedText, ShapingError> {
        self.shape_inner(runs, blank_blocked, no_break_hyphen)
    }

    fn shape_inner(
        &self,
        runs: &[ShapeRun],
        blank_blocked: &[bool],
        no_break_hyphen: &[bool],
    ) -> Result<ShapedText, ShapingError> {
        let mut text = String::new();
        let mut infos: Vec<RunInfo> = Vec::with_capacity(runs.len());
        let mut glyphs: Vec<Glyph> = Vec::new();
        let mut prefix: Vec<f64> = Vec::with_capacity(64);
        prefix.push(0.0);

        // L-SOFTHYPHEN (R-47): a soft hyphen has no glyph, only its place.
        let mut soft_bytes = Vec::new();
        for (run_index, run) in runs.iter().enumerate() {
            let mut run_text = std::borrow::Cow::Borrowed(run.text.as_str());
            if run.text.contains(SOFT_HYPHEN) {
                let mut kept = String::with_capacity(run.text.len());
                for character in run.text.chars() {
                    if character == SOFT_HYPHEN {
                        soft_bytes.push(text.len() + kept.len());
                    } else {
                        kept.push(character);
                    }
                }
                run_text = kept.into();
            }
            if run_text.is_empty() {
                continue;
            }
            let face = rustybuzz::Face::from_slice(&run.face.bytes, run.face.face_index).ok_or(
                ShapingError::InvalidFace {
                    face_index: run.face.face_index,
                },
            )?;
            let upem = f64::from(face.units_per_em());

            // R-02 par. 4.1: hhea per run, the line gap folded into
            // the ascent, on whole twips (L-FONTBOX).
            let east_asian = declares_east_asian(&face);
            let ascender = f64::from(face.ascender());
            let descender = -f64::from(face.descender());
            let gap = f64::from(face.line_gap());
            let size = run.size_pt;
            let box_size = run.box_size_pt.unwrap_or(size);
            // L-POSITION: the shift joins the side it moves to.
            let raise_pt = f64::from(run.raise_tw) / 20.0;
            let font_box =
                |size| crate::font_box::font_box(ascender, gap, descender, upem, size, east_asian);
            let own = font_box(box_size);
            let ascent_pt = f64::from(own.ascent_tw) / 20.0 + raise_pt.max(0.0);
            let ambient_ascent_pt = if run.box_size_pt.is_some() {
                f64::NEG_INFINITY
            } else {
                f64::from(font_box(size).ascent_tw) / 20.0
            };
            let descent_pt = f64::from(own.single_tw - own.ascent_tw) / 20.0 + (-raise_pt).max(0.0);
            let single_tw = own.single_tw + run.raise_tw.abs();

            // Segment properties from the content itself, so the plan
            // always matches the buffer (shape_with_plan asserts it).
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(&run_text);
            buffer.guess_segment_properties();
            let direction = buffer.direction();
            let script = buffer.script();

            let plan = self.plan_for(
                &face,
                &run.face.bytes,
                run.face.face_index,
                direction,
                script,
                run.kern,
                // T22g: a tracked run is emitted without ligatures by
                // the reference (probe matrix font x italic x tracking
                // in `TMP\t22\fix3\loprobe.py`).
                run.tracking_pt != 0.0,
            );

            let shaped = rustybuzz::shape_with_plan(&face, &plan, buffer);
            let mut glyph_infos = shaped.glyph_infos().to_vec();
            let mut positions = shaped.glyph_positions().to_vec();
            // G3 SCRIPT-COMPLESSI (law L-BIDI): the RTL output of
            // the shaper is normalized to LOGICAL order - the array
            // the break machinery walks (its byte mappings assume
            // ascending clusters; a wrapped RTL run must hand the
            // walk the logical prefix, the p5 scrambled lines of
            // L5-174 measured on the visual array). rustybuzz
            // returns the LOGICAL order on a real Arabic face
            // (Arial) and the VISUAL order on a GSUB-less face (the
            // hermetic probes) - the same direction and script, a
            // different array (`TMP\g3\wt-scriptcomp-impl\zzprobe5
            // .txt`). The reversal to visual order belongs to the
            // LINE assembly (collect_glyphs reverses each RTL run).
            if direction == Direction::RightToLeft
                && glyph_infos
                    .windows(2)
                    .any(|pair| pair[0].cluster > pair[1].cluster)
            {
                glyph_infos.reverse();
                positions.reverse();
            }

            let run_start = text.len();
            text.push_str(&run_text);
            let run_end = text.len();
            // The glyph-to-run index is the position in `infos`, not
            // in the input slice: empty runs are skipped above, so
            // the two would desynchronize (review F2).
            let run_info_index = infos.len();
            infos.push(RunInfo {
                source: run_index,
                kern: run.kern,
                tracking_pt: run.tracking_pt,
                face: run.face.clone(),
                size_pt: size,
                ascent_pt,
                ambient_ascent_pt,
                box_nominal: run.box_size_pt.is_some(),
                descent_pt,
                single_tw,
                italic: face.is_italic(),
                units_per_em: u16::try_from(face.units_per_em()).unwrap_or(1000),
                // T30c (the letter 013749590's sz-23 highlighted
                // space): a run whose entire text is ASCII spaces
                // rides the line box - it contributes no metrics
                // (the golden master keeps the 10 pt Verdana pitch
                // on a line whose only larger run is an 11.5 pt
                // space). G3 (law L-SDT-ROOM): the exemption dies
                // when an sdt boundary blocks the blank - the
                // blocked run counts its own box, the measured
                // golden behaviour (probe 1 S1: 24.1 pt above /
                // 16.2 pt below on the sz-44 questionnaire coda).
                metrics_exempt: run_text.bytes().all(|b| b == b' ')
                    && !blank_blocked.get(run_index).copied().unwrap_or(false),
                compression_space_pt: run.compression_space_pt,
                space_pt: space_width_pt(&face, run, size),
                // G3 (lotto 19, law L-NOBREAKHYPHEN): the element's
                // own chunk rides its flag (a missing entry reads
                // breakable, so every other caller is unchanged).
                control: run.advance_tw.is_some_and(|advance| advance > 0),
                no_break_hyphen: no_break_hyphen.get(run_index).copied().unwrap_or(false),
            });

            // Clusters are byte offsets in the run text; the next
            // glyph's cluster closes this one's range. Decompositions
            // share a cluster (empty range), ligatures span up to the
            // next distinct cluster - no character lost or doubled.
            let count = glyph_infos.len();

            // T12e representation note (ratified 13 Nov 2026):
            // rustybuzz splits a legacy `kern` pair value across the
            // two glyphs - half on the left advance, half on the
            // right advance plus a compensating x offset. The offset
            // is folded back here so the whole value lands on the
            // left glyph's advance (classic model): ink positions
            // and total widths are unchanged and the downstream
            // stays advance-only. Only non-first glyphs fold - a
            // pair never crosses a run boundary (K4) and the first
            // glyph of a run starts at the run origin. T22g (ratifica
            // differita): zero-advance marks are exempt from the fold
            // - their placement offset is the GPOS mark-to-base
            // anchoring the golden master emits as a TJ adjustment at
            // the pen (verbale section 12); the fold used to absorb it
            // into the base advance, destroying it.
            let mut advances: Vec<f64> = positions
                .iter()
                .map(|position| position.x_advance as f64 / upem * size)
                .collect();
            let mut x_offsets: Vec<f64> = positions
                .iter()
                .map(|position| position.x_offset as f64 / upem * size)
                .collect();
            for glyph in 1..count {
                let offset = x_offsets[glyph];
                if offset != 0.0 && positions[glyph].x_advance != 0 {
                    advances[glyph - 1] += offset;
                    advances[glyph] -= offset;
                    x_offsets[glyph] = 0.0;
                }
            }

            // L-SSIM-037-QUATER: the eastAsia space advance replaces the
            // face's natural space advance (0.5 em of the body) on the
            // space glyphs only; letters keep their advance. The pen
            // walks the units, so they follow (L-BALANCESPACE).
            let mut units: Vec<i32> = positions.iter().map(|p| p.x_advance).collect();
            if let Some(space_em) = run.space_advance_em {
                for (index, advance) in advances.iter_mut().enumerate() {
                    let cluster = glyph_infos[index].cluster as usize;
                    let next = if index + 1 < count {
                        glyph_infos[index + 1].cluster as usize
                    } else {
                        run_text.len()
                    };
                    let space = next > cluster
                        && run_text.as_bytes()[cluster..next]
                            .iter()
                            .all(|&b| b == b' ');
                    if space {
                        *advance = space_em * size;
                        units[index] = (space_em * upem).round() as i32;
                    }
                }
            }

            // G3 (law L-WSCALE): the `w:w` text scale multiplies every
            // natural advance of the run, the kern fold included; the
            // vertical metrics stay natural and the tracking joins after
            // it (L-WTRACK, R-24).
            if run.scale_percent != 100 {
                let factor = text_scale(&run.face, size, run.scale_percent);
                for advance in advances.iter_mut() {
                    *advance *= factor;
                }
            }

            // T1/T2 (T12e): the tracking adds to every glyph of the run,
            // additively with the kern (K5), and the R-03 breaks see the
            // tracked widths (T4). L-TRACKEND (R-03, `sonda430.py`): a
            // negative one spares the last glyph of each stretch of equal
            // formatting, and a no-break space is a stretch of its own.
            // Every run counts as a stretch here; `with_portions` joins
            // the ones that go on.
            let no_break_space = |index: usize| {
                glyph_infos.get(index).is_some_and(|info| {
                    run_text
                        .get(info.cluster as usize..)
                        .is_some_and(|rest| rest.starts_with('\u{a0}'))
                })
            };
            let held = |index: usize| {
                run.tracking_pt < 0.0
                    && (index + 1 == count || no_break_space(index) || no_break_space(index + 1))
            };
            let holds: Vec<bool> = (0..count).map(held).collect();
            for (advance, held) in advances.iter_mut().zip(&holds) {
                if !held {
                    *advance += run.tracking_pt;
                }
            }

            // C2 (G3, stability): rustybuzz returns the glyphs of
            // an RTL run in visual order - the clusters descend.
            // The flag drives the covering byte-range rule below.
            let rtl = glyph_infos
                .windows(2)
                .any(|pair| pair[0].cluster > pair[1].cluster);

            // G3 (law L-FORMCHECK): the fixed-advance override - the
            // checkbox atom's synthetic NBSP advances the control
            // font's lineHeight, never its natural width. Applied
            // last so it wins over every horizontal policy above; the
            // units are rewritten to the twip-exact count so the
            // T22g integer-pen law telescopes over the atom at the
            // same width (the natural units would move the following
            // runs' origins).
            let override_units = run.advance_tw.map(|advance_tw| {
                for advance in advances.iter_mut() {
                    *advance = f64::from(advance_tw) / 20.0;
                }
                (f64::from(advance_tw) * upem / (size * 20.0)).round() as i32
            });

            for (index, info) in glyph_infos.iter().enumerate() {
                let byte_start = run_start + info.cluster as usize;
                // C2 (G3, stability): the glyphs of an RTL run
                // come in VISUAL order - the clusters DESCEND.
                // The LTR rule (the next glyph's cluster closes
                // the range) inverts the byte ranges; the
                // covering rule reads the next DISTINCT cluster
                // above the glyph's own (its characters), the
                // run end for the highest. Ligatures span up to
                // the next cluster above; decompositions share
                // the covering range.
                let byte_end = if rtl {
                    let own = info.cluster as usize;
                    glyph_infos
                        .iter()
                        .map(|g| g.cluster as usize)
                        .filter(|&cluster| cluster > own)
                        .min()
                        .map(|cluster| run_start + cluster)
                        .unwrap_or(run_end)
                } else if index + 1 < count {
                    run_start + glyph_infos[index + 1].cluster as usize
                } else {
                    run_end
                };
                let advance_pt = advances[index];
                let running = prefix.last().copied().unwrap_or(0.0) + advance_pt;
                prefix.push(running);
                // The units stay NATURAL (G3, law L-WSCALE): the
                // /W widths and the emission per-mille law read
                // them - LibreOffice quantizes the natural advance
                // and scales the RESULT (the Tm matrix sx), so the
                // factor applies downstream of the law, never to
                // its inputs.
                glyphs.push(Glyph {
                    run: run_info_index,
                    id: info.glyph_id,
                    advance_units: override_units.unwrap_or(units[index]),
                    x_offset_pt: x_offsets[index],
                    y_offset_pt: positions[index].y_offset as f64 / upem * size,
                    byte_start,
                    byte_end,
                    script_gap_pt: 0.0,
                    tracking_held: holds[index],
                });
            }
        }

        // L-SCRIPTGAP (R-03, `sonda359.py`): a fifth of the size of the
        // glyph before the boundary.
        let mut widened = 0.0;
        for index in 1..glyphs.len() {
            let at = glyphs[index].byte_start;
            let left = &glyphs[index - 1];
            let before = text.get(..at).and_then(|text| text.chars().next_back());
            let after = text.get(at..).and_then(|text| text.chars().next());
            if left.byte_start < at
                && let (Some(before), Some(after)) = (before, after)
                && takes_script_gap(before, after)
            {
                let gap = infos[left.run].size_pt * 0.2;
                glyphs[index - 1].script_gap_pt = gap;
                widened += gap;
            }
            prefix[index] += widened;
        }
        if let Some(total) = prefix.last_mut() {
            *total += widened;
        }

        // C2 (G3, stability): true unless an RTL run's visual
        // order broke the ascending byte invariant.
        let byte_monotonic = glyphs
            .windows(2)
            .all(|pair| pair[0].byte_start <= pair[1].byte_start);
        let soft_hyphens = match byte_monotonic {
            true => soft_hyphens(&infos, &glyphs, &soft_bytes),
            false => Vec::new(),
        };
        Ok(ShapedText {
            text,
            runs: infos,
            glyphs,
            prefix,
            byte_monotonic,
            italic_room: false,
            portions: Vec::new(),
            divisions: None,
            soft_hyphens,
        })
    }

    /// The compiled plan for a face and segment properties, cached
    /// per face and kerning/ligature policy: the key is the face
    /// bytes address (pinned by the entry for as long as it lives)
    /// plus index, direction, script and the kern/no-liga flags
    /// (T12e; no-liga added by T22g). Built outside the lock on
    /// first sight - plan compilation is the expensive part, the
    /// lock only guards the map.
    #[allow(clippy::too_many_arguments)] // the key axes, no natural grouping (T22g)
    fn plan_for(
        &self,
        face: &rustybuzz::Face<'_>,
        bytes: &Arc<[u8]>,
        face_index: u32,
        direction: Direction,
        script: Script,
        kern: bool,
        no_liga: bool,
    ) -> Arc<ShapePlan> {
        let key = PlanKey {
            bytes: Arc::as_ptr(bytes) as *const u8 as usize,
            index: face_index,
            direction,
            script,
            kern,
            no_liga,
        };
        let cached = {
            let cache = self.plans.lock().expect("shaper plan cache poisoned");
            cache.get(&key).map(|entry| Arc::clone(&entry.plan))
        };
        match cached {
            Some(plan) => plan,
            None => {
                let plan = Arc::new(ShapePlan::new(
                    face,
                    direction,
                    Some(script),
                    None,
                    &plan_features(kern, no_liga),
                ));
                self.plans
                    .lock()
                    .expect("shaper plan cache poisoned")
                    .insert(
                        key,
                        PlanEntry {
                            keepalive: Arc::clone(bytes),
                            plan: Arc::clone(&plan),
                        },
                    );
                plan
            }
        }
    }
}

/// The horizontal factor of the advances under a `w:w` text scale (law
/// L-WAVG, R-24; I-05 amendment): LibreOffice scales the face's average
/// character width in whole twips, so the factor is close to
/// `percent / 100` but not equal. A face without that width scales by the
/// plain percent.
pub fn text_scale(face: &FontFace, size_pt: f64, percent: u32) -> f64 {
    scaled_average(face, size_pt, percent, |average| average)
}

/// The horizontal factor of the glyph shapes under the same scale (law
/// L-WSTRETCH, R-24): the same width over the even twips nearest to the
/// average.
pub fn glyph_scale(face: &FontFace, size_pt: f64, percent: u32) -> f64 {
    scaled_average(face, size_pt, percent, |average| {
        2.0 * (average / 2.0).round()
    })
}

/// The scaled average width of `face` over `base` of the plain one.
fn scaled_average(face: &FontFace, size_pt: f64, percent: u32, base: impl Fn(f64) -> f64) -> f64 {
    let plain = f64::from(percent) / 100.0;
    if percent == 100 {
        return 1.0;
    }
    let Some(parsed) = rustybuzz::Face::from_slice(&face.bytes, face.face_index) else {
        return plain;
    };
    let units = parsed
        .raw_face()
        .table(rustybuzz::ttf_parser::Tag::from_bytes(b"OS/2"))
        .and_then(|os2| Some(i16::from_be_bytes([*os2.get(2)?, *os2.get(3)?])))
        .unwrap_or(0);
    let average = f64::from(units) / f64::from(parsed.units_per_em()) * size_pt * 20.0;
    let base = base(average);
    if base <= 0.0 {
        return plain;
    }
    // The width rounds up from a fraction of 0.42 (measured between
    // 0.415 and 0.422).
    let width = (average + 0.58).floor();
    (width * f64::from(percent) / 100.0).floor() / base
}

/// Whether a face declares an East Asian code page and so stands taller
/// than its metrics (law L-CJKLINE, R-02). The declaration counts, not the
/// glyphs.
fn declares_east_asian(face: &rustybuzz::Face) -> bool {
    /// Bits 17-21 of `ulCodePageRange1`: Japanese, simplified Chinese,
    /// Korean Wansung, traditional Chinese, Korean Johab.
    const EAST_ASIAN: u32 = 0b1_1111 << 17;
    let ranges = face
        .raw_face()
        .table(rustybuzz::ttf_parser::Tag::from_bytes(b"OS/2"))
        .filter(|table| table.get(..2) != Some(&[0, 0]))
        .and_then(|table| table.get(78..82))
        .map_or(0, |raw| {
            u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]])
        });
    ranges & EAST_ASIAN != 0
}

/// The width of a space of `run`, from the face when the run does not set it.
fn space_width_pt(face: &rustybuzz::Face<'_>, run: &ShapeRun, size: f64) -> f64 {
    let em = run.space_advance_em.unwrap_or_else(|| {
        let advance = face
            .glyph_index(' ')
            .and_then(|glyph| face.glyph_hor_advance(glyph));
        f64::from(advance.unwrap_or(0)) / f64::from(face.units_per_em())
    });
    em * size * f64::from(run.scale_percent) / 100.0
}

const SOFT_HYPHEN: char = '\u{ad}';

/// The glyphs that open a line behind a soft hyphen, each with the hyphen
/// that closes the line before it (law L-SOFTHYPHEN, R-47).
fn soft_hyphens(infos: &[RunInfo], glyphs: &[Glyph], bytes: &[usize]) -> Vec<(usize, HyphenMark)> {
    let mark_at = |&byte: &usize| {
        let next = glyphs.partition_point(|glyph| glyph.byte_start < byte);
        let run = &infos[glyphs.get(next.checked_sub(1)?)?.run];
        (glyphs.get(next)?.byte_start == byte).then_some(())?;
        let face = rustybuzz::Face::from_slice(&run.face.bytes, run.face.face_index)?;
        let id = face.glyph_index('-')?;
        let units = i32::from(face.glyph_hor_advance(id)?);
        let mark = HyphenMark {
            language: HyphenLanguage::AmericanEnglish,
            glyph: u32::from(id.0),
            advance_pt: f64::from(units) * run.size_pt / f64::from(run.units_per_em),
            advance_units: units,
        };
        Some((next, mark))
    };
    bytes.iter().filter_map(mark_at).collect()
}
