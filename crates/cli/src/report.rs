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

//! The JSON report of the batch form (I-12 Q5): serialized with
//! serde_json (ADR-0008), paths relative to the batch anchor. The
//! shape is decided here - `cli` composes the value, serde_json
//! only serializes it - and it is deterministic modulo the `ms`
//! field (I-12 errata, 11 Nov 2026): no timestamps, rows in plan
//! order, the same batch produces the same report.

use std::path::Path;

use batch::{BatchReport, FileStatus};
use engine::FallbackDecision;
use serde_json::{Map, Value, json};

/// Writes the report of one batch run, its paths relative to
/// `anchor`. The parent directory is created on demand, like every
/// output of the CLI.
pub fn write(path: &Path, outcome: &BatchReport, anchor: &Path) -> std::io::Result<()> {
    let value = build(outcome, anchor);
    let text = serde_json::to_string_pretty(&value)
        .expect("the report value is plain JSON data (no non-string keys, no cycles)");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)
}

/// Builds the report value (Q5): totals, the optional merge
/// summary, one row per entry in plan order.
fn build(outcome: &BatchReport, anchor: &Path) -> Value {
    let mut converted = 0u64;
    let mut failed = 0u64;
    let mut skipped = 0u64;
    let mut pages = 0u64;
    let mut rows = Vec::with_capacity(outcome.rows.len());
    for row in &outcome.rows {
        let mut object = Map::new();
        object.insert("file".into(), json!(relative(&row.input, anchor)));
        match &row.status {
            FileStatus::Converted {
                pages: row_pages,
                ms,
            } => {
                converted += 1;
                pages += u64::try_from(*row_pages).unwrap_or(u64::MAX);
                object.insert("status".into(), json!("converted"));
                object.insert("pages".into(), json!(row_pages));
                object.insert("ms".into(), json!(u64::try_from(*ms).unwrap_or(u64::MAX)));
                // The decision travels only with a conversion: a
                // failed or skipped row composed nothing (I-12 Q5).
                match &row.decision {
                    FallbackDecision::Convert => {
                        object.insert("decision".into(), json!("convert"));
                    }
                    FallbackDecision::Fallback(reasons) => {
                        object.insert("decision".into(), json!("fallback"));
                        object.insert(
                            "reasons".into(),
                            Value::Array(
                                reasons
                                    .iter()
                                    .map(|reason| {
                                        json!({
                                            "feature": feature_name(&reason.feature),
                                            "location": reason.location,
                                        })
                                    })
                                    .collect(),
                            ),
                        );
                    }
                }
            }
            FileStatus::Failed(message) => {
                failed += 1;
                object.insert("status".into(), json!("failed"));
                object.insert("error".into(), json!(message));
            }
            FileStatus::Skipped => {
                skipped += 1;
                object.insert("status".into(), json!("skipped"));
            }
            FileStatus::Planned => {
                object.insert("status".into(), json!("planned"));
            }
        }
        rows.push(Value::Object(object));
    }
    let mut value = Map::new();
    value.insert("total".into(), json!(outcome.rows.len()));
    value.insert("converted".into(), json!(converted));
    value.insert("failed".into(), json!(failed));
    value.insert("skipped".into(), json!(skipped));
    value.insert("pages".into(), json!(pages));
    if let Some(merged) = &outcome.merged {
        value.insert(
            "merged".into(),
            json!({
                "file": relative(&merged.file, anchor),
                "pages": merged.pages,
            }),
        );
    }
    value.insert("rows".into(), Value::Array(rows));
    Value::Object(value)
}

/// The report path of one file: relative to the anchor when it
/// strips cleanly, verbatim otherwise (I-12 Q5).
fn relative(path: &Path, anchor: &Path) -> String {
    path.strip_prefix(anchor)
        .map(|stripped| stripped.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

/// The feature name in the report (I-12 Q5): the I-02 variant
/// name, with `Other` carrying its raw name between parentheses
/// (e.g. `Other(w:docGrid)`).
fn feature_name(feature: &docx_model::Feature) -> String {
    use docx_model::Feature;
    match feature {
        Feature::MultiColumn => "MultiColumn".to_owned(),
        Feature::AnchoredImage => "AnchoredImage".to_owned(),
        Feature::TextBox => "TextBox".to_owned(),
        Feature::Field => "Field".to_owned(),
        Feature::Footnote => "Footnote".to_owned(),
        Feature::Endnote => "Endnote".to_owned(),
        Feature::Comment => "Comment".to_owned(),
        Feature::Table => "Table".to_owned(),
        Feature::Numbering => "Numbering".to_owned(),
        Feature::Other(name) => format!("Other({name})"),
        // `Feature` is non-exhaustive (I-02): a variant this CLI
        // does not know yet reports under its Debug name, which
        // stays deterministic, until this match grows with it.
        _ => format!("{feature:?}"),
    }
}
