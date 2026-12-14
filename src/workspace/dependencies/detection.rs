//! Detects which catalog dependencies are present in a game folder.

use super::{Path, DependencyStatus, dependency_catalog, Dependency, discover_install_at, BTreeSet, builtin_dependencies};

pub(crate) fn collect_dependency_status(game_root: &Path) -> Vec<DependencyStatus>
{
    return dependency_status_from(game_root, dependency_catalog());
}

/// The built-in entries are San Andreas runtimes (CLEO, limit adjusters,
/// `SkyGfx`), so another game is checked against the user catalog's own
/// entries alone. A folder no game is detected in keeps San Andreas, as a
/// plan does.
pub(super) fn dependency_status_from(game_root: &Path, catalog: Vec<Dependency>) -> Vec<DependencyStatus>
{
    let is_sa = discover_install_at(game_root).is_none_or(|install| install.adapter.has_sa_runtime_mechanics());
    let builtin: BTreeSet<String> = builtin_dependencies().into_iter().map(|dependency| dependency.id).collect();
    let mut statuses = Vec::new();
    for dependency in catalog
    {
        if !is_sa && builtin.contains(&dependency.id)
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
