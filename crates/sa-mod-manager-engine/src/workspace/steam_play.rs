//! What Steam keeps about a game, and what became of it since the last look: the
//! page of the window, the `steam` commands and the launch all ask here.
//!
//! Steam's files are read and never written. Only [`steam_game`] with `online`
//! goes over the network, and it sends the number of the game and nothing else.

mod kept_records;
mod known_plays;
mod online_answers;
mod saved_progress;
mod steam_files;
#[cfg(test)]
mod tests;
mod web_links;

use crate::capabilities::progress::load_achievement_ties;
use crate::platform::user_folders::are_the_persons_folders_in_use;
use crate::prelude::{AppError, Path, PathBuf, Serialize, log_warn};
use crate::reporting::{local_day, unix_now};
use self::kept_records::KeptRecords;

pub use sa_mod_manager_steam::achievements::{Achievement, ReportedProgress, Stat};
pub use sa_mod_manager_steam::app::{Dlc, Gap, SteamApp};
pub use sa_mod_manager_steam::catalog::CatalogEntry;
pub use sa_mod_manager_steam::days::DayOfPlay;
pub use sa_mod_manager_steam::history::{Change, Event, Seen, SteamHistory};
pub use sa_mod_manager_steam::install::{Depot, Install};
pub use sa_mod_manager_steam::online::{NewsItem, OnlineFacts, PlayersThen, StoreFacts};
pub use sa_mod_manager_steam::pictures::{Picture, PictureKind};
pub use sa_mod_manager_steam::played::{CloudState, Played, Screenshot};
pub use sa_mod_manager_steam::sessions::{PlaySession, WhatRan};
pub use sa_mod_manager_steam::web_pages::{WebPage, build_page, web_page, web_pages};
pub use crate::capabilities::progress::{AchievementStanding, AchievementTies, LeftForAchievement};
pub use self::saved_progress::{SavedAchievement, SavedAchievements, achievements_in_saves};
pub use self::steam_files::{SteamFiles, app_of_folder, folder_of_app, pictures_of_game};
pub use self::web_links::{SteamLink, open_in_browser, play_through_steam};

/// One game with everything Steam and the manager's own record say about it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SteamGame
{
    pub app: SteamApp,
    /// What changed from look to look, and the times the game was played.
    pub history: SteamHistory,
    /// How much was played on each day of which there is a record, the oldest
    /// first. The total is `app.played`: it goes back further.
    pub days: Vec<DayOfPlay>,
    /// How many minutes of the known times only the manager was open. Steam
    /// counts them in `app.played`, as it started the manager for the game.
    pub manager_minutes: u64,
    /// What the game's package says about its achievements.
    #[serde(skip)]
    pub ties: Option<AchievementTies>,
    pub links: Vec<SteamLink>,
    /// What was asked online the last time, with its dates.
    pub online: Option<OnlineFacts>,
    /// What went wrong besides: the rest holds all the same.
    pub problems: Vec<String>,
    /// How many changes this look added to the history.
    pub new_events: usize,
}

/// The last time that the game in a folder was played, as far as it was written down by
/// now. Steam is not looked at again, and nothing is written.
pub fn last_play(game_root: &Path) -> Option<PlaySession>
{
    let (app_id, library) = app_of_folder(game_root)?;
    let files = SteamFiles::find(Some(library)).ok()?;
    let history = KeptRecords::of_the_person()?.read_history(files.account.as_deref(), &app_id).ok()??;
    return history.plays().max_by_key(|play| return play.ended_unix).cloned();
}

/// What Steam and the manager know of the game in one folder. Notes what changed
/// since the last look. `online` asks Steam's public pages too. Nothing for a
/// game that does not lie in a Steam library.
pub fn steam_game(game_root: &Path, online: bool) -> Result<Option<SteamGame>, AppError>
{
    let Some((app_id, library)) = app_of_folder(game_root) else
    {
        return Ok(None);
    };
    let files = SteamFiles::find(Some(library))?;
    let records = KeptRecords::of_the_person();
    let look = Look { app_id: &app_id, game_root: Some(game_root), files: &files, records: records.as_ref(), played: None };
    return Ok(Some(look.at_game(asker(online))));
}

/// The same for the number of an app, whether the manager knows a folder of it
/// or not. An app that nothing on this computer knows is an error.
pub fn steam_game_of_app(app_id: &str, online: bool) -> Result<SteamGame, AppError>
{
    let game_root = folder_of_app(app_id);
    let files = SteamFiles::find(None)?;
    let records = KeptRecords::of_the_person();
    let look = Look { app_id, game_root: game_root.as_deref(), files: &files, records: records.as_ref(), played: None };
    let game = look.at_game(asker(online));
    let is_known = game.app.name.is_some() || game.app.install.is_some() || game.app.played.is_some();
    if !is_known
    {
        return Err(AppError::Usage(format!("Steam on this computer knows nothing of an app {app_id}")));
    }
    return Ok(game);
}

/// Note that the game was played, right after it ended. A game that is not from
/// Steam has no such record. Whatever goes wrong only goes into the log: the
/// player has just closed the game and waits for nothing.
pub fn note_play(game_root: &Path, play: PlaySession)
{
    // What ended at once was a start that failed.
    if !are_the_persons_folders_in_use() || !play.is_told()
    {
        return;
    }
    let Some((app_id, library)) = app_of_folder(game_root) else
    {
        return;
    };
    let files = match SteamFiles::find(Some(library))
    {
        Ok(files) => files,
        Err(error) =>
        {
            log_warn!("the play is not noted beside Steam's figures: {error}");
            return;
        }
    };
    let records = KeptRecords::of_the_person();
    let look = Look { app_id: &app_id, game_root: Some(game_root), files: &files, records: records.as_ref(), played: Some(play) };
    for problem in look.at_game(None).problems
    {
        log_warn!("after the game ended: {problem}");
    }
}

/// How an address is asked: the answer is its text.
type Ask<'a> = dyn Fn(&str) -> Result<String, AppError> + 'a;

/// Who asks: nobody, unless the person wanted to.
fn asker(online: bool) -> Option<&'static Ask<'static>>
{
    return if online { Some(&online_answers::fetch) } else { None };
}

/// One look at a game.
struct Look<'a>
{
    app_id: &'a str,
    game_root: Option<&'a Path>,
    files: &'a SteamFiles,
    /// Nothing for a look that is not to be kept.
    records: Option<&'a KeptRecords>,
    /// A time at the game that has just ended.
    played: Option<PlaySession>,
}

impl Look<'_>
{
    fn at_game(self, ask: Option<&Ask<'_>>) -> SteamGame
    {
        let now = unix_now();
        let mut problems = Vec::new();
        let mut app = self.files.read(self.app_id);
        let online = self.online_facts(&app, ask, now, &mut problems);
        take_percentages(&mut app, online.as_ref());
        let (history, new_events) = self.history(&app, now, &mut problems);
        let ties = self.game_root.and_then(|game_root| {
            return ties_of(game_root).unwrap_or_else(|error| {
                problems.push(format!("what the achievements ask for cannot be read: {error}"));
                return None;
            });
        });
        return SteamGame {
            days: history.days(&local_day),
            manager_minutes: history.manager_minutes(),
            links: SteamLink::all_of(self.app_id),
            app,
            history,
            ties,
            online,
            problems,
            new_events,
        };
    }

    /// The record with this look added, and how many changes that were.
    fn history(&self, app: &SteamApp, now: u64, problems: &mut Vec<String>) -> (SteamHistory, usize)
    {
        let account = self.files.account.as_deref();
        let read = self.records.map(|records| return records.read_history(account, self.app_id)).transpose();
        // A record that cannot be read is left as it is: it may be of a newer
        // manager, and a new one would take its place.
        let (known, can_write) = match read
        {
            Ok(known) => (known.flatten(), true),
            Err(error) =>
            {
                problems.push(format!("the record of what changed cannot be read: {error}"));
                (None, false)
            }
        };
        let before = known.clone();
        let mut history = known.unwrap_or_else(|| return SteamHistory::new(self.app_id));
        let mut plays = known_plays::seen_by_steam(self.app_id, self.files);
        plays.extend(self.game_root.into_iter().flat_map(known_plays::noted_by_the_manager));
        plays.extend(self.played.clone());
        history.add_sessions(plays);
        if let Some(game_root) = self.game_root
        {
            known_plays::add_save_sessions(&mut history, game_root);
        }
        let new_events = history.look(app, now);
        if let Some(records) = self.records.filter(|_| return can_write && is_worth_writing(before.as_ref(), &history))
            && let Err(error) = records.write_history(account, &history)
        {
            problems.push(format!("the record of what changed cannot be written: {error}"));
        }
        return (history, new_events);
    }

    /// What was answered the last time, and now where `ask` is given.
    fn online_facts(&self, app: &SteamApp, ask: Option<&Ask<'_>>, now: u64, problems: &mut Vec<String>) -> Option<OnlineFacts>
    {
        let kept = self.records.map(|records| return records.read_online(self.app_id)).transpose().unwrap_or_else(|error| {
            problems.push(format!("the answers of the last time cannot be read: {error}"));
            return None;
        });
        let kept = kept.flatten();
        let Some(ask) = ask else
        {
            return kept;
        };
        let mut facts = kept.unwrap_or_else(|| return OnlineFacts { app_id: self.app_id.to_string(), ..OnlineFacts::default() });
        online_answers::ask_everything(ask, app, &mut facts, now, problems);
        if let Some(records) = self.records
            && let Err(error) = records.write_online(&facts)
        {
            problems.push(format!("the answers cannot be kept: {error}"));
        }
        return Some(facts);
    }
}

/// A look at which nothing changed need not be written each time: the window
/// looks again while the game runs. The time of the last look can be a little old.
fn is_worth_writing(before: Option<&SteamHistory>, after: &SteamHistory) -> bool
{
    const OLDEST_LOOK_SECONDS: u64 = 1800;
    return before.is_none_or(|before| {
        let is_same = before.events == after.events && before.sessions == after.sessions && before.seen == after.seen;
        return !is_same || after.last_look_unix.saturating_sub(before.last_look_unix) >= OLDEST_LOOK_SECONDS;
    });
}

/// The percentages that were asked online are complete; what the client keeps
/// is often only a part of them.
fn take_percentages(app: &mut SteamApp, online: Option<&OnlineFacts>)
{
    let Some(online) = online else
    {
        return;
    };
    for achievement in &mut app.achievements
    {
        if let Some(percent) = online.global_percents.get(&achievement.id)
        {
            achievement.global_percent = Some(*percent);
        }
    }
}

fn ties_of(game_root: &Path) -> Result<Option<AchievementTies>, AppError>
{
    let Some(install) = crate::game::discover_install_at(game_root) else
    {
        return Ok(None);
    };
    let codec_root: PathBuf = super::active_environment_root(game_root);
    return load_achievement_ties(install.adapter.as_str(), &codec_root);
}
