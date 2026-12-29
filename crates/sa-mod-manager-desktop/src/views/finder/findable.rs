//! What the search over everything can find, and in which order it shows it.

use std::collections::BTreeMap;
use std::sync::Arc;
use super::matching::{Fit, fit_of, plain};
use super::super::found_words::from_what_was_found;
use super::super::compact_text::distance_in_words;
use super::super::hint::Hint;
use super::super::hints;
use super::super::icons::Icon;
use super::super::navigation::page_look;
use super::super::state_marks::CategoryLook;
use super::super::super::state::UiTab;
use super::super::super::window::{Checklist, LibraryEntry};
use super::super::ContentCategory;
use crate::capabilities::progress::Availability;
use crate::capabilities::save_sheet::ToldValue;

/// How many of a kind are listed beside other kinds, and alone.
const BESIDE_OTHERS: usize = 6;
const ALONE: usize = 12;

/// How many of the things opened last are offered again.
pub(super) const MOST_RECENT: usize = 5;

/// What kind of thing was found, in the order of the headings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind
{
    /// What was opened last, of any kind.
    Recent,
    Page,
    Command,
    Category,
    Place,
    Item,
    /// A value of the save, in the save editor.
    Value,
    Mod,
    /// A kind of files that mods bring.
    Files,
    Profile,
    Game,
    /// What a thing of the window is and does.
    Explanation,
}

impl Kind
{
    /// The kinds that things are of.
    const ALL: [Self; 11] = [
        Self::Page, Self::Command, Self::Category, Self::Place, Self::Item, Self::Value, Self::Mod, Self::Files, Self::Profile, Self::Game,
        Self::Explanation,
    ];

    pub(super) fn title(self) -> &'static str
    {
        return match self
        {
            Self::Recent => "Opened last",
            Self::Page => "Pages",
            Self::Command => "Commands",
            Self::Category => "Categories",
            Self::Place => "Places",
            Self::Item => "Checklist and map",
            Self::Value => "Save editor",
            Self::Mod => "Mods",
            Self::Files => "Files of the mods",
            Self::Profile => "Profiles",
            Self::Game => "Games",
            Self::Explanation => "What things do",
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command
{
    StartGame,
    PlanRoute,
    ReadAgain,
    ChangeLook,
}

/// Where a line leads.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Goal
{
    Page(UiTab),
    Command(Command),
    Item { category: String, item: String, name: String, is_on_map: bool },
    Category(String),
    /// A named value of the save, by its address.
    Value(String),
    /// A district on the map, or a whole city or county.
    Place { name: String, is_region: bool },
    Mod(String),
    Files(ContentCategory),
    Profile(String),
    /// The folder of a registered game.
    Game(String),
    /// The page with a thing, and what is said of the thing.
    Explained(UiTab, &'static Hint),
    /// All that was found of a kind, on the page that lists it.
    List(Kind),
}

impl Goal
{
    /// What tells it from every other line.
    pub(super) fn key(&self) -> String
    {
        return self.mark().unwrap_or_else(|| return format!("{self:?}"));
    }

    /// What it is remembered by after it was opened. The pages and commands are
    /// in sight without a search, and a game that starts by accident is a
    /// nuisance.
    pub(super) fn mark(&self) -> Option<String>
    {
        return match self
        {
            Self::Item { category, item, .. } => Some(format!("item:{category}:{item}")),
            Self::Category(category) => Some(format!("category:{category}")),
            Self::Value(address) => Some(format!("value:{address}")),
            Self::Place { name, .. } => Some(format!("place:{name}")),
            Self::Mod(id) => Some(format!("mod:{id}")),
            Self::Page(_) | Self::Command(_) | Self::Files(_) | Self::Profile(_) | Self::Game(_) | Self::Explained(..) | Self::List(_) => None,
        };
    }
}

/// What stands before the name.
#[derive(Clone)]
pub(super) enum Sign
{
    Icon(Icon),
    Category(CategorySign),
    Mod(String),
}

/// The colour and the picture that a category has everywhere.
#[derive(Clone)]
pub(super) struct CategorySign
{
    index: usize,
    symbol: Option<String>,
    /// The icon of the game.
    icon: Option<String>,
}

impl CategorySign
{
    pub(super) fn look(&self) -> CategoryLook<'_>
    {
        return CategoryLook::new(self.index, self.symbol.as_deref()).with_icon(self.icon.as_deref());
    }
}

#[derive(Clone)]
pub(super) struct Entry
{
    pub(super) kind: Kind,
    pub(super) goal: Goal,
    pub(super) sign: Sign,
    pub(super) name: String,
    /// What is said of it behind the name.
    pub(super) told: String,
    /// What stands at the end of the line: the keys, or how far it is.
    pub(super) end: String,
    /// Words that find it too, and are not shown.
    pub(super) words: String,
    /// What comes first among those that fit as well.
    pub(super) order: (u8, u64),
    pub(super) is_done: bool,
}

impl Entry
{
    pub(super) fn new((kind, goal): (Kind, Goal), sign: Sign, name: impl Into<String>, told: impl Into<String>) -> Self
    {
        return Self {
            kind,
            goal,
            sign,
            name: name.into(),
            told: told.into(),
            end: String::new(),
            words: String::new(),
            order: (0, 0),
            is_done: false,
        };
    }
}

/// The lines under one heading.
pub(super) struct Found
{
    pub(super) kind: Kind,
    pub(super) entries: Vec<Entry>,
    /// How many more of the kind fit.
    pub(super) more: usize,
}

/// What fits the search, the kind with the best fit first. Without a search
/// there are what was opened last, the pages and the commands.
pub(super) fn find(entries: Vec<Entry>, search: &str, recent: &[String]) -> Vec<Found>
{
    let search = plain(search);
    let opened: Vec<Entry> = if search.is_empty() { opened_last(&entries, recent) } else { Vec::new() };
    let mut fitting: Vec<(Fit, Entry)> = entries
        .into_iter()
        .filter_map(|entry| {
            if search.is_empty()
            {
                return matches!(entry.kind, Kind::Page | Kind::Command).then_some((Fit::Whole, entry));
            }
            let fit = fit_of(&search, &entry.name, &format!("{} {}", entry.told, entry.words))?;
            return Some((fit, with_its_reason(entry, &search)));
        })
        .collect();
    fitting.sort_by_key(|(fit, entry)| return (*fit, entry.order));
    let mut kinds: Vec<(Fit, Found)> = Vec::new();
    for kind in Kind::ALL
    {
        let of_kind: Vec<(Fit, Entry)> = fitting.iter().filter(|(_, entry)| return entry.kind == kind).cloned().collect();
        if let Some((best, _)) = of_kind.first()
        {
            kinds.push((*best, Found { kind, entries: of_kind.into_iter().map(|(_, entry)| return entry).collect(), more: 0 }));
        }
    }
    if !opened.is_empty()
    {
        kinds.push((Fit::Whole, Found { kind: Kind::Recent, entries: opened, more: 0 }));
    }
    // What a thing does is told after the things themselves, however well its name fits.
    kinds.sort_by_key(|(best, found)| return (found.kind == Kind::Explanation, *best, found.kind));
    let has_others = kinds.len() > 1;
    return kinds
        .into_iter()
        .map(|(_, mut found)| {
            // The others are few.
            let are_many = matches!(found.kind, Kind::Item | Kind::Category | Kind::Place | Kind::Value | Kind::Mod | Kind::Explanation);
            let most = if !are_many { usize::MAX } else if has_others { BESIDE_OTHERS } else { ALONE };
            found.more = found.entries.len().saturating_sub(most);
            found.entries.truncate(most);
            return found;
        })
        .collect();
}

const BETWEEN_FACTS: &str = " \u{b7} ";

/// An item that only its hidden words fit tells the fact with them behind the rest.
fn with_its_reason(mut entry: Entry, search: &str) -> Entry
{
    let told = plain(&format!("{} {}", entry.name, entry.told));
    let untold = search.split(' ').find(|word| return !told.contains(word)).filter(|_| return entry.kind == Kind::Item);
    if let Some(word) = untold
    {
        let fact = entry.words.split(BETWEEN_FACTS).find(|fact| return plain(fact).contains(word)).unwrap_or(&entry.words);
        entry.told = format!("{}{BETWEEN_FACTS}{}", entry.told, from_what_was_found(fact, word));
    }
    return entry;
}

/// Everything that the window can explain. What it is good for and when to use it
/// finds it too.
pub(super) fn of_hints() -> impl Iterator<Item = Entry>
{
    return hints::with_their_pages().map(|(tab, hint)| {
        let mut entry = Entry::new((Kind::Explanation, Goal::Explained(tab, hint)), Sign::Icon(Icon::Help), hint.name, hint.what);
        entry.words = format!("{} {}", hint.why, hint.when);
        entry.end = page_look(tab).1.to_string();
        return entry;
    });
}

/// What is left of what was opened last, the newest first.
fn opened_last(entries: &[Entry], recent: &[String]) -> Vec<Entry>
{
    let found = recent.iter().filter_map(|mark| return entries.iter().find(|entry| return entry.goal.mark().as_ref() == Some(mark)));
    return found.take(MOST_RECENT).cloned().collect();
}

/// How much there is in a district or a region.
#[derive(Clone, Copy, Default)]
struct Tally
{
    all: usize,
    done: usize,
    now: usize,
}

impl Tally
{
    fn count(&mut self, is_done: bool, is_open: bool)
    {
        self.all = self.all.saturating_add(1);
        self.done = self.done.saturating_add(usize::from(is_done));
        self.now = self.now.saturating_add(usize::from(is_open));
    }
}

/// The districts, or the cities and counties, that something of the checklist
/// is in.
fn of_places(places: BTreeMap<&str, Tally>, is_region: bool) -> impl Iterator<Item = Entry>
{
    return places.into_iter().map(move |(name, tally)| {
        let left = tally.all.saturating_sub(tally.done);
        let told = match (left, tally.now)
        {
            (0, _) => "complete".to_string(),
            (left, 0) => format!("{left} missing"),
            (left, now) => format!("{left} missing \u{b7} {now} now"),
        };
        let mut entry = Entry::new((Kind::Place, Goal::Place { name: name.to_string(), is_region }), Sign::Icon(Icon::Map), name, told);
        entry.end = format!("{} / {}", tally.done, tally.all);
        entry.words = if is_region { "city county region place map" } else { "district place map" }.to_string();
        // A city comes before the districts whose names fit as well.
        entry.order = (u8::from(!is_region), 0);
        entry.is_done = left == 0;
        return entry;
    });
}

/// What the save editor shows first, with what the save holds.
pub(super) fn of_save(values: &[ToldValue]) -> impl Iterator<Item = Entry>
{
    return values.iter().enumerate().map(|(place, value)| {
        let mut entry = Entry::new((Kind::Value, Goal::Value(value.address.clone())), Sign::Icon(Icon::Edit), &value.name, &value.group);
        entry.end.clone_from(&value.told);
        entry.words = format!("save edit {}", value.also_called.join(" "));
        entry.order = (0, u64::try_from(place).unwrap_or(u64::MAX));
        return entry;
    });
}

/// Every item of the checklist, every category and every district.
pub(super) fn of_checklist(checklist: &Checklist) -> Vec<Entry>
{
    let mut entries = Vec::new();
    let (mut places, mut regions) = (BTreeMap::<&str, Tally>::new(), BTreeMap::<&str, Tally>::new());
    let story = checklist.report.story.as_ref();
    let categories = checklist.data.progress.categories.iter().zip(&checklist.report.categories);
    for (index, (category, report)) in categories.enumerate()
    {
        let symbol = checklist.symbols.get(&category.id).cloned();
        let sign = CategorySign { index, symbol, icon: checklist.icon_of(&category.id).map(str::to_string) };
        let left = report.total.saturating_sub(report.done);
        let told = if left == 0 { "complete".to_string() } else { format!("{left} missing") };
        let goal = (Kind::Category, Goal::Category(category.id.clone()));
        let mut own = Entry::new(goal, Sign::Category(sign.clone()), &category.name, told);
        own.end = format!("{} / {}", report.done, report.total);
        own.is_done = left == 0;
        entries.push(own);
        for (place_in, item) in category.items.iter().enumerate().filter(|(_, item)| return category.is_listed(report, &item.id))
        {
            let is_done = report.item_states.get(place_in).copied().flatten() == Some(true);
            let place = checklist.place(index, place_in);
            let area = place.and_then(|place| return place.area.as_deref());
            let person = story.and_then(|story| return story.giver_of(&category.id, &item.id));
            let shown_area = area.filter(|area| return !item.name.contains(area));
            let told = [Some(category.name.as_str()), person, shown_area].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
            let is_on_map = place.is_some() || checklist.is_on_map(&category.id, &item.id);
            let goal = Goal::Item { category: category.id.clone(), item: item.id.clone(), name: item.name.clone(), is_on_map };
            let icon = checklist.icon_of_item(&category.id, &item.id).map(str::to_string);
            let mut entry = Entry::new((Kind::Item, goal), Sign::Category(CategorySign { icon, ..sign.clone() }), &item.name, told);
            let distance = place.and_then(|place| return place.distance);
            let when = story.and_then(|story| return story.of(&category.id, &item.id)).map(|standing| return &standing.availability);
            // cast: allow a distance is whole metres here, far below what a u64 holds
            let rank = rank_of(is_done, when);
            // Without a story there is no telling what can be done now.
            let is_open = rank == 0 && when.is_some();
            let region = place.and_then(|place| return place.region.as_deref());
            for (tallies, name) in [(&mut places, area), (&mut regions, region)]
            {
                if let Some(name) = name
                {
                    tallies.entry(name).or_default().count(is_done, is_open);
                }
            }
            entry.order = (rank, distance.map_or(u64::MAX, |distance| return distance.max(0.0) as u64));
            entry.end = end_of(is_done, when, distance.filter(|_| return checklist.is_in_metres));
            entry.is_done = is_done;
            let facts = story.and_then(|story| return story.of(&category.id, &item.id)).map(|standing| return &standing.facts);
            entry.words = facts.map(|facts| return facts.searched().collect::<Vec<_>>().join(BETWEEN_FACTS)).unwrap_or_default();
            entries.push(entry);
        }
    }
    // Where the game names no district it gives the name of the city.
    places.retain(|name, _| return !regions.contains_key(name));
    entries.extend(of_places(regions, true));
    entries.extend(of_places(places, false));
    return entries;
}

/// What can be done now comes first, and what is done last.
fn rank_of(is_done: bool, when: Option<&Availability>) -> u8
{
    return match when
    {
        _ if is_done => 3,
        Some(Availability::Missed { .. }) => 2,
        Some(Availability::Later(_)) => 1,
        Some(Availability::Now { .. } | Availability::Unsaid) | None => 0,
    };
}

fn end_of(is_done: bool, when: Option<&Availability>, distance: Option<f64>) -> String
{
    return match when
    {
        _ if is_done => "done".to_string(),
        Some(Availability::Missed { .. }) => "missed".to_string(),
        Some(Availability::Later(_)) => "later".to_string(),
        Some(Availability::Now { .. } | Availability::Unsaid) | None =>
        {
            distance.and_then(|distance| return distance_in_words(distance, true)).unwrap_or_default()
        }
    };
}

/// The kinds of files that mods bring, each with how many the profile has of it
/// where the files were read.
pub(super) fn of_files(kinds: &[ContentCategory], count: impl Fn(&ContentCategory) -> Option<usize>) -> Vec<Entry>
{
    return kinds
        .iter()
        .map(|kind| {
            let count = count(kind);
            let told = match count
            {
                Some(0) => "None in this profile".to_string(),
                Some(1) => "1 file in this profile".to_string(),
                Some(count) => format!("{count} files in this profile"),
                None => "What the mods of this profile bring".to_string(),
            };
            let mut entry = Entry::new((Kind::Files, Goal::Files(kind.clone())), Sign::Icon(Icon::Content), kind.label(), told);
            entry.words = format!("{} files", kind.id());
            entry.order = (u8::from(count == Some(0)), 0);
            return entry;
        })
        .collect();
}

/// Every imported mod.
pub(super) fn of_library(library: &Arc<Vec<LibraryEntry>>, is_in_profile: impl Fn(&str) -> bool) -> Vec<Entry>
{
    return library
        .iter()
        .map(|own| {
            let author = own.display.author.clone().unwrap_or_default();
            let goal = (Kind::Mod, Goal::Mod(own.id.clone()));
            let mut entry = Entry::new(goal, Sign::Mod(own.id.clone()), &own.display.title, author);
            entry.words = format!("{} mod", own.id);
            let is_in = is_in_profile(&own.id);
            entry.end = if is_in { "in the profile" } else { "not in the profile" }.to_string();
            entry.order = (u8::from(!is_in), 0);
            return entry;
        })
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    fn entry(kind: Kind, name: &str, told: &str, order: (u8, u64)) -> Entry
    {
        return Entry { order, ..Entry::new((kind, Goal::Mod(name.to_string())), Sign::Icon(Icon::Map), name, told) };
    }

    fn names(found: &[Found]) -> Vec<(&'static str, Vec<&str>)>
    {
        return found.iter().map(|found| return (found.kind.title(), found.entries.iter().map(|entry| return entry.name.as_str()).collect())).collect();
    }

    #[test]
    fn the_kind_with_the_best_fit_comes_first_and_the_nearest_item_leads()
    {
        let entries = vec![
            entry(Kind::Page, "Map", "", (0, 0)),
            entry(Kind::Item, "Ganton (oyster 3)", "Oysters", (0, 900)),
            entry(Kind::Item, "Ganton (tag 1)", "Tags", (3, 10)),
            entry(Kind::Item, "Ganton (jump 2)", "Jumps", (0, 100)),
            entry(Kind::Mod, "A map of Ganton", "", (0, 0)),
        ];
        let found = find(entries.clone(), "ganton", &[]);
        assert_eq!(names(&found), [
            ("Checklist and map", vec!["Ganton (jump 2)", "Ganton (oyster 3)", "Ganton (tag 1)"]),
            ("Mods", vec!["A map of Ganton"]),
        ]);
        assert_eq!(names(&find(entries.clone(), "map", &[])), [("Pages", vec!["Map"]), ("Mods", vec!["A map of Ganton"])]);
        assert_eq!(names(&find(entries.clone(), " ", &[])), [("Pages", vec!["Map"])], "without words there are the pages");
        assert!(find(entries, "nothing of this", &[]).is_empty());
    }

    #[test]
    fn an_item_that_is_found_by_what_is_said_of_it_tells_that()
    {
        let mut car = entry(Kind::Item, "Backhoe", "Chop shop vehicles", (0, 0));
        car.words = ["Drives about in the Barrio District", "$2,000 and 500 respect"].join(BETWEEN_FACTS);
        let told = |search: &str| return find(vec![car.clone()], search, &[]).first().and_then(|found| return Some(found.entries.first()?.told.clone()));
        assert_eq!(told("barrio").as_deref(), Some("Chop shop vehicles \u{b7} Drives about in the Barrio District"));
        assert_eq!(told("backhoe").as_deref(), Some("Chop shop vehicles"), "its name says why");
        assert_eq!(told("yacht"), None);
    }

    #[test]
    fn what_was_opened_last_comes_before_the_pages()
    {
        let entries = vec![entry(Kind::Page, "Map", "", (0, 0)), entry(Kind::Mod, "Trees", "", (0, 0)), entry(Kind::Mod, "Roads", "", (0, 0))];
        let recent = ["mod:Roads", "mod:Gone since then", "mod:Trees"].map(str::to_string);
        assert_eq!(names(&find(entries.clone(), "", &recent)), [("Opened last", vec!["Roads", "Trees"]), ("Pages", vec!["Map"])]);
        assert_eq!(names(&find(entries, "tree", &recent)), [("Mods", vec!["Trees"])]);
        assert_eq!(Goal::Command(Command::StartGame).mark(), None, "Enter never starts the game by accident");
    }

    #[test]
    fn a_district_tells_what_is_left_in_it()
    {
        let places = BTreeMap::from([("Ganton", Tally { all: 9, done: 4, now: 2 }), ("Jefferson", Tally { all: 3, done: 3, now: 0 })]);
        let entries: Vec<Entry> = of_places(places, false).collect();
        let lines: Vec<[&str; 3]> = entries.iter().map(|entry| return [entry.name.as_str(), entry.told.as_str(), entry.end.as_str()]).collect();
        assert_eq!(lines, [["Ganton", "5 missing \u{b7} 2 now", "4 / 9"], ["Jefferson", "complete", "3 / 3"]]);
        assert_eq!(entries.iter().map(|entry| return entry.is_done).collect::<Vec<_>>(), [false, true]);
    }

    #[test]
    fn a_value_of_the_save_is_found_by_its_name_and_its_group()
    {
        let value = |group: &str, name: &str, told: &str| {
            return ToldValue { group: group.to_string(), name: name.to_string(), also_called: vec!["cash".to_string()], address: format!("{group}.{name}"), value: String::new(), told: told.to_string() };
        };
        let values = [value("Player", "Money", "7120 $"), value("Ammo", "Pistol", "1498"), value("Ammo", "Sniper rifle", "")];
        let entries: Vec<Entry> = of_save(&values).collect();
        assert_eq!(names(&find(entries.clone(), "money", &[])), [("Save editor", vec!["Money"])]);
        assert_eq!(names(&find(entries.iter().take(1).cloned().collect(), "cash", &[])), [("Save editor", vec!["Money"])], "by its other name");
        assert_eq!(names(&find(entries.clone(), "ammo", &[])), [("Save editor", vec!["Pistol", "Sniper rifle"])], "in the order of the page");
        assert_eq!(entries.iter().map(|entry| return entry.end.as_str()).collect::<Vec<_>>(), ["7120 $", "1498", ""]);
    }

    #[test]
    fn a_kind_of_files_is_found_and_says_how_many_there_are()
    {
        let kinds = ["cleo", "asi"].map(|id| return ContentCategory::parse(id).fixture("a category id"));
        let count = |kind: &ContentCategory| return Some(if kind.id() == "cleo" { 12 } else { 0 });
        let found = find(of_files(&kinds, count), "cleo", &[]);
        assert_eq!(found.len(), 1);
        let entry = found.first().and_then(|found| return found.entries.first()).fixture("the scripts");
        let cleo = kinds.first().cloned().fixture("the first kind");
        assert_eq!((entry.told.as_str(), &entry.goal), ("12 files in this profile", &Goal::Files(cleo)));
        assert!(of_files(&kinds, |_| return None).iter().all(|entry| return entry.told == "What the mods of this profile bring"));
    }

    #[test]
    fn a_kind_does_not_push_the_others_out_and_says_how_many_more_there_are()
    {
        let mut entries: Vec<Entry> = (0..40).map(|number| return entry(Kind::Item, &format!("Tag {number}"), "", (0, number))).collect();
        assert_eq!(find(entries.clone(), "tag", &[]).first().map(|found| return (found.entries.len(), found.more)), Some((ALONE, 40 - ALONE)));
        entries.push(entry(Kind::Mod, "Tags of Los Santos", "", (0, 0)));
        let found = find(entries, "tag", &[]);
        assert_eq!(found.iter().map(|found| return (found.entries.len(), found.more)).collect::<Vec<_>>(), [(BESIDE_OTHERS, 40 - BESIDE_OTHERS), (1, 0)]);
    }
}
