//! ModLoader folder ordering with core catalog constraints and compatibility re-exports.

use super::{BTreeSet, AppError};
#[cfg(feature = "modloader-ini")]
pub(crate) use sa_mod_manager_modloader_ini::PriorityConstraint;

#[cfg(not(feature = "modloader-ini"))]
#[derive(Clone, Debug)]
pub(crate) struct PriorityConstraint
{
    pub(crate) id: String,
    pub(crate) above_contains: String,
    pub(crate) below_contains: String,
}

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
    #[cfg(feature = "modloader-ini")]
    {
        return sa_mod_manager_modloader_ini::solve_folder_order_with(mods_folders, constraints)
            .map_err(AppError::Usage);
    }
    #[cfg(not(feature = "modloader-ini"))]
    {
        let _ = constraints;
        let mut ordered: Vec<String> = Vec::new();
        for folder in mods_folders
        {
            if let Some(name) = folder.iter().next()
                && !ordered.contains(name)
            {
                ordered.push(name.clone());
            }
        }
        return Ok(ordered);
    }
}
