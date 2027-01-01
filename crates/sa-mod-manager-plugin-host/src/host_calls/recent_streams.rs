//! What was unpacked for modules lately. Every call to a module starts from nothing, and it
//! asks for a stream part by part: first for the list of what is in it, and then for a few
//! things out of that. Many calls after each other want the same ones as well: the textures of
//! all streets of a city can lie in one stream of seventy megabytes.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// All of them take at most so much, until [`RecentStreams::forget`] is called.
const MOST_BYTES: usize = 512 * 1024 * 1024;

/// The file as it was when it was opened, and where the stream begins in it.
pub(super) type Key = (PathBuf, u64, Option<SystemTime>, u64);

/// Whoever unpacks a stream holds the lock, and the others who want it wait for that.
type Slot = Arc<Mutex<Option<Arc<Vec<u8>>>>>;

struct Kept
{
    slot: Slot,
    bytes: usize,
    used: u64,
}

#[derive(Default)]
struct Streams
{
    kept: HashMap<Key, Kept>,
    bytes: usize,
    clock: u64,
}

#[derive(Default)]
pub(super) struct RecentStreams
{
    streams: Mutex<Streams>,
    most: Option<usize>,
}

fn locked<T>(what: &Mutex<T>) -> MutexGuard<'_, T>
{
    return what.lock().unwrap_or_else(PoisonError::into_inner);
}

impl RecentStreams
{
    /// The whole stream, from here or with `unpack`. One that cannot be unpacked is not kept.
    pub(super) fn stream(&self, key: &Key, unpack: impl FnOnce() -> Option<Vec<u8>>) -> Option<Arc<Vec<u8>>>
    {
        let slot = {
            let mut streams = locked(&self.streams);
            streams.clock = streams.clock.saturating_add(1);
            let used = streams.clock;
            let kept = streams.kept.entry(key.clone()).or_insert_with(|| return Kept { slot: Slot::default(), bytes: 0, used });
            kept.used = used;
            Arc::clone(&kept.slot)
        };
        let mut own = locked(&slot);
        if let Some(bytes) = own.as_ref()
        {
            return Some(Arc::clone(bytes));
        }
        let bytes = unpack().map(Arc::new);
        own.clone_from(&bytes);
        drop(own);
        self.note(key, bytes.as_ref().map(|bytes| return bytes.len()));
        return bytes;
    }

    /// Note how much one takes that was just unpacked, and let go of what was not used for the
    /// longest time when all of them take too much.
    fn note(&self, key: &Key, length: Option<usize>)
    {
        let mut streams = locked(&self.streams);
        let Some(length) = length else
        {
            streams.kept.remove(key);
            return;
        };
        if let Some(kept) = streams.kept.get_mut(key)
        {
            let before = std::mem::replace(&mut kept.bytes, length);
            streams.bytes = streams.bytes.saturating_sub(before).saturating_add(length);
        }
        let most = self.most.unwrap_or(MOST_BYTES);
        if streams.bytes <= most
        {
            return;
        }
        // Some more than has to, or the next one would have to look through all of them again.
        let enough = most.saturating_sub(most / 4);
        let mut oldest: Vec<(u64, Key)> = streams.kept.iter().filter(|(own, kept)| return kept.bytes > 0 && *own != key).map(|(key, kept)| return (kept.used, key.clone())).collect();
        oldest.sort_unstable();
        for (_, key) in oldest
        {
            if streams.bytes <= enough
            {
                break;
            }
            let gone = streams.kept.remove(&key).map_or(0, |kept| return kept.bytes);
            streams.bytes = streams.bytes.saturating_sub(gone);
        }
    }

    pub(super) fn forget(&self)
    {
        let mut streams = locked(&self.streams);
        streams.kept.clear();
        streams.bytes = 0;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn key(offset: u64) -> Key
    {
        return (PathBuf::from("x64g.rpf"), 1, None, offset);
    }

    /// Whether a stream of so many bytes has to be unpacked.
    fn is_unpacked(recent: &RecentStreams, offset: u64, length: usize) -> bool
    {
        let mut is_unpacked = false;
        let stream = recent.stream(&key(offset), || {
            is_unpacked = true;
            return Some(vec![7; length]);
        });
        assert_eq!(stream.map(|bytes| return bytes.len()), Some(length));
        return is_unpacked;
    }

    #[test]
    fn a_stream_is_unpacked_once_until_it_is_forgotten()
    {
        let recent = RecentStreams::default();
        assert_eq!([1, 1, 2].map(|offset| return is_unpacked(&recent, offset, 100)), [true, false, true]);
        recent.forget();
        assert!(is_unpacked(&recent, 1, 100));
    }

    #[test]
    fn one_that_is_damaged_is_tried_again()
    {
        let recent = RecentStreams::default();
        assert!(recent.stream(&key(1), || return None).is_none());
        assert!(is_unpacked(&recent, 1, 100));
    }

    #[test]
    fn what_was_not_used_for_the_longest_time_makes_room()
    {
        let recent = RecentStreams { most: Some(400), ..RecentStreams::default() };
        assert_eq!([1, 2, 3, 4, 1].map(|offset| return is_unpacked(&recent, offset, 100)), [true, true, true, true, false]);
        assert!(is_unpacked(&recent, 5, 100));
        assert_eq!([1, 4, 5].map(|offset| return is_unpacked(&recent, offset, 100)), [false; 3]);
        assert!(is_unpacked(&recent, 2, 100), "the oldest ones went");
    }

    #[test]
    fn several_who_want_the_same_wait_for_the_first_one()
    {
        let (recent, unpacked) = (RecentStreams::default(), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for _ in 0..8
            {
                scope.spawn(|| {
                    let stream = recent.stream(&key(1), || {
                        unpacked.fetch_add(1, Ordering::Relaxed);
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        return Some(vec![1]);
                    });
                    assert!(stream.is_some());
                });
            }
        });
        assert_eq!(unpacked.into_inner(), 1);
    }
}
