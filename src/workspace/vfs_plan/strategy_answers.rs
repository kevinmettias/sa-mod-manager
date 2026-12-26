//! What the game's deployment strategy makes of the files a run would copy, asked for a mount that must show the game the same result.

use super::overlay_targets::game_relative_target;
use super::{AppError, Path, PathBuf};
use super::super::run_plan::RunPlanPlacement;
use crate::game::DeploymentStrategy;
use crate::planning::{ArchiveReplacement, DeployAction, DeploymentExecution};

/// The files of one install root, by what becomes of them.
#[derive(Debug, Default)]
pub(super) struct StrategyAnswers
{
    /// Files that appear at their own path, each with its game-relative target.
    /// A mount shows the library's file, so a copy and a link are the same here.
    pub(super) loose: Vec<(PathBuf, String)>,
    /// Targets the strategy leaves out.
    pub(super) skipped: Vec<String>,
    /// Files that become archive entries instead, each with the target it would
    /// lie at, in the order a run puts them in.
    pub(super) edits: Vec<(String, ArchiveReplacement)>,
}

/// Ask the strategy about each file of one install root, as a run does. A
/// strategy that fails has no answer, so its error refuses the plan.
///
/// The overlay strategy is the one that is not asked: it is this mount, which
/// shows every file at its own path.
pub(super) fn ask_strategy(
    deployment: &DeploymentExecution,
    game_root: &Path,
    files: &[RunPlanPlacement],
) -> Result<StrategyAnswers, AppError>
{
    let is_overlay = *deployment.strategy() == DeploymentStrategy::Overlay;
    let mut answers = StrategyAnswers::default();
    let mut edits: Vec<(&Path, String, ArchiveReplacement)> = Vec::new();
    for file in files
    {
        let target = game_relative_target(&file.destination, game_root);
        let action = if is_overlay
        {
            DeployAction::Copy
        }
        else
        {
            let folder = file.source_folder();
            deployment.resolve_action(
                game_root,
                folder,
                file.source.strip_prefix(folder).unwrap_or(&file.source),
                file.destination.strip_prefix(game_root).unwrap_or(&file.destination),
                &file.mod_id,
            )?
        };
        match action
        {
            DeployAction::Copy | DeployAction::Link => answers.loose.push((file.source.clone(), target)),
            DeployAction::Skip => answers.skipped.push(target),
            DeployAction::ArchiveReplace(edit) => edits.push((file.source.as_path(), target, edit)),
        }
    }
    edits.sort_by_key(|(source, _, _)| return *source);
    answers.edits = edits.into_iter().map(|(_, target, edit)| return (target, edit)).collect();
    return Ok(answers);
}
