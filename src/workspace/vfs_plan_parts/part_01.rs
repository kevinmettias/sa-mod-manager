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
            let resolved_target = relative_target.to_string_lossy().replace('\\', "/");
            let root_target = if resolved_target.is_empty()
            {
                normalize_path(&root.target)
            }
            else
            {
                resolved_target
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
            if file_route.is_some()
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
                mounts.push(VfsMount {
                    mod_id: entry.id.clone(),
                    load_order: entry.load_order,
                    source: source.display().to_string(),
                    target: root_target,
                    kind: root.kind,
                });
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
                let target = destination
                    .strip_prefix(game_root)
                    .map(|relative| relative.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                files.push(VfsFile {
                    mod_id: entry.id.clone(),
                    load_order: entry.load_order,
                    source: file.display().to_string(),
                    target,
                    kind: root.kind.clone(),
                });
            }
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
