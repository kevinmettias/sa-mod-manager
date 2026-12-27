use super::*;

/// Fixture values: the mount plan under judgment is what these name.
const FIRST_WEIGHT: usize = 10;
const SECOND_WEIGHT: usize = 20;
const SAMPLE_MOUNT_COUNT: usize = 2;

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static NEXT_FIXTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);


#[test]
fn plans_mounts_in_load_order_and_applies_root_overrides()
{
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-vfs-plan-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let state = state_directory(&root);
    let mods = state.join("mods");
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    let mut config_paths = Vec::new();
    for (id, load_order, target) in plans_mounts_in_load_order_and_applies_root_overrides_cases()
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("payload")).fixture("source");
        fs::write(source.join("payload").join(format!("{id}.dat")), b"x")
            .fixture("file");
        if id == "second"
        {
            fs::write(source.join("second.asi"), b"asi").fixture("file root");
        }
        let config_dir = mods.join(id);
        fs::create_dir_all(&config_dir).fixture("config dir");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","enabled":true,"source_root":{},"install_roots":[{{"source":"payload","target":"{target}","kind":"modloader","enabled":true,"optional":false}}{}]}}"#,
                serde_json::to_string(&source).fixture("path"),
                if id == "second"
                {
                    r#",{"source":"second.asi","target":".","kind":"asi","enabled":true,"optional":false}"#
                }
                else
                {
                    ""
                }
            ),
        )
        .fixture("config");
        config_paths.push((id, load_order, config_path));
    }
    let entries = config_paths
        .iter()
        .map(|(id, load_order, config)| {
            serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": load_order,
                "config": config,
            })
        })
        .collect::<Vec<_>>();
    fs::write(
        profiles.join("p.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": entries,
        }))
        .fixture("profile"),
    )
    .fixture("write profile");
    let plan = collect_vfs_mount_plan(&root, "p").fixture("plan");
    let [first, second] = plan.mounts.as_slice() else
    {
        panic!("expected {SAMPLE_MOUNT_COUNT} mounts, got {:?}", plan.mounts);
    };
    assert_eq!(first.mod_id, "first");
    assert_eq!(first.target, "data");
    assert_eq!(second.mod_id, "second");
    assert_eq!(second.target, "models");
    assert!(first.load_order < second.load_order);
    assert_eq!(plan.files.len(), 1);
    assert_eq!(plan.files.first().fixture("the loose file").target, "second.asi");
    fs::remove_dir_all(&root).fixture("remove fixture");
}


/// Cases for `plans_mounts_in_load_order_and_applies_root_overrides`, declared apart from the logic that reads them.
fn plans_mounts_in_load_order_and_applies_root_overrides_cases() -> Vec<(&'static str, usize, &'static str)>
{
    return vec![ ("first", FIRST_WEIGHT, "data"), ("second", SECOND_WEIGHT, "models"),];
}
#[test]
fn a_mod_a_run_would_skip_is_not_mounted()
{
    // A copy run deploys nothing from a mod still awaiting review (the
    // review gate) or disabled in its own mod.json. The VFS plan mounted
    // both, so a VFS launch bypassed the gate the copy run enforces.
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-vfs-plan-gate-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("profiles");
    let mut entries = Vec::new();
    for (index, (id, enabled, review)) in [
        ("ready", true, "auto"),
        ("pending", true, "needs-review"),
        ("switched_off", false, "auto"),
    ]
    .into_iter()
    .enumerate()
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("payload")).fixture("source");
        fs::write(source.join("payload").join("a.dat"), b"x").fixture("file");
        let config_path = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("config dir");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": id,
                "package": "x",
                "enabled": enabled,
                "review": review,
                "source_root": source,
                "install_roots": [{"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("config");
        entries.push(serde_json::json!({
            "id": id,
            "enabled": true,
            "load_order": index * FIRST_WEIGHT,
            "config": config_path,
        }));
    }
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({"version": 1, "name": "p", "mods": entries}).to_string(),
    )
    .fixture("write profile");

    let plan = collect_vfs_mount_plan(&root, "p").fixture("plan");

    let mounted: Vec<&str> = plan.mounts.iter().map(|mount| mount.mod_id.as_str()).collect();
    assert_eq!(mounted, vec!["ready"], "notes: {:?}", plan.notes);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_root_that_escapes_the_package_or_the_game_is_not_mounted()
{
    // A run resolves a root's source and target through the package-path
    // check, which refuses `..` and drives. The mount plan joined them as
    // written, so a hand-edited or bundled config could mount a folder
    // outside the mod's library copy, or at a target outside the game.
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-vfs-plan-escape-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("profiles");
    let source = state.join("library").join("m").join("source");
    fs::create_dir_all(source.join("payload")).fixture("source");
    fs::write(source.join("payload").join("a.dat"), b"x").fixture("file");
    fs::create_dir_all(state.join("library").join("outside")).fixture("outside folder");
    fs::write(state.join("library").join("outside").join("b.dat"), b"x").fixture("file");
    let config_path = state.join("mods").join("m").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("config dir");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "enabled": true,
            "source_root": source,
            "install_roots": [
                {"source": "../../outside", "target": "data", "kind": "direct", "enabled": true, "optional": false},
                {"source": "payload", "target": "../escape", "kind": "direct", "enabled": true, "optional": false},
                {"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}
            ]
        })
        .to_string(),
    )
    .fixture("config");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [{"id": "m", "enabled": true, "load_order": 0, "config": config_path}]
        })
        .to_string(),
    )
    .fixture("write profile");

    let plan = collect_vfs_mount_plan(&root, "p").fixture("plan");

    let mounts: Vec<(String, String)> = plan
        .mounts
        .iter()
        .map(|mount| (mount.source.clone(), mount.target.clone()))
        .collect();
    assert_eq!(
        mounts,
        vec![(source.join("payload").display().to_string(), "data".to_string())],
        "notes: {:?}",
        plan.notes
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}




#[test]
fn a_vfs_launch_mounts_only_what_a_run_copies()
{
    // A run never deploys a bootstrap root or a loader proxy DLL (they
    // are installed only through the reviewed bootstrap flow), never a
    // file the profile skips. The mount plan overlaid whole folders, so a
    // VFS launch loaded the proxy the copy run holds back and the file
    // the user asked to skip.
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-vfs-plan-runtime-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("profiles");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("exe");
    let source = state.join("library").join("m").join("source");
    fs::create_dir_all(source.join("payload")).fixture("source");
    fs::create_dir_all(source.join("loader")).fixture("source");
    for (name, folder) in a_vfs_launch_mounts_only_what_a_run_copies_cases()
    {
        fs::write(source.join(folder).join(name), b"x").fixture("file");
    }
    let config_path = state.join("mods").join("m").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("config dir");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "enabled": true,
            "source_root": source,
            "install_roots": [
                {"source": "payload", "target": ".", "kind": "direct_managed", "enabled": true, "optional": false},
                {"source": "loader", "target": ".", "kind": "bootstrap", "enabled": true, "optional": false}
            ]
        })
        .to_string(),
    )
    .fixture("config");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [{"id": "m", "enabled": true, "load_order": 0, "config": config_path}],
            "skip_files": ["skip.me"]
        })
        .to_string(),
    )
    .fixture("write profile");

    let plan = collect_vfs_mount_plan(&root, "p").fixture("plan");

    let mounted: Vec<String> = plan
        .mounts
        .iter()
        .map(|mount| mount.source.clone())
        .chain(plan.files.iter().map(|file| file.source.clone()))
        .collect();
    for held_back in a_vfs_launch_mounts_only_what_a_run_copies_cases_2()
    {
        assert!(
            !plan.mounts.iter().any(|mount| Path::new(&mount.source).join(held_back).exists() || mount.source.ends_with(held_back)),
            "no folder mount exposes {held_back}: {mounted:?}"
        );
        assert!(
            !plan.files.iter().any(|file| file.source.ends_with(held_back)),
            "no file overlay is {held_back}: {mounted:?}"
        );
    }
    let files: Vec<&str> = plan.files.iter().map(|file| file.target.as_str()).collect();
    assert_eq!(files, vec!["a.dat"], "what the run copies is still mounted: {mounted:?}; notes: {:?}", plan.notes);
    fs::remove_dir_all(&root).fixture("remove fixture");
}



/// Cases for `a_vfs_launch_mounts_only_what_a_run_copies`, declared apart from the logic that reads them.
fn a_vfs_launch_mounts_only_what_a_run_copies_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![("a.dat", "payload"), ("d3d9.dll", "payload"), ("skip.me", "payload"), ("dinput8.dll", "loader")];
}

/// Cases for `a_vfs_launch_mounts_only_what_a_run_copies`, declared apart from the logic that reads them.
fn a_vfs_launch_mounts_only_what_a_run_copies_cases_2() -> Vec<&'static str>
{
    return vec!["d3d9.dll", "skip.me", "dinput8.dll", "loader"];
}
#[test]
fn a_file_root_is_mounted_where_a_run_places_it()
{
    // A single-file root keeps its name in its target folder: that is the
    // run's rule, and the run plan's. The mount plan read a target ending
    // in the file's name as the file itself, so a root retargeted to
    // `scripts/x.asi` was mounted at `scripts/x.asi` while a run placed it
    // at `scripts/x.asi/x.asi`: a VFS launch and a run showed the game
    // different files.
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-vfs-plan-file-root-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("profiles");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("exe");
    let source = state.join("library").join("m").join("source");
    fs::create_dir_all(&source).fixture("source");
    fs::write(source.join("x.asi"), b"asi").fixture("file");
    let config_path = state.join("mods").join("m").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("config dir");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "enabled": true,
            "source_root": source,
            "install_roots": [
                {"source": "x.asi", "target": "scripts/x.asi", "kind": "asi", "enabled": true, "optional": false}
            ]
        })
        .to_string(),
    )
    .fixture("config");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [{"id": "m", "enabled": true, "load_order": 0, "config": config_path}]
        })
        .to_string(),
    )
    .fixture("write profile");

    let plan = collect_vfs_mount_plan(&root, "p").fixture("mount plan");
    let run_plan = super::super::run_plan::collect_run_plan(&root, "p").fixture("run plan");

    let placed: Vec<String> = run_plan
        .placements
        .iter()
        .map(|placement| {
            return placement
                .destination
                .strip_prefix(&root)
                .fixture("a placement in the game")
                .to_string_lossy()
                .replace('\\', "/");
        })
        .collect();
    let mounted: Vec<&str> = plan.files.iter().map(|file| file.target.as_str()).collect();
    assert_eq!(mounted, placed, "notes: {:?}", plan.notes);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_mount_plan_says_what_a_run_applies_that_it_does_not()
{
    // A run patches the profile's files after it copies them and writes
    // the profile's ModLoader order into modloader.ini. A VFS launch only
    // mounts the copies: the patched configs reached the game unpatched
    // and ModLoader ordered the mods its own way, and nothing said so.
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-vfs-plan-unapplied-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("profiles");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("exe");
    let source = state.join("library").join("m").join("source");
    fs::create_dir_all(source.join("payload")).fixture("source");
    fs::write(source.join("payload").join("car.dff"), b"dff").fixture("file");
    let config_path = state.join("mods").join("m").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("config dir");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "enabled": true,
            "source_root": source,
            "install_roots": [
                {"source": "payload", "target": "modloader/m", "kind": "modloader", "enabled": true, "optional": false}
            ]
        })
        .to_string(),
    )
    .fixture("config");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [{"id": "m", "enabled": true, "load_order": 0, "config": config_path}],
            "patches": {"data/handling.cfg": [{"op": "append-line", "line": "x"}]}
        })
        .to_string(),
    )
    .fixture("write profile");

    let plan = collect_vfs_mount_plan(&root, "p").fixture("plan");

    assert!(plan.notes.iter().any(|note| note.contains("patch")), "the unapplied patches are named: {:?}", plan.notes);
    assert!(plan.notes.iter().any(|note| note.contains("ModLoader")), "so is the ModLoader order: {:?}", plan.notes);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_later_mods_folder_beats_an_earlier_mods_file_overlay()
{
    // The skipped file splits `first` into single overlays, which a launch
    // lays over every folder: its shared.cfg beat the later mod's, where a run
    // copies the later mod last.
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-vfs-layers-{}-{}-{unique}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let mut entries = Vec::new();
    for (id, load_order, names) in [
        ("first", FIRST_WEIGHT, vec!["Shared.cfg", "only-first.cfg", "skipped.txt"]),
        ("second", SECOND_WEIGHT, vec!["shared.cfg"]),
    ]
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("payload")).fixture("source");
        for name in names
        {
            fs::write(source.join("payload").join(name), id).fixture("payload file");
        }
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config.parent().fixture("config folder")).fixture("config folder");
        let document = serde_json::json!({
            "version": 1,
            "id": id,
            "package": "x",
            "enabled": true,
            "source_root": source,
            "install_roots": [{"source": "payload", "target": "data", "kind": "direct-managed", "enabled": true, "optional": false}],
        });
        fs::write(&config, document.to_string()).fixture("config");
        entries.push(serde_json::json!({"id": id, "enabled": true, "load_order": load_order, "config": config}));
    }
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    let profile = serde_json::json!({"version": 1, "name": "p", "skip_files": ["skipped.txt"], "mods": entries});
    fs::write(profiles.join("p.json"), profile.to_string()).fixture("write profile");

    let plan = collect_vfs_mount_plan(&root, "p").fixture("plan");

    let mounted: Vec<&str> = plan.mounts.iter().map(|mount| return mount.mod_id.as_str()).collect();
    assert_eq!(mounted, ["second"]);
    let overlaid: Vec<&str> = plan.files.iter().map(|file| return file.target.as_str()).collect();
    assert_eq!(overlaid, ["data/only-first.cfg"], "the later folder's shared.cfg is not hidden");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
