//! Safe edits for package-driven save layouts: bounded field writes, checksum
//! recomputation, verified backups and file-name updates.

use crate::capabilities::save_layout::annotated::{AnnotatedField, Confidence, EditBounds, Endian};
use crate::capabilities::progress::{ItemMark, MarkOutcome, check_marks, count_changes, plan_marks};
use crate::prelude::{AppError, BTreeMap, Path, PathBuf, Serialize};
use crate::workspace::SetSave;
use crate::workspace::save_write::{OpenedSave, WrittenSave, damaged_save_error, edit_reason};
use super::layout::{SaveRoute, display_field};
use crate::capabilities::save_layout::encode_field_value;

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
    /// The save as its save set has it now, when it came from one.
    #[serde(skip)]
    pub(crate) in_set: Option<SetSave>,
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
    pub(crate) opened: OpenedSave<'a>,
    pub(crate) route: &'a SaveRoute,
    /// Fields to set, by address.
    pub(crate) edits: &'a [(String, String)],
    /// Checklist items to mark done or not done.
    pub(crate) marks: &'a [ItemMark],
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
    notes: Vec<String>,
    /// What was done, in words, for the history of a save set.
    reason: String,
}

/// Apply a layout-driven save patch, returning the same report shape as the
/// GTA SA patch command.
pub(crate) fn edit_layout_save(request: &LayoutPatchRequest<'_>) -> Result<LayoutEditReport, AppError>
{
    if request.edits.is_empty() && request.marks.is_empty()
    {
        return Err(AppError::Usage("no edits were given".to_string()));
    }
    let opened = request.opened;
    let applied = apply_layout_edits(request)?;
    let base_destination = match &request.options.output
    {
        Some(output) => output.clone(),
        None => opened.path.to_path_buf(),
    };
    let destination = renamed_destination(&base_destination, &applied.renames)?;
    let written = if request.options.output.is_some()
    {
        opened.write_derived(&destination, &applied.bytes)?
    }
    else
    {
        opened.replace(&destination, &applied.bytes, request.options.backup_dir.as_deref(), &applied.reason)?
    };
    verify_written_layout(request.route, &written)?;
    return Ok(LayoutEditReport {
        source: opened.place(),
        source_sha256: opened.sha256(),
        output_sha256: written.sha256(),
        output: written.place,
        backup: written.backup.as_ref().map(|backup| return backup.place.clone()),
        backup_sha256: written.backup.map(|backup| return backup.sha256),
        checksum_ok: true,
        changes: applied.changes,
        notes: applied.notes,
        in_set: written.in_set,
    });
}

/// Whether the edit can be made; nothing is written.
pub(super) fn check_layout_edit(request: &LayoutPatchRequest<'_>) -> Result<(), AppError>
{
    apply_layout_edits(request)?;
    return Ok(());
}

fn verify_written_layout(route: &SaveRoute, written: &WrittenSave) -> Result<(), AppError>
{
    let annotated = route.interpret(&written.bytes)?;
    if let Some(checksum) = &annotated.checksum
    {
        if !checksum.verified
        {
            return Err(AppError::Tool(format!(
                "{} did not verify after writing",
                written.place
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
    if matches!(field.confidence, Confidence::Inferred | Confidence::Unknown) && field.edit.is_some()
    {
        return Err(AppError::Usage(format!(
            "refusing to edit `{}`: what it means is not established",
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
    let LayoutPatchRequest { route, opened, edits, marks, .. } = *request;
    let original = opened.bytes;
    let annotated = route.interpret(original)?;
    if annotated.checksum.as_ref().is_some_and(|checksum| !checksum.verified)
    {
        return Err(damaged_save_error(opened.path));
    }
    let mut by_path: BTreeMap<&str, &AnnotatedField> = BTreeMap::new();
    for field in &annotated.fields
    {
        by_path.entry(field.path.as_str()).or_insert(field);
    }
    let any = EditBounds { min: None, max: None };
    // Fields lie at offsets in the decoded bytes.
    let mut bytes = route.decode_bytes(original)?;
    let mut previous = Vec::new();
    for (path, input) in edits
    {
        let field = by_path
            .get(path.as_str())
            .ok_or_else(|| return AppError::Usage(format!("unknown save field `{path}`")))?;
        let edit = check_editable(field)?;
        write_field(&mut bytes, field, &edit, annotated.endian, input)?;
        previous.push((path.clone(), display_field(field)));
    }
    let progress = route.progress_of(&annotated)?;
    if !marks.is_empty()
    {
        let progress = progress.as_ref().ok_or_else(|| {
            return AppError::Usage(format!("package `{}` has no checklist", route.package.id));
        })?;
        for write in plan_marks(progress, &annotated, marks)?
        {
            let field = by_path
                .get(write.path.as_str())
                .ok_or_else(|| return AppError::Usage(format!("unknown save field `{}`", write.path)))?;
            let edit = if write.is_declared { any.clone() } else { check_editable(field)? };
            write_field(&mut bytes, field, &edit, annotated.endian, &write.value)?;
            previous.push((write.path, display_field(field)));
        }
        if previous.is_empty()
        {
            return Err(AppError::Usage("the save already says so; nothing was written".to_string()));
        }
    }
    if let Some(progress) = &progress
    {
        let edited = route.interpret_decoded(&bytes)?;
        for (path, change) in count_changes(progress, &annotated, &edited)
        {
            // A total that was written already stays as it is.
            if previous.iter().any(|(written, _)| return *written == path)
            {
                continue;
            }
            let Some(field) = by_path.get(path.as_str()) else
            {
                continue;
            };
            let total = moved_total(field, change)?;
            write_field(&mut bytes, field, &any, annotated.endian, &total)?;
            previous.push((path, display_field(field)));
        }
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
    let outcome = match &progress
    {
        Some(progress) if !marks.is_empty() => check_marks(progress, &annotated, &final_layout, marks)?,
        _ => MarkOutcome::default(),
    };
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
    let mut notes = followed_notes(&outcome);
    if marks.iter().any(|mark| return mark.done)
    {
        notes.extend(progress.and_then(|progress| return progress.mark_note));
    }
    return Ok(AppliedLayout {
        bytes,
        changes,
        renames,
        notes,
        reason: match marks
        {
            [] => edit_reason(edits.iter().map(|(address, _)| return address.as_str())),
            marks => marks_reason(marks),
        },
    });
}

/// A total with `change` added, in the form its field takes.
fn moved_total(field: &AnnotatedField, change: i64) -> Result<String, AppError>
{
    let unfit = || return AppError::Usage(format!("the save's total `{}` cannot follow the edit", field.path));
    if let Some(total) = field.value.as_i64()
    {
        return Ok(total.checked_add(change).ok_or_else(unfit)?.to_string());
    }
    let total = field.value.as_f64().ok_or_else(unfit)?;
    let change = change.to_string().parse::<f64>().map_err(|_| return unfit())?;
    return Ok((total + change).to_string());
}

/// How many items a note or a reason names.
const NAMED_ITEMS: usize = 4;

/// The items that changed along with the marked ones.
fn followed_notes(outcome: &MarkOutcome) -> Vec<String>
{
    let mut notes = Vec::new();
    for (is_done, words) in [(true, "done"), (false, "not done")]
    {
        let names: Vec<&str> = outcome
            .followed
            .iter()
            .filter(|(_, done)| return *done == is_done)
            .map(|(name, _)| return name.as_str())
            .collect();
        if !names.is_empty()
        {
            notes.push(format!("also {words} now: {}", shortened(&names)));
        }
    }
    return notes;
}

fn marks_reason(marks: &[ItemMark]) -> String
{
    let mut parts = Vec::new();
    for (is_done, words) in [(true, "marked done"), (false, "marked not done")]
    {
        let ids: Vec<String> = marks
            .iter()
            .filter(|mark| return mark.done == is_done)
            .map(|mark| return format!("{}:{}", mark.category, mark.item))
            .collect();
        if !ids.is_empty()
        {
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            parts.push(format!("{words}: {}", shortened(&ids)));
        }
    }
    return parts.join("; ");
}

pub(super) fn shortened(names: &[&str]) -> String
{
    let named = names.iter().take(NAMED_ITEMS).copied().collect::<Vec<_>>().join(", ");
    return match names.len().saturating_sub(NAMED_ITEMS)
    {
        0 => named,
        more => format!("{named} and {more} more"),
    };
}
