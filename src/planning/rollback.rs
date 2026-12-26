use crate::prelude::*;

mod journal_parsing;
mod journal_relocation;
mod run_journal;
mod rolled_back_marker;
mod destination_identity;
mod preflight;
mod backup_verification;
mod action_replay;
mod leftover_removal;

use self::journal_parsing::{
    BackupEntry, NewFileEntry, RollbackAction, RollbackJournal, parse_rollback_journal, split_escaped_fields,
};
use self::journal_relocation::JournalRelocation;
pub(crate) use self::run_journal::is_run_journal;
pub(crate) use self::rolled_back_marker::is_journal_already_rolled_back;
use self::rolled_back_marker::mark_journal_rolled_back;
use self::destination_identity::{KeptDestinations, destination_identity};
use self::preflight::{preflight_backups, preflight_new_files, settle_changed_destinations};
use self::backup_verification::{
    destination_already_matches_backup, ensure_backup_allowed, ensure_backup_hash_matches,
};
use self::action_replay::apply_rollback_actions;
use self::leftover_removal::{remove_created_directories, remove_staged_copies};

/// Upper bound on a rollback journal's size. One line per installed file plus a
/// small header; 64 MiB covers installs with millions of files while refusing a
/// pathological/corrupt journal instead of reading it whole into memory.
const MAX_JOURNAL_BYTES: u64 = 64 * 1024 * 1024;

/// Optional rollback behavior. `keep_modloader_ini` leaves the current
/// `modloader/modloader.ini` untouched while restoring everything else; useful
/// when ModLoader or the user rewrote the ini after the run and those edits
/// should survive cleanup.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RollbackOptions
{
    pub(crate) keep_modloader_ini: bool,
    pub(crate) changed_files: ChangedFiles,
}

impl RollbackOptions
{
    /// How a run is cleaned up once the game has been played on it: the game
    /// and its mods rewrite their own settings while they run.
    pub(crate) fn after_play() -> Self
    {
        return Self {
            keep_modloader_ini: false,
            changed_files: ChangedFiles::KeepInTrash,
        };
    }

    /// How `cleanup-run` rolls a journal back: a run's as after play, keeping
    /// what the game changed in the trash; any other (a permanent install
    /// given there by mistake) as `rollback` does, refusing a file changed
    /// since, which an install or an edit since owns.
    pub(crate) fn for_cleanup(journal_path: &Path) -> Self
    {
        if is_run_journal(journal_path)
        {
            return Self::after_play();
        }
        return Self::default();
    }
}

/// What a rollback does with a destination whose bytes changed after the
/// transaction wrote it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ChangedFiles
{
    /// Refuse the whole rollback: something installed or edited since owns
    /// the file now. A permanent install rolls back this way.
    #[default]
    Refuse,
    /// Copy the changed bytes to the trash, then restore. A run is temporary,
    /// and a CLEO script's ini, ReShade's preset or ENB's enbseries.ini is
    /// rewritten while the game plays; refusing left the run in the game.
    KeepInTrash,
}

/// Let package-declared executable plugins validate an explicit rollback or
/// cleanup before any destination file is restored or removed.
pub(crate) fn validate_rollback_plugins(
    game_root: &Path,
    journal_path: &Path,
    cleanup: bool,
    keep_modloader_ini: bool,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_rollback_with_plugins(
        &spec.plugins,
        game_root,
        journal_path,
        cleanup,
        keep_modloader_ini,
    );
}

fn validate_rollback_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    journal_path: &Path,
    cleanup: bool,
    keep_modloader_ini: bool,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateRollback))
    {
        return Ok(());
    }
    let payload = serde_json::json!({
        "journal": journal_path.display().to_string(),
        "cleanup": cleanup,
        // domain-vocabulary: allow: rollback plugin payload schema key
        "keep_modloader_ini": keep_modloader_ini,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateRollback)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateRollback.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid rollback verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the rollback: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

pub(crate) fn rollback_journal(journal_path: &Path, game_root: &Path) -> Result<(), AppError>
{
    return rollback_journal_with_options(journal_path, game_root, RollbackOptions::default());
}

pub(crate) fn rollback_journal_with_options(
    journal_path: &Path,
    game_root: &Path,
    options: RollbackOptions,
) -> Result<(), AppError>
{
    let _packages = crate::planning::hold_packages();
    crate::logging::open_for_game_root(game_root);
    ensure_journal_allowed(game_root, journal_path)?;
    let content = read_capped(journal_path, MAX_JOURNAL_BYTES)
        .with_context(|| format!("read rollback journal {}", journal_path.display()))?;
    // Checked before the records are parsed: the marker is written last, so
    // even a journal whose final record was torn is already restored.
    if is_journal_already_rolled_back(&content)
    {
        log_info!("already rolled back, nothing to restore: {}", journal_path.display());
        // The rollback that marked it records itself in the deploy history
        // only afterwards, and a failure there is only warned about. Until it
        // is recorded the history holds the run as applied, and installs,
        // adopt, baselines and state restores refuse, pointing here.
        if super::deploy_history::is_recorded_as_applied(game_root, journal_path)
            && let Err(err) = crate::planning::record_deploy_event(game_root, crate::model::DeployEventKind::RolledBack, "", journal_path)
        {
            log_warn!("could not record deploy history: {err}");
        }
        return Ok(());
    }
    // Runs are cleaned up newest first. A run stacked on this one replaced
    // its files, or counts on them without a record: a file this transaction
    // already deployed identically is skipped, not journaled. Taking them
    // out from under it would leave it recorded as applied over files it
    // no longer has.
    let later = super::deploy_history::applied_runs_after(game_root, journal_path);
    if !later.is_empty()
    {
        let (runs, state) = if later.len() == 1
        {
            ("run", "was prepared after this one and is still applied")
        }
        else
        {
            ("runs", "were prepared after this one and are still applied")
        };
        return Err(AppError::Usage(format!(
            "cannot roll back {}: {runs} {} {state} and may rely on or have replaced its files: clean up the later runs first, newest first",
            journal_path.display(),
            later.join(", ")
        )));
    }
    let rollback = parse_rollback_journal(&content, game_root)?;
    let mut skipped = KeptDestinations::default();
    if options.keep_modloader_ini
        && let Some(config_file) =
            crate::workspace::modloader_layout(game_root).and_then(|layout| layout.config_file)
    {
        skipped.keep(&config_file);
    }

    // A destination whose bytes differ from what this transaction wrote is
    // collected, not refused at once: the options decide what becomes of it.
    let mut changed = Vec::new();
    preflight_new_files(game_root, &rollback.new_files, &skipped, &mut changed)?;
    preflight_backups(game_root, &rollback.backups, &skipped, &mut changed)?;
    settle_changed_destinations(game_root, &changed, options.changed_files)?;

    apply_rollback_actions(game_root, &rollback, &skipped)?;
    // Before the created directories go: a staged copy would keep one.
    remove_staged_copies(&rollback);
    if rollback.directories_journaled
    {
        remove_created_directories(game_root, &rollback.created_directories);
    }
    // The folder is restored either way; without the marker a later rollback
    // of this journal is only as guarded as before, so say so and go on.
    if let Err(err) = mark_journal_rolled_back(journal_path, &content)
    {
        log_warn!(
            "could not mark {} as rolled back; do not clean it up again after another run: {err}",
            journal_path.display()
        );
    }

    log_info!("rollback complete: {}", journal_path.display());
    if let Err(err) = crate::planning::record_deploy_event(game_root, crate::model::DeployEventKind::RolledBack, "", journal_path)
    {
        log_warn!("could not record deploy history: {err}");
    }
    return Ok(());
}

fn ensure_journal_allowed(game_root: &Path, journal_path: &Path) -> Result<(), AppError>
{
    let journals_root = state_directory(game_root).join("journals");
    let root = journals_root
        .canonicalize()
        .with_context(|| format!("resolve journals directory {}", journals_root.display()))?;
    let journal = journal_path
        .canonicalize()
        .with_context(|| format!("resolve journal path {}", journal_path.display()))?;
    return if journal.starts_with(&root)
    {
        Ok(())
    }
    else
    {
        Err(AppError::Usage(format!(
            "journal must be under manager journals: {}",
            journals_root.display()
        )))
    };
}

#[cfg(test)]
mod tests;
