//! `saves mark`: checklist items done or not done, written into the save with
//! everything the game writes along with them.
use crate::workspace::save_editing::edit::LayoutPatchOptions;
use crate::workspace::save_editing::marks::{WantedMarks, mark_items, route_of};
use crate::capabilities::progress::{CategoryMarks, ItemMark, marks_of_category};
use crate::prelude::{AppError, Path, PathBuf, fs};
use crate::workspace::save_write::OpenedSave;
use super::fields::{print_patch_summary, save_to_play_on, summarize_layout_report};
use super::{GAME_FLAG, default_game_root_path, game_flag_value, usage_error};

pub(super) fn handle_save_mark_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let mut wanted: Vec<(String, bool)> = Vec::new();
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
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
                    return Err(usage_error("saves mark takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    if wanted.is_empty()
    {
        return Err(usage_error("saves mark needs --done or --not-done with category:item, or a category"));
    }
    let game = game.unwrap_or_else(default_game_root_path);
    let (path, bytes, in_set) = match path
    {
        Some(path) =>
        {
            let bytes = fs::read(&path)
                .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            (path, bytes, None)
        }
        None => save_to_play_on(&game)?,
    };
    let opened = OpenedSave { path: &path, bytes: &bytes, in_set: in_set.as_ref() };
    let marks = named_marks(&opened, &game, &wanted)?;
    let marks = WantedMarks { required: &marks.0, fitting: &marks.1.marks, left: &marks.1.left };
    let marked = mark_items(opened, Some(&game), marks, LayoutPatchOptions { output, backup_dir })?;
    return print_patch_summary(&summarize_layout_report(marked.report), json);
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
    game: &Path,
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
        let route = route_of(opened, Some(game))?;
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
