//! What a package's layout adds to a save that the game's own codec has
//! edited. The codec knows where a value lies and of what type it is; the
//! limits of a value, and the totals that count the checklist's items, stand in
//! the package.

use crate::capabilities::progress::count_changes;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::capabilities::save_layout::encode_field_value;
use crate::prelude::{AppError, BTreeMap};
use super::edit::{LayoutEditChange, any_value, moved_total, write_field};
use super::route::SaveRoute;

/// The edited save, and the totals that were moved in it.
#[derive(Debug)]
pub(crate) struct SettledEdit
{
    pub(crate) bytes: Vec<u8>,
    pub(crate) moved: Vec<LayoutEditChange>,
}

/// Refuse values outside the package's limits, and move the totals of the
/// items the edit changed. A total that was edited itself stays as it is.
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
        return Ok(SettledEdit { bytes: edited, moved: Vec::new() });
    };
    let mut bytes = route.decode_bytes(&edited)?;
    let mut moved = Vec::new();
    for (path, change) in count_changes(&progress, &before, &after)
    {
        let Some(field) = after.fields.iter().find(|field| return field.path == path && !is_changed(field)) else
        {
            continue;
        };
        let total = moved_total(field, change)?;
        write_field(&mut bytes, field, &any_value(), after.endian, &total)?;
        moved.push(LayoutEditChange { address: path, old: field.shown(), new: total });
    }
    if moved.is_empty()
    {
        return Ok(SettledEdit { bytes: edited, moved });
    }
    if after.checksum.is_some()
    {
        let _ = route.write_checksum(&mut bytes)?;
    }
    return Ok(SettledEdit { bytes: route.encode_bytes(bytes)?, moved });
}
