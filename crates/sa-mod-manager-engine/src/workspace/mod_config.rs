use crate::prelude::*;

mod stored_options;
mod generated_json;
mod merge;
mod root_matching;
mod split_root_settings;
mod review;
mod unplanned_payloads;
mod readme_constraints;
mod install_root_edits;

pub(crate) use self::stored_options::apply_stored_includes;
pub(super) use self::generated_json::install_root_target;
use self::generated_json::{
    write_mod_config_generated_roots, write_mod_config_header, write_mod_config_install_roots,
    write_mod_config_manual_payloads, write_mod_config_notes, write_mod_config_options,
    write_mod_config_package_metadata, write_mod_config_readme_conflicts, write_mod_config_readme_order,
};
use self::merge::merged_config_text;
pub(crate) use self::merge::merge_restored_mod_config;
use self::root_matching::{
    SplitRootLookup, enclosing_split_root, is_planner_root, is_same_install_root, planner_root_per_source,
    renamed_wrapper_root, root_map, root_source_key, root_text,
};
pub(super) use self::split_root_settings::carry_split_root_settings;
pub use self::review::set_mod_config_review;
pub(crate) use self::unplanned_payloads::manual_payloads_not_planned;
pub(crate) use self::readme_constraints::{readme_conflict_entries, readme_order_entries};
pub use self::install_root_edits::{append_mod_config_install_root, update_mod_config_install_root};

pub fn write_mod_config_json(
    report: &PackageReport,
    plan: &InstallPlan,
) -> Result<(), AppError>
{
    return write_mod_config_json_with_source_mode(report, plan, None, RootRefresh::Keep);
}

/// `refresh_roots` re-applies the planner's targets/kinds even to roots that do
/// not match the recorded planner snapshot (including files written before the
/// snapshot existed). It is the explicit opt-in for adopting corrected routing;
/// enabled/optional/notes are still preserved.
pub fn write_mod_config_json_with_source_mode(
    report: &PackageReport,
    plan: &InstallPlan,
    source_root: Option<&Path>,
    refresh_roots: RootRefresh,
) -> Result<(), AppError>
{
    let refresh_mode = refresh_roots;
    ensure_state(&plan.game_root)?;
    before_game_state_write(
        &plan.game_root,
        &format!("mod-config:{}", plan.package_id),
        StateWriteKind::Routine,
    )?;
    let dir = state_directory(&plan.game_root)
        .join("mods")
        .join(&plan.package_id);
    fs::create_dir_all(&dir)?;
    let config_path = dir.join("mod.json");
    let mut file: Vec<u8> = Vec::new();

    write_mod_config_header(&mut file, report, plan, source_root)?;
    write_mod_config_install_roots(&mut file, plan)?;
    writeln!(file, "  ],")?;
    // Snapshot of what the planner generated, so a later import can tell a
    // planner-owned root from a hand-edited one and refresh only the former.
    write_mod_config_generated_roots(&mut file, plan)?;
    write_mod_config_manual_payloads(&mut file, report, plan)?;
    write_mod_config_package_metadata(&mut file, report)?;
    write_mod_config_options(&mut file, report, plan)?;
    write_mod_config_readme_order(&mut file, report)?;
    write_mod_config_readme_conflicts(&mut file, report)?;
    write_mod_config_notes(&mut file, report)?;
    writeln!(file, "  ]")?;
    writeln!(file, "}}")?;
    let text = String::from_utf8(file)
        .map_err(|err| AppError::Tool(format!("mod json is not valid UTF-8: {err}")))?;
    let generated: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Tool(format!("generated mod json is invalid: {err}")))?;
    // Read as every mod.json reader does: one saved with a byte-order mark
    // read as no config here, and the new one replaced the user's fields.
    let existing = read_capped(&config_path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .and_then(|existing| serde_json::from_str::<serde_json::Value>(&existing).ok());
    let (final_text, splits) = match existing
    {
        Some(existing) => merged_config_text(&existing, generated, refresh_mode)?,
        None => (text, Vec::new()),
    };
    write_text_atomic(&config_path, &format!("{final_text}\n"))?;
    if !splits.is_empty()
        && let Err(err) = carry_split_root_settings(&plan.game_root, &plan.package_id, &splits)
    {
        log_warn!(
            "could not carry profile root settings to the parts of {}'s split roots: {err}",
            plan.package_id
        );
    }

    crate::progressln!("mod json: {}", config_path.display());
    return Ok(());
}

#[cfg(test)]
mod tests;
