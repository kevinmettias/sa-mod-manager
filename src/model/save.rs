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
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct SaveSpec
{
    /// Save strategy this policy executes (declared in `saves.toml`);
    /// execution dispatches on it and reporting reads it.
    // strategy-selection: strategy
    pub(crate) strategy: Option<crate::game::SaveStrategy>,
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

impl SaveSpec
{
    /// Execute the resolved save strategy for a file-name decision. A spec
    /// with no resolved strategy recognizes nothing.
    pub(crate) fn matches_file_name(&self, name: &str) -> bool
    {
        return match self.strategy
        {
            Some(crate::game::SaveStrategy::RuleScan) => self.rule_scan_matches_file_name(name),
            Some(crate::game::SaveStrategy::Custom(_)) => false,
            None => false,
        };
    }

    /// Execute the resolved save strategy for a slot decision.
    pub(crate) fn slot_for_file_name(&self, name: &str) -> Option<u32>
    {
        return match self.strategy
        {
            Some(crate::game::SaveStrategy::RuleScan) => self.rule_scan_slot_for_file_name(name),
            Some(crate::game::SaveStrategy::Custom(_)) => None,
            None => None,
        };
    }

    /// Execute the resolved save strategy for a snapshot inclusion decision.
    pub(crate) fn matches_snapshot_pattern(&self, name: &str) -> bool
    {
        return match self.strategy
        {
            Some(crate::game::SaveStrategy::RuleScan) => self.rule_scan_matches_snapshot_pattern(name),
            Some(crate::game::SaveStrategy::Custom(_)) => false,
            None => false,
        };
    }

    /// Execute the resolved save strategy for a snapshot exclusion decision.
    pub(crate) fn is_snapshot_excluded(&self, name: &str) -> bool
    {
        return match self.strategy
        {
            Some(crate::game::SaveStrategy::RuleScan) => self.rule_scan_is_snapshot_excluded(name),
            Some(crate::game::SaveStrategy::Custom(_)) => false,
            None => false,
        };
    }

    /// Whether `name` is one of this game's save files under the rule-scan
    /// strategy.
    fn rule_scan_matches_file_name(&self, name: &str) -> bool
    {
        let lower = name.to_ascii_lowercase();
        if self.suffixes.iter().any(|suffix| lower.ends_with(suffix))
        {
            return true;
        }
        for prefix in &self.digit_prefixes
        {
            if let Some(rest) = lower.strip_prefix(prefix)
                && !rest.is_empty()
                && rest.chars().all(|character| character.is_ascii_digit())
            {
                return true;
            }
        }
        for (prefix, suffix) in &self.digit_prefix_suffixes
        {
            if let Some(rest) = lower
                .strip_prefix(prefix)
                .and_then(|rest| rest.strip_suffix(suffix))
                && !rest.is_empty()
                && rest.chars().all(|character| character.is_ascii_digit())
            {
                return true;
            }
        }
        return false;
    }

    /// The numeric slot a file name carries under this spec's digit rules.
    fn rule_scan_slot_for_file_name(&self, name: &str) -> Option<u32>
    {
        let lower = name.to_ascii_lowercase();
        for prefix in &self.digit_prefixes
        {
            if let Some(rest) = lower.strip_prefix(prefix)
                && !rest.is_empty()
                && rest.chars().all(|character| character.is_ascii_digit())
                && let Ok(slot) = rest.parse::<u32>()
            {
                return Some(slot);
            }
        }
        for (prefix, suffix) in &self.digit_prefix_suffixes
        {
            if let Some(rest) = lower
                .strip_prefix(prefix)
                .and_then(|rest| rest.strip_suffix(suffix))
                && !rest.is_empty()
                && rest.chars().all(|character| character.is_ascii_digit())
                && let Ok(slot) = rest.parse::<u32>()
            {
                return Some(slot);
            }
        }
        return None;
    }

    /// Whether a lowercased file name matches a single-wildcard snapshot pattern.
    fn rule_scan_matches_snapshot_pattern(&self, name: &str) -> bool
    {
        let lower = name.to_ascii_lowercase();
        for pattern in &self.snapshot_extra_patterns
        {
            if let Some((prefix, suffix)) = pattern.split_once('*')
            {
                if lower.len() >= prefix.len().saturating_add(suffix.len())
                    && lower.starts_with(prefix)
                    && lower.ends_with(suffix)
                {
                    return true;
                }
            }
            else if lower == *pattern
            {
                return true;
            }
        }
        return false;
    }

    /// Whether the snapshot rules explicitly exclude `name`.
    fn rule_scan_is_snapshot_excluded(&self, name: &str) -> bool
    {
        let lower = name.to_ascii_lowercase();
        if self
            .snapshot_exclude_files
            .iter()
            .any(|known| known.eq_ignore_ascii_case(&lower))
        {
            return true;
        }
        for pattern in &self.snapshot_exclude_patterns
        {
            if let Some((prefix, suffix)) = pattern.split_once('*')
            {
                if lower.len() >= prefix.len().saturating_add(suffix.len())
                    && lower.starts_with(prefix)
                    && lower.ends_with(suffix)
                {
                    return true;
                }
            }
            else if lower == *pattern
            {
                return true;
            }
        }
        return false;
    }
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
    pub(crate) fn matches_file_name(&self, name: &str) -> bool
    {
        return match self
        {
            SaveRules::Package(spec) => spec.matches_file_name(name),
        };
    }

    pub(crate) fn package_spec(&self) -> Option<&SaveSpec>
    {
        return match self
        {
            SaveRules::Package(spec) => Some(spec),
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
    pub(crate) save_root: Option<PathBuf>,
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
}
