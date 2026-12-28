//! What Steam keeps about the game that is open, read off the window's thread,
//! and how the page about it is looked at.

use eframe::egui;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use super::completion_panel::Checklist;
use super::panel_load::PanelLoad;
use crate::capabilities::progress::AchievementStanding;
use crate::prelude::{Path, PathBuf};
use crate::workspace::steam_play::{SteamGame, steam_game};

/// How often Steam's files are looked at again while the page is open or the
/// game runs. Reading them takes a fraction of a second.
const LOOK_AGAIN: Duration = Duration::from_secs(45);

/// For so long they are looked at more often once the game was closed.
const LOOK_AFTER: Duration = Duration::from_secs(100);
const LOOK_AGAIN_AFTER: Duration = Duration::from_secs(10);

/// Which achievements are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AwardFilter
{
    #[default]
    All,
    ToGet,
    Unlocked,
}

/// Which achievement comes first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AwardOrder
{
    /// The one with the least left, then those that were unlocked, the newest first.
    #[default]
    Nearest,
    /// The one that most players have.
    Easiest,
    Rarest,
    Name,
}

/// How far the open save is with each achievement, and what that was worked out from.
struct Standings
{
    /// Which read of the save, and which look at Steam's files.
    save_read: u64,
    looked: Instant,
    each: Arc<Vec<AchievementStanding>>,
}

#[derive(Default)]
pub(crate) struct SteamPanelState
{
    pub(crate) shown: Option<Arc<SteamGame>>,
    pub(crate) error: Option<String>,
    /// Steam was asked about this folder, whatever it said.
    pub(crate) has_answer: bool,
    pub(crate) search: String,
    pub(crate) filter: AwardFilter,
    pub(crate) order: AwardOrder,
    /// The hidden achievements that the user wanted to read.
    pub(crate) revealed: BTreeSet<String>,
    /// The names of those unlocked since the window was opened, the newest last,
    /// until they were told.
    pub(crate) just_unlocked: Vec<String>,
    root: PathBuf,
    revision: u64,
    looked: Option<Instant>,
    /// When somebody last wanted to see it, or the game ran.
    watched: Option<Instant>,
    /// The next look asks what is public on the web too.
    is_online_wanted: bool,
    /// The look that runs does.
    is_online: bool,
    standings: Option<Standings>,
    load: PanelLoad<Option<SteamGame>>,
}

impl SteamPanelState
{
    /// Take a finished read, and start one for another game. While `is_watching`
    /// Steam's files are looked at again from time to time.
    pub(crate) fn follow(&mut self, context: &egui::Context, root: &Path, is_watching: bool)
    {
        if self.root != root
        {
            *self = Self { root: root.to_path_buf(), revision: self.revision.wrapping_add(1), ..Self::default() };
        }
        if let Some(result) = self.load.take_finished()
        {
            self.take(result);
        }
        // Steam writes down how long the game was played once it is closed.
        let is_after = !is_watching && self.watched.is_some();
        if is_watching
        {
            self.watched = Some(Instant::now());
        }
        else if self.watched.is_some_and(|watched| return watched.elapsed() >= LOOK_AFTER)
        {
            self.watched = None;
        }
        if self.watched.is_some()
        {
            let again = if is_after { LOOK_AGAIN_AFTER } else { LOOK_AGAIN };
            if self.looked.is_some_and(|looked| return looked.elapsed() >= again) && !self.load.is_running()
            {
                self.read_again(false);
            }
            context.request_repaint_after(again);
        }
        if self.load.is_behind(self.revision)
        {
            self.is_online = std::mem::take(&mut self.is_online_wanted);
            let (root, is_online) = (self.root.clone(), self.is_online);
            self.load.start_if_behind(context, self.revision, move || return steam_game(&root, is_online).map_err(|err| return err.to_string()));
        }
    }

    fn take(&mut self, result: Result<Option<SteamGame>, String>)
    {
        self.has_answer = true;
        self.looked = Some(Instant::now());
        self.is_online = false;
        match result
        {
            Ok(game) =>
            {
                self.error = None;
                if let (Some(before), Some(now)) = (&self.shown, &game)
                {
                    self.just_unlocked.extend(newly_unlocked(before, now));
                }
                self.shown = game.map(Arc::new);
            }
            Err(error) => self.error = Some(error),
        }
    }

    /// Read Steam's files again; with `is_online`, ask what is public on the web too.
    pub(crate) fn read_again(&mut self, is_online: bool)
    {
        self.is_online_wanted |= is_online;
        self.revision = self.revision.wrapping_add(1);
    }

    pub(crate) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    pub(crate) fn is_asking_online(&self) -> bool
    {
        return self.is_online_wanted || self.is_online;
    }

    /// How far the save of `checklist` is with each achievement. `save_read`
    /// changes with every read of a save.
    pub(crate) fn standings(&mut self, checklist: Option<&Checklist>, save_read: u64) -> Arc<Vec<AchievementStanding>>
    {
        let ties = self.shown.as_ref().and_then(|game| return game.ties.as_ref());
        let (Some(checklist), Some(ties), Some(looked)) = (checklist, ties, self.looked) else
        {
            return Arc::default();
        };
        if let Some(known) = self.standings.as_ref().filter(|known| return known.save_read == save_read && known.looked == looked)
        {
            return known.each.clone();
        }
        let each = Arc::new(ties.in_save(&checklist.data.progress, &checklist.data.annotated, &checklist.report));
        self.standings = Some(Standings { save_read, looked, each: each.clone() });
        return each;
    }
}

/// The names of the achievements that `now` has and `before` had not.
fn newly_unlocked(before: &SteamGame, now: &SteamGame) -> Vec<String>
{
    let had: BTreeSet<&str> = before.app.achievements.iter().filter(|award| return award.unlocked).map(|award| return award.id.as_str()).collect();
    let has = now.app.achievements.iter().filter(|award| return award.unlocked && !had.contains(award.id.as_str()));
    return has.map(|award| return award.name.clone()).collect();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::steam_play::{Achievement, SteamApp};

    fn game(unlocked: &[&str]) -> SteamGame
    {
        let achievements = ["a", "b", "c"].map(|id| {
            return Achievement { id: id.to_string(), name: format!("Award {id}"), unlocked: unlocked.contains(&id), ..Achievement::default() };
        });
        return SteamGame { app: SteamApp { achievements: achievements.to_vec(), ..SteamApp::default() }, ..SteamGame::default() };
    }

    #[test]
    fn what_was_unlocked_between_two_looks_is_told_once()
    {
        let mut panel = SteamPanelState::default();
        panel.take(Ok(Some(game(&["a"]))));
        assert!(panel.just_unlocked.is_empty(), "what was there at the first look is no news");
        panel.take(Ok(Some(game(&["a", "c"]))));
        assert_eq!(std::mem::take(&mut panel.just_unlocked), ["Award c"]);
        panel.take(Ok(Some(game(&["a", "c"]))));
        assert!(panel.just_unlocked.is_empty());
        panel.take(Err("locked".to_string()));
        assert!(panel.shown.is_some() && panel.error.is_some(), "a failed look leaves what is known");
    }

    #[test]
    fn a_question_for_the_web_waits_for_the_look_that_runs()
    {
        let mut panel = SteamPanelState::default();
        panel.read_again(true);
        panel.take(Ok(None));
        assert!(panel.is_asking_online(), "the look that ended had begun before the question");
    }
}
