//! The stops of the planned route beside the map, in the order in which the way
//! leads to them. A click goes on with that stop.

use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Stroke, pos2, vec2};
use super::MapAction;
use super::category_list::{shortened_line, whole_words};
use super::closed_areas::{can_hold_up_a_route, turn_through_closed};
use super::card_beside::{hint_beside, said_beside};
use super::hover_card::{click_line, marker_facts};
use super::markers::look_of_marker;
use super::pointed::light_row;
use super::venue_list::{share_done, to_buy};
use super::route_line::{LINE_COLOR, NUMBER_COLOR, TOLD_SECONDS, how_long, length_in_words, time_in_words, way_in_brief, way_in_words};
use super::super::chips::{Chip, toggle};
use super::super::hint::{Explained, Said};
use super::super::compact_text::as_sentence;
use super::super::hints::{map_lists as hints, venues};
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::moments::lasting;
use super::super::page_parts::{counted, thousands};
use super::super::scroll_fade::{end_exactly, fade_ends};
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, MapRoute, MarkerKey, ShownMap, StopOnWay, StopStanding, VenueKind};
use crate::capabilities::progress::ShoppingList;
use crate::capabilities::world_map::MapMarker;
use std::borrow::Cow;
use std::collections::BTreeSet;

const ROW_HEIGHT: f32 = 44.0;

/// The minutes on the way to choose from.
const TIMES: [u16; 4] = [15, 30, 60, 120];

/// Half the height of the plate with the number of a stop.
const PLATE: f32 = 10.0;

/// How far the line through the numbers is from the left edge.
const RAIL: f32 = 22.0;

/// Half the size of the badge before a name.
const BADGE: f32 = 11.0;

/// The room of the button that leaves a stop out.
const BUTTON_ROOM: f32 = 30.0;

pub(super) fn stop_list(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let route = panel.route.as_ref()?;
    let stops = route.on_the_way();
    let mut is_turned = false;
    ui.horizontal(|ui| {
        let left = stops.iter().filter(|stop| return stop.standing != StopStanding::Finished).count();
        let count = if left == stops.len() { counted(left, "stop", "stops") } else { format!("{left} of {} stops left", stops.len()) };
        let long = rough_time(route.time_ahead(panel.seconds_for_one()));
        let words = if left == 0 { count } else { format!("{count}, about {long}") };
        ui.label(theme::muted(ui, words)).explained(hints::STOPS_COUNT.now(RouteTime::of(panel).pace_in_words()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // The rows end before the scroll bar.
            ui.add_space(10.0 + ui.spacing().scroll.allocated_width());
            if let Some(way) = way_in_brief(map, route)
            {
                ui.label(theme::muted(ui, way)).explained(hints::WAY_LEFT.now(how_long(map, route.travel())));
            }
        });
    });
    if let Some(costs) = shopping_costs(map, &stops)
    {
        ui.add(egui::Label::new(theme::muted(ui, costs.as_str())).wrap()).explained(&venues::VENUE_COSTS);
    }
    let time = time_choice(ui, RouteTime::of(panel), route);
    // On a line of its own: the way takes the other one to its end.
    let mut goes_in = panel.through_closed;
    if route.closed_off() > 0
    {
        let text = format!("{} closed off", route.closed_off());
        is_turned = toggle(ui, &mut goes_in, Icon::Warning, &text).explained(hints::CLOSED_OFF.named(text)).clicked();
    }
    else if goes_in && can_hold_up_a_route(map)
    {
        is_turned = toggle(ui, &mut goes_in, Icon::Warning, "Into closed areas").explained(&hints::INTO_CLOSED).clicked();
    }
    let has_moved_on = has_moved_on(ui, route);
    let mut clicked = None;
    let mut pointed = None;
    // The line through the numbers has no gaps.
    ui.spacing_mut().item_spacing.y = 0.0;
    end_exactly(ui);
    let rows = egui::ScrollArea::vertical().id_salt("map_stops").auto_shrink([false, false]).min_scrolled_height(0.0);
    let drawn = rows.show_rows(ui, ROW_HEIGHT, stops.len(), |ui, shown| {
        if has_moved_on
        {
            // cast: allow a count of stops is far below what an f32 holds exactly
            let below = (route.next_index() as f32 - shown.start as f32) * ROW_HEIGHT;
            let next = Rect::from_min_size(pos2(ui.max_rect().left(), ui.max_rect().top() + below), vec2(1.0, ROW_HEIGHT));
            ui.scroll_to_rect(next, Some(egui::Align::Center));
        }
        for index in shown
        {
            let Some(stop) = stops.get(index) else
            {
                continue;
            };
            let after = stops.get(index.saturating_add(1)).map(|stop| return stop.standing);
            let key = stop.stop.first_item();
            let marker = key.and_then(|key| return map.stop_marker(key));
            let look = StopLook {
                is_hidden: marker.is_some_and(|marker| return panel.pins.hiding(marker).is_some()),
                is_lit: stop.stop.holds(|key| return panel.under_pointer.contains(key)),
            };
            let (response, leaves_out) = stop_row(ui, map, (index, stop, after), (marker, look));
            if ui.rect_contains_pointer(response.rect) || response.has_focus()
            {
                pointed = marker.map(MarkerKey::of);
            }
            if leaves_out
            {
                clicked = Some(MapAction::LeaveOut(index));
            }
            else if response.clicked()
            {
                clicked = Some(MapAction::GoToStop(index));
            }
        }
    });
    fade_ends(ui, &drawn);
    panel.pointed = pointed.or(panel.pointed.take());
    if is_turned
    {
        return turn_through_closed(panel);
    }
    return time.map(MapAction::TakeTime).or(clicked);
}

/// A guess is told in steps: `35 min`, `1 h 30 min`, `8 h`.
pub(in crate::views) fn rough_time(seconds: f64) -> String
{
    let minutes = seconds / 60.0;
    let step = match minutes
    {
        few if few < 60.0 => 5.0,
        some if some < 180.0 => 30.0,
        _ => 60.0,
    };
    // cast: allow the minutes of a route are far below the limit of u64
    let rounded = ((minutes / step).round() * step).max(5.0) as u64;
    return lasting(rounded.saturating_mul(60));
}

fn minutes_in_words(minutes: u16) -> String
{
    return lasting(u64::from(minutes).saturating_mul(60));
}

/// How long a route may take, and how fast the player gets on.
#[derive(Clone, Copy)]
pub(in crate::views) struct RouteTime
{
    minutes: Option<u16>,
    each: f64,
    is_pace_known: bool,
}

impl RouteTime
{
    pub(in crate::views) fn of(panel: &MapPanelState) -> Self
    {
        return Self { minutes: panel.route_minutes, each: panel.seconds_for_one(), is_pace_known: panel.pace.is_some() };
    }

    /// How many seconds all that is ahead of this route takes.
    pub(in crate::views) fn ahead(self, route: &MapRoute) -> f64
    {
        return route.time_ahead(self.each);
    }

    /// `In your last hours one thing took you about 2 min, with the way to it.`
    fn pace_in_words(self) -> String
    {
        let each = time_in_words(self.each);
        return if self.is_pace_known
        {
            format!("In your last hours one thing took you about {each}, with the way to it.")
        }
        else
        {
            format!("How fast you are is not known yet, so {each} are reckoned for each thing, with the way to it.")
        };
    }
}

/// How long the route may take: the minutes that somebody chose, or all of it. Nothing to
/// choose where all of it is short.
pub(in crate::views) fn time_choice(ui: &mut egui::Ui, time: RouteTime, route: &MapRoute) -> Option<Option<u16>>
{
    let chosen = time.minutes;
    let shortest = f64::from(TIMES.first().copied().unwrap_or(0)) * 60.0;
    if chosen.is_none() && route.time_ahead(time.each) <= shortest
    {
        return None;
    }
    let pace = time.pace_in_words();
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        Icon::Clock.show(ui, 15.0, colors(ui).muted).explained(hints::ROUTE_TIME.now(pace.as_str()));
        for minutes in TIMES
        {
            let name = minutes_in_words(minutes);
            let is_on = chosen == Some(minutes);
            if Chip::new(&name, is_on).show(ui).explained(hints::ROUTE_TIME.named(name.as_str()).now(pace.as_str())).clicked() && !is_on
            {
                picked = Some(Some(minutes));
            }
        }
        let all = route.way_ahead().count().saturating_add(route.later());
        if Chip::new(hints::ROUTE_ALL.name, chosen.is_none()).count(thousands(all)).show(ui).explained(&hints::ROUTE_ALL).clicked() && chosen.is_some()
        {
            picked = Some(None);
        }
    });
    // All of this stretch is done, and there is more.
    if let Some(minutes) = chosen.filter(|_| return route.next_stop().is_none() && route.later() > 0)
    {
        let words = format!("Another {}", minutes_in_words(minutes));
        if labeled_button(ui, Icon::Route, &words, Weight::Main).explained(Said::from(&hints::ROUTE_GOES_ON).named(words.as_str())).clicked()
        {
            picked = Some(Some(minutes));
        }
    }
    return picked;
}

/// What all of it costs that can be bought at the shops of the route, and whether the money
/// is enough; nothing for a route without shops.
fn shopping_costs(map: &ShownMap, stops: &[StopOnWay<'_>]) -> Option<String>
{
    let open = stops.iter().filter(|stop| return stop.standing != StopStanding::Finished);
    let shops: Vec<VenueKind<'_>> = open.filter_map(|stop| return map.venue_by_id(&stop.stop.first_item()?.category)).collect();
    // Two shops can have the same thing, which is bought once.
    let mut seen = BTreeSet::new();
    let goods = shops.iter().flat_map(|shop| return shop.left()).filter(|item| return item.can_be_done_now());
    let goods = goods.filter(|item| return seen.insert((item.category.as_str(), item.item_id.as_str())));
    let prices: Vec<_> = goods.filter_map(|item| return Some((item.standing.as_ref()?.facts.price.as_ref()?, true))).collect();
    return ShoppingList::of(prices.into_iter()).map(|list| return as_sentence(&list.in_words()));
}

/// Whether another stop is the next one since the list was last drawn, so that
/// it has to come into sight.
fn has_moved_on(ui: &egui::Ui, route: &MapRoute) -> bool
{
    let id = egui::Id::new("map_stops_next");
    let now = (route.next_index(), route.stops().len());
    let before = ui.data_mut(|data| return std::mem::replace(data.get_temp_mut_or_insert_with(id, || return (usize::MAX, 0)), now));
    return before != now;
}

/// How strongly the way to a stop is drawn here.
fn rail_color(ui: &egui::Ui, standing: StopStanding) -> Color32
{
    return match standing
    {
        StopStanding::Next => LINE_COLOR,
        StopStanding::Ahead => theme::mixed(LINE_COLOR, colors(ui).surface, 0.55),
        StopStanding::Passed | StopStanding::Finished => colors(ui).line,
    };
}

#[derive(Clone, Copy)]
struct StopLook
{
    /// The user hid its marker.
    is_hidden: bool,
    /// The pointer is on it on the map.
    is_lit: bool,
}

/// One stop, and whether it is to be left out.
fn stop_row(
    ui: &mut egui::Ui,
    map: &ShownMap,
    (index, stop, after): (usize, &StopOnWay<'_>, Option<StopStanding>),
    (marker, StopLook { is_hidden, is_lit }): (Option<&MapMarker>, StopLook),
) -> (egui::Response, bool)
{
    let name = marker.map_or("On another map", |marker| return marker.item_name.as_str());
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    let is_next = stop.standing == StopStanding::Next;
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_next, name));
    let is_near = ui.rect_contains_pointer(row) || response.has_focus();
    let colors = colors(ui);
    let plate = row.shrink2(vec2(0.0, 1.0));
    let corner = CornerRadius::same(theme::CONTROL_CORNER);
    if is_next
    {
        ui.painter().rect(plate, corner, colors.chosen, Stroke::new(1.0_f32, colors.accent), egui::StrokeKind::Inside);
    }
    else if is_lit
    {
        light_row(ui, plate);
    }
    else if is_near
    {
        ui.painter().rect_filled(plate, corner, colors.hovered);
    }
    draw_number(ui, row, (index, stop.standing, after));

    let ink = match stop.standing
    {
        StopStanding::Next | StopStanding::Ahead => colors.text,
        StopStanding::Passed | StopStanding::Finished => colors.faint,
    };
    // On the ground of the chosen row the faintest ink could hardly be read.
    let quiet = if is_next { colors.muted } else { colors.faint };
    let mut left = row.left() + RAIL + PLATE + 10.0;
    if let Some(marker) = marker
    {
        let badge = pos2(left + BADGE, row.center().y);
        let look = look_of_marker(map, marker);
        match map.venue_by_id(&marker.category)
        {
            Some(chain) => look.paint_venue(ui.painter(), badge, BADGE * 2.0, Standing::of(marker), share_done(chain)),
            None => look.paint_marker(ui.painter(), badge, BADGE, Standing::of(marker)),
        }
        left = badge.x + BADGE + 9.0;
    }
    let mut right = row.right() - 10.0;
    let mut leaves_out = false;
    if is_near && stop.standing != StopStanding::Finished
    {
        let button = Rect::from_center_size(pos2(row.right() - BUTTON_ROOM / 2.0 - 4.0, row.center().y), vec2(BUTTON_ROOM, BUTTON_ROOM));
        let mut corner = ui.new_child(egui::UiBuilder::new().id_salt(("map_stop_out", index)).max_rect(button));
        leaves_out = icon_button(&mut corner, Icon::Close, &hints::SKIP).clicked();
        right = button.left() - 4.0;
    }
    if let Some((leg, length)) = stop.leg.and_then(|leg| return Some((leg, length_in_words(map, leg.length)?)))
    {
        let ink = if is_next { colors.text } else { colors.muted };
        let length = ui.painter().layout_no_wrap(length, theme::strong_font(ui.style(), theme::SMALL_SIZE), ink);
        let mut widest = length.size().x;
        ui.painter().galley(pos2(right - length.size().x, row.top() + 6.0), length, ink);
        if let Some(seconds) = leg.seconds.filter(|seconds| return *seconds >= TOLD_SECONDS)
        {
            let font = egui::FontId::proportional(theme::TINY_SIZE + 0.5);
            let time = ui.painter().layout_no_wrap(time_in_words(seconds), font, quiet);
            widest = widest.max(time.size().x);
            ui.painter().galley(pos2(right - time.size().x, row.center().y + 2.0), time, quiet);
        }
        right -= widest + 10.0;
    }
    if is_hidden
    {
        Icon::EyeOff.paint(ui.painter(), pos2(right - 7.0, row.center().y), 15.0, colors.faint);
        right -= 22.0;
    }
    let title = shortened_line(ui, name, right - left, ink);
    ui.painter().galley(pos2(left, row.top() + 5.0), title, ink);
    let words = about(map, stop, marker);
    let words = whole_words(ui, &words.iter().map(String::as_str).collect::<Vec<_>>(), right - left, quiet);
    ui.painter().galley(pos2(left, row.center().y + 2.0), words, quiet);
    let way = way_in_words(map, stop.way).filter(|_| return stop.standing == StopStanding::Ahead);
    let way = way.map(|way| return format!("{way} until there"));
    let Some(marker) = marker else
    {
        said_beside(&response, None, hints::ROUTE_STOP.named(name).now(way.unwrap_or_default()));
        return (response, leaves_out);
    };
    hint_beside(&response, Some((map, marker, stop.leg)), |ui| {
        marker_facts(ui, map, marker);
        if let Some(way) = &way
        {
            ui.label(theme::muted(ui, way.as_str()));
        }
        if is_hidden
        {
            ui.label(theme::muted(ui, "The crossed eye: you hid its mark."));
        }
        click_line(ui, click_in_words(stop.standing));
    });
    return (response, leaves_out);
}

/// What a click on a stop does, which depends on how the route stands with it.
fn click_in_words(standing: StopStanding) -> &'static str
{
    return match standing
    {
        StopStanding::Next => "The way leads here now. Click to see it",
        StopStanding::Ahead => "Click to go there next. The stops before it stay on the route",
        StopStanding::Passed => "You passed it, and it is still to be done. Click to go there next",
        StopStanding::Finished => "Nothing is left to do here. Click to show it on the map",
    };
}

/// What stands below the name: `2 more here`, who gives it, where and what it is.
fn about(map: &ShownMap, stop: &StopOnWay<'_>, marker: Option<&MapMarker>) -> Vec<String>
{
    if let Some((marker, chain)) = marker.and_then(|marker| return Some((marker, map.venue_by_id(&marker.category)?)))
    {
        return to_buy(chain).into_iter().chain(marker.district_in_words().map(Cow::into_owned)).collect();
    }
    let others = stop.stop.missing.len().saturating_sub(1);
    let others = (others > 0).then(|| return format!("{others} more here"));
    let words = marker.map(|marker| {
        let is_named = marker.district().is_some_and(|district| return marker.item_name.contains(district));
        let area = marker.district_in_words().filter(|_| return !is_named);
        return [marker.giver().map(Cow::Borrowed), area, Some(Cow::Borrowed(map.category_name(&marker.category)))];
    });
    let words = words.into_iter().flatten().flatten();
    return others.into_iter().chain(words.map(Cow::into_owned)).collect();
}

/// The number of a stop on the line that leads from one to the next.
fn draw_number(ui: &egui::Ui, row: Rect, (index, standing, after): (usize, StopStanding, Option<StopStanding>))
{
    let colors = colors(ui);
    let middle = pos2(row.left() + RAIL, row.center().y);
    if index > 0
    {
        ui.painter().vline(middle.x, row.top()..=middle.y, Stroke::new(2.0_f32, rail_color(ui, standing)));
    }
    if let Some(after) = after
    {
        ui.painter().vline(middle.x, middle.y..=row.bottom(), Stroke::new(2.0_f32, rail_color(ui, after)));
    }
    let (fill, edge, ink) = match standing
    {
        StopStanding::Next => (LINE_COLOR, LINE_COLOR, NUMBER_COLOR),
        StopStanding::Ahead => (colors.surface, rail_color(ui, standing), colors.text),
        StopStanding::Passed | StopStanding::Finished => (colors.surface, colors.line, colors.faint),
    };
    let number = index.saturating_add(1).to_string();
    let galley = ui.painter().layout_no_wrap(number, theme::strong_font(ui.style(), theme::TINY_SIZE), ink);
    let size = vec2((galley.size().x + 9.0).max(PLATE * 2.0), PLATE * 2.0);
    let plate = Rect::from_center_size(middle, size);
    ui.painter().rect(plate, PLATE, fill, Stroke::new(1.5_f32, edge), egui::StrokeKind::Inside);
    let place = Align2::CENTER_CENTER.anchor_size(plate.center(), galley.size());
    ui.painter().galley(place.min, galley, ink);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;
    use crate::capabilities::world_map::MarkerState;

    const ROOM: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(400.0, 600.0) };

    #[test]
    fn a_guess_is_told_in_steps()
    {
        let told = [40.0, 33.0 * 60.0, 58.0 * 60.0, 95.0 * 60.0, 470.0 * 60.0].map(rough_time);
        assert_eq!(told, ["5 min", "35 min", "1 h", "1 h 30 min", "8 h"]);
    }

    /// What a click at a place of the list does, and what the list points to
    /// before it.
    fn click(panel: &mut MapPanelState, map: &ShownMap, at: egui::Pos2) -> (Option<MapAction>, Option<MarkerKey>)
    {
        let context = egui::Context::default();
        let button = |pressed: bool| {
            return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        };
        let mut action = None;
        let mut pointed = None;
        let steps = [vec![], vec![egui::Event::PointerMoved(at)], vec![], vec![], vec![button(true)], vec![button(false)]];
        for (step, events) in steps.into_iter().enumerate()
        {
            let input = egui::RawInput { screen_rect: Some(ROOM), events, ..Default::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
                    action = stop_list(ui, panel, map).or(action.take());
                });
            });
            if step == 2
            {
                pointed.clone_from(&panel.pointed);
            }
        }
        return (action, pointed);
    }

    #[test]
    fn a_click_goes_on_with_a_stop_and_the_cross_leaves_it_out()
    {
        let mut map = sample_map();
        for marker in &mut map.model.markers
        {
            (marker.state, marker.standing) = (MarkerState::Missing, None);
        }
        let mut panel = MapPanelState::default();
        panel.plan_route(&map, [0.0, 0.0]);
        let stops = panel.route.as_ref().map_or(0, |route| return route.stops().len());
        assert!(stops >= 2, "the sample has {stops} stops");
        // Below the line with the count, in the second row.
        let second = 24.0 + ROW_HEIGHT * 1.5;
        let (action, pointed) = click(&mut panel, &map, pos2(120.0, second));
        assert!(matches!(action, Some(MapAction::GoToStop(1))));
        let named = panel.route.as_ref().and_then(|route| return route.stops().get(1)?.first_item().cloned());
        assert!(named.is_some() && pointed == named, "{pointed:?} is not {named:?}");
        let cross = ROOM.right() - egui::Spacing::default().scroll.allocated_width() - 4.0 - BUTTON_ROOM / 2.0;
        let (action, _) = click(&mut panel, &map, pos2(cross, second));
        assert!(matches!(action, Some(MapAction::LeaveOut(1))));
    }
}
