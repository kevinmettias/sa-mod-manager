//! Finding out which checksum a file carries. Every usual way is tried with every usual place, and what fits
//! by chance is told apart by its length or by a second file of the same kind.

use super::machines::Machine;
use super::{Anchor, ChecksumRule, OwnBytes, Way};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A checksum stands no further from the beginning or the end of a file.
const EDGE: usize = 256;
/// The part it is computed of begins at one of these places, or at a multiple of four up to 64.
const OTHER_STARTS: [usize; 14] = [1, 2, 5, 6, 10, 14, 18, 22, 128, 256, 512, 1024, 2048, 4096];
/// Where it stands inside of these bytes itself, it does so in the first of them.
const FIRST_BYTES: usize = 64;
/// A game that computes it over a buffer larger than the file has no more than so many zeros behind it.
const MOST_ZEROS: usize = 4096;
/// Fewer bytes than this need no checksum, and fit one by chance.
const FEWEST: usize = 16;
/// In a file above this only the most usual places are tried.
const LARGE: usize = 8 << 20;

/// The rules for a checksum that `bytes` and each of the `others` fit. `goes_on` is told how much of the work is done,
/// from 0 to 1, and ends it with `false`.
#[must_use]
pub fn find_rules(bytes: &[u8], others: &[&[u8]], goes_on: &(dyn Fn(f32) -> bool + Sync)) -> Vec<ChecksumRule>
{
    let machines = Machine::all();
    let (next, found) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let workers = std::thread::available_parallelism().map_or(1, usize::from).clamp(1, 8);
    std::thread::scope(|scope| {
        for _ in 0..workers
        {
            scope.spawn(|| {
                loop
                {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    #[expect(clippy::cast_precision_loss, reason = "a bar shows a hundredth at the finest")]
                    let part = index.saturating_sub(workers) as f32 / machines.len().max(1) as f32;
                    let Some(machine) = machines.get(index).filter(|_| return goes_on(part)) else
                    {
                        return;
                    };
                    let mut rules = Search { bytes, machine, others: others.len(), found: Vec::new() }.run();
                    rules.retain(|rule| return others.iter().all(|other| return rule.fits(other)));
                    found.lock().unwrap_or_else(std::sync::PoisonError::into_inner).extend(rules);
                }
            });
        }
    });
    let mut found: Vec<ChecksumRule> = found.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
    // The longer it is, the less it fits by chance; and the more it is computed of, the more likely it is meant.
    found.sort_by_key(|rule| return (std::cmp::Reverse(rule.way.size()), rule.own_bytes != OwnBytes::Outside, matches!(rule.to, Anchor::FromStart(_)), rule.from, Way::ALL.iter().position(|way| return *way == rule.way)));
    let mut told: Vec<ChecksumRule> = Vec::new();
    for rule in found
    {
        // Zeros at the beginning change nothing for many ways, so the rule with most bytes stands for all.
        let is_same = |known: &ChecksumRule| return known.stored == rule.stored && known.is_big == rule.is_big && known.to == rule.to;
        // The lower half of a sum is the sum of the same bytes with fewer digits.
        let is_part = |known: &ChecksumRule| return matches!((known.way, rule.way), (Way::Sum32, Way::Sum16 | Way::Sum8) | (Way::Sum16, Way::Sum8));
        let is_told = told.iter().any(|known| return is_same(known) && (known.way == rule.way || is_part(known)));
        if !is_told
        {
            told.push(rule);
        }
    }
    return told;
}

/// How many more files it takes to believe a checksum of so many bytes. A short one fits wrong rules by chance.
fn others_needed(size: usize) -> usize
{
    return match size
    {
        0 | 1 => 2,
        2 | 3 => 1,
        _ => 0,
    };
}

struct Search<'bytes>
{
    bytes: &'bytes [u8],
    machine: &'bytes Machine,
    /// How many more files there are to compare with.
    others: usize,
    found: Vec<ChecksumRule>,
}

fn wide(number: usize) -> u64
{
    return u64::try_from(number).unwrap_or(u64::MAX);
}

impl Search<'_>
{
    fn run(mut self) -> Vec<ChecksumRule>
    {
        let ways = self.machine.ways().iter().filter(|way| return others_needed(way.size()) <= self.others);
        if ways.count() == 0
        {
            return Vec::new();
        }
        let most = if self.bytes.len() > LARGE { 16 } else { FIRST_BYTES };
        let others = OTHER_STARTS.iter().copied().filter(|_| return self.bytes.len() <= LARGE);
        for from in (0..=most).step_by(4).chain(others)
        {
            self.beside(from);
        }
        for at in (0..most).step_by(4)
        {
            self.inside(at);
        }
        for from in (4..=most).step_by(4).filter(|_| return self.bytes.len() <= LARGE)
        {
            self.with_zeros_behind(from);
        }
        return self.found;
    }

    /// The bytes from `from` on, with the checksum before them or right behind them.
    fn beside(&mut self, from: usize)
    {
        let length = self.bytes.len();
        let edge = length.saturating_sub(EDGE).max(from.saturating_add(FEWEST));
        let Some(most) = self.bytes.get(from..edge) else
        {
            return;
        };
        let mut machine = self.machine.clone();
        machine.take(most);
        for to in edge..=length
        {
            for way in machine.ways()
            {
                let Some(value) = machine.value(*way) else
                {
                    continue;
                };
                let after = if to < length { Some(to) } else { None };
                let before = (0..from.min(EDGE)).filter(|at| return to == length && at.saturating_add(way.size()) <= from);
                for at in after.into_iter().chain(before)
                {
                    self.compare(*way, &value, at, from, to, OwnBytes::Outside);
                }
            }
            machine.take(self.bytes.get(to..to.saturating_add(1)).unwrap_or_default());
        }
    }

    /// The bytes from `from` on and zeros behind the file, with the checksum right before them.
    fn with_zeros_behind(&mut self, from: usize)
    {
        let Some(bytes) = self.bytes.get(from..).filter(|bytes| return bytes.len() >= FEWEST) else
        {
            return;
        };
        let mut machine = self.machine.clone();
        machine.take(bytes);
        let ways: Vec<Way> = machine.ways().iter().copied().filter(|way| return way.is_number() && (4..=from).contains(&way.size())).collect();
        let without: Vec<Option<Vec<u8>>> = ways.iter().map(|way| return machine.value(*way)).collect();
        for zeros in 1..=if ways.is_empty() { 0 } else { MOST_ZEROS }
        {
            machine.take(&[0]);
            for (way, without) in ways.iter().zip(&without)
            {
                // A sum stays as it is, whatever number of zeros is added.
                let Some(value) = machine.value(*way).filter(|value| return Some(value) != without.as_ref()) else
                {
                    continue;
                };
                self.compare(*way, &value, from.saturating_sub(way.size()), from, self.bytes.len().saturating_add(zeros), OwnBytes::Outside);
            }
        }
    }

    /// The whole file, with the checksum at `at` in it.
    fn inside(&mut self, at: usize)
    {
        let length = self.bytes.len();
        let mut machine = self.machine.clone();
        machine.take(self.bytes.get(..at).unwrap_or_default());
        let mut sizes: Vec<usize> = machine.ways().iter().map(|way| return way.size()).collect();
        sizes.dedup();
        for size in sizes
        {
            let Some(rest) = self.bytes.get(at.saturating_add(size)..).filter(|rest| return rest.len() >= FEWEST) else
            {
                continue;
            };
            for own_bytes in [OwnBytes::AsZero, OwnBytes::LeftOut]
            {
                let mut machine = machine.clone();
                if own_bytes == OwnBytes::AsZero
                {
                    machine.take(&vec![0; size]);
                }
                machine.take(rest);
                for way in machine.ways().iter().filter(|way| return way.size() == size)
                {
                    if let Some(value) = machine.value(*way)
                    {
                        self.compare(*way, &value, at, 0, length, own_bytes);
                    }
                }
            }
        }
    }

    /// Keep the rule when the value stands at `at`.
    fn compare(&mut self, way: Way, value: &[u8], at: usize, from: usize, to: usize, own_bytes: OwnBytes)
    {
        let Some(stored) = self.bytes.get(at..at.saturating_add(value.len())) else
        {
            return;
        };
        // Nothing but zeros, or the same byte over and over, is what stands in empty places.
        let is_empty = stored.len() > 1 && stored.iter().all(|byte| return Some(byte) == stored.first());
        let is_big = stored == value;
        let is_little = way.is_number() && stored.iter().rev().eq(value);
        if is_empty || !(is_big || is_little) || others_needed(way.size()) > self.others
        {
            return;
        }
        let length = self.bytes.len();
        let from_end = Anchor::FromEnd(wide(length.saturating_sub(at)));
        self.found.push(ChecksumRule {
            way,
            is_big: way.is_number() && !is_little,
            from: wide(from),
            // A buffer has the same length for every file, and a file may have another.
            to: if to > length { Anchor::FromStart(wide(to)) } else { Anchor::FromEnd(wide(length.saturating_sub(to))) },
            stored: if at >= from && own_bytes == OwnBytes::Outside { from_end } else { Anchor::FromStart(wide(at)) },
            own_bytes,
        });
    }
}
