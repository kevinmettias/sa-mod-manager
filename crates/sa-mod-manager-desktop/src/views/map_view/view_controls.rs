//! The buttons over the map: folding the list, zooming, going to where the
//! player saved, what is drawn on the map, and saving it as a picture.

use eframe::egui::{self, CornerRadius, Rect, Stroke, UiBuilder, Vec2, pos2, vec2};
use crate::views::switch::switch_line;
use super::MapAction;
use super::canvas::player_text;
use super::mark_legend::mark_legend;
use super::closed_areas::{can_hold_up_a_route, closed_legend, turn_through_closed};
use super::ground_overlays::UNSEEN;
use super::keys::KEYS_HINT;
use super::super::compact_text::as_sentence;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, Weight, icon_button, icon_toggle, labeled_button};
use super::super::cards::overline;
use super::super::chips::noted_row;
use super::super::state_marks::legend_entry;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, ShownMap, turf_color};

pub(super) const OVERLAY_MARGIN: f32 = 12.0;

/// The room a button has in its plate.
const PLATE_PADDING: f32 = 4.0;

/// One press of a zoom button, or a double click.
pub(super) const ZOOM_STEP: f32 = 1.6;

const OPTIONS_WIDTH: f32 = 250.0;
const PEOPLE_WIDTH: f32 = 210.0;

/// The usual sizes of large pictures, by their longer side.
const PICTURE_SIZES: [(&str, usize); 3] = [("4K", 4096), ("8K", 8192), ("16K", 16_384)];

/// Between one plate and the next.
const PLATE_GAP: f32 = 8.0;

/// The side of a plate with one button.
pub(super) const PLATE_SIDE: f32 = ICON_BUTTON_SIDE + 2.0 * PLATE_PADDING;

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
}

impl ControlPlates
{
    pub(super) fn on(canvas: Rect, map: &ShownMap) -> Self
    {
        let fold = Rect::from_min_size(pos2(canvas.left() + OVERLAY_MARGIN, canvas.top() + OVERLAY_MARGIN), Vec2::splat(PLATE_SIDE));
        let subjects = if map.districts.is_empty() { 1.0 } else { 2.0 };
        let subjects = Rect::from_min_size(pos2(fold.right() + PLATE_GAP, fold.top()), vec2(subjects * ICON_BUTTON_SIDE + 2.0 * PLATE_PADDING, PLATE_SIDE));
        let right = canvas.right() - OVERLAY_MARGIN - PLATE_SIDE;
        let zoom_height = 2.0 * ICON_BUTTON_SIDE + 2.0 * PLATE_PADDING;
        let zoom = Rect::from_min_size(pos2(right, canvas.bottom() - OVERLAY_MARGIN - zoom_height), vec2(PLATE_SIDE, zoom_height));
        let count: f32 = if map.model.players.is_empty() { 2.0 } else { 3.0 };
        let height = count * ICON_BUTTON_SIDE + 2.0 * PLATE_PADDING;
        let places = Rect::from_min_size(pos2(right, zoom.top() - PLATE_GAP - height), vec2(PLATE_SIDE, height));
        return Self { fold, subjects, places, zoom };
    }

    pub(super) fn all(&self) -> [Rect; 4]
    {
        return [self.fold, self.subjects, self.places, self.zoom];
    }

    /// Where something may stand beside the buttons in the upper left corner.
    pub(super) fn beside_upper_left(&self) -> egui::Pos2
    {
        return pos2(self.subjects.right() + PLATE_GAP, self.subjects.top());
    }
}

/// Opens what each time of playing brought or how much is done in each district, and
/// closes it.
pub(super) fn subject_buttons(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, plates: &ControlPlates)
{
    let is_open = panel.session.is_some();
    let hint = if is_open { "Close your sessions (S)" } else { "Your sessions: what each time you played brought, and where (S)" };
    let [mut are_sessions, mut are_shares] = [false; 2];
    plate(ui, plates.subjects, |ui| {
        ui.horizontal(|ui| {
            are_sessions = icon_toggle(ui, Icon::Clock, hint, is_open).clicked();
            if !map.districts.is_empty()
            {
                let hint = if panel.shares_shown { "Show the markers again (D)" } else { "How much is done in each district (D)" };
                are_shares = icon_toggle(ui, Icon::Districts, hint, panel.shares_shown).clicked();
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
}

/// Folds the list away and brings it back.
pub(super) fn fold_button(ui: &mut egui::Ui, panel: &mut MapPanelState, plates: &ControlPlates)
{
    let hint = if panel.list_folded { "Show the list (L)" } else { "Give the map the whole width (L)" };
    let is_open = !panel.list_folded;
    let mut is_clicked = false;
    plate(ui, plates.fold, |ui| is_clicked = icon_toggle(ui, Icon::Sidebar, hint, is_open).clicked());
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
        for (icon, hint, factor) in [(Icon::Plus, "Zoom in (+)", ZOOM_STEP), (Icon::Minus, "Zoom out (-)", 1.0 / ZOOM_STEP)]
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
            let hint = if is_followed { "Stop going along with you (F)" } else { "Go along with you while you play (F)" };
            if icon_toggle(ui, Icon::Locate, hint, is_followed).clicked()
            {
                panel.go_along(map, !is_followed);
            }
        }
        else
        {
            action = go_to_player(ui, panel, map);
        }
        if icon_button(ui, Icon::WholeMap, &format!("Show the whole map (0)\n\n{KEYS_HINT}")).clicked()
        {
            panel.go_home();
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
        let is_asked = !players.is_empty() && icon_button(ui, Icon::Locate, &format!("Go to {}", map.from_where())).clicked();
        return is_asked.then_some(MapAction::GoToPlayer(0));
    }
    let id = ui.id().with("map_go_to_player");
    if std::mem::take(&mut panel.people_wanted)
    {
        ui.memory_mut(|memory| memory.open_popup(id));
    }
    let is_open = ui.memory(|memory| return memory.is_popup_open(id));
    let button = icon_toggle(ui, Icon::Locate, "Go to one of the people you play", is_open);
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
                if noted_row(ui, name, player.area.as_deref().unwrap_or_default(), false).on_hover_text(player_text(player)).clicked()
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
    overline(ui, "Over the map");
    if !map.districts.is_empty()
    {
        let mut is_shown = panel.shares_shown;
        switch_line(ui, &mut is_shown, "Done in each district")
            .on_hover_text("Key: D. Counts what the list shows: leave one category there to see only that. A click on a district goes there");
        if is_shown != panel.shares_shown
        {
            panel.turn_shares();
        }
        switch_line(ui, &mut panel.boundaries_shown, "Boundaries of all districts")
            .on_hover_text("Key: B. To see only some of them, hold Ctrl and click each on the map");
    }
    if !map.model.layout.live.is_empty()
    {
        let mut is_drawn = !panel.live_hidden;
        switch_line(ui, &mut is_drawn, "Where you are while you play")
            .on_hover_text("Reads your place out of the running game, which is not changed in any way. Off: the map shows where you saved");
        panel.live_hidden = !is_drawn;
    }
    if let Some(territories) = turf
    {
        let mut is_drawn = !panel.turf_hidden;
        switch_line(ui, &mut is_drawn, "Gang territory").on_hover_text("Which gang holds each part of the city in this save");
        panel.turf_hidden = !is_drawn;
        for (gang, count) in territories.counts().into_iter().filter(|_| return is_drawn)
        {
            let whose = if gang.is_yours { ", yours" } else { "" };
            legend_entry(ui, turf_color(territories, gang), &format!("{}: {count}{whose}", gang.name));
        }
        if let Some(reason) = territories.not_counted.as_ref().filter(|_| return is_drawn)
        {
            ui.add(egui::Label::new(theme::muted(ui, as_sentence(reason))).wrap());
        }
    }
    if let Some(explored) = explored
    {
        switch_line(ui, &mut panel.unseen_covered, "Unexplored parts").on_hover_text("Covers what you have not been to yet, as the save says it");
        if panel.unseen_covered
        {
            match explored.left_in_words()
            {
                Some(left) => legend_entry(ui, UNSEEN, &format!("Not explored yet: {left}")),
                None => legend_entry(ui, UNSEEN, "You have been everywhere"),
            }
            if let Some(names) = explored.names_left()
            {
                ui.add(egui::Label::new(theme::muted(ui, names)).wrap());
            }
        }
    }
    if !map.closed.is_empty()
    {
        let mut is_drawn = !panel.closed_hidden;
        switch_line(ui, &mut is_drawn, "Closed and guarded areas").on_hover_text("Where the police hunts you at this point of the story, or roads are barred");
        panel.closed_hidden = !is_drawn;
        for (color, meaning) in closed_legend(&map.closed).into_iter().filter(|_| return is_drawn)
        {
            legend_entry(ui, color, meaning);
        }
        if can_hold_up_a_route(map)
        {
            let mut goes_in = panel.through_closed;
            switch_line(ui, &mut goes_in, "Routes into closed areas")
                .on_hover_text("Routes leave out what lies where the police hunts you now. Turn this on to go there all the same.");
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
    let button = icon_toggle(ui, Icon::Eye, "What is drawn on the map", is_open);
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
            egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
                let turned = overlay_switches(ui, panel, map);
                overline(ui, "The map");
                let mut is_grouped = !panel.ungrouped;
                switch_line(ui, &mut is_grouped, "Group crowded markers")
                    .on_hover_text("Places that would cover each other are one bubble with the number of items left");
                panel.ungrouped = !is_grouped;
                let mut is_named = !panel.names_hidden;
                ui.add_enabled_ui(!map.districts.is_empty(), |ui| {
                    switch_line(ui, &mut is_named, "Names of the districts").on_disabled_hover_text("This game's files name no districts");
                });
                panel.names_hidden = !is_named;
                let mut has_icons = !panel.icons_hidden && map.icons.is_some();
                ui.add_enabled_ui(map.icons.is_some(), |ui| {
                    switch_line(ui, &mut has_icons, "Icons of the game")
                        .on_hover_text("The marks that the game has on its own map, on the markers and in the lists")
                        .on_disabled_hover_text("The package of this game names none");
                });
                panel.icons_hidden = map.icons.is_some() && !has_icons;
                let mut has_small_map = !panel.small_map_hidden;
                switch_line(ui, &mut has_small_map, "Small map when zoomed in")
                    .on_hover_text("Key: O. It shows which part of the whole map you see. Click or drag in it to go somewhere else");
                panel.small_map_hidden = !has_small_map;
                switch_line(ui, &mut panel.dimmed, "Dim the picture").on_hover_text("Duller colours, so markers and names stand out");
                ui.add_space(4.0);
                if labeled_button(ui, Icon::Clock, "Show what changed", Weight::Plain).on_hover_text("What was done and what opened up since the save before this one").clicked()
                {
                    panel.changes_wanted = true;
                    ui.memory_mut(|memory| memory.close_popup());
                }
                ui.add_space(6.0);
                overline(ui, "Markers");
                mark_legend(ui, map, !panel.ungrouped);
                ui.add_space(6.0);
                action = picture_sizes(ui, map).or(turned);
            });
        });
    });
    let is_outside = shown.response.clicked_elsewhere() && !button.clicked();
    if is_outside || action.is_some() || ui.input(|input| return input.key_pressed(egui::Key::Escape))
    {
        ui.memory_mut(|memory| memory.close_popup());
    }
    return action;
}

/// The sizes in which the map can be saved as a picture.
fn picture_sizes(ui: &mut egui::Ui, map: &ShownMap) -> Option<MapAction>
{
    let picture = map.picture.as_ref()?;
    let mut chosen = None;
    overline(ui, "Save the map as a picture");
    ui.horizontal(|ui| {
        for (name, longest) in PICTURE_SIZES.into_iter().filter(|(_, longest)| return *longest <= picture.longest_side())
        {
            let [width, height] = picture.size_with(longest);
            let hint = format!("{width} x {height} pixels, as a PNG. The map as the game draws it, without markers");
            if ui.button(name).on_hover_text(hint).clicked()
            {
                chosen = Some(MapAction::SavePicture(longest));
            }
        }
    });
    return chosen;
}
