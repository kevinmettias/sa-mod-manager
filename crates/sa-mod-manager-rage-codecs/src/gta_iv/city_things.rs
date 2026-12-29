//! What can be used in the streets and which rooms can be walked into: arcade machines, food
//! stands, cash machines, telescopes, stations. The game marks none of it on its map.
//! Sources and checks: `docs/formats/gta-iv-save.md`, "Things in the city".

use std::collections::BTreeSet;

use crate::{CodecError, FileSource};

use super::game_text::label_hash;
use super::item_places::{ItemPlaces, Told};
use super::scripts::Edition;
use super::world::{Room, StandingThing, Surroundings, WorldFiles, surroundings, surroundings_files};
use super::world::lists::text_of;
use super::{cipher, effective_path};

/// A thing that a script of the game waits beside, by its model: its kind, and what one is
/// called. Those of a kind closer than `TOGETHER` are one place.
const THINGS: [(&str, &str, &str); 13] = [
    ("bm_coinop01", "arcade-machine", "QUB3D"),
    ("cj_console", "arcade-machine", "QUB3D"),
    ("gb_hotdogstand01", "food-stand", "Hot dogs"),
    ("gb_hotdogstand02", "food-stand", "Hot dogs"),
    ("gb_hotdogstand03", "food-stand", "Hot dogs"),
    ("gb_hotdogstand04", "food-stand", "Burgers"),
    ("gb_nutstand01", "food-stand", "Nuts"),
    ("bm_vend_soda1", "vending-machine", "Drinks machine"),
    ("bm_vend_soda2", "vending-machine", "Drinks machine"),
    ("cj_new_atm", "cash-machine", "Cash machine"),
    ("gb_cashmachine01", "cash-machine", "Cash machine"),
    ("gb_cashmachine02", "cash-machine", "Cash machine"),
    ("cj_veiw_telescope", "telescope", "Telescope"),
];
const TOGETHER: f64 = 40.0;

/// The rooms by the names in the game's lists, and what the player knows them as. The
/// stairs of the houses are apart.
const ROOMS: [(&str, &str); 94] = [
    ("vladsbar", "Comrades Bar"),
    ("irishbargen2", "Irish bar"),
    ("mingecity", "Triangle Club"),
    ("bada", "Honkers"),
    ("jammilo01", "Homebrew Café"),
    ("cabaret", "Perestroika"),
    ("nj01comedyclub", "Split Sides comedy club"),
    ("bowl", "Memory Lanes"),
    ("yout_club", "Youth club"),
    ("casino", "Old casino"),
    ("intcafe", "Internet café"),
    ("ts_rockcafe1", "Superstar Café"),
    ("ss_dinermilo01", "69th Street Diner"),
    ("burgershot", "Burger Shot"),
    ("km_cbmilo01", "Cluckin' Bell"),
    ("pizzamilo01", "Pizza parlour"),
    ("rest", "Restaurant"),
    ("gunshop", "Gun shop"),
    ("gunchinatown", "Gun shop"),
    ("rus_retail_18x13", "Russian Shop"),
    ("cloth_retail_14x10", "Clothes shop"),
    ("cloth_retail_corn", "Clothes shop"),
    ("ss_sexsmilo01", "Sex shop"),
    ("k_china_14x11", "Chinese shop"),
    ("laundry_17x6", "Laundrette"),
    ("hospmilo01", "Hospital"),
    ("firedept1", "Fire station"),
    ("copshop", "Police station"),
    ("prison", "Prison"),
    ("bank3", "Bank of Liberty"),
    ("church", "Cathedral"),
    ("museum2", "Libertonian museum"),
    ("ritz", "Hotel lobby"),
    ("ritzf3", "Hotel, upper floor"),
    ("ritzpen", "Hotel penthouse"),
    ("corpmilo01", "Law firm"),
    ("corpofficemilo01", "Offices"),
    ("lobby2", "Office lobby"),
    ("park_toilet", "Public toilet in the park"),
    ("portacabin", "Site cabin"),
    ("cargo_hold", "Hold of the Platypus"),
    ("cargobridge", "Bridge of the Platypus"),
    ("cargo_cabs", "Cabins of the Platypus"),
    ("boat_house_nj", "Boat house"),
    ("factory", "Factory"),
    ("waste", "Waste plant"),
    ("ss_ware3milo01", "Warehouse"),
    ("nik_warehouse_milo", "Warehouse"),
    ("trespass", "Old factory"),
    ("brucie", "Brucie's garage"),
    ("michelle", "Michelle's apartment"),
    ("bernies", "Bernie Crane's apartment"),
    ("jacobmilo01", "Little Jacob's apartment"),
    ("playboyx", "Playboy X's penthouse"),
    ("playboyintmilo01", "Playboy X's penthouse"),
    ("sopranos", "Pegorino's house"),
    ("newmansionmilo01", "Mansion"),
    ("shitholesave", "Apartment in Hove Beach"),
    ("bronxsavehouse", "Apartment in Bohan"),
    ("studioapt", "Apartment in Middle Park East"),
    ("jerssave", "Apartment in Alderney"),
    ("drugden", "Drug den"),
    ("deal", "Apartment"),
    ("studio_apt2", "Apartment"),
    ("shootapt", "Apartment"),
    ("safe1", "Apartment"),
    ("apart", "Apartment"),
    ("browner1", "Apartment"),
    ("bigbrownik", "Apartment"),
    ("ss_bens2milo01", "Apartment"),
    // What the episodes add.
    ("e1_lost", "Clubhouse of The Lost"),
    ("e1_angels", "Clubhouse of the Angels of Death"),
    ("e1_bowl", "Bowling alley"),
    ("e1_house", "House"),
    ("e1_club", "Gentlemen's club"),
    ("e1_elizabeta", "Elizabeta's apartment"),
    ("e1_apart", "Apartment"),
    ("e1_basement", "Basement"),
    ("e1_office", "Offices"),
    ("e2_gayclub", "Bahama Mamas"),
    ("e2_hercules", "Hercules"),
    ("e2_office", "Offices"),
    ("e2_sky", "Rooms in a tower"),
    ("e2_bowl", "Bowling alley"),
    ("e2_luis", "Luis' apartment"),
    ("e2_brucie", "Brucie's garage"),
    ("e2_mum", "Apartment of Luis' mother"),
    ("e2_yusaf", "Yusuf's penthouse"),
    ("e2_golf", "Golf club"),
    ("e2_tony", "Tony's penthouse"),
    ("e2_rayhouse", "Ray Boccino's house"),
    ("e2_maison", "Maisonette 9"),
    ("e2_fight", "Cage fights"),
    ("e2_empire", "Top of the Rotterdam Tower"),
];
/// How the names of the stairs, landings and flats of the houses begin.
const STAIRS: [&str; 9] = ["e1_harl", "harl", "kmsw_mod", "sw_harl", "tn_ornte", "ten_", "bkn_bsh_stair", "project", "bronxsavstairs"];
/// The stairs and landings of one house are this close to each other.
const ONE_HOUSE: f64 = 45.0;

/// The points that the map files give a script to wait at, by the script's name.
const POINTS: [(&str, &str, &str, Option<&str>); 4] = [
    ("cablecars", "cable-car", "Cable car", Some("It goes over to Colony Island and back")),
    ("tollbooth", "toll-booth", "Toll booths", Some("Pay, or drive through and be wanted")),
    ("hi_lo_cards", "card-game", "Hi-Lo", Some("A game of cards for money")),
    ("empiretelescope", "telescope", "Rotterdam Tower", Some("Go in to see the city from the top")),
];
/// The tracks of the trains. A row with a number behind its place is a station.
const TRACKS: [&str; 4] = ["tracksqueens.dat", "tracksqueens2.dat", "tracksbronx.dat", "tracksbronx2.dat"];
/// What the names of the stations begin with, for the track that they are on, and what
/// follows where two lines cross.
const LINES: [&str; 2] = ["queens", "bronx"];
const PLATFORMS: [&str; 2] = ["_ew", "_ns"];

impl Edition
{
    /// The folder with what an episode adds.
    fn folder(self) -> Option<&'static str>
    {
        return match self
        {
            Self::Base => None,
            Self::LostAndDamned => Some("TLAD"),
            Self::BalladOfGayTony => Some("TBoGT"),
        };
    }

    fn points(self) -> &'static str
    {
        return match self
        {
            Self::Base => "common/data/maps/ambient.ipl",
            Self::LostAndDamned => "TLAD/common/data/maps/ambientE1.ipl",
            Self::BalladOfGayTony => "TBoGT/common/data/maps/ambientE2.ipl",
        };
    }
}

/// The files that [`city_things`] reads: small ones, and archives of which the length says
/// enough.
///
/// # Errors
///
/// When a list of the game is missing.
pub fn city_thing_files<S: FileSource>(source: &S, edition: Edition) -> Result<WorldFiles, CodecError>
{
    let mut all = WorldFiles { lists: small_files(source, edition)?, archives: Vec::new() };
    for files in surroundings_files(source, edition.folder())?
    {
        all.lists.extend(files.lists);
        all.archives.extend(files.archives);
    }
    return Ok(all);
}

/// The list of points and the tracks, as far as they are there.
fn small_files<S: FileSource>(source: &S, edition: Edition) -> Result<Vec<String>, CodecError>
{
    let tracks = TRACKS.iter().map(|name| return format!("common/data/paths/{name}"));
    let mut files = Vec::new();
    for path in [edition.points().to_string()].into_iter().chain(tracks)
    {
        files.extend(effective_path(source, &path)?);
    }
    return Ok(files);
}

/// Everything of the kind, with the rooms.
///
/// # Errors
///
/// When a file of the city cannot be read, or nothing is found in them.
pub fn city_things<S: FileSource>(source: &S, edition: Edition) -> Result<ItemPlaces, CodecError>
{
    let wanted: BTreeSet<u32> = THINGS.iter().map(|(model, ..)| return label_hash(model)).collect();
    let city = surroundings(source, edition.folder(), &wanted, &|| return cipher(source))?;
    let mut told = things(&city);
    told.extend(rooms(&city.rooms));
    for path in small_files(source, edition)?
    {
        let text = text_of(source, &path)?;
        if path.ends_with(".dat")
        {
            stations(&text, &mut told);
        }
        else
        {
            told.extend(points(&text));
        }
    }
    if told.is_empty()
    {
        return Err(CodecError::new("the map files of the game have nothing that can be used"));
    }
    return Ok(ItemPlaces::Told(told));
}

/// The things in the open and in the rooms, those of a kind that stand together as one.
fn things(city: &Surroundings) -> Vec<Told>
{
    let everything = city.things.iter().map(|thing| return (thing, None));
    let inside = city.rooms.iter().flat_map(|room| return room.things.iter().map(move |thing| return (thing, Some(room))));
    let mut groups: Vec<(usize, [f64; 3], Option<&Room>, usize)> = Vec::new();
    for (StandingThing { model, place }, room) in everything.chain(inside)
    {
        let Some(at) = THINGS.iter().position(|(name, ..)| return label_hash(name) == *model) else
        {
            continue;
        };
        let what = |at: usize| return THINGS.get(at).map(|(_, kind, name)| return (kind, name));
        let same = |group: &&mut (usize, [f64; 3], Option<&Room>, usize)| {
            return what(group.0) == what(at) && distance(group.1, *place) < TOGETHER && group.2.is_some() == room.is_some();
        };
        match groups.iter_mut().find(same)
        {
            Some((.., count)) => *count = count.saturating_add(1),
            None => groups.push((at, *place, room, 1)),
        }
    }
    return groups
        .into_iter()
        .filter_map(|(at, place, room, count)| {
            let (_, kind, name) = THINGS.get(at)?;
            let inside = room.map(|room| return format!("In: {}", known_as(room).unwrap_or("a building")));
            let several = (count > 1).then(|| return format!("{count} of them"));
            let note: Vec<String> = inside.into_iter().chain(several).collect();
            return Some(spot(kind, place, (*name).to_string(), (!note.is_empty()).then(|| return note.join(". "))));
        })
        .collect();
}

fn known_as(room: &Room) -> Option<&'static str>
{
    return ROOMS.iter().find(|(name, _)| return *name == room.name).map(|(_, known)| return *known);
}

/// The rooms that have a name here, and one place for the stairs of each house. What is left
/// are tunnels, platforms and rooms that only the story leads to.
fn rooms(all: &[Room]) -> Vec<Told>
{
    let mut told: Vec<Told> = all.iter().filter_map(|room| return Some(spot("room", room.place, known_as(room)?.to_string(), None))).collect();
    let mut houses: Vec<[f64; 3]> = Vec::new();
    for room in all.iter().filter(|room| return STAIRS.iter().any(|start| return room.name.starts_with(start)))
    {
        if !houses.iter().any(|house| return distance(*house, room.place) < ONE_HOUSE)
        {
            houses.push(room.place);
        }
    }
    told.extend(houses.into_iter().map(|house| return spot("stairs", house, "Apartment house".to_string(), None)));
    return told;
}

/// The rows of a list of points: `world`, the place, a number, a turn, the script.
fn points(text: &str) -> Vec<Told>
{
    let point = |line: &str| {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        let [_, x, y, z, _, _, _, _, _, script, ..] = cells.as_slice() else
        {
            return None;
        };
        let (_, kind, name, note) = POINTS.iter().find(|(known, ..)| return known.eq_ignore_ascii_case(script))?;
        let place = [x.parse().ok()?, y.parse().ok()?, z.parse().ok()?];
        return Some(spot(kind, place, (*name).to_string(), note.map(str::to_string)));
    };
    let mut told: Vec<Told> = Vec::new();
    // The lanes of a toll plaza have a booth each.
    for spot in text.lines().filter_map(point)
    {
        let [x, y] = spot.place;
        if !told.iter().any(|other| return other.kind == spot.kind && (other.place[0] - x).hypot(other.place[1] - y) < TOGETHER)
        {
            told.push(spot);
        }
    }
    return told;
}

/// The stations of a track, each once: both ways of a line have them.
fn stations(text: &str, told: &mut Vec<Told>)
{
    const STATION: &str = "train-station";
    for line in text.lines()
    {
        let cells: Vec<&str> = line.split_whitespace().collect();
        let [x, y, z, stop, name] = cells.as_slice() else
        {
            continue;
        };
        let numbers = [x, y, z].map(|cell| return cell.parse::<f64>().ok());
        let ([Some(x), Some(y), Some(z)], true) = (numbers, *stop != "0") else
        {
            continue;
        };
        let name = name.to_ascii_lowercase();
        let name = match name.split_once('_')
        {
            Some((line, station)) if LINES.iter().any(|known| return line.starts_with(known)) => station,
            _ => name.as_str(),
        };
        let name = in_words(PLATFORMS.iter().find_map(|end| return name.strip_suffix(end)).unwrap_or(name));
        if !told.iter().any(|spot| return spot.kind == STATION && spot.name == name)
        {
            told.push(spot(STATION, [x, y, z], name, None));
        }
    }
}

/// `castle_gardens` as `Castle Gardens`.
fn in_words(name: &str) -> String
{
    let word = |word: &str| {
        let mut letters = word.chars();
        return letters.next().map(|first| return first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default();
    };
    return name.split('_').filter(|part| return !part.is_empty()).map(word).collect::<Vec<_>>().join(" ");
}

fn spot(kind: &'static str, [x, y, height]: [f64; 3], name: String, note: Option<String>) -> Told
{
    return Told { kind, place: [x, y], height: Some(height), name: name.into(), note };
}

fn distance([x, y, z]: [f64; 3], [other_x, other_y, other_z]: [f64; 3]) -> f64
{
    return (x - other_x).hypot(y - other_y).hypot(z - other_z);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn room(name: &str, place: [f64; 3], things: &[&str]) -> Room
    {
        let things = things.iter().map(|model| return StandingThing { model: label_hash(model), place }).collect();
        return Room { name: name.to_string(), place, things };
    }

    fn told(found: &[Told]) -> Vec<String>
    {
        return found.iter().map(|spot| return format!("{} {}: {}", spot.kind, spot.name, spot.note.as_deref().unwrap_or("-"))).collect();
    }

    #[test]
    fn things_that_stand_together_are_one_place_and_a_room_has_its_name()
    {
        let telescope = |x: f64| return StandingThing { model: label_hash("CJ_VEIW_TELESCOPE"), place: [x, 0.0, 5.0] };
        let city = Surroundings {
            things: vec![telescope(0.0), telescope(10.0), telescope(500.0)],
            rooms: vec![room("mingecity", [900.0, 0.0, 0.0], &["BM_coinop01"]), room("unknown", [0.0, 0.0, 5.0], &["cj_new_atm"])],
        };
        assert_eq!(
            told(&things(&city)),
            ["telescope Telescope: 2 of them", "telescope Telescope: -", "arcade-machine QUB3D: In: Triangle Club", "cash-machine Cash machine: In: a building"]
        );
    }

    #[test]
    fn the_landings_of_a_house_are_one_place_and_a_tunnel_is_none()
    {
        let all = [room("harlgen", [0.0, 0.0, 0.0], &[]), room("harlgrnd", [0.0, 3.0, 12.0], &[]), room("straight_ms", [9.0, 9.0, 9.0], &[]), room("church", [300.0, 0.0, 0.0], &[])];
        assert_eq!(told(&rooms(&all)), ["room Cathedral: -", "stairs Apartment house: -"]);
    }

    #[test]
    fn a_point_is_known_by_its_script_and_a_station_by_its_name()
    {
        let list = "inst\nend\nworld, 10.5, -20, 3, 13, -0, -0, -0, -1, CableCars, 0,\nworld, 1, 2, 3, 13, 0, 0, 0, 1, ambPolRdBlk, 0,\nworld, 12, -21, 3, 13, 0, 0, 0, 1, cablecars, 0,\n";
        let [cable] = points(list).try_into().expect("one of the two");
        assert_eq!((cable.kind, cable.place, cable.height), ("cable-car", [10.5, -20.0], Some(3.0)));
        let mut found = Vec::new();
        let track = "3\n1.0 2.0 3.0 0\n4.0 5.0 6.0 2 QUEENS_CASTLE_GARDENS\n4.5 5.0 6.0 2 QUEENS2_CASTLE_GARDENS\n7.0 8.0 9.0 1 BRONX_HUNTINGTON_ST_EW\n";
        stations(track, &mut found);
        assert_eq!(told(&found), ["train-station Castle Gardens: -", "train-station Huntington St: -"]);
    }
}
