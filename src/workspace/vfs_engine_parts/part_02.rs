
/// Library sources that were mounted are checked against the import manifest
/// captured when they were imported; file overlays are checked against the
/// hashes taken before the launch.
#[cfg(windows)]
fn verify_vfs_drift(
    game_root: &Path,
    plan: &super::vfs_plan::VfsMountPlan,
    overlay_hashes: &[(String, String)],
) -> Vec<String>
{
    let mut drift = Vec::new();
    let mut expected = BTreeMap::new();
    for mount in &plan.mounts
    {
        if expected.contains_key(&mount.mod_id)
        {
            continue;
        }
        let manifest_path = state_directory(game_root)
            .join("library")
            .join(safe_name(&mount.mod_id))
            .join("import.json");
        if let Ok(manifest) = read_import_manifest(&manifest_path)
            && let Some(sha256) = manifest.source_tree_sha256
        {
            expected.insert(mount.mod_id.clone(), sha256);
        }
    }
    for (mod_id, expected_hash) in expected
    {
        let source = state_directory(game_root)
            .join("library")
            .join(safe_name(&mod_id))
            .join("source");
        match hash_tree(&source)
        {
            Ok(tree) if tree.tree_sha256 != expected_hash =>
            {
                drift.push(format!(
                    "mod {mod_id}: the library source changed during the session"
                ));
            }
            Ok(_) => {}
            Err(err) =>
            {
                drift.push(format!(
                    "mod {mod_id}: could not be verified after the session: {err}"
                ));
            }
        }
    }
    for (target, expected_hash) in overlay_hashes
    {
        let Some(file) = plan.files.iter().find(|file| &file.target == target) else {
            continue;
        };
        match sha256_file(Path::new(&file.source))
        {
            Ok(actual) if &actual != expected_hash =>
            {
                drift.push(format!(
                    "file overlay {target}: the source file changed during the session"
                ));
            }
            Ok(_) => {}
            Err(err) =>
            {
                drift.push(format!(
                    "file overlay {target}: could not be verified: {err}"
                ));
            }
        }
    }
    return drift;
}

/// Consent and verification options for a VFS launch. The provider API
/// separates mounting from write isolation; when a provider does not isolate
/// writes, the caller must explicitly accept that existing files stay writable.
#[cfg(windows)]
#[derive(Clone, Debug, Default)]
pub(crate) struct VfsLaunchOptions
{
    pub(crate) accept_live: bool,
    pub(crate) allow_cloud: bool,
    pub(crate) verify: bool,
    /// Acknowledge that in-place writes to existing base and mod-source files
    /// are not redirected by a provider without write isolation.
    pub(crate) allow_existing_writes: bool,
    /// Run the launch inside a managed save session. False launches with the
    /// live saves unmanaged.
    pub(crate) manage_saves: bool,
    /// Use this save set for this launch only (an explicit per-run selection)
    /// instead of the profile's binding or its default vault.
    pub(crate) save_set: Option<String>,
    /// Whether the profile's preflight blockers are overridden, as
    /// `prepare-run --force` overrides them for a native run.
    pub(crate) force: ForceMode,
}

/// The executable a VFS launch of `profile_name` starts. `explicit_variant` is
/// the command line's `--variant`, which wins over the profile's as for every
/// launch. The launcher is the profile's own: environment and VFS launches
/// deliberately ignore the global launcher.
#[cfg(any(windows, test))]
fn vfs_launch_executable(
    game_root: &Path,
    profile_name: &str,
    explicit_variant: Option<&str>,
) -> Result<PathBuf, AppError>
{
    let variant = launch_variant(game_root, profile_name, explicit_variant)?;
    let launcher = profile_launch_executable(game_root, profile_name)
        .ok()
        .flatten();
    return game_executable_path_for_launch(game_root, variant.as_deref(), launcher.as_deref())?
        .ok_or_else(|| {
            AppError::Usage(format!(
                "no launch executable was found for `{profile_name}`"
            ))
        });
}
