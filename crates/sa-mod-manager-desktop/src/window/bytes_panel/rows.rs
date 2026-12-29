//! The list of equal records around the cursor, as a table.

use eframe::egui;
use crate::byte_editing::records::{Column, Records, likely_lengths};
use crate::byte_editing::source::ByteSource;
use crate::prelude::AppError;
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
}

#[derive(Default)]
pub(crate) struct RowsOfFile
{
    looking: Option<Job<FoundRows>>,
    pub(crate) found: Option<FoundRows>,
    /// Columns that are the same in all rows are shown as well.
    pub(crate) shows_same: bool,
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
    /// Look for the list that the cursor is in, with records of this length or of the most likely one.
    pub(crate) fn find_rows(&mut self, context: &egui::Context, at: u64, length: Option<usize>) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        // As it is now, with what was typed: the thread cannot look into the open file itself.
        let source = content(open)?;
        self.rows.looking = Some(Job::begin(context, move |_| {
            return Ok(FoundRows { at, list: Records::around(&source, at, length), lengths: likely_lengths(&source, at) });
        }));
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
            *list = Records::given(&open.file.document, from, list.length, Some(list.count));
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
            *list = Records::given(&open.file.document, list.from, list.length, Some(list.count.saturating_add_signed(by).max(1)));
        }
    }
}
