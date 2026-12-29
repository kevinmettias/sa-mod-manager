//! Finding out how the open file keeps its checksum, and keeping it right.

use std::sync::atomic::Ordering;
use eframe::egui;
use crate::byte_editing::checksum_rule::{ChecksumRule, find_rules};
use crate::prelude::AppError;
use super::BytesPanelState;
use super::super::own_thread::Job;

/// How finely the work done is told to the bar.
const PARTS: f32 = 1000.0;

#[derive(Default)]
pub(crate) struct ChecksumSearch
{
    pub(crate) looking: Option<Job<Vec<ChecksumRule>>>,
    /// Nothing until somebody looked.
    pub(crate) found: Option<Vec<ChecksumRule>>,
}

impl BytesPanelState
{
    /// Have a thread look which checksum the file as it was opened has. A file that it is compared with has to fit too.
    pub(crate) fn look_for_checksum(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let bytes = open.file.held_bytes()?.to_vec();
        let other = open.compared.as_ref().map(|compared| return compared.bytes()).transpose()?;
        self.checksum.found = None;
        self.checksum.looking = Some(Job::begin(context, move |progress| {
            progress.total.store(1000, Ordering::Relaxed);
            let others: Vec<&[u8]> = other.iter().map(Vec::as_slice).collect();
            return Ok(find_rules(&bytes, &others, &|part| {
                #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a bar shows a hundredth at the finest")]
                progress.done.store((part.clamp(0.0, 1.0) * PARTS) as usize, Ordering::Relaxed);
                return !progress.is_cancelled.load(Ordering::Relaxed);
            }));
        }));
        return Ok(());
    }

    pub(crate) fn follow_checksum(&mut self) -> Result<(), AppError>
    {
        if let Some(done) = self.checksum.looking.as_ref().and_then(Job::take)
        {
            self.checksum.looking = None;
            self.checksum.found = Some(done?);
        }
        return Ok(());
    }

    /// Keep the checksum right by this rule when the file is written, or leave it alone.
    pub(crate) fn keep_checksum(&mut self, rule: Option<ChecksumRule>) -> Result<(), AppError>
    {
        let Some(open) = &mut self.open else
        {
            return Ok(());
        };
        return match rule
        {
            Some(rule) => open.file.keep_checksum(rule),
            None =>
            {
                open.file.leave_checksum();
                Ok(())
            }
        };
    }
}
