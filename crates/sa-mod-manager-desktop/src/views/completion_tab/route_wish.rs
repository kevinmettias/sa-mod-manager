//! What a route from the checklist is to lead through: everything that can be done now,
//! the goals, one kind of thing, or what a list has.

use eframe::egui;
use std::collections::BTreeSet;
use super::item_row::{ItemRow, sign_of_item};
use super::listing::{ListedItem, MapPart};
use super::next_card::NextItem;
use super::sections::When;
use super::super::hint::{Explained, Said};
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, ManagerWindow, MarkerKey};
use crate::capabilities::world_map::MarkerState;

const MENU: &str = "route_wish_menu";
const MENU_WIDTH: f32 = 270.0;
const TALLEST_MENU: f32 = 380.0;

/// What the map shows beside a route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BesideRoute
{
    Everything,
    Region(String),
    /// These categories alone.
    Categories(Vec<String>),
    Part(MapPart),
}

/// A route that somebody asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RouteWish
{
    pub(super) beside: BesideRoute,
    /// Where it leads to. What cannot be done yet, or lies in a closed area, is left
    /// out when it is planned.
    pub(super) places: Vec<MarkerKey>,
}

impl RouteWish
{
    /// A route through what is missing of these items; nothing when none of them has a place.
    pub(super) fn through<'i>(mapped: &BTreeSet<String>, items: impl Iterator<Item = &'i ListedItem>, beside: BesideRoute) -> Option<Self>
    {
        let is_open = |item: &&ListedItem| return item.state != MarkerState::Done && item.place.is_some() && mapped.contains(&item.category_id);
        let places: Vec<MarkerKey> = items.filter(is_open).map(ListedItem::key).collect();
        return (!places.is_empty()).then_some(Self { beside, places });
    }
}

/// The region the player is in, as far as the nearest thing tells, and how much there is
/// to do in it; nothing where that is all of it.
fn region_around(nearest: &[ListedItem]) -> Option<(&str, usize)>
{
    let region_of = |item: &ListedItem| return item.place.as_ref().and_then(|place| return place.region.clone());
    let first = nearest.first()?.place.as_ref()?;
    // Without a distance the first one is not the nearest.
    first.distance?;
    let around = first.region.as_deref()?;
    let count = nearest.iter().filter(|item| return region_of(item).as_deref() == Some(around)).count();
    return (count < nearest.len()).then_some((around, count));
}

/// The button that offers a route through all of `nearest`, through the goals among
/// them, or through one kind.
pub(super) fn route_menu(ui: &mut egui::Ui, checklist: &Checklist, (nearest, kinds): (&[ListedItem], &[NextItem<'_>]), is_whole: bool) -> Option<RouteWish>
{
    let button = labeled_button(ui, Icon::Route, if is_whole { "Plan a route" } else { "Route" }, Weight::Plain);
    let menu = egui::Id::new(MENU);
    if button.clicked()
    {
        ui.memory_mut(|memory| memory.toggle_popup(menu));
    }
    let of_kinds = |categories: Vec<String>| {
        let items = nearest.iter().filter(|item| return categories.contains(&item.category_id));
        return RouteWish::through(&checklist.mapped, items, BesideRoute::Categories(categories.clone()));
    };
    let goals: Vec<String> = kinds.iter().filter(|kind| return kind.is_goal).map(|kind| return kind.item.category_id.clone()).collect();
    let mut wish = None;
    egui::popup_below_widget(ui, menu, &button, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_width(MENU_WIDTH);
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(theme::muted(ui, hints::story::ROUTE_MENU.name)).explained(&hints::story::ROUTE_MENU);
        egui::ScrollArea::vertical().max_height(TALLEST_MENU).show(ui, |ui| {
            if offer(ui, Icon::Completion, &hints::story::ROUTE_ALL, nearest.len())
            {
                wish = RouteWish::through(&checklist.mapped, nearest.iter(), BesideRoute::Everything);
            }
            if let Some((region, count)) = region_around(nearest)
                && offer(ui, Icon::Pin, hints::story::ROUTE_REGION.named(format!("Everything in {region}")), count)
            {
                let is_there = |item: &&ListedItem| return item.place.as_ref().is_some_and(|place| return place.region.as_deref() == Some(region));
                wish = RouteWish::through(&checklist.mapped, nearest.iter().filter(is_there), BesideRoute::Region(region.to_string()));
            }
            // One alone stands among the kinds.
            if goals.len() > 1
            {
                let count = nearest.iter().filter(|item| return goals.contains(&item.category_id)).count();
                if offer(ui, Icon::StarFilled, &hints::story::ROUTE_GOALS, count)
                {
                    wish = of_kinds(goals.clone());
                }
            }
            for kind in kinds
            {
                let row = ItemRow {
                    sign: sign_of_item(checklist, &kind.item.category_id, &kind.item.id, When::Now),
                    name: &kind.item.category,
                    person: None,
                    below: Vec::new(),
                    end: kind.others.saturating_add(1).to_string(),
                    end_color: colors(ui).muted,
                    is_open: None,
                };
                if row.show(ui).explained(hints::story::ROUTE_KIND.named(kind.item.category.as_str())).clicked()
                {
                    wish = of_kinds(vec![kind.item.category_id.clone()]);
                }
            }
        });
    });
    if !ui.memory(|memory| return memory.is_popup_open(menu))
    {
        button.explained(&hints::story::PLAN_ROUTE);
    }
    return wish;
}

/// One line of the menu that stands for several kinds.
fn offer<'a>(ui: &mut egui::Ui, icon: Icon, said: impl Into<Said<'a>>, count: usize) -> bool
{
    let said = said.into();
    let end = count.to_string();
    let row = ItemRow { sign: None, name: said.name(), person: None, below: Vec::new(), end, end_color: colors(ui).muted, is_open: None };
    let row = row.show(ui).explained(said);
    let middle = egui::pos2(row.rect.left() + 11.0, row.rect.center().y);
    icon.paint(ui.painter(), middle, 17.0, colors(ui).accent);
    return row.clicked();
}

impl ManagerWindow
{
    /// Plan this route, and let the map show what goes with it. The region and the
    /// character are those that the list is narrowed to.
    pub(super) fn plan_wished_route(&mut self, wish: RouteWish, region: Option<String>, character: Option<String>)
    {
        let has_story = self.completion.checklist.as_ref().is_some_and(|checklist| return checklist.report.story.is_some());
        let mut region = region;
        match wish.beside
        {
            BesideRoute::Everything => self.map_panel.clear_filters(),
            BesideRoute::Region(name) =>
            {
                self.map_panel.clear_filters();
                region = Some(name);
            }
            BesideRoute::Categories(categories) => self.map_panel.show_alone(categories, true),
            BesideRoute::Part(part) =>
            {
                self.map_panel.clear_filters();
                match part
                {
                    MapPart::District(name) => self.map_panel.go_to_district(name),
                    MapPart::Person(name) => self.map_panel.person = Some(name),
                }
            }
        }
        (self.map_panel.only_missing, self.map_panel.only_now) = (true, has_story);
        (self.map_panel.region, self.map_panel.character) = (region, character);
        self.map_panel.want_route_through(wish.places);
    }
}

/// Open the menu, for a picture of it.
pub(crate) fn open_route_menu(context: &egui::Context)
{
    context.memory_mut(|memory| memory.open_popup(egui::Id::new(MENU)));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::KnownPlace;

    fn item(id: &str, state: MarkerState, region: Option<&str>) -> ListedItem
    {
        return ListedItem {
            category_id: "tags".to_string(),
            category: "Tags".to_string(),
            id: id.to_string(),
            name: id.to_string(),
            state,
            place: region.map(|region| return KnownPlace { area: None, region: Some(region.to_string()), distance: Some(1.0), near: None }),
            is_needed: None,
            worth: None,
            hint: String::new(),
            standing: None,
            person: None,
            characters: Vec::new(),
        };
    }

    #[test]
    fn a_route_leads_to_what_is_left_and_has_a_place()
    {
        let items = [item("done", MarkerState::Done, Some("North")), item("left", MarkerState::Missing, Some("North")), item("nowhere", MarkerState::Missing, None)];
        let mapped = BTreeSet::from(["tags".to_string()]);
        let wish = RouteWish::through(&mapped, items.iter(), BesideRoute::Everything).expect("one is left");
        assert_eq!(wish.places, [MarkerKey { category: "tags".to_string(), item: "left".to_string() }]);
        assert_eq!(RouteWish::through(&mapped, items.iter().take(1), BesideRoute::Everything), None);
        assert_eq!(RouteWish::through(&BTreeSet::new(), items.iter(), BesideRoute::Everything), None, "the map does not have them");
    }

    #[test]
    fn the_region_is_offered_where_it_is_not_everything()
    {
        let in_regions = |regions: &[Option<&str>]| return regions.iter().map(|region| return item("a", MarkerState::Missing, *region)).collect::<Vec<_>>();
        assert_eq!(region_around(&in_regions(&[Some("North"), Some("South"), Some("North")])), Some(("North", 2)));
        assert_eq!(region_around(&in_regions(&[Some("North"), Some("North")])), None);
        assert_eq!(region_around(&in_regions(&[None, Some("North")])), None, "nobody knows where that is");
        assert_eq!(region_around(&[]), None);
        let mut anywhere = in_regions(&[Some("North"), Some("South")]);
        for place in anywhere.iter_mut().filter_map(|item| return item.place.as_mut())
        {
            place.distance = None;
        }
        assert_eq!(region_around(&anywhere), None, "the save does not say where the player is");
    }
}
