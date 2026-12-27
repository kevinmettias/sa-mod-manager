use super::*;

/// Nodes in a row, each a step further to the right.
fn row(count: u8) -> Vec<[f64; 2]>
{
    return (0..count).map(|step| return [f64::from(step), 0.0]).collect();
}

fn street(from: usize, to: usize, lanes: [u32; 2]) -> NodeLink
{
    return NodeLink::with_lanes([from, to], RoadKind::Street, lanes);
}

fn steps(road: &Road) -> Vec<f64>
{
    return road.line.iter().map(|[along, _]| return *along).collect();
}

#[test]
fn links_become_roads_that_end_at_a_crossing_or_where_the_road_changes()
{
    let lane = NodeLink { kind: RoadKind::Lane, ..street(3, 4, [1, 1]) };
    // 0 - 1 - 2 meets a second street at 2, and goes on as a lane from 3.
    let roads = roads_between(&row(6), vec![street(0, 1, [1, 1]), street(1, 2, [2, 1]), street(2, 5, [1, 1]), street(2, 3, [1, 1]), lane]);
    let told: Vec<(Vec<f64>, RoadKind)> = roads.iter().map(|road| return (steps(road), road.kind)).collect();
    assert_eq!(
        told,
        [
            (vec![0.0, 1.0, 2.0], RoadKind::Street),
            (vec![2.0, 5.0], RoadKind::Street),
            (vec![2.0, 3.0], RoadKind::Street),
            (vec![3.0, 4.0], RoadKind::Lane),
        ]
    );
    let ends: Vec<[usize; 2]> = roads.iter().map(|road| return road.ends).collect();
    assert_eq!(ends, [[0, 1], [1, 2], [1, 3], [3, 4]], "roads that meet share a crossing");
}

#[test]
fn a_one_way_road_runs_the_way_its_lanes_lead()
{
    let roads = roads_between(&row(3), vec![street(0, 1, [0, 2]), street(1, 2, [0, 2])]);
    assert_eq!(roads.iter().map(steps).collect::<Vec<_>>(), [[2.0, 1.0, 0.0]]);
    assert!(roads.iter().all(|road| return road.one_way));
    // A link that has no lanes at all is open both ways.
    let roads = roads_between(&row(2), vec![street(0, 1, [0, 0])]);
    assert!(roads.iter().all(|road| return !road.one_way) && roads.len() == 1);
}

#[test]
fn a_ring_is_a_road_and_a_link_into_nowhere_is_none()
{
    let ring = vec![street(0, 1, [1, 1]), street(1, 2, [1, 1]), street(2, 0, [1, 1]), street(1, 9, [1, 1])];
    let roads = roads_between(&row(3), ring);
    assert_eq!(roads.iter().map(steps).collect::<Vec<_>>(), [[0.0, 1.0, 2.0, 0.0]]);
    assert_eq!(roads_between(&[], Vec::new()), []);
}
