//! Detects which catalog dependencies are present in a game folder.

use super::{Path, DependencyStatus, dependency_catalog, Dependency, BTreeSet, builtin_dependencies};

pub fn collect_dependency_status(game_root: &Path) -> Vec<DependencyStatus>
{
    return dependency_status_from(game_root, dependency_catalog());
}

/// The same when files and folders also count that are not there now:
/// `is_brought` says whether a run puts this one into the game folder.
pub(crate) fn collect_dependency_status_with(game_root: &Path, is_brought: &dyn Fn(&str) -> bool) -> Vec<DependencyStatus>
{
    return dependency_status_in(game_root, dependency_catalog(), is_brought);
}

pub(super) fn dependency_status_from(game_root: &Path, catalog: Vec<Dependency>) -> Vec<DependencyStatus>
{
    return dependency_status_in(game_root, catalog, &|_| return false);
}

/// The entries a package declares are about its own game: another game is
/// checked against the entries of its package and of the person's catalog, and
/// a folder no game is detected in against those of the catalog alone.
fn dependency_status_in(game_root: &Path, catalog: Vec<Dependency>, is_brought: &dyn Fn(&str) -> bool) -> Vec<DependencyStatus>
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
    let mut statuses = Vec::new();
    for dependency in catalog
    {
        if declared.contains(&dependency.id) && !allowed.contains(&dependency.id)
        {
            continue;
        }
        let mut evidence = Vec::new();
        for file in &dependency.files
        {
            if game_root.join(file).is_file() || is_brought(file)
            {
                evidence.push(file.clone());
            }
        }
        for folder in &dependency.folders
        {
            if game_root.join(folder).exists() || is_brought(folder)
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
