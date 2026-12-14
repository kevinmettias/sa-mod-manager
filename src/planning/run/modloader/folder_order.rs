//! Ordering `ModLoader` folders so the compatibility catalog's priority constraints hold, by a stable topological sort.

use super::{BTreeSet, AppError};

/// A named ordering rule between ModLoader folders. `above` must load after
/// `below` (higher priority number) for the rule to hold.
pub(in crate::planning::run) struct PriorityConstraint
{
    pub(in crate::planning::run) id: String,
    pub(in crate::planning::run) above_contains: String,
    pub(in crate::planning::run) below_contains: String,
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

/// The folder-index edges one priority constraint requires.
pub(in crate::planning::run) fn constraint_edges(
    constraint: &PriorityConstraint,
    original: &[String],
) -> Vec<(usize, usize)>
{
    let above_needle = constraint.above_contains.to_ascii_lowercase();
    let below_needle = constraint.below_contains.to_ascii_lowercase();
    let above: Vec<usize> = original
        .iter()
        .enumerate()
        .filter(|(_, folder)| folder.to_ascii_lowercase().contains(&above_needle))
        .map(|(idx, _)| idx)
        .collect();
    let below: Vec<usize> = original
        .iter()
        .enumerate()
        .filter(|(_, folder)| folder.to_ascii_lowercase().contains(&below_needle))
        .map(|(idx, _)| idx)
        .collect();
    let mut edges = Vec::new();
    for &above_idx in &above
    {
        for &below_idx in &below
        {
            if above_idx != below_idx
            {
                edges.push((below_idx, above_idx));
            }
        }
    }
    return edges;
}

pub(in crate::planning::run) fn solve_folder_order_with(
    mods_folders: &[BTreeSet<String>],
    constraints: &[PriorityConstraint],
) -> Result<Vec<String>, AppError>
{
    let mut original: Vec<String> = Vec::new();
    for folders in mods_folders
    {
        for folder in folders
        {
            if !original.iter().any(|existing| existing.eq_ignore_ascii_case(folder))
            {
                original.push(folder.clone());
            }
        }
    }
    if original.is_empty()
    {
        return Ok(original);
    }

    // Edges point from the folder that must load first to the one that must load
    // after it.
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for constraint in constraints
    {
        let constraint_edges_value = constraint_edges(constraint, &original);
        edges.extend(constraint_edges_value);
    }
    if edges.is_empty()
    {
        return Ok(original);
    }

    let count = original.len();
    let mut indegree = vec![0usize; count];
    for &(_, to) in &edges
    {
        indegree[to] += 1;
    }
    let mut emitted = vec![false; count];
    let mut order: Vec<String> = Vec::new();
    while order.len() < count
    {
        // Ready nodes keep their original position as the tiebreak, so a profile
        // without constraints is unchanged.
        let Some(next) = (0..count).find(|&idx| !emitted[idx] && indegree[idx] == 0) else {
            return Err(AppError::Usage(format!(
                "priority constraints are unsatisfiable (cycle) at {}; fix the profile load order",
                constraints
                    .first()
                    .map(|constraint| constraint.id.as_str())
                    .unwrap_or("priority constraints")
            )));
        };
        emitted[next] = true;
        order.push(original[next].clone());
        for &(from, to) in &edges
        {
            if from == next && !emitted[to]
            {
                indegree[to] = indegree[to].saturating_sub(1);
            }
        }
    }
    return Ok(order);
}
