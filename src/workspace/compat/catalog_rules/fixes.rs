//! Applies the rule fixes a profile can express safely and records them in provenance.

use super::{Path, AppError, check_profile_compat, state_directory, read_profile_json, read_modloader_overrides, folders_named_by, write_modloader_overrides, write_profile_json_file, fs, unix_now, Write};
use crate::model::CompatRuleFixKind;

/// ModLoader's highest priority number.
pub(in crate::workspace::compat) const MAX_MODLOADER_PRIORITY: i32 = 100;

/// Apply every rule fix that can be expressed safely in the profile: currently
/// `ignore_file` entries land in the profile's `ignore_files` list, which is
/// rendered into ModLoader's `IgnoreFiles` on the next run.
pub(crate) fn apply_compat_fixes(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let findings = check_profile_compat(game_root, profile_name)?;
    let mut fixed = Vec::new();
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut changed = false;
    let mut profile = read_profile_json(&path)?;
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
            let Some(priorities) = super::super::super::modloader_priority::profile_modloader_priorities(game_root, profile_name)
            else
            {
                continue;
            };
            let state = state_directory(game_root);
            let mut overrides = read_modloader_overrides(&state, profile_name);
            for (folder, _) in folders_named_by(&priorities, above)
            {
                super::super::super::modloader_priority::set_folder_priority(&mut overrides, &folder, Some(MAX_MODLOADER_PRIORITY));
            }
            for (folder, _) in folders_named_by(&priorities, below)
            {
                super::super::super::modloader_priority::set_folder_priority(&mut overrides, &folder, Some(1));
            }
            write_modloader_overrides(&state, profile_name, &overrides)?;
            fixed.push(format!(
                "priority {above} above {below} ({})",
                finding.rule
            ));
            changed = true;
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
            changed = true;
        }
    }
    if changed
    {
        write_profile_json_file(&path, game_root, &profile)?;
        record_fix(game_root, profile_name, &fixed)?;
    }
    return Ok(fixed);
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
