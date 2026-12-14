/// Remove one manager-owned overlay file and its manifest entry. Returns false
/// when the environment has no such entry, so a repeated remove is harmless.
pub(crate) fn remove_environment_overlay(
    game_root: &Path,
    profile_name: &str,
    relative_path: &str,
    mod_id: &str,
) -> Result<bool, AppError>
{
    let relative = path_from_package_root(relative_path)?;
    let key = entry_key(&relative_string(&relative));
    let _lock = acquire_run_lock(game_root)?;
    let Some(mut manifest) = read_manifest(game_root, profile_name)? else {
        return Ok(false);
    };
    let owns_entry = manifest.overlay.iter().any(|entry| {
        entry_key(&entry.path) == key && entry.mod_id.as_deref() == Some(mod_id)
    });
    if !owns_entry
    {
        return Ok(false);
    }
    let root = environment_root(game_root, profile_name);
    let destination = root.join(&relative);
    if destination.is_file()
    {
        fs::remove_file(&destination)
            .with_context(|| format!("remove {}", destination.display()))?;
    }
    manifest
        .overlay
        .retain(|entry| entry_key(&entry.path) != key);
    finalize_stats(&mut manifest);
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(true);
}

/// The manifest entry for one environment path, for status reporting.
pub(crate) fn environment_overlay_entry(
    game_root: &Path,
    profile_name: &str,
    relative_path: &str,
) -> Option<CowEntry>
{
    let relative = path_from_package_root(relative_path).ok()?;
    let key = entry_key(&relative_string(&relative));
    let manifest = read_manifest(game_root, profile_name).ok()??;
    return manifest
        .overlay
        .into_iter()
        .find(|entry| entry_key(&entry.path) == key);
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

fn record_overlay_entry(
    game_root: &Path,
    profile_name: &str,
    entry: &CowEntry,
) -> Result<(), AppError>
{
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
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(());
}

/// Record the profile as the one the environment now expresses, after a
/// refresh found nothing a rebuild would change.
fn record_current_profile(game_root: &Path, profile_name: &str) -> Result<(), AppError>
{
    let mut manifest = read_manifest(game_root, profile_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "environment manifest is missing for `{profile_name}`"
        ))
    })?;
    manifest.profile_hash = profile_manifest_hash(game_root, profile_name).ok();
    manifest.inputs_revision = super::profile_inputs_revision(game_root, profile_name).ok();
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(());
}

/// Facts about one placed base file.
struct BaseEntryFacts<'a>
{
    kind: &'a str,
    bytes: u64,
    metadata: &'a fs::Metadata,
    nlink: Option<u64>,
}

fn write_manifest_file(
    game_root: &Path,
    profile_name: &str,
    manifest: &CowManifest,
) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize environment manifest: {err}")))?;
    let manifest_path_value = manifest_path(game_root, profile_name);
    write_text_atomic(&manifest_path_value, &format!("{text}\n"))?;
    return Ok(());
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
    /// Whether the profile's preflight blockers are overridden, as
    /// `prepare-run --force` overrides them for a native run.
    pub(crate) force: ForceMode,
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
            force: ForceMode::Unforced,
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
