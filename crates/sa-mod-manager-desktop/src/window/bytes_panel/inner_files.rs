//! The files that stand inside of the open one, looked for and taken out by a thread of their own.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use eframe::egui;
use crate::byte_editing::inner_files::{InnerFile, InnerSearch, inner_files};
use crate::byte_editing::source::ByteSource;
use crate::live_memory::scan::Progress;
use crate::prelude::AppError;
use crate::workspace::byte_files::take_out_files;
use super::BytesPanelState;
use super::template_run::content;
use super::super::own_thread::Job;

const MOST_FILES: usize = 10_000;

#[derive(Default)]
pub(crate) struct InnerFilesOfFile
{
    pub(crate) reading: Option<Job<Vec<InnerFile>>>,
    /// Nothing until somebody asked for it.
    pub(crate) found: Option<Vec<InnerFile>>,
    pub(crate) search: String,
    /// Packed parts are written as they are, and not what is in them.
    pub(crate) stays_packed: bool,
    pub(crate) writing: Option<Job<String>>,
    /// What came of taking them out.
    pub(crate) said: Option<String>,
}

impl InnerFilesOfFile
{
    /// The files that have the words in what is said about them.
    pub(crate) fn wanted(&self) -> Vec<&InnerFile>
    {
        let sought = self.search.trim().to_lowercase();
        let is_wanted = |file: &&InnerFile| {
            let inside = file.packed.map_or("", |packed| return packed.ending);
            return sought.is_empty() || format!("{} {} {} {inside}", file.ending, file.name, file.note).to_lowercase().contains(&sought);
        };
        return self.found.iter().flatten().filter(is_wanted).collect();
    }
}

/// How far it is, for a bar.
fn count(bytes: u64) -> usize
{
    return usize::try_from(bytes).unwrap_or(usize::MAX);
}

fn is_going_on(progress: &Progress) -> bool
{
    return !progress.is_cancelled.load(Ordering::Relaxed);
}

impl BytesPanelState
{
    /// Take in what a thread found or wrote, and have it look when nobody did yet.
    pub(crate) fn follow_inner_files(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        if self.inner.found.is_none() && self.inner.reading.is_none()
        {
            let source = content(open)?;
            self.inner.reading = Some(Job::begin(context, move |progress| {
                progress.total.store(count(source.end()), Ordering::Relaxed);
                let search = InnerSearch { range: 0..source.end(), goes_inside: false, limit: MOST_FILES };
                return Ok(inner_files(&source, &search, &|at| {
                    progress.done.store(count(at), Ordering::Relaxed);
                    return is_going_on(progress);
                }));
            }));
        }
        if let Some(done) = self.inner.reading.as_ref().and_then(Job::take)
        {
            self.inner.reading = None;
            // A search that failed is not begun again at every frame.
            self.inner.found = Some(Vec::new());
            self.inner.found = Some(done?);
        }
        if let Some(done) = self.inner.writing.as_ref().and_then(Job::take)
        {
            self.inner.writing = None;
            self.inner.said = Some(done?);
        }
        return Ok(());
    }

    /// The file that is marked, when the marked part is just one of them.
    pub(crate) fn marked_inner_file(&self) -> Option<&InnerFile>
    {
        let marked = self.marked();
        return self.inner.found.as_ref()?.iter().find(|file| return file.at == marked.start && file.at.saturating_add(file.length) == marked.end);
    }

    /// Write files that were found into a folder.
    pub(crate) fn take_out_inner(&mut self, context: &egui::Context, files: Vec<InnerFile>, folder: PathBuf) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let source = content(open)?;
        let from = open.file.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let is_unpacked = !self.inner.stays_packed;
        self.inner.said = None;
        self.inner.writing = Some(Job::begin(context, move |progress| {
            progress.total.store(files.len(), Ordering::Relaxed);
            let done = take_out_files(&source, &files, &from, is_unpacked, &folder, &|done| {
                progress.done.store(done, Ordering::Relaxed);
                return is_going_on(progress);
            })?;
            return Ok(format!("{} of {} files written to {}", done.len(), files.len(), folder.display()));
        }));
        return Ok(());
    }
}
