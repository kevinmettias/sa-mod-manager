
    #[test]
    fn a_navigate_to_folder_completes_the_next_drop_line()
    {
        // A step header names the folder once ("Navigate to \common\data");
        // the following line says only "into the folder". The header's folder
        // is the destination, and the files the refined root leaves out of the
        // plan stay visible as manual steps.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-step-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("SupremacyArms");
        std::fs::create_dir_all(source.join("Files").join("Weapon Specs")).expect("create fixture");
        std::fs::create_dir_all(source.join("Files").join("Models").join("weapons.img"))
            .expect("create fixture");
        std::fs::write(
            source.join("Files").join("Weapon Specs").join("WeaponInfo.xml"),
            b"<xml/>",
        )
        .expect("write fixture");
        std::fs::write(
            source
                .join("Files")
                .join("Models")
                .join("weapons.img")
                .join("w_pumpshot.wdr"),
            b"model",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
Navigate to \\common\\data
Drag & drop contents of the Weapon Specs folder into the folder
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("weapon specs folder"))
            .expect("the drop line is parsed");
        assert_eq!(copy.source.as_deref(), Some("Files/Weapon Specs"));
        assert_eq!(copy.target.as_deref(), Some("common/data"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let operation = plan
            .operations
            .iter()
            .find(|operation| operation.source_root == "Files/Weapon Specs")
            .expect("the readme root is planned");
        assert_eq!(operation.target_root, game.join("common/data"));
        let recovered = crate::prelude::recovered_manual_payloads(
            &report,
            &report.manual_payloads,
            &plan,
        );
        let model = recovered
            .iter()
            .find(|payload| payload.path.ends_with("w_pumpshot.wdr"))
            .expect("the model the refined root left out is not dropped");
        assert_eq!(model.tool, "OpenIV");
        assert!(
            recovered
                .iter()
                .all(|payload| !payload.path.ends_with("WeaponInfo.xml")),
            "the planned file is not also a manual step"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }




    #[test]
    fn an_opened_archive_is_the_destination_of_the_next_drag_line()
    {
        // The header opens the archive and says where it lives; the drag line
        // says only "into the archive". The files belong to that archive, even
        // when their names carry no extension the extension rules know.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-step-archive-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("SupremacyArms");
        std::fs::create_dir_all(source.join("Sounds")).expect("create fixture");
        for name in an_opened_archive_is_the_destination_of_the_next_drag_line_cases()
        {
            std::fs::write(source.join("Sounds").join(name), b"audio").expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
Open resident.rpf located in \\pc\\audio\\Sfx
Enable Edit mode
Drag & drop contents of the Sounds folder into the archive
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        for name in an_opened_archive_is_the_destination_of_the_next_drag_line_cases_2()
        {
            let payload = report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(name))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("{name} is a manual payload"));
            assert_eq!(payload.tool, "OpenIV");
            assert!(
                payload.reason.contains("pc/audio/Sfx/resident.rpf"),
                "the step header's archive is the destination: {}",
                payload.reason
            );
            assert!(
                payload
                    .readme_evidence
                    .as_deref()
                    .is_some_and(|evidence| evidence.contains("Drag & drop")),
                "the drag line is the evidence: {:?}",
                payload.readme_evidence
            );
        }
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }




    /// Cases for `an_opened_archive_is_the_destination_of_the_next_drag_line`, declared apart from the logic that reads them.
    fn an_opened_archive_is_the_destination_of_the_next_drag_line_cases() -> Vec<&'static str>
    {
        return vec!["WEAPONS", "EXPLOSIONS"];
    }

    /// Cases for `an_opened_archive_is_the_destination_of_the_next_drag_line`, declared apart from the logic that reads them.
    fn an_opened_archive_is_the_destination_of_the_next_drag_line_cases_2() -> Vec<&'static str>
    {
        return vec!["WEAPONS", "EXPLOSIONS"];
    }


    #[test]
    fn a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy()
    {
        // The readme says to move a folder's files into a container archive
        // (`pc/anim/anim.img`). That is an OpenIV insertion, not a copy to a
        // folder named after the archive, and no loose copy may be planned.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-archive-destination-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("Rivers");
        std::fs::create_dir_all(source.join("anims")).expect("create fixture");
        for wad in a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy_cases()
        {
            std::fs::write(source.join("anims").join(wad), b"wad").expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Instalation:\nFor GTA 4: Transfer files from anims folder: GTAIV // pc // anim // anim.img\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("transfer files"))
            .expect("the archive line is recorded");
        assert!(
            copy.source.is_none() && copy.target.is_none(),
            "an archive destination is never a loose folder copy: {}",
            copy.source.as_deref().unwrap_or("none")
        );
        assert!(
            copy.confidence_reasons
                .iter()
                .any(|reason| reason.contains("pc/anim/anim.img")),
            "the review names the archive it belongs in: {:?}",
            copy.confidence_reasons
        );
        for wad in a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy_cases_2()
        {
            let payload = report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(wad))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("{wad} is a manual payload"));
            assert_eq!(payload.tool, "OpenIV");
            assert!(
                payload
                    .readme_evidence
                    .as_deref()
                    .is_some_and(|evidence| evidence.contains("anim.img")),
                "the evidence line names the destination archive: {:?}",
                payload.readme_evidence
            );
        }
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }



    /// Cases for `a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy`, declared apart from the logic that reads them.
    fn a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy_cases() -> Vec<&'static str>
    {
        return vec!["melee_player_ground.wad", "move_injured_lower.wad"];
    }

    /// Cases for `a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy`, declared apart from the logic that reads them.
    fn a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy_cases_2() -> Vec<&'static str>
    {
        return vec!["melee_player_ground.wad", "move_injured_lower.wad"];
    }

    #[test]
    fn a_folder_the_readme_says_to_create_is_part_of_the_destination()
    {
        // "create a folder called mycar in mods/update/x64/dlcpacks and put
        // dlc.rpf there": the created folder was not part of the destination
        // unless it was the package's own folder name, so dlc.rpf was copied
        // straight into dlcpacks/, where the game never loads it and the next
        // add-on of the same shape overwrites it.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-created-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("Car");
        std::fs::create_dir_all(&source).expect("create fixture");
        std::fs::write(source.join("dlc.rpf"), b"dlc").expect("write fixture");
        std::fs::write(
            source.join("readme.txt"),
            "Install: create a folder called mycar in mods/update/x64/dlcpacks and put dlc.rpf there.\n",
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
        let targets: Vec<_> = plan
            .operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect();
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.target_root == game.join("mods/update/x64/dlcpacks/mycar")),
            "dlc.rpf goes into the folder the readme creates: {targets:?}"
        );
        assert!(
            !plan.operations
                .iter()
                .any(|operation| operation.target_root == game.join("mods/update/x64/dlcpacks")),
            "nothing lands loose in dlcpacks/: {targets:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_readme_naming_the_scripts_folder_installs_there()
    {
        // A GTA V .NET script ships as a bare MyScript.dll whose readme says
        // "put MyScript.dll and MyScript.ini in your scripts folder". The
        // scripts folder was no destination the parser knew, so the step had
        // no target and the script installed nothing.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-scripts-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("MyScript");
        std::fs::create_dir_all(&source).expect("create fixture");
        std::fs::write(source.join("MyScript.dll"), b"dll").expect("write fixture");
        std::fs::write(source.join("MyScript.ini"), b"[a]").expect("write fixture");
        std::fs::write(
            source.join("readme.txt"),
            "Installation: put MyScript.dll and MyScript.ini in your scripts folder.\n",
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
        let files: usize = plan
            .operations
            .iter()
            .filter(|operation| operation.target_root == game.join("scripts"))
            .map(|operation| operation.file_count)
            .sum();
        let targets: Vec<_> = plan
            .operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect();
        let shipped = ["MyScript.dll", "MyScript.ini"];
        assert_eq!(files, shipped.len(), "both files go to scripts/: {targets:?}");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_named_file_inside_a_mirrored_destination_is_not_nested_twice()
    {
        // "Copy handling.dat to GTAIV/common/data" in a package whose wrapper
        // `Handling/` mirrors common/data: the file's words also spell the
        // wrapper, which became the source, so its whole tree was copied into
        // common/data and handling.dat landed in common/data/common/data,
        // where the game never reads it, with the readme beside it.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-mirrored-destination-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("package");
        let wrapper = package.join("Handling");
        std::fs::create_dir_all(wrapper.join("common").join("data")).expect("create fixture");
        std::fs::write(wrapper.join("common").join("data").join("handling.dat"), b"h").expect("write fixture");
        std::fs::write(wrapper.join("readme.txt"), "Copy handling.dat to GTAIV/common/data and replace.\n")
            .expect("write fixture");
        let report = crate::prelude::analyze_package(&package, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let placements: Vec<_> = plan
            .operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect();
        let file = "Handling/common/data/handling.dat";
        let landed: Vec<std::path::PathBuf> = plan
            .operations
            .iter()
            .filter_map(|operation| {
                if operation.source_root.eq_ignore_ascii_case(file)
                {
                    return Some(operation.target_root.join("handling.dat"));
                }
                let prefix = format!("{}/", operation.source_root.to_ascii_lowercase());
                let relative = file.to_ascii_lowercase().strip_prefix(&prefix)?.to_string();
                return Some(operation.target_root.join(relative));
            })
            .collect();
        let expected = game.join("common").join("data").join("handling.dat");
        assert_eq!(landed, vec![expected], "handling.dat lands in common/data once: {placements:?}");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
