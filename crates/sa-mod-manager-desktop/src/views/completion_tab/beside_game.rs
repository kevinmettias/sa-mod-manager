//! What the small window beside a game shows: how far the save is, the map around the
//! player, the nearest of each kind of thing that can be done, and the story.

use eframe::egui::{self, Align, Layout};
use super::ChecklistAction;
use super::next_card::{Narrowed, nearest_of_each_kind, next_card};
use super::story_card::story_card;
use super::summary::item_totals;
use super::super::cards::CARD_GAP;
use super::super::game_facts::GameFacts;
use super::super::icons::{Icon, icon_button, icon_toggle};
use super::super::map_view::land_around::LEAST_LAND;
use super::super::progress_marks::{progress_bar, share_of};
use super::super::scroll_fade::{FadedEnds, show_faded_at};
use super::super::super::state::UiTab;
use super::super::super::theme;
use super::super::super::window::{Checklist, ChecklistGrouping, ManagerWindow, MarkerKey};
use crate::capabilities::world_map::MarkerState;

const EDGE: i8 = 12;

/// How many kinds are listed. The map names no more than these.
const KINDS: usize = 8;

/// The list keeps this much below the map, or there is no map.
const LEAST_LIST: f32 = 190.0;

/// The part of the room that the map takes.
const MAP_SHARE: f32 = 0.52;

/// How much of the room is for the map, and nothing where both would be too small.
fn room_of_map(room: f32) -> Option<f32>
{
    return (room >= LEAST_LAND + LEAST_LIST).then(|| return (room * MAP_SHARE).max(LEAST_LAND));
}

/// What the player clicked over the map.
enum HeadClick
{
    TurnAbove,
    WholeWindow,
}

impl ManagerWindow
{
    /// All that the small window shows.
    pub(crate) fn beside_game_page(&mut self, context: &egui::Context)
    {
        let page = egui::Frame::new().fill(theme::Colors::of(&context.style().visuals).window).inner_margin(egui::Margin::same(EDGE));
        egui::CentralPanel::default().frame(page).show(context, |ui| {
            ui.spacing_mut().item_spacing.y = CARD_GAP;
            let install_root = self.game_root();
            self.watch_game(context);
            self.completion.follow(context, &self.save_source, &install_root);
            if self.save_panel.policy.is_none()
            {
                // The name of the save is in that list.
                self.refresh_saves();
            }
            self.save_titles.read_wanted(context, &install_root);
            match self.beside_game_head(ui)
            {
                Some(HeadClick::TurnAbove) => self.beside_game.turn_above(context),
                Some(HeadClick::WholeWindow) => self.leave_beside_game(context, None),
                None => {}
            }
            if self.completion.checklist.is_none()
            {
                self.why_no_checklist(ui);
                return;
            }
            self.forget_what_is_done();
            if let Some(room) = room_of_map(ui.available_height())
            {
                let picked = self.beside_game.picked.clone();
                let title = picked.is_some().then_some("The way there");
                let places = picked.map_or_else(|| return self.nearest_to_do(KINDS), |picked| return vec![picked]);
                self.land_around(ui, room, title, &places);
            }
            // The list says anew what the pointer is on, for the next picture of the map.
            self.map_panel.pointed = None;
            if let Some(action) = self.what_is_near(ui)
            {
                self.act_beside_game(context, action);
            }
        });
    }

    fn beside_game_head(&self, ui: &mut egui::Ui) -> Option<HeadClick>
    {
        let mut clicked = None;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::WholeMap, "Back to the whole window (Ctrl+B)").clicked()
                    {
                        clicked = Some(HeadClick::WholeWindow);
                    }
                    let above = "Stay above the game. A game that has the whole screen for itself covers it nevertheless: let it run in a window or borderless";
                    if icon_toggle(ui, Icon::Above, above, self.beside_game.look.is_above).clicked()
                    {
                        clicked = Some(HeadClick::TurnAbove);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        self.how_far_it_is(ui);
                    });
                });
            });
            if let Some(checklist) = &self.completion.checklist
            {
                progress_bar(ui, ui.available_width(), share_done(checklist));
            }
        });
        return clicked;
    }

    /// The game's own percentage, or that of the checklist, and when it was saved.
    fn how_far_it_is(&self, ui: &mut egui::Ui)
    {
        let game = GameFacts::of(ui.ctx(), &self.inputs.game_root).name.clone();
        let Some(checklist) = &self.completion.checklist else
        {
            ui.label(theme::strong(ui, game, theme::SUBTITLE_SIZE));
            return;
        };
        let report = &checklist.report;
        let of_checklist = || return format!("{:.1}%", report.true_percent_by_item);
        let percent = report.game_percent_text().map_or_else(of_checklist, |text| return format!("{text}%"));
        ui.label(theme::strong(ui, percent, theme::TITLE_SIZE));
        let (done, total) = item_totals(report);
        let save = self.name_of_shown(&checklist.save);
        ui.add(egui::Label::new(theme::muted(ui, save.clone())).truncate()).on_hover_text(format!("{game}\n{save}\n{done} of {total} done"));
    }

    /// Without a checklist the window says why.
    fn why_no_checklist(&mut self, ui: &mut egui::Ui)
    {
        if self.package_notice(ui)
        {
            return;
        }
        if let Some(error) = self.completion.error.clone()
        {
            self.page_failure(ui, "The checklist cannot be shown", &error, false);
            return;
        }
        ui.horizontal(|ui| {
            ui.spinner();
            ui.weak("Reading the save...");
        });
    }

    /// Whoever has done what they went for is shown everything again.
    fn forget_what_is_done(&mut self)
    {
        let (Some(picked), Some(map)) = (&self.beside_game.picked, &self.map_panel.map) else
        {
            return;
        };
        if map.marker(picked).is_none_or(|marker| return marker.state == MarkerState::Done)
        {
            self.beside_game.picked = None;
        }
    }

    fn what_is_near(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let checklist = self.completion.checklist.as_ref()?;
        let narrowed = Narrowed {
            counted_only: false,
            region: None,
            character: None,
            goals: &self.completion.goals,
            picked: self.beside_game.picked.as_ref(),
        };
        let mut action = None;
        // Its bar lies over the edge of the cards, so that these are as wide as the map.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
        let area = egui::ScrollArea::vertical().id_salt("beside_game_scroll").auto_shrink([false, false]);
        show_faded_at(ui, area, FadedEnds::Both, |ui| {
            ui.spacing_mut().item_spacing.y = CARD_GAP;
            if nearest_of_each_kind(checklist, narrowed, 1).is_empty()
            {
                ui.label(theme::muted(ui, "Nothing with a known place can be done now."));
            }
            action = next_card(ui, checklist, narrowed, KINDS);
            action = story_card(ui, checklist).or(action.take());
        });
        return action;
    }

    /// Most of it is for the whole window. A place is picked here.
    fn act_beside_game(&mut self, context: &egui::Context, action: ChecklistAction)
    {
        match action
        {
            ChecklistAction::ShowOnMap { category, item } => self.beside_game.turn(MarkerKey { category, item }),
            ChecklistAction::Point(marker) => self.map_panel.pointed = Some(marker),
            ChecklistAction::ListNearest =>
            {
                self.list_nearest();
                self.leave_beside_game(context, Some(UiTab::Completion));
            }
            ChecklistAction::List(filter) =>
            {
                self.completion.list_all_of(filter, ChecklistGrouping::Category);
                self.leave_beside_game(context, Some(UiTab::Completion));
            }
            ChecklistAction::PlanRoute =>
            {
                let has_story = self.completion.checklist.as_ref().is_some_and(|checklist| return checklist.report.story.is_some());
                self.plan_route_through_the_rest(has_story);
            }
            _ => {}
        }
    }
}

fn share_done(checklist: &Checklist) -> f32
{
    let report = &checklist.report;
    return match report.game_percent.as_ref().and_then(|percent| return percent.as_f64())
    {
        // cast: allow a share needs no more precision than f32
        Some(percent) => (percent / 100.0) as f32,
        None =>
        {
            let (done, total) = item_totals(report);
            share_of(done, total)
        }
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_low_window_has_the_list_and_no_map()
    {
        assert_eq!(room_of_map(LEAST_LAND + LEAST_LIST - 1.0), None);
        assert_eq!(room_of_map(LEAST_LAND + LEAST_LIST), Some(LEAST_LAND));
        assert_eq!(room_of_map(1000.0), Some(520.0));
    }
}
