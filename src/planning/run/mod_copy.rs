//! Copying each enabled mod's install roots into the game folder through the run journal.

use super::super::content::effective_install_roots;
use super::super::copy_journal::{
    CopyPolicy, DeploymentExecution, DeploymentLedger, apply_copy_tree_with_journal_and_policy,
    apply_owed_archive_edits,
};
use super::{log_warn, ProfileModEntry, fs, AppError, Path, WinnerRules, Write, escape_value, ModConfigJson, read_mod_config_json, RunInstallContext, PathBuf, extract_archive_to_named_staging, ModInstallRootJson, path_from_package_root, CopyJournalContext};

pub(super) fn apply_profile_mods_for_run(
    entries: &[ProfileModEntry],
    paths: RunPaths<'_>,
    journal: &mut fs::File,
    rules: RunRules<'_>,
) -> Result<(), AppError>
{
    let RunRules {
        skip_files,
        winners,
        deployment,
    } = rules;
    for entry in entries
    {
        write_profile_mod_start(journal, entry)?;
        apply_profile_mod_for_run(
        entry,
        paths,
        journal,
        RunRules { skip_files, winners, deployment },
    )?;
    }
    return Ok(());
}

/// The install and backup roots one run copies between, and what it has done.
#[derive(Clone, Copy)]
pub(super) struct RunPaths<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) backup_root: &'a Path,
    pub(super) ledger: &'a DeploymentLedger,
}

/// Put the mod files that belong in archives into them. The last step that
/// changes files: merges and patches of such files are part of it.
pub(super) fn fill_archives_for_run(
    paths: RunPaths<'_>,
    journal: &mut fs::File,
    deployment: &DeploymentExecution,
) -> Result<(), AppError>
{
    return apply_owed_archive_edits(&mut CopyJournalContext {
        game_root: paths.game_root,
        backup_root: paths.backup_root,
        journal,
        deployment: deployment.clone(),
        ledger: paths.ledger,
    });
}

/// The per-run skip and winner rules.
pub(super) struct RunRules<'a>
{
    pub(super) skip_files: &'a [String],
    pub(super) winners: &'a WinnerRules<'a>,
    pub(super) deployment: &'a DeploymentExecution,
}

pub(super) fn write_profile_mod_start(
    journal: &mut fs::File,
    entry: &ProfileModEntry,
) -> Result<(), AppError>
{
    writeln!(
        journal,
        "profile_mod={}|{}|{}",
        escape_value(&entry.id),
        entry.load_order,
        escape_value(&entry.config.display().to_string())
    )?;
    return Ok(());
}

/// Whether a run deploys a profile-enabled mod with this config: one marked
/// `needs-review`, or disabled in its own mod.json, is skipped (see
/// [`apply_profile_mod_for_run`]). Preflight, the conflict index and the
/// dependency checks reason about the same set, so a mod the run skips never
/// satisfies another's requirement or wins a file it does not copy.
pub(crate) fn is_mod_config_deployable(config: &ModConfigJson) -> bool
{
    return config.enabled && config.review != Some(crate::model::ReviewState::NeedsReview);
}

pub(super) fn apply_profile_mod_for_run(
    entry: &ProfileModEntry,
    paths: RunPaths<'_>,
    journal: &mut fs::File,
    rules: RunRules<'_>,
) -> Result<(), AppError>
{
    let RunPaths {
        game_root,
        backup_root,
        ledger,
    } = paths;
    let RunRules {
        skip_files,
        winners,
        deployment,
    } = rules;
    let config = read_mod_config_json(&entry.config)?;
    if config.review == Some(crate::model::ReviewState::NeedsReview)
    {
        writeln!(
            journal,
            "blocked_review={}|{}",
            escape_value(&config.id),
            escape_value(config.shape.as_ref().map(|shape| shape.as_str()).unwrap_or("unknown"))
        )?;
        log_warn!(
            "skipped {}: package shape {} requires review before it can run",
            config.id,
            config.shape.as_ref().map(|shape| shape.as_str()).unwrap_or("unknown")
        );
        return Ok(());
    }
    if !config.enabled
    {
        return Ok(());
    }
    let staging_root = staging_root_for_mod_config(&config, game_root)?;
    // Roots copy in the mod's configured order: the planner puts an overlay
    // after the tree it overlays, so a later root wins a shared file. This is
    // the same resolution preflight, the content index and VFS use.
    let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
    let mut run_context = RunInstallContext {
        game_root,
        backup_root,
        journal,
        ledger,
    };
    for root in roots
    {
        apply_run_install_root(
            &root,
            &staging_root,
            &mut run_context,
            RunRootScope {
                skip_files,
                winners,
                deployment,
                mod_id: &entry.id,
            },
        )?;
    }
    return Ok(());
}

/// Refuse a run before it copies anything when the game's save strategy cannot
/// say which of the mods' files are saves. A mod still packed is unpacked to
/// its staging folder to be read, as the copy does again.
pub(super) fn settle_save_names_for_run(entries: &[ProfileModEntry], game_root: &Path) -> Result<(), AppError>
{
    return crate::planning::save_names::settle_save_names(game_root, || {
        let mut sources = Vec::new();
        for entry in entries
        {
            let config = read_mod_config_json(&entry.config)?;
            if !is_mod_config_deployable(&config)
            {
                continue;
            }
            let staging_root = staging_root_for_mod_config(&config, game_root)?;
            for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
            {
                if !root.kind.eq_ignore_ascii_case("bootstrap")
                {
                    sources.push(staging_root.join(path_from_package_root(&root.source)?));
                }
            }
        }
        return Ok(sources);
    });
}

pub(super) fn staging_root_for_mod_config(
    config: &ModConfigJson,
    game_root: &Path,
) -> Result<PathBuf, AppError>
{
    return if let Some(source_root) = &config.source_root
    {
        Ok(source_root.clone())
    }
    else if config.package.is_dir()
    {
        Ok(config.package.clone())
    }
    else
    {
        extract_archive_to_named_staging(&config.package, game_root, &config.id)
    };
}

/// The per-run rules one install root is applied under.
pub(super) struct RunRootScope<'a>
{
    pub(super) skip_files: &'a [String],
    pub(super) winners: &'a WinnerRules<'a>,
    pub(super) deployment: &'a DeploymentExecution,
    pub(super) mod_id: &'a str,
}

pub(super) fn apply_run_install_root(
    root: &ModInstallRootJson,
    staging_root: &Path,
    context: &mut RunInstallContext,
    scope: RunRootScope<'_>,
) -> Result<(), AppError>
{
    let RunRootScope {
        skip_files,
        winners,
        deployment,
        mod_id,
    } = scope;
    if root.kind.eq_ignore_ascii_case("bootstrap")
    {
        write_blocked_bootstrap(context.journal, BlockedBootstrapEntry { source: &root.source, target: &root.target })?;
        return Ok(());
    }

    let source_abs = staging_root.join(path_from_package_root(&root.source)?);
    if !source_abs.exists()
    {
        write_missing_source(context.journal, &source_abs)?;
        return Ok(());
    }
    let target_root = context
        .game_root
        .join(path_from_package_root(&root.target)?);
    let mut copy_context = CopyJournalContext {
        game_root: context.game_root,
        backup_root: context.backup_root,
        journal: context.journal,
        deployment: deployment.clone(),
        ledger: context.ledger,
    };
    let policy = CopyPolicy {
        skip: skip_files,
        winners: if winners.claims.is_empty() {
            None
        } else {
            Some(winners.claims)
        },
        winner_provides: Some(winners.provides),
        mod_id,
    };
    return apply_copy_tree_with_journal_and_policy(
        &source_abs,
        &target_root,
        &mut copy_context,
        Some(&policy),
    );
}

pub(super) fn write_blocked_bootstrap(journal: &mut fs::File, entry: BlockedBootstrapEntry<'_>) -> Result<(), AppError>
{
    let source = entry.source;
    let target = entry.target;
    writeln!(
        journal,
        "blocked_bootstrap={}|{}",
        escape_value(source),
        escape_value(target)
    )?;
    return Ok(());
}

pub(super) struct BlockedBootstrapEntry<'a>
{
    pub(super) source: &'a str,
    pub(super) target: &'a str,
}

pub(super) fn write_missing_source(journal: &mut fs::File, source_abs: &Path) -> Result<(), AppError>
{
    writeln!(
        journal,
        "missing_source={}",
        escape_value(&source_abs.display().to_string())
    )?;
    return Ok(());
}
