use crate::prelude::{
    AppError, BTreeSet, CommandOptions, Path, analyze_package, build_install_plan_with_id, normalize_path,
    read_active_profile, read_mod_config_json, safe_name, state_directory,
    write_mod_config_json_with_source_mode,
};

/// What selecting or clearing an option changed, for the CLI summary and tests.
pub(crate) struct OptionSelectionReport
{
    pub(crate) mod_id: String,
    pub(crate) option: String,
    pub(crate) enabled: bool,
    pub(crate) included_options: Vec<String>,
    pub(crate) install_root_count: usize,
}

fn reject_conflicting_selection(
    mod_id: &str,
    selected: &str,
    report: &crate::prelude::PackageReport,
    plan: &crate::prelude::InstallPlan,
) -> Result<(), AppError>
{
    let selected_key = normalize_path(selected).to_ascii_lowercase();
    let selected_prefix = format!("{selected_key}/");
    for collision in crate::planning::selected_option_collisions(&plan.operations, report)
    {
        let first = normalize_path(&collision.first).to_ascii_lowercase();
        let second = normalize_path(&collision.second).to_ascii_lowercase();
        let involved = |source: &str| {
            return source == selected_key || source.starts_with(&selected_prefix);
        };
        if !involved(&first) && !involved(&second)
        {
            continue;
        }
        let other = if involved(&first)
        {
            &collision.second
        }
        else
        {
            &collision.first
        };
        return Err(AppError::Usage(format!(
            "{}; turn `{other}` off with `option {mod_id} {other} off` first, or re-import with --all-options if installing both is intentional",
            crate::planning::option_collision_message(&collision)
        )));
    }
    return Ok(());
}

/// Select or clear one of an imported package's option groups without
/// re-importing it. The library source is analysed with the updated includes,
/// the planner recomputes the roots, and the config merge keeps the fields a
/// human owns (enabled, review, load order, notes). This is the option
/// counterpart of `profile-root`: the package's own content, not a profile
/// override, decides which variant exists.
pub(crate) fn set_mod_option(
    game_root: &Path,
    mod_id: &str,
    option: &str,
    enabled: bool,
) -> Result<OptionSelectionReport, AppError>
{
    let mod_id = safe_name(mod_id);
    let config_path = state_directory(game_root)
        .join("mods")
        .join(&mod_id)
        .join("mod.json");
    if !config_path.is_file()
    {
        return Err(AppError::Usage(format!(
            "no imported mod `{mod_id}` under {}",
            state_directory(game_root).display()
        )));
    }
    let config = read_mod_config_json(&config_path)?;
    let normalized_option = normalize_path(option);
    let Some(stored_option) = config
        .available_options
        .iter()
        .find(|candidate| normalize_path(candidate) == normalized_option)
        .cloned()
    else
    {
        return Err(AppError::Usage(format!(
            "`{option}` is not an option of `{mod_id}`; available: {}",
            config.available_options.join(", ")
        )));
    };
    let Some(source_root) = config.source_root.clone() else
    {
        return Err(AppError::Usage(format!(
            "`{mod_id}` has no library source recorded; re-import the package to select an option"
        )));
    };
    let mut includes: BTreeSet<String> = config
        .included_options
        .iter()
        .map(|option| normalize_path(option))
        .collect();
    if enabled
    {
        includes.insert(normalized_option.clone());
    }
    else if !includes.remove(&normalized_option)
    {
        return Err(AppError::Usage(format!(
            "`{stored_option}` is not selected for `{mod_id}`"
        )));
    }
    let mut report = analyze_package(&source_root, game_root)?;
    // The plan's package id must stay the imported id (and its recorded
    // package path), not the library source path the analysis read.
    report.package = config.package.clone();
    let options = CommandOptions {
        game_root: game_root.to_path_buf(),
        profile: read_active_profile(game_root),
        includes: includes.clone(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    // Under the mod's own id: a mod imported `--as` another id (updates, the
    // storefront) has a package whose file name is not its id, and the plan
    // writes the config, and names the ModLoader folder, by the plan's id.
    let plan = build_install_plan_with_id(&report, &options, Some(&mod_id));
    if enabled
    {
        reject_conflicting_selection(&mod_id, &normalized_option, &report, &plan)?;
    }
    write_mod_config_json_with_source_mode(&report, &plan, Some(&source_root), false)?;
    let updated = read_mod_config_json(&config_path)?;
    return Ok(OptionSelectionReport {
        mod_id,
        option: stored_option,
        enabled,
        included_options: updated.included_options,
        install_root_count: updated.install_roots.len(),
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::unix_now;
    use std::fs;

    #[test]
    fn selecting_an_option_updates_the_mod_imported_under_another_id()
    {
        // A mod imported `--as enb` (as updates and the storefront do) keeps
        // its package path, whose file name is not its id. The rebuilt plan
        // took its id from that name, so the selection was written to a new
        // stray mods/enbseries_shaped config while the real mod was unchanged.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-option-as-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let package = root.join("enbseries-shaped");
        for (folder, file) in [("AsiVersion", "enbseries.asi"), ("WrapperVersion", "enbseries.dll")]
        {
            fs::create_dir_all(package.join(folder)).expect("create option");
            fs::write(package.join(folder).join(file), b"x").expect("write option");
        }
        fs::write(
            package.join("readme.txt"),
            "Copy the contents of the AsiVersion folder or the WrapperVersion folder to your game folder.\n",
        )
        .expect("write readme");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        crate::workspace::import_package_with_options_as(&package, &options, false, false, Some("enb"))
            .expect("import under another id");

        set_mod_option(&game_root, "enb", "AsiVersion", true).expect("select option");

        let mods = state_directory(&game_root).join("mods");
        let config = read_mod_config_json(&mods.join("enb").join("mod.json")).expect("read config");
        assert_eq!(config.included_options, vec!["AsiVersion".to_string()]);
        let stray: Vec<String> = fs::read_dir(&mods)
            .expect("list mods")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name != "enb")
            .collect();
        assert!(stray.is_empty(), "no other mod config: {stray:?}");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
