
impl Drop for SaveSessionLock
{
    fn drop(&mut self)
    {
        if !self.keep
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

const ROOT_LOCK_DIRECTORY: &str = "save-root-locks";

fn acquire_root_guard(
    lock_dir: &Path,
    game_root: &Path,
    session_id: &str,
) -> Result<RootAcquireGuard, AppError>
{
    let path = lock_dir.join(".acquire.guard");
    for attempt in 0..ROOT_LOCK_ATTEMPTS
    {
        let lock_text_value_2 = lock_text(session_id, Some(game_root), None);
        match create_lock_file(&path, &lock_text_value_2)
        {
            Ok(true) => return Ok(RootAcquireGuard { path }),
            Ok(false) =>
            {
                acquire_guard_contention(&path, game_root, attempt)?;
                continue;
            }
            Err(err) =>
            {
                return Err(AppError::Tool(format!(
                    "could not create the save-root acquisition guard: {err}"
                )));
            }
        }
    }
    // rust-panic: allow: the acquisition guard loop returns from every path above
    unreachable!("the acquisition guard loop returns or errors")
}

/// Try once to take a save-root lock; `false` means the caller may retry.
fn acquire_lock_file(acquire: LockAcquire<'_>, attempt: usize) -> Result<bool, AppError>
{
    let LockAcquire {
        path,
        root_path,
        game_root,
        session_id,
    } = acquire;
        let lock_text_value = lock_text(session_id, Some(game_root), Some(root_path));
    let created = create_lock_file(
        path,
        &lock_text_value,
    );
    return match created
    {
        Ok(true) => Ok(true),
        Ok(false) =>
        {
            let _cleared = clear_stale_root_lock(path, game_root, root_path, attempt)?;
            Ok(false)
        }
        Err(err) =>
        {
            Err(AppError::Tool(format!(
                "could not lock save root `{}`: {err}",
                root_path.display()
            )))
        }
    };
}

/// Short-lived cross-process guard held only while root locks are checked and
/// acquired.
struct RootAcquireGuard
{
    path: PathBuf,
}

impl Drop for RootAcquireGuard
{
    fn drop(&mut self)
    {
        let _ = fs::remove_file(&self.path);
    }
}

/// Remove the per-root locks a finalized session owns.
fn release_root_locks(game_root: &Path, session: &SaveSession)
{
    let lock_dir = root_lock_directory(game_root);
    for root in &session.roots
    {
        let path = root_lock_path(&lock_dir, Path::new(&root.path));
        let existing = fs::read_to_string(&path).unwrap_or_default();
        if parse_lock(&existing).session_id == session.session_id
        {
            let _ = fs::remove_file(&path);
        }
    }
}

#[derive(Debug)]
pub(crate) struct SaveRootLocks
{
    paths: Vec<PathBuf>,
    keep: bool,
}

/// One attempt to create a save-root lock file.
struct LockAcquire<'a>
{
    path: &'a Path,
    root_path: &'a Path,
    game_root: &'a Path,
    session_id: &'a str,
}

/// Per-root locks shared by every game root. Two installs can point at the same
/// save directory, so the per-game-root session lock alone cannot prevent
/// overlapping roots; these locks live beside the manager configuration and are
/// named by the canonical root path.
fn root_lock_directory(game_root: &Path) -> PathBuf
{
    // Tests keep the locks inside the fixture so nothing is written outside
    // it; the cross-root behavior is covered directly with an explicit
    // directory.
    #[cfg(test)]
    return state_directory(game_root).join(ROOT_LOCK_DIRECTORY);
    #[cfg(not(test))]
    return crate::settings::manager_config_directory()
        .map(|dir| dir.join(ROOT_LOCK_DIRECTORY))
        .unwrap_or_else(|| state_directory(game_root).join(ROOT_LOCK_DIRECTORY));
}

impl SaveRootLocks
{
    pub(crate) fn acquire(
        lock_dir: &Path,
        game_root: &Path,
        session_id: &str,
        roots: &[SaveRootSource<'_>],
    ) -> Result<Self, AppError>
    {
        fs::create_dir_all(lock_dir)?;
        // Serialize the overlap check and the lock creation: two processes must
        // not both observe a root free and then each acquire a nested one.
        let _guard = acquire_root_guard(lock_dir, game_root, session_id)?;
        let mut locks = SaveRootLocks {
            paths: Vec::new(),
            keep: false,
        };
        let mut accepted: Vec<String> = Vec::new();
        for root in roots
        {
            let current = normalized_resource(root.path);
            if let Some(conflict) = accepted
                .iter()
                .find(|other| has_resource_overlap(&current, other))
            {
                return Err(AppError::Usage(format!(
                    "save roots `{}` and `{}` overlap; one session cannot manage nested \
                     save directories",
                    root.path.display(),
                    conflict
                )));
            }
            if let Some((other, session)) = overlapping_lock(lock_dir, root.path, &session_state)
            {
                return Err(AppError::Usage(format!(
                    "save root `{}` overlaps `{}` held by managed session `{session}`; finish \
                     or recover that session first",
                    root.path.display(),
                    other.display()
                )));
            }
            accepted.push(current);
            let path = root_lock_path(lock_dir, root.path);
            if locks.paths.contains(&path)
            {
                continue;
            }
            let mut acquired = false;
            for attempt in 0..LOCK_RETRY_ATTEMPTS
            {
                if acquire_lock_file(
                    LockAcquire {
                        path: &path,
                        root_path: root.path,
                        game_root,
                        session_id,
                    },
                    attempt,
                )?
                {
                    acquired = true;
                    break;
                }
            }
            if !acquired
            {
                return Err(AppError::Tool(format!(
                    "could not lock save root `{}`",
                    root.path.display()
                )));
            }
            locks.paths.push(path);
        }
        return Ok(locks);
    }

    /// Keep the locks for the session's lifetime; `end_save_session` or
    /// recovery removes them when the session is finalized.
    pub(crate) fn keep(mut self)
    {
        self.keep = true;
    }
}

impl Drop for SaveRootLocks
{
    fn drop(&mut self)
    {
        if !self.keep
        {
            for path in &self.paths
            {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn root_lock_path(lock_dir: &Path, root: &Path) -> PathBuf
{
    let canonical = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let key = canonical
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let hash = super::content_identity::sha256_bytes(key.as_bytes());
    let hash = hash.strip_prefix("sha256:").unwrap_or(&hash);
    return lock_dir.join(format!("{}.lock", &hash[..LOCK_HASH_PREFIX]));
}

fn manifests_for_session_roots(session: &SaveSession) -> Vec<SaveRootManifest>
{
    return session
        .roots
        .iter()
        .map(|root| SaveRootManifest {
            label: root.label.clone(),
            files: root.pre_files.clone(),
            total_bytes: root.pre_bytes,
        })
        .collect();
}

fn pre_root_directory(game_root: &Path, session_id: &str, index: usize) -> PathBuf
{
    return session_directory(game_root, session_id)
        .join("pre")
        .join(index.to_string());
}

fn source_roots<'a>(
    roots: &'a [(String, PathBuf)],
) -> Vec<SaveRootSource<'a>>
{
    return roots
        .iter()
        .map(|(label, path)| SaveRootSource {
            label: label.as_str(),
            path: path.as_path(),
        })
        .collect();
}

fn is_manifests_equal(left: &[SaveRootManifest], right: &[SaveRootManifest]) -> bool
{
    if left.len() != right.len()
    {
        return false;
    }
    return left.iter().zip(right.iter()).all(|(left, right)| {
        left.files.len() == right.files.len()
            && left
                .files
                .iter()
                .zip(right.files.iter())
                .all(|(left, right)| {
                    left.path == right.path && left.sha256 == right.sha256
                })
    });
}

pub(crate) fn preflight_save_session(
    request: SessionPreflight<'_>,
) -> Result<SaveSessionPreflight, AppError>
{
    let SessionPreflight {
        game_root,
        save_set,
        revision,
        roots,
        profile,
    } = request;
    let index = read_save_set_index(game_root, save_set)?;
    let Some(revision) = super::save_sets::find_revision(&index, revision) else {
        return Err(AppError::Usage(format!(
            "save set `{save_set}` has no revision `{}`",
            revision.unwrap_or("(active)")
        )));
    };
    if !is_revision_present(game_root, save_set, &revision.id)
    {
        return Err(AppError::Usage(format!(
            "save revision `{}` is missing its stored files",
            revision.id
        )));
    }
    if let Some(active) = active_session(game_root)
    {
        return Err(AppError::Usage(format!(
            "another managed save session is active (`{}`); finish or recover it first",
            active.session_id
        )));
    }
    // Cloud-sync clients materialize placeholders as reparse points even when
    // the path itself has no cloud-specific name, so inspect the trees too.
    let mut cloud_sync = roots
        .iter()
        .any(|root| is_cloud_path(&root.path.to_string_lossy()));
    if !cloud_sync
    {
        cloud_sync = roots.iter().any(|root| {
            find_reparse_points(root.path)
                .map(|points| !points.is_empty())
                .unwrap_or(false)
        });
    }
    let actual_manifests = manifest_for_roots(roots)?;
    let external_changes = index
        .last_live
        .as_ref()
        .map(|expected| manifest_differences(expected, &actual_manifests))
        .unwrap_or_default();
    let mut warnings = game_version_warnings(game_root, save_set);
    let mod_configuration_warnings_value = mod_configuration_warnings(game_root, save_set, profile);
    warnings.extend(mod_configuration_warnings_value);
    return Ok(SaveSessionPreflight {
        revision: revision.id.clone(),
        cloud_sync,
        external_changes,
        warnings,
    });
}

fn is_cloud_path(path: &str) -> bool
{
    let lower = path.to_ascii_lowercase();
    return lower.contains("onedrive") || lower.contains("dropbox") || lower.contains("google drive");
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSessionPreflight
{
    pub(crate) revision: String,
    pub(crate) cloud_sync: bool,
    pub(crate) external_changes: Vec<String>,
    /// Non-blocking compatibility warnings: the set was last used with a
    /// different game variant or executable revision.
    pub(crate) warnings: Vec<String>,
}

/// Read-only checks before a managed session or a UI confirmation prompt:
/// revision existence, an already-active session, cloud paths and changes made
/// outside the manager. Nothing is written.
/// The save set and live roots a preflight examines.
pub(crate) struct SessionPreflight<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) save_set: &'a str,
    pub(crate) revision: Option<&'a str>,
    pub(crate) roots: &'a [SaveRootSource<'a>],
    pub(crate) profile: Option<&'a str>,
}

/// Warn when the same profile changed its mod configuration since the set was
/// last used there. Sharing a set across profiles is expected, so only the same
/// profile's configuration is compared.
fn mod_configuration_warnings(
    game_root: &Path,
    save_set: &str,
    profile: Option<&str>,
) -> Vec<String>
{
    let Some(profile) = profile else {
        return Vec::new();
    };
    let Some(previous) = list_sessions(game_root)
        .into_iter()
        .filter(|session| session.save_set == save_set && session.profile == profile)
        .max_by_key(|session| session.updated_unix)
    else
    {
        return Vec::new();
    };
    let Some(previous_configuration) = previous.revisions.configuration.as_deref() else {
        return Vec::new();
    };
    let Some(current_configuration) = profile_configuration_hash(game_root, profile) else {
        return Vec::new();
    };
    if previous_configuration == current_configuration
    {
        return Vec::new();
    }
    return vec![format!(
        "save set `{save_set}` was last used with a different mod configuration for profile \
         `{profile}`; mod-dependent saves may not load as expected"
    )];
}

/// Hash the profile file and each member's `mod.json`, so a session records the
/// configuration (options, patches, roots, review) it ran with.
fn profile_configuration_hash(game_root: &Path, profile: &str) -> Option<String>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile}.json"));
    let profile_bytes = fs::read(&path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&profile_bytes);
    if let Ok(profile) = read_profile_json(&path)
    {
        for entry in &profile.mods
        {
            hasher.update(entry.id.as_bytes());
            if let Ok(bytes) = fs::read(&entry.config)
            {
                hasher.update(&bytes);
            }
        }
    }
    let digest = hasher.finalize();
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    return Some(format!("sha256:{hex}"));
}
