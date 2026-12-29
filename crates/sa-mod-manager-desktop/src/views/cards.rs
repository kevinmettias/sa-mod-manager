//! Cards: the raised plates that hold one thing each, and their headings.

use eframe::egui::{self, CornerRadius, Margin, Shape, Stroke, pos2};
use super::super::theme::{self, colors};
use super::hint::{Explained, Said};
use super::icons::{ICON_SIDE, Icon};

/// The room between two cards.
pub(super) const CARD_GAP: f32 = 10.0;

/// Half the height of the mark that says whether something is folded in.
const FOLD_MARK: f32 = 4.2;

/// One plate over the ground of the page, as wide as there is room.
pub(super) fn card<Drawn>(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui) -> Drawn) -> Drawn
{
    let shown = card_frame(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        return draw(ui);
    });
    return shown.inner;
}

pub(super) fn card_frame(ui: &egui::Ui) -> egui::Frame
{
    let colors = colors(ui);
    return egui::Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(1.0_f32, colors.line))
        .corner_radius(CornerRadius::same(theme::CARD_CORNER))
        .inner_margin(Margin::same(14));
}

/// A plate that lies over the map, so what is under it is shaded.
pub(super) fn floating_frame(ui: &egui::Ui) -> egui::Frame
{
    return card_frame(ui).shadow(ui.visuals().popup_shadow);
}

/// The heading of a card or a list, with its icon and what explains it.
pub(super) fn heading<'a>(ui: &mut egui::Ui, icon: Icon, said: impl Into<Said<'a>>) -> egui::Response
{
    let said = said.into();
    let color = colors(ui).accent;
    let sign = icon.show(ui, ICON_SIDE, color);
    let words = ui.label(theme::strong(ui, said.name(), theme::SUBTITLE_SIZE));
    return sign.union(words).titled(said);
}

/// What folds in under its title until somebody wants to see it.
pub(super) fn fold(title: impl Into<egui::WidgetText>) -> egui::CollapsingHeader
{
    return egui::CollapsingHeader::new(title).icon(fold_icon);
}

/// The chevron as the button of what folds in.
pub(super) fn fold_icon(ui: &mut egui::Ui, openness: f32, response: &egui::Response)
{
    let colors = colors(ui);
    let color = if response.hovered() || response.has_focus() { colors.text } else { colors.muted };
    paint_fold_mark(ui.painter(), response.rect.center(), openness, color);
}

/// A chevron that points at the title, and turns down to what is open.
pub(super) fn paint_fold_mark(painter: &egui::Painter, middle: egui::Pos2, openness: f32, color: egui::Color32)
{
    let (sine, cosine) = (openness * std::f32::consts::FRAC_PI_2).sin_cos();
    let points = [[-0.5_f32, -1.0_f32], [0.5, 0.0], [-0.5, 1.0]].map(|[x, y]| {
        return pos2(middle.x + (x * cosine - y * sine) * FOLD_MARK, middle.y + (x * sine + y * cosine) * FOLD_MARK);
    });
    painter.add(Shape::line(points.to_vec(), Stroke::new(1.6_f32, color)));
}

/// A chevron at the end of a line or card: it points down to what can be opened, and flips
/// over when that is open.
pub(super) fn paint_flip_mark(painter: &egui::Painter, middle: egui::Pos2, openness: f32, color: egui::Color32)
{
    let turned = 1.0 - 2.0 * openness;
    let points = [[-1.0_f32, -0.5_f32], [0.0, 0.5], [1.0, -0.5]].map(|[x, y]| {
        return pos2(middle.x + x * FOLD_MARK, middle.y + y * turned * FOLD_MARK);
    });
    painter.add(Shape::line(points.to_vec(), Stroke::new(1.6_f32, color)));
}

/// A small heading over a part of a panel, with what explains it.
pub(super) fn overline<'a>(ui: &mut egui::Ui, said: impl Into<Said<'a>>) -> egui::Response
{
    let said = said.into();
    let color = colors(ui).faint;
    let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
    let words = ui.label(egui::RichText::new(said.name().to_uppercase()).font(font).color(color).extra_letter_spacing(0.6));
    return words.titled(said);
}
