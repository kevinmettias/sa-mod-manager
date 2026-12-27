//! Writing the profile's semantic merges over the winning copies, through the run journal.

use super::super::copy_journal::apply_generated_bytes_with_journal;
use super::{log_warn, log_info, fs, AppError, Write, escape_value, CopyJournalContext, RunPaths};

/// Replace each winning copy a plugin merged with the merged bytes. The write
/// takes the same backup and journal path as a copy, so cleanup restores the
/// file the run found. A copy that goes into an archive is merged there. A plugin that fails refuses the run: the caller rolls
/// back what is already copied.
pub(super) fn apply_semantic_merges_for_run(
    context: &crate::game::GameContext,
    profile_name: &str,
    paths: RunPaths<'_>,
    journal: &mut fs::File,
) -> Result<(), AppError>
{
    let RunPaths {
        game_root,
        backup_root,
        ledger,
    } = paths;
    for deployable in crate::workspace::semantic_merges_to_deploy(context, game_root, profile_name)?
    {
        let target = deployable.target.as_str();
        let relative = deployable.relative_path()?;
        let dest = game_root.join(&relative);
        let archived = ledger.deciding(&relative);
        let holder = archived.as_ref().map_or(&dest, |owed| return &owed.edit.payload);
        if !deployable.is_made_from(holder)
        {
            writeln!(journal, "merge_skipped={}|{}", escape_value(target), escape_value(&deployable.winner))?;
            log_warn!("semantic merge skipped: {target} does not hold the copy from {}", deployable.winner);
            continue;
        }
        if !ledger.owe_generated(game_root, &relative, &deployable.merge.content)?
        {
            let mut copy_context = CopyJournalContext {
                game_root,
                backup_root,
                journal,
                deployment: crate::planning::DeploymentExecution::for_generated_files(),
                ledger,
            };
            apply_generated_bytes_with_journal(&deployable.merge.content, &dest, &mut copy_context)?;
        }
        let plugins = deployable.merge.plugins.join(", ");
        writeln!(
            journal,
            "merge_applied={}|{}|{}",
            escape_value(target),
            escape_value(&plugins),
            escape_value(&deployable.merge.sha256)
        )?;
        log_info!("merged {target} with {plugins}");
    }
    return Ok(());
}
