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
// Affero General Public License along with this program.
// If not, see <https://www.gnu.org/licenses/>.

//! UX05 (rewrite of the T15w layout suite): the wizard changed its
//! skin (REDESIGN_UI.md §5) and the zoning laws follow. The four
//! zones of the old screen - input row, list, output stack, fused
//! status strip - are GONE; what the geometry pins now:
//!
//! * STEP 1 (Empty): ONE drop zone between the title bar and the
//!   navigation bar, nothing else - no input row, no table;
//! * STEP 1b (Ready): TWO columns - the list card on the left, the
//!   Output panel on the right;
//! * the NAVIGATION BAR closes every step at the bottom: Back at the
//!   left edge, the primary door at the right edge;
//! * the old fused strip (message + "Processed:" counter + bar)
//!   never speaks again: the wizard's run speaks its own counter in
//!   the converting card, and nothing paints at rest.
//!
//! All pinned on the VISIBLE geometry of a painted pass (the
//! `tests\finestra.rs` headless pattern - no internals).

use std::fs;
use std::path::PathBuf;

use batch::ExistingFiles;
use eframe::egui::{Color32, Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::tema::ThemeId;

/// The session the shell would build (the T15 shell's own options).
fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: true,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch directory of this test only (Sacra 2: isolation), with
/// placeholder `.docx` seeds - the session never parses them.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("gui-layout-{tag}-{}", std::process::id()));
        fs::create_dir_all(&root).expect("the scratch directory builds");
        Scratch { root }
    }

    fn docx(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, b"placeholder").expect("the seed writes");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// One pass of the window, headless (the `tests\finestra.rs` pattern).
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The visible texts of a pass with their screen rects and the font
/// size of their first section: a text counts only when its rectangle
/// actually intersects its clip rect (the `tests\lista.rs` law).
fn testi(o: &FullOutput) -> Vec<(String, Rect, f32)> {
    fn visita(s: &Shape, clip: Rect, v: &mut Vec<(String, Rect, f32)>) {
        match s {
            Shape::Text(t) => {
                let rett = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                let inter = rett.intersect(clip);
                let corpo = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.font_id.size)
                    .unwrap_or(0.0);
                if inter.width() > 1.0 && inter.height() > 1.0 {
                    v.push((t.galley.text().to_string(), rett, corpo));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, clip, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, c.clip_rect, &mut v);
    }
    v
}

/// The rects of the FILLED shapes of a pass. The panel backgrounds
/// are full width, the widget markers are tiny: the caller filters
/// by size.
fn rettangoli_pieni(o: &FullOutput) -> Vec<Rect> {
    fn visita(s: &Shape, v: &mut Vec<Rect>) {
        match s {
            Shape::Rect(r) => {
                if r.fill != Color32::TRANSPARENT {
                    v.push(r.rect);
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, &mut v);
    }
    v
}

/// The rect and font size of the one text that equals `atteso`.
fn esatto(testi: &[(String, Rect, f32)], atteso: &str) -> (Rect, f32) {
    testi
        .iter()
        .find(|(t, _, _)| t == atteso)
        .map(|(_, r, s)| (*r, *s))
        .unwrap_or_else(|| panic!("the text {atteso:?} is not painted: {testi:?}"))
}

/// The rect of the first text that contains `atteso`.
fn contiene(testi: &[(String, Rect, f32)], atteso: &str) -> Rect {
    testi
        .iter()
        .find(|(t, _, _)| t.contains(atteso))
        .map(|(_, r, _)| *r)
        .unwrap_or_else(|| panic!("no text carries {atteso:?}: {testi:?}"))
}

/// The rect of the window-name text of the title bar (the top-most
/// fixed reference of every screen).
fn riferimento_barra(testi: &[(String, Rect, f32)]) -> Rect {
    contiene(testi, "MantoFlashPdf")
}

#[test]
fn the_first_step_is_one_drop_zone_between_the_bars() {
    // §5.1: with no documents the whole content is the drop zone:
    // its title sits between the title bar and the navigation bar,
    // and NOTHING else paints in between - no input row (that lives
    // in the Single screen), no table, no output stack.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi_passo = testi(&out);
    let barra = riferimento_barra(&testi_passo);
    let (titolo, corpo) = esatto(&testi_passo, "Drop Word documents here");
    // The navigation bar below (C1, CLAUDE 14:17: the Back door left
    // the step, the hint left the bar for a tooltip) - the state
    // label is the bar's left anchor now.
    let indietro = contiene(&testi_passo, "Ready");
    assert_eq!(
        corpo, 32.0,
        "the drop title wears the 32 px hero body (§5.1)"
    );
    assert!(
        titolo.top() > barra.bottom(),
        "the drop zone sits below the title bar ({} vs {})",
        titolo.top(),
        barra.bottom()
    );
    assert!(
        titolo.top() < indietro.top(),
        "the drop zone sits above the navigation bar ({} vs {})",
        titolo.top(),
        indietro.top()
    );
    // C3: the hint is a TOOLTIP on the disabled Next - it never
    // paints as a bar text anymore.
    assert!(
        !testi_passo
            .iter()
            .any(|(t, _, _)| t.contains("Add documents to continue")),
        "the hint left the bar (C3): {:?}",
        testi_passo.iter().map(|(t, _, _)| t).collect::<Vec<_>>()
    );
    // No input row and no table: the words of the Single screen's
    // toolbar and of the review never paint here (the step indicator
    // of the title bar legitimately says "Documents" - that is the
    // chrome, not the content).
    for assente in ["Filter by name", "Add more", "Options", "Folder"] {
        assert!(
            !testi_passo.iter().any(|(t, _, _)| t.contains(assente)),
            "the first step carries no {assente:?}: {:?}",
            testi_passo.iter().map(|(t, _, _)| t).collect::<Vec<_>>()
        );
    }
}

#[test]
fn the_review_speaks_two_columns() {
    // §5.2: the review is the list card on the left and the Options
    // panel on the right, both between the two bars.
    let d = Scratch::new("colonne");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi_passo = testi(&out);
    let barra = riferimento_barra(&testi_passo);
    let (documento, _) = esatto(&testi_passo, "Document");
    let (opzioni, _) = esatto(&testi_passo, "Options");
    let (indietro, _) = esatto(&testi_passo, "Back");
    assert!(
        documento.left() < opzioni.left(),
        "the list sits left of the Options panel ({} vs {})",
        documento.left(),
        opzioni.left()
    );
    for (nome, rett) in [("the list", documento), ("the Options panel", opzioni)] {
        assert!(
            rett.top() > barra.bottom(),
            "{nome} sits below the title bar ({} vs {})",
            rett.top(),
            barra.bottom()
        );
        assert!(
            rett.top() < indietro.top(),
            "{nome} sits above the navigation bar ({} vs {})",
            rett.top(),
            indietro.top()
        );
    }
}

#[test]
fn the_navigation_bar_closes_the_screen() {
    // §5: the navigation bar owns the bottom of every step: Back at
    // the left edge, the primary door at the right edge. In the
    // review the primary is the Convert door with its count.
    let d = Scratch::new("navigazione");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi_passo = testi(&out);
    let (indietro, _) = esatto(&testi_passo, "Back");
    // The primary door wears its word (the bolt is a painted stroke
    // at its left, §4.11 - the word carries the oracle).
    let primaria = contiene(&testi_passo, "Convert 1 document");
    // The last ~70 px of a 700 px screen.
    for (nome, rett) in [("Back", indietro), ("the primary", primaria)] {
        assert!(
            rett.bottom() > 630.0,
            "{nome} sits in the navigation bar ({} vs >630)",
            rett.bottom()
        );
    }
    assert!(
        indietro.left() < 90.0,
        "the Back door hugs the left edge (its word follows the stroke chevron: {})",
        indietro.left()
    );
    assert!(
        primaria.right() > 890.0,
        "the primary hugs the right edge ({} vs >890)",
        primaria.right()
    );
    assert!(
        indietro.left() < primaria.left(),
        "Back sits left of the primary ({} vs {})",
        indietro.left(),
        primaria.left()
    );
}

#[test]
fn the_old_fused_strip_never_speaks_again() {
    // The T15w fused strip is gone (§11): its "Processed:" counter
    // and its zero-progress bar never paint. At rest (queue loaded,
    // no run) the navigation bar carries the summary only - no
    // counter, no bar in the bottom band.
    let d = Scratch::new("silenzio");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi_passo = testi(&out);
    assert!(
        !testi_passo.iter().any(|(t, _, _)| t.contains("Processed:")),
        "the old counter is gone: {:?}",
        testi_passo.iter().map(|(t, _, _)| t).collect::<Vec<_>>()
    );
    let striscia = rettangoli_pieni(&out)
        .into_iter()
        // A bar is a THIN filled rect; the Convert door of the
        // navigation bar lives in the same band and is a door, not a
        // bar.
        .filter(|r| (40.0..500.0).contains(&r.width()) && r.height() < 15.0 && r.top() > 630.0)
        .collect::<Vec<_>>();
    assert!(
        striscia.is_empty(),
        "no bar speaks before a run: {striscia:?}"
    );
}
