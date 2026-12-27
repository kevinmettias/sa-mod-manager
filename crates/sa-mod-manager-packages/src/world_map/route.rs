//! In which order to visit places: always the nearest next, and then improved
//! until turning no part of the way around makes it shorter.

use super::{MapMarker, MarkerState};

/// The most rounds of improvement. Far fewer are needed for a whole map.
const MOST_ROUNDS: usize = 60;

/// A gain below this is rounding and not a shorter way.
const SMALLEST_GAIN: f64 = 1e-6;

/// The places in `stops`, by their position in it, in the order to visit them
/// from `start`. The way ends at the last one and does not lead back.
fn plan_route(start: [f64; 2], stops: &[[f64; 2]]) -> Vec<usize>
{
    let mut way = nearest_next(start, stops);
    for _ in 0..MOST_ROUNDS
    {
        if !shorten(start, &mut way)
        {
            break;
        }
    }
    return way.into_iter().map(|(index, _)| return index).collect();
}

/// A place to go to, with every missing marker there.
#[derive(Clone, Debug)]
pub struct Stop<'m>
{
    pub world: [f64; 2],
    pub markers: Vec<&'m MapMarker>,
}

/// The way from `start` through the places of `markers` where something is
/// missing that can be done at this point of the story. Markers at one place are
/// one stop.
pub fn stops_through<'m>(start: [f64; 2], markers: impl Iterator<Item = &'m MapMarker>) -> Vec<Stop<'m>>
{
    let mut places: Vec<Stop<'m>> = Vec::new();
    for marker in markers.filter(|marker| return marker.state == MarkerState::Missing && !marker.is_shut())
    {
        let Some(world) = marker.world else
        {
            continue;
        };
        match places.iter_mut().find(|place| return place.world.map(f64::to_bits) == world.map(f64::to_bits))
        {
            Some(place) => place.markers.push(marker),
            None => places.push(Stop { world, markers: vec![marker] }),
        }
    }
    let worlds: Vec<[f64; 2]> = places.iter().map(|place| return place.world).collect();
    return plan_route(start, &worlds).into_iter().filter_map(|index| return places.get(index).cloned()).collect();
}

/// How far two places are apart.
pub fn distance([x, y]: [f64; 2], [to_x, to_y]: [f64; 2]) -> f64
{
    return (x - to_x).hypot(y - to_y);
}

/// How long the way from `start` through `stops` is.
pub fn way_length(start: [f64; 2], stops: impl IntoIterator<Item = [f64; 2]>) -> f64
{
    let mut here = start;
    let mut length = 0.0;
    for stop in stops
    {
        length += distance(here, stop);
        here = stop;
    }
    return length;
}

fn nearest_next(start: [f64; 2], stops: &[[f64; 2]]) -> Vec<(usize, [f64; 2])>
{
    let mut left: Vec<(usize, [f64; 2])> = stops.iter().copied().enumerate().collect();
    let mut way = Vec::with_capacity(left.len());
    let mut here = start;
    loop
    {
        let nearest = left
            .iter()
            .enumerate()
            .min_by(|(_, (_, one)), (_, (_, other))| return distance(here, *one).total_cmp(&distance(here, *other)))
            .map(|(place, _)| return place);
        let Some(place) = nearest else
        {
            return way;
        };
        let stop = left.swap_remove(place);
        here = stop.1;
        way.push(stop);
    }
}

/// Turn every part of the way around whose ends then lie closer to their
/// neighbours. False when there was none.
fn shorten(start: [f64; 2], way: &mut [(usize, [f64; 2])]) -> bool
{
    let mut has_changed = false;
    for first in 0..way.len()
    {
        for last in first.saturating_add(1)..way.len()
        {
            let at = |index: usize| return way.get(index).map(|(_, place)| return *place);
            let before = first.checked_sub(1).and_then(at).unwrap_or(start);
            let (Some(from), Some(to)) = (at(first), at(last)) else
            {
                continue;
            };
            let after = at(last.saturating_add(1));
            let leave = |place: [f64; 2]| return after.map_or(0.0, |after| return distance(place, after));
            let gain = distance(before, from) + leave(to) - distance(before, to) - leave(from);
            if gain > SMALLEST_GAIN
                && let Some(part) = way.get_mut(first..=last)
            {
                part.reverse();
                has_changed = true;
            }
        }
    }
    return has_changed;
}

#[cfg(test)]
mod tests
{
    use super::{distance, plan_route, way_length};

    #[test]
    fn a_line_of_places_is_walked_from_end_to_end()
    {
        let stops = [[30.0, 0.0], [10.0, 0.0], [50.0, 0.0], [20.0, 0.0], [40.0, 0.0]];
        assert_eq!(plan_route([0.0, 0.0], &stops), [1, 3, 0, 4, 2]);
    }

    #[test]
    fn a_way_that_crosses_itself_is_untangled()
    {
        // The nearest is always taken first, which leaves the far left for last.
        let stops = [[-1.1, 0.0], [1.0, 0.0], [3.2, 0.0], [7.0, 0.0], [-9.0, 0.0]];
        let order = plan_route([0.0, 0.0], &stops);
        let walked = order.iter().filter_map(|index| return stops.get(*index).copied());
        assert!(way_length([0.0, 0.0], walked) < 25.1, "{order:?}");
        let mut all = order.clone();
        all.sort_unstable();
        assert_eq!(all, [0, 1, 2, 3, 4], "every place is visited once");
    }

    #[test]
    fn no_places_and_places_on_one_spot_are_fine()
    {
        assert!(plan_route([5.0, 5.0], &[]).is_empty());
        let mut order = plan_route([0.0, 0.0], &[[2.0, 2.0], [2.0, 2.0], [2.0, 2.0]]);
        order.sort_unstable();
        assert_eq!(order, [0, 1, 2]);
        assert!((distance([0.0, 3.0], [4.0, 0.0]) - 5.0).abs() < f64::EPSILON);
    }
}
