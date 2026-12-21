//! Operations for a wrap's recorded install roots, re-homed under the importing mod's own `modloader` folder.

use super::{SourceStatsIndex, CommandOptions, PackageReport, PlanBuildCollections, ManifestInstallRoot, normalize_path, path_from_package_root, is_excluded_path, is_option_selected, PlanPlacement, InstallOperation, Path, PathBuf};

/// What turning a wrap's recorded roots into operations needs: the package's
/// file sizes, the install, the resolved placement, and the id the import
/// gives the mod.
pub(super) struct ManifestPlanContext<'a>
{
    pub(super) index: &'a SourceStatsIndex,
    pub(super) options: &'a CommandOptions,
    pub(super) placement: &'a PlanPlacement,
    pub(super) package_id: &'a str,
}

pub(super) fn add_manifest_operations(
    report: &PackageReport,
    context: &ManifestPlanContext<'_>,
    collections: &mut PlanBuildCollections,
)
{
    for root in &report.manifest_roots
    {
        push_manifest_operation(root, context, collections);
    }
}

pub(super) fn push_manifest_operation(
    root: &ManifestInstallRoot,
    context: &ManifestPlanContext<'_>,
    collections: &mut PlanBuildCollections,
)
{
    let options = context.options;
    let source = normalize_path(&root.source);
    if path_from_package_root(&source).is_err()
    {
        collections.warnings.push(format!(
            "manifest source skipped: unsafe or absolute path `{source}`"
        ));
        return;
    }
    if !root.enabled || is_excluded_path(&source, &options.excludes)
    {
        return;
    }
    if root.optional && !is_option_selected(&options.includes, &source, &[])
    {
        collections
            .warnings
            .push(format!("optional manifest source skipped: {source}"));
        return;
    }

    let target_rel = match path_from_package_root(&root.target) {
        Ok(path) => path,
        Err(err) => {
            collections
                .warnings
                .push(format!("manifest target skipped for {source}: {err}"));
            return;
        }
    };
    // A wrap records the mod's ModLoader folder by the exporting game's id;
    // imported, the mod owns the folder its own id names, or two mods of
    // different ids would share one.
    let target_rel = if context.placement.is_loader_destination(&root.kind)
    {
        own_modloader_folder(&target_rel, context.package_id)
    }
    else
    {
        target_rel
    };
    let stats = context.index.stats(&source);
    let target_root = options.game_root.join(target_rel);
    collections.operations.push(InstallOperation {
        source_root: source,
        target_kind: root.kind.clone(),
        target_root,
        file_count: stats.file_count,
        total_bytes: stats.total_bytes,
        notes: root.notes.clone(),
        optional: root.optional,
    });
}

/// A target under `modloader/<folder>` with the mod's own folder in place of
/// `<folder>`; any deeper part (`gta3.img`) keeps its place. Other targets
/// are returned as they are.
pub(super) fn own_modloader_folder(target: &Path, package_id: &str) -> PathBuf
{
    let mut parts = target.components();
    let first = parts
        .next()
        .map(|part| part.as_os_str().to_string_lossy().to_string());
    let has_folder = parts.next().is_some();
    let Some(first) = first else
    {
        return target.to_path_buf();
    };
    if !has_folder || !crate::constants::is_loader_folder_word(&first)
    {
        return target.to_path_buf();
    }
    let mut own = PathBuf::from(first).join(crate::settings::modloader_folder_name(package_id));
    own.extend(parts);
    return own;
}
