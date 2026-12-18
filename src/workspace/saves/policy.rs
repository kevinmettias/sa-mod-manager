//! The save backup policy: CLI, profile and config layers resolved field by field, and the profile-level policy a user stores.

use super::{Deserialize, SaveBackupMode, SaveRules, PathBuf, Path, ResolvedSavePolicy, discover_install_at, profile_variant, state_directory, discover_save_root_for_variant, read_profile_json, SavePolicy, AppError, load_profile_for_edit, write_profile_json};

/// Snapshot retention defaults to ten and is bounded at one hundred.
pub(super) const DEFAULT_SNAPSHOT_RETENTION: usize = 10;

pub(super) const MAX_SNAPSHOT_RETENTION: usize = 100;

/// Per-run overrides supplied by CLI flags.
#[derive(Clone, Debug, Default)]
pub(crate) struct SavePolicyOverrides
{
    pub(crate) mode: Option<SaveBackupMode>,
    pub(crate) save_root: Option<PathBuf>,
    pub(crate) backup_dir: Option<PathBuf>,
    pub(crate) retention: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct SavePolicyFile
{
    pub(super) mode: Option<SaveBackupMode>,
    pub(super) save_root: Option<PathBuf>,
    pub(super) backup_dir: Option<PathBuf>,
    pub(super) retention: Option<usize>,
}

/// Resolve the effective policy field by field: CLI > profile > config > default.
pub(crate) fn resolve_save_policy(
    game_root: &Path,
    profile_name: &str,
    overrides: &SavePolicyOverrides,
) -> ResolvedSavePolicy
{
    let mut policy = crate::settings::configured_save_policy();
    if let Some(file) = profile_save_policy(game_root, profile_name)
    {
        apply_policy_file(&mut policy, &file);
    }
    if let Some(mode) = overrides.mode
    {
        policy.mode = mode;
    }
    if let Some(root) = &overrides.save_root
    {
        policy.save_root = Some(root.clone());
    }
    if let Some(dir) = &overrides.backup_dir
    {
        policy.backup_dir = Some(dir.clone());
    }
    if let Some(retention) = overrides.retention
    {
        policy.retention = Some(retention);
    }
    let install = discover_install_at(game_root);
    let adapter = install.as_ref().map(|install| install.adapter);
    let package_saves = if adapter.is_none()
    {
        crate::game::external_save_spec_for_root(game_root)
    }
    else
    {
        None
    };
    let package_rules = package_saves.clone().map(SaveRules::Package);
    // An EFLC-bound profile prefers the standalone EFLC save folder. With no
    // variant chosen, an install that has only one is that variant: a GTA V
    // Enhanced install keeps its saves apart from the legacy edition's.
    let variant = crate::settings::selected_variant()
        .map(str::to_string)
        .or_else(|| profile_variant(game_root, profile_name).ok().flatten())
        .or_else(|| {
            let install = install.as_ref()?;
            return match install.variants.as_slice()
            {
                [only] => Some(only.id.clone()),
                _ => None,
            };
        });
    // A typed relative folder is the one it names now: a snapshot records the
    // save folder it read, and a restore read it again from anywhere.
    let backup_dir = crate::reporting::absolute_path(
        policy
            .backup_dir
            .clone()
            .unwrap_or_else(|| state_directory(game_root).join("save-backups")),
    );
    let retention = policy
        .retention
        .unwrap_or(DEFAULT_SNAPSHOT_RETENTION)
        .clamp(1, MAX_SNAPSHOT_RETENTION);
    return ResolvedSavePolicy {
        adapter,
        package_saves,
        mode: policy.mode,
        save_root: policy
            .save_root
            .clone()
            .map(crate::reporting::absolute_path)
            .or_else(|| {
                if adapter.is_some()
                {
                    return discover_save_root_for_variant(adapter, variant.as_deref(), None).ok();
                }
                if let Some(rules) = &package_rules
                {
                    return crate::workspace::discover_save_root_for_rules(rules, None).ok();
                }
                return discover_save_root_for_variant(adapter, variant.as_deref(), None).ok();
            }),
        backup_dir,
        retention,
    };
}

pub(super) fn profile_save_policy(game_root: &Path, profile_name: &str) -> Option<SavePolicyFile>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path).ok()?;
    let value = profile.extra.get("save_policy")?;
    return serde_json::from_value(value.clone()).ok();
}

pub(super) fn apply_policy_file(policy: &mut SavePolicy, file: &SavePolicyFile)
{
    if let Some(mode) = file.mode
    {
        policy.mode = mode;
    }
    if file.save_root.is_some()
    {
        policy.save_root = file.save_root.clone();
    }
    if file.backup_dir.is_some()
    {
        policy.backup_dir = file.backup_dir.clone();
    }
    if let Some(retention) = file.retention
    {
        policy.retention = Some(retention);
    }
}

/// Persist a profile-level save policy (stored in the profile's `extra` map).
/// `None` fields fall back to the global config/defaults.
pub(crate) fn set_profile_save_policy(
    game_root: &Path,
    profile_name: &str,
    policy: &SavePolicyOverrides,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if policy.mode.is_none()
        && policy.save_root.is_none()
        && policy.backup_dir.is_none()
        && policy.retention.is_none()
    {
        profile.extra.remove("save_policy");
        return write_profile_json(game_root, &profile);
    }
    let mut policy_fields = serde_json::Map::new();
    if let Some(mode) = policy.mode
    {
        policy_fields.insert(
            "mode".to_string(),
            serde_json::Value::String(mode.label().to_string()),
        );
    }
    // Stored as the folders they name now: runs read them from any working
    // folder, where a relative one names another.
    if let Some(root) = &policy.save_root
    {
        policy_fields.insert(
            "save_root".to_string(),
            serde_json::Value::String(crate::reporting::absolute_path(root.clone()).display().to_string()),
        );
    }
    if let Some(dir) = &policy.backup_dir
    {
        policy_fields.insert(
            "backup_dir".to_string(),
            serde_json::Value::String(crate::reporting::absolute_path(dir.clone()).display().to_string()),
        );
    }
    if let Some(retention) = policy.retention
    {
        policy_fields.insert(
            "retention".to_string(),
            serde_json::Value::Number(retention.into()),
        );
    }
    profile
        .extra
        .insert("save_policy".to_string(), serde_json::Value::Object(policy_fields));
    return write_profile_json(game_root, &profile);
}
