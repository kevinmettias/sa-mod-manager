//! Shared helpers for unit tests.

use crate::prelude::*;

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

/// Unwrap a fixture value or fail the test with the fixture context.
pub(crate) trait FixtureValue<T>
{
    fn fixture(self, what: &str) -> T;
}

impl<T, E: std::fmt::Debug> FixtureValue<T> for Result<T, E>
{
    fn fixture(self, what: &str) -> T
    {
        return match self
        {
            Ok(value) => value,
            // rust-panic: allow: a fixture failure aborts the test by design, reporting the fixture name
            Err(err) => unreachable!("{what}: {err:?}"),
        };
    }
}

impl<T> FixtureValue<T> for Option<T>
{
    fn fixture(self, what: &str) -> T
    {
        return match self
        {
            Some(value) => value,
            // rust-panic: allow: a fixture failure aborts the test by design, reporting the fixture name
            None => unreachable!("{what}"),
        };
    }
}
