//! Findings from modloader.ini: the activated profile and stale manager profile
//! sections, classified by the extracted game-doctor crate.

use super::{
    Path, Finding, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES,
    read_active_profile, modloader_managed_profile_name,
};

/// Stale `[Profiles.SAMM_*]` sections for profiles that no longer exist.
pub(super) fn collect_modloader_stale_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(prune) = super::super::modloader_cleanup::prune_stale_managed_profiles(game_root) else
    {
        return;
    };
    let input = sa_mod_manager_game_doctors::StalePruneInput {
        removed_profiles: prune.removed_profiles,
        reset_active_profile: prune.reset_active_profile,
    };
    findings.extend(super::map_game_doctor_findings(
        sa_mod_manager_game_doctors::collect_modloader_stale_findings(&input),
    ));
}

pub(super) fn collect_modloader_ini_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
) -> Option<String>
{
    let Some(layout) = crate::workspace::modloader_layout(runtime_root) else
    {
        return None;
    };
    let Some(ini_path) = layout.config_file.clone() else
    {
        return None;
    };
    let text = read_text_any_encoding_capped(&ini_path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .map(|(text, _encoding)| text);
    let manager_profile = read_active_profile(game_root);
    let managed_profile = modloader_managed_profile_name(&manager_profile);
    let context = sa_mod_manager_game_doctors::ModloaderIniContext {
        modloader_folder: &layout.folder,
        config_file: &ini_path,
        asi_names: &layout.asi_names,
        runtime_root,
        ini_text: text.as_deref(),
        manager_profile: &manager_profile,
        managed_profile: &managed_profile,
    };
    let (raw, active) =
        sa_mod_manager_game_doctors::collect_modloader_ini_findings(&context);
    findings.extend(super::map_game_doctor_findings(raw));
    return active;
}
