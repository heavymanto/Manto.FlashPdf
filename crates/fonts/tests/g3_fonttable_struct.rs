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

//! G3 L-FONTTABLE taglia (b) STRUTTURALE (12 Dec 2026, verbale
//! `TMP\g3\wt-fonttable\verbale.md` §2/§3): the decision rule of a
//! family requested and missing from every source, measured
//! black-box on LibreOffice - the comma form resolves the installed
//! base, the metric table maps full names and BASE + style-token
//! decompositions, the fontTable class (`w:family`/`w:pitch`, the
//! auto/no-entry voice inheriting the first literal of the style
//! chain) maps swiss/script/serif defaults with name tokens
//! modulating the family and the BOLD usage switching family on the
//! swiss and serif classes. The theme path bypasses everything to
//! the serif default (ADV1-B re-discovered, not abrogated: the
//! Aptos flat rows become theme-only).
//!
//! RED stage: compile-time + runtime - the store knows none of the
//! structural law today (every missing family takes a flat row or
//! LastResort), so the context API does not exist and the laws fail
//! for the intended reasons.

use fonts::{
    DocumentFontContext, FontClass, FontOrigin, FontPitchKind, FontStore, FontStoreConfig,
    FontStyle, Substitution, set_document_context,
};
use support::{FontSpec, TempDir, ttf};

mod support;

fn open_store(dir: &TempDir) -> FontStore {
    FontStore::open(&FontStoreConfig {
        extra_dirs: vec![dir.path().to_path_buf()],
        bundle_dir: None,
        include_system: false,
    })
    .expect("the hermetic store opens")
}

/// The bench-shaped fixture park: a first-sorting decoy (a RED
/// LastResort cannot hide behind it) plus every family the class
/// map, the metric table and the flat rows address.
fn bench_park(tag: &str) -> TempDir {
    let dir = TempDir::new(tag);
    dir.write("a-decoy.ttf", &ttf(&FontSpec::new("Aaa Decoy", "Regular")));
    let mut n = 1;
    let mut face = |dir: &TempDir, family: &str, subfamily: &str| {
        let name = format!(
            "b-{:03}-{}.ttf",
            {
                n += 1;
                n
            },
            family.to_lowercase().replace(' ', "-")
        );
        dir.write(&name, &ttf(&FontSpec::new(family, subfamily)));
    };
    for subfamily in ["Regular", "Bold", "Italic", "Bold Italic"] {
        face(&dir, "Arial", subfamily);
        face(&dir, "Times New Roman", subfamily);
    }
    for (family, subfamilies) in [
        ("Liberation Sans", ["Regular", "Bold", "Italic"].as_slice()),
        ("Liberation Serif", ["Regular", "Bold", "Italic"].as_slice()),
        ("Consolas", ["Regular", "Bold"].as_slice()),
        ("Segoe Script", ["Regular", "Bold"].as_slice()),
        ("Arial Narrow", ["Regular", "Bold"].as_slice()),
        ("DejaVu Serif Condensed", ["Regular", "Bold"].as_slice()),
        ("Caladea", ["Regular", "Bold"].as_slice()),
        ("Carlito", ["Regular", "Bold"].as_slice()),
        ("Lucida Sans", ["Regular", "Bold"].as_slice()),
    ] {
        for subfamily in subfamilies {
            face(&dir, family, subfamily);
        }
    }
    for family in [
        "Arial Black",
        "Bodoni MT Black",
        "Calibri Light",
        "Footlight MT Light",
        "Segoe UI Black",
        "Palace Script MT",
        "Arial Unicode MS",
    ] {
        face(&dir, family, "Regular");
    }
    dir
}

/// A context carrying voices for the named families.
fn context_with_voices(
    voices: Vec<(&str, Option<FontClass>, Option<FontPitchKind>)>,
) -> DocumentFontContext {
    DocumentFontContext::new(
        voices
            .into_iter()
            .map(|(family, class, pitch)| (family.to_string(), class, pitch))
            .collect(),
        Vec::new(),
        Vec::new(),
    )
}

fn selected_family(store: &FontStore, family: &str, style: FontStyle) -> String {
    store.select(family, style).family
}

fn substitution_of(store: &FontStore, family: &str, style: FontStyle) -> Substitution {
    let selected = store.select(family, style);
    selected
        .substituted
        .expect("the structural law records its substitution")
}

// --- 1. The comma form: "X,Style" resolves the installed base ---

/// §2.6: "Arial,Bold" renders the REAL Arial (M2, the L4-112
/// golden: only ArialMT/Arial-BoldMT) - the taglia (a) flat row was
/// a demonstrated mis-measure, removed by this law. The style is
/// the run's: a regular run reads ArialMT, a bold one Arial-BoldMT.
#[test]
fn comma_form_resolves_the_real_installed_base() {
    let dir = bench_park("ft-comma");
    let store = open_store(&dir);

    let regular = store.select("Arial,Bold", FontStyle::default());
    assert_eq!(
        regular.family, "Arial",
        "the comma form reads the installed base family"
    );
    assert_eq!(
        regular.subfamily, "Regular",
        "the style part does not force a face"
    );
    let bold = store.select(
        "Arial,Bold",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(
        bold.subfamily, "Bold",
        "the bold RUN reads the base family's bold face"
    );
    let Substitution {
        original,
        replacement,
    } = substitution_of(&store, "Arial,Bold", FontStyle::default());
    assert_eq!(original, "Arial,Bold");
    assert_eq!(replacement, "Arial");
}

/// §2.6 fall-through: a comma form whose base is NOT installed does
/// not invent a font - without a voice it is the ordinary missing
/// family (LastResort), with a voice it takes the class (the
/// comma-suffixed name scans like any other on the token law - the
/// census simulation semantics; the comma base with a missing
/// voice is an unmeasured lacuna).
#[test]
fn comma_form_with_missing_base_falls_through() {
    let dir = bench_park("ft-comma-miss");
    let store = open_store(&dir);
    assert!(
        matches!(store.resolve("Zzz,Bold").origin, FontOrigin::LastResort),
        "a missing comma base without context stays LastResort"
    );
    let _guard = set_document_context(context_with_voices(vec![(
        "Zzz,Bold",
        Some(FontClass::Roman),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Zzz,Bold", FontStyle::default()),
        "Bodoni MT Black",
        "the voiced comma form falls to the class, its Bold suffix reading as a name token"
    );
}

// --- 2. The metric table: full names and BASE + style tokens ---

/// §2.5 metric-plain: a full name in the table maps even when the
/// base is a different real family ("MS Mincho" → Arial Unicode MS,
/// the L4-115 golden).
#[test]
fn metric_plain_full_name() {
    let dir = bench_park("ft-metric-plain");
    let store = open_store(&dir);
    assert_eq!(
        selected_family(&store, "MS Mincho", FontStyle::default()),
        "Arial Unicode MS"
    );
    let Substitution {
        original,
        replacement,
    } = substitution_of(&store, "MS Mincho", FontStyle::default());
    assert_eq!(original, "MS Mincho");
    assert_eq!(replacement, "Arial Unicode MS");
}

/// §2.5 metric-base: the longest word prefix in the table plus ONLY
/// style tokens. Errata (L-NEARNAME, R-10, probe 575): the tokens never
/// force a face - the runs of the L4-114 and L4-136 goldens that taught
/// the opposite were bold and italic by their own properties.
#[test]
fn metric_base_with_style_tokens_keeps_the_style_of_the_run() {
    let dir = bench_park("ft-metric-base");
    let store = open_store(&dir);
    let cambria = store.select("Cambria-Bold", FontStyle::default());
    assert_eq!(cambria.family, "Caladea");
    assert_eq!(
        cambria.subfamily, "Regular",
        "the name token Bold forces nothing"
    );
    let tnr = store.select("Times New Roman Italic", FontStyle::default());
    assert_eq!(tnr.family, "Liberation Serif");
    assert_eq!(
        tnr.subfamily, "Regular",
        "the name token Italic forces nothing"
    );
    let bold = FontStyle {
        bold: true,
        italic: false,
    };
    assert_eq!(store.select("Cambria-Bold", bold).subfamily, "Bold");
}

/// §2.5: an unknown token breaks the metric path - "Arial Zzzz"
/// with a roman voice reads the CLASS (LiberationSerif), not
/// metric-Arial (the l2030-roman mutation pin).
#[test]
fn metric_requires_only_style_tokens() {
    let dir = bench_park("ft-metric-token");
    let store = open_store(&dir);
    let _guard = set_document_context(context_with_voices(vec![(
        "Arial Zzzz",
        Some(FontClass::Roman),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Arial Zzzz", FontStyle::default()),
        "Liberation Serif",
        "an unknown token breaks the metric decomposition"
    );
}

/// §3: metrica batte classe - "Verdana Bold" with a roman voice
/// reads Lucida Sans (the metric family) with the bold face, not
/// the class default.
#[test]
fn metric_beats_the_class() {
    let dir = bench_park("ft-metric-vs-class");
    let store = open_store(&dir);
    let _guard = set_document_context(context_with_voices(vec![(
        "Verdana Bold",
        Some(FontClass::Roman),
        None,
    )]));
    let selected = store.select("Verdana Bold", FontStyle::default());
    assert_eq!(selected.family, "Lucida Sans");
    assert_eq!(selected.subfamily, "Regular");
}

// --- 3. The class law: voice, pitch, chain ---

/// §2.1: family=swiss → LiberationSans; the BOLD usage switches
/// family to Arial Black (M1); italic reads the italic FACE.
#[test]
fn class_swiss_maps_to_liberation_sans() {
    let dir = bench_park("ft-swiss");
    let store = open_store(&dir);
    let _guard = set_document_context(context_with_voices(vec![(
        "Zzz Sans",
        Some(FontClass::Swiss),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Zzz Sans", FontStyle::default()),
        "Liberation Sans"
    );
    assert_eq!(
        selected_family(
            &store,
            "Zzz Sans",
            FontStyle {
                bold: true,
                italic: false
            }
        ),
        "Arial Black",
        "the swiss BOLD usage reads Arial Black (M1)"
    );
    let italic = store.select(
        "Zzz Sans",
        FontStyle {
            bold: false,
            italic: true,
        },
    );
    assert_eq!(italic.family, "Liberation Sans");
    assert_eq!(italic.subfamily, "Italic");
}

/// §2.1: swiss + pitch=fixed attitudina the mono (Consolas); its
/// bold reads the family's own bold FACE (Consolas-Bold).
#[test]
fn class_swiss_fixed_pitch_maps_to_consolas() {
    let dir = bench_park("ft-swiss-fixed");
    let store = open_store(&dir);
    let _guard = set_document_context(DocumentFontContext::new(
        vec![(
            "Zzz Mono".to_string(),
            Some(FontClass::Swiss),
            Some(FontPitchKind::Fixed),
        )],
        Vec::new(),
        Vec::new(),
    ));
    assert_eq!(
        selected_family(&store, "Zzz Mono", FontStyle::default()),
        "Consolas"
    );
    let bold = store.select(
        "Zzz Mono",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Consolas");
    assert_eq!(bold.subfamily, "Bold");
}

/// §2.1: family=script → PalaceScriptMT; bold → SegoeScript-Bold
/// (the family's own bold face on this bench).
#[test]
fn class_script_maps_to_palace_script() {
    let dir = bench_park("ft-script");
    let store = open_store(&dir);
    let _guard = set_document_context(context_with_voices(vec![(
        "Zzz Script",
        Some(FontClass::Script),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Zzz Script", FontStyle::default()),
        "Palace Script MT"
    );
    let bold = store.select(
        "Zzz Script",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Segoe Script");
    assert_eq!(bold.subfamily, "Bold");
}

/// L-SCRIPTNAME (R-10, `sonda676.py`): the name decides, whatever the voice;
/// the script voice of any other name counts like no voice.
#[test]
fn the_name_and_not_the_voice_makes_a_script() {
    let dir = bench_park("ft-script-name");
    let store = open_store(&dir);
    let both = FontStyle {
        bold: true,
        italic: true,
    };
    for class in [FontClass::Swiss, FontClass::Roman, FontClass::Script] {
        let voices = vec![("Scriptina Abc", Some(class), None)];
        let _guard = set_document_context(context_with_voices(voices));
        let family = |style| selected_family(&store, "Scriptina Abc", style);
        assert_eq!(family(FontStyle::default()), "Palace Script MT");
        assert_eq!(family(both), "Palace Script MT");
    }
    let voices = vec![("Zzz Plain", Some(FontClass::Script), None)];
    let _guard = set_document_context(context_with_voices(voices));
    assert_eq!(
        selected_family(&store, "Zzz Plain", FontStyle::default()),
        "Liberation Serif"
    );
}

/// §2.1: roman, modern and decorative (and the no-class fallthrough)
/// read LiberationSerif; the BOLD usage switches family to Bodoni
/// MT Black (M1).
#[test]
fn class_roman_modern_decorative_map_to_liberation_serif() {
    let dir = bench_park("ft-serif-classes");
    let store = open_store(&dir);
    for class in [FontClass::Roman, FontClass::Modern, FontClass::Decorative] {
        let _guard =
            set_document_context(context_with_voices(vec![("Zzz Serif", Some(class), None)]));
        assert_eq!(
            selected_family(&store, "Zzz Serif", FontStyle::default()),
            "Liberation Serif",
            "the {class:?} class reads the serif default"
        );
        assert_eq!(
            selected_family(
                &store,
                "Zzz Serif",
                FontStyle {
                    bold: true,
                    italic: false
                }
            ),
            "Bodoni MT Black",
            "the serif-class BOLD usage reads Bodoni MT Black (M1)"
        );
    }
    // No voice at all in the context: the no-class fallthrough is
    // the serif default too (§3 step 4).
    let _guard = set_document_context(DocumentFontContext::new(Vec::new(), Vec::new(), Vec::new()));
    assert_eq!(
        selected_family(&store, "Zzz Serif", FontStyle::default()),
        "Liberation Serif"
    );
}

/// §2.3: an AUTO or absent voice inherits the class from the chain
/// literal - the L4-091 law (NTA auto, Normal = Lucida Sans swiss →
/// LiberationSans). `None` in the context voice models both (the
/// engine maps the model's `Auto` to `None`: the law treats them
/// identically).
#[test]
fn class_auto_inherits_the_chain_voice() {
    let dir = bench_park("ft-chain");
    let store = open_store(&dir);
    let _guard = set_document_context(DocumentFontContext::new(
        // The chain literal carries its own voice in the fontTable
        // (the engine's context holds every declaration).
        vec![
            ("Zzz Nta".to_string(), None, None),
            ("Lucida Sans".to_string(), Some(FontClass::Swiss), None),
        ],
        Vec::new(),
        vec![("Zzz Nta".to_string(), Some("Lucida Sans".to_string()))],
    ));
    assert_eq!(
        selected_family(&store, "Zzz Nta", FontStyle::default()),
        "Liberation Sans",
        "the auto voice inherits the chain literal's class (L4-091)"
    );
}

/// §2.3 P3: a chain whose only declarations are theme references
/// does NOT inherit - no class, the serif default.
#[test]
fn chain_theme_reference_does_not_inherit() {
    let dir = bench_park("ft-chain-theme");
    let store = open_store(&dir);
    // The chain entry exists but resolves to nothing literal.
    let _guard = set_document_context(DocumentFontContext::new(
        Vec::new(),
        Vec::new(),
        vec![("Zzz Auto".to_string(), None)],
    ));
    assert_eq!(
        selected_family(&store, "Zzz Auto", FontStyle::default()),
        "Liberation Serif",
        "a theme-only chain inherits nothing (P3)"
    );
}

/// §2.3 P6: the docDefaults LITERAL feeds the chain (Arial swiss →
/// LiberationSans).
#[test]
fn doc_defaults_literal_feeds_the_chain() {
    let dir = bench_park("ft-chain-defaults");
    let store = open_store(&dir);
    let _guard = set_document_context(DocumentFontContext::new(
        vec![("Arial".to_string(), Some(FontClass::Swiss), None)],
        Vec::new(),
        vec![("Zzz Auto".to_string(), Some("Arial".to_string()))],
    ));
    assert_eq!(
        selected_family(&store, "Zzz Auto", FontStyle::default()),
        "Liberation Sans"
    );
}

// --- 4. The theme bypass and the Aptos conditions ---

/// §2.2: a family reached through the THEME reads the serif default
/// whatever its voice says (the ft_theme probe: minorHAnsi over a
/// missing theme font + swiss voice → LiberationSerif/BodoniMTBlack).
#[test]
fn theme_bypass_reads_the_serif_default() {
    let dir = bench_park("ft-theme-bypass");
    let store = open_store(&dir);
    let _guard = set_document_context(DocumentFontContext::new(
        vec![("Zzz Theme".to_string(), Some(FontClass::Swiss), None)],
        vec!["Zzz Theme".to_string()],
        Vec::new(),
    ));
    assert_eq!(
        selected_family(&store, "Zzz Theme", FontStyle::default()),
        "Liberation Serif"
    );
    assert_eq!(
        selected_family(
            &store,
            "Zzz Theme",
            FontStyle {
                bold: true,
                italic: false
            }
        ),
        "Bodoni MT Black"
    );
}

/// §5, condizione 2 del verdetto: Aptos DIRETTO + swiss →
/// LiberationSans (L5-189/L5-201 golden) - the theme-only flat rows
/// stay off, the class law speaks.
#[test]
fn aptos_direct_reads_the_class_with_context() {
    let dir = bench_park("ft-aptos-direct");
    let store = open_store(&dir);
    let _guard = set_document_context(context_with_voices(vec![(
        "Aptos",
        Some(FontClass::Swiss),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Aptos", FontStyle::default()),
        "Liberation Sans",
        "the direct Aptos request reads the swiss class (L5-189/L5-201)"
    );
    assert_eq!(
        selected_family(
            &store,
            "Aptos",
            FontStyle {
                bold: true,
                italic: false
            }
        ),
        "Arial Black"
    );
}

/// §5: Aptos via TEMA keeps the ADV1-B rows with the context
/// present (the papers' byte gate).
#[test]
fn aptos_theme_keeps_the_adv1_rows_with_context() {
    let dir = bench_park("ft-aptos-theme");
    let store = open_store(&dir);
    let _guard = set_document_context(DocumentFontContext::new(
        vec![("Aptos".to_string(), Some(FontClass::Swiss), None)],
        vec!["Aptos".to_string()],
        Vec::new(),
    ));
    assert_eq!(
        selected_family(&store, "Aptos", FontStyle::default()),
        "Liberation Serif"
    );
    assert_eq!(
        selected_family(
            &store,
            "Aptos",
            FontStyle {
                bold: true,
                italic: false
            }
        ),
        "Bodoni MT Black"
    );
}

/// Compatibility pin (ADV1-B, g3_m3font): WITHOUT a document
/// context the Aptos rows behave exactly as before - the direct
/// store consumers and the existing suites stay green.
#[test]
fn without_context_the_aptos_rows_stay_flat() {
    let dir = bench_park("ft-aptos-noctx");
    let store = open_store(&dir);
    assert_eq!(
        selected_family(&store, "Aptos", FontStyle::default()),
        "Liberation Serif"
    );
    assert_eq!(
        selected_family(
            &store,
            "Aptos",
            FontStyle {
                bold: true,
                italic: false
            }
        ),
        "Bodoni MT Black"
    );
}

// --- 5. Precedence and the tokens ---

/// §3 step 2: the flat rows win over the structural law - "Arial
/// Nova" keeps its (a) row even with a contradicting voice.
#[test]
fn flat_rows_still_win_over_the_structural_law() {
    let dir = bench_park("ft-flat-first");
    let store = open_store(&dir);
    let _guard = set_document_context(context_with_voices(vec![(
        "Arial Nova",
        Some(FontClass::Roman),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Arial Nova", FontStyle::default()),
        "Liberation Sans",
        "the (a) flat row keeps the precedence"
    );
}

/// §2.4: the name tokens modulate the class family - glued and
/// separated, on both class sides.
#[test]
fn name_tokens_modulate_the_class_family() {
    let dir = bench_park("ft-tokens");
    let store = open_store(&dir);
    let swiss = context_with_voices(vec![("ZzGluedLight", Some(FontClass::Swiss), None)]);
    let _guard = set_document_context(swiss);
    assert_eq!(
        selected_family(&store, "ZzGluedLight", FontStyle::default()),
        "Calibri Light",
        "the glued Light token on swiss reads Calibri Light (M5)"
    );
    drop(_guard);

    let _guard = set_document_context(context_with_voices(vec![(
        "Zz Serif Light",
        Some(FontClass::Roman),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Zz Serif Light", FontStyle::default()),
        "Footlight MT Light",
        "the Light token on the serif class reads Footlight MT Light"
    );
    drop(_guard);

    let _guard = set_document_context(context_with_voices(vec![(
        "Zz Sans Cn",
        Some(FontClass::Swiss),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Zz Sans Cn", FontStyle::default()),
        "Arial Narrow",
        "the Cn token on swiss reads Arial Narrow"
    );
    drop(_guard);

    let _guard = set_document_context(context_with_voices(vec![(
        "Zz Sans SemiBold",
        Some(FontClass::Swiss),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Zz Sans SemiBold", FontStyle::default()),
        "Arial Black",
        "the glued SemiBold token reads the bold family"
    );
    drop(_guard);

    let _guard = set_document_context(context_with_voices(vec![(
        "Zz Serif Narrow",
        Some(FontClass::Roman),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Zz Serif Narrow", FontStyle::default()),
        "DejaVu Serif Condensed",
        "the Narrow token on the serif class reads DejaVu Serif Condensed"
    );
}

/// §2.4: inert tokens (Regular, MT, Std, Nova, BT, Lt, digits) do
/// not break the class - and "Lt" is NOT "Light" (Humnst777 Lt BT
/// stays plain swiss).
#[test]
fn inert_tokens_keep_the_class() {
    let dir = bench_park("ft-inert-tokens");
    let store = open_store(&dir);
    let _guard = set_document_context(context_with_voices(vec![(
        "Zz Std BT Nova 2",
        Some(FontClass::Swiss),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Zz Std BT Nova 2", FontStyle::default()),
        "Liberation Sans"
    );
}

/// R-10 D5 pin: an unvoiced missing family without a context stays
/// the deterministic LastResort (Carlito Regular).
#[test]
fn last_resort_stays_for_the_unvoiced_without_context() {
    let dir = bench_park("ft-lastresort");
    let store = open_store(&dir);
    let selected = store.select("Zzz Nothing", FontStyle::default());
    assert!(matches!(selected.origin, FontOrigin::LastResort));
    assert_eq!(selected.family, "Carlito");
    assert_eq!(selected.subfamily, "Regular");
}

/// The context guard restores the thread state on drop - a second
/// document through the same store sees no stale context.
#[test]
fn context_guard_restores_the_previous_state() {
    let dir = bench_park("ft-guard");
    let store = open_store(&dir);
    {
        let _guard = set_document_context(DocumentFontContext::new(
            Vec::new(),
            vec!["Zzz Gone".to_string()],
            Vec::new(),
        ));
        assert_eq!(
            selected_family(&store, "Zzz Gone", FontStyle::default()),
            "Liberation Serif",
            "the theme bypass applies while the guard lives"
        );
    }
    assert!(
        matches!(store.resolve("Zzz Gone").origin, FontOrigin::LastResort),
        "after the guard drops there is no context"
    );
}

/// L-FIX-108-C: a swiss voice whose family is a FLAT substitution row
/// (Humnst777 Lt BT -> Liberation Sans) keeps its class, so the BOLD
/// usage still reads Arial Black (M1). The flat row used to drop the
/// class and the bold switch never fired (L4-108 p3 headers).
#[test]
fn flat_row_swiss_voice_keeps_the_bold_class() {
    let dir = bench_park("ft-flat-row-bold");
    let store = open_store(&dir);
    let _guard = set_document_context(context_with_voices(vec![(
        "Humnst777 Lt BT",
        Some(FontClass::Swiss),
        None,
    )]));
    assert_eq!(
        selected_family(&store, "Humnst777 Lt BT", FontStyle::default()),
        "Liberation Sans"
    );
    assert_eq!(
        selected_family(
            &store,
            "Humnst777 Lt BT",
            FontStyle {
                bold: true,
                italic: false
            }
        ),
        "Arial Black",
        "the swiss BOLD usage of a flat-row family reads Arial Black (M1)"
    );
}

/// L-FONTWEIGHT (R-10, `sonda593.py`): the bold usage outweighs a light
/// name, whose words are more than `Light`, and a heavy name is a bold one.
#[test]
fn the_weight_of_a_missing_name_yields_to_bold() {
    let dir = bench_park("ft-weight");
    dir.write(
        "c-segoe-italic.ttf",
        &ttf(&FontSpec::new("Segoe UI Black", "Italic")),
    );
    let store = open_store(&dir);
    let (plain, bold) = (
        FontStyle::default(),
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    for (class, name, regular, heavy) in [
        (
            FontClass::Swiss,
            "Zz Sans Light",
            "Calibri Light",
            "Arial Black",
        ),
        (
            FontClass::Swiss,
            "Zz Sans ExtraLight",
            "Calibri Light",
            "Arial Black",
        ),
        (
            FontClass::Swiss,
            "Zz Sans Semilight",
            "Calibri Light",
            "Arial Black",
        ),
        (
            FontClass::Swiss,
            "Zz Sans Heavy",
            "Arial Black",
            "Arial Black",
        ),
        (
            FontClass::Roman,
            "Zz Serif Light",
            "Footlight MT Light",
            "Bodoni MT Black",
        ),
        (
            FontClass::Roman,
            "Zz Serif UltraLight",
            "Footlight MT Light",
            "Bodoni MT Black",
        ),
        (
            FontClass::Roman,
            "Zz Serif Heavy",
            "Bodoni MT Black",
            "Bodoni MT Black",
        ),
    ] {
        let voices = context_with_voices(vec![(name, Some(class), None)]);
        let _guard = set_document_context(voices);
        assert_eq!(selected_family(&store, name, plain), regular, "{name}");
        assert_eq!(selected_family(&store, name, bold), heavy, "{name} bold");
    }
    // The heavy sans has an italic of its own.
    let slanted = |bold| FontStyle { bold, italic: true };
    for (name, bold) in [
        ("Zz Sans", true),
        ("Zz Sans Light", true),
        ("Zz Sans Black", false),
    ] {
        let voices = context_with_voices(vec![(name, Some(FontClass::Swiss), None)]);
        let _guard = set_document_context(voices);
        let family = selected_family(&store, name, slanted(bold));
        assert_eq!(family, "Segoe UI Black", "{name}");
    }
}

/// L-FONTWEIGHT, errata (R-10, `sonda664.py`): Helvetica, Times and Courier
/// keep the bold of their own substitute whatever the font table says; a
/// family LibreOffice does not know still turns heavy.
#[test]
fn the_metric_names_keep_their_bold_under_a_swiss_voice() {
    let dir = bench_park("metric-bold");
    let store = open_store(&dir);
    let voices = ["Helvetica", "Times", "Zzz Sans"];
    let voices = voices.map(|name| (name, Some(FontClass::Swiss), None));
    let _guard = set_document_context(context_with_voices(voices.to_vec()));
    let bold = FontStyle {
        bold: true,
        italic: false,
    };
    for (family, substitute) in [
        ("Helvetica", "Liberation Sans"),
        ("Times", "Liberation Serif"),
    ] {
        let selected = store.select(family, bold);
        assert_eq!(selected.family, substitute, "{family}");
        assert_eq!(selected.subfamily, "Bold", "{family}");
    }
    assert_eq!(selected_family(&store, "Zzz Sans", bold), "Arial Black");
}
