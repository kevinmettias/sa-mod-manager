//! Save policy, save-session recovery, cloud-save permission, control-state snapshots and environment-trash retention.

use super::{settings, SavePolicy};

/// Whether the UI recovers an interrupted managed save session on startup.
pub fn is_save_auto_recover() -> bool
{
    return settings().save.auto_recover;
}

pub fn state_backup_mode() -> &'static str
{
    return settings().state_backup_mode.as_str();
}

pub fn state_backup_keep() -> usize
{
    return settings().state_backup_keep;
}

pub fn is_cloud_saves_allowed() -> bool
{
    return settings().allow_cloud_saves;
}

/// How many previous copy-on-write environments remain restorable in trash.
pub fn environment_trash_keep() -> usize
{
    return settings().environment_trash_keep;
}

/// The configured default save policy. Profiles and CLI flags override fields;
/// this is the fallback layer.
pub fn configured_save_policy() -> SavePolicy
{
    let settings = settings();
    return SavePolicy {
        mode: settings.save.backup_mode,
        save_root: settings.save.root.clone(),
        backup_dir: settings.save.backup_dir.clone(),
        retention: Some(settings.save.retention),
    };
}
