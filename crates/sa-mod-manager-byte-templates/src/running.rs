//! Running a template on the stack of whoever asks, or on a larger one when it needs that.

use crate::fault::STACK_BYTES;
use crate::machine::Machine;
use crate::outcome::{Outcome, RunOptions};
use crate::syntax::Program;
use sa_mod_manager_byte_editing::source::ByteSource;
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};

/// How much of the larger stack a template may take, and how large it is. It is only taken
/// from the memory of the computer as far as it is used.
const LARGE_STACK_BYTES: usize = 48 << 20;
const LARGE_STACK: usize = 64 << 20;
/// Lent at once, since asking takes much longer than reading.
const WINDOW: u64 = 1 << 16;

pub(crate) fn run(program: &Program, source: &dyn ByteSource, options: &RunOptions) -> Outcome
{
    let (outcome, needs_more) = Machine::new(program, source, options, STACK_BYTES).run();
    if !needs_more
    {
        return outcome;
    }
    // Few files are nested this deeply, so only they pay for a second run.
    return run_on_large_stack(program, source, options).unwrap_or(outcome);
}

/// A source can only be read where it is, so the thread asks this one for bytes.
fn run_on_large_stack(program: &Program, source: &dyn ByteSource, options: &RunOptions) -> Option<Outcome>
{
    let end = source.end();
    let (ask, asked) = channel::<(u64, usize)>();
    let (answer, answered) = channel::<Option<Vec<u8>>>();
    return std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().name("template".to_string()).stack_size(LARGE_STACK).spawn_scoped(scope, move || {
            let lent = Lent { end, ask, answered, window: RefCell::default() };
            return Machine::new(program, &lent, options, LARGE_STACK_BYTES).run().0;
        });
        let thread = thread.ok()?;
        // This ends when the thread is done and has let go of its end of the channel.
        while let Ok((at, length)) = asked.recv()
        {
            let mut bytes = vec![0; length];
            let is_there = source.read(at, &mut bytes);
            if answer.send(is_there.then_some(bytes)).is_err()
            {
                break;
            }
        }
        return thread.join().ok();
    });
}

/// Bytes that another thread reads.
struct Lent
{
    end: u64,
    ask: Sender<(u64, usize)>,
    answered: Receiver<Option<Vec<u8>>>,
    /// What was lent last, and where it begins.
    window: RefCell<(u64, Vec<u8>)>,
}

impl Lent
{
    fn borrow(&self, at: u64, length: usize) -> Option<Vec<u8>>
    {
        self.ask.send((at, length)).ok()?;
        return self.answered.recv().ok()?;
    }

    fn read_from_window(&self, at: u64, into: &mut [u8]) -> bool
    {
        let window = self.window.borrow();
        let from = at.checked_sub(window.0).and_then(|from| return usize::try_from(from).ok());
        let own = from.and_then(|from| return window.1.get(from..from.checked_add(into.len())?));
        if let Some(own) = own
        {
            into.copy_from_slice(own);
        }
        return own.is_some();
    }
}

impl ByteSource for Lent
{
    fn end(&self) -> u64
    {
        return self.end;
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        if self.read_from_window(at, into)
        {
            return true;
        }
        let start = at.checked_div(WINDOW).unwrap_or_default().saturating_mul(WINDOW);
        let length = usize::try_from(self.end.saturating_sub(start).min(WINDOW)).unwrap_or_default();
        if let Some(bytes) = self.borrow(start, length)
        {
            self.window.replace((start, bytes));
            if self.read_from_window(at, into)
            {
                return true;
            }
        }
        // There may be a hole near it, or it is more than a window.
        let Some(bytes) = self.borrow(at, into.len()) else
        {
            return false;
        };
        into.copy_from_slice(&bytes);
        return true;
    }
}
