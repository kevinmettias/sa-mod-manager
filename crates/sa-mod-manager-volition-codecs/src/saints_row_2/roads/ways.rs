//! The lanes between the same two crossings, taken together as one way with one line.

use sa_mod_manager_road_network::RoadKind;

use super::apart;
use super::lanes::Lane;

/// How far apart the places are that a lane is looked at, in metres.
const STEP: f64 = 4.0;
/// No lane is looked at in more places than this.
const MOST_STEPS: usize = 256;
/// Lanes farther apart than this in their middle belong to two streets.
const ONE_STREET: f64 = 25.0;
/// How far the line may be from the middle of the street, in metres.
const EXACT: f64 = 0.25;

/// The lanes of one street between two crossings.
pub(super) struct Way
{
    pub(super) kind: RoadKind,
    /// Whether it may be driven from the first crossing, and from the second.
    pub(super) open: [bool; 2],
    middle: [f64; 2],
    lanes: Vec<Vec<[f64; 2]>>,
}

impl Way
{
    /// The ways that lanes between the same two crossings make. Each comes with whether
    /// it leads from the second crossing to the first.
    pub(super) fn of(lanes: &[(&Lane, bool)]) -> Vec<Self>
    {
        let longest = lanes.iter().map(|(lane, _)| return lane.length).fold(0.0, f64::max);
        let steps = steps_for(longest);
        let mut ways: Vec<Self> = Vec::new();
        for (lane, leads_back) in lanes
        {
            let Some(kind) = lane.kind else
            {
                continue;
            };
            let middle = lane.at(0.5);
            let mut line = places_of(lane, steps);
            if *leads_back
            {
                line.reverse();
            }
            let known = ways.iter().position(|way| return apart(way.middle, middle) < ONE_STREET);
            let index = known.unwrap_or(ways.len());
            if known.is_none()
            {
                ways.push(Self { kind, open: [false; 2], middle, lanes: Vec::new() });
            }
            if let Some(way) = ways.get_mut(index)
            {
                let [there, back] = way.open;
                way.open = [there || !leads_back, back || *leads_back];
                way.kind = faster(way.kind, kind);
                way.lanes.push(line);
            }
        }
        return ways;
    }

    /// The middle of the lanes, from one crossing to the other. The lanes end around a
    /// crossing and not in it, so the line is drawn towards both, less the farther away.
    pub(super) fn line(&self, [from, to]: [[f64; 2]; 2]) -> Vec<[f64; 2]>
    {
        let steps = self.lanes.first().map_or(0, Vec::len);
        // cast: allow a street has a few lanes
        let count = self.lanes.len() as f64;
        let mut line: Vec<[f64; 2]> = (0..steps)
            .map(|step| {
                let places = self.lanes.iter().filter_map(|lane| return lane.get(step));
                let [x, z] = places.fold([0.0; 2], |[sum_x, sum_z], [x, z]| return [sum_x + x, sum_z + z]);
                return [x / count, z / count];
            })
            .collect();
        let (Some(first), Some(last)) = (line.first().copied(), line.last().copied()) else
        {
            return line;
        };
        // cast: allow a line has a few hundred places at most
        let whole = steps.saturating_sub(1).max(1) as f64;
        for (step, [x, z]) in line.iter_mut().enumerate()
        {
            // cast: allow a line has a few hundred places at most
            let after = step as f64 / whole;
            let before = 1.0 - after;
            *x += (from[0] - first[0]) * before + (to[0] - last[0]) * after;
            *z += (from[1] - first[1]) * before + (to[1] - last[1]) * after;
        }
        return needed(&line);
    }
}

fn faster(one: RoadKind, other: RoadKind) -> RoadKind
{
    return match (one, other)
    {
        (RoadKind::Highway, _) | (_, RoadKind::Highway) => RoadKind::Highway,
        (RoadKind::Street, _) | (_, RoadKind::Street) => RoadKind::Street,
        _ => RoadKind::Lane,
    };
}

fn steps_for(length: f64) -> usize
{
    let steps = (length / STEP).ceil();
    // cast: allow it is a whole number between two and the most
    return if steps.is_finite() { steps.clamp(2.0, MOST_STEPS as f64) as usize } else { 2 };
}

fn places_of(lane: &Lane, steps: usize) -> Vec<[f64; 2]>
{
    // cast: allow a lane is looked at in a few hundred places at most
    return (0..=steps).map(|step| return lane.at(step as f64 / steps as f64)).collect();
}

/// The line without the places that it passes anyway (Douglas and Peucker's way).
fn needed(line: &[[f64; 2]]) -> Vec<[f64; 2]>
{
    let ([first, between @ .., last], true) = (line, line.len() > 2) else
    {
        return line.to_vec();
    };
    let farthest = between
        .iter()
        .enumerate()
        .map(|(index, place)| return (index.saturating_add(1), beside(*place, *first, *last)))
        .max_by(|(_, one), (_, other)| return one.total_cmp(other));
    let Some((index, _)) = farthest.filter(|(_, distance)| return *distance > EXACT) else
    {
        return vec![*first, *last];
    };
    let mut kept = needed(line.get(..=index).unwrap_or_default());
    kept.pop();
    kept.extend(needed(line.get(index..).unwrap_or_default()));
    return kept;
}

/// How far a place is from the straight way between two others.
fn beside([x, z]: [f64; 2], [from_x, from_z]: [f64; 2], to: [f64; 2]) -> f64
{
    let (along_x, along_z) = (to[0] - from_x, to[1] - from_z);
    let square = along_x * along_x + along_z * along_z;
    let share = if square > 0.0 { ((x - from_x) * along_x + (z - from_z) * along_z) / square } else { 0.0 };
    let share = share.clamp(0.0, 1.0);
    return apart([x, z], [from_x + along_x * share, from_z + along_z * share]);
}
