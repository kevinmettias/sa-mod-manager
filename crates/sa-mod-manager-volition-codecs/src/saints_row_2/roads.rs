//! The roads of Stilwater, from the lanes the game's traffic drives by. The file has a
//! curve for each lane; a map wants one line for a street. So the ends of lanes that lie
//! at the same crossing are found first, and all lanes between the same two crossings
//! then make one way. Format and checks: `docs/formats/saints-row-2-packfiles.md`, "Roads".

mod crossings;
mod lanes;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
mod ways;

use std::collections::BTreeMap;

use sa_mod_manager_road_network::{NodeLink, Road, roads_between};

use self::crossings::Crossings;
use self::lanes::Lane;
use self::ways::Way;
use super::hood_parts::CITY_FILE;

pub const ROADS_CODEC: &str = "saints-row-2.roads";

/// Every road of the city file that a car can drive on.
///
/// # Errors
///
/// When the file has no lanes, or none that is a road.
pub fn roads(city: &[u8]) -> Result<Vec<Road>, String>
{
    let lanes = lanes::lanes(city).ok_or_else(|| return format!("`{CITY_FILE}` has no lanes in the form that is known"))?;
    let Crossings { mut places, of_lanes } = Crossings::of(&lanes);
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
    let roads = roads_between(&places, links);
    if roads.is_empty()
    {
        return Err(format!("no lane of `{CITY_FILE}` is a road"));
    }
    return Ok(roads);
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
