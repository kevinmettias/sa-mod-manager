//! In which order to visit places: the nearest next at first, and then improved
//! until neither turning a part of the way around nor moving stops to another
//! place in it makes it cheaper. After that two parts of it change places and it
//! is improved again there, many times over, and what is cheaper is kept.
//!
//! It only knows what the way between two places costs, and the way back may
//! cost something else, as it does on one-way roads. Only the places that are
//! near a stop are tried beside it, and what a change costs is known at once,
//! so that a try takes no longer on a whole map than on a part of it.

/// A gain below this is rounding and not a cheaper way.
const SMALLEST_GAIN: f64 = 1e-6;

/// This many stops in a row are moved together at most, unless they are all of
/// a kind.
const LONGEST_MOVE: usize = 3;

/// How many places are tried before and after each stop: the nearest ones, and
/// where a change of kind costs something the nearest of other kinds too.
const NEAR: usize = 8;
const NEAR_OF_OTHERS: usize = 5;

/// How often parts change places, for each stop of the way.
const TRIES_FOR_EACH: usize = 10;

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
        let mut costs = Self { places: table.len(), table: table.concat(), kinds, change: 0.0 };
        // The sums of a way are to stay numbers where no way leads to a place.
        let dearest = costs.more_than_any_way();
        for cost in costs.table.iter_mut().filter(|cost| return !is_known(**cost))
        {
            *cost = dearest;
        }
        return costs;
    }

    /// Dearer than any way through all places.
    fn more_than_any_way(&self) -> f64
    {
        let known = self.table.iter().copied().filter(|cost| return is_known(*cost));
        // cast: allow a map has far fewer places than an f64 counts exactly
        return 1.0 + self.places as f64 * known.fold(0.0, f64::max);
    }

    fn between(&self, from: usize, to: usize) -> f64
    {
        return self.table.get(from.saturating_mul(self.places).saturating_add(to)).copied().unwrap_or(f64::MAX);
    }

    /// Let every change of kind between two stops cost this much more.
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

    /// The stops nearest to a place, by what `cost` says of each.
    fn nearest(&self, place: usize, cost: impl Fn(usize) -> f64) -> Vec<usize>
    {
        let mut others: Vec<usize> = (1..self.places).filter(|other| return *other != place).collect();
        others.sort_by(|one, other| return cost(*one).total_cmp(&cost(*other)));
        let mut of_others = Vec::new();
        if self.change > 0.0
        {
            of_others.extend(others.iter().copied().filter(|other| return !self.is_one_kind(place, *other)).take(NEAR_OF_OTHERS));
        }
        others.truncate(NEAR);
        of_others.retain(|other| return !others.contains(other));
        others.append(&mut of_others);
        return others;
    }
}

/// Whether it is the cost of a way, and not of a place that no way leads to.
fn is_known(cost: f64) -> bool
{
    return cost < f64::MAX / 2.0;
}

/// The stops in the order to visit them, by their place in `costs`, whatever
/// kind they are. The way ends at the last one and does not lead back.
pub(super) fn cheapest_order(costs: &Costs) -> Vec<usize>
{
    let mut way = Way::new(costs, nearest_next(costs));
    let mut awake: Vec<usize> = (0..costs.places).collect();
    way.improve(&mut awake);
    way.mix_up();
    return way.stops.split_off(1.min(way.stops.len()));
}

/// The same, with every stop of a kind before the first of the next kind.
pub(super) fn order_kind_by_kind(mut costs: Costs) -> Vec<usize>
{
    // No detour is worth that much.
    costs.charge_changes(costs.more_than_any_way());
    return cheapest_order(&costs);
}

/// A change to the way: the part from `first` to `last` goes behind the stop at
/// `behind`, which is not in it, or stays where it is; and it may be turned around.
#[derive(Clone, Copy)]
struct Move
{
    first: usize,
    last: usize,
    behind: usize,
    is_turned: bool,
}

/// The way as it is now, with what tells at once what a change to it costs.
struct Way<'c>
{
    costs: &'c Costs,
    /// The start, and then the stops in their order.
    stops: Vec<usize>,
    /// Where each place stands in it.
    standing: Vec<usize>,
    /// What the way costs up to each of its stops, and what it costs back from there.
    ahead: Vec<f64>,
    back: Vec<f64>,
    /// The nearest places to come from and to go to, for each place.
    near: Vec<[Vec<usize>; 2]>,
}

impl<'c> Way<'c>
{
    fn new(costs: &'c Costs, stops: Vec<usize>) -> Self
    {
        let near = |place: usize| {
            return [costs.nearest(place, |from| return costs.between(from, place)), costs.nearest(place, |to| return costs.between(place, to))];
        };
        let mut way = Self {
            costs,
            stops: std::iter::once(0).chain(stops).collect(),
            standing: vec![0; costs.places],
            ahead: Vec::new(),
            back: Vec::new(),
            near: (0..costs.places).map(near).collect(),
        };
        way.ahead.resize(way.stops.len(), 0.0);
        way.back.resize(way.stops.len(), 0.0);
        way.count_from(0);
        return way;
    }

    fn at(&self, place: usize) -> Option<usize>
    {
        return self.stops.get(place).copied();
    }

    /// What it costs from one stop to the next; nothing where the way has ended.
    fn step(&self, from: Option<usize>, to: Option<usize>) -> f64
    {
        return from.zip(to).map_or(0.0, |(from, to)| return self.costs.between(from, to));
    }

    fn cost(&self) -> f64
    {
        return self.ahead.last().copied().unwrap_or(0.0);
    }

    /// Bring the sums and the standings up to date from this place on.
    fn count_from(&mut self, place: usize)
    {
        let before = place.checked_sub(1);
        let sum = |sums: &[f64]| return before.and_then(|before| return sums.get(before)).copied().unwrap_or(0.0);
        let (mut ahead, mut back) = (sum(&self.ahead), sum(&self.back));
        let mut last = before.and_then(|before| return self.at(before));
        let sums = self.ahead.iter_mut().zip(self.back.iter_mut());
        for ((index, stop), (to_here, from_here)) in self.stops.iter().copied().enumerate().zip(sums).skip(place)
        {
            if let Some(last) = last
            {
                ahead += self.costs.between(last, stop);
                back += self.costs.between(stop, last);
            }
            (*to_here, *from_here) = (ahead, back);
            if let Some(standing) = self.standing.get_mut(stop)
            {
                *standing = index;
            }
            last = Some(stop);
        }
    }

    /// How much cheaper the way gets by the change.
    fn gain(&self, change: Move) -> f64
    {
        let Move { first, last, behind, is_turned } = change;
        let (before, after) = (first.checked_sub(1), last.saturating_add(1));
        let (from, to) = (self.at(first), self.at(last));
        let (Some(before), true, true) = (before, from.is_some(), to.is_some()) else
        {
            return f64::NEG_INFINITY;
        };
        let turning = if is_turned { inside(&self.back, first, last) - inside(&self.ahead, first, last) } else { 0.0 };
        let (head, tail) = if is_turned { (to, from) } else { (from, to) };
        let (one, other) = (self.at(before), self.at(after));
        let as_it_is = self.step(one, from) + self.step(to, other);
        if behind == before
        {
            return as_it_is - self.step(one, head) - self.step(tail, other) - turning;
        }
        let (gap, next) = (self.at(behind), self.at(behind.saturating_add(1)));
        let as_it_is = as_it_is + self.step(gap, next);
        return as_it_is - self.step(one, other) - self.step(gap, head) - self.step(tail, next) - turning;
    }

    /// Make the change, and wake the stops whose neighbours are others now.
    fn make(&mut self, change: Move, awake: &mut Vec<usize>)
    {
        let Move { first, last, behind, is_turned } = change;
        let ends = [first.saturating_sub(1), first, last, last.saturating_add(1), behind, behind.saturating_add(1)];
        awake.extend(ends.into_iter().filter_map(|end| return self.at(end)));
        if is_turned && let Some(part) = self.stops.get_mut(first..=last)
        {
            part.reverse();
        }
        let length = last.saturating_sub(first).saturating_add(1);
        if behind > last && let Some(part) = self.stops.get_mut(first..=behind)
        {
            part.rotate_left(length);
        }
        else if behind.saturating_add(1) < first && let Some(part) = self.stops.get_mut(behind.saturating_add(1)..=last)
        {
            part.rotate_right(length);
        }
        self.count_from(first.min(behind));
    }

    /// Improve the way around the stops that are awake, until none is.
    fn improve(&mut self, awake: &mut Vec<usize>)
    {
        while let Some(stop) = awake.pop()
        {
            if let Some(change) = self.best_change_at(stop)
            {
                self.make(change, awake);
                awake.push(stop);
            }
        }
    }

    /// The change that makes the way cheapest among those that bring the stop
    /// beside one that is near it.
    fn best_change_at(&self, stop: usize) -> Option<Move>
    {
        let mut best: Option<(f64, Move)> = None;
        let mut weigh = |first: Option<usize>, last: usize, behind: Option<usize>, is_turned: bool| {
            let (Some(first), Some(behind)) = (first, behind) else
            {
                return;
            };
            let is_inside = (first..=last).contains(&behind);
            if first == 0 || first > last || last >= self.stops.len() || is_inside
            {
                return;
            }
            let change = Move { first, last, behind, is_turned };
            let gain = self.gain(change);
            if gain > best.map_or(SMALLEST_GAIN, |(best, _)| return best)
            {
                best = Some((gain, change));
            }
        };
        let place = self.standing.get(stop).copied()?;
        let [coming_from, going_to] = self.near.get(stop)?;
        let (from_here, to_here) = (self.lengths(place, true), self.lengths(place, false));
        let the_end = self.stops.last().filter(|last| return **last != stop);
        // Only a way that is shorter than one of those the stop has now can make up for it.
        let here = Some(stop);
        let before = place.checked_sub(1).and_then(|before| return self.at(before));
        let longest = self.step(before, here).max(self.step(here, self.at(place.saturating_add(1))));
        let to_it = going_to.iter().take_while(|other| return self.costs.between(stop, **other) < longest);
        let from_it = coming_from.iter().take_while(|other| return self.costs.between(**other, stop) < longest);
        for other in to_it.chain(the_end)
        {
            let there = self.standing.get(*other).copied()?;
            // The part between them turned around, so that the other one follows.
            weigh(place.checked_add(1), there, Some(place), true);
            for length in self.lengths(there, true)
            {
                weigh(Some(there), there.saturating_add(length), Some(place), false);
            }
            for length in self.lengths(there, false)
            {
                weigh(there.checked_sub(length), there, Some(place), true);
            }
            for length in to_here.clone()
            {
                weigh(place.checked_sub(length), place, there.checked_sub(1), false);
            }
            for length in from_here.clone()
            {
                weigh(Some(place), place.saturating_add(length), there.checked_sub(1), true);
            }
        }
        for other in from_it.chain(the_end)
        {
            let there = self.standing.get(*other).copied()?;
            weigh(there.checked_add(1), place, Some(there), true);
            for length in from_here.clone()
            {
                weigh(Some(place), place.saturating_add(length), Some(there), false);
            }
            for length in to_here.clone()
            {
                weigh(place.checked_sub(length), place, Some(there), true);
            }
        }
        return best.map(|(_, change)| return change);
    }

    /// How many more stops go along with the one at this place, ahead or back
    /// from it: a few, or all of its kind that are left there.
    fn lengths(&self, place: usize, is_ahead: bool) -> impl Iterator<Item = usize> + Clone + use<>
    {
        let run = self.at(place).filter(|_| return self.costs.change > 0.0).map(|stop| {
            let is_like_it = |other: &&usize| return self.costs.is_one_kind(stop, **other);
            return if is_ahead
            {
                self.stops.iter().skip(place.saturating_add(1)).take_while(is_like_it).count()
            }
            else
            {
                self.stops.iter().take(place).skip(1).rev().take_while(is_like_it).count()
            };
        });
        return (0..LONGEST_MOVE).chain(run.filter(|run| return *run >= LONGEST_MOVE));
    }

    /// Let two parts that follow each other change places at random, improve the
    /// way there, and keep what is cheaper. The same stops always give the same way.
    fn mix_up(&mut self)
    {
        let stops = self.stops.len().saturating_sub(1);
        if stops < LEAST_TO_MIX
        {
            return;
        }
        let mut random = Random(0x2545_F491_4F6C_DD1D);
        let mut awake = Vec::new();
        let (mut kept, mut cost) = (self.stops.clone(), self.cost());
        for _ in 0..stops.saturating_mul(TRIES_FOR_EACH)
        {
            let Some(change) = self.parts_to_change(&mut random) else
            {
                continue;
            };
            self.make(change, &mut awake);
            self.improve(&mut awake);
            if self.cost() <= cost
            {
                cost = self.cost();
                kept.clone_from(&self.stops);
                continue;
            }
            self.stops.clone_from(&kept);
            self.count_from(0);
        }
    }

    /// Two parts that follow each other, the first of them to go behind the
    /// second. Neither turning parts nor moving a few stops undoes that.
    fn parts_to_change(&self, random: &mut Random) -> Option<Move>
    {
        let borders = (self.costs.change > 0.0).then(|| return self.places_to_cut(random));
        let places = borders.as_ref().map_or(self.stops.len(), Vec::len);
        let mut cuts = [0; 3].map(|_: usize| {
            let cut = random.below(places);
            return borders.as_ref().map_or(Some(cut), |borders| return borders.get(cut).copied()).unwrap_or(0);
        });
        cuts.sort_unstable();
        let [first, second, third] = cuts;
        return (first < second && second < third).then(|| {
            return Move { first: first.saturating_add(1), last: second, behind: third, is_turned: false };
        });
    }

    /// The places behind which the way may be cut when kinds stay together: either only
    /// those between two kinds or only those inside one.
    fn places_to_cut(&self, random: &mut Random) -> Vec<usize>
    {
        let is_border = |place: &usize| {
            let next = self.at(place.saturating_add(1));
            return *place == 0 || self.at(*place).zip(next).is_none_or(|(one, other)| return !self.costs.is_one_kind(one, other));
        };
        let borders: Vec<usize> = (0..self.stops.len()).filter(is_border).collect();
        // As often between kinds as inside one of them, each as likely as it is long.
        let inside = random.below(self.stops.len());
        let next = borders.partition_point(|border| return *border <= inside);
        return match (next.checked_sub(1).and_then(|last| return borders.get(last)), borders.get(next))
        {
            (Some(from), Some(to)) if random.below(2) == 0 => (*from..=*to).collect(),
            _ => borders,
        };
    }
}

/// What the way costs from one of its places to another, by its sums.
fn inside(sums: &[f64], first: usize, last: usize) -> f64
{
    return sums.get(last).copied().unwrap_or(0.0) - sums.get(first).copied().unwrap_or(0.0);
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

    /// What a way through all stops costs.
    fn cost_of(costs: &Costs, way: &[usize]) -> f64
    {
        return Way::new(costs, way.to_vec()).cost();
    }

    /// The nearest next, improved once and not mixed up.
    fn improved_once(costs: &Costs) -> Vec<usize>
    {
        let mut way = Way::new(costs, nearest_next(costs));
        way.improve(&mut (0..costs.places).collect());
        return way.stops.split_off(1);
    }

    /// Costs without any order to them, where the way back is another one.
    fn made_up(places: usize, number: &mut impl FnMut() -> f64) -> Costs
    {
        return Costs::new((0..places).map(|_| return (0..places).map(|_| return number()).collect()).collect(), vec![0; places]);
    }

    #[test]
    fn a_change_brings_exactly_what_was_told_before()
    {
        let mut number = numbers();
        let costs = made_up(12, &mut number);
        let mut random = Random(11);
        let mut way = Way::new(&costs, (1..12).collect());
        let mut made = 0;
        for _ in 0..2000
        {
            let (first, last, behind) = (1 + random.below(11), 1 + random.below(11), random.below(12));
            if first > last || (first..=last).contains(&behind)
            {
                continue;
            }
            let change = Move { first, last, behind, is_turned: random.below(2) == 0 };
            let (before, gain) = (way.cost(), way.gain(change));
            way.make(change, &mut Vec::new());
            let counted = cost_of(&costs, way.stops.get(1..).unwrap_or_default());
            assert!((before - gain - counted).abs() < 1e-6, "{before} less {gain} is not {counted}");
            assert!((way.cost() - counted).abs() < 1e-6, "the sums are kept");
            assert!(way.stops.iter().enumerate().all(|(place, stop)| return way.standing.get(*stop) == Some(&place)));
            made += 1;
        }
        assert!(made > 500, "{made} changes");
    }

    #[test]
    fn improving_makes_a_way_cheaper_and_keeps_every_place()
    {
        let mut number = numbers();
        for _ in 0..12
        {
            let stops: Vec<[f64; 2]> = (0..40).map(|_| return [number(), number()]).collect();
            for costs in [straight(&stops), made_up(41, &mut number)]
            {
                let mut way = improved_once(&costs);
                assert!(cost_of(&costs, &way) < cost_of(&costs, &nearest_next(&costs)));
                way.sort_unstable();
                assert_eq!(way, (1..=40).collect::<Vec<_>>(), "every place once");
            }
        }
    }

    #[test]
    fn no_other_order_of_a_few_places_is_cheaper()
    {
        /// The cheapest way on from the last place of `way`, by trying all.
        fn best(costs: &Costs, way: &mut Vec<usize>) -> f64
        {
            if way.len() == costs.places - 1
            {
                return cost_of(costs, way);
            }
            let mut cheapest = f64::MAX;
            for next in 1..costs.places
            {
                if !way.contains(&next)
                {
                    way.push(next);
                    cheapest = cheapest.min(best(costs, way));
                    way.pop();
                }
            }
            return cheapest;
        }
        let mut number = numbers();
        for _ in 0..6
        {
            let stops: Vec<[f64; 2]> = (0..6).map(|_| return [number(), number()]).collect();
            for costs in [straight(&stops), made_up(7, &mut number)]
            {
                let (found, cheapest) = (cost_of(&costs, &cheapest_order(&costs)), best(&costs, &mut Vec::new()));
                assert!(found <= cheapest + 1e-6, "{found}, and {cheapest} is possible");
            }
        }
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
        let costs = Costs::new((0..5).map(|from| return (0..5).map(|to| return ring(from, to)).collect()).collect(), vec![0; 5]);
        assert_eq!(cheapest_order(&costs), [1, 2, 3, 4]);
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
            let first = improved_once(&costs);
            let way = cheapest_order(&costs);
            assert!(cost_of(&costs, &way) <= cost_of(&costs, &first) + 1e-6);
            assert_eq!(way, cheapest_order(&costs));
            cheaper += u32::from(cost_of(&costs, &way) < cost_of(&costs, &first) - 1.0);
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
        assert!(cost_of(&costs(), &by_kind) > cost_of(&costs(), &mixed), "and that is a longer way");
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
    fn a_place_that_no_way_leads_to_comes_last_and_leaves_the_others_in_order()
    {
        let cost = |from: i32, to: i32| return if from == 3 || to == 3 { f64::MAX } else { f64::from((from - to).abs()) };
        let table = (0..8).map(|from| return (0..8).map(|to| return cost(from, to)).collect()).collect();
        assert_eq!(cheapest_order(&Costs::new(table, vec![0; 8])), [1, 2, 4, 5, 6, 7, 3]);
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
