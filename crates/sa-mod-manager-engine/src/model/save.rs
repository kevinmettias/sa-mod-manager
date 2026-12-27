// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// How a run treats the user's GTA save files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveBackupMode
{
    Off,
    #[default]
    Snapshot,
    Prompt,
}

impl SaveBackupMode
{
    pub fn from_name(value: &str) -> Option<Self>
    {
        // dispatch-table: allow: persisted save backup mode vocabulary
        return match value.trim().to_ascii_lowercase().as_str()
        {
            "off" | "none" => Some(SaveBackupMode::Off),
            "snapshot" | "on" | "backup" => Some(SaveBackupMode::Snapshot),
            "prompt" | "ask" => Some(SaveBackupMode::Prompt),
            _ => None,
        };
    }

    pub fn label(self) -> &'static str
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
pub struct SavePolicy
{
    pub mode: SaveBackupMode,
    pub save_root: Option<PathBuf>,
    pub backup_dir: Option<PathBuf>,
    pub retention: Option<usize>,
}

/// Save rules for an operation: the resolved package's declared save
/// specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveRules
{
    Package(SaveSpec),
}

/// What looking for a game's live save folder came to.
///
/// A folder that could not be looked up is kept apart from one that is not
/// there yet: a game that never saved has nothing to protect, while saves
/// nobody could locate would be played on unprotected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveRootLookup
{
    Found(PathBuf),
    /// The game has no save folder yet, or its package declares no saves.
    Missing,
    /// The game's save strategy could not say. The text names the strategy and
    /// what went wrong.
    Failed(String),
}

impl SaveRootLookup
{
    /// The folder, or `None` while the game has none.
    pub fn folder(&self) -> Result<Option<&Path>, AppError>
    {
        return match self
        {
            Self::Found(root) => Ok(Some(root)),
            Self::Missing => Ok(None),
            Self::Failed(reason) => Err(AppError::Usage(format!(
                "this game's save folder could not be looked up: {reason}"
            ))),
        };
    }

    /// The folder for a view that only names it. Whoever reads, copies or
    /// protects saves asks [`Self::folder`], which reports a failed lookup.
    pub fn as_ref(&self) -> Option<&PathBuf>
    {
        return match self
        {
            Self::Found(root) => Some(root),
            Self::Missing | Self::Failed(_) => None,
        };
    }

    /// Why the folder could not be looked up, when that is what happened.
    pub fn failure(&self) -> Option<&str>
    {
        return match self
        {
            Self::Failed(reason) => Some(reason),
            Self::Found(_) | Self::Missing => None,
        };
    }
}

/// The fully resolved policy used for one run.
#[derive(Clone, Debug)]
pub struct ResolvedSavePolicy
{
    pub adapter: Option<GameId>,
    pub package_saves: Option<SaveSpec>,
    pub mode: SaveBackupMode,
    pub save_root: SaveRootLookup,
    pub backup_dir: PathBuf,
    pub retention: usize,
}

impl ResolvedSavePolicy
{
    /// The save rules this policy names: the loaded package's saves
    /// specification, when one is loaded.
    pub fn save_rules(&self) -> Option<SaveRules>
    {
        let spec = self.package_saves.as_ref()?;
        return Some(SaveRules::Package(spec.clone()));
    }

    /// The live save folder, for an operation that cannot work without one.
    pub fn required_save_root(&self) -> Result<&Path, AppError>
    {
        if let Some(root) = self.save_root.folder()?
        {
            return Ok(root);
        }
        let reason = if self.package_saves.is_some()
        {
            "could not find the game's save folder (the game may not have been launched yet); set save_root in the config or pass --save-root"
        }
        else
        {
            "no save rules resolved for this game; load its package or pass --save-root"
        };
        return Err(AppError::Usage(reason.to_string()));
    }

    /// Whether a package plugin, not declared name rules, says which files are
    /// this game's saves. Only a plugin can fail to say.
    pub(crate) fn is_decided_by_plugin(&self) -> bool
    {
        return self.package_saves.as_ref().is_some_and(|spec| {
            return !matches!(spec.strategy, Some(crate::game::SaveStrategy::RuleScan));
        });
    }
}
