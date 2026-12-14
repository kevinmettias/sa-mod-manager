use crate::prelude::*;

/// One directory a VFS provider would overlay: an absolute source directory and
/// the game-relative directory it must appear at.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsMount
{
    pub(crate) mod_id: String,
    pub(crate) load_order: i32,
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) kind: String,
}

/// A single-file overlay. Directory-only providers (USVFS) need the manager to
/// stage these, so they are listed separately from directory mounts.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsFile
{
    pub(crate) mod_id: String,
    pub(crate) load_order: i32,
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) kind: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsMountPlan
{
    pub(crate) profile: String,
    pub(crate) game_root: String,
    /// Directory mounts in application order: later mounts win.
    pub(crate) mounts: Vec<VfsMount>,
    /// File-level overlays (for example a single `.asi` at the root).
    pub(crate) files: Vec<VfsFile>,
    pub(crate) notes: Vec<String>,
}

pub(crate) fn collect_vfs_mount_plan(
    game_root: &Path,
    profile_name: &str,
) -> Result<VfsMountPlan, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path).map_err(|err| {
        AppError::Usage(format!(
            "profile `{profile_name}` is not readable: {err}"
        ))
    })?;
    let mut entries: Vec<&ProfileModEntry> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .collect();
    entries.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut mounts = Vec::new();
    let mut files = Vec::new();
    let mut notes = Vec::new();
    // A mount shows the game what a copy run would place, judged by the same
    // rules (skip patterns, winner claims, the runtime layer, save data).
    let skip_files = crate::planning::profile_skip_files(&profile);
    let winners = crate::planning::profile_winners(&profile);
    let enabled_mods: Vec<ProfileModEntry> = entries.iter().map(|entry| (*entry).clone()).collect();
    let winner_provides =
        crate::planning::winner_provided_destinations(&enabled_mods, game_root, &winners, &skip_files);
    for entry in entries
    {
        let config = match read_mod_config_json(&entry.config)
        {
            Ok(config) => config,
            Err(err) =>
            {
                notes.push(format!("{}: mod config unreadable ({err})", entry.id));
                continue;
            }
        };
        // Mount exactly what a copy run deploys: a mod awaiting review or
        // disabled in its own mod.json supplies nothing, so the review gate
        // holds for a VFS launch too.
        if !crate::planning::is_mod_config_deployable(&config)
        {
            notes.push(format!(
                "{}: not mounted (disabled in its mod.json or awaiting review)",
                entry.id
            ));
            continue;
        }
        let source_base = config
            .source_root
            .clone()
            .filter(|path| path.is_dir())
            .or_else(|| {
                config
                    .package
                    .is_dir()
                    .then(|| config.package.clone())
            });
        let Some(source_base) = source_base else {
            if !config.install_roots.is_empty()
            {
                notes.push(format!(
                    "{}: no extracted source tree to mount",
                    entry.id
                ));
            }
            continue;
        };
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
        if roots.is_empty()
        {
            notes.push(format!("{}: no enabled install roots", entry.id));
            continue;
        }
        let policy = CopyPolicy {
            skip: &skip_files,
            winners: if winners.is_empty() { None } else { Some(&winners) },
            winner_provides: Some(&winner_provides),
            mod_id: &entry.id,
        };
        for root in roots
        {
            // A run never deploys a bootstrap root: the loader it carries is
            // installed only through the reviewed bootstrap flow.
            if root.kind.eq_ignore_ascii_case("bootstrap")
            {
                notes.push(format!(
                    "{}: bootstrap root {} not mounted; install it with bootstrap-install",
                    entry.id, root.source
                ));
                continue;
            }
            // Resolve both ends the way a run does: a source outside the
            // mod's package or a target outside the game is refused.
            let (Ok(relative_source), Ok(relative_target)) = (
                path_from_package_root(&root.source),
                path_from_package_root(&root.target),
            ) else
            {
                notes.push(format!(
                    "{}: root {} -> {} leaves the package or the game; not mounted",
                    entry.id, root.source, root.target
                ));
                continue;
            };
            let source = if relative_source.as_os_str().is_empty()
            {
                source_base.clone()
            }
            else
            {
                source_base.join(&relative_source)
            };
            let check = super::run_plan::RunFileCheck {
                policy: &policy,
                game_root,
                source: &source,
                target_relative: &relative_target,
                single_file: source.is_file(),
                include_runtime: false,
            };
            let file_route = if source.is_file()
            {
                Some(super::run_plan::run_file_decision(&check, &source))
            }
            else
            {
                None
            };
            if file_route.as_ref().is_some_and(|route| {
                route.decision != super::run_plan::RunFileDecision::Copy
            })
            {
                notes.push(format!(
                    "{}: {} not mounted; a run does not copy it",
                    entry.id, root.source
                ));
                continue;
            }
            if let Some(route) = file_route
            {
                // Overlaid where the run places it: a single-file root keeps
                // its name in its target folder.
                files.push(VfsFile {
                    mod_id: entry.id.clone(),
                    load_order: entry.load_order,
                    source: source.display().to_string(),
                    target: game_relative_target(&route.destination, game_root),
                    kind: root.kind,
                });
                continue;
            }
            if !source.is_dir()
            {
                notes.push(format!(
                    "{}: source {} does not exist",
                    entry.id,
                    source.display()
                ));
                continue;
            }
            // A folder mounts whole only when a run would copy every file in
            // it; otherwise the files the run copies are overlaid one by one.
            let tree = collect_files_recursive(&source).unwrap_or_default();
            let copied: Vec<(PathBuf, PathBuf)> = tree
                .iter()
                .filter_map(|file| {
                    let route = super::run_plan::run_file_decision(&check, file);
                    let decision = route.decision;
                    let destination = route.destination;
                    return (decision == super::run_plan::RunFileDecision::Copy)
                        .then(|| (file.clone(), destination));
                })
                .collect();
            if copied.len() == tree.len()
            {
                let mount = whole_folder_mount(WholeFolderMount {
                    mod_id: &entry.id,
                    load_order: entry.load_order,
                    source: &source,
                    kind: &root.kind,
                    declared_target: &root.target,
                    relative_target: &relative_target,
                });
                mounts.push(mount);
                continue;
            }
            notes.push(format!(
                "{}: {} mounted file by file; {} file(s) a run does not copy are left out",
                entry.id,
                root.source,
                tree.len() - copied.len()
            ));
            for (file, destination) in copied
            {
                files.push(VfsFile {
                    mod_id: entry.id.clone(),
                    load_order: entry.load_order,
                    source: file.display().to_string(),
                    target: game_relative_target(&destination, game_root),
                    kind: root.kind.clone(),
                });
            }
        }
    }
    if mounts.is_empty() && files.is_empty()
    {
        notes.push("no mountable install roots in this profile".to_string());
    }
    let unapplied = settings_a_mount_leaves_out(game_root, profile_name);
    notes.extend(unapplied);
    return Ok(VfsMountPlan {
        profile: profile_name.to_string(),
        game_root: game_root.display().to_string(),
        mounts,
        files,
        notes,
    });
}

/// Compute the overlay plan for a profile independently of any provider. This
/// is the data a virtual-filesystem engine would hand to a mount API; it does
/// not mount or launch anything and does not claim isolation.
/// A run destination as the game-relative path a file overlay names.
fn game_relative_target(destination: &Path, game_root: &Path) -> String
{
    return destination
        .strip_prefix(game_root)
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
}

/// One folder to mount whole, with where the run places it.
struct WholeFolderMount<'a>
{
    mod_id: &'a str,
    load_order: i32,
    source: &'a Path,
    kind: &'a str,
    declared_target: &'a str,
    relative_target: &'a Path,
}

/// One whole-folder mount: the folder is overlaid where the run places it.
fn whole_folder_mount(folder: WholeFolderMount<'_>) -> VfsMount
{
    let resolved_target = folder
        .relative_target
        .to_string_lossy()
        .replace('\\', "/");
    let target = if resolved_target.is_empty()
    {
        normalize_path(folder.declared_target)
    }
    else
    {
        resolved_target
    };
    return VfsMount {
        mod_id: folder.mod_id.to_string(),
        load_order: folder.load_order,
        source: folder.source.display().to_string(),
        target,
        kind: folder.kind.to_string(),
    };
}

/// What a run applies on top of the files it copies that a mount leaves out:
/// the profile's line patches and the ModLoader order it writes into
/// `modloader.ini`. A VFS launch shows the game the copies alone.
pub(crate) fn settings_a_mount_leaves_out(game_root: &Path, profile_name: &str) -> Vec<String>
{
    let mut notes = Vec::new();
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let patched = read_profile_json(&profile_path)
        .ok()
        .and_then(|profile| crate::planning::parse_profile_patches(&profile.extra).ok())
        .map(|patches| patches.len())
        .unwrap_or(0);
    if patched > 0
    {
        notes.push(format!(
            "{patched} file(s) the profile patches are not patched in a VFS launch; a run or an environment launch applies the patches"
        ));
    }
    let ordered = super::modloader_priority::profile_modloader_priorities(game_root, profile_name)
        .map(|priorities| priorities.by_folder.len())
        .unwrap_or(0);
    if ordered > 0
    {
        notes.push(format!(
            "ModLoader orders the profile's {ordered} folder(s) by its own priorities in a VFS launch; a run writes the profile's order and pinned priorities into modloader.ini"
        ));
    }
    return notes;
}
#[cfg(test)]
mod tests
{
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
        assert_eq!(plan.mounts.len(), SAMPLE_MOUNT_COUNT);
        assert_eq!(plan.mounts[0].mod_id, "first");
        assert_eq!(plan.mounts[0].target, "data");
        assert_eq!(plan.mounts[1].mod_id, "second");
        assert_eq!(plan.mounts[1].target, "models");
        assert!(plan.mounts[0].load_order < plan.mounts[1].load_order);
        assert_eq!(plan.files.len(), 1);
        assert_eq!(plan.files[0].target, "second.asi");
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
}
