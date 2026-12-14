//! A mod's captured versions: listing them and rolling a mod back, rebuilding the environment it changes.

use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, ModDetailsView, PendingConfirm, SanAndreasModUi,
};
use super::{read_active_profile, state_directory, safe_name, read_profile_json, environment_status, rebuild_environment, Path, ModRollbackReport, list_mod_versions, acquire_run_lock, restore_mod_version};

/// The status note a version rollback earns when the active profile's built
/// environment has to be rebuilt to match.
pub(in crate::ui::actions) fn rollback_environment_note(game_root: &std::path::Path, mod_id: &str) -> Option<String>
{
    let active = read_active_profile(game_root);
    if active.is_empty()
    {
        return None;
    }
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&active)));
    let member = read_profile_json(&profile_path)
        .map(|profile| profile.mods.iter().any(|entry| entry.id == mod_id))
        .unwrap_or(false);
    if !member
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || !environment_status(game_root, &active)
            .map(|status| status.built)
            .unwrap_or(false)
    {
        return None;
    }
    return Some(match rebuild_environment(game_root, &active)
    {
        Ok(report) => format!(
            "; environment rebuilt ({} overlay files)",
            report.stats.overlay_files
        ),
        Err(err) => format!("; environment not rebuilt: {err}"),
    });
}

impl SanAndreasModUi
{

    /// Show a mod version rollback and refresh its version list.
    pub(in crate::ui::actions) fn show_mod_version_restored(&mut self, game_root: &Path, mod_id: &str, report: &ModRollbackReport)
    {
        let mut status = format!(
            "rolled back {} to {}",
            report.mod_id, report.restored_key
        );
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        if let Some(details) = self.mod_info.as_mut()
            && details.id == mod_id
        {
            details.versions = list_mod_versions(game_root, mod_id).ok();
        }
        // A built environment for the active profile would still hold
        // the old files; rebuild it so the next launch is correct.
        if let Some(note) = rollback_environment_note(game_root, mod_id)
        {
            status.push_str(&note);
        }
        self.last_error = None;
        self.status = status;

    }
}

impl SanAndreasModUi
{

    /// Load one mod's captured rollback versions for the Versions tab.
    pub(in crate::ui) fn load_mod_versions(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        Self::store_mod_versions(self.mod_info.as_mut(), &game_root, mod_id);
    }

    /// Store the versions list on the open details view while it still shows
    /// `mod_id`; closing or switching the view is not overwritten.
    pub(in crate::ui::actions) fn store_mod_versions(details: Option<&mut ModDetailsView>, game_root: &Path, mod_id: &str)
    {
        let Some(details) = details else {
            return;
        };
        if details.id != mod_id
        {
            return;
        }
        details.versions = list_mod_versions(game_root, mod_id).ok();
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_rollback_mod(&mut self, mod_id: &str, key: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Roll back mod version".to_string(),
            message: format!(
                "Restore imported mod {mod_id} from captured version {key}? The current version is captured first, so this is reversible; an active profile environment is rebuilt."
            ),
            confirm_label: "Roll back".to_string(),
            action: ConfirmAction::RollbackMod {
                mod_id: mod_id.to_string(),
                key: key.to_string(),
            },
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn rollback_mod_now(&mut self, mod_id: &str, key: &str)
    {
        let game_root = self.game_root();
        // Only the restore runs under the run lock: rebuilding the environment
        // afterwards takes the lock itself, and was refused while this held it.
        let restored = {
            let _lock = match acquire_run_lock(&game_root)
            {
                Ok(lock) => lock,
                Err(err) =>
                {
                    self.record_error(err);
                    return;
                }
            };
            restore_mod_version(&game_root, mod_id, key)
        };
        match restored
        {
            Ok(report)=> self.show_mod_version_restored(&game_root, mod_id, &report),
            Err(err) => self.record_error(err),
        }
    }
}
