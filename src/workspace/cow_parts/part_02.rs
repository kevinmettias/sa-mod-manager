
/// Whether this volume supports a block clone, probed with two small files in
/// the build destination. False means large assets will be copied, so the
/// disk-space preflight must reserve their full size.
fn clone_supported(directory: &Path) -> bool
{
    let source = directory.join(".clone-probe-source");
    let destination = directory.join(".clone-probe-destination");
    let payload = vec![0u8; CLONE_PROBE_BYTES];
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if fs::write(&source, &payload).is_err() || fs::write(&destination, &payload).is_err()
    {
        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&destination);
        return false;
    }
    let supported = clone_file_block(&source, &destination);
    let _ = fs::remove_file(&source);
    let _ = fs::remove_file(&destination);
    return supported;
}

fn place_base_file(
    source: &Path,
    destination: &Path,
    relative: &Path,
    options: PlacementOptions,
) -> Result<(&'static str, u64, Option<String>), AppError>
{
    let PlacementOptions {
        hardlink,
        hash_links,
        clone,
    } = options;
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create directory {}", parent.display()))?;
    }
    let metadata = fs::metadata(source)
        .with_context(|| format!("read metadata {}", source.display()))?;
    let bytes = metadata.len();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if clone && should_link(relative, bytes) && clone_file_block(source, destination)
    {
        // Cloned extents are independent of the base file; a write through the
        // environment cannot reach the install.
        return Ok(("clone", bytes, None));
    }
    if hardlink && should_link(relative, bytes)
    {
        match fs::hard_link(source, destination)
        {
            Ok(()) =>
            {
                // Opt-in: hash the shared file so a later in-place write is
                // detectable even though size/mtime/link count can be spoofed.
                let sha256 = hash_links.then(|| sha256_file(source).ok()).flatten();
                return Ok(("link", bytes, sha256));
            }
            Err(err) => {
                log_debug!(
                    "hardlink failed for {} ({err}); copying instead",
                    source.display()
                );
            }
        }
    }
    copy_file_atomic(source, destination)?;
    // Copies are ours; record strong identity so verification can detect an
    // in-place change independent of size/mtime.
    let sha256 = sha256_file(destination).ok();
    return Ok(("copy", bytes, sha256));
}

/// Whether a base file may be hardlinked, hash-checked, or block-cloned.
struct PlacementOptions
{
    hardlink: bool,
    hash_links: bool,
    clone: bool,
}

/// Only large, immutable game assets are hardlinked. Anything the game or the
/// manager may rewrite (executables, loaders, configs, data tables, logs) is a
/// real copy, so an in-place write cannot reach the base install.
fn should_link(relative: &Path, bytes: u64) -> bool
{
    let extension = relative
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // Anything the game or a tool commonly rewrites stays a copy, even when
    // large (data tables, configs, executables, loaders, scripts).
    if matches!(
        extension.as_str(),
        "ini" | "cfg" | "dat" | "log" | "txt" | "json" | "xml" | "set" | "exe" | "dll" | "asi"
            | "cs" | "lua" | "b" | "md"
    )
    {
        return false;
    }
    if bytes >= HARDLINK_MIN_BYTES
    {
        return true;
    }
    return matches!(
        extension.as_str(),
        "img" | "txd" | "dff" | "ipl" | "ide" | "col" | "ifp" | "gxt" | "wav" | "mp3" | "ogg"
            | "rpf" | "vpp_pc" | "bnk" | "awc" | "wad" | "bsa"
    );
}

/// Base ModLoader folders not requested by the profile are left out of the
/// environment; the profile's overlay supplies its own folders. `.data`,
/// `.profiles` and files directly under `modloader` (the ini) are kept. Names
/// compare as the file system does, so a `ModLoader` folder is the same one.
fn skip_base_modloader(relative: &Path) -> bool
{
    let mut parts = relative.components();
    let Some(first) = parts.next() else {
        return false;
    };
    if !first.as_os_str().to_string_lossy().eq_ignore_ascii_case("modloader")
    {
        return false;
    }
    let Some(second) = parts.next() else {
        return false;
    };
    let name = second.as_os_str().to_string_lossy();
    if name.eq_ignore_ascii_case(".data") || name.eq_ignore_ascii_case(".profiles")
    {
        return false;
    }
    return parts.next().is_some();
}

/// A game-relative path compared the way the file system does: separators
/// unified and case folded.
fn base_relative_key(relative: &Path) -> String
{
    return entry_key(&relative.to_string_lossy());
}

fn apply_environment_patches(
    build: &EnvironmentBuild<'_>,
    manifest: &mut CowManifest,
    overlay_paths: &mut std::collections::BTreeSet<String>,
) -> Result<(), AppError>
{
    let EnvironmentBuild {
        root,
        game_root,
        profile_name,
    } = *build;
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    for (target, operations) in crate::planning::parse_profile_patches(&profile.extra)?
    {
        let relative = path_from_package_root(&target)?;
        let dest = root.join(&relative);
        if !dest.is_file()
        {
            log_warn!("patch target missing in the environment, skipped: {target}");
            continue;
        }
        let rendered = crate::planning::render_profile_patch(&dest, &target, &operations)?;
        for unmatched in &rendered.unmatched
        {
            log_warn!("patch matched nothing in {target}: {unmatched}");
        }
        let Some(content) = rendered.content else {
            continue;
        };
        write_bytes_atomic(&dest, &content)?;
        let metadata = fs::metadata(&dest).with_context(|| format!("read metadata {}", dest.display()))?;
        let path = relative_string(&relative);
        let key = entry_key(&path);
        // The last overlay written to this path is the file the patch edited.
        let mod_id = manifest
            .overlay
            .iter()
            .rev()
            .find(|entry| entry_key(&entry.path) == key)
            .and_then(|entry| entry.mod_id.clone());
        manifest.overlay.retain(|entry| entry_key(&entry.path) != key);
        manifest.overlay.push(CowEntry {
            path,
            kind: "overlay".to_string(),
            bytes: metadata.len(),
            modified_unix: modified_unix(&metadata),
            nlink: None,
            sha256: Some(sha256_file(&dest)?),
            mod_id,
        });
        overlay_paths.insert(key);
        log_info!("patched {target} in the environment: {} line edit(s)", rendered.applied);
    }
    return Ok(());
}

/// Re-render the environment's ModLoader profile and record the new
/// `modloader.ini` identity in the manifest.
///
/// A profile's disabled/priority set can change without any game content
/// changing, and rebuilding a multi-gigabyte environment to rewrite one ini is
/// wasteful. The environment must already exist; only the manager-owned runtime
/// file and its manifest entry are replaced.
pub(crate) fn refresh_environment_modloader(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowEntry, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    let root = environment_root(game_root, profile_name);
    if !root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` is not built"
        )));
    }
    let entry = activate_environment_modloader(&root, game_root, profile_name)?.ok_or_else(
        || AppError::Tool("could not render the ModLoader profile".to_string()),
    )?;
    let mut manifest = read_manifest(game_root, profile_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "environment manifest is missing for `{profile_name}`"
        ))
    })?;
    manifest
        .overlay
        .retain(|existing| entry_key(&existing.path) != entry_key(&entry.path));
    manifest.overlay.push(entry.clone());
    finalize_stats(&mut manifest);
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize environment manifest: {err}")))?;
        let manifest_path_value = manifest_path(game_root, profile_name);
    write_text_atomic(
        &manifest_path_value,
        &format!("{text}\n"),
    )?;
    return Ok(entry);
}

/// Apply the profile's line patches inside the environment, as a run applies
/// them to the game. A patched file is written through a staging file, never
/// in place through a link into the install, and becomes an overlay entry the
/// launch check verifies.
/// The environment being built: its staging root and the profile it mirrors.
struct EnvironmentBuild<'a>
{
    root: &'a Path,
    game_root: &'a Path,
    profile_name: &'a str,
}

/// Render the profile as a native ModLoader profile inside the environment and
/// activate it, so per-folder priorities and load order apply exactly as in a
/// base-install run. Falls back to `Default` if the profile is unreadable.
fn activate_environment_modloader(
    root: &Path,
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<CowEntry>, AppError>
{
    let ini = root.join("modloader").join("modloader.ini");
    // A clean base has no ModLoader directory at all. The profile overlay can
    // bring the loader and its folders, so render the profile into a fresh ini
    // instead of silently leaving ModLoader on its Default profile (which would
    // ignore the manager's per-folder disable/priority decisions).
    let text = if ini.is_file()
    {
        read_capped(&ini, MAX_CONTROL_FILE_BYTES)?
    }
    else
    {
        String::new()
    };
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let rendered = match read_profile_json(&profile_path)
    {
        Ok(profile) => {
            let ignore_files: Vec<String> = profile
                .extra
                .get("ignore_files")
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let folder_overrides = super::modloader_priority::read_modloader_overrides(
                &state_directory(game_root),
                profile_name,
            );
            render_profile_modloader_ini(
        &text,
        profile_name,
        crate::planning::ModloaderRender {
            entries: &profile.mods,
            folder_overrides: &folder_overrides,
            ignore_files: &ignore_files,
            modloader_root: &root.join("modloader"),
        },
    )?
        }
        Err(_) => None,
    };
    let result = match rendered
    {
        Some(rendered) => rendered,
        None => force_default_profile(&text),
    };
    if let Some(parent) = ini.parent()
    {
        fs::create_dir_all(parent)?;
    }
    write_text_atomic(&ini, &result)?;
    let metadata = fs::metadata(&ini)
        .with_context(|| format!("read metadata {}", ini.display()))?;
    return Ok(Some(CowEntry {
        path: "modloader/modloader.ini".to_string(),
        kind: "overlay".to_string(),
        bytes: metadata.len(),
        modified_unix: modified_unix(&metadata),
        nlink: None,
        sha256: Some(sha256_file(&ini)?),
        mod_id: None,
    }));
}

fn force_default_profile(text: &str) -> String
{
    let mut lines: Vec<String> = Vec::new();
    let mut replaced = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if !replaced
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && trimmed
                .split('=')
                .next()
                .map(|key| key.trim().eq_ignore_ascii_case("profile"))
                .unwrap_or(false)
        {
            lines.push("Profile = Default".to_string());
            replaced = true;
            continue;
        }
        lines.push(line.to_string());
    }
    let mut result = lines.join("\n");
    if !replaced
    {
        result.push_str("\n\n[Folder.Config]\nProfile = Default");
    }
    result.push('\n');
    return result;
}

fn base_entry(
    relative: &Path,
    facts: BaseEntryFacts<'_>,
) -> CowEntry
{
    let BaseEntryFacts {
        kind,
        bytes,
        metadata,
        nlink,
    } = facts;
    return CowEntry {
        path: relative_string(relative),
        kind: kind.to_string(),
        bytes,
        modified_unix: modified_unix(metadata),
        nlink,
        sha256: None,
        mod_id: None,
    };
}

/// Facts about one placed base file.
struct BaseEntryFacts<'a>
{
    kind: &'a str,
    bytes: u64,
    metadata: &'a fs::Metadata,
    nlink: Option<u64>,
}

/// Build an environment that is a true write barrier: no base file is
/// hardlinked. Large assets are block-cloned where supported and copied where
/// not.
pub(crate) fn build_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowBuildReport, AppError>
{
    return build_environment_with_options(
        game_root,
        profile_name,
        CowBuildOptions::default(),
    );
}

/// Build a copy-on-write environment for one profile: a separate game root made
/// from hardlinked/copied base files plus the profile's placement plan. The base
/// install is never written to. The build is staged and renamed into place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CowBuildOptions
{
    /// Opt-in space saving: hardlink large base assets instead of isolating
    /// them. A hardlink shares its inode with the install, so it is not a write
    /// barrier and is never the default for an environment build.
    pub(crate) hardlink: bool,
    /// Hash hardlinked base files at build time so verification can detect an
    /// in-place write through the environment (costs a full read of them).
    pub(crate) hash_links: bool,
    /// Isolate large base assets with an NTFS block clone (separate extents,
    /// near-zero initial space) instead of a hardlink; falls back to a full
    /// copy where cloning is unsupported. Implies no hardlinks.
    pub(crate) clone: bool,
}

impl Default for CowBuildOptions
{
    fn default() -> Self
    {
        return Self {
            // Isolated by default: block-clone large assets where the volume
            // supports it and copy the rest. Hardlinking is opt-in.
            hardlink: false,
            hash_links: false,
            clone: true,
        };
    }
}

/// The identity of a manifest path. The environment lives on a
/// case-insensitive file system, so `data/Mod.dat` and `data/mod.dat` are one
/// file: whichever entry wrote it last owns it.
fn entry_key(path: &str) -> String
{
    return path.replace('\\', "/").to_lowercase();
}
