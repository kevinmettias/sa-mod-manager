//! What the markers take over from the checklist of a save.

use crate::progress::{Availability, Ending, Facts, ItemStanding, LowSkill, PlacedItems, ProgressLayout, ProgressReport, evaluate_progress, parse_progress};
use crate::save_layout::{AnnotatedLayout, UsedPackage};
use crate::world_map::model::{ChecklistPlaces, Grounded, Landmarks, MapMarker, MarkerState, PlayerPlace, StartPlace, WorldMapModel, player_places, says_where_it_is};
use crate::world_map::route::{StopOrder, Ways, stops_through, RouteChoice};
use crate::world_map::closed::closed_in;
use crate::world_map::schema::parse_world_map;
use crate::world_map::tally::Tally;
use crate::world_map::{ChosenBy, ClosedArea, Danger, MarkerPosition, NumberedPlaces, Opening, PlaceNumbers, nearest_player};
use std::sync::Arc;

/// A save that counts delivered cars and names the homes that are owned.
const SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 4 }
endian = "little"

[[format.field]]
path = "delivered"
at = 0
type = "u8"

[[format.array]]
path = "homes"
at = 1
count = 3
stride = 1
element = { type = "u8" }
"#;

const CHECKLIST: &str = r#"
[[category]]
id = "cars"
name = "Exports"
items = { count = 3, id_format = "car-{}" }
state = { count_field = "delivered" }

[[category]]
id = "homes"
name = "Safe houses"
items = { count = 3, id_format = "home-{}" }
state = { array = "homes" }
"#;

const MAP: &str = r#"
[image]
source = { codec = "demo.map", name = "map" }

[transform]
image_y_down = true
world_min = [-10.0, -10.0]
world_max = [10.0, 10.0]

[[layer]]
category = "cars"
position = { codec = "demo.cars" }
"#;

fn read(bytes: &[u8; 4]) -> (AnnotatedLayout, ProgressLayout, ProgressReport)
{
    let save = crate::save_layout::parse_save_layout(SAVE).expect("the save layout parses");
    let annotated = save.match_file("slot", 4).expect("the format matches").interpret(bytes).expect("the save is read");
    let progress = parse_progress(CHECKLIST).expect("the checklist parses");
    let report = evaluate_progress(&progress, &annotated, &Default::default());
    return (annotated, progress, report);
}

/// Every item of the checklist as a marker, in a row.
fn markers(progress: &ProgressLayout, report: &ProgressReport) -> Vec<MapMarker>
{
    let mut markers = Vec::new();
    for category in &progress.categories
    {
        for item in &category.items
        {
            let mut marker = MapMarker {
                package: "demo".to_string(),
                category: category.id.clone(),
                item_id: item.id.clone(),
                item_name: item.name.clone(),
                state: MarkerState::Unknown,
                world: Some([f64::from(u32::try_from(markers.len()).expect("a few")), 0.0]),
                area: None,
                region: None,
                beside: None,
                standing: None,
                person: None,
                icon: None,
                characters: Vec::new(),
                others: Vec::new(),
                numbered: None,
                end: None,
                is_left_out: false,
                is_perhaps_missing: false,
                is_needed: None,
            };
            marker.restate(progress, report);
            markers.push(marker);
        }
    }
    return markers;
}

fn model(report: ProgressReport, markers: Vec<MapMarker>) -> WorldMapModel
{
    return WorldMapModel {
        beside_save: None,
        package: UsedPackage { id: "demo".to_string(), version: "1".to_string(), content_identity: "sha256:0".to_string() },
        layout: parse_world_map(MAP).expect("the map parses"),
        progress: report,
        gains: Default::default(),
        markers,
        players: Vec::new(),
        unmarkable: Default::default(),
        landmarks: Default::default(),
        venues: Vec::new(),
        closed: Vec::new(),
        territories: None,
        explored: None,
        image: None,
        image_source_identity: None,
        icons: Default::default(),
    };
}

fn open_ids(markers: &[MapMarker]) -> Vec<&str>
{
    return markers.iter().filter(|marker| return marker.is_open()).map(|marker| return marker.item_id.as_str()).collect();
}

#[test]
fn a_map_reaches_to_the_edge_of_its_picture_and_to_what_lies_beyond_it()
{
    let (_, progress, report) = read(&[0; 4]);
    let mut model = model(report.clone(), markers(&progress, &report));
    model.markers.iter_mut().for_each(|marker| marker.world = None);
    assert_eq!(model.reach(), None, "without a picture nobody knows");
    model.image = Some(crate::world_map::MapImage { width: 200, height: 100, rgba: Vec::new() });
    let rounded = |reach: Option<[[f64; 2]; 2]>| return reach.expect("a picture").map(|place| return place.map(f64::round));
    assert_eq!(rounded(model.reach()), [[-10.0, -10.0], [10.0, 10.0]]);
    model.markers.first_mut().expect("a marker").world = Some([25.0, -3.0]);
    assert_eq!(rounded(model.reach()), [[-10.0, -10.0], [25.0, 10.0]], "an island beyond the edge");
}

#[test]
fn a_marker_moves_when_a_newer_save_has_another_place_for_its_item()
{
    let (first, progress, report) = read(&[0; 4]);
    let (second, _, _) = read(&[0, 1, 0, 0]);
    let mut marker = markers(&progress, &report).into_iter().find(|marker| return marker.category == "homes").expect("a home");
    let positions: Vec<MarkerPosition> = [(0, [5.0, 5.0]), (1, [6.0, 6.0])]
        .map(|(number, world)| return MarkerPosition { id: Some(marker.item_id.clone()), world, end: Some([world[0], 0.0]), number: Some(number), ..MarkerPosition::default() })
        .into();
    let chosen_by = ChosenBy::Fields { place: "homes[{}]".to_string(), end: None };
    let places = NumberedPlaces::of_items(&chosen_by, &[marker.item_id.as_str()], &positions, false);
    marker.numbered = places.into_iter().next().flatten().map(Arc::new);

    let steps = Default::default();
    marker.go_to_its_place(PlaceNumbers { steps: &steps, annotated: &first });
    assert_eq!((marker.world, marker.end), (Some([5.0, 5.0]), Some([5.0, 0.0])));
    marker.go_to_its_place(PlaceNumbers { steps: &steps, annotated: &second });
    assert_eq!((marker.world, marker.end), (Some([6.0, 6.0]), Some([6.0, 0.0])));
}

#[test]
fn what_a_save_only_counts_stays_open_until_all_of_it_is_done()
{
    let (_, progress, report) = read(&[1, 1, 0, 0]);
    let some = markers(&progress, &report);
    assert_eq!(open_ids(&some), ["car-0", "car-1", "car-2", "home-1", "home-2"], "which car is delivered is not told");
    assert!(some.iter().take(3).all(|marker| return marker.state == MarkerState::Unknown && marker.is_perhaps_missing));
    assert_eq!(stops_through(&Ways::Air { speed: None }, [0.0, 0.0], StopOrder::Mixed, some.iter()).len(), 5, "a route leads there");
    let map = model(report, some);
    assert_eq!(map.category_counts(), [("cars", 3, 1, 2), ("homes", 3, 1, 2)], "the save's own count is told");

    let (_, progress, report) = read(&[3, 1, 1, 1]);
    assert!(open_ids(&markers(&progress, &report)).is_empty());
}

/// What needs a skill first is no stop, unless there is nothing else to go to.
#[test]
fn a_route_leads_to_what_needs_no_money_or_skill_first()
{
    let (_, progress, report) = read(&[0, 1, 0, 0]);
    let mut all = markers(&progress, &report);
    let low = LowSkill { name: "Driving".to_string(), from: 1, to: 2, seconds: None };
    let standing = ItemStanding {
        availability: Availability::Now { ends: None },
        facts: Facts { training: vec![low], ..Default::default() },
        name: "Home 2".to_string(),
        category: "Homes".to_string(),
    };
    for home in all.iter_mut().filter(|marker| return marker.item_id == "home-1")
    {
        home.standing = Some(standing.clone());
    }
    let told = |choice: &RouteChoice<'_>| {
        let ids = |found: &[&MapMarker]| return found.iter().map(|marker| return marker.item_id.as_str()).collect::<Vec<_>>().join(" ");
        return format!("{} | {} | {} | {}", ids(&choice.open), ids(&choice.closed), ids(&choice.beyond), choice.unplaced);
    };
    assert_eq!(told(&RouteChoice::among(all.iter(), |_| return false)), "car-0 car-1 car-2 home-2 |  | home-1 | 0");
    let is_car = |marker: &MapMarker| return marker.category == "cars";
    assert_eq!(told(&RouteChoice::among(all.iter(), is_car)), "home-2 | car-0 car-1 car-2 | home-1 | 0");
    // What has no place, or lies where nobody can go now, is nothing to go to.
    if let Some(home) = all.iter_mut().find(|marker| return marker.item_id == "home-2")
    {
        home.world = None;
    }
    assert_eq!(told(&RouteChoice::among(all.iter(), is_car)), "home-1 | car-0 car-1 car-2 |  | 1");
}

/// What the story takes back again is no stop either, unless there is nothing else at all.
#[test]
fn a_route_leaves_out_what_is_done_in_vain()
{
    let (_, progress, report) = read(&[0, 1, 0, 0]);
    let mut all = markers(&progress, &report);
    let ending = Ending {
        key: "missions/raid".to_string(),
        name: "The Raid".to_string(),
        decided_in: None,
        away: 1,
        missions: 1,
        at_any_time: false,
        again_after: vec!["Coming Home".to_string()],
        takes_back: true,
        then: None,
    };
    let standing = ItemStanding { availability: Availability::Now { ends: Some(ending) }, facts: Facts::default(), name: "Home".to_string(), category: "Homes".to_string() };
    for home in all.iter_mut().filter(|marker| return marker.category == "homes")
    {
        home.standing = Some(standing.clone());
    }
    let ids = |found: &[&MapMarker]| return found.iter().map(|marker| return marker.item_id.as_str()).collect::<Vec<_>>().join(" ");
    let choice = RouteChoice::among(all.iter(), |_| return false);
    assert_eq!((ids(&choice.open), ids(&choice.in_vain)), ("car-0 car-1 car-2".to_string(), "home-1 home-2".to_string()));
    let homes = RouteChoice::among(all.iter().filter(|marker| return marker.category == "homes"), |_| return false);
    assert_eq!((ids(&homes.open), ids(&homes.in_vain)), ("home-1 home-2".to_string(), String::new()), "who asks for these alone gets them");
}

/// The figures of the whole map, of a region and of a place are the same wherever
/// all of a category is, and none of them says that nothing is done.
#[test]
fn what_a_save_only_counts_has_one_figure_everywhere()
{
    let (_, progress, report) = read(&[1, 1, 0, 0]);
    let mut together = markers(&progress, &report);
    for car in together.iter_mut().take(3)
    {
        (car.world, car.region) = (Some([5.0, 5.0]), Some("Harbour".to_string()));
    }
    let map = model(report.clone(), together.clone());
    let one_of_three = Tally { done: 1, missing: 2, unsure: 0, total: 3 };
    assert_eq!(map.regions().cell("Harbour", "cars"), one_of_three);
    assert_eq!(map.regions().region("Harbour"), one_of_three);
    assert_eq!(map.tally(map.markers.iter().filter(|marker| return marker.world == Some([5.0, 5.0]))), one_of_three);

    if let Some(car) = together.first_mut()
    {
        car.region = Some("Old Town".to_string());
    }
    let map = model(report, together);
    let tallies = map.regions();
    assert_eq!(tallies.cell("Old Town", "cars").in_words(), "nobody can tell whether it is done");
    assert_eq!(tallies.cell("Harbour", "cars"), Tally { done: 0, missing: 1, unsure: 1, total: 2 }, "one of the two is missing for certain");
    assert_eq!(tallies.category("cars"), one_of_three, "all regions together have all of them");
    assert_eq!(tallies.category("homes"), one_of_three);
}

#[test]
fn an_item_the_checklist_leaves_out_is_neither_open_nor_counted()
{
    let (_, progress, mut report) = read(&[0, 1, 0, 0]);
    let homes = report.categories.iter_mut().find(|category| return category.id == "homes").expect("the homes");
    let last = homes.missing_items.pop().expect("the last home is missing");
    homes.left_out_items.push(last);
    homes.missing = 1;
    if let Some(state) = homes.item_states.last_mut()
    {
        *state = None;
    }
    let markers = markers(&progress, &report);
    let left_out = markers.last().expect("the last home");
    assert!(left_out.is_left_out && !left_out.is_open() && !left_out.can_be_done_now() && !left_out.is_perhaps_missing);
    assert!(open_ids(&markers).contains(&"home-1"));
    assert_eq!(model(report, markers).category_counts().last(), Some(&("homes", 2, 1, 1)));
}

#[test]
fn a_marker_is_found_by_the_name_of_its_category_or_district()
{
    let (_, progress, report) = read(&[0, 0, 0, 0]);
    let mut markers = markers(&progress, &report);
    if let Some(home) = markers.last_mut()
    {
        home.area = Some("Harbour".to_string());
    }
    let map = model(report, markers);
    let found = |words: &str| return map.markers.iter().filter(|marker| return map.fits_search(marker, &crate::search_words::SearchWords::new(words))).count();
    assert_eq!(found("safe HOUSES"), 3, "the name people see, not only the id `homes`");
    assert_eq!((found("homes"), found("car-2"), found("harbour"), found("  "), found("yacht")), (3, 1, 1, 6, 0));
    assert_eq!((found("harbour safe"), found("harbour car")), (1, 0), "each word somewhere on the same marker");
}

#[test]
fn the_character_that_is_played_comes_first()
{
    let players = |played: &str| {
        let text = format!(
            "{MAP}\n[[player]]\nname = \"Ann\"\nposition = [\"homes[0]\", \"homes[0]\"]\n{played}\n\
             [[player]]\nname = \"Bea\"\nposition = [\"homes[1]\", \"homes[1]\"]\nplayed = {{ field = \"delivered\", equals = 2 }}\n"
        );
        return parse_world_map(&text).map(|layout| return layout.players);
    };
    let first = |delivered: u8| {
        let (annotated, progress, _) = read(&[delivered, 1, 2, 3]);
        let landmarks = Landmarks::default();
        let ground = Grounded { markers: &[], landmarks: &landmarks };
        let specs = players("played = { field = \"delivered\", equals = 1 }").expect("the players parse");
        let places = player_places(&specs, &annotated, &progress, &ground);
        assert_eq!(places.len(), 2);
        assert!(places.iter().skip(1).all(|place| return !place.is_played), "only one is played");
        assert_eq!(places.first().map(|place| return place.is_played), Some(delivered != 0));
        return places.first().and_then(|place| return place.name.clone());
    };
    assert_eq!(first(1).as_deref(), Some("Ann"));
    assert_eq!(first(2).as_deref(), Some("Bea"));
    assert_eq!(first(0).as_deref(), Some("Ann"), "a save that does not say keeps the package's order");
    assert!(players("played = { field = \"\", equals = 1 }").is_err());
}

#[test]
fn an_area_is_closed_until_the_save_has_done_what_opens_it()
{
    let home = |item: &str| return Opening { category: "homes".to_string(), item: item.to_string(), name: item.to_string() };
    let between = |name: &str, danger: Danger, after: Option<&str>, until: Option<&str>| {
        return Arc::new(ClosedArea {
            name: name.to_string(),
            danger,
            stars: 3,
            after: after.map(home),
            until: until.map(home),
            effect: None,
            note: None,
            outlines: Vec::new(),
            barriers: Vec::new(),
        });
    };
    let area = |name: &str, danger: Danger, until: Option<&str>| return between(name, danger, None, until);
    let areas = [
        area("opened", Danger::Barred, Some("home-0")),
        area("shut", Danger::Barred, Some("home-1")),
        area("guarded", Danger::Police, None),
        area("unknown", Danger::Caution, Some("home-9")),
        between("closed by now", Danger::Police, Some("home-0"), Some("home-1")),
        between("not closed yet", Danger::Barred, Some("home-1"), None),
    ];
    let (_, progress, report) = read(&[0, 1, 0, 0]);
    let closed: Vec<String> = closed_in(&areas, &progress, &report).iter().map(|area| return area.name.clone()).collect();
    // What stays closed for good comes last and so is drawn on top.
    assert_eq!(closed, ["unknown", "closed by now", "shut", "guarded"]);
}

#[test]
fn what_lies_outside_every_district_is_told_and_found_by_the_one_beside_it()
{
    let (_, progress, report) = read(&[0, 0, 0, 0]);
    let placed = markers(&progress, &report);
    let mut model = model(report, placed);
    let mut marker = model.markers.pop().expect("there is a marker");
    let told = |marker: &MapMarker| return marker.district_in_words().map(std::borrow::Cow::into_owned);
    marker.beside = Some("Harbour".to_string());
    assert_eq!((told(&marker).as_deref(), marker.district()), (Some("near Harbour"), Some("Harbour")));
    assert!(model.fits_search(&marker, &crate::search_words::SearchWords::new("harbour")));
    marker.area = Some("Airport".to_string());
    assert_eq!(told(&marker).as_deref(), Some("Airport"), "the one it is in goes first");
    let said = ["Jump (water off the pier) 2", "The Pier (oyster 4)", "CD 12"].map(says_where_it_is);
    assert_eq!(said, [true, false, false]);
}

#[test]
fn what_can_be_begun_at_several_places_stands_at_the_one_nearest_to_the_player()
{
    let (_, progress, report) = read(&[0, 0, 0, 0]);
    let placed = markers(&progress, &report);
    let mut model = model(report, placed);
    let first = model.markers.first_mut().expect("there is a marker");
    first.area = Some("Harbour".to_string());
    first.end = Some([1.0, 2.0]);
    first.others = vec![StartPlace { world: [50.0, 0.0], area: Some("Airport".to_string()), region: None, end: Some([51.0, 2.0]) }];
    let player = |world: [f64; 2]| return PlayerPlace { name: None, world, area: None, is_start: false, is_home: false, is_played: true, is_live: false };
    model.begin_near_the_players();
    let first_of = |model: &WorldMapModel| return model.markers.first().cloned().expect("there is a marker");
    assert_eq!(first_of(&model).world, Some([0.0, 0.0]), "without a player nothing is nearer");
    model.players = vec![player([60.0, 0.0])];
    model.begin_near_the_players();
    let first = first_of(&model);
    assert_eq!((first.world, first.area.as_deref(), first.end), (Some([50.0, 0.0]), Some("Airport"), Some([51.0, 2.0])));
    assert_eq!(first.starts().collect::<Vec<_>>(), [[50.0, 0.0], [0.0, 0.0]], "the other one is still there");
    model.begin_at([0.0, 0.0]);
    let mut first = first_of(&model);
    assert_eq!((first.area.as_deref(), first.end), (Some("Harbour"), Some([1.0, 2.0])), "one that was picked stands for it");
    assert!(!first.begin_at([1.0, 1.0]), "a place it does not have changes nothing");
    assert_eq!(first.world, Some([0.0, 0.0]));
}

#[test]
fn the_nearest_player_is_one_who_can_do_it()
{
    let player = |name: &str, x: f64, is_played: bool| {
        return PlayerPlace { name: Some(name.to_string()), world: [x, 0.0], area: None, is_start: false, is_home: false, is_played, is_live: false };
    };
    let players = [player("Ann", 0.0, true), player("Ben", 100.0, false)];
    let nearest = |who_can: &[&str], x: f64| {
        let who_can: Vec<String> = who_can.iter().map(|name| return (*name).to_string()).collect();
        let (player, distance) = nearest_player(&players, &who_can, [x, 0.0]).expect("somebody is there");
        return (player.name.as_deref().unwrap_or_default().to_string(), distance, player.name_of_other().is_some());
    };
    assert_eq!(nearest(&[], 90.0), ("Ben".to_string(), 10.0, true), "everybody can do it");
    assert_eq!(nearest(&["Ann"], 90.0), ("Ann".to_string(), 90.0, false), "Ben is nearer and cannot do it");
    assert_eq!(nearest(&["Cat"], 90.0), ("Ben".to_string(), 10.0, true), "nobody knows where Cat is");
    let live = [PlayerPlace { name: None, is_live: true, ..player("", 40.0, true) }];
    assert_eq!(nearest_player(&live, &["Ann".to_string()], [90.0, 0.0]).map(|(_, distance)| return distance), Some(50.0), "in the running game it is whoever is played");
    assert_eq!(nearest_player(&[], &[], [0.0, 0.0]), None);
}

#[test]
fn somebody_who_is_on_the_checklist_herself_is_not_given_by_herself()
{
    let (annotated, progress, _) = read(&[0, 0, 0, 0]);
    let report = evaluate_progress(&progress, &annotated, &Default::default());
    let mut marker = markers(&progress, &report).swap_remove(0);
    assert_eq!(marker.giver(), None, "nobody gives it");
    marker.person = Some("Someone else".to_string());
    assert_eq!(marker.giver(), Some("Someone else"));
    marker.person = Some(marker.item_name.clone());
    assert_eq!(marker.giver(), None);
}

#[test]
fn a_marker_says_whether_the_whole_game_still_needs_it()
{
    let needed = |checklist: &str, bytes: &[u8; 4]| -> Vec<Option<bool>> {
        let (annotated, ..) = read(bytes);
        let progress = parse_progress(checklist).expect("the checklist parses");
        let report = evaluate_progress(&progress, &annotated, &Default::default());
        return markers(&progress, &report).iter().skip(3).map(|marker| return marker.is_needed).collect();
    };
    assert_eq!(needed(CHECKLIST, &[0, 1, 0, 0]), [None; 3], "this package does not say what the game needs");
    let one_home = CHECKLIST.replace("name = \"Safe houses\"", "name = \"Safe houses\"\nneeded_for_game_percent = 1");
    let one_home = format!("{one_home}\n[[game_percent]]\nfield = \"delivered\"\n");
    assert_eq!(needed(&one_home, &[0, 0, 0, 0]), [Some(true); 3], "each of them can be the one");
    assert_eq!(needed(&one_home, &[0, 1, 0, 0]), [Some(true), Some(false), Some(false)]);
}

#[test]
fn the_checklist_counts_from_the_running_game_and_otherwise_from_the_save()
{
    let (annotated, progress, report) = read(&[1, 0, 0, 0]);
    let mut places = ChecklistPlaces::default();
    places.markers = markers(&progress, &report);
    places.players = parse_world_map(&format!("{MAP}\n[[player]]\nposition = [\"delivered\", \"homes[0]\"]\n")).expect("the map parses").players;
    let counted = |live: Option<[f64; 2]>| {
        let placed = PlacedItems::of(&places, &progress, &annotated, live);
        let away: Vec<f64> = placed.places.iter().flatten().take(3).filter_map(|place| return place.as_ref()?.distance).collect();
        return (away, placed.players.iter().map(|player| return player.is_live).collect::<Vec<_>>());
    };
    assert_eq!(counted(None), (vec![1.0, 0.0, 1.0], vec![false]), "the items stand in a row, and the save goes on at the second");
    assert_eq!(counted(Some([0.0, 0.0])), (vec![0.0, 1.0, 2.0], vec![true]), "the save says something else by then");
}
