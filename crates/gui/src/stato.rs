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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The single state of the redesign (UX02, REDESIGN_UI.md §4): both
//! views read and write the SAME state. The document list, the
//! filters and the run live in the injected `Session` (I-13) and in
//! the window; what lives HERE is the state that predates the views -
//! the phase the surface derives from the list and the run, and the
//! status filter of the list. Pure and headless: no egui, no window.

use crate::core::RowStatus;

/// The phase of the surface (§4): which screen the wizard shows and
/// which state the Single screen speaks. Derived, never stored - the
/// list and the run decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    /// No documents: the drop zone.
    Empty,
    /// Documents, no conversion yet: the review.
    Ready,
    /// A run is in flight.
    Converting,
    /// A run resolved and the summary is still due (a new batch or a
    /// cleared list starts over).
    Done,
}

impl Fase {
    /// The derivation law (§4): an empty list is Empty no matter
    /// what (no list, no run, no summary); an open run is Converting;
    /// a resolved run is Done; anything else with documents is Ready.
    pub fn di(righe: usize, in_corsa: bool, corsa_chiusa: bool) -> Fase {
        if righe == 0 {
            Fase::Empty
        } else if in_corsa {
            Fase::Converting
        } else if corsa_chiusa {
            Fase::Done
        } else {
            Fase::Ready
        }
    }
}

/// The status filter of the list (§6.3): the five pills of the
/// Single screen toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FiltroStato {
    /// Every row, whatever happened to it.
    All,
    /// Converted without any fallback reason.
    Done,
    /// Converted, but the engine recommends LibreOffice (a Done row
    /// that carries a reason).
    Fallback,
    /// Not resolved yet: waiting or converting (the run is still
    /// walking the plan).
    Queued,
    /// The conversion failed.
    Failed,
}

impl FiltroStato {
    /// All the filters, in pill order.
    pub const ALL: [FiltroStato; 5] = [
        FiltroStato::All,
        FiltroStato::Done,
        FiltroStato::Fallback,
        FiltroStato::Queued,
        FiltroStato::Failed,
    ];

    /// Whether a row belongs to this filter: `motivo` says whether
    /// the row carries a fallback reason (the Fallback state is a
    /// Done row that speaks one - the states are never color alone,
    /// §2.4).
    pub fn corrisponde(&self, stato: &RowStatus, motivo: bool) -> bool {
        match self {
            FiltroStato::All => true,
            FiltroStato::Done => matches!(stato, RowStatus::Done) && !motivo,
            FiltroStato::Fallback => matches!(stato, RowStatus::Done) && motivo,
            FiltroStato::Queued => matches!(stato, RowStatus::Pending | RowStatus::Working),
            FiltroStato::Failed => matches!(stato, RowStatus::Failed(_)),
        }
    }
}
