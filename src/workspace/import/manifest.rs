//! The import.json manifest recorded for each imported package: writing it and reading it back.

use super::{Serialize, Deserialize, Path, PackageReport, InstallPlan, AppError, fs, hash_tree, sha256_file, unix_now, ErrorContext, write_text_atomic, read_capped, MAX_CONTROL_FILE_BYTES};

/// The analyzed import written into the mod library.
pub(super) struct ImportManifestRequest<'a>
{
    pub(super) package: &'a Path,
    pub(super) library_root: &'a Path,
    pub(super) report: &'a PackageReport,
    pub(super) plan: &'a InstallPlan,
    pub(super) source_root: &'a Path,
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

pub(super) fn write_import_manifest(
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
pub(super) const CURRENT_IMPORT_MANIFEST_VERSION: u32 = 1;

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
