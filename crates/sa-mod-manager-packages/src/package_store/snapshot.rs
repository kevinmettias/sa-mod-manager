//! The one shared snapshot of the loaded packages.
//!
//! Every host lookup that needs package data without a caller handing it a
//! `PackageSet` reads this snapshot. It is replaced when a file inside a
//! package root changes, so a running manager sees an edited package. A run
//! that must not see such an edit halfway holds its set, see `hold_for_run`.

use super::roots::are_configured_roots_known;
use super::{
    PackageRoots, PackageRootsSignature, PackageSet, load_packages, package_roots_signature,
    platform_package_roots,
};
use std::cell::{Cell, RefCell};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a snapshot answers before the package files are looked at again.
/// Computing the signature walks every package file, while file-name lookups
/// ask once per file of a mod and views ask several times per frame. An edit
/// is therefore seen by the first lookup after this interval.
pub(super) const RECHECK_INTERVAL: Duration = Duration::from_millis(500);

// scope: allow: the loaded packages are one process-wide fact that deep file-name predicates read; the snapshot refreshes itself from the package files
static PLATFORM_SNAPSHOT: SnapshotCache = SnapshotCache::new(RECHECK_INTERVAL);

thread_local! {
    /// The set the run on this thread holds.
    static HELD: RefCell<Option<PackageSet>> = const { RefCell::new(None) };
    /// This thread is loading packages for a snapshot.
    static IS_LOADING: Cell<bool> = const { Cell::new(false) };
}

/// The packages under the platform package roots, or `None` when the roots
/// are unavailable or cannot be listed.
pub fn platform_packages() -> Option<PackageSet>
{
    if let Some(held) = HELD.with_borrow(Option::clone)
    {
        return Some(held);
    }
    // One test's added packages must not reach the tests on other threads.
    #[cfg(any(test, feature = "test-support"))]
    if let Some(packages) = crate::test_support::packages_with_added()
    {
        return Some(packages);
    }
    // The configured roots come from the settings once those exist, so a
    // snapshot taken while the settings were still loading is not reused.
    return PLATFORM_SNAPSHOT.current(are_configured_roots_known(), || {
        return platform_package_roots().ok();
    });
}

/// Keeps `platform_packages` on one set for this thread until it drops.
#[must_use = "the packages are held only as long as this value lives"]
pub struct HeldPackages
{
    before: Option<PackageSet>,
    /// The hold belongs to the thread that took it.
    _thread: std::marker::PhantomData<*const ()>,
}

impl PackageSet
{
    /// Answer every package lookup on this thread from this set, however deep
    /// it is asked, until the returned value drops. A run takes the snapshot
    /// once and holds it, so an edit to a package file cannot give its later
    /// steps other rules than its first ones. A clone is as cheap as an `Arc`:
    /// give one to a thread the run starts and hold it there too.
    pub fn hold_for_run(&self) -> HeldPackages
    {
        return HeldPackages {
            before: HELD.replace(Some(self.clone())),
            _thread: std::marker::PhantomData,
        };
    }
}

impl Drop for HeldPackages
{
    fn drop(&mut self)
    {
        HELD.set(self.before.take());
    }
}

/// Marks this thread as loading until it drops.
struct LoadingMark;

impl LoadingMark
{
    fn set() -> LoadingMark
    {
        IS_LOADING.set(true);
        return LoadingMark;
    }
}

impl Drop for LoadingMark
{
    fn drop(&mut self)
    {
        IS_LOADING.set(false);
    }
}

struct Snapshot
{
    settings_ready: bool,
    /// When a thread last set out to look at the package files.
    checked: Option<Instant>,
    /// When the files were last seen to match `signature`.
    confirmed: Instant,
    signature: PackageRootsSignature,
    /// `None` when the roots could not be listed; tried again at the next check.
    packages: Option<PackageSet>,
}

/// One snapshot with the time its package files were last looked at.
pub(super) struct SnapshotCache
{
    recheck: Duration,
    // this lock guards leaf state: it is held only to read or replace the value, never while package files are read, so it has no ordering relationship to another lock
    snapshot: Mutex<Option<Snapshot>>,
}

impl SnapshotCache
{
    pub(super) const fn new(recheck: Duration) -> Self
    {
        return Self {
            recheck,
            snapshot: Mutex::new(None),
        };
    }

    /// The loaded packages under `roots`, reloaded when a package file changed
    /// since the last check.
    pub(super) fn current(
        &self,
        settings_ready: bool,
        roots: impl FnOnce() -> Option<PackageRoots>,
    ) -> Option<PackageSet>
    {
        return self.current_with(settings_ready, roots, |roots| return load_packages(roots).ok());
    }

    /// `current` with the loader given. The package files are looked at and
    /// loaded without the lock, so a slow load holds up only the thread that
    /// does it: the others are answered from the set it is about to replace.
    pub(super) fn current_with(
        &self,
        settings_ready: bool,
        roots: impl FnOnce() -> Option<PackageRoots>,
        load: impl FnOnce(&PackageRoots) -> Option<PackageSet>,
    ) -> Option<PackageSet>
    {
        if IS_LOADING.get()
        {
            // Asked while loading the packages: loading them again to answer
            // would never end.
            return self.stored().as_ref().and_then(|snapshot| return snapshot.packages.clone());
        }
        if let Some(snapshot) = self.stored().as_mut()
            && snapshot.settings_ready == settings_ready
        {
            if snapshot.checked.is_some_and(|checked| return checked.elapsed() < self.recheck)
            {
                return snapshot.packages.clone();
            }
            // This thread looks at the files for the others.
            snapshot.checked = Some(Instant::now());
        }
        let _loading = LoadingMark::set();
        let roots = roots()?;
        // Taken before the files are read: an edit made meanwhile leaves the
        // signature behind and is loaded at the next check.
        let confirmed = Instant::now();
        let signature = package_roots_signature(&roots);
        if let Some(packages) = self.confirm(settings_ready, confirmed, &signature)
        {
            return Some(packages);
        }
        let packages = load(&roots);
        return self.replace(Snapshot {
            settings_ready,
            checked: Some(confirmed),
            confirmed,
            signature,
            packages,
        });
    }

    /// Make the next lookup look at the package files.
    #[cfg(test)]
    pub(super) fn expire(&self)
    {
        if let Some(snapshot) = self.stored().as_mut()
        {
            snapshot.checked = None;
        }
    }

    fn stored(&self) -> MutexGuard<'_, Option<Snapshot>>
    {
        return self.snapshot.lock().unwrap_or_else(PoisonError::into_inner);
    }

    /// The stored packages, when the files still have the signature they were
    /// loaded with.
    fn confirm(
        &self,
        settings_ready: bool,
        confirmed: Instant,
        signature: &PackageRootsSignature,
    ) -> Option<PackageSet>
    {
        let mut stored = self.stored();
        let snapshot = stored.as_mut().filter(|snapshot| return snapshot.signature == *signature)?;
        let packages = snapshot.packages.clone()?;
        snapshot.settings_ready = settings_ready;
        snapshot.checked = snapshot.checked.max(Some(confirmed));
        snapshot.confirmed = snapshot.confirmed.max(confirmed);
        return Some(packages);
    }

    /// Store a loaded snapshot, unless another thread stored one from the same
    /// files or from a later look at them. Every caller then shares that one.
    fn replace(&self, loaded: Snapshot) -> Option<PackageSet>
    {
        let mut stored = self.stored();
        if let Some(snapshot) = stored.as_ref()
            && snapshot.settings_ready == loaded.settings_ready
            && let Some(packages) = &snapshot.packages
            && (snapshot.signature == loaded.signature || snapshot.confirmed > loaded.confirmed)
        {
            return Some(packages.clone());
        }
        let packages = loaded.packages.clone();
        *stored = Some(loaded);
        return packages;
    }
}
