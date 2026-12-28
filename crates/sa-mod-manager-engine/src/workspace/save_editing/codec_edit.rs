//! What a package's layout adds to a save that the game's own codec has
//! edited. The codec knows where a value lies and of what type it is; the
//! limits of a value, and the totals that count the checklist's items, stand in
//! the package.

use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::capabilities::save_layout::encode_field_value;
use crate::prelude::{AppError, BTreeMap};
use super::edit::{LayoutEditChange, closed_field};
use super::route::SaveRoute;
use super::settling::{TakenAlong, take_along};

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
/// What was edited itself stays as it is, but for a total that the items do not
/// add up to.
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
        if let Some(by) = &field.closed_by
        {
            return Err(closed_field(&field.path, by));
        }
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
    let TakenAlong { written: moved, notes } = take_along(route, &progress, &before, &mut bytes, true)?;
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
