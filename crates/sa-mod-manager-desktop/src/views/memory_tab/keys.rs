//! The keys that do something while the game is played, and choosing one for something new.

use eframe::egui;
use super::super::hint::Explained;
use super::super::hints::memory as hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{picker, text_field, titled_card, told};
use super::known::key_choice;
use super::super::super::window::{KeeperAsk, KeyDraft, MemoryPanelState, ShownMemory, told_of_key};
use crate::theme;
use crate::workspace::game_memory::key_actions::{How, TAKE_BACK};

const AMOUNT_WIDTH: f32 = 90.0;
const KEY_WIDTH: f32 = 56.0;
const HOW: [(How, &str); 3] = [(How::More, "Add"), (How::Less, "Take away"), (How::To, "Set to")];

pub(super) fn card(ui: &mut egui::Ui, panel: &mut MemoryPanelState, shown: &ShownMemory)
{
    if shown.keys.is_empty() && panel.key_draft.is_none()
    {
        return;
    }
    titled_card(ui, Icon::Keyboard, &hints::KEYS, |ui| {
        let mut goes = None;
        for (key, line) in &shown.keys
        {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(KEY_WIDTH, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(KEY_WIDTH);
                    ui.label(theme::strong(ui, key, theme::BODY_SIZE));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, &hints::TAKE_KEY_AWAY).clicked()
                    {
                        goes = Some(line.clone());
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(told_of_key(line, shown)).truncate()).explained(hints::ONE_KEY.named(key.as_str()));
                    });
                });
            });
        }
        if let Some(id) = goes
        {
            panel.ask(KeeperAsk::Key { id, key: None });
        }
        let has_one_back = shown.keys.iter().any(|(_, line)| return line == TAKE_BACK);
        if panel.key_draft.is_none()
        {
            if !has_one_back && labeled_button(ui, Icon::Undo, hints::KEY_BACK.name, Weight::Plain).explained(&hints::KEY_BACK).clicked()
            {
                panel.key_draft = Some(KeyDraft::TakeBack);
            }
            return;
        }
        draft(ui, panel, shown);
    });
}

/// What the new key is to do, and the keys to choose from.
fn draft(ui: &mut egui::Ui, panel: &mut MemoryPanelState, shown: &ShownMemory)
{
    let Some(mut draft) = panel.key_draft.take() else
    {
        return;
    };
    ui.separator();
    match &mut draft
    {
        KeyDraft::Entry { name, how, value, .. } =>
        {
            ui.horizontal(|ui| {
                ui.label(theme::strong(ui, name.as_str(), theme::BODY_SIZE));
                let words = HOW.iter().find(|(known, _)| return known == how).map_or("Add", |(_, words)| return *words);
                let menu = picker("memory_key_how").selected_text(words).show_ui(ui, |ui| {
                    for (known, words) in HOW
                    {
                        ui.selectable_value(how, known, words);
                    }
                });
                menu.response.explained(&hints::KEY_HOW);
                ui.add(text_field(value).hint_text("1000").desired_width(AMOUNT_WIDTH)).explained(&hints::KEY_AMOUNT);
            });
        }
        KeyDraft::List { name, within, column_name, shown, .. } =>
        {
            let near = within.map(|most| return format!(" within {most} m")).unwrap_or_default();
            ui.label(theme::strong(ui, format!("{name}{near}: {column_name} becomes {shown}"), theme::BODY_SIZE));
        }
        KeyDraft::TakeBack => drop(ui.label(theme::strong(ui, "Take the last change back", theme::BODY_SIZE))),
    }
    let line = draft.line();
    let mut is_done = false;
    match &line
    {
        Some(line) =>
        {
            told(ui, "Choose a key that the game does not use");
            let now = shown.keys.iter().find(|(_, known)| return known == line).map(|(key, _)| return key.as_str());
            if let Some(key) = key_choice(ui, now)
            {
                panel.ask(KeeperAsk::Key { id: line.clone(), key });
                is_done = true;
            }
        }
        None => told(ui, "Type a number first"),
    }
    if ui.button("Cancel").explained(&hints::NO_KEY).clicked()
    {
        is_done = true;
    }
    panel.key_draft = Some(draft).filter(|_| return !is_done);
}
