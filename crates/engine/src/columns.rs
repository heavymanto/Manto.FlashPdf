// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Columns of different widths (R-24): how wide they are on the page (law
//! L-COLFIT) and which one each line stands in (law L-COLFLOW).

use std::collections::BTreeMap;

use docx_model::SectionBreakKind;
use layout::{Document, Page, SectionFrame};

/// The columns of a paragraph, as (first line, column). Only for the
/// paragraphs of a section whose columns differ in width.
pub(crate) type ColumnRuns = BTreeMap<usize, Vec<(usize, u32)>>;

/// The passes the walk may take to settle the columns.
pub(crate) const MAX_PASSES: usize = 24;

/// The unit LibreOffice shares the width of the page in.
const SHARES: i64 = 65_535;

/// The widths of explicit columns on a text area `area_tw` wide: a column
/// with the half gaps beside it takes its share, the gaps keep their width.
pub(crate) fn fitted_widths(widths: &[i32], gaps: &[i32], area_tw: i32) -> Vec<i32> {
    let last = widths.len().saturating_sub(1);
    let before = |i: usize| {
        if i == 0 {
            0
        } else {
            gaps[i - 1] - gaps[i - 1] / 2
        }
    };
    let after = |i: usize| if i == last { 0 } else { gaps[i] / 2 };
    let outer = |i: usize| i64::from(widths[i]) + i64::from(before(i)) + i64::from(after(i));
    let total: i64 = (0..widths.len()).map(outer).sum();
    if gaps.len() < last || total <= 0 || area_tw <= 0 {
        return widths.to_vec();
    }
    let mut left = i64::from(area_tw);
    let fitted: Vec<i32> = (0..widths.len())
        .map(|i| {
            let share = outer(i) * SHARES / total;
            let own = if i == last {
                left
            } else {
                share * i64::from(area_tw) / SHARES
            };
            left -= own;
            own as i32 - before(i) - after(i)
        })
        .collect();
    if fitted.iter().any(|width| *width <= 0) {
        return widths.to_vec();
    }
    fitted
}

/// Whether the columns of the section differ in width.
fn uneven(frame: &SectionFrame) -> bool {
    frame
        .column_widths_tw
        .windows(2)
        .any(|pair| pair[0] != pair[1])
}

/// Where the pages put the lines of the paragraphs in uneven columns, and
/// the page and column each of them starts in.
fn column_runs(document: &Document, pages: &[Page]) -> (ColumnRuns, Starts) {
    let (mut runs, mut starts) = (ColumnRuns::new(), Starts::new());
    if !document.sections.iter().any(uneven) {
        return (runs, starts);
    }
    for (index, page) in pages.iter().enumerate() {
        for placed in &page.lines {
            let paragraph = &document.paragraphs[placed.paragraph];
            let frame = &document.sections[paragraph.section];
            if !uneven(frame) {
                continue;
            }
            let column_left_tw = placed.box_tw.x0_tw - paragraph.lines[placed.line].box_left_tw;
            let column = (0..frame.column_count)
                .find(|column| frame.column_left_tw(*column) == column_left_tw)
                .unwrap_or(0);
            starts.entry(placed.paragraph).or_insert((index, column));
            let own = runs.entry(placed.paragraph).or_default();
            if own.last().is_none_or(|(_, last)| *last != column) {
                own.push((placed.line, column));
            }
        }
    }
    (runs, starts)
}

/// Whether the columns of the page balance (law L-COLBALANCE): their
/// section ends there, and a continuous one follows.
fn balanced(document: &Document, pages: &[Page], paragraph: usize, page: usize) -> bool {
    let section = document.paragraphs[paragraph].section;
    let next = document.sections.get(section + 1);
    let of_section = |page: &Page| {
        let mut lines = page.lines.iter();
        lines.any(|placed| document.paragraphs[placed.paragraph].section == section)
    };
    next.is_some_and(|next| next.break_kind == SectionBreakKind::Continuous)
        && pages.iter().rposition(of_section) == Some(page)
}

type Starts = BTreeMap<usize, (usize, u32)>;

/// The columns of one paragraph and the page and column it starts in.
type Seat = (Vec<(usize, u32)>, (usize, u32));

/// What the passes over the document learned about its uneven columns.
#[derive(Default)]
pub(crate) struct ColumnPlan {
    /// The columns the walk reads.
    pub(crate) runs: ColumnRuns,
    /// Where the passes put the first paragraph they moved, with its start.
    seen: BTreeMap<usize, Vec<Seat>>,
    /// The paragraphs that must go on in the next column from a line: 0
    /// moves the whole paragraph.
    held: BTreeMap<usize, usize>,
}

impl ColumnPlan {
    /// Reads the pages; whether the document needs another walk.
    pub(crate) fn learn(&mut self, document: &Document, pages: &[Page]) -> bool {
        let (mut placed, starts) = column_runs(document, pages);
        let short = self.held.iter().find(|(paragraph, line)| {
            let flow = &document.paragraphs[**paragraph];
            **line > 0
                && flow.widow_control
                && flow.lines.len() < **line + 2
                && !balanced(document, pages, **paragraph, starts[*paragraph].0)
        });
        if let Some(paragraph) = short.map(|(paragraph, _)| *paragraph) {
            let turned = self.runs[&paragraph].clone();
            let turned = self.pull(paragraph, turned);
            placed.insert(paragraph, turned);
        } else {
            let changed = placed
                .iter()
                .find(|(paragraph, runs)| self.runs.get(paragraph) != Some(runs))
                .map(|(paragraph, _)| *paragraph);
            let Some(paragraph) = changed else {
                return false;
            };
            // What stands above is settled, what follows is not.
            self.seen.split_off(&(paragraph + 1));
            self.held.split_off(&(paragraph + 1));
            // Back in a seat it already had: reflowed in its new column the
            // paragraph no longer calls for the move that took it there.
            let seat = (placed[&paragraph].clone(), starts[&paragraph]);
            let seats = self.seen.entry(paragraph).or_default();
            if seats.contains(&seat) && !self.held.contains_key(&paragraph) {
                let seats = std::mem::take(seats);
                let held = if balanced(document, pages, paragraph, starts[&paragraph].0) {
                    self.fill(document, paragraph, &seats, &seat)
                } else {
                    self.settle(document, paragraph, &seats)
                };
                placed.insert(paragraph, held);
            } else {
                seats.push(seat);
            }
        }
        self.runs = placed;
        true
    }

    /// Ends the swing of a paragraph between the places it had.
    fn settle(
        &mut self,
        document: &Document,
        paragraph: usize,
        seats: &[Seat],
    ) -> Vec<(usize, u32)> {
        let turned = seats.iter().rfind(|(runs, _)| runs.len() > 1);
        let Some((turned, _)) = turned else {
            self.held.insert(paragraph, 0);
            let latest = seats.iter().max_by_key(|(_, start)| *start);
            return latest.map(|(runs, _)| runs.clone()).unwrap_or_default();
        };
        if document.paragraphs[paragraph].widow_control {
            return self.pull(paragraph, turned.clone());
        }
        self.held.insert(paragraph, turned[turned.len() - 1].0);
        turned.clone()
    }

    /// Ends the swing in balanced columns (law L-COLREFLOW): the shortest
    /// first column that holds, and one holds when its text, reflowed,
    /// calls for no deeper one. The seats come in their order and the last
    /// leads back to one of them, `back`.
    fn fill(
        &mut self,
        document: &Document,
        paragraph: usize,
        seats: &[Seat],
        back: &Seat,
    ) -> Vec<(usize, u32)> {
        let kept = |(runs, start): &Seat| {
            let turn = runs.get(1).map_or(usize::MAX, |(line, _)| *line);
            (std::cmp::Reverse(*start), turn)
        };
        let next = seats.iter().skip(1).chain([back]);
        let holding = seats.iter().zip(next);
        let holding = holding.filter(|(seat, next)| kept(next) <= kept(seat));
        let shortest = holding.map(|(seat, _)| seat).min_by_key(|seat| kept(seat));
        let runs = &shortest.unwrap_or(back).0;
        if runs.len() > 1 {
            self.held.insert(paragraph, runs[runs.len() - 1].0);
        } else if paragraph + 1 < document.paragraphs.len() {
            self.held.insert(paragraph + 1, 0);
        }
        runs.clone()
    }

    /// Takes one more line of the paragraph to its last column; the whole
    /// of it when a single line would stay behind.
    fn pull(&mut self, paragraph: usize, mut turned: Vec<(usize, u32)>) -> Vec<(usize, u32)> {
        let last = turned.len() - 1;
        let (line, column) = turned[last];
        let opened = turned[last - 1].0;
        if line > opened + 2 {
            turned[last].0 = line - 1;
            self.held.insert(paragraph, line - 1);
        } else if last == 1 {
            turned = vec![(0, column)];
            self.held.insert(paragraph, 0);
        } else {
            self.held.insert(paragraph, line);
        }
        turned
    }

    /// Breaks the column where a held paragraph goes on.
    pub(crate) fn hold(&self, document: &mut Document) {
        for (&paragraph, &line) in &self.held {
            let section = document.paragraphs[paragraph].section;
            let broken = if line > 0 {
                document.paragraphs[paragraph].lines.get_mut(line - 1)
            } else {
                let above = paragraph.checked_sub(1);
                above
                    .map(|above| &mut document.paragraphs[above])
                    .filter(|above| above.section == section)
                    .and_then(|above| above.lines.last_mut())
            };
            if let Some(broken) = broken {
                broken.column_break_after = true;
            }
        }
    }
}
