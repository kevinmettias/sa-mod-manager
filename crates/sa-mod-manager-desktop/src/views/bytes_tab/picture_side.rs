//! The side of the Bytes page that shows the bytes as a picture.

use eframe::egui::{self, Rect, Sense, pos2, vec2};
use super::super::super::window::{BytesPanelState, WIDEST_PICTURE};
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{nothing_here, told};
use crate::byte_editing::pixels::PixelKind;
use crate::theme;

const LARGEST_DOT: f32 = 16.0;
const SLIDER_WIDTH: f32 = 70.0;

fn words_for(kind: PixelKind) -> &'static str
{
    return match kind
    {
        PixelKind::Bit => "One bit each",
        PixelKind::Grey => "One byte, grey",
        PixelKind::Rgb565 => "Two bytes, 565",
        PixelKind::Argb1555 => "Two bytes, 1555",
        PixelKind::Rgb => "Red green blue",
        PixelKind::Bgr => "Blue green red",
        PixelKind::Rgba => "RGB and alpha",
        PixelKind::Bgra => "BGR and alpha",
    };
}

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState)
{
    let is_marked = panel.cursor != panel.anchor;
    ui.horizontal_wrapped(|ui| {
        let kinds = egui::ComboBox::from_id_salt("bytes_picture_kind").selected_text(words_for(panel.picture.kind)).show_ui(ui, |ui| {
            for kind in PixelKind::ALL
            {
                ui.selectable_value(&mut panel.picture.kind, kind, words_for(kind));
            }
        });
        kinds.response.explained(&hints::PICTURE_KIND);
        ui.label("Width");
        ui.add(egui::DragValue::new(&mut panel.picture.width).range(1..=WIDEST_PICTURE)).explained(&hints::PICTURE_WIDTH);
        if labeled_button(ui, Icon::Search, "Find the width", Weight::Plain).explained(&hints::PICTURE_FIND_WIDTH).clicked()
        {
            panel.picture.has_no_width = !panel.find_picture_width();
        }
        ui.label("From");
        let mut from = panel.pictured().start;
        if ui.add(egui::DragValue::new(&mut from).hexadecimal(1, false, true)).explained(&hints::PICTURE_FROM).changed()
        {
            panel.begin_picture_at(from);
        }
        ui.label("Size");
        ui.spacing_mut().slider_width = SLIDER_WIDTH;
        ui.add(egui::Slider::new(&mut panel.picture.zoom, 1.0..=LARGEST_DOT).logarithmic(true).show_value(false)).explained(&hints::PICTURE_SIZE);
        let words = if is_marked { "Only what is marked" } else { "The whole file" };
        if labeled_button(ui, Icon::Area, words, Weight::Plain).explained(hints::PICTURE_PART.named(words)).clicked()
        {
            panel.picture_marked();
        }
    });
    if panel.picture.has_no_width
    {
        told(ui, "No width stands out. Try another kind, or mark only the part that is the picture");
    }
    let Some(texture) = panel.picture_of_bytes(ui.ctx()) else
    {
        nothing_here(ui, "There is nothing to draw", "The file has no bytes");
        return;
    };
    let range = panel.pictured();
    let [width, height] = texture.size();
    ui.label(theme::muted(ui, format!("{width} \u{d7} {height}, from {:X} to {:X}", range.start, range.end)));
    let mut chosen = None;
    egui::ScrollArea::both().id_salt("bytes_picture").auto_shrink([false, false]).show(ui, |ui| {
        let zoom = panel.picture.zoom;
        let size = vec2(texture.size_vec2().x * zoom, texture.size_vec2().y * zoom);
        let (place, response) = ui.allocate_exact_size(size, Sense::click());
        ui.painter().rect_filled(place, 0.0, ui.visuals().extreme_bg_color);
        ui.painter().image(texture.id(), place, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        // cast: allow a dot is a small number, and never below 0 inside of the picture
        let dot = |at: egui::Pos2| return (((at.x - place.left()) / zoom) as usize, ((at.y - place.top()) / zoom) as usize);
        if let Some(at) = response.hover_pos()
        {
            let (column, row) = dot(at);
            let corner = pos2(place.left() + column as f32 * zoom, place.top() + row as f32 * zoom);
            ui.painter().rect_stroke(Rect::from_min_size(corner, egui::Vec2::splat(zoom)).expand(1.0), 0.0, egui::Stroke::new(1.0, ui.visuals().strong_text_color()), egui::StrokeKind::Outside);
            let into = panel.picture.kind.byte_of(panel.picture.width, column, row);
            let place = range.start.saturating_add(u64::try_from(into).unwrap_or(0));
            response.clone().explained(hints::A_DOT.now(format!("Column {column}, row {row}: byte {place:X}")));
        }
        if response.clicked()
        {
            chosen = response.interact_pointer_pos().map(dot);
        }
    });
    if let Some((column, row)) = chosen
    {
        panel.go_to_dot(column, row);
    }
}
