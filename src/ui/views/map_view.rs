//! The Map view: an interactive pan/zoom canvas, category sidebar, marker
//! selection/detail, progress-state colours and per-user calibration mode.

use eframe::egui;
use std::collections::BTreeMap;
use std::path::Path;
use crate::capabilities::world_map::cache::TileCache;
use super::super::san_andreas_mod_ui::{ROW_HEIGHT, SanAndreasModUi};
use crate::capabilities::world_map::{MapMarker, MarkerState, WorldMapModel};
use crate::capabilities::world_map::transform::MapTransform;
use super::LAUNCH_ARGS_FIELD_WIDTH;
use super::super::state::UiTab;

impl SanAndreasModUi
{
    pub(in crate::ui) fn map_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Map");
        let install_root = self.game_root();
        self.map_panel.ensure_default_loaded(&install_root);
        self.consume_map_deep_link();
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
            if ui.button(if self.map_panel.calibration_mode { "Stop calibrating" } else { "Calibrate" }).clicked()
            {
                self.map_panel.calibration_mode = !self.map_panel.calibration_mode;
            }
            if ui.button("Clear calibration").clicked()
            {
                self.map_panel.clear_calibration();
            }
        });
        if self.map_panel.calibration_mode
        {
            ui.label(format!(
                "Calibration mode ({} saved pair(s)): select a marker below, then click where it belongs on the image.",
                self.map_panel.calibration_pair_count()
            ));
        }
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
        let needle = self.map_panel.search.trim().to_ascii_lowercase();
        let mut calibration_click: Option<[f64; 2]> = None;
        let mut clicked_marker: Option<usize> = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_min_width(170.0);
                ui.strong("Categories");
                for (category_id, total, done, missing) in model.category_counts()
                {
                    let mut visible = !self.map_panel.hidden_categories.contains(category_id);
                    if ui.checkbox(&mut visible, format!("{category_id} {done}/{total} (missing {missing})")).changed()
                    {
                        if visible
                        {
                            self.map_panel.hidden_categories.remove(category_id);
                        }
                        else
                        {
                            self.map_panel.hidden_categories.insert(category_id.to_string());
                        }
                    }
                }
                ui.separator();
                ui.strong("Markers");
                egui::ScrollArea::vertical()
                    .id_salt("map_markers")
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for (index, marker) in filtered_markers(&model, &self.map_panel, &needle).iter().enumerate()
                        {
                            let selected = self.map_panel.selected == Some(index);
                            let label = format!(
                                "{}:{}:{} — {} ({})",
                                marker.package, marker.category, marker.item_id, marker.item_name, state_name(marker.state)
                            );
                            if ui.selectable_label(selected, label).clicked()
                            {
                                self.map_panel.selected = Some(index);
                            }
                        }
                    });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.text_edit_singleline(&mut self.map_panel.search);
                    ui.checkbox(&mut self.map_panel.only_missing, "Only missing");
                    if ui.small_button("Reset view").clicked()
                    {
                        self.map_panel.zoom = 1.0;
                        self.map_panel.pan = [0.0, 0.0];
                    }
                });
                let filtered = filtered_markers(&model, &self.map_panel, &needle);
                if let Some(marker) = self.map_panel.selected.and_then(|index| filtered.get(index).copied())
                {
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
                        game_root: &self.map_panel.installed_root,
                        tile_textures: &mut self.map_panel.tile_textures,
                        zoom: &mut self.map_panel.zoom,
                        pan: &mut self.map_panel.pan,
                        calibration_mode: self.map_panel.calibration_mode,
                        clicked_marker: &mut clicked_marker,
                        calibration_click: &mut calibration_click,
                    },
                );
            });
        });
        if let Some(index) = clicked_marker
        {
            self.map_panel.selected = Some(index);
        }
        if self.map_panel.calibration_mode
            && let Some(pixel) = calibration_click
            && let Some(marker) = self.map_panel.selected.and_then(|index| {
                return filtered_markers(&model, &self.map_panel, &needle).get(index).copied();
            })
            && let Some(world) = marker.world
        {
            self.map_panel.add_calibration_pair(world, pixel);
        }
    }
}

impl SanAndreasModUi
{
    pub(in crate::ui) fn apply_map_deep_link(&mut self, spec: Option<String>)
    {
        if let Some(spec) = spec
        {
            self.map_deep_link = Some(spec);
            self.tab = UiTab::Map;
        }
    }

    fn consume_map_deep_link(&mut self)
    {
        let Some(spec) = self.map_deep_link.clone() else
        {
            return;
        };
        let Some(model) = self.map_panel.model.clone() else
        {
            return;
        };
        let parts: Vec<&str> = spec.split(':').collect();
        if parts.len() == 3
        {
            self.map_panel.search.clear();
            self.map_panel.only_missing = false;
            self.map_panel.hidden_categories.remove(parts[1]);
            let filtered = filtered_markers(&model, &self.map_panel, "");
            if let Some(index) = filtered.iter().position(|marker| {
                return marker.package == parts[0]
                    && marker.category == parts[1]
                    && marker.item_id == parts[2];
            })
            {
                self.map_panel.selected = Some(index);
                if let (Some(image), Some(world), Ok(transform)) = (
                    model.image.as_ref(),
                    filtered.get(index).and_then(|marker| return marker.world),
                    MapTransform::fit(&model.layout.transform, f64::from(model.image.as_ref().map_or(1, |image| return image.width)), f64::from(model.image.as_ref().map_or(1, |image| return image.height))),
                )
                {
                    let pixel = transform.world_to_pixel(world);
                    let width = f32::from(u16::try_from(image.width).unwrap_or(u16::MAX));
                    let height = f32::from(u16::try_from(image.height).unwrap_or(u16::MAX));
                    let base = egui::vec2(560.0 / width.max(1.0), 380.0 / height.max(1.0));
                    let scale = base.x.min(base.y).min(1.0);
                    let base_size = egui::vec2(width, height) * scale;
                    let u = pixel[0] as f32 / width.max(1.0);
                    let v = pixel[1] as f32 / height.max(1.0);
                    self.map_panel.zoom = 1.0;
                    self.map_panel.pan = [
                        (0.5 - u) * base_size.x,
                        (0.5 - v) * base_size.y,
                    ];
                }
            }
        }
        self.map_deep_link = None;
    }
}

fn filtered_markers<'a>(
    model: &'a WorldMapModel,
    panel: &super::super::san_andreas_mod_ui::MapPanelState,
    needle: &str,
) -> Vec<&'a MapMarker>
{
    return model
        .markers
        .iter()
        .filter(|marker| {
            if panel.hidden_categories.contains(&marker.category)
            {
                return false;
            }
            if panel.only_missing && marker.state != MarkerState::Missing
            {
                return false;
            }
            if needle.is_empty()
            {
                return true;
            }
            return marker.item_id.to_ascii_lowercase().contains(needle)
                || marker.item_name.to_ascii_lowercase().contains(needle)
                || marker.category.to_ascii_lowercase().contains(needle);
        })
        .collect();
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
    game_root: &'a Path,
    tile_textures: &'a mut BTreeMap<(u32, u32, u32), egui::TextureHandle>,
    zoom: &'a mut f32,
    pan: &'a mut [f32; 2],
    calibration_mode: bool,
    clicked_marker: &'a mut Option<usize>,
    calibration_click: &'a mut Option<[f64; 2]>,
}

fn render_canvas(ui: &mut egui::Ui, request: CanvasRequest<'_>)
{
    let model = request.model;
    let image_size = model
        .image
        .as_ref()
        .map(|image| egui::vec2(image.width.max(1) as f32, image.height.max(1) as f32))
        .unwrap_or(egui::vec2(1.0, 1.0));
    let canvas_size = egui::vec2(560.0, 380.0);
    let (rect, response) = ui.allocate_exact_size(canvas_size, egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect).with_clip_rect(rect);
    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(245, 245, 240));
    let fit_scale = (rect.width() / image_size.x).min(rect.height() / image_size.y).min(1.0);
    let base_size = image_size * fit_scale;
    let old_rect = image_rect(rect, base_size, *request.zoom, *request.pan);
    if response.dragged()
    {
        let delta = response.drag_delta();
        request.pan[0] += delta.x;
        request.pan[1] += delta.y;
    }
    if response.hovered()
    {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll.abs() > 0.01
        {
            let pointer = response.hover_pos().unwrap_or(rect.center());
            let anchor_from_min = pointer - old_rect.min;
            let new_zoom = (*request.zoom * (1.0 + scroll * 0.001)).clamp(0.5, 16.0);
            let factor = new_zoom / *request.zoom;
            let updated = zoomed_pan(*request.pan, old_rect.size(), anchor_from_min, factor);
            *request.pan = updated;
            *request.zoom = new_zoom;
        }
    }
    let image_rect = image_rect(rect, base_size, *request.zoom, *request.pan);
    let context = ui.ctx().clone();
    render_map_tiles(
        &context,
        &painter,
        model,
        image_rect,
        *request.zoom,
        request.game_root,
        request.tile_textures,
    );
    let transform = model.image.as_ref().and_then(|image| {
        return MapTransform::fit(
            &model.layout.transform,
            f64::from(image.width),
            f64::from(image.height),
        )
        .ok();
    });
    let screen_from_pixel = |pixel: [f64; 2]| -> egui::Pos2 {
        return image_rect.min + egui::vec2(pixel[0] as f32 / image_size.x, pixel[1] as f32 / image_size.y) * image_rect.size();
    };
    if let Some(transform) = transform
    {
        for (index, marker) in request.markers.iter().enumerate()
        {
            let Some(world) = marker.world else
            {
                continue;
            };
            let point = screen_from_pixel(transform.world_to_pixel(world));
            let color = match marker.state
            {
                MarkerState::Done => egui::Color32::from_rgb(60, 150, 80),
                MarkerState::Missing => egui::Color32::from_rgb(200, 70, 60),
                MarkerState::Unknown => egui::Color32::from_rgb(140, 140, 140),
            };
            let radius = if request.selected == Some(index) { 6.0 } else { 3.0 };
            painter.circle_filled(point, radius, color);
            if request.selected == Some(index)
            {
                painter.circle_stroke(point, radius + 2.0, egui::Stroke::new(1.5_f32, egui::Color32::BLACK));
            }
        }
    }
    if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        if request.calibration_mode && image_rect.contains(pointer)
        {
            let uv = (pointer - image_rect.min) / image_rect.size();
            *request.calibration_click = Some([
                f64::from(uv.x) * f64::from(image_size.x),
                f64::from(uv.y) * f64::from(image_size.y),
            ]);
        }
        else if let Some(transform) = transform
        {
            let mut nearest: Option<(f32, usize)> = None;
            for (index, marker) in request.markers.iter().enumerate()
            {
                let Some(world) = marker.world else
                {
                    continue;
                };
                let point = screen_from_pixel(transform.world_to_pixel(world));
                let distance = point.distance(pointer);
                if distance <= 8.0 && nearest.is_none_or(|(best, _)| return distance < best)
                {
                    nearest = Some((distance, index));
                }
            }
            if let Some((_, index)) = nearest
            {
                *request.clicked_marker = Some(index);
            }
        }
    }
}

fn zoomed_pan(pan: [f32; 2], old_size: egui::Vec2, anchor_from_min: egui::Vec2, factor: f32) -> [f32; 2]
{
    let anchor_from_center = anchor_from_min - old_size * 0.5;
    let delta = anchor_from_center * (1.0 - factor);
    return [pan[0] + delta.x, pan[1] + delta.y];
}

fn image_rect(canvas: egui::Rect, base_size: egui::Vec2, zoom: f32, pan: [f32; 2]) -> egui::Rect
{
    let size = base_size * zoom;
    let center = canvas.center() + egui::vec2(pan[0], pan[1]);
    return egui::Rect::from_center_size(center, size);
}


const MAP_TILE_SIZE: u32 = 256;

fn render_map_tiles(
    context: &egui::Context,
    painter: &egui::Painter,
    model: &WorldMapModel,
    image_rect: egui::Rect,
    zoom: f32,
    game_root: &Path,
    textures: &mut BTreeMap<(u32, u32, u32), egui::TextureHandle>,
)
{
    let Some(image) = &model.image else
    {
        return;
    };
    if image.width == 0 || image.height == 0
    {
        return;
    }
    let level = (zoom.max(1.0).log2().floor() as u32).min(4);
    let source_identity = model
        .image_source_identity
        .as_deref()
        .unwrap_or(&model.package.content_identity);
    let cache = TileCache::new(game_root, source_identity);
    let columns = image.width.div_ceil(MAP_TILE_SIZE);
    let rows = image.height.div_ceil(MAP_TILE_SIZE);
    for tile_y in 0..rows
    {
        for tile_x in 0..columns
        {
            let source_x = tile_x * MAP_TILE_SIZE;
            let source_y = tile_y * MAP_TILE_SIZE;
            let width = (image.width - source_x).min(MAP_TILE_SIZE);
            let height = (image.height - source_y).min(MAP_TILE_SIZE);
            let minimum = image_rect.min
                + egui::vec2(
                    source_x as f32 / image.width as f32 * image_rect.width(),
                    source_y as f32 / image.height as f32 * image_rect.height(),
                );
            let maximum = minimum
                + egui::vec2(
                    width as f32 / image.width as f32 * image_rect.width(),
                    height as f32 / image.height as f32 * image_rect.height(),
                );
            let tile_rect = egui::Rect::from_min_max(minimum, maximum);
            if !tile_rect.intersects(painter.clip_rect())
            {
                continue;
            }
            let key = (level, tile_x, tile_y);
            if !textures.contains_key(&key)
            {
                let mut rgba = cache
                    .load_tile(level, tile_x, tile_y)
                    .ok()
                    .flatten()
                    .and_then(|bytes| return decode_png(&bytes));
                if rgba.as_ref().is_none_or(|pixels| return pixels.len() != (width * height * 4) as usize)
                {
                    let generated = tile_rgba(image, source_x, source_y, width, height);
                    if let Some(png) = encode_png(&generated, width, height)
                    {
                        let _ = cache.store_tile(level, tile_x, tile_y, &png);
                    }
                    rgba = Some(generated);
                }
                let pixels = rgba.unwrap_or_else(|| return vec![0; (width * height * 4) as usize]);
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &pixels,
                );
                let handle = context.load_texture(
                    format!("map-tile-{level}-{tile_x}-{tile_y}"),
                    color_image,
                    egui::TextureOptions::LINEAR,
                );
                textures.insert(key, handle);
            }
            if let Some(handle) = textures.get(&key)
            {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(handle.id(), tile_rect, uv, egui::Color32::WHITE);
            }
        }
    }
}

fn tile_rgba(image: &crate::capabilities::world_map::MapImage, source_x: u32, source_y: u32, width: u32, height: u32) -> Vec<u8>
{
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height
    {
        let start = (((source_y + row) * image.width + source_x) * 4) as usize;
        let end = start.saturating_add((width * 4) as usize);
        if let Some(slice) = image.rgba.get(start..end)
        {
            pixels.extend_from_slice(slice);
        }
    }
    return pixels;
}

fn encode_png(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>>
{
    let buffer = image::RgbaImage::from_raw(width, height, rgba.to_vec())?;
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(buffer)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .ok()?;
    return Some(cursor.into_inner());
}

fn decode_png(bytes: &[u8]) -> Option<Vec<u8>>
{
    return image::load_from_memory(bytes).ok().map(|decoded| return decoded.to_rgba8().into_raw());
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn sample_model() -> WorldMapModel
    {
        let layout = crate::capabilities::world_map::schema::parse_world_map(
            r#"
[image]
source = { owner_file = true }

[transform]
world_min = [-100.0, -100.0]
world_max = [100.0, 100.0]
image_y_down = true

[[layer]]
category = "tags"
position = { codec = "demo.positions" }

[[layer]]
category = "jumps"
position = { codec = "demo.positions" }
"#,
        )
        .expect("sample layout parses");
        return WorldMapModel {
            package: crate::capabilities::save_layout::UsedPackage {
                id: "gta-sa".to_string(),
                version: "0.1.0".to_string(),
                content_identity: "identity".to_string(),
            },
            layout,
            progress: crate::capabilities::progress::ProgressReport {
                package: None,
                game_percent: None,
                true_percent_by_item: 0.0,
                true_percent_by_category: 0.0,
                categories: Vec::new(),
            },
            markers: vec![
                MapMarker {
                    package: "gta-sa".to_string(),
                    category: "tags".to_string(),
                    item_id: "tag-001".to_string(),
                    item_name: "Tag 1".to_string(),
                    state: MarkerState::Done,
                    world: Some([0.0, 0.0]),
                },
                MapMarker {
                    package: "gta-sa".to_string(),
                    category: "tags".to_string(),
                    item_id: "tag-002".to_string(),
                    item_name: "Tag 2".to_string(),
                    state: MarkerState::Missing,
                    world: Some([10.0, 10.0]),
                },
                MapMarker {
                    package: "gta-sa".to_string(),
                    category: "jumps".to_string(),
                    item_id: "jump-001".to_string(),
                    item_name: "Ganton jump".to_string(),
                    state: MarkerState::Unknown,
                    world: Some([20.0, 20.0]),
                },
            ],
            image: None,
            image_source_identity: None,
        };
    }

    #[test]
    fn map_sidebar_filters_by_category_state_and_search()
    {
        let model = sample_model();
        let mut panel = super::super::super::san_andreas_mod_ui::MapPanelState::default();
        assert_eq!(filtered_markers(&model, &panel, "").len(), 3);

        panel.only_missing = true;
        let missing = filtered_markers(&model, &panel, "");
        assert_eq!(missing.len(), 1);
        assert_eq!(missing.first().map(|marker| marker.item_id.as_str()), Some("tag-002"));

        panel.only_missing = false;
        let searched = filtered_markers(&model, &panel, "ganton");
        assert_eq!(searched.len(), 1);
        assert_eq!(searched.first().map(|marker| marker.item_id.as_str()), Some("jump-001"));

        panel.hidden_categories.insert("jumps".to_string());
        let visible = filtered_markers(&model, &panel, "");
        assert_eq!(visible.len(), 2);
        assert!(visible.iter().all(|marker| return marker.category == "tags"));
    }

    #[test]
    fn map_zoom_keeps_the_pointer_anchor_fixed()
    {
        let canvas = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(560.0, 380.0));
        let old_size = egui::vec2(200.0, 100.0);
        let old_pan = [15.0, -20.0];
        let old_rect = image_rect(canvas, old_size, 1.0, old_pan);
        let pointer = old_rect.min + egui::vec2(25.0, 70.0);
        let updated = zoomed_pan(old_pan, old_size, pointer - old_rect.min, 2.0);
        let new_rect = image_rect(canvas, old_size, 2.0, updated);
        let uv = (pointer - old_rect.min) / old_rect.size();
        let anchored = new_rect.min + egui::vec2(uv.x * new_rect.width(), uv.y * new_rect.height());
        assert!((anchored.x - pointer.x).abs() < 0.001, "{anchored:?} vs {pointer:?}");
        assert!((anchored.y - pointer.y).abs() < 0.001, "{anchored:?} vs {pointer:?}");

        let center = old_rect.center();
        let centered = zoomed_pan(old_pan, old_size, center - old_rect.min, 2.0);
        assert_eq!(centered, old_pan);
    }
}
