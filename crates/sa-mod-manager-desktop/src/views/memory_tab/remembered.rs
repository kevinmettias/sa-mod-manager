//! Values that are remembered together and put back together, such as the place where somebody stands.

use eframe::egui::{self, Label};
use super::super::chips::badge;
use super::super::hint::Explained;
use super::super::hints::memory as hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{text_field, titled_card, told};
use super::super::super::window::{KeeperAsk, MemoryPanelState, ShownMemory, ShownRemembered};
use super::known::key_choice;
use crate::theme::{self, colors};
use crate::workspace::game_memory::remembered::key_id;

/// The groups whose values can be read now. The first with a place in its name is what most people want.
pub(super) fn groups_with_values(shown: &ShownMemory) -> Vec<String>
{
    let mut groups: Vec<String> = Vec::new();
    for row in shown.rows.iter().filter(|row| return row.reading.text.is_some())
    {
        if !row.entry.group.is_empty() && !groups.contains(&row.entry.group)
        {
            groups.push(row.entry.group.clone());
        }
    }
    return groups;
}

pub(super) fn card(ui: &mut egui::Ui, panel: &mut MemoryPanelState, shown: &ShownMemory, can_change: bool)
{
    let groups = groups_with_values(shown);
    if groups.is_empty() && shown.remembered.is_empty()
    {
        return;
    }
    titled_card(ui, Icon::Pin, &hints::REMEMBERED, |ui| {
        told(ui, "Remember where you stand or what you have, and put it back later, with one click or a key");
        if !groups.is_empty()
        {
            remember_row(ui, panel, &groups, can_change);
        }
        for one in &shown.remembered
        {
            remembered_row(ui, panel, one, can_change);
        }
    });
}

fn remember_row(ui: &mut egui::Ui, panel: &mut MemoryPanelState, groups: &[String], can_change: bool)
{
    if !groups.contains(&panel.remember_what)
    {
        let place = groups.iter().find(|group| return group.to_lowercase().contains("place"));
        panel.remember_what = place.or(groups.first()).cloned().unwrap_or_default();
    }
    ui.horizontal_wrapped(|ui| {
        let picker = egui::ComboBox::from_id_salt("memory_remember").selected_text(&panel.remember_what).show_ui(ui, |ui| {
            for group in groups
            {
                ui.selectable_value(&mut panel.remember_what, group.clone(), group);
            }
        });
        picker.response.explained(&hints::REMEMBER_WHAT);
        ui.add(text_field(&mut panel.remember_as).hint_text("Name, such as Grove Street").desired_width(180.0)).explained(&hints::REMEMBER_AS);
        let why_not = match (can_change, panel.remember_as.trim().is_empty())
        {
            (false, _) => "The game does not run, or may only be looked at.",
            (true, true) => "It has no name yet.",
            (true, false) => "",
        };
        ui.add_enabled_ui(why_not.is_empty(), |ui| {
            if labeled_button(ui, Icon::Pin, "Remember", Weight::Plain).explained(hints::REMEMBER_NOW.refused(why_not)).clicked()
            {
                let name = std::mem::take(&mut panel.remember_as);
                panel.ask(KeeperAsk::Remember { name, what: vec![panel.remember_what.clone()] });
            }
        });
    });
}

fn remembered_row(ui: &mut egui::Ui, panel: &MemoryPanelState, one: &ShownRemembered, can_change: bool)
{
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = icon_button(ui, Icon::More, &hints::REMEMBERED_MORE);
            let popup = ui.make_persistent_id(("memory_remembered", &one.id));
            if button.clicked()
            {
                ui.memory_mut(|memory| memory.toggle_popup(popup));
            }
            egui::popup_below_widget(ui, popup, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_min_width(220.0);
                told(ui, "A key that puts it back in the game");
                if let Some(key) = key_choice(ui, one.key.as_deref())
                {
                    panel.ask(KeeperAsk::Key { id: key_id(&one.id), key });
                }
                ui.separator();
                if ui.button(hints::FORGET_IT.name).explained(&hints::FORGET_IT).clicked()
                {
                    panel.ask(KeeperAsk::Forget(one.id.clone()));
                }
            });
            ui.add_enabled_ui(can_change, |ui| {
                let why_not = if can_change { "" } else { "The game does not run, or may only be looked at." };
                if labeled_button(ui, Icon::Undo, "Put back", Weight::Plain).explained(hints::PUT_BACK.refused(why_not)).clicked()
                {
                    panel.ask(KeeperAsk::PutBack(one.id.clone()));
                }
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let values = one.values.iter().map(|(name, value)| return format!("{name}: {value}")).collect::<Vec<_>>().join("\n");
                ui.add(Label::new(theme::strong(ui, &one.name, theme::BODY_SIZE)).truncate()).explained(hints::A_REMEMBERED.now(values));
                if let Some(key) = &one.key
                {
                    badge(ui, key, colors(ui).muted).explained(hints::ITS_KEY.named(key));
                }
            });
        });
    });
}
