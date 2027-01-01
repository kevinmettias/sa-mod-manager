//! Who reads what out of the game's files right now. Many squares are painted at once, and
//! neighbours need the same things: each is read by one of them while the others wait for
//! it. A module takes a good deal of memory, so only so many read at the same time.

use std::collections::BTreeSet;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// So many modules read at once: one for each thread that paints. Reading takes far longer
/// than painting, so with fewer of them the others stand and wait.
const MOST: usize = super::MOST_THREADS;

#[derive(Default)]
pub(super) struct Readers
{
    busy: Mutex<Busy>,
    is_through: Condvar,
}

#[derive(Default)]
struct Busy
{
    count: usize,
    /// The sets of things that are read, by their names.
    sets: BTreeSet<String>,
}

/// What one reader has taken on. It is free again once this is dropped.
pub(super) struct Turn<'a>
{
    readers: &'a Readers,
    sets: BTreeSet<String>,
}

impl Readers
{
    fn busy(&self) -> MutexGuard<'_, Busy>
    {
        return self.busy.lock().unwrap_or_else(PoisonError::into_inner);
    }

    /// Split a large read only when there is room. Never wait while holding
    /// another turn, since all the other readers might be doing the same.
    pub(super) fn spare(&self) -> Option<Turn<'_>>
    {
        let mut busy = self.busy();
        if busy.count >= MOST
        {
            return None;
        }
        busy.count = busy.count.saturating_add(1);
        return Some(Turn { readers: self, sets: BTreeSet::new() });
    }

    /// Take on all of these sets that nobody reads. When others read every one of them, or
    /// enough are reading, this waits until one is through and gives `None`: what is wanted
    /// may be there by then.
    pub(super) fn take_on(&self, wanted: &BTreeSet<&str>) -> Option<Turn<'_>>
    {
        let mut busy = self.busy();
        let free: BTreeSet<String> = wanted.iter().filter(|set| return !busy.sets.contains(**set)).map(|set| return (*set).to_string()).collect();
        if busy.count >= MOST || free.is_empty()
        {
            // Woken for another reason it only looks once more than it had to.
            drop(self.is_through.wait(busy).unwrap_or_else(PoisonError::into_inner));
            return None;
        }
        busy.count = busy.count.saturating_add(1);
        busy.sets.extend(free.iter().cloned());
        return Some(Turn { readers: self, sets: free });
    }
}

impl Turn<'_>
{
    pub(super) fn has(&self, set: &str) -> bool
    {
        return self.sets.contains(set);
    }
}

impl Drop for Turn<'_>
{
    fn drop(&mut self)
    {
        let mut busy = self.readers.busy();
        busy.count = busy.count.saturating_sub(1);
        busy.sets.retain(|set| return !self.sets.contains(set));
        drop(busy);
        self.readers.is_through.notify_all();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn split_reads_obey_the_same_limit_without_waiting()
    {
        let readers = Readers::default();
        let first = readers.take_on(&BTreeSet::from(["a"])).expect("free");
        let rest: Vec<_> = (1..MOST).filter_map(|_| return readers.spare()).collect();
        assert_eq!(rest.len() + 1, MOST);
        assert!(readers.spare().is_none());
        drop(first);
        assert!(readers.take_on(&BTreeSet::from(["a"])).is_some());
    }

    #[test]
    fn nobody_takes_on_what_another_one_reads()
    {
        let readers = Readers::default();
        let first = readers.take_on(&BTreeSet::from(["a", "b"])).expect("nobody reads");
        let second = readers.take_on(&BTreeSet::from(["b", "c"])).expect("nobody reads c");
        assert!(first.has("a") && first.has("b") && !second.has("b") && second.has("c"));
        drop(first);
        assert!(readers.take_on(&BTreeSet::from(["a"])).is_some(), "it is free again");
    }

    #[test]
    fn everybody_gets_through_and_only_a_few_at_once()
    {
        let (readers, now, most, done) = (Readers::default(), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for number in 0..24
            {
                let (readers, now, most, done) = (&readers, &now, &most, &done);
                scope.spawn(move || {
                    let own = format!("{}", number % 6);
                    let turn = loop
                    {
                        if let Some(turn) = readers.take_on(&BTreeSet::from([own.as_str()]))
                        {
                            break turn;
                        }
                    };
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst).saturating_add(1), Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    now.fetch_sub(1, Ordering::SeqCst);
                    drop(turn);
                    done.fetch_add(1, Ordering::SeqCst);
                });
            }
        });
        assert_eq!(done.into_inner(), 24);
        assert!(most.into_inner() <= MOST);
    }
}
