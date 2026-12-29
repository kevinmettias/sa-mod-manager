//! What the Save Editor's rows are called: the checklist items a field holds,
//! and what the package's layout says about the fields of a built-in reader.

use super::super::super::window::{ManagerWindow, SaveEditorLoaded, SaveEditorRow, SaveEditorTab, SavePlace};
use super::named_values::held;
use super::{AppError, BTreeMap, package_details, resolve};
use crate::capabilities::progress::{FieldItem, ItemFields, items_label, record_of};
use crate::capabilities::save_layout::Transfer;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::capabilities::save_sheet::sheet_of_package;
use crate::workspace::save_editing::route::SaveRoute;
use std::path::Path;

/// A checklist item to find in the editor.
pub(in crate::views) struct WantedItem<'a>
{
    pub(in crate::views) category: &'a str,
    pub(in crate::views) id: &'a str,
}

impl SaveEditorRow
{
    /// The row, called by the checklist items its field holds.
    pub(super) fn holding(mut self, items: &[FieldItem]) -> SaveEditorRow
    {
        if let Some(label) = items_label(items)
        {
            self.note = if self.note.is_empty() { label } else { format!("{label}. {}", self.note) };
        }
        self.items = items.to_vec();
        return self;
    }
}

/// Describe the rows a built-in reader made with what the package's layout says
/// about the same bytes. The reader's own addresses and types stay.
pub(super) fn describe_rows(loaded: &mut SaveEditorLoaded, route: &SaveRoute, bytes: &[u8]) -> Result<(), AppError>
{
    let Some(save) = loaded.save.as_ref() else
    {
        return Ok(());
    };
    let annotated = route.interpret(bytes)?;
    let item_fields = route.item_fields(&annotated)?;
    let mut by_offset: BTreeMap<usize, Vec<(&AnnotatedField, Transfer)>> = BTreeMap::new();
    for (field, transfer) in annotated.fields.iter().zip(route.transfers(&annotated)?)
    {
        by_offset.entry(field.offset).or_default().push((field, transfer));
    }
    for row in &mut loaded.rows
    {
        let fields = resolve(save, &row.address).ok().and_then(|field| return by_offset.get(&field.offset));
        let Some(((first, transfer), _)) = fields.and_then(|fields| return fields.split_first()) else
        {
            continue;
        };
        let mut items: Vec<FieldItem> = Vec::new();
        for item in fields.into_iter().flatten().flat_map(|(field, _)| return item_fields.at(&field.path))
        {
            if !items.contains(item)
            {
                items.push(item.clone());
            }
        }
        let is_that_value = |field: &AnnotatedField| return field.bits.is_none() && Some(field.raw_bytes.len()) == row.kind.size();
        let limited = fields.into_iter().flatten().find(|(field, _)| return field.edit.is_some() && is_that_value(field));
        let is_closed = fields.into_iter().flatten().any(|(field, _)| return field.closed_by.is_some() && is_that_value(field));
        let described = SaveEditorRow {
            limited: limited.map(|(field, _)| return Box::new((*field).clone())),
            note: first.description.trim().to_string(),
            details: package_details(first, row.editable && !is_closed),
            transfer: transfer.clone(),
            editable: row.editable && !is_closed,
            is_closed,
            ..row.clone()
        };
        *row = described.holding(&items);
    }
    loaded.checklist = item_fields.into_checklist();
    return Ok(());
}

/// Take the names the package gives the fields a player looks for. A field that
/// nothing else is said of has its name for a note.
pub(super) fn name_fields(loaded: &mut SaveEditorLoaded)
{
    let sheet = match sheet_of_package(&loaded.package_id)
    {
        Ok(sheet) => sheet
            .unwrap_or_default()
            .of_save(|address| return loaded.row(address).filter(|row| return !row.is_closed).map(|row| return row.value.clone())),
        Err(error) =>
        {
            loaded.notes.push(format!("the values have no names: {error}"));
            return;
        }
    };
    for (address, name) in sheet.field_names()
    {
        let row = loaded.positions.get(address).and_then(|index| return loaded.rows.get_mut(*index));
        if let Some(row) = row.filter(|row| return row.note.is_empty())
        {
            row.note = name;
        }
    }
    loaded.sheet = sheet;
}

/// The items of an interpreted save's fields. A checklist that cannot be read
/// leaves the fields without names, and says so in `notes`.
pub(super) fn item_fields_or_note(
    route: &SaveRoute,
    annotated: &crate::capabilities::AnnotatedLayout,
    notes: &mut Vec<String>,
) -> ItemFields
{
    return route.item_fields(annotated).unwrap_or_else(|err| {
        notes.push(format!("the fields have no names from the checklist: {err}"));
        return ItemFields::default();
    });
}

impl ManagerWindow
{
    /// Open the Save Editor on the record that holds one checklist item.
    pub(in crate::views) fn open_save_editor_at(&mut self, place: &SavePlace, shown: &Path, wanted: &WantedItem<'_>)
    {
        self.open_save_editor_for(place, shown);
        if self.is_shown_in_editor(place)
        {
            self.show_item_in_editor(wanted.category, wanted.id);
        }
    }

    /// Open the Save Editor on one of the values that have a name.
    pub(in crate::views) fn open_save_editor_on(&mut self, place: &SavePlace, shown: &Path, address: &str)
    {
        self.open_save_editor_for(place, shown);
        let Some(loaded) = self.save_editor.loaded.as_ref().filter(|_| return self.is_shown_in_editor(place)) else
        {
            return;
        };
        let named = loaded.sheet.value_at(address).map(|value| return value.title(|address| return held(loaded, address)).to_string());
        self.save_editor.named_search = named.unwrap_or_default();
        self.save_editor.tab = SaveEditorTab::Named;
    }

    /// List only the record that holds one checklist item of the opened save.
    pub(crate) fn show_item_in_editor(&mut self, category: &str, id: &str)
    {
        // A save that waits for the user's word about staged edits is not the one shown.
        let Some(loaded) = self.save_editor.loaded.as_ref().filter(|_| return self.save_editor.waiting.is_none()) else
        {
            return;
        };
        let found = loaded.rows.iter().find(|row| {
            return row.items.iter().any(|item| return item.category_id == category && item.id == id);
        });
        let Some(row) = found else
        {
            self.save_editor.error = Some(format!(
                "this save has no field for `{id}`; a file beside it, or nothing at all, may record it"
            ));
            return;
        };
        self.save_editor.search = record_of(&row.address).unwrap_or(&row.address).to_string();
        self.save_editor.block_filter = None;
        self.save_editor.only_editable = false;
        self.save_editor.only_changed = false;
        self.save_editor.tab = SaveEditorTab::Fields;
    }
}
