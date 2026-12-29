//! The names in the open program, and which of its code uses the place at the cursor.

use std::sync::Arc;
use eframe::egui;
use crate::byte_editing::source::ByteSource;
use crate::prelude::AppError;
use crate::workspace::code_names::{CodeNames, CodeUse};
use super::BytesPanelState;
use super::template_run::content;
use super::super::own_thread::Job;

/// What was found out about one place.
pub(crate) struct UsesOfPlace
{
    pub(crate) address: u64,
    pub(crate) uses: Vec<CodeUse>,
}

/// The code side of the page.
#[derive(Default)]
pub(crate) struct CodeOfFile
{
    /// The names, and how many changes the file had when they were read. Nothing when it is no program.
    names: Option<(usize, Option<Arc<CodeNames>>)>,
    looking: Option<Job<UsesOfPlace>>,
    pub(crate) uses: Option<UsesOfPlace>,
}

impl CodeOfFile
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.looking.is_some();
    }
}

impl BytesPanelState
{
    /// The names in the open file, read again after a change.
    pub(crate) fn code_names(&mut self) -> Option<Arc<CodeNames>>
    {
        let document = &self.open.as_ref()?.file.document;
        let changes = document.undo_labels().count();
        if let Some((_, names)) = self.code.names.as_ref().filter(|(own, _)| return *own == changes)
        {
            return names.clone();
        }
        let is_program = document.bytes_up_to(0, 2) == b"MZ";
        let bytes = is_program.then(|| return document.bytes(0, usize::try_from(document.end()).ok()?)).flatten();
        let names = bytes.and_then(|bytes| return CodeNames::of(&bytes, None)).map(Arc::new);
        self.code.names = Some((changes, names.clone()));
        return names;
    }

    /// Look for the code that uses the byte at the cursor.
    pub(crate) fn find_uses(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let at = self.marked().start;
        let (Some(names), Some(open)) = (self.code_names(), &self.open) else
        {
            return Ok(());
        };
        let address = names.image().address_of(at).ok_or_else(|| return AppError::Usage("this place is in the file alone, and nowhere in the running program".to_string()))?;
        let source = content(open)?;
        self.code.uses = None;
        self.code.looking = Some(Job::begin(context, move |_| {
            let uses = names.uses(&[address], &names.read_file(&source));
            return Ok(UsesOfPlace { address, uses });
        }));
        return Ok(());
    }

    pub(crate) fn follow_uses(&mut self) -> Result<(), AppError>
    {
        if let Some(done) = self.code.looking.as_ref().and_then(Job::take)
        {
            self.code.looking = None;
            self.code.uses = Some(done?);
        }
        return Ok(());
    }
}
