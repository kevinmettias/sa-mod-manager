//! Tests of the lines of the file tree: what they say, and what a click on them asks for.

use super::*;
use crate::prelude::{ContentCategory, FixtureValue};
use crate::window::FileWish;

const SIZE: Vec2 = vec2(900.0, 600.0);

fn entry(target: &str, providers: &[&str]) -> ContentEntry
{
    return ContentEntry {
        target: target.to_string(),
        category: ContentCategory::parse("data").fixture("a category id"),
        providers: providers.iter().map(|id| return (*id).to_string()).collect(),
        claims: Vec::new(),
    };
}

fn sample() -> Vec<ContentEntry>
{
    return vec![entry("data/handling.cfg", &["base", "cars"]), entry("data/water.dat", &["base"]), entry("models/car.dff", &["cars"])];
}

/// The list on a page of its own, with a pointer.
struct Page
{
    context: egui::Context,
    entries: Vec<ContentEntry>,
    names: BTreeMap<String, String>,
    rules: Vec<WinnerRule>,
    listed: ListedFiles,
}

impl Page
{
    fn of(order: FileOrder, rules: &[[&str; 2]]) -> Self
    {
        let entries = sample();
        let names = BTreeMap::from([["base", "Base Pack"], ["cars", "Better Cars"]].map(|names| return (names[0].to_string(), names[1].to_string())));
        let wish = FileWish { order, only_shared: order == FileOrder::Mods, ..FileWish::default() };
        let listed = ListedFiles::of(wish, &entries, &names, &["base".to_string(), "cars".to_string()], None);
        let rules = rules.iter().map(|[pattern, id]| return ((*pattern).to_string(), (*id).to_string())).collect();
        return Self { context: egui::Context::default(), entries, names, rules, listed };
    }

    /// One frame: what was asked for, and every text with its place.
    fn frame(&self, events: Vec<egui::Event>) -> (Option<TreeAsk>, Vec<(String, Rect)>)
    {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, SIZE)), events, ..egui::RawInput::default() };
        let mut ask = None;
        let output = self.context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let look = TreeLook { entries: &self.entries, names: &self.names, pictures: &BTreeMap::new(), rules: &self.rules, newcomer: None };
                let rows = self.listed.rows(&BTreeMap::new());
                ask = tree_list(ui, &self.listed, &rows, &look, |_| {});
            });
        });
        let mut texts = Vec::new();
        for clipped in &output.shapes
        {
            collect(&clipped.shape, &mut texts);
        }
        return (ask, texts);
    }

    /// Where `text` stands. The last one, where it stands several times: what lies on top.
    fn place(&self, text: &str) -> egui::Pos2
    {
        let texts = self.frame(Vec::new()).1;
        let found = texts.iter().rev().find(|(shown, _)| return shown == text);
        assert!(found.is_some(), "{text} is not shown: {texts:?}");
        return found.fixture("the text").1.center();
    }

    fn click(&self, text: &str, button: egui::PointerButton) -> Option<TreeAsk>
    {
        let pos = self.place(text);
        let press = |pressed| return egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::default() };
        self.frame(vec![egui::Event::PointerMoved(pos)]);
        self.frame(vec![press(true)]);
        return self.frame(vec![press(false)]).0;
    }

    fn told(&self) -> Vec<String>
    {
        return self.frame(Vec::new()).1.into_iter().map(|(text, _)| return text).collect();
    }
}

fn collect(shape: &egui::Shape, texts: &mut Vec<(String, Rect)>)
{
    match shape
    {
        egui::Shape::Text(text) => texts.push((text.galley.text().to_string(), text.visual_bounding_rect())),
        egui::Shape::Vec(shapes) =>
        {
            for inner in shapes
            {
                collect(inner, texts);
            }
        }
        _ => {}
    }
}

#[test]
fn a_shared_file_names_its_winner_and_the_mods_it_wins_over()
{
    let told = Page::of(FileOrder::Folders, &[]).told();
    assert!(told.contains(&"Better Cars over Base Pack".to_string()), "{told:?}");
    let by_mod = Page::of(FileOrder::Mods, &[]).told();
    assert!(by_mod.contains(&"Better Cars wins".to_string()), "for the mod whose copy is covered: {by_mod:?}");
    assert!(by_mod.contains(&"Wins over Base Pack".to_string()), "for the one that wins: {by_mod:?}");
    assert!(by_mod.iter().any(|text| return text.starts_with("Wins 0 of 1 shared")) && by_mod.iter().any(|text| return text.starts_with("Wins 1 of 1 shared")), "{by_mod:?}");
}

#[test]
fn a_click_on_a_folder_folds_it()
{
    let page = Page::of(FileOrder::Folders, &[]);
    assert_eq!(page.click("models", egui::PointerButton::Primary), Some(TreeAsk::Fold { key: "/models".to_string(), is_open: false }));
}

#[test]
fn the_menu_of_a_shared_file_gives_it_to_another_mod()
{
    let page = Page::of(FileOrder::Folders, &[]);
    assert_eq!(page.click("handling.cfg", egui::PointerButton::Secondary), None);
    let told = page.told();
    assert!(told.contains(&"Which mod wins this file".to_string()), "{told:?}");
    assert!(!told.contains(&"Go by the order of the mods again".to_string()), "no rule is there to forget: {told:?}");
    let asked = page.click("Base Pack", egui::PointerButton::Primary);
    assert_eq!(asked, Some(TreeAsk::Winner { target: "data/handling.cfg".to_string(), id: "base".to_string() }));
}

#[test]
fn a_rule_for_one_file_can_be_forgotten_and_one_for_several_is_left_alone()
{
    let page = Page::of(FileOrder::Folders, &[["Data\\Handling.cfg", "cars"]]);
    page.click("handling.cfg", egui::PointerButton::Secondary);
    let asked = page.click("Go by the order of the mods again", egui::PointerButton::Primary);
    assert_eq!(asked, Some(TreeAsk::ByOrder { pattern: "Data\\Handling.cfg".to_string() }));
    let page = Page::of(FileOrder::Folders, &[["data/*", "cars"]]);
    page.click("handling.cfg", egui::PointerButton::Secondary);
    assert_eq!(page.click("Base Pack", egui::PointerButton::Primary), None, "a second rule could leave the file without a winner");
}
