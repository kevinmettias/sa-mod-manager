//! What stands above the items of a list: its name, what can be done with all of
//! them, and what is to be known of their category.

use eframe::egui::{self, text::LayoutJob};
use crate::capabilities::progress::{Availability, Facts};
use crate::capabilities::world_map::MarkerState;
use super::{ChecklistAction, Checklist, sign_of_list};
use super::group_cards::list_tile;
use super::item_cell::{Marking, items_to_mark};
use super::listing::{ItemGroup, ListedItem, MapPart};
use super::route_wish::{BesideRoute, RouteWish};
use super::super::super::theme;
use super::super::chips::Chip;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::compact_text::as_sentence;
use super::super::found_words::with_found;
use super::super::page_parts::thousands;
use super::super::hint::{Explained, Hint};
use super::super::hints;

/// The room that the button to the map takes with the cross and a route beside it, and
/// each button that marks everything. With less only the first has words.
const MAP_BUTTON_ROOM: f32 = 330.0;
const MARK_BUTTON_ROOM: f32 = 160.0;
/// With less than this the button to the map has none either.
const FIRST_WORDS_ROOM: f32 = 285.0;

/// Whether something is for sale at this point of the story.
fn can_be_bought_now(item: &ListedItem) -> bool
{
    return item.state != MarkerState::Done && item.standing.as_ref().is_some_and(|standing| return matches!(standing.availability, Availability::Now { .. }));
}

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
    /// What holds for all that is still to be done in it.
    pub(super) shared: &'a Facts,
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
            let shown = ui.label(with_found(name, self.search, theme::ink(ui, colors.accent)));
            shown.explained(hints::completion::LIST_NAME.named(group.name.as_str()).now(as_sentence(&group.left_in_words())));
            let count = group.items.len();
            let listed = if count > group.drawn { format!("{} of {} listed", thousands(group.drawn), thousands(count)) } else { format!("{} listed", thousands(count)) };
            let shown = ui.label(theme::muted(ui, listed.as_str()));
            shown.explained(hints::completion::LISTED.named(listed));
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
                let hint = &hints::completion::GOAL;
                let now = if group.is_goal { "This is one of your goals" } else { "" };
                if Chip::new(hint.name, group.is_goal).icon(icon).show(ui).explained(hint.now(now)).clicked()
                {
                    action = Some(ChecklistAction::Goal(group.key.clone()));
                }
                // What it is comes before how it is listed.
                if is_offered || self.has_numbers.is_some()
                {
                    ui.separator();
                }
            }
            if is_offered
            {
                let hint = &hints::completion::NEAREST_FIRST;
                let now = if self.is_nearest_first { "Every list begins with what is nearest" } else { "The lists have their usual order" };
                if Chip::new(hint.name, self.is_nearest_first).icon(Icon::Locate).show(ui).explained(hint.now(now)).clicked()
                {
                    action = Some(ChecklistAction::NearestFirst(!self.is_nearest_first));
                }
            }
            if let Some(is_board) = self.has_numbers
            {
                let hint = &hints::completion::BY_NUMBER;
                let now = if is_board { "The numbers are tiles on a board" } else { "Each number has a line of its own" };
                if Chip::new(hint.name, is_board).icon(Icon::Library).show(ui).explained(hint.now(now)).clicked()
                {
                    action = Some(ChecklistAction::ByNumber(!is_board));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if matches!(head, ListHead::BelowItsCard) && icon_button(ui, Icon::Close, &hints::completion::CLOSE_LIST).clicked()
                {
                    action = Some(ChecklistAction::Toggle(group.key.clone()));
                }
                action = self.buttons(ui).or(action.take());
            });
        });
        self.about_the_category(ui);
        if let Some(words) = self.shared.in_words()
        {
            ui.label(theme::muted(ui, words)).explained(&hints::completion::SHARED);
        }
        return action;
    }

    /// The buttons for all of the list, from the right.
    fn buttons(&self, ui: &mut egui::Ui) -> Option<ChecklistAction>
    {
        let Self { checklist, group, listed, .. } = self;
        let mut action = None;
        let both: [(&'static Hint, Icon, bool); 2] =
            [(&hints::completion::MARK_ALL_DONE, Icon::Check, true), (&hints::completion::MARK_ALL_NOT_DONE, Icon::Undo, false)];
        let offers = both
            .map(|(hint, icon, done)| return (hint, icon, done, items_to_mark(listed, done)))
            .into_iter()
            .filter(|(_, _, _, items)| return group.category.is_some() && !items.is_empty())
            .collect::<Vec<_>>();
        // cast: allow two at the most
        let is_wide = ui.available_width() >= MAP_BUTTON_ROOM + MARK_BUTTON_ROOM * offers.len() as f32;
        let has_words = ui.available_width() >= FIRST_WORDS_ROOM;
        let to_the_map = |ui: &mut egui::Ui, hint: &'static Hint| {
            return if has_words { labeled_button(ui, Icon::Map, hint.name, Weight::Plain).explained(hint) } else { icon_button(ui, Icon::Map, hint) };
        };
        let mapped = group.category.and_then(|category| return checklist.report.categories.get(category));
        if let Some(category) = mapped.filter(|category| return (checklist.mapped.contains(&category.id) || checklist.venues.has_category(&category.id)) && !group.items.is_empty())
        {
            if to_the_map(ui, &hints::completion::MAP_OF_CATEGORY).clicked()
            {
                action = Some(ChecklistAction::ShowCategoriesOnMap(vec![category.id.clone()]));
            }
        }
        let is_there = |item: &ListedItem| return checklist.mapped.contains(&item.category_id) && item.place.is_some();
        if let Some(part) = group.on_the_map().filter(|_| return group.items.iter().any(is_there))
        {
            let hint = match &part
            {
                MapPart::District(_) => &hints::completion::MAP_OF_DISTRICT,
                MapPart::Person(_) => &hints::completion::MAP_OF_PERSON,
            };
            if to_the_map(ui, hint).clicked()
            {
                action = Some(ChecklistAction::ShowPartOnMap(part));
            }
        }
        let beside = mapped.map(|category| return BesideRoute::Categories(vec![category.id.clone()])).or(group.on_the_map().map(BesideRoute::Part));
        if let Some(wish) = RouteWish::through(&checklist.mapped, group.items.iter(), beside.unwrap_or(BesideRoute::Everything))
        {
            let hint = &hints::completion::ROUTE_THROUGH_LIST;
            let button = if is_wide { labeled_button(ui, Icon::Route, hint.name, Weight::Plain).explained(hint) } else { icon_button(ui, Icon::Route, hint) };
            if button.clicked()
            {
                action = Some(ChecklistAction::PlanRoute(wish));
            }
        }
        let sold = mapped.filter(|category| return checklist.venues.has_category(&category.id) && group.items.iter().any(can_be_bought_now));
        if let Some(category) = sold
        {
            let hint = &hints::completion::ROUTE_THROUGH_SHOPS;
            let button = if is_wide { labeled_button(ui, Icon::Route, hint.name, Weight::Plain).explained(hint) } else { icon_button(ui, Icon::Route, hint) };
            if button.clicked()
            {
                action = Some(ChecklistAction::PlanShopping(category.id.clone()));
            }
        }
        for (hint, icon, done, items) in offers
        {
            let said = hint.now(match items.len()
            {
                1 => "1 item listed here would change".to_string(),
                count => format!("{} items listed here would change", thousands(count)),
            });
            let button = if is_wide { labeled_button(ui, icon, hint.name, Weight::Plain).explained(said) } else { icon_button(ui, icon, said) };
            if button.clicked()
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
            ui.weak(format!("Not listed one by one: {reason}.")).explained(&hints::completion::NOT_ONE_BY_ONE);
        }
        if let Some(reason) = &report.not_counted
        {
            ui.horizontal(|ui| {
                let sign = Icon::Warning.show(ui, 15.0, theme::colors(ui).warning);
                let words = ui.label(theme::muted(ui, as_sentence(reason)));
                sign.union(words).explained(&hints::completion::NOT_COUNTED);
            });
        }
        if let Some(gain) = &self.group.gain
        {
            ui.label(theme::muted(ui, as_sentence(&gain.in_words()))).explained(&hints::completion::GAIN);
        }
        if let Some(list) = checklist.report.story.as_ref().and_then(|story| return story.shopping_list(&report.id))
        {
            ui.label(theme::muted(ui, as_sentence(&list.in_words()))).explained(&hints::completion::SHOPPING);
        }
    }
}
