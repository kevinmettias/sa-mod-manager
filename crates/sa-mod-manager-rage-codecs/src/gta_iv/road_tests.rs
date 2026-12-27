//! Roads from made-up path files in the game's framing.

use sa_mod_manager_road_network::{Road, RoadKind};

use super::roads::{road_source, roads};
use crate::CodecError;
use crate::test_files::{MemoryFiles, image_archive};

const PATHS: &str = "pc/data/cdimages/paths.img";
const EXPRESSWAY: u32 = 1 << 21;
const LANE: u32 = 1 << 23;
const BOATS: u32 = 1 << 25;

/// A made-up node: how far right it is, its flags and what it leads to, each
/// with the file, the number there, and the lanes there and back.
type Made = (i16, u32, &'static [(u16, u16, u8, u8)]);

fn path_file(nodes: &[Made]) -> Vec<u8>
{
    let (mut stored, mut links) = (Vec::new(), Vec::new());
    for (x, flags, leading) in nodes
    {
        let first = u16::try_from(links.len() / 8).expect("a few links");
        let place = [x * 8, x * -8, 0].map(i16::to_le_bytes).concat();
        let count = u32::try_from(leading.len()).expect("a few links");
        stored.extend([[0; 18].as_slice(), &first.to_le_bytes(), &place, &[0; 2], &(flags | count << 16).to_le_bytes()].concat());
        for (file, node, there, back) in *leading
        {
            links.extend([file.to_le_bytes().as_slice(), &node.to_le_bytes(), &[0, there | back << 3, 0, 0]].concat());
        }
    }
    let nodes = u32::try_from(nodes.len()).expect("a few nodes");
    let head = [nodes, nodes, 0, u32::try_from(links.len() / 8).expect("a few links")].map(u32::to_le_bytes).concat();
    return [head, stored, links].concat();
}

/// The roads of two files with these nodes; the other files are empty.
fn roads_of(first: &[Made], second: &[Made]) -> Result<Vec<Road>, CodecError>
{
    let files: Vec<(String, Vec<u8>)> = (0..64)
        .map(|file| {
            let nodes = match file { 0 => first, 1 => second, _ => &[] };
            return (format!("nodes{file}.nod"), path_file(nodes));
        })
        .collect();
    let entries: Vec<(&str, Vec<u8>)> = files.iter().map(|(name, bytes)| return (name.as_str(), bytes.clone())).collect();
    return roads(&MemoryFiles::default().with(PATHS, image_archive(&entries, false)));
}

fn told(roads: &[Road]) -> Vec<(Vec<f64>, RoadKind, bool)>
{
    return roads.iter().map(|road| return (road.line.iter().map(|[x, _]| return *x).collect(), road.kind, road.one_way)).collect();
}

#[test]
fn a_road_goes_on_from_one_file_into_the_next()
{
    // 1 - 2 is a street that goes on in the second file to 3. There it meets an
    // expressway, which is driven from 5 to 3 only, and an alley.
    let first: &[Made] = &[(1, 0, &[(0, 1, 1, 1)]), (2, 0, &[(0, 0, 1, 1), (1, 0, 1, 1)])];
    let second: &[Made] = &[
        (3, EXPRESSWAY, &[(0, 1, 1, 1), (1, 1, 0, 2), (1, 2, 1, 1)]),
        (5, EXPRESSWAY, &[(1, 0, 2, 0)]),
        (7, LANE, &[(1, 0, 1, 1)]),
        (8, BOATS, &[(1, 4, 1, 1)]),
        (9, BOATS, &[(1, 3, 1, 1)]),
        // A place to park.
        (4, 0, &[]),
    ];
    let roads = roads_of(first, second).expect("three roads");
    assert_eq!(
        told(&roads),
        [
            (vec![1.0, 2.0, 3.0], RoadKind::Street, false),
            (vec![5.0, 3.0], RoadKind::Highway, true),
            (vec![3.0, 7.0], RoadKind::Lane, false),
        ]
    );
    assert_eq!(roads.first().map(|road| return road.line.clone()), Some(vec![[1.0, -1.0], [2.0, -2.0], [3.0, -3.0]]));
}

#[test]
fn a_link_that_only_one_of_its_nodes_has_is_a_road_too()
{
    let roads = roads_of(&[(1, 0, &[(0, 1, 1, 1)]), (2, 0, &[(0, 2, 1, 1)]), (3, 0, &[(0, 1, 1, 1)])], &[]).expect("a road");
    assert_eq!(told(&roads), [(vec![1.0, 2.0, 3.0], RoadKind::Street, false)]);
}

#[test]
fn path_files_that_are_missing_cut_off_or_empty_are_a_reason()
{
    let missing = road_source(&MemoryFiles::default()).expect_err("no archive").to_string();
    assert!(missing.contains("paths.img` is missing"), "{missing}");
    let mut cut = path_file(&[(1, 0, &[(0, 0, 1, 1)])]);
    cut.truncate(cut.len() - 4);
    let cut = MemoryFiles::default().with(PATHS, image_archive(&[("nodes0.nod", cut)], false));
    let cut = roads(&cut).expect_err("cut off").to_string();
    assert!(cut.contains("`nodes0.nod`") && cut.contains("cut off"), "{cut}");
    let empty = roads_of(&[], &[]).expect_err("nothing in them").to_string();
    assert!(empty.contains("no road"), "{empty}");
    let overlaid = MemoryFiles::default().with(PATHS, Vec::new()).with(&format!("update/{PATHS}"), Vec::new());
    assert_eq!(road_source(&overlaid).expect("a file"), format!("update/{PATHS}"));
}
