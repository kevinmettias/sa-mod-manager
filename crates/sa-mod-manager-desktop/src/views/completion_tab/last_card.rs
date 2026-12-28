//! Below which of the two columns beside the checklist the last card stands. The
//! one with what changed and the story is often longer than the window, while the
//! other ends early.

use eframe::egui;
use super::super::cards::CARD_GAP;
use super::super::super::window::SaveLabel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Column
{
    /// The figures of the save, what changed and the story.
    #[default]
    Figures,
    /// What to do next.
    Next,
}

/// How high the columns were in the last frame, and where the card went.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LastCard
{
    column: Column,
    /// Of each column without the card.
    figures: f32,
    next: f32,
    card: f32,
    /// The save and the size of the page it was decided for.
    page: Option<egui::Id>,
    /// Somebody clicked on the page: from then on nothing moves by itself.
    is_kept: bool,
}

impl LastCard
{
    /// Where the card stands in this frame, by what the last one measured.
    pub(super) fn of(ui: &egui::Ui, save: &SaveLabel) -> Self
    {
        let room = ui.available_size();
        let page = egui::Id::new((&save.path, room.x.round() as i64, room.y.round() as i64));
        let known: Self = ui.data(|data| return data.get_temp(Self::id())).unwrap_or_default();
        let is_clicked = ui.input(|input| {
            let place = input.pointer.interact_pos();
            return input.pointer.any_pressed() && place.is_some_and(|place| return ui.max_rect().contains(place));
        });
        return known.settled(page, room.y, is_clicked);
    }

    fn id() -> egui::Id
    {
        return egui::Id::new("completion_last_card");
    }

    fn settled(self, page: egui::Id, height: f32, is_clicked: bool) -> Self
    {
        let is_kept = is_clicked || (self.is_kept && self.page == Some(page));
        let column = if is_kept { self.column } else { self.better(height) };
        return Self { column, page: Some(page), is_kept, ..self };
    }

    /// The first column where the whole card is in sight there, else the shorter one.
    fn better(&self, height: f32) -> Column
    {
        let is_in_sight = self.figures + CARD_GAP + self.card <= height;
        return if is_in_sight || self.figures <= self.next { Column::Figures } else { Column::Next };
    }

    /// Draw the card if this is its column. `ui` holds the rest of the column.
    pub(super) fn show_in(&mut self, ui: &mut egui::Ui, column: Column, draw: impl FnOnce(&mut egui::Ui))
    {
        let before = ui.min_rect().height();
        match column
        {
            Column::Figures => self.figures = before,
            Column::Next => self.next = before,
        }
        if self.column == column
        {
            draw(ui);
            self.card = (ui.min_rect().height() - before - CARD_GAP).max(0.0);
        }
    }

    pub(super) fn keep(self, ui: &egui::Ui)
    {
        ui.data_mut(|data| data.insert_temp(Self::id(), self));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn measured(figures: f32, next: f32) -> LastCard
    {
        return LastCard { figures, next, card: 300.0, ..Default::default() };
    }

    #[test]
    fn the_card_goes_where_there_is_room_for_it()
    {
        let page = egui::Id::new("a");
        let column = |figures: f32, next: f32| return measured(figures, next).settled(page, 1300.0, false).column;
        assert_eq!(column(900.0, 700.0), Column::Figures, "in sight at its usual place");
        assert_eq!(column(1200.0, 1000.0), Column::Next, "the other column ends earlier");
        assert_eq!(column(1200.0, 1250.0), Column::Figures);
        assert_eq!(LastCard::default().settled(page, 1300.0, false).column, Column::Figures, "nothing is measured yet");
    }

    #[test]
    fn after_a_click_it_stays_until_the_page_is_another()
    {
        let (page, other) = (egui::Id::new("a"), egui::Id::new("b"));
        let clicked = measured(900.0, 700.0).settled(page, 1300.0, true);
        let grown = LastCard { figures: 1250.0, ..clicked };
        assert_eq!(grown.settled(page, 1300.0, false).column, Column::Figures, "a list was opened above it");
        assert_eq!(grown.settled(other, 1300.0, false).column, Column::Next, "another save or size");
    }
}
