//! Tests for the doctor report, one file per family of findings, and the fixture cleanup they share.

use super::*;
use crate::prelude::FixtureValue;

mod manager_records;
mod saves;
mod environment_profile;
mod active_profile;
mod library;
mod runtime_layer;
#[cfg(feature = "game-doctors")]
mod gta_iv;
#[cfg(feature = "game-doctors")]
mod saints_row;
#[cfg(feature = "game-doctors")]
mod gta_v;
mod exit_code;
#[cfg(feature = "game-doctors")]
mod modloader_log;
#[cfg(feature = "game-doctors")]
mod unmanaged_modloader_folders;
#[cfg(feature = "game-doctors")]
mod steam_and_special_k;
#[cfg(feature = "game-doctors")]
mod modloader_ini;
mod last_run;

/// Fixture values: the report under judgment is what these name.
const WAIT_ATTEMPTS: usize = 50;
const WAIT_POLL_MS: u64 = 20;

/// Windows temp cleanup can lose a race with a scanner or indexer that
/// still holds a newly written fixture. Retry briefly rather than turning a
/// passing check into a failed test at teardown.
fn remove_fixture(root: &Path)
{
    for _ in 0..WAIT_ATTEMPTS
    {
        match fs::remove_dir_all(root)
        {
            Ok(()) => return,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(WAIT_POLL_MS)),
        }
    }
    fs::remove_dir_all(root).fixture("remove fixture");
}
