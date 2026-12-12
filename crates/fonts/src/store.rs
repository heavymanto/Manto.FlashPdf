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

//! The font store (interface I-04, rule R-10): the immutable index of
//! the cascade sources plus the resolution, selection and loading.

use std::fs;
use std::sync::Mutex;

use crate::config::FontStoreConfig;
use crate::index::{FamilyEntry, Source, fold, scan_dir, system_font_dirs};
use crate::types::{
    FaceInfo, FontError, FontFace, FontNote, FontOrigin, FontReport, FontResolution,
    FontStoreError, FontStyle, MissingFonts, ResolvedFamily, SelectedFont, Substitution,
};

/// The substitution table (R-10 par. 4.3, ratified with 5 rows, D3):
/// metric-compatible OFL substitutes. It fires only when the family
/// is absent from every source (D4) — on the bench it never fires,
/// every family the corpus requests is installed.
///
/// T28b, errata ratified with the T28 series (23 Nov 2026): the
/// three legacy-name rows are ALIASES of installed families, not OFL
/// substitutes — "Arial MT"/"ArialMT" are the PostScript-era
/// spellings of Arial, "Courier" the GDI map to Courier New. They
/// exist because real documents (DOCK-ADV) steer whole styles
/// through them and LibreOffice resolves them to the real families.
const SUBSTITUTIONS: [(&str, &str); 28] = [
    ("Calibri", "Carlito"),
    ("Cambria", "Caladea"),
    ("Arial", "Liberation Sans"),
    ("Times New Roman", "Liberation Serif"),
    ("Courier New", "Liberation Mono"),
    ("Arial MT", "Arial"),
    ("ArialMT", "Arial"),
    ("Courier", "Courier New"),
    // ADV1 (papers of 26-27 Nov 2026, probes `TMP\adv1\passo0`):
    // the new Office theme fonts are absent from the bench and
    // LibreOffice maps them to installed families - the theme minor
    // (the body) and the REGULAR display usage (the Title style)
    // read as Liberation Serif, the Helvetica of the arXiv stamp as
    // Liberation Sans.
    ("Aptos", "Liberation Serif"),
    ("Aptos Display", "Liberation Serif"),
    ("Helvetica", "Liberation Sans"),
    // G3 font laws (8 Dec 2026, `TMP\g3\diag-render` verbale
    // L2/L3/L8): three measured LibreOffice mappings.
    // L-EMPTYFONT: a run whose ascii family resolves to the EMPTY
    // NAME (`asciiTheme="majorBidi"` over a declared-empty theme cs
    // slot, or a bare `w:ascii=""`) renders from Liberation Serif -
    // measured on the L2-035 golden, where the `w:ascii=""` mutant
    // is identical to the original (the cause is the empty name,
    // not the theme lookup). The empty name is absent from every
    // source by construction, so the row always fires (D4).
    ("", "Liberation Serif"),
    // L-TIMES: the legacy Mac family "Times" is Liberation Serif
    // for LibreOffice (L2-049: 396 runs, the whole golden in
    // LiberationSerif; the "Liberation Serif" mutant is identical
    // to the tenth).
    ("Times", "Liberation Serif"),
    // L-SEGoeUI: the glued spelling of L4-074 reaches the real
    // family - the identity match (trim + lowercase) does not
    // normalize spaces, so "segoeui" never pairs with "segoe ui".
    ("SegoeUI", "Segoe UI"),
    // L-FONTTABLE taglia (a) (G3 M3-FONT, 12 Dec 2026, verbale
    // `TMP\g3\wt-m3font\verbale.md` §3/§4): the flat, measured
    // LibreOffice mappings for the families the park requests and
    // the bench does not install. Each row is a golden-measured
    // mapping (the carriers in the verbale's missing-families
    // table); the rows fire only when the family is absent from
    // every source, exactly like the rows above. The
    // path-dependent Aptos row (theme vs direct+swiss) is
    // deliberately NOT here - it needs the structural fontTable
    // law; `MS Mincho` and `等线` stay out (unmeasured).
    ("Arial Nova", "Liberation Sans"),
    ("Humnst777 Lt BT", "Liberation Sans"),
    ("NTA", "Liberation Sans"),
    ("Frutiger LT Std 57 Cn", "Arial Narrow"),
    ("Frutiger LT Std 45 Light", "Calibri Light"),
    ("MyriadMMLight", "Calibri Light"),
    ("Helvetica Neue 45 Light", "Calibri Light"),
    ("Open Sans Light", "Footlight MT Light"),
    ("Arial Bold", "Liberation Sans"),
    ("Arial,Bold", "Liberation Sans"),
    ("Times New Roman Bold", "Liberation Serif"),
    ("KaTeX_Main", "Liberation Serif"),
    // L-EASTASIA (G3 M3-FONT, L4-144): the Korean localized name
    // falls to LibreOffice's default Asian font on the bench - see
    // [`ASIAN_DEFAULT_FAMILIES`] below for the cascade half of the
    // law; this row is its substitution half. The Chinese localized
    // row carries machines without the localized name record (the
    // bench cascade hits `宋体` directly - L-LOCALNAME).
    ("맑은 고딕", "SimSun"),
    ("宋体", "SimSun"),
];

/// L-EASTASIA (G3 M3-FONT, 12 Dec 2026, verbale
/// `TMP\g3\wt-m3font\verbale.md` §3): the East-Asian localized
/// family names LibreOffice does NOT resolve against the installed
/// faces - measured on the L4-144 golden, where the digit runs
/// requesting `맑은 고딕` render from SimSun (the default Asian font
/// of the bench) while malgun.ttf carries the Korean nameID 1
/// record our localized-name law (L-LOCALNAME) would reach. The
/// names are treated as ABSENT: the cascade never sees them, so
/// the substitution row carries them to the Asian default. The
/// Chinese localized names stay resolvable (L-LOCALNAME measured
/// `宋体`/`微软雅黑` - LibreOffice resolves those); only the measured
/// Korean name is listed.
const ASIAN_DEFAULT_FAMILIES: [&str; 1] = ["맑은 고딕"];

/// Style-qualified substitution rows (ADV1, R-10 par. 4.3 errata):
/// LibreOffice's substitution of the absent Office-theme families
/// is style-aware - the BOLD usage embeds Bodoni MT Black, the
/// regular one Liberation Serif. Measured on BOTH theme fonts
/// (T31u): the display family (the Heading/Title styles of the
/// papers) AND the minor family (the body - the 07725 p2 bold run
/// "in-depth evaluation..." drawn by BodoniMTBlack on the golden
/// master while its regular neighbors read LiberationSerif). The
/// rows fire in `select` only when the requested family is absent
/// from every source AND the requested style matches exactly; the
/// plain family row covers everything else (a declared
/// approximation for style usages outside the measured shapes -
/// G3 L-SUBST measured the Aptos bold+italic row, the empty-name
/// bold-italic stays unmeasured).
const STYLE_SUBSTITUTIONS: [(&str, FontStyle, &str); 5] = [
    (
        "Aptos Display",
        FontStyle {
            bold: true,
            italic: false,
        },
        "Bodoni MT Black",
    ),
    (
        "Aptos",
        FontStyle {
            bold: true,
            italic: false,
        },
        "Bodoni MT Black",
    ),
    // G3 L-SUBST (8 Dec 2026, diag-geom verbale LEGGE 4 row 2): the
    // bold+ITALIC usage of the theme-minor Aptos reads the italic
    // face of Bodoni MT Black - the sonda
    // `TMP\g3\diag-geom\lo_font_probe.txt` A_theme_minor_aptos
    // embeds BodoniMTBlack-Italic, and the carriers (L2-028/
    // L2-046/L2-056) reach the style through the CHAIN (the italic
    // Caption style + a direct `w:b` on the "Supplementary Table
    // N." runs), so the selection the store sees is exactly
    // ("Aptos", bold+italic). On the bench the family carries a
    // Regular and an Italic face (BOD_BLAR/BOD_BLAI, neither
    // bold-flagged): the request lands on the italic face with
    // `approximated` set - the honest shape of the golden's
    // BodoniMTBlack-Italic.
    (
        "Aptos",
        FontStyle {
            bold: true,
            italic: true,
        },
        "Bodoni MT Black",
    ),
    // G3 L-EMPTYFONT (8 Dec 2026, `TMP\g3\diag-render` verbale L2):
    // the empty family name + BOLD reads Bodoni MT Black too - the
    // same style-aware fallback measured for the absent theme
    // families. Measured on the L2-035 golden (the bold title
    // "Supplementary table 1." embeds BodoniMTBlack): the
    // `w:ascii="Liberation Serif"` mutant embeds LiberationSerif-Bold
    // instead, so Bodoni is the empty-name bold fallback, not a
    // Liberation Serif substitution. Bold-italic of the empty name
    // is unmeasured - the plain row covers it (declared
    // approximation).
    (
        "",
        FontStyle {
            bold: true,
            italic: false,
        },
        "Bodoni MT Black",
    ),
    // L-FONTTABLE taglia (a) (G3 M3-FONT): the style-qualified
    // half of the swiss default - the BOLD usage of `Arial Nova`
    // reads Arial Black (the L2-030 golden, the document's only
    // missing family: LiberationSans reg + Arial-Black bold; the
    // parametric probe measured the same split for every swiss
    // voice). The bold side of the other swiss families stays a
    // declared approximation (their carriers mix families - the
    // attribution needs the structural fontTable law).
    (
        "Arial Nova",
        FontStyle {
            bold: true,
            italic: false,
        },
        "Arial Black",
    ),
];

/// The family of the deterministic LastResort fallback (R-10 4.5).
const LAST_RESORT_FAMILY: &str = "Carlito";

/// The index of the cascade sources: built once by [`FontStore::open`],
/// immutable afterwards (I-04 principle 1). The only mutable state is
/// the report, which accumulates the notes of the resolutions and the
/// aggregate rows of the selections performed so far through locks;
/// `load` is the only further I/O.
///
/// `Send + Sync`: the batch engine can share one store across threads.
pub struct FontStore {
    /// In cascade order: configured directories, system, bundle.
    sources: Vec<Source>,
    /// Report notes, appended by `resolve`/`select` (see `report`).
    notes: Mutex<Vec<FontNote>>,
    /// Aggregate report rows, appended and counted by `select` only
    /// (see `report`): `resolve` walks the cascade without
    /// aggregating.
    resolutions: Mutex<Vec<FontResolution>>,
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<FontStore>();
};

impl FontStore {
    /// Indexes the sources reading the name tables (R-10 par. 4.1/4.2).
    /// Files that do not parse are skipped and counted, never an
    /// error; a store with no font at all is [`FontStoreError::NoFontsIndexed`].
    pub fn open(config: &FontStoreConfig) -> Result<Self, FontStoreError> {
        let mut sources = Vec::new();
        let mut notes = Vec::new();

        for (index, dir) in config.extra_dirs.iter().enumerate() {
            let source =
                scan_dir(dir, FontOrigin::Configured(index), &mut notes).map_err(|source| {
                    FontStoreError::Io {
                        path: dir.clone(),
                        source,
                    }
                })?;
            sources.push(source);
        }
        if config.include_system {
            for dir in system_font_dirs() {
                let source = scan_dir(&dir, FontOrigin::System, &mut notes)
                    .map_err(|source| FontStoreError::Io { path: dir, source })?;
                sources.push(source);
            }
        }
        if let Some(bundle) = &config.bundle_dir {
            let source = scan_dir(bundle, FontOrigin::Bundle, &mut notes).map_err(|source| {
                FontStoreError::Io {
                    path: bundle.clone(),
                    source,
                }
            })?;
            sources.push(source);
        }

        if sources.iter().all(|source| source.faces.is_empty()) {
            return Err(FontStoreError::NoFontsIndexed);
        }
        Ok(Self {
            sources,
            notes: Mutex::new(notes),
            resolutions: Mutex::new(Vec::new()),
        })
    }

    /// Resolves a family through the cascade, the substitution table
    /// and the LastResort fallback (R-10 par. 4.1-4.5). Never fails.
    pub fn resolve(&self, family: &str) -> ResolvedFamily {
        let resolved = self.resolve_inner(family);
        match (&resolved.origin, &resolved.substituted) {
            (FontOrigin::LastResort, _) => self.push_note(FontNote::MissingFont {
                family: family.to_string(),
            }),
            (_, Some(substitution)) => self.push_note(FontNote::Substituted {
                original: substitution.original.clone(),
                replacement: substitution.replacement.clone(),
            }),
            _ => {}
        }
        resolved
    }

    /// Whether a family resolves to the LastResort fallback (R-10 par.
    /// 4.5): the no-notes predicate behind [`FontStore::require`]. The
    /// engine's marker path consults it per numbered paragraph
    /// (L-OPENSYMBOL-MARKERFALLBACK, G3 lotto 21) - `resolve` would
    /// pile one `MissingFont` note per paragraph on the same missing
    /// family.
    pub fn resolves_to_last_resort(&self, family: &str) -> bool {
        matches!(self.resolve_inner(family).origin, FontOrigin::LastResort)
    }

    /// The same resolution without recording notes: the predicate
    /// behind `require`.
    fn resolve_inner(&self, family: &str) -> ResolvedFamily {
        let requested = fold(family);
        // L-EASTASIA (G3 M3-FONT): the measured East-Asian localized
        // names never reach the cascade - LibreOffice treats them as
        // absent and falls to its default Asian font, so the
        // substitution row (not the installed face behind the
        // localized record) carries them.
        let cascaded = !ASIAN_DEFAULT_FAMILIES
            .iter()
            .any(|ignored| fold(ignored) == requested);
        // 1. The cascade: first source containing the family wins it
        //    entirely (R-10 par. 4.1, no cross-source merging).
        if cascaded {
            for source in &self.sources {
                if let Some(entry) = source.lookup(family) {
                    return resolved_family(family, entry, source, None);
                }
            }
        }

        // 2. The substitution table (R-10 par. 4.3): only when the
        //    family is absent everywhere; the substitute is looked up
        //    in the same cascade.
        for (original, substitute) in SUBSTITUTIONS {
            if fold(original) != requested {
                continue;
            }
            for source in &self.sources {
                if let Some(entry) = source.lookup(substitute) {
                    let substitution = Substitution {
                        original: family.to_string(),
                        replacement: entry.canonical.clone(),
                    };
                    return resolved_family(family, entry, source, Some(substitution));
                }
            }
        }

        // 3. LastResort (R-10 par. 4.5).
        self.last_resort(family)
    }

    /// The deterministic fallback: the Regular face of Carlito when
    /// indexed, else the first face in scan order.
    fn last_resort(&self, requested: &str) -> ResolvedFamily {
        for source in &self.sources {
            if let Some(entry) = source.lookup(LAST_RESORT_FAMILY) {
                // T28a: primary faces first (the entry helper applies
                // the errata precedence); the fallback Regular face
                // comes from the eligible list, never a shadowed alias.
                let faces = entry.faces(source);
                let face = faces
                    .iter()
                    .find(|face| !face.style.bold && !face.style.italic)
                    .unwrap_or(&faces[0])
                    .clone();
                return ResolvedFamily {
                    requested: requested.to_string(),
                    family: entry.canonical.clone(),
                    origin: FontOrigin::LastResort,
                    substituted: None,
                    faces: vec![face],
                };
            }
        }
        for source in &self.sources {
            if let Some(face) = source.faces.first() {
                return ResolvedFamily {
                    requested: requested.to_string(),
                    family: face.family.clone(),
                    origin: FontOrigin::LastResort,
                    substituted: None,
                    faces: vec![face_info(face)],
                };
            }
        }
        // `open` rejects stores with no face at all.
        unreachable!("a store always has at least one indexed face")
    }

    /// Selects the face of a family for a style request (R-10 par.
    /// 4.4): exact bold/italic match, else the nearest real face with
    /// `approximated` set and a note. No synthetic styles in the MVP.
    pub fn select(&self, family: &str, style: FontStyle) -> SelectedFont {
        let mut resolved = self.resolve_inner(family);
        // ADV1: the style-qualified rows take precedence over the
        // plain family substitution when the requested family is
        // absent from every source (a plain-table or LastResort
        // resolution) and the style matches - LibreOffice's mapping
        // of the display family is style-aware. The row carries its
        // own substitution record and note (the plain note of the
        // overridden row never fires).
        if matches!(resolved.origin, FontOrigin::LastResort) || resolved.substituted.is_some() {
            let requested = fold(family);
            for (original, row_style, substitute) in STYLE_SUBSTITUTIONS {
                if fold(original) != requested || row_style != style {
                    continue;
                }
                let sub_resolved = self.resolve_inner(substitute);
                if matches!(sub_resolved.origin, FontOrigin::LastResort) {
                    continue;
                }
                resolved = ResolvedFamily {
                    requested: family.to_string(),
                    family: sub_resolved.family.clone(),
                    origin: sub_resolved.origin,
                    faces: sub_resolved.faces,
                    substituted: Some(Substitution {
                        original: family.to_string(),
                        replacement: sub_resolved.family.clone(),
                    }),
                };
                break;
            }
        }
        // The notes of the final resolution (the `resolve`
        // semantics, replayed on the possibly overridden family).
        match (&resolved.origin, &resolved.substituted) {
            (FontOrigin::LastResort, _) => {
                self.push_note(FontNote::MissingFont {
                    family: family.to_string(),
                });
            }
            (_, Some(substitution)) => {
                self.push_note(FontNote::Substituted {
                    original: substitution.original.clone(),
                    replacement: substitution.replacement.clone(),
                });
            }
            _ => {}
        }
        let face = nearest_face(&resolved.faces, style);
        let approximated = face.style != style;
        if approximated {
            self.push_note(FontNote::FaceApproximated {
                family: resolved.family.clone(),
                requested: style,
                used: face.style,
            });
        }
        let selected = SelectedFont {
            requested: resolved.requested,
            family: resolved.family,
            origin: resolved.origin,
            substituted: resolved.substituted,
            subfamily: face.subfamily.clone(),
            postscript_name: face.postscript_name.clone(),
            style: face.style,
            approximated,
            metrics: face.metrics,
            path: face.path.clone(),
            face_index: face.face_index,
        };
        self.record_resolution(family, style, &selected);
        selected
    }

    /// The strict API (CLI, bench, T09 guarantee): fails if and only
    /// if at least one family falls back to LastResort, listing every
    /// missing family in request order, deduplicated per family.
    pub fn require(
        &self,
        families: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<(), MissingFonts> {
        let mut missing = Vec::new();
        let mut seen = Vec::new();
        for family in families {
            let name = family.as_ref();
            if !matches!(self.resolve_inner(name).origin, FontOrigin::LastResort) {
                continue;
            }
            let key = fold(name);
            if !seen.contains(&key) {
                seen.push(key);
                // The first requested spelling.
                missing.push(name.to_string());
            }
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(MissingFonts { families: missing })
        }
    }

    /// The aggregate of the resolutions performed so far: the typed
    /// notes (indexing time included) and one row per (folded family,
    /// style) selection with counts (R-10 par. 4.7). A snapshot, not
    /// a reference: the state accumulates through locks (errata
    /// ratified 10 Nov 2026).
    pub fn report(&self) -> FontReport {
        FontReport {
            notes: self
                .notes
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
            resolutions: self
                .resolutions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
        }
    }

    /// Loads the bytes of a face: the only I/O after `open`, stateless
    /// (Q2) — calling twice reads twice. For the shaper (T10) and the
    /// embedder (T12).
    pub fn load(&self, selected: &SelectedFont) -> Result<FontFace, FontError> {
        let bytes = fs::read(&selected.path).map_err(|source| FontError::Io {
            path: selected.path.clone(),
            source,
        })?;
        if ttf_parser::Face::parse(&bytes, selected.face_index).is_err() {
            return Err(FontError::InvalidFont {
                path: selected.path.clone(),
            });
        }
        Ok(FontFace {
            bytes: bytes.into(),
            face_index: selected.face_index,
        })
    }

    fn push_note(&self, note: FontNote) {
        self.notes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(note);
    }

    /// Folds one selection into the aggregate report (R-10 par. 4.7):
    /// the row of the (folded family, style) request increments its
    /// count, a new request appends its row in first-request order.
    /// Only `select` aggregates; the sum of the counts equals the
    /// number of `select` calls performed (I-04).
    fn record_resolution(
        &self,
        requested: &str,
        requested_style: FontStyle,
        selected: &SelectedFont,
    ) {
        let mut resolutions = self
            .resolutions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let key = fold(requested);
        if let Some(row) = resolutions
            .iter_mut()
            .find(|row| fold(&row.requested) == key && row.requested_style == requested_style)
        {
            row.count += 1;
        } else {
            resolutions.push(FontResolution {
                requested: requested.to_string(),
                family: selected.family.clone(),
                requested_style,
                origin: selected.origin.clone(),
                substituted: selected.substituted.clone(),
                subfamily: selected.subfamily.clone(),
                style: selected.style,
                approximated: selected.approximated,
                count: 1,
            });
        }
    }
}

fn resolved_family(
    requested: &str,
    entry: &FamilyEntry,
    source: &Source,
    substituted: Option<Substitution>,
) -> ResolvedFamily {
    ResolvedFamily {
        requested: requested.to_string(),
        family: entry.canonical.clone(),
        origin: source.origin.clone(),
        substituted,
        faces: entry.faces(source),
    }
}

fn face_info(face: &crate::index::IndexedFace) -> FaceInfo {
    FaceInfo {
        subfamily: face.subfamily.clone(),
        postscript_name: face.postscript_name.clone(),
        style: face.style,
        metrics: face.metrics,
        path: face.path.clone(),
        face_index: face.face_index,
    }
}

/// The face with the smallest style distance from the request —
/// exact match wins, ties break on scan order (deterministic).
fn nearest_face(faces: &[FaceInfo], style: FontStyle) -> &FaceInfo {
    let (index, _) = faces
        .iter()
        .enumerate()
        .min_by_key(|(index, face)| (style_distance(face.style, style), *index))
        .expect("a resolved family always carries at least one face");
    &faces[index]
}

fn style_distance(face: FontStyle, requested: FontStyle) -> u8 {
    (face.bold != requested.bold) as u8 + (face.italic != requested.italic) as u8
}
