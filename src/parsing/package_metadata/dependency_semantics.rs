//! How a declaring ecosystem's dependencies read: the platform ids its launcher supplies and which declarations require another mod to be present.

use super::DeclaredDependency;

/// Loader and runtime ids the declaring ecosystem's launcher supplies, so a
/// package's `requires` on one needs no provider of its own. The mapping
/// belongs to the metadata format, not to the dependency evaluator: a Forge
/// plugin requiring `fabricloader` declares a real missing dependency, while a
/// Fabric mod requiring it does not.
pub(crate) fn ecosystem_platform_dependencies(format: crate::model::MetadataFormat) -> &'static [&'static str]
{
    return match format
    {
        crate::model::MetadataFormat::Fabric => &["minecraft", "java", "fabricloader"],
        crate::model::MetadataFormat::Forge => &["minecraft", "java", "forge"],
        crate::model::MetadataFormat::NeoForge => &["minecraft", "java", "neoforge"],
        _ => &[],
    };
}

/// Whether a declaration needs another mod to be present, not just placed in
/// order. `requires` always does. Forge and NeoForge fold a mandatory
/// dependency's `ordering` into its kind, so their mandatory `after`/`before`
/// still require the other mod. A Bethesda master is required as well, but the
/// game's own masters are no mod the manager could provide, so masters stay
/// ordering declarations.
pub(crate) fn has_requirement_declaration(format: crate::model::MetadataFormat, dependency: &DeclaredDependency) -> bool
{
    if dependency.kind == crate::model::DeclaredDependencyKind::Requires
    {
        return true;
    }
    let ordered = matches!(
        dependency.kind,
        crate::model::DeclaredDependencyKind::After | crate::model::DeclaredDependencyKind::Before
    );
    return ordered
        && dependency.mandatory
        && matches!(format, crate::model::MetadataFormat::Forge | crate::model::MetadataFormat::NeoForge);
}
