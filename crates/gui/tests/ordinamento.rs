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

//! Sprint B, the list laws (PIANO-ELENCO-E-OPZIONI B3/B4):
//!
//! * the name sorting speaks three states - ascending, descending,
//!   back to the add order - and the order is PHYSICAL: the plan
//!   follows, so with One merged PDF the list order IS the page
//!   order;
//! * the name comparison is NATURAL: digit runs compare as numbers
//!   («doc-2» before «doc-10»);
//! * a drag moves a row and the MANUAL order takes over (the
//!   sorting switches off);
//! * a reorder SURVIVES an add and a refresh: the survivors keep
//!   their current relative order, the new files append.

use batch::ExistingFiles;
use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};
use gui::core::{Chiave, Session, SessionOptions};
use gui::finestra::{Finestra, Ordinamento};
use gui::tema::ThemeId;
use std::path::PathBuf;

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch directory of this test only, with placeholder `.docx`
/// seeds - the session never parses them.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(nome: &str) -> Self {
        let root = std::env::temp_dir().join(format!("manto-ordinamento-{nome}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("la root del test si crea");
        Self { root }
    }
    fn docx(&self, nome: &str) -> PathBuf {
        let p = self.root.join(nome);
        std::fs::write(&p, b"seed").expect("il seed si scrive");
        p
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The names of the rows, in row order.
fn nomi(session: &Session) -> Vec<&str> {
    session.rows().iter().map(|r| r.name.as_str()).collect()
}

/// The input paths of the plan, in plan order.
fn piano(session: &Session) -> Vec<PathBuf> {
    session
        .plan()
        .expect("the plan exists")
        .entries
        .iter()
        .map(|e| e.input.clone())
        .collect()
}

#[test]
fn the_name_sorting_speaks_three_states_and_moves_the_plan() {
    let d = Scratch::new("tre-stati");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("c.docx"), d.docx("a.docx"), d.docx("b.docx")])
        .expect("the add plans");
    // The add order first.
    assert_eq!(nomi(&session), ["c.docx", "a.docx", "b.docx"]);
    // Ascending.
    session.ordina_per_nome(true);
    assert_eq!(nomi(&session), ["a.docx", "b.docx", "c.docx"]);
    // Descending.
    session.ordina_per_nome(false);
    assert_eq!(nomi(&session), ["c.docx", "b.docx", "a.docx"]);
    // Back to the add order.
    session.ordina_per_aggiunta();
    assert_eq!(nomi(&session), ["c.docx", "a.docx", "b.docx"]);
    // The plan follows the order: with One merged PDF the list
    // order IS the page order.
    session.ordina_per_nome(true);
    let piano = piano(&session);
    assert_eq!(
        piano
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy())
            .collect::<Vec<_>>(),
        ["a.docx", "b.docx", "c.docx"],
        "the plan entries follow the sorted rows"
    );
}

#[test]
fn the_name_comparison_is_natural() {
    let d = Scratch::new("naturale");
    let mut session = Session::new(options());
    session
        .add_paths(&[
            d.docx("doc-10.docx"),
            d.docx("doc-2.docx"),
            d.docx("doc-1.docx"),
        ])
        .expect("the add plans");
    session.ordina_per_nome(true);
    assert_eq!(
        nomi(&session),
        ["doc-1.docx", "doc-2.docx", "doc-10.docx"],
        "digit runs compare as numbers"
    );
}

#[test]
fn a_drag_moves_the_row_and_takes_over_the_sorting() {
    let d = Scratch::new("trascina");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("a.docx"), d.docx("b.docx"), d.docx("c.docx")])
        .expect("the add plans");
    // Sorted ascending, then a drag: c.docx moves before a.docx and
    // the MANUAL order rules - the window switches the sorting off
    // (the wiring test below covers that half).
    session.ordina_per_nome(true);
    session.riordina(2, 0);
    assert_eq!(nomi(&session), ["c.docx", "a.docx", "b.docx"]);
    // The plan follows the drag too.
    let piano = piano(&session);
    assert_eq!(
        piano
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy())
            .collect::<Vec<_>>(),
        ["c.docx", "a.docx", "b.docx"],
        "the plan entries follow the dragged rows"
    );
}

#[test]
fn a_reorder_survives_an_add() {
    let d = Scratch::new("sopravvive");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("a.docx"), d.docx("b.docx")])
        .expect("the add plans");
    session.riordina(1, 0);
    assert_eq!(nomi(&session), ["b.docx", "a.docx"]);
    // A new file appends; the survivors keep their order.
    session
        .add_paths(&[d.docx("c.docx")])
        .expect("the add plans");
    assert_eq!(
        nomi(&session),
        ["b.docx", "a.docx", "c.docx"],
        "the manual order survives the add"
    );
}

/// One pass of the window, headless.
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The texts of a pass with their vertical position, in paint order:
/// the row order of the list speaks through the y of the names.
fn testi_in_ordine(o: &FullOutput) -> Vec<String> {
    fn visita(s: &Shape, v: &mut Vec<(f32, String)>) {
        match s {
            Shape::Text(t) => v.push((
                t.galley.mesh_bounds.min.y + t.pos.to_vec2().y,
                t.galley.text().to_owned(),
            )),
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, &mut v);
    }
    v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    v.into_iter().map(|(_, t)| t).collect()
}

#[test]
fn the_header_click_cycles_and_the_drag_takes_over() {
    // The wiring: the three-state cycle of the Document header and
    // the drag switching the sorting off.
    let d = Scratch::new("ciclo");
    let percorsi = [d.docx("b.docx"), d.docx("a.docx"), d.docx("c.docx")];
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());

    let ordine_dipinto = |f: &mut Finestra, ctx: &Context| -> Vec<String> {
        let _ = giro(f, ctx);
        let out = giro(f, ctx);
        testi_in_ordine(&out)
            .into_iter()
            .filter(|t| t.ends_with(".docx") && t.len() < 12)
            .collect()
    };

    // Ascending.
    f.clic_intestazione(Chiave::Nome);
    assert_eq!(f.ordinamento(), Ordinamento::Crescente(Chiave::Nome));
    assert_eq!(
        ordine_dipinto(&mut f, &ctx),
        ["a.docx", "b.docx", "c.docx"],
        "the painted rows follow the ascending sorting"
    );
    // Descending.
    f.clic_intestazione(Chiave::Nome);
    assert_eq!(f.ordinamento(), Ordinamento::Decrescente(Chiave::Nome));
    assert_eq!(
        ordine_dipinto(&mut f, &ctx),
        ["c.docx", "b.docx", "a.docx"],
        "the painted rows follow the descending sorting"
    );
    // Back to the add order.
    f.clic_intestazione(Chiave::Nome);
    assert_eq!(f.ordinamento(), Ordinamento::Aggiunta);
    assert_eq!(
        ordine_dipinto(&mut f, &ctx),
        ["b.docx", "a.docx", "c.docx"],
        "the third click returns to the add order"
    );
    // A drag takes over: the sorting switches off and the manual
    // order rules.
    f.clic_intestazione(Chiave::Nome);
    f.trascina_riga(2, 0);
    assert_eq!(f.ordinamento(), Ordinamento::Aggiunta);
    assert_eq!(
        ordine_dipinto(&mut f, &ctx),
        ["c.docx", "a.docx", "b.docx"],
        "the drag moved c.docx first and switched the sorting off"
    );
}

/// The every-column sorting (Sprint B, the user's voice of the 4
/// dic: «mettere l'ordinamento su tutte le colonne»): the keys the
/// tables carry - size, folder, position - speak the same physical
/// law, and the header cycle switches column without passing
/// through the add order.
#[test]
fn the_sorting_speaks_every_column() {
    let d = Scratch::new("ogni-colonna");
    // Three sizes, three folders: the seeds carry different byte
    // counts so the Dimensione key has something to say.
    let piccolo = d.docx("piccolo.docx");
    std::fs::write(&piccolo, vec![0u8; 10]).expect("il piccolo");
    let medio = d.docx("medio.docx");
    std::fs::write(&medio, vec![0u8; 200]).expect("il medio");
    let grande = d.docx("grande.docx");
    std::fs::write(&grande, vec![0u8; 3000]).expect("il grande");
    let cartella_b = d.root.join("bravo");
    let cartella_a = d.root.join("alfa");
    std::fs::create_dir_all(&cartella_b).expect("bravo");
    std::fs::create_dir_all(&cartella_a).expect("alfa");
    let in_b = cartella_b.join("in-bravo.docx");
    std::fs::write(&in_b, vec![0u8; 50]).expect("in bravo");
    let in_a = cartella_a.join("in-alfa.docx");
    std::fs::write(&in_a, vec![0u8; 50]).expect("in alfa");

    let mut session = Session::new(options());
    session
        .add_paths(&[
            grande.clone(),
            in_b.clone(),
            piccolo.clone(),
            in_a.clone(),
            medio.clone(),
        ])
        .expect("the add plans");

    // By size, ascending: the unmeasurable never exists here, so
    // the byte order speaks.
    session.ordina_per_chiave(Chiave::Dimensione, true);
    assert_eq!(
        nomi(&session),
        [
            "piccolo.docx",
            "in-bravo.docx",
            "in-alfa.docx",
            "medio.docx",
            "grande.docx"
        ],
        "the size sorting speaks the bytes"
    );
    session.ordina_per_chiave(Chiave::Dimensione, false);
    assert_eq!(
        nomi(&session)[0],
        "grande.docx",
        "the size sorting descends"
    );

    // By folder, ascending: the parent directories compare natural
    // (the root is a prefix of its children and sorts first).
    session.ordina_per_chiave(Chiave::Cartella, true);
    assert_eq!(
        nomi(&session),
        [
            "grande.docx",
            "medio.docx",
            "piccolo.docx",
            "in-alfa.docx",
            "in-bravo.docx"
        ],
        "the folder sorting groups the directories"
    );

    // By position: ascending is the identity, descending reverses.
    let prima: Vec<String> = nomi(&session).iter().map(|s| (*s).to_owned()).collect();
    session.ordina_per_chiave(Chiave::Posizione, true);
    assert_eq!(
        nomi(&session),
        prima,
        "the position ascending is the identity"
    );
    session.ordina_per_chiave(Chiave::Posizione, false);
    let mut attesa: Vec<String> = prima.clone();
    attesa.reverse();
    assert_eq!(nomi(&session), attesa, "the position descending reverses");

    // The header cycle: another column takes over WITHOUT passing
    // through the add order.
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.clic_intestazione(Chiave::Dimensione);
    assert_eq!(f.ordinamento(), Ordinamento::Crescente(Chiave::Dimensione));
    f.clic_intestazione(Chiave::Cartella);
    assert_eq!(
        f.ordinamento(),
        Ordinamento::Crescente(Chiave::Cartella),
        "another column takes over directly"
    );
    f.clic_intestazione(Chiave::Cartella);
    assert_eq!(f.ordinamento(), Ordinamento::Decrescente(Chiave::Cartella));
    f.clic_intestazione(Chiave::Cartella);
    assert_eq!(f.ordinamento(), Ordinamento::Aggiunta);
}
