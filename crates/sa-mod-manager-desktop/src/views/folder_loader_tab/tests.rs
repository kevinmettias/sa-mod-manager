//! The page of the loader: what it says about folders that have the same files, and
//! what a click, a drag and the switch do to their numbers.

use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use std::collections::BTreeMap;
use super::super::shown_words::{press, shown_words};
use super::ladder_list::ladder_list;
use super::{LoaderAsk, LoaderLook, beside_ladder};
use crate::window::{LadderRow, LoaderLadder, Meeting};

fn row(folder: &str, name: &str, priority: i32, (won, shared): (usize, usize)) -> LadderRow
{
    return LadderRow { folder: folder.to_string(), mod_id: folder.to_string(), name: name.to_string(), priority, is_pinned: false, files: 4, kinds: Vec::new(), shared, won };
}

fn meeting(folders: &[&str], files: &[&str], is_tied: bool) -> Meeting
{
    let owned = |words: &[&str]| return words.iter().map(|word| return (*word).to_string()).collect();
    return Meeting { folders: owned(folders), is_tied, files: owned(files) };
}

fn three_folders() -> LoaderLadder
{
    return LoaderLadder::made_up(
        vec![row("roads", "Sharp Roads", 90, (2, 2)), row("cars", "Better Cars", 50, (1, 1)), row("pack", "Big Pack", 10, (0, 3)), row("old", "Old Trees", 0, (0, 0))],
        vec![meeting(&["roads", "pack"], &["road.txd", "kerb.txd"], false), meeting(&["cars", "pack"], &["cheetah.dff"], false)],
    );
}

fn look<'a>(ladder: &'a LoaderLadder, picked: Option<&'a str>) -> LoaderLook<'a>
{
    return LoaderLook { ladder, loader: "Crate Loader", limit: 100, picked, pictures: BTreeMap::new(), log: None };
}

/// Both sides, one below the other.
fn draw(context: &egui::Context, look: &LoaderLook<'_>, asks: &mut Vec<LoaderAsk>)
{
    egui::CentralPanel::default().show(context, |ui| {
        ladder_list(ui, look, asks);
        beside_ladder(ui, look, asks);
    });
}

#[test]
fn it_tells_who_wins_and_what_is_not_loaded()
{
    let ladder = three_folders();
    let words = shown_words(|context| draw(context, &look(&ladder, None), &mut Vec::new()));
    for told in ["Sharp Roads", "wins 2 of 2", "wins 0 of 3", "Sharp Roads wins over Big Pack", "Better Cars wins over Big Pack", "cheetah.dff", "2 files", "NOT LOADED", "Old Trees"]
    {
        assert!(words.contains(told), "{told:?} is missing: {words}");
    }
    let words = shown_words(|context| draw(context, &look(&ladder, Some("cars")), &mut Vec::new()));
    assert!(words.contains("Number 50, place 2 of 3"), "{words}");
    assert!(!words.contains("Sharp Roads wins"), "only what is about the folder that is looked at: {words}");
}

#[test]
fn a_click_looks_at_a_folder_and_a_second_one_at_all_of_them_again()
{
    let ladder = three_folders();
    let mut asks = Vec::new();
    press(|context| draw(context, &look(&ladder, None), &mut asks), "Better Cars");
    assert_eq!(asks, [LoaderAsk::Pick(Some("cars".to_string()))]);
    asks.clear();
    // The words also stand beside the ladder, and those are drawn last.
    press(|context| egui::CentralPanel::default().show(context, |ui| ladder_list(ui, &look(&ladder, Some("cars")), &mut asks)).inner, "Better Cars");
    assert_eq!(asks, [LoaderAsk::Pick(None)]);
}

#[test]
fn a_folder_that_is_dragged_up_wins_over_those_below_its_new_place()
{
    let ladder = three_folders();
    let context = egui::Context::default();
    let mut asks = Vec::new();
    let mut frame = |events: Vec<Event>| {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))), events, ..RawInput::default() };
        let _ = context.run(input, |context| draw(context, &look(&ladder, None), &mut asks));
    };
    let button = |pos: Pos2, pressed: bool| return Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    // The third row, by its name, to the upper half of the second.
    let (from, to) = (pos2(400.0, 150.0), pos2(400.0, 78.0));
    frame(Vec::new());
    frame(vec![Event::PointerMoved(from)]);
    frame(vec![button(from, true)]);
    frame(vec![Event::PointerMoved(pos2(400.0, 120.0))]);
    frame(vec![Event::PointerMoved(to)]);
    frame(vec![Event::PointerMoved(to)]);
    frame(vec![button(to, false)]);
    assert_eq!(asks, [LoaderAsk::Numbers(vec![("pack".to_string(), 70)])]);
}

#[test]
fn letting_another_folder_win_changes_as_few_numbers_as_it_can()
{
    let ladder = three_folders();
    let [roads, cars] = ladder.clashes.as_slice() else { panic!("two groups of folders meet") };
    assert_eq!(ladder.won_by(cars, "pack", 100), [("pack".to_string(), 70)]);
    assert_eq!(ladder.won_by(roads, "pack", 100), [("pack".to_string(), 96)]);
    assert!(ladder.won_by(roads, "roads", 100).is_empty(), "it wins already");

    let tied = LoaderLadder::made_up(vec![row("a", "A", 50, (0, 1)), row("b", "B", 50, (0, 1))], vec![meeting(&["a", "b"], &["x.txd"], true)]);
    let words = shown_words(|context| draw(context, &look(&tied, None), &mut Vec::new()));
    assert!(words.contains("nobody can say which of them wins"), "{words}");
    let [only] = tied.clashes.as_slice() else { panic!("one group of folders meets") };
    assert_eq!(tied.won_by(only, "a", 100), [("a".to_string(), 76)]);
    assert_eq!(tied.won_by(only, "b", 100), [("b".to_string(), 76)]);
}
