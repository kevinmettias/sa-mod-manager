//! What the tests of every crate need: temporary folders that go away, and values that must be there.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

/// How many folders this process has asked for. Two tests that begin at the same tick of
/// the clock would share one without it.
static FOLDERS: AtomicU64 = AtomicU64::new(0);

/// A unique temporary directory for one test fixture.
pub fn test_fixture_root(name: &str) -> PathBuf
{
    let number = FOLDERS.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{nanos}-{number}",
        std::process::id()
    ));
    fs::create_dir_all(&root).fixture("create test fixture root");
    return root;
}

/// Tests wait up to three seconds, in polls fifty milliseconds apart: on a busy
/// machine a virus scanner holds a new file open for longer than a moment.
const WAIT_ATTEMPTS: usize = 60;
const WAIT_POLL_MS: u64 = 50;

/// Remove a fixture tree, retrying briefly: Windows can transiently report
/// DirectoryNotEmpty while a just-written backup or hardlink is still being
/// finalized by the filesystem or an AV scanner.
pub fn remove_fixture_tree(root: &Path)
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
pub fn remove_at_exit(path: &Path)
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
pub trait FixtureValue<Unwrapped>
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

/// The root of this repository, whichever crate's tests ask.
#[must_use]
pub fn repository_root() -> PathBuf
{
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    return own.ancestors().nth(CRATE_DEPTH).unwrap_or(own).to_path_buf();
}

/// How far below the root a crate's folder is: `crates/<name>`.
const CRATE_DEPTH: usize = 2;
