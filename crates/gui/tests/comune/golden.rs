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
//! Golden fingerprints of the painted screens (refactoring safety net,
//! CODE-REVIEW-GUI.md R0).
//!
//! After the census pass, the frame output is tessellated exactly as
//! the renderer would receive it (meshes: positions, UVs, colors,
//! indices, clip rects, texture ids) and hashed. A pure refactoring
//! must keep every fingerprint IDENTICAL. The baselines live per
//! platform in `tests/golden/<os>/<label>.txt` (float math may differ
//! by one ulp between Windows and Linux).
//!
//! - missing baseline: it is written and the test passes;
//! - `GOLDEN_UPDATE=1`: every baseline is rewritten (only after a
//!   reviewed, intentional visual change).

use eframe::egui::{Context, FullOutput, Shape, epaint::Primitive};
use std::path::PathBuf;

/// FNV-1a 64: stable across platforms and toolchains.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn byte(&mut self, b: u8) {
        self.0 ^= u64::from(b);
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }
    fn bytes(&mut self, bs: &[u8]) {
        for &b in bs {
            self.byte(b);
        }
    }
    fn f32(&mut self, v: f32) {
        self.bytes(&v.to_bits().to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
}

/// Every painted text with its position (written next to a failed
/// baseline, to see WHAT moved).
fn testi(uscita: &FullOutput) -> String {
    fn visita(forma: &Shape, out: &mut String) {
        match forma {
            Shape::Text(t) => out.push_str(&format!(
                "{:.2} {:.2} {}\n",
                t.pos.x, t.pos.y, t.galley.job.text
            )),
            Shape::Vec(v) => v.iter().for_each(|f| visita(f, out)),
            _ => {}
        }
    }
    let mut out = String::new();
    for c in &uscita.shapes {
        visita(&c.shape, &mut out);
    }
    out
}

/// The fingerprint of one frame: hash plus a few readable counts.
fn impronta(ctx: &Context, uscita: FullOutput) -> String {
    let primitive = ctx.tessellate(uscita.shapes, uscita.pixels_per_point);
    let mut h = Fnv::new();
    let (mut mesh, mut vertici, mut indici) = (0_usize, 0_usize, 0_usize);
    for p in &primitive {
        let r = p.clip_rect;
        for v in [r.min.x, r.min.y, r.max.x, r.max.y] {
            h.f32(v);
        }
        match &p.primitive {
            Primitive::Mesh(m) => {
                mesh += 1;
                vertici += m.vertices.len();
                indici += m.indices.len();
                h.bytes(format!("{:?}", m.texture_id).as_bytes());
                for v in &m.vertices {
                    h.f32(v.pos.x);
                    h.f32(v.pos.y);
                    h.f32(v.uv.x);
                    h.f32(v.uv.y);
                    h.bytes(&v.color.to_array());
                }
                for &i in &m.indices {
                    h.u32(i);
                }
            }
            Primitive::Callback(_) => h.bytes(b"callback"),
        }
    }
    format!(
        "hash {:016x}\nmesh {mesh}\nvertici {vertici}\nindici {indici}\n",
        h.0
    )
}

fn cartella() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(std::env::consts::OS)
}

/// Compare (or write) the fingerprint of the frame labelled `etichetta`.
pub fn verifica_impronta(ctx: &Context, uscita: FullOutput, etichetta: &str) {
    let elenco_testi = testi(&uscita);
    let attuale = impronta(ctx, uscita);
    let dir = cartella();
    let file = dir.join(format!("{etichetta}.txt"));
    let aggiorna = std::env::var("GOLDEN_UPDATE").is_ok_and(|v| v == "1");
    if aggiorna || !file.exists() {
        std::fs::create_dir_all(&dir).expect("the golden folder is created");
        std::fs::write(&file, &attuale).expect("the golden baseline is written");
        std::fs::write(dir.join(format!("{etichetta}.testi")), &elenco_testi)
            .expect("the golden texts are written");
        eprintln!("GOLDEN {etichetta}: baseline written ({})", file.display());
        return;
    }
    let atteso = std::fs::read_to_string(&file).expect("the golden baseline reads");
    if atteso.replace("\r\n", "\n") != attuale {
        // The texts of the failing frame beside the baseline ones:
        // `diff <label>.testi <label>.testi.attuale` shows what moved.
        let _ = std::fs::write(
            dir.join(format!("{etichetta}.testi.attuale")),
            &elenco_testi,
        );
    }
    assert!(
        atteso.replace("\r\n", "\n") == attuale,
        "GOLDEN {etichetta}: the painted frame changed.\n--- expected\n{atteso}--- actual\n{attuale}\
         (a pure refactoring must not change it; after an intentional visual change rerun with GOLDEN_UPDATE=1)"
    );
}
