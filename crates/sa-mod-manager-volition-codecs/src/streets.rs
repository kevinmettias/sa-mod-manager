//! Roads out of lanes. The files of some games have a curve for each lane that their traffic
//! drives by; a map wants one line for a street. So the ends of lanes that lie at the same
//! crossing are found first, and all lanes between the same two crossings then make one way.

mod crossings;
mod lane;
mod ways;

use std::collections::BTreeMap;

use sa_mod_manager_road_network::{NodeLink, Road, roads_between};

use self::crossings::Crossings;
use self::ways::Way;

pub(crate) use self::lane::Lane;

/// The roads that these lanes make. Those without a kind are none, but keep their numbers.
pub(crate) fn roads_of(lanes: &[Lane]) -> Vec<Road>
{
    let Crossings { mut places, of_lanes } = Crossings::of(lanes);
    let mut between: BTreeMap<[usize; 2], Vec<(&Lane, bool)>> = BTreeMap::new();
    for (lane, ends) in lanes.iter().zip(&of_lanes)
    {
        // A lane that comes back to its own crossing leads nowhere.
        if let Some([from, to]) = ends.filter(|[from, to]| return from != to)
        {
            between.entry([from.min(to), from.max(to)]).or_default().push((lane, from > to));
        }
    }
    let mut links = Vec::new();
    for (ends, lanes) in &between
    {
        let [Some(from), Some(to)] = ends.map(|end| return places.get(end).copied()) else
        {
            continue;
        };
        for way in Way::of(lanes)
        {
            links.extend(links_along(&way, &way.line([from, to]), *ends, &mut places));
        }
    }
    return roads_between(&places, links);
}

/// The straight links that a way consists of. The places between its ends are added to
/// those of the crossings.
fn links_along(way: &Way, line: &[[f64; 2]], [from, to]: [usize; 2], places: &mut Vec<[f64; 2]>) -> Vec<NodeLink>
{
    let mut nodes = vec![from];
    for place in line.iter().skip(1).take(line.len().saturating_sub(2))
    {
        nodes.push(places.len());
        places.push(*place);
    }
    nodes.push(to);
    let following = nodes.iter().skip(1);
    return nodes.iter().zip(following).map(|(one, next)| return NodeLink { ends: [*one, *next], kind: way.kind, open: way.open }).collect();
}

/// How far two places are from each other.
fn apart([x, z]: [f64; 2], [other_x, other_z]: [f64; 2]) -> f64
{
    return (x - other_x).hypot(z - other_z);
}
