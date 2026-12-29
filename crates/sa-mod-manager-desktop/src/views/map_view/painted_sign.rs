//! What is only painted on something larger, such as a word on the map or a bar of a
//! chart, is no part of the window by itself. What there is to say about it is said by the
//! whole, beside the sign that the pointer is on. A click, a drag and the wheel stay with
//! the whole.

use eframe::egui::{self, Pos2, Rect, Vec2};
use std::hash::Hash;
use super::super::hint::{Explained, Hint, Said};

/// So much around the pointer is left free by a hint about the place it is on.
const AROUND_POINTER: f32 = 24.0;

/// A sign that the pointer is on: the room it takes, and what is said about it.
pub(super) struct PaintedSign
{
    room: Rect,
    said: Said<'static>,
}

impl PaintedSign
{
    pub(super) fn new(room: Rect, said: impl Into<Said<'static>>) -> Self
    {
        return Self { room, said: said.into() };
    }

    /// The first of these rooms that the pointer is in, with what holds for all of them.
    pub(super) fn among(mut rooms: impl Iterator<Item = Rect>, pointer: Pos2, hint: &'static Hint) -> Option<Self>
    {
        return rooms.find(|room| return room.contains(pointer)).map(|room| return Self::new(room, hint));
    }

    /// Say it. `whole` is what the sign is painted on.
    pub(super) fn explain(self, whole: &egui::Response)
    {
        part_of(whole, self.said.name(), self.room).explained(self.said);
    }
}

/// The whole as if it were only the part of it in this room. `which` tells the parts apart:
/// each has a hint of its own.
fn part_of(whole: &egui::Response, which: impl Hash, room: Rect) -> egui::Response
{
    let mut part = whole.clone();
    part.id = whole.id.with(which);
    part.rect = room;
    return part;
}

/// The same for the place under the pointer, where a hint goes along with it.
pub(super) fn at_pointer(whole: &egui::Response, which: impl Hash) -> egui::Response
{
    let pointer = whole.hover_pos().unwrap_or(whole.rect.center());
    let mut room = Rect::from_center_size(pointer, Vec2::splat(AROUND_POINTER));
    // The hint begins where the pointer is.
    room.min.x = pointer.x;
    return part_of(whole, which, room);
}

/// A hint under the first of some lines, with the others as what holds here.
pub(super) fn said_in_lines(hint: &'static Hint, lines: &str) -> Said<'static>
{
    let (name, rest) = lines.split_once('\n').unwrap_or((lines, ""));
    return Said::from(hint).named(name.to_string()).now(rest.to_string());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::hints;
    use super::super::super::shown_words::shown_words;

    #[test]
    fn a_sign_that_the_pointer_is_on_explains_itself()
    {
        let rooms = [0.0, 40.0].map(|left| return Rect::from_min_size(egui::pos2(left, 0.0), Vec2::splat(20.0)));
        let at = |left: f32| return PaintedSign::among(rooms.into_iter(), egui::pos2(left, 10.0), &hints::map::ROUTE_LINE);
        assert_eq!(at(50.0).map(|sign| return sign.room), rooms.last().copied());
        assert!(at(30.0).is_none(), "between the two");
        let words = shown_words(|context| {
            context.style_mut(|style| style.interaction.tooltip_delay = 0.0);
            egui::CentralPanel::default().show(context, |ui| {
                let whole = ui.label("the map");
                PaintedSign::new(whole.rect, &hints::map::ROUTE_LINE).explain(&whole);
            });
        });
        assert_eq!(words, "the map", "nothing is said while the pointer is elsewhere");
    }

    #[test]
    fn the_first_line_is_the_name_and_the_rest_is_said_too()
    {
        assert_eq!(said_in_lines(&hints::map::OWN_PIN, "Garage\nBring the red car"), Said::from(&hints::map::OWN_PIN).named("Garage").now("Bring the red car"));
        assert_eq!(said_in_lines(&hints::map::OWN_PIN, "Garage"), Said::from(&hints::map::OWN_PIN).named("Garage"));
    }
}
