//! `backup create|list|verify|restore|prune`: state backups.

use crate::prelude::{AppError, create_state_backup, list_state_backups, Path, PathBuf, prune_orphan_state_backups, prune_state_backups, restore_state_backup, StateBackupTarget, verify_state_backup};
use super::{print_json_report, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, default_game_root_path};

/// The parsed options one `backup` subcommand runs on.
pub(super) struct BackupCommandRequest<'a>
{
    pub(super) target: StateBackupTarget<'a>,
    pub(super) json: bool,
    pub(super) id: Option<String>,
    pub(super) reason: String,
    pub(super) yes: bool,
    pub(super) keep: Option<usize>,
    pub(super) orphans: bool,
}

/// One `backup create` invocation.
pub(super) fn backup_create(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let _id = options.id;
    let reason = options.reason;
    let target = options.target;

            let reason = if reason.trim().is_empty()
            {
                "manual"
            }
            else
            {
                reason.as_str()
            };
            let entry = create_state_backup(target, reason, "manual")?;
            if json
            {
                print_json_report(&entry)?;
                return Ok(());
            }
            println!(
                "backup {}: {} file(s), {} byte(s), {}",
                entry.id, entry.files, entry.bytes, entry.reason
            );
            return Ok(());

}

/// One `backup list` invocation.
pub(super) fn backup_list(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let _reason = options.reason;
    let target = options.target;

            if id.is_some()
            {
                return Err(usage_error("backup list takes no snapshot id"));
            }
            let entries = list_state_backups(target)?;
            if json
            {
                print_json_report(&entries)?;
                return Ok(());
            }
            if entries.is_empty()
            {
                println!("no state backups");
                return Ok(());
            }
            for entry in entries
            {
                println!(
                    "{}  {}  {} file(s), {} byte(s)  {}",
                    entry.id,
                    if entry.in_progress { "INCOMPLETE" } else { "ok" },
                    entry.files,
                    entry.bytes,
                    entry.reason
                );
                if let Some(error) = entry.error
                {
                    println!("  error: {error}");
                }
            }
            return Ok(());

}

/// One `backup verify` invocation.
pub(super) fn backup_verify(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let target = options.target;

            let id = id.ok_or_else(|| usage_error("backup verify needs a snapshot id"))?;
            let report = verify_state_backup(target, &id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "backup {id}: {}{}",
                if report.ok { "ok" } else { "DAMAGED" },
                if report.in_progress { " (interrupted)" } else { "" }
            );
            for path in report.missing
            {
                println!("  missing: {path}");
            }
            for path in report.corrupt
            {
                println!("  corrupt: {path}");
            }
            return Ok(());

}

/// One `backup restore` invocation.
pub(super) fn backup_restore(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let yes = options.yes;
    let target = options.target;

            let id = id.ok_or_else(|| usage_error("backup restore needs a snapshot id"))?;
            if !yes
            {
                return Err(usage_error(
                    "backup restore replaces manager state; re-run with --yes",
                ));
            }
            let report = restore_state_backup(target, &id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "restored {} file(s), removed {}{}; pre-restore backup {}",
                report.restored,
                report.removed,
                if report.removed == 1 { " file" } else { " files" },
                report.pre_restore
            );
            return Ok(());

}

/// One `backup prune` invocation.
pub(super) fn backup_prune(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let yes = options.yes;
    let keep = options.keep;
    let orphans = options.orphans;
    let target = options.target;

            if !yes
            {
                return Err(usage_error("backup prune moves old snapshots to trash; re-run with --yes"));
            }
            if orphans
            {
                let moved = prune_orphan_state_backups()?;
                if json
                {
                    print_json_report(&serde_json::json!({"orphan_stores_moved": moved}))?;
                    return Ok(());
                }
                println!("moved {moved} orphaned backup store(s) to backup trash");
                return Ok(());
            }
            let keep = keep.unwrap_or_else(crate::settings::state_backup_keep);
            let moved = prune_state_backups(target, keep)?;
            if json
            {
                print_state_prune_json(moved, keep)?;
                return Ok(());
            }
            print_state_prune_text(moved, keep);
            return Ok(());

}

/// Print the prune result as JSON.
pub(super) fn print_state_prune_json(moved: usize, keep: usize) -> Result<(), AppError>
{
    print_json_report(&serde_json::json!({"moved": moved, "keep": keep}))?;
    return Ok(());
}

/// Print the prune result for a human reader.
pub(super) fn print_state_prune_text(moved: usize, keep: usize)
{
    println!("pruned {moved} state backup(s), keeping {keep}");
}

pub(super) fn handle_backup_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "list".to_string();
    let mut id: Option<String> = None;
    let mut game_root: Option<PathBuf> = None;
    let mut global = false;
    let mut json = false;
    let mut yes = false;
    let mut orphans = false;
    let mut reason = String::new();
    let mut keep: Option<usize> = None;
    let mut iter = arguments.into_iter();
    let mut first = true;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--global" => global = true,
            "--orphans" => orphans = true,
            "--json" => json = true,
            "--yes" => yes = true,
            "--reason" =>
            {
                reason = iter
                    .next()
                    .ok_or_else(|| usage_error("--reason needs text"))?;
            }
            "--keep" =>
            {
                keep = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--keep needs a number"))?
                        .parse::<usize>()
                        .map_err(|err| usage_error(&format!("--keep needs a positive number: {err}")))?,
                );
            }
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if first
                {
                    action = other.to_string();
                    first = false;
                }
                else if id.is_none()
                {
                    id = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("backup takes at most one snapshot id"));
                }
            }
        }
    }
    let root = game_root.unwrap_or_else(default_game_root_path);
    let scope = if global
    {
        BackupScope::Global
    }
    else
    {
        BackupScope::Game
    };
    let target = backup_target(scope, &root);
    return match action.as_str()
    {
        "create" => backup_create(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "list" => backup_list(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "verify" => backup_verify(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "restore" => backup_restore(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "prune" => backup_prune(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        _ => Err(usage_error(
            "backup supports `create`, `list`, `verify`, `restore` and `prune`",
        )),
    };
}

/// Which backup root this invocation targets.
pub(super) enum BackupScope
{
    Global,
    Game,
}

/// Build the backup target for this invocation.
pub(super) fn backup_target(scope: BackupScope, root: &Path) -> StateBackupTarget<'_>
{
    return match scope
    {
        BackupScope::Global => StateBackupTarget::Global,
        BackupScope::Game => StateBackupTarget::Game(root),
    };
}
