//! What a program does from one place on, instruction by instruction, with the registers before each. The
//! first thread that comes there is followed, and all the others go on as they were.

use super::RunningProgram;
use super::threads::{Next, State};
use super::watch::{Debugged, Use, control_of, go_on_after, next_event, single_step};
use crate::space::Space;
use sa_mod_manager_machine_code::Width;
use sa_mod_manager_machine_code::reading::{Flow, Instruction, LONGEST, instructions};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct TraceOptions<'a>
{
    /// Where it begins, which has to be the beginning of an instruction.
    pub place: u64,
    pub most_steps: usize,
    /// Whether functions that are called are followed as well. Those of the system never are.
    pub goes_into_calls: bool,
    /// So long it is waited until the program comes there, and so long it is followed at most.
    pub most_time: Duration,
    /// Whether code is of the game, and not of the system or of a program beside it.
    pub is_of_game: &'a dyn Fn(u64) -> bool,
}

/// One instruction that was run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step
{
    pub at: u64,
    /// `game.exe+0x1234`
    pub place: String,
    pub text: String,
    /// How many functions deeper than the first instruction it is.
    pub depth: usize,
    /// What the registers had in them before it.
    pub registers: Vec<(&'static str, u64)>,
}

impl Step
{
    /// The registers that have something else in them than one step before: what that instruction did.
    #[must_use]
    pub fn news_since(&self, before: Option<&Self>) -> String
    {
        let is_new = |(name, value): &&(&str, u64)| {
            return before.is_none_or(|before| return !before.registers.iter().any(|(own, old)| return own == name && old == value));
        };
        return self.registers.iter().filter(is_new).map(|(name, value)| return format!("{name}={value:X}")).collect::<Vec<_>>().join(" ");
    }
}

/// Why it was not followed any further.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End
{
    /// The program never came to the place.
    NeverThere,
    /// The function that it began in was done.
    Returned,
    /// As many steps as were asked for.
    Enough,
    /// The time was over, somebody stopped it, or the program ended.
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace
{
    pub steps: Vec<Step>,
    pub end: End,
}

/// The thread that is followed.
struct Followed
{
    thread_id: u32,
    depth: usize,
    /// It runs freely up to a place, and the stack is then at least this high. A function that calls itself comes
    /// by there earlier, with less.
    waits_at: Option<(u64, u64)>,
}

fn stack_of(state: &State) -> u64
{
    return state.registers.iter().find(|(name, _)| return matches!(*name, "esp" | "rsp")).map_or(0, |(_, value)| return *value);
}

fn instruction_at(program: &RunningProgram, at: u64) -> Option<Instruction>
{
    let bytes = (1..=LONGEST).rev().find_map(|length| return program.bytes(at, length))?;
    return instructions(&bytes, at, program.width(), 1).pop();
}

/// Where the thread goes next, after it was noted what it does now. Nothing when the first function is done.
fn next_of(options: &TraceOptions<'_>, followed: &mut Followed, state: &State, one: &Instruction) -> Option<Next>
{
    let behind = one.at.saturating_add(u64::try_from(one.bytes.len()).unwrap_or(0));
    match one.flow
    {
        Flow::Call if !options.goes_into_calls => {
            followed.waits_at = Some((behind, stack_of(state)));
            return Some(Next::Until(behind));
        }
        Flow::Call => followed.depth = followed.depth.saturating_add(1),
        Flow::Return => followed.depth = followed.depth.checked_sub(1)?,
        _ => {}
    }
    return Some(Next::Step);
}

/// Wait until the program comes to a place, and follow it from there on.
///
/// # Errors
/// When the program cannot be debugged.
pub fn trace(program: &RunningProgram, options: &TraceOptions<'_>, is_stopped: &AtomicBool) -> Result<Trace, String>
{
    let mut debugged = Debugged::attach(program.process_id())?;
    debugged.watch_all(program, options.place, control_of(Use::Run, 1)?)?;
    let begin = Instant::now();
    let mut followed: Option<Followed> = None;
    let mut steps: Vec<Step> = Vec::new();
    let mut end = None;
    while end.is_none() && begin.elapsed() < options.most_time && !is_stopped.load(Ordering::Relaxed)
    {
        let Some(event) = next_event() else
        {
            continue;
        };
        let is_step = single_step(&event);
        // Only as long as nobody is followed do new threads have to be watched.
        let watch = followed.is_none().then_some(options.place);
        debugged.keep_up(program, &event, watch, control_of(Use::Run, 1)?);
        if is_step && let Some(thread) = debugged.thread(event.dwThreadId)
            && let Some(state) = thread.take_state(true)
        {
            let is_begin = followed.is_none() && state.at == options.place;
            if is_begin
            {
                followed = Some(Followed { thread_id: event.dwThreadId, depth: 0, waits_at: None });
                debugged.unwatch_others(event.dwThreadId);
            }
            if let Some(own) = followed.as_mut().filter(|own| return own.thread_id == event.dwThreadId)
            {
                let next = step(program, options, own, &state, &mut steps);
                let is_enough = steps.len() >= options.most_steps;
                if next.is_none() || is_enough
                {
                    end = Some(if next.is_none() { End::Returned } else { End::Enough });
                }
                let next = if end.is_some() { Next::Free } else { next.unwrap_or(Next::Free) };
                if let Some(thread) = debugged.thread(event.dwThreadId)
                {
                    thread.go(next);
                }
            }
        }
        if go_on_after(&event)
        {
            end = end.or(Some(End::Stopped));
        }
    }
    drop(debugged);
    let end = end.unwrap_or(if followed.is_some() { End::Stopped } else { End::NeverThere });
    return Ok(Trace { steps, end });
}

/// Note what the thread does now, and say how it goes on. Nothing when it is done.
fn step(program: &RunningProgram, options: &TraceOptions<'_>, followed: &mut Followed, state: &State, steps: &mut Vec<Step>) -> Option<Next>
{
    if let Some((place, stack)) = followed.waits_at
    {
        if state.at != place || stack_of(state) < stack
        {
            return Some(Next::Until(place));
        }
        followed.waits_at = None;
    }
    if !steps.is_empty() && !(options.is_of_game)(state.at)
    {
        // It has just come into code of the system. Where that returns to is on top of the stack.
        let stack = stack_of(state);
        let width = if program.width() == Width::Bits32 { 4 } else { 8 };
        let back = program.pointer(stack)?;
        followed.depth = followed.depth.saturating_sub(1);
        followed.waits_at = Some((back, stack.saturating_add(width)));
        return Some(Next::Until(back));
    }
    let one = instruction_at(program, state.at)?;
    steps.push(Step { at: state.at, place: program.name_of(state.at), text: one.text.clone(), depth: followed.depth, registers: state.registers.clone() });
    return next_of(options, followed, state, &one);
}
