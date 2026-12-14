//! The byte and entry allowance one package's extraction draws down, shared across nested archives and workers.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use super::{Path, AppError};

/// Upper bounds on a single package's extraction, shared across nested archives
/// so an archive-in-archive cannot multiply past these limits.
pub(super) const MAX_EXTRACT_BYTES: u64 = 16 * 1024 * 1024 * 1024;

pub(super) const MAX_EXTRACT_ENTRIES: usize = 500_000;

/// Atomic so it can be shared (`&self`) across parallel extraction workers; the
/// cap is enforced globally even though per-entry byte limits read approximately.
pub(crate) struct ExtractBudget
{
    pub(super) remaining_bytes: AtomicU64,
    pub(super) remaining_entries: AtomicUsize,
}

/// The extraction budget is displayed in whole GiB, and Unix mode bits are
/// tested against their type mask.
pub(super) const BYTES_PER_GIB: u64 = 1024 * 1024 * 1024;

impl ExtractBudget
{
    pub(super) fn take_entry(&self, package: &Path) -> Result<(), AppError>
    {
        return self.remaining_entries
            // atomic-ordering: allow: the budget counter is the shared state; it publishes no payload
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_sub(1)
            })
            .map(|_| ())
            .map_err(|err| too_many_entries_error(package).context(format!("update archive entry budget: {err:?}")));
    }

    pub(crate) fn take_bytes(&self, count: u64, package: &Path) -> Result<(), AppError>
    {
        return self.remaining_bytes
            // atomic-ordering: allow: the byte budget is only an atomic allowance counter
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_sub(count)
            })
            .map(|_| ())
            .map_err(|err| archive_too_large_error(package).context(format!("update archive byte budget: {err:?}")));
    }

    pub(super) fn remaining_bytes(&self) -> u64
    {
        // atomic-ordering: allow: diagnostics read the counter without synchronizing other state
        return self.remaining_bytes.load(Ordering::Relaxed);
    }

    pub(super) fn remaining_entries(&self) -> usize
    {
        // atomic-ordering: allow: diagnostics read the counter without synchronizing other state
        return self.remaining_entries.load(Ordering::Relaxed);
    }

    /// Draw down the budget by an already-validated amount (used by the 7-Zip
    /// path after its listing has been checked against the remaining budget).
    /// Saturating, since the caller has already refused anything over budget.
    pub(super) fn charge(&self, bytes: u64, entries: usize)
    {
        self.remaining_bytes
            // atomic-ordering: allow: charging adjusts only the budget counter, with no payload
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                Some(value.saturating_sub(bytes))
            })
            .ok();
        self.remaining_entries
            // atomic-ordering: allow: charging adjusts only the entry counter, with no payload
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                Some(value.saturating_sub(entries))
            })
            .ok();
    }

    pub(crate) fn new() -> Self
    {
        return Self::with_limits(MAX_EXTRACT_BYTES, MAX_EXTRACT_ENTRIES);
    }

    pub(super) fn with_limits(bytes: u64, entries: usize) -> Self
    {
        return Self {
            remaining_bytes: AtomicU64::new(bytes),
            remaining_entries: AtomicUsize::new(entries),
        };
    }
}

pub(super) fn archive_too_large_error(package: &Path) -> AppError
{
    return AppError::Tool(format!(
        "{} expands past the {} GiB extraction limit; refusing to continue",
        package.display(),
        MAX_EXTRACT_BYTES / BYTES_PER_GIB
    ));
}

pub(super) fn too_many_entries_error(package: &Path) -> AppError
{
    return AppError::Tool(format!(
        "{} exceeds the {}-entry extraction limit; refusing to continue",
        package.display(),
        MAX_EXTRACT_ENTRIES
    ));
}
