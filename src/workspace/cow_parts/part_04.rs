
const STALE_BUILD_SECS: u64 = 3600;
/// Remove staging directories left by an interrupted build of this profile.
/// Only folders older than `STALE_BUILD_SECS` are removed so a concurrent
/// fresh build keeps its own staging directory.
fn remove_interrupted_staging(deployments: &Path, profile_name: &str)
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
        if unix_now().saturating_sub(modified_unix(&metadata)) < STALE_BUILD_SECS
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

fn finalize_stats(manifest: &mut CowManifest)
{
    let linked_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "link")
        .count();
    let cloned_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "clone")
        .count();
    let cloned_bytes: u64 = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "clone")
        .map(|entry| entry.bytes)
        .sum();
    let copied_base_files = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "copy")
        .count();
    let base_bytes: u64 = manifest
        .base
        .iter()
        .filter(|entry| entry.kind == "copy")
        .map(|entry| entry.bytes)
        .sum();
    let overlay_files = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == "overlay")
        .count();
    let overlay_bytes: u64 = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == "overlay")
        .map(|entry| entry.bytes)
        .sum();
    manifest.stats = CowStats {
        base: BaseFileStatCounts {
            files: manifest.base.len(),
            linked: linked_base_files,
            cloned: cloned_base_files,
            copied: copied_base_files,
        },
        cloned_bytes,
        overlay_files,
        copied_bytes: base_bytes + overlay_bytes,
    };
}

/// Rebuild an environment, keeping the previous one in the manager trash so it
/// remains restorable. Used after a mod rollback or a profile change.
pub(crate) fn rebuild_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowBuildReport, AppError>
{
    return rebuild_environment_with_options(
        game_root,
        profile_name,
        CowBuildOptions::default(),
    );
}

pub(crate) fn rebuild_environment_with_options(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
) -> Result<CowBuildReport, AppError>
{
    return rebuild_environment_with_options_and_progress(
        game_root,
        profile_name,
        options,
        None,
    );
}

pub(crate) fn rebuild_environment_with_options_and_progress(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<CowBuildReport, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    // Refused before the current environment goes to the trash, so it stays.
    super::baseline::ensure_no_mods_in_place(game_root, "rebuilding an environment")?;
    ensure_environment_preflight(game_root, profile_name, options.force)?;
    // The player's data the game wrote into the environment (CLEO's script
    // saves) is not the build's to discard: it moves into the new one.
    let carried = stash_environment_user_data(game_root, profile_name)?;
    // Only a built environment goes to trash; a failed build's leftover
    // folder is reused by the build below.
    if has_environment_hold(game_root, profile_name)
    {
        let deployments = deployment_directory(game_root, profile_name);
        super::trash::move_paths_to_trash(game_root, "cow", &[deployments])?;
    }
    let report = build_environment_with_options_and_progress_locked(
        game_root,
        profile_name,
        options,
        progress,
    )?;
    if let Err(err) = restore_environment_user_data(game_root, profile_name, &carried)
    {
        log_warn!(
            "the rebuilt environment of `{profile_name}` lacks some of the player's data the old one held ({err}); it is in the trash with the previous environment"
        );
    }
    // The new environment verified before `build_...` returned. Only now is it
    // safe to discard older environments beyond the configured keep count; a
    // failed build above left the previous environment in trash restorable.
    match super::trash::prune_trash_kind(
        game_root,
        "cow",
        crate::settings::environment_trash_keep(),
    )
    {
        Ok((removed, bytes)) if removed > 0 =>
        {
            log_info!(
                "pruned {removed} old environment batch(es) from trash, {} freed",
                human_bytes(bytes)
            );
        }
        Ok(_) => {}
        Err(err) => log_warn!("could not prune old environment trash: {err}"),
    }
    return Ok(report);
}

/// Remove an environment into the manager trash. Returns whether one existed.
pub(crate) fn delete_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<bool, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    let deployments = deployment_directory(game_root, profile_name);
    // A folder without a built environment is a failed build's debris, not an
    // environment batch to keep; trashing it would evict a real one.
    if !has_environment_hold(game_root, profile_name)
    {
        return Ok(false);
    }
    super::trash::move_paths_to_trash(game_root, "cow", &[deployments])?;
    match super::trash::prune_trash_kind(
        game_root,
        "cow",
        crate::settings::environment_trash_keep(),
    )
    {
        Ok((removed, bytes)) if removed > 0 =>
        {
            log_info!(
                "pruned {removed} old environment batch(es) from trash, {} freed",
                human_bytes(bytes)
            );
        }
        Ok(_) => {}
        Err(err) => log_warn!("could not prune old environment trash: {err}"),
    }
    return Ok(true);
}

/// Compare the environment against its manifest. Base links must still be
/// present, unchanged, and still linked; overlay files must match their hash.
pub(crate) fn verify_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowVerifyReport, AppError>
{
    return verify_environment_with(game_root, profile_name, HashDepth::Full);
}

/// Launch-time verification checks existence, size and mtime without re-reading
/// every byte. A full `environment verify` remains the explicit deep check; an
/// 18 GB environment otherwise spends minutes hashing before the game appears.
pub(crate) fn verify_environment_fast(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowVerifyReport, AppError>
{
    return verify_environment_with(game_root, profile_name, HashDepth::Quick);
}

fn read_manifest(game_root: &Path, profile: &str) -> Result<Option<CowManifest>, AppError>
{
    let path = manifest_path(game_root, profile);
    if !path.is_file()
    {
        return Ok(None);
    }
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read environment manifest {}", path.display()))?;
    let manifest = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid environment manifest {}: {err}", path.display())))?;
    return Ok(Some(manifest));
}

fn verify_environment_with(
    game_root: &Path,
    profile_name: &str,
    depth: HashDepth,
) -> Result<CowVerifyReport, AppError>
{
    let full_hash = depth.is_full();
    let root = environment_root(game_root, profile_name);
    let mut report = CowVerifyReport {
        profile: profile_name.to_string(),
        environment_root: root.display().to_string(),
        ok: true,
        recipe_sha256: String::new(),
        game_version: None,
        missing: Vec::new(),
        changed: Vec::new(),
        unexpected: Vec::new(),
        unsafe_unexpected: Vec::new(),
        notes: Vec::new(),
    };
    let Some(manifest) = read_manifest(game_root, profile_name)? else {
        report.ok = false;
        report.notes.push("environment manifest is missing".to_string());
        return Ok(report);
    };
    report.recipe_sha256 = manifest.recipe_sha256.clone();
    report.game_version = manifest.game_version.clone();
    // Overlay entries are recorded in load order, so the last entry for a path
    // is the one that landed. Earlier providers lost the conflict; verifying
    // their hashes against the winner reports a permanent false mismatch. An
    // overlay also retires the base entry for the same path.
    // Paths are one file whatever their spelling (see `entry_key`).
    let winners: std::collections::BTreeMap<String, &CowEntry> = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == "overlay")
        .map(|entry| (entry_key(&entry.path), entry))
        .collect();
    for entry in &manifest.base
    {
        if winners.contains_key(&entry_key(&entry.path))
        {
            continue;
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if entry.kind != "link" && entry.kind != "copy" && entry.kind != "clone"
        {
            continue;
        }
        if is_volatile_environment_file(&entry.path)
        {
            continue;
        }
        let relative = entry.path.replace('/', "\\");
        let path = root.join(relative);
        if !path.exists()
        {
            report.missing.push(entry.path.clone());
            continue;
        }
        let metadata = match fs::metadata(&path)
        {
            Ok(metadata) => metadata,
            Err(_) => {
                report.missing.push(entry.path.clone());
                continue;
            }
        };
        // Copies carry a strong hash; a hash mismatch catches an in-place edit
        // even when size and mtime were preserved. Linked files necessarily
        // fall back to size/mtime/link-count (hashing the base is too costly).
        if full_hash
            && let Some(expected) = entry.sha256.as_deref()
        {
            match sha256_file(&path)
            {
                Ok(actual) if actual != expected => {
                    report.changed.push(entry.path.clone());
                    continue;
                }
                Err(_) => {
                    report.changed.push(entry.path.clone());
                    continue;
                }
                Ok(_) => {}
            }
            if metadata.len() != entry.bytes
            {
                report.changed.push(entry.path.clone());
                continue;
            }
        }
        else if !is_fast_entry_match(&path, entry, &metadata)
        {
            report.changed.push(entry.path.clone());
            continue;
        }
        if entry.kind == "link"
        {
            let current = link_count(&path).unwrap_or(0);
            let expected = entry.nlink.unwrap_or(1);
            if current < expected
            {
                report.changed.push(entry.path.clone());
            }
        }
    }
    for entry in winners.values()
    {
        if is_volatile_environment_file(&entry.path)
        {
            continue;
        }
        let relative = entry.path.replace('/', "\\");
        let path = root.join(relative);
        if !path.exists()
        {
            report.missing.push(entry.path.clone());
            continue;
        }
        if full_hash
        {
            match (entry.sha256.as_deref(), sha256_file(&path))
            {
                (Some(expected), Ok(actual)) if expected != actual => {
                    report.changed.push(entry.path.clone());
                }
                (Some(_), Err(_)) => report.changed.push(entry.path.clone()),
                _ => {}
            }
        }
        else
        {
            match fs::metadata(&path)
            {
                Ok(metadata) if is_fast_entry_match(&path, entry, &metadata) => {}
                _ => report.changed.push(entry.path.clone()),
            }
        }
    }
    // Inventory unexpected files, so an injected DLL/ASI cannot disappear from
    // verification just because it is not in the manifest.
    let expected: std::collections::BTreeSet<String> = manifest
        .base
        .iter()
        .chain(manifest.overlay.iter())
        .map(|entry| entry_key(&entry.path))
        .collect();
    if let Ok(files) = collect_files_recursive(&root)
    {
        for file in files
        {
            let Ok(relative) = file.strip_prefix(&root) else {
                continue;
            };
            let relative = relative_string(relative);
            if !expected.contains(&entry_key(&relative))
                && report.unexpected.len() < UNEXPECTED_ENTRY_LIMIT
            {
                note_unexpected_file(relative, &mut report);
            }
        }
    }
    report.unexpected.sort();
    report.unsafe_unexpected.sort();
    if !report.unexpected.is_empty()
    {
        report.notes.push(format!(
            "{} unexpected file(s) under the environment root; they are not part of the \
             manifest",
            report.unexpected.len()
        ));
    }
    if !report.unsafe_unexpected.is_empty()
    {
        report.notes.push(format!(
            "{} unexpected executable/runtime file(s) block verification: {}",
            report.unsafe_unexpected.len(),
            report.unsafe_unexpected.join(", ")
        ));
    }
    report.ok = report.missing.is_empty()
        && report.changed.is_empty()
        && report.unsafe_unexpected.is_empty();
    if !report.ok
    {
        log_warn!(
            "environment `{profile_name}` does not verify: missing={:?} changed={:?} unsafe_unexpected={:?}",
            report.missing,
            report.changed,
            report.unsafe_unexpected
        );
    }
    return Ok(report);
}

/// Record one unexpected environment file, flagging executable/runtime ones.
fn note_unexpected_file(relative: String, report: &mut CowVerifyReport)
{
    if is_unsafe_runtime_file(&relative)
    {
        report.unsafe_unexpected.push(relative.clone());
    }
    report.unexpected.push(relative);
}

/// Whether a launch holds the manager until the game exits.
#[derive(Clone, Copy)]
pub(crate) enum LaunchWait
{
    Wait,
    Detach,
}
