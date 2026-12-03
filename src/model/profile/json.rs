use crate::prelude::*;

/// A profile-scoped ordering rule the user authored: `before` must load
/// earlier than `after`. Stored with the profile (not a mod config) so it
/// survives later solves and only affects this profile.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ProfileOrderRule
{
    pub(crate) before: String,
    pub(crate) after: String,
    /// Where the rule came from: `loot` for an imported LOOT document, unset
    /// for a rule the user authored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) source: Option<String>,
    /// Provenance for a derived rule (the LOOT file list), shown in reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) evidence: Option<String>,
}

#[derive(Clone, Default, Debug)]
pub(crate) struct Json
{
    pub(crate) name: String,
    pub(crate) mods: Vec<ProfileModEntry>,
    /// Extra command-line arguments passed to the game executable on launch.
    pub(crate) launch_args: Vec<String>,
    /// Extra environment variables set for the game process on launch.
    pub(crate) launch_env: BTreeMap<String, String>,
    /// Unmodeled JSON fields, preserved verbatim so hand-added profile data
    /// survives a manager edit instead of being silently dropped.
    pub(crate) extra: BTreeMap<String, serde_json::Value>,
    /// An explicit `game_root` from the profile file, if one was set. Retained so
    /// a portable profile's game root survives a manager edit instead of being
    /// overwritten with whatever install the manager is currently operating in.
    pub(crate) game_root_override: Option<PathBuf>,
    /// The launch variant this profile targets (for example `iv-ce` or `eflc`).
    /// A profile is scoped to one variant; `--variant` can still override it.
    pub(crate) variant: Option<String>,
    /// Preferred launcher executable under the install root (for example
    /// `PlayGTAIV.exe`); `--launcher` or the config can override it.
    pub(crate) launch_executable: Option<String>,
    /// User-authored ordering rules for this profile only.
    pub(crate) load_order_rules: Vec<ProfileOrderRule>,
}
