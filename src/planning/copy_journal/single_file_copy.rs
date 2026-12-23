//! Journaled copy of a single-file install root into its target directory.

// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::Mutex;
use super::{log_warn, log_debug, Path, PathBuf, CopyJournalContext, CopyPolicy, AppError, install_root_destination, RootShape, protected_file_kind, Write, escape_value, should_skip_file, has_destination_winner_allowance, destination_is_identical, prepare_contained_parent, SharedJournal, journal_destination_state, sync_shared_journal, write_copy_line};
use super::deployment::{DeployAction, apply_archive_replacement, copy_or_link_and_hash};

/// Journaled copy of a single-file install root. The configured target is a
/// directory; the file keeps its own name inside it (`source = "spreadfix.asi"`,
/// `target = "."` installs `<game>/spreadfix.asi`). Journaling, backup and hash
/// handling match the tree copy, so rollback treats it identically.
pub(super) fn apply_single_file_with_journal(
    source_abs: &Path,
    target_root: &Path,
    context: &mut CopyJournalContext,
    policy: Option<&CopyPolicy<'_>>,
) -> Result<(), AppError>
{
    let name = source_abs.file_name().ok_or_else(|| {
        AppError::Usage(format!(
            "single-file install root has no file name: {}",
            source_abs.display()
        ))
    })?;
    let dest = install_root_destination(source_abs, source_abs, target_root, RootShape::SingleFile);
    if let Some(kind) = protected_file_kind(source_abs, &dest, context.game_root)
    {
        writeln!(
            context.journal,
            "{}={}|{}",
            kind.journal_prefix(),
            escape_value(&name.to_string_lossy()),
            escape_value(&dest.display().to_string())
        )?;
        log_warn!(
            "blocked {} file {}; {}",
            kind.label(),
            source_abs.display(),
            kind.remedy()
        );
        return Ok(());
    }
    if let Some(policy) = policy
        && should_skip_file(policy.skip, dest.strip_prefix(context.game_root).unwrap_or(&dest))
    {
        writeln!(
            context.journal,
            "skip_file={}",
            escape_value(&name.to_string_lossy())
        )?;
        log_debug!("skipped by profile skip_files: {}", name.to_string_lossy());
        return Ok(());
    }
    if let Some(policy) = policy
        && !has_destination_winner_allowance(policy, &dest, context.game_root)
    {
        return Ok(());
    }
    let mod_id = policy.map(|policy| policy.mod_id).unwrap_or("");
    let relative_source = PathBuf::from(name);
    let relative_dest = dest
        .strip_prefix(context.game_root)
        .unwrap_or(&dest)
        .to_path_buf();
    let action = context.deployment.resolve_action(
        context.game_root,
        source_abs.parent().unwrap_or(context.game_root),
        &relative_source,
        &relative_dest,
        mod_id,
    )?;
    if action == DeployAction::Skip
    {
        writeln!(
            context.journal,
            "strategy_skip={}",
            escape_value(&name.to_string_lossy())
        )?;
        log_debug!("skipped by deployment strategy: {}", name.to_string_lossy());
        return Ok(());
    }
    if let DeployAction::ArchiveReplace { archive, entry, payload } = &action
    {
        let canonical_game_root = context.game_root.canonicalize()?;
        prepare_contained_parent(&archive, &canonical_game_root, &mut *context.journal)?;
        let journal: SharedJournal = Mutex::new(&mut *context.journal);
        apply_archive_replacement(
            archive,
            entry,
            payload,
            context.game_root,
            context.backup_root,
            &journal,
        )?;
        return Ok(());
    }
    // A repeated run over a single-file root (a root-level `.asi`, or an
    // adopted file already in place) must be as incremental as the tree path:
    // identical bytes are neither backed up nor rewritten.
    if destination_is_identical(source_abs, &dest, context.game_root)?
    {
        log_debug!("kept identical: {}", dest.display());
        return Ok(());
    }
    let canonical_game_root = context.game_root.canonicalize()?;
    prepare_contained_parent(&dest, &canonical_game_root, &mut *context.journal)?;
    let journal: SharedJournal = Mutex::new(&mut *context.journal);
    journal_destination_state(&dest, context.game_root, context.backup_root, &journal)?;
    sync_shared_journal(&journal)?;
    let copied_hash = copy_or_link_and_hash(source_abs, &dest, action == DeployAction::Link)?;
    write_copy_line(&journal, source_abs, &dest, &copied_hash)?;
    return Ok(());
}
