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

//! The package: opening, part index, relationships, reads, streams.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zip::{CompressionMethod, ZipArchive};

use crate::content_types::ContentTypes;
use crate::error::{PkgError, map_zip_error};
use crate::options::PackageOptions;
use crate::relationships::{
    RelKind, Relationship, TargetMode, parse_rels, rel_kind, rels_source_part, resolve_target,
};

/// Name of the content types stream, at the package root (ECMA-376
/// Part 2, §10.1). Canonical form, as stored in the ZIP.
const CONTENT_TYPES_PART: &str = "[Content_Types].xml";
/// Media directory prefix (I-01: `word/media/*`).
const MEDIA_PREFIX: &str = "word/media/";
/// Size of one decompression chunk in the limited readers.
const READ_CHUNK: usize = 64 * 1024;
/// Size of one refill of a [`PartStream`] (see its docs for the
/// trade-off).
const STREAM_CHUNK: usize = 256 * 1024;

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
    /// Relationships by source part (`""` = package root).
    relationships: HashMap<String, Vec<Relationship>>,
    /// Parts under `word/media/`, in ZIP order.
    media_parts: Vec<PartInfo>,
    /// Active limits (I-01, decision 2).
    options: PackageOptions,
    /// Cumulative decompressed bytes served by this package (the
    /// parts read at opening, `read_part`, streams). Conservative:
    /// repeated reads count again.
    total_read: AtomicU64,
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
    pub fn open_with(path: &Path, options: &PackageOptions) -> Result<Package, PkgError> {
        let file = File::open(path).map_err(PkgError::Io)?;
        let archive = ZipArchive::new(file).map_err(map_zip_error)?;
        Package::build(PackageSource::File(archive), *options)
    }

    /// Open a package from in-memory bytes with the crate defaults.
    pub fn from_bytes(bytes: &[u8]) -> Result<Package, PkgError> {
        Package::from_bytes_with(bytes, &PackageOptions::default())
    }

    /// Open a package from in-memory bytes with explicit options.
    /// The input is copied: the package owns its data (no lifetime in
    /// the public API, I-01 decision 4).
    pub fn from_bytes_with(bytes: &[u8], options: &PackageOptions) -> Result<Package, PkgError> {
        let data: Arc<[u8]> = Arc::from(bytes);
        let archive = ZipArchive::new(Cursor::new(data)).map_err(map_zip_error)?;
        Package::build(PackageSource::Memory(archive), *options)
    }

    /// All parts of the package, in ZIP order.
    pub fn parts(&self) -> &[PartInfo] {
        &self.parts
    }

    /// The relationships of one part, resolved against it. `""` (or
    /// `"/"`) asks for the package-level relationships. A part with
    /// no relationships part has no relationships.
    pub fn relationships(&self, part: &str) -> Result<&[Relationship], PkgError> {
        let canonical = canonical_name(part);
        if !canonical.is_empty() && self.find_part(canonical).is_none() {
            return Err(PkgError::PartMissing {
                name: canonical.to_owned(),
            });
        }
        Ok(self
            .relationships
            .get(canonical)
            .map(Vec::as_slice)
            .unwrap_or(&[]))
    }

    /// Read a part by name (canonical form, or with a leading `/`).
    /// Returns owned bytes: the caller keeps the result.
    pub fn read_part(&self, name: &str) -> Result<Vec<u8>, PkgError> {
        let canonical = canonical_name(name);
        let index = self
            .index_of(canonical)
            .ok_or_else(|| PkgError::PartMissing {
                name: canonical.to_owned(),
            })?;
        let zip_name = self.zip_names[index].as_str();
        let mut source = self.lock();
        read_entry_limited(
            &mut source,
            zip_name,
            canonical,
            &self.options,
            &self.total_read,
        )
    }

    /// Open a part in streaming mode (I-01): see [`PartStream`] for
    /// the semantics.
    pub fn open_stream(&self, name: &str) -> Result<PartStream<'_>, PkgError> {
        let canonical = canonical_name(name);
        let index = self
            .index_of(canonical)
            .ok_or_else(|| PkgError::PartMissing {
                name: canonical.to_owned(),
            })?;
        Ok(PartStream {
            package: self,
            zip_name: self.zip_names[index].clone(),
            name: canonical.to_owned(),
            position: 0,
            chunk: Vec::new(),
            chunk_position: 0,
            exhausted: false,
        })
    }

    /// The main document part (I-01): resolved through the package
    /// relationships, canonical fallback on `word/document.xml`
    /// (decision 13.2-9: Word's canonical location).
    pub fn document_part(&self) -> Option<&PartInfo> {
        self.part_from_rels("", RelKind::Document)
            .or_else(|| self.find_part("word/document.xml"))
    }

    /// `word/styles.xml`, or the document's styles relationship.
    pub fn styles_part(&self) -> Option<&PartInfo> {
        self.document_relative_part(RelKind::Styles, "word/styles.xml")
    }

    /// `word/numbering.xml`, or the document's numbering
    /// relationship.
    pub fn numbering_part(&self) -> Option<&PartInfo> {
        self.document_relative_part(RelKind::Numbering, "word/numbering.xml")
    }

    /// `word/theme/theme1.xml`, or the document's theme relationship.
    pub fn theme_part(&self) -> Option<&PartInfo> {
        self.document_relative_part(RelKind::Theme, "word/theme/theme1.xml")
    }

    /// `word/settings.xml`, or the document's settings relationship.
    pub fn settings_part(&self) -> Option<&PartInfo> {
        self.document_relative_part(RelKind::Settings, "word/settings.xml")
    }

    /// `docProps/core.xml`, or the package's core-properties
    /// relationship.
    pub fn core_properties_part(&self) -> Option<&PartInfo> {
        self.part_from_rels("", RelKind::CoreProperties)
            .or_else(|| self.find_part("docProps/core.xml"))
    }

    /// The resolved target part of one `word/fontTable.xml`
    /// relationship id (the `.odttf` part the engine reads).
    pub fn font_table_target(&self, id: &str) -> Option<String> {
        let part = self.find_part("word/fontTable.xml")?;
        self.relationships
            .get(&part.name)?
            .iter()
            .find(|rel| rel.id == id && rel.mode == TargetMode::Internal)
            .map(|rel| rel.target.clone())
    }

    /// The embedded font declarations of `word/fontTable.xml`
    /// (N2-2, law L-EMB2; canonical path, the `theme_part`
    /// precedent - no relationship needed). An absent part is no
    /// entries; a present but malformed part is the typed package
    /// error.
    pub fn font_table_entries(&self) -> Result<Vec<crate::font_table::FontTableEntry>, PkgError> {
        let Some(part) = self.find_part("word/fontTable.xml") else {
            return Ok(Vec::new());
        };
        let bytes = self.read_part(&part.name)?;
        let xml = std::str::from_utf8(&bytes).map_err(|_| {
            PkgError::RelsInvalid(format!("part '{}' is not valid UTF-8", part.name))
        })?;
        let mut entries = Vec::new();
        let mut family = String::new();
        crate::xml::walk_elements(xml, &mut |element, xml_version| {
            use crate::font_table::EmbeddedFontKind;
            match element.name().as_ref() {
                "w:font" => {
                    if let Some(name) =
                        crate::xml::optional_attribute(element, "w:name", xml_version)?
                    {
                        family = name;
                    }
                }
                kind @ ("w:embedRegular" | "w:embedBold" | "w:embedItalic"
                | "w:embedBoldItalic") => {
                    let id = crate::xml::required_attribute(element, "r:id", xml_version)?;
                    let font_key =
                        crate::xml::required_attribute(element, "w:fontKey", xml_version)?;
                    if family.is_empty() {
                        return Err(format!("embed '{kind}' outside a w:font declaration"));
                    }
                    entries.push(crate::font_table::FontTableEntry {
                        family: family.clone(),
                        kind: match kind {
                            "w:embedRegular" => EmbeddedFontKind::Regular,
                            "w:embedBold" => EmbeddedFontKind::Bold,
                            "w:embedItalic" => EmbeddedFontKind::Italic,
                            _ => EmbeddedFontKind::BoldItalic,
                        },
                        id,
                        font_key,
                    });
                }
                _ => {}
            }
            Ok(())
        })
        .map_err(|detail| {
            PkgError::RelsInvalid(format!("part '{}' is malformed: {detail}", part.name))
        })?;
        Ok(entries)
    }

    /// Parts under `word/media/`, in ZIP order.
    pub fn media_parts(&self) -> &[PartInfo] {
        &self.media_parts
    }

    /// A part reached through an internal relationship of `kind`
    /// from `source` (`""` = package root).
    fn part_from_rels(&self, source: &str, kind: RelKind) -> Option<&PartInfo> {
        self.relationships
            .get(source)?
            .iter()
            .find(|rel| rel.kind == kind && rel.mode == TargetMode::Internal)
            .and_then(|rel| self.find_part(&rel.target))
    }

    /// A part reached through an internal relationship of `kind`
    /// from the document part, with canonical fallback.
    fn document_relative_part(&self, kind: RelKind, canonical: &str) -> Option<&PartInfo> {
        let document = self.document_part()?;
        self.part_from_rels(&document.name, kind)
            .or_else(|| self.find_part(canonical))
    }

    fn find_part(&self, name: &str) -> Option<&PartInfo> {
        self.parts.iter().find(|part| part.name == name)
    }

    fn index_of(&self, canonical: &str) -> Option<usize> {
        self.parts.iter().position(|part| part.name == canonical)
    }

    /// Open the package: scan the ZIP entries (metadata only, limits
    /// on declared sizes, hostile-container checks), read and parse
    /// the content types stream, resolve the content type of every
    /// part, parse and validate every relationships part. Fails with
    /// a typed error on any violation.
    fn build(mut source: PackageSource, options: PackageOptions) -> Result<Package, PkgError> {
        // 1. Scan the entries: names and declared sizes, no
        //    decompression yet.
        let mut raw_parts = Vec::new();
        scan_entries(&mut source, &mut raw_parts, &options)?;
        let total_read = AtomicU64::new(0);

        // 2. The content types stream must exist and parse. The read
        //    is limited like any other: a bomb can hide here too.
        let content_types_index = raw_parts
            .iter()
            .position(|part| part.name == CONTENT_TYPES_PART)
            .ok_or(PkgError::ContentTypesMissing)?;
        let content_types_bytes = read_entry_limited(
            &mut source,
            &raw_parts[content_types_index].zip_name,
            &raw_parts[content_types_index].name,
            &options,
            &total_read,
        )?;
        let content_types_xml = std::str::from_utf8(&content_types_bytes)
            .map_err(|_| PkgError::ContentTypesInvalid("not valid UTF-8".to_owned()))?;
        let content_types =
            ContentTypes::parse(content_types_xml).map_err(PkgError::ContentTypesInvalid)?;

        // 3. Every part carries a content type. DOCX-NEW causa 5
        //    (law L-CTYPETOLER): the Content Types stream itself is
        //    NOT a package part (ECMA-376 Part 2 §6.2) - it carries
        //    its implicit OPC type, so an Override-only package (no
        //    `Default` entries, the L6-86/L0-01 shape) opens; and a
        //    part without a type entry is TOLERATED with the
        //    octet-stream fallback (the L0-01 untyped media the
        //    golden renders, the L5-147 junk parts) - the consumers
        //    never trusted the MIME (media load by content
        //    sniffing), and the corpus files all carry proper
        //    Defaults so the tolerance never fires there. A
        //    malformed or missing stream still fails (steps 2 and
        //    the ContentTypesInvalid parse above).
        let mut parts = Vec::with_capacity(raw_parts.len());
        let mut zip_names = Vec::with_capacity(raw_parts.len());
        for raw in raw_parts {
            let content_type = if raw.name == CONTENT_TYPES_PART {
                "application/vnd.openxmlformats-package.content-types+xml"
            } else {
                content_types
                    .get(&raw.name)
                    .unwrap_or("application/octet-stream")
            };
            parts.push(PartInfo {
                name: raw.name,
                content_type: content_type.to_owned(),
                uncompressed_size: raw.size,
            });
            zip_names.push(raw.zip_name);
        }

        // 4. Relationships: parse every `.rels` part, resolve the
        //    internal targets against their source part, validate
        //    them against the part index (I-01: only internal
        //    targets are validated).
        let mut relationships: HashMap<String, Vec<Relationship>> = HashMap::new();
        for index in 0..parts.len() {
            let Some(source_part) = rels_source_part(&parts[index].name) else {
                continue;
            };
            let rels_bytes = read_entry_limited(
                &mut source,
                &zip_names[index],
                &parts[index].name,
                &options,
                &total_read,
            )?;
            let rels_xml = std::str::from_utf8(&rels_bytes).map_err(|_| {
                PkgError::RelsInvalid(format!("part '{}' is not valid UTF-8", parts[index].name))
            })?;
            let raw_relationships = parse_rels(rels_xml).map_err(|detail| {
                PkgError::RelsInvalid(format!(
                    "part '{}' is malformed: {detail}",
                    parts[index].name
                ))
            })?;
            let mut resolved = Vec::with_capacity(raw_relationships.len());
            for raw in raw_relationships {
                let kind = rel_kind(&raw.type_uri);
                // A bare fragment is a bookmark of the document, not a part.
                let (mode, target) = if raw.external || raw.target.starts_with('#') {
                    // External targets are kept raw and never
                    // validated (I-01).
                    (TargetMode::External, raw.target)
                } else {
                    let resolved_target = resolve_target(&source_part, &raw.target);
                    if self_index_misses(&parts, &resolved_target) {
                        return Err(PkgError::RelationshipBroken {
                            id: raw.id,
                            target: resolved_target,
                        });
                    }
                    (TargetMode::Internal, resolved_target)
                };
                resolved.push(Relationship {
                    id: raw.id,
                    kind,
                    target,
                    mode,
                });
            }
            relationships.insert(source_part, resolved);
        }

        // 5. Media index (I-01: `word/media/*`).
        let media_parts = parts
            .iter()
            .filter(|part| part.name.starts_with(MEDIA_PREFIX))
            .cloned()
            .collect();

        Ok(Package {
            source: Mutex::new(source),
            parts,
            zip_names,
            relationships,
            media_parts,
            options,
            total_read,
        })
    }

    /// Lock the source. The archive is only ever read through
    /// re-seeking APIs, so recovering from a poisoned lock is sound.
    fn lock(&self) -> MutexGuard<'_, PackageSource> {
        self.source.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A read stream over one part, tied to the life of its
/// [`Package`] (I-01). Implements [`std::io::Read`]; typed errors
/// travel inside the `io::Error` and can be recovered with
/// `get_ref().downcast_ref::<PkgError>()`.
///
/// Design note: the pinned `zip` version offers no way to keep a
/// decompressing entry alive without borrowing the whole archive
/// (its seekable API only supports stored entries). This stream
/// therefore re-opens the entry on every refill of its internal
/// chunk: memory stays bounded (`STREAM_CHUNK`) and the limits are
/// enforced on the bytes served, but a very large part costs
/// decompression work that grows with its size. When media-heavy
/// documents enter the corpus this is the documented upgrade point
/// (a per-stream decoder, or a self-referential reader).
pub struct PartStream<'pkg> {
    package: &'pkg Package,
    zip_name: String,
    name: String,
    /// Decompressed bytes already served to the caller.
    position: u64,
    /// Current chunk; served from `chunk_position`.
    chunk: Vec<u8>,
    chunk_position: usize,
    exhausted: bool,
}

impl std::fmt::Debug for PartStream<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The chunk buffer is transient read state: the interesting
        // identity is which part of which package is streamed.
        f.debug_struct("PartStream")
            .field("name", &self.name)
            .field("position", &self.position)
            .finish_non_exhaustive()
    }
}

impl PartStream<'_> {
    /// Fill the internal chunk with the next bytes of the part.
    /// Returns the number of new bytes (0 = end of the part).
    fn refill(&mut self) -> Result<usize, PkgError> {
        if self.exhausted {
            return Ok(0);
        }
        // The chunk is read while the source lock is held; the
        // fields of the stream are updated only after its release.
        let read = {
            let mut source = self.package.lock();
            match &mut *source {
                PackageSource::File(archive) => read_stream_chunk(
                    archive,
                    &self.zip_name,
                    &self.name,
                    self.position,
                    &self.package.options,
                    &self.package.total_read,
                ),
                PackageSource::Memory(archive) => read_stream_chunk(
                    archive,
                    &self.zip_name,
                    &self.name,
                    self.position,
                    &self.package.options,
                    &self.package.total_read,
                ),
            }
        };
        match read {
            Ok(chunk) if chunk.is_empty() => {
                self.exhausted = true;
                Ok(0)
            }
            Ok(chunk) => {
                self.position += chunk.len() as u64;
                self.chunk = chunk;
                self.chunk_position = 0;
                Ok(self.chunk.len())
            }
            Err(err) => Err(err),
        }
    }
}

impl Read for PartStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.chunk_position >= self.chunk.len() {
            let filled = self.refill().map_err(std::io::Error::other)?;
            if filled == 0 {
                return Ok(0);
            }
        }
        let available = self.chunk.len() - self.chunk_position;
        let count = buf.len().min(available);
        buf[..count].copy_from_slice(&self.chunk[self.chunk_position..self.chunk_position + count]);
        self.chunk_position += count;
        Ok(count)
    }
}

/// Canonical form of a part name: OPC names (in the content types
/// stream and in relationships) carry a leading `/`, ZIP entry names
/// do not.
fn canonical_name(name: &str) -> &str {
    name.strip_prefix('/').unwrap_or(name)
}

/// Scan the ZIP entries into `out`, metadata only.
fn scan_entries(
    source: &mut PackageSource,
    out: &mut Vec<RawPart>,
    options: &PackageOptions,
) -> Result<(), PkgError> {
    match source {
        PackageSource::File(archive) => scan_archive(archive, out, options),
        PackageSource::Memory(archive) => scan_archive(archive, out, options),
    }
}

fn scan_archive<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    out: &mut Vec<RawPart>,
    options: &PackageOptions,
) -> Result<(), PkgError> {
    let count = archive.len();
    if count > options.max_parts {
        return Err(PkgError::TooManyParts {
            count,
            limit: options.max_parts,
        });
    }
    let mut declared_total: u64 = 0;
    for index in 0..count {
        // by_index_raw reads no entry data: names, sizes, methods and
        // flags come from the central directory.
        let entry = archive.by_index_raw(index).map_err(map_zip_error)?;
        if entry.is_dir() {
            continue;
        }
        // Hostile containers are rejected at the door.
        if entry.encrypted() {
            return Err(PkgError::Encrypted);
        }
        if !matches!(
            entry.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        ) {
            return Err(PkgError::UnsupportedCompression(
                entry.compression().to_string(),
            ));
        }
        let size = entry.size();
        // zip 9: the name is fallible (non-UTF-8 containers exist) -
        // mapped like every other zip error at this door.
        let zip_name = entry.name().map_err(map_zip_error)?.into_owned();
        if size > options.max_part_size {
            return Err(PkgError::PartTooLarge {
                name: canonical_name(&zip_name).to_owned(),
                size,
                limit: options.max_part_size,
            });
        }
        declared_total = declared_total.saturating_add(size);
        if declared_total > options.max_total_uncompressed {
            return Err(PkgError::TotalTooLarge {
                total: declared_total,
                limit: options.max_total_uncompressed,
            });
        }
        out.push(RawPart {
            name: canonical_name(&zip_name).to_owned(),
            size,
            zip_name,
        });
    }
    Ok(())
}

/// Whether the part index misses `name`.
fn self_index_misses(parts: &[PartInfo], name: &str) -> bool {
    parts.iter().all(|part| part.name != name)
}

/// zip 9 speaks its own mendacious-size guard (one of the six
/// RustSec advisories this migration closes): an entry that
/// inflates past its declared uncompressed size fails the READ
/// with InvalidData BEFORE the package counters trip. The lie
/// makes the true size unknowable, so the entry is rejected under
/// the BINDING limit the package carries - the part limit when it
/// is the tighter constraint, the total budget otherwise: the
/// same typed errors the honest counters speak, the same law the
/// security suite measures (a lying part never reads).
fn map_read_error(
    errore: std::io::Error,
    name: &str,
    options: &PackageOptions,
    total: &AtomicU64,
) -> PkgError {
    if errore.kind() == std::io::ErrorKind::InvalidData
        && errore
            .to_string()
            .contains("larger than its declared uncompressed size")
    {
        let budget = options
            .max_total_uncompressed
            .saturating_sub(total.load(std::sync::atomic::Ordering::Relaxed));
        if options.max_part_size <= budget {
            PkgError::PartTooLarge {
                name: name.to_owned(),
                size: options.max_part_size + 1,
                limit: options.max_part_size,
            }
        } else {
            PkgError::TotalTooLarge {
                total: options.max_total_uncompressed + 1,
                limit: options.max_total_uncompressed,
            }
        }
    } else {
        PkgError::Io(errore)
    }
}

/// Decompress one entry to owned bytes, enforcing the anti zip-bomb
/// limits while the data flows (declared sizes can lie).
fn read_entry_limited(
    source: &mut PackageSource,
    zip_name: &str,
    name: &str,
    options: &PackageOptions,
    total: &AtomicU64,
) -> Result<Vec<u8>, PkgError> {
    match source {
        PackageSource::File(archive) => {
            read_archive_limited(archive, zip_name, name, options, total)
        }
        PackageSource::Memory(archive) => {
            read_archive_limited(archive, zip_name, name, options, total)
        }
    }
}

fn read_archive_limited<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    zip_name: &str,
    name: &str,
    options: &PackageOptions,
    total: &AtomicU64,
) -> Result<Vec<u8>, PkgError> {
    let mut entry = archive.by_name(zip_name).map_err(map_zip_error)?;
    let mut bytes = Vec::new();
    let mut chunk = [0u8; READ_CHUNK];
    let mut part_read: u64 = 0;
    loop {
        let read = entry
            .read(&mut chunk)
            .map_err(|e| map_read_error(e, name, options, total))?;
        if read == 0 {
            return Ok(bytes);
        }
        part_read += read as u64;
        if part_read > options.max_part_size {
            return Err(PkgError::PartTooLarge {
                name: name.to_owned(),
                size: part_read,
                limit: options.max_part_size,
            });
        }
        add_to_total(total, read as u64, options)?;
        bytes.extend_from_slice(&chunk[..read]);
    }
}

/// Read the next chunk of a part for a stream: skip to `position`
/// (decompress-and-discard; it counts toward this refill's per-part
/// check, so a lying part trips even while skipping), then read at
/// most `STREAM_CHUNK` new bytes (they count toward both limits).
fn read_stream_chunk<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    zip_name: &str,
    name: &str,
    position: u64,
    options: &PackageOptions,
    total: &AtomicU64,
) -> Result<Vec<u8>, PkgError> {
    let mut entry = archive.by_name(zip_name).map_err(map_zip_error)?;
    let mut part_read: u64 = 0;
    let mut scratch = [0u8; 32 * 1024];
    let mut to_skip = position;
    while to_skip > 0 {
        let want = to_skip.min(scratch.len() as u64) as usize;
        let read = entry
            .read(&mut scratch[..want])
            .map_err(|e| map_read_error(e, name, options, total))?;
        if read == 0 {
            // The part ended before the position: nothing new.
            return Ok(Vec::new());
        }
        to_skip -= read as u64;
        part_read += read as u64;
        if part_read > options.max_part_size {
            return Err(PkgError::PartTooLarge {
                name: name.to_owned(),
                size: part_read,
                limit: options.max_part_size,
            });
        }
    }
    let mut chunk = vec![0u8; STREAM_CHUNK];
    let mut filled = 0;
    while filled < chunk.len() {
        let read = entry
            .read(&mut chunk[filled..])
            .map_err(|e| map_read_error(e, name, options, total))?;
        if read == 0 {
            break;
        }
        filled += read;
        part_read += read as u64;
        if part_read > options.max_part_size {
            return Err(PkgError::PartTooLarge {
                name: name.to_owned(),
                size: part_read,
                limit: options.max_part_size,
            });
        }
        add_to_total(total, read as u64, options)?;
    }
    chunk.truncate(filled);
    Ok(chunk)
}

/// Add `bytes` to the cumulative package counter, atomically, and
/// enforce the total limit. Repeated reads count again
/// (conservative, I-01 ownership rules).
fn add_to_total(total: &AtomicU64, bytes: u64, options: &PackageOptions) -> Result<(), PkgError> {
    let mut current = total.load(Ordering::Relaxed);
    loop {
        let next = current.saturating_add(bytes);
        if next > options.max_total_uncompressed {
            return Err(PkgError::TotalTooLarge {
                total: next,
                limit: options.max_total_uncompressed,
            });
        }
        match total.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return Ok(()),
            Err(actual) => current = actual,
        }
    }
}
