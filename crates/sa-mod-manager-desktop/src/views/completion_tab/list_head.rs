//! What stands above the items of a list: its name, what can be done with all of
//! them, and what is to be known of their category.

use eframe::egui::{self, text::LayoutJob};
use super::{ChecklistAction, Checklist, sign_of_list};
use super::group_cards::{GOAL_WORDS, list_tile};
use super::item_cell::{Marking, items_to_mark};
use super::listing::{ItemGroup, ListedItem, MapPart};
use super::route_wish::{BesideRoute, RouteWish};
use super::super::super::theme;
use super::super::chips::Chip;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::compact_text::as_sentence;
use super::super::found_words::with_found;

/// The room that the button to the map takes with the cross and a route beside it, and
/// each button that marks everything. With less only the first has words.
const MAP_BUTTON_ROOM: f32 = 330.0;
const MARK_BUTTON_ROOM: f32 = 160.0;
/// With less than this the button to the map has none either.
const FIRST_WORDS_ROOM: f32 = 285.0;

/// How the list of a group stands on the page.
pub(super) enum ListHead<'t>
{
    /// Below the card that opened it.
    BelowItsCard,
    /// Without a card, so that it can not be closed. `has_order` says whether a list above it
    /// has the switch for the nearest first, which holds for all of them.
    Alone { has_order: &'t mut bool },
}

/// The head of the list of one group.
pub(super) struct HeadOf<'a>
{
    pub(super) checklist: &'a Checklist,
    pub(super) group: &'a ItemGroup,
    pub(super) listed: &'a [(&'a ListedItem, Marking<'a>)],
    /// Every list begins with what lies nearest.
    pub(super) is_nearest_first: bool,
    /// Whether they stand on a board; none for a list whose items have names.
    pub(super) has_numbers: Option<bool>,
    /// What was searched for: it stands out in the name of the list.
    pub(super) search: &'a str,
}

impl HeadOf<'_>
{
    pub(super) fn show(&self, ui: &mut egui::Ui, mut head: ListHead<'_>) -> Option<ChecklistAction>
    {
        let Self { checklist, group, .. } = self;
        let mut action = None;
        ui.horizontal(|ui| {
            if matches!(head, ListHead::Alone { .. })
            {
                list_tile(ui, &sign_of_list(ui.ctx(), checklist, group));
            }
            let colors = theme::colors(ui);
            let name = LayoutJob::simple_singleline(group.name.clone(), theme::strong_font(ui.style(), theme::SUBTITLE_SIZE), colors.text);
            ui.label(with_found(name, self.search, theme::ink(ui, colors.accent)));
            let count = group.items.len();
            let listed = if count > group.drawn { format!("{} of {count} listed", group.drawn) } else { format!("{count} listed") };
            ui.label(theme::muted(ui, listed));
            let can_choose = !group.is_by_distance() && group.can_stand_by_distance();
            let is_offered = can_choose && match &mut head
            {
                ListHead::BelowItsCard => true,
                ListHead::Alone { has_order } => !std::mem::replace(*has_order, true),
            };
            if group.category.is_some()
            {
                ui.add_space(4.0);
                let icon = if group.is_goal { Icon::StarFilled } else { Icon::Star };
                if Chip::new("Goal", group.is_goal).icon(icon).show(ui).on_hover_text(GOAL_WORDS).clicked()
                {
                    action = Some(ChecklistAction::Goal(group.key.clone()));
                }
            }
            if is_offered
            {
                let chip = Chip::new("Nearest first", self.is_nearest_first).icon(Icon::Locate).show(ui);
                if chip.on_hover_text("Begin every list with what lies nearest to you, and say how far it is").clicked()
                {
                    action = Some(ChecklistAction::NearestFirst(!self.is_nearest_first));
                }
            }
            if let Some(is_board) = self.has_numbers
            {
                let chip = Chip::new("By number", is_board).icon(Icon::Library).show(ui);
                if chip.on_hover_text("A board with a tile for each number, or else a line for each of them").clicked()
                {
                    action = Some(ChecklistAction::ByNumber(!is_board));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if matches!(head, ListHead::BelowItsCard) && icon_button(ui, Icon::Close, "Close this list").clicked()
                {
                    action = Some(ChecklistAction::Toggle(group.key.clone()));
                }
                action = self.buttons(ui).or(action.take());
            });
        });
        self.about_the_category(ui);
        return action;
    }

    /// The buttons for all of the list, from the right.
    fn buttons(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let Self { checklist, group, listed, .. } = self;
        let mut action = None;
        let offers = [("Mark all done", Icon::Check, true), ("Mark all not done", Icon::Undo, false)]
            .map(|(text, icon, done)| return (text, icon, done, items_to_mark(listed, done)))
            .into_iter()
            .filter(|(_, _, _, items)| return group.category.is_some() && !items.is_empty())
            .collect::<Vec<_>>();
        // cast: allow two at the most
        let is_wide = ui.available_width() >= MAP_BUTTON_ROOM + MARK_BUTTON_ROOM * offers.len() as f32;
        let has_words = ui.available_width() >= FIRST_WORDS_ROOM;
        let to_the_map = |ui: &mut egui::Ui| {
            return if has_words { labeled_button(ui, Icon::Map, "Show on the map", Weight::Plain) } else { icon_button(ui, Icon::Map, "Show on the map") };
        };
        let mapped = group.category.and_then(|category| return checklist.report.categories.get(category));
        if let Some(category) = mapped.filter(|category| return checklist.mapped.contains(&category.id) && !group.items.is_empty())
        {
            if to_the_map(ui).on_hover_text("Open the map with only this category").clicked()
            {
                action = Some(ChecklistAction::ShowCategoriesOnMap(vec![category.id.clone()]));
            }
        }
        let is_there = |item: &ListedItem| return checklist.mapped.contains(&item.category_id) && item.place.is_some();
        if let Some(part) = group.on_the_map().filter(|_| return group.items.iter().any(is_there))
        {
            let hint = match &part
            {
                MapPart::District(_) => "Open the map at this district",
                MapPart::Person(_) => "Open the map with only what this person gives",
            };
            if to_the_map(ui).on_hover_text(hint).clicked()
            {
                action = Some(ChecklistAction::ShowPartOnMap(part));
            }
        }
        let beside = mapped.map(|category| return BesideRoute::Categories(vec![category.id.clone()])).or(group.on_the_map().map(BesideRoute::Part));
        if let Some(wish) = RouteWish::through(&checklist.mapped, group.items.iter(), beside.unwrap_or(BesideRoute::Everything))
        {
            let button = if is_wide { labeled_button(ui, Icon::Route, "Plan a route", Weight::Plain) } else { icon_button(ui, Icon::Route, "Plan a route") };
            if button.on_hover_text("Open the map with a way through what is listed here and can be done now").clicked()
            {
                action = Some(ChecklistAction::PlanRoute(wish));
            }
        }
        for (text, icon, done, items) in offers
        {
            let reach = match items.len()
            {
                1 => "The 1 item listed here that this would change".to_string(),
                count => format!("The {count} items listed here that this would change"),
            };
            let button = if is_wide { labeled_button(ui, icon, text, Weight::Plain) } else { icon_button(ui, icon, text) };
            if button.on_hover_text(reach).clicked()
            {
                action = Some(ChecklistAction::WantAll { items, done });
            }
        }
        return action;
    }

    /// What is to be known of the category.
    fn about_the_category(&self, ui: &mut egui::Ui)
    {
        let checklist = self.checklist;
        let Some(report) = self.group.category.and_then(|category| return checklist.report.categories.get(category)) else
        {
            return;
        };
        if let Some(reason) = &report.unknown_reason
        {
            ui.weak(format!("Not listed one by one: {reason}."));
        }
        if let Some(reason) = &report.not_counted
        {
            ui.horizontal(|ui| {
                Icon::Warning.show(ui, 15.0, theme::colors(ui).warning);
                ui.label(theme::muted(ui, as_sentence(reason)));
            });
        }
        if let Some(gain) = &self.group.gain
        {
            ui.label(theme::muted(ui, as_sentence(&gain.in_words())));
        }
        if let Some(list) = checklist.report.story.as_ref().and_then(|story| return story.shopping_list(&report.id))
        {
            ui.label(theme::muted(ui, as_sentence(&list.in_words())));
        }
    }
}
