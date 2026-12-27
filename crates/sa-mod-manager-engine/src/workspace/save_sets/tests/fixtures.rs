//! Temporary game roots and save files the save-set tests build on.

use crate::prelude::FixtureValue;
use super::*;

/// Fixture values: the save set under judgment is what these name.
pub(super) const SAMPLE_FILE_COUNT: usize = 2;

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static NEXT_FIXTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) fn fixture() -> PathBuf
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-save-sets-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    return root;
}

pub(super) fn write_save(root: &Path, name: &str, body: &[u8])
{
    fs::create_dir_all(root).fixture("create save root");
    fs::write(root.join(name), body).fixture("write save");
}
