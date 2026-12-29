//! The registers of a thread, for programs of both widths.

use super::Owned;
use sa_mod_manager_machine_code::Width;
use windows_sys::Win32::System::Diagnostics::Debug::{
    CONTEXT, CONTEXT_CONTROL_AMD64, CONTEXT_DEBUG_REGISTERS_AMD64, CONTEXT_INTEGER_AMD64, GetThreadContext, SetThreadContext, WOW64_CONTEXT,
    WOW64_CONTEXT_CONTROL, WOW64_CONTEXT_DEBUG_REGISTERS, WOW64_CONTEXT_INTEGER, Wow64GetThreadContext, Wow64SetThreadContext,
};
use windows_sys::Win32::System::Threading::{
    OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION, THREAD_SET_CONTEXT, THREAD_SUSPEND_RESUME,
};

/// The processor asks for it at a multiple of 16.
#[repr(C, align(16))]
struct Aligned(CONTEXT);

pub(super) struct Thread
{
    handle: Owned,
    width: Width,
}

/// What a thread was doing, and what the processor says about its watched places.
#[derive(Clone, Debug, Default)]
pub(super) struct State
{
    /// The next instruction.
    pub(super) at: u64,
    pub(super) registers: Vec<(&'static str, u64)>,
    /// Which of the watched places it was, one bit for each.
    pub(super) reasons: u64,
}

/// What a stopped thread does when it goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next
{
    /// One instruction, and stop again.
    Step,
    /// Run until it comes to a place.
    Until(u64),
    /// Run, and not stop any more.
    Free,
}

/// What the system answers when a thread cannot be stopped or let go.
const REFUSED: u32 = u32::MAX;

/// The processor stops after the next instruction when this is set.
const TRAP: u32 = 1 << 8;

impl Next
{
    /// The place that the processor watches for it, and the number that says how.
    fn watched(self) -> (u64, u32)
    {
        return if let Self::Until(place) = self { (place, 1) } else { (0, 0) };
    }

    fn flags(self) -> u32
    {
        return if self == Self::Step { TRAP } else { 0 };
    }
}

impl Thread
{
    /// Say how a thread goes on that an event has stopped.
    pub(super) fn go(&self, next: Next) -> bool
    {
        let (place, control) = next.watched();
        if self.width == Width::Bits32
        {
            let mut context = WOW64_CONTEXT { ContextFlags: WOW64_CONTEXT_CONTROL | WOW64_CONTEXT_DEBUG_REGISTERS, ..WOW64_CONTEXT::default() };
            // SAFETY: the context is ours, and says which part of it is wanted.
            let is_read = unsafe { Wow64GetThreadContext(self.handle.0, &raw mut context) } != 0;
            context.Dr0 = u32::try_from(place).unwrap_or(0);
            context.Dr7 = control;
            context.EFlags = (context.EFlags & !TRAP) | next.flags();
            // SAFETY: as above.
            return is_read && unsafe { Wow64SetThreadContext(self.handle.0, &raw const context) } != 0;
        }
        let mut context = Aligned(CONTEXT { ContextFlags: CONTEXT_CONTROL_AMD64 | CONTEXT_DEBUG_REGISTERS_AMD64, ..CONTEXT::default() });
        // SAFETY: the context is ours, aligned as asked for, and says which part of it is wanted.
        let is_read = unsafe { GetThreadContext(self.handle.0, &raw mut context.0) } != 0;
        context.0.Dr0 = place;
        context.0.Dr7 = u64::from(control);
        context.0.EFlags = (context.0.EFlags & !TRAP) | next.flags();
        // SAFETY: as above.
        return is_read && unsafe { SetThreadContext(self.handle.0, &raw const context.0) } != 0;
    }

    pub(super) fn open(thread_id: u32, width: Width) -> Option<Self>
    {
        let rights = THREAD_GET_CONTEXT | THREAD_SET_CONTEXT | THREAD_SUSPEND_RESUME | THREAD_QUERY_INFORMATION;
        // SAFETY: takes plain numbers; the handle is null when the system refuses.
        let handle = unsafe { OpenThread(rights, 0, thread_id) };
        return (!handle.is_null()).then(|| return Self { handle: Owned(handle), width });
    }

    /// Stop it once more than it is stopped already. `false` when the system refuses.
    pub(super) fn stop(&self) -> bool
    {
        // SAFETY: the handle is ours and valid.
        return unsafe { SuspendThread(self.handle.0) } != REFUSED;
    }

    /// Take one stop back.
    pub(super) fn go_on(&self) -> bool
    {
        // SAFETY: the handle is ours and valid.
        return unsafe { ResumeThread(self.handle.0) } != REFUSED;
    }

    /// Whether somebody stopped it. The system only tells that when it is stopped once more.
    pub(super) fn is_stopped(&self) -> bool
    {
        // SAFETY: the handle is ours and valid.
        let before = unsafe { SuspendThread(self.handle.0) };
        if before == REFUSED
        {
            // A thread that has just ended keeps nobody waiting.
            return true;
        }
        self.go_on();
        return before > 0;
    }

    /// Do something while the thread stands still.
    fn while_still<Answer>(&self, act: impl FnOnce() -> Answer) -> Answer
    {
        // SAFETY: the handle is ours and valid.
        unsafe { SuspendThread(self.handle.0) };
        let answer = act();
        // SAFETY: as above, and it was stopped once.
        unsafe { ResumeThread(self.handle.0) };
        return answer;
    }

    /// Have the processor stop the thread when the place is used as `control` says. Nothing for both ends it.
    pub(super) fn set_watch(&self, at: u64, control: u32) -> bool
    {
        return self.while_still(|| {
            if self.width == Width::Bits32
            {
                let mut context = WOW64_CONTEXT { ContextFlags: WOW64_CONTEXT_DEBUG_REGISTERS, ..WOW64_CONTEXT::default() };
                // SAFETY: the context is ours, and says which part of it is wanted.
                let is_read = unsafe { Wow64GetThreadContext(self.handle.0, &raw mut context) } != 0;
                context.Dr0 = u32::try_from(at).unwrap_or(0);
                context.Dr6 = 0;
                context.Dr7 = control;
                // SAFETY: as above.
                return is_read && unsafe { Wow64SetThreadContext(self.handle.0, &raw const context) } != 0;
            }
            let mut context = Aligned(CONTEXT { ContextFlags: CONTEXT_DEBUG_REGISTERS_AMD64, ..CONTEXT::default() });
            // SAFETY: the context is ours, aligned as asked for, and says which part of it is wanted.
            let is_read = unsafe { GetThreadContext(self.handle.0, &raw mut context.0) } != 0;
            context.0.Dr0 = at;
            context.0.Dr6 = 0;
            context.0.Dr7 = u64::from(control);
            // SAFETY: as above.
            return is_read && unsafe { SetThreadContext(self.handle.0, &raw const context.0) } != 0;
        });
    }

    /// What the thread was doing when it was stopped. The note of the processor is wiped, and with `steps_over` the
    /// thread gets past the instruction it stands at.
    pub(super) fn take_state(&self, steps_over: bool) -> Option<State>
    {
        /// The processor does not stop at the next instruction when this is set.
        const RESUME: u32 = 1 << 16;
        if self.width == Width::Bits32
        {
            let flags = WOW64_CONTEXT_CONTROL | WOW64_CONTEXT_INTEGER | WOW64_CONTEXT_DEBUG_REGISTERS;
            let mut context = WOW64_CONTEXT { ContextFlags: flags, ..WOW64_CONTEXT::default() };
            // SAFETY: the context is ours, and says which part of it is wanted.
            if unsafe { Wow64GetThreadContext(self.handle.0, &raw mut context) } == 0
            {
                return None;
            }
            let registers = [
                ("eax", context.Eax), ("ebx", context.Ebx), ("ecx", context.Ecx), ("edx", context.Edx), ("esi", context.Esi), ("edi", context.Edi),
                ("ebp", context.Ebp), ("esp", context.Esp),
            ];
            let state = State { at: u64::from(context.Eip), registers: registers.map(|(name, value)| return (name, u64::from(value))).to_vec(), reasons: u64::from(context.Dr6) };
            context.Dr6 = 0;
            context.EFlags |= if steps_over { RESUME } else { 0 };
            // SAFETY: as above.
            unsafe { Wow64SetThreadContext(self.handle.0, &raw const context) };
            return Some(state);
        }
        let flags = CONTEXT_CONTROL_AMD64 | CONTEXT_INTEGER_AMD64 | CONTEXT_DEBUG_REGISTERS_AMD64;
        let mut context = Aligned(CONTEXT { ContextFlags: flags, ..CONTEXT::default() });
        // SAFETY: the context is ours, aligned as asked for, and says which part of it is wanted.
        if unsafe { GetThreadContext(self.handle.0, &raw mut context.0) } == 0
        {
            return None;
        }
        let own = &mut context.0;
        let registers = vec![
            ("rax", own.Rax), ("rbx", own.Rbx), ("rcx", own.Rcx), ("rdx", own.Rdx), ("rsi", own.Rsi), ("rdi", own.Rdi), ("rbp", own.Rbp), ("rsp", own.Rsp),
            ("r8", own.R8), ("r9", own.R9), ("r10", own.R10), ("r11", own.R11), ("r12", own.R12), ("r13", own.R13), ("r14", own.R14), ("r15", own.R15),
        ];
        let state = State { at: own.Rip, registers, reasons: own.Dr6 };
        own.Dr6 = 0;
        own.EFlags |= if steps_over { RESUME } else { 0 };
        // SAFETY: as above.
        unsafe { SetThreadContext(self.handle.0, &raw const context.0) };
        return Some(state);
    }
}
