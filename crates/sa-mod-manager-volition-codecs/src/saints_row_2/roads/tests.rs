//! Roads from a made-up city file.

use sa_mod_manager_road_network::{Road, RoadKind};

use super::roads;

const STREET: u32 = 0x400;
const SMALL_WAY: u32 = 0x100;
const HIGHWAY: u32 = 0x410;
const PIT_LANE: u32 = 0x2400;
const BOATS: u32 = 0x4_0000;
const NO_LANE: u16 = u16::MAX;

/// A made-up lane. Each piece of it leaves a place, is bent by the next two, and ends at
/// the last one.
struct Made
{
    flags: u32,
    height: f32,
    pieces: Vec<[[f32; 2]; 4]>,
    next: Vec<u16>,
    beside: u16,
}

/// A lane that runs straight from one place to another.
fn straight(flags: u32, from: [f32; 2], to: [f32; 2]) -> Made
{
    let between = |share: f32| return [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share];
    let piece = [from, between(1.0 / 3.0), between(2.0 / 3.0), to];
    return Made { flags, height: 7.0, pieces: vec![piece], next: Vec::new(), beside: NO_LANE };
}

impl Made
{
    fn then(mut self, next: &[u16]) -> Self
    {
        self.next = next.to_vec();
        return self;
    }

    fn beside(mut self, lane: u16) -> Self
    {
        self.beside = lane;
        return self;
    }

    fn at_height(mut self, height: f32) -> Self
    {
        self.height = height;
        return self;
    }

    fn point(&self, [x, z]: [f32; 2]) -> Vec<u8>
    {
        return [x, self.height, z].map(f32::to_le_bytes).concat();
    }
}

fn number(count: usize) -> u32
{
    return u32::try_from(count).expect("a small file");
}

/// A city file in which something else comes before the lanes.
fn city(lanes: &[Made]) -> Vec<u8>
{
    let (mut points, mut towards, mut away, mut records, mut next) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for lane in lanes
    {
        let starts = [number(points.len()), number(towards.len()).wrapping_sub(12), number(away.len())];
        let first_next = u16::try_from(next.len() / 2).expect("a small file");
        points.extend(lane.point(lane.pieces[0][0]));
        for [_, leaving, coming, end] in &lane.pieces
        {
            away.extend(lane.point(*leaving));
            towards.extend(lane.point(*coming));
            points.extend(lane.point(*end));
        }
        next.extend(lane.next.iter().flat_map(|lane| return lane.to_le_bytes()));
        let length: f32 = lane.pieces.iter().map(|[from, .., to]| return (to[0] - from[0]).hypot(to[1] - from[1])).sum();
        let mut record = starts.map(u32::to_le_bytes).concat();
        record.extend([number(lane.pieces.len() + 1), lane.flags].map(u32::to_le_bytes).concat());
        record.extend(length.to_le_bytes());
        record.resize(44, 0);
        record.extend([u8::try_from(lane.next.len()).expect("a few lanes"), 0, 0, 0]);
        record.extend(first_next.to_le_bytes());
        record.resize(56, 0);
        record.extend(lane.beside.to_le_bytes());
        record.resize(60, 0);
        records.extend(record);
    }
    let points_at = 0x88;
    let towards_at = points_at + points.len();
    let away_at = towards_at + towards.len();
    let lanes_at = away_at + away.len();
    let next_at = lanes_at + records.len();
    let head = [
        next_at + next.len(), lanes.len(), lanes_at, points.len() / 12, points_at, towards.len() / 12, towards_at, away.len() / 12, away_at,
        next.len() / 2, next_at,
    ];
    let mut head = head.map(|count| return number(count).to_le_bytes()).concat();
    // The size comes before what the places count from.
    head.resize(4 + points_at, 0);
    return [b"something else, and".as_slice(), &[0], &head, &points, &towards, &away, &records, &next].concat();
}

fn roads_of(lanes: &[Made]) -> Vec<Road>
{
    return roads(&city(lanes)).expect("the city has roads");
}

/// What a road is, and its line in whole metres.
fn told(roads: &[Road]) -> Vec<(RoadKind, bool, Vec<[f64; 2]>)>
{
    let whole = |line: &[[f64; 2]]| return line.iter().map(|place| return place.map(|part| return part.round() + 0.0)).collect();
    return roads.iter().map(|road| return (road.kind, road.one_way, whole(&road.line))).collect();
}

#[test]
fn the_two_sides_of_a_street_are_one_road_along_its_middle()
{
    let roads = roads_of(&[
        straight(STREET, [0.0, 0.0], [50.0, 0.0]).then(&[1]).beside(3),
        straight(STREET, [50.0, 0.0], [100.0, 0.0]).beside(2),
        straight(STREET, [100.0, 6.0], [50.0, 6.0]).then(&[3]).beside(1),
        straight(STREET, [50.0, 6.0], [0.0, 6.0]).beside(0),
    ]);
    assert_eq!(told(&roads), [(RoadKind::Street, false, vec![[0.0, 3.0], [50.0, 3.0], [100.0, 3.0]])]);
}

#[test]
fn the_carriageways_of_a_highway_stay_two_roads_with_one_direction()
{
    let roads = roads_of(&[
        straight(HIGHWAY, [0.0, 0.0], [90.0, 0.0]).beside(1),
        straight(HIGHWAY, [90.0, 6.0], [0.0, 6.0]).beside(0),
        // A second lane that goes the same way belongs to the first.
        straight(HIGHWAY, [0.0, -4.0], [90.0, -4.0]).beside(0),
    ]);
    assert_eq!(
        told(&roads),
        [
            (RoadKind::Highway, true, vec![[0.0, -2.0], [90.0, -2.0]]),
            (RoadKind::Highway, true, vec![[90.0, 6.0], [0.0, 6.0]]),
        ]
    );
}

#[test]
fn a_road_follows_the_curve_of_its_lane()
{
    // A quarter of a circle of 100 metres, as well as such a curve can draw one.
    let bent = 100.0 * 0.552_285;
    let quarter = [[100.0, 0.0], [100.0, bent], [bent, 100.0], [0.0, 100.0]];
    let roads = roads_of(&[Made { flags: STREET, height: 0.0, pieces: vec![quarter], next: Vec::new(), beside: NO_LANE }]);
    let [road] = roads.as_slice() else
    {
        panic!("one road, not {}", roads.len());
    };
    assert!((6..=20).contains(&road.line.len()), "{} places", road.line.len());
    for [x, z] in &road.line
    {
        assert!((x.hypot(*z) - 100.0).abs() < 0.1, "{x}, {z} is not on the circle");
    }
}

#[test]
fn two_streets_between_the_same_crossings_stay_apart()
{
    let around = Made {
        flags: SMALL_WAY,
        height: 0.0,
        pieces: vec![[[0.0, 0.0], [0.0, 30.0], [0.0, 30.0], [50.0, 40.0]], [[50.0, 40.0], [100.0, 30.0], [100.0, 30.0], [100.0, 0.0]]],
        next: vec![3],
        beside: NO_LANE,
    };
    let roads = roads_of(&[
        straight(STREET, [-50.0, 0.0], [0.0, 0.0]).then(&[1, 2]),
        straight(STREET, [0.0, 0.0], [100.0, 0.0]).then(&[3]),
        around,
        straight(STREET, [100.0, 0.0], [150.0, 0.0]),
    ]);
    let kinds: Vec<RoadKind> = roads.iter().map(|road| return road.kind).collect();
    assert_eq!(kinds, [RoadKind::Street, RoadKind::Street, RoadKind::Lane, RoadKind::Street]);
    let highest = roads.iter().flat_map(|road| return &road.line).map(|[_, z]| return *z).fold(0.0, f64::max);
    assert!((35.0..=40.0).contains(&highest), "the way around goes up to {highest}");
}

#[test]
fn what_no_car_drives_on_is_no_road()
{
    let roads = roads_of(&[
        straight(BOATS, [0.0, 0.0], [90.0, 0.0]),
        straight(PIT_LANE, [0.0, 10.0], [90.0, 10.0]),
        // Boats go here, though nothing but the height says so.
        straight(SMALL_WAY, [0.0, 20.0], [90.0, 20.0]).at_height(-5.0),
        straight(SMALL_WAY, [0.0, 30.0], [90.0, 30.0]),
        // The way out of a driveway.
        straight(0, [0.0, 40.0], [90.0, 40.0]),
        straight(STREET, [0.0, 50.0], [90.0, 50.0]).at_height(-5.0),
    ]);
    assert_eq!(
        told(&roads),
        [
            (RoadKind::Lane, true, vec![[0.0, 30.0], [90.0, 30.0]]),
            (RoadKind::Lane, true, vec![[0.0, 40.0], [90.0, 40.0]]),
            (RoadKind::Street, true, vec![[0.0, 50.0], [90.0, 50.0]]),
        ]
    );
}

#[test]
fn a_file_without_lanes_or_roads_is_a_reason()
{
    let refused = roads(b"no city at all").expect_err("no lanes");
    assert!(refused.contains("sr2_city.city_pc") && refused.contains("no lanes"), "{refused}");
    let mut cut = city(&[straight(STREET, [0.0, 0.0], [90.0, 0.0]).then(&[0])]);
    cut.pop();
    let refused = roads(&cut).expect_err("the last list is cut off");
    assert!(refused.contains("no lanes"), "{refused}");
    let refused = roads(&city(&[straight(BOATS, [0.0, 0.0], [90.0, 0.0])])).expect_err("only boats");
    assert!(refused.contains("is a road"), "{refused}");
}
