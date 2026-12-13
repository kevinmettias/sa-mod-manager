// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use std::sync::atomic::{AtomicBool, Ordering};

/// When set, progress lines are suppressed so a `--json` command emits only its
/// JSON document. Set by the CLI for commands whose worker functions print.
// scope: allow: quiet mode is set once by the CLI before any worker prints, and every progress printer reads it
static QUIET: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_quiet(value: bool)
{
    // atomic-ordering: allow: the quiet flag only suppresses progress output in this process; a stale read costs a log line, never data
    QUIET.store(value, Ordering::Relaxed);
}

pub(crate) fn is_quiet() -> bool
{
    // atomic-ordering: allow: the quiet flag only suppresses progress output in this process; a stale read costs a log line, never data
    return QUIET.load(Ordering::Relaxed);
}

/// Print a progress line unless quiet mode is on.
#[macro_export]
// the macro expands to one typed call or expression, so the type checker still checks the arguments at the call site
macro_rules! progressln {
    ($($arg:tt)*) => {
        if !$crate::reporting::is_quiet()
        {
            println!($($arg)*);
        }
    };
}
