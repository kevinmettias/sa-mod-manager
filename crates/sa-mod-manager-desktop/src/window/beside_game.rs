//! The small window beside a running game: how the whole window becomes it and comes
//! back, and that it stays above the game where the player wants that.

use eframe::egui::{self, Pos2, Vec2, ViewportCommand, WindowLevel, pos2, vec2};
use serde::{Deserialize, Serialize};
use super::super::state::UiTab;
use super::{ManagerWindow, MarkerKey};

/// The pages of the whole window need so much room.
pub(super) const LEAST_WHOLE: Vec2 = vec2(720.0, 480.0);

/// The small window: how it opens first, and how small it can be.
const USUAL: Vec2 = vec2(400.0, 800.0);
const LEAST: Vec2 = vec2(340.0, 360.0);

/// A side no screen has.
const LONGEST: f32 = 4000.0;

/// Between the small window and the corner of the whole one, in which it opens.
const FROM_CORNER: f32 = 16.0;

/// How the player likes the small window, which is kept with the preferences.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BesideGameLook
{
    width: f32,
    height: f32,
    /// It stays above every other window, and so above the game.
    pub(crate) is_above: bool,
}

impl Default for BesideGameLook
{
    fn default() -> Self
    {
        return Self { width: USUAL.x, height: USUAL.y, is_above: true };
    }
}

impl BesideGameLook
{
    fn size(self) -> Vec2
    {
        let side = |side: f32, usual: f32| return if side.is_finite() { side } else { usual };
        return vec2(
            side(self.width, USUAL.x).clamp(LEAST.x, LEAST_WHOLE.x),
            side(self.height, USUAL.y).clamp(LEAST.y, LONGEST),
        );
    }

    fn level(self) -> WindowLevel
    {
        return if self.is_above { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    }
}

/// The whole window, as it was before it became the small one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WholeWindow
{
    tab: UiTab,
    size: Vec2,
    corner: Option<Pos2>,
    is_maximized: bool,
}

#[derive(Debug, Default)]
pub(crate) struct BesideGame
{
    /// There while the small window is open.
    before: Option<WholeWindow>,
    pub(crate) look: BesideGameLook,
    /// Where the player wants to go. The map then shows only the way there.
    pub(crate) picked: Option<MarkerKey>,
}

impl BesideGame
{
    pub(super) fn with(look: BesideGameLook) -> Self
    {
        return Self { look, ..Self::default() };
    }

    pub(crate) fn is_open(&self) -> bool
    {
        return self.before.is_some();
    }

    /// The page and the size that the whole window is remembered with.
    pub(super) fn whole(&self) -> Option<(UiTab, [f32; 2])>
    {
        return self.before.map(|before| return (before.tab, before.size.into()));
    }

    /// Go to this place, or no longer.
    pub(crate) fn turn(&mut self, place: MarkerKey)
    {
        self.picked = if self.picked.as_ref() == Some(&place) { None } else { Some(place) };
    }

    /// The player made it so large. While the whole window shrinks it is larger than
    /// the small one ever is, and that is no wish of anybody.
    pub(super) fn take_size(&mut self, size: Vec2)
    {
        if size.x < LEAST_WHOLE.x
        {
            (self.look.width, self.look.height) = (size.x, size.y);
        }
    }

    /// What makes the whole window the small one.
    fn shrink(&mut self, whole: WholeWindow, right: Option<Pos2>) -> Vec<ViewportCommand>
    {
        let size = self.look.size();
        self.before = Some(whole);
        let corner = right.map(|right| return pos2(right.x - size.x - FROM_CORNER, right.y + FROM_CORNER));
        let commands = [
            // One that fills the screen has a size of its own.
            whole.is_maximized.then_some(ViewportCommand::Maximized(false)),
            Some(ViewportCommand::MinInnerSize(LEAST)),
            Some(ViewportCommand::InnerSize(size)),
            corner.map(ViewportCommand::OuterPosition),
            Some(ViewportCommand::WindowLevel(self.look.level())),
        ];
        return commands.into_iter().flatten().collect();
    }

    /// What makes it the whole window again, as that was before.
    fn grow(&mut self) -> Vec<ViewportCommand>
    {
        self.picked = None;
        let Some(whole) = self.before.take() else
        {
            return Vec::new();
        };
        let commands = [
            Some(ViewportCommand::WindowLevel(WindowLevel::Normal)),
            Some(ViewportCommand::InnerSize(whole.size)),
            Some(ViewportCommand::MinInnerSize(LEAST_WHOLE)),
            whole.corner.map(ViewportCommand::OuterPosition),
            whole.is_maximized.then_some(ViewportCommand::Maximized(true)),
        ];
        return commands.into_iter().flatten().collect();
    }

    /// Whether it stays above the game, from now on.
    pub(crate) fn turn_above(&mut self, context: &egui::Context)
    {
        self.look.is_above = !self.look.is_above;
        context.send_viewport_cmd(ViewportCommand::WindowLevel(self.look.level()));
    }
}

impl ManagerWindow
{
    /// Become the small window beside the game.
    pub(crate) fn go_beside_game(&mut self, context: &egui::Context)
    {
        if self.beside_game.is_open()
        {
            return;
        }
        let (area, is_maximized) = context.input(|input| {
            return (input.viewport().outer_rect, input.viewport().maximized == Some(true));
        });
        let whole = WholeWindow { tab: self.tab, size: self.window_size.into(), corner: area.map(|area| return area.min), is_maximized };
        // What it shows is the checklist, and any other page needs the whole window.
        self.tab = UiTab::Completion;
        for command in self.beside_game.shrink(whole, area.map(|area| return area.right_top()))
        {
            context.send_viewport_cmd(command);
        }
    }

    /// Become the whole window again, on this page, or on the one it had before.
    pub(crate) fn leave_beside_game(&mut self, context: &egui::Context, tab: Option<UiTab>)
    {
        let before = self.beside_game.before.map(|before| return before.tab);
        for command in self.beside_game.grow()
        {
            context.send_viewport_cmd(command);
        }
        self.tab = tab.or(before).unwrap_or(self.tab);
    }

    /// Whatever opens another page or asks something needs the whole window.
    pub(super) fn leave_beside_game_when_needed(&mut self, context: &egui::Context)
    {
        if self.beside_game.is_open() && (self.tab != UiTab::Completion || self.is_asking() || self.finder.is_open)
        {
            self.leave_beside_game(context, Some(self.tab));
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn whole(is_maximized: bool) -> WholeWindow
    {
        return WholeWindow { tab: UiTab::Map, size: vec2(1400.0, 900.0), corner: Some(pos2(100.0, 50.0)), is_maximized };
    }

    #[test]
    fn the_small_window_opens_in_the_corner_of_the_whole_one_and_leaves_it_as_it_was()
    {
        let mut beside = BesideGame::default();
        assert_eq!(beside.shrink(whole(false), Some(pos2(1500.0, 50.0))), [
            ViewportCommand::MinInnerSize(LEAST),
            ViewportCommand::InnerSize(USUAL),
            ViewportCommand::OuterPosition(pos2(1084.0, 66.0)),
            ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop),
        ]);
        assert!(beside.is_open());
        assert_eq!(beside.whole(), Some((UiTab::Map, [1400.0, 900.0])), "that is what is remembered meanwhile");
        assert_eq!(beside.grow(), [
            ViewportCommand::WindowLevel(WindowLevel::Normal),
            ViewportCommand::InnerSize(vec2(1400.0, 900.0)),
            ViewportCommand::MinInnerSize(LEAST_WHOLE),
            ViewportCommand::OuterPosition(pos2(100.0, 50.0)),
        ]);
        assert!(!beside.is_open());
        assert!(beside.grow().is_empty(), "there is nothing to leave");
    }

    #[test]
    fn a_window_that_fills_the_screen_does_so_again_afterwards()
    {
        let mut beside = BesideGame::default();
        assert_eq!(beside.shrink(whole(true), None).first(), Some(&ViewportCommand::Maximized(false)), "before it gets another size");
        assert_eq!(beside.grow().last(), Some(&ViewportCommand::Maximized(true)));
    }

    #[test]
    fn it_keeps_the_size_the_player_gave_it_and_no_other()
    {
        let mut beside = BesideGame::default();
        beside.take_size(vec2(1400.0, 900.0));
        assert_eq!(beside.look.size(), USUAL, "the whole window still shrinks");
        beside.take_size(vec2(460.0, 620.0));
        assert_eq!(beside.look.size(), vec2(460.0, 620.0));
        let of = |width: f32, height: f32| return BesideGameLook { width, height, is_above: false }.size();
        assert_eq!(of(1.0, 90_000.0), vec2(LEAST.x, LONGEST), "a file can say anything");
        assert_eq!(of(f32::NAN, 500.0), vec2(USUAL.x, 500.0));
    }

    #[test]
    fn a_place_is_picked_and_let_go_with_the_same_click()
    {
        let place = |item: &str| return MarkerKey { category: "races".to_string(), item: item.to_string() };
        let mut beside = BesideGame::default();
        beside.turn(place("one"));
        beside.turn(place("two"));
        assert_eq!(beside.picked, Some(place("two")));
        beside.turn(place("two"));
        assert_eq!(beside.picked, None);
    }
}
