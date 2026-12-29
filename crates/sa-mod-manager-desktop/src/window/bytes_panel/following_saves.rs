//! Following the saves that the game writes: the next one is opened by itself, beside what it was before.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use eframe::egui;
use crate::byte_editing::comparison::joined;
use crate::prelude::AppError;
use crate::workspace::byte_files::SaveFollower;
use super::{BytesPanelState, BytesSide};

const LOOK_EVERY: Duration = Duration::from_millis(900);

/// The game whose saves are followed.
pub(crate) struct FollowedSaves
{
    follower: SaveFollower,
    looked: Instant,
    /// How many were written since.
    pub(crate) count: usize,
    /// The places that change in every save, whatever is done in the game.
    pub(crate) ignored: Vec<Range<u64>>,
    /// The same by the names of a template, as such a place can move.
    pub(crate) ignored_names: BTreeSet<String>,
    /// The copy of the save before the newest one.
    before: Option<PathBuf>,
}

impl FollowedSaves
{
    pub(crate) fn folder(&self) -> &Path
    {
        return self.follower.folder();
    }
}

impl BytesPanelState
{
    /// Follow the saves that begin with the open one, or leave that again.
    pub(crate) fn follow_saves(&mut self, is_wanted: bool) -> Result<(), AppError>
    {
        let path = self.open.as_ref().map(|open| return open.file.path().to_path_buf());
        self.saves = match path.filter(|_| return is_wanted)
        {
            Some(path) => Some(FollowedSaves { follower: SaveFollower::of(&path)?, looked: Instant::now(), count: 0, ignored: Vec::new(), ignored_names: BTreeSet::new(), before: None }),
            None => None,
        };
        if is_wanted
        {
            self.side = BytesSide::Compared;
        }
        return Ok(());
    }

    /// Open the next save when the game has written one. Says whether it has.
    pub(crate) fn look_for_save(&mut self, context: &egui::Context) -> Result<bool, AppError>
    {
        // What is changed here would be lost with another file in its place, so the game's saves wait.
        if self.saves.is_none() || self.has_unwritten()
        {
            return Ok(false);
        }
        context.request_repaint_after(LOOK_EVERY);
        let Some(saves) = self.saves.as_mut().filter(|saves| return saves.looked.elapsed() >= LOOK_EVERY) else
        {
            return Ok(false);
        };
        saves.looked = Instant::now();
        let Some(new) = saves.follower.look()? else
        {
            return Ok(false);
        };
        saves.count = saves.count.saturating_add(1);
        saves.before = Some(new.before.clone());
        let (saves, side, place) = (self.saves.take(), self.side, (self.cursor, self.anchor, self.first_row));
        let rule = self.open.as_ref().and_then(|open| return open.file.checksum_rule().copied());
        let (template, mut named) = (self.templates.last.take(), std::mem::take(&mut self.named));
        named.renew();
        self.open(&new.path)?;
        self.saves = saves;
        (self.templates.last, self.named) = (template, named);
        // It is the same save further on, so one looks at the same place in it.
        (self.cursor, self.anchor, self.first_row) = place;
        if rule.is_some()
        {
            // A rule that does not fit any more was no rule.
            let _ = self.keep_checksum(rule);
        }
        self.compare_with(&new.before)?;
        self.side = if side == BytesSide::Values { side } else { BytesSide::Compared };
        return Ok(true);
    }

    /// Whether the open save is compared with the one before it, and not with a file that somebody chose.
    pub(crate) fn is_beside_the_save_before(&self) -> bool
    {
        let compared = self.open.as_ref().and_then(|open| return open.compared.as_ref());
        let before = self.saves.as_ref().and_then(|saves| return saves.before.as_ref());
        return compared.zip(before).is_some_and(|(compared, before)| return compared.path == *before);
    }

    /// Leave the places out from now on that differ at the moment, as they change in every save.
    pub(crate) fn ignore_differences(&mut self) -> Result<(), AppError>
    {
        let compared = self.open.as_ref().and_then(|open| return open.compared.as_ref());
        let places: Vec<Range<u64>> = compared.iter().flat_map(|compared| return &compared.differences).map(|difference| return difference.first.clone()).collect();
        if let Some(saves) = &mut self.saves
        {
            saves.ignored = joined(saves.ignored.drain(..).chain(places).collect());
            saves.ignored_names.extend(self.named.found.iter().flat_map(|found| return &found.listed).map(|one| return one.name.clone()));
        }
        self.leave_names_out();
        return self.compare_again();
    }

    /// Show all differences again.
    pub(crate) fn ignore_nothing(&mut self) -> Result<(), AppError>
    {
        if let Some(saves) = &mut self.saves
        {
            saves.ignored.clear();
            saves.ignored_names.clear();
        }
        self.named.renew();
        return self.compare_again();
    }

    /// The manager wrote the open file itself, which is no save of the game.
    pub(super) fn own_write(&mut self) -> Result<(), AppError>
    {
        let path = self.open.as_ref().map(|open| return open.file.path().to_path_buf());
        if let Some((saves, path)) = self.saves.as_mut().zip(path)
        {
            saves.follower = SaveFollower::of(&path)?;
        }
        return Ok(());
    }
}
