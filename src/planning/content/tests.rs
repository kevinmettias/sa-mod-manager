//! Tests for the content index, its viewers and the `ModLoader` readers and writers, one file per topic, with the install-root and file fixtures, priorities and expected counts they share.

use crate::prelude::FixtureValue;

mod indexing;
mod mod_flags;
mod category;
mod viewers;
mod modloader_priorities;
mod modloader_conflicts;
mod modloader_sandbox_paths;
mod modloader_priority_writer;
mod modloader_folder_config;
mod modloader_managed_profile;
mod modloader_log;

use crate::prelude::*;

/// Where the loader of a folder no package claims is taken to read its mods.
fn loader_folders() -> super::LoaderFolders
{
    return super::LoaderFolders::of_game(Path::new("no-known-game"));
}

#[cfg(test)]
const MODLOADER_PRIORITY_PAIR_COUNT: usize = 2;

#[cfg(test)]
const MODLOADER_PRIORITY_TRIPLE_COUNT: usize = 3;

#[cfg(test)]
const MODLOADER_TEST_LIMIT: i32 = 100;

#[cfg(test)]
const MODLOADER_TEST_DEFAULT_PRIORITY: i32 = 60;

#[cfg(test)]
const MODLOADER_TEST_LOW_PRIORITY: i32 = 30;

#[cfg(test)]
const MODLOADER_TEST_HIGH_PRIORITY: i32 = 80;

#[cfg(test)]
const MODLOADER_TEST_MID_PRIORITY: i32 = 51;

#[cfg(test)]
const MODLOADER_TEST_EXTENDED_LIMIT: i32 = 200;

#[cfg(test)]
const EXPECTED_HANDLING_FILE_COUNT: usize = 2;

#[cfg(test)]
const EXPECTED_GROUP_ENTRY_COUNT: usize = 2;

#[cfg(test)]
const EXPECTED_LOG_ERROR_COUNT: usize = 2;

struct TestInstallRoot<'a>
{
    source: &'a str,
    target: &'a str,
    kind: &'a str,
}

fn install_root_fixture(root: TestInstallRoot<'_>) -> ModInstallRootJson
{
    let source = root.source;
    let target = root.target;
    let kind = root.kind;
    return ModInstallRootJson {
        source: source.to_string(),
        target: target.to_string(),
        kind: kind.to_string(),
        enabled: true,
        optional: false,
    };
}

fn write_file(path: &Path, contents: &str)
{
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
    }
    fs::write(path, contents).fixture("the test fixture is created before this assertion reads it");
}
