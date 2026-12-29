//! Items at one of several places, whose number a made-up save has.

use super::*;
use crate::save_layout::parse_save_layout;

/// Where each of two passengers waits and where each wants to go.
const SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 4 }
endian = "little"

[[format.array]]
path = "waits_at"
at = 0
count = 2
stride = 1
element = { type = "i8" }

[[format.array]]
path = "goes_to"
at = 2
count = 2
stride = 1
element = { type = "i8" }
"#;

/// What the save holds while it has no number.
const NONE: u8 = 0xFF;
const DEPOT: [f64; 2] = [0.0, 0.0];
const RIDES: [&str; 2] = ["ride-0", "ride-1"];

fn save(bytes: [u8; 4]) -> AnnotatedLayout
{
    let layout = parse_save_layout(SAVE).expect("the save layout parses");
    return layout.match_file("slot", 4).expect("the format fits").interpret(&bytes).expect("the save reads");
}

fn place(id: &str, number: Option<i64>, world: [f64; 2], end: Option<[f64; 2]>) -> MarkerPosition
{
    return MarkerPosition { id: Some(id.to_string()), world, end, number, ..MarkerPosition::default() };
}

/// The depot, and two passengers at 10 and 20 who go to 11 and 21.
fn rides(chosen_by: &ChosenBy) -> Vec<Option<NumberedPlaces>>
{
    let positions = [
        place("ride", None, DEPOT, None),
        place("ride", Some(0), [10.0, 0.0], Some([11.0, 0.0])),
        place("ride", Some(1), [20.0, 0.0], Some([21.0, 0.0])),
    ];
    return NumberedPlaces::of_items(chosen_by, &RIDES, &positions, true);
}

/// Where the first ride begins and ends.
fn first_ride(chosen_by: &ChosenBy, bytes: [u8; 4]) -> Option<([f64; 2], Option<[f64; 2]>)>
{
    return ride(chosen_by, 0, bytes);
}

fn ride(chosen_by: &ChosenBy, index: usize, bytes: [u8; 4]) -> Option<([f64; 2], Option<[f64; 2]>)>
{
    let places = rides(chosen_by).into_iter().nth(index).flatten().expect("the ride has places");
    let numbers = PlaceNumbers { steps: &BTreeMap::new(), annotated: &save(bytes) };
    return places.chosen("rides/ride", numbers).map(|(start, end)| return (start.world, end));
}

fn by_fields(end: Option<&str>) -> ChosenBy
{
    return ChosenBy::Fields { place: "waits_at[{}]".to_string(), end: end.map(str::to_string) };
}

#[test]
fn the_save_says_at_which_place_an_item_begins_and_ends()
{
    let of_both = by_fields(Some("goes_to[{}]"));
    assert_eq!(first_ride(&of_both, [1, 0, 0, 1]), Some(([20.0, 0.0], Some([11.0, 0.0]))));
    assert_eq!(ride(&of_both, 1, [1, 0, 0, 1]), Some(([10.0, 0.0], Some([21.0, 0.0]))));
    assert_eq!(first_ride(&by_fields(None), [1, 0, 0, 1]), Some(([20.0, 0.0], Some([21.0, 0.0]))), "a place has its own end");
}

#[test]
fn the_place_without_a_number_stands_in_until_the_save_has_one()
{
    let of_both = by_fields(Some("goes_to[{}]"));
    assert_eq!(first_ride(&of_both, [NONE; 4]), Some((DEPOT, None)));
    assert_eq!(first_ride(&of_both, [7, 0, 0, 1]), Some((DEPOT, None)), "no place has this number");
    assert_eq!(first_ride(&of_both, [1, 0, NONE, 1]), Some(([20.0, 0.0], None)), "where it ends is not known yet");
    assert_eq!(first_ride(&ChosenBy::Fields { place: "elsewhere".to_string(), end: None }, [0; 4]), Some((DEPOT, None)));
}

#[test]
fn an_item_in_steps_is_where_its_next_step_takes_place()
{
    let positions = [place("ann", Some(1), [1.0, 0.0], None), place("ann", Some(3), [3.0, 0.0], None), place("ben", None, [9.0, 0.0], None)];
    let places = NumberedPlaces::of_items(&ChosenBy::Step, &["ann", "ben", "cid"], &positions, false);
    let at = |index: usize, done: usize| {
        let steps = ItemSteps { called: "meetings".to_string(), done, count: 3, next: None };
        let steps = BTreeMap::from([("people/ann".to_string(), steps)]);
        let places = places.get(index)?.as_ref()?;
        return places.chosen("people/ann", PlaceNumbers { steps: &steps, annotated: &save([0; 4]) }).map(|(start, _)| return start.world);
    };
    assert_eq!(at(0, 0), Some([1.0, 0.0]));
    assert_eq!(at(0, 1), None, "the game's files have no place for the second");
    assert_eq!(at(0, 2), Some([3.0, 0.0]));
    assert_eq!(at(0, 3), Some([3.0, 0.0]), "it stays at the last one");
    assert_eq!(at(1, 2), Some([9.0, 0.0]), "a place without numbers always counts");
    assert_eq!(at(2, 0), None);
}
