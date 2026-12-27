//! The on-disk JSON shape of the user config file.

use super::{Serialize, Deserialize, BTreeMap};

#[derive(Serialize, Deserialize, Default)]
pub(super) struct SettingsFile
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) game_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mod_roots: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) package_roots: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) seven_zip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) readme_auto_confidence: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) readme_review_confidence: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pending_run_watch_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) modloader_order_prefix: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) component_rules: Vec<ComponentRuleFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) context_rules: Vec<ContextRuleFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) infrastructure_checks: Vec<InfrastructureCheckFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) default_launch_args: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) default_launch_environment: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) log_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) default_profile: Option<String>,
    #[serde(flatten)]
    pub(super) save: SaveDefaultsFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) dependency_catalog: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) compatibility_rules: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) launcher: Option<String>,
    #[serde(flatten)]
    pub(super) update: UpdateDefaultsFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) state_backup_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) state_backup_keep: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) allow_cloud_saves: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) hosted_metadata_on_import: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) environment_trash_keep: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) vfs_provider_sha256: Option<String>,
}

/// The save-policy keys of the config file. `flatten` keeps the on-disk shape
/// (`save_root`, `save_backup_mode`, ...) while the Rust type groups them.
#[derive(Serialize, Deserialize, Default)]
pub(super) struct SaveDefaultsFile
{
    #[serde(default, rename = "save_root", skip_serializing_if = "Option::is_none")]
    pub(super) root: Option<String>,
    #[serde(default, rename = "save_backup_mode", skip_serializing_if = "Option::is_none")]
    pub(super) backup_mode: Option<String>,
    #[serde(default, rename = "save_backup_dir", skip_serializing_if = "Option::is_none")]
    pub(super) backup_dir: Option<String>,
    #[serde(default, rename = "save_retention", skip_serializing_if = "Option::is_none")]
    pub(super) retention: Option<usize>,
    #[serde(default, rename = "save_auto_recover", skip_serializing_if = "Option::is_none")]
    pub(super) auto_recover: Option<bool>,
}

/// The update-check keys of the config file, flattened to keep the on-disk shape.
#[derive(Serialize, Deserialize, Default)]
pub(super) struct UpdateDefaultsFile
{
    #[serde(default, rename = "update_check_scope", skip_serializing_if = "Option::is_none")]
    pub(super) scope: Option<String>,
    #[serde(default, rename = "update_check_on_start", skip_serializing_if = "Option::is_none")]
    pub(super) on_start: Option<bool>,
    #[serde(default, rename = "update_check_interval_minutes", skip_serializing_if = "Option::is_none")]
    pub(super) interval_minutes: Option<u64>,
    #[serde(default, rename = "update_stop_on_error", skip_serializing_if = "Option::is_none")]
    pub(super) stop_on_error: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct InfrastructureCheckFile
{
    pub(super) label: String,
    pub(super) path: String,
}

#[derive(Serialize, Deserialize)]
pub(super) struct ComponentRuleFile
{
    pub(super) component: String,
    #[serde(default)]
    pub(super) contains: Vec<String>,
    #[serde(default)]
    pub(super) prefixes: Vec<String>,
    #[serde(default)]
    pub(super) suffixes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct ContextRuleFile
{
    #[serde(default)]
    pub(super) aliases: Vec<String>,
    pub(super) hint: String,
}
