//! What Steelport has beside its checklist: rooms that can be walked into, shops with a till
//! to rob, garages and landing places, hospitals, and people who play or dance in the street
//! (`docs/formats/saints-row-3-city.md`, "Places without a number").

use crate::prelude::*;
use crate::saints_row_2::FileSource;
use super::city::Spot;
use super::city_files::{CITY_ARCHIVE, CITY_FROM_NEAR, CityFiles, ZONE_EXTENSION};
use super::vpp::each_nested_file;
use super::zone_objects::{ZoneObject, name_hash, zone_objects};

/// A part of the city that is there only in some state of the story has this in its name.
const IN_A_STATE: char = '^';

const SHOP: u32 = name_hash("shop_object");
const GARAGE: u32 = name_hash("garage_info");
const RESPAWN: u32 = name_hash("level_respawn");
const PEOPLE: u32 = name_hash("action_node_group");
const ROOM: u32 = name_hash("interior_volume");
const DOOR: u32 = name_hash("door");

const PEOPLE_DO: u32 = name_hash("action_node_group_type_name_checksum");
const DANCER: u32 = name_hash("dancer");
const MUSICIAN: u32 = name_hash("guitarplayer");
const SHOP_NAME: u32 = name_hash("shop_franchise");
const SHOP_CLERK: u32 = name_hash("shop_clerk");
const LEAST_CASH: u32 = name_hash("shop_holdup_min_cash");
const MOST_CASH: u32 = name_hash("shop_holdup_max_cash");
const GARAGE_KIND: u32 = name_hash("garage_type");
const GARAGE_IS_FOR: u32 = name_hash("garage_vehicle_type");

/// People who do the same this close to each other, in metres, are one place.
const TOGETHER: f64 = 60.0;
/// The city reaches this far from its middle. What the game has beyond are rooms of
/// missions, which nobody can walk to.
const CITY_REACHES: f64 = 2400.0;
const HIGHEST_FLOOR: f64 = 130.0;

/// The rooms that are no shop and no crib, by the container of the archive that has them:
/// what they are called, and what is in them.
const ROOMS: [(&str, &str, &str); 10] = [
    ("broken shillelagh", "The Broken Shillelagh", "A bar with pool tables, a dartboard, a jukebox, pinball and arcade machines"),
    ("smiling_jacks", "Smiling Jack's", "A diner with a jukebox"),
    ("3count_interior", "Three Count Casino", "Slot machines and roulette tables"),
    ("__int_nw_m10_strip", "Strip club", "With pool tables and a stage"),
    ("mega_bdsm", "Safeword", "A fetish club"),
    ("angelslobby", "Angel's Casino", "The old lobby"),
    ("prclobby", "PR Center", "Inside, the police look for you at once"),
    ("tv_studio", "Television studio", "Still being built"),
    ("__int_dt_ms_sh_01", "Warehouse", "With pinball and arcade machines"),
    ("synhq_grg", "Garage of the Syndicate Tower", "Under the tower"),
];

/// How the names of the shops begin that are written in another way over the door.
const CHAINS: [(&str, &str); 3] = [("Friendly_Fire", "Friendly Fire"), ("Lets_Pretend", "Let's Pretend"), ("Leather", "Leather & Lace")];

/// A place with what is there.
#[derive(Clone, Debug, PartialEq)]
pub struct CityThing
{
    pub kind: &'static str,
    pub spot: Spot,
    pub name: String,
    pub note: Option<String>,
}

/// Everything of the kind that the city always has.
///
/// # Errors
///
/// When an archive of the city cannot be read.
pub fn city_things<S: FileSource>(source: &S, files: CityFiles) -> Result<Vec<CityThing>, String>
{
    let mut found = Vec::new();
    for name in [CITY_ARCHIVE, CITY_FROM_NEAR]
    {
        let archive = files.archive(name);
        let is_always_there = |container: &str| return !container.contains(IN_A_STATE);
        each_nested_file(source, &archive, ZONE_EXTENSION, is_always_there, |container, zone| {
            add_zone(&container.to_ascii_lowercase(), &zone_objects(zone)?, &mut found);
            return Ok(());
        })?;
    }
    return Ok(found);
}

fn add_zone(container: &str, objects: &[ZoneObject<'_>], found: &mut Vec<CityThing>)
{
    if let Some((_, name, note)) = ROOMS.iter().find(|(room, ..)| return *room == container)
        && !found.iter().any(|thing| return thing.kind == "room" && thing.name == *name)
        && let Some(spot) = middle_of_room(objects)
    {
        found.push(CityThing { kind: "room", spot, name: (*name).to_string(), note: Some((*note).to_string()) });
    }
    for (object, spot) in objects.iter().filter_map(|object| return Some((object, object.place().filter(is_in_the_city)?)))
    {
        let thing = match object.kind
        {
            SHOP => shop(object),
            GARAGE => garage(object),
            RESPAWN => Some(("hospital", "Hospital".to_string(), None)),
            PEOPLE => people(object),
            _ => None,
        };
        let Some((kind, name, note)) = thing else
        {
            continue;
        };
        let is_known = |other: &CityThing| {
            let reach = if object.kind == PEOPLE { TOGETHER } else { f64::EPSILON };
            return other.kind == kind && other.name == name && distance(other.spot.position, spot.position) <= reach;
        };
        if !found.iter().any(is_known)
        {
            found.push(CityThing { kind, spot, name, note });
        }
    }
}

/// A room says how far it reaches from its middle. One that does not has a door at least,
/// and if not, something stands in it.
fn middle_of_room(objects: &[ZoneObject<'_>]) -> Option<Spot>
{
    let first = |kind: Option<u32>| {
        let mut fitting = objects.iter().filter(|object| return kind.is_none_or(|kind| return object.kind == kind));
        return fitting.find_map(|object| return object.place().filter(is_in_the_city));
    };
    return first(Some(ROOM)).or_else(|| return first(Some(DOOR))).or_else(|| return first(None));
}

fn is_in_the_city(spot: &Spot) -> bool
{
    let is_near = spot.position.iter().all(|number| return number.abs() < CITY_REACHES);
    return is_near && spot.height.is_none_or(|height| return height.abs() < HIGHEST_FLOOR);
}

type Told = (&'static str, String, Option<String>);

/// A shop with a clerk, who hands over the money.
fn shop(object: &ZoneObject<'_>) -> Option<Told>
{
    let cash = |name| return object.property(name).and_then(|value| return read_u32(value, 0));
    let (least, most) = cash(LEAST_CASH).zip(cash(MOST_CASH)).filter(|(_, most)| return *most > 0)?;
    object.property(SHOP_CLERK)?;
    let chain = object.text(SHOP_NAME).unwrap_or("Shop");
    // The others have a line in place of a blank, and one has the number of a mission.
    let known = CHAINS.iter().find(|(start, _)| return chain.starts_with(start)).map(|(_, name)| return (*name).to_string());
    let name = known.unwrap_or_else(|| return chain.replace('_', " "));
    return Some(("till", name, Some(format!("${least} to ${most} in the till"))));
}

fn garage(object: &ZoneObject<'_>) -> Option<Told>
{
    let name = match object.text(GARAGE_IS_FOR)?
    {
        "helicopters" => "Helipad",
        "airplanes" => "Hangar",
        "watercraft" => "Boat dock",
        _ => "Garage",
    };
    // The garage of a mechanic is in his shop, which has a place of its own.
    let is_at_a_crib = object.text(GARAGE_KIND)?.starts_with("crib");
    return is_at_a_crib.then(|| return ("garage", name.to_string(), None));
}

fn people(object: &ZoneObject<'_>) -> Option<Told>
{
    return match object.property(PEOPLE_DO).and_then(|value| return read_u32(value, 0))?
    {
        DANCER => Some(("dancer", "Dancers".to_string(), None)),
        MUSICIAN => Some(("musician", "Guitar player".to_string(), None)),
        _ => None,
    };
}

fn distance([x, z]: [f64; 2], [other_x, other_z]: [f64; 2]) -> f64
{
    return (x - other_x).hypot(z - other_z);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::zone_objects::zones::{Placed, place, text, zone};

    fn number(name: &'static str, number: u32) -> (&'static str, Vec<u8>)
    {
        return (name, number.to_le_bytes().to_vec());
    }

    fn found(container: &str, objects: &[Placed<'_>], found: &mut Vec<CityThing>)
    {
        let file = zone(objects);
        add_zone(container, &zone_objects(&file).expect("a whole zone"), found);
    }

    fn told(things: &[CityThing]) -> Vec<String>
    {
        return things.iter().map(|thing| return format!("{} {} {:?}: {}", thing.kind, thing.name, thing.spot.position, thing.note.as_deref().unwrap_or("-"))).collect();
    }

    #[test]
    fn a_shop_with_a_clerk_has_a_till_and_a_garage_is_for_something()
    {
        let mut things = Vec::new();
        let till = || return vec![place(10.0, 20.0), text("shop_franchise", "Friendly_Fire"), number("shop_holdup_min_cash", 200), number("shop_holdup_max_cash", 300)];
        found("1212", &[
            Placed { handle: 1, parent: 0, kind: "shop_object", properties: [till(), vec![number("shop_clerk", 7)]].concat() },
            Placed { handle: 2, parent: 0, kind: "shop_object", properties: till() },
            Placed { handle: 3, parent: 0, kind: "garage_info", properties: vec![place(5.0, 6.0), text("garage_type", "crib helipad"), text("garage_vehicle_type", "helicopters")] },
            Placed { handle: 4, parent: 0, kind: "garage_info", properties: vec![place(7.0, 6.0), text("garage_type", "mechanic"), text("garage_vehicle_type", "cars")] },
            Placed { handle: 5, parent: 0, kind: "level_respawn", properties: vec![place(8.0, 6.0)] },
        ], &mut things);
        assert_eq!(told(&things), ["till Friendly Fire [10.0, 20.0]: $200 to $300 in the till", "garage Helipad [5.0, 6.0]: -", "hospital Hospital [8.0, 6.0]: -"]);
    }

    #[test]
    fn people_who_dance_together_are_one_place()
    {
        let mut things = Vec::new();
        let dancer = |handle: u64, x: f32| {
            return Placed { handle, parent: 0, kind: "action_node_group", properties: vec![place(x, 0.0), number("action_node_group_type_name_checksum", DANCER)] };
        };
        found("1212", &[dancer(1, 1.0), dancer(2, 2.0), dancer(3, 500.0), dancer(4, 9000.0)], &mut things);
        found("1213", &[dancer(5, 3.0)], &mut things);
        assert_eq!(told(&things), ["dancer Dancers [1.0, 0.0]: -", "dancer Dancers [500.0, 0.0]: -"]);
    }

    #[test]
    fn a_room_is_known_by_its_container_and_is_where_it_says()
    {
        let mut things = Vec::new();
        let thing = |kind: &'static str, x: f32| return Placed { handle: 1, parent: 0, kind, properties: vec![place(x, 1.0)] };
        found("smiling_jacks", &[thing("general_mover", 1.0), thing("door", 2.0), thing("interior_volume", 3.0)], &mut things);
        found("mega_bdsm", &[thing("general_mover", 1.0), thing("door", 2.0)], &mut things);
        found("some_mission", &[thing("interior_volume", 3.0)], &mut things);
        let names: Vec<(&str, [f64; 2])> = things.iter().map(|thing| return (thing.name.as_str(), thing.spot.position)).collect();
        assert_eq!(names, [("Smiling Jack's", [3.0, 1.0]), ("Safeword", [2.0, 1.0])]);
    }
}
