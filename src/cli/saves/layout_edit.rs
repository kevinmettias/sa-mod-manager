//! Safe edits for package-driven save layouts: bounded field writes, checksum
//! recomputation, verified backups and file-name updates.

use crate::capabilities::save_layout::annotated::{AnnotatedField, Confidence, EditBounds, Endian};
use crate::prelude::{AppError, Path, PathBuf, Serialize, fs, sha256_file};
use crate::workspace::save_write::{OpenedSave, damaged_save_error};
use super::layout::{SaveRoute, display_field};
use super::layout_value::encode_field_value;

/// One field changed by a layout-driven patch.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct LayoutEditChange
{
    pub(crate) address: String,
    pub(crate) old: String,
    pub(crate) new: String,
}

/// The report of a layout-driven patch, mirroring the GTA SA patch report.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct LayoutEditReport
{
    pub(crate) source: String,
    pub(crate) source_sha256: String,
    pub(crate) output: String,
    pub(crate) output_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) backup: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) backup_sha256: Option<String>,
    pub(crate) checksum_ok: bool,
    pub(crate) changes: Vec<LayoutEditChange>,
    pub(crate) notes: Vec<String>,
}

/// Where a layout-driven patch writes and keeps its backup.
pub(crate) struct LayoutPatchOptions
{
    pub(crate) output: Option<PathBuf>,
    pub(crate) backup_dir: Option<PathBuf>,
}

/// One layout-driven patch request.
pub(crate) struct LayoutPatchRequest<'a>
{
    pub(crate) source: &'a Path,
    pub(crate) route: &'a SaveRoute,
    pub(crate) original: &'a [u8],
    pub(crate) edits: &'a [(String, String)],
    pub(crate) options: LayoutPatchOptions,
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
pub(crate) fn edit_layout_save(request: &LayoutPatchRequest<'_>) -> Result<LayoutEditReport, AppError>
{
    if request.edits.is_empty()
    {
        return Err(AppError::Usage("no edits were given".to_string()));
    }
    let opened = OpenedSave { path: request.source, bytes: request.original };
    let applied = apply_layout_edits(request)?;
    let base_destination = match &request.options.output
    {
        Some(output) => output.clone(),
        None => request.source.to_path_buf(),
    };
    let destination = renamed_destination(&base_destination, &applied.renames)?;
    let backup = if request.options.output.is_some()
    {
        opened.write_derived(&destination, &applied.bytes)?;
        None
    }
    else
    {
        Some(opened.replace(&destination, &applied.bytes, request.options.backup_dir.as_deref())?)
    };
    verify_written_layout(request.route, &destination)?;
    return Ok(LayoutEditReport {
        source: request.source.display().to_string(),
        source_sha256: opened.sha256(),
        output: destination.display().to_string(),
        output_sha256: sha256_file(&destination)?,
        backup: backup.as_ref().map(|backup| backup.path.display().to_string()),
        backup_sha256: backup.map(|backup| backup.sha256),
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

/// Put a new value into the field's bytes.
fn write_field(
    bytes: &mut [u8],
    field: &AnnotatedField,
    edit: &EditBounds,
    endian: Endian,
    input: &str,
) -> Result<(), AppError>
{
    let outside = || return AppError::Usage(format!("field `{}` lies outside the save", field.path));
    let end = field.offset.checked_add(field.length).ok_or_else(outside)?;
    let slot = bytes.get_mut(field.offset..end).ok_or_else(outside)?;
    // Bits edited before in the same bytes count, so they are read as they are now.
    let encoded = encode_field_value(field, edit, endian, input, slot)?;
    if encoded.len() != slot.len()
    {
        return Err(outside());
    }
    slot.copy_from_slice(&encoded);
    return Ok(());
}

fn apply_layout_edits(request: &LayoutPatchRequest<'_>) -> Result<AppliedLayout, AppError>
{
    let LayoutPatchRequest { route, original, edits, .. } = *request;
    let annotated = route.interpret(original)?;
    if annotated.checksum.as_ref().is_some_and(|checksum| !checksum.verified)
    {
        return Err(damaged_save_error(request.source));
    }
    // Fields lie at offsets in the decoded bytes.
    let mut bytes = route.decode_bytes(original)?;
    let mut previous = Vec::new();
    for (path, input) in edits
    {
        let Some(field) = annotated.fields.iter().find(|field| field.path == *path) else
        {
            return Err(AppError::Usage(format!("unknown save field `{path}`")));
        };
        let edit = check_editable(field)?;
        write_field(&mut bytes, field, &edit, annotated.endian, input)?;
        previous.push((path.clone(), display_field(field)));
    }
    for (path, change) in route.count_changes(&annotated, &bytes)?
    {
        // A total that the caller set too stays as they set it.
        if edits.iter().any(|(edited, _)| return *edited == path)
        {
            continue;
        }
        let Some(field) = annotated.fields.iter().find(|field| return field.path == path) else
        {
            continue;
        };
        let total = field.value.as_i64().and_then(|total| return total.checked_add(change)).ok_or_else(|| {
            return AppError::Usage(format!("the save's total `{path}` cannot follow the edit"));
        })?;
        let any = EditBounds { min: None, max: None };
        write_field(&mut bytes, field, &any, annotated.endian, &total.to_string())?;
        previous.push((path, display_field(field)));
    }
    if annotated.checksum.is_some()
    {
        let _ = route.write_checksum(&mut bytes)?;
    }
    let bytes = route.encode_bytes(bytes)?;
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
        let new = display_field(field);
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
