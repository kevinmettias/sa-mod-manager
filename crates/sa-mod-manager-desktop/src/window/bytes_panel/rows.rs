//! The list of equal records around the cursor, as a table whose values can be changed.

use eframe::egui;
use std::path::Path;
use crate::byte_editing::records::{Change, Column, KnownList, Records, changes_of_spreadsheet, likely_lengths, spreadsheet};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::ValueKind;
use crate::prelude::{AppError, fs, write_text_atomic};
use crate::workspace::byte_files::{NotedList, put_list};
use super::BytesPanelState;
use super::template_run::content;
use super::super::own_thread::Job;

/// What was found around a place.
pub(crate) struct FoundRows
{
    /// The place that was asked about.
    pub(crate) at: u64,
    pub(crate) list: Option<Records>,
    /// The lengths that a record can have, the most likely first.
    pub(crate) lengths: Vec<usize>,
    /// The name of a list that was known before.
    pub(crate) known: Option<String>,
}

#[derive(Default)]
pub(crate) struct RowsOfFile
{
    looking: Option<Job<FoundRows>>,
    pub(crate) found: Option<FoundRows>,
    /// Columns that are the same in all rows are shown as well.
    pub(crate) shows_same: bool,
    /// What the last change came to.
    pub(crate) said: String,
    /// The name under which the list is to be kept.
    pub(crate) name: String,
}

impl RowsOfFile
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.looking.is_some();
    }

    /// The columns that are to be seen.
    pub(crate) fn columns(&self) -> Vec<Column>
    {
        let list = self.found.as_ref().and_then(|found| return found.list.as_ref());
        return list.iter().flat_map(|list| return &list.columns).filter(|column| return self.shows_same || !column.is_same).copied().collect();
    }
}

impl BytesPanelState
{
    /// Show the list that the cursor is in: the one that the package knows there, or else the one that is found with
    /// records of this length or of the most likely one.
    pub(crate) fn find_rows(&mut self, context: &egui::Context, at: u64, length: Option<usize>) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        if length.is_none() && let Some(index) = open.lists.iter().position(|list| return list.contains(at))
        {
            self.show_known_list(index);
            return Ok(());
        }
        // As it is now, with what was typed: the thread cannot look into the open file itself.
        let source = content(open)?;
        self.rows.said.clear();
        self.rows.looking = Some(Job::begin(context, move |_| {
            return Ok(FoundRows { at, list: Records::around(&source, at, length), lengths: likely_lengths(&source, at), known: None });
        }));
        return Ok(());
    }

    /// Show one of the lists that the package knows.
    pub(crate) fn show_known_list(&mut self, index: usize)
    {
        let known = self.open.as_ref().and_then(|open| return open.lists.get(index).map(|list| return (list.name.clone(), list.from, list.records(&open.file.document))));
        if let Some((name, at, list)) = known
        {
            let is_own = self.is_own_list(&name);
            self.rows = RowsOfFile {
                name: if is_own { name.clone() } else { String::new() },
                found: Some(FoundRows { at, list: Some(list), lengths: Vec::new(), known: Some(name) }),
                shows_same: self.rows.shows_same,
                ..RowsOfFile::default()
            };
        }
    }

    /// Whether the person described this list, and not a package.
    pub(crate) fn is_own_list(&self, name: &str) -> bool
    {
        return self.open.as_ref().is_some_and(|open| return open.noted.iter().any(|noted| return noted.name == name));
    }

    /// Say what stands in the column that the cursor is in.
    pub(crate) fn name_column(&mut self, name: &str)
    {
        let column = self.chosen_cell().map(|(_, column)| return column);
        let list = self.rows.found.as_mut().and_then(|found| return found.list.as_mut());
        if let Some((list, column)) = list.zip(column)
        {
            list.set_name(&column, name);
        }
    }

    /// Keep what is known about the list under its name, so that it is there whenever this file is opened.
    pub(crate) fn keep_list(&mut self) -> Result<(), AppError>
    {
        let Some((open, found)) = self.open.as_mut().zip(self.rows.found.as_mut()) else
        {
            return Ok(());
        };
        let Some(list) = &found.list else
        {
            return Ok(());
        };
        let noted = NotedList::of(&self.rows.name, list)?;
        let earlier = std::mem::replace(&mut open.noted, put_list(open.file.path(), noted.clone())?);
        let kept_before = |known: &KnownList| return earlier.iter().any(|earlier| return (earlier.name.as_str(), earlier.at) == (known.name.as_str(), known.from));
        open.lists.retain(|known| return !kept_before(known));
        open.lists.splice(..0, open.noted.iter().map(NotedList::known));
        self.rows.said = format!("Kept as {}. It is under Known lists, and under Notes it is written out as a template", noted.name);
        found.known = Some(noted.name);
        return Ok(());
    }

    /// Read the column that the cursor is in as another kind.
    pub(crate) fn read_column_as(&mut self, kind: &str) -> Result<(), AppError>
    {
        let Some((_, column)) = self.chosen_cell() else
        {
            return Ok(());
        };
        let kind = ValueKind::parse(kind).map_err(AppError::Usage)?;
        let list = self.rows.found.as_mut().and_then(|found| return found.list.as_mut());
        if let Some((list, open)) = list.zip(self.open.as_ref())
        {
            list.read_as(&open.file.document, &column, kind).map_err(AppError::Usage)?;
            let at = self.cursor;
            self.go_to(at, 1);
        }
        return Ok(());
    }

    pub(crate) fn follow_rows(&mut self) -> Result<(), AppError>
    {
        if let Some(done) = self.rows.looking.as_ref().and_then(Job::take)
        {
            self.rows.looking = None;
            self.rows.found = Some(done?);
        }
        return Ok(());
    }

    /// Let the list begin so many bytes later, or earlier. The number of its rows stays.
    pub(crate) fn move_rows(&mut self, by: i64)
    {
        let Some(open) = &self.open else
        {
            return;
        };
        if let Some(list) = self.rows.found.as_mut().and_then(|found| return found.list.as_mut())
        {
            let from = list.from.saturating_add_signed(by).min(open.file.document.end());
            let names = std::mem::take(&mut list.names);
            *list = Records { names, ..Records::given(&open.file.document, from, list.length, Some(list.count)) };
        }
    }

    /// Show more rows, or fewer.
    pub(crate) fn stretch_rows(&mut self, by: i64)
    {
        let Some(open) = &self.open else
        {
            return;
        };
        if let Some(list) = self.rows.found.as_mut().and_then(|found| return found.list.as_mut())
        {
            let (names, columns) = (std::mem::take(&mut list.names), std::mem::take(&mut list.columns));
            *list = Records { names, columns, ..Records::given(&open.file.document, list.from, list.length, Some(list.count.saturating_add_signed(by).max(1))) };
        }
    }

    /// The cell that the cursor is in, as its row and its column.
    pub(crate) fn chosen_cell(&self) -> Option<(u64, Column)>
    {
        let list = self.rows.found.as_ref()?.list.as_ref()?;
        let marked = self.marked();
        let inside = marked.start.checked_sub(list.from)?;
        let wide = u64::try_from(list.length).ok()?;
        let row = inside.checked_div(wide).filter(|row| return *row < list.count)?;
        let ends = |column: &Column| return list.place(row, column).saturating_add(u64::try_from(column.length).unwrap_or(0));
        let column = list.columns.iter().find(|column| return list.place(row, column) <= marked.start && marked.end <= ends(column))?;
        return Some((row, *column));
    }

    /// Let the cell that the cursor is in say `text`.
    pub(crate) fn write_cell(&mut self, text: &str) -> Result<(), AppError>
    {
        let Some((row, column)) = self.chosen_cell() else
        {
            return Ok(());
        };
        self.write_rows(&column, std::iter::once(row), text)?;
        return Ok(());
    }

    /// Let the column that the cursor is in say in every record what it says in this one. Empty records stay empty.
    pub(crate) fn write_column(&mut self) -> Result<(), AppError>
    {
        let list = self.rows.found.as_ref().and_then(|found| return found.list.clone());
        let Some(((row, column), list)) = self.chosen_cell().zip(list) else
        {
            return Ok(());
        };
        let Some(document) = self.open.as_ref().map(|open| return &open.file.document) else
        {
            return Ok(());
        };
        let (text, used) = (list.cell(document, row, &column), list.used_rows(document).collect::<Vec<_>>());
        let count = self.write_rows(&column, used.iter().copied(), &text)?;
        let empty = list.count.saturating_sub(u64::try_from(used.len()).unwrap_or(0));
        let left = match empty { 0 => String::new(), 1 => "; 1 is empty and was left alone".to_string(), _ => format!("; {empty} are empty and were left alone") };
        let changed = if count == 1 { "1 other record".to_string() } else { format!("{count} other records") };
        self.rows.said = format!("{changed} changed{left}");
        return Ok(());
    }

    fn write_rows(&mut self, column: &Column, rows: impl Iterator<Item = u64>, text: &str) -> Result<usize, AppError>
    {
        let list = self.rows.found.as_ref().and_then(|found| return found.list.as_ref());
        let Some((list, open)) = list.zip(self.open.as_ref()) else
        {
            return Ok(0);
        };
        let changes = list.written(&open.file.document, column, rows, text).map_err(AppError::Usage)?;
        return self.write_changes("Column of a list", &changes);
    }

    fn write_changes(&mut self, label: &str, changes: &[Change]) -> Result<usize, AppError>
    {
        if let Some(open) = &mut self.open
        {
            open.file.document.replace_all(label, changes).map_err(AppError::Usage)?;
        }
        self.rows.said.clear();
        return Ok(changes.len());
    }

    /// Write the table as it is seen into a file that spreadsheet programs open.
    pub(crate) fn save_spreadsheet(&mut self, path: &Path) -> Result<(), AppError>
    {
        let list = self.rows.found.as_ref().and_then(|found| return found.list.as_ref());
        if let Some((list, open)) = list.zip(self.open.as_ref())
        {
            write_text_atomic(path, &spreadsheet(list, &open.file.document, &self.rows.columns()))?;
            self.rows.said = format!("{} records written to {}", list.count, path.file_name().unwrap_or_default().to_string_lossy());
        }
        return Ok(());
    }

    /// Take over the values that were changed in such a file.
    pub(crate) fn take_spreadsheet(&mut self, path: &Path) -> Result<(), AppError>
    {
        let text = fs::read(path).map_err(|err| return AppError::Usage(format!("cannot read {}: {err}", path.display())))?;
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let changes = changes_of_spreadsheet(&text, &open.file.document).map_err(AppError::Usage)?;
        let count = self.write_changes("From a spreadsheet", &changes)?;
        self.rows.said = if count == 0 { "Nothing in it is different".to_string() } else { format!("{} changed. Write puts that into the file", if count == 1 { "1 value".to_string() } else { format!("{count} values") }) };
        return Ok(());
    }
}
