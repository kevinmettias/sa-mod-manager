//! Tests for which readme lines become copy steps, and which prose, advice and offers do not.

use crate::prelude::FixtureValue;
use super::*;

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
fn messy_readme_copy_instruction_drives_plan_when_confident()
{
    let root = test_root("readme_instruction");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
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

    let [instruction] = report.readme_instructions.as_slice() else {
        panic!("expected one readme instruction, got {}", report.readme_instructions.len());
    };
    assert_eq!(instruction.source.as_deref(), Some("CLEO"));
    assert_eq!(instruction.target.as_deref(), Some("CLEO"));
    assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
    let [operation] = plan.operations.as_slice() else {
        panic!("expected one operation, got {}", plan.operations.len());
    };
    assert_eq!(operation.source_root, "CLEO");
    assert_eq!(operation.target_root, root.join("CLEO"));
    assert!(operation.notes.first().expect("a note on the operation").contains("readme evidence"));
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

    let [instruction] = report.readme_instructions.as_slice() else {
        panic!("expected one readme instruction, got {}", report.readme_instructions.len());
    };
    assert!(instruction.confidence < REVIEW_CONFIDENCE_ASSERTION);
    let [operation] = plan.operations.as_slice() else {
        panic!("expected one operation, got {}", plan.operations.len());
    };
    assert_eq!(operation.source_root, "CLEO");
    assert!(
        !operation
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
    let [advice] = advice.as_slice() else {
        panic!("the advice line is parsed once, got {}", advice.len());
    };
    assert!(
        advice.confidence < auto_confidence,
        "advice over a tutorial link is not an auto-install: {}",
        advice.confidence
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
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

#[test]
fn a_readme_step_offered_as_a_choice_is_not_installed_by_default()
{
    // "If you want the night version, copy the Night folder" and
    // "Optionally, copy the Night folder" offer a choice. The first was
    // read as an optional-content note about the main folder, so the night
    // folder dropped out of the plan without being offered; the second
    // was not read as optional at all, and the night texture was installed
    // over the main one by default. A "(Optional)" step was taken for a
    // section heading and never read as a step.
    let root = test_root("readme_offered_choice");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let lines = [
        "If you want the night version, copy the \"Night\" folder to your modloader folder too.",
        "Optionally, copy the \"Night\" folder to your modloader folder.",
        "2. (Optional) Copy the \"Night\" folder to your modloader folder.",
    ];
    for (index, line) in lines.iter().enumerate()
    {
        let package = root.join(format!("Choice{index}.zip"));
        let readme = format!("Installation:\nCopy the \"Main\" folder to your modloader folder.\n{line}\n");
        write_zip_package(
            &package,
            &[
                ("Pack/Main/car.dff", "main dff"),
                ("Pack/Main/car.txd", "main txd"),
                ("Pack/Night/car.txd", "night txd"),
                ("Pack/readme.txt", readme.as_str()),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let plan_with = |includes: BTreeSet<String>| {
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes,
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            return build_install_plan(&report, &options);
        };
        let installs_night = |plan: &InstallPlan| {
            return plan.operations.iter().any(|operation| operation.source_root == "Pack/Night");
        };
        let plan = plan_with(BTreeSet::new());
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert!(!installs_night(&plan), "{line}: the choice is not installed by default: {sources:?}");
        assert!(
            !sources.iter().any(|source| source.to_ascii_lowercase().ends_with("readme.txt")),
            "{line}: the readme beside the choice is not installed: {sources:?}"
        );
        assert!(
            report.conditional_sources.iter().any(|source| source == "Pack/Night"),
            "{line}: the choice is offered: {:?}",
            report.conditional_sources
        );
        let chosen = plan_with(["Pack/Night".to_string()].into_iter().collect());
        assert!(installs_night(&chosen), "{line}: including the choice installs it");
    }
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn readme_fuses_multiline_install_paragraph_context()
{
    let root = test_root("readme_multiline_context");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("multiline.zip");
    write_zip_package(
        &package,
        &[
            (
                "README.txt",
                "Installation:\nCopy the files.\nDestination: CLEO folder.",
            ),
            ("scripts/gravityfix.cs", "script"),
        ],
    );

    let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);

    assert_eq!(report.readme_instructions.len(), 1);
    let copy = report
        .readme_instructions
        .iter()
        .find(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .fixture("the test fixture is created before this assertion reads it");
    assert_eq!(copy.source.as_deref(), Some("scripts"));
    assert_eq!(copy.target.as_deref(), Some("CLEO"));
    assert!(copy.normalized_text.contains("destination cleo folder"));
    assert!(copy.confidence >= REVIEW_CONFIDENCE_ASSERTION);
    let [operation] = plan.operations.as_slice() else {
        panic!("expected one operation, got {}", plan.operations.len());
    };
    assert_eq!(operation.source_root, "scripts");
    assert_eq!(operation.target_root, root.join("CLEO"));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}
