// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The shaper (I-05): the only place in the project that talks to
//! rustybuzz. Produces glyph advances in pt and the per-run R-02
//! metrics; the R-03 line law lives in `lines`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rustybuzz::{Direction, Script, ShapePlan, UnicodeBuffer};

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

/// Plan identity: the face (bytes pointer + index) and the segment
/// properties the plan was compiled for.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PlanKey {
    bytes: usize,
    index: u32,
    direction: Direction,
    script: Script,
}

/// The shaping feature policy of the golden (T10 L2 evidence): pair
/// kerning is OFF. In OOXML kerning is opt-in via `w:kern` and the
/// corpus body paragraphs do not carry it, so the references are laid
/// out un-kerned - while rustybuzz, like HarfBuzz, enables the `kern`
/// feature by default. With kerning on, the URL words of
/// synthetic/mkt-06 measure ~0.7 pt narrower than the reference and
/// the R-03 par. 4.3 threshold (ratified k) rejects the golden's
/// hyphen division; with it off every kerned word matches the
/// reference within ~0.1 pt.
///
/// Lacuna, flagged to the reviewer: `w:kern` is not modeled by the
/// resolved run (I-03), so a document that asks for kerning (e.g. a
/// Title style, 26 pt in this corpus) is still laid out un-kerned.
/// Modeling it means a resolved-run flag and an I-05 amendment - a
/// deliberate decision, not a silent one.
///
/// `ccmp` is off too (reviewer decision, 11 Nov 2026): Cambria's
/// `ccmp` splits precomposed letters ("è") into base plus combining
/// mark, sharing one cluster; the reference embeds the precomposed
/// glyph and the text channel would read "eè". With `ccmp` off the
/// cmap glyph is used as is.
fn plan_features() -> Vec<rustybuzz::Feature> {
    vec![
        rustybuzz::Feature::new(rustybuzz::ttf_parser::Tag::from_bytes(b"kern"), 0, ..),
        rustybuzz::Feature::new(rustybuzz::ttf_parser::Tag::from_bytes(b"ccmp"), 0, ..),
    ]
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
        let mut text = String::new();
        let mut infos: Vec<RunInfo> = Vec::with_capacity(runs.len());
        let mut glyphs: Vec<Glyph> = Vec::new();
        let mut prefix: Vec<f64> = Vec::with_capacity(64);
        prefix.push(0.0);

        for run in runs.iter() {
            if run.text.is_empty() {
                continue;
            }
            let face = rustybuzz::Face::from_slice(&run.face.bytes, run.face.face_index).ok_or(
                ShapingError::InvalidFace {
                    face_index: run.face.face_index,
                },
            )?;
            let upem = f64::from(face.units_per_em());

            // R-02 par. 4.1: hhea per run, the line gap folded into
            // the ascent; f64 pt, no rounding here (par. 4.9 - the
            // twip is where rounding happens).
            let ascender = f64::from(face.ascender());
            let descender = f64::from(face.descender());
            let gap = f64::from(face.line_gap());
            let size = run.size_pt;
            let ascent_pt = (ascender + gap) / upem * size;
            let descent_pt = -descender / upem * size;
            let single_tw = ((ascender + gap - descender) / upem * size * 20.0).round() as i32;

            // Segment properties from the content itself, so the plan
            // always matches the buffer (shape_with_plan asserts it).
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(&run.text);
            buffer.guess_segment_properties();
            let direction = buffer.direction();
            let script = buffer.script();

            let plan = self.plan_for(
                &face,
                &run.face.bytes,
                run.face.face_index,
                direction,
                script,
            );

            let shaped = rustybuzz::shape_with_plan(&face, &plan, buffer);
            let glyph_infos = shaped.glyph_infos();
            let positions = shaped.glyph_positions();

            let run_start = text.len();
            text.push_str(&run.text);
            let run_end = text.len();
            // The glyph-to-run index is the position in `infos`, not
            // in the input slice: empty runs are skipped above, so
            // the two would desynchronize (review F2).
            let run_info_index = infos.len();
            infos.push(RunInfo {
                face: run.face.clone(),
                size_pt: size,
                ascent_pt,
                descent_pt,
                single_tw,
            });

            // Clusters are byte offsets in the run text; the next
            // glyph's cluster closes this one's range. Decompositions
            // share a cluster (empty range), ligatures span up to the
            // next distinct cluster - no character lost or doubled.
            let count = glyph_infos.len();
            for (index, (info, position)) in glyph_infos.iter().zip(positions).enumerate() {
                let byte_start = run_start + info.cluster as usize;
                let byte_end = if index + 1 < count {
                    run_start + glyph_infos[index + 1].cluster as usize
                } else {
                    run_end
                };
                let advance_pt = position.x_advance as f64 / upem * size;
                let running = prefix.last().copied().unwrap_or(0.0) + advance_pt;
                prefix.push(running);
                glyphs.push(Glyph {
                    run: run_info_index,
                    id: info.glyph_id,
                    x_offset_pt: position.x_offset as f64 / upem * size,
                    y_offset_pt: position.y_offset as f64 / upem * size,
                    byte_start,
                    byte_end,
                });
            }
        }

        Ok(ShapedText {
            text,
            runs: infos,
            glyphs,
            prefix,
        })
    }

    /// The compiled plan for a face and segment properties, cached
    /// per face: the key is the face bytes address (pinned by the
    /// entry for as long as it lives) plus index, direction and
    /// script. Built outside the lock on first sight - plan
    /// compilation is the expensive part, the lock only guards the
    /// map.
    fn plan_for(
        &self,
        face: &rustybuzz::Face<'_>,
        bytes: &Arc<[u8]>,
        face_index: u32,
        direction: Direction,
        script: Script,
    ) -> Arc<ShapePlan> {
        let key = PlanKey {
            bytes: Arc::as_ptr(bytes) as *const u8 as usize,
            index: face_index,
            direction,
            script,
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
                    &plan_features(),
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
