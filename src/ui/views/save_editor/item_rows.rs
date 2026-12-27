//! What the Save Editor's rows are called: the checklist items a field holds,
//! and what the package's layout says about the fields of a built-in reader.

use super::super::super::san_andreas_mod_ui::{SanAndreasModUi, SaveEditorLoaded, SaveEditorRow, SaveEditorTab, SavePlace};
use super::{AppError, BTreeMap, package_details, resolve};
use crate::capabilities::progress::{FieldItem, ItemFields, items_label, record_of};
use crate::capabilities::save_layout::Transfer;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::cli::saves::layout::SaveRoute;
use std::path::Path;

/// A checklist item to find in the editor.
pub(in crate::ui::views) struct WantedItem<'a>
{
    pub(in crate::ui::views) category: &'a str,
    pub(in crate::ui::views) id: &'a str,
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
        let described = SaveEditorRow {
            note: first.description.trim().to_string(),
            details: package_details(first),
            transfer: transfer.clone(),
            ..row.clone()
        };
        *row = described.holding(&items);
    }
    return Ok(());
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

impl SanAndreasModUi
{
    /// Open the Save Editor on the record that holds one checklist item.
    pub(in crate::ui::views) fn open_save_editor_at(&mut self, place: &SavePlace, shown: &Path, wanted: &WantedItem<'_>)
    {
        self.open_save_editor_for(place, shown);
        self.show_item_in_editor(wanted.category, wanted.id);
    }

    /// List only the record that holds one checklist item of the opened save.
    pub(in crate::ui) fn show_item_in_editor(&mut self, category: &str, id: &str)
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
