//! `progress --history`: how far the player was in each save of the save set.

use crate::capabilities::progress::{ChangedItem, ManualMarks, NeededPart};
use crate::cli::print_json_report;
use crate::prelude::{AppError, Path};
use crate::reporting::human_datetime;
use crate::workspace::{
    LeftOutSave, ProgressAtSave, SaveReading, SetProgress, ShownSave, profile_set_history, read_active_profile,
};
use super::OpenedChecklist;
use std::sync::Arc;

/// What `progress --history --json` prints. The oldest save comes first.
#[derive(serde::Serialize)]
struct PrintedHistory<'p>
{
    save_set: &'p str,
    saves: Vec<PrintedSave<'p>>,
    left_out: Vec<PrintedLeftOut<'p>>,
}

#[derive(serde::Serialize)]
struct PrintedSave<'p>
{
    file: &'p str,
    revision: &'p str,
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
}

#[derive(serde::Serialize)]
struct PrintedLeftOut<'p>
{
    file: &'p str,
    revision: &'p str,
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
    let Some(history) = profile_set_history(install_root, &profile)? else
    {
        return Err(AppError::Usage(format!(
            "profile `{profile}` has no save set, which is what keeps every save; give it one with `saves set create` and `saves set bind`"
        )));
    };
    let reading = SaveReading::of_shown(&opened.checklist, &opened.checklist.report(&ManualMarks::default()));
    let shown = ShownSave { in_set: opened.in_set.as_ref(), reading: &reading };
    let progress = SetProgress::follow(&history, install_root, shown, |kept| {
        return SaveReading::of(&kept.listed.save, codec_root).map(Arc::new).map_err(|error| return error.to_string());
    });
    if json
    {
        return print_json_report(&PrintedHistory {
            save_set: &history.set,
            saves: progress.saves.iter().map(printed_save).collect(),
            left_out: progress.left_out.iter().map(printed_left_out).collect(),
        });
    }
    println!("save set: {}", history.set);
    if let Some(reason) = progress.why_empty(&history.set)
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
    }
    for left_out in &progress.left_out
    {
        println!(
            "left out: {}  {}: {}",
            human_datetime(left_out.kept.listed.written_unix),
            left_out.kept.listed.save.file_name(),
            left_out.reason
        );
    }
    return Ok(());
}

fn printed_save(save: &ProgressAtSave) -> PrintedSave<'_>
{
    let listed = &save.kept.listed;
    return PrintedSave {
        file: listed.save.file_name(),
        revision: &listed.save.revision,
        written_unix: listed.written_unix,
        edited: save.kept.is_edited,
        game_percent: save.game_percent.as_ref().map(|(percent, _)| return *percent),
        done: save.done,
        total: save.total,
        game_needs: save.needed.as_ref(),
        changed: &save.changed,
    };
}

fn printed_left_out(left_out: &LeftOutSave) -> PrintedLeftOut<'_>
{
    let listed = &left_out.kept.listed;
    return PrintedLeftOut {
        file: listed.save.file_name(),
        revision: &listed.save.revision,
        written_unix: listed.written_unix,
        reason: &left_out.reason,
    };
}

/// How many of the changed items a save's lines name.
const NAMED_ITEMS: usize = 12;

fn changed_names(save: &ProgressAtSave, is_done: bool) -> Option<String>
{
    let mut names: Vec<String> =
        save.changed.iter().filter(|item| return item.is_done == is_done).map(|item| return item.name.clone()).collect();
    let more = names.len().saturating_sub(NAMED_ITEMS);
    names.truncate(NAMED_ITEMS);
    if more > 0
    {
        names.push(format!("and {more} more"));
    }
    return (!names.is_empty()).then(|| return names.join(", "));
}

/// One save as a line: when, how far, and how many items changed.
fn line(save: &ProgressAtSave) -> String
{
    let percent = save.game_percent.as_ref().map_or_else(|| return "?".to_string(), |(_, text)| return format!("{text}%"));
    let done = save.changed.iter().filter(|item| return item.is_done).count();
    let undone = save.changed.len().saturating_sub(done);
    let mut line = format!(
        "{}  {percent:>6}  {:>4} of {} items",
        human_datetime(save.kept.listed.written_unix),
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
    line.push_str(&format!("  {}", save.kept.listed.save.file_name()));
    if save.kept.is_edited
    {
        line.push_str("  (edited in the manager)");
    }
    return line;
}
