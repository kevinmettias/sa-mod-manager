//! Tests of save discovery, slot scanning, policy, snapshots and restore, and the fixture values they share.

use super::*;

mod slot_scan;
mod root_discovery;
mod policy;
mod save_provenance;
mod game_layout_restore;
mod restore_safety;
mod snapshot_retention;
mod snapshot_reuse;

/// Fixture values: the save history under judgment is what these name.
const SAMPLE_SLOT: u32 = 2;
const SAMPLE_COUNT: usize = 2;
const SAMPLE_RETENTION: usize = 5;
const SAMPLE_DEFAULT_RETENTION: usize = 10;
const SAMPLE_SMALL_RETENTION: usize = 3;
const SAMPLE_SMALL_RETENTION_U64: u64 = 3;
const SAMPLE_THREE: usize = 3;
/// Filesystem timestamps can be coarse; snapshots are spaced a second apart.
const SNAPSHOT_MTIME_GAP_MS: u64 = 1100;
