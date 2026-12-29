//! The roads of Steelport, from the lanes the game's traffic drives by. Format and checks:
//! `docs/formats/saints-row-3-city.md`, "The roads".

use std::collections::BTreeMap;

use sa_mod_manager_road_network::{Road, RoadKind};

use super::city_files::CityFiles;
use super::vpp::{each_nested_place, read_place};
use super::world::{ALWAYS_THERE, ALWAYS_THERE_ARCHIVE};
use super::zone_objects::section_with_numbers;
use crate::saints_row_2::FileSource;
use crate::streets::{Lane, roads_of};
use crate::{read_u16, read_u32};

pub const ROADS_CODEC: &str = "saints-row-3-saves.roads";

/// The zone that is there wherever the player is. It has the lanes of the whole city.
const ZONE: &str = "sr3_city~fawld.czn_pc";
const TRAFFIC: u32 = 0x2236;

/// The section begins with a row for each of its lists: how many there are of it, and where
/// it begins.
const LANES: usize = 0;
const NODES: usize = 1;
const NODE_BYTES: usize = 12;
const LANE_BYTES: usize = 64;

const HIGHWAY: u32 = 0x10;
/// Yards and taxiways, small ways, and alleys.
const NARROW: u32 = 0x8 | 0x100 | 0x8000;
const SMALL_WAY: u32 = 0x100;
/// Circles of aircraft, and boats.
const NO_ROAD: u32 = 0x1_0000 | 0x4_0000;
/// Small ways lead on over the water, where they lie this high at most.
const AT_THE_SEA: f32 = 0.1;

/// How many straight pieces a bend is drawn with.
const BEND_PIECES: u32 = 8;

/// Every road that a car can drive on.
///
/// # Errors
///
/// When the game has no city, or its lanes are not in the form that is known.
pub fn city_roads<S: FileSource>(source: &S) -> Result<Vec<Road>, String>
{
    let archive = CityFiles::find(source)?.archive(ALWAYS_THERE_ARCHIVE);
    let mut place = None;
    each_nested_place(source, &archive, |container| return container == ALWAYS_THERE, |_, name, entry| {
        if name == ZONE
        {
            place = Some(entry);
        }
    })?;
    let place = place.ok_or_else(|| return format!("`{archive}` has no `{ZONE}`"))?;
    let zone = read_place(source, &archive, place)?;
    let lanes = section_with_numbers(&zone, TRAFFIC).and_then(|(section, number_bytes)| return lanes(section, number_bytes)).ok_or_else(|| return format!("`{ZONE}` has no lanes in the form that is known"))?;
    let roads = roads_of(&lanes);
    return if roads.is_empty() { Err(format!("no lane of `{ZONE}` is a road")) } else { Ok(roads) };
}

/// The lists of the section, as far as they are read here.
struct Lists<'a>
{
    nodes: Vec<[f32; 3]>,
    lanes: &'a [[u8; LANE_BYTES]],
}

fn lanes(section: &[u8], number_bytes: usize) -> Option<Vec<Lane>>
{
    let list = |number: usize, bytes: usize| {
        let row = number.checked_mul(number_bytes)?.checked_mul(2)?;
        let count = usize::try_from(read_u32(section, row)?).ok()?;
        let start = usize::try_from(read_u32(section, row.checked_add(number_bytes)?)?).ok()?;
        return section.get(start..start.checked_add(count.checked_mul(bytes)?)?);
    };
    let nodes = list(NODES, NODE_BYTES)?.as_chunks::<NODE_BYTES>().0.iter().map(|node| return place(node, 0)).collect::<Option<_>>()?;
    let lists = Lists { nodes, lanes: list(LANES, LANE_BYTES)?.as_chunks::<LANE_BYTES>().0 };
    let mut from_node: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
    for (number, lane) in lists.lanes.iter().enumerate()
    {
        from_node.entry(read_u16(lane, 0)?).or_default().push(number);
    }
    return lists.lanes.iter().map(|lane| return lists.lane(lane, &from_node)).collect();
}

fn place(bytes: &[u8], at: usize) -> Option<[f32; 3]>
{
    let numbers = bytes.get(at..)?.as_chunks::<4>().0.first_chunk::<3>()?.map(f32::from_le_bytes);
    return numbers.iter().all(|number| return number.is_finite()).then_some(numbers);
}

/// The place on the map: x and z.
fn on_the_map([x, _, z]: [f32; 3]) -> [f64; 2]
{
    return [f64::from(x), f64::from(z)];
}

impl Lists<'_>
{
    /// A lane runs straight from its first node to where it begins to bend, bends to where it
    /// is straight again, and runs on to its last node.
    fn lane(&self, record: &[u8; LANE_BYTES], from_node: &BTreeMap<u16, Vec<usize>>) -> Option<Lane>
    {
        let node = |at: usize| return self.nodes.get(usize::from(read_u16(record, at)?)).copied();
        let stations = [node(0)?, place(record, 4)?, place(record, 16)?, node(2)?];
        let is_at_the_sea = stations.iter().any(|[_, height, _]| return *height <= AT_THE_SEA);
        let (curve, length) = Lane::along(&line(stations.map(on_the_map)));
        // Beside it is a lane of the other direction, or else one of the same.
        let beside = [60, 58].iter().find_map(|at| return read_u16(record, *at).map(usize::from).filter(|lane| return *lane < self.lanes.len()));
        return Some(Lane { kind: kind_of(read_u32(record, 28)?, is_at_the_sea), length, curve, next: from_node.get(&read_u16(record, 2)?).cloned().unwrap_or_default(), beside });
    }
}

/// The places along a lane with its bend. How it leaves the straight part before the bend
/// and how it comes to the one behind it say what the bend is like.
fn line([first, start, end, last]: [[f64; 2]; 4]) -> Vec<[f64; 2]>
{
    let away = |[x, z]: [f64; 2], [to_x, to_z]: [f64; 2]| return [to_x - x, to_z - z];
    let long = |[x, z]: [f64; 2]| return x.hypot(z);
    let chord = away(start, end);
    let handle = long(chord) / 3.0;
    let along = |way: [f64; 2]| {
        let way = if long(way) > f64::EPSILON { way } else { chord };
        return way.map(|part| return part / long(way).max(f64::EPSILON) * handle);
    };
    let ([leave_x, leave_z], [come_x, come_z]) = (along(away(first, start)), along(away(end, last)));
    let bend = [start, [start[0] + leave_x, start[1] + leave_z], [end[0] - come_x, end[1] - come_z], end];
    let on_the_bend = (0..=BEND_PIECES).map(|piece| {
        let to = f64::from(piece) / f64::from(BEND_PIECES);
        let from = 1.0 - to;
        let weights = [from * from * from, 3.0 * from * from * to, 3.0 * from * to * to, to * to * to];
        return bend.iter().zip(weights).fold([0.0; 2], |[x, z], ([at_x, at_z], weight)| return [x + at_x * weight, z + at_z * weight]);
    });
    return std::iter::once(first).chain(on_the_bend).chain([last]).collect();
}

fn kind_of(flags: u32, is_at_the_sea: bool) -> Option<RoadKind>
{
    if flags & NO_ROAD != 0 || flags & SMALL_WAY != 0 && is_at_the_sea
    {
        return None;
    }
    if flags & HIGHWAY != 0
    {
        return Some(RoadKind::Highway);
    }
    return Some(if flags & NARROW == 0 { RoadKind::Street } else { RoadKind::Lane });
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use super::super::test_archives::container_archive;

    const NONE: u16 = u16::MAX;
    const STREET: u32 = 0x401;

    struct Folder(Vec<u8>);

    impl FileSource for Folder
    {
        fn read_loose(&self, _: &str) -> Option<Result<Vec<u8>, String>>
        {
            return None;
        }

        fn list_root_archives(&self) -> Result<Vec<String>, String>
        {
            return Ok(Vec::new());
        }

        fn archive_len(&self, archive: &str) -> Result<Option<u64>, String>
        {
            return Ok((archive == "cache/sr3_city_0.vpp_pc").then_some(self.0.len() as u64));
        }

        fn read_archive_range(&self, _: &str, offset: u64, length: u64) -> Result<Vec<u8>, String>
        {
            return self.0.get(offset as usize..(offset + length) as usize).map(<[u8]>::to_vec).ok_or_else(|| return "truncated range".to_string());
        }
    }

    /// A lane between two nodes that bends between two places, with its flags and the lane
    /// beside it.
    type Made = ([u16; 2], [[f32; 2]; 2], u32, u16);

    fn city(nodes: &[[f32; 2]], height: f32, lanes: &[Made]) -> Folder
    {
        let place = |[x, z]: [f32; 2]| return [x, height, z].map(f32::to_le_bytes).concat();
        let nodes_at = 0xF0_usize;
        let lanes_at = nodes_at + nodes.len() * NODE_BYTES;
        let mut section: Vec<u8> = [lanes.len(), 0, lanes_at, 0, nodes.len(), 0, nodes_at, 0].iter().flat_map(|number| return (*number as u32).to_le_bytes()).collect();
        section.resize(nodes_at, 0);
        section.extend(nodes.iter().flat_map(|node| return place(*node)));
        for (ends, bend, flags, beside) in lanes
        {
            section.extend(ends.map(u16::to_le_bytes).concat());
            section.extend(bend.map(place).concat());
            section.extend(flags.to_le_bytes());
            section.extend([0xFF; 28]);
            section.extend([beside.to_le_bytes(), [0, 0]].concat());
        }
        let mut zone: Vec<u8> = [TRAFFIC, section.len() as u32].iter().flat_map(|number| return number.to_le_bytes()).collect();
        zone.resize(0x20, 0);
        zone.extend(section);
        return Folder(container_archive(&[(ALWAYS_THERE, &[(ZONE, zone.as_slice())])]));
    }

    #[test]
    fn a_street_is_one_line_between_its_lanes_and_bends_where_they_do()
    {
        // Two lanes that go around a corner in opposite directions, six metres apart, and one
        // that goes on from the first.
        let nodes = [[0.0, 0.0], [100.0, 100.0], [94.0, 100.0], [0.0, 6.0], [100.0, 200.0]];
        let around = [([0, 1], [[80.0, 0.0], [100.0, 20.0]], STREET, 1), ([2, 3], [[94.0, 20.0], [80.0, 6.0]], STREET, 0), ([1, 4], [[100.0, 110.0], [100.0, 190.0]], 0x410, NONE)];
        let roads = city_roads(&city(&nodes, 7.0, &around)).expect("roads");
        let street = roads.iter().find(|road| return road.kind == RoadKind::Street).expect("a street");
        assert!(!street.one_way && street.line.len() > 6, "{street:?}");
        let near = |[x, z]: [f64; 2], [at_x, at_z]: [f64; 2], within: f64| return (x - at_x).hypot(z - at_z) < within;
        // A straight part is only its two ends.
        assert!(near(street.line[0], [0.0, 3.0], 0.1) && near(street.line[1], [78.0, 3.0], 1.0), "in the middle of both lanes: {:?}", street.line);
        assert!(street.line.iter().all(|place| return !near(*place, [97.0, 3.0], 5.0)), "it does not run into the corner");
        let highway = roads.iter().find(|road| return road.kind == RoadKind::Highway).expect("a highway");
        assert!(highway.one_way && highway.ends.iter().any(|end| return street.ends.contains(end)), "they meet");
    }

    #[test]
    fn the_lists_of_the_original_game_have_shorter_numbers()
    {
        // One lane from the first node to the second: two rows, the nodes at 0x10, the lane at 0x28.
        let numbers = [1_u32, 0x28, 2, 0x10].map(u32::to_le_bytes).concat();
        let nodes = [[0.0_f32, 7.0, 0.0], [100.0, 7.0, 0.0]].concat().iter().flat_map(|number| return number.to_le_bytes()).collect::<Vec<u8>>();
        let bend = [10.0_f32, 7.0, 0.0, 90.0, 7.0, 0.0].iter().flat_map(|number| return number.to_le_bytes()).collect::<Vec<u8>>();
        let lane = [[0, 0, 1, 0].to_vec(), bend, STREET.to_le_bytes().to_vec(), vec![0xFF; 32]].concat();
        let section = [numbers, nodes, lane].concat();
        let head = |id: u32, size: usize| return [id | 0x8000_0000, size as u32, 0].map(u32::to_le_bytes).concat();
        let zone = [head(0x2233, 4), vec![1; 4], head(TRAFFIC, section.len()), section].concat();
        let (section, number_bytes) = section_with_numbers(&zone, TRAFFIC).expect("the section");
        let roads = roads_of(&lanes(section, number_bytes).expect("its lanes"));
        assert_eq!(roads.iter().map(|road| return road.kind).collect::<Vec<_>>(), [RoadKind::Street]);
    }

    #[test]
    fn boats_aircraft_and_ways_over_the_water_are_no_roads()
    {
        let nodes = [[0.0, 0.0], [100.0, 0.0], [200.0, 0.0]];
        let two = |flags: u32| return [([0, 1], [[10.0, 0.0], [90.0, 0.0]], STREET, NONE), ([1, 2], [[110.0, 0.0], [190.0, 0.0]], flags, NONE)];
        let kinds = |flags: u32, height: f32| return city_roads(&city(&nodes, height, &two(flags))).expect("roads").iter().map(|road| return road.kind).collect::<Vec<_>>();
        for flags in [0x4_0000, 0x1_0000]
        {
            assert_eq!(kinds(flags, 7.0), [RoadKind::Street]);
        }
        assert_eq!(kinds(0x100, 7.0), [RoadKind::Street, RoadKind::Lane]);
        assert_eq!(kinds(0x100, 0.0), [RoadKind::Street]);
        assert_eq!(kinds(0x8000, 7.0), [RoadKind::Street, RoadKind::Lane]);
        assert!(city_roads(&city(&nodes, 7.0, &two(0)[..0])).is_err());
    }
}
