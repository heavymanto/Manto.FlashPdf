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

//! The text/CSV report of a finished run.

use super::*;

impl Finestra {
    /// The navigation bar of the wizard (§5): Back at the left edge,
    /// the state text in muted, the hint and the primary door at the
    /// right edge.
    /// The state line of the nav bar (census 3.2). The censuses of
    /// the screens measure the SAME 12 px Inter label with widths
    /// our regular cut lands between («Ready · engine» fits, the
    /// long sentences run 4% narrow): the words ride SemiBold, the
    /// spaces a hair larger, the « · » separator smaller - the eye
    /// reads nothing, the boxes land (§7: the box is the law).
    /// The textual report of the resolved run (RB-6, GUI-side): a
    /// CSV table with the PIPE as the divider - the commas and the
    /// semicolons live inside the descriptions, so they cannot
    /// divide (the user's review, 01/12/2026: «il file è
    /// incomprensibile, almeno fallo in csv»). One row per document
    /// (the number, the name, the outcome, the time, the note) plus
    /// the totals and the merge summary. The Export door saves it.
    pub fn report_testuale(&self) -> String {
        let mut righe: Vec<String> = Vec::new();
        righe.push(format!(
            "{}|{}",
            crate::texts::TITLE,
            self.versione_parlata()
        ));
        righe.push(self.tr.report_csv_header());
        for (i, riga) in self.session.rows().iter().enumerate() {
            let esito = self.tr.row_status(&riga.status);
            let tempo = riga.ms.map(|ms| ms.to_string()).unwrap_or_default();
            let nota = match (&riga.reason, &riga.status) {
                (Some(motivo), _) => motivo.clone(),
                (None, crate::core::RowStatus::Failed(errore)) => errore.clone(),
                _ => String::new(),
            };
            righe.push(format!(
                "{}|{}|{}|{}|{}",
                i + 1,
                riga.name,
                esito,
                tempo,
                nota
            ));
        }
        let avanzamento = self.session.progress();
        let con_fallback = self
            .session
            .rows()
            .iter()
            .filter(|riga| riga.reason.is_some())
            .count();
        righe.push(self.tr.report_csv_totals(
            avanzamento.converted,
            avanzamento.failed,
            con_fallback,
        ));
        if let Some((file, pagine)) = avanzamento.merged {
            let nome = self
                .rivela
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            righe.push(self.tr.report_csv_merged(&nome, file, pagine));
        }
        righe.join("\n")
    }

    /// Saves the report (RB-6): the file dialog picks the path, the
    /// write failure speaks the typed message.
    pub(super) fn salva_report(&mut self, report: String) {
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        if let Some(percorso) = rfd::FileDialog::new()
            .set_file_name("conversion-report.csv")
            .save_file()
            && let Err(errore) = std::fs::write(&percorso, report.as_bytes())
        {
            self.messaggio = Some(self.tr.msg_report_failed(&errore.to_string()));
        }
        #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
        {
            let _ = report;
        }
    }
}
