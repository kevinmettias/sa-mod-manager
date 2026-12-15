//! GTA IV hazards visible from a profile's content alone.

use super::{Path, AppError, indexed_mods, build_content_index, identity_mod_ids, ContentEntry, BTreeSet, is_deployed_by_run, layered_overlay_conflicts, ARCHIVE_SAMPLE_LIMIT};

pub(crate) fn collect_gta_iv_warnings(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    // Adopted mods point at the live game folders; their files already are the
    // destination, so they never copy and cannot "replace" anything in a run.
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
    let mut plugin_files = 0usize;
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        if target.starts_with("plugins/")
        {
            plugin_files = plugin_files.saturating_add(1);
        }
        let providers = copying_providers(entry);
        if providers.is_empty()
        {
            continue;
        }
        match target.as_str()
        {
            "commandline.txt" => commandline.extend(providers),
            "gtaiv.exe" => warnings.push(format!(
                "{} replaces GTAIV.exe; the run backs it up and cleanup restores it, but a version manager is safer for downgrades",
                providers.join(", ")
            )),
            "update/update.rpf" => warnings.push(format!(
                "{} replaces update/update.rpf wholesale; loose update/ overlays (FusionFix etc.) and other mods' edits inside the archive will not merge",
                providers.join(", ")
            )),
            _ => {}
        }
    }
    let targets: BTreeSet<String> = index
        .entries
        .iter()
        .map(|entry| entry.target.to_ascii_lowercase())
        .collect();
    // ASI plugins load only through a proxy loader at the game root. A loader
    // the profile itself deploys is there while the game runs.
    let loader_present = |names: &[&str]| {
        names.iter().any(|name| {
            game_root.join(name).is_file()
                || game_root
                    .join("plugins")
                    .join(name)
                    .is_file()
                || is_deployed_by_run(&targets, &["", "plugins"], name)
        })
    };
    if plugin_files > 0 && !loader_present(&["dinput8.dll", "dsound.dll"])
    {
        warnings.push(format!(
            "this profile deploys {plugin_files} file(s) under plugins/ but no ASI loader (dinput8.dll or dsound.dll) is in the game root; none will load"
        ));
    }
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if game_root.join("dinput8.dll").is_file() && game_root.join("dsound.dll").is_file()
    {
        warnings.push(
            "both dinput8.dll and dsound.dll ASI loaders are present; plugins can load twice — keep only one"
                .to_string(),
        );
    }
    // ScriptHookDotNet scripts load only through their loader pair.
    let net_scripts = index
        .entries
        .iter()
        .filter(|entry| entry.target.to_ascii_lowercase().ends_with(".net.dll"))
        .count();
    if net_scripts > 0 && !loader_present(&["ScriptHookDotNet.asi"])
    {
        warnings.push(format!(
            "this profile deploys {net_scripts} ScriptHookDotNet script(s) but ScriptHookDotNet.asi is not in plugins/ or the game root; they will not load"
        ));
    }
    else if net_scripts > 0 && !loader_present(&["ScriptHook.dll"])
    {
        warnings.push(
            "ScriptHook.dll is missing; ScriptHookDotNet scripts will not load".to_string(),
        );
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
    // CE loads update/ over the base tree, so a base copy of an update/ path is
    // dead weight at best and usually a stale duplicate.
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
