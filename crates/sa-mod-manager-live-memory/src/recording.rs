//! What a change wrote into the program, so that it can be taken back.

use crate::space::{Module, Region, Space};
use sa_mod_manager_machine_code::Width;
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, PoisonError};

/// One stretch that was written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written
{
    pub at: u64,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

/// Everything that one change wrote, and what the change was.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step
{
    pub what: String,
    pub written: Vec<Written>,
}

/// How many places have their old bytes again, and how many were left alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TakenBack
{
    pub restored: usize,
    /// The program has changed them itself since. What stands there now may be something else altogether.
    pub left: usize,
}

impl Step
{
    /// Put the old bytes back where still stands what was written, and with `is_forced` everywhere.
    ///
    /// # Errors
    /// When the program does not let itself be written to.
    pub fn take_back(&self, space: &dyn Space, is_forced: bool) -> Result<TakenBack, String>
    {
        let mut taken = TakenBack::default();
        // The last one first: a place can have been written twice.
        for Written { at, before, after } in self.written.iter().rev()
        {
            let now = space.bytes(*at, before.len());
            if now.as_ref() == Some(before)
            {
                taken.restored = taken.restored.saturating_add(1);
            }
            else if now.as_ref() == Some(after) || is_forced && now.is_some()
            {
                space.write(*at, before)?;
                taken.restored = taken.restored.saturating_add(1);
            }
            else
            {
                taken.left = taken.left.saturating_add(1);
            }
        }
        return Ok(taken);
    }
}

/// A program that is written to, with a note of every place and what was there before.
pub struct Recording<'space>
{
    space: &'space dyn Space,
    written: Mutex<Vec<Written>>,
}

impl<'space> Recording<'space>
{
    #[must_use]
    pub fn of(space: &'space dyn Space) -> Self
    {
        return Self { space, written: Mutex::default() };
    }

    /// What was written since. Where nothing became different, nothing is to be taken back.
    #[must_use]
    pub fn step(self, what: &str) -> Step
    {
        let mut written = self.written.into_inner().unwrap_or_else(PoisonError::into_inner);
        written.retain(|one| return one.before != one.after);
        return Step { what: what.to_string(), written };
    }
}

impl Space for Recording<'_>
{
    fn width(&self) -> Width
    {
        return self.space.width();
    }

    fn modules(&self) -> &[Module]
    {
        return self.space.modules();
    }

    fn regions(&self) -> Vec<Region>
    {
        return self.space.regions();
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        return self.space.read(at, into);
    }

    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), String>
    {
        let before = self.space.bytes(at, bytes.len()).ok_or_else(|| return format!("nothing can be read at {at:#x}"))?;
        self.space.write(at, bytes)?;
        self.written.lock().unwrap_or_else(PoisonError::into_inner).push(Written { at, before, after: bytes.to_vec() });
        return Ok(());
    }

    fn reserve(&self, near: Option<u64>, size: usize) -> Result<u64, String>
    {
        return self.space.reserve(near, size);
    }

    fn release(&self, at: u64) -> Result<(), String>
    {
        return self.space.release(at);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::made_up::MadeUp;

    const HEAP: u64 = 0x100_0000;

    fn at(game: &MadeUp, offset: u64) -> u8
    {
        return game.bytes(HEAP.saturating_add(offset), 1).and_then(|bytes| return bytes.first().copied()).expect("memory is there");
    }

    fn changed(game: &MadeUp) -> Step
    {
        game.put(HEAP, &[1, 2, 3, 4]);
        let recording = Recording::of(game);
        recording.write(HEAP, &[9]).expect("written");
        recording.write(HEAP + 1, &[8]).expect("written");
        recording.write(HEAP + 1, &[7]).expect("written");
        recording.write(HEAP + 2, &[3]).expect("written");
        return recording.step("a change");
    }

    #[test]
    fn a_change_is_taken_back_as_a_whole()
    {
        let game = MadeUp::game(Width::Bits32);
        let step = changed(&game);
        assert_eq!((at(&game, 0), at(&game, 1), step.written.len()), (9, 7, 3), "where nothing became different, nothing is noted");
        assert_eq!(step.take_back(&game, false), Ok(TakenBack { restored: 3, left: 0 }));
        assert_eq!(game.bytes(HEAP, 4), Some(vec![1, 2, 3, 4]), "also what was written twice");
        assert_eq!(step.take_back(&game, false).map(|taken| return taken.left), Ok(1), "8 was only there in between");
    }

    #[test]
    fn what_the_game_changed_since_is_left_alone_unless_it_is_asked_for()
    {
        let game = MadeUp::game(Width::Bits32);
        let step = changed(&game);
        game.put(HEAP, &[50]);
        assert_eq!(step.take_back(&game, false), Ok(TakenBack { restored: 2, left: 1 }));
        assert_eq!((at(&game, 0), at(&game, 1)), (50, 2));
        assert_eq!(step.take_back(&game, true).map(|taken| return taken.left), Ok(0));
        assert_eq!((at(&game, 0), at(&game, 1)), (1, 2));
    }

    #[test]
    fn nothing_is_written_where_nothing_is()
    {
        let game = MadeUp::game(Width::Bits32);
        let recording = Recording::of(&game);
        assert!(recording.write(0x10, &[1]).is_err());
        assert_eq!(recording.step("nothing").written, []);
        let gone = Step { what: "gone".to_string(), written: vec![Written { at: 0x10, before: vec![1], after: vec![2] }] };
        assert_eq!(gone.take_back(&game, true), Ok(TakenBack { restored: 0, left: 1 }));
    }
}
