// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

#[derive(Clone, Default, Debug)]
pub(crate) struct ModEntry
{
    pub(crate) id: String,
    pub(crate) enabled: bool,
    pub(crate) load_order: i32,
    pub(crate) config: PathBuf,
    /// Per-profile overrides of this mod's install roots, keyed by the root's
    /// `source`. A profile can disable a root or retarget it to a different game
    /// folder without editing the mod's shared config.
    pub(crate) root_overrides: BTreeMap<String, RootOverride>,
}

/// A profile's override of one of a mod's install roots. `None` fields fall back
/// to the mod config's own value for that root.
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct RootOverride
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) target: Option<String>,
}

impl RootOverride
{
    /// A profile's setting for the root with this `source`. Settings are keyed
    /// by the source as it was spelled when made; an update can re-case it or
    /// flip its slashes (`CLEO` -> `cleo`), which on the game's file system is
    /// the same folder, so the setting still applies to it.
    pub(crate) fn for_root<'a>(
        overrides: &'a BTreeMap<String, RootOverride>,
        source: &str,
    ) -> Option<&'a RootOverride>
    {
        return overrides.get(source).or_else(|| {
            return overrides
                .iter()
                .find(|(key, _)| crate::reporting::is_same_game_path(key, source))
                .map(|(_, over)| over);
        });
    }
}
