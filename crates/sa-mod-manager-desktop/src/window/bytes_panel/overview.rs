//! How full the open file is, and which bytes are in it.

use eframe::egui;
use crate::byte_editing::laid_key::{LaidKey, find_key};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::survey::{EntropyBlock, Histogram, survey};
use crate::prelude::AppError;
use crate::workspace::byte_files::take_key_off;
use super::BytesPanelState;
use super::template_run::content;
use super::super::own_thread::Job;

/// As many as the graph has room for.
const BLOCKS: u64 = 200;
/// No save is larger, and a key lies over saves.
const LARGEST_WITH_KEY: usize = 64 * 1024 * 1024;

pub(crate) struct SurveyedFile
{
    pub(crate) counts: Histogram,
    pub(crate) blocks: Vec<EntropyBlock>,
    pub(crate) end: u64,
    /// The key that lies over all of it, when there is one that can be worked out.
    pub(crate) key: Option<LaidKey>,
}

#[derive(Default)]
pub(crate) struct SurveyOfFile
{
    reading: Option<Job<SurveyedFile>>,
    /// Nothing until somebody asked for it.
    pub(crate) found: Option<SurveyedFile>,
}

impl SurveyOfFile
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.reading.is_some();
    }
}

impl BytesPanelState
{
    /// Take in what a thread counted, and have it counted when nobody did yet.
    pub(crate) fn follow_survey(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        if self.survey.found.is_none() && self.survey.reading.is_none()
        {
            let source = content(open)?;
            self.survey.reading = Some(Job::begin(context, move |_| {
                let (counts, blocks) = survey(&source, BLOCKS).map_err(AppError::Usage)?;
                let key = usize::try_from(source.end()).ok().filter(|length| return *length <= LARGEST_WITH_KEY).and_then(|length| return find_key(&source.bytes_up_to(0, length)));
                return Ok(SurveyedFile { counts, blocks, end: source.end(), key });
            }));
        }
        if let Some(done) = self.survey.reading.as_ref().and_then(Job::take)
        {
            self.survey.reading = None;
            self.survey.found = Some(done?);
        }
        return Ok(());
    }
}

impl BytesPanelState
{
    /// Open the file without the key that lies over it. When that is written, the key goes over it again, and it goes
    /// back into the file that is open now.
    pub(crate) fn open_without_key(&mut self) -> Result<(), AppError>
    {
        if self.has_unwritten()
        {
            return Err(AppError::Usage("write or undo the changes of this file first: it is read as it is written".to_string()));
        }
        let Some((open, key)) = self.open.as_ref().zip(self.survey.found.as_ref().and_then(|survey| return survey.key.as_ref())) else
        {
            return Ok(());
        };
        let (path, from) = take_key_off(&open.file, key)?;
        self.open(&path)?;
        if let Some(open) = &mut self.open
        {
            open.from = Some(from);
        }
        return Ok(());
    }
}
