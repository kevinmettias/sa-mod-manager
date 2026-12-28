//! Where the player is in every installed game: the save each active profile
//! goes on from, with its checklist and its point of the story.

use crate::capabilities::progress::{ManualMarks, ProgressReport, SaveToCheck, load_checklist};
use crate::prelude::{AppError, GameInstall, Path, PathBuf, discover_installs};
use super::instances::{discovery_roots, load_instances};
use super::save_editing::beside::read_beside_default_save;
use super::saves::resolve_default_save;
use super::steam::steam_game_folders;

/// The save a game goes on from, and what is done in it.
#[derive(Clone, Debug)]
pub struct SaveStanding
{
    /// Where the save is, in words.
    pub place: String,
    /// When the game wrote it, in seconds since the Unix epoch, when that is known.
    pub written_unix: Option<u64>,
    pub report: ProgressReport,
}

#[derive(Debug)]
pub struct GameStanding
{
    pub install: GameInstall,
    /// Nothing when the game has no save yet.
    pub save: Result<Option<SaveStanding>, AppError>,
}

/// The folders games are installed in: beside the game in use and every
/// registered one, and in each library the Steam client knows.
pub fn game_folders(default_root: &Path) -> Vec<PathBuf>
{
    let instances = load_instances();
    let registered: Vec<PathBuf> = instances.iter().map(|instance| return PathBuf::from(&instance.root)).collect();
    let mut folders = discovery_roots(default_root, &instances);
    for folder in steam_game_folders(&registered)
    {
        let is_known = folders.iter().any(|known| {
            return known.canonicalize().ok().zip(folder.canonicalize().ok()).is_some_and(|(one, other)| return one == other);
        });
        if !is_known
        {
            folders.push(folder);
        }
    }
    return folders;
}

/// Where the player is in every game found in `folders`: the one played last
/// first, and those without a save to tell about at the end.
pub fn game_standings(folders: &[PathBuf]) -> Vec<GameStanding>
{
    return standings_of(discover_installs(folders));
}

/// The same for games that were found before.
pub fn standings_of(installs: Vec<GameInstall>) -> Vec<GameStanding>
{
    // Reading one save takes up to some seconds, and no game waits for another.
    let mut standings: Vec<GameStanding> = std::thread::scope(|scope| {
        let reads: Vec<_> = installs
            .into_iter()
            .map(|install| {
                let root = PathBuf::from(&install.root);
                return (install, scope.spawn(move || return standing_of(&root)));
            })
            .collect();
        return reads
            .into_iter()
            .map(|(install, read)| {
                let save = read.join().unwrap_or_else(|_| return Err(AppError::Tool("reading the save failed".to_string())));
                return GameStanding { install, save };
            })
            .collect();
    });
    standings.sort_by(|one, other| {
        let played = |standing: &GameStanding| {
            return standing.save.as_ref().ok().and_then(Option::as_ref).map(|save| return save.written_unix.unwrap_or(0));
        };
        return played(other).cmp(&played(one)).then_with(|| return one.install.display_name.cmp(&other.install.display_name));
    });
    return standings;
}

fn standing_of(game_root: &Path) -> Result<Option<SaveStanding>, AppError>
{
    let Some(save) = resolve_default_save(game_root)? else
    {
        return Ok(None);
    };
    let beside = |name: &str| return read_beside_default_save(&save, name);
    let to_check = SaveToCheck { path: &save.path, bytes: &save.bytes, beside: &beside };
    let checklist = load_checklist(&to_check, &super::active_environment_root(game_root))?;
    let Some(checklist) = checklist else
    {
        return Err(AppError::Usage(format!("no package has a checklist for {}", save.place())));
    };
    return Ok(Some(SaveStanding {
        place: checklist.annotated.place_in_words(save.place()),
        written_unix: save.written_unix,
        report: checklist.report(&ManualMarks::load(game_root)?),
    }));
}
