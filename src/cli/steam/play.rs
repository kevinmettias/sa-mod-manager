//! `steam game|achievements|history|open`: what Steam knows of one game, how it
//! changed, and its pages on the web.

mod achievement_report;
mod game_report;
mod history_report;
#[cfg(test)]
mod tests;

use crate::cli::{default_game_root_path, print_json_report, usage_error};
use crate::prelude::{AppError, Path, PathBuf, load_instances};
use crate::workspace::steam_play::{SteamGame, SteamLink, open_in_browser, steam_game, steam_game_of_app};

/// The subcommands of `steam` that are about one game.
pub(super) const SUBCOMMANDS: [&str; 4] = ["game", "achievements", "history", "open"];

const NOT_FROM_STEAM: &str = "does not lie in a Steam library; name the number of an app, or a game of `steam status`";

/// Which achievements are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Listed
{
    #[default]
    All,
    Missing,
    Unlocked,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Options
{
    json: bool,
    online: bool,
    listed: Listed,
    /// Tell what a hidden achievement is that is still locked.
    show_hidden: bool,
    /// The whole history, and not the end of it.
    all: bool,
    /// Print the address of a page instead of opening it.
    print: bool,
    game: Option<PathBuf>,
    words: Vec<String>,
}

pub(super) fn handle(subcommand: &str, arguments: Vec<String>) -> Result<(), AppError>
{
    let mut options = read_options(subcommand, arguments)?;
    if subcommand == "open"
    {
        return open_page(options);
    }
    let selector = take_word(&mut options.words);
    if !options.words.is_empty()
    {
        return Err(usage_error(&format!("steam {subcommand} takes one game")));
    }
    let (game, game_root) = find_game(selector.as_deref(), &options)?;
    // The whole game as JSON has them among its fields.
    if !(options.json && subcommand == "game")
    {
        for problem in &game.problems
        {
            eprintln!("note: {problem}");
        }
    }
    let lines = match subcommand
    {
        "game" if options.json => return print_json_report(&game),
        "game" => game_report::lines(&game),
        "achievements" =>
        {
            let saved = achievement_report::saved(&game, game_root.as_deref(), options.listed);
            for problem in &saved.problems
            {
                eprintln!("note: {problem}");
            }
            let rows = achievement_report::rows(&game, saved, options.listed);
            if options.json
            {
                return print_json_report(&rows);
            }
            achievement_report::lines(&game, &rows, options.show_hidden)
        }
        _ if options.json => return print_json_report(&serde_json::json!({ "history": game.history, "days": game.days })),
        _ => history_report::lines(&game, options.all),
    };
    for line in lines
    {
        println!("{line}");
    }
    return Ok(());
}

fn read_options(subcommand: &str, arguments: Vec<String>) -> Result<Options, AppError>
{
    let mut options = Options::default();
    let mut rest = arguments.into_iter();
    while let Some(argument) = rest.next()
    {
        match (argument.as_str(), subcommand)
        {
            ("--json", "game" | "achievements" | "history") => options.json = true,
            ("--online", "game" | "achievements") => options.online = true,
            ("--missing", "achievements") => options.listed = Listed::Missing,
            ("--unlocked", "achievements") => options.listed = Listed::Unlocked,
            ("--hidden", "achievements") => options.show_hidden = true,
            ("--all", "history") => options.all = true,
            ("--print", "open") => options.print = true,
            ("--game", _) =>
            {
                let folder = rest.next().ok_or_else(|| return usage_error("--game needs a path"))?;
                options.game = Some(PathBuf::from(folder));
            }
            (flag, _) if flag.starts_with('-') => return Err(usage_error(&format!("steam {subcommand} has no `{flag}`"))),
            _ => options.words.push(argument),
        }
    }
    return Ok(options);
}

fn take_word(words: &mut Vec<String>) -> Option<String>
{
    return (!words.is_empty()).then(|| return words.remove(0));
}

/// The game that was asked for, by the number of its app, by its name, by its
/// folder, or the one that is selected; and its folder where that is known.
fn find_game(selector: Option<&str>, options: &Options) -> Result<(SteamGame, Option<PathBuf>), AppError>
{
    if let Some(app_id) = selector.filter(|selector| return super::is_app_id_shaped(selector) && !selector.is_empty())
    {
        let folder = crate::workspace::steam_play::folder_of_app(app_id);
        return Ok((steam_game_of_app(app_id, options.online)?, folder));
    }
    let game_root = match selector
    {
        Some(name) => folder_of_name(name)?,
        None => options.game.clone().unwrap_or_else(default_game_root_path),
    };
    let game = steam_game(&game_root, options.online)?.ok_or_else(|| return not_from_steam(&game_root))?;
    return Ok((game, Some(game_root)));
}

fn not_from_steam(game_root: &Path) -> AppError
{
    return usage_error(&format!("{} {NOT_FROM_STEAM}", game_root.display()));
}

/// The folder of the registered game whose id is `name`, or the only one with
/// `name` in its id or title.
fn folder_of_name(name: &str) -> Result<PathBuf, AppError>
{
    let instances = load_instances();
    if let Some(exact) = instances.iter().find(|instance| return instance.id.eq_ignore_ascii_case(name))
    {
        return Ok(PathBuf::from(&exact.root));
    }
    let wanted = name.to_lowercase();
    let is_meant = |text: &str| return text.to_lowercase().contains(&wanted);
    let meant: Vec<_> = instances.iter().filter(|instance| return is_meant(&instance.display_name) || is_meant(&instance.id)).collect();
    return match meant.as_slice()
    {
        [one] => Ok(PathBuf::from(&one.root)),
        [] => Err(usage_error(&format!("no registered game is called `{name}`; `games --register` adds the installed ones"))),
        several =>
        {
            let ids: Vec<&str> = several.iter().map(|instance| return instance.id.as_str()).collect();
            Err(usage_error(&format!("`{name}` can be {}", ids.join(", "))))
        }
    };
}

/// `steam open <page> [<app>|<name>]`. Without a page it lists them.
fn open_page(mut options: Options) -> Result<(), AppError>
{
    let page = take_word(&mut options.words);
    let selector = take_word(&mut options.words);
    if !options.words.is_empty()
    {
        return Err(usage_error("steam open takes a page and a game"));
    }
    let (app_id, name) = app_to_open(selector.as_deref(), &options)?;
    let links = SteamLink::all_of(&app_id);
    let Some(page) = page else
    {
        println!("pages about {name}, to open with `steam open <page>`:");
        for link in &links
        {
            println!("  {:<22} {}{}", link.id, link.url, if link.is_personal { "  (yours, by who is signed in to the browser)" } else { "" });
        }
        return Ok(());
    };
    let link = links.iter().find(|link| return link.id.eq_ignore_ascii_case(&page)).ok_or_else(|| {
        let known: Vec<&str> = links.iter().map(|link| return link.id).collect();
        return usage_error(&format!("no page is called `{page}`; there are {}", known.join(", ")));
    })?;
    if !options.print
    {
        open_in_browser(link)?;
    }
    println!("{}: {}", link.name, link.url);
    return Ok(());
}

/// The number of the app whose page is meant, and what to call it. This looks at
/// no more than where the game lies.
fn app_to_open(selector: Option<&str>, options: &Options) -> Result<(String, String), AppError>
{
    if let Some(app_id) = selector.filter(|selector| return super::is_app_id_shaped(selector) && !selector.is_empty())
    {
        return Ok((app_id.to_string(), format!("app {app_id}")));
    }
    let game_root = match selector
    {
        Some(name) => folder_of_name(name)?,
        None => options.game.clone().unwrap_or_else(default_game_root_path),
    };
    let (app_id, _) = crate::workspace::steam_play::app_of_folder(&game_root).ok_or_else(|| return not_from_steam(&game_root))?;
    let name = format!("app {app_id}");
    return Ok((app_id, name));
}

/// `1 h 12 min`, or `12 min`.
fn play_time(seconds: u64) -> String
{
    if (1..60).contains(&seconds)
    {
        return "under 1 min".to_string();
    }
    let minutes = seconds / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    return if hours > 0 { format!("{hours} h {minutes} min") } else { format!("{minutes} min") };
}

/// `1,234,567`.
fn grouped(number: u64) -> String
{
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate()
    {
        let left = digits.len().saturating_sub(index);
        if index > 0 && left.is_multiple_of(3)
        {
            text.push(',');
        }
        text.push(digit);
    }
    return text;
}

/// `3.4% of players`; nothing when it is not known.
fn share_of_players(percent: Option<f64>) -> Option<String>
{
    return percent.map(|percent| return format!("{percent:.1}% of players"));
}
