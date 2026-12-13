
/// Folders of modloader mods the run does **not** deploy (disabled in the
/// profile or in their own mod.json, or held for review), so ModLoader can be
/// told to ignore them even when they persist on disk. Excludes any folder a
/// deployed mod uses, so a shared folder is never ignored out from under an
/// active mod. Reads the full (unfiltered) profile; an entry whose config is
/// missing or unreadable is skipped rather than failing the run.
fn undeployed_modloader_folders(
    game_root: &Path,
    profile_name: &str,
    enabled_priorities: &BTreeMap<String, i32>,
) -> Result<Vec<String>, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&profile_path)?;
    let enabled: BTreeSet<String> = enabled_priorities.keys().cloned().collect();
    let mut ignore: BTreeSet<String> = BTreeSet::new();
    for entry in &profile.mods
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        // Every mod the run does not deploy: disabled in the profile or in its
        // own mod.json, or held for review. Only profile-disabled mods were
        // ignored, so a held mod's folder already in place still loaded.
        if entry.enabled && is_mod_config_deployable(&config)
        {
            continue;
        }
        for folder in modloader_folders_of(&config, &entry.root_overrides)
        {
            if !enabled.contains(&folder)
            {
                ignore.insert(folder);
            }
        }
    }
    return Ok(ignore.into_iter().collect());
}

/// The `modloader/<folder>` sandbox folders a mod config installs into, after the
/// profile's per-root overrides are applied.
pub(crate) fn modloader_folders_of(
    config: &ModConfigJson,
    overrides: &BTreeMap<String, ProfileRootOverride>,
) -> BTreeSet<String>
{
    let roots = effective_install_roots(&config.install_roots, overrides);
    return roots
        .iter()
        .filter_map(|root| modloader_folder_from_target(&root.target))
        .collect();
}

/// Per-file exclusion globs declared by the profile's hand-added `ignore_files`
/// array (preserved verbatim in the profile's `extra` map). Each becomes a
/// `[Profiles.<name>.IgnoreFiles]` entry; ModLoader matches them against a file's
/// basename and its mod-relative path (`*`/`?` globs, case-insensitive). Absent or
/// malformed → no exclusions.
fn profile_ignore_files(game_root: &Path, profile_name: &str) -> Result<Vec<String>, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&profile_path)?;
    return Ok(extract_ignore_files(&profile.extra));
}

/// Pull a `["*.dff", …]` string array out of the profile's unmodeled `extra`,
/// trimming blanks. Anything that is not an array of string_list is ignored.
fn extract_ignore_files(extra: &BTreeMap<String, serde_json::Value>) -> Vec<String>
{
    return extra
        .get("ignore_files")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .collect()
        })
        .unwrap_or_default();
}

/// Append `-modprof <managed>` for a launch after a run, so ModLoader applies
/// the profile's managed section (priorities, IgnoreMods, IgnoreFiles) the run
/// wrote, unless the user's own arguments already choose a ModLoader mode
/// (`-nomods`, `-mod`, `-modprof` are mutually exclusive) or no managed section
/// was written. Every launch that follows a copy run goes through this.
pub(crate) fn add_modloader_profile_argument(
    game_root: &Path,
    profile_name: &str,
    launch_args: &mut Vec<String>,
)
{
    if should_launch_args_select_modloader_mode(launch_args)
    {
        return;
    }
    if let Some(managed) = modloader_run_profile(game_root, profile_name)
    {
        launch_args.push("-modprof".to_string());
        launch_args.push(managed);
    }
}

/// The `-modprof` profile name to activate for this run, or `None` when no
/// managed profile is present to activate. Decided by the just-written
/// `modloader.ini` itself — the presence of our `[Profiles.<name>.Priority]`
/// section is exactly the condition for activating it — so the launch argument
/// can never disagree with what was written, and an unreadable/absent ini simply
/// means "don't pass -modprof" (a no-op for the game either way).
/// Whether the user's launch args already pick a ModLoader mode (`-nomods`,
/// `-mod`, or `-modprof`). ModLoader treats these as mutually exclusive, so the
/// manager must not append its own `-modprof` on top — it would be ignored, and
/// silently overriding an explicit `-nomods` would be worse. Matched
/// case-insensitively, like ModLoader's own `_wcsicmp` parsing.
fn should_launch_args_select_modloader_mode(args: &[String]) -> bool
{
    return args.iter().any(|arg| {
        let arg = arg.trim();
        arg.eq_ignore_ascii_case("-nomods")
            || arg.eq_ignore_ascii_case("-mod")
            || arg.eq_ignore_ascii_case("-modprof")
    });
}

fn modloader_run_profile(game_root: &Path, profile_name: &str) -> Option<String>
{
    let managed = modloader_managed_profile_name(profile_name);
    // Any managed content section counts: a profile whose ModLoader mods are
    // all disabled has an IgnoreMods section and no Priority section. The run
    // wrote it in the ini's own code page, so it is read back in that page.
    let has_section = crate::planning::read_modloader_ini(game_root)
        .map(|text| {
            ["Priority", "IgnoreMods", "IgnoreFiles"].iter().any(|section| {
                let header = format!("[Profiles.{managed}.{section}]");
                text.lines().any(|line| line.trim().eq_ignore_ascii_case(&header))
            })
        })
        .unwrap_or(false);
    return has_section.then_some(managed);
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    include!("../part_02_tests_01.rs");
    include!("../part_02_tests_02.rs");

    #[test]
    fn prepare_run_defaults_to_materialize_only()
    {
        let options = PrepareRunOptions::default();
        assert!(!options.launch, "prepare-run must not auto-launch by default");
        assert!(options.modloader_profile);
    }
}
