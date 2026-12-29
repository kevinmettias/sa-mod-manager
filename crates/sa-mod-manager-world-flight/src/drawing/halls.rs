//! Room for the shapes on the graphics card. Those that lie in the same buffer can be drawn
//! with one call, so there are a few large ones, and each block of shapes has a place in one.

use std::collections::BTreeMap;

/// So many bytes has a hall, unless a block needs more by itself.
const HALL_BYTES: u64 = 96 * 1024 * 1024;

/// A place in a hall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Room
{
    pub(super) hall: u32,
    pub(super) start: u64,
    pub(super) bytes: u64,
}

struct Hall
{
    bytes: u64,
    /// What is free, by where it begins.
    free: BTreeMap<u64, u64>,
}

/// Who has which place. What lies there is the business of others.
#[derive(Default)]
pub(super) struct Halls
{
    halls: BTreeMap<u32, Hall>,
    next: u32,
}

impl Hall
{
    /// The smallest free place that is large enough.
    fn take(&mut self, bytes: u64) -> Option<u64>
    {
        let fitting = self.free.iter().filter(|(_, own)| return **own >= bytes);
        let (start, own) = fitting.min_by_key(|(_, own)| return **own).map(|(start, own)| return (*start, *own))?;
        self.free.remove(&start);
        let left = own.saturating_sub(bytes);
        if left > 0
        {
            self.free.insert(start.saturating_add(bytes), left);
        }
        return Some(start);
    }

    /// Give a place back, together with what is free on both sides of it.
    fn give(&mut self, start: u64, bytes: u64)
    {
        let (mut start, mut bytes) = (start, bytes);
        if let Some((before, own)) = self.free.range(..start).next_back().map(|(before, own)| return (*before, *own)).filter(|(before, own)| return before.saturating_add(*own) == start)
        {
            self.free.remove(&before);
            (start, bytes) = (before, bytes.saturating_add(own));
        }
        if let Some(own) = self.free.remove(&start.saturating_add(bytes))
        {
            bytes = bytes.saturating_add(own);
        }
        self.free.insert(start, bytes);
    }
}

impl Halls
{
    /// A place for so many bytes in a hall that is there.
    pub(super) fn take(&mut self, bytes: u64) -> Option<Room>
    {
        return self.halls.iter_mut().find_map(|(hall, own)| return own.take(bytes).map(|start| return Room { hall: *hall, start, bytes }));
    }

    /// How large a new hall has to be for a block that found no place.
    pub(super) fn wanted(bytes: u64) -> u64
    {
        return bytes.max(HALL_BYTES);
    }

    /// Open one of this size. Returns its number.
    pub(super) fn open(&mut self, bytes: u64) -> u32
    {
        let number = self.next;
        self.next = self.next.saturating_add(1);
        self.halls.insert(number, Hall { bytes, free: BTreeMap::from([(0, bytes)]) });
        return number;
    }

    /// Give a place back. Returns whether its hall is empty now and was closed.
    pub(super) fn give(&mut self, room: Room) -> bool
    {
        let Some(hall) = self.halls.get_mut(&room.hall) else
        {
            return false;
        };
        hall.give(room.start, room.bytes);
        let is_empty = hall.free.get(&0) == Some(&hall.bytes);
        if is_empty
        {
            self.halls.remove(&room.hall);
        }
        return is_empty;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_place_that_was_given_back_is_taken_again()
    {
        let mut halls = Halls::default();
        assert_eq!(halls.take(64), None, "there is no hall yet");
        let hall = halls.open(256);
        let rooms: Vec<Room> = [64, 32, 96, 64].map(|bytes| return halls.take(bytes).expect("there is room")).into();
        assert_eq!(rooms.iter().map(|room| return room.start).collect::<Vec<u64>>(), [0, 64, 96, 192]);
        assert_eq!(halls.take(1), None, "it is full");
        let [first, second, third, last] = rooms.as_slice() else { panic!("four rooms") };
        assert!(!halls.give(*first) && !halls.give(*third));
        assert_eq!(halls.take(60).map(|room| return room.start), Some(0), "where the least is left over");
        assert!(!halls.give(*second));
        assert_eq!(halls.take(128), Some(Room { hall, start: 60, bytes: 128 }), "all that is free side by side is one place");
        assert!(!halls.give(*last));
    }

    #[test]
    fn an_empty_hall_is_closed()
    {
        let mut halls = Halls::default();
        let first = halls.open(100);
        let room = halls.take(100).expect("there is room");
        let second = halls.open(Halls::wanted(HALL_BYTES + 1));
        assert_eq!(second, first + 1);
        assert!(halls.give(room));
        assert!(!halls.give(room), "it is gone");
        assert_eq!(halls.take(HALL_BYTES + 1).map(|room| return room.hall), Some(second));
    }
}
