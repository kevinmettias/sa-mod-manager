// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{
    AppError, BTreeSet, CommandOptions, Path, ProfileModActivation, RootRefresh, analyze_package, build_install_plan_with_id, command_word, normalize_path,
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
    enabled: ProfileModActivation,
) -> Result<OptionSelectionReport, AppError>
{
    let enabled = enabled.is_enabled();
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
    // The planner selects an option whatever case it was named in, so this
    // command matches names the same way: an option included as
    // `optionals/hd` is `Optionals/HD`, and turning one off clears both.
    let same_option = |left: &str, right: &str| {
        return normalize_path(left).eq_ignore_ascii_case(&normalize_path(right));
    };
    let Some(stored_option) = config
        .available_options
        .iter()
        .find(|candidate| same_option(candidate, option))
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
    let normalized_option = normalize_path(&stored_option);
    let mut includes: BTreeSet<String> = config
        .included_options
        .iter()
        .map(|option| normalize_path(option))
        .collect();
    let was_selected = includes.iter().any(|included| same_option(included, &stored_option));
    includes.retain(|included| !same_option(included, &stored_option));
    if enabled
    {
        includes.insert(normalized_option.clone());
    }
    else if !was_selected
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
    let mut plan = build_install_plan_with_id(&report, &options, Some(&mod_id));
    crate::planning::add_plugin_proposed_operations(game_root, &report, &mut plan)?;
    if enabled
    {
        reject_conflicting_selection(&mod_id, &normalized_option, &report, &plan)?;
    }
    write_mod_config_json_with_source_mode(&report, &plan, Some(&source_root), RootRefresh::Keep)?;
    let updated = read_mod_config_json(&config_path)?;
    return Ok(OptionSelectionReport {
        mod_id,
        option: stored_option,
        enabled,
        included_options: updated.included_options,
        install_root_count: updated.install_roots.len(),
    });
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
        let other_root = if involved(&first)
        {
            &collision.second
        }
        else
        {
            &collision.first
        };
        // The collision names install roots; the command takes the option.
        let other = option_of_root(report, other_root);
        return Err(AppError::Usage(format!(
            "{}; turn `{other}` off with `option {mod_id} {} off` first, or re-import with --all-options if installing both is intentional",
            crate::planning::option_collision_message(&collision),
            command_word(&other)
        )));
    }
    return Ok(());
}

/// The option an install root belongs to, spelled as the package names it:
/// the deepest option folder that holds the root.
fn option_of_root(report: &crate::prelude::PackageReport, root: &str) -> String
{
    let root_key = normalize_path(root).to_ascii_lowercase();
    return report
        .option_groups
        .iter()
        .filter(|option| {
            let key = normalize_path(option).to_ascii_lowercase();
            return !key.is_empty() && (root_key == key || root_key.starts_with(&format!("{key}/")));
        })
        .max_by_key(|option| option.len())
        .cloned()
        .unwrap_or_else(|| root.to_string());
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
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
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("enbseries-shaped");
        for (folder, file) in selecting_an_option_updates_the_mod_imported_under_another_id_cases()
        {
            fs::create_dir_all(package.join(folder)).fixture("create option");
            fs::write(package.join(folder).join(file), b"x").fixture("write option");
        }
        fs::write(
            package.join("readme.txt"),
            "Copy the contents of the AsiVersion folder or the WrapperVersion folder to your game folder.\n",
        )
        .fixture("write readme");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        crate::workspace::import_package_with_options_as(
            crate::workspace::ImportRequest {
                package: &package,
                options: &options,
                include_all_options: false,
                refresh_roots: false,
                as_id: Some("enb"),
            },
        )
        .fixture("import under another id");

        set_mod_option(&game_root, "enb", "AsiVersion", ProfileModActivation::Enabled).fixture("select option");

        let mods = state_directory(&game_root).join("mods");
        let config = read_mod_config_json(&mods.join("enb").join("mod.json")).fixture("read config");
        assert_eq!(config.included_options, vec!["AsiVersion".to_string()]);
        let stray: Vec<String> = fs::read_dir(&mods)
            .fixture("list mods")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name != "enb")
            .collect();
        assert!(stray.is_empty(), "no other mod config: {stray:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }



    /// Cases for `selecting_an_option_updates_the_mod_imported_under_another_id`, declared apart from the logic that reads them.
    fn selecting_an_option_updates_the_mod_imported_under_another_id_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("AsiVersion", "enbseries.asi"), ("WrapperVersion", "enbseries.dll")];
    }
    #[test]
    fn an_option_chosen_in_another_case_can_be_turned_off()
    {
        // `--include asiversion` installs `AsiVersion` (selection ignores
        // case) and is stored as typed. `option enb AsiVersion off` then found
        // nothing selected, and turning it on and off left the first spelling
        // selected, still installed, while reporting it cleared.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-option-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("enbseries-shaped");
        for (folder, file) in an_option_chosen_in_another_case_can_be_turned_off_cases()
        {
            fs::create_dir_all(package.join(folder)).fixture("create option");
            fs::write(package.join(folder).join(file), b"x").fixture("write option");
        }
        fs::write(
            package.join("readme.txt"),
            "Copy the contents of the AsiVersion folder or the WrapperVersion folder to your game folder.\n",
        )
        .fixture("write readme");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::from(["asiversion".to_string()]),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        crate::workspace::import_package_with_options_as(crate::workspace::ImportRequest {
            package: &package,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("enb"),
        })
        .fixture("import with a lowercase include");
        let config_path = state_directory(&game_root).join("mods").join("enb").join("mod.json");
        let installs_asi = |config: &crate::prelude::ModConfigJson| {
            return config
                .install_roots
                .iter()
                .any(|install_root| install_root.source.eq_ignore_ascii_case("AsiVersion"));
        };
        assert!(installs_asi(&read_mod_config_json(&config_path).fixture("read config")));

        set_mod_option(&game_root, "enb", "AsiVersion", ProfileModActivation::Enabled).fixture("select it again");
        set_mod_option(&game_root, "enb", "AsiVersion", ProfileModActivation::Disabled).fixture("turn it off");

        let config = read_mod_config_json(&config_path).fixture("read config");
        assert!(config.included_options.is_empty(), "{:?}", config.included_options);
        assert!(!installs_asi(&config), "the option is no longer installed");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `an_option_chosen_in_another_case_can_be_turned_off`, declared apart from the logic that reads them.
    fn an_option_chosen_in_another_case_can_be_turned_off_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("AsiVersion", "enbseries.asi"), ("WrapperVersion", "enbseries.dll")];
    }

    #[test]
    fn an_option_included_in_another_case_is_not_reported_skipped()
    {
        // The plan installs an option included in any case, but listed it as
        // skipped unless the include matched its spelling exactly, so an
        // installed option was reported as left out.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-option-skipped-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("enbseries-shaped");
        for (folder, file) in an_option_included_in_another_case_is_not_reported_skipped_cases()
        {
            fs::create_dir_all(package.join(folder)).fixture("create option");
            fs::write(package.join(folder).join(file), b"x").fixture("write option");
        }
        fs::write(
            package.join("readme.txt"),
            "Copy the contents of the AsiVersion folder or the WrapperVersion folder to your game folder.\n",
        )
        .fixture("write readme");
        let report = analyze_package(&package, &game_root).fixture("analyze");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::from(["asiversion".to_string()]),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let plan = crate::planning::build_install_plan(&report, &options);

        assert!(
            !plan.skipped_options.iter().any(|option| option.eq_ignore_ascii_case("AsiVersion")),
            "the installed option is not skipped: {:?}",
            plan.skipped_options
        );
        assert!(
            plan.skipped_options.iter().any(|option| option == "WrapperVersion"),
            "the other option is: {:?}",
            plan.skipped_options
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `an_option_included_in_another_case_is_not_reported_skipped`, declared apart from the logic that reads them.
    fn an_option_included_in_another_case_is_not_reported_skipped_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("AsiVersion", "enbseries.asi"), ("WrapperVersion", "enbseries.dll")];
    }

    #[test]
    fn a_conflicting_option_is_named_the_way_the_option_command_takes_it()
    {
        // Turning on a second variant is refused with the option to turn off
        // first. The refusal named that option's install root instead, which
        // the command rejects as no option, and left its spaces unquoted.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-option-conflict-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("optcar");
        for folder in conflicting_variant_folders()
        {
            let model = package.join(folder).join("modloader").join("OptCar");
            fs::create_dir_all(&model).fixture("create option");
            fs::write(model.join("car.dff"), folder.as_bytes()).fixture("write option");
        }
        fs::write(package.join("readme.txt"), "Choose one of the two versions. Install only one.\n")
            .fixture("write readme");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        crate::workspace::import_package_with_options_as(crate::workspace::ImportRequest {
            package: &package,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("optcar"),
        })
        .fixture("import");
        set_mod_option(&game_root, "optcar", "Version A (white)", ProfileModActivation::Enabled)
            .fixture("select the first variant");

        let refused = set_mod_option(&game_root, "optcar", "Version B (black)", ProfileModActivation::Enabled);

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("`option optcar \"Version A (white)\" off`"), "{message}");
        set_mod_option(&game_root, "optcar", "Version A (white)", ProfileModActivation::Disabled)
            .fixture("the named option turns off");
        set_mod_option(&game_root, "optcar", "Version B (black)", ProfileModActivation::Enabled)
            .fixture("then the other variant turns on");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The two variants of `a_conflicting_option_is_named_the_way_the_option_command_takes_it`.
    fn conflicting_variant_folders() -> Vec<&'static str>
    {
        return vec!["Version A (white)", "Version B (black)"];
    }
}
