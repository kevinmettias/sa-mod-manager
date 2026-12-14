
fn replacement_backup_path(source_root: &Path, package_id: &str) -> PathBuf
{
    let parent = source_root.parent().unwrap_or_else(|| Path::new("."));
    return parent.join(format!(
        ".replaced-source-{}-{}",
        safe_name(package_id),
        unix_now()
    ));
}

enum PreviousSourceState
{
    Present,
    Absent,
}

impl PreviousSourceState
{
    fn from_exists(exists: bool) -> Self
    {
        return if exists { Self::Present } else { Self::Absent };
    }
}
fn restore_previous_source(
    source_root: &Path,
    replaced_source: &Path,
    previous_source: PreviousSourceState,
) -> Result<(), AppError>
{
    if source_root.exists()
    {
        remove_directory_if_exists(source_root)?;
    }
    if matches!(previous_source, PreviousSourceState::Present) && replaced_source.exists()
    {
        fs::rename(replaced_source, source_root)?;
    }
    return Ok(());
}

/// The analyzed import written into the mod library.
struct ImportManifestRequest<'a>
{
    package: &'a Path,
    library_root: &'a Path,
    report: &'a PackageReport,
    plan: &'a InstallPlan,
    source_root: &'a Path,
}

fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}

/// The `import.json` manifest recorded for each imported package. Serialized and
/// parsed with `serde_json` (like `mod.json`/`profile.json`) so the on-disk form
/// survives reformatting or minifying instead of relying on one-field-per-line
/// prefix matching.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct ImportManifest
{
    pub(crate) version: u32,
    pub(crate) id: String,
    pub(crate) package: String,
    pub(crate) imported_unix: u64,
    pub(crate) entry_count: usize,
    pub(crate) operation_count: usize,
    /// SHA-256 of the original archive. `None` for folder imports.
    pub(crate) archive_sha256: Option<String>,
    /// Deterministic SHA-256 of the imported source tree.
    pub(crate) source_tree_sha256: Option<String>,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
}

fn write_import_manifest(
    request: ImportManifestRequest<'_>,
) -> Result<(), AppError>
{
    let ImportManifestRequest {
        package,
        library_root,
        report,
        plan,
        source_root,
    } = request;
    fs::create_dir_all(library_root)?;
    let import_manifest = library_root.join("import.json");
    let tree = hash_tree(source_root)?;
    let archive_sha256 = if package.is_file()
    {
        Some(sha256_file(package)?)
    }
    else
    {
        None
    };
    let manifest = ImportManifest {
        version: 1,
        id: plan.package_id.clone(),
        package: package.display().to_string(),
        imported_unix: unix_now(),
        entry_count: report.entries.len(),
        operation_count: plan.operations.len(),
        archive_sha256,
        source_tree_sha256: Some(tree.tree_sha256),
        file_count: tree.files.len(),
        total_bytes: tree.total_bytes,
    };
    let mut text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Usage(format!("serialize import json: {err}")))?;
    text.push('\n');
    write_text_atomic(&import_manifest, &text)
        .with_context(|| format!("write import manifest {}", import_manifest.display()))?;
    return Ok(());
}

/// Highest import-manifest format this manager writes/reads. Version 0 is a
/// legacy manifest that predates the field.
const CURRENT_IMPORT_MANIFEST_VERSION: u32 = 1;

/// Read an import manifest, tolerating any valid JSON layout (pretty, minified,
/// reordered) rather than a fixed line format.
pub(crate) fn read_import_manifest(path: &Path) -> Result<ImportManifest, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read import manifest {}", path.display()))?;
    let manifest: ImportManifest = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid import json {}: {err}", path.display())))?;
    if manifest.version > CURRENT_IMPORT_MANIFEST_VERSION
    {
        return Err(AppError::Usage(format!(
            "import manifest {} is version {}, newer than this manager supports (max {}); update sa-mod-manager",
            path.display(),
            manifest.version,
            CURRENT_IMPORT_MANIFEST_VERSION
        )));
    }
    return Ok(manifest);
}

pub(crate) fn target_template(kind: &TargetKind, package_id: &str) -> String
{
    return match kind {
        TargetKind::ModLoader => {
            format!(
                "modloader/{}",
                crate::settings::modloader_folder_name(package_id)
            )
        }
        TargetKind::Cleo => "CLEO".to_string(),
        TargetKind::CleoText => "CLEO/cleo_text".to_string(),
        TargetKind::CleoPlugin => "CLEO/cleo_plugins".to_string(),
        TargetKind::CleoModules => "CLEO/cleo_modules".to_string(),
        TargetKind::CleoSaves => "CLEO/cleo_saves".to_string(),
        TargetKind::Asi | TargetKind::Bootstrap => ".".to_string(),
        TargetKind::Scripts => "scripts".to_string(),
        TargetKind::DirectManaged => ".".to_string(),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
    include!("sections/part_28.rs");
    include!("sections/part_29.rs");
    include!("sections/part_30.rs");
    include!("sections/part_31.rs");
    include!("sections/part_32.rs");
    include!("sections/part_33.rs");
    include!("sections/part_34.rs");
    include!("sections/part_35.rs");
    include!("sections/part_36.rs");
    include!("sections/part_37.rs");
    include!("sections/part_38.rs");
    include!("sections/part_39.rs");
    include!("sections/part_40.rs");
    include!("sections/part_41.rs");
}
