//! `saves mark`: checklist items done or not done, written into the save with
//! everything the game writes along with them.

use crate::capabilities::progress::{CategoryMarks, ItemMark, marks_of_category};
use crate::capabilities::save_layout::annotated::AnnotatedLayout;
use crate::prelude::{AppError, Path, PathBuf, fs};
use crate::workspace::save_write::OpenedSave;
use super::fields::{print_patch_summary, save_to_play_on, summarize_layout_report};
use super::layout::{SaveRoute, load_route};
use super::layout_edit::{LayoutEditReport, LayoutPatchOptions, LayoutPatchRequest, check_layout_edit, edit_layout_save, shortened};
use super::{GAME_FLAG, default_game_root_path, game_flag_value, usage_error};

/// The items to mark in one save.
#[derive(Clone, Copy, Default)]
pub(crate) struct WantedMarks<'m>
{
    /// Without one of these, nothing is written.
    pub(crate) required: &'m [ItemMark],
    /// These are marked as far as the save allows it, and the report names the rest.
    pub(crate) fitting: &'m [ItemMark],
    /// Known already not to fit, each with its reason; told in the notes.
    pub(crate) left: &'m [(ItemMark, String)],
}

/// A save with its items marked.
pub(crate) struct MarkedSave
{
    pub(crate) report: LayoutEditReport,
    /// How many items were marked.
    pub(crate) count: usize,
}

/// Mark items of the checklist in one save. `game` is the folder of the game
/// it belongs to.
pub(crate) fn mark_items(
    opened: OpenedSave<'_>,
    game: Option<&Path>,
    wanted: WantedMarks<'_>,
    options: LayoutPatchOptions,
) -> Result<MarkedSave, AppError>
{
    let route = route_of(&opened, game)?;
    let chosen = MarksThatFit::choose(&opened, &route, wanted)?;
    let request = LayoutPatchRequest { opened, route: &route, edits: &[], marks: &chosen.marks, options };
    let mut report = edit_layout_save(&request)?;
    report.notes.extend(chosen.refusals_in_words());
    return Ok(MarkedSave { report, count: chosen.marks.len() });
}

/// The marks a save takes together, and why it does not take the others. Only
/// the attempt shows it: a codec keeps rules that no field of the save tells.
struct MarksThatFit<'s>
{
    opened: &'s OpenedSave<'s>,
    route: &'s SaveRoute,
    marks: Vec<ItemMark>,
    refused: Vec<(ItemMark, String)>,
}

impl<'s> MarksThatFit<'s>
{
    fn choose(opened: &'s OpenedSave<'s>, route: &'s SaveRoute, wanted: WantedMarks<'_>) -> Result<Self, AppError>
    {
        let mut chosen = Self { opened, route, marks: wanted.required.to_vec(), refused: wanted.left.to_vec() };
        if wanted.fitting.is_empty()
        {
            return Ok(chosen);
        }
        chosen.marks.extend_from_slice(wanted.fitting);
        let Err(whole) = chosen.attempt() else
        {
            return Ok(chosen);
        };
        chosen.marks.truncate(wanted.required.len());
        // What stands in the way of every mark is told once and not item by item.
        chosen.attempt()?;
        chosen.add(wanted.fitting);
        return match (chosen.marks.is_empty(), chosen.refused.get(wanted.left.len()))
        {
            (true, Some((_, reason))) => Err(AppError::Usage(reason.clone())),
            (true, None) => Err(whole),
            (false, _) => Ok(chosen),
        };
    }

    fn attempt(&self) -> Result<(), AppError>
    {
        let options = LayoutPatchOptions { output: None, backup_dir: None };
        let request =
            LayoutPatchRequest { opened: *self.opened, route: self.route, edits: &[], marks: &self.marks, options };
        return check_layout_edit(&request);
    }

    /// Add as many of the marks as fit with the ones before, halving what is
    /// refused until the items at fault are found.
    fn add(&mut self, marks: &[ItemMark])
    {
        let before = self.marks.len();
        self.marks.extend_from_slice(marks);
        let Err(error) = self.attempt() else
        {
            return;
        };
        self.marks.truncate(before);
        if let [mark] = marks
        {
            self.refused.push((mark.clone(), own_words(&error)));
            return;
        }
        let (first, second) = marks.split_at(marks.len().div_euclid(2));
        self.add(first);
        self.add(second);
    }

    /// One note for each reason.
    fn refusals_in_words(&self) -> Vec<String>
    {
        let mut by_reason: Vec<(&str, Vec<String>)> = Vec::new();
        for (mark, reason) in &self.refused
        {
            let name = format!("{}:{}", mark.category, mark.item);
            match by_reason.iter_mut().find(|(known, _)| return known == reason)
            {
                Some((_, names)) => names.push(name),
                None => by_reason.push((reason, vec![name])),
            }
        }
        return by_reason
            .into_iter()
            .map(|(reason, names)| {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                return format!("left as it is: {} ({reason})", shortened(&names));
            })
            .collect();
    }
}

/// The reason a codec gave, without the names of the parts it came through.
fn own_words(error: &AppError) -> String
{
    let text = error.to_string();
    return text.rsplit_once("execution failed: ").map_or(text.clone(), |(_, reason)| return reason.to_string());
}

fn route_of(opened: &OpenedSave<'_>, game: Option<&Path>) -> Result<SaveRoute, AppError>
{
    return load_route(opened.path, opened.bytes, game)?.ok_or_else(|| {
        return AppError::Usage(format!("no loaded package describes {}", opened.place()));
    });
}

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
