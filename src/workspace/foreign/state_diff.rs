//! Comparison of a foreign manager's installed file set with the files a profile's plan would write.

use crate::prelude::AppError;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use super::read_installed_ini;

/// Compare an `installed.ini` with the plan targets of a profile. `None` for
/// the plan (no profile given) reports every installed file as only-installed.
pub(crate) fn diff_foreign_state(
    installed_path: &Path,
    game_root: Option<&Path>,
    profile: Option<&str>,
) -> Result<ForeignStateDiff, AppError>
{
    let installed = read_installed_ini(installed_path)?;
    let installed_files: BTreeMap<String, String> = installed
        .iter()
        .flat_map(|installed| installed.files.iter())
        .map(|file| {
            let normalized = file.replace('\\', "/");
            (normalized.to_ascii_lowercase(), normalized)
        })
        .collect();
    let mut plan_targets: BTreeMap<String, String> = BTreeMap::new();
    if let (Some(game_root), Some(profile)) = (game_root, profile)
    {
        let mods = crate::workspace::compose::profile_mods(game_root, profile)?;
        let index = crate::planning::build_content_index(game_root, &mods);
        for entry in &index.entries
        {
            plan_targets.insert(entry.target.to_ascii_lowercase(), entry.target.clone());
        }
    }
    let only_installed = installed_files
        .iter()
        .filter(|(key, _)| !plan_targets.contains_key(*key))
        .map(|(_, display)| display.clone())
        .collect();
    let only_plan = plan_targets
        .iter()
        .filter(|(key, _)| !installed_files.contains_key(*key))
        .map(|(_, display)| display.clone())
        .collect();
    return Ok(ForeignStateDiff {
        profile: profile.unwrap_or_default().to_string(),
        installed_files: installed_files.len(),
        plan_targets: plan_targets.len(),
        only_installed,
        only_plan,
    });
}

/// Differences between a foreign manager's installed file set and what a
/// profile's plan would write: what a switch would drop and what it would add.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignStateDiff
{
    pub(crate) profile: String,
    pub(crate) installed_files: usize,
    pub(crate) plan_targets: usize,
    /// Installed by the other manager but not written by our plan.
    pub(crate) only_installed: Vec<String>,
    /// Written by our plan but not installed by the other manager.
    pub(crate) only_plan: Vec<String>,
}
