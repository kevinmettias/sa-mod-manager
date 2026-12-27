//! `update gc`: prune captured versions and update records into trash.

use super::{AppError, default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PathBuf, prune_update_state, DryRun, print_json_report, human_bytes};

pub(in crate::cli) const DEFAULT_KEEP_VERSIONS: usize = 3;

pub(in crate::cli) const DEFAULT_KEEP_RECORDS: usize = 20;

pub(in crate::cli) fn handle_update_gc_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut keep_versions = DEFAULT_KEEP_VERSIONS;
    let mut keep_records = DEFAULT_KEEP_RECORDS;
    let mut dry_run = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--keep" => {
                keep_versions = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep needs a version count"))?
                    .parse()
                    .map_err(|err| usage_error(&format!("--keep needs a version count: {err}")))?;
            }
            "--keep-records" => {
                keep_records = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep-records needs a count"))?
                    .parse()
                    .map_err(|err| usage_error(&format!("--keep-records needs a count: {err}")))?;
            }
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = prune_update_state(
        &game_root,
        keep_versions,
        keep_records,
        DryRun::from_dry_run(dry_run),
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "{} capture(s) of {} version(s) pruned",
        report.removed.versions,
        keep_versions
    );
    println!(
        "plans removed: {}  batches removed: {}  downloads removed: {}",
        report.removed.plans, report.removed.batches, report.removed.downloads
    );
    println!("bytes freed: {}", human_bytes(report.bytes_freed));
    if report.dry_run
    {
        println!("dry run: nothing moved");
    }
    for note in &report.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}
