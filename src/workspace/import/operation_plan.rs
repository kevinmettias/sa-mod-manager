//! The package identity, plan digest and preview a typed import operation binds, and the check that an authorized plan is still the one being executed.

use super::{Serialize, Path, OptionSelection, PreparedImport, AppError, prepare_import_with_id, hash_tree, sha256_file, CommandOptions, BTreeSet, InstallPlan};

/// The plan an authorized deploy operation executes: built exactly as the
/// preview that authorized it, and refused before anything is written unless
/// it is the plan whose digest was authorized.
pub(crate) fn authorized_operation_plan(
    package: &Path,
    game_root: &Path,
    include_all_options: OptionSelection,
    authorized_digest: &str,
) -> Result<PreparedImport, AppError>
{
    let prepared = prepare_import_with_id(
        package,
        &operation_plan_options(game_root),
        include_all_options,
        None,
    )?;
    let digest = import_plan_digest(&package_identity(package)?, &prepared.plan)?;
    if digest != authorized_digest
    {
        return Err(AppError::Usage(format!(
            "the plan for {} is no longer the one this operation authorized; propose the deployment again",
            package.display()
        )));
    }
    return Ok(prepared);
}

/// A verified package identity and the exact plan a typed import operation
/// would execute.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImportOperationPreview
{
    pub(crate) package_id: String,
    pub(crate) package_identity: String,
    pub(crate) plan_digest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) dependencies: Vec<String>,
    pub(crate) operations: Vec<ImportOperationSummary>,
    pub(crate) included_options: Vec<String>,
    pub(crate) skipped_options: Vec<String>,
    pub(crate) warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImportOperationSummary
{
    pub(crate) source_root: String,
    pub(crate) target_kind: String,
    pub(crate) target_root: String,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
    pub(crate) optional: bool,
}

/// Analyze a package and return the identity and plan a typed import operation
/// will bind. The same analysis and refusals are used by real imports.
pub(crate) fn preview_import_operation(
    package: &Path,
    game_root: &Path,
    include_all_options: OptionSelection,
    as_id: Option<&str>,
) -> Result<ImportOperationPreview, AppError>
{
    let prepared = prepare_import_with_id(
        package,
        &operation_plan_options(game_root),
        include_all_options,
        as_id,
    )?;
    let package_identity = package_identity(package)?;
    let plan_digest = import_plan_digest(&package_identity, &prepared.plan)?;
    let operations = prepared
        .plan
        .operations
        .iter()
        .map(|operation| ImportOperationSummary {
            source_root: operation.source_root.clone(),
            target_kind: operation.target_kind.to_string(),
            target_root: operation.target_root.display().to_string(),
            file_count: operation.file_count,
            total_bytes: operation.total_bytes,
            optional: operation.optional,
        })
        .collect();
    let metadata = prepared.report.package_metadata.first();
    let dependencies = prepared
        .report
        .package_metadata
        .iter()
        .flat_map(|metadata| metadata.dependencies.iter())
        .map(|dependency| {
            format!(
                "{} {}{}",
                dependency.kind,
                dependency.id,
                dependency
                    .version
                    .as_deref()
                    .map(|version| format!(" {version}"))
                    .unwrap_or_default()
            )
        })
        .collect::<Vec<_>>();
    return Ok(ImportOperationPreview {
        package_id: prepared.plan.package_id.clone(),
        package_identity,
        plan_digest,
        display_name: metadata.and_then(|metadata| metadata.name.clone()),
        version: metadata.and_then(|metadata| metadata.version.clone()),
        dependencies,
        operations,
        included_options: prepared.plan.included_options.clone(),
        skipped_options: prepared.plan.skipped_options.clone(),
        warnings: prepared.plan.selection_warnings.iter().chain(&prepared.plan.warnings).cloned().collect(),
    });
}

pub(super) fn package_identity(package: &Path) -> Result<String, AppError>
{
    return if package.is_dir()
    {
        hash_tree(package).map(|tree| tree.tree_sha256)
    }
    else
    {
        sha256_file(package)
    };
}

/// The options an operation's plan is built with: no explicit selection, so
/// the mod's stored option choices apply, as in the preview that authorizes it.
pub(super) fn operation_plan_options(game_root: &Path) -> CommandOptions
{
    return CommandOptions {
        game_root: game_root.to_path_buf(),
        profile: String::new(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
}

pub(super) fn import_plan_digest(
    package_identity: &str,
    plan: &InstallPlan,
) -> Result<String, AppError>
{
    use super::super::content_identity::sha256_bytes;
    let mut operations = plan
        .operations
        .iter()
        .map(|operation| {
            serde_json::json!({
                "source_root": operation.source_root,
                "target_kind": operation.target_kind.to_string(),
                "target_root": operation.target_root.display().to_string(),
                "file_count": operation.file_count,
                "total_bytes": operation.total_bytes,
                "optional": operation.optional,
            })
        })
        .collect::<Vec<_>>();
    operations.sort_by_key(|value| value.to_string());
    let canonical = serde_json::json!({
        "package_id": plan.package_id,
        "package_identity": package_identity,
        "operations": operations,
        "included_options": plan.included_options,
        "skipped_options": plan.skipped_options,
    });
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize import plan digest: {err}")))?;
    return Ok(sha256_bytes(canonical.as_bytes()));
}
