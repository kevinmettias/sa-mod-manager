//! A value that is known in the open file and in others, and the places where it can be kept.

use std::path::PathBuf;
use eframe::egui;
use crate::live_memory::follow::{Followed, follow};
use crate::prelude::AppError;
use crate::workspace::byte_files::ByteFile;
use super::BytesPanelState;
use super::super::own_thread::Job;

const MOST_PLACES: usize = 1000;

#[derive(Default)]
pub(crate) struct ValueFollowing
{
    /// What the value is in the open file.
    pub(crate) here: String,
    /// The other files, and what it is in each.
    pub(crate) others: Vec<(PathBuf, String)>,
    looking: Option<Job<Vec<Followed>>>,
    pub(crate) found: Option<Vec<Followed>>,
}

impl ValueFollowing
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.looking.is_some();
    }

    /// Why it cannot be looked for yet, or nothing.
    pub(crate) fn why_not(&self) -> &'static str
    {
        return match (self.others.is_empty(), self.here.trim().is_empty() || self.others.iter().any(|(_, wish)| return wish.trim().is_empty()))
        {
            (true, _) => "Add another save first.",
            (false, true) => "Say what the value is in each file.",
            (false, false) => "",
        };
    }
}

impl BytesPanelState
{
    /// Look for the places that have in each file what was said.
    pub(crate) fn follow_value(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let mut files = vec![open.file.held_bytes()?.to_vec()];
        let mut wishes = vec![self.following.here.trim().to_string()];
        for (path, wish) in &self.following.others
        {
            files.push(ByteFile::open(path)?.held_bytes()?.to_vec());
            wishes.push(wish.trim().to_string());
        }
        self.following.found = None;
        self.following.looking = Some(Job::begin(context, move |_| {
            let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
            let wishes: Vec<&str> = wishes.iter().map(String::as_str).collect();
            return follow(&files, &wishes, None, MOST_PLACES).map_err(AppError::Usage);
        }));
        return Ok(());
    }

    pub(crate) fn follow_following(&mut self) -> Result<(), AppError>
    {
        if let Some(done) = self.following.looking.as_ref().and_then(Job::take)
        {
            self.following.looking = None;
            self.following.found = Some(done?);
        }
        return Ok(());
    }
}
