use super::*;
use crate::test_support::recognised_save;

#[test]
fn uncovered_archive_assets_become_manual_payloads()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-manual-payloads-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let entries = vec![
        fixture_entry("radar.img"),
        fixture_entry("hud.wtd"),
        fixture_entry("README.txt"),
        fixture_entry("plugins/NoCursorEscape.asi"),
    ];
    let candidates = vec![candidate_shape("plugins/NoCursorEscape.asi")];

    let payloads = collect_manual_payloads(&root, &entries, &candidates);

    let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert_eq!(paths, vec!["hud.wtd", "radar.img"]);
    assert!(payloads.iter().all(|payload| payload.tool == "OpenIV"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn game_saves_are_identified_per_adapter()
{
    let roots = crate::capabilities::package_store::PackageRoots {
        configured: Vec::new(),
        installed: std::path::PathBuf::from("sa-mod-manager-no-installed-packages"),
        bundled: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages"),
    };
    let set = crate::capabilities::package_store::load_packages(&roots)
        .expect("load bundled packages");
    let spec = |id: &str| {
        return set
            .resolved(id)
            .expect("bundled game package")
            .saves
            .expect("bundled game package declares saves");
    };
    let sa = spec("gta-sa");
    assert!(recognised_save(&sa, "GTASAsf1.b").is_some());
    assert!(recognised_save(&sa, "scripts/GTASAsf1.cs").is_none());
    assert!(recognised_save(&spec("gta-iv"), "SGTA400").is_some());
    assert!(recognised_save(&spec("gta-v"), "SGTA50015").is_some());
    assert!(recognised_save(&spec("saints-row-2"), "slot1.bbsave").is_some());
    assert!(recognised_save(&spec("saints-row-3"), "sr3save_01.sr3s_pc").is_some());
}

#[test]
fn save_packages_are_manual_save_data_not_game_files()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-packages-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let payloads = collect_manual_payloads(&root, &[fixture_entry("SGTA400")], &[]);
    assert_eq!(payloads.len(), 1);
    let payload = payloads.first().expect("one manual payload");
    assert_eq!(payload.tool, "game saves");
    assert!(payload.reason.contains("save folder"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn packages_with_no_candidates_name_their_payload_paths()
{
    let entries = vec![
        fixture_entry("Shaders/RTGI.fx"),
        fixture_entry("Shaders/qUINT.fxh"),
        fixture_entry("Textures/bluenoise.bmp"),
        fixture_entry("license agreement.txt"),
        fixture_entry("README.md"),
    ];
    let payloads = synthesize_unrecognized_payloads(&entries, &[], &[], &[]);
    let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert_eq!(paths, vec!["Shaders", "Textures"]);
    assert!(payloads.iter().all(|payload| payload.tool == "manual placement"));

    // A candidate for one top-level still leaves the rest named: files
    // inside the planned top-level are named individually.
    let with_candidate =
        synthesize_unrecognized_payloads(&entries, &[candidate_shape("Shaders")], &[], &[]);
    let paths: Vec<&str> = with_candidate
        .iter()
        .map(|payload| payload.path.as_str())
        .collect();
    assert_eq!(paths, vec!["Shaders/RTGI.fx", "Shaders/qUINT.fxh", "Textures"]);
}

#[test]
fn uncovered_files_beside_manual_artifacts_are_named()
{
    let entries = vec![
        fixture_entry("pedhealth.meta"),
        fixture_entry("Realistic Euphoria Reactions 1.2.oiv"),
        fixture_entry("ReadMe.txt"),
    ];
    let manual = vec![ManualPayload {
        path: "Realistic Euphoria Reactions 1.2.oiv".to_string(),
        tool: "OpenIV".to_string(),
        reason: "OpenIV package".to_string(),
        readme_evidence: None,
        choice_group: None,
    }];
    let payloads = synthesize_unrecognized_payloads(&entries, &[], &manual, &[]);
    let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert_eq!(paths, vec!["pedhealth.meta"]);
    assert_eq!(payloads.first().expect("one named payload").tool, "manual placement");
}

#[test]
fn installers_and_uninstallers_are_classified_separately()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-uninstall-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let entries = vec![
        fixture_entry("Install.oiv"),
        fixture_entry("Uninstall.oiv"),
        fixture_entry("Traffic/popcycle.dat"),
        fixture_entry("Traffic/Uninstall/popcycle.dat"),
    ];
    let payloads = collect_manual_payloads(&root, &entries, &[]);
    let install = payloads
        .iter()
        .find(|payload| payload.path == "Install.oiv")
        .expect("the installer is a payload");
    assert_eq!(install.tool, "OpenIV");
    let uninstall = payloads
        .iter()
        .find(|payload| payload.path == "Uninstall.oiv")
        .expect("the uninstaller is listed");
    assert_eq!(uninstall.tool, "uninstall");
    let original = payloads
        .iter()
        .find(|payload| payload.path == "Traffic/Uninstall/popcycle.dat")
        .expect("the original copy is listed");
    assert_eq!(original.tool, "uninstall");
    assert!(original.reason.contains("do not apply"));
    fs::remove_dir_all(&root).expect("remove fixture");
}


#[test]
fn an_unresolved_root_has_no_compiled_manual_tool_rules()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-unresolved-tools-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let entries = vec![
        fixture_entry("Install.oiv"),
        fixture_entry("update/fix.xdelta"),
    ];
    let payloads = collect_manual_payloads(&root, &entries, &[]);
    assert!(
        payloads.is_empty(),
        "unresolved roots get no compiled tool rules: {:?}",
        payloads.iter().map(|payload| (&payload.path, &payload.tool)).collect::<Vec<_>>()
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn addon_package_archives_are_given_registration_guidance()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-addon-guidance-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
    let entries = vec![
        fixture_entry("enzo02/dlc.rpf"),
        fixture_entry("[Add-On]/update/x64/dlcpacks/bc/dlc.rpf"),
        fixture_entry("1955 Gullwing/Add-on/x64/dlcpacks/300sl/dlc.rpf"),
        fixture_entry("2017 Ford GT/ADD-ON/Files/dlc.rpf"),
        fixture_entry("dlc.rpf"),
        fixture_entry("readme.txt"),
    ];
    let payloads = collect_manual_payloads(&root, &entries, &[]);
    let addon = payloads
        .iter()
        .find(|payload| payload.path == "enzo02/dlc.rpf")
        .expect("the add-on archive is a manual payload");
    assert_eq!(addon.tool, "OpenIV");
    assert!(addon.reason.contains("dlclist.xml"));
    assert!(addon.reason.contains("enzo02"));
    for (path, folder) in addon_package_archives_are_given_registration_guidance_cases()
    {
        let payload = payloads
            .iter()
            .find(|payload| payload.path == path)
            .expect("the add-on archive is a manual payload");
        assert!(payload.reason.contains(folder), "{}", payload.reason);
        assert!(payload.reason.contains("dlclist.xml"));
    }
    let generic = payloads
        .iter()
        .find(|payload| payload.path == "2017 Ford GT/ADD-ON/Files/dlc.rpf")
        .expect("the archive is still a manual payload");
    assert!(!generic.reason.contains("dlclist.xml"));
    // A loose archive has no folder to register.
    let loose = payloads
        .iter()
        .find(|payload| payload.path == "dlc.rpf")
        .expect("the loose archive is a manual payload");
    assert!(!loose.reason.contains("dlclist.xml"));
    fs::remove_dir_all(&root).expect("remove fixture");
}


/// Cases for `addon_package_archives_are_given_registration_guidance`, declared apart from the logic that reads them.
fn addon_package_archives_are_given_registration_guidance_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![ ("[Add-On]/update/x64/dlcpacks/bc/dlc.rpf", "bc"), ("1955 Gullwing/Add-on/x64/dlcpacks/300sl/dlc.rpf", "300sl"),];
}
#[test]
fn binary_patches_name_the_patcher()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-manual-patches-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let payloads = collect_manual_payloads(&root, &[fixture_entry("update/fix.xdelta")], &[]);
    assert_eq!(payloads.len(), 1);
    assert!(payloads.first().expect("one manual payload").tool.contains("xdelta"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn example_template_and_documentation_folders_are_not_payloads()
{
    let entries = vec![
        fixture_entry("advanced_plugin_management_example/settings.ini"),
        fixture_entry("templates/thing.dat"),
        fixture_entry("docs/notes.txt"),
        fixture_entry("ExampleMod/data/thing.dat"),
        fixture_entry("scripts/global.ini"),
    ];
    let payloads = synthesize_unrecognized_payloads(&entries, &[], &[], &[]);
    let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert_eq!(paths, vec!["ExampleMod", "scripts"]);
}

#[test]
fn adapter_rules_skip_files_under_example_folders()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doc-folders-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
    let entries = vec![
        fixture_entry("examples/Realistic Euphoria Reactions.oiv"),
        fixture_entry("Realistic Euphoria Reactions.oiv"),
    ];
    let payloads = collect_manual_payloads(&root, &entries, &[]);
    let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert_eq!(paths, vec!["Realistic Euphoria Reactions.oiv"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn reference_trees_are_documentation_unless_explicitly_optional()
{
    assert!(is_documentation_path("Old Versions/Gta Config v10/gameconfig.xml"));
    assert!(is_documentation_path("Backup/handling.dat"));
    assert!(!is_documentation_path("Optionals/Miscellaneous/Older versions/Files/mod.zip"));
    assert!(!is_documentation_path("Traffic/popcycle.dat"));
}

#[test]
fn packages_shipping_the_game_executable_report_a_manual_step()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-game-exe-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    let entries = vec![fixture_entry("GTAIV.exe"), fixture_entry("plugins/Probe.asi")];
    let payloads = collect_manual_payloads(&root, &entries, &[candidate_shape("plugins/Probe.asi")]);
    assert_eq!(payloads.len(), 1);
    let payload = payloads.first().expect("one manual payload");
    assert_eq!(payload.path, "GTAIV.exe");
    assert_eq!(payload.tool, "game executable");
    assert!(payload.reason.contains("backup"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn option_contents_collapse_into_one_payload_per_choice()
{
    let entries = vec![
        fixture_entry("SA DirectX/1 - High/a.fx"),
        fixture_entry("SA DirectX/1 - High/b.png"),
        fixture_entry("SA DirectX/2 - Medium/a.fx"),
    ];
    let options = vec![
        "SA DirectX/1 - High".to_string(),
        "SA DirectX/2 - Medium".to_string(),
    ];
    let payloads = synthesize_unrecognized_payloads(&entries, &[], &[], &options);
    let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
    assert_eq!(paths, vec!["SA DirectX/1 - High", "SA DirectX/2 - Medium"]);
    assert!(payloads.iter().all(|payload| payload.tool == "manual placement"));
}

#[test]
fn preview_images_and_debug_symbols_are_not_payloads()
{
    let entries = vec![
        fixture_entry("Pack/vlcsnap-2016.png"),
        fixture_entry("Pack/gta_sa.pdb"),
        fixture_entry("Pack/notes.txt"),
        fixture_entry("Pack/enbhelper.cpp"),
        fixture_entry("Pack/enbhelper.sln"),
        fixture_entry("Pack/run.bat"),
    ];
    let payloads = synthesize_unrecognized_payloads(&entries, &[], &[], &[]);
    assert!(
        payloads.is_empty(),
        "previews and symbols are not payloads: {:?}",
        payloads.iter().map(|payload| payload.path.as_str()).collect::<Vec<_>>()
    );
}

#[test]
fn filesystem_metadata_is_not_payload()
{
    let entries = vec![
        fixture_entry("90s Pack/Tool.asi"),
        fixture_entry("90s Pack/desktop.ini"),
        fixture_entry("90s Pack/Thumbs.db"),
    ];
    let payloads = synthesize_unrecognized_payloads(
        &entries,
        &[candidate_shape("90s Pack/Tool.asi")],
        &[],
        &[],
    );
    assert!(
        payloads.is_empty(),
        "metadata files are not payloads: {:?}",
        payloads.iter().map(|payload| payload.path.as_str()).collect::<Vec<_>>()
    );
}

fn fixture_entry(path: &str) -> PackageEntry
{
    return PackageEntry {
        path: path.to_string(),
        size: 1,
        is_dir: false,
    };
}

fn candidate_shape(path: &str) -> InstallCandidate
{
    return InstallCandidate {
        source_root: path.to_string(),
        target_strategy: "game root".to_string(),
        target: TargetStrategy::GAME_ROOT,
        package_component: None,
        file_count: 1,
        total_bytes: 1,
        component_paths: BTreeSet::new(),
        notes: BTreeSet::new(),
        file_paths: vec![path.to_string()],
    };
}
