//! The games on this computer, as they stand on a shelf: the cover of each, the profile
//! that is active there, when it was played last, and how much of it is done. They are
//! found by themselves and read beside the window, the first time that somebody looks.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use super::{ManagerWindow, load_telemetry_summary};
use super::game_art::{as_drawn, at_most};
use super::panel_load::PanelLoad;
use crate::capabilities::progress::ProgressReport;
use crate::launch_dialog::{ProfilesAtHand, last_time_played};
use crate::game::{GameInstall, discover_installs};
use crate::workspace::game_standings::{GameStanding, game_folders, standings_of};
use crate::workspace::steam_play::{PictureKind, pictures_of_game, steam_game};
use crate::workspace::{SteamInterceptRequest, load_instances, mark_instance_used, status_steam_intercept};

/// No cover is kept wider than it is drawn on a dense screen.
const COVER_WIDTH: u32 = 460;
const SMALL_COVER_WIDTH: u32 = 72;

const SECONDS_PER_MINUTE: u64 = 60;

/// The launch option of a game that Steam starts through the manager names this program.
const PROMPT_PROGRAM: &str = "sa-mod-manager-shim";

/// How much of a game is done, as its newest save has it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GameProgress
{
    Reading,
    /// It was never played, or no package reads its saves.
    Unknown,
    Refused(String),
    Known
    {
        /// The game's own percentage as a share, or that of the checklist where the game has none.
        share: f32,
        /// How much of the checklist is done.
        done: usize,
        total: usize,
    },
}

impl GameProgress
{
    /// The same figure as on the Completion page of the game, with these many things done.
    pub(crate) fn of(report: &ProgressReport, (done, total): (usize, usize)) -> Self
    {
        let of_game = report.game_percent.as_ref().and_then(serde_json::Value::as_f64);
        // cast: allow a share is between 0 and 1
        let share = (of_game.unwrap_or(report.true_percent_by_item) / 100.0) as f32;
        return Self::Known { share, done, total };
    }
}

/// Both sizes of one cover.
#[derive(Clone)]
pub(crate) struct Cover
{
    pub(crate) large: TextureHandle,
    pub(crate) small: TextureHandle,
}

#[derive(Clone)]
pub(crate) struct ShelfGame
{
    pub(crate) name: String,
    pub(crate) root: PathBuf,
    pub(crate) cover: Option<Cover>,
    /// The name of the active profile and how many mods are on in it.
    pub(crate) profile: Option<(String, usize)>,
    pub(crate) last_played: Option<u64>,
    /// How long it was played in all, in seconds.
    pub(crate) played: u64,
    pub(crate) progress: GameProgress,
    /// Whether Steam opens the manager's choice before it. Nothing for a game that is not
    /// from Steam.
    pub(crate) asks_before: Option<bool>,
    /// What it is registered as, if it is.
    registered: Option<String>,
    /// A registered folder may be gone.
    pub(crate) is_there: bool,
}

/// A game as it was found, before its save is read.
struct FoundGame
{
    game: ShelfGame,
    covers: Option<[ColorImage; 2]>,
}

/// Everything found in one look.
struct Found
{
    games: Vec<FoundGame>,
    installs: Vec<GameInstall>,
}

#[derive(Default)]
pub(crate) struct GameShelf
{
    games: Vec<ShelfGame>,
    look: PanelLoad<Found>,
    /// Their saves are read once the games are known.
    installs: Option<Vec<GameInstall>>,
    standings: PanelLoad<Vec<GameStanding>>,
    /// Grows whenever the shelf is out of date.
    revision: u64,
    has_looked: bool,
}

impl GameShelf
{
    /// Look for the games the first time and whenever the shelf is out of date. What was
    /// known before stays until then.
    pub(crate) fn find(&mut self, context: &egui::Context, open_root: &Path)
    {
        if let Some(found) = self.look.take_finished()
        {
            self.has_looked = true;
            if let Ok(found) = found
            {
                self.take(context, found);
            }
        }
        let root = open_root.to_path_buf();
        self.look.start_if_behind(context, self.revision, move || return Ok(look_around(&root)));
    }

    /// The same, and read how much is done in each. That takes some seconds, so it waits
    /// until somebody sees it.
    pub(crate) fn follow(&mut self, context: &egui::Context, open_root: &Path)
    {
        self.find(context, open_root);
        if let Some(Ok(standings)) = self.standings.take_finished()
        {
            self.take_standings(&standings);
        }
        if let Some(installs) = self.installs.take()
        {
            self.standings.start_if_behind(context, self.revision, move || return Ok(standings_of(installs)));
        }
    }

    pub(crate) fn games(&self) -> &[ShelfGame]
    {
        return &self.games;
    }

    /// Whether nothing is known yet.
    pub(crate) fn is_first_look(&self) -> bool
    {
        return !self.has_looked;
    }

    /// Whether something is read now. Saves that nobody wants to see yet are not.
    pub(crate) fn is_loading(&self) -> bool
    {
        return self.look.is_running() || self.standings.is_running();
    }

    /// Something changed that the shelf tells. It looks again when it is shown.
    pub(crate) fn read_again(&mut self)
    {
        self.revision = self.revision.wrapping_add(1);
    }

    fn take(&mut self, context: &egui::Context, found: Found)
    {
        let before: BTreeMap<PathBuf, GameProgress> = self.games.drain(..).map(|game| return (game.root, game.progress)).collect();
        self.games = found
            .games
            .into_iter()
            .map(|FoundGame { mut game, covers }| {
                let load = |name: &str, picture: ColorImage| {
                    return context.load_texture(format!("{name}:{}", game.root.display()), picture, TextureOptions::LINEAR);
                };
                game.cover = covers.map(|[large, small]| return Cover { large: load("cover", large), small: load("small_cover", small) });
                // The figures of before are better than none until the new ones are read.
                if let Some(known) = before.get(&game.root).filter(|_| return game.progress == GameProgress::Reading)
                {
                    game.progress = known.clone();
                }
                return game;
            })
            .collect();
        self.installs = Some(found.installs);
        // The read for an older look answers no question any more.
        self.standings.abandon();
    }

    fn take_standings(&mut self, standings: &[GameStanding])
    {
        for standing in standings
        {
            let root = Path::new(&standing.install.root);
            if let Some(game) = self.games.iter_mut().find(|game| return game.root == root)
            {
                game.progress = progress_of(standing);
            }
        }
    }

    /// A shelf that was filled by hand, for tests.
    #[cfg(test)]
    pub(crate) fn made_up(names: &[&str]) -> Self
    {
        let games = names.iter().map(|name| return ShelfGame {
            name: (*name).to_string(),
            root: PathBuf::from(format!("X:/games/{name}")),
            cover: None,
            profile: Some(("Default".to_string(), 3)),
            last_played: Some(1),
            played: 7200,
            progress: GameProgress::Known { share: 0.25, done: 1, total: 4 },
            asks_before: Some(true),
            registered: None,
            is_there: true,
        });
        let mut shelf = Self { games: games.collect(), has_looked: true, ..Self::default() };
        shelf.look.answer(0);
        return shelf;
    }
}

fn progress_of(standing: &GameStanding) -> GameProgress
{
    return match &standing.save
    {
        Err(err) => GameProgress::Refused(err.to_string()),
        Ok(None) => GameProgress::Unknown,
        Ok(Some(save)) =>
        {
            let counts = save.report.categories.iter().fold((0_usize, 0_usize), |(done, total), category| {
                return (done.saturating_add(category.done), total.saturating_add(category.total));
            });
            GameProgress::of(&save.report, counts)
        }
    };
}

/// Find the games, and read all of each that takes no save.
fn look_around(open_root: &Path) -> Found
{
    // Tests have nothing to do with the games of the computer they run on.
    if cfg!(test)
    {
        return Found { games: Vec::new(), installs: Vec::new() };
    }
    let installs = discover_installs(&game_folders(open_root));
    let registered: BTreeMap<PathBuf, (String, String)> =
        load_instances().into_iter().map(|known| return (PathBuf::from(known.root), (known.id, known.display_name))).collect();
    let roots: Vec<PathBuf> = installs.iter().map(|install| return PathBuf::from(&install.root)).collect();
    let asked = games_that_ask(&roots);
    let names = names_of(&installs);
    let mut games: Vec<FoundGame> = std::thread::scope(|scope| {
        let reads: Vec<_> = roots
            .iter()
            .zip(names)
            .map(|(root, name)| {
                let known = registered.get(root).map(|(id, _)| return id.clone());
                let asks_before = asked.get(root).copied();
                return scope.spawn(move || return read_game(root, name, known, asks_before));
            })
            .collect();
        return reads.into_iter().filter_map(|read| return read.join().ok()).collect();
    });
    let gone = registered.into_iter().filter(|(root, _)| return !roots.contains(root) && !root.is_dir());
    games.extend(gone.map(|(root, (id, name))| return FoundGame { game: gone_game(root, name, id), covers: None }));
    // What is played stands first, and what is gone last.
    games.sort_by(|one, other| {
        let (one, other) = (&one.game, &other.game);
        let place = |game: &ShelfGame| return (!game.is_there, std::cmp::Reverse(game.last_played));
        return place(one).cmp(&place(other)).then_with(|| return one.name.cmp(&other.name));
    });
    return Found { games, installs };
}

/// Two editions of a game share its name. Then each goes by the name of its edition.
fn names_of(installs: &[GameInstall]) -> Vec<String>
{
    let shared = |name: &str| return installs.iter().filter(|install| return install.display_name == name).count() > 1;
    return installs
        .iter()
        .map(|install| {
            let edition = install.variants.first().filter(|_| return shared(&install.display_name));
            return edition.map_or_else(|| return install.display_name.clone(), |edition| return edition.display_name.clone());
        })
        .collect();
}

fn read_game(root: &Path, name: String, registered: Option<String>, asks_before: Option<bool>) -> FoundGame
{
    let profiles = ProfilesAtHand::read(root);
    let active = profiles.active.and_then(|place| return profiles.all.get(place));
    let cover = pictures_of_game(root).into_iter().find(|picture| return picture.kind == PictureKind::Capsule);
    let covers = cover.and_then(|cover| return image::open(cover.file).ok()).map(|cover| {
        let cover = cover.to_rgba8();
        return [as_drawn(&at_most(cover.clone(), COVER_WIDTH)), as_drawn(&at_most(cover, SMALL_COVER_WIDTH))];
    });
    let (played, last_at_steam) = counted_by_steam(root);
    let game = ShelfGame {
        name,
        root: root.to_path_buf(),
        cover: None,
        profile: active.map(|profile| return (profile.name.clone(), profile.mods_on)),
        last_played: last_time_played(root).map(|(ended, _)| return ended).or(last_at_steam),
        played: played.unwrap_or_else(|| return time_of_runs(root)),
        progress: GameProgress::Reading,
        asks_before,
        registered,
        is_there: true,
    };
    return FoundGame { game, covers };
}

fn gone_game(root: PathBuf, name: String, id: String) -> ShelfGame
{
    return ShelfGame {
        name,
        root,
        cover: None,
        profile: None,
        last_played: None,
        played: 0,
        progress: GameProgress::Unknown,
        asks_before: None,
        registered: Some(id),
        is_there: false,
    };
}

/// How long Steam counted, in seconds, and when it saw the game last. It counts since
/// longer than the manager does.
fn counted_by_steam(root: &Path) -> (Option<u64>, Option<u64>)
{
    let Some((played, by_manager)) = steam_game(root, false).ok().flatten().and_then(|game| return game.app.played.map(|played| return (played, game.manager_minutes))) else
    {
        return (None, None);
    };
    let seconds = played.minutes.map(|minutes| return minutes.saturating_sub(by_manager).saturating_mul(SECONDS_PER_MINUTE));
    return (seconds, played.last_played_unix);
}

/// The same from the runs of the manager, for a game that is not from Steam.
fn time_of_runs(root: &Path) -> u64
{
    let runs = load_telemetry_summary(root, 0).map(|summary| return summary.runs).unwrap_or_default();
    return runs.iter().filter_map(|run| return run.lasted).sum();
}

/// Which of the games from Steam open the manager's choice first.
fn games_that_ask(roots: &[PathBuf]) -> BTreeMap<PathBuf, bool>
{
    let Ok((manager, shim)) = ManagerWindow::steam_intercept_request() else
    {
        return BTreeMap::new();
    };
    let request = SteamInterceptRequest {
        game_roots: roots,
        shim: &shim,
        manager: &manager,
        account: None,
        steam_root: None,
        localconfig: None,
        replace: false,
        keep_own: false,
        dry_run: true,
    };
    let targets = status_steam_intercept(&request).map(|report| return report.targets).unwrap_or_default();
    return targets.into_iter().map(|target| return (PathBuf::from(target.game_root), target.current.contains(PROMPT_PROGRAM))).collect();
}

impl ManagerWindow
{
    /// Open a game from the shelf. Staged changes are asked about first.
    pub(crate) fn open_shelf_game(&mut self, game: &ShelfGame)
    {
        if self.game_root() == game.root
        {
            return;
        }
        self.inputs.game_root = game.root.display().to_string();
        self.inputs.variant.clear();
        if let Some(id) = &game.registered
        {
            // The command line goes on with the game that was opened last.
            mark_instance_used(id);
        }
        self.refresh();
    }

    /// Take a game whose folder is gone off the shelf.
    pub(crate) fn forget_shelf_game(&mut self, game: &ShelfGame)
    {
        if let Some(id) = &game.registered
        {
            self.forget_instance(id);
            self.shelf.read_again();
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_shelf_that_is_out_of_date_keeps_what_it_knew_until_it_looked_again()
    {
        let context = egui::Context::default();
        let mut shelf = GameShelf::made_up(&["One", "Two"]);
        assert!(!shelf.is_first_look() && !shelf.is_loading());
        let game = |name: &str| {
            let mut game = GameShelf::made_up(&[name]).games.remove(0);
            game.progress = GameProgress::Reading;
            return FoundGame { game, covers: Some([ColorImage::example(), ColorImage::example()]) };
        };
        shelf.take(&context, Found { games: vec![game("Two"), game("Three")], installs: Vec::new() });
        let told: Vec<(&str, &GameProgress)> = shelf.games().iter().map(|game| return (game.name.as_str(), &game.progress)).collect();
        assert_eq!(told, [("Two", &GameProgress::Known { share: 0.25, done: 1, total: 4 }), ("Three", &GameProgress::Reading)]);
        assert!(shelf.games().iter().all(|game| return game.cover.is_some()));
        assert!(!shelf.is_loading() && shelf.installs.is_some(), "the saves are read once somebody sees the shelf");
    }

    #[test]
    fn a_folder_without_a_game_has_nothing_to_tell()
    {
        let root = std::env::temp_dir().join("no-game-stands-here");
        let found = read_game(&root, "Nothing".to_string(), None, None);
        assert!(found.covers.is_none() && found.game.last_played.is_none() && found.game.played == 0);
    }
}
