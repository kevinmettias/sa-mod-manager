//! Shared helpers for unit tests.

use crate::prelude::*;

/// Remove a fixture tree, retrying briefly: Windows can transiently report
/// DirectoryNotEmpty while a just-written backup or hardlink is still being
/// finalized by the filesystem or an AV scanner.
pub(crate) fn remove_fixture_tree(root: &Path)
{
    let mut removed = false;
    for _ in 0..5
    {
        if fs::remove_dir_all(root).is_ok()
        {
            removed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        removed,
        "test fixture directory could not be removed: {}",
        root.display()
    );
}
