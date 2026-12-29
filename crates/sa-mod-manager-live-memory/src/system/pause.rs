//! Letting a program stand still and go on again. Every thread of it is stopped, so what it has in its
//! memory stays as it is until somebody lets it go on.

use super::RunningProgram;
use super::threads::Thread;
use super::watch::threads_of;
use crate::space::Space;

/// A thread that was just being made is stopped in the next round.
const ROUNDS: usize = 3;

fn threads(program: &RunningProgram) -> Vec<(u32, Thread)>
{
    let own = threads_of(program.process_id()).into_iter();
    return own.filter_map(|id| return Some((id, Thread::open(id, program.width())?))).collect();
}

/// Whether every thread of the program stands still.
#[must_use]
pub fn is_paused(program: &RunningProgram) -> bool
{
    let threads = threads(program);
    return !threads.is_empty() && threads.iter().all(|(_, thread)| return thread.is_stopped());
}

/// Stop the program where it is.
///
/// # Errors
/// When it stands still already, or none of its threads can be stopped.
pub fn pause(program: &RunningProgram) -> Result<(), String>
{
    if is_paused(program)
    {
        return Err("the game stands still already".to_string());
    }
    let mut stopped: Vec<u32> = Vec::new();
    for _ in 0..ROUNDS
    {
        let new: Vec<(u32, Thread)> = threads(program).into_iter().filter(|(id, _)| return !stopped.contains(id)).collect();
        if new.is_empty()
        {
            break;
        }
        stopped.extend(new.iter().filter(|(_, thread)| return thread.stop()).map(|(id, _)| return *id));
    }
    return if stopped.is_empty() { Err("Windows does not let the manager stop the game".to_string()) } else { Ok(()) };
}

/// Let a program go on that was stopped. Says whether it stood still.
pub fn resume(program: &RunningProgram) -> bool
{
    let was_paused = is_paused(program);
    if was_paused
    {
        for (_, thread) in threads(program)
        {
            thread.go_on();
        }
    }
    return was_paused;
}

/// A program that stands still as long as this is there.
pub struct StandStill<'program>
{
    program: &'program RunningProgram,
    /// Somebody else had stopped it before, who lets it go on as well.
    was_paused: bool,
}

impl<'program> StandStill<'program>
{
    /// # Errors
    /// When the program cannot be stopped.
    pub fn of(program: &'program RunningProgram) -> Result<Self, String>
    {
        let was_paused = is_paused(program);
        if !was_paused
        {
            pause(program)?;
        }
        return Ok(Self { program, was_paused });
    }
}

impl Drop for StandStill<'_>
{
    fn drop(&mut self)
    {
        if !self.was_paused
        {
            resume(self.program);
        }
    }
}
