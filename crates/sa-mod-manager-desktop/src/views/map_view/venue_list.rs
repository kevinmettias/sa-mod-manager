//! The list of the places that have no item of their own, such as the shops: how much is
//! left to get in each, and with a click where they are.

use eframe::egui::{self, Rect, Vec2, pos2, vec2};
use super::MapAction;
use super::card_beside::said_beside;
use super::category_list::{Beside, NOW, only_button, shortened_line, tally_line};
use super::markers::look_of;
use super::venue_marks::standing_of;
use super::super::hint::Explained;
use super::super::hints::venues as hints;
use super::super::icons::{Icon, icon_toggle};
use super::pointed::light_row;
use super::super::progress_marks::share_of;
use super::super::scroll_fade::{end_exactly, fade_ends};
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, VenueKind, ShownMap};
use crate::capabilities::world_map::tally::Tally;

const ROW_HEIGHT: f32 = 46.0;
const TILE_SIDE: f32 = 27.0;
const EYE_ROOM: f32 = 28.0;
const ONLY_ROOM: f32 = 46.0;

/// So many of them stand above the markers that a search finds.
const MOST_FOUND: usize = 4;

/// The shops that the filters let through, switched off or not.
pub(super) fn listed_venues<'m>(panel: &MapPanelState, map: &'m ShownMap) -> Vec<VenueKind<'m>>
{
    let is_there = |chain: &VenueKind<'_>| return chain.worlds().any(|world| return panel.is_region_shown(map, world));
    return map.venues().filter(|chain| return panel.lets_venue_through(map, *chain) && is_there(chain)).collect();
}

pub(super) fn venue_list(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let listed = listed_venues(panel, map);
    if listed.is_empty()
    {
        ui.add_space(theme::BODY_SIZE);
        ui.vertical_centered(|ui| {
            ui.label("None of these places has anything that fits the search and the filters.").explained(&hints::NO_VENUE);
        });
        return None;
    }
    head(ui, panel, map, &listed);
    let mut action = None;
    end_exactly(ui);
    let rows = egui::ScrollArea::vertical().id_salt("map_venues").auto_shrink([false, false]).min_scrolled_height(0.0);
    let drawn = rows.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let heading = |chain: &VenueKind<'_>| return chain.places.spec.listed_under.clone();
        for of_one in listed.chunk_by(|one, other| return heading(one) == heading(other))
        {
            if let Some(heading) = of_one.first().and_then(heading)
            {
                let words = theme::strong(ui, heading, theme::SMALL_SIZE).color(colors(ui).muted);
                ui.label(words).explained(&hints::VENUE_HEADING);
            }
            for chain in of_one
            {
                action = venue_row(ui, panel, map, *chain).or(action.take());
            }
            ui.add_space(6.0);
        }
    });
    fade_ends(ui, &drawn);
    return action;
}

/// How many there are, and the eye for all of them.
fn head(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, listed: &[VenueKind<'_>])
{
    let places: usize = listed.iter().map(|chain| return chain.worlds().count()).sum();
    let every: Vec<String> = map.venues().map(VenueKind::id).collect();
    ui.horizontal(|ui| {
        let names = if listed.len() == 1 { "1 name".to_string() } else { format!("{} names", listed.len()) };
        ui.label(theme::muted(ui, format!("{names}, {places} on the map"))).explained(&hints::VENUE_COUNT);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let is_any_hidden = every.iter().any(|id| return panel.hidden_categories.contains(id));
            let (icon, hint) = if is_any_hidden { (Icon::EyeOff, &hints::SHOW_VENUES) } else { (Icon::Eye, &hints::HIDE_VENUES) };
            if icon_toggle(ui, icon, hint, is_any_hidden).clicked()
            {
                for id in &every
                {
                    if is_any_hidden
                    {
                        panel.hidden_categories.remove(id);
                    }
                    else
                    {
                        panel.hidden_categories.insert(id.clone());
                    }
                }
            }
        });
    });
}

/// What stands beside the name: how much of it can be bought now, where the game tells.
fn beside(chain: VenueKind<'_>) -> Beside<'static>
{
    let tells_when = chain.left().any(|item| return item.standing.is_some());
    return match standing_of(chain)
    {
        Standing::Later => Beside::Lock,
        Standing::InVain => Beside::Word(Standing::InVain.word()),
        Standing::Open if tells_when => Beside::Count(chain.left().filter(|item| return item.can_be_done_now()).count(), NOW),
        _ => Beside::Nothing,
    };
}

pub(super) fn venue_row(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, chain: VenueKind<'_>) -> Option<MapAction>
{
    let id = chain.id();
    let is_shown = !panel.hidden_categories.contains(&id);
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, chain.name()));
    if !ui.is_rect_visible(row)
    {
        return None;
    }
    let is_near = ui.rect_contains_pointer(row) || response.has_focus();
    let colors = colors(ui);
    let is_open = panel.selected_venue(map).is_some_and(|(open, _)| return open.id() == id);
    if is_open || panel.under_pointer.iter().any(|key| return key.category == id)
    {
        light_row(ui, row);
    }
    if is_near
    {
        ui.painter().rect_filled(row, egui::CornerRadius::same(theme::CONTROL_CORNER), colors.hovered);
        panel.pointed_category = Some(id.clone());
    }
    let inner = row.shrink2(vec2(8.0, 5.0));
    let mut painter = ui.painter().clone();
    if !is_shown
    {
        painter.set_opacity(0.42);
    }
    let (done, total) = (chain.venue.done(), chain.venue.goods.len());
    let tile = Rect::from_center_size(pos2(inner.left() + TILE_SIDE / 2.0, row.center().y), Vec2::splat(TILE_SIDE));
    let look = look_of(map, chain.category());
    match standing_of(chain)
    {
        Standing::Done => look.paint_done_tile(ui, tile),
        Standing::Later | Standing::Missed => look.paint_later_tile(ui, tile),
        _ => look.paint_tile(&painter, tile),
    }
    let eye = Rect::from_x_y_ranges(inner.right() - EYE_ROOM..=row.right(), row.y_range());
    let is_on_eye = ui.rect_contains_pointer(eye);
    if is_near || !is_shown
    {
        let icon = if is_shown { Icon::Eye } else { Icon::EyeOff };
        let ink = if is_on_eye { colors.text } else if is_near { colors.muted } else { colors.faint };
        icon.paint(ui.painter(), pos2(inner.right() - 8.0, row.center().y), 16.0, ink);
    }
    let only = Rect::from_center_size(pos2(eye.left() - ONLY_ROOM / 2.0, row.center().y), vec2(ONLY_ROOM, 24.0));
    let right = match (is_near, is_shown)
    {
        (true, _) => only.left() - 6.0,
        (false, true) => inner.right(),
        (false, false) => eye.left(),
    };
    let room = Rect::from_x_y_ranges(tile.right() + 10.0..=right, row.y_range());
    if total == 0
    {
        let words = shortened_line(ui, chain.name(), room.width(), colors.text);
        painter.galley(pos2(room.left(), row.center().y - words.size().y / 2.0), words, colors.text);
    }
    else
    {
        let tally = Tally { done, missing: total.saturating_sub(done), unsure: 0, total };
        tally_line(ui, &painter, room, chain.name(), &tally, beside(chain), if is_near { colors.pressed } else { colors.line });
    }
    if is_near && only_button(ui, only, &hints::VENUE_ONLY).clicked()
    {
        panel.hidden_categories = map.categories_but(&[id]);
        return None;
    }
    said_beside(&response, None, hints::VENUE_ROW.named(chain.name()).now(in_words(map, chain, is_shown)));
    if response.clicked() && is_on_eye
    {
        if !panel.hidden_categories.remove(&id)
        {
            panel.hidden_categories.insert(id);
        }
        return None;
    }
    return response.clicked().then(|| return MapAction::ShowVenues(chain.name().to_string()));
}

/// What there is to say of a shop at this moment.
pub(super) fn in_words(map: &ShownMap, chain: VenueKind<'_>, is_shown: bool) -> String
{
    let left = chain.left().count();
    let has_goods = !chain.venue.goods.is_empty();
    let so_far = match (left, chain.venue.done())
    {
        (0, _) => "Everything that is to be had there is done. ".to_string(),
        (left, 0) => format!("{left} things to get there. "),
        (left, done) => format!("{done} done, {left} left. "),
    };
    let so_far = if has_goods { so_far } else { String::new() };
    let places = chain.worlds().count();
    let nearest = map.by_distance(chain).first().and_then(|(_, world, _)| return map.model.district_at(*world));
    let place = match (places, nearest)
    {
        (1, Some(district)) => format!("There is one, in {district}"),
        (_, Some(district)) => format!("There are {places}, the nearest in {district}"),
        (1, None) => "There is one".to_string(),
        (_, None) => format!("There are {places}"),
    };
    let hidden = if is_shown { "" } else { ". Its marks are hidden" };
    return format!("{so_far}{place}{hidden}");
}

/// The shops that a search finds, above the markers that it finds. Returns how many there
/// are as well.
pub(super) fn found_venues(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> (usize, Option<MapAction>)
{
    if panel.search.trim().is_empty()
    {
        return (0, None);
    }
    let found = listed_venues(panel, map);
    let mut action = None;
    if !found.is_empty()
    {
        ui.label(theme::muted(ui, "To be had here")).explained(&hints::VENUE_FOUND);
    }
    for chain in found.iter().take(MOST_FOUND)
    {
        action = venue_row(ui, panel, map, *chain).or(action.take());
    }
    if !found.is_empty()
    {
        ui.add_space(6.0);
    }
    return (found.len(), action);
}

/// How far the shop is, as the bar of its row has it.
pub(super) fn share_done(chain: VenueKind<'_>) -> f32
{
    return share_of(chain.venue.done(), chain.venue.goods.len());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_venues;
    use crate::capabilities::world_map::MarkerState;

    #[test]
    fn a_shop_says_what_is_left_and_how_many_there_are()
    {
        let mut map = sample_venues();
        let said = |map: &ShownMap, is_shown: bool| return in_words(map, map.venues().next().expect("a shop"), is_shown);
        assert_eq!(said(&map, true), "1 done, 1 left. There are 2");
        assert_eq!(said(&map, false), "1 done, 1 left. There are 2. Its marks are hidden");
        for shop in &mut map.model.venues
        {
            shop.goods.iter_mut().for_each(|item| item.state = MarkerState::Done);
        }
        assert!(said(&map, true).starts_with("Everything"));
    }

    #[test]
    fn the_list_has_what_the_filters_let_through_switched_off_or_not()
    {
        let map = sample_venues();
        let mut panel = MapPanelState::default();
        panel.only_missing = true;
        panel.hidden_categories.extend(map.venues().map(VenueKind::id));
        assert_eq!(listed_venues(&panel, &map).len(), 1);
        panel.search = "nobody sells this".to_string();
        assert!(listed_venues(&panel, &map).is_empty());
    }
}
