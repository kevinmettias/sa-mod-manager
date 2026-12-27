//! Tests of save discovery, slot scanning, policy, snapshots and restore, and the fixture values they share.

use super::*;

mod slot_scan;
mod custom_strategy;
mod failed_lookup;
mod root_discovery;
mod policy;
mod save_provenance;
mod game_layout_restore;
mod restore_safety;
mod snapshot_retention;
mod snapshot_reuse;
mod set_history;
mod folder_history;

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


pub(super) fn bundled_saves_spec(adapter: &str) -> SaveSpec
{
    let roots = crate::capabilities::package_store::PackageRoots {
        configured: Vec::new(),
        installed: PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: crate::test_support::repository_root().join("packages"),
    };
    let set = crate::capabilities::package_store::load_packages(&roots)
        .expect("load bundled packages");
    return set
        .resolved(adapter)
        .expect("bundled adapter package resolves")
        .saves
        .expect("bundled adapter package declares saves data");
}

pub(super) fn gta_sa_save_spec() -> SaveSpec
{
    return SaveSpec {
        strategy: Some(crate::game::SaveStrategy::RuleScan),
        digit_prefix_suffixes: vec![("gtasasf".to_string(), ".b".to_string())],
        snapshot_extra_files: vec!["gta_sa.set".to_string()],
        snapshot_extra_patterns: vec![
            "gta_sa*.set".to_string(),
            "repairgtasaveextender*.dat".to_string(),
        ],
        recursive: false,
        ..SaveSpec::default()
    };
}

pub(super) fn rockstar_profile_save_spec(prefix: &str) -> SaveSpec
{
    return SaveSpec {
        strategy: Some(crate::game::SaveStrategy::RuleScan),
        digit_prefixes: vec![prefix.to_string()],
        snapshot_directories: vec!["profiles".to_string()],
        snapshot_extra_files: vec!["controlmap.dat".to_string()],
        recursive: true,
        ..SaveSpec::default()
    };
}

pub(super) fn saints_row2_save_spec() -> SaveSpec
{
    return SaveSpec {
        strategy: Some(crate::game::SaveStrategy::RuleScan),
        suffixes: vec![".bbsave".to_string()],
        snapshot_extra_files: vec!["profile.dat".to_string(), "settings.dat".to_string()],
        recursive: true,
        ..SaveSpec::default()
    };
}

pub(super) fn saints_row3_save_spec() -> SaveSpec
{
    return SaveSpec {
        strategy: Some(crate::game::SaveStrategy::RuleScan),
        suffixes: vec![".sr3s_pc".to_string(), ".sr3s".to_string()],
        recursive: true,
        ..SaveSpec::default()
    };
}
