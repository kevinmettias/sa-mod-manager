//! GTA V hazards visible from a profile's content alone.

use super::{Path, AppError, indexed_mods, build_content_index, identity_mod_ids, ContentEntry, BTreeSet, is_deployed_by_run, layered_overlay_conflicts, ARCHIVE_SAMPLE_LIMIT};

/// GTA V hazards visible from content alone: replaced executables or the update
/// archive, and mod content whose ScriptHookV/dotnet loaders are missing.
pub(crate) fn collect_gta_v_warnings(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let identity = identity_mod_ids(&mods, game_root);
    let copying_providers = |entry: &ContentEntry| -> Vec<String> {
        entry
            .providers
            .iter()
            .filter(|id| !identity.contains(id.as_str()))
            .cloned()
            .collect()
    };
    let mut warnings = Vec::new();
    let mut commandline: Vec<String> = Vec::new();
    let mut asi_files = 0usize;
    let mut net_scripts = 0usize;
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        if target.ends_with(".asi")
        {
            asi_files = asi_files.saturating_add(1);
        }
        if target.ends_with(".net.dll")
        {
            net_scripts = net_scripts.saturating_add(1);
        }
        let providers = copying_providers(entry);
        if providers.is_empty()
        {
            continue;
        }
        match target.as_str()
        {
            "commandline.txt" => commandline.extend(providers),
            "gta5.exe" => warnings.push(format!(
                "{} replaces GTA5.exe; the run backs it up and cleanup restores it, but a version manager is safer for downgrades",
                providers.join(", ")
            )),
            "gta5_enhanced.exe" => warnings.push(format!(
                "{} replaces GTA5_Enhanced.exe; the run backs it up and cleanup restores it",
                providers.join(", ")
            )),
            "update/update.rpf" => warnings.push(format!(
                "{} replaces update/update.rpf wholesale; loose update/ overlays and other edits inside the archive will not merge",
                providers.join(", ")
            )),
            _ => {}
        }
    }
    let asi_loader = game_root.join("dinput8.dll").is_file() || game_root.join("version.dll").is_file();
    if asi_files > 0 && !asi_loader
    {
        warnings.push(format!(
            "this profile deploys {asi_files} .asi file(s) but no ASI loader (dinput8.dll or version.dll) is in the game root; ScriptHookV and .asi mods will not load"
        ));
    }
    if !commandline.is_empty()
    {
        commandline.sort();
        commandline.dedup();
        warnings.push(format!(
            "{} mod(s) provide commandline.txt ({}); only the last copied one is used and it overrides the launch flags this profile sets",
            commandline.len(),
            commandline.join(", ")
        ));
    }
    let targets: BTreeSet<String> = index
        .entries
        .iter()
        .map(|entry| entry.target.to_ascii_lowercase())
        .collect();
    // condition-shape: allow: the operands state one fact about the deployed mods and the game root; a predicate name would restate the conjunction
    if asi_files > 0
        // condition-operand: allow: the chain is one yes-or-no question about the game-root file this warning names
        && !game_root.join("ScriptHookV.dll").is_file()
        && !is_deployed_by_run(&targets, &[""], "ScriptHookV.dll")
    {
        warnings.push(
            "ScriptHookV.dll is missing; .asi mods and ScriptHookVDotNet scripts will not load"
                .to_string(),
        );
    }
    // condition-shape: allow: the operands state one fact about the deployed scripts and the game root; a predicate name would restate the conjunction
    if net_scripts > 0
        // condition-operand: allow: the chain is one yes-or-no question about the game-root file this warning names
        && !game_root.join("ScriptHookVDotNet.asi").is_file()
        && !is_deployed_by_run(&targets, &[""], "ScriptHookVDotNet.asi")
    {
        warnings.push(format!(
            "this profile deploys {net_scripts} ScriptHookVDotNet script(s) but ScriptHookVDotNet.asi is not in the game root; they will not load"
        ));
    }
    let layered = layered_overlay_conflicts(&targets);
    if !layered.is_empty()
    {
        let sample: Vec<String> = layered.iter().take(ARCHIVE_SAMPLE_LIMIT).cloned().collect();
        warnings.push(format!(
            "{} file(s) exist both in the base tree and under update/; the update/ overlay wins at runtime (examples: {})",
            layered.len(),
            sample.join(", ")
        ));
    }
    warnings.sort();
    warnings.dedup();
    return Ok(warnings);
}
