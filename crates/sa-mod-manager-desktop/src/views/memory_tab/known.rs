//! The table of the Memory page: each known value with what is there now, to be typed over, held, or, for
//! a script, switched on.

use eframe::egui::{self, Label, RichText, vec2};
use super::super::cards::card;
use super::super::chips::badge;
use super::super::kinds::kind_picker;
use super::super::hint::{Explained, Hint};
use super::super::hints::memory as hints;
use super::super::icons::{ICON_SIDE, Icon, Weight, icon_button, icon_toggle, labeled_button};
use super::super::page_parts::{card_group, nothing_here, picker, text_field, titled_card, told};
use super::super::search_field::search_field;
use super::super::switch::switch;
use super::super::super::window::{Connection, EntryDraft, KeeperAsk, KeyDraft, MemoryPanelState, ShownEntry, ShownMemory};
use crate::live_memory::table::{Entry, Hold};
use crate::theme::{self, colors};
use crate::workspace::game_memory::key_actions::How;

const ROW_HEIGHT: f32 = 30.0;
const VALUE_WIDTH: f32 = 130.0;

const WHILE_YOU_PLAY: [(Icon, &str, &str); 4] = [
    (Icon::Search, "Find a value", "Type what the game shows, such as your money, change it in the game and search again"),
    (Icon::Lock, "Change it or hold it", "Type another number, or keep your health where it is"),
    (Icon::Undo, "Take it back", "Every change can be undone while the game runs"),
    (Icon::Clock, "Slow the game down or speed it up", "Half as fast for a hard jump, five times as fast for a long drive"),
];

/// Keys that few games use. Any other can be chosen with `memory key`.
const KEYS: [&str; 18] = [
    "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9", "F1", "F2", "F3", "F4", "F6", "F7", "F8", "F10", "F11",
];

/// What is said while the game is not running. Returns whether it is to be started.
pub(super) fn not_running(ui: &mut egui::Ui, has_values: bool, why_not: &str) -> bool
{
    let mut starts = false;
    card(ui, |ui| {
        nothing_here(ui, "The game is not running", if has_values { "Below are the values that are known. What they are is shown while you play" } else { "Its values are listed here while you play" });
        ui.vertical_centered(|ui| {
            ui.add_enabled_ui(why_not.is_empty(), |ui| {
                starts = labeled_button(ui, Icon::Play, "Play", Weight::Main).explained(hints::START_GAME.refused(why_not)).clicked();
            });
        });
        ui.add_space(8.0);
    });
    return starts;
}

/// What can be done here once the game runs, in place of controls that would do nothing now.
pub(super) fn while_you_play(ui: &mut egui::Ui)
{
    titled_card(ui, Icon::Memory, &hints::WHILE_YOU_PLAY, |ui| {
        for (icon, what, how) in WHILE_YOU_PLAY
        {
            ui.horizontal(|ui| {
                let (area, _) = ui.allocate_exact_size(vec2(ICON_SIDE, ICON_SIDE), egui::Sense::hover());
                icon.paint(ui.painter(), area.center(), ICON_SIDE, colors(ui).accent);
                ui.vertical(|ui| {
                    ui.label(theme::strong(ui, what, theme::BODY_SIZE));
                    told(ui, how);
                });
            });
        }
    });
}

pub(super) fn table_cards(ui: &mut egui::Ui, panel: &mut MemoryPanelState, shown: &ShownMemory, can_change: bool)
{
    if shown.rows.is_empty()
    {
        if shown.connection != Connection::NotRunning
        {
            card(ui, |ui| nothing_here(ui, "No values are known yet", "Search for a value of the running game and add it, or take a table in"));
        }
        return;
    }
    search_field(ui, &mut panel.table_search, ui.available_width().min(320.0), &hints::TABLE_SEARCH);
    let sought = panel.table_search.to_lowercase();
    let is_sought = |row: &&ShownEntry| {
        return sought.is_empty() || row.entry.name.to_lowercase().contains(&sought) || row.entry.id.contains(&sought) || row.entry.group.to_lowercase().contains(&sought);
    };
    let mut groups: Vec<(&str, Vec<&ShownEntry>)> = Vec::new();
    for row in shown.rows.iter().filter(is_sought)
    {
        match groups.iter_mut().find(|(group, _)| return *group == row.entry.group)
        {
            Some((_, rows)) => rows.push(row),
            None => groups.push((&row.entry.group, vec![row])),
        }
    }
    let mut asks = Vec::new();
    let mut goes_to = RowWish::default();
    for (group, rows) in groups
    {
        card_group(ui, hints::GROUP.named(if group.is_empty() { "Values" } else { group }), |ui| {
            card(ui, |ui| {
                for row in rows
                {
                    entry_row(ui, row, can_change, &mut asks, &mut goes_to);
                }
            });
        });
    }
    for ask in asks
    {
        panel.ask(ask);
    }
    if let Some(place) = goes_to.place
    {
        panel.place = place;
    }
    if goes_to.key.is_some()
    {
        panel.key_draft = goes_to.key;
    }
}

/// What was wished in the menu of a row that the page itself has to do.
#[derive(Default)]
struct RowWish
{
    /// Ask about this place.
    place: Option<String>,
    key: Option<KeyDraft>,
}

fn entry_row(ui: &mut egui::Ui, row: &ShownEntry, can_change: bool, asks: &mut Vec<KeeperAsk>, goes_to: &mut RowWish)
{
    let entry = &row.entry;
    let id = entry.id.clone();
    ui.horizontal(|ui| {
        ui.set_min_height(ROW_HEIGHT);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            row_menu(ui, row, asks, goes_to);
            if entry.script.is_some()
            {
                ui.add_enabled_ui(can_change, |ui| {
                    let (area, _) = ui.allocate_exact_size(vec2(44.0, ROW_HEIGHT), egui::Sense::hover());
                    if switch(ui, area, ui.id().with(("script", &id)), row.is_on, &entry.name).explained(hints::SCRIPT.now(if row.is_on { "It is on." } else { "It is off." })).clicked()
                    {
                        asks.push(KeeperAsk::Switch { id: id.clone(), is_on: !row.is_on });
                    }
                });
            }
            else
            {
                let is_there = row.reading.text.is_some();
                ui.add_enabled_ui(can_change && is_there, |ui| {
                    let is_held = row.hold.is_some();
                    let icon = if is_held { Icon::Lock } else { Icon::LockOpen };
                    if icon_toggle(ui, icon, if is_held { &hints::LET_GO } else { &hints::HOLD }, is_held).clicked()
                    {
                        asks.push(if is_held { KeeperAsk::Release(id.clone()) } else { KeeperAsk::Hold { id: id.clone(), hold: Hold::Still } });
                    }
                    value_field(ui, row, asks);
                });
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let hint = entry.note.clone().unwrap_or_else(|| return entry.at.clone().unwrap_or_default());
                let name = ui.add(Label::new(RichText::new(&entry.name).size(theme::BODY_SIZE)).truncate());
                name.explained(hints::AN_ENTRY.named(&entry.name).about(hint));
                match row.hold
                {
                    Some(Hold::MayRise) => drop(badge(ui, "may rise", colors(ui).accent).explained(&hints::MAY_RISE)),
                    Some(Hold::MayFall) => drop(badge(ui, "may fall", colors(ui).accent).explained(&hints::MAY_FALL)),
                    _ => {}
                }
                if let Some(key) = &row.key
                {
                    badge(ui, key, colors(ui).muted).explained(hints::ITS_KEY.named(key));
                }
            });
        });
    });
}

/// The value itself: a list where the entry has names for its values, and a field otherwise.
fn value_field(ui: &mut egui::Ui, row: &ShownEntry, asks: &mut Vec<KeeperAsk>)
{
    let id = ui.id().with(("value", &row.entry.id));
    let now = row.reading.text.clone().unwrap_or_else(|| return "\u{2013}".to_string());
    if !row.entry.choices.is_empty()
    {
        let words = row.reading.choice.clone().unwrap_or_else(|| return now.clone());
        let picker = picker(id).selected_text(words).width(VALUE_WIDTH).show_ui(ui, |ui| {
            for choice in &row.entry.choices
            {
                if ui.selectable_label(choice.value == now, &choice.name).clicked()
                {
                    asks.push(KeeperAsk::Write { id: row.entry.id.clone(), text: choice.value.clone() });
                }
            }
        });
        picker.response.explained(&hints::VALUE);
        return;
    }
    let mut typed = ui.data(|data| return data.get_temp::<String>(id)).unwrap_or_else(|| return now.clone());
    let field = ui.add(text_field(&mut typed).id(id.with("field")).desired_width(VALUE_WIDTH).horizontal_align(egui::Align::RIGHT)).explained(&hints::VALUE);
    if field.has_focus()
    {
        // What is typed is not replaced by what the game has meanwhile.
        ui.data_mut(|data| data.insert_temp(id, typed));
        return;
    }
    if field.lost_focus()
    {
        ui.data_mut(|data| data.remove::<String>(id));
        if ui.input(|input| return input.key_pressed(egui::Key::Enter)) && typed != now
        {
            asks.push(KeeperAsk::Write { id: row.entry.id.clone(), text: typed });
        }
    }
}

fn row_menu(ui: &mut egui::Ui, row: &ShownEntry, asks: &mut Vec<KeeperAsk>, goes_to: &mut RowWish)
{
    let button = icon_button(ui, Icon::More, &hints::ROW_MORE);
    let popup = ui.make_persistent_id(("memory_row", &row.entry.id));
    if button.clicked()
    {
        ui.memory_mut(|memory| memory.toggle_popup(popup));
    }
    egui::popup_below_widget(ui, popup, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(220.0);
        if row.entry.script.is_none()
        {
            for (hold, hint) in [(Hold::MayRise, &hints::MAY_RISE), (Hold::MayFall, &hints::MAY_FALL)]
            {
                if ui.button(hint.name).explained(hint).clicked()
                {
                    asks.push(KeeperAsk::Hold { id: row.entry.id.clone(), hold });
                }
            }
            if let Some(at) = &row.entry.at
                && ui.button("Look at this place").explained(&hints::LOOK_AT_PLACE).clicked()
            {
                goes_to.place = Some(at.clone());
            }
            if ui.button(hints::CHANGE_BY_KEY.name).explained(&hints::CHANGE_BY_KEY).clicked()
            {
                goes_to.key = Some(KeyDraft::Entry { id: row.entry.id.clone(), name: row.entry.name.clone(), how: How::More, value: String::new() });
            }
        }
        ui.separator();
        told(ui, if row.entry.script.is_some() { "A key that switches it in the game" } else { "A key that holds it in the game, and lets it go" });
        if let Some(key) = key_choice(ui, row.key.as_deref())
        {
            asks.push(KeeperAsk::Key { id: row.entry.id.clone(), key });
        }
        ui.separator();
        if row.is_own && ui.button("Remove from the table").explained(&hints::REMOVE).clicked()
        {
            asks.push(KeeperAsk::Remove(row.entry.id.clone()));
        }
    });
}

/// The keys to choose from. Returns the one that was clicked, and nothing in it when that takes the key away.
pub(super) fn key_choice(ui: &mut egui::Ui, now: Option<&str>) -> Option<Option<String>>
{
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        for key in KEYS
        {
            let is_own = now == Some(key);
            if ui.selectable_label(is_own, key).explained(hints::KEY.named(key)).clicked()
            {
                chosen = Some(Some(key.to_string()).filter(|_| return !is_own));
            }
        }
    });
    return chosen;
}

/// The entry that is being added.
pub(super) fn draft_card(ui: &mut egui::Ui, panel: &mut MemoryPanelState)
{
    let Some(mut draft) = panel.draft.take() else
    {
        return;
    };
    let mut is_open = true;
    titled_card(ui, Icon::Plus, &hints::NEW_ENTRY, |ui| {
        let line = |ui: &mut egui::Ui, hint: &Hint, sample: &str, text: &mut String| {
            ui.horizontal(|ui| {
                ui.add_sized([70.0, 24.0], Label::new(theme::muted(ui, hint.name)));
                ui.add(text_field(text).hint_text(sample).desired_width(f32::INFINITY)).explained(hint);
            });
        };
        line(ui, &hints::ENTRY_NAME, "Money", &mut draft.name);
        line(ui, &hints::ENTRY_GROUP, "Player", &mut draft.group);
        let mut is_script = draft.script.is_some();
        ui.checkbox(&mut is_script, "It is a script").explained(&hints::IS_SCRIPT);
        if is_script
        {
            told(ui, "Lines under [ENABLE] run when it is switched on, those under [DISABLE] when it is switched off");
            let script = draft.script.get_or_insert_with(|| return "[ENABLE]\n\n[DISABLE]\n".to_string());
            ui.add(egui::TextEdit::multiline(script).code_editor().desired_rows(8).desired_width(f32::INFINITY)).explained(&hints::SCRIPT_TEXT);
        }
        else
        {
            draft.script = None;
            line(ui, &hints::ENTRY_PLACE, "game.exe+7CE50, or [[game.exe+1234]+10]+8", &mut draft.at);
            kind_picker(ui, "memory_draft_kind", &mut draft.kind, &hints::ENTRY_KIND);
        }
        ui.horizontal(|ui| {
            let is_whole = !draft.name.trim().is_empty() && (draft.script.is_some() || !draft.at.trim().is_empty());
            ui.add_enabled_ui(is_whole, |ui| {
                if labeled_button(ui, Icon::Check, "Add", Weight::Main).explained(hints::ADD_IT.refused(if is_whole { "" } else { "The name, or the place, is still missing." })).clicked()
                {
                    panel.ask(KeeperAsk::Put(entry_of(&draft)));
                    is_open = false;
                }
            });
            if labeled_button(ui, Icon::Close, "Cancel", Weight::Plain).explained(&hints::CANCEL).clicked()
            {
                is_open = false;
            }
        });
    });
    if is_open
    {
        panel.draft = Some(draft);
    }
}

/// It has no id yet: the table gives it a free one from its name.
fn entry_of(draft: &EntryDraft) -> Entry
{
    let is_script = draft.script.is_some();
    return Entry {
        name: draft.name.trim().to_string(),
        group: draft.group.trim().to_string(),
        at: Some(draft.at.trim().to_string()).filter(|_| return !is_script),
        kind: Some(draft.kind.clone()).filter(|_| return !is_script),
        script: draft.script.clone(),
        ..Entry::default()
    };
}
