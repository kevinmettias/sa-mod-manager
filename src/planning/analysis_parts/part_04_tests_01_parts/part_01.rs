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
    fn text_outside_ascii_before_needed_does_not_stop_a_readme_being_read()
    {
        // The negation check looks back a fixed number of bytes before
        // "needed". A character outside ASCII straddling that point (accented
        // text, Cyrillic, a symbol) made the slice cut through it, and reading
        // the readme panicked: the package could not be analysed or imported.
        const WINDOW_PADDING: std::ops::Range<usize> = 70..90;
        for wide in ['\u{e9}', '\u{20ac}', '\u{1f600}']
        {
            for pad in WINDOW_PADDING
            {
                let line = format!("{wide}{}needed", "a".repeat(pad));
                assert!(!super::has_negated_requirement(&line), "{line}");
            }
        }
        // As an import reads it: a readme line in Cyrillic that needs a mod.
        const CYRILLIC_LETTERS: usize = 45;
        let root = test_root("requirement_wide_window");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("readme.zip");
        let readme = format!("x {} needed\n", "\u{43c}".repeat(CYRILLIC_LETTERS));
        write_zip_package(&package, &[("readme.txt", readme.as_str()), ("CLEO/script.cs", "x")]);
        analyze_package(&package, &root).expect("the readme is read");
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
