//! Tests for runs still applied and disabled mods adopted in the game folder.

use super::*;

#[test]
fn a_run_still_applied_is_named_before_another_is_prepared()
{
    // `prepare-run solo` while profile `first`'s run was still applied
    // said nothing: the earlier run's mods stayed in the game folder, and
    // `solo` played with them. A permanent install, a rebuild and a state
    // restore all refuse in that state; a run stacks, so preflight names it.
    // The check is the same on every game, not only San Andreas.
    for exe in ["gta_sa.exe", "GTA5.exe"]
    {
        assert_applied_run_named(exe);
    }
}

pub(super) fn assert_applied_run_named(exe: &str)
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-applied-run-{}-{}-{}",
        std::process::id(),
        unix_now(),
        exe
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join(exe), b"exe").fixture("write fixture");
    let write_profile = |profile: &str, id: &str| {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join(format!("{id}.txt")), id).fixture("write fixture");
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(&config, document.to_string()).fixture("write fixture");
        let mods = vec![serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()})];
        let profile_document = serde_json::json!({"version": 1, "name": profile, "mods": mods});
        fs::write(state.join("profiles").join(format!("{profile}.json")), profile_document.to_string())
            .fixture("write fixture");
    };
    write_profile("first", "car");
    write_profile("solo", "bike");
    let journal = crate::planning::materialize_profile_for_run_preflighted_with_force(
        &root,
        "first",
        Activation::LeaveInactive,
        ForceMode::Unforced,
    )
    .fixture("prepare the first run");
    let txid = journal.file_stem().and_then(OsStr::to_str).unwrap_or_default().to_string();

    let report = preflight_profile(&root, "solo", ForceMode::Unforced).fixture("preflight");

    assert!(
        report.warnings.iter().any(|warning| warning.contains("still applied") && warning.contains(&txid)),
        "{:?}",
        report.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_disabled_mod_whose_files_lie_in_the_game_is_named()
{
    // A mod adopted where it lies (`scripts/` here) has its files in the
    // game folder whether the profile enables it or not. Disabling it in
    // a profile planned nothing and said nothing, and the game went on
    // loading it. A ModLoader folder is the exception where ModLoader runs:
    // the run's IgnoreMods keeps it from loading a disabled one. On a game
    // without ModLoader nothing leaves that folder out either.
    // The check is the same on every game, not only San Andreas.
    for (exe, has_loader) in [("gta_sa.exe", true), ("GTA5.exe", false)]
    {
        assert_disabled_in_place_named(exe, has_loader);
    }
}

pub(super) fn assert_disabled_in_place_named(exe: &str, has_loader: bool)
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-disabled-in-place-{}-{}-{}",
        std::process::id(),
        unix_now(),
        exe
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join(exe), b"exe").fixture("write fixture");
    let adopted = |id: &str, folder: &str, kind: &str| {
        let source = root.join(folder);
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join(format!("{id}.dat")), id).fixture("write fixture");
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1, "id": id, "package": source.display().to_string(), "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": ".", "target": folder, "kind": kind, "enabled": true, "optional": false}]
        });
        fs::write(&config, document.to_string()).fixture("write fixture");
        return serde_json::json!({"id": id, "enabled": false, "config": config.display().to_string()});
    };
    let scripts = adopted("local_scripts", "scripts", "scripts");
    let car = adopted("local_car", "modloader/Car", "modloader");
    let profile = serde_json::json!({"version": 1, "name": "p", "mods": [scripts, car]});
    fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

    let named: Vec<&String> = report.warnings.iter().filter(|warning| warning.contains("disabled")).collect();
    assert!(named.iter().any(|warning| warning.contains("local_scripts")), "{:?}", report.warnings);
    assert_eq!(named.iter().any(|warning| warning.contains("local_car")), !has_loader, "{exe}: {:?}", report.warnings);
    fs::remove_dir_all(&root).fixture("remove fixture");
}
