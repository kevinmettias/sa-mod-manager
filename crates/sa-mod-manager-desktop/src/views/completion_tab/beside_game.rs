//! What the small window beside a game shows: how far the save is, the map around the
//! player, the nearest of each kind of thing that can be done, and the story.

use eframe::egui::{self, Align, Layout};
use super::ChecklistAction;
use super::list_outline::next_outline;
use super::next_card::{Narrowed, nearest_of_each_kind, next_card};
use super::route_card::PlannedWay;
use super::story_card::story_card;
use super::summary::item_totals;
use super::super::cards::{CARD_GAP, card};
use super::super::game_facts::GameFacts;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, icon_button, icon_toggle};
use super::super::map_view::land_around::{LEAST_LAND, LandCard};
use super::super::map_view::pickup_note::{NoteClick, note_lines};
use super::super::progress_marks::{progress_bar, share_of};
use super::super::save_picker::told_beside;
use super::super::scroll_fade::{FadedEnds, show_faded_at};
use super::super::super::state::UiTab;
use super::super::super::theme;
use super::super::super::window::{Checklist, ChecklistGrouping, ManagerWindow, MarkerKey};
use super::super::page_parts::thousands;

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
    Phone,
}

impl ManagerWindow
{
    /// What the running game has that no save has yet: the last of it, and where the next one
    /// of its kind is. It takes its room from the list, which scrolls, and not from the map.
    fn just_picked_up(&mut self, ui: &mut egui::Ui)
    {
        let Some(map) = self.map_panel.map.clone() else
        {
            return;
        };
        self.map_panel.pose_pickup(&map);
        let Some(changes) = self.map_panel.changes.take() else
        {
            return;
        };
        if !changes.is_unsaved || changes.latest(&map).is_empty()
        {
            self.map_panel.changes = Some(changes);
            return;
        }
        let (click, next) = card(ui, |ui| return note_lines(ui, &map, &changes, false));
        self.map_panel.changes = Some(changes).filter(|_| return click != Some(NoteClick::Close));
        if let Some(marker) = next.and_then(|index| return map.model.markers.get(index))
        {
            self.turn_way_to(&MarkerKey::of(marker));
        }
    }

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
                Some(HeadClick::Phone) => self.phone_map.is_card_open = !self.phone_map.is_card_open,
                None => {}
            }
            if self.completion.checklist.is_none() && self.why_no_checklist(ui)
            {
                return;
            }
            if let Some(room) = room_of_map(ui.available_height())
            {
                let title = self.title_of_way();
                // Somebody on the way to a place looks for nothing else.
                let places = if title.is_some() { Vec::new() } else { self.nearest_to_do(KINDS) };
                self.land_around(ui, LandCard { room, title, places: &places, has_stops_beside: true });
            }
            self.just_picked_up(ui);
            // The list says anew what the pointer is on, for the next picture of the map.
            self.map_panel.pointed = None;
            if self.completion.checklist.is_none()
            {
                next_outline(ui, KINDS);
                return;
            }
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
                    if icon_button(ui, Icon::WholeMap, &hints::map::WHOLE_WINDOW).clicked()
                    {
                        clicked = Some(HeadClick::WholeWindow);
                    }
                    let is_above = self.beside_game.look.is_above;
                    let now = if is_above { "It stays above the game." } else { "A click into the game covers this window." };
                    if icon_toggle(ui, Icon::Above, hints::map::STAY_ABOVE.now(now), is_above).clicked()
                    {
                        clicked = Some(HeadClick::TurnAbove);
                    }
                    let is_on = self.phone_map.is_on();
                    let now = if is_on { "It is switched on." } else { "It is switched off." };
                    if icon_toggle(ui, Icon::Phone, hints::map::ON_A_PHONE.now(now), is_on).clicked()
                    {
                        clicked = Some(HeadClick::Phone);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        self.how_far_it_is(ui);
                    });
                });
            });
            if self.completion.checklist.is_some() || self.completion.is_loading()
            {
                progress_bar(ui, ui.available_width(), self.completion.checklist.as_ref().map_or(0.0, share_done)).explained(&hints::map::HOW_FAR_BAR);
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
            ui.label(theme::strong(ui, game, theme::SUBTITLE_SIZE)).explained(hints::map::HOW_FAR.refused("No save has been read yet."));
            return;
        };
        let report = &checklist.report;
        let of_checklist = || return format!("{:.1}%", report.true_percent_by_item);
        let percent = report.game_percent_text().map_or_else(of_checklist, |text| return format!("{text}%"));
        let (done, total) = item_totals(report);
        let of_all = format!("{} of {} things on the checklist are done.", thousands(done), thousands(total));
        ui.label(theme::strong(ui, percent, theme::TITLE_SIZE)).explained(hints::map::HOW_FAR.now(of_all));
        // What would be lost now goes before the name of the save.
        if let Some(beside) = checklist.beside
        {
            let words = egui::RichText::new(told_beside(beside)).size(theme::SMALL_SIZE).color(theme::ink(ui, theme::colors(ui).accent));
            ui.label(words).explained(&hints::saves::COUNTED_ALONG);
        }
        let save = self.name_of_shown(&checklist.save);
        let whole = format!("{save}, of {game}.");
        ui.add(egui::Label::new(theme::muted(ui, save)).truncate()).explained(hints::map::SHOWN_SAVE.now(whole));
    }

    /// Without a checklist the window says why, unless the save is still being read.
    fn why_no_checklist(&mut self, ui: &mut egui::Ui) -> bool
    {
        if self.package_notice(ui)
        {
            return true;
        }
        if let Some(error) = self.completion.error.clone()
        {
            self.page_failure(ui, "The checklist cannot be shown", &error, false);
            return true;
        }
        return false;
    }

    fn what_is_near(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let checklist = self.completion.checklist.as_ref()?;
        let narrowed = Narrowed {
            counted_only: false,
            region: None,
            character: None,
            goals: &self.completion.goals,
            way: PlannedWay::of(&self.map_panel),
        };
        let mut action = None;
        // Its bar lies over the edge of the cards, so that these are as wide as the map.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
        let area = egui::ScrollArea::vertical().id_salt("beside_game_scroll").auto_shrink([false, false]);
        show_faded_at(ui, area, FadedEnds::Both, |ui| {
            ui.spacing_mut().item_spacing.y = CARD_GAP;
            if nearest_of_each_kind(checklist, narrowed, 1).is_empty()
            {
                ui.label(theme::muted(ui, "Nothing with a known place can be done now.")).explained(&hints::map::NOTHING_NEAR);
            }
            action = next_card(ui, checklist, narrowed, KINDS);
            action = story_card(ui, checklist).or(action.take());
        });
        return action;
    }

    /// What only the whole window can show opens it. A place is one to go to here.
    fn act_beside_game(&mut self, context: &egui::Context, action: ChecklistAction)
    {
        match action
        {
            ChecklistAction::ShowOnMap { category, item } => self.turn_way_to(&MarkerKey { category, item }),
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
            ChecklistAction::ListMissions =>
            {
                self.list_missions();
                self.leave_beside_game(context, Some(UiTab::Completion));
            }
            ChecklistAction::PlanRoute(wish) => self.plan_wished_route(wish, None, None),
            ChecklistAction::StepRoute(forward) => self.step_route(forward),
            ChecklistAction::TakeTime(minutes) => self.take_route_time(minutes),
            ChecklistAction::EndRoute => self.end_route(),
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
