// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The package: opening, part index, reads.

use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zip::ZipArchive;

use crate::content_types::ContentTypes;
use crate::error::{PkgError, map_zip_error};
use crate::options::PackageOptions;

/// Name of the content types stream, at the package root (ECMA-376
/// Part 2, §10.1). Canonical form, as stored in the ZIP.
const CONTENT_TYPES_PART: &str = "[Content_Types].xml";

/// One part of the package (I-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartInfo {
    /// Canonical name: `/` as separator, no leading `/`
    /// (e.g. `word/document.xml`).
    pub name: String,
    /// OOXML MIME type resolved from the content types stream.
    pub content_type: String,
    /// Declared uncompressed size in bytes.
    pub uncompressed_size: u64,
}

/// Where the ZIP data lives. `from_bytes` copies its input into an
/// `Arc` so the package owns its data without borrowing the caller.
enum PackageSource {
    File(ZipArchive<File>),
    Memory(ZipArchive<Cursor<Arc<[u8]>>>),
}

/// One ZIP entry as scanned at opening: raw ZIP name, canonical part
/// name, declared uncompressed size.
struct RawPart {
    zip_name: String,
    name: String,
    size: u64,
}

/// A read-only OOXML package (I-01): the `.docx` ZIP container plus
/// its minimal OPC structure, checked once at opening.
///
/// The package is immutable after opening and `Send + Sync`: parts
/// can be read concurrently from many threads. There is no internal
/// cache: [`Package::read_part`] returns owned bytes to the caller.
pub struct Package {
    /// The ZIP archive behind a mutex: every read re-seeks, so the
    /// lock is held only for the duration of a single read.
    source: Mutex<PackageSource>,
    /// Part index in ZIP order; `zip_names[i]` is the raw ZIP entry
    /// name of `parts[i]` (used for archive lookups).
    parts: Vec<PartInfo>,
    zip_names: Vec<String>,
}

impl std::fmt::Debug for Package {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The locked archive has no interesting debug output: the
        // part index is the package's visible state.
        f.debug_struct("Package")
            .field("parts", &self.parts)
            .finish_non_exhaustive()
    }
}

impl Package {
    /// Open a package from a file with the crate defaults.
    pub fn open(path: &Path) -> Result<Package, PkgError> {
        Package::open_with(path, &PackageOptions::default())
    }

    /// Open a package from a file with explicit options.
    pub fn open_with(path: &Path, _options: &PackageOptions) -> Result<Package, PkgError> {
        let file = File::open(path).map_err(PkgError::Io)?;
        let archive = ZipArchive::new(file).map_err(map_zip_error)?;
        Package::build(PackageSource::File(archive))
    }

    /// Open a package from in-memory bytes with the crate defaults.
    pub fn from_bytes(bytes: &[u8]) -> Result<Package, PkgError> {
        Package::from_bytes_with(bytes, &PackageOptions::default())
    }

    /// Open a package from in-memory bytes with explicit options.
    /// The input is copied: the package owns its data (no lifetime in
    /// the public API, I-01 decision 4).
    pub fn from_bytes_with(bytes: &[u8], _options: &PackageOptions) -> Result<Package, PkgError> {
        let data: Arc<[u8]> = Arc::from(bytes);
        let archive = ZipArchive::new(Cursor::new(data)).map_err(map_zip_error)?;
        Package::build(PackageSource::Memory(archive))
    }

    /// All parts of the package, in ZIP order.
    pub fn parts(&self) -> &[PartInfo] {
        &self.parts
    }

    /// Read a part by name (canonical form, or with a leading `/`).
    /// Returns owned bytes: the caller keeps the result.
    pub fn read_part(&self, name: &str) -> Result<Vec<u8>, PkgError> {
        let canonical = canonical_name(name);
        let index = self
            .parts
            .iter()
            .position(|part| part.name == canonical)
            .ok_or_else(|| PkgError::PartMissing {
                name: canonical.to_owned(),
            })?;
        let zip_name = &self.zip_names[index];
        let mut source = self.lock();
        read_entry(&mut source, zip_name)
    }

    /// The main document part: `word/document.xml`, the canonical
    /// location used by Word (decision 13.2-9). Not guaranteed to
    /// exist: `None` for packages without a document.
    ///
    /// Resolution through the package relationships arrives with the
    /// relationships API (I-01); this canonical fallback is its last
    /// step and already covers every Word-produced file.
    pub fn document_part(&self) -> Option<&PartInfo> {
        self.parts
            .iter()
            .find(|part| part.name == "word/document.xml")
    }

    /// Open the package: scan the ZIP entries (metadata only), read
    /// and parse the content types stream, resolve the content type
    /// of every part. Fails with a typed error on any violation.
    fn build(mut source: PackageSource) -> Result<Package, PkgError> {
        // 1. Scan the entries: names and declared sizes, no
        //    decompression yet.
        let mut raw_parts = Vec::new();
        scan_entries(&mut source, &mut raw_parts)?;

        // 2. The content types stream must exist and parse.
        let content_types_index = raw_parts
            .iter()
            .position(|part| part.name == CONTENT_TYPES_PART)
            .ok_or(PkgError::ContentTypesMissing)?;
        let content_types_bytes =
            read_entry(&mut source, &raw_parts[content_types_index].zip_name)?;
        let content_types_xml = std::str::from_utf8(&content_types_bytes)
            .map_err(|_| PkgError::ContentTypesInvalid("not valid UTF-8".to_owned()))?;
        let content_types =
            ContentTypes::parse(content_types_xml).map_err(PkgError::ContentTypesInvalid)?;

        // 3. Every part must have a content type (ECMA-376 Part 2,
        //    §9.1.3): a package with an untyped part is not valid
        //    OPC.
        let mut parts = Vec::with_capacity(raw_parts.len());
        let mut zip_names = Vec::with_capacity(raw_parts.len());
        for raw in raw_parts {
            let content_type = content_types.get(&raw.name).ok_or_else(|| {
                PkgError::ContentTypesInvalid(format!("no content type for part '{}'", raw.name))
            })?;
            parts.push(PartInfo {
                name: raw.name,
                content_type: content_type.to_owned(),
                uncompressed_size: raw.size,
            });
            zip_names.push(raw.zip_name);
        }

        Ok(Package {
            source: Mutex::new(source),
            parts,
            zip_names,
        })
    }

    /// Lock the source. The archive is only ever read through
    /// re-seeking APIs, so recovering from a poisoned lock is sound.
    fn lock(&self) -> MutexGuard<'_, PackageSource> {
        self.source.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Canonical form of a part name: OPC names (in the content types
/// stream and in relationships) carry a leading `/`, ZIP entry names
/// do not.
fn canonical_name(name: &str) -> &str {
    name.strip_prefix('/').unwrap_or(name)
}

/// Scan the ZIP entries into `out`, metadata only.
fn scan_entries(source: &mut PackageSource, out: &mut Vec<RawPart>) -> Result<(), PkgError> {
    match source {
        PackageSource::File(archive) => scan_archive(archive, out),
        PackageSource::Memory(archive) => scan_archive(archive, out),
    }
}

fn scan_archive<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    out: &mut Vec<RawPart>,
) -> Result<(), PkgError> {
    for index in 0..archive.len() {
        // by_index_raw reads no entry data: names and sizes come from
        // the central directory.
        let entry = archive.by_index_raw(index).map_err(map_zip_error)?;
        if entry.is_dir() {
            continue;
        }
        let zip_name = entry.name().to_owned();
        out.push(RawPart {
            name: canonical_name(&zip_name).to_owned(),
            size: entry.size(),
            zip_name,
        });
    }
    Ok(())
}

/// Decompress one entry to owned bytes.
fn read_entry(source: &mut PackageSource, zip_name: &str) -> Result<Vec<u8>, PkgError> {
    match source {
        PackageSource::File(archive) => read_from_archive(archive, zip_name),
        PackageSource::Memory(archive) => read_from_archive(archive, zip_name),
    }
}

fn read_from_archive<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    zip_name: &str,
) -> Result<Vec<u8>, PkgError> {
    let mut entry = archive.by_name(zip_name).map_err(map_zip_error)?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).map_err(PkgError::Io)?;
    Ok(bytes)
}
