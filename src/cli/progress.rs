//! `progress`: evaluate a package's checklist data against a save file, show how
//! it grew over the saves of a save set and what the story allows now, or write it
//! to a file.

mod export;
mod games;
mod history;
mod report;
mod skills;
mod story;

pub(super) use self::story::story_of;

use crate::capabilities::package_store::platform_packages;
use crate::capabilities::progress::{SaveChecklist, SaveToCheck, load_checklist};
use crate::prelude::{AppError, Path, PathBuf, SaveRootLookup, fs};
use crate::workspace::{
    DefaultSave, DefaultSaveOrigin, SavePlace, SavePolicyOverrides, read_active_profile, resolve_save_policy,
};
use crate::workspace::save_editing::beside::{read_beside_default_save, read_beside_file};
use super::{default_game_root_path, usage_error};

/// What the command line asks for.
#[derive(Debug, Default, PartialEq, Eq)]
struct ProgressArguments
{
    /// The save to read; the one the active profile goes on from without it.
    save: Option<PathBuf>,
    json: bool,
    /// Only what the game's own 100% needs.
    counted: bool,
    history: bool,
    /// Where the save stands in the story.
    story: bool,
    /// What can be trained, how, and for how long.
    skills: bool,
    /// Only what can be done at this point of the story.
    now: bool,
    export: Option<PathBuf>,
    /// Where the player is in every installed game.
    games: bool,
    /// The folders to look for games in, instead of those the manager knows.
    roots: Vec<PathBuf>,
}

/// Which items are listed.
#[derive(Clone, Copy, Debug, Default)]
struct Only
{
    /// Those the game's own 100% needs.
    needed: bool,
    /// Those that are left and can be done at this point of the story.
    now: bool,
}

/// The save the command works on, with its checklist.
struct OpenedChecklist
{
    path: PathBuf,
    /// Where the save is, in words.
    place: String,
    checklist: SaveChecklist,
    /// Where the profile's save set has it, when it is from there.
    origin: SavePlace,
}

pub(super) fn handle_progress_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let arguments = parse_progress_arguments(arguments)?;
    // The rule that finds the save, the codecs that open it and the checklist
    // all come from one look at the packages.
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders cannot be read".to_string()))?;
    let _run = packages.hold_for_run();
    let install_root = default_game_root_path();
    if arguments.games
    {
        return self::games::print_games(&arguments.roots, &install_root, arguments.json);
    }
    let codec_root = codec_game_root(&install_root);
    let opened = open_checklist(arguments.save.as_deref(), &install_root, &codec_root)?;
    if arguments.history
    {
        return self::history::print_history(&opened, &install_root, &codec_root, arguments.json);
    }
    if arguments.counted && !opened.checklist.progress.tells_needed()
    {
        return Err(AppError::Usage(
            "the game's package does not say which items the game's own 100% needs, so --counted cannot tell them apart"
                .to_string(),
        ));
    }
    if arguments.story
    {
        return self::story::print_story(&opened, arguments.json);
    }
    if arguments.skills
    {
        return self::skills::print_skills(&opened, arguments.json);
    }
    let only = Only { needed: arguments.counted, now: arguments.now };
    if let Some(output) = &arguments.export
    {
        return self::export::export_checklist(&opened, output, only, &install_root, &codec_root);
    }
    return self::report::print_checklist(&opened, only, arguments.json);
}

fn parse_progress_arguments(arguments: Vec<String>) -> Result<ProgressArguments, AppError>
{
    let mut parsed = ProgressArguments::default();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next()
    {
        match argument.as_str()
        {
            "--json" => parsed.json = true,
            "--counted" => parsed.counted = true,
            "--history" => parsed.history = true,
            "--story" => parsed.story = true,
            "--skills" => parsed.skills = true,
            "--now" => parsed.now = true,
            "--games" => parsed.games = true,
            "--roots" =>
            {
                let roots = arguments.next().ok_or_else(|| return usage_error("--roots needs a path-separated list"))?;
                parsed.roots.extend(std::env::split_paths(&roots));
            }
            "--export" =>
            {
                let output = arguments.next().ok_or_else(|| return usage_error("--export needs a file"))?;
                parsed.export = Some(PathBuf::from(output));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if parsed.save.is_some()
                {
                    return Err(usage_error("progress takes at most one save file"));
                }
                parsed.save = Some(PathBuf::from(other));
            }
        }
    }
    let narrows = parsed.counted || parsed.export.is_some() || parsed.now;
    let asks_more = narrows || parsed.story || parsed.skills || parsed.history;
    if parsed.games && (asks_more || parsed.save.is_some())
    {
        return Err(usage_error("--games goes with --roots and --json alone"));
    }
    if !parsed.roots.is_empty() && !parsed.games
    {
        return Err(usage_error("--roots goes with --games"));
    }
    if parsed.history && (narrows || parsed.story || parsed.skills)
    {
        return Err(usage_error("--history goes with --json alone"));
    }
    if parsed.history && parsed.save.is_some()
    {
        return Err(usage_error("--history reads the saves of the active profile and takes no save file"));
    }
    if parsed.story && (narrows || parsed.skills)
    {
        return Err(usage_error("--story goes with --json alone"));
    }
    if parsed.skills && narrows
    {
        return Err(usage_error("--skills goes with --json alone"));
    }
    if parsed.export.is_some() && parsed.json
    {
        return Err(usage_error("--export writes .md, .csv or .html, not JSON"));
    }
    return Ok(parsed);
}

fn open_checklist(save: Option<&Path>, install_root: &Path, codec_root: &Path) -> Result<OpenedChecklist, AppError>
{
    let (path, bytes, origin) = match save
    {
        Some(path) =>
        {
            let bytes = fs::read(path)
                .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            (path.to_path_buf(), bytes, None)
        }
        None =>
        {
            let save = default_save(install_root)?;
            (save.path.clone(), save.bytes.clone(), Some(save))
        }
    };
    let beside = |name: &str| {
        return match &origin
        {
            Some(save) => read_beside_default_save(save, name),
            None => read_beside_file(&path, name),
        };
    };
    let save = SaveToCheck { path: &path, bytes: &bytes, beside: &beside };
    let Some(checklist) = load_checklist(&save, codec_root)? else
    {
        return Err(crate::workspace::save_editing::route::unread_save_error(&path, bytes.len()));
    };
    let place = origin.as_ref().map_or_else(|| return path.display().to_string(), DefaultSave::place);
    let origin = match origin.map(|save| return save.origin)
    {
        Some(DefaultSaveOrigin::Vault(save)) => SavePlace::InSet(save),
        Some(DefaultSaveOrigin::LiveSession { .. } | DefaultSaveOrigin::LiveRoot) | None => SavePlace::File(path.clone()),
    };
    return Ok(OpenedChecklist { path, place: checklist.annotated.place_in_words(place), checklist, origin });
}

/// The save that the active profile goes on from.
pub(super) fn default_save(game_root: &Path) -> Result<DefaultSave, AppError>
{
    return crate::workspace::resolve_default_save(game_root)?.ok_or_else(|| {
        let policy = resolve_save_policy(game_root, &read_active_profile(game_root), &SavePolicyOverrides::default());
        return AppError::Usage(match policy.save_root
        {
            SaveRootLookup::Failed(reason) => reason,
            SaveRootLookup::Found(root) => format!(
                "no save of this game was found in {}; save in the game first, or name a save file",
                root.display()
            ),
            SaveRootLookup::Missing => "this game's save folder was not found; name a save file".to_string(),
        });
    });
}

fn codec_game_root(install_root: &Path) -> PathBuf
{
    if crate::settings::default_game_root_source() == "cli-install"
    {
        return install_root.to_path_buf();
    }
    return crate::workspace::active_environment_root(install_root);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn parse(arguments: &[&str]) -> Result<ProgressArguments, AppError>
    {
        return parse_progress_arguments(arguments.iter().map(|argument| return (*argument).to_string()).collect());
    }

    #[test]
    fn the_ways_to_ask_are_told_apart()
    {
        assert_eq!(parse(&[]).expect("the newest save"), ProgressArguments::default());
        let export = parse(&["save.b", "--counted", "--export", "list.html"]).expect("an export");
        assert_eq!(export.save.as_deref(), Some(Path::new("save.b")));
        assert_eq!(export.export.as_deref(), Some(Path::new("list.html")));
        assert!(export.counted && !export.json && !export.history);
        assert!(parse(&["--history", "--json"]).expect("the history").history);
        assert!(parse(&["--games", "--json"]).expect("every game").games);
        assert_eq!(parse(&["--games", "--roots", "games"]).expect("a folder").roots, [PathBuf::from("games")]);
        assert!(parse(&["--roots", "games"]).is_err(), "only every game is looked for in folders");
        assert!(parse(&["--games", "save.b"]).is_err() && parse(&["--games", "--now"]).is_err());
    }

    #[test]
    fn what_does_not_go_together_is_refused()
    {
        for refused in [
            ["--history", "--counted"].as_slice(),
            ["--history", "--story"].as_slice(),
            ["--story", "--now"].as_slice(),
            ["--story", "--export", "list.md"].as_slice(),
            &["--history", "--export", "list.md"],
            &["--export", "list.md", "--json"],
            &["--export"],
            &["one.b", "two.b"],
            &["--missing"],
        ]
        {
            assert!(parse(refused).is_err(), "{refused:?}");
        }
    }
}
