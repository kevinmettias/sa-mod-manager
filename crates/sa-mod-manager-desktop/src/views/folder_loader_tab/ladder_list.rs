//! The folders of the loader from the highest number to the lowest. One is dragged to
//! where it is to stand, or its number is changed.

use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Rect, Sense, Stroke, Vec2, pos2, vec2};
use super::{LoaderAsk, LoaderLook, MOST_KINDS, told_files};
use super::super::cards::overline;
use super::super::drag_reorder::{CarriedMod, draw_carried, landing_on, place_after_move};
use super::super::hint::{Explained, Said};
use super::super::hints;
use super::super::icons::{ICON_SIDE, Icon};
use super::super::mod_tile::cut;
use super::super::page_parts::{counted, thousands};
use super::super::switch::switch;
use crate::theme::{self, colors};
use crate::window::LadderRow;

/// The number of a folder that stays installed and is not loaded.
const NOT_LOADED: i32 = 0;

const ROW_HEIGHT: f32 = 54.0;
const ROW_GAP: f32 = 4.0;
const SWITCH_AT: f32 = 30.0;
const SWITCH_ROOM: f32 = 40.0;
const TILE_AT: f32 = 84.0;
const TILE_SIDE: f32 = 36.0;
const NAME_AT: f32 = 132.0;

/// The parts at the right end: the menu, the number, and the bar that shows how high it is.
const MENU_ROOM: f32 = 34.0;
const NUMBER_ROOM: f32 = 58.0;
const BAR_ROOM: f32 = 92.0;
const BAR_HEIGHT: f32 = 5.0;
/// The pointer meets the bar also this far above and below it.
const AROUND_BAR: f32 = 8.0;
/// Narrower rows have no bar.
const WITH_BAR: f32 = 560.0;

const PRIORITY_DRAG_STEP: f64 = 0.25;

/// How long a row takes to its new place, in seconds.
const GLIDE: f32 = 0.16;

/// How much of a row is seen in its old place while it is carried.
const CARRIED: f32 = 0.35;

const MENU_WIDTH: f32 = 220.0;

pub(super) fn ladder_list(ui: &mut egui::Ui, look: &LoaderLook<'_>, asks: &mut Vec<LoaderAsk>)
{
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        rows(ui, look, asks);
    });
}

fn rows(ui: &mut egui::Ui, look: &LoaderLook<'_>, asks: &mut Vec<LoaderAsk>)
{
    let top = ui.cursor().top();
    let loaded = look.ladder.loaded();
    let mut landed = None;
    for (place, row) in look.ladder.rows.iter().enumerate()
    {
        if place == loaded
        {
            ui.add_space(8.0);
            overline(ui, &hints::folder_loader::OUT_OF_USE);
        }
        let response = ladder_row(ui, look, row, (place, loaded), top, asks);
        if row.is_loaded()
        {
            landed = landing_on(ui, &response, place).or(landed);
        }
    }
    if let Some(row) = egui::DragAndDrop::payload::<CarriedMod>(ui.ctx()).and_then(|carried| return look.ladder.rows.get(carried.0))
    {
        draw_carried(ui, &row.name);
    }
    if let Some((from, to)) = landed.and_then(|(from, gap)| return place_after_move(from, gap).map(|to| return (from, to)))
    {
        asks.push(LoaderAsk::Numbers(look.ladder.moved(from, to, look.limit)));
    }
}

/// One folder, at its place among those that are loaded.
fn ladder_row(ui: &mut egui::Ui, look: &LoaderLook<'_>, row: &LadderRow, (place, loaded): (usize, usize), top: f32, asks: &mut Vec<LoaderAsk>) -> egui::Response
{
    let (own, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let id = egui::Id::new(("ladder_row", &row.folder));
    let response = ui.interact(own, id, if row.is_loaded() { Sense::click_and_drag() } else { Sense::click() });
    if row.is_loaded()
    {
        response.dnd_set_drag_payload(CarriedMod(place));
    }
    let is_picked = look.picked.is_some_and(|picked| return picked.eq_ignore_ascii_case(&row.folder));
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_picked, &row.name));
    let area = glided(ui, id, own, top);
    if !ui.is_rect_visible(area)
    {
        return response;
    }
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(("ladder", &row.folder)));
    let ui = &mut ui;
    if response.dragged()
    {
        ui.multiply_opacity(CARRIED);
    }
    let colors = colors(ui);
    let is_near = response.contains_pointer() && !egui::DragAndDrop::has_any_payload(ui.ctx());
    paint_ground(ui, area, id, (row.is_loaded(), is_picked), is_near || response.has_focus());
    if row.is_loaded()
    {
        let ink = if is_near { colors.muted } else { colors.line };
        Icon::Grip.paint(ui.painter(), pos2(area.left() + 14.0, area.center().y), ICON_SIDE, ink);
    }
    let cell = |from: f32, width: f32| return Rect::from_min_size(pos2(area.left() + from, area.top()), vec2(width, area.height()));
    let hint = hints::folder_loader::LOADED.now(if row.is_loaded() { "It is loaded" } else { "It is not loaded" });
    if switch(ui, cell(SWITCH_AT, SWITCH_ROOM), id.with("switch"), row.is_loaded(), &row.name).explained(hint).clicked()
    {
        asks.push(if row.is_loaded() { LoaderAsk::Numbers(vec![(row.folder.clone(), NOT_LOADED)]) } else { LoaderAsk::FollowOrder(row.folder.clone()) });
    }
    let tile = Rect::from_center_size(pos2(area.left() + TILE_AT + TILE_SIDE / 2.0, area.center().y), Vec2::splat(TILE_SIDE));
    look.paint_tile(ui, tile, &row.folder, if row.is_loaded() { 1.0 } else { 0.35 });

    let menu_area = Rect::from_min_max(pos2(area.right() - MENU_ROOM, area.top()), area.max);
    let mut menu_ui = ui.new_child(egui::UiBuilder::new().max_rect(menu_area.shrink2(vec2(4.0, 12.0))).id_salt("menu"));
    let button = egui::Button::new("").frame(false).min_size(vec2(MENU_ROOM - 8.0, ROW_HEIGHT - 24.0));
    let menu = egui::menu::menu_custom_button(&mut menu_ui, button, |ui| row_menu(ui, look, row, (place, loaded), asks)).response;
    let menu_ink = if menu.hovered() || menu.has_focus() { colors.text } else if is_near { colors.muted } else { colors.faint };
    Icon::More.paint(ui.painter(), menu_area.center(), ICON_SIDE, menu_ink);
    menu.explained(&hints::folder_loader::MENU);

    let number_from = area.right() - MENU_ROOM - NUMBER_ROOM;
    let has_bar = area.width() >= WITH_BAR;
    // The bar and the figure lie on the row, and of two hints for one place the first would never be seen.
    let mut is_on_figure = false;
    let words_to = if row.is_loaded()
    {
        let number_area = Rect::from_center_size(pos2(number_from + NUMBER_ROOM / 2.0, area.center().y), vec2(NUMBER_ROOM, 26.0));
        let mut number_ui = ui.new_child(egui::UiBuilder::new().max_rect(number_area).id_salt("number"));
        if let Some(number) = priority_field(&mut number_ui, row, look.limit)
        {
            asks.push(LoaderAsk::Numbers(vec![(row.folder.clone(), number)]));
        }
        if has_bar
        {
            let bar = Rect::from_center_size(pos2(number_from - 12.0 - BAR_ROOM / 2.0, area.center().y), vec2(BAR_ROOM, BAR_HEIGHT));
            paint_bar(ui, bar, row, look.limit);
            let hint = hints::folder_loader::BAR.now(format!("{} of {}", row.priority, look.limit));
            is_on_figure |= ui.interact(bar.expand2(vec2(0.0, AROUND_BAR)), id.with("bar"), Sense::hover()).explained(hint).contains_pointer();
            number_from - BAR_ROOM - 26.0
        }
        else
        {
            number_from - 10.0
        }
    }
    else
    {
        area.right() - MENU_ROOM - 10.0
    };
    if let Some(figure) = paint_words(ui, row, Rect::from_min_max(pos2(area.left() + NAME_AT, area.top()), pos2(words_to, area.bottom())))
    {
        let hint = hints::folder_loader::WINS.now(format!("It wins {} of {}", thousands(row.won), thousands(row.shared)));
        is_on_figure |= ui.interact(figure, id.with("wins"), Sense::hover()).explained(hint).contains_pointer();
    }
    response.context_menu(|ui| row_menu(ui, look, row, (place, loaded), asks));
    if response.clicked()
    {
        asks.push(LoaderAsk::Pick((!is_picked).then(|| return row.folder.clone())));
    }
    if response.double_clicked()
    {
        asks.push(LoaderAsk::Details(row.mod_id.clone()));
    }
    return if is_on_figure { response } else { response.explained(hints::folder_loader::FOLDER.named(&row.name).now(where_it_stands(row, place, loaded))) };
}

/// The place and the number of a folder, where that comes from, and how the folder is called.
fn where_it_stands(row: &LadderRow, place: usize, loaded: usize) -> String
{
    if !row.is_loaded()
    {
        return format!("Not loaded\nIts folder is {}", row.folder);
    }
    let given = if row.is_pinned { "you gave it" } else { "the order of the mods gives it" };
    return format!("Place {} of {loaded}, with the number {}: {given}\nIts folder is {}", place.saturating_add(1), row.priority, row.folder);
}

/// Where the row is on the way to its place in the list.
fn glided(ui: &egui::Ui, id: egui::Id, own: Rect, top: f32) -> Rect
{
    let height = own.top() - top;
    let time = if ui.style().animation_time > 0.0 { GLIDE } else { 0.0 };
    return own.translate(vec2(0.0, ui.ctx().animate_value_with_time(id.with("height"), height, time) - height));
}

fn paint_ground(ui: &egui::Ui, area: Rect, id: egui::Id, (is_loaded, is_picked): (bool, bool), is_near: bool)
{
    let colors = colors(ui);
    let near = ui.ctx().animate_bool_responsive(id.with("near"), is_near);
    let rest = if is_picked { theme::mixed(colors.surface, colors.chosen, 0.7) } else if is_loaded { colors.surface } else { colors.window };
    let edge = if is_picked { theme::mixed(colors.line, colors.accent, 0.8) } else { theme::mixed(colors.line, colors.faint, near * 0.6) };
    let fill = theme::mixed(rest, colors.hovered, near * if is_picked { 0.2 } else { 0.7 });
    ui.painter().rect(area, CornerRadius::same(theme::CARD_CORNER), fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
}

/// The name of the mod, its folder and what is in it, and at the right end how it
/// fares where others have the same files. Gives the place of that figure.
fn paint_words(ui: &egui::Ui, row: &LadderRow, area: Rect) -> Option<Rect>
{
    let colors = colors(ui);
    let small = FontId::proportional(theme::SMALL_SIZE);
    let mut name_to = area.right();
    let mut figure = None;
    if row.shared > 0
    {
        let color = if row.won == row.shared { colors.done } else { colors.warning };
        let told = format!("wins {} of {}", thousands(row.won), thousands(row.shared));
        let told = cut(ui, &told, small.clone(), theme::ink(ui, color), area.width() / 2.0);
        name_to = area.right() - told.size().x - 12.0;
        let place = Rect::from_min_size(pos2(area.right() - told.size().x, area.center().y - told.size().y / 2.0), told.size());
        ui.painter().galley(place.min, told, color);
        figure = Some(place);
    }
    let ink = if row.is_loaded() { colors.text } else { colors.muted };
    let room = name_to - area.left();
    let name = cut(ui, &row.name, theme::strong_font(ui.style(), theme::BODY_SIZE), ink, room);
    let about = cut(ui, &format!("{}  \u{b7}  {}", row.folder, told_files(row, MOST_KINDS)), small, colors.muted, room);
    let middle = area.center().y;
    ui.painter().galley(pos2(area.left(), middle - name.size().y), name, ink);
    ui.painter().galley(pos2(area.left(), middle + 1.0), about, colors.muted);
    return figure;
}

/// How high the number is, in colour when the user gave it.
fn paint_bar(ui: &egui::Ui, area: Rect, row: &LadderRow, limit: i32)
{
    let colors = colors(ui);
    // cast: allow: the numbers of a loader are small
    let share = (row.priority as f32 / limit.max(1) as f32).clamp(0.0, 1.0);
    let shown = ui.ctx().animate_value_with_time(egui::Id::new(("ladder_bar", &row.folder)), share, ui.style().animation_time);
    let corner = CornerRadius::same(2);
    ui.painter().rect_filled(area, corner, theme::mixed(colors.surface, colors.faint, 0.25));
    let filled = Rect::from_min_size(area.min, vec2((area.width() * shown).max(BAR_HEIGHT), area.height()));
    ui.painter().rect_filled(filled, corner, if row.is_pinned { colors.accent } else { colors.muted });
}

/// The number as a field. While it is dragged or typed only the field changes,
/// so that the row does not move to its new place under the pointer.
fn priority_field(ui: &mut egui::Ui, row: &LadderRow, limit: i32) -> Option<i32>
{
    let kept = egui::Id::new(("priority_in_change", &row.folder));
    let in_change = ui.data(|data| return data.get_temp::<i32>(kept));
    let mut value = in_change.unwrap_or(row.priority);
    let ink = colors(ui);
    let hint = hints::folder_loader::NUMBER.now(if row.is_pinned { "You gave this number" } else { "Given by the order of the mods" });
    ui.visuals_mut().override_text_color = Some(if row.is_pinned || in_change.is_some() { theme::ink(ui, ink.accent) } else { ink.muted });
    let number = egui::DragValue::new(&mut value).range(NOT_LOADED..=limit.max(row.priority)).speed(PRIORITY_DRAG_STEP);
    let response = ui.add_sized(ui.available_size(), number).explained(hint);
    if response.dragged() || response.has_focus()
    {
        if response.changed()
        {
            ui.data_mut(|data| data.insert_temp(kept, value));
        }
        return None;
    }
    if in_change.is_some()
    {
        ui.data_mut(|data| data.remove_temp::<i32>(kept));
    }
    let is_chosen = in_change.is_some() || response.changed();
    return Some(value).filter(|chosen| return is_chosen && *chosen != row.priority);
}

/// One line of the menu of a row.
fn entry<'a>(ui: &mut egui::Ui, said: impl Into<Said<'a>>, ask: impl FnOnce() -> LoaderAsk, asks: &mut Vec<LoaderAsk>)
{
    let said = said.into();
    if ui.button(said.name()).explained(said).clicked()
    {
        asks.push(ask());
        ui.close_menu();
    }
}

fn row_menu(ui: &mut egui::Ui, look: &LoaderLook<'_>, row: &LadderRow, (place, loaded): (usize, usize), asks: &mut Vec<LoaderAsk>)
{
    ui.set_min_width(MENU_WIDTH);
    ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
        if row.is_loaded()
        {
            if place > 0
            {
                entry(ui, &hints::folder_loader::WIN_ALL, || return LoaderAsk::Numbers(look.ladder.moved(place, 0, look.limit)), asks);
            }
            if place.saturating_add(1) < loaded
            {
                entry(ui, &hints::folder_loader::GIVE_WAY, || return LoaderAsk::Numbers(look.ladder.moved(place, loaded, look.limit)), asks);
            }
            if row.is_pinned
            {
                entry(ui, &hints::folder_loader::FOLLOW, || return LoaderAsk::FollowOrder(row.folder.clone()), asks);
            }
            ui.separator();
        }
        entry(ui, hints::folder_loader::FILES.named(format!("Its {}", counted(row.files, "file", "files"))), || return LoaderAsk::Files(row.name.clone()), asks);
        entry(ui, hints::folder_loader::DETAILS.named("Details of the mod\u{2026}"), || return LoaderAsk::Details(row.mod_id.clone()), asks);
    });
}
