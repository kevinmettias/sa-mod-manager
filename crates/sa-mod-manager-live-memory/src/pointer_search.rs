//! The way to a place that a program puts somewhere else each time it runs: from a
//! module, through pointers, to it. Several ways lead there by accident. Those that still
//! lead to the value after a restart are the ones that mean something.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::place::{Names, Place};
use crate::space::Space;
use std::collections::HashSet;

/// Read at once.
const WINDOW: u64 = 1 << 22;

#[derive(Clone, Copy, Debug)]
pub struct PointerOptions
{
    /// The largest step from where a pointer leads to the next one: the size of the structures of the program.
    pub farthest_step: u64,
    /// So many pointers one after the other.
    pub depth: usize,
    /// Stop after so many ways.
    pub limit: usize,
    /// So many of the pointers nearest to a place are followed further.
    pub breadth: usize,
}

impl Default for PointerOptions
{
    fn default() -> Self
    {
        return Self { farthest_step: 0x1000, depth: 4, limit: 1000, breadth: 64 };
    }
}

/// Every pointer of a program, by where it leads.
#[derive(Clone, Debug, Default)]
pub struct PointerMap
{
    /// Where it leads, and where it stands.
    pointers: Vec<(u64, u64)>,
}

impl PointerMap
{
    #[must_use]
    pub fn of(space: &dyn Space) -> Self
    {
        let regions = space.regions();
        let step = space.width().pointer_bytes();
        // From here on it is asked for every word of the memory whether it leads anywhere.
        let mut stretches: Vec<(u64, u64)> = Vec::new();
        for region in &regions
        {
            match stretches.last_mut().filter(|last| return last.1 == region.at)
            {
                Some(last) => last.1 = region.end(),
                None => stretches.push((region.at, region.end())),
            }
        }
        let leads_somewhere = |to: u64| {
            let after = stretches.partition_point(|(start, _)| return *start <= to);
            return after.checked_sub(1).and_then(|index| return stretches.get(index)).is_some_and(|(_, end)| return to < *end);
        };
        let mut pointers = Vec::new();
        for region in regions.iter().filter(|region| return region.is_writable && !region.is_mapped)
        {
            let mut at = region.at;
            while at < region.end()
            {
                let length = region.end().saturating_sub(at).min(WINDOW);
                let bytes = usize::try_from(length).ok().and_then(|length| return space.bytes(at, length)).unwrap_or_default();
                for (index, word) in bytes.chunks_exact(step).enumerate()
                {
                    let mut eight = [0_u8; 8];
                    for (into, byte) in eight.iter_mut().zip(word)
                    {
                        *into = *byte;
                    }
                    let to = u64::from_le_bytes(eight);
                    if to != 0 && leads_somewhere(to)
                    {
                        let offset = u64::try_from(index.saturating_mul(step)).unwrap_or(0);
                        pointers.push((to, at.saturating_add(offset)));
                    }
                }
                at = at.saturating_add(length);
            }
        }
        pointers.sort_unstable();
        return Self { pointers };
    }

    #[must_use]
    pub fn count(&self) -> usize
    {
        return self.pointers.len();
    }

    /// The pointers that lead to `target` or a little before it, the nearest first, with how far it is from there.
    fn leading_to(&self, target: u64, farthest: u64) -> impl Iterator<Item = (u64, u64)>
    {
        let end = self.pointers.partition_point(|(to, _)| return *to <= target);
        let least = target.saturating_sub(farthest);
        let before = self.pointers.get(..end).unwrap_or_default().iter().rev();
        return before.take_while(move |(to, _)| return *to >= least).map(move |(to, at)| return (*at, target.saturating_sub(*to)));
    }

    /// The ways from a module to `target`, the shortest first.
    #[must_use]
    pub fn ways_to(&self, space: &dyn Space, target: u64, options: PointerOptions) -> Vec<Place>
    {
        let mut ways = Vec::new();
        // The steps are found from the last to the first. A place that was reached on a shorter way is not looked at again.
        let mut seen = HashSet::from([target]);
        let mut level: Vec<(u64, Vec<i64>)> = vec![(target, Vec::new())];
        for _ in 0..options.depth
        {
            let mut next = Vec::new();
            for (reached, steps) in &level
            {
                for (at, step) in self.leading_to(*reached, options.farthest_step).take(options.breadth)
                {
                    let mut own = vec![step.cast_signed()];
                    own.extend(steps);
                    let is_in_module = space.modules().iter().any(|module| return module.holds(at));
                    if is_in_module
                    {
                        ways.push(Place { steps: own, ..Place::of(space, at) });
                        if ways.len() >= options.limit
                        {
                            return ways;
                        }
                    }
                    else if seen.insert(at)
                    {
                        next.push((at, own));
                    }
                }
            }
            level = next;
        }
        return ways;
    }
}

/// The ways that lead to `target` now, of those that were found in an earlier run.
#[must_use]
pub fn still_leading(space: &dyn Space, ways: &[Place], target: u64) -> Vec<Place>
{
    return ways.iter().filter(|way| return way.find(space, &Names::new()) == Some(target)).cloned().collect();
}
