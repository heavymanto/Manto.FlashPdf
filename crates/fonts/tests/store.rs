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

//! L1 tests of the font store (task T09, rule R-10, interface I-04):
//! hermetic fixtures — `include_system = false`, every font generated
//! in memory by the support builder — one behavior per test.
//!
//! Both RED stages were compile-time: T09 referenced the whole I-04
//! contract before the crate existed, and the T09b completion
//! micro-task (10 Nov 2026 review, rilievo R1) referenced the
//! `FontReport` aggregate rows (`FontResolution`, counts) before they
//! existed — the same pattern as the T07/T08 interface REDs.

mod support;

use std::path::PathBuf;

use fonts::{
    FontNote, FontOrigin, FontResolution, FontStore, FontStoreConfig, FontStoreError, FontStyle,
    MissingFonts, Substitution,
};
use support::{FontSpec, TempDir, ttc, ttf};

/// Opens a hermetic store (`include_system = false`) on the fixture
/// directories. Panics when `open` rejects a valid setup.
fn open_store(extra_dirs: Vec<PathBuf>, bundle_dir: Option<PathBuf>) -> FontStore {
    FontStore::open(&FontStoreConfig {
        extra_dirs,
        bundle_dir,
        include_system: false,
    })
    .expect("open must succeed when at least one valid font is indexed")
}

/// Writes a single Regular face of `family` as `file_name`.
fn write_regular(dir: &TempDir, file_name: &str, family: &str) {
    dir.write(file_name, &ttf(&FontSpec::new(family, "Regular")));
}

/// R-10 par. 4.3 (table ratified with 5 rows, D3): a family absent
/// from every source resolves through the substitution table, and
/// every applied substitution is a typed report note.
#[test]
fn substitution_table_resolves_the_five_ratified_rows() {
    let bundle = TempDir::new("substitution");
    for substitute in [
        "Carlito",
        "Caladea",
        "Liberation Sans",
        "Liberation Serif",
        "Liberation Mono",
    ] {
        let file = format!("{}.ttf", substitute.to_ascii_lowercase().replace(' ', "-"));
        write_regular(&bundle, &file, substitute);
    }
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    for (requested, substitute) in [
        ("Calibri", "Carlito"),
        ("Cambria", "Caladea"),
        ("Arial", "Liberation Sans"),
        ("Times New Roman", "Liberation Serif"),
        ("Courier New", "Liberation Mono"),
    ] {
        let resolved = store.resolve(requested);
        assert_eq!(resolved.requested, requested);
        assert_eq!(resolved.family, substitute);
        assert!(matches!(resolved.origin, FontOrigin::Bundle));
        assert!(!resolved.faces.is_empty());

        let Some(Substitution {
            original,
            replacement,
        }) = &resolved.substituted
        else {
            panic!("the substitution table must fire for {requested}");
        };
        assert_eq!(original, requested);
        assert_eq!(replacement, substitute);

        assert!(
            store.report().notes.iter().any(|note| matches!(
                note,
                FontNote::Substituted { original, replacement }
                    if original == requested && replacement == substitute
            )),
            "a substitution applied to {requested} must be a report note"
        );
    }
}

/// I-04 invariant + R-10 par. 4.5: `require` fails if and only if at
/// least one family falls back to LastResort. It lists every missing
/// family in request order, deduplicated per family — "fantasy serif"
/// is the same family as "Fantasy Serif" under the case-insensitive
/// match of R-10 par. 4.2, so it collapses onto the first spelling.
#[test]
fn require_lists_every_last_resort_family_in_request_order() {
    let dir = TempDir::new("require");
    write_regular(&dir, "georgia.ttf", "Georgia");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    assert!(matches!(store.require(["Georgia"]), Ok(())));

    let Err(MissingFonts { families }) = store.require([
        "Fantasy Serif",
        "Georgia",
        "fantasy serif",
        "Another Missing",
    ]) else {
        panic!("require must fail while at least one family is unresolvable");
    };
    assert_eq!(families, ["Fantasy Serif", "Another Missing"]);
}

/// R-10 par. 4.5: an unresolvable family never fails the resolution —
/// it falls back to the deterministic LastResort face (Carlito Regular
/// when Carlito is indexed) with a `MissingFont` note, and `require`
/// reports it as missing.
#[test]
fn unresolvable_family_falls_back_to_last_resort_with_a_note() {
    let dir = TempDir::new("last-resort");
    write_regular(&dir, "carlito.ttf", "Carlito");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let resolved = store.resolve("Fantasy Serif");
    assert_eq!(resolved.requested, "Fantasy Serif");
    assert_eq!(resolved.family, "Carlito");
    assert!(matches!(resolved.origin, FontOrigin::LastResort));
    assert!(resolved.substituted.is_none());
    assert_eq!(resolved.faces.len(), 1);

    let selected = store.select("Fantasy Serif", FontStyle::default());
    assert_eq!(selected.requested, "Fantasy Serif");
    assert_eq!(selected.family, "Carlito");
    assert_eq!(selected.subfamily, "Regular");
    assert!(!selected.approximated);

    assert!(store.report().notes.iter().any(|note| matches!(
        note,
        FontNote::MissingFont { family } if family == "Fantasy Serif"
    )));
    assert!(matches!(
        store.require(["Fantasy Serif"]),
        Err(MissingFonts { .. })
    ));
}

/// R-10 par. 4.5, second arm: with no Carlito anywhere, the LastResort
/// face is the first face in the deterministic scan order (paths
/// sorted lexicographically per source, R-10 par. 4.8) — alpha.ttf.
#[test]
fn last_resort_without_carlito_takes_the_first_available_face() {
    let dir = TempDir::new("last-resort-order");
    write_regular(&dir, "alpha.ttf", "Verdana");
    write_regular(&dir, "zeta.ttf", "Georgia");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let resolved = store.resolve("Fantasy Serif");
    assert_eq!(resolved.family, "Verdana");
    assert!(matches!(resolved.origin, FontOrigin::LastResort));
}

/// R-10 par. 4.2: family matching is case-insensitive with trimming;
/// the effective family keeps the indexed spelling.
#[test]
fn family_match_is_case_insensitive_with_trim() {
    let dir = TempDir::new("case-insensitive");
    write_regular(&dir, "georgia.ttf", "Georgia");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    for query in ["georgia", "GEORGIA", "  Georgia  ", "geoRGia"] {
        let resolved = store.resolve(query);
        assert_eq!(resolved.family, "Georgia", "query {query:?}");
        assert!(resolved.substituted.is_none());
        assert!(!matches!(resolved.origin, FontOrigin::LastResort));
    }
    assert!(matches!(store.require(["  georgia "]), Ok(())));
}

/// R-10 par. 4.2: a TrueType collection contributes one index entry
/// per face, each with its own face index — `cambria.ttc` exposes
/// "Cambria" and "Cambria Math" as distinct families (par. 7.3).
#[test]
fn ttc_faces_are_indexed_separately_with_their_own_index() {
    let dir = TempDir::new("ttc");
    dir.write(
        "cambria.ttc",
        &ttc(&[
            FontSpec::new("Cambria", "Regular"),
            FontSpec::new("Cambria Math", "Regular"),
        ]),
    );
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let cambria = store.resolve("Cambria");
    assert_eq!(cambria.family, "Cambria");
    assert_eq!(cambria.faces.len(), 1);
    assert_eq!(cambria.faces[0].face_index, 0);
    assert_eq!(cambria.faces[0].subfamily, "Regular");
    assert!(matches!(cambria.origin, FontOrigin::Configured(0)));

    let math = store.resolve("Cambria Math");
    assert_eq!(math.family, "Cambria Math");
    assert_eq!(math.faces.len(), 1);
    assert_eq!(math.faces[0].face_index, 1);
    assert_eq!(math.faces[0].path, cambria.faces[0].path);

    let selected = store.select("Cambria Math", FontStyle::default());
    assert_eq!(selected.face_index, 1);
}

/// R-10 par. 4.4 (D6): a missing face is approximated by the nearest
/// real face — Regular for a bold request on a regular-only family —
/// and the divergence is declared with a `FaceApproximated` note. No
/// synthetic bold/italic in the MVP.
#[test]
fn missing_bold_face_selects_the_nearest_real_face_with_a_note() {
    let dir = TempDir::new("approximated");
    write_regular(&dir, "georgia.ttf", "Georgia");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let selected = store.select(
        "Georgia",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(selected.family, "Georgia");
    assert_eq!(selected.subfamily, "Regular");
    assert_eq!(
        selected.style,
        FontStyle {
            bold: false,
            italic: false
        }
    );
    assert!(selected.approximated);

    assert!(store.report().notes.iter().any(|note| matches!(
        note,
        FontNote::FaceApproximated { family, requested, used }
            if family == "Georgia"
                && *requested == FontStyle { bold: true, italic: false }
                && *used == FontStyle { bold: false, italic: false }
    )));
}

/// R-10 par. 4.4: an exact style match selects that face, with
/// `approximated` false. Faces of one family within a single source
/// are merged into the family (four files here).
#[test]
fn select_returns_the_exact_style_face_when_available() {
    let dir = TempDir::new("exact-face");
    dir.write(
        "carlito-regular.ttf",
        &ttf(&FontSpec::new("Carlito", "Regular")),
    );
    dir.write("carlito-bold.ttf", &ttf(&FontSpec::new("Carlito", "Bold")));
    dir.write(
        "carlito-italic.ttf",
        &ttf(&FontSpec::new("Carlito", "Italic")),
    );
    dir.write(
        "carlito-bold-italic.ttf",
        &ttf(&FontSpec::new("Carlito", "Bold Italic")),
    );
    let store = open_store(vec![dir.path().to_path_buf()], None);

    assert_eq!(store.resolve("Carlito").faces.len(), 4);

    let selected = store.select(
        "Carlito",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(selected.subfamily, "Bold");
    assert_eq!(
        selected.style,
        FontStyle {
            bold: true,
            italic: false
        }
    );
    assert!(!selected.approximated);

    let selected = store.select(
        "Carlito",
        FontStyle {
            bold: true,
            italic: true,
        },
    );
    assert_eq!(selected.subfamily, "Bold Italic");
    assert!(!selected.approximated);
}

/// R-10 par. 5: an unreadable or non-font file in a source is skipped
/// and counted — one `SkippedInvalidFont` note per file, never an
/// error — and the valid fonts of the same source still resolve.
#[test]
fn invalid_font_files_are_skipped_and_counted() {
    let dir = TempDir::new("invalid");
    dir.write("not-a-font.ttf", b"this is not a font file");
    dir.write("truncated.ttf", &[0x00, 0x01, 0x00, 0x00, 0xFF]);
    write_regular(&dir, "georgia.ttf", "Georgia");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let skipped = store
        .report()
        .notes
        .iter()
        .filter(|note| matches!(note, FontNote::SkippedInvalidFont { .. }))
        .count();
    assert_eq!(skipped, 2);
    assert!(store.report().notes.iter().any(|note| matches!(
        note,
        FontNote::SkippedInvalidFont { path } if path.ends_with("not-a-font.ttf")
    )));
    assert!(store.report().notes.iter().any(|note| matches!(
        note,
        FontNote::SkippedInvalidFont { path } if path.ends_with("truncated.ttf")
    )));

    assert_eq!(store.resolve("Georgia").family, "Georgia");
}

/// R-10 par. 5: a configured directory that does not exist lets the
/// cascade continue with a `FontDirMissing` note; a store with no
/// indexed font at all is a typed error (I-04: `NoFontsIndexed`).
#[test]
fn missing_configured_dir_is_noted_and_an_empty_store_fails_to_open() {
    let root = TempDir::new("missing-dir");
    let missing = root.path().join("no-such-dir");

    let error = FontStore::open(&FontStoreConfig {
        extra_dirs: vec![missing.clone()],
        bundle_dir: None,
        include_system: false,
    });
    assert!(matches!(error, Err(FontStoreError::NoFontsIndexed)));

    write_regular(&root, "carlito.ttf", "Carlito");
    let store = open_store(vec![missing.clone(), root.path().to_path_buf()], None);
    assert!(store.report().notes.iter().any(|note| matches!(
        note,
        FontNote::FontDirMissing { path } if *path == missing
    )));
    assert_eq!(store.resolve("Carlito").family, "Carlito");
}

/// R-10 par. 4.3 (D4): the table fires only when the family is absent
/// from every source — Calibri next to Carlito resolves as Calibri.
/// A substitution is a legitimate resolution: `require` passes (Q1).
#[test]
fn a_family_present_in_a_source_is_never_substituted() {
    let dir = TempDir::new("present");
    write_regular(&dir, "calibri.ttf", "Calibri");
    write_regular(&dir, "carlito.ttf", "Carlito");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let resolved = store.resolve("Calibri");
    assert_eq!(resolved.family, "Calibri");
    assert!(resolved.substituted.is_none());
    assert!(matches!(resolved.origin, FontOrigin::Configured(0)));

    assert!(matches!(store.require(["Calibri"]), Ok(())));
    assert!(
        !store
            .report()
            .notes
            .iter()
            .any(|note| matches!(note, FontNote::Substituted { .. }))
    );
}

/// R-10 par. 4.1: the first source containing the family wins the
/// whole resolution — no merging of same-name families across sources
/// (out of scope in I-04) — and `Configured(i)` records which
/// directory of the cascade provided it.
#[test]
fn the_first_source_of_the_cascade_wins_and_is_not_merged() {
    let first = TempDir::new("cascade-first");
    let second = TempDir::new("cascade-second");
    let bundle = TempDir::new("cascade-bundle");
    write_regular(&first, "georgia.ttf", "Georgia");
    second.write("georgia.ttf", &ttf(&FontSpec::new("Georgia", "Bold")));
    write_regular(&second, "verdana.ttf", "Verdana");
    write_regular(&bundle, "georgia.ttf", "Georgia");
    let store = open_store(
        vec![first.path().to_path_buf(), second.path().to_path_buf()],
        Some(bundle.path().to_path_buf()),
    );

    let resolved = store.resolve("Georgia");
    assert_eq!(resolved.family, "Georgia");
    assert!(matches!(resolved.origin, FontOrigin::Configured(0)));
    assert_eq!(resolved.faces.len(), 1);
    assert_eq!(resolved.faces[0].subfamily, "Regular");

    assert!(matches!(
        store.resolve("Verdana").origin,
        FontOrigin::Configured(1)
    ));
}

/// R-10 par. 4.2 (D2): both nameID 1 and nameID 16 are indexed as
/// family names — a face filed as "Carlito Display" (nameID 1) under
/// the typographic family "Carlito" (nameID 16) answers to both.
#[test]
fn both_nameid_1_and_nameid_16_index_the_face() {
    let dir = TempDir::new("nameid-16");
    let mut spec = FontSpec::new("Carlito Display", "Bold");
    spec.typographic_family = Some("Carlito".to_string());
    dir.write("carlito-display-bold.ttf", &ttf(&spec));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    for query in ["Carlito Display", "Carlito"] {
        let resolved = store.resolve(query);
        assert!(!resolved.faces.is_empty(), "query {query:?}");
        assert!(resolved.substituted.is_none());
        assert!(!matches!(resolved.origin, FontOrigin::LastResort));
    }

    let selected = store.select(
        "Carlito",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(selected.subfamily, "Bold");
    assert!(!selected.approximated);
}

/// T28a, errata R-10 par. 4.4 (ratified 23 Nov 2026): in a bucket
/// merged by a nameID 16 collision, the face whose nameID 1 IS the
/// requested family wins — the typographic alias only makes the
/// family findable, it never outranks the primary registration. Bench
/// evidence: ARIALN.TTF (nameID 1 "Arial Narrow", nameID 16 "Arial")
/// sorts before arial.ttf in byte-lexicographic order and stole every
/// "Arial" selection with `approximated = false`.
#[test]
fn nameid_1_face_wins_the_merged_bucket_over_the_nameid_16_alias() {
    let dir = TempDir::new("t28a-precedence");
    // The colliding file sorts FIRST: the bench condition (ARIALN.TTF
    // precedes arial.ttf in the deterministic scan order).
    let mut narrow = FontSpec::new("Arial Narrow", "Regular");
    narrow.typographic_family = Some("Arial".to_string());
    dir.write("a-colliding-narrow.ttf", &ttf(&narrow));
    dir.write("b-real-arial.ttf", &ttf(&FontSpec::new("Arial", "Regular")));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let selected = store.select("Arial", FontStyle::default());
    assert_eq!(
        selected.path.file_name().and_then(|n| n.to_str()),
        Some("b-real-arial.ttf"),
        "the nameID 1 face must win the merged bucket"
    );
    assert!(!selected.approximated);

    // The narrow family keeps its own bucket and still resolves.
    let narrow_sel = store.select("Arial Narrow", FontStyle::default());
    assert_eq!(
        narrow_sel.path.file_name().and_then(|n| n.to_str()),
        Some("a-colliding-narrow.ttf")
    );
}

/// T28a, errata R-10 par. 4.4: the alias never competes on style
/// either — when the bucket holds primary faces, the selection runs
/// on them alone (approximating a missing style) before any alias
/// face is considered.
#[test]
fn merged_bucket_selection_runs_on_primary_faces_only() {
    let dir = TempDir::new("t28a-style");
    let mut narrow_bold = FontSpec::new("Arial Narrow", "Bold");
    narrow_bold.typographic_family = Some("Arial".to_string());
    dir.write("a-colliding-narrow-bold.ttf", &ttf(&narrow_bold));
    dir.write("b-real-arial.ttf", &ttf(&FontSpec::new("Arial", "Regular")));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let selected = store.select(
        "Arial",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(
        selected.path.file_name().and_then(|n| n.to_str()),
        Some("b-real-arial.ttf"),
        "a missing style is approximated on the primary face, not borrowed from the alias"
    );
    assert!(selected.approximated);
}

/// T28b, errata R-10 par. 4.3 (ratified with the T28 series, 23 Nov
/// 2026): legacy name rows — "Arial MT"/"ArialMT" are the PostScript
/// era spellings of Arial, "Courier" the GDI map to Courier New.
/// LibreOffice resolves them to the real families on the bench
/// (golden DDS1 embeds ArialMT); the store must resolve them through
/// the substitution table instead of falling back to LastResort
/// Carlito (bench evidence: TMP/dock-adv/fontprobe-after.txt).
#[test]
fn legacy_name_rows_substitute_to_the_real_family() {
    let dir = TempDir::new("t28b-alias");
    write_regular(&dir, "arial.ttf", "Arial");
    dir.write("arial-bold.ttf", &ttf(&FontSpec::new("Arial", "Bold")));
    write_regular(&dir, "courier-new.ttf", "Courier New");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    for (requested, substitute) in [
        ("Arial MT", "Arial"),
        ("ArialMT", "Arial"),
        ("Courier", "Courier New"),
    ] {
        let resolved = store.resolve(requested);
        assert!(
            !matches!(resolved.origin, FontOrigin::LastResort),
            "{requested} must not fall back to LastResort"
        );
        assert_eq!(resolved.family, substitute);
        let substitution = resolved
            .substituted
            .as_ref()
            .unwrap_or_else(|| panic!("{requested} must record the substitution"));
        assert_eq!(substitution.original, requested);
        assert_eq!(substitution.replacement, substitute);
    }

    // The style request travels through the alias row.
    let selected = store.select(
        "Arial MT",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(selected.subfamily, "Bold");
    assert!(!selected.approximated);

    // The strict API sees the legacy names as resolved.
    assert!(store.require(["Arial MT", "ArialMT", "Courier"]).is_ok());
}

/// R-10 par. 4.6: every family of vertical metrics is exposed in font
/// units straight from the file (which one governs the line height is
/// deferred to R-11/T11, D7).
#[test]
fn select_exposes_the_vertical_metrics_of_the_file() {
    let dir = TempDir::new("metrics");
    let mut spec = FontSpec::new("Georgia", "Regular");
    spec.units_per_em = 2048;
    spec.hhea = (1500, -500, 100);
    spec.typo = (1400, -600, 50);
    spec.win = (1600, 700);
    spec.cap_height = 1200;
    dir.write("georgia.ttf", &ttf(&spec));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let metrics = &store.select("Georgia", FontStyle::default()).metrics;
    assert_eq!(metrics.units_per_em, 2048);
    assert_eq!(metrics.hhea.ascender, 1500);
    assert_eq!(metrics.hhea.descender, -500);
    assert_eq!(metrics.hhea.line_gap, 100);
    assert_eq!(metrics.os2_typo.ascender, 1400);
    assert_eq!(metrics.os2_typo.descender, -600);
    assert_eq!(metrics.os2_typo.line_gap, 50);
    assert_eq!(metrics.os2_win.ascent, 1600);
    assert_eq!(metrics.os2_win.descent, 700);
    assert_eq!(metrics.cap_height, Some(1200));
}

/// I-04 invariant: `resolve` and `select` never panic, on any family
/// name — empty, blank, non-ASCII (the full-width Japanese family
/// names the census found in the corpus templates are fair game).
#[test]
fn resolve_and_select_never_panic_on_arbitrary_family_names() {
    let dir = TempDir::new("arbitrary");
    write_regular(&dir, "carlito.ttf", "Carlito");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    for family in ["", "   ", "ＭＳ 明朝", "\n\tCalibri "] {
        let _ = store.resolve(family);
        let _ = store.select(
            family,
            FontStyle {
                bold: true,
                italic: true,
            },
        );
    }
}

/// I-04: `load` is the only I/O after `open` — stateless (Q2), it
/// returns the file bytes and the face index for the shaping (T10)
/// and the embedding (T12).
#[test]
fn load_returns_the_file_bytes_and_the_face_index() {
    let dir = TempDir::new("load");
    let georgia = ttf(&FontSpec::new("Georgia", "Regular"));
    dir.write("georgia.ttf", &georgia);
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let selected = store.select("Georgia", FontStyle::default());
    let face = store
        .load(&selected)
        .expect("loading an indexed face must succeed");
    assert_eq!(face.bytes.as_ref(), georgia.as_slice());
    assert_eq!(face.face_index, selected.face_index);
}

/// R-10 par. 4.8: the same config produces the same index — two
/// stores opened on the same fixtures resolve identically, face order
/// included (paths sorted lexicographically, faces by index).
#[test]
fn the_same_config_produces_the_same_resolution() {
    let dir = TempDir::new("determinism");
    dir.write(
        "carlito-regular.ttf",
        &ttf(&FontSpec::new("Carlito", "Regular")),
    );
    dir.write("carlito-bold.ttf", &ttf(&FontSpec::new("Carlito", "Bold")));
    dir.write(
        "carlito-italic.ttf",
        &ttf(&FontSpec::new("Carlito", "Italic")),
    );
    write_regular(&dir, "georgia.ttf", "Georgia");

    let config = FontStoreConfig {
        extra_dirs: vec![dir.path().to_path_buf()],
        bundle_dir: None,
        include_system: false,
    };
    let first = FontStore::open(&config).expect("first open");
    let second = FontStore::open(&config).expect("second open");

    for family in ["Carlito", "Georgia", "Missing Family"] {
        let a = first.resolve(family);
        let b = second.resolve(family);
        assert_eq!(a.family, b.family);
        let a = a
            .faces
            .iter()
            .map(|face| (&face.subfamily, face.face_index))
            .collect::<Vec<_>>();
        let b = b
            .faces
            .iter()
            .map(|face| (&face.subfamily, face.face_index))
            .collect::<Vec<_>>();
        assert_eq!(a, b, "family {family:?}");
    }
}

/// I-04, docstring of `report()` (completion micro-task T09b): the
/// report aggregates the selections per (folded family, style) — one
/// row per distinct request, in first-request order, with the count
/// of the calls that folded into it; the first requested spelling is
/// the one the row keeps.
#[test]
fn report_aggregates_selections_per_folded_family_and_style() {
    let dir = TempDir::new("aggregate");
    dir.write(
        "carlito-regular.ttf",
        &ttf(&FontSpec::new("Carlito", "Regular")),
    );
    dir.write("carlito-bold.ttf", &ttf(&FontSpec::new("Carlito", "Bold")));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let bold = FontStyle {
        bold: true,
        italic: false,
    };
    let regular = FontStyle::default();

    store.select("Carlito", bold);
    store.select("Carlito", bold);
    // Same folded key as "Carlito" (R-10 par. 4.2): one row.
    store.select("  CARLITO ", bold);
    store.select("Carlito", regular);

    let report = store.report();
    assert_eq!(
        report.resolutions,
        vec![
            FontResolution {
                requested: "Carlito".to_string(),
                family: "Carlito".to_string(),
                requested_style: bold,
                origin: FontOrigin::Configured(0),
                substituted: None,
                subfamily: "Bold".to_string(),
                style: bold,
                approximated: false,
                count: 3,
            },
            FontResolution {
                requested: "Carlito".to_string(),
                family: "Carlito".to_string(),
                requested_style: regular,
                origin: FontOrigin::Configured(0),
                substituted: None,
                subfamily: "Regular".to_string(),
                style: regular,
                approximated: false,
                count: 1,
            },
        ],
        "one row per (folded family, style), first-request order"
    );
    let counted: usize = report.resolutions.iter().map(|row| row.count).sum();
    assert_eq!(counted, 4, "the counts must cover every select call");
}

/// I-04 invariant ("the report counts the resolutions actually
/// performed"): only `select` aggregates — a `resolve` walk leaves
/// the rows empty — and a LastResort selection still reports its
/// outcome row.
#[test]
fn resolve_does_not_aggregate_only_select_counts() {
    let dir = TempDir::new("resolve-only");
    write_regular(&dir, "carlito.ttf", "Carlito");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let _ = store.resolve("Carlito");
    let _ = store.resolve("Fantasy Serif");
    let _ = store.resolve("Carlito");
    assert!(
        store.report().resolutions.is_empty(),
        "resolve alone must not aggregate"
    );

    let _ = store.select("Fantasy Serif", FontStyle::default());
    assert_eq!(
        store.report().resolutions,
        vec![FontResolution {
            requested: "Fantasy Serif".to_string(),
            family: "Carlito".to_string(),
            requested_style: FontStyle::default(),
            origin: FontOrigin::LastResort,
            substituted: None,
            subfamily: "Regular".to_string(),
            style: FontStyle::default(),
            approximated: false,
            count: 1,
        }]
    );
}

/// R-10 par. 4.3 + 4.7: a substituted selection reports the effective
/// family, its origin and the substitution itself in its aggregate
/// row.
#[test]
fn substituted_selections_report_the_effective_family() {
    let bundle = TempDir::new("substituted-row");
    write_regular(&bundle, "carlito.ttf", "Carlito");
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    let _ = store.select("Calibri", FontStyle::default());
    assert_eq!(
        store.report().resolutions,
        vec![FontResolution {
            requested: "Calibri".to_string(),
            family: "Carlito".to_string(),
            requested_style: FontStyle::default(),
            origin: FontOrigin::Bundle,
            substituted: Some(Substitution {
                original: "Calibri".to_string(),
                replacement: "Carlito".to_string(),
            }),
            subfamily: "Regular".to_string(),
            style: FontStyle::default(),
            approximated: false,
            count: 1,
        }]
    );
}

/// R-10 par. 4.4 + 4.7: an approximated selection reports the nearest
/// real face — its subfamily and style — with `approximated` set,
/// next to the style that was requested.
#[test]
fn approximated_selections_report_the_nearest_real_face() {
    let dir = TempDir::new("approximated-row");
    write_regular(&dir, "georgia.ttf", "Georgia");
    let store = open_store(vec![dir.path().to_path_buf()], None);

    let bold = FontStyle {
        bold: true,
        italic: false,
    };
    let _ = store.select("Georgia", bold);
    assert_eq!(
        store.report().resolutions,
        vec![FontResolution {
            requested: "Georgia".to_string(),
            family: "Georgia".to_string(),
            requested_style: bold,
            origin: FontOrigin::Configured(0),
            substituted: None,
            subfamily: "Regular".to_string(),
            style: FontStyle::default(),
            approximated: true,
            count: 1,
        }]
    );
}
