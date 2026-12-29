//! Safe edits for package-driven save layouts: bounded field writes, checksum
//! recomputation, verified backups and file-name updates.

use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout, Confidence, EditBounds, Endian};
use crate::capabilities::progress::{ChangeFinding, ItemMark, MarkOutcome, ProgressLayout, check_marks, plan_marks};
use crate::prelude::{AppError, BTreeMap, Path, PathBuf, Serialize};
use crate::workspace::SetSave;
use crate::workspace::save_write::{OpenedSave, damaged_save_error, edit_reason};
use crate::capabilities::save_layout::encode_field_value;
use super::change_plan::{ChangePlan, ChangeRequest, Consent};
use super::display::{display_field, sheet_of_save};
use super::route::SaveRoute;
use super::settling::take_along;

/// One field changed by a layout-driven patch.
#[derive(Clone, Debug, Serialize)]
pub struct LayoutEditChange
{
    pub address: String,
    pub old: String,
    pub new: String,
}

impl LayoutEditChange
{
    /// Whether the save says something else than before. An edit may ask for the
    /// value that is there already.
    pub(crate) fn is_another_value(&self) -> bool
    {
        return self.old != self.new;
    }
}

/// The report of a layout-driven patch, mirroring the GTA SA patch report.
#[derive(Clone, Debug, Serialize)]
pub struct LayoutEditReport
{
    pub source: String,
    pub source_sha256: String,
    pub output: String,
    pub output_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_sha256: Option<String>,
    pub checksum_ok: bool,
    pub changes: Vec<LayoutEditChange>,
    /// What stood against the change, and was agreed to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<ChangeFinding>,
    pub notes: Vec<String>,
    /// The save as its save set has it now, when it came from one.
    #[serde(skip)]
    pub in_set: Option<SetSave>,
}

/// Where a change of a save is written, and what was agreed to.
#[derive(Clone, Debug, Default)]
pub struct LayoutPatchOptions
{
    /// A new file for the edited save, which stays as it is then.
    pub output: Option<PathBuf>,
    pub backup_dir: Option<PathBuf>,
    /// The folder of the game, which must not run while its save is replaced.
    pub game: Option<PathBuf>,
    pub consent: Consent,
}

/// One layout-driven patch request.
pub struct LayoutPatchRequest<'a>
{
    pub opened: OpenedSave<'a>,
    pub route: &'a SaveRoute,
    /// Fields to set, by address.
    pub edits: &'a [(String, String)],
    /// Checklist items to mark done or not done.
    pub marks: &'a [ItemMark],
    pub options: LayoutPatchOptions,
}

#[derive(Debug)]
pub(crate) struct FieldRename
{
    path: String,
    old: String,
    new: String,
}

/// An edited save that is not written yet.
#[derive(Debug)]
pub(crate) struct AppliedLayout
{
    pub(crate) bytes: Vec<u8>,
    pub(crate) changes: Vec<LayoutEditChange>,
    pub(crate) renames: Vec<FieldRename>,
    pub(crate) notes: Vec<String>,
    /// The items that changed along with the marked ones, in words. A preview lists
    /// them one by one.
    pub(crate) followed: Vec<String>,
    /// What was done, in words, for the history of a save set.
    pub(crate) reason: String,
}

/// Apply a layout-driven save patch, returning the same report shape as the
/// GTA SA patch command.
pub fn edit_layout_save(request: &LayoutPatchRequest<'_>) -> Result<LayoutEditReport, AppError>
{
    let change = request.change();
    return ChangePlan::of(&change)?.write(&change, &request.options);
}

impl LayoutPatchRequest<'_>
{
    /// The same change as every way of changing a save asks for it.
    pub fn change(&self) -> ChangeRequest<'_>
    {
        return ChangeRequest { opened: self.opened, route: Some(self.route), codec: None, edits: self.edits, marks: self.marks };
    }
}

pub(super) fn renamed_destination(destination: &Path, renames: &[FieldRename]) -> Result<PathBuf, AppError>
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

/// The package opens the field for edits, but not in a save like this one.
pub(super) fn closed_field(path: &str, by: &str) -> AppError
{
    return AppError::Usage(format!("field `{path}` cannot be changed in this save, because of what `{by}` holds"));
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
        return Err(match &field.closed_by
        {
            Some(by) => closed_field(&field.path, by),
            None => AppError::Usage(format!("field `{}` is read-only", field.path)),
        });
    };
    return Ok(edit);
}

/// The limits of a value the package itself writes: those of its type.
pub(super) fn any_value() -> EditBounds
{
    return EditBounds { min: None, max: None, one_of: Vec::new() };
}

/// Put a new value into the field's bytes.
pub(super) fn write_field(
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

/// A save that changes are tried on. It is read once, and each set of changes
/// starts from it.
pub(super) struct SaveToChange<'r>
{
    route: &'r SaveRoute,
    annotated: AnnotatedLayout,
    /// The decoded bytes, in which the fields lie at their offsets.
    decoded: Vec<u8>,
    progress: Option<ProgressLayout>,
}

/// The decoded bytes with the changes made. No file is put around them yet, which
/// is what takes long where the game packs or encrypts its saves.
pub(super) struct ChangedBytes
{
    bytes: Vec<u8>,
    /// The fields that were written, with the value each had before.
    previous: Vec<(String, String)>,
    notes: Vec<String>,
}

type FieldsByPath<'s> = BTreeMap<&'s str, &'s AnnotatedField>;

impl<'r> SaveToChange<'r>
{
    pub(super) fn read(route: &'r SaveRoute, opened: &OpenedSave<'_>) -> Result<Self, AppError>
    {
        let annotated = route.interpret(opened.bytes)?;
        if annotated.doubt().is_some()
        {
            return Err(damaged_save_error(opened.path));
        }
        let decoded = route.decode_bytes(opened.bytes)?;
        let progress = route.progress_of(&annotated)?;
        return Ok(Self { route, annotated, decoded, progress });
    }

    fn fields_by_path(&self) -> FieldsByPath<'_>
    {
        let mut by_path = FieldsByPath::new();
        for field in &self.annotated.fields
        {
            by_path.entry(field.path.as_str()).or_insert(field);
        }
        return by_path;
    }

    /// Write one edit into `bytes` and return the value the save has now.
    fn set(&self, bytes: &mut [u8], by_path: &FieldsByPath<'_>, (path, input): &(String, String)) -> Result<String, AppError>
    {
        let field = by_path
            .get(path.as_str())
            .ok_or_else(|| return AppError::Usage(format!("unknown save field `{path}`")))?;
        let edit = check_editable(field)?;
        write_field(bytes, field, &edit, self.annotated.endian, input)?;
        return Ok(display_field(field));
    }

    /// Why each of the edits cannot be made, where the reason is the edit itself.
    pub(super) fn faults_of(&self, edits: &[(String, String)]) -> Vec<Option<AppError>>
    {
        let by_path = self.fields_by_path();
        let mut bytes = self.decoded.clone();
        return edits.iter().map(|edit| return self.set(&mut bytes, &by_path, edit).err()).collect();
    }

    /// Edit the fields and mark the items in the decoded bytes.
    pub(super) fn change(&self, edits: &[(String, String)], marks: &[ItemMark]) -> Result<ChangedBytes, AppError>
    {
        let by_path = self.fields_by_path();
        let mut bytes = self.decoded.clone();
        let mut previous = Vec::new();
        for edit in edits
        {
            previous.push((edit.0.clone(), self.set(&mut bytes, &by_path, edit)?));
        }
        if !marks.is_empty()
        {
            let progress = self.progress.as_ref().ok_or_else(|| {
                return AppError::Usage(format!("package `{}` has no checklist", self.route.package.id));
            })?;
            for write in plan_marks(progress, &self.annotated, marks)?
            {
                let field = by_path
                    .get(write.path.as_str())
                    .ok_or_else(|| return AppError::Usage(format!("unknown save field `{}`", write.path)))?;
                let edit = if write.is_declared { any_value() } else { check_editable(field)? };
                write_field(&mut bytes, field, &edit, self.annotated.endian, &write.value)?;
                previous.push((write.path, display_field(field)));
            }
            if previous.is_empty()
            {
                return Err(AppError::Usage("the save already says so; nothing was written".to_string()));
            }
        }
        let mut notes = Vec::new();
        if let Some(progress) = &self.progress
        {
            let along = take_along(self.route, progress, &self.annotated, &mut bytes, !edits.is_empty())?;
            notes.extend(along.notes);
            for change in along.written
            {
                if let Some(field) = by_path.get(change.address.as_str())
                    && !previous.iter().any(|(written, _)| return *written == change.address)
                {
                    previous.push((change.address, display_field(field)));
                }
            }
        }
        return Ok(ChangedBytes { bytes, previous, notes });
    }

    /// Edit the fields and mark the items in memory; the result reads back and has a
    /// checksum that fits it.
    pub(super) fn apply(&self, edits: &[(String, String)], marks: &[ItemMark]) -> Result<AppliedLayout, AppError>
    {
        let ChangedBytes { mut bytes, previous, mut notes } = self.change(edits, marks)?;
        if self.annotated.checksum.is_some()
        {
            let _ = self.route.write_checksum(&mut bytes)?;
        }
        let bytes = self.route.encode_bytes(bytes)?;
        let final_layout = self.route.interpret(&bytes)?;
        if let Some(checksum) = &final_layout.checksum
        {
            if !checksum.verified
            {
                return Err(AppError::Tool(
                    "the edited save failed its checksum verification".to_string(),
                ));
            }
        }
        let outcome = match &self.progress
        {
            Some(progress) if !marks.is_empty() => check_marks(progress, &self.annotated, &final_layout, marks)?,
            _ => MarkOutcome::default(),
        };
        let mut changes = Vec::new();
        let mut renames = Vec::new();
        for (path, old) in previous
        {
            let Some(field) = final_layout.fields.iter().find(|field| field.path == path) else
            {
                // As the rounds of a weapon that another one replaces.
                let is_alone = edits.len().saturating_add(marks.len()) == 1;
                return Err(AppError::Usage(if is_alone
                {
                    format!("the save has no `{path}` any more once it is changed")
                }
                else
                {
                    "another of these changes takes this value out of the save; write that one first, and this one after it if the value is still there".to_string()
                }));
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
        let reason = match marks
        {
            [] =>
            {
                let changed = changes.iter().filter(|change| return change.is_another_value()).map(|change| return change.address.as_str());
                let asked = |address: &&str| return edits.iter().any(|(edited, _)| return edited == address);
                edit_reason(&sheet_of_save(self.route, &final_layout).unwrap_or_default(), changed.filter(asked))
            }
            marks => marks_reason(marks),
        };
        if marks.iter().any(|mark| return mark.done)
        {
            notes.extend(self.progress.as_ref().and_then(|progress| return progress.mark_note.clone()));
        }
        return Ok(AppliedLayout {
            bytes,
            changes,
            renames,
            notes,
            followed: followed_notes(&outcome),
            reason,
        });
    }
}

/// As [`SaveToChange::apply`], for one set of changes.
pub(super) fn apply_layout_edits(
    route: &SaveRoute,
    opened: &OpenedSave<'_>,
    edits: &[(String, String)],
    marks: &[ItemMark],
) -> Result<AppliedLayout, AppError>
{
    return SaveToChange::read(route, opened)?.apply(edits, marks);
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

pub fn shortened(names: &[&str]) -> String
{
    let named = names.iter().take(NAMED_ITEMS).copied().collect::<Vec<_>>().join(", ");
    return match names.len().saturating_sub(NAMED_ITEMS)
    {
        0 => named,
        more => format!("{named} and {more} more"),
    };
}
