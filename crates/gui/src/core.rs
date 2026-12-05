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

//! Strato 1 di I-13: la sessione GUI, pura e thread-agnostic. Non
//! conosce nwg, non converte, non scopre da sola: pianifica attraverso
//! `batch::plan` (I-09), piega gli eventi di `batch::run` in righe di
//! presentazione e tiene la linea di stato che la shell scolpisce
//! nella status bar. Il guscio (stadio 3) possiede l'`Engine` su un
//! thread worker e marshalla gli eventi: qui si arriva solo con il
//! canale.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use batch::{
    BatchError, BatchEvent, BatchOptions, BatchPlan, BatchReport, ExistingFiles, InputSpec,
    OutputMode, Pattern,
};
use docx_model::Feature;
use engine::FallbackDecision;

/// The session configuration: how folder adds discover and how
/// collisions are treated by default. Fixed at construction, replaced
/// as a whole by [`Session::set_options`] - the options shape FUTURE
/// adds only, they never replan what is already in the session.
#[derive(Debug, Clone)]
pub struct SessionOptions {
    /// Optional name filter (`*` / `?`, I-09 Q7) for folder adds.
    pub pattern: Option<String>,
    /// Whether folder adds walk subdirectories.
    pub recursive: bool,
    /// The collision policy of the default separate output.
    pub existing: ExistingFiles,
}

/// The output side of the session (I-13 `set_output`).
#[derive(Debug, Clone)]
pub enum OutputChoice {
    /// One PDF per document, in this directory, with this collision
    /// policy.
    Separate {
        /// The output directory.
        dir: PathBuf,
        /// What to do with an existing output.
        existing: ExistingFiles,
    },
    /// All the documents fused into one PDF, in plan order.
    Merge {
        /// The merged PDF path.
        file: PathBuf,
    },
}

/// Failures of the session (typed, never a panic): the two planning
/// errors of the batch, wrapped (I-13).
#[derive(Debug)]
pub enum GuiError {
    /// The input root does not exist, is not a directory, or cannot
    /// be walked (I-09: the path, not a message).
    InvalidRoot(PathBuf),
    /// The name pattern is not valid. The message names the pattern.
    InvalidPattern(String),
}

/// The status of one row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowStatus {
    /// In the plan, not touched yet.
    Pending,
    /// The conversion of this entry started.
    Working,
    /// Converted (its PDF is written, or staged for the merge).
    Done,
    /// The conversion failed; the message names the cause.
    Failed(String),
    /// A planned skip was honored.
    Skipped,
}

/// The column a sorting speaks (Sprint B, the user's voice of the 4
/// dic: «mettere l'ordinamento su tutte le colonne»): every data
/// column of both tables answers the header click with the same
/// three-state cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chiave {
    /// The row position: ascending is the current order, descending
    /// reverses it.
    Posizione,
    /// The file name, natural (doc-2 before doc-10).
    Nome,
    /// The parent directory.
    Cartella,
    /// The byte size at add time.
    Dimensione,
    /// The run state (grouped: queued, converting, done, failed,
    /// skipped).
    Stato,
    /// The wall-clock conversion time.
    Tempo,
    /// The fallback reasons.
    Motivo,
}

/// The rank of a status for the Stato sorting: the groups read in
/// the order the run tells them - what waits, what works, what is
/// done, what failed, what was skipped.
fn rango_stato(stato: &RowStatus) -> u8 {
    match stato {
        RowStatus::Pending => 0,
        RowStatus::Working => 1,
        RowStatus::Done => 2,
        RowStatus::Failed(_) => 3,
        RowStatus::Skipped => 4,
    }
}

/// The state of the status line (T15l): what the theme colors follow.
/// A failure outranks everything, the stale hint speaks before any
/// failure, green otherwise - the D5 law as a state, so the palette
/// of the live theme can map it to a color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusState {
    /// Everything went well (or nothing happened yet).
    Ok,
    /// The filter is staler than the view.
    Stale,
    /// At least one row failed.
    Failed,
}

/// One row of presentation (I-13 `Row`): the values the list view
/// reads at every repaint, already formatted for the view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The file name of the input document.
    pub name: String,
    /// What happened to it.
    pub status: RowStatus,
    /// The formatted fallback reasons (same source as the CLI
    /// report: `Feature@location`, comma separated), when the
    /// conversion recommends LibreOffice.
    pub reason: Option<String>,
    /// The wall-clock conversion time.
    pub ms: Option<u128>,
    /// The byte size of the input at add time (UX05 §5.2: the Size
    /// column of the review). `None` when the file could not be
    /// measured (it vanished between the drop and the read).
    pub size: Option<u64>,
    /// The add sequence (Sprint B): rows keep the number of their
    /// arrival, so the third state of the name sorting - and the
    /// survivor order of a refresh - can return to the order the
    /// documents actually came in.
    pub seq: u64,
}

/// The state of the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RunState {
    /// No run yet (or a fresh session).
    #[default]
    Idle,
    /// A run is applying events - converting, or fusing the merge.
    Running,
    /// The run is over (failures included: they are rows).
    Finished,
}

/// The overall advancement of the session (I-13 `progress`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    /// The state of the run.
    pub state: RunState,
    /// How many entries are resolved (converted, failed or skipped).
    pub done: usize,
    /// How many entries the plan carries.
    pub total: usize,
    /// How many entries converted.
    pub converted: usize,
    /// How many entries failed.
    pub failed: usize,
    /// How many entries were skipped.
    pub skipped: usize,
    /// The summed page count of the converted documents.
    pub pages: usize,
    /// The merge summary once the merged PDF is written: (files, pages).
    pub merged: Option<(usize, usize)>,
}

/// The session GUI, pure and thread-agnostic (I-13 strato 1). It
/// lives on the thread that owns the window; the worker never touches
/// it - the events travel through the marshalling channel and arrive
/// here one by one.
/// One added input (T15d): a file chosen by hand never re-scans; a
/// folder keeps its discovery snapshot and the filter it was scanned
/// with, so a refresh can rebuild its rows under the current view.
#[derive(Debug)]
enum Input {
    File(PathBuf),
    Folder {
        root: PathBuf,
        /// The discovered documents, in plan order.
        files: Vec<PathBuf>,
        /// The pattern/recursive pair this snapshot was scanned with.
        key: DiscoveryKey,
    },
}

/// The natural order of file names (Sprint B, the name sorting):
/// digit runs compare as numbers - «doc-2» before «doc-10» - and
/// everything else compares case-insensitively. Stable for equals.
fn confronto_naturale(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                if x.is_ascii_digit() && y.is_ascii_digit() {
                    let na: String = ia.by_ref().take_while(|c| c.is_ascii_digit()).collect();
                    let nb: String = ib.by_ref().take_while(|c| c.is_ascii_digit()).collect();
                    let ordine = na
                        .trim_start_matches('0')
                        .len()
                        .cmp(&nb.trim_start_matches('0').len())
                        .then_with(|| na.trim_start_matches('0').cmp(nb.trim_start_matches('0')))
                        .then_with(|| na.len().cmp(&nb.len()));
                    if ordine != Ordering::Equal {
                        return ordine;
                    }
                } else {
                    let x = x.to_lowercase().next().unwrap_or(x);
                    let y = y.to_lowercase().next().unwrap_or(y);
                    if x != y {
                        return x.cmp(&y);
                    }
                    ia.next();
                    ib.next();
                }
            }
        }
    }
}

/// The discovery-relevant options: the skip policy never changes the
/// file set, only these two do.
type DiscoveryKey = (Option<String>, bool);

pub struct Session {
    options: SessionOptions,
    /// The inputs in add order, verbatim (I-09 `Files` semantics:
    /// duplicates included, the drop order is the merge order).
    inputs: Vec<Input>,
    /// The paths behind the rows, always parallel to `rows` (the row
    /// itself only carries the file name; the path is what survives
    /// a refresh).
    row_paths: Vec<PathBuf>,
    /// The chosen output; `None` until the first add anchors the
    /// default separate output at the first input's parent.
    output: Option<OutputChoice>,
    /// The plan snapshot the shell runs (`batch::run`).
    plan: Option<BatchPlan>,
    rows: Vec<Row>,
    progress: Progress,
    /// The status bar line of the last event.
    line: String,
    /// The elapsed time of the last run, measured by the shell
    /// (click to resolution) and folded into the summary line
    /// (T15e D10). Reset by `start_run`.
    elapsed_ms: Option<u64>,
    /// The language the status lines speak (T15k): English by
    /// default, swapped by the shell when the user picks one.
    texts: crate::texts::Catalog,
    /// The next add sequence (Sprint B): every row keeps the number
    /// of its arrival.
    prossimo_seq: u64,
}

impl Session {
    /// Builds the session over the given options.
    pub fn new(options: SessionOptions) -> Session {
        Session {
            options,
            inputs: Vec::new(),
            row_paths: Vec::new(),
            output: None,
            plan: None,
            rows: Vec::new(),
            progress: Progress::default(),
            line: String::new(),
            elapsed_ms: None,
            texts: crate::texts::Catalog::default(),
            prossimo_seq: 0,
        }
    }

    /// Empties the list (§8.3, the New batch door): every input, row
    /// and plan goes, the output choice goes with it (the next add
    /// re-anchors it), the progress returns to idle. The options stay
    /// - they shape the NEXT adds.
    pub fn svuota(&mut self) {
        self.inputs.clear();
        self.row_paths.clear();
        self.rows.clear();
        self.plan = None;
        self.output = None;
        self.progress = Progress::default();
        self.line = String::new();
        self.elapsed_ms = None;
    }

    /// Adds paths (files and/or folders): `.docx` files become rows,
    /// folders are discovered through `batch::plan` with the current
    /// options, anything else is not a document and is ignored. A
    /// missing path is a typed `InvalidRoot`. The add is atomic: an
    /// error leaves the session exactly as it was.
    pub fn add_paths(&mut self, paths: &[PathBuf]) -> Result<(), GuiError> {
        let key = self.discovery_key();
        let mut collected: Vec<Input> = Vec::new();
        for path in paths {
            if path.is_dir() {
                let files = self.discover(path)?;
                collected.push(Input::Folder {
                    root: path.clone(),
                    files,
                    key: key.clone(),
                });
            } else if path.is_file() {
                if is_docx(path) {
                    collected.push(Input::File(path.clone()));
                }
            } else {
                // Neither a file nor a directory: it does not exist.
                return Err(GuiError::InvalidRoot(path.clone()));
            }
        }
        self.inputs.extend(collected);
        self.rebuild_rows();
        self.rebuild();
        Ok(())
    }

    /// Chooses the output: separate PDFs (with collision policy) or
    /// the one merged PDF. Replaces the default.
    pub fn set_output(&mut self, output: OutputChoice) {
        self.output = Some(output);
        self.rebuild();
    }

    /// Swaps the language of the status lines (T15k): English by
    /// default, Italian (or back) when the user picks. The idle and
    /// summary lines re-derive on read, so they re-speak at once; a
    /// line mid-run keeps the old language until the next event - it
    /// is transient and the next event speaks anew.
    pub fn set_language(&mut self, lang: crate::lang::Lang) {
        self.texts = crate::texts::Catalog::new(lang);
    }

    /// The current output, if the session has one.
    pub fn output(&self) -> Option<&OutputChoice> {
        self.output.as_ref()
    }

    /// The default anchoring folder of the session (RB-1): the parent
    /// of the FIRST row - the same law `rebuild` speaks for a
    /// separate output when nothing was chosen yet. The merge door
    /// anchors its `merged.pdf` here when the user never picked a
    /// destination (a RELATIVE path would land in the working
    /// directory of the process - the user's report, 1 dic 2026:
    /// «convertendo in merge mi da sempre ko»).
    pub fn dir_predefinita(&self) -> Option<PathBuf> {
        self.row_paths
            .first()
            .and_then(|p| p.parent())
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(|p| p.to_owned())
    }

    /// Replaces the options. They shape the next discoveries; the
    /// folder rows already in the session follow them at the next
    /// [`Session::refresh`] (the filter is a view, not a gate).
    pub fn set_options(&mut self, options: SessionOptions) {
        self.options = options;
    }

    /// The options the session currently wears (the doors read them
    /// back - the tests ask the subfolders flag through the Finestra
    /// door).
    pub fn options(&self) -> SessionOptions {
        self.options.clone()
    }

    /// True when some folder row was scanned with a different
    /// pattern/recursion than the current options: the view is
    /// staler than the filter asks for, a refresh catches up.
    pub fn is_stale(&self) -> bool {
        let key = self.discovery_key();
        self.inputs
            .iter()
            .any(|input| matches!(input, Input::Folder { key: k, .. } if *k != key))
    }

    /// Re-scans every folder entry with the current options and
    /// rebuilds its rows (T15d: the filter as a view). Files added
    /// by hand never re-scan; a row whose file survives the new scan
    /// keeps its outcome. The refresh is atomic: a typed error (an
    /// invalid pattern, a vanished folder) leaves the session
    /// exactly as it was.
    pub fn refresh(&mut self) -> Result<(), GuiError> {
        let key = self.discovery_key();
        let mut scans: Vec<(usize, Vec<PathBuf>)> = Vec::new();
        for (index, input) in self.inputs.iter().enumerate() {
            if let Input::Folder { root, .. } = input {
                scans.push((index, self.discover(root)?));
            }
        }
        for (index, files) in scans {
            if let Input::Folder {
                files: slot,
                key: slot_key,
                ..
            } = &mut self.inputs[index]
            {
                *slot = files;
                *slot_key = key.clone();
            }
        }
        self.rebuild_rows();
        self.rebuild();
        Ok(())
    }

    /// The plan snapshot the shell runs, in execution order.
    pub fn plan(&self) -> Option<&BatchPlan> {
        self.plan.as_ref()
    }

    /// Starts a new run on the same session: every counter, row and
    /// the merge summary start over (the plan stays). The shell
    /// calls this on the convert click - a session can serve
    /// consecutive runs (a separate one, then a merge).
    pub fn start_run(&mut self) {
        self.progress = Progress {
            total: self.rows.len(),
            ..Progress::default()
        };
        for row in &mut self.rows {
            row.status = RowStatus::Pending;
            row.reason = None;
            row.ms = None;
        }
        self.line = String::new();
        self.elapsed_ms = None;
    }

    /// Records the elapsed time of the run (T15e D10): the shell
    /// measures it (convert click to resolution) and hands it over;
    /// the summary line folds it in as Italian seconds.
    pub fn set_run_elapsed(&mut self, ms: u64) {
        self.elapsed_ms = Some(ms);
    }

    /// Applies one batch event (I-09 `BatchEvent`) to the
    /// presentation. Events outside the plan change nothing: the
    /// coordinator emits in plan order, an out-of-range index is a
    /// shell bug that must not corrupt the session.
    pub fn apply(&mut self, event: BatchEvent) {
        match event {
            BatchEvent::Started { index, input, .. } => {
                if index >= self.rows.len() {
                    return;
                }
                self.progress.state = RunState::Running;
                self.rows[index].status = RowStatus::Working;
                self.line =
                    self.texts
                        .status_converting(index + 1, self.rows.len(), &file_name(&input));
            }
            BatchEvent::Converted { index, pages, ms } => {
                if index >= self.rows.len() {
                    return;
                }
                self.progress.state = RunState::Running;
                self.rows[index].status = RowStatus::Done;
                self.rows[index].ms = Some(ms);
                self.progress.done += 1;
                self.progress.converted += 1;
                self.progress.pages += pages;
                self.line = self.texts.status_converted(
                    index + 1,
                    self.rows.len(),
                    &self.rows[index].name,
                    pages,
                    ms,
                );
                self.close_if_complete();
            }
            BatchEvent::Failed { index, error } => {
                if index >= self.rows.len() {
                    return;
                }
                self.progress.state = RunState::Running;
                self.rows[index].status = RowStatus::Failed(error.to_string());
                self.progress.done += 1;
                self.progress.failed += 1;
                self.line = self.texts.status_failed(
                    index + 1,
                    self.rows.len(),
                    &self.rows[index].name,
                    &error.to_string(),
                );
                self.close_if_complete();
            }
            BatchEvent::Skipped { index } => {
                if index >= self.rows.len() {
                    return;
                }
                self.progress.state = RunState::Running;
                self.rows[index].status = RowStatus::Skipped;
                self.progress.done += 1;
                self.progress.skipped += 1;
                self.line =
                    self.texts
                        .status_skipped(index + 1, self.rows.len(), &self.rows[index].name);
                self.close_if_complete();
            }
            BatchEvent::Merged { files, pages } => {
                // A merge only closes a run in flight.
                if self.progress.state != RunState::Running {
                    return;
                }
                self.progress.merged = Some((files, pages));
                self.progress.state = RunState::Finished;
                self.line = String::new();
            }
        }
    }

    /// Applies the run report (I-09 `BatchReport`): it carries the
    /// fallback decisions the events do not, and it closes a run that
    /// never saw a `Merged` event (a merge with nothing to fuse).
    pub fn apply_report(&mut self, report: &BatchReport) {
        for file_report in &report.rows {
            let Some(reason) = reason_text(&file_report.decision) else {
                continue;
            };
            if let Some(index) = self.row_paths.iter().position(|p| *p == file_report.input) {
                self.rows[index].reason = Some(reason);
            }
        }
        if self.progress.state == RunState::Running {
            self.progress.state = RunState::Finished;
        }
    }

    /// The current rows, one per file of the plan.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The mockup NRT only: sets the fallback reason of a row by
    /// index. The census of screen 04 measures the fallback panel
    /// DURING a run, but the batch only reports the reasons at the
    /// end (RB-4 in RICHIESTE-BACKEND.md) - the fixture simulates
    /// what the live events will carry.
    #[cfg(feature = "mockup")]
    pub fn fissa_reason(&mut self, indice: usize, reason: &str) {
        if let Some(riga) = self.rows.get_mut(indice) {
            riga.reason = Some(reason.to_owned());
        }
    }

    /// The overall advancement and the state of the run.
    pub fn progress(&self) -> Progress {
        self.progress
    }

    /// The status bar line: what the run is doing, always. The shell
    /// carves it at every repaint - the whole sentence is decided
    /// here, never in the window. A stale filter (T15d D3) tints the
    /// line with the refresh hint whenever no run is in flight.
    pub fn status_text(&self) -> String {
        let mut text = match self.progress.state {
            RunState::Idle => {
                if self.rows.is_empty() {
                    self.texts.status_ready().to_owned()
                } else {
                    self.texts.status_queued(self.rows.len())
                }
            }
            RunState::Running => {
                if self.fusing() {
                    self.texts.status_fusing().to_owned()
                } else {
                    self.line.clone()
                }
            }
            RunState::Finished => {
                let progress = &self.progress;
                let mut text =
                    self.texts
                        .status_done(progress.converted, progress.failed, progress.skipped);
                if progress.pages > 0 {
                    text.push_str(" - ");
                    text.push_str(&self.texts.status_pages(progress.pages));
                }
                if let Some((files, pages)) = progress.merged {
                    text.push_str(" - ");
                    text.push_str(&self.texts.status_merged(files, pages));
                }
                if let Some(ms) = self.elapsed_ms {
                    text.push_str(" - ");
                    text.push_str(&self.texts.status_in_elapsed(ms));
                }
                text
            }
        };
        if self.progress.state != RunState::Running && self.is_stale() {
            text.push_str(self.texts.status_stale_suffix());
        }
        text
    }

    /// The state the status line is in (T15d D5, restated as a state
    /// for T15l): a failure outranks everything, the stale hint
    /// speaks before any failure, green otherwise. The theme maps
    /// this state to the color of its palette.
    pub fn status_state(&self) -> StatusState {
        if self
            .rows
            .iter()
            .any(|row| matches!(row.status, RowStatus::Failed(_)))
        {
            StatusState::Failed
        } else if self.is_stale() {
            StatusState::Stale
        } else {
            StatusState::Ok
        }
    }

    /// The merge phase: every entry resolved, a merge output, no
    /// `Merged` event yet.
    fn fusing(&self) -> bool {
        self.progress.done == self.progress.total
            && self.progress.total > 0
            && self.progress.merged.is_none()
            && matches!(self.output, Some(OutputChoice::Merge { .. }))
    }

    /// A separate-files run finishes on its last resolution; a merge
    /// keeps running until the `Merged` event (the fusing phase is
    /// visible in the status line).
    fn close_if_complete(&mut self) {
        if self.progress.done == self.progress.total && !self.fusing() {
            self.progress.state = RunState::Finished;
        }
    }

    /// Discovers the `.docx` documents of a folder through the batch
    /// planner (I-09 discovery: lexicographic, pattern, recursion).
    /// The output mode here is a discovery-only placeholder: the
    /// session plan is rebuilt with the real output afterwards.
    fn discover(&self, root: &Path) -> Result<Vec<PathBuf>, GuiError> {
        let pattern = match &self.options.pattern {
            Some(raw) => Some(Pattern::new(raw).map_err(map_error)?),
            None => None,
        };
        let options = BatchOptions {
            input: InputSpec::Directory {
                root: root.to_owned(),
                pattern,
                recursive: self.options.recursive,
            },
            output: OutputMode::SeparateFiles {
                dir: root.to_owned(),
            },
            existing: self.options.existing,
            dry_run: true,
        };
        let plan = batch::plan(&options).map_err(map_error)?;
        Ok(plan.entries.into_iter().map(|entry| entry.input).collect())
    }

    /// Rebuilds the plan snapshot: the inputs in add order through
    /// the batch planner, with the chosen output. The first add also
    /// anchors the default output at the first input's parent.
    fn rebuild(&mut self) {
        self.progress.total = self.rows.len();
        if self.row_paths.is_empty() {
            self.plan = None;
            return;
        }
        if self.output.is_none() {
            let dir = self
                .row_paths
                .first()
                .and_then(|p| p.parent())
                .map(|p| p.to_owned())
                .unwrap_or_default();
            self.output = Some(OutputChoice::Separate {
                dir,
                existing: self.options.existing,
            });
        }
        let existing = match self.output.as_ref().expect("an output exists here") {
            OutputChoice::Separate { existing, .. } => *existing,
            OutputChoice::Merge { .. } => self.options.existing,
        };
        let output_mode = match self.output.as_ref().expect("an output exists here") {
            OutputChoice::Separate { dir, .. } => OutputMode::SeparateFiles { dir: dir.clone() },
            OutputChoice::Merge { file } => OutputMode::Merge { file: file.clone() },
        };
        let options = BatchOptions {
            input: InputSpec::Files(self.row_paths.clone()),
            output: output_mode,
            existing,
            dry_run: false,
        };
        // `discover` on an explicit file list is verbatim (I-09): the
        // planner cannot fail here, but a dropped plan is honest -
        // the shell would refuse to start a session without one.
        self.plan = batch::plan(&options).ok();
    }

    /// Rebuilds the rows (and their paths, parallel) from the
    /// inputs; a row whose file was already there at the same path
    /// keeps its outcome, reason and time (T15d: a refresh narrows
    /// the view, it never erases what already converted). Sprint B:
    /// the SURVIVORS keep their current relative order (a sort or a
    /// drag survives an add and a refresh) and the new files append
    /// in input order - for a session nobody reordered this is
    /// exactly the old input order, so nothing changes for the
    /// flows that never speak the new laws.
    fn rebuild_rows(&mut self) {
        let mut kept: HashMap<PathBuf, Row> = HashMap::new();
        // The current order, captured BEFORE the drain empties it.
        let precedenti: Vec<PathBuf> = self.row_paths.clone();
        for (path, row) in self.row_paths.drain(..).zip(self.rows.drain(..)) {
            kept.entry(path).or_insert(row);
        }
        // How many rows each path NEEDS: one per input occurrence,
        // duplicates included (I-09: two inputs of the same path are
        // two rows).
        let mut richiesti: HashMap<PathBuf, usize> = HashMap::new();
        for input in &self.inputs {
            match input {
                Input::File(path) => *richiesti.entry(path.clone()).or_insert(0) += 1,
                Input::Folder { files, .. } => {
                    for path in files {
                        *richiesti.entry(path.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
        // The survivors first, in the order they sit in now (Sprint
        // B: a sort or a drag survives an add and a refresh),
        // consuming the required count of their path.
        let mut order: Vec<PathBuf> = Vec::new();
        for path in precedenti {
            if let Some(n) = richiesti.get_mut(&path)
                && *n > 0
            {
                *n -= 1;
                order.push(path);
            }
        }
        // Then the remaining required occurrences, in input order.
        for input in &self.inputs {
            match input {
                Input::File(path) => {
                    if let Some(n) = richiesti.get_mut(path)
                        && *n > 0
                    {
                        *n -= 1;
                        order.push(path.clone());
                    }
                }
                Input::Folder { files, .. } => {
                    for path in files {
                        if let Some(n) = richiesti.get_mut(path)
                            && *n > 0
                        {
                            *n -= 1;
                            order.push(path.clone());
                        }
                    }
                }
            }
        }
        for path in &order {
            self.push_row(path, &mut kept);
        }
    }

    /// One row for one path, reusing the kept outcome when the path
    /// survives the rebuild.
    fn push_row(&mut self, path: &Path, kept: &mut HashMap<PathBuf, Row>) {
        let row = kept.remove(path).unwrap_or_else(|| Row {
            name: file_name(path),
            status: RowStatus::Pending,
            reason: None,
            ms: None,
            size: std::fs::metadata(path).map(|m| m.len()).ok(),
            seq: {
                let n = self.prossimo_seq;
                self.prossimo_seq += 1;
                n
            },
        });
        self.rows.push(row);
        self.row_paths.push(path.to_owned());
    }

    /// Moves the row at `da` to position `a` (Sprint B, the drag):
    /// the row leaves its place and lands BEFORE the row that sits
    /// at `a` after the removal - the drag's insertion line says
    /// exactly that. The plan rebuilds on the new order: with One
    /// merged PDF the list order IS the page order.
    pub fn riordina(&mut self, da: usize, a: usize) {
        if da >= self.rows.len() || a > self.rows.len() || da == a {
            return;
        }
        let riga = self.rows.remove(da);
        let percorso = self.row_paths.remove(da);
        let fine = if a > da { a - 1 } else { a };
        self.rows.insert(fine.min(self.rows.len()), riga);
        self.row_paths
            .insert(fine.min(self.row_paths.len()), percorso);
        self.rebuild();
    }

    /// Sorts the rows by file name, stable, natural (Sprint B, the
    /// name sorting): digit runs compare as numbers («doc-2» before
    /// «doc-10»), letters compare case-insensitively.
    pub fn ordina_per_nome(&mut self, crescente: bool) {
        let mut coppia: Vec<(PathBuf, Row)> =
            self.row_paths.drain(..).zip(self.rows.drain(..)).collect();
        coppia.sort_by(|(_, a), (_, b)| {
            let ordine = confronto_naturale(&a.name, &b.name);
            if crescente { ordine } else { ordine.reverse() }
        });
        for (percorso, riga) in coppia {
            self.row_paths.push(percorso);
            self.rows.push(riga);
        }
        self.rebuild();
    }

    /// Returns the rows to the order the documents arrived in
    /// (Sprint B, the third state of the name sorting).
    pub fn ordina_per_aggiunta(&mut self) {
        let mut coppia: Vec<(PathBuf, Row)> =
            self.row_paths.drain(..).zip(self.rows.drain(..)).collect();
        coppia.sort_by_key(|(_, riga)| riga.seq);
        for (percorso, riga) in coppia {
            self.row_paths.push(percorso);
            self.rows.push(riga);
        }
        self.rebuild();
    }

    /// Sorts the rows by ANY column key (Sprint B, the user's voice
    /// of the 4 dic: «mettere l'ordinamento su tutte le colonne»):
    /// stable, so equal keys keep their current order. The position
    /// key is the identity ascending (the physical order is what the
    /// positions ARE) and the reverse descending.
    pub fn ordina_per_chiave(&mut self, chiave: Chiave, crescente: bool) {
        if chiave == Chiave::Posizione {
            if !crescente {
                self.rows.reverse();
                self.row_paths.reverse();
                self.rebuild();
            }
            return;
        }
        let mut coppia: Vec<(PathBuf, Row)> =
            self.row_paths.drain(..).zip(self.rows.drain(..)).collect();
        coppia.sort_by(|(percorso_a, a), (percorso_b, b)| {
            let ordine = match chiave {
                Chiave::Posizione => unreachable!("handled above"),
                Chiave::Nome => confronto_naturale(&a.name, &b.name),
                Chiave::Cartella => confronto_naturale(
                    &Self::cartella_di(percorso_a),
                    &Self::cartella_di(percorso_b),
                ),
                Chiave::Dimensione => a.size.cmp(&b.size),
                Chiave::Stato => rango_stato(&a.status).cmp(&rango_stato(&b.status)),
                Chiave::Tempo => a.ms.cmp(&b.ms),
                Chiave::Motivo => confronto_naturale(
                    a.reason.as_deref().unwrap_or(""),
                    b.reason.as_deref().unwrap_or(""),
                ),
            };
            if crescente { ordine } else { ordine.reverse() }
        });
        for (percorso, riga) in coppia {
            self.row_paths.push(percorso);
            self.rows.push(riga);
        }
        self.rebuild();
    }

    /// The parent directory a path speaks, plain (the Cartella
    /// sorting key and the `row_folder` display share it).
    fn cartella_di(percorso: &Path) -> String {
        percorso
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(|dir| dir.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The folder a row speaks in the review table (UX05 §5.2): a
    /// file discovered in a dropped folder speaks the FULL path of
    /// its directory (the user's review, 29 nov 2026: the relative
    /// fragment under the name read as a bug); a file added by hand
    /// speaks its parent directory. `None` when the index is out of
    /// range.
    pub fn row_folder(&self, indice: usize) -> Option<String> {
        self.row_paths
            .get(indice)
            .map(|percorso| Self::cartella_di(percorso))
            .filter(|dir| !dir.is_empty())
    }

    /// How many folder inputs feed the list (UX05 §5.2: the "{k}
    /// folders" of the review header).
    pub fn folders_count(&self) -> usize {
        self.inputs
            .iter()
            .filter(|input| matches!(input, Input::Folder { .. }))
            .count()
    }

    /// Whether the given folder CONTAINS one of the source documents
    /// (UX06 §8.1): a destination that holds an input refuses the
    /// Clear destination folder first flag - the bin would eat the
    /// sources themselves.
    pub fn contiene_un_input(&self, cartella: &Path) -> bool {
        self.row_paths
            .iter()
            .any(|percorso| percorso.parent() == Some(cartella))
    }

    /// Removes one row (UX05 §5.2: the × of the review table). The
    /// removal reaches the INPUT - a hand file leaves its input, a
    /// discovered file leaves its folder snapshot - so a refresh
    /// cannot resurrect it, and the plan follows the list. An
    /// out-of-range index removes nothing.
    pub fn rimuovi(&mut self, indice: usize) -> bool {
        if indice >= self.rows.len() {
            return false;
        }
        let path = self.row_paths.remove(indice);
        self.rows.remove(indice);
        self.inputs
            .retain(|input| !matches!(input, Input::File(mano) if *mano == path));
        for input in &mut self.inputs {
            if let Input::Folder { files, .. } = input {
                files.retain(|f| *f != path);
            }
        }
        self.rebuild();
        true
    }

    /// The discovery-relevant half of the current options.
    fn discovery_key(&self) -> DiscoveryKey {
        (self.options.pattern.clone(), self.options.recursive)
    }
}

/// The name of a feature, the same source as the CLI report (T14
/// gap 6 precedent: the fold is duplicated here because the GUI
/// never depends on `cli` - I-13 - and the strings are pinned by
/// test).
pub fn feature_name(feature: &Feature) -> String {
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
        // `Feature` is non-exhaustive (I-02): a variant this fold
        // does not know yet reports under its Debug name, which
        // stays deterministic, until this match grows with it.
        _ => format!("{feature:?}"),
    }
}

/// The fallback reasons of one decision, formatted for a row:
/// `Feature@location`, comma separated.
fn reason_text(decision: &FallbackDecision) -> Option<String> {
    let FallbackDecision::Fallback(reasons) = decision else {
        return None;
    };
    Some(
        reasons
            .iter()
            .map(|reason| format!("{}@{}", feature_name(&reason.feature), reason.location))
            .collect::<Vec<String>>()
            .join(", "),
    )
}

/// Maps the planning errors of the batch onto the session typing.
/// `BatchError` is non-exhaustive: a failure that is neither root
/// nor pattern (today only the run's `Write`, which a plan never
/// returns) is still reported as typed text.
fn map_error(error: BatchError) -> GuiError {
    match error {
        BatchError::InvalidRoot(path) => GuiError::InvalidRoot(path),
        BatchError::InvalidPattern(message) => GuiError::InvalidPattern(message),
        _ => GuiError::InvalidPattern(error.to_string()),
    }
}

/// `.docx`, case-insensitively (I-09 discovery parity).
fn is_docx(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
}

/// The file name of a path, for the rows and the status line.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}
