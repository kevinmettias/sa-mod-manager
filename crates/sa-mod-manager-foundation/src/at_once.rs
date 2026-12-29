//! Reading several things at once: what does not need another's answer need not wait for
//! it. A package's module gets a sandbox of its own for every call, so what it reads of a
//! game can be read side by side, and so can the saves of a long history.

use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{ScopedJoinHandle, available_parallelism, scope};

/// More would only wait for the disk, and for memory.
const MOST_AT_ONCE: usize = 8;

/// What `read` makes of each item, in the order of the items.
pub fn each_of<T: Sync, R: Send>(items: &[T], read: impl Fn(&T) -> R + Sync) -> Vec<R>
{
    let workers = available_parallelism().map_or(1, usize::from).min(MOST_AT_ONCE).min(items.len());
    if workers <= 1
    {
        return items.iter().map(read).collect();
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut answers = Vec::new();
        let mut index = next.fetch_add(1, Ordering::Relaxed);
        while let Some(item) = items.get(index)
        {
            answers.push((index, read(item)));
            index = next.fetch_add(1, Ordering::Relaxed);
        }
        return answers;
    };
    let mut answers: Vec<(usize, R)> = scope(|scope| {
        let workers: Vec<_> = (0..workers).map(|_| return scope.spawn(work)).collect();
        return workers.into_iter().flat_map(answer_of).collect();
    });
    answers.sort_by_key(|(index, _)| return *index);
    return answers.into_iter().map(|(_, answer)| return answer).collect();
}

/// What a thread came to. One that panicked does so here.
pub fn answer_of<R>(thread: ScopedJoinHandle<'_, R>) -> R
{
    return thread.join().unwrap_or_else(|panic| resume_unwind(panic));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_answers_stand_in_the_order_of_the_items()
    {
        let items: Vec<u64> = (0..40).collect();
        // The first ones take the longest.
        let slow = |item: &u64| {
            std::thread::sleep(std::time::Duration::from_micros(40_u64.saturating_sub(*item).saturating_mul(50)));
            return item.saturating_mul(2);
        };
        assert_eq!(each_of(&items, slow), items.iter().map(|item| return item.saturating_mul(2)).collect::<Vec<_>>());
        assert!(each_of(&[] as &[u64], slow).is_empty());
    }
}
