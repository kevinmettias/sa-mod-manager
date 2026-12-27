use super::*;
use super::super::row::{move_up_id, rank_id, row_id};
use crate::preferences::UiPreferences;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};

const NAMES: [&str; 3] = ["alpha", "bravo", "charlie"];

/// A window with three mods in its order list, drawn frame by frame.
struct Drawn
{
    window: ManagerWindow,
    context: egui::Context,
    entries: Vec<ProfileModEntry>,
    visible: Option<BTreeSet<String>>,
}

impl Drawn
{
    fn new(name: &str) -> Self
    {
        let entry = |(order, id): (i32, &str)| {
            return ProfileModEntry { id: id.to_string(), enabled: true, load_order: order, ..Default::default() };
        };
        let mut drawn = Self {
            window: ManagerWindow::new(crate::test_support::test_fixture_root(name), UiPreferences::default()),
            context: egui::Context::default(),
            entries: (0..).zip(NAMES).map(entry).collect(),
            visible: None,
        };
        // What can be clicked in a frame is what the frame before it drew.
        drawn.frame(Vec::new());
        return drawn;
    }

    fn frame(&mut self, events: Vec<Event>) -> OrderListAsks
    {
        let mut asks = OrderListAsks::default();
        let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(900.0, 600.0));
        let input = egui::RawInput { events, screen_rect: Some(screen), ..Default::default() };
        let _ = self.context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                asks = self.window.draw_order_list(ui, &self.entries, self.visible.as_ref());
            });
        });
        return asks;
    }

    fn place(&self, id: egui::Id) -> Option<egui::Rect>
    {
        return self.context.read_response(id).map(|response| return response.rect);
    }

    fn press(&mut self, at: Pos2, is_down: bool) -> OrderListAsks
    {
        let press = Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: is_down, modifiers: Modifiers::NONE };
        return self.frame(vec![Event::PointerMoved(at), press]);
    }

    fn click(&mut self, id: egui::Id) -> OrderListAsks
    {
        let at = self.place(id).expect("it is drawn").center();
        self.frame(vec![Event::PointerMoved(at)]);
        self.press(at, true);
        return self.press(at, false);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) -> OrderListAsks
    {
        return self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
    }
}

fn order(ids: [&str; 3]) -> Option<Vec<String>>
{
    return Some(ids.map(String::from).to_vec());
}

#[test]
fn the_arrow_beside_a_mod_moves_it_up()
{
    let mut list = Drawn::new("mod-order-arrow");
    assert_eq!(list.click(move_up_id("bravo")).order, order(["bravo", "alpha", "charlie"]));
    assert!(list.place(move_up_id("alpha")).is_none(), "the first mod has nothing above it");
}

#[test]
fn a_typed_number_moves_a_mod_to_that_place()
{
    let mut list = Drawn::new("mod-order-number");
    list.click(rank_id("charlie"));
    list.frame(Vec::new());
    list.key(Key::A, Modifiers::COMMAND);
    list.frame(vec![Event::Text("1".to_string())]);
    assert_eq!(list.key(Key::Enter, Modifiers::NONE).order, order(["charlie", "alpha", "bravo"]));
}

#[test]
fn a_mod_can_be_dragged_below_another()
{
    let mut list = Drawn::new("mod-order-drag");
    let from = list.place(row_id("alpha")).expect("a row");
    let to = list.place(row_id("bravo")).expect("a row");
    // On the name, which takes no click of its own.
    let from = pos2(from.left() + 300.0, from.center().y);
    let to = pos2(from.x, to.bottom() - 4.0);
    list.frame(vec![Event::PointerMoved(from)]);
    list.press(from, true);
    for part in [0.3, 0.6, 1.0]
    {
        list.frame(vec![Event::PointerMoved(from.lerp(to, part))]);
    }
    assert_eq!(list.press(to, false).order, order(["bravo", "alpha", "charlie"]));
}

#[test]
fn a_filter_leaves_the_mods_that_match_and_holds_the_order()
{
    let mut list = Drawn::new("mod-order-filter");
    list.visible = Some(BTreeSet::from(["bravo".to_string()]));
    list.frame(Vec::new());
    list.frame(Vec::new());
    assert!(list.place(row_id("bravo")).is_some(), "the mod that matches is listed");
    assert!(list.place(row_id("alpha")).is_none());
    assert!(list.place(move_up_id("bravo")).is_none(), "its neighbour in the list is not its neighbour in the order");

    list.visible = Some(BTreeSet::new());
    list.frame(Vec::new());
    list.frame(Vec::new());
    assert!(list.place(row_id("bravo")).is_none());
}
