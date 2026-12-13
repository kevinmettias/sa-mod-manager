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
        for (folder, file) in an_authorized_deployment_installs_the_plan_it_authorized_cases()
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


    /// Cases for `an_authorized_deployment_installs_the_plan_it_authorized`, declared apart from the logic that reads them.
    fn an_authorized_deployment_installs_the_plan_it_authorized_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("modloader/demo", "demo.txd"), ("Optional HD/modloader/demo", "demo_hd.txd")];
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
        let plain = wrapper.join("not-a-game");
        fs::create_dir_all(&plain).fixture("create a folder that is no install");
        let mut arguments = vec![
            "deploy".to_string(),
            "--game".to_string(),
            wrapper.display().to_string(),
            "--game".to_string(),
            plain.display().to_string(),
        ];
        super::normalize_game_flag_arguments(&mut arguments).fixture("both folders exist");
        assert_eq!(arguments[super::SECOND_ARGUMENT_INDEX], inner.display().to_string());
        assert_eq!(arguments[super::FOURTH_ARGUMENT_INDEX], plain.display().to_string(), "a non-install is left as given");
        let mut mistyped = vec!["profiles".to_string(), "--game".to_string(), wrapper.join("missing").display().to_string()];
        assert!(super::normalize_game_flag_arguments(&mut mistyped).is_err(), "a folder that does not exist is refused");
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
        include_str!("../../part_01_parts/part_01.rs"),
        include_str!("../../part_01_parts/part_02.rs"),
        include_str!("../../part_01_parts/part_03.rs"),
        include_str!("../../part_01_parts/part_04.rs"),
        include_str!("../../part_01_parts/part_05.rs"),
    );
    const USAGE: &str = concat!(
        include_str!("../../part_03_parts/part_01.rs"),
        include_str!("../../part_03_parts/part_02.rs"),
        include_str!("../../part_03_parts/part_03.rs"),
        include_str!("../../part_03_parts/part_04.rs"),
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
