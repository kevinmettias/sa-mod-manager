//! Safe edits for package-driven save layouts: bounded field writes, checksum
//! recomputation, verified backups and file-name updates.

use crate::capabilities::save_layout::annotated::{AnnotatedField, Confidence, EditBounds};
use crate::prelude::{AppError, Path, PathBuf, Serialize, fs, sha256_file, unix_now, write_bytes_atomic};
use super::layout::{SaveRoute, display_value};
use super::layout_value::encode_field_value;

/// One field changed by a layout-driven patch.
#[derive(Clone, Debug, Serialize)]
pub(super) struct LayoutEditChange
{
    pub(super) address: String,
    pub(super) old: String,
    pub(super) new: String,
}

/// The report of a layout-driven patch, mirroring the GTA SA patch report.
#[derive(Clone, Debug, Serialize)]
pub(super) struct LayoutEditReport
{
    pub(super) source: String,
    pub(super) source_sha256: String,
    pub(super) output: String,
    pub(super) output_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) backup: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) backup_sha256: Option<String>,
    pub(super) checksum_ok: bool,
    pub(super) changes: Vec<LayoutEditChange>,
    pub(super) notes: Vec<String>,
}

/// Where a layout-driven patch writes and keeps its backup.
pub(super) struct LayoutPatchOptions
{
    pub(super) output: Option<PathBuf>,
    pub(super) backup_dir: Option<PathBuf>,
}

/// One layout-driven patch request.
pub(super) struct LayoutPatchRequest<'a>
{
    pub(super) source: &'a Path,
    pub(super) route: &'a SaveRoute,
    pub(super) original: &'a [u8],
    pub(super) edits: &'a [(String, String)],
    pub(super) options: LayoutPatchOptions,
}

struct FieldRename
{
    path: String,
    old: String,
    new: String,
}

struct AppliedLayout
{
    bytes: Vec<u8>,
    changes: Vec<LayoutEditChange>,
    renames: Vec<FieldRename>,
}

/// Apply a layout-driven save patch, returning the same report shape as the
/// GTA SA patch command.
pub(super) fn edit_layout_save(request: &LayoutPatchRequest<'_>) -> Result<LayoutEditReport, AppError>
{
    if request.edits.is_empty()
    {
        return Err(AppError::Usage("no edits were given".to_string()));
    }
    let source_sha256 = sha256_file(request.source)?;
    let applied = apply_layout_edits(request.route, request.original, request.edits)?;
    let base_destination = match &request.options.output
    {
        Some(output) => output.clone(),
        None => request.source.to_path_buf(),
    };
    let destination = renamed_destination(&base_destination, &applied.renames)?;
    let (backup, backup_sha256) = if request.options.output.is_some()
    {
        let source_now = sha256_file(request.source)?;
        if source_now != source_sha256
        {
            return Err(AppError::Tool(format!(
                "source save {} changed while the derived save was prepared",
                request.source.display()
            )));
        }
        write_bytes_atomic(&destination, &applied.bytes)?;
        verify_written_layout(request.route, &destination)?;
        (None, None)
    }
    else
    {
        let directory = request
            .options
            .backup_dir
            .clone()
            .unwrap_or_else(default_backup_directory);
        let backup = write_verified_backup(request.source, &directory, request.original, &source_sha256)?;
        let backup_sha = sha256_file(&backup)?;
        write_bytes_atomic(&destination, &applied.bytes)?;
        verify_written_layout(request.route, &destination)?;
        if destination != request.source
        {
            fs::remove_file(request.source).map_err(|err| {
                AppError::Usage(format!("remove original save {}: {err}", request.source.display()))
            })?;
        }
        (Some(backup), Some(backup_sha))
    };
    return Ok(LayoutEditReport {
        source: request.source.display().to_string(),
        source_sha256,
        output: destination.display().to_string(),
        output_sha256: sha256_file(&destination)?,
        backup: backup.map(|path| path.display().to_string()),
        backup_sha256,
        checksum_ok: true,
        changes: applied.changes,
        notes: Vec::new(),
    });
}

fn verify_written_layout(route: &SaveRoute, destination: &Path) -> Result<(), AppError>
{
    let written = fs::read(destination)
        .map_err(|err| AppError::Usage(format!("read written save {}: {err}", destination.display())))?;
    let annotated = route.interpret(&written)?;
    if let Some(checksum) = &annotated.checksum
    {
        if !checksum.verified
        {
            return Err(AppError::Tool(format!(
                "{} did not verify after writing",
                destination.display()
            )));
        }
    }
    return Ok(());
}

fn default_backup_directory() -> PathBuf
{
    let base = crate::settings::manager_config_directory()
        .unwrap_or_else(std::env::temp_dir);
    return base.join("save-editor-backups");
}

fn backup_path(source: &Path, directory: &Path) -> PathBuf
{
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("save");
    let extension = source
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("save");
    let stamp = unix_now();
    let mut candidate = directory.join(format!("{stem}-{stamp}.{extension}"));
    let mut counter = 1u32;
    while candidate.exists()
    {
        candidate = directory.join(format!("{stem}-{stamp}-{counter}.{extension}"));
        counter = counter.saturating_add(1);
    }
    return candidate;
}

fn write_verified_backup(
    source: &Path,
    directory: &Path,
    original: &[u8],
    source_sha256: &str,
) -> Result<PathBuf, AppError>
{
    fs::create_dir_all(directory)
        .map_err(|err| AppError::Usage(format!("create backup directory {}: {err}", directory.display())))?;
    let backup = backup_path(source, directory);
    write_bytes_atomic(&backup, original)?;
    let backup_sha = sha256_file(&backup)?;
    if backup_sha != source_sha256
    {
        return Err(AppError::Tool(format!(
            "the backup {} does not match the original save hash",
            backup.display()
        )));
    }
    return Ok(backup);
}

fn renamed_destination(destination: &Path, renames: &[FieldRename]) -> Result<PathBuf, AppError>
{
    if renames.is_empty()
    {
        return Ok(destination.to_path_buf());
    }
    let file_name = destination
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let mut updated_name = file_name;
    for rename in renames
    {
        if rename.old == rename.new || rename.old.is_empty()
        {
            continue;
        }
        if !updated_name.contains(&rename.old)
        {
            return Err(AppError::Usage(format!(
                "file name `{updated_name}` does not repeat the old value `{}` of `{}`",
                rename.old, rename.path
            )));
        }
        updated_name = updated_name.replacen(&rename.old, &rename.new, 1);
    }
    return Ok(destination.with_file_name(updated_name));
}

fn check_editable(field: &AnnotatedField) -> Result<EditBounds, AppError>
{
    if field.confidence == Confidence::Inferred
    {
        return Err(AppError::Usage(format!(
            "refusing to edit inferred field `{}`",
            field.path
        )));
    }
    let Some(edit) = field.edit.clone() else
    {
        return Err(AppError::Usage(format!(
            "field `{}` is read-only",
            field.path
        )));
    };
    return Ok(edit);
}

fn apply_layout_edits(
    route: &SaveRoute,
    original: &[u8],
    edits: &[(String, String)],
) -> Result<AppliedLayout, AppError>
{
    let annotated = route.interpret(original)?;
    let mut bytes = original.to_vec();
    let mut previous = Vec::new();
    for (path, input) in edits
    {
        let Some(field) = annotated.fields.iter().find(|field| field.path == *path) else
        {
            return Err(AppError::Usage(format!("unknown save field `{path}`")));
        };
        let edit = check_editable(field)?;
        let encoded = encode_field_value(field, &edit, annotated.endian, input)?;
        let end = field.offset.checked_add(encoded.len()).ok_or_else(|| {
            AppError::Usage(format!("field `{path}` byte range overflows"))
        })?;
        let Some(slot) = bytes.get_mut(field.offset..end) else
        {
            return Err(AppError::Usage(format!("field `{path}` lies outside the save")));
        };
        slot.copy_from_slice(&encoded);
        previous.push((path.clone(), display_value(&field.value)));
    }
    if annotated.checksum.is_some()
    {
        let _ = route.write_checksum(&mut bytes)?;
    }
    let final_layout = route.interpret(&bytes)?;
    if let Some(checksum) = &final_layout.checksum
    {
        if !checksum.verified
        {
            return Err(AppError::Tool(
                "the edited save failed its checksum verification".to_string(),
            ));
        }
    }
    let mut changes = Vec::new();
    let mut renames = Vec::new();
    for (path, old) in previous
    {
        let Some(field) = final_layout.fields.iter().find(|field| field.path == path) else
        {
            return Err(AppError::Tool(format!(
                "edited field `{path}` did not survive the round trip"
            )));
        };
        let new = display_value(&field.value);
        if field.in_file_name && old != new
        {
            renames.push(FieldRename {
                path: path.clone(),
                old: old.clone(),
                new: new.clone(),
            });
        }
        changes.push(LayoutEditChange {
            address: path,
            old,
            new,
        });
    }
    return Ok(AppliedLayout {
        bytes,
        changes,
        renames,
    });
}
