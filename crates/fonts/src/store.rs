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

use std::collections::HashMap;
use std::fs;
use std::sync::Mutex;

use crate::config::FontStoreConfig;
use crate::context;
use crate::index::{FamilyEntry, Source, fold, scan_dir, system_font_dirs};
use crate::types::{
    ClassResolution, FaceInfo, FontError, FontFace, FontNote, FontOrigin, FontReport,
    FontResolution, FontStoreError, FontStyle, MissingFonts, ResolvedFamily, SelectedFont,
    Substitution,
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
const SUBSTITUTIONS: [(&str, &str); 31] = [
    ("Calibri", "Carlito"),
    ("Cambria", "Caladea"),
    ("Arial", "Liberation Sans"),
    ("Times New Roman", "Liberation Serif"),
    ("Courier New", "Liberation Mono"),
    ("Arial MT", "Arial"),
    ("ArialMT", "Arial"),
    ("Courier", "Courier New"),
    // ADV1 (the papers of 26-27 Nov 2026): the arXiv stamp's
    // Helvetica - a DIRECT literal request, the flat row stays
    // unconditional (the theme-dependent Aptos twins live in
    // [`THEME_SUBSTITUTIONS`]).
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
    // L-NEARNAME (R-10): its PostScript spellings.
    ("Times-Roman", "Liberation Serif"),
    ("Times Roman", "Liberation Serif"),
    ("TimesRoman", "Liberation Serif"),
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
    // path-dependent Aptos rows live in [`THEME_SUBSTITUTIONS`]
    // (the structural law, taglia (b)); `MS Mincho` and `等线`
    // reach their substitutes through the metric table and the
    // class law; the former `("Arial,Bold", …)` row was a
    // demonstrated mis-measure (the comma form reads the REAL
    // Arial, verbale §2.6) and is gone.
    ("Arial Nova", "Liberation Sans"),
    ("Humnst777 Lt BT", "Liberation Sans"),
    ("NTA", "Liberation Sans"),
    ("Frutiger LT Std 57 Cn", "Arial Narrow"),
    ("Frutiger LT Std 45 Light", "Calibri Light"),
    ("MyriadMMLight", "Calibri Light"),
    ("Helvetica Neue 45 Light", "Calibri Light"),
    ("Open Sans Light", "Footlight MT Light"),
    ("Arial Bold", "Liberation Sans"),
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
    // L-CTLSUB (R-10): the Thai families of Windows; every other missing
    // complex-script family is the engine's business.
    ("Angsana New", "Tahoma"),
    ("Cordia New", "Tahoma"),
    ("Browallia New", "Tahoma"),
];

/// The THEME-ONLY flat rows (G3 L-FONTTABLE (b), the verdict's
/// condition 2): the ADV1-B mappings of the new Office theme fonts
/// are the outcome of the THEME path - the theme reference to a
/// missing family reads the serif default whatever the fontTable
/// voice says (the verbale's ft_theme probe). A DIRECT request of
/// the same name passes to the class law instead (Aptos + swiss
/// voice → Liberation Sans, the L5-189/L5-201 goldens). Without a
/// document context the rows fire unconditionally: the direct
/// store consumers and the standing suites keep the measured
/// ADV1-B behavior.
const THEME_SUBSTITUTIONS: [(&str, &str); 2] = [
    ("Aptos", "Liberation Serif"),
    ("Aptos Display", "Liberation Serif"),
];

/// The metric table (G3 L-FONTTABLE (b), the verbale's §2.5): the
/// families LibreOffice maps a missing name onto through its
/// metric-compatibility matching, when the name IS the entry or
/// decomposes as BASE + style tokens only - even when the base is
/// a different installed family ("MS Mincho" → Arial Unicode MS)
/// and even when the base itself is installed ("Calibri Bold" →
/// Carlito, never the real Calibri). An unknown token breaks the
/// decomposition (the l2030-roman mutation: "Arial Nova" with a
/// roman voice reads the CLASS, not metric-Arial).
const METRIC_TABLE: [(&str, &str); 12] = [
    ("arial", "Liberation Sans"),
    ("times new roman", "Liberation Serif"),
    ("calibri", "Carlito"),
    ("cambria", "Caladea"),
    ("verdana", "Lucida Sans"),
    ("tahoma", "Arial Unicode MS"),
    ("georgia", "Times New Roman"),
    ("courier new", "Liberation Mono"),
    // L-NEARNAME: with a style token only, the plain name has its row.
    ("courier", "Liberation Mono"),
    ("helvetica", "Liberation Sans"),
    ("ms mincho", "Arial Unicode MS"),
    ("times", "Liberation Serif"),
];

/// The style tokens the metric decomposition accepts (§2.4/§2.5):
/// a name whose remainder carries anything else is a CLASS case.
const METRIC_STYLE_TOKENS: [&str; 16] = [
    "bold",
    "boldmt",
    "bolditalic",
    "bolditalicmt",
    "boldoblique",
    "italic",
    "italicmt",
    "oblique",
    "light",
    "black",
    "cn",
    "narrow",
    "condensed",
    "regular",
    "semibold",
    "demi",
];

/// The Asian families LibreOffice replaces by name in Latin text too,
/// whatever the voice of the font table (L-ASIANLATIN, R-10).
const ASIAN_SUBSTITUTIONS: [(&str, &str); 28] = [
    ("ＭＳ 明朝", "Arial Unicode MS"),
    ("ＭＳ Ｐ明朝", "Arial Unicode MS"),
    ("MS PMincho", "Arial Unicode MS"),
    ("楷体", "Arial Unicode MS"),
    ("FangSong", "Arial Unicode MS"),
    ("新細明體", "Arial Unicode MS"),
    ("PMingLiU", "Arial Unicode MS"),
    ("바탕", "Arial Unicode MS"),
    ("Batang", "Arial Unicode MS"),
    ("メイリオ", "MS Gothic"),
    ("Meiryo", "MS Gothic"),
    ("黑体", "SimSun"),
    ("SimHei", "SimSun"),
    ("굴림", "Malgun Gothic"),
    ("Gulim", "Malgun Gothic"),
    ("돋움", "Malgun Gothic"),
    ("HGｺﾞｼｯｸM", "MS UI Gothic"),
    ("MingLiU", "Arial Unicode MS"),
    ("BatangChe", "Arial Unicode MS"),
    ("Gungsuh", "Arial Unicode MS"),
    ("GungsuhChe", "Arial Unicode MS"),
    ("GulimChe", "Malgun Gothic"),
    ("Dotum", "Malgun Gothic"),
    ("DotumChe", "Malgun Gothic"),
    // The other names it knows (`sonda675.py`).
    ("Gautami", "Nirmala UI"),
    ("MT Extra", "OpenSymbol"),
    ("Bookshelf Symbol 7", "OpenSymbol"),
    ("MS Outlook", "OpenSymbol"),
];

/// What LibreOffice reads for any other family with an Asian name, and
/// what for one the font table calls swiss (L-ASIANLATIN, R-10).
const ASIAN_UNKNOWN: &str = "SimSun";
const ASIAN_UNKNOWN_SWISS: &str = "MS UI Gothic";

/// Whether a name is written in an East Asian script.
fn is_asian_name(family: &str) -> bool {
    family
        .chars()
        .any(|character| matches!(u32::from(character), 0x2E80..=0xD7FF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF))
}

/// The families whose PostScript spelling drops its suffix (L-NEARNAME,
/// R-10), as [`squash`] reads them.
const POSTSCRIPT_FAMILIES: [&str; 5] = [
    "arial",
    "arialnarrow",
    "couriernew",
    "garamond",
    "timesnewroman",
];

/// The suffixes of those spellings, the longest first.
const POSTSCRIPT_SUFFIXES: [&str; 3] = ["psmt", "ps", "mt"];

/// The scripts old documents write behind a family (L-NEARNAME, R-10).
const SCRIPT_SUFFIXES: [&str; 2] = ["ce", "cyr"];

/// A family name without what LibreOffice does not tell apart: the case
/// and every sign that is neither a letter nor a digit (L-NEARNAME, R-10).
fn squash(family: &str) -> String {
    family
        .chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The installed families of a source by their squashed name. Between two
/// equally near the first in alphabetical order wins.
fn near_names(source: &Source) -> HashMap<String, String> {
    let mut keys: Vec<&String> = source.families.keys().collect();
    keys.sort_unstable();
    let mut near = HashMap::new();
    for key in keys {
        let squashed = squash(key);
        if !squashed.is_empty() {
            near.entry(squashed).or_insert_with(|| key.clone());
        }
    }
    near
}

/// The weight/width tokens of the class path (§2.4): separated
/// words AND glued suffixes of the first word both modulate
/// (M5: ZzGluedLight → Calibri Light).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameToken {
    /// Bold, Black, SemiBold (and the glued forms).
    Bold,
    /// Light.
    Light,
    /// Cn, Narrow, Condensed.
    Narrow,
}

/// The family of a missing sans in bold, and the one of its bold italic
/// (L-FONTWEIGHT, R-10).
const HEAVY_SANS: &str = "Arial Black";
const HEAVY_SANS_ITALIC: &str = "Segoe UI Black";

/// The glued suffixes the token scan peels off the first word.
const GLUED_TOKEN_SUFFIXES: [(&str, NameToken); 7] = [
    ("semibold", NameToken::Bold),
    ("light", NameToken::Light),
    ("bold", NameToken::Bold),
    ("black", NameToken::Bold),
    ("cn", NameToken::Narrow),
    ("narrow", NameToken::Narrow),
    ("condensed", NameToken::Narrow),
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
const STYLE_SUBSTITUTIONS: [(&str, FontStyle, &str); 4] = [
    // L-OPENSANS (R-10): the upright regular Open Sans reads OpenSymbol;
    // the letters it lacks fall back glyph by glyph.
    (
        "Open Sans",
        FontStyle {
            bold: false,
            italic: false,
        },
        "OpenSymbol",
    ),
    (
        "OpenSans",
        FontStyle {
            bold: false,
            italic: false,
        },
        "OpenSymbol",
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

/// The THEME-ONLY style rows (G3 L-FONTTABLE (b), the verdict's
/// condition 2): the style-qualified half of the ADV1-B mappings -
/// the BOLD usage of a theme-reached Office family reads Bodoni MT
/// Black (the ft_theme probe: LiberationSerif regular,
/// BodoniMTBlack bold). The rows fire under the same gating as
/// [`THEME_SUBSTITUTIONS`]: no document context (the standing
/// suites), or a context that reaches the family through the
/// theme.
const THEME_STYLE_SUBSTITUTIONS: [(&str, FontStyle, &str); 3] = [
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
    /// The squashed names of each source, in the same order.
    near: Vec<HashMap<String, String>>,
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
            near: sources.iter().map(near_names).collect(),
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
    /// family. G3 L-FONTTABLE (b): the predicate walks WITHOUT the
    /// structural law - the marker fallback keeps its own measured
    /// meaning of "missing" (cascade + flat rows), the fontTable
    /// class law never moves it.
    pub fn resolves_to_last_resort(&self, family: &str) -> bool {
        matches!(
            self.resolve_with(family, false).origin,
            FontOrigin::LastResort
        )
    }

    /// The same resolution without recording notes: the predicate
    /// behind `require`.
    fn resolve_inner(&self, family: &str) -> ResolvedFamily {
        self.resolve_with(family, true)
    }

    /// The resolution walk (R-10 par. 4.1-4.5 with the G3
    /// L-FONTTABLE structural law): `structural` switches the
    /// document-context law off - the marker-fallback predicate
    /// (`resolves_to_last_resort`, L-OPENSYMBOL-MARKERFALLBACK)
    /// keeps its own measured meaning of "missing" (cascade + flat
    /// rows only), independent of the fontTable class law.
    fn resolve_with(&self, family: &str, structural: bool) -> ResolvedFamily {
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

        // 2. The comma form (G3 L-FONTTABLE (b), verbale §2.6): the
        //    PDF "family,style" convention - "Arial,Bold" reads the
        //    REAL installed Arial (the style part never forces a
        //    face; the run's own style selects it). Before the flat
        //    rows: the verbale's rule 1 (installed) precedes rule 2.
        if family.contains(',') {
            let base = family.split(',').next().unwrap_or("").trim();
            if !base.is_empty() {
                for source in &self.sources {
                    if let Some(entry) = source.lookup(base) {
                        let substitution = Substitution {
                            original: family.to_string(),
                            replacement: entry.canonical.clone(),
                        };
                        return resolved_family(family, entry, source, Some(substitution));
                    }
                }
            }
        }

        // 2b. The near name (L-NEARNAME): the installed family that
        //     differs only by spaces, hyphens and the like.
        if cascaded && let Some(hit) = self.near_hit(family) {
            return hit;
        }

        // 3. The substitution table (R-10 par. 4.3): only when the
        //    family is absent everywhere; the substitute is looked up
        //    in the same cascade.
        if let Some(mut hit) = self.table_hit(family, &requested, &SUBSTITUTIONS) {
            // L-FIX-108-C: a flat row keeps the voice class of the
            // family, so the BOLD switch (M1) still reads its class.
            // The names of the metric table keep their own bold
            // (`sonda664.py`).
            let metric = METRIC_TABLE.iter().any(|(name, _)| *name == requested);
            if hit.class.is_none() && structural && !metric {
                hit.class = context::current()
                    .and_then(|context| context.voice_class(family))
                    .and_then(|class| match class {
                        crate::context::FontClass::Swiss => {
                            Some(ClassResolution::Swiss { fixed_pitch: false })
                        }
                        _ => None,
                    });
            }
            return hit;
        }
        // 3a. The Asian families (L-ASIANLATIN), before the theme and the
        //     class: neither counts for a name LibreOffice knows.
        //     The sign of the vertical twin of a font does not count.
        let upright = requested.trim_start_matches('@');
        if let Some(hit) = self.table_hit(family, upright, &ASIAN_SUBSTITUTIONS) {
            return hit;
        }
        if is_asian_name(family) {
            let voice = context::current().and_then(|context| context.voice_class(family));
            let substitute = match voice {
                Some(crate::context::FontClass::Swiss) => ASIAN_UNKNOWN_SWISS,
                _ => ASIAN_UNKNOWN,
            };
            if let Some(hit) = self.substituted(family, substitute) {
                return hit;
            }
        }

        // 3b. The THEME-ONLY rows (G3 L-FONTTABLE (b)): the ADV1-B
        //     mappings fire without a document context (the direct
        //     consumers, the standing suites) or for a family the
        //     context reaches through the theme; a direct request
        //     passes to the structural law below.
        if theme_row_applies(family)
            && let Some(hit) = self.table_hit(family, &requested, &THEME_SUBSTITUTIONS)
        {
            return hit;
        }

        // 4. The theme bypass (G3 L-FONTTABLE (b), §2.2): a family
        //    reached through the theme reads the serif default
        //    whatever its voice (the ft_theme probe; the ADV1-B rows
        //    for the families that carry them - here the structural
        //    half for the rest). Only with a document context.
        if structural
            && let Some(context) = context::current()
            && context.is_theme(family)
            && let Some(mut resolved) = self.substituted(family, "Liberation Serif")
        {
            resolved.class = Some(ClassResolution::SerifDefault);
            return resolved;
        }

        // 5. The metric table (G3 L-FONTTABLE (b), §2.5): the full
        //    name, or the longest metric base + style tokens only -
        //    the run chooses the face (errata of L-NEARNAME). Static
        //    bench knowledge: it
        //    fires with or without a document context. An
        //    uninstalled substitute degrades to the class below.
        if let Some(substitute) = metric_decompose(family)
            && let Some(resolved) = self.substituted(family, substitute)
        {
            return resolved;
        }

        // 6. The fontTable class (G3 L-FONTTABLE (b), §2.1/§2.3):
        //    only with a document context.
        if structural && let Some(resolved) = self.class_resolution(family) {
            return resolved;
        }

        // 7. LastResort (R-10 par. 4.5).
        self.last_resort(family)
    }

    /// The installed family whose name is near enough (L-NEARNAME, R-10):
    /// what follows a comma never counts, nor does the script behind the
    /// name or the suffix of the measured PostScript spellings.
    fn near_hit(&self, family: &str) -> Option<ResolvedFamily> {
        let base = family.split(',').next().unwrap_or("");
        let whole = squash(base);
        let mut words: Vec<&str> = base.split_whitespace().collect();
        let script = words.pop().map(str::to_lowercase);
        let bare = script
            .filter(|word| SCRIPT_SUFFIXES.contains(&word.as_str()))
            .map(|_| squash(&words.concat()));
        let postscript = POSTSCRIPT_SUFFIXES
            .iter()
            .find_map(|suffix| whole.strip_suffix(suffix))
            .filter(|name| POSTSCRIPT_FAMILIES.contains(name))
            .map(str::to_string);
        [Some(whole), bare, postscript]
            .into_iter()
            .flatten()
            .find_map(|name| {
                let key = self.near.iter().find_map(|near| near.get(&name))?;
                self.substituted(family, key)
            })
    }

    /// One flat substitution table: the first row matching the
    /// folded name whose substitute resolves in the cascade.
    fn table_hit(
        &self,
        family: &str,
        requested: &str,
        rows: &[(&str, &str)],
    ) -> Option<ResolvedFamily> {
        for (original, substitute) in rows {
            if fold(original) != requested {
                continue;
            }
            if let Some(hit) = self.substituted(family, substitute) {
                return Some(hit);
            }
        }
        None
    }

    /// A family resolved onto `substitute` through the cascade,
    /// with the substitution record (the shared shape of the flat
    /// rows and the structural law). `None` when the substitute is
    /// not installed either - the honest degradation the callers
    /// fall through.
    fn substituted(&self, family: &str, substitute: &str) -> Option<ResolvedFamily> {
        for source in &self.sources {
            if let Some(entry) = source.lookup(substitute) {
                let substitution = Substitution {
                    original: family.to_string(),
                    replacement: entry.canonical.clone(),
                };
                return Some(resolved_family(family, entry, source, Some(substitution)));
            }
        }
        None
    }

    /// The fontTable class of a missing family (G3 L-FONTTABLE
    /// (b), the verbale §3 decision rule, step 4): the family's own
    /// voice, else the chain literal's voice, with the name tokens
    /// modulating the family (§2.4). Only with a document context;
    /// `None` hands the walk back to LastResort.
    fn class_resolution(&self, family: &str) -> Option<ResolvedFamily> {
        let context = context::current()?;
        // The class: the family's own voice, else the chain
        // literal's voice (auto and absent voices inherit; a
        // theme-only chain inherits nothing, P3).
        let class = context.voice_class(family).or_else(|| {
            context
                .chain_font(family)
                .and_then(|literal| context.voice_class(literal))
        });
        // L-SCRIPTNAME (R-10): the name makes a script, never the voice.
        let script = family.to_lowercase().contains("script");
        let decision = match class {
            _ if script => ClassResolution::Script,
            Some(crate::context::FontClass::Swiss) => ClassResolution::Swiss {
                fixed_pitch: context.voice_pitch(family)
                    == Some(crate::context::FontPitchKind::Fixed),
            },
            // Roman, modern, decorative, script and the no-class fallthrough
            // share the serif default.
            _ => ClassResolution::SerifDefault,
        };
        // The name tokens modulate the family (§2.4); the plain
        // class family carries the marker (the BOLD modulation of
        // `select`, M1) - a token that switched the family decided.
        let token = name_token(family);
        let target = match (decision, token) {
            (ClassResolution::Swiss { .. }, Some(NameToken::Bold)) => HEAVY_SANS,
            (ClassResolution::Swiss { .. }, Some(NameToken::Light)) => "Calibri Light",
            (ClassResolution::Swiss { .. }, Some(NameToken::Narrow)) => "Arial Narrow",
            (ClassResolution::Swiss { fixed_pitch: true }, None) => "Consolas",
            (ClassResolution::Swiss { fixed_pitch: false }, None) => "Liberation Sans",
            (ClassResolution::Script, _) => "Palace Script MT",
            (ClassResolution::SerifDefault, Some(NameToken::Bold)) => "Bodoni MT Black",
            (ClassResolution::SerifDefault, Some(NameToken::Light)) => "Footlight MT Light",
            (ClassResolution::SerifDefault, Some(NameToken::Narrow)) => "DejaVu Serif Condensed",
            (ClassResolution::SerifDefault, None) => "Liberation Serif",
        };
        let mut resolved = self.substituted(family, target)?;
        // L-FONTWEIGHT (R-10): a light name keeps its class, and its bold
        // usage reads the bold family of it.
        if script || matches!(token, None | Some(NameToken::Light)) {
            resolved.class = Some(decision);
        }
        Some(resolved)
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
                    class: None,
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
                    class: None,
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
            let near = squash(&resolved.family) == squash(family);
            for (original, row_style, substitute) in STYLE_SUBSTITUTIONS {
                if near || fold(original) != requested || row_style != style {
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
                    class: None,
                };
                break;
            }
        }
        // G3 L-FONTTABLE (b): the THEME-ONLY style rows - the same
        // gating as the plain theme rows (no context, or a family
        // the context reaches through the theme).
        if matches!(resolved.origin, FontOrigin::LastResort) || resolved.substituted.is_some() {
            let requested = fold(family);
            if theme_row_applies(family) {
                for (original, row_style, substitute) in THEME_STYLE_SUBSTITUTIONS {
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
                        class: None,
                    };
                    break;
                }
            }
        }
        // G3 L-FONTTABLE (b), the M1 bold split: the BOLD usage of
        // the plain swiss, script and serif-default classes switches
        // FAMILY (Arial Black / Segoe Script / Bodoni MT Black); the
        // mono posture and every token-switched resolution read the
        // family's own bold face through `nearest_face`.
        let slanted_script = style.italic && resolved.class == Some(ClassResolution::Script);
        if style.bold
            && !slanted_script
            && let Some(bold_family) = resolved.class.and_then(|class| class.bold_family())
            && let Some(bold_resolved) = self.substituted(family, bold_family)
        {
            resolved = bold_resolved;
        }
        // L-FONTWEIGHT: the heavy sans takes its italic from Segoe UI Black.
        let heavy = |hit: &Substitution| hit.original == family && hit.replacement == HEAVY_SANS;
        if style.italic
            && context::current().is_some()
            && resolved.substituted.as_ref().is_some_and(heavy)
            && let Some(italic) = self.substituted(family, HEAVY_SANS_ITALIC)
            && italic.faces.iter().any(|face| face.style.italic)
        {
            resolved = italic;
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
        class: None,
        faces: entry.faces(source),
    }
}

/// Whether a THEME-ONLY row applies to `family` (G3 L-FONTTABLE
/// (b)): without a document context every row fires (the direct
/// consumers, the standing suites); with one, only the families
/// the context reaches through the theme.
fn theme_row_applies(family: &str) -> bool {
    match context::current() {
        None => true,
        Some(context) => context.is_theme(family),
    }
}

/// The metric decomposition of a missing name (G3 L-FONTTABLE (b),
/// verbale §2.5): the full folded name in [`METRIC_TABLE`], or the
/// longest word prefix of the table plus a remainder of STYLE
/// tokens only - returning the substitute family. The tokens never
/// choose the face, the run does (errata of L-NEARNAME, R-10). The
/// first token may be glued to the base ("ArialNarrow-Bold"). An
/// unknown token breaks the decomposition (`None`): the census
/// `l2030-roman` mutation (the "Nova" of "Arial Nova" is not a
/// style token, the name reads the CLASS).
fn metric_decompose(family: &str) -> Option<&'static str> {
    let row = |wanted: &str| {
        METRIC_TABLE
            .iter()
            .find(|(name, _)| squash(name) == squash(wanted))
            .map(|(_, substitute)| *substitute)
    };
    let is_token = |word: &str| METRIC_STYLE_TOKENS.contains(&word);
    let trimmed = family.trim();
    if let Some(substitute) = row(&fold(trimmed)) {
        return Some(substitute);
    }
    let words: Vec<String> = trimmed
        .split(|character: char| character.is_whitespace() || character == '-')
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect();
    for length in (1..=words.len()).rev() {
        if let Some(substitute) = row(&words[..length].join(" ")) {
            // The longest metric prefix matched: a remainder that is not
            // all style tokens breaks the metric path.
            let rest = &words[length..];
            return (!rest.is_empty() && rest.iter().all(|word| is_token(word)))
                .then_some(substitute);
        }
    }
    let (first, rest) = words.split_first()?;
    if !rest.iter().all(|word| is_token(word)) {
        return None;
    }
    METRIC_STYLE_TOKENS
        .iter()
        .find_map(|token| row(first.strip_suffix(token)?))
}

/// The weight/width token of a class-family name (G3 L-FONTTABLE
/// (b), verbale §2.4): the separated words after the first AND the
/// glued suffix of the first word (M5), with the census priority
/// bold > light > narrow.
fn name_token(family: &str) -> Option<NameToken> {
    let trimmed = family.trim();
    let mut words = trimmed
        .split(|character: char| character.is_whitespace() || character == '-')
        .filter(|word| !word.is_empty());
    let first = words.next()?.to_lowercase();
    let mut tokens: Vec<NameToken> = words.filter_map(separated_token).collect();
    for (suffix, token) in GLUED_TOKEN_SUFFIXES {
        if first.ends_with(suffix) && first.len() > suffix.len() {
            tokens.push(token);
            break;
        }
    }
    if tokens.contains(&NameToken::Bold) {
        Some(NameToken::Bold)
    } else if tokens.contains(&NameToken::Light) {
        Some(NameToken::Light)
    } else if tokens.contains(&NameToken::Narrow) {
        Some(NameToken::Narrow)
    } else {
        None
    }
}

/// One separated token word.
fn separated_token(word: &str) -> Option<NameToken> {
    match word.to_lowercase().as_str() {
        "bold" | "boldmt" | "black" | "semibold" | "demi" | "heavy" => Some(NameToken::Bold),
        "light" | "extralight" | "ultralight" | "semilight" => Some(NameToken::Light),
        "cn" | "narrow" | "condensed" => Some(NameToken::Narrow),
        _ => None,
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
