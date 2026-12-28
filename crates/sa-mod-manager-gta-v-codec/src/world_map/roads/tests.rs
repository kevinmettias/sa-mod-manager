//! Roads from made-up path files in the game's framing, and from the archive of an
//! install that a variable names.

use super::*;
use crate::world_map::resource::{BLOCK_BYTES, starts_deflate_stream};

const FREEWAY: [u8; 3] = [0, 0, 0x40];
const DIRT: [u8; 3] = [0x08, 0, 0];
const YARD: [u8; 3] = [0, 0, 0x90];
const BOATS: [u8; 3] = [0, 0, 0x20];
const CROSSWALK: [u8; 3] = [0, 10 << 3, 0];
const STREET: [u8; 3] = [0; 3];

const CHANGES_LANE: u8 = 0x02;

/// A made-up node: how far right it is, its flags and what it leads to, each with the
/// square, the number there, and the lanes there and back.
type Made = (i16, [u8; 3], &'static [(u16, u16, [u8; 2])]);

fn path_file(square: u16, nodes: &[Made]) -> Vec<u8>
{
    let (mut stored, mut links) = (Vec::new(), Vec::new());
    for (number, (x, flags, leading)) in (0u16..).zip(nodes)
    {
        let mut node = vec![0; 16];
        let first = u16::try_from(links.len() / LINK_BYTES).expect("a few links");
        node.extend([square.to_le_bytes(), number.to_le_bytes(), [0; 2], [0; 2], [0; 2], first.to_le_bytes()].concat());
        node.extend([(x * 4).to_le_bytes(), (x * -4 + 1).to_le_bytes()].concat());
        let count = u8::try_from(leading.len()).expect("a few links") << 3;
        node.extend([flags[0], flags[1], 0, 0, flags[2], count | 2, 0, 0]);
        stored.extend(node);
        for (to, node, [there, back]) in *leading
        {
            links.extend([to.to_le_bytes(), node.to_le_bytes()].concat());
            links.extend([0, 0, there << 5 | back << 2, 0]);
        }
    }
    let count = |length: usize| return u32::try_from(length).expect("a small file").to_le_bytes();
    let lead = |to: usize| return [(0x5000_0000 + u32::try_from(to).expect("a small file")).to_le_bytes(), [0; 4]].concat();
    let mut file = vec![0; NODES];
    file.extend(lead(0x70));
    // One more node, for somebody on foot, comes after those for vehicles.
    file.extend([count(nodes.len() + 1), count(nodes.len()), count(1), count(0)].concat());
    file.extend(lead(0x70 + stored.len() + NODE_BYTES));
    file.extend(count(links.len() / LINK_BYTES));
    file.resize(0x70, 0);
    file.extend(&stored);
    file.extend([0xff; NODE_BYTES]);
    file.extend(&links);
    // Other data in the file; it makes the stream long enough for its own code.
    file.extend((0..4096_u32).map(|step| return step.wrapping_mul(2_654_435_761).to_be_bytes()[0] & 0x3f));
    return file;
}

fn archive(files: &[Vec<u8>]) -> Vec<u8>
{
    let mut bytes = vec![0xa5; BLOCK_BYTES * 3];
    for file in files
    {
        let mut stored = vec![0x5a; RESOURCE_HEADER];
        stored.extend(miniz_oxide::deflate::compress_to_vec(file, 6));
        assert!(starts_deflate_stream(&stored), "it must be a dynamic stream");
        bytes.extend(stored);
        bytes.resize(bytes.len().next_multiple_of(BLOCK_BYTES), 0);
    }
    return bytes;
}

fn read(files: &[Vec<u8>]) -> Result<Vec<Road>, CodecError>
{
    let bytes = archive(files);
    let size = u64::try_from(bytes.len()).expect("size");
    return read_roads(size, &mut |offset, length| {
        let start = usize::try_from(offset).ok()?;
        return bytes.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
    });
}

/// How far right the places of each road are, with its kind and whether it is one-way.
fn told(roads: &[Road]) -> Vec<(Vec<f64>, RoadKind, bool)>
{
    let along = |road: &Road| return road.line.iter().map(|[x, _]| return *x).collect();
    return roads.iter().map(|road| return (along(road), road.kind, road.one_way)).collect();
}

#[test]
fn roads_run_from_crossing_to_crossing_through_the_squares_of_the_map()
{
    let first: &[Made] = &[(1, STREET, &[(400, 1, [1, 1])]), (2, STREET, &[(400, 0, [1, 1]), (401, 0, [1, 1])])];
    let second: &[Made] = &[
        (3, FREEWAY, &[(400, 1, [1, 1]), (401, 1, [0, 2]), (401, 2, [1, 1]), (401, 3, [1, 1])]),
        (5, FREEWAY, &[(401, 0, [2, 0])]),
        (7, DIRT, &[(401, 0, [1, 1])]),
        (9, YARD, &[(401, 0, [1, 1])]),
    ];
    let roads = read(&[path_file(400, first), path_file(401, second)]).expect("four roads");
    assert_eq!(
        told(&roads),
        [
            (vec![1.0, 2.0, 3.0], RoadKind::Street, false),
            (vec![5.0, 3.0], RoadKind::Highway, true),
            (vec![3.0, 7.0], RoadKind::Lane, false),
            (vec![3.0, 9.0], RoadKind::Lane, false),
        ]
    );
    assert_eq!(roads.first().and_then(|road| return road.line.first().copied()), Some([1.0, -0.75]));
}

#[test]
fn boats_people_and_changes_of_lane_make_no_road()
{
    let nodes: &[Made] = &[
        (1, STREET, &[(400, 1, [1, 1]), (400, 2, [1, 1]), (400, 3, [1, 1])]),
        (2, BOATS, &[(400, 0, [1, 1])]),
        (3, CROSSWALK, &[(400, 0, [1, 1])]),
        (4, STREET, &[(400, 0, [1, 1]), (400, 4, [1, 1])]),
        (5, STREET, &[(400, 3, [1, 1])]),
    ];
    let mut file = path_file(400, nodes);
    let links = 0x70 + (nodes.len() + 1) * NODE_BYTES;
    // The link between the last two is one by which cars change the lane.
    for link in [6, 7]
    {
        file[links + link * LINK_BYTES + 6] |= CHANGES_LANE;
    }
    assert_eq!(told(&read(&[file]).expect("one road")), [(vec![1.0, 4.0], RoadKind::Street, false)]);
}

#[test]
fn a_link_into_a_square_without_a_file_leads_nowhere()
{
    let nodes: &[Made] = &[(1, STREET, &[(400, 1, [1, 1]), (77, 0, [1, 1])]), (2, STREET, &[(400, 0, [1, 1]), (400, 9, [1, 1])])];
    assert_eq!(told(&read(&[path_file(400, nodes)]).expect("one road")), [(vec![1.0, 2.0], RoadKind::Street, false)]);
}

#[test]
fn an_archive_without_roads_or_with_a_broken_file_is_a_reason()
{
    let refused = read(&[]).expect_err("nothing there").to_string();
    assert!(refused.contains("x64e.rpf") && refused.contains("no roads"), "{refused}");
    let mut broken = path_file(400, &[(1, STREET, &[(400, 0, [1, 1])])]);
    broken[LINK_COUNT..LINK_COUNT + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    let refused = read(&[broken]).expect_err("links past the end").to_string();
    assert!(refused.contains("not as the game has them"), "{refused}");
}

/// The owner's own archive: its roads reach as far as the land does.
#[test]
fn the_installed_archive_gives_the_roads_of_the_whole_state()
{
    use std::io::{Read, Seek, SeekFrom};

    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT") else
    {
        eprintln!("gta_v roads: skipped (SA_MOD_MANAGER_REAL_GTA_V_ROOT is not set)");
        return;
    };
    let mut file = std::fs::File::open(std::path::Path::new(&root).join(DRAWING_ARCHIVE)).expect("archive");
    let size = file.metadata().expect("size").len();
    let mut bytes_read = 0usize;
    let roads = read_roads(size, &mut |offset, length| {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = vec![0u8; length];
        file.read_exact(&mut bytes).ok()?;
        bytes_read += length;
        return Some(bytes);
    })
    .expect("roads");
    let places: usize = roads.iter().map(|road| return road.line.len()).sum();
    eprintln!("gta_v roads: {} roads of {places} places, {bytes_read} bytes read", roads.len());
    assert!(places > 60_000);
    let north = roads.iter().flat_map(|road| return &road.line).map(|[_, y]| return *y).fold(0.0, f64::max);
    assert!(north > 6500.0, "they end at {north}");
}
