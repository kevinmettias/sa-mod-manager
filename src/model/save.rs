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
        // dispatch-table: allow: persisted save backup mode vocabulary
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

/// Where a package's game keeps its saves and which files are saves, declared
/// by the `saves` capability. Matching rules the host understands: a suffix
/// list (`.sv7`) and prefix-plus-digits names (`slot7`, like `sgta5` saves).
///
/// The spec does not say itself whether a file is a save: its strategy may
/// leave that to a package plugin. `capabilities::SaveMatcher` resolves the
/// strategy and answers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct SaveSpec
{
    /// Save strategy this policy executes (declared in `saves.toml`);
    /// execution dispatches on it and reporting reads it.
    // strategy-selection: strategy
    pub(crate) strategy: Option<crate::game::SaveStrategy>,
    /// The plugin that executes a custom strategy, from the package these rules
    /// were resolved for. Another package may use the same strategy id for a
    /// plugin of its own.
    pub(crate) strategy_plugin: Option<crate::capabilities::package_store::ExternalPluginSpec>,
    pub(crate) documents_folders: Vec<Vec<String>>,
    /// Documents-relative folders that belong to one variant alone, searched
    /// first for that variant and never for another.
    pub(crate) variant_documents_folders: Vec<(String, Vec<Vec<String>>)>,
    pub(crate) local_app_data_folder: Option<Vec<String>>,
    pub(crate) steam_app_id: Option<String>,
    pub(crate) suffixes: Vec<String>,
    pub(crate) digit_prefixes: Vec<String>,
    /// Prefix and trailing suffix around a numeric slot (`gtasasf` + `.b`).
    pub(crate) digit_prefix_suffixes: Vec<(String, String)>,
    pub(crate) snapshot_extra_files: Vec<String>,
    /// Single-segment file name patterns with one `*` wildcard
    /// (`gta_sa*.set`).
    pub(crate) snapshot_extra_patterns: Vec<String>,
    /// Directory segment names whose whole subtree a snapshot keeps
    /// (`profiles` keeps `Profiles/<id>/...`).
    pub(crate) snapshot_directories: Vec<String>,
    /// File names a snapshot never includes, even when a broader rule matches.
    pub(crate) snapshot_exclude_files: Vec<String>,
    /// Single-segment file name patterns a snapshot never includes.
    pub(crate) snapshot_exclude_patterns: Vec<String>,
    /// Game-tree-relative folders where the game or its script runtime writes
    /// player data during play; an environment rebuild carries them forward.
    pub(crate) game_tree_user_data_folders: Vec<String>,
    pub(crate) recursive: bool,
}

/// Save rules for an operation: the resolved package's declared save
/// specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SaveRules
{
    Package(SaveSpec),
}

impl SaveRules
{
    pub(crate) fn package_spec(&self) -> Option<&SaveSpec>
    {
        return match self
        {
            SaveRules::Package(spec) => Some(spec),
        };
    }
}

/// What looking for a game's live save folder came to.
///
/// A folder that could not be looked up is kept apart from one that is not
/// there yet: a game that never saved has nothing to protect, while saves
/// nobody could locate would be played on unprotected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SaveRootLookup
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
    pub(crate) fn folder(&self) -> Result<Option<&Path>, AppError>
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
    pub(crate) fn as_ref(&self) -> Option<&PathBuf>
    {
        return match self
        {
            Self::Found(root) => Some(root),
            Self::Missing | Self::Failed(_) => None,
        };
    }

    /// Why the folder could not be looked up, when that is what happened.
    pub(crate) fn failure(&self) -> Option<&str>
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
pub(crate) struct ResolvedSavePolicy
{
    pub(crate) adapter: Option<GameId>,
    pub(crate) package_saves: Option<SaveSpec>,
    pub(crate) mode: SaveBackupMode,
    pub(crate) save_root: SaveRootLookup,
    pub(crate) backup_dir: PathBuf,
    pub(crate) retention: usize,
}

impl ResolvedSavePolicy
{
    /// The save rules this policy names: the loaded package's saves
    /// specification, when one is loaded.
    pub(crate) fn save_rules(&self) -> Option<SaveRules>
    {
        let spec = self.package_saves.as_ref()?;
        return Some(SaveRules::Package(spec.clone()));
    }

    /// The live save folder, for an operation that cannot work without one.
    pub(crate) fn required_save_root(&self) -> Result<&Path, AppError>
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
