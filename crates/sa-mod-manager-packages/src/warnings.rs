//! Where the package layer reports what it had to skip. The program that uses
//! this crate owns the log, so it says at its start where the lines go.

use std::sync::OnceLock;

static SINK: OnceLock<fn(&str)> = OnceLock::new();

/// Send every warning of the package layer to `sink`. The first call decides.
pub fn send_warnings_to(sink: fn(&str))
{
    let _ = SINK.set(sink);
}

/// Report `message`. Without a sink it goes to the error stream, so that a
/// skipped package file is never silent.
pub(crate) fn warn(message: &str)
{
    match SINK.get()
    {
        Some(sink) => sink(message),
        None => eprintln!("warning: {message}"),
    }
}

macro_rules! log_warn {
    ($($arg:tt)*) => { $crate::warnings::warn(&format!($($arg)*)) };
}

pub(crate) use log_warn;
