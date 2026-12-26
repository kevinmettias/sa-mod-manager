//! Why the guest gave up.
//!
//! WebAssembly can only stop with a trap, which says nothing. The guest records
//! a sentence first and exports it through `failure`, which the host calls
//! after a trap.

use std::sync::Mutex;

static REASON: Mutex<String> = Mutex::new(String::new());

fn record(reason: String)
{
    match REASON.lock()
    {
        Ok(mut current) => *current = reason,
        Err(poisoned) => *poisoned.into_inner() = reason,
    }
}

/// Stop the operation and tell the host why.
pub(super) fn refuse(reason: impl std::fmt::Display) -> !
{
    record(reason.to_string());
    std::process::abort();
}

/// Record a panic's message, so a bug in the guest is reported as one.
pub(super) fn report_panics()
{
    std::panic::set_hook(Box::new(|info| {
        record(format!("codec bug: {info}"));
    }));
}

/// The recorded reason as `(ptr << 32) | len`; empty when there is none.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn failure() -> i64
{
    let reason = match REASON.lock()
    {
        Ok(mut current) => std::mem::take(&mut *current),
        Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
    };
    return super::leak_to_host(reason.into_bytes());
}
