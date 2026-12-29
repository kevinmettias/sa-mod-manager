//! The notes about the open file, and the texts that are in it.

use std::path::Path;
use eframe::egui;
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::survey::{FoundText, texts};
use crate::prelude::{AppError, write_text_atomic};
use crate::workspace::byte_files::{ByteNote, put_note, remove_note};
use crate::workspace::byte_tools::exported_notes;
use super::{BytesPanelState, places_and_lists};
use super::template_run::content;
use super::super::own_thread::Job;

/// Shorter runs of letters are chance more often than words.
const SHORTEST_TEXT: usize = 5;
const MOST_TEXTS: usize = 200_000;

/// A note as it is typed.
#[derive(Clone, Debug)]
pub(crate) struct NoteDraft
{
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) words: String,
}

impl Default for NoteDraft
{
    fn default() -> Self
    {
        return Self { name: String::new(), kind: "i32".to_string(), words: String::new() };
    }
}

/// The texts of the open file.
#[derive(Default)]
pub(crate) struct TextsOfFile
{
    reading: Option<Job<Vec<FoundText>>>,
    /// Nothing until somebody asked for them.
    pub(crate) found: Option<Vec<FoundText>>,
    pub(crate) search: String,
}

impl TextsOfFile
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.reading.is_some();
    }
}

impl BytesPanelState
{
    /// Note down what is marked, under the name that was typed.
    pub(crate) fn note_down(&mut self) -> Result<(), AppError>
    {
        let marked = self.marked();
        let Some(open) = &mut self.open else
        {
            return Ok(());
        };
        let length = marked.end.saturating_sub(marked.start);
        let mut note = ByteNote::new(&self.note.name, marked.start, &self.note.kind, Some(length))?;
        note.words = self.note.words.trim().to_string();
        if note.value(&open.file.document).is_none()
        {
            return Err(AppError::Usage(format!("the file ends before the {} bytes of `{}`", note.length, note.name)));
        }
        open.notes = put_note(open.file.path(), note)?;
        self.note = NoteDraft { kind: self.note.kind.clone(), ..NoteDraft::default() };
        return Ok(());
    }

    pub(crate) fn forget_note(&mut self, name: &str) -> Result<(), AppError>
    {
        if let Some(open) = &mut self.open
        {
            (open.notes, open.noted) = remove_note(open.file.path(), name)?;
            (open.fields, open.lists) = places_and_lists(&open.file);
        }
        return Ok(());
    }

    /// Write the notes to a file, in the language that its ending names.
    pub(crate) fn write_notes_out(&self, path: &Path, format: &str) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        return write_text_atomic(path, &exported_notes(&open.notes, &open.noted, format, &open.file.document)?);
    }

    /// Take in the texts that a thread found, and look for them when nobody did yet.
    pub(crate) fn follow_texts(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        if self.texts.found.is_none() && self.texts.reading.is_none()
        {
            let source = content(open)?;
            self.texts.reading = Some(Job::begin(context, move |_| return Ok(texts(&source, 0..source.end(), SHORTEST_TEXT, MOST_TEXTS))));
        }
        if let Some(done) = self.texts.reading.as_ref().and_then(Job::take)
        {
            self.texts.reading = None;
            self.texts.found = Some(done?);
        }
        return Ok(());
    }
}
