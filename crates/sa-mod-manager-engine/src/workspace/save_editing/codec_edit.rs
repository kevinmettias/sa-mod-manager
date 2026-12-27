//! What a package's layout adds to a save that the game's own codec has
//! edited. The codec knows where a value lies and of what type it is; the
//! limits of a value, and the totals that count the checklist's items, stand in
//! the package.

use crate::capabilities::progress::count_changes;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::capabilities::save_layout::encode_field_value;
use crate::prelude::{AppError, BTreeMap};
use super::edit::{LayoutEditChange, any_value, moved_total, only_the_field_itself, write_field};
use super::route::SaveRoute;

/// The edited save, and what was written in it beside the edit.
#[derive(Debug)]
pub(crate) struct SettledEdit
{
    pub(crate) bytes: Vec<u8>,
    pub(crate) moved: Vec<LayoutEditChange>,
    /// What the user should know of it.
    pub(crate) notes: Vec<String>,
}

impl SettledEdit
{
    /// An edit that nothing is known of beyond the codec's own rules.
    pub(crate) fn as_edited(bytes: Vec<u8>) -> Self
    {
        return Self { bytes, moved: Vec::new(), notes: Vec::new() };
    }
}

/// Refuse values outside the package's limits, and write what belongs to the
/// items the edit changed: their other fields, and the totals that count them.
/// What was edited itself stays as it is.
pub(crate) fn settle_codec_edit(route: &SaveRoute, original: &[u8], edited: Vec<u8>) -> Result<SettledEdit, AppError>
{
    let before = route.interpret(original)?;
    let after = route.interpret(&edited)?;
    let old: BTreeMap<&str, &AnnotatedField> = before.fields.iter().map(|field| return (field.path.as_str(), field)).collect();
    let is_changed = |field: &AnnotatedField| {
        return old.get(field.path.as_str()).is_none_or(|old| return old.raw_bytes != field.raw_bytes);
    };
    for field in after.fields.iter().filter(|field| return is_changed(field))
    {
        if let Some(limits) = &field.edit
        {
            encode_field_value(field, limits, after.endian, &field.shown(), &field.raw_bytes)?;
        }
    }
    let Some(progress) = route.progress_of(&after)? else
    {
        return Ok(SettledEdit::as_edited(edited));
    };
    let mut bytes = route.decode_bytes(&edited)?;
    let mut notes = Vec::new();
    let mut to_write: Vec<(String, String)> = match progress.linked_writes(&before, &after)
    {
        Ok(writes) => writes.into_iter().map(|write| return (write.path, write.value)).collect(),
        Err(reason) =>
        {
            notes.push(only_the_field_itself(&reason));
            Vec::new()
        }
    };
    let field_at = |path: &str| return after.fields.iter().find(|field| return field.path == path);
    for (path, change) in count_changes(&progress, &before, &after)
    {
        if let Some(field) = field_at(&path)
            && !is_changed(field)
            && !to_write.iter().any(|(written, _)| return *written == path)
        {
            to_write.push((path, moved_total(field, change)?));
        }
    }
    let mut moved = Vec::new();
    for (path, value) in to_write
    {
        if let Some(field) = field_at(&path)
            && field.shown() != value
        {
            write_field(&mut bytes, field, &any_value(), after.endian, &value)?;
            moved.push(LayoutEditChange { address: path, old: field.shown(), new: value });
        }
    }
    if moved.is_empty()
    {
        return Ok(SettledEdit { notes, ..SettledEdit::as_edited(edited) });
    }
    if after.checksum.is_some()
    {
        let _ = route.write_checksum(&mut bytes)?;
    }
    return Ok(SettledEdit { bytes: route.encode_bytes(bytes)?, moved, notes });
}
