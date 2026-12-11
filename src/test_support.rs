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
