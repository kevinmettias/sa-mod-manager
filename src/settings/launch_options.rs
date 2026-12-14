//! Launch tunables: default launch arguments and environment, the pinned VFS provider hash and the pending-run watch interval.

use super::{Duration, settings, BTreeMap};

/// How often the UI polls pending ephemeral runs for cleanup.
pub(crate) fn pending_run_watch_interval() -> Duration
{
    return Duration::from_secs(settings().pending_run_watch_secs);
}

/// The pinned SHA-256 of the VFS provider DLL, normalized as `sha256:<hex>`.
pub(crate) fn vfs_provider_sha256() -> Option<&'static str>
{
    return settings().vfs_provider_sha256.as_deref();
}

/// Launch arguments to use when a profile declares none of its own.
pub(crate) fn default_launch_args() -> &'static [String]
{
    return &settings().default_launch_args;
}

/// Launch environment applied as a base under each profile's own launch env.
pub(crate) fn default_launch_environment() -> &'static BTreeMap<String, String>
{
    return &settings().default_launch_environment;
}
