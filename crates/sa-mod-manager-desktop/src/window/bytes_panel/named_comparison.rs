//! Two files beside each other by the values that a template finds in them, and not by their bytes: what stands behind
//! a list that has grown is still told apart from what really changed.

use std::path::{Path, PathBuf};
use eframe::egui;
use crate::byte_templates::{RunOptions, ValueDifferences, compared};
use crate::prelude::AppError;
use crate::workspace::byte_files::HeldBytes;
use crate::workspace::file_templates::read_template;
use super::BytesPanelState;
use super::template_run::{MOST_FIELDS, MOST_STEPS, content};
use super::super::own_thread::Job;

/// More are counted, but not listed.
const MOST_LISTED: usize = 20_000;

#[derive(Default)]
pub(crate) struct NamedComparison
{
    pub(crate) is_on: bool,
    /// Only the names with this in them are listed.
    pub(crate) search: String,
    running: Option<Job<ValueDifferences>>,
    /// What is different: here, and in the other file.
    pub(crate) found: Option<ValueDifferences>,
    /// The template and the number of changes of the open file that it was looked for with.
    asked_for: Option<(PathBuf, usize)>,
}

impl NamedComparison
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.running.is_some();
    }

    /// What was found does not fit any more, so it is to be looked for again.
    pub(super) fn renew(&mut self)
    {
        *self = Self { is_on: self.is_on, search: std::mem::take(&mut self.search), ..Self::default() };
    }
}

impl BytesPanelState
{
    /// Compare by the values of this template from now on.
    pub(crate) fn compare_by_names(&mut self, template: &Path)
    {
        self.templates.last = Some(template.to_path_buf());
        self.named = NamedComparison { is_on: true, ..NamedComparison::default() };
    }

    /// Look for the differences when nobody did since the last change, and take in what a thread found.
    pub(crate) fn follow_names(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let Some(template) = self.templates.last.clone().filter(|_| return self.named.is_on) else
        {
            return Ok(());
        };
        let wanted = (template, self.changes());
        let both = self.open.as_ref().and_then(|open| return Some((open, open.compared.as_ref()?)));
        if let Some((open, compared_file)) = both.filter(|_| return self.named.asked_for.as_ref() != Some(&wanted))
        {
            let (own, other) = (content(open)?, HeldBytes::Memory(compared_file.bytes()?));
            let path = wanted.0.clone();
            self.named.asked_for = Some(wanted);
            self.named.running = Some(Job::begin(context, move |_| {
                let template = read_template(&path)?;
                let options = RunOptions { most_fields: MOST_FIELDS, most_steps: MOST_STEPS, ..RunOptions::default() };
                let (here, there) = (template.run(&own, &options), template.run(&other, &options));
                if let Some(fault) = here.fault.as_ref().filter(|_| return here.fields.is_empty())
                {
                    return Err(AppError::Usage(format!("the template stopped at {fault}")));
                }
                return Ok(compared((&here, &own), (&there, &other), MOST_LISTED));
            }));
        }
        if let Some(done) = self.named.running.as_ref().and_then(Job::take)
        {
            self.named.running = None;
            self.named.found = Some(done?);
            self.leave_names_out();
        }
        return Ok(());
    }

    /// Take the values out of the list that change in every save of the game.
    pub(super) fn leave_names_out(&mut self)
    {
        if let Some((found, saves)) = self.named.found.as_mut().zip(self.saves.as_ref())
        {
            let before = found.listed.len();
            found.listed.retain(|one| return !saves.ignored_names.contains(&one.name));
            found.count = found.count.saturating_sub(before.saturating_sub(found.listed.len()));
        }
    }
}
