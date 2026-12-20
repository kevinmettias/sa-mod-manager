//! Saints Row hazards visible from a profile's content alone.

use super::{Path, AppError, indexed_mods, build_content_index, identity_mod_ids, ContentEntry, discover_install_at, ARCHIVE_SAMPLE_LIMIT};

/// Saints Row hazards visible from content alone: SR2 `Mods/` content that
/// Juiced is not installed to load, and wholesale vanilla `.vpp_pc` replacements
/// (huge backups, all-or-nothing changes).
pub(crate) fn collect_saints_row_warnings(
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
    let mut mods_files = 0usize;
    let mut archives: Vec<String> = Vec::new();
    let mut display_ini: Vec<String> = Vec::new();
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        if target.starts_with("mods/")
        {
            // Identity (adopted) Mods content also needs Juiced to load, so the
            // Juiced check counts every provider, not just copying ones.
            mods_files = mods_files.saturating_add(1);
        }
        let providers = copying_providers(entry);
        if providers.is_empty()
        {
            continue;
        }
        if target.ends_with(".vpp_pc")
        {
            // Root archives (SR2) and nested ones (SR3 packfiles/pc, Remastered
            // cache/) are all wholesale replacements.
            archives.push(entry.target.clone());
        }
        if target == "display.ini"
        {
            display_ini.extend(providers);
        }
    }
    let juiced = game_root.join("Juiced").is_dir()
        || game_root.join("JuicedPatch.exe").is_file()
        || game_root.join("JuicedSteamXDel.bat").is_file();
    let requires_patcher = discover_install_at(game_root)
        .map(|install| {
            crate::game::adapter_for_game_id(&install.adapter)
                .is_some_and(|adapter| adapter.has_patcher_requirement())
        })
        .unwrap_or(false);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if requires_patcher && mods_files > 0 && !juiced
    {
        warnings.push(format!(
            "this profile deploys {mods_files} file(s) under Mods/ but the Juiced patch was not found; SR2 will not load them"
        ));
    }
    if !archives.is_empty()
    {
        archives.sort();
        archives.dedup();
        let sample: Vec<String> = archives.iter().take(ARCHIVE_SAMPLE_LIMIT).cloned().collect();
        warnings.push(format!(
            "{} vanilla .vpp_pc archive(s) are replaced wholesale ({}); each is backed up first and changes are all-or-nothing",
            archives.len(),
            sample.join(", ")
        ));
    }
    if !display_ini.is_empty()
    {
        display_ini.sort();
        display_ini.dedup();
        warnings.push(format!(
            "{} mod(s) provide display.ini ({}); only the last copied one is used and it overwrites the game's video settings",
            display_ini.len(),
            display_ini.join(", ")
        ));
    }
    warnings.sort();
    warnings.dedup();
    return Ok(warnings);
}
