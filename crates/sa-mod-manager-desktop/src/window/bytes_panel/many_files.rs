//! One search over all mods of the game, or over a folder. What it finds leads into the files.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use eframe::egui;
use crate::byte_editing::search::SearchOptions;
use crate::prelude::AppError;
use crate::workspace::byte_files::{FoundInFiles, files_of_folder, files_of_mods, find_in_files, name_insides};
use super::BytesPanelState;
use super::super::own_thread::Job;

/// So many places of each file are listed.
const MOST_IN_EACH: usize = 20;

/// A line of the list: a file, or a place in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ManyRow
{
    File(usize),
    Place(usize, usize),
}

/// The search over many files, which stays when another file is opened.
#[derive(Default)]
pub(crate) struct SearchOfMany
{
    running: Option<Job<FoundInFiles>>,
    pub(crate) found: Option<Arc<FoundInFiles>>,
    pub(crate) rows: Vec<ManyRow>,
    /// Where to go once this file is open: the place and how long it is.
    goes_to: Option<(PathBuf, u64, u64)>,
}

impl SearchOfMany
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.running.is_some();
    }

    /// Where to go in the file that was opened just now.
    pub(super) fn place_in(&mut self, path: &Path) -> Option<(u64, u64)>
    {
        return self.goes_to.take().filter(|(own, _, _)| return own == path).map(|(_, at, length)| return (at, length));
    }
}

impl BytesPanelState
{
    /// Search the files of a folder for what stands in the search field, or without one those of every mod.
    pub(crate) fn find_in_many(&mut self, context: &egui::Context, game_root: &Path, folder: Option<PathBuf>) -> Result<(), AppError>
    {
        let query = self.query()?;
        let root = game_root.to_path_buf();
        self.many.found = None;
        self.many.rows.clear();
        self.many.running = Some(Job::begin(context, move |progress| {
            let groups = match folder
            {
                Some(folder) => files_of_folder(&folder, &[])?,
                None => files_of_mods(&root, &[])?,
            };
            let options = SearchOptions { limit: MOST_IN_EACH, ..SearchOptions::default() };
            let mut found = find_in_files(&groups, &query, options, &progress.is_cancelled);
            name_insides(&mut found, Some(&root));
            return Ok(found);
        }));
        return Ok(());
    }

    pub(crate) fn follow_many(&mut self) -> Result<(), AppError>
    {
        let Some(done) = self.many.running.as_ref().and_then(Job::take) else
        {
            return Ok(());
        };
        self.many.running = None;
        let found = done?;
        self.many.rows = found.files.iter().enumerate().flat_map(|(file, found)| {
            return std::iter::once(ManyRow::File(file)).chain((0..found.places.len()).map(move |place| return ManyRow::Place(file, place)));
        }).collect();
        self.many.found = Some(Arc::new(found));
        return Ok(());
    }

    pub(crate) fn stop_many(&mut self)
    {
        if let Some(job) = &self.many.running
        {
            job.stop();
        }
    }

    /// The file that a line leads to. The place in it is gone to as soon as the file is open.
    pub(crate) fn follow_row(&mut self, row: ManyRow) -> Option<PathBuf>
    {
        let found = Arc::clone(self.many.found.as_ref()?);
        let (file, place) = match row
        {
            ManyRow::File(file) => (file, 0),
            ManyRow::Place(file, place) => (file, place),
        };
        let file = found.files.get(file)?;
        let place = file.places.get(place)?.found;
        let length = u64::try_from(place.length).unwrap_or(1);
        if self.open.as_ref().is_some_and(|open| return open.file.path() == file.path)
        {
            self.go_to(place.at, length);
            return None;
        }
        self.many.goes_to = Some((file.path.clone(), place.at, length));
        return Some(file.path.clone());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;
    use std::time::{Duration, Instant};

    #[test]
    fn a_place_in_another_file_is_opened_and_the_list_stays()
    {
        let root = test_fixture_root("bytes-many");
        let folder = root.join("many");
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("one.bin"), b"--gold").expect("a file");
        std::fs::write(folder.join("two.bin"), b"gold----GOLD").expect("a file");
        let mut panel = BytesPanelState { search: "gold".to_string(), search_kind: "text".to_string(), ..BytesPanelState::default() };
        panel.find_in_many(&egui::Context::default(), &root, Some(folder.clone())).expect("it begins");
        let begun = Instant::now();
        while panel.many.is_busy()
        {
            assert!(begun.elapsed() < Duration::from_secs(20), "the search does not end");
            std::thread::sleep(Duration::from_millis(5));
            panel.follow_many().expect("it ends");
        }
        assert_eq!(panel.many.rows, [ManyRow::File(0), ManyRow::Place(0, 0), ManyRow::File(1), ManyRow::Place(1, 0), ManyRow::Place(1, 1)]);
        let path = panel.follow_row(ManyRow::Place(1, 1)).expect("a file to open");
        panel.open(&path).expect("opened");
        assert_eq!((panel.marked(), panel.many.rows.len()), (8..12, 5));
        assert_eq!(panel.follow_row(ManyRow::File(1)), None, "it is open already");
        assert_eq!(panel.marked(), 0..4);
        // A file that is opened in another way begins at its beginning.
        panel.follow_row(ManyRow::Place(0, 0)).expect("a file to open");
        panel.open(&path).expect("opened");
        assert_eq!(panel.cursor, 0);
    }
}
