//! Who holds which part of a city, and where the player has been, as a save says.

use crate::progress::{evaluate_progress, parse_progress};
use crate::world_map::explored::{Explored, explored_in};
use crate::world_map::schema::parse_world_map;
use crate::world_map::territories::{Territories, territories_in};
use crate::world_map::territories::Territory;
use crate::world_map::NamedArea;

/// Three quarters with the strength of two gangs in each, a switch for the wars,
/// and four squares of a map.
const SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 11 }
endian = "little"

[[format.array]]
path = "quarter"
at = 0
count = 3
stride = 2
element = { fields = [ { path = "ours", at = 0, type = "u8" }, { path = "theirs", at = 1, type = "u8" } ] }

[[format.field]]
path = "wars"
at = 6
type = "u8"

[[format.array]]
path = "squares"
at = 7
count = 4
stride = 1
element = { fields = [ { path = "seen", at = 0, type = "u8" } ] }

[[format.field]]
path = "fog"
at = 7
type = "bytes"
length = 4
"#;

const CHECKLIST: &str = r#"
[[category]]
id = "quarters"
name = "Quarters"
counts_while = { field = "wars", equals = 1, note = "the wars have not begun" }
item = [
    { id = "dock", name = "Dock", state = { field = "quarter[0].ours", exceeds = ["quarter[0].theirs"] } },
    { id = "hill", name = "Hill", state = { field = "quarter[1].ours", exceeds = ["quarter[1].theirs"] } },
    { id = "wood", name = "Wood", state = { field = "quarter[2].ours", exceeds = ["quarter[2].theirs"] } },
]
"#;

const MAP: &str = r##"
no_markers = "Nothing is marked here."

[image]
source = { codec = "demo.map", name = "map" }

[transform]
image_y_down = true
world_min = [0.0, 0.0]
world_max = [20.0, 20.0]

[territories]
category = "quarters"
outlines = { codec = "demo.quarters" }
gang = [
    { name = "Us", color = "#00FF00", strength = "ours", yours = true },
    { name = "Them", color = "#FF0000", strength = "theirs" },
]
"##;

const SQUARES: &str = "[explored]\narray = \"squares\"\nfield = \"seen\"\ngrid = [2, 2]\n";

fn read(bytes: &[u8; 11]) -> (Territories, Explored)
{
    return read_with(SQUARES, bytes);
}

/// `explored` is the table of the map that says where the player has been.
fn read_with(explored: &str, bytes: &[u8; 11]) -> (Territories, Explored)
{
    let save = crate::save_layout::parse_save_layout(SAVE).expect("the save layout parses");
    let annotated = save.match_file("slot", 11).expect("the format matches").interpret(bytes).expect("the save is read");
    let progress = parse_progress(CHECKLIST).expect("the checklist parses");
    let report = evaluate_progress(&progress, &annotated, &Default::default());
    let map = parse_world_map(&format!("{MAP}\n{explored}")).expect("the map parses");
    let square = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let outlines = [NamedArea { name: "dock".to_string(), region: None, outline: square }];
    let turf = [("quarters".to_string(), outlines.to_vec())].into_iter().collect();
    let territories = map.territories.as_ref().and_then(|spec| return territories_in(spec, &turf, &progress, &report, &annotated));
    let explored = map.explored.as_ref().and_then(|spec| return explored_in(spec, &outlines, &progress, &report, &annotated, map.transform.bounds));
    return (territories.expect("the package names the gangs"), explored.expect("the save has the squares"));
}

fn holders(territories: &Territories) -> Vec<Option<&str>>
{
    let holder = |territory: &Territory| return territories.holder_of(territory).map(|gang| return gang.name.as_str());
    return territories.held.iter().map(holder).collect();
}

#[test]
fn a_quarter_belongs_to_the_player_or_to_the_strongest_rival()
{
    let (territories, _) = read(&[9, 2, 3, 8, 0, 0, 1, 0, 0, 0, 0]);
    assert_eq!(holders(&territories), [Some("Us"), Some("Them"), None]);
    assert_eq!(territories.not_counted, None);
    let counts: Vec<(&str, usize)> = territories.counts().into_iter().map(|(gang, count)| return (gang.name.as_str(), count)).collect();
    assert_eq!(counts, [("Us", 1), ("Them", 1)]);
    let at = |place: [f64; 2]| return territories.at(place).map(|territory| return territory.item.as_str());
    assert_eq!([at([5.0, 5.0]), at([15.0, 5.0])], [Some("dock"), None], "only the dock has an outline");
}

#[test]
fn before_the_wars_begin_the_save_still_says_who_is_there()
{
    let (territories, _) = read(&[9, 2, 3, 8, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(holders(&territories), [Some("Us"), Some("Them"), None]);
    assert!(territories.not_counted.is_some_and(|reason| return reason.contains("the wars have not begun")));
}

#[test]
fn the_squares_are_read_in_the_order_of_the_save()
{
    let (_, explored) = read(&[0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
    assert_eq!(explored.counts(), (1, 4));
    let Explored::Squares(squares) = explored else
    {
        panic!("they are squares");
    };
    assert_eq!(squares.is_seen(0, 1), Some(true), "the western column, its southern square");
    assert_eq!(squares.corner(0, 1), [0.0, 10.0]);
}

#[test]
fn squares_in_one_field_are_read_along_the_rows()
{
    let table = "[explored]\nbytes = \"fog\"\nseen_from = 100\ngrid = [2, 2]\norder = \"rows\"\nworld_min = [5, 5]\nworld_max = [15, 15]\n";
    let (_, explored) = read_with(table, &[0, 0, 0, 0, 0, 0, 1, 99, 100, 0, 0]);
    let Explored::Squares(squares) = explored else
    {
        panic!("they are squares");
    };
    assert_eq!(squares.seen, [false, false, true, false], "the northern row, its eastern square");
    assert_eq!([squares.corner(0, 0), squares.corner(1, 1)], [[0.0, 20.0], [10.0, 10.0]], "the outer ones reach the end of the map");
}

#[test]
fn parts_of_the_city_are_seen_as_the_checklist_says()
{
    let table = "[explored]\ncategory = \"quarters\"\noutlines = { codec = \"demo.quarters\" }\n";
    let (_, explored) = read_with(table, &[9, 2, 3, 8, 0, 0, 1, 0, 0, 0, 0]);
    assert_eq!((explored.counts(), explored.names_left().as_deref()), ((1, 3), Some("Hill, Wood")));
    let Explored::Parts(explored) = explored else
    {
        panic!("they are parts");
    };
    let drawn: Vec<(&str, bool, usize)> =
        explored.parts.iter().map(|part| return (part.item.as_str(), part.is_seen, part.outlines.len())).collect();
    assert_eq!(drawn, [("dock", true, 1), ("hill", false, 0), ("wood", false, 0)]);
}
