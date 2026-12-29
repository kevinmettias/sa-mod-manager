//! What the game has many of, such as its people and its vehicles: a table of those that are there now.

use eframe::egui;
use super::super::chips::choice;
use super::super::hint::Explained;
use super::super::hints::memory as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{picker, thousands, titled_card, told};
use super::super::record_table::{CellTable, ClickedCell, Head, cell_table};
use super::super::search_field::search_field;
use super::super::typed_value::typed_over;
use super::super::super::window::{KeyDraft, MemoryPanelState, ShownMemory, shown_cell};
use crate::live_memory::things::{Thing, Things};
use crate::theme;

const TABLE_HEIGHT: f32 = 360.0;
const SEARCH_WIDTH: f32 = 260.0;
/// How far away one can be to be shown, in metres.
const DISTANCES: [Option<u32>; 5] = [None, Some(5), Some(15), Some(50), Some(150)];

pub(super) fn card(ui: &mut egui::Ui, panel: &mut MemoryPanelState, shown: &ShownMemory, can_change: bool)
{
    if shown.lists.is_empty()
    {
        return;
    }
    titled_card(ui, Icon::Library, &hints::MANY_THINGS, |ui| {
        ui.horizontal_wrapped(|ui| {
            choice(ui, &mut panel.things.list, None, hints::NO_LIST.name, None).explained(&hints::NO_LIST);
            for list in shown.lists.iter()
            {
                let said = hints::ONE_LIST.named(&list.name).about(list.note.as_deref().unwrap_or_default());
                choice(ui, &mut panel.things.list, Some(list.id.clone()), &list.name, None).explained(said);
            }
        });
        let list = shown.lists.iter().find(|list| return panel.things.list.as_ref() == Some(&list.id));
        match list
        {
            Some(list) => one_list(ui, panel, list, can_change),
            None => told(ui, "Choose one, and everything of it that is there now is listed, with its condition and its place"),
        }
    });
}

fn one_list(ui: &mut egui::Ui, panel: &mut MemoryPanelState, list: &Things, can_change: bool)
{
    ui.horizontal_wrapped(|ui| {
        search_field(ui, &mut panel.things.search, SEARCH_WIDTH, &hints::SEARCH_THINGS);
        if list.near.is_some()
        {
            let words = |most: Option<u32>| return most.map_or("However far".to_string(), |most| return format!("Within {most} m"));
            let menu = picker("memory_within").selected_text(words(panel.things.within)).show_ui(ui, |ui| {
                for most in DISTANCES
                {
                    ui.selectable_value(&mut panel.things.within, most, words(most));
                }
            });
            menu.response.explained(&hints::WITHIN);
        }
    });
    let seen: Vec<Thing> = match panel.things.in_order()
    {
        Ok(seen) => seen,
        Err(why) =>
        {
            told(ui, &super::super::compact_text::as_sentence(&why));
            return;
        }
    };
    let (count, all) = (seen.len(), panel.things.count());
    ui.label(theme::muted(ui, if count == all { format!("{} there now", thousands(all)) } else { format!("{} of {} there now", thousands(count), thousands(all)) }));
    changing(ui, panel, list, &seen, can_change);
    // How far away it is stands before what the game keeps of it.
    let extra = usize::from(list.near.is_some());
    let away = list.near.iter().map(|_| return Head { title: "Away".to_string(), told: "How far it is from you, in metres".to_string() });
    let heads: Vec<Head> = away.chain(list.columns.iter().map(|column| return Head { title: column.name.clone(), told: column.note.clone().unwrap_or_else(|| return column.name.clone()) })).collect();
    let chosen = panel.things.chosen.and_then(|(slot, column)| return Some((seen.iter().position(|thing| return thing.slot == slot)?, column.saturating_add(extra))));
    let things = &panel.things;
    let cell = |row: usize, column: usize| {
        let Some(thing) = seen.get(row) else
        {
            return (String::new(), false);
        };
        return match column.checked_sub(extra)
        {
            Some(column) => (shown_cell(thing, column), things.has_changed(thing, column)),
            None => (thing.away.map_or("\u{2013}".to_string(), |away| return format!("{away:.0} m")), false),
        };
    };
    let drawn = ui.scope(|ui| {
        return cell_table(ui, &CellTable {
            id: "memory_things",
            heads: &heads,
            rows: count,
            name_of_row: &|row| return seen.get(row).map(|thing| return thing.slot.saturating_add(1).to_string()).unwrap_or_default(),
            cell: &cell,
            chosen,
            row_hint: &hints::A_THING,
            cell_hint: &hints::A_CELL_OF_THING,
            height: Some(TABLE_HEIGHT),
        });
    });
    panel.things.is_pointed_at = ui.rect_contains_pointer(drawn.response.rect);
    match drawn.inner
    {
        // Everything else about it is asked under One place.
        Some(ClickedCell::Row(row)) => panel.place = seen.get(row).map(|thing| return format!("{:X}", thing.at)).unwrap_or_default(),
        Some(ClickedCell::Cell(row, column)) => panel.things.chosen = seen.get(row).map(|thing| return (thing.slot, column.saturating_sub(extra))),
        None => {}
    }
}

/// The value of the chosen cell, to be typed over or picked, and given to all that are shown.
fn changing(ui: &mut egui::Ui, panel: &mut MemoryPanelState, list: &Things, seen: &[Thing], can_change: bool)
{
    let chosen = panel.things.chosen.and_then(|(slot, column)| return Some((seen.iter().find(|thing| return thing.slot == slot)?, column, list.columns.get(column)?)));
    let Some((thing, index, column)) = chosen else
    {
        told(ui, "Click a value to change it");
        return;
    };
    let now = thing.cells.get(index).and_then(|cell| return cell.text.clone()).unwrap_or_default();
    let mut typed = None;
    ui.horizontal(|ui| {
        ui.label(theme::strong(ui, format!("{} of number {}", column.name, thing.slot.saturating_add(1)), theme::SMALL_SIZE));
        if list.is_only_shown(column)
        {
            ui.label(theme::muted(ui, format!("{}. The game would not go by another value here", shown_cell(thing, index))));
            return;
        }
        ui.add_enabled_ui(can_change, |ui| {
            if column.choices.is_empty()
            {
                typed = typed_over(ui, &column.id, thing.at, &now, &hints::VALUE_OF_THING);
                return;
            }
            let menu = picker("memory_thing_value").selected_text(shown_cell(thing, index)).show_ui(ui, |ui| {
                for choice in &column.choices
                {
                    if ui.selectable_label(choice.value == now, &choice.name).clicked() && choice.value != now
                    {
                        typed = Some(choice.value.clone());
                    }
                }
            });
            menu.response.explained(&hints::VALUE_OF_THING);
        });
    });
    if let Some(typed) = typed
    {
        panel.write_things(list, &typed, false);
    }
    let has_place = list.near.is_some() && thing.away.is_some();
    let is_only_shown = list.is_only_shown(column);
    ui.add_enabled_ui(can_change, |ui| {
        ui.horizontal_wrapped(|ui| {
            let why_not = if can_change { "" } else { "The game may only be looked at now." };
            let words = format!("The same for all {}", thousands(seen.len()));
            if !is_only_shown && labeled_button(ui, Icon::Copy, &words, Weight::Plain).explained(hints::ALL_THINGS.named(&words).refused(why_not)).clicked()
            {
                panel.write_things(list, &now, true);
            }
            if !is_only_shown && labeled_button(ui, Icon::Keyboard, hints::KEY_FOR_ALL.name, Weight::Plain).explained(&hints::KEY_FOR_ALL).clicked()
            {
                let draft = KeyDraft::List { list: list.id.clone(), name: list.name.clone(), within: panel.things.within, column: column.id.clone(), column_name: column.name.clone(), value: now.clone(), shown: shown_cell(thing, index) };
                panel.key_draft = Some(draft);
            }
            if has_place && labeled_button(ui, Icon::Locate, hints::GO_THERE.name, Weight::Plain).explained(hints::GO_THERE.refused(why_not)).clicked()
            {
                panel.go_to_thing(list);
            }
        });
    });
}
