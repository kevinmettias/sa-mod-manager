// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// How a run treats the user's GTA save files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SaveBackupMode
{
    Off,
    #[default]
    Snapshot,
    Prompt,
}

impl SaveBackupMode
{
    pub(crate) fn from_name(value: &str) -> Option<Self>
    {
        return match value.trim().to_ascii_lowercase().as_str()
        {
            "off" | "none" => Some(SaveBackupMode::Off),
            "snapshot" | "on" | "backup" => Some(SaveBackupMode::Snapshot),
            "prompt" | "ask" => Some(SaveBackupMode::Prompt),
            _ => None,
        };
    }

    pub(crate) fn label(self) -> &'static str
    {
        return match self
        {
            SaveBackupMode::Off => "off",
            SaveBackupMode::Snapshot => "snapshot",
            SaveBackupMode::Prompt => "prompt",
        };
    }
}

/// Per-run/profile/config save policy. Fields are optional so precedence can be
/// applied field by field (CLI > profile > config > built-in).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SavePolicy
{
    pub(crate) mode: SaveBackupMode,
    pub(crate) save_root: Option<PathBuf>,
    pub(crate) backup_dir: Option<PathBuf>,
    pub(crate) retention: Option<usize>,
}

/// The fully resolved policy used for one run.
#[derive(Clone, Debug)]
pub(crate) struct ResolvedSavePolicy
{
    pub(crate) adapter: Option<GameAdapterId>,
    pub(crate) mode: SaveBackupMode,
    pub(crate) save_root: Option<PathBuf>,
    pub(crate) backup_dir: PathBuf,
    pub(crate) retention: usize,
}
