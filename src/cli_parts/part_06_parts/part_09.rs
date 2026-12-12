


fn handle_steam_intercept_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "status".to_string();
    let mut game_roots: Vec<PathBuf> = Vec::new();
    let mut account: Option<String> = None;
    let mut steam_root: Option<PathBuf> = None;
    let mut localconfig: Option<PathBuf> = None;
    let mut shim: Option<PathBuf> = None;
    let mut yes = false;
    let mut dry_run = false;
    let mut replace = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    let mut first = true;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => {}
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--replace" => replace = true,
            "--json" => json = true,
            "--game" =>
            {
                game_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--game needs a path"))?,
                ));
            }
            "--account" =>
            {
                account = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--account needs an id"))?,
                );
            }
            "--steam-root" =>
            {
                steam_root = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--steam-root needs a path"))?,
                ));
            }
            "--localconfig" =>
            {
                localconfig = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--localconfig needs a path"))?,
                ));
            }
            "--shim" =>
            {
                shim = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--shim needs a path"))?,
                ));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if first
                {
                    action = other.to_string();
                    first = false;
                }
                else
                {
                    return Err(usage_error(&format!(
                        "unexpected argument `{other}`; game roots use --game"
                    )));
                }
            }
        }
    }
    let manager = std::env::current_exe()?;
    let shim = shim.unwrap_or_else(|| {
        manager
            .parent()
            .map(|parent| parent.join("sa-mod-manager-shim.exe"))
            .unwrap_or_else(|| PathBuf::from("sa-mod-manager-shim.exe"))
    });
    let request = SteamInterceptRequest {
        game_roots: &game_roots,
        shim: &shim,
        manager: &manager,
        account: account.as_deref(),
        steam_root: steam_root.as_deref(),
        localconfig: localconfig.as_deref(),
        replace,
        dry_run,
    };
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if action != "status" && !yes && !dry_run
    {
        return Err(usage_error(
            "steam intercept changes Steam launch options; re-run with --yes (or --dry-run)",
        ));
    }
    if action == "restore-backup"
    {
        let backup = restore_steam_intercept_backup(&request)?;
        if json
        {
            print_json_report(&serde_json::json!({"restored": backup}))?;
        }
        else
        {
            println!("restored Steam config from {}", backup.display());
        }
        return Ok(());
    }
    let report = match action.as_str()
    {
        "install" => install_steam_intercept(&request)?,
        "remove" => remove_steam_intercept(&request)?,
        "status" => status_steam_intercept(&request)?,
        _ =>
        {
            return Err(usage_error(
                "steam intercept supports `install`, `status`, `remove` and `restore-backup`",
            ));
        }
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize Steam intercept report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "steam intercept {}: {} app(s), {} change(s)",
        action,
        report.targets.len(),
        report.changed
    );
    println!("localconfig: {}", report.localconfig);
    println!("account    : {}", report.account);
    if let Some(backup) = &report.backup
    {
        println!("backup     : {backup}");
    }
    if report.steam_running
    {
        println!("warning: Steam is running; close it before changing launch options");
    }
    for target in &report.targets
    {
        println!("{}  {}", target.app_id, target.display_name);
        println!("  root   : {}", target.game_root);
        println!("  current: {}", display_option(&target.current));
        if action == "install"
        {
            println!("  next   : {}", display_option(&target.proposed));
        }
    }
    return Ok(());
}

fn display_option(value: &str) -> String
{
    if value.trim().is_empty()
    {
        return "(none)".to_string();
    }
    return value.to_string();
}

#[cfg(test)]
mod usage_coverage_tests
{
    use crate::prelude::FixtureValue;
    #[test]
    fn an_authorized_deployment_installs_the_plan_it_authorized()
    {
        // A deploy operation authorizes the plan its preview built, with the
        // mod's stored option choices. `install --operation` then built its
        // plan without them, so it installed a different set of files than
        // the one the owner approved.
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-operation-plan-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("package");
        for (folder, file) in [("modloader/demo", "demo.txd"), ("Optional HD/modloader/demo", "demo_hd.txd")]
        {
            fs::create_dir_all(package.join(folder)).fixture("package");
            fs::write(package.join(folder).join(file), b"texture").fixture("payload");
        }
        let config = crate::prelude::state_directory(&game_root)
            .join("mods")
            .join(crate::prelude::package_id(&package))
            .join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("config dir");
        fs::write(
            &config,
            r#"{"version":1,"id":"package","package":"x","included_options":["Optional HD"],"install_roots":[]}"#,
        )
        .fixture("the mod's stored option choice");
        let proposed = crate::workspace::propose_deploy_operation(
            &game_root,
            &package,
            crate::workspace::OptionSelection::DeclaredOnly,
        )
        .fixture("propose");
        let digest = proposed
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        crate::workspace::authorize_operation(&game_root, &proposed.operation.id, &digest).fixture("authorize");

        super::handle_install_command(vec![
            package.display().to_string(),
            "--permanent".to_string(),
            "--operation".to_string(),
            proposed.operation.id.clone(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("install the authorized plan");

        let installed = crate::prelude::collect_files_recursive(&game_root.join("modloader")).unwrap_or_default();
        assert!(
            installed.iter().any(|file| file.file_name().is_some_and(|name| name == "demo_hd.txd")),
            "the authorized option is installed: {installed:?}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_permanent_install_installs_the_archive_a_package_carries()
    {
        // Extraction unpacks an archive the package carries, but the plan
        // was built from the package's own listing: one opaque `Car.zip`. It
        // had nothing to copy, and the install failed with "install plan has
        // no operations" for a package that import handles.
        let CarrierFixture { root, game_root, package } = carrier_fixture("install-carrier");

        super::handle_install_command(vec![
            package.display().to_string(),
            "--permanent".to_string(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("install the carried mod");

        let installed = installed_names(&game_root);
        assert!(
            installed.iter().any(|name| name == "car.dff") && installed.iter().any(|name| name == "car.txd"),
            "the carried archive's files are installed: {installed:?}"
        );
        let scratch: Vec<_> = std::fs::read_dir(crate::prelude::state_directory(&game_root).join("tmp"))
            .map(|entries| entries.flatten().map(|entry| entry.file_name()).collect())
            .unwrap_or_default();
        assert!(scratch.is_empty(), "the analysis scratch is removed: {scratch:?}");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_new_mod_config_describes_the_archive_a_package_carries()
    {
        // A config written straight from a package keeps no library source,
        // so a run extracts the package, unpacking the archive it carries.
        // Its roots came from the carrier's own listing (one opaque
        // `Car.zip`), so the mod deployed nothing.
        let CarrierFixture { root, game_root, package } = carrier_fixture("config-new-carrier");

        super::handle_config_new_command(vec![
            package.display().to_string(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("write the mod config");

        let config = crate::parsing::read_mod_config_json(
            &crate::prelude::state_directory(&game_root)
                .join("mods")
                .join(crate::prelude::package_id(&package))
                .join("mod.json"),
        )
        .fixture("read the mod config");
        let sources: Vec<&str> = config.install_roots.iter().map(|root| root.source.as_str()).collect();
        assert!(
            sources.iter().any(|source| source.to_ascii_lowercase().contains("modloader")),
            "the config installs the carried content: {sources:?}"
        );
        // The roots name folders of the tree a run extracts.
        let staged = crate::parsing::extract_archive_to_named_staging(&package, &game_root, &config.id)
            .fixture("extract as a run does");
        for source in &sources
        {
            assert!(staged.join(source).exists(), "{source} is in the extracted package");
        }
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_deploy_operation_authorizes_and_installs_the_archive_a_package_carries()
    {
        // The proposal previewed the carrier's own listing, so the owner
        // was shown, and authorized, a plan that copies nothing.
        let CarrierFixture { root, game_root, package } = carrier_fixture("deploy-carrier");
        let proposed = crate::workspace::propose_deploy_operation(
            &game_root,
            &package,
            crate::workspace::OptionSelection::DeclaredOnly,
        )
        .fixture("propose");
        let preview = crate::workspace::preview_import_operation(
            &package,
            &game_root,
            crate::workspace::OptionSelection::DeclaredOnly,
            None,
        )
        .fixture("preview");
        assert!(
            // literal: allow: the fixture value is the specimen under judgment
            preview.operations.iter().any(|operation| operation.file_count == 2),
            "the proposal shows the carried files: {:?}",
            preview.operations.iter().map(|operation| &operation.source_root).collect::<Vec<_>>()
        );
        let digest = proposed
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        crate::workspace::authorize_operation(&game_root, &proposed.operation.id, &digest).fixture("authorize");

        super::handle_install_command(vec![
            package.display().to_string(),
            "--permanent".to_string(),
            "--operation".to_string(),
            proposed.operation.id.clone(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("install the authorized plan");

        let installed = installed_names(&game_root);
        assert!(
            installed.iter().any(|name| name == "car.dff"),
            "the authorized carried files are installed: {installed:?}"
        );
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_rollback_rebuilds_the_default_profiles_environment_when_none_was_chosen()
    {
        // With no profile ever selected the default profile is the active
        // one, but the rollback read the active-profile marker itself and,
        // finding none, skipped the rebuild: the built environment kept
        // launching the version the user had just rolled back.
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-rollback-env-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        // literal: allow: the fixture value is the specimen under judgment
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("Pack");
        let payload = package.join("modloader").join("pack").join("a.dff");
        fs::create_dir_all(payload.parent().fixture("payload dir")).fixture("payload dir");
        fs::write(&payload, b"one").fixture("version one");
        let options = crate::prelude::CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let import = || {
            crate::workspace::import_package_with_options(
                &package,
                &options,
                crate::workspace::OptionSelection::DeclaredOnly,
                crate::workspace::RootRefresh::Keep,
            )
            .fixture("import");
        };
        import();
        let mod_id = crate::prelude::package_id(&package);
        let config = crate::prelude::state_directory(&game_root).join("mods").join(&mod_id).join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
        fs::write(&payload, b"two").fixture("version two");
        import();
        let built = crate::workspace::build_environment(&game_root, "default").fixture("build");
        // The environment names ModLoader folders by priority (`100_pack`).
        let deployed = crate::prelude::collect_files_recursive(std::path::Path::new(&built.environment_root))
            .fixture("list the environment")
            .into_iter()
            .find(|file| file.file_name().is_some_and(|name| name == "a.dff"))
            .fixture("the mod is deployed");
        assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
        assert!(
            !crate::prelude::state_directory(&game_root).join("active-profile").exists(),
            "no profile was ever selected"
        );

        super::handle_mod_rollback_command(vec![
            mod_id.clone(),
            "--yes".to_string(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("roll back");

        assert_eq!(
            fs::read_to_string(&deployed).fixture("deployed after rollback"),
            "one",
            "the environment launches the restored version"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_update_archive_is_matched_to_its_mod_whatever_the_id_spelling()
    {
        // Mod ids are normalised names (`skygfx`); `--archive SkyGFX=…` was
        // stored as typed, matched no item, and the update was reported as
        // skipped-unverified with the archive the user supplied unused.
        let archives = super::parse_archives(&["SkyGFX=C:/downloads/SkyGFX-4.2.zip".to_string()])
            .fixture("parse");
        assert_eq!(
            archives.get("skygfx"),
            Some(&std::path::PathBuf::from("C:/downloads/SkyGFX-4.2.zip"))
        );
    }

    #[test]
    fn every_game_flag_names_the_folder_the_game_runs_from()
    {
        use crate::prelude::*;
        let wrapper = env::temp_dir().join(format!(
            "sa-mod-manager-game-flag-wrapper-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let inner = wrapper.join("GTAIV");
        fs::create_dir_all(&inner).fixture("create fixture");
        fs::write(inner.join("GTAIV.exe"), b"exe").fixture("write fixture");
        let mut arguments = vec![
            "deploy".to_string(),
            "--game".to_string(),
            wrapper.display().to_string(),
            "--game".to_string(),
            r"D:\not-a-game".to_string(),
        ];
        super::normalize_game_flag_values(&mut arguments);
        assert_eq!(arguments[super::SECOND_ARGUMENT_INDEX], inner.display().to_string());
        assert_eq!(arguments[super::FOURTH_ARGUMENT_INDEX], r"D:\not-a-game", "a non-install is left as given");
        fs::remove_dir_all(&wrapper).fixture("remove fixture");
    }

    #[test]
    fn every_dispatched_command_has_a_usage_line()
    {
        let labels = usage_labels();
        let missing: Vec<&str> = dispatch_commands()
            .into_iter()
            .filter(|command| !labels.contains(command))
            .collect();
        assert!(missing.is_empty(), "commands without usage lines: {missing:?}");
    }

    fn usage_labels() -> Vec<&'static str>
    {
        let mut labels = Vec::new();
        for line in USAGE.lines()
        {
            let Some(rest) = line.trim_start().strip_prefix("\"  ") else {
                continue;
            };
            let label = rest
                .split(|character: char| character.is_whitespace())
                .next()
                .unwrap_or("");
            if !label.is_empty() && !labels.contains(&label)
            {
                labels.push(label);
            }
        }
        return labels;
    }

    fn dispatch_commands() -> Vec<&'static str>
    {
        let mut commands = Vec::new();
        for line in DISPATCH.lines()
        {
            let trimmed = line.trim_start();
            let Some(rest) = trimmed.strip_prefix('"') else {
                continue;
            };
            let Some(end) = rest.find('"') else {
                continue;
            };
            let command = &rest[..end];
            let arm = &rest[end..];
            let is_flag = command.starts_with('-');
            if is_flag || !arm.contains(" => handle")
            {
                continue;
            }
            if !commands.contains(&command)
            {
                commands.push(command);
            }
        }
        return commands;
    }

    /// Every top-level command the dispatcher accepts must have a help line, so
    /// a new verb cannot ship undiscoverable.
    const DISPATCH: &str = concat!(
        include_str!("../part_01_parts/part_01.rs"),
        include_str!("../part_01_parts/part_02.rs"),
        include_str!("../part_01_parts/part_03.rs"),
        include_str!("../part_01_parts/part_04.rs"),
        include_str!("../part_01_parts/part_05.rs"),
    );
    const USAGE: &str = concat!(
        include_str!("../part_03_parts/part_01.rs"),
        include_str!("../part_03_parts/part_02.rs"),
        include_str!("../part_03_parts/part_03.rs"),
        include_str!("../part_03_parts/part_04.rs"),
    );

    /// A package archive that only carries another archive (`Car v1.zip`
    /// holding `Car.zip`), the way many mods are downloaded.
    fn write_carrier_package(root: &std::path::Path) -> std::path::PathBuf
    {
        use std::io::Write;
        let zip_of = |entries: &[(&str, &[u8])]| -> Vec<u8> {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, bytes) in entries
            {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).fixture("zip entry");
                zip.write_all(bytes).fixture("zip bytes");
            }
            return zip.finish().fixture("finish zip").into_inner();
        };
        let inner = zip_of(&[
            ("modloader/Car/car.dff", b"model"),
            ("modloader/Car/car.txd", b"texture"),
        ]);
        let package = root.join("Car v1.zip");
        std::fs::write(&package, zip_of(&[("Car.zip", &inner)])).fixture("carrier package");
        return package;
    }

    struct CarrierFixture
    {
        root: std::path::PathBuf,
        game_root: std::path::PathBuf,
        package: std::path::PathBuf,
    }

    fn carrier_fixture(name: &str) -> CarrierFixture
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game_root = root.join("game");
        std::fs::create_dir_all(&game_root).fixture("game");
        std::fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = write_carrier_package(&root);
        return CarrierFixture {
            root,
            game_root,
            package,
        };
    }

    fn installed_names(game_root: &std::path::Path) -> Vec<String>
    {
        return crate::prelude::collect_files_recursive(&game_root.join("modloader"))
            .unwrap_or_default()
            .iter()
            .filter_map(|file| file.file_name().map(|name| name.to_string_lossy().to_string()))
            .collect();
    }
}
