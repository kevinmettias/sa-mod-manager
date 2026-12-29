//! What one time of playing brought, over the upper left corner of the map: when it
//! was, all times as bars to go from one to another, and each thing that was done,
//! with where that was.

use eframe::egui::{self, Rect, vec2};
use super::MapAction;
use super::changes_card::{SIGN_SIDE, listed, over_corner};
use super::marker_list::{BADGE_COLUMN, TEXT_COLUMN};
use super::session_strip::session_strip;
use super::super::completion_tab::session_list::{points_in_figures, time_in_words};
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, icon_button};
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, SessionView, ShownMap};
use crate::workspace::SessionProgress;

/// How long it was and how much it brought, what counts the most first:
/// `25 min \u{b7} 7 done \u{b7} +0.53%`.
fn in_words(session: &SessionProgress, length: String) -> String
{
    let done = session.done().count();
    let further = session.moved.len();
    let words = [
        Some(length).filter(|length| return !length.is_empty()),
        (done > 0).then(|| return format!("{done} done")),
        points_in_figures(session),
        (further > 0).then(|| return format!("{further} further")),
    ];
    return words.into_iter().flatten().collect::<Vec<String>>().join(" \u{b7} ");
}

/// Draw it while a time of playing is looked at.
pub(super) fn session_card(ui: &egui::Ui, canvas: Rect, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let mut view = panel.session.take()?;
    let changes = panel.changes.take();
    let mut action = None;
    let mut is_closed = false;
    let right = over_corner(ui, canvas, |ui| {
        is_closed = head(ui, &mut view);
        let Some((at, session)) = view.at().zip(view.shown()) else
        {
            without_sessions(ui, &view);
            return;
        };
        if view.each.len() > 1
        {
            let picked = session_strip(ui, &view.each, at);
            ui.add_space(6.0);
            if let Some(number) = picked
            {
                view.choose(number);
                ui.ctx().request_repaint();
                return;
            }
        }
        let is_empty = session.changed.is_empty() && session.moved.is_empty();
        match changes.as_ref().filter(|_| return !is_empty)
        {
            Some(changes) => action = listed(ui, canvas, panel, map, changes),
            None => { ui.label(theme::muted(ui, "Nothing on the checklist changed in this one.")); }
        }
    });
    panel.changes_beside = Some(right);
    if !is_closed
    {
        (panel.session, panel.changes) = (Some(view), changes);
    }
    return action;
}

/// Why there is none to show.
fn without_sessions(ui: &mut egui::Ui, view: &SessionView)
{
    if view.is_reading
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(theme::muted(ui, "Reading your saves\u{2026}"));
        });
        return;
    }
    let words = view.error.as_ref().map_or_else(
        || return "No save of this playthrough is kept yet. Each time you play adds one here.".to_string(),
        |error| return format!("The saves cannot be read: {error}"),
    );
    ui.add(egui::Label::new(theme::muted(ui, words)).wrap());
}

/// When it was, with the way to the ones beside it. Returns whether the card was closed.
fn head(ui: &mut egui::Ui, view: &mut SessionView) -> bool
{
    let mut is_closed = false;
    let mut step = None;
    let [title, length] = view.shown().map_or_else(|| return ["Your sessions".to_string(), String::new()], time_in_words);
    let below = view.shown().map(|session| return in_words(session, length)).unwrap_or_default();
    let about = if view.shown().is_some() { &hints::map::SESSION } else { &hints::map::SESSIONS };
    // The line below belongs to the title.
    let between = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(BADGE_COLUMN - SIGN_SIDE / 2.0);
        let (tile, on_tile) = ui.allocate_exact_size(vec2(SIGN_SIDE, SIGN_SIDE), egui::Sense::hover());
        on_tile.explained(about);
        let accent = colors(ui).accent;
        ui.painter().circle_filled(tile.center(), SIGN_SIDE / 2.0, accent.gamma_multiply(0.22));
        Icon::Clock.paint(ui.painter(), tile.center(), SIGN_SIDE * 0.72, accent);
        ui.add_space(TEXT_COLUMN - BADGE_COLUMN - SIGN_SIDE / 2.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            is_closed = icon_button(ui, Icon::Close, &hints::map::CLOSE_SESSION).clicked();
            if view.each.len() > 1
            {
                for (icon, hint, is_after) in [(Icon::ChevronRight, &hints::map::LATER_SESSION, true), (Icon::ChevronLeft, &hints::map::EARLIER_SESSION, false)]
                {
                    let beside = view.beside(is_after);
                    let button = ui.add_enabled_ui(beside.is_some(), |ui| return icon_button(ui, icon, hint)).inner;
                    step = beside.filter(|_| return button.clicked()).or(step);
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(theme::strong(ui, title, theme::SUBTITLE_SIZE)).truncate()).explained(about);
            });
        });
    });
    if !below.is_empty()
    {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(TEXT_COLUMN);
            ui.add(egui::Label::new(theme::muted(ui, below)).truncate()).explained(&hints::map::SESSION_SUM);
        });
    }
    ui.spacing_mut().item_spacing.y = between;
    ui.add_space(6.0);
    if let Some(number) = step
    {
        view.choose(number);
        ui.ctx().request_repaint();
    }
    return is_closed;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{sample_map, sample_sessions};

    #[test]
    fn a_time_is_told_in_a_line()
    {
        let sessions = sample_sessions();
        let words = |number: usize, length: &str| return sessions.get(number).map(|session| return in_words(session, length.to_string()));
        assert_eq!(words(0, "25 min").as_deref(), Some("25 min \u{b7} 1 done \u{b7} 1 further"));
        assert_eq!(words(1, "").as_deref(), Some(""));
        assert_eq!(words(2, "").as_deref(), Some("2 done"));
    }

    /// Every word on the screen after a few frames with that map.
    fn written(panel: &mut MapPanelState, map: &ShownMap) -> Vec<String>
    {
        let context = egui::Context::default();
        let canvas = Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
        let mut words = Vec::new();
        for _ in 0..3
        {
            let input = egui::RawInput { screen_rect: Some(canvas), ..egui::RawInput::default() };
            let output = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| session_card(ui, canvas, panel, map));
            });
            words = output.shapes.iter().filter_map(|shape| match &shape.shape
            {
                egui::Shape::Text(text) => return Some(text.galley.text().to_string()),
                _ => return None,
            }).collect();
        }
        return words;
    }

    #[test]
    fn it_says_what_was_done_and_what_has_no_place_on_the_map()
    {
        let mut panel = MapPanelState::default();
        let map = sample_map();
        panel.open_last_session(0);
        assert!(written(&mut panel, &map).iter().any(|words| return words.contains("Reading your saves")));
        panel.map = Some(std::sync::Arc::new(sample_map()));
        panel.take_sessions(&sample_sessions(), (false, None));
        let words = written(&mut panel, &map);
        for expected in ["2 done", "Hilltop", "NOT ON THE MAP", "Maximum health"]
        {
            assert!(words.iter().any(|words| return words == expected), "{expected} is not in {words:?}");
        }
        assert!(panel.changes_beside.is_some());
    }
}
