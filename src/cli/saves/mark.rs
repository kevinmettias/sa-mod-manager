//! `saves mark`: checklist items done or not done, written into the save with
//! everything the game writes along with them.
use crate::workspace::save_editing::change_plan::ChangeRequest;
use crate::workspace::save_editing::marks::{WantedMarks, marks_that_fit, route_of};
use crate::capabilities::progress::{CategoryMarks, ItemMark, marks_of_category};
use crate::prelude::{AppError, Path, PathBuf, fs};
use crate::workspace::save_write::OpenedSave;
use super::checked_writing::{WriteChecks, WriteTo, change_save};
use super::fields::save_to_play_on;
use super::{GAME_FLAG, default_game_root_path, game_flag_value, usage_error};

pub(super) fn handle_save_mark_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let mut wanted: Vec<(String, bool)> = Vec::new();
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut checks = WriteChecks::default();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        if checks.take(&argument, &mut iter)?
        {
            continue;
        }
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                let value = iter.next().ok_or_else(|| return usage_error("saves mark --output requires a path"))?;
                output = Some(PathBuf::from(value));
            }
            "--backup-dir" =>
            {
                let value = iter.next().ok_or_else(|| return usage_error("saves mark --backup-dir requires a path"))?;
                backup_dir = Some(PathBuf::from(value));
            }
            "--done" | "--not-done" =>
            {
                let value = iter.next().ok_or_else(|| {
                    return usage_error("saves mark --done and --not-done need category:item, or a category");
                })?;
                wanted.push((value, argument == "--done"));
            }
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            other if other.starts_with('-') => return Err(usage_error(&format!("unknown saves mark option `{other}`"))),
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error(&format!(
                        "saves mark takes one save file, and `{other}` is a second one; each item needs a --done or --not-done of its own"
                    )));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    if wanted.is_empty()
    {
        return Err(usage_error("saves mark needs --done or --not-done with category:item, or a category"));
    }
    // A file is of the game its package says. Without one it is the save of the open game.
    let (path, bytes, in_set) = match path
    {
        Some(path) =>
        {
            let bytes = fs::read(&path)
                .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            (path, bytes, None)
        }
        None => save_to_play_on(game.get_or_insert_with(default_game_root_path))?,
    };
    let opened = OpenedSave { path: &path, bytes: &bytes, in_set: in_set.as_ref() };
    let (single, of_categories) = named_marks(&opened, game.as_deref(), &wanted)?;
    let marks = WantedMarks { required: &single, fitting: &of_categories.marks, left: &of_categories.left };
    let route = route_of(&opened, game.as_deref())?;
    let chosen = marks_that_fit(&opened, &route, marks)?;
    let request = ChangeRequest { opened, route: Some(&route), codec: None, edits: &[], marks: &chosen.marks };
    return change_save(&request, &checks, WriteTo { output, backup_dir, game })?.with_notes(chosen.refused).print(json);
}

/// Why nothing of the category can be marked.
fn nothing_to_mark(category: &str, done: bool, left: &[(ItemMark, String)]) -> AppError
{
    let state = if done { "done" } else { "not done" };
    let Some((_, first)) = left.first() else
    {
        return AppError::Usage(format!("every item of `{category}` is {state} already in this save"));
    };
    let reason = match left.iter().all(|(_, reason)| return reason == first)
    {
        true => format!(": {first}"),
        false => String::new(),
    };
    return AppError::Usage(format!("no item of `{category}` can be marked {state} in this save{reason}"));
}

/// The items the command line names one by one, and the ones of whole categories.
fn named_marks(
    opened: &OpenedSave<'_>,
    game: Option<&Path>,
    wanted: &[(String, bool)],
) -> Result<(Vec<ItemMark>, CategoryMarks), AppError>
{
    let (mut single, mut of_categories) = (Vec::new(), CategoryMarks::default());
    for (name, done) in wanted
    {
        if let Some((category, item)) = name.split_once(':')
        {
            single.push(ItemMark { category: category.to_string(), item: item.to_string(), done: *done });
            continue;
        }
        let route = route_of(opened, game)?;
        let annotated = route.interpret(opened.bytes)?;
        let progress = route
            .progress_of(&annotated)?
            .ok_or_else(|| return AppError::Usage(format!("package `{}` has no checklist", route.package.id)))?;
        let of_category = marks_of_category(&progress, &annotated, name, *done)?;
        if of_category.marks.is_empty()
        {
            return Err(nothing_to_mark(name, *done, &of_category.left));
        }
        of_categories.marks.extend(of_category.marks);
        of_categories.left.extend(of_category.left);
    }
    return Ok((single, of_categories));
}
