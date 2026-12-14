//! Fixture values and the temporary game folders the profile tests build and remove.

use crate::prelude::FixtureValue;
use super::*;

/// Fixture values: the profile under judgment is what these name.
pub(super) const SAMPLE_PRIORITY: i32 = 80;

pub(super) const SAMPLE_LOAD_ORDER: i32 = 100;

pub(super) fn write_minimal_mod_config(game_root: &Path, id: &str) -> PathBuf
{
    let path = state_directory(game_root)
        .join("mods")
        .join(id)
        .join("mod.json");
    fs::create_dir_all(path.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
    fs::write(
        &path,
        format!(
            "{{\"version\":1,\"id\":\"{id}\",\"package\":\"pkg.zip\",\"enabled\":true,\"install_roots\":[]}}"
        ),
    )
    .fixture("the test fixture is created before this assertion reads it");
    return path;
}

pub(super) fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_test_profile(&root);
    fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
    return root;
}

pub(super) fn remove_test_profile(path: &Path)
{
    if path.exists()
    {
        fs::remove_dir_all(path).fixture("the test fixture is created before this assertion reads it");
    }
}
