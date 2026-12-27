use super::*;

const CAR: u32 = 0;
const HIGHWAY: u32 = IS_HIGHWAY;

/// A node of a made-up path file: its place, its flags and what it leads to,
/// each with the lanes there and the lanes back.
struct Made
{
    place: [f64; 2],
    flags: u32,
    links: Vec<(u16, u32, u32)>,
}

fn node(x: f64, flags: u32, links: &[(u16, u32, u32)]) -> Made
{
    return Made { place: [x, -x], flags, links: links.to_vec() };
}

fn stored(number: f64) -> [u8; 2]
{
    // cast: allow: the tests use places that a path file can hold exactly
    return ((number * PLACE_PARTS) as i16).to_le_bytes();
}

/// The bytes of the first path file. Every link has lanes of its own, which
/// belong to the node it leads to.
fn path_file(nodes: &[Made]) -> Vec<u8>
{
    let (mut places, mut lanes, mut links, mut link_lanes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut count = 0u16;
    for (index, node) in (0u16..).zip(nodes)
    {
        let [x, y] = node.place;
        let link_count = u32::try_from(node.links.len()).expect("a few links");
        places.extend([[0; 8].as_slice(), &stored(x), &stored(y), &[0; 4], &count.to_le_bytes(), &[0; 2], &index.to_le_bytes(), &[0; 2]].concat());
        places.extend((node.flags | link_count).to_le_bytes());
        for (target, there, back) in &node.links
        {
            links.extend([0u16.to_le_bytes(), target.to_le_bytes()].concat());
            lanes.extend([[0; 4].as_slice(), &0u16.to_le_bytes(), &target.to_le_bytes(), &[0; 2], &(there << 8 | back << 11).to_le_bytes()].concat());
            link_lanes.extend(count.to_le_bytes());
            count = count.strict_add(1);
        }
    }
    let nodes = u32::try_from(nodes.len()).expect("a few nodes");
    let head = [nodes, nodes, 0, u32::from(count), u32::from(count)].map(u32::to_le_bytes).concat();
    return [head, places, lanes, links, vec![0xff; FILLER_BYTES], link_lanes].concat();
}

fn roads_of(nodes: &[Made]) -> Result<Vec<Road>, CodecError>
{
    let first = path_file(nodes);
    return roads(&|path: &str| {
        return Some(if path == "data/Paths/NODES0.DAT" { first.clone() } else { path_file(&[]) });
    });
}

fn xs(road: &Road) -> Vec<f64>
{
    return road.line.iter().map(|[x, _]| return *x).collect();
}

#[test]
fn nodes_between_two_crossings_are_one_road()
{
    // 1 - 2 - 3 is one street; at 3 it goes on as a highway to 4 and as a lane to 5.
    let roads = roads_of(&[
        node(1.0, CAR, &[(1, 1, 1)]),
        node(2.5, CAR, &[(0, 1, 1), (2, 1, 1)]),
        node(3.0, HIGHWAY, &[(1, 1, 1), (3, 2, 2), (4, 1, 1)]),
        node(4.0, HIGHWAY, &[(2, 2, 2)]),
        node(5.0, WITHOUT_TRAFFIC, &[(2, 1, 1)]),
        node(9.0, FOR_BOATS, &[]),
    ])
    .expect("three roads");
    let told: Vec<(Vec<f64>, RoadKind, bool)> = roads.iter().map(|road| return (xs(road), road.kind, road.one_way)).collect();
    assert_eq!(
        told,
        [
            (vec![1.0, 2.5, 3.0], RoadKind::Street, false),
            (vec![3.0, 4.0], RoadKind::Highway, false),
            (vec![3.0, 5.0], RoadKind::Lane, false),
        ]
    );
    let ends: Vec<[usize; 2]> = roads.iter().map(|road| return road.ends).collect();
    assert_eq!(ends, [[0, 1], [1, 2], [1, 3]], "roads that meet have a crossing in common");
}

#[test]
fn a_one_way_road_runs_the_way_its_lanes_do()
{
    // The lanes lead from 3 over 2 to 1 only.
    let roads = roads_of(&[
        node(1.0, CAR, &[(1, 0, 2)]),
        node(2.0, CAR, &[(0, 2, 0), (2, 0, 2)]),
        node(3.0, CAR, &[(1, 2, 0)]),
    ])
    .expect("one road");
    assert_eq!(roads.iter().map(xs).collect::<Vec<_>>(), [[3.0, 2.0, 1.0]]);
    assert!(roads.iter().all(|road| return road.one_way));

    // Where the direction changes, one road ends and another starts.
    let roads = roads_of(&[
        node(1.0, CAR, &[(1, 1, 0)]),
        node(2.0, CAR, &[(0, 0, 1), (2, 1, 1)]),
        node(3.0, CAR, &[(1, 1, 1)]),
    ])
    .expect("two roads");
    assert_eq!(roads.iter().map(|road| return road.one_way).collect::<Vec<_>>(), [true, false]);
}

#[test]
fn a_ring_without_a_crossing_is_a_road_too()
{
    let roads = roads_of(&[
        node(1.0, CAR, &[(1, 1, 1), (2, 1, 1)]),
        node(2.0, CAR, &[(0, 1, 1), (2, 1, 1)]),
        node(3.0, CAR, &[(0, 1, 1), (1, 1, 1)]),
    ])
    .expect("a ring");
    assert_eq!(roads.iter().map(xs).collect::<Vec<_>>(), [[1.0, 2.0, 3.0, 1.0]]);
    assert!(roads.iter().all(|road| return road.ends == [0, 0]));
}

#[test]
fn files_that_are_missing_cut_off_or_empty_are_a_reason()
{
    let refusal = |read: ReadFile<'_>| return roads(read).expect_err("refused").to_string();
    assert!(refusal(&|_| return None).contains("no readable `data/Paths/NODES0.DAT`"));
    assert!(refusal(&|_| return Some(vec![0; 7])).contains("`data/Paths/NODES0.DAT` is cut off"));
    assert!(refusal(&|_| return Some(path_file(&[]))).contains("no road"));
    assert_eq!(road_sources().len(), 64);
}
