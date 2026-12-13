
    #[test]
    fn a_cumulative_install_line_keeps_a_named_data_folder_beside_the_file()
    {
        // Menyoo's readme names a file and a data folder in one cumulative
        // sentence. Both belong in the game folder; the folder keeps its name,
        // and neither name is quoted, so source inference alone drops one.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-cumulative-sources-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("MenyooSP");
        std::fs::create_dir_all(source.join("menyooStuff")).expect("create fixture");
        std::fs::write(source.join("Menyoo.asi"), b"asi").expect("write fixture");
        std::fs::write(source.join("menyooStuff").join("data.xml"), b"<xml/>")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "How to install:\nPlace Menyoo.asi and menyooStuff (and any other important-looking files) in the GTA V directory.\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let targets: Vec<(&str, &std::path::Path)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
            .collect();
        assert!(
            targets.contains(&("Menyoo.asi", game.as_path())),
            "the ASI goes to the game root: {targets:?}"
        );
        assert!(
            targets.contains(&("menyooStuff", game.join("menyooStuff").as_path())),
            "the data folder keeps its name under the game root: {targets:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_new_folder_called_name_is_part_of_the_destination()
    {
        // "create a new folder called \"enzo02\"" names the folder the payload
        // belongs in; copying the folder's contents straight into dlcpacks
        // would put dlc.rpf where the game never looks for it.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-called-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("Enzo");
        std::fs::create_dir_all(source.join("enzo02")).expect("create fixture");
        std::fs::write(source.join("enzo02").join("dlc.rpf"), b"dlc").expect("write fixture");
        std::fs::write(
            source.join("readme.txt"),
            "Installation:
1.- Go to \"/update/x64/dlcpacks/\", create a new folder called \"enzo02\" and put inside the \"dlc.rpf\" file.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("go to"))
            .expect("the copy step is parsed");
        assert_eq!(copy.source.as_deref(), Some("enzo02"));
        assert_eq!(copy.target.as_deref(), Some("update/x64/dlcpacks/enzo02"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "enzo02"
                && operation.target_root == game.join("update/x64/dlcpacks/enzo02")),
            "the payload keeps its named folder: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_arrow_separated_game_path_keeps_the_named_folder()
    {
        // Readmes write game paths with ">" and put the word "folder" before
        // the quoted name. Both must read as one literal destination, and a
        // later path that goes inside update.rpf stays an archive step.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-arrow-path-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("mvisiongt");
        std::fs::create_dir_all(source.join("mvisiongt").join("Add-On")).expect("create fixture");
        std::fs::write(
            source.join("mvisiongt").join("Add-On").join("dlc.rpf"),
            b"dlc",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("mvisiongt").join("Installation.txt"),
            "Installation:

STEP 1

ADD a new folder \"mvisiongt\" to GTA V > mods > update > x64 > dlcpacks and drop the dlc.rpf located in
the download into the folder.

STEP 2

ADD  -    <item>dlcpacks:\\mvisiongt\\</item>
to the end of the dlc list located GTA V > mods > update > update.rpf > common > data

Copy the new dlclist.xml to GTA V > mods > update > update.rpf > common > data
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("add a new folder"))
            .expect("the step is parsed");
        assert_eq!(copy.source.as_deref(), Some("mvisiongt"));
        assert_eq!(
            copy.target.as_deref(),
            Some("mods/update/x64/dlcpacks/mvisiongt")
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "mvisiongt"
                && operation.target_root == game.join("mods/update/x64/dlcpacks/mvisiongt")),
            "the DLC folder lands inside the mods tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        let dlc_list = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("dlclist"))
            .expect("the dlc-list copy step is recorded");
        assert!(
            dlc_list.source.is_none() && dlc_list.target.is_none(),
            "a destination inside update.rpf is never a loose copy: {}",
            dlc_list.source.as_deref().unwrap_or("none")
        );
        assert!(
            dlc_list
                .confidence_reasons
                .iter()
                .any(|reason| reason.contains("mods/update/update.rpf")),
            "the review names the archive: {:?}",
            dlc_list.confidence_reasons
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn deletion_guidance_does_not_become_a_copy_destination()
    {
        // "delete all original folders in "Myths Maker/CLEO/Myths" and install
        // only these" is guidance about an installed tree; the same sentence
        // must not replace the ModLoader install with a CLEO copy.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-deletion-guidance-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("mythspack");
        std::fs::create_dir_all(source.join("Myths Maker").join("CLEO").join("Animals"))
            .expect("create fixture");
        std::fs::write(
            source.join("Myths Maker").join("CLEO").join("Animals").join("deer.cs"),
            b"script",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Extract the folder \"Myths Maker\" to your Modloader folder.
You can delete all original folders in \"Myths Maker/CLEO/Myths\" and install only these.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let guidance = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("delete"))
            .expect("the deletion sentence is recorded");
        assert!(
            guidance.confidence < crate::settings::readme_auto_confidence(),
            "deletion guidance stays out of the auto plan: {}",
            guidance.confidence
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "Myths Maker"
                && operation.target_root == loader),
            "the author's ModLoader root stands: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_folder_named_without_its_space_still_resolves()
    {
        // "Extract the folder "WheelDetach" to your Modloader folder." names a
        // package folder written "Wheel Detach"; the compact forms match.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-compact-name-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("wheelpack");
        std::fs::create_dir_all(source.join("Wheel Detach")).expect("create fixture");
        std::fs::write(
            source.join("Wheel Detach").join("WheelDetach.SA.asi"),
            b"asi",
        )
        .expect("write fixture");
        std::fs::write(source.join("Wheel Detach").join("WheelDetach.ini"), b"ini")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Extract the folder \"WheelDetach\" to your Modloader folder.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("wheeldetach"))
            .expect("the folder sentence is parsed");
        assert_eq!(copy.source.as_deref(), Some("Wheel Detach"));
        assert_eq!(copy.target.as_deref(), Some("modloader"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "Wheel Detach"
                && operation.target_root == loader),
            "the named folder installs into the loader tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_multiplayer_platform_tree_is_a_choice()
    {
        // A story-mode tree beside a "(For SAMP)" multiplayer tree: the
        // platform folder is a selectable option, not a second install.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-platform-choice-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        std::fs::create_dir_all(source.join("modloader").join("Story")).expect("create fixture");
        std::fs::write(source.join("modloader").join("Story").join("story.dat"), b"story")
            .expect("write fixture");
        std::fs::create_dir_all(source.join("(For SAMP)").join("modloader").join("SAMP"))
            .expect("create fixture");
        std::fs::write(
            source.join("(For SAMP)").join("modloader").join("SAMP").join("samp.dat"),
            b"samp",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.eq_ignore_ascii_case("(For SAMP)")),
            "the SAMP tree is an install-mode choice: {:?}",
            report.option_groups
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("(For SAMP)")),
            "the multiplayer tree is not installed by default: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root.contains("Story")),
            "the story-mode payload installs: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }


    #[test]
    fn a_payload_with_inner_choices_installs_its_other_content()
    {
        // A payload folder that contains option folders must keep installing its
        // non-option content; the options stay selectable and unselected ones
        // are left out (not skipped with the whole payload).
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-inner-choices-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        for (folder, file, body) in a_payload_with_inner_choices_installs_its_other_content_cases()
        {
            let dir = source.join("Pack").join(folder);
            std::fs::create_dir_all(&dir).expect("create fixture");
            std::fs::write(dir.join(file), body).expect("write fixture");
        }
        std::fs::write(source.join("Pack").join("tool.asi"), b"asi").expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("Option 1")),
            "the inner choices are options: {:?}",
            report.option_groups
        );
        let mut options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let default_plan = crate::prelude::build_install_plan(&report, &options);
        let sources: Vec<&str> = default_plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(sources.contains(&"Pack/Base"), "base content installs: {sources:?}");
        assert!(sources.contains(&"Pack/tool.asi"), "the ASI installs: {sources:?}");
        assert!(
            default_plan
                .operations
                .iter()
                .all(|operation| !operation.source_root.contains("Choices")),
            "an unchosen option is not installed: {sources:?}"
        );
        options
            .includes
            .insert("Pack/Choices/Option 2".to_string());
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root == "Pack/Choices/Option 2"),
            "the chosen option installs: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }


    /// Cases for `a_payload_with_inner_choices_installs_its_other_content`, declared apart from the logic that reads them.
    fn a_payload_with_inner_choices_installs_its_other_content_cases() -> Vec<(&'static str, &'static str, &'static str)>
    {
        return vec![ ("Base", "a.dat", "base"), ("Choices/Option 1", "a.txt", "one"), ("Choices/Option 2", "a.txt", "two"),];
    }