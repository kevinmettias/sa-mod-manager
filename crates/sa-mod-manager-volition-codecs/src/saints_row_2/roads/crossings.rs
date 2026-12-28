//! Which ends of lanes lie at the same crossing.

use sa_mod_manager_road_network::RoadKind;

use super::lanes::Lane;
use super::apart;

/// Lanes that follow each other meet within this, in metres.
const MEETING: f64 = 1.0;
/// Lanes farther apart than this at an end are not the two sides of one street there.
const ONE_STREET: f64 = 10.0;

/// The crossings of a net of lanes, and which of them each lane joins.
pub(super) struct Crossings
{
    /// Where each lies: in the middle of all lanes that end there.
    pub(super) places: Vec<[f64; 2]>,
    /// The crossing at the start and at the end of each lane that is a road.
    pub(super) of_lanes: Vec<Option<[usize; 2]>>,
}

impl Crossings
{
    pub(super) fn of(lanes: &[Lane]) -> Self
    {
        let mut ends = Ends::apart(lanes.len());
        for (index, lane) in lanes.iter().enumerate().filter(|(_, lane)| return lane.kind.is_some())
        {
            let road = |other: usize| return lanes.get(other).filter(|other| return other.kind.is_some());
            for next in &lane.next
            {
                if road(*next).is_some_and(|other| return apart(lane.end(), other.start()) < MEETING)
                {
                    ends.join(end_of(index), start_of(*next));
                }
            }
            if let Some((beside, other)) = lane.beside.and_then(|beside| return Some((beside, road(beside)?)))
            {
                ends.join_sides((index, lane), (beside, other));
            }
        }
        return ends.crossings(lanes);
    }
}

fn start_of(lane: usize) -> usize
{
    return lane.saturating_mul(2);
}

fn end_of(lane: usize) -> usize
{
    return start_of(lane).saturating_add(1);
}

/// The two ends of every lane, joined to those that lie at the same crossing.
struct Ends
{
    /// Another end at the same crossing, or the end itself when it speaks for all.
    leads_to: Vec<usize>,
}

impl Ends
{
    fn apart(lanes: usize) -> Self
    {
        return Self { leads_to: (0..start_of(lanes)).collect() };
    }

    fn speaker(&mut self, end: usize) -> usize
    {
        let mut here = end;
        while let Some(next) = self.leads_to.get(here).copied().filter(|next| return *next != here)
        {
            let after = self.leads_to.get(next).copied().unwrap_or(next);
            if let Some(shorter) = self.leads_to.get_mut(here)
            {
                *shorter = after;
            }
            here = next;
        }
        return here;
    }

    fn join(&mut self, one: usize, other: usize)
    {
        let (one, other) = (self.speaker(one), self.speaker(other));
        if let Some(leads_to) = self.leads_to.get_mut(one)
        {
            *leads_to = other;
        }
    }

    /// Two lanes side by side begin and end at the same crossings. The carriageways of a
    /// highway do not: nobody turns from one to the other.
    fn join_sides(&mut self, (index, lane): (usize, &Lane), (other_index, other): (usize, &Lane))
    {
        let goes_along = lane.has_direction_of(other);
        if !goes_along && lane.kind == Some(RoadKind::Highway)
        {
            return;
        }
        let (at_start, at_end) = if goes_along { (other.start(), other.end()) } else { (other.end(), other.start()) };
        if apart(lane.start(), at_start) < ONE_STREET && apart(lane.end(), at_end) < ONE_STREET
        {
            let (start, end) = (start_of(other_index), end_of(other_index));
            let (start, end) = if goes_along { (start, end) } else { (end, start) };
            self.join(start_of(index), start);
            self.join(end_of(index), end);
        }
    }

    fn crossings(&mut self, lanes: &[Lane]) -> Crossings
    {
        let mut numbers = std::collections::BTreeMap::new();
        let mut sums: Vec<([f64; 2], f64)> = Vec::new();
        let mut number = |ends: &mut Self, end: usize, [x, z]: [f64; 2]| {
            let number = *numbers.entry(ends.speaker(end)).or_insert(sums.len());
            if number == sums.len()
            {
                sums.push(([0.0; 2], 0.0));
            }
            if let Some(([sum_x, sum_z], count)) = sums.get_mut(number)
            {
                *sum_x += x;
                *sum_z += z;
                *count += 1.0;
            }
            return number;
        };
        let of_lanes = lanes
            .iter()
            .enumerate()
            .map(|(index, lane)| {
                lane.kind?;
                return Some([number(self, start_of(index), lane.start()), number(self, end_of(index), lane.end())]);
            })
            .collect();
        return Crossings { places: sums.iter().map(|([x, z], count)| return [x / count, z / count]).collect(), of_lanes };
    }
}
