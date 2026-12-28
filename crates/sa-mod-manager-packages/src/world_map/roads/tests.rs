use super::*;

const SPEEDS: Speeds = Speeds { highway: 40.0, street: 20.0, lane: 10.0, off_road: 5.0 };

fn road(ends: [usize; 2], kind: RoadKind, line: &[[f64; 2]]) -> Road
{
    return Road { ends, kind, is_one_way: false, line: line.to_vec() };
}

/// Two ways from the west to the east: a street straight through, and a longer
/// highway around it in the north. A lane leads south from the middle.
fn town() -> RoadNetwork
{
    return RoadNetwork::new(
        vec![
            road([0, 1], RoadKind::Street, &[[0.0, 0.0], [500.0, 0.0]]),
            road([1, 2], RoadKind::Street, &[[500.0, 0.0], [1000.0, 0.0]]),
            road([0, 2], RoadKind::Highway, &[[0.0, 0.0], [0.0, 200.0], [1000.0, 200.0], [1000.0, 0.0]]),
            road([1, 3], RoadKind::Lane, &[[500.0, 0.0], [500.0, -300.0]]),
            // No way leads to this one.
            road([8, 9], RoadKind::Street, &[[400.0, 50.0], [600.0, 50.0]]),
        ],
        SPEEDS,
    );
}

fn is_near(number: f64, expected: f64) -> bool
{
    return (number - expected).abs() < 1e-6;
}

#[test]
fn the_shortest_way_takes_the_street_and_the_fastest_the_highway()
{
    let town = town();
    let (west, east) = ([0.0, -10.0], [1000.0, -10.0]);
    let shortest = town.ways(Aim::Shortest, &[]).leg(west, east);
    assert_eq!(shortest.line, [west, [0.0, 0.0], [500.0, 0.0], [1000.0, 0.0], east]);
    assert!(is_near(shortest.length, 1020.0), "{}", shortest.length);
    assert!(is_near(shortest.seconds.expect("a time"), 1000.0 / 20.0 + 20.0 / 5.0));

    let fastest = town.ways(Aim::Fastest, &[]).leg(west, east);
    assert!(fastest.line.contains(&[1000.0, 200.0]), "{:?}", fastest.line);
    assert!(is_near(fastest.length, 1420.0));
    assert!(fastest.seconds < shortest.seconds && fastest.length > shortest.length);
    assert_eq!(fastest.on_road, [1, fastest.line.len() - 1], "it leaves the road only at its ends");
}

#[test]
fn a_way_may_start_and_end_in_the_middle_of_a_road()
{
    let town = town();
    let ways = town.ways(Aim::Shortest, &[]);
    let on_one_road = ways.leg([100.0, 1.0], [300.0, 1.0]);
    assert_eq!(on_one_road.line, [[100.0, 1.0], [100.0, 0.0], [300.0, 0.0], [300.0, 1.0]]);
    assert!(is_near(on_one_road.length, 202.0));
    let around_a_corner = ways.leg([300.0, 1.0], [501.0, -200.0]);
    assert_eq!(around_a_corner.line, [[300.0, 1.0], [300.0, 0.0], [500.0, 0.0], [500.0, -200.0], [501.0, -200.0]]);
    let back = ways.leg([501.0, -200.0], [300.0, 1.0]);
    assert!(is_near(back.length, around_a_corner.length));
}

#[test]
fn places_nearer_to_each_other_than_to_a_road_are_joined_straight()
{
    let town = town();
    let leg = town.ways(Aim::Fastest, &[]).leg([300.0, -100.0], [350.0, -100.0]);
    assert_eq!(leg.line, [[300.0, -100.0], [350.0, -100.0]]);
    assert_eq!(leg.on_road, [0, 0]);
    assert!(is_near(leg.seconds.expect("a time"), 10.0));
}

#[test]
fn a_road_that_leads_nowhere_is_not_used()
{
    // The lone street at 50 is nearer, but no vehicle gets there.
    let leg = town().ways(Aim::Shortest, &[]).leg([450.0, 40.0], [1000.0, 10.0]);
    assert_eq!(leg.line.get(1), Some(&[450.0, 0.0]));
}

#[test]
fn a_one_way_road_is_driven_backwards_only_when_nothing_else_leads_there()
{
    let one_way = Road { is_one_way: true, ..road([0, 1], RoadKind::Street, &[[0.0, 0.0], [100.0, 0.0]]) };
    let around = road([1, 0], RoadKind::Street, &[[100.0, 0.0], [100.0, 50.0], [0.0, 50.0], [0.0, 0.0]]);
    let (west, east) = ([0.0, 0.0], [100.0, 0.0]);
    let both = RoadNetwork::new(vec![one_way.clone(), around], SPEEDS);
    let ways = both.ways(Aim::Shortest, &[]);
    assert!(is_near(ways.leg(west, east).length, 100.0));
    assert!(is_near(ways.leg(east, west).length, 200.0), "around, and not against the traffic");
    let costs = ways.costs_between(&[west, east]);
    let (there, back) = (cost_of(&costs, 0, 1), cost_of(&costs, 1, 0));
    assert!(is_near(there, 100.0) && is_near(back, 200.0), "{costs:?}");

    let alone = RoadNetwork::new(vec![one_way], SPEEDS);
    assert!(is_near(alone.ways(Aim::Shortest, &[]).leg(east, west).length, 100.0));
}

#[test]
fn a_way_keeps_out_of_a_closed_area_and_still_gets_into_one()
{
    let town = town();
    let north: &[[f64; 2]] = &[[-50.0, 100.0], [1050.0, 100.0], [1050.0, 300.0], [-50.0, 300.0]];
    let ways = town.ways(Aim::Fastest, &[north]);
    assert!(is_near(ways.leg([0.0, 0.0], [1000.0, 0.0]).length, 1000.0), "the street, although the highway is faster");
    let into = ways.leg([0.0, 0.0], [500.0, 201.0]);
    assert_eq!(into.line.last(), Some(&[500.0, 201.0]));
    assert!(into.on_road != [0, 0]);
}

#[test]
fn costs_are_those_of_the_ways()
{
    let town = town();
    let places = [[20.0, 3.0], [980.0, 3.0], [500.0, -250.0], [700.0, 201.0], [21.0, 3.0]];
    for aim in [Aim::Shortest, Aim::Fastest]
    {
        let ways = town.ways(aim, &[]);
        for (from, costs) in places.iter().zip(ways.costs_between(&places))
        {
            for (to, cost) in places.iter().zip(costs)
            {
                let leg = ways.leg(*from, *to);
                let told = match aim
                {
                    Aim::Shortest => leg.length,
                    Aim::Fastest => leg.seconds.expect("a time"),
                };
                assert!(is_near(cost, told), "{aim:?} {from:?} to {to:?}: {cost} and {told}");
            }
        }
    }
}

/// Blocks of streets, some of them highways and lanes, and every fourth one-way.
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn city(side: usize) -> RoadNetwork
{
    let at = |across: usize, along: usize| return [across as f64 * 100.0, along as f64 * 100.0];
    let number = |across: usize, along: usize| return along * side + across;
    let mut roads = Vec::new();
    for along in 0..side
    {
        for across in 0..side
        {
            for (to_across, to_along) in [(across + 1, along), (across, along + 1)]
            {
                if to_across < side && to_along < side
                {
                    let kind = [RoadKind::Street, RoadKind::Lane, RoadKind::Highway][(across * 7 + along * 5 + to_along) % 3];
                    let line = [at(across, along), at(to_across, to_along)];
                    let one = road([number(across, along), number(to_across, to_along)], kind, &line);
                    roads.push(Road { is_one_way: roads.len() % 4 == 0, ..one });
                }
            }
        }
    }
    return RoadNetwork::new(roads, SPEEDS);
}

#[test]
fn a_way_found_without_looking_at_the_whole_city_is_the_cheapest_one()
{
    let city = city(9);
    let places: Vec<[f64; 2]> = (0..24).map(|index| return [f64::from(index * 137 % 800), f64::from(index * 251 % 800)]).collect();
    let ways = city.ways(Aim::Shortest, &[]);
    // The table looks at all of it, and a way against the traffic counts more than
    // its length there.
    for (from, costs) in places.iter().zip(ways.costs_between(&places))
    {
        for (to, cost) in places.iter().zip(costs)
        {
            let Some((start, target)) = city.access(*from).zip(city.access(*to)).filter(|(start, target)| return !goes_straight(*from, *to, start, target)) else
            {
                continue;
            };
            let (whole, near) = (ways.reach(start, None), ways.reach(start, Some(&target)));
            let on_roads = |reach: &Reach| return ways.last_road(reach, &start, &target).expect("a way").0;
            assert!(is_near(on_roads(&whole), on_roads(&near)), "{from:?} to {to:?}");
            assert!(is_near(cost, on_roads(&near) + (start.beside + target.beside) * ways.beside));
        }
    }
    let seen = |reach: &Reach| return reach.costs.iter().filter(|cost| return cost.is_finite()).count();
    let [start, target] = [[10.0, 0.0], [110.0, 0.0]].map(|place| return city.access(place).expect("a road"));
    assert_eq!(seen(&ways.reach(start, None)), 81);
    assert!(seen(&ways.reach(start, Some(&target))) < 30);
}

#[test]
fn a_place_joins_the_nearest_of_all_roads()
{
    let city = city(9);
    for place in (0..60).map(|index| return [f64::from(index * 137 % 1100) - 150.0, f64::from(index * 251 % 1100) - 150.0])
    {
        let pieces = city.roads.iter().flat_map(|measured| return measured.road.line.iter().zip(measured.road.line.iter().skip(1)));
        let nearest = pieces.map(|(from, to)| return distance(nearest_on(*from, *to, place).0, place)).fold(f64::INFINITY, f64::min);
        assert!(is_near(city.access(place).expect("a road").beside, nearest), "{place:?}");
    }
}

#[test]
fn a_ring_road_is_left_at_its_only_crossing()
{
    let ring = road([0, 0], RoadKind::Street, &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0], [0.0, 0.0]]);
    let away = road([0, 1], RoadKind::Street, &[[0.0, 0.0], [-100.0, 0.0]]);
    let network = RoadNetwork::new(vec![ring, away], SPEEDS);
    let ways = network.ways(Aim::Shortest, &[]);
    assert!(is_near(ways.leg([0.0, 90.0], [-100.0, 0.0]).length, 190.0));
    assert!(is_near(ways.leg([90.0, 0.0], [-100.0, 0.0]).length, 190.0));
    assert!(is_near(ways.leg([-100.0, 0.0], [0.0, 90.0]).length, 190.0));
}

fn cost_of(costs: &[Vec<f64>], from: usize, to: usize) -> f64
{
    return *costs.get(from).and_then(|row| return row.get(to)).expect("a cost for every two places");
}

#[test]
fn without_any_road_every_way_is_straight()
{
    let nothing = RoadNetwork::new(Vec::new(), SPEEDS);
    let ways = nothing.ways(Aim::Fastest, &[]);
    assert_eq!(ways.leg([0.0, 0.0], [3.0, 4.0]).line.len(), 2);
    assert!(is_near(cost_of(&ways.costs_between(&[[0.0, 0.0], [3.0, 4.0]]), 0, 1), 1.0));
}
