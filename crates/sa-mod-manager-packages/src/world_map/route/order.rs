//! In which order to visit places: the nearest next at first, and then improved
//! until neither turning a part of the way around nor moving stops to another
//! place in it makes it cheaper. After that the way is mixed up a little and
//! improved again, many times over, and the cheapest one found is kept.
//!
//! It only knows what the way between two places costs, and the way back may
//! cost something else, as it does on one-way roads.

/// The most rounds of improvement. Far fewer are needed for a whole map.
const MOST_ROUNDS: usize = 60;

/// A gain below this is rounding and not a cheaper way.
const SMALLEST_GAIN: f64 = 1e-6;

/// This many stops in a row are moved together at most, unless they are all of
/// a kind.
const LONGEST_MOVE: usize = 3;

/// How often a way is mixed up, and how often in all times its stops: a way
/// with many of them is mixed up less often, as each time takes longer.
const MOST_TRIES: usize = 600;
const MOST_STOPS: usize = 60_000;

/// Fewer stops than this have no four parts to change around.
const LEAST_TO_MIX: usize = 5;

/// What the way from each place to each other costs. The first place is where
/// the way starts; the others are the stops.
pub(super) struct Costs
{
    /// From the first place to each, then from the second, and so on.
    table: Vec<f64>,
    places: usize,
    /// The kind of each place.
    kinds: Vec<usize>,
    /// What it costs besides that the next stop is of another kind. The table has it.
    change: f64,
}

impl Costs
{
    /// The start needs no kind that means something: going to the first stop is
    /// no change.
    pub(super) fn new(table: Vec<Vec<f64>>, kinds: Vec<usize>) -> Self
    {
        return Self { places: table.len(), table: table.concat(), kinds, change: 0.0 };
    }

    fn between(&self, from: usize, to: usize) -> f64
    {
        return self.table.get(from.saturating_mul(self.places).saturating_add(to)).copied().unwrap_or(f64::MAX);
    }

    /// Make every change to a stop of another kind cost `change` more.
    fn charge_changes(&mut self, change: f64)
    {
        self.change = change;
        for from in 1..self.places
        {
            for to in (1..self.places).filter(|to| return self.kinds.get(from) != self.kinds.get(*to))
            {
                if let Some(cost) = self.table.get_mut(from.saturating_mul(self.places).saturating_add(to))
                {
                    *cost += change;
                }
            }
        }
    }

    fn is_one_kind(&self, one: usize, other: usize) -> bool
    {
        return self.kinds.get(one) == self.kinds.get(other);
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

    /// What a way through all stops costs.
    fn of(&self, way: &[usize]) -> f64
    {
        return self.along(std::iter::once(0).chain(way.iter().copied()));
    }
}

/// The stops in the order to visit them, by their place in `costs`, whatever
/// kind they are. The way ends at the last one and does not lead back.
pub(super) fn cheapest_order(costs: &Costs) -> Vec<usize>
{
    return mixed_up(costs, improved(costs, nearest_next(costs), &mut Awake::all(costs)));
}

/// The same, with every stop of a kind before the first of the next kind.
pub(super) fn order_kind_by_kind(mut costs: Costs) -> Vec<usize>
{
    // Dearer than any way through all of them, so that no detour is worth it.
    let known = costs.table.iter().copied().filter(|cost| return *cost < f64::MAX / 2.0);
    // cast: allow a map has far fewer places than an f64 counts exactly
    let places = costs.places as f64;
    let change = 1.0 + places * known.fold(0.0, f64::max);
    costs.charge_changes(change);
    return cheapest_order(&costs);
}

/// The stops whose neighbours have changed. Only there can a way that was good
/// be made cheaper, which saves looking at all of it again.
struct Awake(Vec<bool>);

impl Awake
{
    fn all(costs: &Costs) -> Self
    {
        return Self(vec![true; costs.places]);
    }

    fn none(costs: &Costs) -> Self
    {
        return Self(vec![false; costs.places]);
    }

    /// Wake the stops before and after each of the places where a way was cut.
    fn wake(&mut self, way: &[usize], cuts: impl IntoIterator<Item = usize>)
    {
        for cut in cuts
        {
            for stop in way.iter().skip(cut.saturating_sub(1)).take(2)
            {
                if let Some(is_awake) = self.0.get_mut(*stop)
                {
                    *is_awake = true;
                }
            }
        }
    }

    /// Whether the stop is awake. It is not any more afterwards.
    fn take(&mut self, stop: usize) -> bool
    {
        return self.0.get_mut(stop).is_some_and(std::mem::take);
    }
}

fn improved(costs: &Costs, mut way: Vec<usize>, awake: &mut Awake) -> Vec<usize>
{
    for _ in 0..MOST_ROUNDS
    {
        let mut has_changed = false;
        for place in 0..way.len()
        {
            if way.get(place).is_some_and(|stop| return awake.take(*stop))
            {
                has_changed |= turn_parts(costs, &mut way, place, awake);
                has_changed |= move_stops(costs, &mut way, place, awake);
            }
        }
        if !has_changed
        {
            break;
        }
    }
    return way;
}

/// Change parts of the way around at random and improve it again, and keep what
/// is cheaper. The same stops always give the same way.
fn mixed_up(costs: &Costs, mut way: Vec<usize>) -> Vec<usize>
{
    if way.len() < LEAST_TO_MIX
    {
        return way;
    }
    let tries = MOST_STOPS.checked_div(way.len()).unwrap_or(1).clamp(1, MOST_TRIES);
    let mut awake = Awake::none(costs);
    let mut cost = costs.of(&way);
    let mut random = Random(0x2545_F491_4F6C_DD1D);
    for _ in 0..tries
    {
        let changed = parts_changed(costs, &way, &mut random, &mut awake);
        let changed = improved(costs, changed, &mut awake);
        let new_cost = costs.of(&changed);
        if cost - new_cost > SMALLEST_GAIN
        {
            (way, cost) = (changed, new_cost);
        }
    }
    return way;
}

/// The way with two parts that follow each other in the other order. Neither
/// turning parts nor moving a few stops undoes that.
fn parts_changed(costs: &Costs, way: &[usize], random: &mut Random, awake: &mut Awake) -> Vec<usize>
{
    let places = places_to_cut(costs, way, random);
    let mut cuts = [0; 3].map(|_: usize| return places.get(random.below(places.len())).copied().unwrap_or(0));
    cuts.sort_unstable();
    let [first, second, third] = cuts;
    let part = |from: usize, to: usize| return way.get(from..to).unwrap_or_default();
    let changed = [part(0, first), part(second, third), part(first, second), part(third, way.len())].concat();
    awake.wake(&changed, [first, first.saturating_add(third.saturating_sub(second)), third]);
    return changed;
}

/// Where the way may be cut: anywhere, or when kinds stay together either only
/// between two kinds or only inside one.
fn places_to_cut(costs: &Costs, way: &[usize], random: &mut Random) -> Vec<usize>
{
    let anywhere = 0..=way.len();
    if costs.change <= 0.0
    {
        return anywhere.collect();
    }
    let is_border = |place: &usize| {
        let before = place.checked_sub(1).and_then(|before| return way.get(before));
        return before.zip(way.get(*place)).is_none_or(|(one, other)| return !costs.is_one_kind(*one, *other));
    };
    let borders: Vec<usize> = anywhere.filter(is_border).collect();
    // As often between kinds as inside one of them, each as likely as it is long.
    let inside = random.below(way.len());
    let next = borders.partition_point(|border| return *border <= inside);
    return match (next.checked_sub(1).and_then(|last| return borders.get(last)), borders.get(next))
    {
        (Some(from), Some(to)) if random.below(2) == 0 => (*from..=*to).collect(),
        _ => borders,
    };
}

/// Numbers that look random and are the same each time.
struct Random(u64);

impl Random
{
    fn below(&mut self, limit: usize) -> usize
    {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let below = u64::try_from(limit).ok().and_then(|limit| return self.0.checked_rem(limit));
        return below.and_then(|number| return usize::try_from(number).ok()).unwrap_or(0);
    }
}

fn nearest_next(costs: &Costs) -> Vec<usize>
{
    let mut left: Vec<usize> = (1..costs.places).collect();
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

/// Turn around the parts of the way that begin or end at `place` and are
/// cheaper the other way. False when there were none.
fn turn_parts(costs: &Costs, way: &mut [usize], place: usize, awake: &mut Awake) -> bool
{
    let ending = (0..place).rev().map(|first| return (first, place, first));
    let mut has_changed = turn_growing(costs, way, ending, awake);
    let beginning = (place.saturating_add(1)..way.len()).map(|last| return (place, last, last.saturating_sub(1)));
    has_changed |= turn_growing(costs, way, beginning, awake);
    return has_changed;
}

/// The same for parts that grow by one stop each time: the first and the last
/// place of each, and the first of the two places that the part has grown by.
fn turn_growing(costs: &Costs, way: &mut [usize], parts: impl Iterator<Item = (usize, usize, usize)>, awake: &mut Awake) -> bool
{
    let mut has_changed = false;
    // What the part costs inside, as it is and turned around.
    let (mut ahead, mut back) = (0.0, 0.0);
    for (first, last, grown) in parts
    {
        let at = |index: usize| return way.get(index).copied();
        let before = first.checked_sub(1).and_then(at).unwrap_or(0);
        let (Some(from), Some(to), Some(one), Some(next)) = (at(first), at(last), at(grown), at(grown.saturating_add(1))) else
        {
            continue;
        };
        ahead += costs.between(one, next);
        back += costs.between(next, one);
        let after = at(last.saturating_add(1));
        let leave = |place: usize| return after.map_or(0.0, |after| return costs.between(place, after));
        let now = costs.between(before, from) + ahead + leave(to);
        let turned = costs.between(before, to) + back + leave(from);
        if now - turned > SMALLEST_GAIN
            && let Some(part) = way.get_mut(first..=last)
        {
            part.reverse();
            std::mem::swap(&mut ahead, &mut back);
            awake.wake(way, [first, last.saturating_add(1)]);
            has_changed = true;
        }
    }
    return has_changed;
}

/// Move up to a few stops from `first` on, or all of a kind that begin there,
/// to where they are less of a detour, turned around when that is cheaper.
/// False when there were none.
fn move_stops(costs: &Costs, way: &mut Vec<usize>, first: usize, awake: &mut Awake) -> bool
{
    let mut has_changed = false;
    for longest in 1..=LONGEST_MOVE.saturating_add(1)
    {
        let length = if longest <= LONGEST_MOVE { longest } else { length_of_kind(costs, way, first) };
        if let Some((to, is_turned)) = better_place(costs, way, first, length)
        {
            let mut moved: Vec<usize> = way.drain(first..first.saturating_add(length)).collect();
            if is_turned
            {
                moved.reverse();
            }
            way.splice(to..to, moved);
            // Where they were lies behind them when they went forward.
            let left = if to < first { first.saturating_add(length) } else { first };
            awake.wake(way, [left, to, to.saturating_add(length)]);
            has_changed = true;
        }
    }
    return has_changed;
}

/// How many stops of one kind follow each other from `first` on, when the kind
/// matters and starts there. Else it is one stop, which is moved anyway.
fn length_of_kind(costs: &Costs, way: &[usize], first: usize) -> usize
{
    let is_like = |index: usize, stop: usize| return way.get(index).is_some_and(|other| return costs.is_one_kind(*other, stop));
    let Some(stop) = way.get(first).copied().filter(|stop| {
        return costs.change > 0.0 && !first.checked_sub(1).is_some_and(|before| return is_like(before, *stop));
    })
    else
    {
        return 1;
    };
    return way.iter().skip(first).take_while(|other| return costs.is_one_kind(**other, stop)).count();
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
        let table = places.iter().map(|from| return places.iter().map(|to| return distance(*from, *to)).collect()).collect();
        return Costs::new(table, vec![0; places.len()]);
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

    /// Turn the parts that begin or end at any place. False when there were none.
    fn turn_everywhere(costs: &Costs, way: &mut [usize]) -> bool
    {
        let mut has_changed = false;
        for place in 0..way.len()
        {
            has_changed |= turn_parts(costs, way, place, &mut Awake::none(costs));
        }
        return has_changed;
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
            while turn_everywhere(&costs, &mut turned) {}
            let way = improved(&costs, nearest_next(&costs), &mut Awake::all(&costs));
            let mut visited = way.clone();
            visited.sort_unstable();
            assert_eq!(visited, (1..=40).collect::<Vec<_>>(), "every place once");
            cheaper += u32::from(costs.of(&way) < costs.of(&turned) - 1e-6);
        }
        assert!(cheaper >= 9, "cheaper in {cheaper} of 12");
    }

    #[test]
    fn a_way_that_crosses_itself_is_untangled()
    {
        // The nearest is always taken first, which leaves the far left for last.
        let costs = straight(&[[-1.1, 0.0], [1.0, 0.0], [3.2, 0.0], [7.0, 0.0], [-9.0, 0.0]]);
        let way = cheapest_order(&costs);
        assert!(costs.of(&way) < 25.1, "{way:?}");
        let mut all = way.clone();
        all.sort_unstable();
        assert_eq!(all, [1, 2, 3, 4, 5], "every place is visited once");
    }

    #[test]
    fn a_ring_of_one_way_roads_is_driven_the_way_it_runs()
    {
        // Five places in a ring: on to the next costs 1, and so back to the one before costs 4.
        let ring = |from: usize, to: usize| return f64::from(u8::try_from((to + 5 - from) % 5).expect("a small number"));
        let costs = Costs::new((0..5).map(|from| return (0..5).map(|to| return ring(from, to)).collect()).collect(), vec![0; 5]);
        assert_eq!(cheapest_order(&costs), [1, 2, 3, 4]);
    }

    #[test]
    fn improving_never_makes_a_way_dearer_when_ways_back_differ()
    {
        let mut number = numbers();
        for _ in 0..12
        {
            let costs = Costs::new((0..20).map(|_| return (0..20).map(|_| return number()).collect()).collect(), vec![0; 20]);
            let first = nearest_next(&costs);
            let mut way = first.clone();
            let mut before = costs.of(&way);
            for _ in 0..4
            {
                turn_everywhere(&costs, &mut way);
                let turned = costs.of(&way);
                assert!(turned <= before + 1e-6, "turned {turned}, before {before}");
                for place in 0..way.len()
                {
                    move_stops(&costs, &mut way, place, &mut Awake::none(&costs));
                }
                before = costs.of(&way);
                assert!(before <= turned + 1e-6, "moved {before}, turned {turned}");
            }
        }
    }

    /// How often the next stop of a way is of another kind.
    fn changes(costs: &Costs, way: &[usize]) -> usize
    {
        return way.iter().zip(way.iter().skip(1)).filter(|(one, other)| return !costs.is_one_kind(**one, **other)).count();
    }

    #[test]
    fn mixing_the_way_up_finds_a_cheaper_one_and_always_the_same()
    {
        let mut number = numbers();
        let mut cheaper = 0;
        for _ in 0..4
        {
            let stops: Vec<[f64; 2]> = (0..25).map(|_| return [number(), number()]).collect();
            let costs = straight(&stops);
            let first = improved(&costs, nearest_next(&costs), &mut Awake::all(&costs));
            let way = cheapest_order(&costs);
            assert!(costs.of(&way) <= costs.of(&first) + 1e-6);
            assert_eq!(way, cheapest_order(&costs));
            cheaper += u32::from(costs.of(&way) < costs.of(&first) - 1.0);
        }
        assert!(cheaper >= 1, "cheaper in {cheaper} of 4");
    }

    #[test]
    fn one_kind_at_a_time_visits_all_of_a_kind_before_the_next()
    {
        let mut number = numbers();
        let stops: Vec<[f64; 2]> = (0..20).map(|_| return [number(), number()]).collect();
        let sorted = |mut way: Vec<usize>| {
            way.sort_unstable();
            return way;
        };
        let costs = || return Costs { kinds: (0..=20).map(|place: usize| return place % 4).collect(), ..straight(&stops) };
        let (mixed, by_kind) = (cheapest_order(&costs()), order_kind_by_kind(costs()));
        assert!(changes(&costs(), &mixed) > 3, "the kinds lie among each other");
        assert_eq!(changes(&costs(), &by_kind), 3, "{by_kind:?}");
        assert_eq!(sorted(by_kind.clone()), (1..=20).collect::<Vec<_>>(), "every place once");
        assert!(costs().of(&by_kind) > costs().of(&mixed), "and that is a longer way");
    }

    #[test]
    fn the_kind_that_makes_the_shorter_way_comes_first()
    {
        // The nearest stop is of the first kind, whose others lie far behind all of the second.
        let stops = [[0.0, -4.0], [90.0, 0.0], [100.0, 0.0], [10.0, 0.0], [20.0, 0.0], [30.0, 0.0]];
        let costs = Costs { kinds: vec![0, 1, 1, 1, 2, 2, 2], ..straight(&stops) };
        assert_eq!(order_kind_by_kind(costs), [4, 5, 6, 1, 2, 3]);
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
