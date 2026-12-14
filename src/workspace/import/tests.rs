//! Tests for importing packages, one file per topic; the temporary test root they all build on lives here.

use super::*;
use crate::prelude::FixtureValue;

mod refusals;
mod manifest;
mod library_source;
mod language_options;
mod install_roots;
mod live_package;
mod mod_id;
mod preparation;
mod archive_packages;
mod mod_config;

fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root)
        .fixture("the test fixture is created before this assertion reads it");
    return root;
}
