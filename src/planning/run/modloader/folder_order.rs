//! ModLoader folder ordering with core catalog constraints and compatibility re-exports.

use super::{BTreeSet, AppError};
pub(crate) use sa_mod_manager_modloader_ini::PriorityConstraint;

/// Resolve the profile's load order into a folder order that satisfies the
/// priority constraints from the compatibility catalog, using a stable
/// topological sort so unrelated folders keep their relative order.
pub(in crate::planning::run) fn solve_folder_order(mods_folders: &[BTreeSet<String>]) -> Result<Vec<String>, AppError>
{
    let constraints: Vec<PriorityConstraint> = crate::workspace::priority_constraints()
        .into_iter()
        .map(|constraint| PriorityConstraint {
            id: constraint.id,
            above_contains: constraint.above,
            below_contains: constraint.below,
        })
        .collect();
    return solve_folder_order_with(mods_folders, &constraints);
}

pub(in crate::planning::run) fn solve_folder_order_with(
    mods_folders: &[BTreeSet<String>],
    constraints: &[PriorityConstraint],
) -> Result<Vec<String>, AppError>
{
    return sa_mod_manager_modloader_ini::solve_folder_order_with(mods_folders, constraints)
        .map_err(AppError::Usage);
}
