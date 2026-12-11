/// Fixture values: the analysis under judgment is what these name.
const SAMPLE_LEVELS: usize = 12;
const SAMPLE_TWO: usize = 2;
const SAMPLE_THREE: usize = 3;
    use super::{
        REVIEW_CONFIDENCE_ASSERTION, has_game_root_mention, has_readme_injectable_table,
        is_streaming_nodes,
    };
    use crate::prelude::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn main_qualified_folder_names_the_game_root()
    {
        assert!(has_game_root_mention(
            "put addonspawner asi and the addonspawner folder in the main gta v folder"
        ));
        assert!(has_game_root_mention(
            "copy the files into the main game directory"
        ));
        assert!(!has_game_root_mention(
            "put the replacement files in the main mods folder"
        ));
    }

    #[test]
    fn gta_iv_scripts_folder_is_one_scripts_root()
    {
        let root = test_root("gta_iv_scripts_root");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
        let package = root.join("script-mod.zip");
        write_zip_package(
            &package,
            &[
                ("scripts/MyScript.net.dll", "dll"),
                ("scripts/MyScript.ini", "config"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let scripts = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root == "scripts")
            .expect("scripts root");
        assert!(scripts.component_paths.contains(&Component::Scripts));
        // No conflicting root: scripts/ must not also be classified as ModLoader
        // content, which would copy the folder into plugins/.
        assert!(!report
            .install_candidates
            .iter()
            .any(|candidate| candidate.source_root == "."));
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_with_table_rows_is_flagged_but_prose_is_not()
    {
        // A handling.cfg-style row has many numeric fields.
        let handling_row = "INFERNUS 1000.0 5000.0 2.0 0.0 0.3 -0.1 75 0.8 0.9 27.0 200.0";
        assert!(has_readme_injectable_table(handling_row));
        // Ordinary prose (and a couple of version numbers) is not flagged.
        let prose = "Install v1.2 into your game. Requires CLEO 4.3. Enjoy!";
        assert!(!has_readme_injectable_table(prose));
        // Comment lines are ignored.
        assert!(!has_readme_injectable_table("; 1 2 3 4 5 6 7 8 9 10"));
    }

    #[test]
    fn a_document_that_declares_installation_is_read_despite_its_name()
    {
        let root = test_root("probe_readme");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("docs.zip");
        write_zip_package(
            &package,
            &[
                (
                    "informations.txt",
                    "Informations\n\nYou need OpenIV to install these files.\n\nInstallation instructions are inside the location named folders.\n",
                ),
                ("config.txt", "speed=1\nvolume=2\n"),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.readmes.iter().any(|path| path.ends_with("informations.txt")),
            "an install-instructions document is a readme: {:?}",
            report.readmes
        );
        assert!(
            !report.readmes.iter().any(|path| path.ends_with("config.txt")),
            "a plain config is not a readme: {:?}",
            report.readmes
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn license_text_is_never_read_as_installation_guidance()
    {
        let root = test_root("license_probe");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("license.zip");
        write_zip_package(
            &package,
            &[
                (
                    "license.txt",
                    "GNU GENERAL PUBLIC LICENSE\n\nThe Corresponding Source includes any Installation Information needed to install and execute modified versions. This is fundamentally incompatible with the aim of protecting users' freedom.\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            !report.readmes.iter().any(|path| path.ends_with("license.txt")),
            "license prose is not a readme even when it says installation: {:?}",
            report.readmes
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn requirement_lines_are_named_and_negations_are_ignored()
    {
        assert!(super::has_negated_requirement(
            "no additional mod like a map loader is needed"
        ));
        assert!(!super::has_negated_requirement(
            "you need openiv to install these files"
        ));
        let root = test_root("requirement_negation");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("readme.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "You need OpenIV to install these files.\nThe added props work like the default ones and no additional mod like a map loader is needed.\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let requires: Vec<&ReadmeInstruction> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Requires)
            .collect();
        let named: Vec<(&str, Option<&str>)> = requires
            .iter()
            .map(|instruction| (instruction.text.as_str(), instruction.target.as_deref()))
            .collect();
        assert!(
            requires
                .iter()
                .any(|instruction| instruction.text.contains("OpenIV")
                    && instruction.target.as_deref() == Some("OpenIV")),
            "the requirement names OpenIV: {named:?}"
        );
        assert!(
            !report
                .readme_instructions
                .iter()
                .any(|instruction| instruction.text.contains("no additional mod")),
            "a negated need is not an instruction"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_choices_that_contain_main_payload_are_not_options()
    {
        let candidates = vec![
            "main files/patch 7/tbogt/common".to_string(),
            "main files/patch 7/tlad/pc".to_string(),
        ];
        assert!(super::is_candidate_ancestor("Main Files/Patch 7", &candidates));
        assert!(!super::is_candidate_ancestor("Optionals/Visual", &candidates));
        assert!(!super::is_candidate_ancestor(
            "Main Files/Patch 7/TBoGT/common",
            &candidates
        ));
    }

    #[test]
    fn prose_alternatives_beside_options_become_an_option_family()
    {
        let root = test_root("prose_options");
        fs::write(root.join("SaintsRowTheThird.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("prose-options.zip");
        write_zip_package(
            &package,
            &[
                (
                    "SR3_Female_Nude_V.2/Readme.txt",
                    "Navigate pubic hair options (Waxed or with Pubic hair) and move files into install folder aswell",
                ),
                ("SR3_Female_Nude_V.2/Pubic Hair/customize_player.asm_pc", "pubic"),
                ("SR3_Female_Nude_V.2/Waxed/customize_player.asm_pc", "waxed"),
                ("SR3_Female_Nude_V.2/Female Asian.str2_pc", "base"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .option_groups
                .iter()
                .any(|group| group.ends_with("Pubic Hair")),
            "the prose names Pubic Hair as a choice: {:?}",
            report.option_groups
        );
        assert!(
            report.option_groups.iter().any(|group| group.ends_with("Waxed")),
            "the prose names Waxed as a choice: {:?}",
            report.option_groups
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_saints_row_file_directly_under_mods_lands_in_mods()
    {
        // A loose file under a Saints Row `Mods/` tree took its own path as
        // its target, and a single-file root's target is the folder it goes
        // into, so it installed at `Mods/items.xtbl/items.xtbl`.
        let root = test_root("sr2_mods_file");
        fs::write(root.join("SR2_pc.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("items.zip");
        write_zip_package(&package, &[("Mods/items.xtbl", "<table/>")]);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let operation = plan
            .operations
            .iter()
            .find(|operation| operation.source_root == "Mods/items.xtbl")
            .expect("the file installs");
        assert_eq!(operation.target_root, root.join("Mods"), "the folder it goes into");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_gta_v_readme_naming_lennys_mod_loader_is_not_san_andreas_modloader()
    {
        // "Mod loader" in a readme meant San Andreas's ModLoader whatever the
        // game. GTA V has no ModLoader and maps that target to the game root,
        // so an LML vehicle went to the root instead of the lml tree.
        let root = test_root("gtav_lml");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("car.zip");
        write_zip_package(
            &package,
            &[
                ("ReadMe.txt", "Copy the MyCar folder into your lml folder (Lenny's Mod Loader)\n"),
                ("MyCar/install.xml", "<install/>"),
                ("MyCar/stream/car.yft", "yft"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| instruction.target.as_deref() != Some("modloader")),
            "no San Andreas ModLoader target on GTA V: {:?}",
            report
                .readme_instructions
                .iter()
                .map(|instruction| &instruction.target)
                .collect::<Vec<_>>()
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_absolute_readme_path_on_the_next_line_becomes_the_target()
    {
        let root = test_root("absolute_target");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("car.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Car/ReadMe.txt",
                    "copy miura folder to
x:/Grand Theft Auto V/update/x64/dlcpacks
",
                ),
                ("Car/miura/dlc.rpf", "dlc"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| matches!(instruction.action, ReadmeAction::Copy))
            .expect("the wrapped instruction is parsed");
        assert!(
            copy.source
                .as_deref()
                .is_some_and(|source| source.ends_with("miura")),
            "source is the named folder: {:?}",
            copy.source
        );
        assert_eq!(
            copy.target.as_deref(),
            Some("update/x64/dlcpacks/miura"),
            "the install-name alias and drive letter are stripped and the named folder kept"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_variant_readme_does_not_borrow_its_sibling_options_files()
    {
        let root = test_root("option_borrow");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("variants.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Mod/ReadMe.txt",
                    "There are two install options: Add-on or Replace.
",
                ),
                ("Mod/Add-on/x64/file.dat", "addon"),
                ("Mod/Add-on/ReadMe.txt", "Extract the x64 folder to the game root.
"),
                ("Mod/Replace/file.dat", "replace"),
                ("Mod/Replace/ReadMe.txt", "To install the car go to x64
"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .option_groups
                .iter()
                .any(|group| group.ends_with("Add-on"))
                && report
                    .option_groups
                    .iter()
                    .any(|group| group.ends_with("Replace")),
            "both variants are options: {:?}",
            report.option_groups
        );
        let replace_sources: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| {
                instruction.source_readme.ends_with("Replace/ReadMe.txt")
                    && matches!(instruction.action, ReadmeAction::Copy)
            })
            .filter_map(|instruction| instruction.source.as_deref())
            .collect();
        assert!(
            replace_sources.iter().all(|source| !source.contains("Add-on")),
            "a Replace readme must not claim the Add-on variant: {replace_sources:?}"
        );
        let addon_sources: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| {
                instruction.source_readme.ends_with("Add-on/ReadMe.txt")
                    && matches!(instruction.action, ReadmeAction::Copy)
            })
            .filter_map(|instruction| instruction.source.as_deref())
            .collect();
        assert!(
            addon_sources.iter().any(|source| source.contains("Add-on")),
            "an Add-on readme keeps its own folder: {addon_sources:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn instruction_documents_are_ordered_before_readme_named_samples()
    {
        let root = test_root("probe_readme_order");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("many.zip");
        let mut entries: Vec<(String, String)> = Vec::new();
        for index in 0..SAMPLE_LEVELS
        {
            entries.push((format!("docs/readme{index}.txt"), "hello".to_string()));
        }
        entries.push((
            "informations.txt".to_string(),
            "Installation: copy the files to the game folder.".to_string(),
        ));
        let borrowed: Vec<(&str, &str)> = entries
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str()))
            .collect();
        write_zip_package(&package, &borrowed);

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readmes
                .first()
                .is_some_and(|path| path.ends_with("informations.txt")),
            "the content-detected instructions lead the bounded sample: {:?}",
            report.readmes
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_named_download_file_does_not_borrow_a_package_folder()
    {
        let root = test_root("named_download_file");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("enb.zip");
        write_zip_package(
            &package,
            &[
                (
                    "ENB Files (READ or nothing will work!).txt",
                    "You'll need to download ENB's \"d3d9.dll\" file.\n\nInstallation:\n\n1. Open up the \"Wrapper version\" folder from the downloaded .zip file\n\n2. ONLY move \"d3d9.dll\" from the Wrapper version folder to your GTA IV main folder\n",
                ),
                ("Optionals/readme.ini", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let move_instruction = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.contains("ONLY move"))
            .expect("the move line is read as an instruction");
        assert_eq!(move_instruction.action, ReadmeAction::Copy);
        assert_eq!(
            move_instruction.source, None,
            "a file named from a download must not borrow an unrelated package folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_incompatibility_list_becomes_readme_conflict_evidence()
    {
        let root = test_root("incompatible_mods");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("preset.zip");
        write_zip_package(
            &package,
            &[
                ("d3d9.dll", "dll"),
                (
                    "Incompatible Mods.txt",
                    "These mods are NOT compatible with this preset:\n-DXVK, DxWrapper\n-Latest FusionFix\n-Any other ENB preset\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let conflicts: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Conflict)
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            conflicts.iter().any(|text| text.contains("NOT compatible")),
            "the heading is conflict evidence: {conflicts:?}"
        );
        assert!(
            conflicts.iter().any(|text| text.contains("DXVK")),
            "list items inherit the paragraph's incompatibility: {conflicts:?}"
        );
        assert!(
            conflicts.iter().any(|text| text.contains("FusionFix")),
            "every list item is evidence: {conflicts:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_inherited_conflict_quotes_the_rule_not_just_the_label()
    {
        let root = test_root("inherited_conflict");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("options.zip");
        write_zip_package(
            &package,
            &[(
                "readme.txt",
                "Options\n* Nude Mod\nRemoves the pixelation effects so you can see naughty bits. Client side only\n## WARNING Incompatible with German version!\n",
            )],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let conflicts: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Conflict)
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            conflicts.iter().any(|text| text.contains("Nude Mod")
                && text.contains("Incompatible with German version")),
            "the inherited entry quotes the author's rule: {conflicts:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_that_rejects_modloader_places_the_payload_in_the_game_tree()
    {
        let root = test_root("modloader_veto");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("veto.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme (or die).txt",
                    "Extract the files to your GTA SA folder (not compatible with ModLoader installation).\n",
                ),
                ("FirstPerson.asi", "asi"),
                ("FirstPerson.ini", "ini"),
                ("data/fonts/fp_font.dat", "dat"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let strategies: Vec<&str> = report
            .install_candidates
            .iter()
            .map(|candidate| candidate.target_strategy.as_str())
            .collect();
        assert!(
            strategies.iter().all(|strategy| !strategy.contains("modloader")),
            "the readme veto removes every loader root: {strategies:?}"
        );
        let whole_package = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root == ".")
            .expect("the payload is one game-tree root");
        assert!(
            whole_package.component_paths.contains(&Component::Asi),
            "the absorbed ASI evidence is kept: {:?}",
            whole_package.component_paths
        );
        assert!(
            !report
                .install_candidates
                .iter()
                .any(|candidate| candidate.source_root == "FirstPerson.asi"),
            "a file already covered by the whole-package root is not planned twice"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn streaming_nodes_files_are_recognized()
    {
        assert!(is_streaming_nodes("modloader/x/nodes0.dat"));
        assert!(is_streaming_nodes("NODES63.DAT"));
        assert!(!is_streaming_nodes("nodes.dat"));
        assert!(!is_streaming_nodes("handling.cfg"));
    }

    #[test]
    fn readme_table_injection_becomes_a_package_risk()
    {
        let root = test_root("readme_injection_risk");
        let package = root.join("carpack.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Paste this handling line:\nINFERNUS 1000.0 5000.0 2.0 0.0 0.3 -0.1 75 0.8 0.9 27.0 200.0 10.0",
                ),
                ("infernus.dff", "model"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .risks
                .iter()
                .any(|r| r.contains("std.data scans .txt")),
            "risks: {:?}",
            report.risks
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_roots_are_parsed_and_preferred_over_heuristics()
    {
        let root = test_root("wrap_manifest");
        let package = root.join("explicit.wrap");
        write_zip_package(
            &package,
            &[
                (
                    "wrap.json",
                    r#"{
                        "install_roots": [
                            {
                                "source": "files/CLEO",
                                "target": "CLEO",
                                "kind": "cleo",
                                "notes": ["declared by manifest"]
                            }
                        ]
                    }"#,
                ),
                (
                    "README.txt",
                    "Copy the CLEO folder to your game root. Requires CLEO.",
                ),
                ("files/CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.manifest_roots.len(), 1);
        assert_eq!(report.readme_documents.len(), 1);
        assert!(report.readme_documents[0].text.contains("Requires CLEO"));
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "files/CLEO");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        assert_eq!(plan.operations[0].notes, vec!["declared by manifest"]);
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_without_manifest_is_rejected()
    {
        let root = test_root("wrap_missing_manifest");
        let package = root.join("missing.wrap");
        write_zip_package(&package, &[("CLEO/gravityfix.cs", "script")]);

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("must contain wrap.json"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_validation_reports_bad_roots()
    {
        let root = test_root("wrap_bad_manifest");
        let package = root.join("bad.wrap");
        write_zip_package(
            &package,
            &[(
                "wrap.json",
                r#"{
                    "install_roots": [
                        {
                            "source": "../outside",
                            "target": "CLEO",
                            "kind": "cleo"
                        }
                    ]
                }"#,
            )],
        );

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("install_roots[0].source"));
        assert!(err.contains("relative package path"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_validation_requires_existing_source()
    {
        let root = test_root("wrap_missing_source");
        let package = root.join("missing-source.wrap");
        write_zip_package(
            &package,
            &[(
                "wrap.json",
                r#"{
                    "install_roots": [
                        {
                            "source": "files/CLEO",
                            "target": "CLEO",
                            "kind": "cleo"
                        }
                    ]
                }"#,
            )],
        );

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("source does not exist"));
        assert!(err.contains("files/CLEO"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn messy_readme_copy_instruction_drives_plan_when_confident()
    {
        let root = test_root("readme_instruction");
        let package = root.join("messy.zip");
        write_zip_package(
            &package,
            &[
                (
                    "InstallEN.txt",
                    "Manual install:\n- Transfer the contents of the folder CLEO into your GTA SA directory.",
                ),
                ("CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        // Inject explicit thresholds so plan inclusion depends only on the code
        // under test, not on the developer's local config file.
        let plan = crate::planning::build::build_install_plan_with(
            &report,
            &options,
            crate::settings::ReadmeThresholds::default(),
        );

        assert_eq!(report.readme_instructions.len(), 1);
        assert_eq!(
            report.readme_instructions[0].source.as_deref(),
            Some("CLEO")
        );
        assert_eq!(
            report.readme_instructions[0].target.as_deref(),
            Some("CLEO")
        );
        assert!(report.readme_instructions[0].confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "CLEO");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        assert!(plan.operations[0].notes[0].contains("readme evidence"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn vague_readme_instruction_does_not_override_heuristics()
    {
        let root = test_root("vague_readme_instruction");
        let package = root.join("vague.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Install the files as usual."),
                ("CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::planning::build::build_install_plan_with(
            &report,
            &options,
            crate::settings::ReadmeThresholds::default(),
        );

        assert_eq!(report.readme_instructions.len(), 1);
        assert!(report.readme_instructions[0].confidence < REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "CLEO");
        assert!(
            !plan.operations[0]
                .notes
                .iter()
                .any(|note| note.contains("readme evidence"))
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn generic_install_guidance_is_not_a_copy_instruction()
    {
        let root = test_root("readme_generic_guidance");
        let package = root.join("generic.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "How to install CLEO mods:\n\
                     The CLEO mods can be installed in the CLEO folder or inside modloader.",
                ),
                ("CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");

        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| instruction.action != ReadmeAction::Copy),
            "generic how-to prose must not become a placement instruction"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn negated_placement_is_not_a_copy_instruction()
    {
        let root = test_root("readme_negated_placement");
        let package = root.join("negated.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Extract the files to your GTA SA folder.\n\
                     Can't be installed on ModLoader, as this mod needs to be loaded first.",
                ),
                ("CrashInfo.SA.asi", "asi"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");

        let negated = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.contains("Can't be installed"))
            .expect("the negation line is still captured as a do-not-install note");
        assert_eq!(negated.action, ReadmeAction::DoNotInstall);
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| instruction.action != ReadmeAction::Copy
                    || !instruction.text.contains("Can't be installed")),
            "a negated placement must never become a copy root"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_infers_missing_cleo_source_from_package_contents()
    {
        let root = test_root("readme_infer_cleo_source");
        let package = root.join("cleo-source.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Copy the files into the CLEO folder."),
                ("scripts/gravityfix.cs", "script"),
                ("scripts/gravityfix.fxt", "text"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.readme_instructions.len(), 1);
        assert_eq!(
            report.readme_instructions[0].source.as_deref(),
            Some("scripts")
        );
        assert_eq!(
            report.readme_instructions[0].target.as_deref(),
            Some("CLEO")
        );
        assert!(report.readme_instructions[0].confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert!(
            report.readme_instructions[0]
                .confidence_reasons
                .iter()
                .any(|reason| reason.contains("package contents"))
        );
        // The instruction names "scripts" as a whole, but the package mixes a
        // CLEO script with CLEO text. Each file keeps its own destination
        // instead of both being copied into one folder.
        assert_eq!(plan.operations.len(), SAMPLE_TWO);
        let script = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("gravityfix.cs"))
            .expect("the CLEO script gets its own operation");
        assert_eq!(script.target_root, root.join("CLEO"));
        let text = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("gravityfix.fxt"))
            .expect("the CLEO text gets its own operation");
        assert_eq!(text.target_root, root.join("CLEO").join("cleo_text"));
        assert!(
            script
                .notes
                .iter()
                .any(|note| note.contains("split install")),
            "the split is explained on the operation"
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_normalizes_weird_formatting_and_fuzzy_root_targets()
    {
        let root = test_root("readme_weird_formatting");
        let package = root.join("root-asi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "INSTALLATION:\n* DRAG-and-DROP the ASI files -> the folder where gta_sa.exe is.",
                ),
                ("plugin/limit_adjuster.asi", "asi"),
                ("plugin/limit_adjuster.ini", "ini"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.readme_instructions.len(), 1);
        let instruction = &report.readme_instructions[0];
        assert_eq!(instruction.source.as_deref(), Some("plugin"));
        assert_eq!(instruction.target.as_deref(), Some("."));
        assert!(instruction.normalized_text.contains("drag and drop"));
        assert!(instruction.normalized_text.contains("gta sa exe"));
        assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "plugin");
        assert_eq!(plan.operations[0].target_root, root);
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

#[test]
    fn an_authors_named_folder_root_outranks_per_file_notes()
    {
        let root = test_root("readme_folder_root");
        let package = root.join("skygfx.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme (or die).txt",
                    "Extract the \"SkyGfx\" folder to the ModLoader folder.\nPlace \"skygfx.asi\" in the game folder.\n",
                ),
                ("SkyGfx/skygfx.asi", "asi"),
                ("SkyGfx/skygfx1.ini", "ini"),
                ("SkyGfx/data/colorcycle.dat", "dat"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let operations: Vec<(&str, &Path)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
            .collect();
        assert_eq!(
            plan.operations.len(),
            1,
            "the author's folder is one root, not one root per file: {operations:?}"
        );
        assert_eq!(plan.operations[0].source_root, "SkyGfx");
        assert_eq!(plan.operations[0].target_kind, TargetKind::ModLoader);
        assert_eq!(
            plan.operations[0].target_root.parent(),
            Some(root.join("modloader").as_path())
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_prefers_the_folder_beside_it_over_a_nested_namesake()
    {
        let candidates = vec![
            "Proper Fixes".to_string(),
            "(optionals)/(optional - Avery)/Proper Fixes".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "",
            ),
            Some("Proper Fixes".to_string()),
            "the root readme means the root folder, not an option's namesake"
        );
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "(optionals)/(optional - Avery)",
            ),
            Some("(optionals)/(optional - Avery)/Proper Fixes".to_string()),
            "a readme inside the option uses the folder beside it"
        );
    }

    #[test]
    fn an_ambiguous_namesake_is_not_guessed_as_a_source()
    {
        let candidates = vec![
            "first/Proper Fixes".to_string(),
            "second/Proper Fixes".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "",
            ),
            None,
            "two namesakes and no readme-relative match is left for review"
        );
    }

    #[test]
    fn a_line_that_spells_the_nested_path_still_wins_by_specificity()
    {
        let candidates = vec![
            "Proper Fixes".to_string(),
            "(optionals)/(optional - Avery)/Proper Fixes".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "copy (optionals)/(optional - avery)/proper fixes to the modloader folder.",
                &candidates,
                "",
            ),
            Some("(optionals)/(optional - Avery)/Proper Fixes".to_string()),
            "a written-out path selects that folder regardless of the readme"
        );
    }

    #[test]
    fn quoted_and_lossy_folder_names_match_their_candidate()
    {
        assert!(super::has_line_token(super::LineNeedle {
            line: "extract the folder \"models\" to the game folder",
            needle: "models",
        }));
        assert!(super::has_line_token(super::LineNeedle {
            line: "copy the contents the \u{fffd}-main\u{fffd} in your gta san andreas",
            needle: "-main",
        }));
        assert!(super::has_line_token(super::LineNeedle {
            line: "replace (models) now",
            needle: "models",
        }));
    }

    #[test]
    fn the_game_name_names_the_install_folder_but_a_subfolder_does_not()
    {
        let aliases = super::game_name_aliases("GTA IV / EFLC");
        assert_eq!(aliases, vec!["gta iv".to_string(), "eflc".to_string()]);
        assert!(super::names_install_folder(
            "copy the contents of data in your gta iv",
            &aliases
        ));
        assert!(
            !super::names_install_folder(r"copy the contents of data to gta iv\modloader", &aliases),
            "a path after the game name names a subfolder, not the root"
        );
        assert!(!super::names_install_folder("copy the contents to the mods folder", &aliases));
    }

    #[test]
    fn a_readme_placed_folder_replaces_the_loader_mirror()
    {
        let root = test_root("readme_placement");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("enb.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Mod/Installation.txt",
                    "Installation:\nENG:\n-Copy the contents the \"-Main\" in your GTA San Andreas\n",
                ),
                ("Mod/-Main/enbseries.asi", "asi"),
                ("Mod/-Main/enbseries.ini", "[GLOBAL]\nUseEffect=true\n"),
                ("Mod/-Main/d3d9.dll", "proxy"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.source.as_deref().is_some_and(|source| source.ends_with("-Main")))
            .expect("the install sentence names -Main");
        assert_eq!(copy.target.as_deref(), Some("."));
        assert!(
            copy.confidence >= crate::settings::readme_auto_confidence(),
            "the sentence is confident enough to act on: {}",
            copy.confidence
        );
        let placed = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root.ends_with("-Main"))
            .expect("the folder has a candidate");
        assert_eq!(
            placed.target_strategy,
            super::README_PLACEMENT_TARGET_STRATEGY,
            "the loader mirror is replaced by the readme placement"
        );
        assert_eq!(
            placed.file_count, SAMPLE_TWO,
            "the whole folder is one root; the runtime DLL stays out of ordinary copies"
        );
        assert!(
            !placed
                .file_paths
                .iter()
                .any(|path| path.ends_with("d3d9.dll")),
            "loader proxies are runtime content, not ordinary folder files"
        );
        assert!(
            report
                .context_hints
                .iter()
                .any(|hint| hint.contains("loader mirror was dropped"))
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_payload_named_before_the_destination_is_the_source()
    {
        let candidates = vec![
            "to modloader".to_string(),
            "to modloader/GTA VEHICLE SOUNDS".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "1 put gta vehicle sounds to modloader folder",
                &candidates,
                "",
            ),
            Some("to modloader/GTA VEHICLE SOUNDS".to_string()),
            "the named folder is the source; the destination wrapper is not"
        );
    }

    #[test]
    fn a_url_is_not_read_as_an_install_destination()
    {
        let normalized = super::normalize_readme_line(
            "Download: https://example.com/modloader-priority-tutorial",
        );
        assert!(
            !normalized.contains("modloader"),
            "URL words are links, not destinations: {normalized}"
        );
        assert!(normalized.contains("download"));
    }

    #[test]
    fn an_advice_line_with_a_tutorial_url_is_not_an_auto_install()
    {
        let root = test_root("readme_advice_url");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("vehicles.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Leiame.txt",
                    "Instruções:\nExtraia a pasta \"Proper Vehicles Retex\" para a pasta do ModLoader.\n\nÉ recomendado diminuir a prioridade desta pasta caso você queira em seguida instalar novos veículos:\nhttps://example.com/modloader-priority-tutorial\n",
                ),
                ("Proper Vehicles Retex/a.txd", "txd"),
                ("ECG - VehicleTXD/b.txd", "txd"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let auto_confidence = crate::settings::readme_auto_confidence();
        let advice = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.text.to_ascii_lowercase().contains("recomendado"))
            .collect::<Vec<_>>();
        assert_eq!(advice.len(), 1, "the advice line is parsed once");
        assert!(
            advice[0].confidence < auto_confidence,
            "advice over a tutorial link is not an auto-install: {}",
            advice[0].confidence
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn change_log_names_are_recognized()
    {
        assert!(super::is_change_log_document("modloader/.data/CHANGELOG.md"));
        assert!(super::is_change_log_document("Release_Notes.txt"));
        assert!(super::is_change_log_document("whats-new.md"));
        assert!(!super::is_change_log_document("Readme.txt"));
        assert!(!super::is_change_log_document("Leia-me.txt"));
    }

    #[test]
    fn changelog_prose_is_not_an_install_instruction()
    {
        let root = test_root("changelog_instructions");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Installation:\nExtract the \"Loader\" folder to your game directory.\n",
                ),
                (
                    "CHANGELOG.md",
                    "* CLEO files aren't copied and pasted anymore, they're injected into CLEO.asi searches\n",
                ),
                ("Loader/loader.asi", "asi"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| !instruction.source_readme.to_ascii_lowercase().contains("changelog")),
            "a changelog's fixed/copied lines are not install steps"
        );
        assert!(
            report
                .readme_instructions
                .iter()
                .any(|instruction| instruction.source_readme.contains("README")),
            "the real readme still contributes"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_modloader_asi_is_a_bootstrap_root_not_loader_content()
    {
        let root = test_root("loader_asi_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                ("modloader.asi", "asi"),
                ("modloader/.data/config.txt", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let loader = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("modloader.asi"))
            .expect("the loader ASI is planned");
        assert_eq!(
            loader.target_root, root,
            "an ASI loader must find the ModLoader ASI at the game root"
        );
        assert!(
            plan.operations.iter().all(|operation| {
                !operation.source_root.eq_ignore_ascii_case("modloader.asi")
                    || !operation.target_root.starts_with(root.join("modloader"))
            }),
            "the loader itself is never installed inside its own loader folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn loader_usage_prose_is_not_an_install_instruction()
    {
        let root = test_root("loader_usage");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Mod Loader is an ASI Plugin that adds an easy way to install and uninstall your modifications.\n\
                     The usage is simple, you just have to create one or more folders inside modloader directory and then drop the mod contents there.\n\
                     To install a mod in Mod Loader, just extract the contents of the mod into a folder inside modloader directory.\n\
                     Then just extract modloader.asi and modloader folder into your game directory.\n",
                ),
                ("modloader.asi", "asi"),
                ("modloader/.data/config.txt", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let usage = report
            .readme_instructions
            .iter()
            .filter(|instruction| {
                let text = instruction.text.to_ascii_lowercase();
                text.contains("install and uninstall")
                    || text.contains("usage is simple")
                    || text.contains("install a mod in")
            })
            .count();
        assert_eq!(usage, 0, "usage prose teaches installing other mods");
        let real = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("then just extract"))
            .expect("the real placement sentence still parses");
        assert_eq!(
            real.target.as_deref(),
            Some("modloader"),
            "the folder keeps its name under the game root; a bare . would flatten it"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder()
    {
        let root = test_root("multi_folder_drag_drop");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("hd.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Drag and drop \"models,anim,data\" folders into your GTA SA directory.
",
                ),
                ("models/ped.dff", "model"),
                ("anim/ped.ifp", "anim"),
                ("data/ped.dat", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let drag: Vec<_> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.text.to_ascii_lowercase().contains("drag and drop"))
            .collect();
        assert_eq!(drag.len(), SAMPLE_THREE, "one instruction per named folder");
        let pairs: Vec<(Option<&str>, Option<&str>)> = drag
            .iter()
            .map(|instruction| (instruction.source.as_deref(), instruction.target.as_deref()))
            .collect();
        for folder in ["models", "anim", "data"]
        {
            assert!(
                pairs.contains(&(Some(folder), Some(folder))),
                "{folder} keeps its own name under the game root: {pairs:?}"
            );
        }
        for instruction in &drag
        {
            assert!(
                instruction.confidence >= crate::settings::readme_auto_confidence(),
                "a resolved folder is applied: {}",
                instruction.confidence
            );
        }
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        // GTA SA: asset folders live in the package's ModLoader tree.
        let loader = root
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        for folder in ["models", "anim", "data"]
        {
            assert!(
                plan.operations
                    .iter()
                    .any(|operation| operation.source_root == folder
                        && operation.target_root == loader.join(folder)),
                "{folder} installs under its own name in the loader tree: {:?}",
                plan.operations
                    .iter()
                    .map(|operation| (&operation.source_root, &operation.target_root))
                    .collect::<Vec<_>>()
            );
        }
        assert!(
            plan.operations
                .iter()
                .all(|operation| operation.target_root != root.join("data")
                    || operation.source_root == "data"),
            "models is never sent into data"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_multi_folder_line_with_a_missing_folder_stays_for_review()
    {
        let root = test_root("multi_folder_missing");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("hd.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Drag and drop \"models,anim,data\" folders into your GTA SA directory.
",
                ),
                ("models/ped.dff", "model"),
                ("data/ped.dat", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let drag = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("drag and drop"))
            .expect("the sentence is recorded for review");
        assert!(
            drag.source.is_none() && drag.target.is_none(),
            "a partial list is not applied as a guess"
        );
        assert!(
            drag.confidence < crate::settings::readme_auto_confidence(),
            "the line is not auto-applied: {}",
            drag.confidence
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_installer_line_is_not_a_copy_instruction()
    {
        let root = test_root("run_installer_line");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("ehi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Installation:\nRun the \"INSTALL - EHI.bat\" file located in the root game folder.\n",
                ),
                ("Mod/map.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| !instruction.text.to_ascii_lowercase().contains(".bat")),
            "running an installer script is a manual step, not a copy"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
