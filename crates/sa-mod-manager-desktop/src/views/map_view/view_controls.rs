//! The buttons over the map: folding the list, zooming, going to where the
//! player saved, what is drawn on the map, and saving it as a picture.

use std::sync::Arc;

use eframe::egui::{self, CornerRadius, Rect, Stroke, UiBuilder, Vec2, pos2, vec2};
use crate::views::switch::switch_line;
use super::MapAction;
use super::canvas::player_text;
use super::mark_legend::mark_legend;
use super::closed_areas::{can_hold_up_a_route, closed_legend, turn_through_closed};
use super::ground_overlays::UNSEEN;
use super::ground_switch;
use super::super::compact_text::as_sentence;
use super::super::hint::{Explained, Said};
use super::super::hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, Weight, icon_button, icon_toggle, labeled_button};
use super::super::cards::overline;
use super::super::chips::noted_row;
use super::super::scroll_fade::show_faded_in_card;
use super::super::state_marks::legend_entry;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, MapPicture, ShownMap, turf_color};

pub(super) const OVERLAY_MARGIN: f32 = 12.0;

/// The room a button has in its plate.
const PLATE_PADDING: f32 = 4.0;

/// One press of a zoom button, or a double click.
pub(super) const ZOOM_STEP: f32 = 1.6;

const OPTIONS_WIDTH: f32 = 250.0;
const PEOPLE_WIDTH: f32 = 210.0;

/// The usual sizes of large pictures, by their longer side.
const PICTURE_SIZES: [(&str, usize); 3] = [("4K", 4096), ("8K", 8192), ("16K", 16_384)];
/// The line with these sizes, below the list that scrolls.
const PICTURE_LINE: f32 = 46.0;

/// Between one plate and the next.
const PLATE_GAP: f32 = 8.0;

/// The side of a plate with one button.
pub(super) const PLATE_SIDE: f32 = ICON_BUTTON_SIDE + 2.0 * PLATE_PADDING;

/// Where a card over the map ends at the right: beside the buttons there, the widest of
/// which is the one for the satellite view.
pub(super) fn right_of_cards(canvas: Rect) -> f32
{
    return canvas.right() - 2.0 * OVERLAY_MARGIN - PLATE_SIDE.max(super::ground_switch::SIDE);
}

/// Draw `count` buttons under each other on a plate whose corner is at `corner`.
fn plate(ui: &mut egui::Ui, area: Rect, draw: impl FnOnce(&mut egui::Ui))
{
    let colors = colors(ui);
    // The plate takes the clicks between its buttons, so none reaches the map.
    ui.interact(area, ui.id().with(("map_plate", area.min.x.to_bits(), area.min.y.to_bits())), egui::Sense::click());
    ui.painter().add(ui.visuals().popup_shadow.as_shape(area, CornerRadius::same(theme::CARD_CORNER)));
    ui.painter().rect(
        area,
        CornerRadius::same(theme::CARD_CORNER),
        colors.surface,
        Stroke::new(1.0_f32, colors.line),
        egui::StrokeKind::Inside,
    );
    ui.allocate_new_ui(UiBuilder::new().max_rect(area.shrink(PLATE_PADDING)), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        draw(ui);
    });
}

/// Where the plates with the buttons lie on the map.
pub(super) struct ControlPlates
{
    fold: Rect,
    /// What the map can be about instead of all markers.
    subjects: Rect,
    places: Rect,
    zoom: Rect,
    /// Where the ground is changed, for a game whose world can be shown.
    pub(super) ground: Option<Rect>,
}

impl ControlPlates
{
    pub(super) fn on(canvas: Rect, map: &ShownMap) -> Self
    {
        let fold = Rect::from_min_size(pos2(canvas.left() + OVERLAY_MARGIN, canvas.top() + OVERLAY_MARGIN), Vec2::splat(PLATE_SIDE));
        let subjects = if map.districts.is_empty() { 1.0 } else { 3.0 };
        let subjects = Rect::from_min_size(pos2(fold.right() + PLATE_GAP, fold.top()), vec2(subjects * ICON_BUTTON_SIDE + 2.0 * PLATE_PADDING, PLATE_SIDE));
        let right = canvas.right() - OVERLAY_MARGIN - PLATE_SIDE;
        let zoom_height = 2.0 * ICON_BUTTON_SIDE + 2.0 * PLATE_PADDING;
        let zoom = Rect::from_min_size(pos2(right, canvas.bottom() - OVERLAY_MARGIN - zoom_height), vec2(PLATE_SIDE, zoom_height));
        let count: f32 = if map.model.players.is_empty() { 3.0 } else { 4.0 } + if map.has_world() { 1.0 } else { 0.0 };
        let height = count * ICON_BUTTON_SIDE + 2.0 * PLATE_PADDING;
        let places = Rect::from_min_size(pos2(right, zoom.top() - PLATE_GAP - height), vec2(PLATE_SIDE, height));
        let ground = Rect::from_min_size(pos2(places.right() - ground_switch::SIDE, places.top() - PLATE_GAP - ground_switch::SIDE), Vec2::splat(ground_switch::SIDE));
        return Self { fold, subjects, places, zoom, ground: map.has_world().then_some(ground) };
    }

    pub(super) fn all(&self) -> impl Iterator<Item = Rect>
    {
        return [self.fold, self.subjects, self.places, self.zoom].into_iter().chain(self.ground);
    }

    /// Above the column of buttons on the right: the middle of what stands there, for something
    /// so high.
    pub(super) fn above_column(&self, high: f32) -> egui::Pos2
    {
        let top = self.ground.map_or(self.places.top(), |ground| return ground.top());
        return pos2(self.places.center().x, top - PLATE_GAP - high / 2.0);
    }

    /// Where something may stand beside the buttons in the upper left corner.
    pub(super) fn beside_upper_left(&self) -> egui::Pos2
    {
        return pos2(self.subjects.right() + PLATE_GAP, self.subjects.top());
    }
}

/// Opens what each time of playing brought, how much is done in each district or how
/// large each is, and closes it.
pub(super) fn subject_buttons(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, plates: &ControlPlates)
{
    let is_open = panel.session.is_some();
    let sessions = if is_open { "The card is open. A click closes it" } else { "" };
    let shares = if panel.shares_shown { "The districts are shaded. A click shows the markers again" } else { "" };
    let land = if panel.land_shown { "The card is open. A click closes it" } else { "" };
    let [mut are_sessions, mut are_shares, mut is_land] = [false; 3];
    plate(ui, plates.subjects, |ui| {
        ui.horizontal(|ui| {
            are_sessions = icon_toggle(ui, Icon::Clock, hints::map::SESSIONS.now(sessions), is_open).clicked();
            if !map.districts.is_empty()
            {
                are_shares = icon_toggle(ui, Icon::Districts, hints::map::SHARES.now(shares), panel.shares_shown).clicked();
                is_land = icon_toggle(ui, Icon::Area, hints::map::LAND_AREA.now(land), panel.land_shown).clicked();
            }
        });
    });
    if are_sessions
    {
        panel.turn_sessions();
    }
    if are_shares
    {
        panel.turn_shares();
    }
    if is_land
    {
        panel.turn_land();
    }
}

/// Folds the list away and brings it back.
pub(super) fn fold_button(ui: &mut egui::Ui, panel: &mut MapPanelState, plates: &ControlPlates)
{
    let now = if panel.list_folded { "The list is folded away. A click shows it" } else { "The list is there. A click gives the map the whole width" };
    let is_open = !panel.list_folded;
    let mut is_clicked = false;
    plate(ui, plates.fold, |ui| is_clicked = icon_toggle(ui, Icon::Sidebar, hints::map::LIST_BESIDE.now(now), is_open).clicked());
    if is_clicked
    {
        panel.list_folded = is_open;
    }
}

/// The buttons in the lower right corner.
pub(super) fn corner_buttons(
    ui: &mut egui::Ui,
    panel: &mut MapPanelState,
    map: &ShownMap,
    [canvas, picture]: [Rect; 2],
    plates: &ControlPlates,
) -> Option<MapAction>
{
    let mut action = None;
    plate(ui, plates.zoom, |ui| {
        for (icon, hint, factor) in [(Icon::Plus, &hints::map::ZOOM_IN, ZOOM_STEP), (Icon::Minus, &hints::map::ZOOM_OUT, 1.0 / ZOOM_STEP)]
        {
            if icon_button(ui, icon, hint).clicked()
            {
                panel.camera.zoom_about(canvas, picture.size(), canvas.center(), factor);
            }
        }
    });
    plate(ui, plates.places, |ui| {
        if panel.live.mark().is_some()
        {
            let is_followed = panel.live.is_followed;
            let now = if is_followed { "The map goes along with you. A click lets it stand still" } else { "The game runs, and the map stands still" };
            if icon_toggle(ui, Icon::Locate, hints::map::FOLLOW.now(now), is_followed).clicked()
            {
                panel.go_along(map, !is_followed);
            }
        }
        else
        {
            action = go_to_player(ui, panel, map);
        }
        if map.has_world() && icon_toggle(ui, Icon::Block, &hints::map::FLIGHT, panel.flight.is_wanted).clicked()
        {
            panel.flight.turn();
        }
        if icon_button(ui, Icon::WholeMap, &hints::map::WHOLE_MAP).clicked()
        {
            panel.go_home();
        }
        let is_on = panel.live.is_looked_at_elsewhere;
        let now = if is_on { "It is switched on" } else { "It is switched off" };
        if icon_toggle(ui, Icon::Phone, hints::map::ON_A_PHONE.now(now), is_on).clicked()
        {
            panel.phone_wanted = true;
        }
        action = draw_options(ui, panel, map).or(action.take());
    });
    return action;
}

/// Goes to where the player is. In a game with several people to play it asks to whom, and
/// tells where each of them is.
fn go_to_player(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let players = &map.model.players;
    if players.len() < 2
    {
        let said = Said::from(&hints::map::GO_TO_PLAYER).named(format!("Go to {}", map.from_where()));
        let is_asked = !players.is_empty() && icon_button(ui, Icon::Locate, said).clicked();
        return is_asked.then_some(MapAction::GoToPlayer(0));
    }
    let id = ui.id().with("map_go_to_player");
    if std::mem::take(&mut panel.people_wanted)
    {
        ui.memory_mut(|memory| memory.open_popup(id));
    }
    let is_open = ui.memory(|memory| return memory.is_popup_open(id));
    let button = icon_toggle(ui, Icon::Locate, &hints::map::GO_TO_PEOPLE, is_open);
    if button.clicked()
    {
        ui.memory_mut(|memory| memory.toggle_popup(id));
    }
    if !is_open
    {
        return None;
    }
    let corner = pos2(button.rect.left() - PLATE_PADDING - 8.0, button.rect.top() - PLATE_PADDING);
    let area = egui::Area::new(id).order(egui::Order::Foreground).pivot(egui::Align2::RIGHT_TOP).fixed_pos(corner);
    let shown = area.show(ui.ctx(), |ui| {
        return egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(PEOPLE_WIDTH);
            ui.spacing_mut().item_spacing.y = 1.0;
            let mut chosen = None;
            for (index, player) in players.iter().enumerate()
            {
                let name = player.name.as_deref().unwrap_or(if player.is_start { "Where the game goes on" } else { "Where you saved" });
                let said = Said::from(&hints::map::GO_TO_PERSON).named(name).now(player_text(player));
                if noted_row(ui, name, player.area.as_deref().unwrap_or_default(), false).explained(said).clicked()
                {
                    chosen = Some(MapAction::GoToPlayer(index));
                }
            }
            return chosen;
        }).inner;
    });
    let is_outside = shown.response.clicked_elsewhere() && !button.clicked();
    if is_outside || shown.inner.is_some() || ui.input(|input| return input.key_pressed(egui::Key::Escape))
    {
        ui.memory_mut(|memory| memory.close_popup());
    }
    return shown.inner;
}

/// A colour of the legend with its words, which are the name of what explains it.
fn explained_entry(ui: &mut egui::Ui, color: egui::Color32, said: Said<'_>)
{
    ui.scope(|ui| legend_entry(ui, color, said.name())).response.explained(said);
}

/// What can be laid over the map, each with its colours: only what this game and
/// this save have.
fn overlay_switches(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut action = None;
    let turf = map.model.territories.as_ref().filter(|_| return !map.turf.is_empty());
    let explored = map.model.explored.as_ref();
    if turf.is_none() && explored.is_none() && map.closed.is_empty() && map.districts.is_empty()
    {
        return None;
    }
    overline(ui, &hints::map::OVER_THE_MAP);
    if !map.districts.is_empty()
    {
        let mut is_shown = panel.shares_shown;
        switch_line(ui, &mut is_shown, "Done in each district").explained(&hints::map::SHARES);
        if is_shown != panel.shares_shown
        {
            panel.turn_shares();
        }
        switch_line(ui, &mut panel.boundaries_shown, "Boundaries of all districts").explained(&hints::map::BOUNDARIES);
    }
    if !map.model.layout.live.is_empty()
    {
        let mut is_drawn = !panel.live_hidden;
        switch_line(ui, &mut is_drawn, "Where you are while you play").explained(&hints::map::LIVE_PLACE);
        panel.live_hidden = !is_drawn;
    }
    if let Some(territories) = turf
    {
        let mut is_drawn = !panel.turf_hidden;
        switch_line(ui, &mut is_drawn, "Gang territory").explained(&hints::map::TURF);
        panel.turf_hidden = !is_drawn;
        for (gang, count) in territories.counts().into_iter().filter(|_| return is_drawn)
        {
            let whose = if gang.is_yours { ", yours" } else { "" };
            let words = format!("{}: {count}{whose}", gang.name);
            explained_entry(ui, turf_color(territories, gang), Said::from(&hints::map::TURF_COUNT).named(words));
        }
        if let Some(reason) = territories.not_counted.as_ref().filter(|_| return is_drawn)
        {
            ui.add(egui::Label::new(theme::muted(ui, as_sentence(reason))).wrap()).explained(&hints::map::TURF_WAITS);
        }
    }
    if let Some(explored) = explored
    {
        switch_line(ui, &mut panel.unseen_covered, "Unexplored parts").explained(&hints::map::UNEXPLORED);
        if panel.unseen_covered
        {
            let words = explored.left_in_words().map_or_else(|| return "You have been everywhere".to_string(), |left| return format!("Not explored yet: {left}"));
            explained_entry(ui, UNSEEN, Said::from(&hints::map::UNSEEN_LEFT).named(words));
            if let Some(names) = explored.names_left()
            {
                ui.add(egui::Label::new(theme::muted(ui, names)).wrap()).explained(&hints::map::UNSEEN_NAMES);
            }
        }
    }
    if !map.closed.is_empty()
    {
        let mut is_drawn = !panel.closed_hidden;
        switch_line(ui, &mut is_drawn, "Closed and guarded areas").explained(&hints::map::CLOSED_SHOWN);
        panel.closed_hidden = !is_drawn;
        for (color, meaning) in closed_legend(&map.closed).into_iter().filter(|_| return is_drawn)
        {
            explained_entry(ui, color, Said::from(meaning));
        }
        if can_hold_up_a_route(map)
        {
            let mut goes_in = panel.through_closed;
            switch_line(ui, &mut goes_in, "Routes into closed areas").explained(&hints::map::THROUGH_CLOSED);
            if goes_in != panel.through_closed
            {
                action = turn_through_closed(panel);
            }
        }
    }
    ui.add_space(6.0);
    return action;
}

/// The button that opens what is drawn on the map, and what the marks mean.
fn draw_options(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut action = None;
    let id = ui.id().with("map_draw_options");
    let is_open = ui.memory(|memory| return memory.is_popup_open(id));
    let button = icon_toggle(ui, Icon::Content, &hints::map::DRAWN, is_open);
    if button.clicked()
    {
        ui.memory_mut(|memory| memory.toggle_popup(id));
    }
    if std::mem::take(&mut panel.options_wanted)
    {
        ui.memory_mut(|memory| memory.open_popup(id));
    }
    // The popup lies to the left of the button, where the map is.
    let corner = pos2(button.rect.left() - PLATE_PADDING - 8.0, button.rect.bottom() + PLATE_PADDING);
    if !is_open
    {
        return None;
    }
    // A low window scrolls it.
    let room = corner.y - ui.clip_rect().top() - 4.0 * OVERLAY_MARGIN;
    let area = egui::Area::new(id).order(egui::Order::Foreground).pivot(egui::Align2::RIGHT_BOTTOM).fixed_pos(corner);
    let shown = area.show(ui.ctx(), |ui| {
        // It would keep the height it had when it was opened.
        ui.set_max_height(room + 4.0 * OVERLAY_MARGIN);
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(OPTIONS_WIDTH);
            show_faded_in_card(ui, egui::ScrollArea::vertical().max_height(room - PICTURE_LINE), |ui| {
                action = overlay_switches(ui, panel, map);
                overline(ui, &hints::map::THE_MAP);
                let mut is_grouped = !panel.ungrouped;
                switch_line(ui, &mut is_grouped, "Group crowded markers").explained(&hints::map::GROUPED);
                panel.ungrouped = !is_grouped;
                let mut is_named = !panel.names_hidden;
                ui.add_enabled_ui(!map.districts.is_empty(), |ui| {
                    let why_not = if map.districts.is_empty() { "The files of this game name no districts" } else { "" };
                    switch_line(ui, &mut is_named, "Names of the districts").explained(hints::map::NAMES.refused(why_not));
                });
                panel.names_hidden = !is_named;
                let mut has_icons = !panel.icons_hidden && map.icons.is_some();
                ui.add_enabled_ui(map.icons.is_some(), |ui| {
                    let why_not = if map.icons.is_none() { "The package of this game names none" } else { "" };
                    switch_line(ui, &mut has_icons, "Icons of the game").explained(hints::map::GAME_ICONS.refused(why_not));
                });
                panel.icons_hidden = map.icons.is_some() && !has_icons;
                let mut has_small_map = !panel.small_map_hidden;
                switch_line(ui, &mut has_small_map, "Small map when zoomed in").explained(&hints::map::SMALL_MAP_SHOWN);
                panel.small_map_hidden = !has_small_map;
                switch_line(ui, &mut panel.dimmed, "Dim the picture").explained(&hints::map::DIMMED);
                ui.add_space(4.0);
                if labeled_button(ui, Icon::Clock, "Show what changed", Weight::Plain).explained(&hints::map::SHOW_CHANGED).clicked()
                {
                    panel.changes_wanted = true;
                    ui.memory_mut(|memory| memory.close_popup());
                }
                ui.add_space(6.0);
                overline(ui, &hints::map::MARKERS);
                mark_legend(ui, map, !panel.ungrouped);
            });
            if let Some(own) = &map.picture
            {
                ui.separator();
                action = pictures(ui, panel, own).or(action.take());
            }
        });
    });
    let is_outside = shown.response.clicked_elsewhere() && !button.clicked();
    if is_outside || action.is_some() || ui.input(|input| return input.key_pressed(egui::Key::Escape))
    {
        ui.memory_mut(|memory| memory.close_popup());
    }
    return action;
}

/// What is seen can be saved as a picture: the map, the world from above or the 3D view.
fn pictures(ui: &mut egui::Ui, panel: &MapPanelState, own: &Arc<MapPicture>) -> Option<MapAction>
{
    if !panel.flight.is_wanted
    {
        let picture = panel.satellite.over(own);
        return picture_sizes(ui, picture.longest_side(), "", |longest| return picture.size_with(longest));
    }
    let still = panel.flight.still();
    let why_not = match still
    {
        Some(_) if panel.flight.is_coming() => "The world is still being read. It takes less than a minute",
        Some(_) => "",
        None => "There is no 3D view to save",
    };
    return picture_sizes(ui, usize::MAX, why_not, |longest| return still.map_or([longest; 2], |still| return still.size_with(longest)));
}

/// The sizes up to `most` in which something can be saved, unless there is a reason not to.
fn picture_sizes(ui: &mut egui::Ui, most: usize, why_not: &str, size_with: impl Fn(usize) -> [usize; 2]) -> Option<MapAction>
{
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.label("Save as a picture").explained(&hints::map::SAVE_PICTURE);
        for (name, longest) in PICTURE_SIZES.into_iter().filter(|(_, longest)| return *longest <= most)
        {
            let [width, height] = size_with(longest);
            let said = Said::from(&hints::map::PICTURE_SIZE).named(format!("Save it in {name}")).now(format!("{width} x {height} pixels")).refused(why_not);
            if ui.add_enabled(why_not.is_empty(), egui::Button::new(name)).explained(said).clicked()
            {
                chosen = Some(MapAction::SavePicture(longest));
            }
        }
    });
    return chosen;
}
