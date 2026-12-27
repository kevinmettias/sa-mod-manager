//! Bringing the list of a card that was just opened into view: a card at the foot
//! of the window opens below it, where nobody sees that something happened.

use eframe::egui::{self, Rangef, Rect};
use super::super::cards::CARD_GAP;

/// What of an opened list is brought into view, in a window with so much room. Its
/// card stays in view above it, unless other lists of the same row stand between
/// them, and a list that is longer than the room shows its beginning.
fn wanted_span(cards: Rangef, list: Rangef, room: f32) -> Rangef
{
    let is_next_to_cards = list.min - cards.max < CARD_GAP * 2.0;
    let top = if is_next_to_cards { cards.min } else { list.min };
    return Rangef::new(top, list.max.min(top + room));
}

/// Scroll as little as it takes to see the list, and not at all where it is in view.
pub(super) fn bring_into_view(ui: &egui::Ui, cards: Rangef, list: Rangef)
{
    let seen = ui.clip_rect();
    let span = wanted_span(cards, list, seen.height() - CARD_GAP * 2.0);
    ui.scroll_to_rect(Rect::from_x_y_ranges(seen.x_range(), span), None);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn an_opened_list_is_seen_with_its_card_and_from_its_beginning()
    {
        let cards = Rangef::new(600.0, 678.0);
        assert_eq!(wanted_span(cards, Rangef::new(688.0, 900.0), 500.0), Rangef::new(600.0, 900.0), "all of it");
        assert_eq!(wanted_span(cards, Rangef::new(688.0, 2000.0), 500.0), Rangef::new(600.0, 1100.0), "as much as there is room for");
        assert_eq!(wanted_span(cards, Rangef::new(1200.0, 2000.0), 500.0), Rangef::new(1200.0, 1700.0), "below another list");
    }
}
