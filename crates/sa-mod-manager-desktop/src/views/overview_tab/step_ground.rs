//! What lies behind the first card: the wide picture of the game, which comes out of the
//! colour of the card where the words end, and goes back into it before the figures.

use std::sync::Arc;
use eframe::egui::{self, Color32, CornerRadius, Rect, Shape, Vec2, pos2};
use super::super::motion::time_for;
use super::super::hint::Explained;
use super::super::hints;
use super::super::super::window::{GameArt, fade_shape};
use crate::theme;

/// Less than this shows a strip in which nobody can tell what it is.
const LEAST_PICTURE: f32 = 320.0;

/// How much of the picture's width it takes to come out of the card, and to go back.
const COMING_OUT: f32 = 0.42;
const GOING_BACK: f32 = 0.28;

/// The figures do not touch what is left of the picture.
const BEFORE_FIGURES: f32 = 20.0;

/// The last pixels of the picture are covered whole: its edge is drawn a little beyond its
/// place, and would be a line beside the figures.
const EDGE: f32 = 2.0;

/// So long the picture takes to show, once it was read.
const APPEARING: f32 = 0.18;

pub(super) struct StepGround
{
    art: Option<Arc<GameArt>>,
    /// The pictures are still being read.
    is_awaited: bool,
    /// Kept free for the picture before anything else is drawn.
    place: egui::layers::ShapeIdx,
    fill: Color32,
    strength: f32,
}

impl StepGround
{
    /// Before the words are laid out. The picture is drawn at the end, when their place is
    /// known, and lies behind them all the same.
    pub(super) fn begin(ui: &egui::Ui, art: Option<Arc<GameArt>>, is_awaited: bool, fill: Color32) -> Self
    {
        let strength = ui.ctx().animate_bool_with_time(ui.id().with("art"), art.is_some(), time_for(ui.ctx(), APPEARING));
        return Self { art, is_awaited, place: ui.painter().add(Shape::Noop), fill, strength };
    }

    /// The name of the game as it is drawn on its box. It has the whole room to itself, also
    /// while it is being read: the words beside it stay where they are. Returns whether
    /// there is one.
    pub(super) fn show_name(&self, ui: &mut egui::Ui, room: Vec2) -> bool
    {
        let name = self.art.as_ref().and_then(|art| return art.name_size(room).map(|size| return (art, size)));
        if name.is_none() && !self.is_awaited
        {
            return false;
        }
        let (place, sign) = ui.allocate_exact_size(room, egui::Sense::hover());
        sign.explained(&hints::overview::OPEN_GAME);
        return name.is_none_or(|(art, size)| return art.paint_name(ui.painter(), Rect::from_center_size(place.center(), size), self.strength));
    }

    /// Draw the picture into the card, from where the words end to where the figures begin,
    /// or without them to the end of the card.
    pub(super) fn finish(&self, ui: &egui::Ui, card: Rect, words_end: f32, figures_from: Option<f32>)
    {
        // The line around the card stays.
        let inner = card.shrink(1.0);
        let area = Rect::from_min_max(pos2(words_end.max(inner.left()), inner.top()), pos2(figures_from.map_or(inner.right(), |from| return from - BEFORE_FIGURES), inner.bottom()));
        if area.width() < LEAST_PICTURE
        {
            return;
        }
        let corner = if figures_from.is_some() { 0 } else { theme::CARD_CORNER.saturating_sub(1) };
        let corners = CornerRadius { nw: 0, sw: 0, ne: corner, se: corner };
        let Some(picture) = self.art.as_ref().and_then(|art| return art.wide_shape(area, corners, self.strength)) else
        {
            return;
        };
        let coming_out = Rect::from_min_max(area.min, pos2(area.left() + area.width() * COMING_OUT, area.bottom()));
        let clear = self.fill.gamma_multiply(0.0);
        let mut shapes = vec![picture, fade_shape(coming_out, [self.fill, clear], false)];
        if figures_from.is_some()
        {
            let end = area.right() - EDGE;
            let going_back = Rect::from_min_max(pos2(end - area.width() * GOING_BACK, area.top()), pos2(end, area.bottom()));
            shapes.push(fade_shape(going_back, [clear, self.fill], false));
            // It begins under the end of the fade, or a line would be left between the two.
            shapes.push(Shape::rect_filled(Rect::from_x_y_ranges((end - EDGE)..=(area.right() + EDGE), area.y_range()), 0.0, self.fill));
        }
        ui.painter().set(self.place, Shape::Vec(shapes));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Where the picture lies on a card, if it is on it.
    fn picture_on(card: Rect, words_end: f32, figures_from: Option<f32>, has_art: bool) -> Option<Rect>
    {
        let context = egui::Context::default();
        let art = has_art.then(|| return Arc::new(GameArt::made_up(&context)));
        let input = egui::RawInput { screen_rect: Some(card), ..Default::default() };
        let output = context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let mut ground = StepGround::begin(ui, art.clone(), false, Color32::BLACK);
                ground.strength = 1.0;
                ground.finish(ui, card, words_end, figures_from);
            });
        });
        let shapes = output.shapes.into_iter().flat_map(|clipped| {
            return match clipped.shape
            {
                Shape::Vec(shapes) => shapes,
                other => vec![other],
            };
        });
        return shapes.into_iter().find_map(|shape| {
            return match shape
            {
                Shape::Rect(rect) if rect.brush.is_some() => Some(rect.rect),
                _ => None,
            };
        });
    }

    #[test]
    fn the_picture_lies_between_the_words_and_the_figures()
    {
        let card = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 160.0));
        let between = picture_on(card, 500.0, Some(900.0), true).expect("there is room");
        assert_eq!((between.left(), between.right()), (500.0, 900.0 - BEFORE_FIGURES));
        assert!(between.top() > card.top() && between.bottom() < card.bottom(), "the line around the card is seen");
        let to_the_end = picture_on(card, 500.0, None, true).expect("there is room");
        assert_eq!(to_the_end.right(), card.right() - 1.0);
    }

    #[test]
    fn without_room_or_without_a_picture_there_is_only_the_card()
    {
        let card = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 160.0));
        assert_eq!(picture_on(card, 600.0, Some(900.0), true), None, "a strip shows nothing");
        assert_eq!(picture_on(card, 1400.0, None, true), None, "words that go on to the end");
        assert_eq!(picture_on(card, 500.0, None, false), None);
    }
}
