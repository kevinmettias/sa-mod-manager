//! Tests for which folders under `modloader` are reported as unmanaged.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn matched_unmanaged_folders_are_not_advertised_as_adoptable()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-unmanaged-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    fs::create_dir_all(root.join("modloader").join("Immersive Weapons Pack"))
        .expect("create fixture");
    fs::create_dir_all(root.join("modloader").join("Mystery Mod"))
        .expect("create fixture");
    let dir = state_directory(&root)
        .join("mods")
        .join("immersive_weapons_pack");
    fs::create_dir_all(&dir).expect("create fixture");
    fs::write(
        dir.join("mod.json"),
        format!(
            r#"{{"version":1,"id":"immersive_weapons_pack","name":"Immersive Weapons Pack","package":"{}","enabled":true,"install_roots":[{{"source":"Files","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
            dir.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let mut findings = Vec::new();
    super::super::collect_unmanaged_modloader_findings(&root, &root, &mut findings);
    let matched = findings
        .iter()
        .find(|finding| finding.id == "modloader.unmanaged_matched_folder")
        .expect("the matched folder has its own finding");
    assert!(matched.title.contains("Immersive Weapons Pack"));
    assert!(matched.title.contains("immersive_weapons_pack"));
    assert!(
        matched
            .suggested_fix
            .as_deref()
            .unwrap_or("")
            .contains("identity root")
    );
    // The generic adopt suggestion covers only the folder nothing matches.
    let generic = findings
        .iter()
        .find(|finding| finding.id == "modloader.unmanaged_folders")
        .expect("the unmatched folder keeps the adopt finding");
    assert!(generic.evidence.iter().any(|item| item == "Mystery Mod"));
    assert!(!generic
        .evidence
        .iter()
        .any(|item| item == "Immersive Weapons Pack"));
    remove_fixture(&root);
}

#[test]
fn identity_root_override_marks_the_live_folder_managed()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-identity-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    fs::create_dir_all(root.join("modloader").join("Immersive Weapons Pack"))
        .expect("create fixture");
    let dir = state_directory(&root)
        .join("mods")
        .join("immersive_weapons_pack");
    fs::create_dir_all(&dir).expect("create fixture");
    let config_path = dir.join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"immersive_weapons_pack","name":"Immersive Weapons Pack","package":"{}","enabled":true,"install_roots":[{{"source":"Files","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
            dir.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("stress.json"),
        format!(
            r#"{{"version":1,"name":"stress","mods":[{{"id":"immersive_weapons_pack","enabled":true,"load_order":100,"config":"{}","root_overrides":{{"Files":{{"target":"modloader/Immersive Weapons Pack"}}}}}}]}}"#,
            config_path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    set_active_profile(&root, "stress").expect("set active profile");

    let mut findings = Vec::new();
    super::super::collect_unmanaged_modloader_findings(&root, &root, &mut findings);
    assert!(
        !findings
            .iter()
            .any(|finding| finding.id == "modloader.unmanaged_matched_folder"),
        "the profile's identity root owns the live folder: {findings:?}"
    );
    assert!(!findings.iter().any(|finding| finding.id == "modloader.unmanaged_folders"));
    remove_fixture(&root);
}

#[test]
fn a_folder_a_permanent_install_wrote_is_not_reported_unmanaged()
{
    // A permanent install writes its ModLoader folder and records it in
    // a journal, which uninstalls it; it keeps no mod config. Doctor knew
    // folders only from mod configs, so it reported the install's folder
    // as one the manager cannot disable or remove, and suggested adopting
    // it as if it had been put there by hand.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-installed-folder-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game = root.join("game");
    fs::create_dir_all(game.join("modloader").join("Mystery Mod")).fixture("create fixture");
    fs::write(game.join("gta_sa.exe"), b"exe").fixture("write exe");
    let package = root.join("CarPack");
    fs::create_dir_all(package.join("CarPack")).fixture("create package");
    fs::write(package.join("CarPack").join("infernus.dff"), b"model").fixture("write model");
    let options = CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let report = crate::planning::analyze_package(&package, &game).fixture("analyze");
    let plan = crate::planning::build_install_plan(&report, &options);
    crate::planning::apply_install_plan_with_overrides(&package, &plan, &[]).fixture("install");
    let installed: Vec<String> = fs::read_dir(game.join("modloader"))
        .fixture("list modloader")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name != "Mystery Mod")
        .collect();
    let [installed_folder] = installed.as_slice() else {
        panic!("the install wrote one ModLoader folder: {installed:?}");
    };

    let mut findings = Vec::new();
    super::super::collect_unmanaged_modloader_findings(&game, &game, &mut findings);

    let reported: Vec<&String> = findings.iter().flat_map(|finding| finding.evidence.iter()).collect();
    assert!(!reported.contains(&installed_folder), "the installed folder is managed: {reported:?}");
    assert!(reported.iter().any(|item| *item == "Mystery Mod"), "a hand-made folder still is: {reported:?}");
    remove_fixture(&root);
}
