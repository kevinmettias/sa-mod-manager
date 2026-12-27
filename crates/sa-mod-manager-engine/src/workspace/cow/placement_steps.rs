//! What the game's deployment strategy makes of each file a profile places, in the order an environment takes them.

use crate::game::DeploymentStrategy;
use crate::planning::{ArchiveReplacement, DeployAction, DeploymentExecution};
use super::super::run_plan::RunPlanPlacement;
use super::{AppError, Path, PathBuf};

/// One planned file and what becomes of it. A build carries these out and a
/// refresh compares them with what was built, so both ask the strategy here.
pub(super) struct PlacementStep<'a>
{
    pub(super) placement: &'a RunPlanPlacement,
    /// Where the file goes, relative to the game folder.
    pub(super) relative: PathBuf,
    pub(super) action: StepAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum StepAction
{
    /// Copy the file to its path.
    Copy,
    /// Hardlink the file to its path.
    Link,
    /// The strategy leaves the file out.
    LeaveOut,
    /// The mod no longer has the file.
    Missing,
    /// The file belongs outside the game folder, where no environment writes.
    Outside,
    /// The file becomes an entry of an archive in the environment.
    EditArchive(ArchiveReplacement),
}

/// Ask the strategy about every planned file, before anything is built. A
/// strategy that cannot fill an environment is refused here.
///
/// The files of one install root come before the archive edits it asks for, as
/// a run deploys them: the root itself may bring the archive.
pub(super) fn resolve_steps<'a>(
    deployment: &DeploymentExecution,
    game_root: &Path,
    placements: &'a [RunPlanPlacement],
) -> Result<Vec<PlacementStep<'a>>, AppError>
{
    if *deployment.strategy() == DeploymentStrategy::Overlay
    {
        return Err(AppError::Usage(
            "this game's package deploys mods through the VFS overlay; launch the profile through the overlay instead of an environment"
                .to_string(),
        ));
    }
    let mut steps = Vec::with_capacity(placements.len());
    for root in placements.chunk_by(|left, right| return left.mod_id == right.mod_id && left.root == right.root)
    {
        let mut edits = Vec::new();
        for placement in root
        {
            let step = resolve_step(deployment, game_root, placement)?;
            match step.action
            {
                StepAction::EditArchive(_) => edits.push(step),
                _ => steps.push(step),
            }
        }
        edits.sort_by(|left, right| return left.placement.source.cmp(&right.placement.source));
        steps.append(&mut edits);
    }
    return Ok(steps);
}

fn resolve_step<'a>(
    deployment: &DeploymentExecution,
    game_root: &Path,
    placement: &'a RunPlanPlacement,
) -> Result<PlacementStep<'a>, AppError>
{
    let Ok(relative) = placement.destination.strip_prefix(game_root) else
    {
        return Ok(PlacementStep {
            placement,
            relative: placement.destination.clone(),
            action: StepAction::Outside,
        });
    };
    let source_folder = placement.source_folder();
    let action = if placement.source.exists()
    {
        let relative_source = placement.source.strip_prefix(source_folder).unwrap_or(&placement.source);
        match deployment.resolve_action(game_root, source_folder, relative_source, relative, &placement.mod_id)?
        {
            DeployAction::Copy => StepAction::Copy,
            DeployAction::Link => StepAction::Link,
            DeployAction::Skip => StepAction::LeaveOut,
            DeployAction::ArchiveReplace(edit) => StepAction::EditArchive(edit),
        }
    }
    else
    {
        StepAction::Missing
    };
    return Ok(PlacementStep { placement, relative: relative.to_path_buf(), action });
}
