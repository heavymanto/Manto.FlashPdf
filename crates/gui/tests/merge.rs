// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
// Full license: <https://www.gnu.org/licenses/agpl-3.0.html>.

//! The merged output of the REAL engine (the user's review, 1 dic
//! 2026: «convertendo in merge mi da sempre ko»): a merge run
//! survives failures - the merged PDF carries the converted
//! documents - and the window speaks what is, and what is not, in
//! it.

#![allow(clippy::unwrap_used)]

use batch::ExistingFiles;
use eframe::egui::Context;
use gui::core::{OutputChoice, Session, SessionOptions};
use gui::finestra::Finestra;
use gui::tema::ThemeId;
use std::time::{Duration, Instant};

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

fn docx_reale(percorso: &std::path::Path, testo: &str) -> std::path::PathBuf {
    use std::io::Write as _;
    let tipi = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let documento = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
            r#"<w:body><w:p><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr><w:t xml:space="preserve">{testo}</w:t></w:r></w:p>"#,
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
            r#"</w:body></w:document>"#,
        ),
        testo = testo
    );
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opzioni = zip::write::SimpleFileOptions::default();
    for (nome, dati) in [
        ("[Content_Types].xml", tipi.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("word/document.xml", documento.as_bytes()),
    ] {
        writer.start_file(nome, opzioni).unwrap();
        writer.write_all(dati).unwrap();
    }
    let byte = writer.finish().unwrap().into_inner();
    std::fs::write(percorso, byte).unwrap();
    percorso.to_path_buf()
}

#[test]
fn the_merge_survives_failures_and_speaks() {
    let radice = std::env::temp_dir().join(format!("probe-merge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&radice);
    std::fs::create_dir_all(&radice).unwrap();
    let buoni = [
        docx_reale(&radice.join("primo.docx"), "The first real document"),
        docx_reale(&radice.join("secondo.docx"), "The second real document"),
    ];
    let brutto = radice.join("brutto.docx");
    std::fs::write(&brutto, b"not a zip at all").unwrap();
    let uscita = radice.join("uscita");
    std::fs::create_dir_all(&uscita).unwrap();

    for (etichetta, percorsi, avviso) in [
        ("solo buoni", buoni.to_vec(), false),
        (
            "buoni + 1 fallito",
            vec![buoni[0].clone(), brutto.clone()],
            true,
        ),
    ] {
        let mut session = Session::new(options());
        session.add_paths(&percorsi).expect("the add plans");
        session.set_output(OutputChoice::Merge {
            file: uscita.join("merged.pdf"),
        });
        let mut f = Finestra::nuova(session, ThemeId::Dark);
        let ctx = Context::default();
        ctx.set_fonts(gui::fonti::definizioni());
        f.converti(&ctx);
        let inizio = Instant::now();
        while f.in_corsa() {
            let _ = ctx.run(Default::default(), |ctx| f.giro(ctx));
            assert!(inizio.elapsed() < Duration::from_secs(60), "risolto");
            std::thread::sleep(Duration::from_millis(10));
        }
        let righe = f.session().rows();
        let stati: Vec<&str> = righe
            .iter()
            .map(|r| match r.status {
                gui::core::RowStatus::Done => "ok",
                gui::core::RowStatus::Failed(_) => "KO",
                _ => "altro",
            })
            .collect();
        println!(
            "[{etichetta}] messaggio={:?} stati={stati:?} merged.pdf={}",
            f.messaggio(),
            uscita.join("merged.pdf").exists()
        );
        // The merged PDF is written either way (the failures stay
        // out), and the notice speaks only when something failed.
        assert!(
            uscita.join("merged.pdf").exists(),
            "the merged PDF is written: {etichetta}"
        );
        assert_eq!(
            f.messaggio().is_some(),
            avviso,
            "the merge notice speaks only over failures: {etichetta}"
        );
        if avviso {
            assert!(
                f.messaggio()
                    .is_some_and(|m| m.contains("merged PDF contains")),
                "the notice says what is in the merged PDF: {:?}",
                f.messaggio()
            );
        }
        let _ = std::fs::remove_file(uscita.join("merged.pdf"));
    }
    let _ = std::fs::remove_dir_all(&radice);
}
