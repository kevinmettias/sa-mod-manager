//! `progress --history`: how far the player was in each save the profile had.

use crate::capabilities::progress::{ChangedItem, ManualMarks, MovedItem, NeededPart, ShortName, in_one_line, names_in_short};
use crate::cli::print_json_report;
use crate::prelude::{AppError, Path};
use crate::reporting::local_datetime;
use crate::workspace::{
    HistoryProgress, HistoryReadings, HistorySource, LeftOutSave, ProgressAtSave, SavePlace, SaveReading, ShownSave, play_history, read_active_profile,
};
use super::OpenedChecklist;

/// What `progress --history --json` prints. The oldest save comes first.
#[derive(serde::Serialize)]
struct PrintedHistory<'p>
{
    /// The save set that keeps the saves, …
    #[serde(skip_serializing_if = "Option::is_none")]
    save_set: Option<&'p str>,
    /// … or how many backups of the save folder do.
    #[serde(skip_serializing_if = "Option::is_none")]
    backups: Option<usize>,
    saves: Vec<PrintedSave<'p>>,
    left_out: Vec<PrintedLeftOut<'p>>,
}

#[derive(serde::Serialize)]
struct PrintedSave<'p>
{
    file: String,
    /// The revision of the save set that has it, …
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<&'p str>,
    /// … or the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'p Path>,
    written_unix: u64,
    /// An edit in the manager made this save, and not the game.
    edited: bool,
    game_percent: Option<f64>,
    done: usize,
    total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    game_needs: Option<&'p NeededPart>,
    /// What reads differently from the save before.
    changed: &'p [ChangedItem],
    /// What is left to do in both, and further along or less far than in the save before.
    moved: &'p [MovedItem],
}

#[derive(serde::Serialize)]
struct PrintedLeftOut<'p>
{
    file: String,
    /// The revision of the save set that has it, …
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<&'p str>,
    /// … or the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'p Path>,
    written_unix: u64,
    reason: &'p str,
}

pub(super) fn print_history(
    opened: &OpenedChecklist,
    install_root: &Path,
    codec_root: &Path,
    json: bool,
) -> Result<(), AppError>
{
    let profile = read_active_profile(install_root);
    let Some(history) = play_history(install_root, &profile)? else
    {
        return Err(AppError::Usage(format!("profile `{profile}` has no save yet")));
    };
    let reading = SaveReading::of_shown(&opened.checklist, &opened.checklist.report(&ManualMarks::default()));
    let shown = ShownSave { place: Some(&opened.origin), reading: &reading };
    let mut readings = HistoryReadings::default();
    readings.follow(&history, codec_root);
    let progress = HistoryProgress::follow(&history, shown, |kept| return readings.of(kept));
    if json
    {
        return print_json_report(&PrintedHistory {
            save_set: match &history.source
            {
                HistorySource::Set(set) => Some(set),
                HistorySource::Folder { .. } => None,
            },
            backups: match &history.source
            {
                HistorySource::Set(_) => None,
                HistorySource::Folder { backups } => Some(*backups),
            },
            saves: progress.saves.iter().map(printed_save).collect(),
            left_out: progress.left_out.iter().map(printed_left_out).collect(),
        });
    }
    println!("from: {}", history.source.in_words());
    if let Some(reason) = progress.why_empty(&history.source)
    {
        println!("{reason}");
    }
    for save in &progress.saves
    {
        println!("{}", line(save));
        for (title, is_done) in [("done", true), ("no longer done", false)]
        {
            if let Some(names) = changed_names(save, is_done)
            {
                println!("    {title}: {names}");
            }
        }
        for (title, has_more) in [("further along", true), ("less far", false)]
        {
            if let Some(names) = moved_names(save, has_more)
            {
                println!("    {title}: {names}");
            }
        }
    }
    for left_out in &progress.left_out
    {
        println!(
            "left out: {}  {}: {}",
            local_datetime(left_out.kept.written_unix),
            left_out.kept.place.file_name(),
            left_out.reason
        );
    }
    return Ok(());
}

fn printed_save(save: &ProgressAtSave) -> PrintedSave<'_>
{
    let kept = &save.kept;
    return PrintedSave {
        file: kept.place.file_name(),
        revision: revision_of(&kept.place),
        path: kept.place.as_file(),
        written_unix: kept.written_unix,
        edited: save.kept.is_edited,
        game_percent: save.game_percent.as_ref().map(|(percent, _)| return *percent),
        done: save.done,
        total: save.total,
        game_needs: save.needed.as_ref(),
        changed: &save.changed,
        moved: &save.moved,
    };
}

fn printed_left_out(left_out: &LeftOutSave) -> PrintedLeftOut<'_>
{
    let kept = &left_out.kept;
    return PrintedLeftOut {
        file: kept.place.file_name(),
        revision: revision_of(&kept.place),
        path: kept.place.as_file(),
        written_unix: kept.written_unix,
        reason: &left_out.reason,
    };
}

fn revision_of(place: &SavePlace) -> Option<&str>
{
    return match place
    {
        SavePlace::InSet(save) => Some(&save.revision),
        SavePlace::File(_) => None,
    };
}

/// How many of the changed items a save's lines name.
const NAMED_ITEMS: usize = 12;

fn changed_names(save: &ProgressAtSave, is_done: bool) -> Option<String>
{
    return listed(names_in_short(save.changed.iter().filter(|item| return item.is_done == is_done).map(|item| return item.name.as_str())));
}

fn moved_names(save: &ProgressAtSave, has_more: bool) -> Option<String>
{
    let moved = save.moved.iter().filter(|item| return item.has_more() == has_more);
    return listed(moved.map(|item| return whole(format!("{} {}", item.name, item.in_words()))).collect());
}

/// A line of its own, which stands for one item.
fn whole(text: String) -> ShortName
{
    return ShortName { place: text.clone(), text, count: 1 };
}

fn listed(names: Vec<ShortName>) -> Option<String>
{
    let more: usize = names.iter().skip(NAMED_ITEMS).map(|name| return name.count).sum();
    let mut told: Vec<String> = names.into_iter().take(NAMED_ITEMS).map(|name| return name.text).collect();
    if more > 0
    {
        told.push(format!("and {more} more"));
    }
    return (!told.is_empty()).then(|| return in_one_line(&told));
}

/// One save as a line: when, how far, and how many items changed.
fn line(save: &ProgressAtSave) -> String
{
    let percent = save.game_percent.as_ref().map_or_else(|| return "?".to_string(), |(_, text)| return format!("{text}%"));
    let done = save.changed.iter().filter(|item| return item.is_done).count();
    let undone = save.changed.len().saturating_sub(done);
    let mut line = format!(
        "{:>18}  {percent:>6}  {:>4} of {} items",
        local_datetime(save.kept.written_unix),
        save.done,
        save.total
    );
    for (sign, count) in [('+', done), ('-', undone)]
    {
        if count > 0
        {
            line.push_str(&format!("  {sign}{count}"));
        }
    }
    line.push_str(&format!("  {}", save.kept.place.file_name()));
    if save.kept.is_edited
    {
        line.push_str("  (edited in the manager)");
    }
    return line;
}
