//! The files that the page offers while none is open: those that were opened before, and the programs of the game.
//!
//! Which programs a game has is read from its package on the disk. That takes a moment, so it is done once and beside
//! the page, and not for every picture.

use std::path::{Path, PathBuf};
use eframe::egui;
use crate::game_launch::game_program_names;
use crate::workspace::byte_files::recent_files;
use super::super::own_thread::Job;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Offered
{
    pub(crate) recent: Vec<PathBuf>,
    pub(crate) programs: Vec<PathBuf>,
}

#[derive(Default)]
pub(crate) struct OfferedFiles
{
    looking: Option<Job<Offered>>,
    /// The folder of the game that was looked into.
    root: Option<PathBuf>,
    found: Offered,
}

impl OfferedFiles
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.looking.is_some();
    }

    /// What is offered for the game in this folder: what was found last, until the look is done.
    pub(crate) fn of(&mut self, context: &egui::Context, root: &Path) -> &Offered
    {
        if self.root.as_deref() != Some(root)
        {
            let folder = root.to_path_buf();
            *self = Self { root: Some(folder.clone()), ..Self::default() };
            self.looking = Some(Job::begin(context, move |_| {
                let programs = game_program_names(&folder).into_iter().map(|name| return folder.join(name)).filter(|program| return program.is_file());
                return Ok(Offered { recent: recent_files(), programs: programs.collect() });
            }));
        }
        if let Some(done) = self.looking.as_ref().and_then(Job::take)
        {
            self.looking = None;
            self.found = done.unwrap_or_default();
        }
        return &self.found;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn it_is_looked_once_for_each_game()
    {
        let context = egui::Context::default();
        let (one, two) = (crate::test_support::test_fixture_root("offered-one"), crate::test_support::test_fixture_root("offered-two"));
        let mut offered = OfferedFiles::default();
        let begun = std::time::Instant::now();
        offered.of(&context, &one);
        assert!(offered.is_busy());
        while offered.is_busy()
        {
            assert!(begun.elapsed() < std::time::Duration::from_secs(60), "it takes too long");
            std::thread::sleep(std::time::Duration::from_millis(5));
            offered.of(&context, &one);
        }
        assert_eq!(offered.of(&context, &one), &Offered::default());
        assert!(!offered.is_busy(), "what is known is not looked for again");
        offered.of(&context, &two);
        assert!(offered.is_busy());
    }
}
