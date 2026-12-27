//! One item in the checklist: its box, its name and what can be done with it.

use eframe::egui::{self, vec2};
use super::ChecklistAction;
use super::listing::ListedItem;
use super::super::state_marks::checklist_box;
use crate::capabilities::world_map::MarkerState;

const ITEM_ROW_HEIGHT: f32 = 20.0;

/// The room the mark buttons need at the end of an item.
const MARK_BUTTONS_WIDTH: f32 = 130.0;

/// How the item can be marked.
pub(super) enum Marking<'a>
{
    /// In the save. `wanted` is what the user asked for and is not written yet.
    InSave { wanted: Option<bool> },
    /// Not in the save, and why.
    Refused(&'a str),
    /// The save says nothing about it: the user keeps their own mark.
    ByHand(Option<bool>),
}

pub(super) struct ItemCell<'a>
{
    pub(super) item: &'a ListedItem,
    pub(super) width: f32,
    pub(super) is_mapped: bool,
    pub(super) marking: Marking<'a>,
}

impl ItemCell<'_>
{
    pub(super) fn show(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let mut action = None;
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(self.width, ITEM_ROW_HEIGHT), layout, |ui| {
            ui.set_min_width(self.width);
            action = self.tick_box(ui);
            let room = match self.marking
            {
                Marking::ByHand(_) => ui.available_width() - MARK_BUTTONS_WIDTH,
                Marking::InSave { .. } | Marking::Refused(_) => ui.available_width(),
            };
            let name = ui
                .allocate_ui_with_layout(vec2(room, ITEM_ROW_HEIGHT), layout, |ui| return ui.add(self.label(ui)))
                .inner;
            let name = if self.is_mapped { name.on_hover_cursor(egui::CursorIcon::PointingHand) } else { name };
            if self.is_mapped && name.clicked()
            {
                action = Some(self.show_on_map());
            }
            name.context_menu(|ui| {
                if let Some(chosen) = self.menu(ui)
                {
                    action = Some(chosen);
                    ui.close_menu();
                }
            });
            if let Marking::ByHand(marked) = self.marking
            {
                for (text, done) in [("done", true), ("missing", false)]
                {
                    let button = ui
                        .selectable_label(marked == Some(done), text)
                        .on_hover_text("The save does not record this item. Mark it yourself.");
                    if button.clicked()
                    {
                        action = Some(ChecklistAction::Mark {
                            category: self.item.category_id.clone(),
                            item: self.item.id.clone(),
                            done,
                        });
                    }
                }
            }
        });
        return action;
    }

    /// The box in front of the name. Clicking it asks for the other state.
    fn tick_box(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let (wanted, can_mark) = match self.marking
        {
            Marking::InSave { wanted } => (wanted, true),
            Marking::Refused(_) | Marking::ByHand(_) => (None, false),
        };
        let state = match wanted
        {
            Some(true) => MarkerState::Done,
            Some(false) => MarkerState::Missing,
            None => self.item.state,
        };
        let shown = checklist_box(ui, state, can_mark, wanted.is_some());
        let shown = match self.marking
        {
            Marking::InSave { wanted: Some(true) } => shown.on_hover_text("To be marked done in the save. Click to take it back."),
            Marking::InSave { wanted: Some(false) } =>
            {
                shown.on_hover_text("To be marked not done in the save. Click to take it back.")
            }
            Marking::InSave { wanted: None } if state == MarkerState::Done => shown.on_hover_text("Click to mark it not done in the save"),
            Marking::InSave { wanted: None } => shown.on_hover_text("Click to mark it done in the save"),
            Marking::Refused(reason) => shown.on_hover_text(format!("It cannot be marked in the save: {reason}.")),
            Marking::ByHand(_) => shown,
        };
        return (can_mark && shown.clicked()).then(|| return self.want(state != MarkerState::Done));
    }

    fn label(&self, ui: &egui::Ui) -> egui::Label
    {
        let style = ui.style();
        let mut text = egui::text::LayoutJob::default();
        let font = egui::TextStyle::Body.resolve(style);
        let format = |color: egui::Color32| return egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
        text.append(&self.item.name, 0.0, format(style.visuals.text_color()));
        if !self.item.hint.is_empty()
        {
            text.append(&self.item.hint, 8.0, format(style.visuals.weak_text_color()));
        }
        return egui::Label::new(text).truncate().selectable(false).sense(egui::Sense::click());
    }

    fn menu(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let mut action = None;
        if self.is_mapped && ui.button("Show on the map").clicked()
        {
            action = Some(self.show_on_map());
        }
        match self.marking
        {
            Marking::InSave { wanted } =>
            {
                let will_be_done = wanted.unwrap_or(self.item.state == MarkerState::Done);
                let text = if will_be_done { "Mark as not done in the save" } else { "Mark as done in the save" };
                if ui.button(text).clicked()
                {
                    action = Some(self.want(!will_be_done));
                }
            }
            Marking::Refused(reason) =>
            {
                ui.add_enabled(false, egui::Button::new("Mark in the save")).on_disabled_hover_text(reason);
            }
            Marking::ByHand(_) => {}
        }
        if ui.button("Open in the save editor").clicked()
        {
            action = Some(ChecklistAction::Edit {
                category: self.item.category_id.clone(),
                item: self.item.id.clone(),
            });
        }
        return action;
    }

    fn want(&self, done: bool) -> ChecklistAction
    {
        return ChecklistAction::Want {
            category: self.item.category_id.clone(),
            item: self.item.id.clone(),
            done,
            is_done: self.item.state == MarkerState::Done,
        };
    }

    fn show_on_map(&self) -> ChecklistAction
    {
        return ChecklistAction::ShowOnMap {
            category: self.item.category_id.clone(),
            item: self.item.id.clone(),
        };
    }
}
