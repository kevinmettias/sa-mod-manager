//! The games on this computer, by their covers: on the page of the games, where the window
//! is opened without a game, and as rows in the menu at the top.

use std::sync::Arc;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Galley, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use eframe::epaint::RectShape;
use super::hint::{Explained, Hint, Said};
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::mod_tile::{cut, paint_mod_tile};
use super::moments::{ago, lasting};
use super::page_parts::told_line;
use super::progress_marks::{paint_bar, whole_percent};
use crate::launch_dialog::mods_told;
use crate::state::UiTab;
use crate::theme::{self, Colors, colors};
use crate::window::{GameProgress, ManagerWindow, ShelfGame, fade_shape};

/// How wide a cover is, at the least and at the most.
const LEAST_COVER: f32 = 124.0;
const MOST_COVER: f32 = 216.0;
/// A cover is half as tall again as it is wide.
const COVER_SHAPE: f32 = 1.5;
const COVER_GAP: f32 = 18.0;

/// The words below a cover.
const WORDS: f32 = 92.0;
const LINE: f32 = 19.0;
const BAR: f32 = 5.0;

/// How much nearer a cover comes under the pointer.
const NEARER: f32 = 0.05;

/// A row of the menu.
const ROW: f32 = 58.0;
const ROW_COVER: Vec2 = vec2(32.0, 48.0);
const ROW_END: f32 = 116.0;

/// From so many hours on, nobody counts the minutes.
const ONLY_HOURS: u64 = 10;
const SECONDS_PER_HOUR: u64 = 3600;

/// So many covers stand beside each other in this much room, and how wide each is. The
/// last row is not left with one or two of them where the others can move down.
fn columns_of(room: f32, games: usize) -> (usize, f32)
{
    let mut columns = 1_usize;
    let wide = |columns: usize| {
        let gaps = COVER_GAP * f32::from(u16::try_from(columns.saturating_sub(1)).unwrap_or(u16::MAX));
        return (room - gaps) / f32::from(u16::try_from(columns).unwrap_or(u16::MAX));
    };
    while columns < games && wide(columns.saturating_add(1)) >= LEAST_COVER
    {
        columns = columns.saturating_add(1);
    }
    let is_ragged = |columns: usize| {
        let last = games.checked_rem(columns).unwrap_or(0);
        return last > 0 && last.saturating_mul(2) < columns;
    };
    while games != usize::MAX && is_ragged(columns)
    {
        columns = columns.saturating_sub(1);
    }
    return (columns, wide(columns).min(MOST_COVER));
}

/// What is told of a game in a few words.
struct Told
{
    /// How much is done, as a share, or why that is not known.
    progress: Result<f32, &'static str>,
    profile: String,
    played: String,
}

impl Told
{
    fn of(game: &ShelfGame) -> Self
    {
        let progress = match &game.progress
        {
            _ if !game.is_there => Err("Its folder is gone"),
            GameProgress::Known { share, .. } => Ok(*share),
            GameProgress::Reading => Err("Reading the save\u{2026}"),
            GameProgress::Unknown => Err("No save yet"),
            GameProgress::Refused(_) => Err("Its save cannot be read"),
        };
        // The name of a profile may be long, and then it is cut off at its end.
        let profile = game.profile.as_ref().map(|(name, mods)| return format!("{} in {name}", capital(&mods_told(*mods))));
        let played = match (game.last_played, game.played)
        {
            (None, 0) => "Not played yet".to_string(),
            (None, seconds) => format!("{} played", in_short(seconds)),
            (Some(last), 0) => capital(&ago(last)),
            (Some(last), seconds) => format!("{} \u{b7} {}", in_short(seconds), ago(last)),
        };
        return Self { progress, profile: profile.unwrap_or_default(), played: if game.is_there { played } else { String::new() } };
    }

    /// For a screen reader.
    fn aloud(&self, name: &str, is_open: bool) -> String
    {
        let progress = match self.progress
        {
            Ok(share) => format!("{} complete", percent_of(share)),
            Err(why) => why.to_string(),
        };
        return format!("{name}{}: {progress}. {}. {}", if is_open { ", open now" } else { "" }, self.profile, self.played);
    }
}

fn in_short(seconds: u64) -> String
{
    let hours = seconds.checked_div(SECONDS_PER_HOUR).unwrap_or(0);
    return if hours >= ONLY_HOURS { format!("{hours} h") } else { lasting(seconds) };
}

fn percent_of(share: f32) -> String
{
    return whole_percent(f64::from(share) * 100.0);
}

fn capital(words: &str) -> String
{
    let mut signs = words.chars();
    return signs.next().map(|first| return first.to_uppercase().chain(signs).collect()).unwrap_or_default();
}

/// What is known of a game besides, with what `hint` says of every one of them.
fn about<'a>(hint: &'a Hint, game: &'a ShelfGame) -> Said<'a>
{
    let said = hint.named(game.name.as_str());
    let folder = game.root.display();
    if !game.is_there
    {
        return said.about(folder.to_string()).refused("Its folder is gone, so it cannot be opened.");
    }
    let steam = match game.asks_before
    {
        Some(true) => "Steam asks which profile to play when it starts.",
        Some(false) => "Steam starts it without asking for a profile.",
        None => "Not from Steam.",
    };
    let progress = match &game.progress
    {
        GameProgress::Known { done, total, .. } => format!("{done} of {total} on the checklist"),
        GameProgress::Refused(why) => format!("Its save cannot be read: {why}"),
        GameProgress::Reading => "Its newest save is being read".to_string(),
        GameProgress::Unknown => "No save of it is known yet".to_string(),
    };
    let profile = game.profile.as_ref().map(|(name, mods)| return format!("{} in {name}", capital(&mods_told(*mods))));
    let played = (game.played > 0).then(|| return format!("Played for {} in all", lasting(game.played)));
    let now: Vec<String> = [Some(progress), profile, played].into_iter().flatten().collect();
    return said.about(format!("{folder}\n{steam}")).now(now.join("\n"));
}

/// The picture of a game, or a tile with its first letter. `near` is how near the pointer is.
fn paint_cover(ui: &egui::Ui, area: Rect, game: &ShelfGame, near: f32)
{
    let shown = if game.is_there { 1.0 } else { 0.4 };
    let Some(cover) = &game.cover else
    {
        let name = game.root.to_string_lossy();
        paint_mod_tile(ui, area, [&name, &game.name], None, shown);
        return;
    };
    let part = Rect::from_center_size(pos2(0.5, 0.5), Vec2::splat(1.0 - NEARER * near));
    let is_small = area.width() < LEAST_COVER / 2.0;
    let (picture, corner) = if is_small { (&cover.small, 4) } else { (&cover.large, theme::CARD_CORNER) };
    let shape = RectShape::filled(area, CornerRadius::same(corner), Color32::WHITE.gamma_multiply(shown));
    ui.painter().add(shape.with_texture(picture.id(), part));
}

/// The bar and the figure of how much is done, or why there is none.
fn paint_progress(ui: &egui::Ui, line: Rect, told: &Told)
{
    let ink = colors(ui);
    match told.progress
    {
        Ok(share) =>
        {
            let font = theme::strong_font(ui.style(), theme::SMALL_SIZE);
            let figure = ui.painter().text(line.right_center(), Align2::RIGHT_CENTER, percent_of(share), font, ink.done);
            let bar = Rect::from_min_max(pos2(line.left(), line.center().y - BAR / 2.0), pos2(figure.left() - 10.0, line.center().y + BAR / 2.0));
            paint_bar(ui.painter(), bar, share, [ink.done, ink.line]);
        }
        Err(why) => paint_line(ui, line, &cut(ui, why, FontId::proportional(theme::SMALL_SIZE), ink.muted, line.width()), ink.muted),
    }
}

fn paint_line(ui: &egui::Ui, line: Rect, words: &Arc<Galley>, color: Color32)
{
    ui.painter().galley(pos2(line.left(), line.center().y - words.size().y / 2.0), words.clone(), color);
}

/// The name with its last word, which is what tells two editions of a game apart: `Saints Row:
/// The… Remastered`. Whole where it fits.
fn shorter_name(name: &str, fits: impl Fn(&str) -> bool) -> String
{
    let words: Vec<&str> = name.split(' ').collect();
    let Some((last, before)) = words.split_last().filter(|_| return !fits(name)) else
    {
        return name.to_string();
    };
    let shorter = (1..before.len()).rev().map(|count| return format!("{}\u{2026} {last}", before.iter().take(count).copied().collect::<Vec<_>>().join(" ").trim_end_matches(':')));
    return shorter.into_iter().find(|shorter| return fits(shorter)).unwrap_or_else(|| return name.to_string());
}

/// The mark on the cover of the game that is open.
fn paint_open_mark(ui: &egui::Ui, cover: Rect, ink: &Colors)
{
    let font = theme::strong_font(ui.style(), theme::SMALL_SIZE);
    let words = ui.painter().layout_no_wrap("Shown now".to_string(), font, ink.on_accent);
    let place = Rect::from_min_size(pos2(cover.left() + 10.0, cover.top() + 10.0), vec2(words.size().x + 18.0, 24.0));
    ui.painter().rect_filled(place, CornerRadius::same(12), ink.accent);
    ui.painter().galley(pos2(place.left() + 9.0, place.center().y - words.size().y / 2.0), words, ink.on_accent);
}

/// One game with its cover. Returns whether it was clicked.
fn cover_card(ui: &mut egui::Ui, width: f32, game: &ShelfGame, is_open: bool) -> bool
{
    let sense = if game.is_there { egui::Sense::click() } else { egui::Sense::hover() };
    let (cell, response) = ui.allocate_exact_size(vec2(width, width * COVER_SHAPE + WORDS), sense);
    let words = Told::of(game);
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::Button, game.is_there, is_open, words.aloud(&game.name, is_open)));
    if !ui.is_rect_visible(cell)
    {
        return response.clicked();
    }
    let ink = colors(ui);
    let is_near = game.is_there && (response.hovered() || response.has_focus());
    let near = ui.ctx().animate_bool_with_time(response.id.with("near"), is_near, 0.14);
    let cover = Rect::from_min_size(cell.min, vec2(width, width * COVER_SHAPE));
    paint_cover(ui, cover, game, near);
    let (edge, line) = if is_open { (ink.accent, 2.5_f32) } else { (theme::mixed(ink.line, ink.accent, near), 1.0) };
    ui.painter().rect_stroke(cover, CornerRadius::same(theme::CARD_CORNER), Stroke::new(line, edge), StrokeKind::Outside);
    if is_open
    {
        paint_open_mark(ui, cover, ink);
    }
    let row = |index: f32| return Rect::from_min_size(pos2(cell.left(), cover.bottom() + 8.0 + LINE * index), vec2(width, LINE));
    let small = FontId::proportional(theme::SMALL_SIZE);
    let name_ink = if game.is_there { ink.text } else { ink.muted };
    let font = theme::strong_font(ui.style(), theme::BODY_SIZE);
    let name = shorter_name(&game.name, |name| return ui.painter().layout_no_wrap(name.to_string(), font.clone(), name_ink).size().x <= width);
    paint_line(ui, row(0.0), &cut(ui, &name, font.clone(), name_ink, width), name_ink);
    paint_progress(ui, row(1.05), &words);
    paint_line(ui, row(2.1), &cut(ui, &words.profile, small.clone(), ink.muted, width), ink.muted);
    paint_line(ui, row(3.05), &cut(ui, &words.played, small, ink.faint, width), ink.faint);
    return response.explained(about(&hints::games::GAME_COVER, game)).clicked();
}

/// One game in the menu. Returns whether it was clicked.
fn menu_row(ui: &mut egui::Ui, game: &ShelfGame, is_open: bool) -> bool
{
    let (cell, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), egui::Sense::click());
    let words = Told::of(game);
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::Button, true, is_open, words.aloud(&game.name, is_open)));
    let ink = colors(ui);
    let corners = CornerRadius::same(theme::CONTROL_CORNER);
    if is_open
    {
        ui.painter().rect_filled(cell, corners, theme::mixed(ink.raised, ink.accent, 0.2));
    }
    else if response.hovered() || response.has_focus()
    {
        ui.painter().rect_filled(cell, corners, ink.hovered);
    }
    let cover = Rect::from_min_size(pos2(cell.left() + 6.0, cell.center().y - ROW_COVER.y / 2.0), ROW_COVER);
    paint_cover(ui, cover, game, 0.0);
    let left = cover.right() + 12.0;
    let end = cell.right() - 10.0;
    let line = |from: f32, to: f32, middle: f32| return Rect::from_min_max(pos2(from, middle - LINE / 2.0), pos2(to, middle + LINE / 2.0));
    let (above, below) = (cell.center().y - 11.0, cell.center().y + 11.0);
    let room = end - ROW_END - 16.0 - left;
    let small = FontId::proportional(theme::SMALL_SIZE);
    paint_line(ui, line(left, end, above), &cut(ui, &game.name, theme::strong_font(ui.style(), theme::BODY_SIZE), ink.text, room), ink.text);
    paint_line(ui, line(left, end, below), &cut(ui, &words.profile, small.clone(), ink.muted, room), ink.muted);
    paint_progress(ui, line(end - ROW_END, end, above), &words);
    let last = game.last_played.map(ago).unwrap_or_default();
    ui.painter().text(pos2(end, below), Align2::RIGHT_CENTER, last, small, ink.faint);
    return response.explained(about(&hints::games::GAME_ROW, game)).clicked();
}

impl ManagerWindow
{
    /// The games as they stand now: of the open one the window knows more than the shelf.
    fn games_on_shelf(&mut self, context: &egui::Context) -> Vec<ShelfGame>
    {
        let open = self.game_root();
        self.shelf.follow(context, &open);
        let mut games = self.shelf.games().to_vec();
        if let (Some(game), Some(checklist)) = (games.iter_mut().find(|game| return game.root == open), &self.completion.checklist)
        {
            game.progress = GameProgress::of(&checklist.report, super::completion_tab::item_totals(&checklist.report));
        }
        return games;
    }

    /// The covers beside each other. A click on one opens the game on its Overview.
    pub(super) fn games_shelf(&mut self, ui: &mut egui::Ui)
    {
        let games = self.games_on_shelf(ui.ctx());
        if games.is_empty()
        {
            self.empty_shelf(ui);
            return;
        }
        let open = self.game_root();
        let (columns, width) = columns_of(ui.available_width(), games.len());
        let mut chosen = None;
        let mut forgotten = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(COVER_GAP);
            // The frame around the open one stands out of its place.
            ui.add_space(3.0);
            for row in games.chunks(columns)
            {
                ui.horizontal_top(|ui| {
                    for game in row
                    {
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if cover_card(ui, width, game, game.root == open)
                            {
                                chosen = Some(game.clone());
                            }
                            if !game.is_there && ui.button("Take it off").explained(&hints::games::GAME_TAKE_OFF).clicked()
                            {
                                forgotten = Some(game.clone());
                            }
                        });
                    }
                });
            }
        });
        if let Some(game) = chosen
        {
            self.open_shelf_game(&game);
            self.tab = UiTab::Home;
        }
        if let Some(game) = forgotten
        {
            self.forget_shelf_game(&game);
        }
    }

    fn empty_shelf(&mut self, ui: &mut egui::Ui)
    {
        if self.shelf.is_first_look()
        {
            let (_, width) = columns_of(ui.available_width(), usize::MAX);
            let (place, waiting) = ui.allocate_exact_size(vec2(ui.available_width(), width * COVER_SHAPE + WORDS), egui::Sense::hover());
            waiting.explained(&hints::games::GAMES_WAITING);
            paint_waiting(ui, place, width);
            return;
        }
        told_line(ui, "No supported game was found in your Steam libraries. Choose the folder of one.").explained(&hints::games::GAMES_NONE);
        if labeled_button(ui, Icon::Folder, "Choose a folder\u{2026}", Weight::Main).explained(&hints::games::CHOOSE_FOLDER).clicked()
        {
            self.browse_game_folder();
        }
    }

    /// The games in the menu at the top. Returns whether one was chosen.
    pub(super) fn games_menu(&mut self, ui: &mut egui::Ui) -> bool
    {
        let games = self.games_on_shelf(ui.ctx());
        if games.is_empty()
        {
            ui.horizontal(|ui| {
                if self.shelf.is_first_look()
                {
                    let sign = ui.spinner();
                    let words = ui.label(theme::muted(ui, "Looking for your games\u{2026}"));
                    sign.union(words).explained(&hints::games::GAMES_WAITING);
                }
                else
                {
                    let words = ui.label(theme::muted(ui, "No supported game was found. Choose the folder of one below."));
                    words.explained(&hints::games::GAMES_NONE);
                }
            });
            return false;
        }
        let open = self.game_root();
        ui.spacing_mut().item_spacing.y = 2.0;
        for game in games.iter().filter(|game| return game.is_there)
        {
            if menu_row(ui, game, game.root == open)
            {
                self.open_shelf_game(game);
                return true;
            }
        }
        return false;
    }
}

/// Where the covers will stand, while they are looked for.
fn paint_waiting(ui: &egui::Ui, place: Rect, width: f32)
{
    let ink = colors(ui);
    let mut left = place.left();
    while left + width <= place.right() + 1.0
    {
        let cover = Rect::from_min_size(pos2(left, place.top()), vec2(width, width * COVER_SHAPE));
        ui.painter().rect_filled(cover, CornerRadius::same(theme::CARD_CORNER), ink.surface);
        left += width + COVER_GAP;
    }
    ui.painter().add(fade_shape(place, [ink.window.gamma_multiply(0.0), ink.window], false));
    let words = FontId::proportional(theme::BODY_SIZE);
    ui.painter().text(pos2(place.left(), place.top() + width * COVER_SHAPE + 20.0), Align2::LEFT_CENTER, "Looking for your games\u{2026}", words, ink.muted);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::window::GameShelf;

    #[test]
    fn a_long_name_keeps_the_word_that_tells_it_from_its_neighbour()
    {
        let within = |most: usize| return move |name: &str| return name.chars().count() <= most;
        let name = "Saints Row: The Third Remastered";
        assert_eq!(shorter_name(name, within(40)), name);
        assert_eq!(shorter_name(name, within(27)), "Saints Row: The\u{2026} Remastered");
        assert_eq!(shorter_name(name, within(22)), "Saints Row\u{2026} Remastered");
        assert_eq!(shorter_name("Remastered", within(4)), "Remastered", "one word is cut elsewhere");
    }

    #[test]
    fn the_covers_fill_the_row_and_are_never_too_small_or_too_large()
    {
        for room in [300.0, 760.0, 1080.0, 1400.0, 2300.0]
        {
            let (columns, width) = columns_of(room, 7);
            assert!((LEAST_COVER..=MOST_COVER).contains(&width), "{room}: {width}");
            let count = f32::from(u16::try_from(columns).unwrap());
            assert!(count * width + (count - 1.0) * COVER_GAP <= room + 0.1, "{room}: {columns}");
        }
        assert_eq!([1000.0, 1400.0].map(|room| return columns_of(room, 7).0), [7, 7], "all seven beside each other");
        assert_eq!(columns_of(860.0, 7).0, 4, "four and three, and not six and one");
        assert_eq!(columns_of(2300.0, 2), (2, MOST_COVER));
    }

    #[test]
    fn a_game_says_how_far_it_is_or_why_nobody_knows()
    {
        let mut game = GameShelf::made_up(&["One"]).games().first().unwrap().clone();
        assert_eq!(Told::of(&game).progress, Ok(0.25));
        assert!(Told::of(&game).aloud("One", true).starts_with("One, open now: 25% complete. 3 mods on in Default."));
        game.progress = GameProgress::Refused("broken".to_string());
        assert_eq!(Told::of(&game).progress, Err("Its save cannot be read"));
        assert_eq!([7200, 124_000].map(in_short), ["2 h", "34 h"]);
        (game.last_played, game.played) = (None, 0);
        assert_eq!(Told::of(&game).played, "Not played yet");
        game.is_there = false;
        assert_eq!(Told::of(&game).progress, Err("Its folder is gone"));
    }

    #[test]
    fn a_click_on_a_cover_opens_the_game_on_its_overview()
    {
        let root = crate::test_support::test_fixture_root("games-shelf");
        let mut window = ManagerWindow::new(root, crate::preferences::UiPreferences::default());
        window.shelf = GameShelf::made_up(&["One", "Two"]);
        window.tab = UiTab::Game;
        let context = egui::Context::default();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 900.0));
        let at = pos2(LEAST_COVER * 0.7, LEAST_COVER);
        let press = |pressed: bool| return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        for events in [vec![], vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)]]
        {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| window.games_shelf(ui));
            });
        }
        assert_eq!(window.game_root(), std::path::Path::new("X:/games/One"));
        assert_eq!(window.tab, UiTab::Home);
    }
}
