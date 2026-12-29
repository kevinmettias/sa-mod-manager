//! What stands in the streets, and the rooms that one can walk into with what is in them. A
//! room is a model of its own kind: the section `mlo` of a list of models says what stands
//! in it, seen from its middle.

use std::collections::{BTreeSet, HashMap};

use super::super::game_text::label_hash;
use super::lists::{Lists, text_of};
use super::placements::Standing;
use super::{Archived, WorldFiles};
use crate::archive_cipher::ArchiveCipher;
use crate::{CodecError, FileSource};

/// The section with the rooms, and the parts of one that say how it is divided.
const ROOMS: &str = "mlo";
const DIVISION: &str = "mloroomstart";
const END_OF_ROOM: &str = "mloend";
/// Two rooms with one name closer than this are the same one: an episode has some of the
/// game's own once more.
const SAME_ROOM: f64 = 5.0;

/// Something in its place, with the hash of its model's name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::gta_iv) struct StandingThing
{
    pub(in crate::gta_iv) model: u32,
    pub(in crate::gta_iv) place: [f64; 3],
}

/// A room in its place.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::gta_iv) struct Room
{
    /// As the game's lists call it, in small letters.
    pub(in crate::gta_iv) name: String,
    pub(in crate::gta_iv) place: [f64; 3],
    pub(in crate::gta_iv) things: Vec<StandingThing>,
}

#[derive(Debug, Default)]
pub(in crate::gta_iv) struct Surroundings
{
    /// What stands in the open.
    pub(in crate::gta_iv) things: Vec<StandingThing>,
    pub(in crate::gta_iv) rooms: Vec<Room>,
}

/// The files that [`surroundings`] reads.
pub(in crate::gta_iv) fn surroundings_files<S: FileSource>(source: &S, episode: Option<&str>) -> Result<Vec<WorldFiles>, CodecError>
{
    let files = |lists: Lists| return WorldFiles { archives: lists.archives.clone(), lists: lists.all_but_archives() };
    return Ok(all_lists(source, episode)?.into_iter().map(files).collect());
}

fn all_lists<S: FileSource>(source: &S, episode: Option<&str>) -> Result<Vec<Lists>, CodecError>
{
    let mut all = vec![Lists::find(source)?.with_placements_only()];
    if let Some(folder) = episode
    {
        all.push(Lists::of_episode(source, folder)?);
    }
    return Ok(all);
}

/// Every room of the city, and of what stands there the `wanted` models. An episode has the
/// city of the game with what it adds, by the name of its folder.
pub(in crate::gta_iv) fn surroundings<S: FileSource>(
    source: &S,
    episode: Option<&str>,
    wanted: &BTreeSet<u32>,
    key: &dyn Fn() -> Result<ArchiveCipher, CodecError>,
) -> Result<Surroundings, CodecError>
{
    let all = all_lists(source, episode)?;
    let mut plans = HashMap::new();
    for path in all.iter().flat_map(|lists| return &lists.models)
    {
        add_plans(&text_of(source, path)?, wanted, &mut plans);
    }
    let mut found = Surroundings::default();
    for lists in &all
    {
        let archived = Archived::open(source, &lists.archives, key)?;
        for (thing, _) in Standing::read(source, &lists.placements, &archived)?.near
        {
            let place = thing.place.map(f64::from);
            if wanted.contains(&thing.model)
            {
                found.things.push(StandingThing { model: thing.model, place });
            }
            if let Some((name, inside)) = plans.get(&thing.model)
                && !found.rooms.iter().any(|room| return room.name == *name && distance(room.place, place) < SAME_ROOM)
            {
                let things = inside.iter().map(|thing_inside| {
                    let [x, y, z] = turned(thing_inside.place, thing.turn.map(f64::from));
                    let [middle_x, middle_y, middle_z] = place;
                    return StandingThing { place: [middle_x + x, middle_y + y, middle_z + z], ..*thing_inside };
                });
                found.rooms.push(Room { name: name.clone(), place, things: things.collect() });
            }
        }
    }
    return Ok(found);
}

pub(in crate::gta_iv) fn distance([x, y, z]: [f64; 3], [other_x, other_y, other_z]: [f64; 3]) -> f64
{
    return (x - other_x).hypot(y - other_y).hypot(z - other_z);
}

/// A point turned around the middle, by the numbers x, y, z, w of a quaternion.
fn turned([x, y, z]: [f64; 3], [turn_x, turn_y, turn_z, turn_w]: [f64; 4]) -> [f64; 3]
{
    let cross = |[a, b, c]: [f64; 3], [d, e, f]: [f64; 3]| return [b * f - c * e, c * d - a * f, a * e - b * d];
    let axis = [turn_x, turn_y, turn_z];
    let [first_x, first_y, first_z] = cross(axis, [x, y, z]).map(|number| return 2.0 * number);
    let [second_x, second_y, second_z] = cross(axis, [first_x, first_y, first_z]);
    return [x + turn_w * first_x + second_x, y + turn_w * first_y + second_y, z + turn_w * first_z + second_z];
}

/// The rooms of one list by the hash of their names, each with the wanted things in it.
fn add_plans(text: &str, wanted: &BTreeSet<u32>, plans: &mut HashMap<u32, (String, Vec<StandingThing>)>)
{
    let mut is_in_section = false;
    let mut is_divided = false;
    let mut room = None;
    for line in text.lines().map(str::trim).filter(|line| return !line.is_empty() && !line.starts_with('#'))
    {
        if !line.contains(',')
        {
            match line.to_ascii_lowercase().as_str()
            {
                ROOMS => is_in_section = true,
                "end" => is_in_section = false,
                DIVISION => is_divided = true,
                END_OF_ROOM => (is_divided, room) = (false, None),
                _ => {}
            }
            continue;
        }
        if !is_in_section || is_divided
        {
            continue;
        }
        let mut cells = line.split(',').map(str::trim);
        let name = cells.next().unwrap_or_default();
        let Some(key) = room else
        {
            // The first line of a room has its name, and the others what stands in it.
            let key = label_hash(name);
            plans.insert(key, (name.to_ascii_lowercase(), Vec::new()));
            room = Some(key);
            continue;
        };
        let numbers: Vec<f64> = cells.take(3).filter_map(|cell| return cell.parse().ok()).collect();
        let model = label_hash(name);
        if let ([x, y, z], true, Some((_, things))) = (numbers.as_slice(), wanted.contains(&model), plans.get_mut(&key))
        {
            things.push(StandingThing { model, place: [*x, *y, *z] });
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    const LIST: &str = "objs\nlamp, tex, 100, 0\nend\nmlo\nVladsBar, 0, 2, 2, 73, 200, -1, -1\n\tBM_oldpool, 2, 0, -1, -0, -0, -0, -1, 0, 384,\n\tlamp, 1, 1, 1, 0, 0, 0, 1, 0, 384,\n\
        mloroomstart\n217, 1, 1, 1, 0\nroomend\nmloend\nBank3, 0, 1, 1, 73, 200, -1, -1\nmloend\nend\n2dfx\nVladsBar, 1, 2, 3\nend\n";

    #[test]
    fn a_room_has_the_wanted_things_in_it_and_no_more()
    {
        let mut plans = HashMap::new();
        let pool = label_hash("bm_oldpool");
        add_plans(LIST, &BTreeSet::from([pool]), &mut plans);
        assert_eq!(plans.len(), 2, "a part of a room and an effect are no rooms");
        assert_eq!(plans.get(&label_hash("vladsbar")), Some(&("vladsbar".to_string(), vec![StandingThing { model: pool, place: [2.0, 0.0, -1.0] }])));
        assert_eq!(plans.get(&label_hash("bank3")), Some(&("bank3".to_string(), Vec::new())));
    }

    #[test]
    fn what_is_in_a_room_turns_with_it()
    {
        let quarter = std::f64::consts::FRAC_1_SQRT_2;
        let [x, y, z] = turned([2.0, 0.0, 1.0], [0.0, 0.0, quarter, quarter]);
        assert!(x.abs() < 1e-9 && (y - 2.0).abs() < 1e-9 && (z - 1.0).abs() < 1e-9, "{x} {y} {z}");
    }
}
