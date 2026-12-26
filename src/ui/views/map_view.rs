//! The Map tab: a category sidebar with counts, the zoomable map with its
//! markers, the selected marker's card, and the user's own calibration.

use eframe::egui;
use super::super::san_andreas_mod_ui::{MapReading, SanAndreasModUi, ShownMap};
use super::save_editor::WantedItem;
use super::save_picker::PickerStatus;

mod canvas;
mod marker_card;
mod place;
mod sidebar;

use self::canvas::map_canvas;
use self::marker_card::marker_card;
use self::sidebar::map_sidebar;

const SIDEBAR_WIDTH: f32 = 290.0;
const NARROWEST_SIDEBAR: f32 = 220.0;

/// What the user did on the map, applied after it is drawn.
enum MapAction
{
    /// Select the marker at this place in the model's list and go to it.
    GoTo(usize),
    /// Select it where it is.
    Select(usize),
    Deselect,
    /// The selected marker belongs at this picture point, 0 to 1 on both axes.
    PlaceSelected(egui::Pos2),
    ClearCalibration,
    /// Mark the selected item by hand; the save does not record it.
    MarkSelected(bool),
    /// Open the save editor on the selected item's record.
    EditSelected,
}

impl SanAndreasModUi
{
    pub(in crate::ui) fn map_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.package_notice(ui)
        {
            return;
        }
        let install_root = self.game_root();
        self.map_panel.follow(ui.ctx(), &self.save_source, MapReading {
            install_root: &install_root,
            marks: &self.completion.marks,
        });
        let map = self.map_panel.map.clone();
        self.save_picker(ui, &PickerStatus {
            shown: map.as_ref().map(|map| return &map.save),
            is_loading: self.map_panel.is_loading(),
            reading: if map.is_some() { "Reading the save..." } else { "Reading the save and the game's map..." },
        });
        ui.separator();
        if let Some(error) = &self.map_panel.error
        {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        let Some(map) = map else
        {
            return;
        };
        let mut action = None;
        egui::SidePanel::left("map_sidebar")
            .resizable(true)
            .default_width(SIDEBAR_WIDTH)
            .min_width(NARROWEST_SIDEBAR)
            .show_inside(ui, |ui| {
                action = map_sidebar(ui, &mut self.map_panel, &map, &install_root);
            });
        egui::CentralPanel::default().frame(egui::Frame::NONE).show_inside(ui, |ui| {
            let canvas = ui.available_rect_before_wrap();
            if let Some(clicked) = map_canvas(ui, &mut self.map_panel, &map)
            {
                action = Some(clicked);
            }
            if let Some(marker) = self.map_panel.selected_marker(&map)
                && let Some(clicked) = marker_card(ui, canvas, &map, marker, &install_root)
            {
                action = Some(clicked);
            }
        });
        if let Some(action) = action
        {
            self.apply_map_action(&map, action);
        }
    }

    fn apply_map_action(&mut self, map: &ShownMap, action: MapAction)
    {
        match action
        {
            MapAction::GoTo(index) =>
            {
                if let Some(marker) = map.model.markers.get(index)
                {
                    self.map_panel.look_at(map, marker);
                }
            }
            MapAction::Select(index) =>
            {
                if let Some(marker) = map.model.markers.get(index)
                {
                    self.map_panel.select(marker);
                }
            }
            MapAction::Deselect => self.map_panel.selected = None,
            MapAction::PlaceSelected(point) =>
            {
                let game_root = self.game_root();
                self.map_panel.add_calibration_pair(&game_root, point);
            }
            MapAction::ClearCalibration =>
            {
                let game_root = self.game_root();
                self.map_panel.clear_calibration(&game_root);
            }
            MapAction::EditSelected =>
            {
                if let Some(key) = self.map_panel.selected.clone()
                {
                    let wanted = WantedItem { category: &key.category, id: &key.item };
                    self.open_save_editor_at(&map.save.path, &wanted);
                }
            }
            MapAction::MarkSelected(done) =>
            {
                if let Some(key) = self.map_panel.selected.clone()
                {
                    if let Err(reason) = self.completion.mark(&key.category, &key.item, done)
                    {
                        self.last_error = Some(reason);
                    }
                    self.map_panel.marks_changed();
                }
            }
        }
    }
}
