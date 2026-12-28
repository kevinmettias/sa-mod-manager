//! Applies the rule fixes a profile can express safely and records them in provenance.

use super::{Path, AppError, check_profile_compat, state_directory, read_profile_json, read_priority_overrides, folders_named_by, write_priority_overrides, write_profile_json_file, fs, unix_now, Write};
use crate::model::CompatRuleFixKind;

/// What the rules ask of a profile and it does not have yet, ready to be written.
struct CompatFixes
{
    /// One line for each.
    fixed: Vec<String>,
    path: std::path::PathBuf,
    profile: crate::prelude::ProfileJson,
    /// The priorities of the loader's folders with those that the rules ask for.
    overrides: std::collections::BTreeMap<String, i32>,
}

/// Every rule fix that can be expressed safely in the profile: `ignore_file` entries
/// for its `ignore_files` list, which is written into the config of the game's
/// priority loader on the next run, and the order of two folders of that loader.
fn compat_fixes(game_root: &Path, profile_name: &str) -> Result<CompatFixes, AppError>
{
    let findings = check_profile_compat(game_root, profile_name)?;
    let mut fixed = Vec::new();
    let state = state_directory(game_root);
    let path = state.join("profiles").join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    let mut overrides = read_priority_overrides(&state, profile_name);
    for finding in &findings
    {
        let Some(fix) = &finding.fix else {
            continue;
        };
        if fix.kind == CompatRuleFixKind::PriorityAbove
        {
            let (Some(above), Some(below)) = (fix.above.as_deref(), fix.below.as_deref()) else {
                continue;
            };
            // The rule finds its folders by a fragment of their name. Pinned
            // under the fragment, which names no folder, the fix never applied.
            let Some(priorities) = super::super::super::loader_priority::profile_folder_loader_priorities(game_root, profile_name)
            else
            {
                continue;
            };
            let highest = crate::planning::LoaderRules::of_game(game_root).scale().limit;
            let before = overrides.clone();
            for (folder, _) in folders_named_by(&priorities, above)
            {
                super::super::super::loader_priority::set_folder_priority(&mut overrides, &folder, Some(highest));
            }
            for (folder, _) in folders_named_by(&priorities, below)
            {
                super::super::super::loader_priority::set_folder_priority(&mut overrides, &folder, Some(1));
            }
            if overrides != before
            {
                fixed.push(format!("priority {above} above {below} ({})", finding.rule));
            }
            continue;
        }
        if fix.kind != CompatRuleFixKind::IgnoreFile
        {
            continue;
        }
        let Some(file) = &fix.file else {
            continue;
        };
        let entry = profile
            .extra
            .entry("ignore_files".to_string())
            .or_insert_with(|| serde_json::Value::Array(Vec::new()));
        let Some(items) = entry.as_array_mut() else {
            continue;
        };
        let present = items
            .iter()
            .filter_map(serde_json::Value::as_str)
            .any(|value| value.eq_ignore_ascii_case(file));
        if !present
        {
            items.push(serde_json::Value::String(file.clone()));
            fixed.push(format!("ignore {file} ({})", finding.rule));
        }
    }
    return Ok(CompatFixes { fixed, path, profile, overrides });
}

/// What [`apply_compat_fixes`] would change now, one line for each.
pub fn waiting_compat_fixes(game_root: &Path, profile_name: &str) -> Result<Vec<String>, AppError>
{
    return Ok(compat_fixes(game_root, profile_name)?.fixed);
}

/// Write what the rules ask of the profile. Tells what was changed.
pub fn apply_compat_fixes(game_root: &Path, profile_name: &str) -> Result<Vec<String>, AppError>
{
    let fixes = compat_fixes(game_root, profile_name)?;
    if fixes.fixed.is_empty()
    {
        return Ok(fixes.fixed);
    }
    let state = state_directory(game_root);
    if fixes.overrides != read_priority_overrides(&state, profile_name)
    {
        write_priority_overrides(&state, profile_name, &fixes.overrides)?;
    }
    write_profile_json_file(&fixes.path, game_root, &fixes.profile)?;
    record_fix(game_root, profile_name, &fixes.fixed)?;
    return Ok(fixes.fixed);
}

pub(in crate::workspace::compat) fn record_fix(game_root: &Path, profile_name: &str, fixed: &[String]) -> Result<(), AppError>
{
    let provenance = state_directory(game_root).join("provenance");
    fs::create_dir_all(&provenance)?;
    let record = serde_json::json!({
        "version": 1,
        "profile": profile_name,
        "fixes": fixed,
        "applied_unix": unix_now(),
    });
    let line = serde_json::to_string(&record)
        .map_err(|err| AppError::Tool(format!("serialize compat fix: {err}")))?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(provenance.join("fixes.jsonl"))?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    return Ok(());
}
