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
    findings.extend(super::doctor_findings(
        "modloader_stale", // domain-vocabulary: allow: game-doctors plugin action id
        Path::new("."),
        serde_json::json!({
            "removed_profiles": prune.removed_profiles,
            "reset_active_profile": prune.reset_active_profile,
        }),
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
    let root = super::plugin_root(&[runtime_root, &layout.folder]);
    let response = super::invoke_game_doctors(
        "modloader_ini", // domain-vocabulary: allow: game-doctors plugin action id
        &root,
        serde_json::json!({
            "root": super::slash_path(&root),
            "modloader_folder": super::slash_path(&layout.folder), // domain-vocabulary: allow: game-doctors plugin payload key
            "config_file": super::slash_path(&ini_path),
            "asi_names": layout.asi_names,
            "runtime_root": super::slash_path(runtime_root),
            "ini_text": text,
            "manager_profile": manager_profile,
            "managed_profile": managed_profile,
        }),
    )
    .unwrap_or(serde_json::Value::Null);
    findings.extend(super::map_game_doctor_wire_findings(&response));
    return response.get("active").and_then(serde_json::Value::as_str).map(str::to_string);
}
