//! How full the open file is, and which bytes are in it.

use eframe::egui;
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::survey::{EntropyBlock, Histogram, survey};
use crate::prelude::AppError;
use super::BytesPanelState;
use super::template_run::content;
use super::super::own_thread::Job;

/// As many as the graph has room for.
const BLOCKS: u64 = 200;

pub(crate) struct SurveyedFile
{
    pub(crate) counts: Histogram,
    pub(crate) blocks: Vec<EntropyBlock>,
    pub(crate) end: u64,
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
                return Ok(SurveyedFile { counts, blocks, end: source.end() });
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
