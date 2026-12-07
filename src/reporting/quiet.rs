use std::sync::atomic::{AtomicBool, Ordering};

/// When set, progress lines are suppressed so a `--json` command emits only its
/// JSON document. Set by the CLI for commands whose worker functions print.
static QUIET: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_quiet(value: bool)
{
    QUIET.store(value, Ordering::Relaxed);
}

pub(crate) fn is_quiet() -> bool
{
    return QUIET.load(Ordering::Relaxed);
}

/// Print a progress line unless quiet mode is on.
#[macro_export]
macro_rules! progressln {
    ($($arg:tt)*) => {
        if !$crate::reporting::is_quiet()
        {
            println!($($arg)*);
        }
    };
}
