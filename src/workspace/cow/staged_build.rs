//! The build itself: a staging tree filled from the base install and the profile's placements, then renamed into place.

use crate::model::CowEntryKind;
use super::{log_info, log_warn, Path, CowBuildOptions, CowBuildProgress, CowBuildReport, AppError, ensure_state, environment_root, manifest_path, fs, deployment_directory, safe_name, unix_now, collect_run_plan_including_runtime, state_directory, CowManifest, profile_manifest_hash, current_game_version, current_game_generation, CowStats, BTreeSet, base_relative_key, collect_files_following_links, is_skipping_base_modloader, is_clone_supported, free_space_bytes, disk_space_shortfall, human_bytes, place_base_file, PlacementOptions, ErrorContext, link_count, base_entry, BaseEntryFacts, CowEntry, relative_string, copy_file_atomic, modified_unix, sha256_file, entry_key, EnvironmentBuild, apply_environment_patches, activate_environment_modloader, finalize_stats, recipe_digest, write_text_atomic, PathBuf};

/// Progress is reported once per this many completed files.
pub(super) const PROGRESS_ENTRY_BATCH: usize = 16;

/// What a build does with an environment already built for the profile.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ExistingEnvironment
{
    /// Refuse: `build` never replaces one.
    Refuse,
    /// Keep it in place while the new one is staged, and move it to the trash
    /// only once the new one is complete, just before the new one is renamed
    /// in. A rebuild used to trash it first: stopped part way (a whole copy of
    /// the game takes minutes where the volume cannot block-clone), it left
    /// no environment at all.
    ReplaceWhenBuilt,
}

pub(super) fn build_environment_with_options_and_progress_locked(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
    existing: ExistingEnvironment,
) -> Result<CowBuildReport, AppError>
{
    // The game folder is copied as the environment's vanilla base; a run's
    // files still in it would become part of every launch from it.
    super::super::baseline::ensure_no_mods_in_place(game_root, "building an environment")?;
    // Cloning isolates large assets without copying them; it rules out
    // hardlinks for those files.
    let clone = options.clone;
    let mut hardlink = options.hardlink && !clone;
    let hash_links = options.hash_links;
    ensure_state(game_root)?;
    let root = environment_root(game_root, profile_name);
    let manifest_path = manifest_path(game_root, profile_name);
    // A build writes the manifest, then renames the staging directory into
    // place. An interruption between those steps leaves a manifest for a root
    // that never appeared; that build never completed, so discard the record
    // and build again instead of refusing forever.
    if manifest_path.exists() && !root.exists()
    {
        log_warn!(
            "discarding interrupted environment manifest for `{profile_name}` (no environment root)"
        );
        fs::remove_file(&manifest_path)?;
    }
    let replacing = existing == ExistingEnvironment::ReplaceWhenBuilt && root.exists();
    if !replacing && (root.exists() || manifest_path.exists())
    {
        return Err(AppError::Usage(format!(
            "environment for `{}` already exists at {}; remove the deployment directory to rebuild",
            profile_name,
            root.display()
        )));
    }
    let deployments = deployment_directory(game_root, profile_name);
    fs::create_dir_all(&deployments)?;
    // Staging folders for this profile that are old enough cannot belong to a
    // live build (a build that takes an hour has bigger problems); remove them
    // so interrupted builds do not accumulate. A concurrent fresh build keeps
    // its folder.
    remove_interrupted_staging(&deployments, profile_name);
    let staging = deployments.join(format!(
        ".building-{}-{}-{}",
        safe_name(profile_name),
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&staging)?;
    // An error part-way through a copy must not leave a large partial tree.
    // The rename below disarms the guard once the environment is in place.
    let mut staging_cleanup = StagingCleanup {
        path: staging.clone(),
        armed: true,
    };
    let plan = collect_run_plan_including_runtime(game_root, profile_name)?;
    let state = state_directory(game_root);
    let mut manifest = CowManifest {
        version: 1,
        profile: profile_name.to_string(),
        install_root: game_root.display().to_string(),
        environment_root: root.display().to_string(),
        created_unix: unix_now(),
        profile_hash: profile_manifest_hash(game_root, profile_name).ok(),
        inputs_revision: super::super::profile_inputs_revision(game_root, profile_name).ok(),
        game_version: current_game_version(game_root),
        game_generation: current_game_generation(game_root),
        write_isolated: true,
        recipe_sha256: String::new(),
        base: Vec::new(),
        overlay: Vec::new(),
        stats: CowStats::default(),
    };
    // Adopted mods are deployed where they lie, so the plan places none of
    // their files; the base walk must keep them even under modloader/.
    let in_place: BTreeSet<String> = plan
        .in_place
        .iter()
        .filter_map(|destination| destination.strip_prefix(game_root).ok())
        .map(base_relative_key)
        .collect();
    // What the game reads: a folder moved elsewhere behind a junction is part
    // of the game. A link into the manager's own state is not followed.
    let mut base_files = collect_files_following_links(game_root, std::slice::from_ref(&state))?;
    base_files.retain(|source| {
        if source.starts_with(&state)
        {
            return false;
        }
        let Ok(relative) = source.strip_prefix(game_root) else {
            return false;
        };
        return !is_skipping_base_modloader(relative) || in_place.contains(&base_relative_key(relative));
    });
    // Where the volume cannot block-clone (NTFS), the large game assets a game
    // never writes (archives, models, audio: see `should_link`) are hardlinked
    // to the install instead of copied: they stay where they are, and the
    // environment holds only links and what the profile changes. A full copy
    // of the game per profile (24 GB for GTA IV) is what `--copy` asks for.
    // Everything the game or a tool may write (executables, loaders, configs,
    // data tables) is still a real copy.
    if clone && !hardlink && !is_clone_supported(&staging)
    {
        hardlink = true;
        log_info!("the volume cannot block-clone; hardlinking the game's large read-only assets instead of copying them");
    }
    if !hardlink
    {
        let clone_available = clone && is_clone_supported(&staging);
        let required = if clone_available
        {
            0
        }
        else
        {
            base_files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum()
        };
        if let Some(available) = free_space_bytes(&deployments)
            && let Some((needed, available)) = disk_space_shortfall(required, available)
        {
            // The staging guard removes the probe/staging files on return.
            return Err(AppError::Usage(format!(
                "not enough free space to build an isolated environment: about {} is needed, {} is \
                 free on the volume holding {}; free space or build with --hardlink (shared \
                 storage, not a write barrier)",
                human_bytes(needed),
                human_bytes(available),
                deployments.display()
            )));
        }
    }
    let total_files = base_files
        .len()
        .saturating_add(plan.placements.len())
        .saturating_add(1);
    let mut done_files = 0usize;
    let report_progress = |phase: crate::model::CowBuildPhase, done: usize| {
        if let Some(callback) = progress
        {
            callback(CowBuildProgress {
                phase,
                files_done: done,
                files_total: total_files,
            });
        }
    };
    report_progress(crate::model::CowBuildPhase::Base, 0);
    for source in base_files
    {
        let Ok(relative) = source.strip_prefix(game_root) else {
            continue;
        };
        let destination = staging.join(relative);
        let (kind, bytes, sha256) = place_base_file(
            &source,
            &destination,
            relative,
            PlacementOptions {
                hardlink,
                hash_links,
                clone,
            },
        )?;
        // Record the environment file's own metadata: a copy gets a fresh
        // mtime, a link shares the base inode.
        let metadata = fs::metadata(&destination)
            .with_context(|| format!("read metadata {}", destination.display()))?;
        let nlink = if kind == CowEntryKind::Link
        {
            link_count(&destination)
        }
        else
        {
            None
        };
        let mut entry = base_entry(
            relative,
            BaseEntryFacts {
                kind,
                bytes,
                metadata: &metadata,
                nlink,
            },
        );
        entry.sha256 = sha256;
        manifest.base.push(entry);
        manifest.stats.base.files = manifest.stats.base.files.saturating_add(1);
        if kind == CowEntryKind::Link
        {
            manifest.stats.base.linked = manifest.stats.base.linked.saturating_add(1);
        }
        else if kind == CowEntryKind::Clone
        {
            manifest.stats.base.cloned = manifest.stats.base.cloned.saturating_add(1);
            manifest.stats.cloned_bytes = manifest.stats.cloned_bytes.saturating_add(bytes);
        }
        else
        {
            manifest.stats.base.copied = manifest.stats.base.copied.saturating_add(1);
            manifest.stats.copied_bytes = manifest.stats.copied_bytes.saturating_add(bytes);
        }
        done_files = done_files.saturating_add(1);
        if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
        {
            report_progress(crate::model::CowBuildPhase::Base, done_files);
        }
    }
    report_progress(crate::model::CowBuildPhase::Base, done_files);
    // Any remaining hardlink means an in-place write through the environment
    // can reach the install; clones and copies are independent.
    manifest.write_isolated = manifest.stats.base.linked == 0;
    let mut overlay_paths: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    report_progress(crate::model::CowBuildPhase::Overlay, done_files);
    for placement in &plan.placements
    {
        let Ok(relative) = placement.destination.strip_prefix(game_root) else {
            manifest.overlay.push(CowEntry {
                path: placement.destination.display().to_string(),
                kind: CowEntryKind::Skip,
                bytes: 0,
                modified_unix: 0,
                nlink: None,
                sha256: None,
                mod_id: Some(placement.mod_id.clone()),
            });
            done_files = done_files.saturating_add(1);
            if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
            {
                report_progress(crate::model::CowBuildPhase::Overlay, done_files);
            }
            continue;
        };
        let destination = staging.join(relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("create directory {}", parent.display()))?;
        }
        if !placement.source.exists()
        {
            manifest.overlay.push(CowEntry {
                path: relative_string(relative),
                kind: CowEntryKind::Missing,
                bytes: 0,
                modified_unix: 0,
                nlink: None,
                sha256: None,
                mod_id: Some(placement.mod_id.clone()),
            });
            done_files = done_files.saturating_add(1);
            if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
            {
                report_progress(crate::model::CowBuildPhase::Overlay, done_files);
            }
            continue;
        }
        // A mod's large read-only assets (texture and model archives) are
        // linked to the library copy as the game's own are to the install:
        // copying them put a second copy of every mod into each environment
        // (13.9 GB for one San Andreas profile). Patches replace a file
        // rather than write into it, so a link never carries an edit back.
        let source_bytes = fs::metadata(&placement.source).map(|metadata| metadata.len()).unwrap_or(0);
        let linked = hardlink
            && super::base_placement::should_link(relative, source_bytes)
            && fs::hard_link(&placement.source, &destination).is_ok();
        if !linked
        {
            copy_file_atomic(&placement.source, &destination)?;
        }
        let metadata = fs::metadata(&destination)
            .with_context(|| format!("read metadata {}", destination.display()))?;
        let bytes = metadata.len();
        manifest.overlay.push(CowEntry {
            path: relative_string(relative),
            kind: CowEntryKind::Overlay,
            bytes,
            modified_unix: modified_unix(&metadata),
            nlink: None,
            sha256: Some(sha256_file(&destination)?),
            mod_id: Some(placement.mod_id.clone()),
        });
        overlay_paths.insert(entry_key(&relative_string(relative)));
        done_files = done_files.saturating_add(1);
        if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
        {
            report_progress(crate::model::CowBuildPhase::Overlay, done_files);
        }
    }
    // A run patches after every mod copy and before ModLoader's priorities.
    let environment = EnvironmentBuild {
        root: &staging,
        game_root,
        profile_name,
    };
    apply_environment_patches(&environment, &mut manifest, &mut overlay_paths)?;
    // A build copies only the profile's own folders: none to switch off.
    if let Some(entry) = activate_environment_modloader(&environment, &[])?
    {
        overlay_paths.insert(entry_key(&entry.path));
        manifest.overlay.push(entry);
        done_files = done_files.saturating_add(1);
    }
    report_progress(crate::model::CowBuildPhase::Finalizing, done_files.max(total_files));
    // An overlay replaces its base file; the base entry would otherwise claim a
    // link that the copy intentionally broke. The overlay entry owns the path.
    manifest
        .base
        .retain(|entry| !overlay_paths.contains(&entry_key(&entry.path)));
    finalize_stats(&mut manifest);
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize environment manifest: {err}")))?;
    if replacing
    {
        // The new environment is complete: only now does the old one leave,
        // restorable from the trash. Both moves are renames on one volume.
        super::super::trash::move_paths_to_trash(game_root, "cow", &[root.clone(), manifest_path.clone()])?;
    }
    write_text_atomic(&manifest_path, &format!("{text}\n"))?;
    fs::rename(&staging, &root)
        .with_context(|| format!("move environment into {}", root.display()))?;
    staging_cleanup.armed = false;
    return Ok(CowBuildReport {
        profile: profile_name.to_string(),
        environment_root: root.display().to_string(),
        manifest_path: manifest_path.display().to_string(),
        recipe_sha256: manifest.recipe_sha256,
        game_version: manifest.game_version,
        stats: manifest.stats,
    });
}

/// Removes a failed build's staging tree unless the build completed and moved
/// it into place.
pub(super) struct StagingCleanup
{
    pub(super) path: PathBuf,
    pub(super) armed: bool,
}

impl Drop for StagingCleanup
{
    fn drop(&mut self)
    {
        if self.armed
        {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

pub(super) const STALE_BUILD_SECS: u64 = 3600;

/// Remove staging directories left by an interrupted build of this profile:
/// one whose building process (named in the folder) has gone, or one older
/// than `STALE_BUILD_SECS`. A concurrent build keeps its own staging
/// directory. Waiting out the age alone kept a stopped build's partial copy
/// of the game, many gigabytes, for an hour.
pub(super) fn remove_interrupted_staging(deployments: &Path, profile_name: &str)
{
    let prefix = format!(".building-{}-", safe_name(profile_name));
    let Ok(entries) = fs::read_dir(deployments)
    else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&prefix)
        {
            continue;
        }
        let Ok(metadata) = entry.metadata()
        else
        {
            continue;
        };
        let is_old = unix_now().saturating_sub(modified_unix(&metadata)) >= STALE_BUILD_SECS;
        if !is_old && is_builder_running(&name)
        {
            continue;
        }
        if let Err(err) = fs::remove_dir_all(entry.path())
        {
            log_warn!(
                "could not remove interrupted environment staging {}: {err}",
                entry.path().display()
            );
        }
    }
}

/// Whether the process a staging folder names (`.building-<profile>-<pid>-<unix>`)
/// is still running. Off Windows no process can be checked: every folder
/// counts as live until it is old.
fn is_builder_running(name: &str) -> bool
{
    if !cfg!(windows)
    {
        return true;
    }
    let mut fields = name.rsplit('-');
    let _started = fields.next();
    let Some(pid) = fields.next().and_then(|pid| pid.parse::<u32>().ok()) else {
        return true;
    };
    return crate::game_launch::is_program_running_as(pid, None);
}
