//! Shared helpers for unit tests.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

pub(crate) const ADAPTER_SA: &str = "gta-sa";
pub(crate) const ADAPTER_IV: &str = "gta-iv";
pub(crate) const ADAPTER_V: &str = "gta-v";
pub(crate) const ADAPTER_ROW_2: &str = "saints-row-2";
pub(crate) const ADAPTER_ROW_3: &str = "saints-row-3";
pub(crate) const ADAPTER_ROW_3_REMASTERED: &str = "saints-row-3-remastered";

/// Tests wait up to five polls fifty milliseconds apart.
const WAIT_ATTEMPTS: usize = 5;
const WAIT_POLL_MS: u64 = 50;

/// Remove a fixture tree, retrying briefly: Windows can transiently report
/// DirectoryNotEmpty while a just-written backup or hardlink is still being
/// finalized by the filesystem or an AV scanner.
pub(crate) fn remove_fixture_tree(root: &Path)
{
    let mut removed = false;
    for _ in 0..WAIT_ATTEMPTS
    {
        if fs::remove_dir_all(root).is_ok()
        {
            removed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(WAIT_POLL_MS));
    }
    assert!(
        removed,
        "test fixture directory could not be removed: {}",
        root.display()
    );
}

/// Remove `path` when this test process exits. A test binary has no teardown
/// hook, so a folder every test of one process shares (its state-backup root)
/// was left behind by each run. The C runtime's exit handlers run once the
/// harness has finished every test, whether they passed or failed.
pub(crate) fn remove_at_exit(path: &Path)
{
    // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
    // scope: allow: the at-exit list is the process's one teardown registry, filled through a once-only registration
    static PATHS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    static REGISTER: std::sync::Once = std::sync::Once::new();

    unsafe extern "C"
    {
        #[link_name = "atexit"]
        fn register_atexit(callback: extern "C" fn()) -> i32;
    }

    extern "C" fn remove_registered()
    {
        let paths = PATHS
            .lock()
            .map(|paths| paths.clone())
            .unwrap_or_else(|poisoned| poisoned.into_inner().clone());
        for path in paths
        {
            let _ = fs::remove_dir_all(path);
        }
    }

    {
        let mut paths = PATHS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !paths.iter().any(|known| known == path)
        {
            paths.push(path.to_path_buf());
        }
    }
    REGISTER.call_once(|| {
        // SAFETY: `remove_registered` is a plain `extern "C"` function that
        // lives for the whole process; the C runtime calls it once at exit.
        unsafe
        {
            register_atexit(remove_registered);
        }
    });
}

/// Unwrap a fixture value or fail the test with the fixture context.
pub(crate) trait FixtureValue<Unwrapped>
{
    fn fixture(self, what: &str) -> Unwrapped;
}

impl<Unwrapped, Failure: std::fmt::Debug> FixtureValue<Unwrapped> for Result<Unwrapped, Failure>
{
    fn fixture(self, what: &str) -> Unwrapped
    {
        return match self
        {
            Ok(value) => value,
            // rust-panic: allow: a fixture failure aborts the test by design, reporting the fixture name
            Err(err) => unreachable!("{what}: {err:?}"),
        };
    }
}

impl<Unwrapped> FixtureValue<Unwrapped> for Option<Unwrapped>
{
    fn fixture(self, what: &str) -> Unwrapped
    {
        return match self
        {
            Some(value) => value,
            // rust-panic: allow: a fixture failure aborts the test by design, reporting the fixture name
            None => unreachable!("{what}"),
        };
    }
}
