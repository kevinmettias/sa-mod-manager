//! Switching on the profile mods a foreign manager records as installed, with ambiguous names reported.

use crate::prelude::{
    AppError, DryRun, load_profile_for_edit, read_mod_config_json, write_profile_json,
};
use crate::workspace::{MatchableMod, match_mods, matchable_for};
use serde::Serialize;
use std::path::Path;
use super::read_installed_ini;

/// Activate the profile's mods that a foreign manager records as installed, so
/// switching managers carries which mods the player had turned on (names match
/// like every other rule token: id, display name, metadata).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignActivationReport
{
    pub(crate) profile: String,
    pub(crate) foreign_mods: usize,
    pub(crate) matched: Vec<String>,
    pub(crate) unmatched: Vec<String>,
    pub(crate) activated: usize,
    pub(crate) already_enabled: usize,
    pub(crate) applied: bool,
}

pub(crate) fn activate_profile_from_foreign(
    game_root: &Path,
    profile_name: &str,
    installed_path: &Path,
    apply: DryRun,
) -> Result<ForeignActivationReport, AppError>
{
    let apply = !apply.is_check();
    let foreign_mods = read_installed_ini(installed_path)?;
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let matchable: Vec<MatchableMod> = profile
        .mods
        .iter()
        .map(|entry| {
            let config = read_mod_config_json(&entry.config).ok();
            return matchable_for(&entry.id, config.as_ref());
        })
        .collect();
    let mut matched = Vec::new();
    let mut unmatched = Vec::new();
    let mut activated: usize = 0;
    let mut already_enabled: usize = 0;
    for foreign in &foreign_mods
    {
        let token = foreign
            .name
            .clone()
            .unwrap_or_else(|| foreign.section.clone());
        let ids = match_mods(&matchable, &token);
        if ids.is_empty()
        {
            unmatched.push(format!("{token} [{}]", foreign.section));
            continue;
        }
        // A name that fits several mods is a fragment the list does not
        // settle; switching all of them on would enable mods the foreign
        // manager never had, so it is reported, as a load-order import does.
        if ids.len() > 1
        {
            unmatched.push(format!(
                "{token} [{}] (ambiguous: {})",
                foreign.section,
                ids.join(", ")
            ));
            continue;
        }
        for id in ids
        {
            if !matched.contains(&id)
            {
                matched.push(id.clone());
            }
            let Some(target) = profile.mods.iter_mut().find(|entry| entry.id == id) else {
                continue;
            };
            if target.enabled
            {
                already_enabled = already_enabled.saturating_add(1);
                continue;
            }
            target.enabled = true;
            activated = activated.saturating_add(1);
        }
    }
    if apply && activated > 0
    {
        write_profile_json(game_root, &profile)?;
    }
    return Ok(ForeignActivationReport {
        profile: profile_name.to_string(),
        foreign_mods: foreign_mods.len(),
        matched,
        unmatched,
        activated,
        already_enabled,
        applied: apply && activated > 0,
    });
}
