//! Operations the package readme's copy instructions add, reconciled with the ones the package layout planned.

use super::{TargetKind, ReadmeAction, normalize_path, is_source_file, ReadmeInstruction, PlanBuildCollections, collapse_modloader_source, is_excluded_path, is_include_naming_source, path_from_package_root, is_optional_source, is_option_selected, is_strictly_contained_by_source, is_same_source_root, has_source_overlap, is_same_target_root, InstallOperation, Path, InstallCandidate, is_path_under_folder, PlanPlacement, is_runtime_layer_file, is_documentation_file_name, file_name, BTreeSet, ModInstallRootJson, target_template, AppError, target_root_for, PathBuf, PackageReport, SourceStatsIndex, CommandOptions};

mod folder_roots;
mod reconciliation;
mod refinement;
mod rescued_files;
mod targets;

pub(super) use self::folder_roots::{ReadmeFolderRoot, readme_folder_roots};
pub(super) use self::reconciliation::should_push_readme_operation;
pub(super) use self::refinement::{
    RefinedSandboxCheck, absorb_refined_operations, drop_alternative_source_operations, drop_refined_operations,
    is_loaded_by_name_where_it_lies, is_operation_payload_within_folder,
};
pub(super) use self::rescued_files::{
    PlannedTarget, ResidualReadmeRequest, plugin_configs_left_by_refinement, remainder_game_directory_operations,
    residual_readme_operations, runtime_files_left_by_refinement,
};
#[cfg(test)]
pub(crate) use self::targets::PACKAGE_GTA3_IMG_TARGET;
pub(crate) use self::targets::{ReadmeCopyInstallRoot, readme_copy_install_root};
pub(super) use self::targets::{readme_target_kind, resolve_readme_target};

pub(super) struct PlanReadmeContext<'a>
{
    pub(super) report: &'a PackageReport,
    pub(super) index: &'a SourceStatsIndex,
    pub(super) options: &'a CommandOptions,
    pub(super) placement: &'a PlanPlacement,
    pub(super) package_id: &'a str,
    pub(super) auto_confidence: f32,
}

pub(super) fn add_readme_operations(
    context: PlanReadmeContext<'_>,
    collections: &mut PlanBuildCollections,
) -> usize
{
    let folder_roots = readme_folder_roots(&context);
    let mut count = 0usize;
    for instruction in &context.report.readme_instructions
    {
        if should_push_readme_operation(instruction, &context, &folder_roots, collections)
        {
            count = count.saturating_add(1);
        }
    }
    return count;
}
