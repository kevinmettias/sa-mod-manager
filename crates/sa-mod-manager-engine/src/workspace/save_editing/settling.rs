//! What an edit of a save takes along by the package's checklist: the other
//! fields of the items it changed, and the totals that count them.

use crate::capabilities::progress::{ProgressLayout, settled_totals};
use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout};
use crate::prelude::AppError;
use super::edit::{LayoutEditChange, any_value, write_field};
use super::route::SaveRoute;

/// What was written beside an edit, and what the user should know of it.
#[derive(Debug, Default)]
pub(super) struct TakenAlong
{
    pub(super) written: Vec<LayoutEditChange>,
    pub(super) notes: Vec<String>,
}

impl TakenAlong
{
    fn write(&mut self, after: &AnnotatedLayout, bytes: &mut [u8], path: String, value: String) -> Result<(), AppError>
    {
        let Some(field) = field_at(after, &path).filter(|field| return field.shown() != value) else
        {
            return Ok(());
        };
        write_field(bytes, field, &any_value(), after.endian, &value)?;
        self.written.push(LayoutEditChange { address: path, old: field.shown(), new: value });
        return Ok(());
    }
}

/// Write what belongs to the items that changed since `before` into `bytes`, the
/// decoded save after the edit. Marked items bring their other fields themselves,
/// so only an edit of fields `has_edits`. The totals come last: they follow the
/// items as they are then.
pub(super) fn take_along(
    route: &SaveRoute,
    progress: &ProgressLayout,
    before: &AnnotatedLayout,
    bytes: &mut [u8],
    has_edits: bool,
) -> Result<TakenAlong, AppError>
{
    let mut along = TakenAlong::default();
    let mut after = route.interpret_decoded(bytes)?;
    if has_edits
    {
        let linked = progress.linked_writes(before, &after);
        along.notes.extend(linked.left.iter().map(|(item, reason)| {
            return format!("{item}: only the field itself was changed, and not what belongs to it: {reason}");
        }));
        along.notes.extend(linked.at_odds.iter().map(|(item, reason)| return format!("{item}: {reason}")));
        for write in linked.writes
        {
            along.write(&after, bytes, write.path, write.value)?;
        }
        if !along.written.is_empty()
        {
            after = route.interpret_decoded(bytes)?;
        }
    }
    for total in settled_totals(progress, before, &after)
    {
        along.notes.extend(total.note);
        if let Some(value) = total.value
        {
            along.write(&after, bytes, total.path, value)?;
        }
    }
    return Ok(along);
}

fn field_at<'a>(annotated: &'a AnnotatedLayout, path: &str) -> Option<&'a AnnotatedField>
{
    return annotated.fields.iter().find(|field| return field.path == path);
}

#[cfg(test)]
mod tests;
