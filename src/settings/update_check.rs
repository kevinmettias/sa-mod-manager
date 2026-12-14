//! Automatic update-check settings: scope, start-up check, interval and stop-on-error.

use super::{settings, Duration};

/// Seconds per minute for the update interval.
pub(super) const SECONDS_PER_MINUTE: u64 = 60;

/// `library` (default) or `profile`: which mods an update check queries.
pub(crate) fn update_check_scope() -> &'static str
{
    return settings().update.scope.as_str();
}

pub(crate) fn is_update_check_on_start() -> bool
{
    return settings().update.on_start;
}

pub(crate) fn is_update_stop_on_error() -> bool
{
    return settings().update.stop_on_error;
}

/// The automatic check interval; `None` means checks are on demand only.
pub(crate) fn update_check_interval() -> Option<Duration>
{
    let minutes = settings().update.interval_minutes;
    if minutes == 0
    {
        return None;
    }
    return Some(Duration::from_secs(minutes.saturating_mul(SECONDS_PER_MINUTE)));
}
