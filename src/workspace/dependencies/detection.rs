//! Detects which catalog dependencies are present in a game folder.

use super::{Path, DependencyStatus, dependency_catalog, Dependency, BTreeSet, builtin_dependencies};

pub(crate) fn collect_dependency_status(game_root: &Path) -> Vec<DependencyStatus>
{
    return dependency_status_from(game_root, dependency_catalog());
}

/// Package-declared entries apply only to the package matching the resolved
/// game: another game is checked against its own package entries plus the
/// user catalog's entries. A folder no game is detected in keeps the loaded
/// package entries as before.
pub(super) fn dependency_status_from(game_root: &Path, catalog: Vec<Dependency>) -> Vec<DependencyStatus>
{
    let context = crate::game::GameContext::resolve(game_root);
    let declared: BTreeSet<String> = builtin_dependencies()
        .into_iter()
        .map(|dependency| dependency.id)
        .collect();
    let allowed: BTreeSet<String> = context
        .dependency_specs()
        .iter()
        .map(|spec| spec.id.clone())
        .collect();
    let resolved = context.has_resolved_game();
    let mut statuses = Vec::new();
    for dependency in catalog
    {
        if resolved
            && declared.contains(&dependency.id)
            && !allowed.contains(&dependency.id)
        {
            continue;
        }
        let mut evidence = Vec::new();
        for file in &dependency.files
        {
            if game_root.join(file).is_file()
            {
                evidence.push(file.clone());
            }
        }
        for folder in &dependency.folders
        {
            if game_root.join(folder).exists()
            {
                evidence.push(folder.clone());
            }
        }
        statuses.push(DependencyStatus {
            id: dependency.id,
            name: dependency.name,
            found: !evidence.is_empty(),
            optional: dependency.optional,
            required_by: dependency.required_by,
            evidence,
            has_source: dependency.url.is_some(),
            notes: dependency.notes,
        });
    }
    statuses.sort_by(|left, right| left.id.cmp(&right.id));
    return statuses;
}
