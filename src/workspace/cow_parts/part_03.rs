
/// Build progress for a long copy/clone. The UI shows this while a large
/// environment is created in the background.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct CowBuildProgress
{
    /// `base`, `overlay` or `finalizing`.
    pub(crate) phase: String,
    pub(crate) files_done: usize,
    pub(crate) files_total: usize,
}

pub(crate) fn build_environment_with_options(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
) -> Result<CowBuildReport, AppError>
{
    return build_environment_with_options_and_progress(
        game_root,
        profile_name,
        options,
        None,
    );
}

pub(crate) fn build_environment_with_options_and_progress(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<CowBuildReport, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    ensure_environment_preflight(game_root, profile_name, options.force)?;
    return build_environment_with_options_and_progress_locked(
        game_root,
        profile_name,
        options,
        progress,
    );
}

/// Refuse to build an environment from a profile a native run refuses. The
/// environment copies the same content, so a mod awaiting review, a library
/// that lost files or an unmet requirement is as wrong here. The preflight
/// logs its warnings, and forced, each blocker as the override it is.
fn ensure_environment_preflight(game_root: &Path, profile_name: &str, force: ForceMode) -> Result<(), AppError>
{
    let preflight = super::preflight_profile(game_root, profile_name, force)?;
    if preflight.is_blocked()
    {
        return Err(AppError::Usage(preflight.blocker_message()));
    }
    return Ok(());
}

fn build_environment_with_options_and_progress_locked(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<CowBuildReport, AppError>
{
    // The game folder is copied as the environment's vanilla base; a run's
    // files still in it would become part of every launch from it.
    super::baseline::ensure_no_mods_in_place(game_root, "building an environment")?;
    // Cloning isolates large assets without copying them; it rules out
    // hardlinks for those files.
    let clone = options.clone;
    let hardlink = options.hardlink && !clone;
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
    if root.exists() || manifest_path.exists()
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
        inputs_revision: super::profile_inputs_revision(game_root, profile_name).ok(),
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
    let total_files = base_files.len() + plan.placements.len() + 1;
    let mut done_files = 0usize;
    let report_progress = |phase: &str, done: usize| {
        if let Some(callback) = progress
        {
            callback(CowBuildProgress {
                phase: phase.to_string(),
                files_done: done,
                files_total: total_files,
            });
        }
    };
    report_progress("base", 0);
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
        let nlink = if kind == "link"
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
        manifest.stats.base.files += 1;
        if kind == "link"
        {
            manifest.stats.base.linked += 1;
        }
        else if kind == "clone"
        {
            manifest.stats.base.cloned += 1;
            manifest.stats.cloned_bytes += bytes;
        }
        else
        {
            manifest.stats.base.copied += 1;
            manifest.stats.copied_bytes += bytes;
        }
        done_files += 1;
        if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
        {
            report_progress("base", done_files);
        }
    }
    report_progress("base", done_files);
    // Any remaining hardlink means an in-place write through the environment
    // can reach the install; clones and copies are independent.
    manifest.write_isolated = manifest.stats.base.linked == 0;
    let mut overlay_paths: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    report_progress("overlay", done_files);
    for placement in &plan.placements
    {
        let Ok(relative) = placement.destination.strip_prefix(game_root) else {
            manifest.overlay.push(CowEntry {
                path: placement.destination.display().to_string(),
                kind: "skip".to_string(),
                bytes: 0,
                modified_unix: 0,
                nlink: None,
                sha256: None,
                mod_id: Some(placement.mod_id.clone()),
            });
            done_files += 1;
            if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
            {
                report_progress("overlay", done_files);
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
                kind: "missing".to_string(),
                bytes: 0,
                modified_unix: 0,
                nlink: None,
                sha256: None,
                mod_id: Some(placement.mod_id.clone()),
            });
            done_files += 1;
            if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
            {
                report_progress("overlay", done_files);
            }
            continue;
        }
        copy_file_atomic(&placement.source, &destination)?;
        let metadata = fs::metadata(&destination)
            .with_context(|| format!("read metadata {}", destination.display()))?;
        let bytes = metadata.len();
        manifest.overlay.push(CowEntry {
            path: relative_string(relative),
            kind: "overlay".to_string(),
            bytes,
            modified_unix: modified_unix(&metadata),
            nlink: None,
            sha256: Some(sha256_file(&destination)?),
            mod_id: Some(placement.mod_id.clone()),
        });
        overlay_paths.insert(entry_key(&relative_string(relative)));
        done_files += 1;
        if done_files.is_multiple_of(PROGRESS_ENTRY_BATCH)
        {
            report_progress("overlay", done_files);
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
        done_files += 1;
    }
    report_progress("finalizing", done_files.max(total_files));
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

/// A stable digest of what the environment is made of, not how it was built.
/// Sorted rows make it independent of directory iteration order; overlay
/// entries carry their content hash and mod id. Base entries use path and size
/// only: a copy records a hash and a link does not, and hashing a whole game
/// install at build time would cost more than the digest is worth. Build mode
/// (link/clone/copy) and timestamps are deliberately excluded.
fn recipe_digest(
    profile_hash: Option<&str>,
    game_version: Option<&str>,
    base: &[CowEntry],
    overlay: &[CowEntry],
) -> String
{
    let mut rows: Vec<String> = Vec::new();
    if let Some(hash) = profile_hash
    {
        rows.push(format!("profile\t{hash}"));
    }
    if let Some(version) = game_version
    {
        rows.push(format!("game\t{version}"));
    }
    for entry in base
    {
        rows.push(format!("base\t{}\t{}", entry.path, entry.bytes));
    }
    for entry in overlay
    {
        rows.push(format!(
            "overlay\t{}\t{}\t{}\t{}\t{}",
            entry.path,
            entry.kind,
            entry.bytes,
            entry.sha256.as_deref().unwrap_or("-"),
            entry.mod_id.as_deref().unwrap_or("-")
        ));
    }
    rows.sort();
    let mut hasher = Sha256::new();
    hasher.update(b"sa-mod-manager environment recipe v1\n");
    for row in &rows
    {
        hasher.update(row.as_bytes());
        hasher.update(b"\n");
    }
    let mut hex = String::with_capacity(SHA256_LABELED_HEX_BYTES);
    hex.push_str("sha256:");
    for byte in hasher.finalize()
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return hex;
}

/// Removes a failed build's staging tree unless the build completed and moved
/// it into place.
struct StagingCleanup
{
    path: PathBuf,
    armed: bool,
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
