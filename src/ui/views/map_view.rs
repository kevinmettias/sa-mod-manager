//! The Map view: marker layers with progress state, category counts, search,
//! an "only missing" filter, marker detail and a simple map canvas.

use eframe::egui;
use super::super::san_andreas_mod_ui::{ROW_HEIGHT, SanAndreasModUi};
use crate::capabilities::world_map::{MapMarker, MarkerState, WorldMapModel};
use super::LAUNCH_ARGS_FIELD_WIDTH;

impl SanAndreasModUi
{
    pub(in crate::ui) fn map_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Map");
        ui.horizontal(|ui| {
            ui.label("Save");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.map_panel.save_path)
                    .hint_text("save file path"),
            );
            if ui.button("Load map").clicked()
            {
                let path = self.map_panel.save_path.clone();
                let install_root = self.game_root();
                self.map_panel.load(&path, &install_root);
            }
        });
        if let Some(error) = &self.map_panel.error
        {
            let color = egui::Color32::from_rgb(200, 64, 64);
            ui.colored_label(color, error);
        }
        if let Some(message) = &self.map_panel.message
        {
            ui.label(message);
        }
        let Some(model) = self.map_panel.model.clone() else
        {
            ui.label("Open a save file to draw its world map markers.");
            return;
        };
        ui.monospace(format!(
            "{} {} {}",
            model.package.id, model.package.version, model.package.content_identity
        ));
        ui.horizontal(|ui| {
            ui.label("Search");
            ui.text_edit_singleline(&mut self.map_panel.search);
            ui.checkbox(&mut self.map_panel.only_missing, "Only missing");
        });
        for (category, total, done, missing) in model.category_counts()
        {
            ui.monospace(format!(
                "{category}: {total} marker(s), {done} done, {missing} missing"
            ));
        }
        let needle = self.map_panel.search.trim().to_ascii_lowercase();
        let filtered: Vec<&MapMarker> = model
            .markers
            .iter()
            .filter(|marker| {
                if self.map_panel.only_missing && marker.state != MarkerState::Missing
                {
                    return false;
                }
                if needle.is_empty()
                {
                    return true;
                }
                return marker.item_id.to_ascii_lowercase().contains(&needle)
                    || marker.item_name.to_ascii_lowercase().contains(&needle)
                    || marker.category.to_ascii_lowercase().contains(&needle);
            })
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("map_markers")
            .max_height(260.0)
            .show(ui, |ui| {
                for (index, marker) in filtered.iter().enumerate()
                {
                    let selected = self.map_panel.selected == Some(index);
                    let label = format!(
                        "{}:{}:{} — {} ({})",
                        marker.package,
                        marker.category,
                        marker.item_id,
                        marker.item_name,
                        state_name(marker.state)
                    );
                    if ui.selectable_label(selected, label).clicked()
                    {
                        self.map_panel.selected = Some(index);
                    }
                }
            });
        if let Some(marker) = self
            .map_panel
            .selected
            .and_then(|index| filtered.get(index).copied())
        {
            ui.separator();
            ui.strong(format!(
                "{}:{}:{} — {}",
                marker.package, marker.category, marker.item_id, marker.item_name
            ));
            ui.label(format!("State: {}", state_name(marker.state)));
            match marker.world
            {
                Some([x, y]) => ui.label(format!("World: {x:.2}, {y:.2}")),
                None => ui.label("World position unavailable from the game files"),
            };
        }
        if let Some(reason) = model.layout.transform.uncalibrated_reason()
        {
            ui.label(format!("Map is uncalibrated: {reason}. Markers are listed but not drawn."));
        }
        render_canvas(
            ui,
            CanvasRequest {
                model: &model,
                markers: &filtered,
                selected: self.map_panel.selected,
                texture: &mut self.map_panel.texture,
            },
        );
    }
}

fn state_name(state: MarkerState) -> &'static str
{
    return match state
    {
        MarkerState::Done => "done",
        MarkerState::Missing => "missing",
        MarkerState::Unknown => "unknown",
    };
}

struct CanvasRequest<'a>
{
    model: &'a WorldMapModel,
    markers: &'a [&'a MapMarker],
    selected: Option<usize>,
    texture: &'a mut Option<egui::TextureHandle>,
}

fn render_canvas(ui: &mut egui::Ui, request: CanvasRequest<'_>)
{
    let model = request.model;
    let markers = request.markers;
    let selected = request.selected;
    let size = egui::vec2(420.0, 300.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let background = egui::Color32::from_rgb(245, 245, 240);
    painter.rect_filled(rect, 4.0, background);
    if request.texture.is_none()
    {
        if let Some(image) = &model.image
        {
            let width = usize::try_from(image.width).unwrap_or(0);
            let height = usize::try_from(image.height).unwrap_or(0);
            let color_image =
                egui::ColorImage::from_rgba_unmultiplied([width, height], &image.rgba);
            *request.texture = Some(ui.ctx().load_texture(
                "sa-mod-manager-world-map",
                color_image,
                egui::TextureOptions::LINEAR,
            ));
        }
    }
    if let Some(handle) = request.texture
    {
        let minimum = egui::pos2(0.0, 0.0);
        let maximum = egui::pos2(1.0, 1.0);
        let uv = egui::Rect::from_min_max(minimum, maximum);
        painter.image(handle.id(), rect, uv, egui::Color32::WHITE);
    }
    let Some((world_min, world_max)) = model.layout.transform.bounds else
    {
        return;
    };
    let span_x = world_max[0] - world_min[0];
    let span_y = world_max[1] - world_min[1];
    if span_x <= 0.0 || span_y <= 0.0
    {
        return;
    }
    for (index, marker) in markers.iter().enumerate()
    {
        let Some([x, y]) = marker.world else
        {
            continue;
        };
        let u = (((x - world_min[0]) / span_x).clamp(0.0, 1.0)) as f32;
        let v = (((world_max[1] - y) / span_y).clamp(0.0, 1.0)) as f32;
        let normalized = egui::vec2(u, v);
        let point = rect.lerp_inside(normalized);
        let color = match marker.state
        {
            MarkerState::Done => egui::Color32::from_rgb(60, 150, 80),
            MarkerState::Missing => egui::Color32::from_rgb(200, 70, 60),
            MarkerState::Unknown => egui::Color32::from_rgb(140, 140, 140),
        };
        let radius = if selected == Some(index) { 5.0 } else { 3.0 };
        painter.circle_filled(point, radius, color);
    }
}
