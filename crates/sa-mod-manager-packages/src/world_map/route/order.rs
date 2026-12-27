//! In which order to visit places: always the nearest next, and then improved
//! until neither turning a part of the way around nor moving a few stops to
//! another place in it makes it cheaper.
//!
//! It only knows what the way between two places costs, and the way back may
//! cost something else, as it does on one-way roads.

/// The most rounds of improvement. Far fewer are needed for a whole map.
const MOST_ROUNDS: usize = 60;

/// A gain below this is rounding and not a cheaper way.
const SMALLEST_GAIN: f64 = 1e-6;

/// This many stops in a row are moved together at most.
const LONGEST_MOVE: usize = 3;

/// What the way from each place to each other costs. The first place is where
/// the way starts; the others are the stops.
pub(super) struct Costs(pub(super) Vec<Vec<f64>>);

impl Costs
{
    fn between(&self, from: usize, to: usize) -> f64
    {
        return self.0.get(from).and_then(|costs| return costs.get(to)).copied().unwrap_or(f64::MAX);
    }

    /// What the way costs from one place over the others, in this order.
    fn along(&self, places: impl IntoIterator<Item = usize>) -> f64
    {
        let mut places = places.into_iter();
        let mut here = places.next();
        let mut cost = 0.0;
        for place in places
        {
            cost += here.map_or(0.0, |here| return self.between(here, place));
            here = Some(place);
        }
        return cost;
    }
}

/// The stops in the order to visit them, by their place in `costs`. The way ends
/// at the last one and does not lead back.
pub(super) fn cheapest_order(costs: &Costs) -> Vec<usize>
{
    let mut way = nearest_next(costs);
    for _ in 0..MOST_ROUNDS
    {
        let has_turned = turn_parts(costs, &mut way);
        let has_moved = move_stops(costs, &mut way);
        if !has_turned && !has_moved
        {
            break;
        }
    }
    return way;
}

fn nearest_next(costs: &Costs) -> Vec<usize>
{
    let mut left: Vec<usize> = (1..costs.0.len()).collect();
    let mut way = Vec::with_capacity(left.len());
    let mut here = 0;
    loop
    {
        let nearest = left
            .iter()
            .enumerate()
            .min_by(|(_, one), (_, other)| return costs.between(here, **one).total_cmp(&costs.between(here, **other)))
            .map(|(place, _)| return place);
        let Some(place) = nearest else
        {
            return way;
        };
        here = left.swap_remove(place);
        way.push(here);
    }
}

/// Turn every part of the way around that is cheaper the other way. False when
/// there was none.
fn turn_parts(costs: &Costs, way: &mut [usize]) -> bool
{
    let mut has_changed = false;
    for first in 0..way.len()
    {
        // What the part costs inside, as it is and turned around.
        let (mut ahead, mut back) = (0.0, 0.0);
        for last in first.saturating_add(1)..way.len()
        {
            let at = |index: usize| return way.get(index).copied();
            let before = first.checked_sub(1).and_then(at).unwrap_or(0);
            let (Some(from), Some(inner), Some(to)) = (at(first), at(last.saturating_sub(1)), at(last)) else
            {
                continue;
            };
            ahead += costs.between(inner, to);
            back += costs.between(to, inner);
            let after = at(last.saturating_add(1));
            let leave = |place: usize| return after.map_or(0.0, |after| return costs.between(place, after));
            let now = costs.between(before, from) + ahead + leave(to);
            let turned = costs.between(before, to) + back + leave(from);
            if now - turned > SMALLEST_GAIN
                && let Some(part) = way.get_mut(first..=last)
            {
                part.reverse();
                std::mem::swap(&mut ahead, &mut back);
                has_changed = true;
            }
        }
    }
    return has_changed;
}

/// Move up to a few stops that follow each other to where they are less of a
/// detour, turned around when that is cheaper. False when there were none.
fn move_stops(costs: &Costs, way: &mut Vec<usize>) -> bool
{
    let mut has_changed = false;
    for length in 1..=LONGEST_MOVE
    {
        for first in 0..way.len()
        {
            if let Some((to, is_turned)) = better_place(costs, way, first, length)
            {
                let mut moved: Vec<usize> = way.drain(first..first.saturating_add(length)).collect();
                if is_turned
                {
                    moved.reverse();
                }
                way.splice(to..to, moved);
                has_changed = true;
            }
        }
    }
    return has_changed;
}

/// Where in the rest of the way the `length` stops from `first` on are the least
/// detour, and whether turned around; nothing when that is where they are.
fn better_place(costs: &Costs, way: &[usize], first: usize, length: usize) -> Option<(usize, bool)>
{
    let after = first.saturating_add(length);
    let part = way.get(first..after)?;
    let (from, to) = (*part.first()?, *part.last()?);
    let (ahead, back) = (costs.along(part.iter().copied()), costs.along(part.iter().rev().copied()));
    // The way without them, whose places are counted as they will be then.
    let rest = |index: usize| {
        return way.get(if index < first { index } else { index.saturating_add(length) }).copied();
    };
    let detour = |at: usize, from: usize, to: usize| {
        let before = at.checked_sub(1).and_then(rest).unwrap_or(0);
        return match rest(at)
        {
            Some(next) => costs.between(before, from) + costs.between(to, next) - costs.between(before, next),
            None => costs.between(before, from),
        };
    };
    let now = detour(first, from, to) + ahead;
    let mut best = (now - SMALLEST_GAIN, None);
    for at in 0..=way.len().saturating_sub(length)
    {
        for (is_turned, detour) in [(false, detour(at, from, to) + ahead), (true, detour(at, to, from) + back)]
        {
            if detour < best.0
            {
                best = (detour, Some((at, is_turned)));
            }
        }
    }
    return best.1;
}

#[cfg(test)]
mod tests
{
    use super::super::distance;
    use super::*;

    /// The costs of straight ways from the origin through `stops`.
    fn straight(stops: &[[f64; 2]]) -> Costs
    {
        let places: Vec<[f64; 2]> = std::iter::once([0.0, 0.0]).chain(stops.iter().copied()).collect();
        return Costs(places.iter().map(|from| return places.iter().map(|to| return distance(*from, *to)).collect()).collect());
    }

    fn cost_of(costs: &Costs, way: &[usize]) -> f64
    {
        return costs.along(std::iter::once(0).chain(way.iter().copied()));
    }

    /// Made-up numbers, the same in every run.
    fn numbers() -> impl FnMut() -> f64
    {
        let mut seed = 7u32;
        return move || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            return f64::from((seed >> 16) % 1000);
        };
    }

    #[test]
    fn a_line_of_places_is_walked_from_end_to_end()
    {
        let costs = straight(&[[30.0, 0.0], [10.0, 0.0], [50.0, 0.0], [20.0, 0.0], [40.0, 0.0]]);
        assert_eq!(cheapest_order(&costs), [2, 4, 1, 5, 3]);
    }

    #[test]
    fn moving_stops_makes_the_way_cheaper_than_turning_parts_alone()
    {
        let mut number = numbers();
        let mut cheaper = 0;
        for _ in 0..12
        {
            let stops: Vec<[f64; 2]> = (0..40).map(|_| return [number(), number()]).collect();
            let costs = straight(&stops);
            let mut turned = nearest_next(&costs);
            while turn_parts(&costs, &mut turned) {}
            let way = cheapest_order(&costs);
            let mut visited = way.clone();
            visited.sort_unstable();
            assert_eq!(visited, (1..=40).collect::<Vec<_>>(), "every place once");
            cheaper += u32::from(cost_of(&costs, &way) < cost_of(&costs, &turned) - 1e-6);
        }
        assert!(cheaper >= 9, "cheaper in {cheaper} of 12");
    }

    #[test]
    fn a_way_that_crosses_itself_is_untangled()
    {
        // The nearest is always taken first, which leaves the far left for last.
        let costs = straight(&[[-1.1, 0.0], [1.0, 0.0], [3.2, 0.0], [7.0, 0.0], [-9.0, 0.0]]);
        let way = cheapest_order(&costs);
        assert!(cost_of(&costs, &way) < 25.1, "{way:?}");
        let mut all = way.clone();
        all.sort_unstable();
        assert_eq!(all, [1, 2, 3, 4, 5], "every place is visited once");
    }

    #[test]
    fn a_ring_of_one_way_roads_is_driven_the_way_it_runs()
    {
        // Five places in a ring: on to the next costs 1, and so back to the one before costs 4.
        let ring = |from: usize, to: usize| return f64::from(u8::try_from((to + 5 - from) % 5).expect("a small number"));
        let costs = Costs((0..5).map(|from| return (0..5).map(|to| return ring(from, to)).collect()).collect());
        assert_eq!(cheapest_order(&costs), [1, 2, 3, 4]);
    }

    #[test]
    fn improving_never_makes_a_way_dearer_when_ways_back_differ()
    {
        let mut number = numbers();
        for _ in 0..12
        {
            let costs = Costs((0..20).map(|_| return (0..20).map(|_| return number()).collect()).collect());
            let first = nearest_next(&costs);
            let mut way = first.clone();
            let mut before = cost_of(&costs, &way);
            for _ in 0..4
            {
                turn_parts(&costs, &mut way);
                let turned = cost_of(&costs, &way);
                assert!(turned <= before + 1e-6, "turned {turned}, before {before}");
                move_stops(&costs, &mut way);
                before = cost_of(&costs, &way);
                assert!(before <= turned + 1e-6, "moved {before}, turned {turned}");
            }
        }
    }

    #[test]
    fn no_places_and_places_on_one_spot_are_fine()
    {
        assert!(cheapest_order(&straight(&[])).is_empty());
        let mut order = cheapest_order(&straight(&[[2.0, 2.0], [2.0, 2.0], [2.0, 2.0]]));
        order.sort_unstable();
        assert_eq!(order, [1, 2, 3]);
    }
}
