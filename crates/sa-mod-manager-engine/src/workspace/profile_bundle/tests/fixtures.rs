//! Fixture builders the bundle tests share: a temporary game root, an empty profile and a sample load order.

use crate::prelude::FixtureValue;
use super::*;

/// Fixture values: the profile bundle under judgment is what this names.
pub(super) const SAMPLE_LOAD_ORDER: i32 = 100;

pub(super) fn bundle_root(name: &str) -> PathBuf
{
    return env::temp_dir().join(format!(
        "sa-mod-manager-profile-bundle-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
}

pub(super) fn write_empty_profile(root: &Path, name: &str)
{
    write_profile_json(
        root,
        &ProfileJson {
            name: name.to_string(),
            ..Default::default()
        },
    )
    .fixture("write profile");
}
