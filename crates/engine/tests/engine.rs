// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of the engine contract (task T13, interface I-08):
//! the single-document orchestration with shared resources (font
//! store and shaper built once in `Engine::new`), the typed error
//! wrapping, the informative fallback decision and the `compose`
//! surface the batch merge consumes.
//!
//! RED stage: compile-time. The `engine` contract types do not
//! exist yet (E0432).
//!
//! Hermetic by construction: the font store sees only the fixture
//! directory (no system fonts, no bundle), so the whole suite runs
//! in milliseconds and never depends on the machine.

mod support;

use docx_model::Feature;
use engine::{Engine, EngineOptions, FallbackDecision};
use pdf_out::render;

use support::{TempDir, font_config, write_docx, write_docx_with_body, write_probe_font};

/// A ready-to-use fixture directory: the probe font plus one docx.
fn fixture(tag: &str, paragraphs: &[&str]) -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let docx = write_docx(&dir, "input.docx", paragraphs);
    (dir, docx)
}

/// An engine over the fixture directory.
fn engine(dir: &TempDir) -> Engine {
    let options = EngineOptions {
        fonts: font_config(dir),
    };
    Engine::new(&options).expect("the hermetic engine builds")
}

#[test]
fn a_minimal_docx_converts_to_a_pdf_without_fallback() {
    let (dir, docx) = fixture("minimal", &["Hello world"]);
    let engine = engine(&dir);

    let conversion = engine.convert(&docx).expect("the fixture converts");
    assert!(
        conversion.pdf.starts_with(b"%PDF-"),
        "the output must be a PDF"
    );
    assert!(
        conversion.pdf.ends_with(b"%%EOF"),
        "the PDF must be complete"
    );
    assert_eq!(
        conversion.decision,
        FallbackDecision::Convert,
        "a text-only document stays with MantoConvertPdf"
    );
}

#[test]
fn converting_the_same_document_twice_gives_identical_bytes() {
    let (dir, docx) = fixture("twice", &["Hello world"]);
    let engine = engine(&dir);

    let first = engine.convert(&docx).expect("first conversion");
    let second = engine.convert(&docx).expect("second conversion");
    assert_eq!(
        first.pdf, second.pdf,
        "reuse must not leak state between calls"
    );
}

#[test]
fn reuse_across_documents_does_not_change_the_bytes() {
    let (dir, docx) = fixture("across", &["Hello world"]);
    let other = write_docx(&dir, "other.docx", &["Second file"]);
    let engine = engine(&dir);

    let before = engine.convert(&docx).expect("a before b");
    engine.convert(&other).expect("b between the two");
    let after = engine.convert(&docx).expect("a after b");
    assert_eq!(
        before.pdf, after.pdf,
        "converting another document must not change this one"
    );
}

#[test]
fn convert_is_the_render_of_compose() {
    let (dir, docx) = fixture("parity", &["Hello world"]);
    let engine = engine(&dir);

    let composed = engine.compose(&docx).expect("the fixture composes");
    let rendered = render(&composed.document).expect("the composition renders");
    let conversion = engine.convert(&docx).expect("the fixture converts");
    assert_eq!(
        conversion.pdf, rendered,
        "convert must be exactly render(compose(doc))"
    );
    assert_eq!(conversion.decision, composed.decision);
    assert!(
        !composed.document.pages.is_empty(),
        "the fixture must paginate to at least one page"
    );
}

#[test]
fn a_missing_file_is_a_typed_io_error() {
    let dir = TempDir::new("missing");
    write_probe_font(&dir);
    let engine = engine(&dir);

    let missing = dir.path().join("nope.docx");
    let error = engine.convert(&missing).expect_err("a missing file fails");
    assert!(
        matches!(error, engine::EngineError::Io(_)),
        "the missing path must surface as Io, got {error:?}"
    );
}

#[test]
fn a_corrupt_package_is_a_typed_open_error() {
    let dir = TempDir::new("corrupt");
    write_probe_font(&dir);
    let engine = engine(&dir);

    let corrupt = dir.write("corrupt.docx", b"not a zip at all");
    let error = engine.convert(&corrupt).expect_err("a corrupt file fails");
    assert!(
        matches!(error, engine::EngineError::Open(_)),
        "the corrupt package must surface as Open, got {error:?}"
    );
}

#[test]
fn an_unsupported_feature_recommends_the_fallback() {
    let dir = TempDir::new("table");
    write_probe_font(&dir);
    let docx = write_docx_with_body(&dir, "table.docx", support::TABLE_BODY);
    let engine = engine(&dir);

    let conversion = engine.convert(&docx).expect("the document still converts");
    let FallbackDecision::Fallback(reasons) = conversion.decision else {
        panic!("a table must recommend the fallback");
    };
    assert!(
        reasons
            .iter()
            .any(|reason| reason.feature == Feature::Table),
        "the reasons must name the table, got {reasons:?}"
    );
}

#[test]
fn a_parsed_table_keeps_the_honest_fallback_from_the_walk() {
    // T17a (campaign "50 uguali"): an in-vocabulary table is parsed
    // into the model, so the parser no longer reports it - but the
    // walk cannot render it until T17e. The double threshold (I-02
    // decision 2) stays honest: the walk owns the reason, at the
    // block location (the parser's note would say "body").
    let dir = TempDir::new("table-walk");
    write_probe_font(&dir);
    let docx = write_docx_with_body(&dir, "table.docx", support::GRID_TABLE_BODY);
    let engine = engine(&dir);

    let conversion = engine.convert(&docx).expect("the document still converts");
    let FallbackDecision::Fallback(reasons) = conversion.decision else {
        panic!("an unrendered table must recommend the fallback");
    };
    assert!(
        reasons
            .iter()
            .any(|reason| reason.feature == Feature::Table && reason.location == "body[1]"),
        "the walk must own the table reason at its block, got {reasons:?}"
    );
}

#[test]
fn the_engine_is_send_and_sync() {
    // I-08 Q12: rayon at T14 shares one engine across threads, so
    // the type must be `Send + Sync` once and forever.
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Engine>();
}
