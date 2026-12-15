//! Tests that listing profiles skips legacy `.profile` headers.

use crate::prelude::FixtureValue;
use super::*;
use super::super::listing::profile_files;

pub(super) const SAMPLE_LEGACY_COUNT: usize = 2;

#[test]
fn listing_ignores_legacy_profile_headers()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-profile-listing-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    fs::write(profiles.join("a.json"), "{}").fixture("write fixture");
    fs::write(profiles.join("a.profile"), "version=1").fixture("write fixture");
    fs::write(profiles.join("b.profile"), "version=1").fixture("write fixture");

    let (found, legacy) = profile_files(&profiles).fixture("list");
    let [profile] = found.as_slice() else {
        panic!("expected one profile file, got {found:?}");
    };
    assert!(profile.ends_with("a.json"));
    assert_eq!(legacy, SAMPLE_LEGACY_COUNT, "both legacy headers are counted as ignored");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
