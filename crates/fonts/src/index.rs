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

//! Source indexing (R-10 par. 4.1/4.2): scan the directories of the
//! cascade in a deterministic order, read the identity of every face
//! from the name table, and build the per-source family index.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::types::{
    FaceInfo, FontMetrics, FontNote, FontOrigin, FontStyle, PostMetrics, VMetrics, WinMetrics,
};

/// One indexed face. `family` is the face's own nameID 1 spelling, the
/// name the fallback resolutions report.
#[derive(Debug, Clone)]
pub(crate) struct IndexedFace {
    pub family: String,
    pub subfamily: String,
    /// The face's real PostScript name (nameID 6), law L-PSNAME.
    pub postscript_name: Option<String>,
    pub style: FontStyle,
    pub metrics: FontMetrics,
    pub path: PathBuf,
    pub face_index: u32,
}

impl IndexedFace {
    fn info(&self) -> FaceInfo {
        FaceInfo {
            subfamily: self.subfamily.clone(),
            postscript_name: self.postscript_name.clone(),
            style: self.style,
            metrics: self.metrics,
            path: self.path.clone(),
            face_index: self.face_index,
        }
    }
}

/// One family key inside a source: the canonical spelling that
/// produced the key plus the faces answering to it, in scan order.
///
/// T28a, errata R-10 par. 4.4: `face_indices` holds the PRIMARY
/// registrations — faces whose nameID 1 folds to this key. The
/// typographic aliases (nameID 16) live in `alias_indices`: they make
/// the family findable but never outrank a primary face, so a bucket
/// merged by a collision (ARIALN.TTF answering to "Arial") selects
/// its primary faces whenever it has any.
#[derive(Debug, Clone)]
pub(crate) struct FamilyEntry {
    pub canonical: String,
    pub face_indices: Vec<usize>,
    /// Faces registered only through nameID 16.
    pub alias_indices: Vec<usize>,
}

impl FamilyEntry {
    pub fn faces(&self, source: &Source) -> Vec<FaceInfo> {
        let indices = self.indices();
        indices
            .iter()
            .map(|&index| source.faces[index].info())
            .collect()
    }

    /// The faces eligible for selection: the primary ones when the
    /// bucket has any, else the aliases (an alias-only bucket — the
    /// R-10 par. 5 "Carlito Display"/"Carlito" case — resolves on its
    /// aliases alone).
    pub fn indices(&self) -> &Vec<usize> {
        if self.face_indices.is_empty() {
            &self.alias_indices
        } else {
            &self.face_indices
        }
    }
}

/// One source of the cascade: every face it contributed, in the
/// deterministic scan order (paths sorted lexicographically, faces of
/// a collection by index, R-10 par. 4.8), plus its family keys.
///
/// Families are not merged across sources (out of scope in I-04): the
/// first source containing a family wins it entirely.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    pub origin: FontOrigin,
    pub faces: Vec<IndexedFace>,
    /// Folded family name -> entry.
    pub families: HashMap<String, FamilyEntry>,
}

impl Source {
    /// Case-insensitive, trimmed lookup (R-10 par. 4.2).
    pub fn lookup(&self, family: &str) -> Option<&FamilyEntry> {
        self.families.get(&fold(family))
    }
}

/// The case-insensitive, trimmed key of a family name (R-10 par. 4.2:
/// the corpus families are ASCII; no other normalization).
pub(crate) fn fold(family: &str) -> String {
    family.trim().to_lowercase()
}

/// The canonical system font directories (R-10 par. 4.1; F1 of the
/// macOS/Linux port, 6 dic): Windows keeps its two, macOS speaks
/// its three, Linux its four. The order is the cascade order -
/// fixed per platform, deterministic (R-10 par. 4.8); a directory
/// that does not exist simply does not ride the cascade (the scan
/// notes it, never errors).
pub(crate) fn system_font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    {
        let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
        dirs.push(PathBuf::from(windir).join("Fonts"));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let dir = PathBuf::from(local).join(r"Microsoft\Windows\Fonts");
            if dir.is_dir() {
                dirs.push(dir);
            }
        }
    }
    // macOS (F1): the system fonts always (it is the platform's
    // core), the local library and the user library when they
    // exist.
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/System/Library/Fonts"));
        let local = PathBuf::from("/Library/Fonts");
        if local.is_dir() {
            dirs.push(local);
        }
        if let Some(home) = std::env::var_os("HOME") {
            let user = PathBuf::from(home).join("Library/Fonts");
            if user.is_dir() {
                dirs.push(user);
            }
        }
    }
    // Linux (F1): the distro directories first, then the user ones
    // (the XDG state directory and the legacy dotdir, both
    // optional).
    #[cfg(target_os = "linux")]
    {
        dirs.push(PathBuf::from("/usr/share/fonts"));
        let local = PathBuf::from("/usr/local/share/fonts");
        if local.is_dir() {
            dirs.push(local);
        }
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            let xdg = home.join(".local/share/fonts");
            if xdg.is_dir() {
                dirs.push(xdg);
            }
            let legacy = home.join(".fonts");
            if legacy.is_dir() {
                dirs.push(legacy);
            }
        }
    }
    dirs
}

/// Scans one directory into a source. A missing directory is a note,
/// not an error (R-10 par. 5); any other opening failure is.
pub(crate) fn scan_dir(
    dir: &Path,
    origin: FontOrigin,
    notes: &mut Vec<FontNote>,
) -> Result<Source, std::io::Error> {
    let mut source = Source {
        origin,
        faces: Vec::new(),
        families: HashMap::new(),
    };

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // Absent configured directory: the cascade continues
            // (R-10 par. 5). An existing but empty directory produces
            // no note: `FontDirMissing` would be a lie.
            notes.push(FontNote::FontDirMissing {
                path: dir.to_path_buf(),
            });
            return Ok(source);
        }
        Err(error) => return Err(error),
    };

    // Deterministic scan order (R-10 par. 4.8): sorted paths. Only
    // font-looking file names are considered; anything else in the
    // directory is ignored silently, an unreadable or unparsable font
    // file is skipped and counted below.
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && has_font_extension(path))
        .collect();
    paths.sort();

    for path in &paths {
        index_file(path, &mut source, notes);
    }
    Ok(source)
}

fn has_font_extension(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.to_ascii_lowercase()),
        Some(ref ext) if ext == "ttf" || ext == "otf" || ext == "ttc"
    )
}

/// Indexes every face of one font file. A file whose faces all fail
/// to parse is skipped and counted once (R-10 par. 5): never an error.
fn index_file(path: &Path, source: &mut Source, notes: &mut Vec<FontNote>) {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => {
            // Unreadable file: same treatment as an unparsable one.
            notes.push(FontNote::SkippedInvalidFont {
                path: path.to_path_buf(),
            });
            return;
        }
    };

    let face_count = ttf_parser::fonts_in_collection(&bytes).unwrap_or(1);
    let mut indexed_any = false;
    for face_index in 0..face_count {
        let Ok(face) = ttf_parser::Face::parse(&bytes, face_index) else {
            continue;
        };
        if let Some(indexed) = extract_face(&face, path, face_index) {
            let index = source.faces.len();
            // L-LOCALNAME (micro-causa 21): EVERY nameID 1 record
            // registers its folded key - the localized family names
            // (simsun.ttc carries "SimSun" en-US and "宋体" zh-CN as
            // two primary records) become findable like LibreOffice
            // resolves them. The typographic aliases (nameID 16)
            // follow the same law, minus the keys nameID 1 already
            // covers.
            for family in &indexed.families {
                register(source, family, index, true);
            }
            for typographic in &indexed.typographic_families {
                register(source, typographic, index, false);
            }
            source.faces.push(indexed.face);
            indexed_any = true;
        }
    }
    if !indexed_any {
        notes.push(FontNote::SkippedInvalidFont {
            path: path.to_path_buf(),
        });
    }
}

/// One extracted face plus its family names: every nameID 1 record
/// (the first is the canonical spelling of the face) and the
/// nameID 16 records different from them.
struct Extracted {
    face: IndexedFace,
    /// Every nameID 1 spelling (L-LOCALNAME: the localized names are
    /// findable keys of the same face; the first is the canonical).
    families: Vec<String>,
    /// The nameID 16 spellings whose key no nameID 1 covers.
    typographic_families: Vec<String>,
}

/// The identity, style and metrics of one face - the parse core the
/// directory index and the in-memory embedded reader (N2-2, law
/// L-EMB4) share.
pub(crate) struct FaceCore {
    pub family: String,
    pub subfamily: String,
    /// The face's real PostScript name (nameID 6), law L-PSNAME.
    pub postscript_name: Option<String>,
    pub style: FontStyle,
    pub metrics: FontMetrics,
}

/// Reads the identity, style flags and vertical metrics of one face
/// from its tables (the shared core of `extract_face`). The style
/// flags come from ttf-parser's `is_bold()`/`is_italic()`: OS/2
/// `fsSelection`, plus a non-zero `post.italicAngle` which
/// `is_italic()` also honors. The hhea values are the raw table
/// fields, not the `use_typographic_metrics`-aware `Face`
/// accessors: R-10 par. 4.6 wants every metric family exposed
/// separately.
pub(crate) fn face_core(face: &ttf_parser::Face) -> Option<FaceCore> {
    let families = name_strings(face, ttf_parser::name::name_id::FAMILY);
    if families.is_empty() {
        return None;
    }
    let canonical = families[0].clone();
    let subfamily =
        name_string(face, ttf_parser::name::name_id::SUBFAMILY).unwrap_or_else(|| "Regular".into());

    let hhea = &face.tables().hhea;
    let os2 = face.tables().os2.as_ref();
    let metrics = FontMetrics {
        units_per_em: face.units_per_em(),
        hhea: VMetrics {
            ascender: hhea.ascender,
            descender: hhea.descender,
            line_gap: hhea.line_gap,
        },
        os2_typo: os2
            .map(|os2| VMetrics {
                ascender: os2.typographic_ascender(),
                descender: os2.typographic_descender(),
                line_gap: os2.typographic_line_gap(),
            })
            .unwrap_or_default(),
        os2_win: os2
            .map(|os2| WinMetrics {
                ascent: os2.windows_ascender(),
                // ttf-parser negates the raw unsigned usWinDescent for
                // its own arithmetic; R-10 par. 4.6 exposes the table
                // value, so the sign goes back.
                descent: -os2.windows_descender(),
            })
            .unwrap_or_default(),
        cap_height: os2.and_then(|os2| os2.capital_height()),
        // The common post header is present in every version incl.
        // 3.0; a face without the table at all falls back to zeros.
        post: face
            .tables()
            .post
            .map(|post| PostMetrics {
                underline_position: post.underline_metrics.position,
                underline_thickness: post.underline_metrics.thickness,
            })
            .unwrap_or_default(),
    };

    Some(FaceCore {
        family: canonical,
        subfamily,
        postscript_name: name_string(face, ttf_parser::name::name_id::POST_SCRIPT_NAME),
        style: FontStyle {
            bold: face.is_bold(),
            italic: face.is_italic(),
        },
        metrics,
    })
}

/// Reads the identity, style flags and vertical metrics of one face
/// from its tables. The style flags come from ttf-parser's
/// `is_bold()`/`is_italic()`: OS/2 `fsSelection`, plus a non-zero
/// `post.italicAngle` which `is_italic()` also honors. R-10 par. 4.4
/// names `head::macStyle` as the co-source, but ttf-parser 0.25 does
/// not expose it (errata candidate: the corpus fonts and the fixtures
/// set fsSelection/macStyle consistently, so the divergence is not
/// observable here). The hhea
/// values are the raw table fields, not the
/// `use_typographic_metrics`-aware `Face` accessors: R-10 par. 4.6
/// wants every metric family exposed separately.
fn extract_face(face: &ttf_parser::Face, path: &Path, face_index: u32) -> Option<Extracted> {
    let families = name_strings(face, ttf_parser::name::name_id::FAMILY);
    if families.is_empty() {
        return None;
    }
    // L-LOCALNAME: the typographic aliases keep their law (T28a -
    // findable, never outranking) across every record, minus the
    // keys the primary names already cover.
    let primary_keys: std::collections::HashSet<String> =
        families.iter().map(|name| fold(name)).collect();
    let typographic_families = name_strings(face, ttf_parser::name::name_id::TYPOGRAPHIC_FAMILY)
        .into_iter()
        .filter(|name| !primary_keys.contains(&fold(name)))
        .collect();
    let core = face_core(face)?;

    Some(Extracted {
        face: IndexedFace {
            family: core.family,
            subfamily: core.subfamily,
            postscript_name: core.postscript_name,
            style: core.style,
            metrics: core.metrics,
            path: path.to_path_buf(),
            face_index,
        },
        families,
        typographic_families,
    })
}

/// First decodable string of a name ID, preferring Windows records.
fn name_string(face: &ttf_parser::Face, id: u16) -> Option<String> {
    name_strings(face, id).into_iter().next()
}

/// Every decodable string of a name ID, Windows records first in
/// table order, deduplicated by value (L-LOCALNAME, micro-causa 21:
/// a CJK face carries the family under several langIDs - "SimSun"
/// 0x0409 and "宋体" 0x0804 - and each one is a findable key of the
/// same face, the way LibreOffice resolves them).
fn name_strings(face: &ttf_parser::Face, id: u16) -> Vec<String> {
    let names = face.names();
    let mut windows: Vec<String> = Vec::new();
    let mut fallback: Vec<String> = Vec::new();
    for index in 0..names.len() {
        let Some(name) = names.get(index) else {
            continue;
        };
        if name.name_id != id {
            continue;
        }
        let Some(value) = name.to_string() else {
            continue;
        };
        let bucket = if name.platform_id == ttf_parser::PlatformId::Windows {
            &mut windows
        } else {
            &mut fallback
        };
        if !bucket.contains(&value) {
            bucket.push(value);
        }
    }
    windows.append(&mut fallback);
    windows
}

/// Registers one face under a family key (folded), keeping the
/// canonical spelling that first produced the key. A primary
/// registration (nameID 1) outranks an alias one (nameID 16, T28a
/// errata R-10 par. 4.4): a face already filed as primary ignores a
/// later alias re-registration under the same folded key, and a
/// primary registration promotes the face out of the alias list.
fn register(source: &mut Source, family: &str, face_index: usize, primary: bool) {
    let key = fold(family);
    source
        .families
        .entry(key)
        .and_modify(|entry| {
            if entry.face_indices.contains(&face_index) {
                return;
            }
            if primary {
                entry.face_indices.push(face_index);
                entry.alias_indices.retain(|&index| index != face_index);
            } else if !entry.alias_indices.contains(&face_index) {
                entry.alias_indices.push(face_index);
            }
        })
        .or_insert_with(|| FamilyEntry {
            canonical: family.to_string(),
            face_indices: if primary {
                vec![face_index]
            } else {
                Vec::new()
            },
            alias_indices: if primary {
                Vec::new()
            } else {
                vec![face_index]
            },
        });
}

#[cfg(test)]
mod system_dirs_tests {
    use super::*;

    /// F1 of the port: every platform speaks its core directory
    /// first, and only the directories that exist ride the cascade.
    #[test]
    fn the_first_system_dir_is_the_platform_core() {
        let dirs = system_font_dirs();
        #[cfg(windows)]
        assert!(
            dirs.first().is_some_and(|d| d.ends_with("Fonts")),
            "the WINDIR Fonts directory leads, got {dirs:?}"
        );
        #[cfg(target_os = "macos")]
        assert_eq!(dirs.first(), Some(&PathBuf::from("/System/Library/Fonts")));
        #[cfg(target_os = "linux")]
        assert_eq!(dirs.first(), Some(&PathBuf::from("/usr/share/fonts")));
    }

    /// The optional Linux directories appear exactly when they
    /// exist (the XDG state directory and the legacy dotdir).
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_optional_dirs_ride_only_when_they_exist() {
        let dirs = system_font_dirs();
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let xdg = home.join(".local/share/fonts");
        assert_eq!(dirs.contains(&xdg), xdg.is_dir());
        let legacy = home.join(".fonts");
        assert_eq!(dirs.contains(&legacy), legacy.is_dir());
    }
}
