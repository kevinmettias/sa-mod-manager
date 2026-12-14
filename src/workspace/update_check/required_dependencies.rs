//! The installed providers a mod declares it requires, for the dependency-update badge.

use super::ModConfigJson;

/// Installed providers this mod declares it requires, from its own `requires`
/// list and package metadata. Used for the dependency-update badge.
pub(crate) fn required_dependency_ids(
    config: &ModConfigJson,
) -> std::collections::BTreeSet<String>
{
    let mut ids = std::collections::BTreeSet::new();
    for id in &config.requires
    {
        ids.insert(id.clone());
    }
    for metadata in &config.package_metadata
    {
        for dependency in &metadata.dependencies
        {
            if crate::parsing::has_requirement_declaration(&metadata.format, dependency)
            {
                ids.insert(dependency.id.clone());
            }
        }
    }
    return ids;
}
