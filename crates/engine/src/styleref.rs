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

//! L-STYLEREF (R-13): a header or a footer that repeats the text of a style.
//! The walk notes the paragraphs of the styles the parts ask for, the pages
//! tell where they stand, and every page takes its own.

use std::cell::RefCell;
use std::collections::BTreeSet;

use docx_model::{Block, Document, Paragraph, Run, RunContent};
use layout::Page;
use ooxml_pkg::Package;

use crate::xmltree::Node;

/// Where a noted paragraph composes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seat {
    /// The index in `Document::paragraphs` of the layout.
    Body(usize),
    /// A cell of a table whose index comes once the table is done.
    Cell {
        table: Option<usize>,
        row: usize,
        cell: usize,
        paragraph: usize,
    },
}

/// One text of an asked style, in document order.
struct Entry {
    style: String,
    text: String,
    number: String,
    seat: Seat,
    /// The first and the last page it stands on.
    pages: Option<(usize, usize)>,
}

struct Style {
    id: String,
    /// The name and its aliases.
    names: Vec<String>,
}

#[derive(Default)]
struct Titles {
    styles: Vec<Style>,
    default_style: Option<String>,
    /// The ids the parts ask for.
    asked: BTreeSet<String>,
    entries: Vec<Entry>,
    /// The number the walk last shaped, with the paragraph it belongs to.
    number: Option<(Paragraph, String)>,
    /// The walk is in the body or in one of its tables.
    in_table: bool,
    page: Option<usize>,
    missed: bool,
}

thread_local! {
    static TITLES: RefCell<Option<Titles>> = const { RefCell::new(None) };
}

/// Forgets the titles of the document once its composition ends.
pub(crate) struct TitlesGuard;

impl Drop for TitlesGuard {
    fn drop(&mut self) {
        TITLES.take();
    }
}

fn with<T: Default>(act: impl FnOnce(&mut Titles) -> T) -> T {
    TITLES.with_borrow_mut(|slot| slot.as_mut().map(act).unwrap_or_default())
}

/// Reads which styles the headers and footers of the document repeat. A
/// document that repeats none costs nothing.
pub(crate) fn install(document: &Document, package: &Package) -> TitlesGuard {
    let mut fields = Vec::new();
    for part in document.header_footer_parts.values() {
        for paragraph in &part.paragraphs {
            run_fields(&paragraph.runs, &mut fields);
        }
        block_fields(&part.blocks, &mut fields);
    }
    let titles = (!fields.is_empty()).then(|| {
        let mut titles = read_styles(package).unwrap_or_default();
        titles.asked = fields
            .iter()
            .flat_map(|field| titles.ids(&field.style))
            .collect();
        titles
    });
    TITLES.set(titles);
    TitlesGuard
}

fn block_fields(blocks: &[Block], out: &mut Vec<StyleField>) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => run_fields(&paragraph.runs, out),
            Block::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| &row.cells) {
                    block_fields(&cell.content, out);
                }
            }
            _ => {}
        }
    }
}

fn run_fields(runs: &[Run], out: &mut Vec<StyleField>) {
    for content in runs.iter().flat_map(|run| &run.content) {
        match content {
            RunContent::Field(field) => out.extend(StyleField::parse(&field.instruction)),
            RunContent::Hyperlink(link) => run_fields(&link.runs, out),
            RunContent::Textbox(textbox) => block_fields(&textbox.blocks, out),
            _ => {}
        }
    }
}

fn read_styles(package: &Package) -> Option<Titles> {
    let bytes = package.read_part(&package.styles_part()?.name).ok()?;
    let root = Node::parse(&bytes)?;
    let mut titles = Titles::default();
    for style in root.all("style") {
        let Some(id) = style.attribute("styleId") else {
            continue;
        };
        let aliases = style.val("aliases").unwrap_or_default().split(',');
        let names = style.val("name").into_iter().chain(aliases);
        titles.styles.push(Style {
            id: id.to_owned(),
            names: names
                .map(|name| name.trim().to_lowercase())
                .filter(|name| !name.is_empty())
                .collect(),
        });
        let default = matches!(style.attribute("default"), Some("1" | "true"));
        if default && style.attribute("type") == Some("paragraph") {
            titles.default_style.get_or_insert_with(|| id.to_owned());
        }
    }
    Some(titles)
}

/// A parsed `STYLEREF` instruction.
struct StyleField {
    style: String,
    /// `\l`: the last title of the page instead of the first.
    last: bool,
    /// `\n`, `\r`, `\w`: the number instead of the text.
    number: bool,
    /// `\p`: «above» or «below», which nothing here writes.
    position: bool,
}

impl StyleField {
    fn parse(instruction: &str) -> Option<StyleField> {
        let instruction = instruction.trim();
        let (keyword, rest) = instruction
            .split_once(char::is_whitespace)
            .unwrap_or((instruction, ""));
        if !keyword.eq_ignore_ascii_case("styleref") {
            return None;
        }
        let rest = rest.trim_start();
        let quote = |letter: char| matches!(letter, '"' | '\u{201c}' | '\u{201d}' | '\u{201e}');
        let (style, switches) = match rest.strip_prefix(quote) {
            Some(quoted) => quoted.split_once(quote).unwrap_or((quoted, "")),
            None => {
                let end = rest
                    .find(|letter: char| letter.is_whitespace() || letter == '\\')
                    .unwrap_or(rest.len());
                rest.split_at(end)
            }
        };
        let mut field = StyleField {
            style: style.trim().to_lowercase(),
            last: false,
            number: false,
            position: false,
        };
        for switch in switches.split('\\').skip(1) {
            match switch
                .chars()
                .next()
                .map(|letter| letter.to_ascii_lowercase())
            {
                Some('l') => field.last = true,
                Some('n' | 'r' | 'w') => field.number = true,
                Some('p') => field.position = true,
                _ => {}
            }
        }
        Some(field)
    }
}

impl Titles {
    /// The styles a name stands for: its own, one of a list, or the heading
    /// whose level closes the name («1», «Titolo 1», «Überschrift 1»).
    fn ids(&self, name: &str) -> Vec<String> {
        let named = |name: &str| -> Vec<String> {
            let name = name.trim();
            self.styles
                .iter()
                .filter(|style| {
                    !name.is_empty()
                        && (style.id.to_lowercase() == name
                            || style.names.iter().any(|known| known == name))
                })
                .map(|style| style.id.clone())
                .collect()
        };
        let level = |name: &str| {
            let last = name.split_whitespace().last().unwrap_or_default();
            match last.as_bytes() {
                [b'1'..=b'9'] => named(&format!("heading {last}")),
                _ => Vec::new(),
            }
        };
        if let [b'1'..=b'9'] = name.as_bytes() {
            return level(name);
        }
        let whole = named(name);
        if !whole.is_empty() {
            return whole;
        }
        let pieces = || name.split([',', ';']);
        let listed: Vec<String> = pieces().flat_map(named).collect();
        if !listed.is_empty() {
            return listed;
        }
        pieces().flat_map(level).collect()
    }

    fn note(&mut self, seat: Seat, paragraph: &Paragraph) {
        let style = paragraph.style_id.as_ref().or(self.default_style.as_ref());
        let number = match self.number.take() {
            Some((owner, number)) if owner == *paragraph => number,
            _ => String::new(),
        };
        let mut texts: Vec<(String, String)> = Vec::new();
        if let Some(style) = style.filter(|style| self.asked.contains(*style)) {
            let mut text = String::new();
            collect_text(&paragraph.runs, &mut |_, piece| text.push_str(piece));
            texts.push((style.clone(), text));
        }
        // The runs of a character style that follow one another are one text.
        let mut open = None;
        collect_text(&paragraph.runs, &mut |run, piece| {
            let marked = run.style_id.as_ref();
            let marked = marked.filter(|style| self.asked.contains(*style));
            match (marked, texts.last_mut()) {
                (Some(style), Some((_, text))) if open.as_ref() == Some(style) => {
                    text.push_str(piece);
                }
                (Some(style), _) => texts.push((style.clone(), piece.to_owned())),
                _ => {}
            }
            open = marked.cloned();
        });
        for (style, text) in texts {
            self.entries.push(Entry {
                style,
                text,
                number: number.clone(),
                seat,
                pages: None,
            });
        }
        // The frames and the text boxes of the paragraph stand on its page.
        for block in boxed_blocks(&paragraph.runs) {
            if let Block::Paragraph(inner) = block {
                self.note(seat, inner);
            }
        }
    }

    /// The title of the page: the first on it (or the last one), the last of
    /// the pages before, the first of the pages after.
    fn find(&self, ids: &[String], last: bool) -> Option<&Entry> {
        let mut of_style = self
            .entries
            .iter()
            .filter(|entry| ids.contains(&entry.style));
        let Some(page) = self.page else {
            return of_style.next();
        };
        let placed: Vec<(&Entry, (usize, usize))> = of_style
            .filter_map(|entry| Some((entry, entry.pages?)))
            .collect();
        let here = |(_, (from, to)): &&(&Entry, (usize, usize))| (*from..=*to).contains(&page);
        let found = if last {
            placed.iter().rfind(here)
        } else {
            placed.iter().find(here)
        };
        found
            .or_else(|| placed.iter().rfind(|(_, (_, to))| *to < page))
            .or_else(|| placed.iter().find(|(_, (from, _))| *from > page))
            .map(|(entry, _)| *entry)
    }
}

/// The blocks of the text boxes the runs anchor.
fn boxed_blocks(runs: &[Run]) -> impl Iterator<Item = &Block> {
    let contents = runs.iter().flat_map(|run| &run.content);
    contents
        .filter_map(|content| match content {
            RunContent::Textbox(textbox) => Some(&textbox.blocks),
            _ => None,
        })
        .flatten()
}

/// Hands every visible piece of text over, with the run that writes it.
fn collect_text(runs: &[Run], take: &mut impl FnMut(&Run, &str)) {
    for run in runs.iter().filter(|run| !run.hidden) {
        for content in &run.content {
            match content {
                RunContent::Text(text) => take(run, text),
                RunContent::Tab | RunContent::Break(_) | RunContent::PositionalTab(_) => {
                    take(run, " ");
                }
                RunContent::NoBreakHyphen => take(run, "-"),
                RunContent::Hyperlink(link) => collect_text(&link.runs, take),
                _ => {}
            }
        }
    }
}

/// A walk of the body starts: the pages may ask for more than one.
pub(crate) fn restart() {
    with(|titles| {
        titles.entries.clear();
        titles.number = None;
        titles.page = None;
    });
}

/// The number the walk shapes for a paragraph.
pub(crate) fn numbered(paragraph: &Paragraph, text: &str) {
    with(|titles| {
        if !titles.asked.is_empty() {
            titles.number = Some((paragraph.clone(), text.to_owned()));
        }
    });
}

/// A paragraph of the body has its place among those of the layout.
pub(crate) fn body_paragraph(index: usize, paragraph: &Paragraph) {
    with(|titles| titles.note(Seat::Body(index), paragraph));
}

/// A paragraph of a cell of the body.
pub(crate) fn cell_paragraph(row: usize, cell: usize, index: usize, paragraph: &Paragraph) {
    with(|titles| {
        if titles.in_table {
            let seat = Seat::Cell {
                table: None,
                row,
                cell,
                paragraph: index,
            };
            titles.note(seat, paragraph);
        }
    });
}

/// The walk enters or leaves a table of the body.
pub(crate) fn in_body_table(inside: bool) {
    with(|titles| titles.in_table = inside);
}

/// How many titles came before a table.
pub(crate) fn noted() -> usize {
    with(|titles| titles.entries.len())
}

/// The table that opened after the first `since` titles has its index.
pub(crate) fn close_table(since: usize, index: usize) {
    with(|titles| {
        if !titles.in_table {
            return;
        }
        for entry in titles.entries.iter_mut().skip(since) {
            if let Seat::Cell { table, .. } = &mut entry.seat {
                table.get_or_insert(index);
            }
        }
    });
}

/// The pages tell where the titles stand.
pub(crate) fn place(pages: &[Page]) {
    with(|titles| {
        for (index, page) in pages.iter().enumerate() {
            let body: BTreeSet<usize> = page.lines.iter().map(|line| line.paragraph).collect();
            let mut cells = BTreeSet::new();
            for table in &page.tables {
                for row in &table.rows {
                    for line in &row.lines {
                        cells.insert((table.table, row.owner(line), line.cell, line.paragraph));
                    }
                }
            }
            for entry in &mut titles.entries {
                let here = match entry.seat {
                    Seat::Body(paragraph) => body.contains(&paragraph),
                    Seat::Cell {
                        table,
                        row,
                        cell,
                        paragraph,
                    } => table.is_some_and(|table| cells.contains(&(table, row, cell, paragraph))),
                };
                if here {
                    entry.pages = Some((entry.pages.map_or(index, |(from, _)| from), index));
                }
            }
        }
    });
}

/// The page whose header or footer composes next.
pub(crate) fn turn_to(page: usize) {
    with(|titles| titles.page = Some(page));
}

/// What a `STYLEREF` writes on the page. `None` when no text wears the style.
pub(crate) fn value(instruction: &str) -> Option<String> {
    let field = StyleField::parse(instruction)?;
    with(|titles| {
        let ids = titles.ids(&field.style);
        let found = titles
            .find(&ids, field.last)
            .filter(|_| !field.position)
            .map(|entry| {
                if field.number {
                    entry.number.trim_end_matches('.').to_owned()
                } else {
                    entry.text.clone()
                }
            });
        titles.missed |= found.is_none();
        found
    })
}

/// Whether a field found no text since the last call.
pub(crate) fn take_missed() -> bool {
    with(|titles| std::mem::take(&mut titles.missed))
}
