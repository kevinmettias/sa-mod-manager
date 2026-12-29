//! The files that stand inside of the open one, looked for and taken out by a thread of their own.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use crate::byte_editing::inner_files::{InnerFile, InnerSearch, inner_files, take_out, texture};
use crate::byte_editing::source::ByteSource;
use crate::live_memory::scan::Progress;
use crate::prelude::AppError;
use crate::workspace::byte_files::{take_out_files, unpack_part};
use crate::workspace::decode_image_bytes;
use super::BytesPanelState;
use super::template_run::content;
use super::super::own_thread::Job;

const MOST_FILES: usize = 10_000;
/// A picture of more bytes than this is not shown at once.
const LARGEST_SHOWN: u64 = 64 * 1024 * 1024;

/// What there is to see of a file in the list.
pub(crate) enum Preview
{
    Picture(TextureHandle),
    /// Why there is nothing to see.
    None(String),
}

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
    looking: Option<(InnerFile, Job<ColorImage>)>,
    seen: Option<(InnerFile, Preview)>,
    /// What came of taking them out.
    pub(crate) said: Option<String>,
}

impl InnerFilesOfFile
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.reading.is_some() || self.looking.is_some() || self.writing.is_some();
    }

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

/// Whether it is of a kind that can be shown.
fn is_picture(file: &InnerFile) -> bool
{
    return matches!(file.content(), "png" | "jpg" | "bmp" | "dds");
}

fn picture_of(bytes: &[u8]) -> Result<ColorImage, AppError>
{
    if let Some((width, height, dots)) = texture(bytes)
    {
        return Ok(ColorImage::from_rgba_unmultiplied([width, height], dots.as_flattened()));
    }
    if bytes.starts_with(b"DDS ")
    {
        return Err(AppError::Usage("this kind of texture has colours that a screen cannot show, or is not known".to_string()));
    }
    let picture = decode_image_bytes(bytes)?;
    let size = [picture.width, picture.height].map(|side| return usize::try_from(side).unwrap_or(0));
    return Ok(ColorImage::from_rgba_unmultiplied(size, &picture.rgba));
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

    /// What there is to see of the marked file. Nothing when it is no picture, or while that is looked at.
    pub(crate) fn preview(&mut self, context: &egui::Context) -> Result<Option<&Preview>, AppError>
    {
        let Some(file) = self.marked_inner_file().filter(|file| return is_picture(file)).cloned() else
        {
            return Ok(None);
        };
        let is_seen = self.inner.seen.as_ref().is_some_and(|(own, _)| return *own == file);
        let is_looked_at = self.inner.looking.as_ref().is_some_and(|(own, _)| return *own == file);
        if !is_seen && !is_looked_at && let Some(open) = &self.open
        {
            let source = content(open)?;
            let own = file.clone();
            self.inner.looking = Some((file.clone(), Job::begin(context, move |_| {
                if own.length.max(own.packed.map_or(0, |packed| return packed.length)) > LARGEST_SHOWN
                {
                    return Err(AppError::Usage("it is too large to be shown here".to_string()));
                }
                let mut bytes = Vec::new();
                take_out(&source, &own, true, &mut bytes).map_err(AppError::Usage)?;
                return picture_of(&bytes);
            })));
        }
        if let Some(done) = self.inner.looking.as_ref().and_then(|(_, job)| return job.take())
        {
            self.inner.looking = None;
            let preview = match done
            {
                Ok(image) => Preview::Picture(context.load_texture("bytes_inner_file", image, TextureOptions::LINEAR)),
                Err(why) => Preview::None(why.to_string()),
            };
            self.inner.seen = Some((file.clone(), preview));
        }
        return Ok(self.inner.seen.as_ref().filter(|(own, _)| return *own == file).map(|(_, preview)| return preview));
    }

    /// Open what is in the marked packed file. When it is written, it goes back into the file that is open now.
    pub(crate) fn open_packed(&mut self) -> Result<(), AppError>
    {
        if self.has_unwritten()
        {
            return Err(AppError::Usage("write or undo the changes of this file first: the packed part is read from it as it is written".to_string()));
        }
        let Some((open, part)) = self.open.as_ref().zip(self.marked_inner_file()) else
        {
            return Ok(());
        };
        let (path, from) = unpack_part(&open.file, part)?;
        self.open(&path)?;
        if let Some(open) = &mut self.open
        {
            open.from = Some(from);
        }
        return Ok(());
    }

    /// Go back to the file that the open part is from.
    pub(crate) fn back_to_whole(&mut self) -> Result<(), AppError>
    {
        if self.has_unwritten()
        {
            return Err(AppError::Usage("write or undo the changes of this part first".to_string()));
        }
        let Some(from) = self.open.as_ref().and_then(|open| return open.from.clone()) else
        {
            return Ok(());
        };
        self.open(&from.file)?;
        self.go_to(from.at, 1);
        return self.keep_checksum(from.rule);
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
