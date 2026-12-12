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

/// Compute the overlay plan for a profile independently of any provider. This
/// is the data a virtual-filesystem engine would hand to a mount API; it does
/// not mount or launch anything and does not claim isolation.
/// Resolve a file root's target to the destination file name.
fn resolved_vfs_target(target: &str, file_name: &str) -> String
{
    if target.is_empty() || target == "."
    {
        return file_name.to_string();
    }
    if target
        .to_ascii_lowercase()
        .ends_with(&file_name.to_ascii_lowercase())
    {
        return target.to_string();
    }
    return format!("{target}/{file_name}");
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
        if !crate::planning::mod_config_deploys(&config)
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
        for root in roots
        {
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
            let resolved_target = relative_target.to_string_lossy().replace('\\', "/");
            let root_target = if resolved_target.is_empty()
            {
                normalize_path(&root.target)
            }
            else
            {
                resolved_target
            };
            if source.is_file()
            {
                let file_name = source
                    .file_name()
                    .and_then(OsStr::to_str)
                    .unwrap_or("");
                let target = root_target.clone();
                // A file root's target is a directory or empty; resolve it to
                // the actual destination file name.
                let target = resolved_vfs_target(&target, file_name);
                files.push(VfsFile {
                    mod_id: entry.id.clone(),
                    load_order: entry.load_order,
                    source: source.display().to_string(),
                    target,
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
            mounts.push(VfsMount {
                mod_id: entry.id.clone(),
                load_order: entry.load_order,
                source: source.display().to_string(),
                target: root_target,
                kind: root.kind,
            });
        }
    }
    if mounts.is_empty() && files.is_empty()
    {
        notes.push("no mountable install roots in this profile".to_string());
    }
    return Ok(VfsMountPlan {
        profile: profile_name.to_string(),
        game_root: game_root.display().to_string(),
        mounts,
        files,
        notes,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the mount plan under judgment is what these name.
    const FIRST_WEIGHT: usize = 10;
    const SECOND_WEIGHT: usize = 20;
    const SAMPLE_MOUNT_COUNT: usize = 2;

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
        for (id, load_order, target) in [
            ("first", FIRST_WEIGHT, "data"),
            ("second", SECOND_WEIGHT, "models"),
        ]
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
                        r#",{"source":"second.asi","target":"second.asi","kind":"asi","enabled":true,"optional":false}"#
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
}
