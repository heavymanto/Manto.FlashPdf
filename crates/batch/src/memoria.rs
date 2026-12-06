// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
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

//! The process memory limit (the incident of 6 dic 2026, the
//! user's order): the CLI once grew to 72,7 GB of commit converting
//! a long document - the Windows virtual memory exhausted, the
//! machine died with an Automatic Repair. A conversion may fail,
//! never the machine: the process puts ITSELF inside a Job Object
//! with `JOB_OBJECT_LIMIT_PROCESS_MEMORY` before any document is
//! touched, so a run-away allocation dies with the process instead
//! of the operating system.
//!
//! The limit: 4 GB by default, `MANTOFLASHPDF_MAX_MEMORY` (MB) from
//! the environment, the `--max-memory` flag over both (the CLI
//! form). The belt under the belt: a watchdog thread polls the
//! commit and, at 95 % of the limit, prints which file was
//! converting and exits 3 - a clean death with a spoken reason,
//! before the allocator's blunt "memory allocation of N bytes
//! failed".

use std::sync::{Mutex, OnceLock};

/// The default limit, in megabytes (the user's order: 4 GB).
pub const LIMITE_PREDEFINITO_MB: u64 = 4096;

/// The environment variable that overrides the default (MB).
pub const VARIABILE_AMBIENTE: &str = "MANTOFLASHPDF_MAX_MEMORY";

/// The file the conversion is walking, for the watchdog's last
/// words. Process-global on purpose: the watchdog is a
/// process-level guard.
static FILE_CORRENTE: OnceLock<Mutex<Option<String>>> = OnceLock::new();

/// Speaks the file the conversion is on (the CLI's progress updates
/// it; the watchdog reads it).
pub fn segna_file_corrente(percorso: Option<String>) {
    let slot = FILE_CORRENTE.get_or_init(|| Mutex::new(None));
    if let Ok(mut corrente) = slot.lock() {
        *corrente = percorso;
    }
}

/// Reads the limit from the environment, if it speaks a sane
/// number of megabytes.
pub fn limite_dall_ambiente() -> Option<u64> {
    let valore = std::env::var(VARIABILE_AMBIENTE).ok()?;
    let mb: u64 = valore.trim().parse().ok()?;
    (mb > 0).then_some(mb)
}

/// Puts the process inside a Job Object with the memory limit and
/// starts the watchdog. The one call both entry points make (the
/// CLI's `run`, the GUI's `run`). Failing to build the job is
/// fatal-honest: without the wall the machine is naked.
pub fn avvia_limite(mb: u64) -> Result<(), String> {
    applica_job_object(mb)?;
    avvia_cane_da_guardia(mb);
    Ok(())
}

// --- the job object (Windows only; elsewhere the OS and the ulimit
// of the shell speak their own limits) ---

#[cfg(windows)]
fn applica_job_object(mb: u64) -> Result<(), String> {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let lavoro = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if lavoro.is_null() {
            return Err("the job object does not create".to_owned());
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        info.ProcessMemoryLimit = mb.saturating_mul(1024 * 1024) as usize;
        let impostato = SetInformationJobObject(
            lavoro,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if impostato == 0 {
            return Err("the job object does not take the limit".to_owned());
        }
        if AssignProcessToJobObject(lavoro, GetCurrentProcess()) == 0 {
            return Err("the process does not join the job object".to_owned());
        }
        // The handle leaks on purpose: the job must outlive the call
        // as long as the process runs (closing it would orphan the
        // limit with the last reference).
        Ok(())
    }
}

#[cfg(not(windows))]
fn applica_job_object(_mb: u64) -> Result<(), String> {
    Ok(())
}

// --- the watchdog: the clean death, spoken ---

#[cfg(windows)]
fn avvia_cane_da_guardia(mb: u64) {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    std::thread::spawn(move || {
        let tetto = mb.saturating_mul(1024 * 1024);
        let soglia = tetto / 20 * 19; // 95 %
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            unsafe {
                let mut contatori: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
                let letto = GetProcessMemoryInfo(
                    GetCurrentProcess(),
                    &mut contatori,
                    std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                );
                if letto != 0 && contatori.PagefileUsage as u64 > soglia {
                    let file = FILE_CORRENTE
                        .get()
                        .and_then(|slot| slot.lock().ok())
                        .and_then(|corrente| corrente.clone())
                        .unwrap_or_else(|| "(unknown file)".to_owned());
                    eprintln!(
                        "MantoFlashPdf: memory limit exceeded during the conversion of {file}"
                    );
                    std::process::exit(3);
                }
            }
        }
    });
}

#[cfg(not(windows))]
fn avvia_cane_da_guardia(_mb: u64) {}
