//! Package-declared detection-only runtime dependencies; no download sources.

use super::Dependency;

/// Dependencies loaded packages declare in `dependencies.toml`. No URLs are
/// added here: a source must come from the user catalog (`dependency_catalog`),
/// because guessing download links for third-party mods is not something the
/// manager should do.
pub(crate) fn builtin_dependencies() -> Vec<Dependency>
{
    let Ok(roots) = crate::capabilities::platform_package_roots() else
    {
        return Vec::new();
    };
    let Ok(packages) = crate::capabilities::load_packages(&roots) else
    {
        return Vec::new();
    };
    let mut dependencies = Vec::new();
    for record in packages.records()
    {
        let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let Some(spec) = &package.dependencies else
        {
            continue;
        };
        for entry in &spec.dependencies
        {
            if dependencies.iter().any(|known: &Dependency| return known.id == entry.id)
            {
                continue;
            }
            dependencies.push(Dependency {
                id: entry.id.clone(),
                name: entry.name.clone(),
                files: entry.files.clone(),
                folders: entry.folders.clone(),
                optional: entry.optional,
                required_by: entry.required_by.clone(),
                url: None,
                sha256: None,
                notes: entry.notes.clone(),
            });
        }
    }
    return dependencies;
}
