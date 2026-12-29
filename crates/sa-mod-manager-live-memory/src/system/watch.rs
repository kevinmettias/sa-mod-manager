//! Which instructions of a program use a place. The processor itself watches it and stops
//! the program each time, so this needs the program to be debugged for a while.

use super::threads::{State, Thread};
use super::{Owned, RunningProgram, size_of_struct};
use crate::space::Space;
use sa_mod_manager_machine_code::reading::{LONGEST, instructions, starts_before};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{DBG_CONTINUE, DBG_EXCEPTION_NOT_HANDLED, HANDLE, INVALID_HANDLE_VALUE, NTSTATUS};
use windows_sys::Win32::System::Diagnostics::Debug::{
    CREATE_PROCESS_DEBUG_EVENT, CREATE_THREAD_DEBUG_EVENT, ContinueDebugEvent, DEBUG_EVENT, DebugActiveProcess, DebugActiveProcessStop,
    DebugSetProcessKillOnExit, EXCEPTION_DEBUG_EVENT, EXIT_PROCESS_DEBUG_EVENT, EXIT_THREAD_DEBUG_EVENT, LOAD_DLL_DEBUG_EVENT, WaitForDebugEvent,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next};

const SINGLE_STEP: NTSTATUS = 0x8000_0004_u32.cast_signed();
const SINGLE_STEP_32: NTSTATUS = 0x4000_001E;
const BREAKPOINT: NTSTATUS = 0x8000_0003_u32.cast_signed();
const BREAKPOINT_32: NTSTATUS = 0x4000_001F;

/// So long the system waits for the next event before the other conditions are looked at.
const WAIT_MILLISECONDS: u32 = 20;
/// After the places are no longer watched, what had already happened still arrives.
const LAST_EVENTS: Duration = Duration::from_millis(100);

/// What the place is watched for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use
{
    Write,
    /// Reading and writing.
    Access,
    /// Being run.
    Run,
}

/// An instruction that used the place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit
{
    pub at: u64,
    /// `game.exe+0x1234`
    pub place: String,
    pub text: String,
    pub count: u64,
    /// What the registers had in them the last time.
    pub registers: Vec<(String, u64)>,
}

#[derive(Clone, Copy, Debug)]
pub struct WatchOptions
{
    pub place: u64,
    /// 1, 2, 4 or 8 bytes.
    pub length: u32,
    pub purpose: Use,
    pub most_time: Duration,
}

/// The number that tells the processor what to watch at the first of its four places.
pub(super) fn control_of(purpose: Use, length: u32) -> Result<u32, String>
{
    let kind = match purpose
    {
        Use::Run => 0,
        Use::Write => 1,
        Use::Access => 3,
    };
    let length = match (purpose, length)
    {
        (Use::Run, _) | (_, 1) => 0,
        (_, 2) => 1,
        (_, 4) => 3,
        (_, 8) => 2,
        (_, other) => return Err(format!("the processor watches 1, 2, 4 or 8 bytes, not {other}")),
    };
    return Ok(1 | (kind << 16) | (length << 18));
}

fn control(options: &WatchOptions) -> Result<u32, String>
{
    let control = control_of(options.purpose, options.length)?;
    if options.purpose != Use::Run && options.place.checked_rem(u64::from(options.length)) != Some(0)
    {
        return Err(format!("{:#x} is no multiple of {}, and the processor watches no other place", options.place, options.length));
    }
    return Ok(control);
}

/// The program while it is debugged. It is let go of when this is dropped, whatever happened.
pub(super) struct Debugged
{
    process_id: u32,
    threads: BTreeMap<u32, Thread>,
}

impl Debugged
{
    pub(super) fn attach(process_id: u32) -> Result<Self, String>
    {
        // SAFETY: takes a plain number.
        if unsafe { DebugActiveProcess(process_id) } == 0
        {
            return Err("Windows does not let the manager watch the program; another debugger may have it, or the game runs as administrator".to_string());
        }
        // The game must go on when the manager ends.
        // SAFETY: takes a plain number.
        unsafe { DebugSetProcessKillOnExit(0) };
        return Ok(Self { process_id, threads: BTreeMap::new() });
    }

    fn unwatch(&self)
    {
        for thread in self.threads.values()
        {
            thread.set_watch(0, 0);
        }
    }

    /// Leaves only one thread watched.
    pub(super) fn unwatch_others(&self, thread_id: u32)
    {
        for (_, thread) in self.threads.iter().filter(|(own, _)| return **own != thread_id)
        {
            thread.set_watch(0, 0);
        }
    }

    pub(super) fn thread(&self, thread_id: u32) -> Option<&Thread>
    {
        return self.threads.get(&thread_id);
    }

    /// Has every thread that there is now stop at a place.
    pub(super) fn watch_all(&mut self, program: &RunningProgram, place: u64, control: u32) -> Result<(), String>
    {
        for thread_id in threads_of(self.process_id)
        {
            self.take_on(program, thread_id, Some(place), control);
        }
        return if self.threads.is_empty() { Err("no thread of the program can be watched".to_string()) } else { Ok(()) };
    }

    fn take_on(&mut self, program: &RunningProgram, thread_id: u32, place: Option<u64>, control: u32)
    {
        if let Some(thread) = Thread::open(thread_id, program.width())
        {
            if let Some(place) = place
            {
                thread.set_watch(place, control);
            }
            self.threads.insert(thread_id, thread);
        }
    }

    /// Takes in what the event says about files and threads.
    pub(super) fn keep_up(&mut self, program: &RunningProgram, event: &DEBUG_EVENT, place: Option<u64>, control: u32)
    {
        close_files(event);
        match event.dwDebugEventCode
        {
            CREATE_THREAD_DEBUG_EVENT if !self.threads.contains_key(&event.dwThreadId) => self.take_on(program, event.dwThreadId, place, control),
            EXIT_THREAD_DEBUG_EVENT => drop(self.threads.remove(&event.dwThreadId)),
            _ => {}
        }
    }
}

impl Drop for Debugged
{
    fn drop(&mut self)
    {
        self.unwatch();
        // What was stopped before that must be told to go on, or the program would take it for a fault of its own.
        let end = Instant::now().checked_add(LAST_EVENTS);
        while end.is_some_and(|end| return Instant::now() < end)
        {
            if let Some(event) = next_event()
            {
                close_files(&event);
                go_on(&event, answer_to(&event));
            }
        }
        // SAFETY: takes a plain number.
        unsafe { DebugActiveProcessStop(self.process_id) };
    }
}

pub(super) fn next_event() -> Option<DEBUG_EVENT>
{
    let mut event = DEBUG_EVENT::default();
    // SAFETY: the event is ours to be written.
    return (unsafe { WaitForDebugEvent(&raw mut event, WAIT_MILLISECONDS) } != 0).then_some(event);
}

fn go_on(event: &DEBUG_EVENT, answer: NTSTATUS)
{
    // SAFETY: takes plain numbers, those of the event that is being answered.
    unsafe { ContinueDebugEvent(event.dwProcessId, event.dwThreadId, answer) };
}

/// Whether the processor stopped a thread because it was asked to.
pub(super) fn single_step(event: &DEBUG_EVENT) -> bool
{
    return matches!(exception_of(event), Some(SINGLE_STEP | SINGLE_STEP_32));
}

/// Lets the program go on after an event. Says whether it has ended.
pub(super) fn go_on_after(event: &DEBUG_EVENT) -> bool
{
    go_on(event, answer_to(event));
    return event.dwDebugEventCode == EXIT_PROCESS_DEBUG_EVENT;
}

fn exception_of(event: &DEBUG_EVENT) -> Option<NTSTATUS>
{
    // SAFETY: the code says which member of the union was written.
    return (event.dwDebugEventCode == EXCEPTION_DEBUG_EVENT).then(|| return unsafe { event.u.Exception.ExceptionRecord.ExceptionCode });
}

/// What the program itself has to deal with is left to it.
fn answer_to(event: &DEBUG_EVENT) -> NTSTATUS
{
    let is_ours = exception_of(event).is_none_or(|code| return matches!(code, SINGLE_STEP | SINGLE_STEP_32 | BREAKPOINT | BREAKPOINT_32));
    return if is_ours { DBG_CONTINUE } else { DBG_EXCEPTION_NOT_HANDLED };
}

/// The system hands over an open file with some events, which nobody else closes.
fn close_files(event: &DEBUG_EVENT)
{
    let file: HANDLE = match event.dwDebugEventCode
    {
        // SAFETY: the code says which member of the union was written.
        CREATE_PROCESS_DEBUG_EVENT => unsafe { event.u.CreateProcessInfo.hFile },
        // SAFETY: as above.
        LOAD_DLL_DEBUG_EVENT => unsafe { event.u.LoadDll.hFile },
        _ => return,
    };
    if !file.is_null() && file != INVALID_HANDLE_VALUE
    {
        drop(Owned(file));
    }
}

pub(super) fn threads_of(process_id: u32) -> Vec<u32>
{
    // SAFETY: takes plain numbers.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snapshot == INVALID_HANDLE_VALUE
    {
        return Vec::new();
    }
    let snapshot = Owned(snapshot);
    let mut threads = Vec::new();
    let mut entry = THREADENTRY32 { dwSize: size_of_struct::<THREADENTRY32>(), ..THREADENTRY32::default() };
    // SAFETY: the snapshot is valid, and the entry says how large it is.
    let mut is_there = unsafe { Thread32First(snapshot.0, &raw mut entry) } != 0;
    while is_there
    {
        if entry.th32OwnerProcessID == process_id
        {
            threads.push(entry.th32ThreadID);
        }
        // SAFETY: as above.
        is_there = unsafe { Thread32Next(snapshot.0, &raw mut entry) } != 0;
    }
    return threads;
}

/// Watch a place, and give the instructions that used it, the most frequent first.
/// `is_enough` is asked after each hit, and `is_stopped` may be set from outside.
///
/// # Errors
/// When the program cannot be debugged or the place not be watched.
pub fn watch(program: &RunningProgram, options: &WatchOptions, is_stopped: &AtomicBool, is_enough: &dyn Fn(&[Hit]) -> bool) -> Result<Vec<Hit>, String>
{
    let mut hits: Vec<Hit> = Vec::new();
    each_stop(program, options, is_stopped, &mut |state| {
        count(program, options.purpose, state.at, &state.registers, &mut hits);
        return !is_enough(&hits);
    })?;
    hits.sort_by_key(|hit| return std::cmp::Reverse(hit.count));
    return Ok(hits);
}

/// Has the program stop each time the place is used, and tells `goes_on` what the thread was doing, until that says
/// no, the time is over, or `is_stopped` is set from outside.
pub(super) fn each_stop(program: &RunningProgram, options: &WatchOptions, is_stopped: &AtomicBool, goes_on: &mut dyn FnMut(&State) -> bool) -> Result<(), String>
{
    let control = control(options)?;
    let mut debugged = Debugged::attach(program.process_id())?;
    let begin = Instant::now();
    debugged.watch_all(program, options.place, control)?;
    let mut is_wanted = true;
    while is_wanted && begin.elapsed() < options.most_time && !is_stopped.load(Ordering::Relaxed)
    {
        let Some(event) = next_event() else
        {
            continue;
        };
        debugged.keep_up(program, &event, Some(options.place), control);
        if single_step(&event)
        {
            let state = debugged.thread(event.dwThreadId).and_then(|thread| return thread.take_state(options.purpose == Use::Run));
            if let Some(state) = state.filter(|state| return state.reasons & 1 != 0)
            {
                is_wanted = goes_on(&state);
            }
        }
        if go_on_after(&event)
        {
            break;
        }
    }
    return Ok(());
}

/// The processor stops after an instruction that used a place, but before one that is run.
fn count(program: &RunningProgram, purpose: Use, stopped_at: u64, registers: &[(&'static str, u64)], hits: &mut Vec<Hit>)
{
    let at = if purpose == Use::Run { stopped_at } else { instruction_before(program, stopped_at) };
    let registers = registers.iter().map(|(name, value)| return ((*name).to_string(), *value)).collect();
    if let Some(known) = hits.iter_mut().find(|hit| return hit.at == at)
    {
        known.count = known.count.saturating_add(1);
        known.registers = registers;
        return;
    }
    let bytes = (1..=LONGEST).rev().find_map(|length| return program.bytes(at, length)).unwrap_or_default();
    let text = instructions(&bytes, at, program.width(), 1).pop().map_or_default(|one| return one.text);
    hits.push(Hit { at, place: program.name_of(at), text, count: 1, registers });
}

fn instruction_before(program: &RunningProgram, at: u64) -> u64
{
    const BACK: usize = 96;
    let from = at.saturating_sub(u64::try_from(BACK).unwrap_or(0));
    let bytes = program.bytes(from, BACK).or_else(|| return program.bytes(at.saturating_sub(16), 16)).unwrap_or_default();
    return starts_before(&bytes, at, program.width(), 1).first().copied().unwrap_or(at);
}
